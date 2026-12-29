"""Verify installed files and service identity on an ordinary Lay desktop."""

import hashlib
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

# Identification is the recovery entry point even if lay_session.py is missing.
if __name__ != "__main__" or sys.argv[1:] != ["identify"]:
    from lay_session import loaded_files, process_environment, same_desktop, same_profile

LOCAL = Path.home() / ".local"
BIN = LOCAL / "lib/lay/bin"
PROC = Path("/proc")
CGROUP = Path("/sys/fs/cgroup")
ENGINE = "lay-ibus-engine"
SERVER = "lay-l1.1-serve"
UNITS = {"lay-daemon": "lay-daemon.service", "lay-nanda-wave-train": "lay-l3-online.service"}
NAMES = {"lay", ENGINE, SERVER, *UNITS, "lay-nanda-wave-eval", "lay-test-input",
         "lay-ngram-corpus", "lay-memory-report", "lay-l1.1-restore"}
LAYOUTS = {"lay-ime-us", "lay-ime-ru"}


def output(*args):
    return subprocess.check_output(args, timeout=12, text=True).strip()


def require(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def digest_of(binary, *, executable=True):
    require(binary.is_file() and not binary.is_symlink()
            and (not executable or os.access(binary, os.X_OK)),
            f"повреждён файл {binary.name}")
    actual = hashlib.sha256()
    with binary.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            actual.update(block)
    return actual.hexdigest()


def identify():
    # A missing CLI must not make its own repair impossible. Never run a
    # known-damaged executable to determine whether a downgrade is allowed.
    manifests = [manifest.read_text().splitlines()
                 for manifest in (BIN / ".release-sha256", BIN / ".next-release-sha256")
                 if manifest.is_file() and not manifest.is_symlink()]
    require(manifests, "нет списка контрольных сумм")

    def version_of(name):
        executable = BIN / name
        digest = digest_of(executable)
        require(any([line.partition("  ")[0] for line in lines if line.partition("  ")[2] == name]
                    == [digest] for lines in manifests), f"не подтверждён файл {name}")
        label, _, version = output(executable, "--version").partition(" ")
        require(label == name and re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version),
                f"не подтверждена версия {name}")
        return version

    try:
        return version_of("lay")
    except (RuntimeError, OSError, subprocess.SubprocessError):
        daemon = version_of("lay-daemon")
        require(daemon == version_of(ENGINE), "невозможно определить версию без команды lay")
        print("Повреждена команда lay. Версию подтвердили демон и IME.", file=sys.stderr)
        return daemon


def verify_files(version):
    require(not os.path.lexists(BIN / ".next-release-sha256"), "незавершённая замена файлов Lay")
    manifest = BIN / ".release-sha256"
    require(manifest.is_file() and not manifest.is_symlink(), "нет списка контрольных сумм")
    missing = NAMES.copy()
    for line in manifest.read_text().splitlines():
        digest, _, name = line.partition("  ")
        require(name in missing and re.fullmatch("[0-9a-f]{64}", digest),
                "некорректный список файлов Lay")
        missing.remove(name)
        binary = BIN / name
        link = LOCAL / "bin" / name
        require(link.is_symlink() and link.readlink() == binary, f"повреждена ссылка {name}")
        require(digest_of(binary) == digest, f"контрольная сумма {name} не совпадает")
    require(not missing, "неполный комплект Lay")
    for name in ("lay", "lay-daemon", ENGINE):
        require(output(BIN / name, "--version") == f"{name} {version}",
                f"версия {name} отличается от {version}")


