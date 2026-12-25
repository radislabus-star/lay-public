"""Install or control Lay in one verified XRDP login, with rollback."""

from contextlib import contextmanager, ExitStack, nullcontext
import filecmp
import fcntl
import os
from pathlib import Path
import re
import select
import signal
import socket
import stat
import struct
import subprocess
import sys
import tempfile
import time

from lay_xrdp_refresh import (PROC, ime_ready, inspect_unit, manager, process_environment,
                              same_desktop, same_profile, session_units, UnitStarting)
from lay_xrdp_xkb import replay_repeat

SCRIPTS = Path(__file__).resolve().parents[1]
ENGINE = "lay-ibus-engine"
DAEMON = "lay-daemon"
HANDOFF = {"lay-ime-us": "xkb:us::eng", "lay-ime-ru": "xkb:ru::rus"}


def output(*args):
    return subprocess.check_output(args, timeout=6, text=True).strip()


def login(session):
    if not re.fullmatch(r"[a-zA-Z0-9_]{1,48}", session):
        raise RuntimeError("не удалось подтвердить номер сеанса")
    fields = "Id User Remote Service Type Active State Display".split()
    data = dict(row.split("=", 1) for row in output(
        "loginctl", "show-session", session, *("--property=" + name for name in fields)).splitlines())
    if data["Id"] != session or int(data["User"]) != os.getuid():
        raise RuntimeError("не подтверждён пользователь сеанса")
    return data


def peer(pid, executable):
    process = PROC / str(pid)
    env = process_environment(process)
    if (pid <= 1 or process.stat().st_uid != os.getuid() or not same_desktop(env)
            or os.readlink(process / "exe").removesuffix(" (deleted)") != str(executable)):
        raise RuntimeError(f"не подтверждён процесс {executable} в текущем сеансе")
    return env


def closing_ssh(session):
    old = login(session)
    return old["Service"] == "sshd" and old["Type"] == "tty" and old["State"] == "closing"


def verify_session():
    session = os.environ["XDG_SESSION_ID"]
    data = login(session)
    if (data["Remote"] != "yes" or data["Service"] != "xrdp-sesman"
            or data["Type"] != "x11" or data["Active"] != "yes"
            or data["Display"].removesuffix(".0") != os.environ["DISPLAY"].removesuffix(".0")):
        raise RuntimeError("не подтверждён активный рабочий стол XRDP")
    pid = int(output("gdbus", "call", "--session", "--dest", "org.freedesktop.DBus",
                     "--object-path", "/org/freedesktop/DBus", "--method",
                     "org.freedesktop.DBus.GetConnectionUnixProcessID", "org.kde.KWin")
              .removeprefix("(uint32 ").removesuffix(",)"))
    if peer(pid, "/usr/bin/kwin_x11").get("XDG_SESSION_ID") != session:
        raise RuntimeError("KWin принадлежит другому сеансу")
    # Resolve IBus from this X server, never from a caller's cached address.
    address = output("ibus", "address").split(",", 1)[0]
    if not address.startswith("unix:path=/"):
        raise RuntimeError("не удалось подтвердить локальную шину IBus")
    with socket.socket(socket.AF_UNIX) as sock:
        sock.settimeout(2)
        sock.connect(address.removeprefix("unix:path="))
        bus_pid, _, _ = struct.unpack("3i", sock.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))
    bus_env = peer(bus_pid, "/usr/bin/ibus-daemon")
    sid = bus_env.get("XDG_SESSION_ID")
    if sid and sid != session and not closing_ssh(sid):
        raise RuntimeError("IBus принадлежит другому сеансу")
    return pid, bus_pid


def parent(pid):
    return int((PROC / str(pid) / "stat").read_text().rsplit(")", 1)[1].split()[1])


def installer_focused():
    """Only a foreground update in the terminal that owns the active window."""
    try:
        if not os.isatty(0) or os.tcgetpgrp(0) != os.getpgrp():
            return False
        window = output("xprop", "-root", "_NET_ACTIVE_WINDOW").split()[-1]
        pid = int(output("xprop", "-id", window, "_NET_WM_PID").split()[-1])
        current = os.getppid()
        while current > 1:
            if current == pid:
                return (same_desktop(process_environment(PROC / str(pid))) and
                        output("xprop", "-root", "_NET_ACTIVE_WINDOW").split()[-1] == window and
                        os.tcgetpgrp(0) == os.getpgrp())
            current = parent(current)
    except (OSError, ValueError, IndexError, subprocess.SubprocessError):
        pass
    return False


