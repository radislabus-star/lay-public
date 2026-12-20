"""Refresh only the verified Lay pair on a dedicated Plasma/XRDP display."""

from contextlib import contextmanager, nullcontext
import os
from pathlib import Path
import re
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from lay_session import process_environment, same_desktop, same_profile
sys.path.pop(0)

PROC = Path("/proc")
COMPONENTS = (("daemon", "lay-daemon"), ("ime", "lay-ibus-engine"))


def manager(*args):
    env = dict(os.environ, DBUS_SESSION_BUS_ADDRESS=f"unix:path=/run/user/{os.getuid()}/bus")
    return subprocess.check_output(["systemctl", "--user", *args], env=env, text=True, timeout=15)


class UnitStarting(RuntimeError):
    """A verified transient unit is still moving to its running state."""


class IncompletePair(RuntimeError):
    """Installing a missing unit requires independent login and bus checks."""


def inspect_unit(unit, name):
    lines = manager("show", unit, "--property=Id,Transient,MainPID,ActiveState,SubState,LoadState")
    data = dict(line.split("=", 1) for line in lines.splitlines())
    if data.get("LoadState") == "not-found":
        return None
    if (data.get("Id") == unit and data.get("Transient") == "yes"
            and data.get("LoadState") == "loaded" and data.get("ActiveState") == "activating"):
        raise UnitStarting(f"служба {unit} ещё запускается")
    if (data.get("Id") != unit or data.get("Transient") != "yes"
            or data.get("LoadState") != "loaded" or data.get("ActiveState") != "active"
            or data.get("SubState") != "running" or int(data["MainPID"]) <= 1):
        raise RuntimeError(f"не подтверждена активная служба {unit}")
    process = PROC / data["MainPID"]
    link = process / "exe"
    expected = (Path.home() / ".local/bin" / name).resolve(strict=True)
    env = process_environment(process)
    if (process.stat().st_uid != os.getuid() or not same_desktop(env)
            or env.get("XDG_SESSION_ID") != os.environ["XDG_SESSION_ID"]
            or not any(row.startswith("0::/") and row.endswith("/" + unit)
                       for row in (process / "cgroup").read_text().splitlines())
            or os.readlink(link).removesuffix(" (deleted)") != str(expected)):
        raise RuntimeError(f"служба {unit} не принадлежит этому сеансу Lay")
    if not same_profile(env):
        raise RuntimeError(f"служба {unit} использует другой профиль Lay")
    return int(data["MainPID"]), link.samefile(expected)


def ime_ready(pid, *, idle, updater_focused=False):
    from gi.repository import Gio, GLib

    dbus = "org.freedesktop.DBus"
    ime = "io.github.radislabus_star.LayIme"

    def request(dest, path, interface, method, name=None):
        args = GLib.Variant("(s)", (name,)) if name else None
        return bus.call_sync(dest, path, interface, method, args, None,
                             Gio.DBusCallFlags.NO_AUTO_START, 1000, None).unpack()[0]

    def registry(method, name):
        return request(dbus, "/org/freedesktop/DBus", dbus, method, name)

    try:
        bus = Gio.bus_get_sync(Gio.BusType.SESSION)
        owner = registry("GetNameOwner", ime)
        if registry("GetConnectionUnixProcessID", owner) != pid:
            return False
        if idle:
            path = "/io/github/radislabus_star/LayIme"
            # A passive buffer can still be an unfinished word in a user's
            # editor. Only the focused installer terminal can be exempt.
            state = request(owner, path, ime, "InputState")
            if state != "passive:no-focus" and not (
                    updater_focused and state == "passive:daemon-word-buffer"):
                return False
            if request(owner, path, ime, "OwnsActiveText") is not False:
                return False
        return registry("GetNameOwner", ime) == owner
    except GLib.Error:
        return False


def session_units():
    session = os.environ.get("XDG_SESSION_ID", "")
    if (os.environ.get("WAYLAND_DISPLAY") or os.environ.get("XDG_SESSION_TYPE", "x11") != "x11"
            or not re.fullmatch(r":[0-9]+(?:\.0)?", os.environ.get("DISPLAY", ""))):
        raise RuntimeError("противоречивые параметры X11 для XRDP")
    if not re.fullmatch(r"[a-zA-Z0-9_]{1,48}", session):
        raise RuntimeError("не удалось определить сеанс XRDP")
    return {f"lay-xrdp-{session}-{role}.service": name for role, name in COMPONENTS}