def verify_assets():
    lib = BIN.parent
    helpers = {"verify/lay_session.py", "verify/lay-runtime-control.sh", "verify/lay_update_runtime.py",
               "verify/compat/lay_xrdp_refresh.py", "update.sh"}
    model_dir = Path(os.environ.get("LAY_L2_MODEL_DIR") or LOCAL / "share/lay/nanda_wave/l2")
    for folder, manifest, expected in (
            (lib, lib / ".release-helpers-sha256", helpers),
            (model_dir, BIN / ".release-l2-sha256", None)):
        require(manifest.is_file() and not manifest.is_symlink(), f"нет списка {manifest.name}")
        names = set()
        for line in manifest.read_text().splitlines():
            digest, _, name = line.partition("  ")
            allowed = name in expected if expected else re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*", name)
            require(allowed and name not in names and re.fullmatch("[0-9a-f]{64}", digest),
                    f"повреждён список {manifest.name}")
            names.add(name)
            require(digest_of(folder / name, executable=name == "update.sh") == digest,
                    f"контрольная сумма {name} не совпадает")
        if expected:
            require(names == expected, "неполный комплект обновлятора")
        else:
            require(len(names) == (1 if os.environ.get("LAY_SKIP_EXACT_V13_SIDECAR") == "1" else 2),
                    "неполный комплект L2")
    link = LOCAL / "bin/lay-update"
    require(link.is_symlink() and link.readlink() == lib / "update.sh", "повреждена ссылка lay-update")


def loaded(pid, name):
    """Only this user's canonical path, desktop and profile authorize recovery."""
    process = PROC / str(pid)
    link = process / "exe"
    expected = BIN / name
    require(pid > 1 and process.stat().st_uid == os.getuid()
            and os.readlink(link).removesuffix(" (deleted)") == str(expected),
            f"не подтверждён процесс {name} ({pid})")
    peer = process_environment(process)
    require(same_desktop(peer) and same_profile(peer), f"{name} из другого сеанса или профиля")
    return link.samefile(expected)


def unit_pid(unit):
    data = dict(line.split("=", 1) for line in output(
        "systemctl", "--user", "show", unit,
        "--property=Id,LoadState,MainPID,ActiveState").splitlines())
    if data["ActiveState"] == "inactive" and data["MainPID"] == "0":
        require(data.get("Id") == unit and data.get("LoadState") in {"loaded", "masked"},
                f"не удалось загрузить {unit}")
        return None
    require(data["Id"] == unit and data["LoadState"] == "loaded"
            and data["ActiveState"] == "active", f"служба {unit} не готова")
    pid = int(data["MainPID"])
    require(pid > 1 and any(line.endswith("/" + unit)
                            for line in (PROC / str(pid) / "cgroup").read_text().splitlines()),
            f"не подтверждена служба {unit}")
    return pid


def server_pid():
    # Keep the lookup order of default_l11_socket_path, including private profiles.
    if "LAY_L11_SOCKET" in os.environ:
        path = Path(os.environ["LAY_L11_SOCKET"])
    elif "XDG_RUNTIME_DIR" in os.environ:
        path = Path(os.environ["XDG_RUNTIME_DIR"]) / "lay-l11.sock"
    else:
        suffix = os.environ.get("UID", os.environ.get("USER", "default"))
        path = Path(os.environ.get("TMPDIR", "/tmp")) / f"lay-l11.sock-{suffix}"
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as peer:
        peer.settimeout(2)
        try:
            peer.connect(str(path))
        except (FileNotFoundError, ConnectionRefusedError):
            return None  # The dictionary service starts on demand.
        pid, uid, _ = struct.unpack("3i", peer.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))
        require(uid == os.getuid() and pid > 1, "не подтверждён владелец сокета L1.1")
        return pid


def engine_pid(*, idle=False):
    from gi.repository import Gio, GLib
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    registry = "org.freedesktop.DBus"
    ime = "io.github.radislabus_star.LayIme"

    def ask(method, key):
        return bus.call_sync(registry, "/org/freedesktop/DBus", registry, method,
                             GLib.Variant("(s)", (key,)), None,
                             Gio.DBusCallFlags.NO_AUTO_START, 1500, None).unpack()[0]

    if not ask("NameHasOwner", ime):
        return None
    owner = ask("GetNameOwner", ime)
    pid = ask("GetConnectionUnixProcessID", owner)
    if idle:
        owns = bus.call_sync(owner, "/io/github/radislabus_star/LayIme", ime, "OwnsActiveText",
                             None, None, Gio.DBusCallFlags.NO_AUTO_START, 1500, None).unpack()[0]
        require(owns is False, "завершите ввод перед заменой IME")
    require(ask("GetNameOwner", ime) == owner, "во время проверки сменился IME")
    return pid