def direct_process(pid, name, ibus_pid):
    """Recognize startwm children and a stranded IBus child, never a foreign login."""
    proc = PROC / str(pid)
    env = peer(pid, Path.home() / ".local/lib/lay/bin" / name)
    args = (proc / "cmdline").read_bytes().rstrip(b"\0").split(b"\0")[1:]
    if args != ([b"--ibus", b"--managed"] if name == ENGINE else []):
        raise RuntimeError(f"неизвестный способ запуска {name}")
    sid = env.get("XDG_SESSION_ID", "")
    if sid == os.environ["XDG_SESSION_ID"] and same_profile(env):
        return
    if name == ENGINE and parent(pid) == ibus_pid and not env.get("LAY_CONFIG_PATH"):
        # A previous SSH repair may have left the dedicated IBus daemon
        # running under a closing tty login. Its child owns this exact bus.
        if closing_ssh(sid):
            return
    raise RuntimeError(f"другой профиль или сеанс {name}")


def snapshot(units, ibus_pid, *, require_idle=True):
    """Map each component to (pid, transient unit) or None, rejecting duplicates."""
    result = {}
    for unit, name in units.items():
        state = inspect_unit(unit, name)
        result[name] = (state[0], unit) if state else None
    for proc in PROC.iterdir():
        if not proc.name.isdecimal():
            continue
        try:
            if proc.stat().st_uid != os.getuid():
                continue
            name = Path(os.readlink(proc / "exe").removesuffix(" (deleted)")).name
            if name not in result or not same_desktop(process_environment(proc)):
                continue
        except (FileNotFoundError, ProcessLookupError, PermissionError):
            continue
        pid = int(proc.name)
        if result[name]:
            if result[name][0] != pid:
                raise RuntimeError(f"несколько экземпляров {name} в сеансе")
        else:
            direct_process(pid, name, ibus_pid)
            result[name] = (pid, None)
    if result[ENGINE] and not ime_ready(result[ENGINE][0], idle=require_idle,
                                       updater_focused=require_idle and installer_focused()):
        if require_idle:
            raise RuntimeError("IME занят вводом или не подтверждён его владелец. "
                               "Завершите ввод и повторите обновление в активном окне терминала.")
        raise RuntimeError("не подтверждён владелец IME в сеансе XRDP")
    return result


def stop(name, instance, ibus_pid):
    pid, unit = instance
    if unit:
        state = inspect_unit(unit, name)
        if not state or state[0] != pid:
            raise RuntimeError(f"служба {unit} изменилась")
        manager("stop", unit)
    else:
        fd = os.pidfd_open(pid)
        try:
            direct_process(pid, name, ibus_pid)
            events = select.poll()
            events.register(fd, select.POLLIN)
            signal.pidfd_send_signal(fd, signal.SIGTERM)
            if not events.poll(5000):
                raise RuntimeError(f"{name} не завершился")
        finally:
            os.close(fd)


def start(unit, name):
    keys = ("DISPLAY XAUTHORITY XDG_SESSION_TYPE XDG_SESSION_ID XDG_RUNTIME_DIR "
            "XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME XDG_STATE_HOME "
            "LAY_L2_MODEL_DIR LAY_L11_SOCKET "
            "XDG_CURRENT_DESKTOP KDE_SESSION_VERSION DBUS_SESSION_BUS_ADDRESS GTK_IM_MODULE "
            "QT_IM_MODULE XMODIFIERS IBUS_ENABLE_SYNC_MODE LAY_CONFIG_PATH DCONF_PROFILE").split()
    env = {key: os.environ[key] for key in keys if key in os.environ}
    unset = ["WAYLAND_DISPLAY", "IBUS_ADDRESS", *(key for key in keys if key not in env)]
    args = ["systemd-run", "--user", "--quiet", "--collect", "--unit=" + unit,
            "--service-type=exec", "--property=UnsetEnvironment=" + " ".join(unset),
            *("--setenv=" + k + "=" + v for k, v in env.items()),
            "--", str(Path.home() / ".local/bin" / name)]
    if name == ENGINE:
        args.extend(["--ibus", "--managed"])
    bus = f"unix:path=/run/user/{os.getuid()}/bus"
    subprocess.run(args, env=dict(os.environ, DBUS_SESSION_BUS_ADDRESS=bus), check=True, timeout=15)


