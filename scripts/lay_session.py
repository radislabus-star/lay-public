"""Identify the current desktop when one user has multiple graphical sessions."""

import os
from pathlib import Path
import select
import signal
import sys


def same_desktop(peer):
    current = os.environ
    for key in ("WAYLAND_DISPLAY", "DISPLAY"):
        selected = current.get(key)
        remote = peer.get(key)
        if selected or remote:
            if key == "DISPLAY":
                selected = (selected or "").removesuffix(".0")
                remote = (remote or "").removesuffix(".0")
            if not selected or selected != remote:
                return False
            break
    else:
        return False
    bus = current.get("DBUS_SESSION_BUS_ADDRESS")
    return bool(bus and bus.split(",guid=", 1)[0] == peer.get(
        "DBUS_SESSION_BUS_ADDRESS", "").split(",guid=", 1)[0])


def process_environment(process):
    return dict(item.split("=", 1) for item in
                (process / "environ").read_text(errors="surrogateescape").split("\0")
                if "=" in item)


def matches_tray(process, executable):
    if not Path(executable).name.startswith("python3"):
        return False
    command = (process / "cmdline").read_bytes().rstrip(b"\0").split(b"\0")
    if len(command) != 2 or not command[1].startswith(b"/"):
        return False
    launcher = Path.home() / ".local/bin/lay-kde-tray"
    return Path(os.fsdecode(command[1])).resolve(strict=True) == launcher.resolve(strict=True)


def session_processes(action, candidates):
    for value in candidates:
        pid = int(value)
        if pid <= 1:
            continue
        process = Path("/proc") / value
        try:
            descriptor = os.pidfd_open(pid)
            try:
                executable = os.readlink(process / "exe").removesuffix(" (deleted)")
                if process.stat().st_uid != os.getuid():
                    continue
                if action == "stop-tray":
                    if not matches_tray(process, executable):
                        continue
                elif Path(executable).name != "lay-ibus-engine":
                    continue
                peer = process_environment(process)
                if not same_desktop(peer):
                    continue
                if not same_profile(peer):
                    # An occupied endpoint is not a stopped service. Never
                    # return its PID to systemctl or replace the other tray.
                    sys.exit("В этом сеансе уже работает другой профиль Lay.")
                if action == "stop-tray":
                    events = select.poll()
                    events.register(descriptor, select.POLLIN)
                    signal.pidfd_send_signal(descriptor, signal.SIGTERM)
                    if not events.poll(5000):
                        sys.exit("Трей Lay не завершился за 5 секунд. Новый экземпляр не запущен.")
                elif action == "stop":
                    signal.pidfd_send_signal(descriptor, signal.SIGTERM)
                else:
                    print(pid)
            finally:
                os.close(descriptor)
        except (FileNotFoundError, ProcessLookupError):
            continue
        except PermissionError:
            sys.exit("Нет доступа к процессу Lay. Невозможно подтвердить состояние сеанса.")


def same_profile(peer):
    """Match the runtime's selected config without following a peer-supplied path."""
    def selected(env):
        return env.get("LAY_CONFIG_PATH", os.path.join(env.get("HOME", ""), ".config/lay/config.json"))

    return selected(os.environ) == selected(peer)


def loaded_files(proc, installed):
    """Report file identity on this desktop. Never signal or execute a candidate."""
    result = {"lay-daemon": [], "lay-ibus-engine": []}
    uid = os.getuid()
    for process in proc.iterdir():
        if not process.name.isdecimal():
            continue
        try:
            if process.stat().st_uid != uid:
                continue
            name = (process / "comm").read_bytes().rstrip(b"\n").decode("ascii", "replace")
            if name not in result:
                continue
            link = process / "exe"
            executable = os.readlink(link).removesuffix(" (deleted)")
            peer = process_environment(process)
            if Path(executable).name != name or not same_desktop(peer):
                continue
            try:
                match = link.samefile(installed / name)
            except FileNotFoundError:
                if link.exists():
                    result[name].append("установленный файл не найден")
                continue
            state = "установленный файл" if match else "другой файл"
            if not same_profile(peer):
                state += ", другой профиль"
            result[name].append(state)
        except (FileNotFoundError, ProcessLookupError):
            continue
    return result


if __name__ == "__main__" and sys.argv[1:] == ["loaded-files"]:
    files = loaded_files(Path("/proc"), Path.home() / ".local/bin")
    for component, states in files.items():
        print(component, "—", ", ".join(sorted(states)) or "не обнаружен в сеансе")
elif __name__ == "__main__":
    session_processes(sys.argv[1], sys.argv[2:])