def engine():
    return output("ibus", "engine")


def switch(layout, *, fallback=False):
    # Reuse the runtime controller's language mapping and readback. Do not
    # activate the desktop source again or restart IBus.
    script = 'source "$1"; layout="$2"; '
    if fallback:
        script += 'layout="$(xkb_fallback_for_lay_ime "$layout")"; '
    return output("bash", "-ec", script + 'sync_ibus_engine "$layout"; echo "$layout"',
                  "lay-update", Path(__file__).with_name("lay-runtime-control.sh"), layout)


def retire(pid, name, still_owned):
    """Escalate only against the pinned stale reader, never a service group."""
    fd = os.pidfd_open(pid)
    try:
        dead = select.poll()
        dead.register(fd, select.POLLIN)
        for action in (signal.SIGTERM, signal.SIGKILL):
            if dead.poll(0):
                return
            require(still_owned() and not loaded(pid, name), f"владелец {name} изменился")
            signal.pidfd_send_signal(fd, action)
            if dead.poll(2500):
                return
        raise RuntimeError(f"не удалось завершить {name} ({pid})")
    finally:
        os.close(fd)


def refresh_engine(pid, previous, record=None):
    require(engine_pid(idle=True) == pid and engine() == previous, "сменился активный IME")
    handoff = previous in LAYOUTS
    safe = None
    try:
        if handoff and record is not None:
            begin_transfer(record, previous)
        safe = switch(previous, fallback=True) if handoff else previous
        require(safe and safe not in LAYOUTS and engine() == safe, "IBus не подтвердил передачу ввода")
        if engine_pid() == pid:
            # OwnsActiveText requires the active field's admission token.
            # We checked it immediately before handoff. Once XKB owns the
            # field, recheck the selected engine and unique bus owner only.
            retire(pid, ENGINE, lambda: engine() == safe and engine_pid() == pid)
    finally:
        # A concurrent user switch to another IME is not ours to undo.
        if handoff and safe:
            if engine() == safe:
                switch(previous)
            # A confirmed switch or a different user selection ends this
            # transfer even when retiring the old process raised an error.
            if record is not None and (observed := engine()) and observed != safe:
                record.unlink(missing_ok=True)
        elif handoff and record is not None and engine() == previous:
            # The attempted handoff failed before IBus left the original engine.
            record.unlink(missing_ok=True)
    for _ in range(40):
        current = engine_pid()
        if engine() == previous and (current is None and not handoff
                                     or current is not None and loaded(current, ENGINE)):
            return
        time.sleep(0.1)
    raise RuntimeError("IBus не подтвердил новый IME и исходную раскладку")


def refresh_unit(name, old):
    unit = UNITS[name]
    current = unit_pid(unit)
    if current and loaded(current, name):
        return  # Restarting the daemon may also have refreshed its dependent.
    require(current == old, f"сменился процесс {unit}")
    if name == "lay-nanda-wave-train":
        require(unit_pid(UNITS["lay-daemon"]), "L3 не должен запускать остановленный демон")
    for operation in ("try-restart", "restart"):
        try:
            output("systemctl", "--user", operation, unit)
        except subprocess.CalledProcessError:
            if operation == "restart":
                raise
        # Type=simple can return during execve, while /proc/PID/exe is
        # temporarily unreadable. Retry observation only, never restart a
        # replacement PID or a unit that has been stopped in the meantime.
        for attempt in range(20):
            try:
                current = unit_pid(unit)
                require(current, f"служба {unit} остановлена")
                if loaded(current, name):
                    return
                require(current == old, f"служба {unit} запустила другой файл")
                break
            except (FileNotFoundError, PermissionError, ProcessLookupError):
                if attempt == 19:
                    raise
                time.sleep(0.1)
    raise RuntimeError(f"служба {unit} продолжает использовать прежний файл")