def confirm(units):
    # A successful exec can still be followed by a startup failure.
    previous = None
    for _ in range(25):
        time.sleep(0.2)
        try:
            states = {name: inspect_unit(unit, name) for unit, name in units.items()}
        except UnitStarting:
            previous = None
            continue
        if all(state and state[1] for state in states.values()) and ime_ready(states[ENGINE][0], idle=False):
            if previous == states:
                return states
            previous = states
        else:
            previous = None
    raise RuntimeError("не удалось подтвердить загруженные файлы и владельца IME")


def prepare(stage):
    """Use the ordinary release installer and its model checks before stopping anything."""
    local = Path.home() / ".local"
    binaries = local / "lib/lay/bin"
    models = Path(os.environ.get("LAY_L2_MODEL_DIR") or local / "share/lay/nanda_wave/l2")
    subprocess.run([SCRIPTS / "install-release-binaries.sh"], check=True,
                   env=dict(os.environ, LAY_INSTALL_LIBEXEC_DIR=str(stage / "bin"),
                            LAY_INSTALL_BIN_DIR=str(stage / "links"), LAY_L2_MODEL_DIR=str(stage / "l2")))
    version = output(stage / "bin/lay", "--version")
    if not re.fullmatch(r"lay \d+\.\d+\.\d+", version):
        raise RuntimeError("не удалось подтвердить версию сборки")
    for name in (ENGINE, DAEMON):
        if output(stage / "bin" / name, "--version") != name + version[3:]:
            raise RuntimeError(f"версия {name} не совпадает с версией Lay")
    for link in (stage / "links").iterdir():
        if not link.is_symlink() or link.readlink() != stage / "bin" / link.name:
            raise RuntimeError(f"неожиданная ссылка {link.name}")
        link.unlink()
        link.symlink_to(binaries / link.name)
    files = []
    for directory, target in (("bin", binaries), ("links", local / "bin"), ("l2", models)):
        for path in sorted((stage / directory).rglob("*")):
            if path.is_dir():
                continue
            dest = target / path.relative_to(stage / directory)
            dest.parent.mkdir(parents=True, exist_ok=True)
            if not dest.is_symlink() and dest.exists() and not dest.is_file():
                raise RuntimeError(f"неожиданный тип файла {dest}")
            if path.is_symlink() and dest.is_symlink() and path.readlink() == dest.readlink():
                continue
            # A second login may already use the correct inode. Retire the
            # stale XRDP processes, but leave identical files in place.
            if (not path.is_symlink() and not dest.is_symlink() and dest.is_file()
                    and path.stat().st_mode == dest.stat().st_mode
                    and filecmp.cmp(path, dest, shallow=False)):
                continue
            if dest.parent.stat().st_dev != stage.stat().st_dev or dest.is_dir():
                raise RuntimeError(f"невозможна атомарная замена {dest}")
            files.append((path, dest))
    return files


def install_files(files, rollback):
    for path, dest in files:
        if dest.exists() or dest.is_symlink():
            backup = path.with_name("." + path.name + ".old")
            os.link(dest, backup, follow_symlinks=False)
            rollback.callback(os.replace, backup, dest)
        else:
            rollback.callback(dest.unlink, missing_ok=True)
        os.replace(path, dest)


def select_engine(engine):
    # The CLI can exit nonzero after IBus has already selected the engine.
    subprocess.run(["ibus", "engine", engine], timeout=7, check=False)
    for _ in range(20):
        if output("ibus", "engine") == engine:
            return
        time.sleep(0.1)
    raise RuntimeError(f"IBus не подтвердил выбор {engine}")


def stop_replacement(unit, name):
    for attempt in range(25):
        try:
            state = inspect_unit(unit, name)
        except UnitStarting:
            if attempt == 24:
                raise
            time.sleep(0.2)
            continue
        if state and state[1]:
            manager("stop", unit)
        return


