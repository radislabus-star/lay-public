#!/usr/bin/env python3
"""Configure application IME clients and diagnose the current desktop session."""
import argparse
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import stat
import subprocess
import tempfile

MARKER = "# Managed by Lay: GLFW IBus client\n"
DESKTOP_MARKER = "X-Lay-IBus-Launcher=true\n"
LOCAL_COPY = "# Managed by Lay: preserve the existing user launcher\n"
EXEC_MARKER = "# Managed by Lay: GLFW IBus Exec\n"
EXEC_PREFIX = "/usr/bin/env GLFW_IM_MODULE=ibus "
COMMAND_MARKER = "# Managed by Lay: Kitty IBus command"
MODULES = {"GTK_IM_MODULE": "ibus", "QT_IM_MODULE": "ibus",
           "XMODIFIERS": "@im=ibus", "GLFW_IM_MODULE": "ibus"}
WEZTERM_GUI = Path("/usr/bin/wezterm-gui")
WEZTERM_XIM_AFFECTED_SIZE = 73901152
WEZTERM_XIM_AFFECTED_SHA256 = "047f8dfea95b43108cfb85981ff3c4009c6746d921399327c0724cc3b3d327d1"


def user_dir(key, default):
    path = Path(os.environ.get(key, ""))
    return path if path.is_absolute() else Path.home() / default


def session_files(config):
    return {
        config / "environment.d/90-lay-glfw-ime.conf": MARKER + "".join(
            f"{key}=${{{key}:-{value}}}\n" for key, value in MODULES.items()),
        config / "plasma-workspace/env/lay-glfw-ime.sh": MARKER + "".join(
            f'if [ -z "${{{key}:-}}" ]; then\n'
            f'    export {key}={value}\nfi\n' for key, value in MODULES.items()),
    }


def previous_session_files(config):
    return {
        config / "environment.d/90-lay-glfw-ime.conf":
            MARKER + "GLFW_IM_MODULE=${GLFW_IM_MODULE:-ibus}\n",
        config / "plasma-workspace/env/lay-glfw-ime.sh":
            MARKER + 'if [ -z "${GLFW_IM_MODULE:-}" ]; then\n'
            '    export GLFW_IM_MODULE=ibus\nfi\n',
    }


def write(path, text, mode=0o644):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(mode="w", dir=path.parent, delete=False) as f:
        try:
            f.write(text)
            f.close()
            os.chmod(f.name, mode)
            os.replace(f.name, path)
        finally:
            Path(f.name).unlink(missing_ok=True)


def desktop_text(path):
    # Universal newline translation would also rewrite the user's comments.
    return path.read_bytes().decode("utf-8")


def install_files(files, command):
    """Undo a partial setup while the files still contain our own writes."""
    previous = {}
    for path, _, _ in files:
        if path.exists():
            previous[path] = (desktop_text(path), path.stat().st_mode & 0o777)
        else:
            previous[path] = None
    written = []
    try:
        for path, text, mode in files:
            if previous[path] == (text, mode):
                continue
            write(path, text, mode)
            written.append((path, text))
        # Replace the optional user link last, in a single rename.
        if command:
            path = command[0]
            mode = path.stat().st_mode & 0o777 if path.is_file() and not path.is_symlink() else 0o755
            write(*command, mode=mode | 0o100)
    except OSError:
        for path, text in reversed(written):
            if path.is_symlink() or not path.is_file() or path.read_bytes() != text.encode():
                continue
            old = previous[path]
            if old is None:
                path.unlink()
            else:
                write(path, *old)
        raise


def kitty_command_text(record, *, legacy=False):
    target = shlex.quote(record["target"])
    guard = "" if legacy else f'if [ "$0" -ef {target} ]; then exit 126; fi\n'
    return ("#!/bin/sh\n" + COMMAND_MARKER + "\n# " + json.dumps(record) + "\n"
            'if [ -z "${GLFW_IM_MODULE:-}" ]; then\n'
            '    export GLFW_IM_MODULE=ibus\nfi\n'
            + guard + "exec " + target + ' "$@"\n')