@contextmanager
def preserve_engine(require_idle):
    """Keep the original XRDP language selected when its IME leaves the bus."""
    from lay_xrdp_install import HANDOFF, output, select_engine, verify_session

    os.environ.pop("IBUS_ADDRESS", None)
    session = verify_session()
    original = output("ibus", "engine")
    if not original or verify_session() != session or output("ibus", "engine") != original:
        raise RuntimeError("сеанс или движок IBus изменился перед обновлением")
    temporary = HANDOFF.get(original)
    require_idle()
    try:
        if temporary:
            select_engine(temporary)
        if verify_session() != session or output("ibus", "engine") != (temporary or original):
            raise RuntimeError("сеанс или движок IBus изменился перед перезапуском")
        yield temporary is not None
    finally:
        if verify_session() != session:
            raise RuntimeError("сеанс XRDP изменился при восстановлении IBus")
        selected = output("ibus", "engine")
        if temporary and selected == temporary:
            select_engine(original)
        elif selected != original:
            raise RuntimeError("движок IBus изменился во время обновления")
    if verify_session() != session or output("ibus", "engine") != original:
        raise RuntimeError("не удалось подтвердить исходный движок IBus")


def refresh():
    units = session_units()

    def snapshot():
        return {unit: inspect_unit(unit, name) for unit, name in units.items()}

    before = snapshot()
    if None in before.values():
        raise IncompletePair("неполная пара служб Lay для XRDP")
    ime = next(unit for unit, name in units.items() if name == "lay-ibus-engine")
    stale = [unit for unit, (_, current) in before.items() if not current]
    if not stale:
        if not ime_ready(before[ime][0], idle=False) or snapshot() != before:
            raise RuntimeError("не подтверждён владелец IME в сеансе XRDP")
        return True

    def require_idle():
        if snapshot() != before:
            raise RuntimeError("сеанс изменился перед перезапуском")
        if ime_ready(before[ime][0], idle=True):
            return
        from lay_xrdp_install import installer_focused
        if not installer_focused() or not ime_ready(before[ime][0], idle=True, updater_focused=True):
            raise RuntimeError("сеанс изменился или IME занят вводом")

    require_idle()
    transfer = preserve_engine(require_idle) if ime in stale else nullcontext(False)
    with transfer as handed_off:
        # InputState needs the active field. Once XKB has taken over, only
        # the same units and the unique owner can be checked on the old IME.
        if handed_off:
            if snapshot() != before or not ime_ready(before[ime][0], idle=False):
                raise RuntimeError("сменился владелец IME после передачи ввода")
        else:
            require_idle()
        # try-restart never starts an already stopped component.
        manager("try-restart", *stale)
        for _ in range(25):
            time.sleep(0.2)
            try:
                after = snapshot()
                if (all(state and state[1] for state in after.values())
                        and ime_ready(after[ime][0], idle=False) and snapshot() == after):
                    break
            except UnitStarting:
                continue
        else:
            raise RuntimeError("не удалось подтвердить загруженные файлы и владельца IME")
    if snapshot() != after or not ime_ready(after[ime][0], idle=False):
        raise RuntimeError("состав служб XRDP изменился после восстановления")
    return True


def run(*, install, existing_only=False, repair_v90=None):
    if existing_only:
        return refresh()
    if not install:
        try:
            return refresh()
        except IncompletePair:
            pass
    from lay_xrdp_install import replace_session
    if repair_v90:
        from lay_l2_repair import repair
        return replace_session(session_units(), install=True, model_change=repair(*repair_v90))
    return replace_session(session_units(), install=install)


if __name__ == "__main__":
    try:
        if sys.argv[1:3] == ["--install", "--repair-v90"] and len(sys.argv) == 6:
            run(install=True, repair_v90=sys.argv[3:])
        elif sys.argv[1:] in ([], ["--install"], ["--existing"]):
            run(install=sys.argv[1:] == ["--install"], existing_only=sys.argv[1:] == ["--existing"])
        else:
            raise SystemExit("usage: lay_xrdp_refresh.py [--install [--repair-v90 model pin recovery-pin] | --existing]")
    except (OSError, ValueError, KeyError, ImportError, RuntimeError, subprocess.SubprocessError) as error:
        print(f"Обновление Lay в сеансе XRDP отложено. {error}", file=sys.stderr)
        sys.exit(75)

