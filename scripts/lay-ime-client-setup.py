#!/usr/bin/env python3
"""Configure application IME clients and diagnose the current desktop session."""
import argparse
import json
import os
from pathlib import Path
import re
import shlex
import shutil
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


def kitty_command_text(record):
    return ("#!/bin/sh\n" + COMMAND_MARKER + "\n# " + json.dumps(record) + "\n"
            'if [ -z "${GLFW_IM_MODULE:-}" ]; then\n'
            '    export GLFW_IM_MODULE=ibus\nfi\n'
            "exec " + shlex.quote(record["target"]) + ' "$@"\n')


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
        return record if text == kitty_command_text(record) else None
    except (ValueError, UnicodeError):
        return None


def kitty_command_plan(home):
    path = home / ".local/bin/kitty"
    if path.is_symlink():
        record = dict(target=str(path.resolve(strict=True)), previous_link=os.readlink(path))
    elif path.exists():
        record = owned_kitty_command(path)
        if record is None:
            raise RuntimeError(f"preserving existing custom Kitty command: {path}")
    else:
        found = shutil.which("kitty")
        if not found:
            return None
        record = dict(target=str(Path(found).resolve(strict=True)), previous_link=None)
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


def launcher_commands(text):
    """Index the Exec lines we can both validate and manage in a Kitty launcher."""
    main = "[Desktop Entry]"
    group = None
    seen = set()
    commands = {}
    assigned = set()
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
        if group == main and (
                key == "Type" and value != "Application"
                or key in ("Hidden", "DBusActivatable") and value.lower() != "false"):
            return {}
        if key == "Exec":
            if group in assigned or not value:
                return {}
            # Only the literal spelling can safely round-trip with the marker.
            if not raw.startswith("Exec="):
                return {}
            assigned.add(group)
            commands[index] = value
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
            return selected == "ibus" and Path(word).name == "kitty"
        if key == "GLFW_IM_MODULE":
            selected = value
    return False


def configure(remove=False):
    home = Path.home()
    config = user_dir("XDG_CONFIG_HOME", ".config")
    data = user_dir("XDG_DATA_HOME", ".local/share")
    search = os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share"
    roots = [Path(p) for p in search.split(":") if Path(p).is_absolute()]
    source = next((p / "applications/kitty.desktop" for p in roots
                   if (p / "applications/kitty.desktop").is_file()), None)
    desktop = data / "applications/kitty.desktop"
    envs = session_files(config)
    previous = previous_session_files(config)
    for path in (desktop, *envs):
        if path.is_symlink() or (path.exists() and not path.is_file()):
            raise RuntimeError(f"preserving linked user setting or nonregular file: {path}")
    mode = desktop.stat().st_mode & 0o777 if desktop.is_file() else 0o644
    if remove:
        # Read all inputs before changing an already working profile.
        owned = [path for path, content in envs.items()
                 if path.is_file() and path.read_text() in (content, previous[path])]
        original = desktop.read_text().splitlines(keepends=True) if desktop.is_file() else []
        if DESKTOP_MARKER in original:
            lines = []
            for index, line in enumerate(original):
                if (line == EXEC_MARKER and index + 1 < len(original)
                        and original[index + 1].startswith("Exec=" + EXEC_PREFIX)):
                    continue
                if (index and original[index - 1] == EXEC_MARKER
                        and line.startswith("Exec=" + EXEC_PREFIX)):
                    line = "Exec=" + line[len("Exec=" + EXEC_PREFIX):]
                lines.append(line)
            # A legacy global marker cannot prove ownership of each Exec prefix.
            text = "".join(line for line in lines if line not in (DESKTOP_MARKER, LOCAL_COPY))
            if LOCAL_COPY not in original and source and text == source.read_text():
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
    text = desktop.read_text() if local else source.read_text() if source else ""
    active = launcher_commands(text)
    if (local or source) and not active:
        raise RuntimeError("preserving incomplete Kitty launcher")
    for path, content in envs.items():
        if path.exists() and path.read_text() not in (content, previous[path]):
            raise RuntimeError(f"preserving existing custom file: {path}")
    command = kitty_command_plan(home)
    lines = []
    for index, line in enumerate(text.splitlines(keepends=True)):
        if index in active and line.startswith("Exec=") and "GLFW_IM_MODULE=" not in line:
            lines.append(EXEC_MARKER)
            line = "Exec=" + EXEC_PREFIX + line[5:]
        lines.append(line)
    if lines and DESKTOP_MARKER not in lines:
        entry = next(i for i, line in enumerate(lines) if line.strip() == "[Desktop Entry]")
        lines.insert(entry + 1, DESKTOP_MARKER + (LOCAL_COPY if local else ""))
    text = "".join(lines)
    if text:
        commands = launcher_commands(text)
        if not commands or not all(sets_ibus(command) for command in commands.values()):
            raise RuntimeError("Kitty launcher does not confirm IBus, preserving existing settings")
        write(desktop, text, mode=mode)
    for path, content in envs.items():
        write(path, content, mode=path.stat().st_mode & 0o777 if path.is_file() else 0o644)
    if command:
        path = command[0]
        mode = path.stat().st_mode & 0o777 if path.is_file() and not path.is_symlink() else 0o755
        write(*command, mode=mode)
        selected = shutil.which("kitty")
        if (not os.environ.get("GLFW_IM_MODULE")
                and (not selected or Path(selected).resolve() != command[0].resolve())):
            raise RuntimeError(
                f"Kitty menu setup saved, but PATH bypasses {command[0]}. "
                f"Put {command[0].parent} before other Kitty directories in PATH, "
                "then run setup again.")
    return "IME clients configured. New Kitty commands and menu launches use IBus; existing windows stay open. Other session defaults apply at next login."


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


def status():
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
        if owned_kitty_command(command) and kitty_command_plan(Path.home()):
            command_configured = bool(selected and os.access(command, os.X_OK)
                                      and Path(selected).resolve() == command.resolve())
    except (OSError, RuntimeError):
        pass
    command_needed = bool(selected) and not env["GLFW_IM_MODULE"]
    if command_needed and not command_configured:
        problems.append("Обычная команда kitty ещё не настроена для IBus. Нажми «Настроить приложения для подсказок».")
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


def show_dialog():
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
        current = status()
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
            for command in commands:
                if shutil.which(command[0]):
                    subprocess.run(command, capture_output=True, timeout=15, check=False)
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
            print(json.dumps(status(), ensure_ascii=False))
        elif args.gui or args.show_if_needed:
            report = status()
            if args.gui or needs_setup(report):
                show_dialog()
        else:
            print(configure(args.remove))
    except (OSError, RuntimeError, UnicodeError) as error:
        parser.exit(1, f"Lay IME client setup: {error}\n")


if __name__ == "__main__":
    main()