def owned_kitty_command(path):
    if path.is_symlink() or not path.is_file():
        return None
    try:
        text = path.read_text()
        lines = text.splitlines()
        if len(lines) < 3 or lines[1] != COMMAND_MARKER or not lines[2].startswith("# "):
            return None
        record = json.loads(lines[2][2:])
        if (not isinstance(record, dict) or set(record) != {"target", "previous_link"}
                or not isinstance(record["target"], str)
                or not Path(record["target"]).is_absolute()
                or record["previous_link"] is not None and not isinstance(record["previous_link"], str)):
            return None
        return record if text in (kitty_command_text(record), kitty_command_text(record, legacy=True)) else None
    except (ValueError, UnicodeError):
        return None


def kitty_command_plan(home):
    path = home / ".local/bin/kitty"
    if path.is_symlink():
        record = dict(previous_link=os.readlink(path))
    elif path.exists():
        record = owned_kitty_command(path)
        if record is None or path.stat().st_nlink != 1:
            raise RuntimeError(f"preserving existing custom Kitty command: {path}")
        if record["previous_link"] is None and not Path(record["target"]).exists():
            # A package move can strand our own wrapper first on PATH.
            # Never redirect a user's original symlink or persist a cwd lookup.
            for directory in os.get_exec_path():
                candidate = shutil.which("kitty", path=directory or ".")
                if not candidate or path.samefile(candidate):
                    continue
                if not Path(candidate).is_absolute():
                    raise RuntimeError("refusing a relative replacement for the Kitty command")
                record["target"] = candidate
                break
    else:
        found = shutil.which("kitty")
        if not found:
            return None
        if not Path(found).is_absolute():
            raise RuntimeError("refusing to save a Kitty command relative to the current directory")
        record = dict(target=found, previous_link=None)
    if record["previous_link"] is not None:
        # A package update can redirect a stable link to another version.
        record["target"] = str(path.parent / record["previous_link"])
    target = Path(record["target"])
    if (target.resolve(strict=True) == path.parent.resolve() / path.name
            or not target.is_file() or not os.access(target, os.X_OK)):
        raise RuntimeError("Kitty command target is unavailable or recursive")
    return path, kitty_command_text(record)


def remove_kitty_command(home):
    path = home / ".local/bin/kitty"
    record = owned_kitty_command(path)
    if record is None:
        return
    if record["previous_link"] is None:
        path.unlink()
    else:
        with tempfile.TemporaryDirectory(dir=path.parent) as directory:
            original = Path(directory) / "kitty"
            original.symlink_to(record["previous_link"])
            os.replace(original, path)


def launcher_commands(text, *, restoring_command=False):
    """Index the Exec lines we can both validate and manage in a Kitty launcher."""
    main = "[Desktop Entry]"
    group = None
    seen = set()
    commands = {}
    assigned = set()
    metadata = {}
    for index, line in enumerate(text.splitlines()):
        raw = line
        line = line.strip()
        if line.startswith("[") and line.endswith("]"):
            group = line if line == main or line.startswith("[Desktop Action ") else None
            if group:
                if group in seen:
                    return {}
                seen.add(group)
            continue
        if not group:
            continue
        key, sep, value = line.partition("=")
        if not sep:
            continue
        key = key.strip()
        value = value.strip()
        if group == main and key in ("Name", "Type", "TryExec", "NoDisplay", "OnlyShowIn", "NotShowIn"):
            if not value or key in metadata:
                return {}
            metadata[key] = value
        if group == main and key in ("Hidden", "DBusActivatable") and value.lower() != "false":
            return {}
        if key == "Exec":
            if group in assigned or not value:
                return {}
            # Only the literal spelling can safely round-trip with the marker.
            if not raw.startswith("Exec="):
                return {}
            assigned.add(group)
            commands[index] = value
    if not metadata.get("Name") or metadata.get("Type") != "Application":
        return {}
    if "TryExec" in metadata and not shutil.which(metadata["TryExec"]):
        if not (restoring_command and metadata["TryExec"] == "kitty"):
            return {}
    desktops = set(os.environ.get("XDG_CURRENT_DESKTOP", "").split(":")) - {""}
    if metadata.get("NoDisplay", "false").lower() != "false":
        return {}
    if desktops and "OnlyShowIn" in metadata and desktops.isdisjoint(metadata["OnlyShowIn"].split(";")):
        return {}
    if not desktops.isdisjoint(metadata.get("NotShowIn", "").split(";")):
        return {}
    return commands if main in assigned and seen == assigned else {}