def snapshot():
    processes = {name: unit_pid(unit) for name, unit in UNITS.items()}
    processes[ENGINE] = engine_pid()
    processes[SERVER] = server_pid()
    desktop = os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY")
    layout = engine() if processes[ENGINE] or desktop else None
    require(layout not in LAYOUTS or processes[ENGINE], "выбранный IME не подтвердил запуск")
    for name, states in loaded_files(PROC, BIN).items():
        # A second process may be a separate profile. Never stop it or infer
        # ownership from its name alone.
        require(len(states) <= int(bool(processes[name])), f"неоднозначный владелец {name} в сеансе")
    return {key: (pid, loaded(pid, key)) for key, pid in processes.items() if pid}, layout


def transfer_record():
    # Never carry a pending language restore into a different login or profile.
    identity = "\0".join(os.environ.get(key, "") for key in
                         ("XDG_SESSION_ID", "WAYLAND_DISPLAY", "DISPLAY",
                          "DBUS_SESSION_BUS_ADDRESS", "LAY_CONFIG_PATH"))
    key = hashlib.sha256(os.fsencode(identity)).hexdigest()
    return Path(os.environ.get("XDG_RUNTIME_DIR", Path.home())) / f".lay-ime-transfer-{key}"


def begin_transfer(record, previous):
    with tempfile.NamedTemporaryFile(dir=record.parent, mode="w", delete=False) as pending:
        pending.write(previous)
    os.replace(pending.name, record)


def verify_runtime(repair):
    before, layout = snapshot()
    record = transfer_record()
    if os.path.lexists(record):
        require(record.is_file() and not record.is_symlink() and record.stat().st_uid == os.getuid(),
                "повреждена запись о передаче ввода")
        previous = record.read_text()
        require(previous in LAYOUTS, "неизвестный движок в записи о передаче ввода")
        fallback = output("bash", "-ec", 'source "$1"; xkb_fallback_for_lay_ime "$2"',
                          "lay-update", Path(__file__).with_name("lay-runtime-control.sh"), previous)
        if layout == fallback:
            require(repair, "не завершено восстановление IME")
            require(engine() == fallback, "во время восстановления сменился IME")
            switch(previous)
            before, layout = snapshot()
            require(layout == previous and ENGINE in before, "не подтверждено восстановление IME")
        if repair:
            record.unlink()
    stale = {name: pid for name, (pid, matches) in before.items() if not matches}
    if stale:
        names = ", ".join(stale)
        require(repair, f"работают старые файлы Lay — {names}")
        print(f"Обнаружены старые процессы Lay — {names}. Восстанавливаю…", flush=True)
        if ENGINE in before:
            require(engine_pid(idle=True) == before[ENGINE][0], "сменился IME")
        if SERVER in stale:
            retire(stale[SERVER], SERVER, lambda: server_pid() == stale[SERVER])
        for name in UNITS:
            if name in stale:
                refresh_unit(name, stale[name])
        if ENGINE in stale:
            refresh_engine(stale[ENGINE], layout, record)
        after, selected = snapshot()
        required = before.keys() & UNITS.keys()
        require(required <= after.keys() and layout == selected
                and all(match for _, match in after.values()), "замена процессов Lay не подтверждена")
        before = after
    for name, (pid, _) in before.items():
        print(f"✓ {name} PID {pid} — установленный файл")