def activate(units, files, *, model_change=None):
    window_manager, bus = verify_session()

    def restore(action, *args):
        if verify_session() == (window_manager, bus):
            action(*args)

    before = snapshot(units, bus)
    original = output("ibus", "engine")
    if not original:
        raise RuntimeError("не удалось определить текущий движок IBus")
    if (verify_session() != (window_manager, bus) or before != snapshot(units, bus)
            or original != output("ibus", "engine")):
        raise RuntimeError("сеанс изменился во время проверки")

    # Unwind new processes and files first, then the model, then previous services.
    with replay_repeat(), ExitStack() as restart:
        if before[ENGINE] and original in HANDOFF:
            restart.callback(restore, select_engine, original)
            select_engine(HANDOFF[original])
        for unit, name in units.items():
            if before[name]:
                stop(name, before[name], bus)
                restart.callback(restore, start, unit, name)
        with (model_change or nullcontext()), ExitStack() as rollback:
            install_files(files, rollback)
            for unit, name in reversed(units.items()):
                start(unit, name)
                rollback.callback(stop_replacement, unit, name)
            confirm(units)
            if verify_session() != (window_manager, bus):
                raise RuntimeError("сеанс XRDP изменился перед восстановлением IBus")
            if output("ibus", "engine") != original:
                select_engine(original)
            confirmed = confirm(units)
            if verify_session() != (window_manager, bus):
                raise RuntimeError("сеанс XRDP изменился при запуске служб")
            if confirmed != {name: inspect_unit(unit, name) for unit, name in units.items()}:
                raise RuntimeError("состав служб XRDP изменился при проверке")
            rollback.pop_all()
        restart.pop_all()


@contextmanager
def locked_file(path):
    fd = os.open(path, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW | os.O_NONBLOCK, 0o600)
    with os.fdopen(fd, "r+", encoding="ascii") as lock:
        info = os.fstat(fd)
        if not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid() or info.st_nlink != 1:
            raise RuntimeError("не удалось подтвердить файл блокировки Lay в XRDP")
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield lock


def passive_recovery_ime(pid):
    dbus = "org.freedesktop.DBus"
    ime = "io.github.radislabus_star.LayIme"
    ime_path = "/io/github/radislabus_star/LayIme"

    def request(dest, path, method, *args):
        return output("gdbus", "call", "--session", "--timeout", "1", "--dest", dest,
                      "--object-path", path, "--method", method, *args)

    def registry(method, name):
        return request(dbus, "/org/freedesktop/DBus", f"{dbus}.{method}", name)

    # Pin the unique bus owner while reading its text state. A passive daemon
    # buffer without owned text can stay in place while the daemon is absent.
    try:
        owner_reply = registry("GetNameOwner", ime)
        owner = re.fullmatch(r"\('(:[a-zA-Z0-9_.-]+)',\)", owner_reply)
        if not owner or registry("GetConnectionUnixProcessID", owner[1]) != f"(uint32 {pid},)":
            return False
        return (request(owner[1], ime_path, f"{ime}.InputState") in
                ("('passive:no-focus',)", "('passive:daemon-word-buffer',)")
                and request(owner[1], ime_path, f"{ime}.OwnsActiveText") == "(false,)"
                and registry("GetNameOwner", ime) == owner_reply)
    except (OSError, subprocess.SubprocessError):
        return False


def recover_daemon(daemon, ime):
    units = {daemon: DAEMON, ime: ENGINE}
    if units != session_units():
        raise RuntimeError("служба Lay относится к другому сеансу")
    os.environ.pop("IBUS_ADDRESS", None)
    desktop = verify_session()
    ibus_pid = desktop[1]
    installed_ime = inspect_unit(ime, ENGINE)
    if not installed_ime or not installed_ime[1]:
        raise RuntimeError("не подтверждён установленный IME в сеансе XRDP")
    expected = {DAEMON: None, ENGINE: (installed_ime[0], ime)}
    if snapshot(units, ibus_pid, require_idle=False) != expected:
        raise RuntimeError("отсутствие демона XRDP не подтверждено")
    if (verify_session() != desktop or snapshot(units, ibus_pid, require_idle=False) != expected
            or inspect_unit(ime, ENGINE) != installed_ime):
        raise RuntimeError("сеанс XRDP или владелец IME изменился перед запуском")
    if not passive_recovery_ime(installed_ime[0]):
        raise RuntimeError("не подтверждён пассивный IME без принадлежащего ему текста")

    start(daemon, DAEMON)
    installed_daemon = inspect_unit(daemon, DAEMON)
    if not installed_daemon or not installed_daemon[1]:
        raise RuntimeError("не подтверждён запуск демона XRDP из установленного файла")
    expected[DAEMON] = (installed_daemon[0], daemon)

    def undo_created_daemon():
        if verify_session() == desktop and inspect_unit(daemon, DAEMON) == installed_daemon:
            stop(DAEMON, expected[DAEMON], ibus_pid)

    with ExitStack() as rollback:
        rollback.callback(undo_created_daemon)
        if (verify_session() != desktop or snapshot(units, ibus_pid, require_idle=False) != expected
                or inspect_unit(ime, ENGINE) != installed_ime):
            raise RuntimeError("сеанс XRDP или владелец IME изменился при запуске демона")
        rollback.pop_all()