def sets_ibus(command):
    """An argument passed to Kitty is not an environment assignment."""
    try:
        words = shlex.split(command)
    except ValueError:
        return False
    if not words or words[0] not in ("env", "/usr/bin/env", "/bin/env"):
        return False
    selected = None
    for word in words[1:]:
        if word in ("env", "/usr/bin/env", "/bin/env"):
            continue
        key, sep, value = word.partition("=")
        if not sep or not re.fullmatch(r"[a-zA-Z_][a-zA-Z0-9_]*", key):
            return (selected == "ibus" and Path(word).name == "kitty"
                    and (not Path(word).is_absolute() or shutil.which(word) is not None))
        if key == "GLFW_IM_MODULE":
            selected = value
    return False


def original_launcher(original, markers):
    lines = []
    for index, line in enumerate(original):
        if markers[index] in (DESKTOP_MARKER, LOCAL_COPY):
            continue
        if (markers[index] == EXEC_MARKER and index + 1 < len(original)
                and original[index + 1].startswith("Exec=" + EXEC_PREFIX)):
            continue
        if (index and markers[index - 1] == EXEC_MARKER
                and line.startswith("Exec=" + EXEC_PREFIX)):
            line = "Exec=" + line[len("Exec=" + EXEC_PREFIX):]
        lines.append(line)
    # A legacy global marker cannot prove ownership of each Exec prefix.
    return "".join(lines)


def moved_package_copy(text, package):
    """Match only absolute program path changes in a Lay-generated copy."""
    lines = text.splitlines(keepends=True)
    markers = [line.rstrip("\r\n") + "\n" for line in lines]
    if LOCAL_COPY in markers or DESKTOP_MARKER not in markers or EXEC_MARKER not in markers:
        return False
    old = original_launcher(lines, markers).splitlines(keepends=True)
    new = package.splitlines(keepends=True)
    if old == new or len(old) != len(new):
        return False
    for before, after in zip(old, new):
        if before == after:
            continue
        if before.startswith("TryExec=") and after.startswith("TryExec="):
            former, current = before[8:].rstrip("\r\n"), after[8:].rstrip("\r\n")
        else:
            pattern = r'Exec=("[^"]+"|[^\s"]+)([\s\S]*)'
            left, right = re.fullmatch(pattern, before), re.fullmatch(pattern, after)
            if not left or not right or left[2] != right[2]:
                return False
            former, current = left[1].strip('"'), right[1].strip('"')
        if not (Path(former).is_absolute() and Path(current).is_absolute()
                and Path(former).name == Path(current).name == "kitty"
                and not Path(former).exists() and shutil.which(current)):
            return False
    return True


