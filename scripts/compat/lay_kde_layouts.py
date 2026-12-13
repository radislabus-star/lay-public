#!/usr/bin/env python3
"""Ensure the US/RU pair in Plasma without changing how Lay handles keys."""
import fcntl
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

PAIR = ("us", "ru")
KDE = "org.kde.keyboard"
IME = "io.github.radislabus_star.LayIme"


def plan(configured, variants, active):
    """Keep the original ordering and each group's corresponding variant."""
    names = list(configured)
    for name in (*active, *PAIR):
        if name not in names:
            names.append(name)
    if any(names.count(name) != 1 for name in PAIR) or len(names) > 4:
        raise ValueError("Неоднозначная пара RU/EN или в KDE нет свободного места для обеих раскладок")
    if any(not re.fullmatch(r"[a-zA-Z0-9_-]+", name) for name in names):
        raise ValueError("Не удалось прочитать список раскладок KDE")
    if any(variants[len(configured):]):
        raise ValueError("Список вариантов раскладок KDE требует проверки")
    return names, (variants + [""] * len(names))[:len(names)]


def selected(names, index):
    # After an XRDP reset KDED can still report the old index for a single group.
    if len(names) == 1:
        return names[0]
    if not 0 <= index < len(names):
        raise ValueError("Активная раскладка KDE не определена")
    return names[index]


def config_command(operation, path, key, *args):
    for suffix in ("6", "5"):
        exe = shutil.which(f"k{operation}config{suffix}")
        if exe:
            return subprocess.check_output(
                [exe, "--file", str(path), "--group", "Layout", "--key", key, *args],
                text=True, timeout=2).rstrip("\n")
    raise ValueError("Не найден инструмент настройки клавиатуры KDE")


def read_profile(path):
    def get(key):
        return config_command("read", path, key)
    layouts = get("LayoutList")
    return (get("Use").lower() in ("true", "1", "yes"),
            layouts.split(",") if layouts else [], get("VariantList").split(","))


def snapshot(path):
    try:
        return path.read_bytes()
    except FileNotFoundError:
        return None


def write_profile(path, names, variants, before, may_apply):
    if path.is_symlink():
        raise ValueError("kxkbrc является ссылкой, профиль сохранён без изменений")
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=path.parent, prefix=".lay-layout-") as folder:
        tmp = Path(folder) / "kxkbrc"
        tmp.write_bytes(before or b"")
        for key, value in (("LayoutList", ",".join(names)), ("VariantList", ",".join(variants)),
                           ("Use", "true")):
            config_command("write", tmp, key, value)
        if read_profile(tmp) != (True, names, variants):
            raise ValueError("KDE не сохранила обе раскладки")
        staged = tmp.read_bytes()
        if not may_apply() or path.is_symlink():
            return None
        tmp.replace(path)
        return staged


def repair(bus, path, *, restore_only=False):
    from gi.repository import Gio, GLib

    def request(service, obj, interface, method, args=None):
        value, = bus.call_sync(service, obj, interface, method, args, None,
                               Gio.DBusCallFlags.NO_AUTO_START, 1000, None).unpack()
        return value

    def kde(method, args=None):
        return request(KDE, "/Layouts", "org.kde.KeyboardLayouts", method, args)

    def groups():
        return [row[0] for row in kde("getLayoutsList")]

    live = groups()
    if restore_only and all(name in live for name in PAIR):
        return 0
    current = selected(live, kde("getLayout"))
    before = snapshot(path)
    enabled, configured, variants = read_profile(path)
    names, variants = plan(configured, variants, live)
    persist = not enabled or configured != names
    # When a user edits their list, only restore a previously configured pair.
    if restore_only and persist:
        return 0
    reload_map = not all(name in live for name in PAIR)
    if not persist and not reload_map:
        return 0

    def typing():
        return request("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                       "NameHasOwner", GLib.Variant("(s)", (IME,))) and request(
            IME, "/io/github/radislabus_star/LayIme", IME, "OwnsActiveText")

    def may_apply():
        return (groups() == live and selected(live, kde("getLayout")) == current
                and not typing() and snapshot(path) == before)

    if persist:
        if not may_apply():
            return 75
        before = write_profile(path, names, variants, before, may_apply)
        if before is None:
            return 75
    if not reload_map:
        return 0
    if not may_apply():
        return 75

    # Use Plasma's KConfig watcher, including when the file is already right.
    keys = [b"Use", b"LayoutList", b"VariantList"]
    bus.emit_signal(None, "/kxkbrc", "org.kde.kconfig.notify", "ConfigChanged",
                    GLib.Variant("(a{saay})", ({"Layout": keys},)))
    bus.flush_sync(None)
    deadline = time.monotonic() + 2
    while groups() != names:
        if time.monotonic() >= deadline:
            raise ValueError("В настройках KDE есть RU/EN, но текущий сеанс не применил карту")
        time.sleep(0.04)
    target = names.index(current)
    if kde("getLayout") != target:
        if groups() != names or snapshot(path) != before:
            return 75
        # Plasma already loaded the pair. A new word now owns its language.
        # Never schedule a switch back after that word is committed.
        if typing():
            raise ValueError("Обе раскладки доступны. Пока KDE применяла карту, начался ввод. "
                             "Текущий язык оставлен без изменений.")
        if not kde("setLayout", GLib.Variant("(u)", (target,))):
            raise ValueError("Не удалось вернуть выбранный язык KDE")
    if kde("getLayout") != target or groups() != names:
        raise ValueError("Не подтверждена раскладка после настройки KDE")
    print(f"Lay KDE: {len(live)} → {len(names)} ({', '.join(names)}), выбран {current}")
    return 0


def main():
    desktop = (os.environ.get("XDG_CURRENT_DESKTOP") or os.environ.get("XDG_SESSION_DESKTOP")
               or os.environ.get("DESKTOP_SESSION", ""))
    if not re.search(r"(^|:)(kde|plasma(x11|wayland)?)(:|-|$)", desktop.lower()):
        return 0
    from gi.repository import Gio, GLib
    config = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
    try:
        bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        with (Path(GLib.get_user_runtime_dir()) / "lay-kde-layouts.lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            return repair(bus, config / "kxkbrc", restore_only="--restore" in sys.argv)
    except BlockingIOError:
        return 75
    except (OSError, ValueError, GLib.Error, subprocess.SubprocessError) as error:
        print(f"Lay KDE: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