def start_limit(unit):
    # Read the typed systemd values, independent of systemctl's time formatting.
    escaped = re.sub(r"[^a-zA-Z0-9]", lambda match: f"_{ord(match[0]):02x}", unit)
    bus = f"unix:path=/run/user/{os.getuid()}/bus"
    limits = subprocess.check_output(
        ["busctl", "--user", "--timeout=2s", "get-property", "org.freedesktop.systemd1",
         f"/org/freedesktop/systemd1/unit/{escaped}", "org.freedesktop.systemd1.Unit",
         "StartLimitIntervalUSec", "StartLimitBurst"],
        env=dict(os.environ, DBUS_SESSION_BUS_ADDRESS=bus), timeout=3, text=True)
    match = re.fullmatch(r"t ([0-9]+)\nu ([0-9]+)\n?", limits)
    if not match:
        raise RuntimeError("не удалось подтвердить предел запуска службы XRDP")
    return int(match[1]), int(match[2])


def restart_daemon(unit, record):
    before = inspect_unit(unit, DAEMON)
    if not before:
        raise RuntimeError("не подтверждена активная временная служба демона XRDP")

    interval, burst = start_limit(unit)
    window = max(10_000_000, interval)
    now = time.monotonic_ns() // 1000
    previous = record.read(65)
    if previous and not re.fullmatch(r"(?:[0-9]{1,20}\n){1,2}", previous):
        raise RuntimeError("не подтверждена запись о перезапусках демона XRDP")
    attempts = [int(value) for value in previous.splitlines()]
    if any(timestamp > now for timestamp in attempts):
        raise RuntimeError("не подтверждено время предыдущего перезапуска демона XRDP")
    attempts = [timestamp for timestamp in attempts if now - timestamp <= window]

    # Leave room for the original login start. Reserve the attempt before
    # issuing the request so interruption or a systemctl error still counts.
    if interval and burst:
        allowed = min(2, max(1, burst - 1))
    else:
        allowed = 2
    too_soon = len(attempts) >= allowed
    if burst == 1 and interval:
        started = int(manager("show", unit, "--property=InactiveExitTimestampMonotonic", "--value"))
        too_soon = too_soon or started <= 0 or now - started <= interval
    if too_soon:
        raise RuntimeError("Перезапуски демона XRDP запрошены слишком часто. Повторите позже.")
    record.seek(0)
    record.writelines(f"{timestamp}\n" for timestamp in (*attempts, now))
    record.truncate()
    record.flush()
    manager("try-restart", unit)
    after = inspect_unit(unit, DAEMON)
    if not after or after[0] == before[0] or not after[1]:
        raise RuntimeError("не подтверждён новый процесс демона XRDP из установленного файла")


def control_daemon(action, unit):
    daemon, ime = session_units()
    if unit != daemon:
        raise RuntimeError("служба Lay относится к другому сеансу")
    runtime = Path(os.environ["XDG_RUNTIME_DIR"])
    info = runtime.stat(follow_symlinks=False)
    if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o077:
        raise RuntimeError("не подтверждён каталог сеанса XRDP")
    install_lock = Path.home() / ".local/lib/lay/.xrdp-install.lock"
    with locked_file(runtime / f".lay-control-{daemon}") as record, locked_file(install_lock):
        if action == "--recover-daemon":
            recover_daemon(daemon, ime)
        else:
            restart_daemon(daemon, record)


def replace_session(units, *, install, model_change=None):
    os.environ.pop("IBUS_ADDRESS", None)
    root = Path.home() / ".local/lib/lay"
    root.mkdir(parents=True, exist_ok=True)
    with locked_file(root / ".xrdp-install.lock"):
        staging = tempfile.TemporaryDirectory(prefix=".install-", dir=root) if install else nullcontext()
        with staging as directory:
            files = prepare(Path(directory)) if install else []
            activate(units, files, model_change=model_change)
    print("✓ демон и IME Lay запущены из установленных файлов в текущем сеансе XRDP")
    return True


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] not in ("--restart-daemon", "--recover-daemon"):
        sys.exit("usage: lay_xrdp_install.py {--restart-daemon|--recover-daemon} unit")
    try:
        control_daemon(sys.argv[1], sys.argv[2])
    except (OSError, ValueError, KeyError, ImportError, RuntimeError, subprocess.SubprocessError) as error:
        print(f"Операция с демоном XRDP отложена. {error}", file=sys.stderr)
        sys.exit(75)