def configure(remove=False):
    home = Path.home()
    config = user_dir("XDG_CONFIG_HOME", ".config")
    data = user_dir("XDG_DATA_HOME", ".local/share")
    search = os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share"
    roots = [Path(p) for p in search.split(":") if Path(p).is_absolute()]
    desktop = data / "applications/kitty.desktop"
    # XDG_DATA_DIRS can also list the user data root. A managed local copy
    # cannot serve as its own package original when removing the override.
    launchers = (root / "applications/kitty.desktop" for root in roots)
    source = next((entry for entry in launchers
                   if entry.is_file() and entry.resolve() != desktop.resolve()), None)
    envs = session_files(config)
    previous = previous_session_files(config)
    for path in (desktop, *envs):
        if path.is_symlink() or (path.exists() and (not path.is_file() or path.stat().st_nlink != 1)):
            raise RuntimeError(f"preserving linked user setting or nonregular file: {path}")
    mode = desktop.stat().st_mode & 0o777 if desktop.is_file() else 0o644
    if remove:
        # Read all inputs before changing an already working profile.
        owned = [path for path, content in envs.items()
                 if path.is_file() and path.read_text() in (content, previous[path])]
        marked = desktop_text(desktop) if desktop.is_file() else ""
        original = marked.splitlines(keepends=True)
        markers = [line.rstrip("\r\n") + "\n" for line in original]
        if DESKTOP_MARKER in markers:
            text = original_launcher(original, markers)
            package = desktop_text(source) if source and LOCAL_COPY not in markers else None
            if package is not None and (text == package or moved_package_copy(marked, package)):
                desktop.unlink()
            else:
                write(desktop, text, mode=mode)
        remove_kitty_command(home)
        for path in owned:
            path.unlink()
        return "removed owned GLFW setup; preserved other settings"
    conflicts = [key for key, value in MODULES.items()
                 if os.environ.get(key) not in (None, "", value)]
    if conflicts:
        raise RuntimeError("another input method is selected: " + ", ".join(conflicts))
    local = desktop.is_file()
    text = desktop_text(desktop) if local else desktop_text(source) if source else ""
    if local and source and DESKTOP_MARKER.strip() in text.splitlines():
        package = desktop_text(source)
        if moved_package_copy(text, package):
            text, local = package, False
    command = kitty_command_plan(home)
    restoring = bool(command and str(command[0].parent) in os.get_exec_path())
    active = launcher_commands(text, restoring_command=restoring)
    if (local or source) and not active:
        raise RuntimeError("preserving incomplete Kitty launcher")
    for path, content in envs.items():
        if path.exists() and path.read_text() not in (content, previous[path]):
            raise RuntimeError(f"preserving existing custom file: {path}")
    lines = []
    for index, line in enumerate(text.splitlines(keepends=True)):
        if index in active and line.startswith("Exec=") and "GLFW_IM_MODULE=" not in line:
            lines.append(EXEC_MARKER)
            line = "Exec=" + EXEC_PREFIX + line[5:]
        lines.append(line)
    if lines and DESKTOP_MARKER.strip() not in text.splitlines():
        entry = next(i for i, line in enumerate(lines) if line.strip() == "[Desktop Entry]")
        lines.insert(entry + 1, DESKTOP_MARKER + (LOCAL_COPY if local else ""))
    text = "".join(lines)
    files = []
    if text:
        commands = launcher_commands(text, restoring_command=restoring)
        if not commands or not all(sets_ibus(command) for command in commands.values()):
            raise RuntimeError("Kitty launcher does not confirm IBus, preserving existing settings")
        files.append((desktop, text, mode))
    for path, content in envs.items():
        files.append((path, content, path.stat().st_mode & 0o777 if path.is_file() else 0o644))
    install_files(files, command)
    if command:
        selected = shutil.which("kitty")
        if (not os.environ.get("GLFW_IM_MODULE")
                and (not selected or Path(selected).resolve() != command[0].resolve())):
            raise RuntimeError(
                f"Kitty menu setup saved, but PATH bypasses {command[0]}. "
                f"Put {command[0].parent} before other Kitty directories in PATH, "
                "then run setup again.")
    return "IME client settings saved. Existing windows stay open. Session defaults apply at next login."


