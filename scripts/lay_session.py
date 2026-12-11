"""Identify the current desktop when one user has multiple graphical sessions."""

import os
from pathlib import Path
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


def session_engines(action, candidates):
    for value in candidates:
        pid = int(value)
        if pid <= 1:
            continue
        process = Path("/proc") / value
        try:
            descriptor = os.pidfd_open(pid)
            try:
                executable = os.readlink(process / "exe").removesuffix(" (deleted)")
                if (process.stat().st_uid != os.getuid()
                        or Path(executable).name != "lay-ibus-engine"
                        or not same_desktop(process_environment(process))):
                    continue
                if action == "stop":
                    signal.pidfd_send_signal(descriptor, signal.SIGTERM)
                else:
                    print(pid)
            finally:
                os.close(descriptor)
        except (FileNotFoundError, ProcessLookupError, PermissionError):
            continue


if __name__ == "__main__":
    session_engines(sys.argv[1], sys.argv[2:])
