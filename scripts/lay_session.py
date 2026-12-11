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
                if not same_desktop(process_environment(process)):
                    continue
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
        except (FileNotFoundError, ProcessLookupError, PermissionError):
            continue


if __name__ == "__main__":
    session_processes(sys.argv[1], sys.argv[2:])