def hint_status():
    try:
        result = subprocess.run([str(Path.home() / ".local/bin/lay"), "--hint-status"],
                                stdin=subprocess.DEVNULL, capture_output=True, timeout=2, text=True)
    except (OSError, subprocess.TimeoutExpired, UnicodeError):
        return "unknown"
    value = result.stdout.strip()
    if not result.returncode and not result.stderr.strip() and value in {"enabled", "fast-input", "prediction-off", "weights-zero"}:
        return value
    return "unknown"


def same_graphical_session(values):
    if values.get("HOME") != str(Path.home()):
        return False
    current_id = os.environ.get("XDG_SESSION_ID")
    if current_id and values.get("XDG_SESSION_ID") not in (None, "", current_id):
        return False
    wayland = os.environ.get("WAYLAND_DISPLAY")
    if wayland or values.get("WAYLAND_DISPLAY"):
        return bool(wayland) and values.get("WAYLAND_DISPLAY") == wayland
    display = os.environ.get("DISPLAY", "")
    return bool(display) and display.removesuffix(".0") == values.get("DISPLAY", "").removesuffix(".0")


def kitty_without_ibus():
    """Report startup variables of local processes, not the state of their IBus connections."""
    keys = {"HOME", "DISPLAY", "WAYLAND_DISPLAY", "XDG_SESSION_ID", "GLFW_IM_MODULE"}
    pids = []
    for process in Path("/proc").glob("[0-9]*"):
        try:
            if process.stat().st_uid != os.getuid():
                continue
            exe = Path(os.readlink(process / "exe")).name
            if exe not in ("kitty", "kitty (deleted)"):
                continue
            values = {}
            for item in (process / "environ").read_bytes().split(b"\0"):
                key, sep, value = item.partition(b"=")
                name = os.fsdecode(key)
                if sep and name in keys:
                    values[name] = os.fsdecode(value)
            if same_graphical_session(values) and values.get("GLFW_IM_MODULE") != "ibus":
                pids.append(int(process.name))
        except (OSError, ValueError):
            continue
    return sorted(pids)


def status(*, wezterm_advisory=None):
    """Read configuration and bus state, never claim client acceptance."""
    env = {key: os.environ.get(key) for key in MODULES}
    conflicts = [key for key, value in MODULES.items()
                 if env[key] not in (None, "", value)]
    try:
        result = subprocess.run(["ibus", "engine"], text=True,
                                capture_output=True, timeout=2)
        engine = result.stdout.strip() if result.returncode == 0 else None
    except (OSError, UnicodeError, subprocess.TimeoutExpired):
        engine = None
    desktop = user_dir("XDG_DATA_HOME", ".local/share") / "applications/kitty.desktop"
    configured = False
    problems = []
    try:
        text = desktop.read_text() if desktop.is_file() else ""
        commands = launcher_commands(text)
        configured = (DESKTOP_MARKER.strip() in text.splitlines() and bool(commands)
                      and all(sets_ibus(cmd) for cmd in commands.values()))
    except (OSError, UnicodeError):
        problems.append("Не удалось прочитать kitty.desktop. Проверьте файл запуска Kitty.")
    hints = hint_status()
    if hints == "fast-input":
        problems.append("В Lay выбран «Быстрый ввод». Для подсказок выбери «Режим ввода → IME-подсказки».")
    elif hints == "prediction-off":
        problems.append("Подсказки в Lay выключены. Выбери «IME-подсказки» в меню режима ввода.")
    elif hints == "weights-zero":
        problems.append("Веса L2 и L3 равны нулю. Для подсказок нужен ненулевой вес хотя бы одного уровня.")
    elif hints == "unknown":
        problems.append("Не удалось проверить настройки подсказок Lay. Проверь установленную версию.")
    if conflicts:
        problems.append("Выбран другой метод ввода. Lay пока показывает подсказки через IBus.")
    if not engine:
        problems.append("IBus недоступен в этом сеансе.")
    elif engine not in ("lay-ime-ru", "lay-ime-us"):
        problems.append("В IBus сейчас не выбран Lay. В меню Lay выбери режим «IME-подсказки».")
    if any(not env[key] for key in ("GTK_IM_MODULE", "QT_IM_MODULE", "XMODIFIERS")):
        problems.append("В окружении сеанса заданы не все параметры IBus. На X11 это может мешать подсказкам. Новые параметры сеанса применяются после выхода и повторного входа.")
    kitty = kitty_without_ibus()
    if kitty:
        problems.append("При запуске некоторых окон Kitty не задан GLFW_IM_MODULE=ibus. Подключение этих окон не проверено. После настройки открой новое окно Kitty.")
    command = Path.home() / ".local/bin/kitty"
    selected = shutil.which("kitty")
    command_configured = False
    try:
        record = owned_kitty_command(command)
        if record:
            target = Path(record["target"])
            command_configured = bool(selected and os.access(command, os.X_OK)
                                      and Path(selected).samefile(command)
                                      and target.is_file() and os.access(target, os.X_OK)
                                      and not target.samefile(command))
    except (OSError, RuntimeError):
        pass
    command_needed = bool(selected) and not env["GLFW_IM_MODULE"]
    if command_needed and not command_configured:
        problems.append("Обычная команда kitty ещё не настроена для IBus. Нажми «Настроить приложения для подсказок».")
    if wezterm_advisory:
        problems.append(wezterm_advisory)
    return dict(engine=engine, modules=env, conflicts=conflicts, hint_status=hints,
                kitty_launcher_configured=configured, kitty_without_ibus=kitty,
                kitty_command_configured=command_configured,
                kitty_command_needed=command_needed,
                problems=problems, client_acceptance="NOT_TESTED")