def replaced_xrdp_file(group, pid, binary):
    """One passive sample. Only a detached executable of this exact unit qualifies."""
    process = PROC / pid
    owner = process.stat()
    if owner.st_uid != os.getuid():
        return None
    expected = f"0::/{group.relative_to(CGROUP)}"
    if expected not in (process / "cgroup").read_text().splitlines():
        return None
    link = process / "exe"
    if os.readlink(link) != f"{binary} (deleted)":
        return None
    loaded, current = link.stat(), binary.lstat()
    if (loaded.st_nlink or not stat.S_ISREG(current.st_mode)
            or current.st_uid != os.getuid() or not (current.st_mode & 0o111)
            or os.path.samestat(loaded, current)):
        return None
    return tuple((item.st_dev, item.st_ino, item.st_ctime_ns) for item in (owner, loaded, current))


def discovery_receipt():
    if os.path.lexists(BIN / ".next-release-sha256"):
        return None
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    with os.fdopen(os.open(BIN / ".release-sha256", flags), "rb") as stream:
        info = os.fstat(stream.fileno())
        # Ten short sha256sum lines. Cap any additional read from a damaged manifest.
        if not stat.S_ISREG(info.st_mode) or not 0 < info.st_size <= 4096:
            return None
        data = stream.read(info.st_size + 1)
        if len(data) == info.st_size:
            return info.st_dev, info.st_ino, info.st_ctime_ns, data
    return None


def report_replaced_xrdp_files():
    # A different desktop may own pending-release. Observe only file identities,
    # never its environment, bus, activation or readiness. Missing data is unknown.
    uid = os.getuid()
    apps = CGROUP / f"user.slice/user-{uid}.slice/user@{uid}.service/app.slice"
    affected = set()
    try:
        before = discovery_receipt()
        if not before:
            return
        for group in apps.iterdir():
            match = re.fullmatch(r"lay-xrdp-([a-zA-Z0-9_]{1,48})-(daemon|ime)\.service", group.name)
            if not match:
                continue
            session, role = match.groups()
            binary = BIN / ("lay-daemon" if role == "daemon" else ENGINE)
            try:
                pids = (group / "cgroup.procs").read_text().split()
            except (OSError, UnicodeError):
                continue
            for pid in pids:
                if pid == "1" or not re.fullmatch("[1-9][0-9]{0,8}", pid):
                    continue
                try:
                    sample = replaced_xrdp_file(group, pid, binary)
                    if sample and sample == replaced_xrdp_file(group, pid, binary):
                        affected.add((session, role))
                        break
                except (OSError, UnicodeError):
                    continue
        if not affected or before != discovery_receipt():
            return
    except OSError:
        return
    sessions = len({session for session, _ in affected})
    daemons = sum(role == "daemon" for _, role in affected)
    print("В XRDP ещё используются заменённые файлы Lay. "
          f"Затронуто сеансов — {sessions}, демонов — {daemons}, IME — {len(affected) - daemons}. "
          "Проверьте обновление в каждом таком сеансе.", file=sys.stderr)


def verify_xrdp():
    # Read-only checks use the same dedicated session owner as activation.
    from compat.lay_xrdp_refresh import ime_ready, inspect_unit, session_units
    for unit, name in session_units().items():
        state = inspect_unit(unit, name)
        require(state and state[1], f"не подтверждён файл {unit}")
        if name == ENGINE:
            require(ime_ready(state[0], idle=False), "не подтверждён IME в сеансе XRDP")
        print(f"✓ {unit} PID {state[0]} — установленный файл")


def main(action, version=None):
    if action == "identify":
        print("lay", identify())
        if os.environ.get("LAY_UPDATE_DISCOVERY_MODE") in ("--check", "--interactive"):
            report_replaced_xrdp_files()
        return
    verify_files(version)
    verify_assets()
    if action == "files":
        return
    if action == "xrdp-check":
        return verify_xrdp()
    require(action in ("check", "repair"), "неизвестный режим проверки")
    verify_runtime(action == "repair")


if __name__ == "__main__":
    try:
        main(*sys.argv[1:])
    except Exception as error:
        print(f"Проверка Lay не завершена. {error}", file=sys.stderr)
        sys.exit(75)