def plasma_desktop():
    desktop = (os.environ.get("XDG_CURRENT_DESKTOP") or os.environ.get("XDG_SESSION_DESKTOP")
               or os.environ.get("DESKTOP_SESSION", ""))
    return any(re.fullmatch(r"(kde|plasma(x11|wayland)?)(-.*)?", item)
               for item in desktop.casefold().split(":"))


def wezterm_xim_advisory():
    if (not plasma_desktop() or os.environ.get("XDG_SESSION_TYPE", "").lower() != "x11"
            or not os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY")):
        return None

    def open_executable(path, flags):
        return os.open(path, flags | os.O_NOFOLLOW | os.O_NONBLOCK)

    try:
        with open(WEZTERM_GUI, "rb", opener=open_executable) as binary:
            before = os.fstat(binary.fileno())
            if (not stat.S_ISREG(before.st_mode) or not before.st_mode & 0o111
                    or before.st_size != WEZTERM_XIM_AFFECTED_SIZE):
                return None
            import hashlib
            digest = hashlib.sha256()
            remaining = before.st_size
            while remaining:
                chunk = binary.read(min(remaining, 1024 * 1024))
                if not chunk:
                    return None
                digest.update(chunk)
                remaining -= len(chunk)
            if digest.hexdigest() != WEZTERM_XIM_AFFECTED_SHA256:
                return None
            # A package update can replace the file while its old descriptor is open.
            after = WEZTERM_GUI.lstat()
            if (not os.path.samestat(before, after) or before.st_size != after.st_size
                    or before.st_mtime_ns != after.st_mtime_ns
                    or before.st_ctime_ns != after.st_ctime_ns):
                return None
    except OSError:
        return None
    return ("Системный WezTerm 20240203-110809-5046fc22 иногда не подключает XIM при запуске в Plasma X11. "
            "Обнови WezTerm до сборки с исправлением инициализации XIM (wezterm/wezterm#5125, "
            "проверена сборка 20261218-131945-e832d45d) и запусти его заново.")


def show_dialog(*, wezterm_advisory=None):
    import gi
    gi.require_version("Gtk", "3.0")
    from gi.repository import Gtk
    window = Gtk.Window(title="Подсказки Lay")
    window.set_default_size(580, 260)
    window.set_border_width(18)
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14)
    window.add(box)
    label = Gtk.Label()
    label.set_line_wrap(True)
    label.set_xalign(0)
    box.pack_start(label, True, True, 0)

    def refresh(note=""):
        current = status(wezterm_advisory=wezterm_advisory)
        text = "\n\n".join(current["problems"]) or "IBus доступен, выбран Lay. Проверить подсказку в приложении можно набором «пров» и нажатием Tab."
        label.set_text((note + "\n\n" if note else "") + text)

    def setup(_button):
        try:
            configure()
            applications = user_dir("XDG_DATA_HOME", ".local/share") / "applications"
            commands = [["update-desktop-database", str(applications)]]
            if plasma_desktop():
                version = os.environ.get("KDE_SESSION_VERSION")
                if version not in ("5", "6"):
                    version = "6" if shutil.which("kbuildsycoca6") else "5"
                commands.append(["kbuildsycoca" + version, "--noincremental"])
            failed = []
            for command in commands:
                if shutil.which(command[0]):
                    result = subprocess.run(command, capture_output=True, timeout=15, check=False)
                    if result.returncode:
                        failed.append(command[0])
            if failed:
                refresh("Файлы записаны. Не удалось выполнить " + ", ".join(failed))
                return
            refresh("Настройки сохранены. Открой новое окно Kitty обычным способом. Для остальных приложений может потребоваться повторный вход в сеанс.")
        except (OSError, RuntimeError, UnicodeError, subprocess.TimeoutExpired) as error:
            refresh("Настройка не завершена: " + str(error))

    button = Gtk.Button(label="Настроить приложения для подсказок")
    button.connect("clicked", setup)
    box.pack_start(button, False, False, 0)
    if shutil.which("im-config"):
        choose = Gtk.Button(label="Выбрать метод ввода…")
        choose.connect("clicked", lambda _button: subprocess.Popen(["im-config"], start_new_session=True))
        box.pack_start(choose, False, False, 0)
    close = Gtk.Button(label="Закрыть")
    close.connect("clicked", lambda _button: window.destroy())
    box.pack_start(close, False, False, 0)
    window.connect("destroy", Gtk.main_quit)
    refresh()
    window.show_all()
    Gtk.main()


def needs_setup(report):
    if report["conflicts"] or report["engine"] not in ("lay-ime-ru", "lay-ime-us"):
        return True
    # GNOME and native Wayland clients can connect without these variables.
    # Their absence alone is not evidence of a broken application connection.
    kde = plasma_desktop()
    x11 = os.environ.get("XDG_SESSION_TYPE", "").lower() == "x11"
    return kde and x11 and (
        any(not report["modules"][key] for key in
            ("GTK_IM_MODULE", "QT_IM_MODULE", "XMODIFIERS"))
        or report.get("kitty_command_needed", False)
        and not report.get("kitty_command_configured", False))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--remove", action="store_true")
    mode.add_argument("--json", action="store_true", help="read-only session diagnostics")
    mode.add_argument("--gui", action="store_true", help="open setup window")
    mode.add_argument("--show-if-needed", action="store_true", help="explain incomplete session setup")
    args = parser.parse_args()
    try:
        if args.json:
            print(json.dumps(status(wezterm_advisory=wezterm_xim_advisory()), ensure_ascii=False))
        elif args.gui:
            show_dialog(wezterm_advisory=wezterm_xim_advisory())
        elif args.show_if_needed:
            if needs_setup(status()):
                show_dialog()
        else:
            print(configure(args.remove))
    except (OSError, RuntimeError, UnicodeError) as error:
        parser.exit(1, f"Lay IME client setup: {error}\n")


if __name__ == "__main__":
    main()
