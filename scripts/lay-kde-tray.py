#!/usr/bin/env python3
"""Compact KDE/Plasma tray frontend for Lay."""

from __future__ import annotations

import argparse
import fcntl
import hashlib
import json
import math
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import unicodedata
from collections.abc import Callable
from functools import lru_cache
from pathlib import Path
from typing import Any, BinaryIO, Literal


CONFIG_PATH = Path(os.environ.get("LAY_CONFIG_PATH", Path.home() / ".config" / "lay" / "config.json"))
RECENT_ACTIONS_PATH = Path.home() / ".local" / "share" / "lay" / "recent_actions.jsonl"
STATE_DIR = Path.home() / ".local" / "state" / "lay"
TRAY_LOCK_PATH = STATE_DIR / "kde-tray.lock"
PROJECT_DIR = Path(__file__).resolve().parents[1]
INSTALLED_SETTINGS_JS = (
    Path.home()
    / ".local"
    / "share"
    / "gnome-shell"
    / "extensions"
    / "lay@radislabus-star.github.io"
    / "settings.js"
)
DEFAULTS: dict[str, Any] = {
    "text_backend": "uinput",
    "typing_assist": False,
    "kde_allow_competing_hints": False,
    "fragment_layout_autoflip": False,
    "auto_replace": False,
    "nanda_precognition": False,
}

MENU_PALETTES = {
    False: dict(surface="#F9F9F6", ink="#142339", muted="#53657B",
                accent="#214FDE", hover="#DCE7FF", rule="#B9C9DB"),
    True: dict(surface="#0A1D34", ink="#F1F6FD", muted="#B6C7E0",
               accent="#8BFAE1", hover="#244B61", rule="#476280"),
}
MENU_ICON_FALLBACKS = {
    "access": "security-high", "assist": "tools-wizard", "auto-update": "view-refresh",
    "close": "window-close", "diagnostics": "utilities-system-monitor", "display": "video-display",
    "fragments": "edit-select", "hint": "dialog-information", "history": "document-open-recent",
    "info": "dialog-information", "input": "preferences-desktop-keyboard", "keyboard": "input-keyboard",
    "layers": "view-list-details", "layout": "input-keyboard", "log": "utilities-terminal",
    "microphone": "audio-input-microphone",
    "play": "media-playback-start", "power": "system-shutdown", "replace": "edit-find-replace",
    "restart": "view-refresh", "service": "system-run", "settings": "preferences-system",
    "stop": "media-playback-stop", "update": "system-software-update",
}


def symbolic_icon_source(name: str) -> bytes:
    extension = PROJECT_DIR / "extension" / "lay@radislabus-star.github.io"
    for root in (extension, INSTALLED_SETTINGS_JS.parent):
        try:
            return (root / "icons" / f"lay-{name}-symbolic.svg").read_bytes()
        except OSError:
            continue
    return b""


def use_plasma_context_signal(qt_major: int, platform: str, host_ready: Callable[[], bool]) -> bool:
    desktop = (os.environ.get("XDG_CURRENT_DESKTOP") or os.environ.get("XDG_SESSION_DESKTOP")
               or os.environ.get("DESKTOP_SESSION", "")).lower().split(":")
    return (qt_major == 5 and platform == "xcb" and os.environ.get("XDG_SESSION_TYPE") == "x11"
            and bool({"kde", "plasma", "plasmax11", "plasma-x11"}.intersection(desktop))
            and host_ready())


def plasma_notifier_host_ready(bus: Any, message_type: Any, block: Any) -> bool:
    api = bus.interface()
    if api is None:
        return False
    watcher = "org.kde.StatusNotifierWatcher"
    owner = api.serviceOwner(watcher)
    shell = api.serviceOwner("org.kde.plasmashell")
    if not (owner.isValid() and owner.value() and shell.isValid() and shell.value()):
        return False
    request = message_type.createMethodCall(owner.value(), "/StatusNotifierWatcher",
                                           "org.freedesktop.DBus.Properties", "Get")
    request.setArguments([watcher, "IsStatusNotifierHostRegistered"])
    reply = bus.call(request, block, 500)
    kind = getattr(message_type, "MessageType", message_type)
    if reply.type() != kind.ReplyMessage or len(reply.arguments()) != 1:
        return False
    value = reply.arguments()[0]
    return (value.variant() if hasattr(value, "variant") else value) is True


def valid_hint_rgb(value: object) -> bool:
    return type(value) is int and 0 <= value <= 0xffffff


def valid_hint_paint(paint: object) -> bool:
    """An old engine can omit paint. Never use CSS from the wire."""
    if paint is None:
        return True
    if not isinstance(paint, dict) or type(paint.get("underline")) is not bool:
        return False

    if not {"light", "dark", "background"} <= paint.keys():
        return False
    if paint["light"] is None or paint["dark"] is None:
        return (paint["light"] is None and paint["dark"] is None
                and paint["background"] is None and not paint["underline"])
    return (valid_hint_rgb(paint["light"]) and valid_hint_rgb(paint["dark"])
            and (paint["background"] is None or valid_hint_rgb(paint["background"])))


def valid_gtk_suffix_style(gtk: object, rect: list[int]) -> bool:
    if not isinstance(gtk, dict) or set(gtk) != {
        "family", "points", "weight", "top", "height", "foreground", "background"
    }:
        return False
    family = gtk["family"]
    if (not isinstance(family, str) or not family.strip() or len(family) > 128
            or any(unicodedata.category(c) in ("Cc", "Cs") for c in family)):
        return False
    points, weight, top, height = (gtk[k] for k in ("points", "weight", "top", "height"))
    if any(type(n) is not int for n in (points, weight, top, height)):
        return False
    return (5 <= points <= 196 and 100 <= weight <= 1000 and -100_000 <= top <= 100_000
            and 6 <= height <= 512 and rect[1] - 2 <= top
            and top + height <= rect[1] + rect[3] + 2
            and all(gtk[key] is None or valid_hint_rgb(gtk[key]) for key in ("foreground", "background")))


def hint_foreground(paint: dict, base: int, field_text: int) -> int:
    dark = 299 * (base >> 16) + 587 * ((base >> 8) & 255) + 114 * (base & 255) < 128000
    foreground = paint["dark" if dark else "light"]
    return field_text if foreground is None else foreground


def paint_hint_suffix(label: Any, paint: dict, bottom: int = 0, *,
                      terminal: bool = False, platform: str = "") -> bool:
    """Use one palette for the unaccepted suffix, after fitting its font."""
    try:
        from PyQt6.QtGui import QColor, QPalette, QRegion
        from PyQt6.QtWidgets import QApplication
    except ImportError:
        from PyQt5.QtGui import QColor, QPalette, QRegion
        from PyQt5.QtWidgets import QApplication

    palette = QApplication.palette()
    role = getattr(QPalette, "ColorRole", QPalette)
    unfilled_terminal = terminal and paint["background"] is None
    solid_ink = unfilled_terminal and platform == "xcb"
    base = paint["background"]
    if base is None:
        base = palette.color(role.Base).rgb() & 0xffffff
    bracket_ink = 0x808080 if unfilled_terminal else palette.color(role.Text).rgb() & 0xffffff
    foreground = hint_foreground(paint, base, bracket_ink)
    font = label.font()
    font.setUnderline(paint["underline"])
    label.setFont(font)
    label.setIndent(0)
    layout = f"border: none; margin: 0; padding: 0 0 {bottom}px 0;"
    if unfilled_terminal and platform.startswith("wayland"):
        # The surface's alpha carries the visible shape, including glyph counters.
        label.clearMask()
        label.setStyleSheet(f"color: #{foreground:06x}; background: transparent; {layout}")
        return True
    mask_ink, mask_base = (0, 0xffffff) if solid_ink else (foreground, base)
    label.setStyleSheet(
        f"color: #{mask_ink:06x}; background: #{mask_base:06x}; {layout}"
    )
    label.clearMask()
    if paint["background"] is None:
        from lay_kde_firefox_hint import logical_glyph_mask

        # Keep only glyphs on X11 even if the compositor is disabled.
        mask = logical_glyph_mask(label.grab(), label.size(), QColor.fromRgb(mask_base),
                                  threshold_coverage=solid_ink)
        if solid_ink:
            # The terminal's surface is unknown. Use the raster for shape and
            # fill it with ink so none of the temporary background can show.
            mask = QRegion(mask)
            if mask.isEmpty():
                return False
            label.setStyleSheet(f"color: #{foreground:06x}; background: #{foreground:06x}; {layout}")
        label.setMask(mask)
    return True


class WaylandHintLayer:
    """Bind only the existing passive label to a desktop-positioned surface."""

    def __init__(self, label: Any) -> None:
        self.surface = None
        try:
            from PyQt6.QtCore import QMargins, QUrl
            from PyQt6.QtQml import QQmlComponent, QQmlEngine
        except ImportError:
            print("lay-kde-tray: Qt 6 Wayland hints need QtQml", file=sys.stderr)
            return
        self.margins = QMargins
        label.winId()
        self.engine = QQmlEngine()
        self.engine.rootContext().setContextProperty("hintPanel", label.windowHandle())
        component = QQmlComponent(self.engine)
        component.setData(b"""
import QtQml
import org.kde.layershell 1.0 as Layers
QtObject {
    property QtObject surface
    Component.onCompleted: {
        surface = hintPanel.Layers.Window
        surface.scope = "lay-inline-hint"
        surface.anchors = Layers.Window.AnchorLeft | Layers.Window.AnchorTop
        surface.exclusionZone = -1
        surface.layer = Layers.Window.LayerOverlay
        surface.keyboardInteractivity = Layers.Window.KeyboardInteractivityNone
        surface.activateOnShow = false
    }
}
""", QUrl("qrc:///lay-inline-hint.qml"))
        self.binding = component.create() if component.isReady() else None
        if self.binding is None:
            print("lay-kde-tray: Wayland hints need KDE LayerShellQt", file=sys.stderr)
            return
        surface = self.binding.property("surface")
        if (surface is not None and surface.property("exclusionZone") == -1
                and surface.property("activateOnShow") is False):
            self.surface = surface

    def place(self, label: Any, screen: Any, x: int, y: int) -> bool:
        if self.surface is None:
            return False
        area = screen.geometry()
        if not area.contains(x, y):
            return False
        if label.screen() != screen:
            label.hide()
            label.setScreen(screen)
        margins = self.margins(x - area.x(), y - area.y(), 0, 0)
        return self.surface.setProperty("margins", margins)


class InlineHintProjection:
    """Versioned display material; no keys, document text or acceptance API."""

    def __init__(self) -> None:
        self.owner = ""
        self.revision = -1

    def reset(self, owner: str) -> None:
        self.owner = owner
        self.revision = -1

    def apply(self, raw: str) -> tuple[bool, dict[str, Any] | None]:
        if not isinstance(raw, str) or len(raw) > 16_384:
            return False, None
        try:
            value = json.loads(raw)
            revision = value.get("revision")
            if (value.get("version") != 1 or value.get("stream") != self.owner
                    or not self.owner or not isinstance(revision, str)
                    or not revision.isascii() or not revision.isdecimal()
                    or len(revision) > 20):
                return False, None
            number = int(revision)
            if number <= self.revision:
                return False, None
            text, rect = value.get("text"), value.get("rect")
            if (not isinstance(text, str) or len(text) > 512
                    or any(ord(c) < 32 or 127 <= ord(c) <= 159 for c in text)):
                return False, None
            if rect is not None and (not isinstance(rect, list) or len(rect) != 4
                    or any(type(n) is not int for n in rect)
                    or abs(rect[0]) > 100_000 or abs(rect[1]) > 100_000
                    or not 0 <= rect[2] <= 4096 or not 0 < rect[3] <= 512):
                return False, None
            if type(value.get("monospace")) is not bool:
                return False, None
            if type(value.get("outlined", False)) is not bool or not valid_hint_paint(value.get("paint")):
                return False, None
            style = value.get("suffix_style")
            if style is not None:
                if not isinstance(style, dict):
                    return False, None
                if "gtk" in style and (len(style) != 1 or rect is None or rect[2] != 0
                        or value["monospace"] or value.get("outlined", False)
                        or not valid_gtk_suffix_style(style["gtk"], rect)):
                    return False, None
                if "ktexteditor" in style and (len(style) != 1 or style["ktexteditor"] is not True
                        or value["monospace"] or value.get("outlined", False)):
                    return False, None
                family = style.get("font_family")
                if family is not None and (not isinstance(family, str)
                        or not family.strip() or len(family) > 128
                        or any(ord(c) < 32 or 127 <= ord(c) <= 159 for c in family)):
                    return False, None
        except (ValueError, TypeError, AttributeError):
            return False, None
        self.revision = number
        return True, value if text and rect is not None else None


def terminal_coordinates(screens: list[Any], rect: list[int], *,
                         require_logical_point: bool = False) -> tuple[Any, int, int, float] | None:
    """IBus supplies physical X11 pixels. Qt keeps each screen's origin."""
    x, y = rect[:2]
    edge_location = None
    for screen in screens:
        area = screen.geometry()
        dx, dy = x - area.x(), y - area.y()
        width, height = area.width(), area.height()
        scale = screen.devicePixelRatio()
        if 0 <= dx < width * scale and 0 <= dy < height * scale:
            # At fractional boundaries the suffix must not cover the last glyph.
            logical_x, logical_y = math.ceil(dx / scale), round(dy / scale)
            if require_logical_point and (logical_x >= width or logical_y >= height):
                continue
            location = screen, area.x() + logical_x, area.y() + logical_y, scale
            # A rounded logical size can overestimate the physical edge by half a logical pixel.
            if not require_logical_point or (dx < (width - 0.5) * scale and dy < (height - 0.5) * scale):
                return location
            if edge_location is None:
                edge_location = location
    return edge_location


def field_hint_line(y: int, height: int, theme_height: int) -> tuple[int, int]:
    """GTK can report the whole entry where Qt reports one line."""
    line = min(height, theme_height)
    return y + (height - line) // 2, line


def gtk_hint_coordinates(screens: list[Any], x: int, widget_y: int, top: int, height: int
                         ) -> tuple[Any, int, int, int] | None:
    """Use the physical IBus caret X and GTK glyph row on the same screen."""
    for screen in screens:
        area = screen.geometry()
        dx, dy = x - area.x(), widget_y - area.y()
        scale = screen.devicePixelRatio()
        if 0 <= dx < area.width() * scale and 0 <= dy < area.height() * scale:
            # Round the row edges separately so their alignment survives fractional DPI.
            row_top = round((top - area.y()) / scale)
            row_end = round((top + height - area.y()) / scale)
            return screen, area.x() + math.ceil(dx / scale), area.y() + row_top, max(1, row_end - row_top)
    return None


def hint_fits(area: Any, x: int, y: int, width: int, height: int) -> bool:
    """Keep the entire suffix on its output without moving across the typed prefix."""
    return (width > 0 and height > 0 and area.contains(x, y)
            and area.contains(x + width - 1, y + height - 1))


def render_gtk_suffix(label: Any, text: str, x: int, y: int, height: int, available: int,
                      gtk: dict, paint: dict | None, *, bounds: Any = None) -> bool:
    try:
        from PyQt6.QtCore import QPoint, QPointF, Qt
        from PyQt6.QtGui import QBitmap, QColor, QFont, QFontMetricsF, QPainter, QPalette, QPixmap, QRegion
        from PyQt6.QtWidgets import QApplication, QWidget
    except ImportError:
        from PyQt5.QtCore import QPoint, QPointF, Qt
        from PyQt5.QtGui import QBitmap, QColor, QFont, QFontMetricsF, QPainter, QPalette, QPixmap, QRegion
        from PyQt5.QtWidgets import QApplication, QWidget

    font = QFont(gtk["family"].strip(), gtk["points"])
    weights = getattr(QFont, "Weight", QFont)
    levels = (weights.Thin, weights.ExtraLight, weights.Light, weights.Normal, weights.Medium,
              weights.DemiBold, weights.Bold, weights.ExtraBold, weights.Black)
    # Pango uses CSS weights; Qt 5 assigns different numbers to the named levels.
    font.setWeight(levels[min(len(levels) - 1, (gtk["weight"] - 50) // 100)])
    font.setUnderline(paint is not None and paint["underline"])
    field_background = gtk["background"] if paint is not None and paint["background"] is None else None
    if field_background is not None:
        font.setStyleStrategy(getattr(QFont, "StyleStrategy", QFont).PreferAntialias)
    metrics = QFontMetricsF(font)
    if metrics.height() > height:
        low, high = 1, height
        while low < high:
            middle = (low + high + 1) // 2
            font.setPixelSize(middle)
            if QFontMetricsF(font).height() <= height:
                low = middle
            else:
                high = middle - 1
        font.setPixelSize(low)
        metrics = QFontMetricsF(font)

    background, foreground = 0xffffff, 0
    if paint is not None:
        palette = QApplication.palette()
        role = getattr(QPalette, "ColorRole", QPalette)
        background = paint["background"]
        base = gtk["background"] if background is None else background
        field_text = gtk["foreground"]
        if base is None:
            base = palette.color(role.Base).rgb() & 0xffffff
        if field_text is None:
            field_text = palette.color(role.Text).rgb() & 0xffffff
        foreground = hint_foreground(paint, base, field_text)

    ink = metrics.tightBoundingRect(text)
    left = max(0, -math.floor(ink.left()))
    width = math.ceil(max(metrics.horizontalAdvance(text), ink.right())) + left
    if bounds is not None and not hint_fits(bounds, x, y, width, height):
        label.hide()
        return False
    label.setFont(font)
    label.setIndent(0)
    label.setText(text)
    label.resize(max(1, min(available, width)), height)
    label.move(x, y)
    surface = background
    if surface is None:
        surface = field_background if field_background is not None else foreground
    label.setStyleSheet(
        f"color: #{foreground:06x}; background: #{surface:06x}; border: none; "
        f"margin: 0; padding: 0 0 0 {left}px;"
    )
    if background is None:
        if field_background is not None:
            from lay_kde_firefox_hint import logical_glyph_mask

            # Use the label's own glyph raster so its antialiased edges and shape agree.
            # The mask excludes the field color, including each glyph's counters.
            matte = QColor.fromRgb(field_background)
            scale = label.devicePixelRatioF()
            raster = QPixmap(label.size() * scale)
            raster.setDevicePixelRatio(scale)
            raster.fill(matte)
            flags = getattr(QWidget, "RenderFlag", QWidget)
            label.render(raster, QPoint(), QRegion(), flags.DrawWindowBackground | flags.IgnoreMask)
            glyphs = logical_glyph_mask(raster, label.size(), matte)
        else:
            # Without a known matte, use solid glyphs and preserve the field underneath.
            glyphs = QBitmap(label.size())
            glyphs.clear()
            painter = QPainter(glyphs)
            painter.setFont(font)
            painter.setPen(getattr(Qt, "GlobalColor", Qt).color1)
            painter.drawText(QPointF(left, (height - metrics.height()) / 2 + metrics.ascent()), text)
            painter.end()
        mask = QRegion(glyphs)
        if mask.isEmpty():
            label.hide()
            return False
        label.setMask(mask)
    else:
        label.clearMask()
    label.show()
    return True


def fit_terminal_hint(font: Any, measure: Any, text: str, width: int, height: int,
                      scale: float = 1.0) -> int | None:
    """Keep the suffix in the measured terminal grid, including its background."""
    if not (5 <= width <= 32 and 8 <= height <= 96 and text
            and all(' ' <= c <= '~' or 'А' <= c <= 'я' or c in 'Ёё‹›' for c in text)):
        return None
    if scale > 1 and height / scale < 10:
        # At small logical sizes an antialiased stem can be lighter than
        # its neighbouring terminal glyphs even with a black foreground.
        font.setBold(True)
    # Qt rounds integer metrics on every measurement. Use fractional advances
    # so a long suffix does not drift a pixel further away on each letter.
    for pixels in range(round(height / scale), 0, -1):
        font.setPixelSize(pixels)
        metrics = measure(font)
        advance = metrics.horizontalAdvance(text) / len(text)
        if metrics.height() <= round(height / scale) and 0 < advance <= width / scale:
            spacing = getattr(type(font), "SpacingType", type(font)).AbsoluteSpacing
            font.setLetterSpacing(spacing, width / scale - advance)
            return round(width * len(text) / scale)
    return None


def render_ktexteditor_suffix(label: Any, font: Any, measure: Any, text: str,
                              rect: list[int], available: int, paint: dict | None = None,
                              *, bounds: Any = None) -> bool:
    x, y, _, height = rect
    metrics = measure(font)
    if metrics.height() < height <= 2 * metrics.height():
        # KTextEditor rounds the line box, while Qt rounds ascent and
        # descent separately. The two measurements can differ by one.
        fitted = type(font)(font)
        size = font.pixelSize()
        if size <= 0:
            size = round(font.pointSizeF() * metrics.fontDpi() / 72)
        fitted.setPixelSize(max(1, round(height * size / metrics.height())))
        fit = measure(fitted)
        if fit.lineSpacing() <= height and fit.height() <= height + 1:
            font, metrics = fitted, fit
    elif metrics.height() > height:
        for pixels in range(height, 0, -1):
            font.setPixelSize(pixels)
            metrics = measure(font)
            if metrics.height() <= height:
                break

    desired = metrics.horizontalAdvance(text)
    if bounds is not None and not hint_fits(bounds, x, y, desired, height):
        label.hide()
        return False
    label.setFont(font)
    # Keep the caret rectangle fixed. Qt centres an odd extra font pixel
    # below the editor baseline unless the content box accounts for it.
    bottom = int(metrics.height() > height)
    # A nonzero stylesheet inset otherwise makes QLabel indent by half an x.
    label.setIndent(0)
    label.setStyleSheet("color: #ffffff; background: #215e95; border: none; margin: 0; "
                        f"padding: 0 0 {bottom}px 0;")
    label.setText(text)
    label.resize(max(1, min(available, desired)), height)
    label.move(x, y)
    label.clearMask()
    if paint is not None:
        paint_hint_suffix(label, paint, bottom)
    label.show()
    return True


def run_cmd(args: list[str]) -> subprocess.CompletedProcess[str]:
    # Never interrupt an in-progress service transition to poll its status.
    bounded = Path(args[0]).name != "lay-runtime-control" or args[1] == "daemon-is-active"
    return subprocess.run(args, text=True, capture_output=True, check=False,
                          timeout=1 if bounded else None)


def acquire_single_instance_lock() -> Any | None:
    STATE_DIR.mkdir(parents=True, exist_ok=True)
    endpoint = os.environ.get("WAYLAND_DISPLAY") or os.environ.get("DISPLAY", "").removesuffix(".0")
    path = TRAY_LOCK_PATH
    if endpoint:
        token = hashlib.sha256(os.fsencode(endpoint)).hexdigest()[:20]
        path = STATE_DIR / f"kde-tray-{token}.lock"
    def open_lock(name, flags):
        return os.open(name, flags | os.O_NOFOLLOW | os.O_NONBLOCK, 0o600)

    lock_file = open(path, "a+", encoding="utf-8", opener=open_lock)
    try:
        info = os.fstat(lock_file.fileno())
        if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1 or info.st_uid != os.getuid():
            raise OSError("Недопустимый файл блокировки трея")
        fcntl.flock(lock_file.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        lock_file.truncate(0)
        lock_file.write(str(os.getpid()))
        lock_file.flush()
    except BlockingIOError:
        lock_file.close()
        return None
    except OSError:
        lock_file.close()
        raise
    return lock_file


def auto_update_control(action: str) -> tuple[bool | None, str]:
    try:
        result = subprocess.run(
            [str(Path.home() / ".local/bin/lay-update"), action],
            text=True, capture_output=True, timeout=5, check=False,
        )
        state = result.stdout.strip()
        if result.returncode == 0 and state in ("enabled", "disabled"):
            expected = {"--auto-enable": "enabled", "--auto-disable": "disabled"}.get(action)
            if expected and state != expected:
                return None, "Изменение автоматического обновления не подтверждено."
            return state == "enabled", ""
        return None, result.stderr.strip() or "Не удалось прочитать состояние автообновления."
    except (OSError, UnicodeError, subprocess.TimeoutExpired):
        return None, "Не удалось запустить lay-update."


def profile_target() -> Path:
    # First-time setup may create a file. A dangling profile link is an error.
    try:
        return CONFIG_PATH.resolve(strict=CONFIG_PATH.is_symlink())
    except RuntimeError as exc:
        raise ValueError("Циклическая ссылка на профиль Lay.") from exc


def open_regular(path: Path):
    def opener(name, flags):
        fd = os.open(name, flags | os.O_NONBLOCK | os.O_NOFOLLOW)
        if not stat.S_ISREG(os.fstat(fd).st_mode):
            os.close(fd)
            raise OSError("Ожидался обычный файл Lay")
        return fd
    return open(path, "rb", opener=opener)


def unique_fields(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("Повторяющийся ключ в настройках Lay.")
    return result


def read_settings(source: Path | None = None) -> dict[str, Any]:
    target = source or profile_target()
    try:
        with open_regular(target) as stream:
            settings = json.loads(stream.read().decode("utf-8"), object_pairs_hook=unique_fields)
        # A value that cannot be saved as UTF-8 JSON cannot back a switch.
        json.dumps(settings, ensure_ascii=False, allow_nan=False).encode("utf-8")
    except FileNotFoundError:
        if CONFIG_PATH.is_symlink():
            raise
        return {}
    except RecursionError as exc:
        raise ValueError("Слишком большая вложенность настроек Lay.") from exc
    if not isinstance(settings, dict):
        raise ValueError("Ожидался объект настроек Lay.")
    for name, default in DEFAULTS.items():
        if name in settings and not isinstance(settings[name], type(default)):
            raise ValueError(f"Недопустимый тип настройки {name}.")
    return settings


def display_settings() -> dict[str, Any]:
    cfg = {**DEFAULTS, **read_settings()}
    # Match TextBackendPreference::parse for display only. Saves use read_settings().
    # Rust str::trim uses Unicode White_Space. Python also strips U+001C through U+001F.
    white_space = "\t\n\v\f\r \x85\xa0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000"
    backend = cfg["text_backend"].strip(white_space).lower()
    cfg["text_backend"] = "ime" if backend in ("ime", "ibus", "input-method", "auto") else "uinput"
    return cfg


def load_config() -> dict[str, Any]:
    try:
        return display_settings()
    except (OSError, ValueError):
        return dict(DEFAULTS)


def profile_identity(path: Path):
    try:
        info = path.lstat()
    except FileNotFoundError:
        return None
    if not stat.S_ISREG(info.st_mode):
        raise OSError("Ожидался файл настроек Lay")
    return info.st_dev, info.st_ino, info.st_size, info.st_ctime_ns


def save_config(cfg: dict[str, Any], source: Path | None = None, *, previous=None) -> None:
    target = source or profile_target()
    identity = profile_identity(target)
    try:
        # Python considers True and 1 equal. Preserve JSON types in unknown options.
        if previous is not None and json.dumps(read_settings(target), sort_keys=True) != json.dumps(
            previous, sort_keys=True
        ):
            raise OSError("Настройки изменились. Повторите изменение.")
        target.parent.mkdir(parents=True, exist_ok=True)
        content = json.dumps(cfg, ensure_ascii=False, indent=2, allow_nan=False) + "\n"
    except RecursionError as exc:
        raise ValueError("Слишком большая вложенность настроек Lay.") from exc
    tmp_path = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=target.parent,
                                         prefix=f".{target.name}.", delete=False) as pending:
            tmp_path = Path(pending.name)
            pending.write(content)
        if profile_target() != target or profile_identity(target) != identity:
            raise OSError("Выбран другой профиль Lay. Повторите изменение.")
        tmp_path.replace(target)
    finally:
        if tmp_path is not None:
            tmp_path.unlink(missing_ok=True)


def lay_version() -> str:
    try:
        result = run_cmd([str(Path.home() / ".local" / "bin" / "lay-ibus-engine"), "--version"])
    except (OSError, UnicodeError, subprocess.TimeoutExpired):
        return "lay (IME недоступен)"
    match = re.fullmatch(r"lay-ibus-engine ([0-9]+(?:\.[0-9]+){2,3}(?:[-+][0-9a-zA-Z.+-]+)?)\n?",
                         result.stdout)
    if result.returncode == 0 and match:
        return "lay " + match[1]
    return "lay (IME недоступен)"


DaemonStatus = bool | None | Literal["xrdp-missing"]


def daemon_active() -> DaemonStatus:
    try:
        result = run_cmd([str(Path.home() / ".local/bin/lay-runtime-control"), "daemon-is-active"])
    except (OSError, UnicodeError, subprocess.TimeoutExpired):
        return None
    # Exit code 4 alone can also come from an older controller.
    if result.returncode == 4 and result.stdout.strip() == "xrdp-missing":
        return "xrdp-missing"
    return {0: True, 3: False}.get(result.returncode)


def daemon_label(active: DaemonStatus) -> str:
    if active == "xrdp-missing":
        return "нет демона XRDP"
    if active is None:
        return "состояние недоступно"
    return "работают" if active else "остановлены"


def runtime_control(action: str, value: str | None = None) -> bool:
    command = [str(Path.home() / ".local" / "bin" / "lay-runtime-control"), action]
    if value:
        command.append(value)
    if action in ("daemon-start", "daemon-stop", "daemon-restart"):
        result = subprocess.run(command, text=True, capture_output=True, timeout=5, check=False)
        if result.returncode:
            raise RuntimeError(result.stderr.strip() or f"Контроллер завершился с кодом {result.returncode}.")
        return True
    try:
        return run_cmd(command).returncode == 0
    except (OSError, UnicodeError, subprocess.TimeoutExpired):
        return False


def input_mode_label(value: Any) -> str:
    return "IME-подсказки" if value == "ime" else "Быстрый ввод"


def switch_kde_layout() -> bool:
    qdbus = next(
        (binary for binary in ("qdbus6", "qdbus-qt6", "qdbus") if shutil.which(binary)),
        None,
    )
    if not qdbus:
        return False

    def selected() -> int | None:
        current = run_cmd([qdbus, "org.kde.keyboard", "/Layouts", "getLayout"])
        return int(current.stdout.strip()) if current.returncode == 0 else None

    try:
        query = [qdbus, "--literal", "org.kde.keyboard", "/Layouts", "getLayoutsList"]
        groups = run_cmd(query)
        if groups.returncode:
            return False
        # Preserve every group index, including unrelated keyboards.
        rows = groups.stdout.split("[Argument: (sss)")[1:]
        decoder = json.JSONDecoder()
        names = [decoder.raw_decode(row.lstrip())[0] for row in rows]
        current = selected()
        if current is None or not 0 <= current < len(names):
            return False
        target = {"us": "ru", "ru": "us"}.get(names[current])
        if target is None or names.count(target) != 1:
            return False
        index = names.index(target)
        change = run_cmd([qdbus, "org.kde.keyboard", "/Layouts", "setLayout", str(index)])
        if change.returncode or change.stdout.strip() != "true" or selected() != index:
            return False
        observed = run_cmd(query)
        return observed.returncode == 0 and observed.stdout == groups.stdout
    except (OSError, TypeError, ValueError, subprocess.TimeoutExpired):
        return False


def action_kind_label(kind: Any) -> str:
    return {
        "layout-replay": "Двойной Shift",
        "smart-text": "Умная замена",
        "auto-replace": "Автозамена",
        "typing-assist": "Помощь",
        "enter-autocorrect": "Enter",
        "auto-undo": "Откат",
    }.get(str(kind), str(kind or "действие"))


def load_recent_actions(limit: int = 5) -> list[dict[str, Any]]:
    if limit <= 0:
        return []
    try:
        with open_regular(RECENT_ACTIONS_PATH) as stream:
            # Only recent actions are displayed. Skip a truncated first row.
            size = os.fstat(stream.fileno()).st_size
            start = max(0, size - 256 * 1024)
            # Include the preceding LF when the window starts at a record boundary.
            offset = max(0, start - 1)
            stream.seek(offset)
            data = stream.read(size - offset)
            if start:
                data = data.partition(b"\n")[2]
            lines = data.splitlines()
    except OSError:
        return []
    actions: list[dict[str, Any]] = []
    for line in reversed(lines):
        try:
            action = json.loads(line.decode("utf-8"))
        except (ValueError, RecursionError):
            continue
        if isinstance(action, dict):
            actions.append(action)
            if len(actions) == limit:
                break
    return actions


def recent_action_label(action: dict[str, Any]) -> str:
    before = " ".join(str(action.get("from", "")).split())
    after = " ".join(str(action.get("to", "")).split())
    if len(before) > 22:
        before = before[:19] + "..."
    if len(after) > 22:
        after = after[:19] + "..."
    # QAction consumes single ampersands as menu mnemonics.
    kind = " ".join(action_kind_label(action.get("kind")).split())
    if len(kind) > 24:
        kind = kind[:21] + "..."
    label = f"{kind}: {before} → {after}".replace("&", "&&")
    try:
        elapsed_ms = int(action.get("elapsed_ms", 0))
    except (TypeError, ValueError, OverflowError):
        return label
    return f"{label} · {elapsed_ms}мс" if 0 <= elapsed_ms < 10**12 else label


def settings_script() -> Path:
    return INSTALLED_SETTINGS_JS if INSTALLED_SETTINGS_JS.is_file() else (
        PROJECT_DIR / "extension" / "lay@radislabus-star.github.io" / "settings.js"
    )


def start_gtk_dialog(argv: list[str], *, stderr: BinaryIO | None = None) -> subprocess.Popen[bytes]:
    # GDK may discover another login's wayland-0 on a shared runtime dir,
    # even when this tray has no WAYLAND_DISPLAY.
    env = os.environ.copy()
    if (env.get("XDG_SESSION_TYPE") == "x11" and env.get("DISPLAY")
            and not env.get("WAYLAND_DISPLAY")):
        env["GDK_BACKEND"] = "x11"
    return subprocess.Popen(argv, env=env, stderr=stderr, start_new_session=True)


class SettingsLaunchError(OSError):
    """A settings launch error with a message suitable for the tray."""


def open_settings() -> tuple[subprocess.Popen[bytes], BinaryIO]:
    script = settings_script()
    if not script.is_file():
        raise SettingsLaunchError("Файл настроек settings.js не найден.")
    # GJS can outlive the tray. A file keeps stderr independent of a pipe reader.
    diagnostics = tempfile.TemporaryFile()
    try:
        process = start_gtk_dialog(["gjs", "-m", str(script)], stderr=diagnostics)
    except FileNotFoundError as error:
        diagnostics.close()
        raise SettingsLaunchError("Команда gjs недоступна.") from error
    except OSError as error:
        diagnostics.close()
        raise SettingsLaunchError(f"Ошибка запуска gjs (системный код {error.errno}).") from error
    return process, diagnostics


def poll_settings_launches(launches: list[tuple[subprocess.Popen[bytes], BinaryIO]]) -> list[str]:
    running = []
    failures = []
    for process, diagnostics in launches:
        code = process.poll()
        if code is None:
            running.append((process, diagnostics))
            continue
        with diagnostics:
            if code != 0:
                message = f"GJS завершился с кодом {code}."
                try:
                    diagnostics.seek(0)
                    detail = diagnostics.read(8192).lower()
                except OSError:
                    detail = b""
                if b"typelib file for namespace" in detail or b"typelib for namespace" in detail:
                    message += "\nНе найдена библиотека интерфейса GObject (typelib)."
                elif b"cannot open display" in detail or b"cannot connect to display" in detail:
                    message += "\nGJS не смог подключиться к дисплею."
                failures.append(message)
    launches[:] = running
    return failures


def temporary_session() -> bool:
    if not (os.environ.get("XDG_SESSION_ID") or os.environ.get("XRDP_SESSION")):
        return False
    try:
        result = subprocess.run([str(Path.home() / ".local/bin/lay-runtime-control"), "session-kind"],
                                text=True, capture_output=True, timeout=1, check=False)
        if result.returncode == 0 and result.stdout.strip() == "standard":
            return False
        return (result.stdout.strip() == "xrdp" or result.returncode == 75
                or bool(os.environ.get("XRDP_SESSION")))
    except (OSError, UnicodeError, subprocess.TimeoutExpired):
        return bool(os.environ.get("XRDP_SESSION"))


def open_logs() -> bool:
    try:
        controller = Path.home() / ".local/bin/lay-runtime-control"
        child = subprocess.Popen([str(controller), "open-logs"], start_new_session=True)
        # Catch immediate session validation or terminal-launch failures.
        return child.wait(timeout=0.15) == 0
    except subprocess.TimeoutExpired:
        return True
    except OSError:
        return False


def session_files() -> str:
    helper = Path(__file__).resolve().with_name("lay_session.py")
    try:
        result = run_cmd([sys.executable, str(helper), "loaded-files"])
        if result.returncode == 0 and result.stdout.strip():
            return result.stdout.strip()
    except (OSError, UnicodeError, subprocess.TimeoutExpired):
        pass
    return "Проверка загруженных компонентов недоступна"


def status_text() -> str:
    try:
        cfg = display_settings()
        profile = (f"режим_ввода={cfg['text_backend']}\n"
                   f"помощь_при_наборе={cfg['typing_assist']}\n"
                   f"автозамена={cfg['auto_replace']}")
    except (OSError, ValueError):
        profile = "Ошибка чтения настроек Lay"
    return (f"Установлено {lay_version()}\n"
            f"Службы systemd — {daemon_label(daemon_active())}\n"
            f"{session_files()}\n{profile}\nконфиг={CONFIG_PATH}")


def main() -> int:
    parser = argparse.ArgumentParser(description="KDE tray frontend for Lay")
    parser.add_argument("--status", action="store_true", help="print runtime status and exit")
    args = parser.parse_args()
    if args.status:
        print(status_text())
        return 0

    # KDE must present this process's menu, so checkbox events stay local.
    # This affects only KStatusNotifierItem menu export, not the Qt theme.
    os.environ["KSNI_NO_DBUSMENU"] = "1"

    try:
        from PyQt6.QtCore import (
            QEvent, QObject, QPoint, QPointF, QProcess, QRect, QRectF, QSize, QTimer, Qt, pyqtSlot,
        )
        from PyQt6.QtDBus import (
            QDBus, QDBusConnection, QDBusInterface, QDBusMessage, QDBusPendingCallWatcher, QDBusPendingReply,
            QDBusServiceWatcher,
        )
        from PyQt6.QtGui import (
            QAction, QActionGroup, QColor, QCursor, QFont, QFontDatabase, QFontMetrics, QFontMetricsF,
            QIcon, QPainter, QPainterPath, QPalette, QPen, QPixmap,
        )
        from PyQt6.QtWidgets import (
            QApplication, QLabel, QMenu, QMessageBox, QProxyStyle, QStyle, QStyleOptionMenuItem, QSystemTrayIcon,
        )
        qt_major = 6
    except ImportError:
        try:
            from PyQt5.QtCore import (
                QEvent, QObject, QPoint, QPointF, QProcess, QRect, QRectF, QSize, QTimer, Qt, pyqtSlot,
            )
            from PyQt5.QtDBus import (
                QDBus, QDBusConnection, QDBusInterface, QDBusMessage, QDBusPendingCallWatcher, QDBusPendingReply,
                QDBusServiceWatcher,
            )
            from PyQt5.QtGui import (
                QColor, QCursor, QFont, QFontDatabase, QFontMetrics, QFontMetricsF, QIcon, QPainter,
                QPainterPath, QPalette, QPen, QPixmap,
            )
            from PyQt5.QtWidgets import (
                QAction, QActionGroup, QApplication, QLabel, QMenu, QMessageBox, QProxyStyle, QStyle,
                QStyleOptionMenuItem, QSystemTrayIcon,
            )
            qt_major = 5
        except ImportError as exc:
            print(f"lay-kde-tray: install PyQt6 or PyQt5: {exc}", file=sys.stderr)
            return 1

    align = getattr(Qt, "AlignmentFlag", Qt)
    brush = getattr(Qt, "BrushStyle", Qt)
    colors = getattr(Qt, "GlobalColor", Qt)
    pen_style = getattr(Qt, "PenStyle", Qt)
    antialiasing = getattr(QPainter, "RenderHint", QPainter).Antialiasing

    def notifier_host_ready() -> bool:
        block = getattr(QDBus, "CallMode", QDBus).Block
        return plasma_notifier_host_ready(QDBusConnection.sessionBus(), QDBusMessage, block)

    def dark_palette(app: QApplication) -> bool:
        role = getattr(QPalette, "ColorRole", QPalette).Window
        return app.palette().color(role).lightness() < 128

    def rounded_pen(color: QColor, width: float) -> QPen:
        pen = QPen(color)
        pen.setWidthF(width)
        pen.setCapStyle(getattr(Qt, "PenCapStyle", Qt).RoundCap)
        pen.setJoinStyle(getattr(Qt, "PenJoinStyle", Qt).RoundJoin)
        return pen

    def chevrons() -> QPainterPath:
        path = QPainterPath()
        for bottom in (11, 19):
            path.moveTo(3, bottom)
            path.lineTo(12, bottom - 5.5)
            path.lineTo(21, bottom)
        return path

    @lru_cache(maxsize=6)
    def panel_icon(active: bool | None, dark: bool) -> QIcon:
        theme = MENU_PALETTES[dark]
        accent, muted, outline = (QColor(theme[role]) for role in ("accent", "muted", "surface"))
        path = chevrons().translated(0, -2.5)
        icon = QIcon()
        for size in (16, 22, 32, 48):
            pixmap = QPixmap(size, size)
            pixmap.fill(colors.transparent)
            painter = QPainter(pixmap)
            painter.setRenderHint(antialiasing)
            painter.scale(size / 24, size / 24)
            painter.setPen(rounded_pen(outline, 3.6))
            painter.drawPath(path)
            painter.setPen(rounded_pen(accent, 2))
            painter.drawPath(path)
            if active is False:
                # The dash, dot and ring remain distinct without color.
                for color, width in ((outline, 3.2), (muted, 1.8)):
                    painter.setPen(rounded_pen(color, width))
                    painter.drawLine(QPointF(9.7, 21), QPointF(14.3, 21))
            elif active is True:
                painter.setPen(rounded_pen(outline, 1))
                painter.setBrush(accent)
                painter.drawEllipse(QPointF(12, 21), 1.9, 1.9)
            else:
                for color, width in ((outline, 2.8), (muted, 1.45)):
                    painter.setPen(rounded_pen(color, width))
                    painter.drawEllipse(QPointF(12, 21), 1.9, 1.9)
            painter.end()
            icon.addPixmap(pixmap)
        return icon

    @lru_cache(maxsize=64)
    def menu_icon(name: str, dark: bool) -> QIcon:
        theme = MENU_PALETTES[dark]
        source = symbolic_icon_source(name)
        mode = getattr(QIcon, "Mode", QIcon)
        icon = QIcon()
        # Qt can load the bundled SVGs via its image plugin. If the plugin
        # or assets are missing, use the desktop's icons and raster fallbacks.
        for icon_mode, color in ((mode.Normal, theme["accent"]), (mode.Disabled, theme["muted"])):
            pixmap = QPixmap()
            if not (source and pixmap.loadFromData(source.replace(b"#142339", color.encode("ascii")))):
                if name != "lay":
                    standard = getattr(QStyle, "StandardPixmap", QStyle)
                    fallback = QProxyStyle("Fusion").standardIcon(standard.SP_FileIcon)
                    return QIcon.fromTheme(MENU_ICON_FALLBACKS[name], fallback)
                pixmap = QPixmap(24, 24)
                pixmap.fill(colors.transparent)
                painter = QPainter(pixmap)
                painter.setRenderHint(antialiasing)
                painter.setPen(rounded_pen(QColor(theme["accent"]), 2))
                painter.drawPath(chevrons())
                painter.end()
            icon.addPixmap(pixmap, icon_mode)
        return icon

    class TrayMenuStyle(QProxyStyle):
        """Paint the tray's own QMenus while Qt retains layout and input."""

        contents = getattr(QStyle, "ContentsType", QStyle)
        control = getattr(QStyle, "ControlElement", QStyle)
        primitive = getattr(QStyle, "PrimitiveElement", QStyle)
        state = getattr(QStyle, "StateFlag", QStyle)
        item = getattr(QStyleOptionMenuItem, "MenuItemType", QStyleOptionMenuItem)
        check = getattr(QStyleOptionMenuItem, "CheckType", QStyleOptionMenuItem)

        def __init__(self, app: QApplication) -> None:
            super().__init__("Fusion")
            self.setParent(app)
            self.dark = dark_palette(app)

        def icon(self, name: str) -> QIcon:
            return menu_icon(name, self.dark)

        def style_submenu(self, menu: QMenu, icon: str) -> None:
            menu.setStyle(self)
            menu.setIcon(self.icon(icon))

        @staticmethod
        def _is_header(option: QStyleOptionMenuItem, widget: QMenu | None) -> bool:
            return widget is not None and option.text == widget.property("layVersionTitle")

        def sizeFromContents(self, kind, option, size, widget=None):
            if kind != self.contents.CT_MenuItem:
                return super().sizeFromContents(kind, option, size, widget)
            if option.menuItemType == self.item.Separator:
                return QSize(1, 9)
            height = 43 if self._is_header(option, widget) else 30
            return QSize(size.width() + 101, max(height, size.height() + 10))

        def drawPrimitive(self, element, option, painter, widget=None):
            if element != self.primitive.PE_PanelMenu:
                return super().drawPrimitive(element, option, painter, widget)
            theme = MENU_PALETTES[self.dark]
            painter.save()
            painter.fillRect(option.rect, QColor(theme["surface"]))
            painter.setPen(QColor(theme["rule"]))
            painter.drawRect(option.rect.adjusted(0, 0, -1, -1))
            painter.restore()

        def drawControl(self, element, option, painter, widget=None):
            if element != self.control.CE_MenuItem:
                return super().drawControl(element, option, painter, widget)
            theme = MENU_PALETTES[self.dark]
            rect = option.rect
            painter.save()
            if option.menuItemType == self.item.Separator:
                painter.setPen(QColor(theme["rule"]))
                painter.drawLine(rect.left() + 12, rect.center().y(), rect.right() - 12, rect.center().y())
            else:
                painter.setRenderHint(antialiasing)
                self._draw_row(option, painter, widget, theme)
            painter.restore()

        def _draw_row(self, option, painter, widget, theme):
            rect = option.rect
            enabled = bool(option.state & self.state.State_Enabled)
            header = self._is_header(option, widget)
            surface, ink, muted, accent, hover = (QColor(theme[key]) for key in (
                "surface", "ink", "muted", "accent", "hover"))

            def visual(box: QRect) -> QRect:
                return self.visualRect(option.direction, rect, box)

            if enabled and option.state & self.state.State_Selected:
                painter.setPen(pen_style.NoPen)
                painter.setBrush(hover)
                painter.drawRoundedRect(rect.adjusted(5, 1, -5, -1), 6, 6)
                painter.setBrush(accent)
                painter.drawRoundedRect(visual(QRect(rect.left() + 6, rect.top() + 8, 2, rect.height() - 16)), 1, 1)

            extent = 24 if header else 18
            icon_rect = QRect(rect.left() + (46 - extent) // 2, rect.center().y() - (extent - 1) // 2,
                              extent, extent)
            mode = getattr(QIcon, "Mode", QIcon)
            option.icon.paint(painter, visual(icon_rect), align.AlignCenter,
                              mode.Normal if enabled or header else mode.Disabled)
            painter.setPen(ink if enabled or header else muted)
            painter.setFont(option.font)
            text = getattr(Qt, "TextFlag", Qt)
            vcenter = int(getattr(align.AlignVCenter, "value", align.AlignVCenter))
            single_line = int(getattr(text.TextSingleLine, "value", text.TextSingleLine))
            mnemonic = int(getattr(text.TextShowMnemonic, "value", text.TextShowMnemonic))
            trailing = 1 if option.direction == getattr(Qt, "LayoutDirection", Qt).LeftToRight else -1
            leading_align = (align.AlignLeft if trailing == 1 else align.AlignRight) | align.AlignAbsolute
            left = int(getattr(leading_align, "value", leading_align))
            label_rect = visual(rect.adjusted(42, 0, -58, 0))
            if header:
                title_font = QFont(option.font)
                title_font.setBold(True)
                painter.setFont(title_font)
                painter.drawText(label_rect, left | vcenter | single_line, "Lay")
                painter.setFont(option.font)
                painter.setPen(muted)
                edge = (align.AlignRight if trailing == 1 else align.AlignLeft) | align.AlignAbsolute
                right = int(getattr(edge, "value", edge))
                version = option.text.removeprefix("Установлено ").removeprefix("lay ")
                painter.drawText(visual(rect.adjusted(84, 0, -15, 0)), right | vcenter | single_line, version)
                title_width = QFontMetrics(title_font).horizontalAdvance("Lay")
                version_width = option.fontMetrics.horizontalAdvance(version)
                wave = visual(rect.adjusted(58 + title_width, 0, -(31 + version_width), 0))
                self._draw_wave(painter, wave, accent, trailing)
            else:
                painter.drawText(label_rect, left | vcenter | single_line | mnemonic, option.text)

            center = QPointF(visual(QRect(rect.right() - 27, rect.center().y(), 1, 1)).center())
            painter.setBrush(brush.NoBrush)
            painter.setPen(rounded_pen(muted, 1.4))
            projected_radios = widget.property("layExclusiveActions") if widget is not None else ()
            if option.menuItemType == self.item.SubMenu:
                x, y = center.x(), center.y()
                path = QPainterPath(QPointF(x - 2 * trailing, y - 4))
                path.lineTo(x + 2 * trailing, y)
                path.lineTo(x - 2 * trailing, y + 4)
                painter.drawPath(path)
            elif option.checkType == self.check.Exclusive or option.text in (projected_radios or ()):
                painter.drawEllipse(center, 6, 6)
                if option.checked:
                    painter.setPen(pen_style.NoPen)
                    painter.setBrush(accent if enabled else muted)
                    painter.drawEllipse(center, 3, 3)
            elif option.checkType == self.check.NonExclusive:
                track = QRectF(center.x() - 14, center.y() - 7.5, 28, 15)
                if option.checked:
                    painter.setPen(pen_style.NoPen)
                    painter.setBrush(accent if enabled else muted)
                elif not enabled:
                    painter.setPen(rounded_pen(QColor(theme["rule"]), 1.4))
                painter.drawRoundedRect(track, 7.5, 7.5)
                painter.setPen(pen_style.NoPen)
                painter.setBrush(surface if option.checked else muted)
                knob = center + QPointF((6.5 if option.checked else -6.5) * trailing, 0)
                painter.drawEllipse(knob, 4.3, 4.3)

        @staticmethod
        def _draw_wave(painter: QPainter, rect: QRect, accent: QColor, direction: int) -> None:
            if rect.width() <= 0:
                return
            width, height = rect.width(), min(rect.height(), 32)
            painter.save()
            painter.translate(rect.left() if direction == 1 else rect.right(), rect.center().y() - height / 2)
            painter.scale(direction, 1)
            color = QColor(accent)
            color.setAlphaF(0.48)
            painter.setPen(rounded_pen(color, 0.7))
            painter.setBrush(brush.NoBrush)
            # Match the curves in the shared settings header.
            for index in range(7):
                path = QPainterPath(QPointF(0, height * (0.32 + index * 0.05)))
                path.cubicTo(width * 0.33, height * (1.55 - 0.09 * index),
                             width * 0.65, height * (-0.44 + 0.11 * index),
                             width, height * (0.65 - 0.045 * index))
                painter.drawPath(path)
            painter.restore()

    class TrayMenuProjection(QObject):
        """Share the tray style with Qt 6's in-process copy of its context menu."""

        def __init__(self, app: QApplication, source: QMenu, style: TrayMenuStyle) -> None:
            super().__init__(app)
            self.source = source
            self.style = style

        @staticmethod
        def _rows(menu: QMenu) -> tuple:
            return tuple(None if action.isSeparator() else
                         (action.text(), action.isCheckable(), action.menu() is not None)
                         for action in menu.actions())

        @classmethod
        def _menus(cls, menu: QMenu):
            yield menu
            for action in menu.actions():
                submenu = action.menu()
                if submenu is not None:
                    yield from cls._menus(submenu)

        def eventFilter(self, watched: QObject, event: Any) -> bool:
            kind = getattr(QEvent, "Type", QEvent)
            if event.type() not in (kind.ActionAdded, kind.ActionChanged, kind.Polish, kind.Show):
                return False
            if not isinstance(watched, QMenu) or watched is self.source:
                return False
            styled = watched.style() is self.style
            if styled and event.type() != kind.Show:
                return False
            rows = self._rows(watched)
            if not rows:
                return False
            for source in self._menus(self.source):
                if source is watched:
                    return False
                if self._rows(source) != rows:
                    continue
                watched.setProperty("layVersionTitle", source.property("layVersionTitle"))
                # Platform copies can omit QActionGroup even when they copy checked states.
                watched.setProperty("layExclusiveActions", [
                    action.text() for action in source.actions()
                    if action.actionGroup() is not None and action.actionGroup().isExclusive()
                ])
                if not styled:
                    watched.setStyle(self.style)
                    if event.type() == kind.Show:
                        # A late copy already sized itself with the platform style.
                        area = watched.screen().availableGeometry()
                        size = watched.sizeHint().boundedTo(area.size())
                        x = max(area.left(), min(watched.x(), area.right() - size.width() + 1))
                        y = max(area.top(), min(watched.y(), area.bottom() - size.height() + 1))
                        watched.setGeometry(QRect(QPoint(x, y), size))
                break
            return False

    class CheckboxMenuFilter(QObject):
        """Keep switches open in both source and KDE platform menus."""

        def __init__(self, parent: QObject, menu_hidden: Any) -> None:
            super().__init__(parent)
            self.menu_hidden = menu_hidden

        @staticmethod
        def _is_checkbox(menu: QMenu, action: Any) -> bool:
            if action is None or not action.isEnabled() or not action.isCheckable() or action.menu():
                return False
            if action.text() in (menu.property("layExclusiveActions") or ()):
                return False
            group = action.actionGroup()
            return group is None or not group.isExclusive()

        def eventFilter(self, watched: QObject, event: Any) -> bool:
            if not isinstance(watched, QMenu):
                return False
            kind = getattr(QEvent, "Type", QEvent)
            if event.type() == kind.MouseButtonRelease:
                button = getattr(Qt, "MouseButton", Qt)
                action = watched.actionAt(event.pos())
                if event.button() == button.LeftButton and self._is_checkbox(watched, action):
                    action.trigger()
                    event.accept()
                    return True
            elif event.type() == kind.KeyPress:
                key = getattr(Qt, "Key", Qt)
                action = watched.activeAction()
                if event.key() in (key.Key_Space, key.Key_Return, key.Key_Enter) and self._is_checkbox(watched, action):
                    if not event.isAutoRepeat():
                        action.trigger()
                    event.accept()
                    return True
            elif event.type() == kind.Hide:
                QTimer.singleShot(0, self.menu_hidden)
            return False

    class HintVisibility(QObject):
        """Report a painted, exposed revision. No text or input is sent."""
        SERVICE = "io.github.radislabus_star.LayKdeTray.PrivateDisplay"
        PATH = "/io/github/radislabus_star/LayKdeTray/PrivateDisplay"

        def __init__(self, view: Any) -> None:
            super().__init__(view)
            self.bus = view.bus
            self.label = view.label
            self.window = None
            self.current = None
            self.sent = False
            self.painted = False
            self.claimed = (hasattr(QDBusMessage, "createTargetedSignal")
                            and self.bus.registerService(self.SERVICE))
            if self.claimed:
                self.label.installEventFilter(self)

        def arm(self, frame: dict[str, Any]) -> None:
            owner = frame.get("owner")
            if (not self.claimed or not isinstance(owner, str) or not owner.startswith("/")
                    or not frame["stream"].startswith(":") or not self.label.isVisible()):
                return
            window = self.label.windowHandle()
            if window is None:
                return
            if window is not self.window:
                self.window = window
                self.window.installEventFilter(self)
            self.current = (frame["stream"], owner, frame["revision"])
            self.size = self.label.size()
            # An identical string can be a new offer after a focus change.
            self.label.update()

        def _send(self, shown: bool) -> bool:
            stream, owner, revision = self.current
            signal = QDBusMessage.createTargetedSignal(stream, self.PATH, self.SERVICE, "Painted")
            signal.setArguments([stream, owner, revision, shown])
            return self.bus.send(signal)

        def retire(self) -> None:
            if self.sent:
                self._send(False)
            self.sent = False
            self.painted = False
            self.current = None

        def _report(self) -> None:
            if (self.current is not None and self.painted and not self.sent
                    and self.label.isVisible() and self.window.isExposed()):
                self.sent = self._send(True)

        def eventFilter(self, watched: Any, event: Any) -> bool:
            if self.current is None or (watched is not self.window and watched is not self.label):
                return False
            kind = getattr(QEvent, "Type", QEvent)
            if event.type() in (kind.Hide, kind.Close):
                self.retire()
            elif watched is self.label and event.type() == kind.Resize and self.label.size() != self.size:
                self.retire()
                self.label.hide()
            elif watched is self.label and event.type() == kind.Paint:
                self.painted = True
                # A filter runs before QWidget handles paint. Wait until it returns.
                QTimer.singleShot(0, self._report)
            elif watched is self.window and event.type() == kind.Expose:
                if self.sent and not self.window.isExposed():
                    self.retire()
                else:
                    QTimer.singleShot(0, self._report)
            return False

    class InlineHintView(QObject):
        SERVICE = "io.github.radislabus_star.LayIme"
        PATH = "/io/github/radislabus_star/LayIme"

        def __init__(self, app: Any) -> None:
            super().__init__(app)
            self.app = app
            self.projection = InlineHintProjection()
            window = getattr(Qt, "WindowType", Qt)
            attribute = getattr(Qt, "WidgetAttribute", Qt)
            self.label = QLabel(None, window.ToolTip | window.FramelessWindowHint
                                | window.WindowStaysOnTopHint | window.WindowDoesNotAcceptFocus
                                | window.WindowTransparentForInput)
            if app.platformName().startswith("wayland"):
                # Qt needs the alpha backing surface before the first show.
                self.label.setAttribute(attribute.WA_TranslucentBackground)
                # Restore stylesheet background painting over a clear base.
                self.label.setAttribute(attribute.WA_NoSystemBackground, False)
                palette = self.label.palette()
                palette.setColor(getattr(QPalette, "ColorRole", QPalette).Window, QColor(0, 0, 0, 0))
                self.label.setPalette(palette)
            for name in ("WA_ShowWithoutActivating", "WA_TransparentForMouseEvents"):
                self.label.setAttribute(getattr(attribute, name), True)
            self.label.setFocusPolicy(getattr(Qt, "FocusPolicy", Qt).NoFocus)
            self.label.setTextFormat(getattr(Qt, "TextFormat", Qt).PlainText)
            self.label.setStyleSheet("color: #000000; background: #ffffff; border: none; margin: 0; padding: 0;")
            if qt_major == 6 and app.platformName().startswith("wayland"):
                self.hint_layer = WaylandHintLayer(self.label)
            self.bus = QDBusConnection.sessionBus()
            self.display = HintVisibility(self) if os.environ.get("XDG_SESSION_TYPE") == "wayland" else None
            self.watcher = QDBusServiceWatcher(self.SERVICE, self.bus,
                getattr(QDBusServiceWatcher, "WatchModeFlag", QDBusServiceWatcher).WatchForOwnerChange, self)
            self.watcher.serviceOwnerChanged.connect(self._owner_changed)
            self.bus.connect(self.SERVICE, self.PATH, self.SERVICE, "InlineHintV1", self.receive)
            owner = self.bus.interface().serviceOwner(self.SERVICE)
            self._owner_changed(self.SERVICE, "", owner.value() if owner.isValid() else "")
            app.aboutToQuit.connect(self.label.close)

        def _owner_changed(self, _name: str, _old: str, owner: str) -> None:
            if self.display is not None:
                self.display.retire()
            self.label.hide()
            self.projection.reset(owner)
            if not owner:
                return
            interface = QDBusInterface(owner, self.PATH, self.SERVICE, self.bus, self)
            pending = QDBusPendingCallWatcher(interface.asyncCall("InlineHintSnapshotV1"), self)

            def completed(call: Any) -> None:
                reply = QDBusPendingReply(call)
                if owner == self.projection.owner and not reply.isError():
                    self.receive(reply.value())
                call.deleteLater()
                interface.deleteLater()

            pending.finished.connect(completed)

        @pyqtSlot(str)
        def receive(self, raw: str) -> None:
            accepted, frame = self.projection.apply(raw)
            if not accepted:
                return
            display = getattr(self, "display", None)
            if display is not None:
                display.retire()
            if frame is None:
                self.label.hide()
                return
            x, y, width, height = frame["rect"]
            style = frame.get("suffix_style")
            paint = frame.get("paint")
            if style is not None and "gtk" in style:
                if self.app.platformName() == "xcb":
                    gtk = style["gtk"]
                    row = gtk_hint_coordinates(self.app.screens(), x, y, gtk["top"], gtk["height"])
                    if row is None:
                        self.label.hide()
                        return
                    screen, x, y, height = row
                    area = screen.geometry()
                    shown = render_gtk_suffix(self.label, frame["text"], x, y, height,
                                              area.right() - x + 1, gtk, paint,
                                              bounds=area if display is not None else None)
                    if shown and display is not None:
                        display.arm(frame)
                    return
                style = None
            terminal = frame["monospace"] and style is None
            ktexteditor = style is not None and style.get("ktexteditor") is True
            # The X11 rectangle is physical even when optional styling is absent.
            xcb = self.app.platformName() == "xcb"
            scale = 1.0
            if xcb:
                location = terminal_coordinates(self.app.screens(), frame["rect"], require_logical_point=not terminal)
                if location is None:
                    self.label.hide()
                    return
                screen, x, y, scale = location
            else:
                screen = self.app.screenAt(QPoint(x, y))
            if screen is None:
                self.label.hide()
                return
            font = (QFontDatabase.systemFont(getattr(QFontDatabase, "SystemFont", QFontDatabase).FixedFont)
                    if frame["monospace"] or ktexteditor else QFont(self.app.font()))
            area = screen.geometry()
            available = area.right() - x + 1
            logical_height = max(1, round(height / scale))
            layer = getattr(self, "hint_layer", None)
            # XWayland can use xcb and still send a Wayland display receipt.
            bounds = area if display is not None or layer is not None else None
            if xcb and not terminal and bounds is None:
                logical_height = min(logical_height, area.bottom() - y + 1)
            if ktexteditor:
                if layer is not None and not layer.place(self.label, screen, x, y):
                    self.label.hide()
                    return
                shown = render_ktexteditor_suffix(self.label, font, QFontMetrics, frame["text"],
                                                  [x, y, width, logical_height], available, paint,
                                                  bounds=bounds)
                if shown and display is not None:
                    display.arm(frame)
                return
            self.label.setIndent(-1)
            span = (fit_terminal_hint(font, QFontMetricsF, frame["text"], width, height, scale)
                    if terminal else None)
            height = logical_height
            ordinary = not terminal and style is None
            theme_height = QFontMetrics(font).height()
            if ordinary:
                y, height = field_hint_line(y, height, theme_height)
                if height < theme_height:
                    font.setPixelSize(max(1, int(height * 0.78)))
            elif span is None and height <= theme_height * 2:
                font.setPixelSize(max(8, int(height * 0.78)))
            if layer is not None and not layer.place(self.label, screen, x, y):
                self.label.hide()
                return
            self.label.setFont(font)
            border = "1px solid #777777" if frame.get("outlined", False) else "none"
            self.label.setStyleSheet(
                f"color: #000000; background: #ffffff; border: {border}; margin: 0; padding: 0;"
            )
            self.label.setText(frame["text"])
            metrics = QFontMetrics(font)
            desired = span if span is not None else metrics.horizontalAdvance(frame["text"]) + 2
            self.label.resize(max(1, min(available, desired)), height)
            self.label.move(x, y)
            self.label.clearMask()
            if style is not None:
                from lay_kde_firefox_hint import render_suffix
                render_suffix(self.label, style, available, height, legacy_colors=paint is None)
                if bounds is not None:
                    # Firefox fits a different font and may already have clipped the label.
                    desired = QFontMetrics(self.label.font()).horizontalAdvance(frame["text"])
            if bounds is not None and not hint_fits(bounds, x, y, desired, height):
                self.label.hide()
                return
            if paint is not None and not paint_hint_suffix(
                    self.label, paint, terminal=terminal, platform=self.app.platformName()):
                self.label.hide()
                return
            # The input prefix is never part of this label.
            self.label.show()
            if display is not None:
                display.arm(frame)

    class LayoutWatch(QObject):
        """Check startup and map replacements, never individual keystrokes."""

        def __init__(self, app: QObject) -> None:
            super().__init__(app)
            self.timer = QTimer()
            self.timer.setSingleShot(True)
            self.timer.timeout.connect(self.check)
            self.helper = QProcess(self)
            self.helper.setProcessChannelMode(
                getattr(QProcess, "ProcessChannelMode", QProcess).ForwardedChannels)
            self.helper.finished.connect(self.finished)
            self.initial = True
            self.deferred = 0
            bus = QDBusConnection.sessionBus()
            self.owner = QDBusServiceWatcher("org.kde.keyboard", bus,
                getattr(QDBusServiceWatcher, "WatchModeFlag", QDBusServiceWatcher).WatchForOwnerChange, self)
            self.owner.serviceOwnerChanged.connect(self.owner_changed)
            if not bus.connect("org.kde.keyboard", "/Layouts", "org.kde.KeyboardLayouts",
                               "layoutListChanged", self.schedule):
                print("lay-kde-tray: cannot observe keyboard layout changes", file=sys.stderr)
            owner = bus.interface().serviceOwner("org.kde.keyboard")
            if owner.isValid() and owner.value():
                self.schedule()

        def owner_changed(self, _service: str, _old: str, owner: str) -> None:
            if owner:
                self.schedule()
            else:
                self.timer.stop()

        @pyqtSlot()
        def schedule(self) -> None:
            self.deferred = 0
            self.timer.start(350)

        def check(self) -> None:
            if self.helper.state() != getattr(QProcess, "ProcessState", QProcess).NotRunning:
                self.timer.start(350)
                return
            script = Path(__file__).resolve().parent / "compat" / "lay_kde_layouts.py"
            args = [str(script)] if self.initial else [str(script), "--restore"]
            self.helper.start("/usr/bin/python3", args)

        def finished(self, status: int, _exit_status: Any) -> None:
            if status == 0:
                self.initial = False
            elif status == 75:
                # A word is in progress or the installer is checking this map.
                self.deferred = min(5, self.deferred + 1)
                self.timer.start(1000 * self.deferred)

    class LayTray:
        def __init__(self) -> None:
            self.app = QApplication(sys.argv)
            self.app.setApplicationName("lay")
            self.app.setQuitOnLastWindowClosed(False)
            self.hint_view = InlineHintView(self.app)
            # The updater restarts this tray after installation. Its terminal
            # must survive tray destruction, including with kitty and xterm.
            self.update_process: subprocess.Popen[bytes] | None = None
            self.input_access_process: subprocess.Popen[bytes] | None = None
            self.settings_launches: list[tuple[subprocess.Popen[bytes], BinaryIO]] = []
            self.settings_error_dialog: QMessageBox | None = None
            self.recovery_process: subprocess.Popen[bytes] | None = None
            self.missing_daemon = False
            self.temporary = False
            self.config_reload_pending = False
            self.menu_style = TrayMenuStyle(self.app)
            self.menu = QMenu()
            self.menu.setStyle(self.menu_style)
            self.checkbox_menu_filter = CheckboxMenuFilter(self.app, self._flush_menu_config)
            self.app.installEventFilter(self.checkbox_menu_filter)
            self.app.aboutToQuit.connect(self._flush_menu_config)
            self.tray = QSystemTrayIcon(self.app)
            self.tray.activated.connect(self._activated)
            self.timer = QTimer()
            self.timer.timeout.connect(self._refresh_status)
            self.timer.start(2000)
            self._build_menu()
            if qt_major == 6:
                self.menu_projection = TrayMenuProjection(self.app, self.menu, self.menu_style)
                self.app.installEventFilter(self.menu_projection)
            # Qt 5's Plasma X11 host can send Context directly. Qt 6 needs
            # the registered menu to deliver a right click in the same session.
            if not use_plasma_context_signal(qt_major, self.app.platformName(), notifier_host_ready):
                self.tray.setContextMenu(self.menu)
            self.tray.show()
            self.layout_watch = LayoutWatch(self.app)

        def _build_menu(self) -> None:
            cfg = load_config()
            # clear() detaches menu actions but leaves child QMenus alive.
            # A mode action may still be emitting triggered during this rebuild.
            for old_action in self.menu.actions():
                submenu = old_action.menu()
                if submenu is not None and submenu.parent() is self.menu:
                    submenu.deleteLater()
            self.menu.clear()
            self.menu_style.dark = dark_palette(self.app)
            icon = self.menu_style.icon

            title = QAction(icon("lay"), f"Установлено {lay_version()}", self.menu)
            title.setEnabled(False)
            self.menu.setProperty("layVersionTitle", title.text())
            self.menu.addAction(title)
            self.menu.addSeparator()

            # A tray cannot leave its own login. Losing a transient unit
            # must never turn this menu into controls for another desktop.
            self.temporary = self.temporary or temporary_session()
            if self.temporary:
                note = QAction(icon("display"), "XRDP · ввод и запуск задаёт сеанс", self.menu)
                note.setEnabled(False)
                self.menu.addAction(note)
            enabled = QAction(icon("power"), "Lay включён", self.menu)
            self.enabled_action = enabled
            enabled.setCheckable(True)
            enabled.triggered.connect(self._set_enabled)
            self.menu.addAction(enabled)
            full_restart = QAction(icon("restart"), "Полный перезапуск Lay", self.menu)
            full_restart.setEnabled(not self.temporary)
            full_restart.triggered.connect(self._full_restart)
            self.menu.addAction(full_restart)
            daemon_menu = self.menu.addMenu("Демон Lay")
            self.menu_style.style_submenu(daemon_menu, "service")
            self.daemon_actions = {}
            for operation, label, glyph in (("start", "Запустить демон", "play"),
                                            ("stop", "Остановить демон", "stop"),
                                            ("restart", "Перезапустить демон", "restart")):
                action = QAction(icon(glyph), label, daemon_menu)
                action.triggered.connect(lambda _checked, selected=operation: self._control_daemon(selected))
                daemon_menu.addAction(action)
                self.daemon_actions[operation] = action
            self.menu.addSeparator()

            layout = QAction(icon("layout"), "Переключить раскладку RU / EN", self.menu)
            layout.triggered.connect(self._switch_layout)
            self.menu.addAction(layout)

            mode_menu = self.menu.addMenu(f"Режим ввода: {input_mode_label(cfg.get('text_backend'))}")
            self.menu_style.style_submenu(mode_menu, "input")
            mode_menu.setEnabled(not self.temporary)
            mode_group = QActionGroup(mode_menu)
            mode_group.setExclusive(True)
            for value, label, glyph in (("uinput", "Быстрый ввод", "keyboard"), ("ime", "IME-подсказки", "hint")):
                action = QAction(icon(glyph), label, mode_menu)
                action.setCheckable(True)
                action.setChecked(cfg.get("text_backend") == value)
                action.triggered.connect(lambda _checked, selected=value: self._set_input_mode(selected))
                mode_group.addAction(action)
                mode_menu.addAction(action)

            self.menu.addSeparator()
            self._add_switch("Помощь при наборе", "typing_assist", cfg)
            self._add_switch("Подсказки Lay при открытом списке поиска Chrome",
                             "kde_allow_competing_hints", cfg)
            self._add_switch("Автозамена", "auto_replace", cfg)
            self._add_switch("Автопереворот по фрагментам", "fragment_layout_autoflip", cfg)
            self.menu.addSeparator()

            dictation = QAction(icon("microphone"), "Диктовка…", self.menu)
            dictation.triggered.connect(self._open_dictation)
            self.menu.addAction(dictation)

            settings = QAction(icon("settings"), "Настройки", self.menu)
            settings.triggered.connect(self._open_settings)
            self.menu.addAction(settings)

            updates = QAction(icon("update"), "Проверить обновления", self.menu)
            updates.triggered.connect(self._open_updates)
            self.menu.addAction(updates)

            auto_update = QAction(icon("auto-update"), "Автообновление", self.menu)
            self.auto_update_action = auto_update
            auto_update.setCheckable(True)
            state, error = auto_update_control("--auto-status")
            auto_update.setChecked(state is True)
            auto_update.setEnabled(state is not None)
            auto_update.setToolTip(error or "Стабильные релизы; отключение не прерывает уже начатую установку")
            auto_update.triggered.connect(self._set_auto_update)
            self.menu.addAction(auto_update)

            diagnostics = self.menu.addMenu("Диагностика")
            self.menu_style.style_submenu(diagnostics, "diagnostics")
            diagnostic_status = QAction(diagnostics)
            diagnostic_status.setIcon(icon("info"))
            diagnostic_status.setEnabled(False)
            diagnostics.addAction(diagnostic_status)
            self.status_action = diagnostic_status
            components = QAction(icon("layers"), "Компоненты текущего сеанса", diagnostics)
            components.triggered.connect(lambda: QMessageBox.information(None, "Lay", status_text()))
            diagnostics.addAction(components)
            access = QAction(icon("access"), "Доступ к клавиатуре…", diagnostics)
            access.triggered.connect(self._open_input_access)
            diagnostics.addAction(access)
            ime_setup = QAction(icon("hint"), "Настроить подсказки…", diagnostics)
            ime_setup.triggered.connect(self._open_ime_setup)
            diagnostics.addAction(ime_setup)
            logs = QAction(icon("log"), "Открыть журнал", diagnostics)
            logs.triggered.connect(self._open_logs)
            diagnostics.addAction(logs)
            recent = diagnostics.addMenu("Последние действия")
            self.menu_style.style_submenu(recent, "history")
            actions = load_recent_actions()
            if not actions:
                empty = QAction(icon("history"), "пока нет действий", recent)
                empty.setEnabled(False)
                recent.addAction(empty)
            for item in actions:
                row = QAction(icon("history"), recent_action_label(item), recent)
                row.setEnabled(False)
                recent.addAction(row)

            close_tray = QAction(icon("close"), "Закрыть значок", diagnostics)
            close_tray.triggered.connect(self._close_tray)
            diagnostics.addAction(close_tray)
            self._refresh_status()

        def _add_switch(self, label: str, key: str, cfg: dict[str, Any]) -> None:
            glyph = {"typing_assist": "assist", "kde_allow_competing_hints": "hint",
                     "auto_replace": "replace", "fragment_layout_autoflip": "fragments"}[key]
            action = QAction(self.menu_style.icon(glyph), label, self.menu)
            action.setCheckable(True)
            action.setChecked(bool(cfg.get(key)))
            action.triggered.connect(lambda checked: self._set_bool(action, key, checked))
            self.menu.addAction(action)

        def _set_bool(self, action: QAction, key: str, value: bool) -> None:
            try:
                source = profile_target()
                previous = read_settings(source)
                save_config({**previous, key: value}, source, previous=previous)
            except (OSError, ValueError) as error:
                action.setChecked(bool(load_config().get(key)))
                QMessageBox.warning(None, "Lay", f"Не удалось сохранить настройку.\n{error}")
                return
            self.config_reload_pending = True
            self._refresh_status()

        def _flush_menu_config(self) -> None:
            if not self.config_reload_pending or any(
                isinstance(widget, QMenu) and widget.isVisible() for widget in self.app.topLevelWidgets()
            ):
                return
            self.config_reload_pending = False
            if self.temporary:
                if self.recovery_process is not None:
                    # Changes made while the command was in flight must be
                    # applied once when it completes and the menu has closed.
                    self.config_reload_pending = True
                    return
                self._restart_xrdp_daemon("--active-only")
                return
            if not runtime_control("restart"):
                QMessageBox.warning(None, "Lay", "Настройки сохранены, но применить их к работающему Lay не удалось.")
            self._refresh_status()

        def _set_enabled(self, enabled: bool) -> None:
            try:
                applied = runtime_control("start" if enabled else "stop")
            except (OSError, subprocess.TimeoutExpired):
                applied = False
            if applied:
                self.config_reload_pending = False
            else:
                message = "Не удалось включить Lay." if enabled else "Не удалось остановить Lay."
                QMessageBox.warning(None, "Lay", message)
            self._refresh_status()

        def _full_restart(self) -> None:
            if runtime_control("full-restart"):
                self.config_reload_pending = False
            else:
                QMessageBox.warning(None, "Lay", "Не удалось запустить полный перезапуск Lay.")

        def _restart_xrdp_daemon(self, mode: str) -> None:
            # The controller validates the actual login again, even if the
            # service appeared after the menu was displayed. Keep Qt live.
            try:
                self.recovery_process = subprocess.Popen(
                    [str(Path.home() / ".local/bin/lay-runtime-control"),
                     "daemon-restart", mode],
                    start_new_session=True,
                )
            except OSError as error:
                QMessageBox.warning(None, "Lay", f"Не удалось запустить команду демона. {error}")
            self._refresh_status()

        def _control_daemon(self, operation: str) -> None:
            if self.recovery_process is not None:
                return
            if operation == "restart" and self.temporary:
                self._restart_xrdp_daemon("--missing-only" if self.missing_daemon else "--active-only")
                return
            detail = "Контроллер вернул ошибку."
            try:
                succeeded = runtime_control(f"daemon-{operation}")
            except subprocess.TimeoutExpired:
                succeeded = False
                detail = "Команда не ответила за 5 с. Состояние демона будет проверено повторно."
            except (OSError, UnicodeError, RuntimeError) as error:
                succeeded = False
                detail = str(error) or detail
            if succeeded and operation == "stop":
                self.config_reload_pending = False
            if not succeeded:
                QMessageBox.warning(None, "Lay", f"Не удалось выполнить команду демона.\n{detail}")
            self._refresh_status()

        def _switch_layout(self) -> None:
            if not switch_kde_layout():
                QMessageBox.warning(None, "Lay", "Не удалось переключить раскладку KDE")

        def _set_input_mode(self, value: str) -> None:
            mode_keys = ("text_backend", "nanda_precognition")
            try:
                source = profile_target()
                previous = read_settings(source)
                cfg = previous.copy()
                cfg["text_backend"] = value
                cfg["nanda_precognition"] = value == "ime"
                save_config(cfg, source, previous=previous)
                try:
                    applied = runtime_control("channel", value)
                except (OSError, subprocess.TimeoutExpired):
                    applied = False
                if not applied:
                    current = read_settings(source)
                    if all(current.get(key) == cfg[key] for key in mode_keys):
                        before_rollback = current.copy()
                        for key in mode_keys:
                            if key in previous:
                                current[key] = previous[key]
                            else:
                                current.pop(key, None)
                        save_config(current, source, previous=before_rollback)
                    QMessageBox.warning(None, "Lay", "Не удалось применить выбранный режим ввода. Проверьте настройки IME.")
            except (OSError, ValueError) as error:
                QMessageBox.warning(None, "Lay", f"Ошибка настроек режима ввода.\n{error}")
            self._build_menu()

        def _open_dictation(self) -> None:
            try:
                process = start_gtk_dialog([str(Path.home() / ".local/lib/lay/bin/lay"), "--dictate"])
            except OSError:
                QMessageBox.warning(None, "Lay", "Не удалось открыть окно диктовки")
                return

            def check_launch() -> None:
                if process.poll() not in (None, 0):
                    QMessageBox.warning(None, "Lay", "Не удалось открыть окно диктовки")

            QTimer.singleShot(500, check_launch)

        def _open_settings(self) -> None:
            try:
                self.settings_launches.append(open_settings())
            except SettingsLaunchError as error:
                self._show_settings_error(str(error))
                return
            except OSError as error:
                self._show_settings_error(f"Системная ошибка при подготовке запуска ({error.errno}).")
                return
            self._check_settings_launches()

        def _check_settings_launches(self) -> None:
            for reason in poll_settings_launches(self.settings_launches):
                self._show_settings_error(reason)

        def _show_settings_error(self, reason: str) -> None:
            dialog = self.settings_error_dialog
            if dialog is None:
                icon = getattr(QMessageBox, "Icon", QMessageBox).Warning
                dialog = QMessageBox(icon, "Lay", "Не удалось открыть настройки")
                dialog.setAttribute(getattr(Qt, "WidgetAttribute", Qt).WA_DeleteOnClose)
                dialog.finished.connect(lambda: setattr(self, "settings_error_dialog", None))
                self.settings_error_dialog = dialog
            dialog.setInformativeText(reason)
            dialog.show()

        def _set_auto_update(self, enabled: bool) -> None:
            state, error = auto_update_control("--auto-enable" if enabled else "--auto-disable")
            if state is None:
                QMessageBox.warning(None, "Автообновление Lay", error)
                state, _ = auto_update_control("--auto-status")
            self.auto_update_action.setChecked(state is True)
            self.auto_update_action.setEnabled(state is not None)

        def _open_updates(self) -> None:
            if self.update_process is not None and self.update_process.poll() is None:
                return
            try:
                self.update_process = subprocess.Popen(
                    [str(Path.home() / ".local/bin/lay-update"), "--menu"],
                    start_new_session=True,
                )
            except OSError:
                QMessageBox.warning(None, "Обновление Lay", "Не удалось запустить lay-update. Переустанови Lay.")

        def _close_tray(self) -> None:
            if self.update_process is not None and self.update_process.poll() is None:
                QMessageBox.information(None, "Обновление Lay", "Дождись завершения обновления и закрой его терминал.")
                return
            self.app.quit()

        def _input_access_running(self) -> bool:
            if self.input_access_process is None:
                return False
            code = self.input_access_process.poll()
            if code is None:
                return True
            self.input_access_process = None
            if code:
                QMessageBox.warning(None, "Lay", "Окно диагностики недоступно. Повтори установку Lay или запусти lay-input-access --json.")
            return False

        def _open_input_access(self) -> None:
            if self._input_access_running():
                QMessageBox.information(None, "Lay", "Диагностика уже открыта или настройка ещё выполняется. Заверши или отмени запрос прав администратора.")
                return
            try:
                self.input_access_process = start_gtk_dialog(
                    [str(Path.home() / ".local/bin/lay-input-access")])
            except OSError:
                QMessageBox.warning(None, "Lay", "Не удалось открыть диагностику доступа. Повтори установку Lay.")

        def _open_logs(self) -> None:
            if not open_logs():
                QMessageBox.warning(None, "Lay", "Не найден терминал для журнала")

        def _open_ime_setup(self) -> None:
            try:
                start_gtk_dialog([str(Path.home() / ".local/bin/lay-ime-setup"), "--gui"])
            except OSError:
                QMessageBox.warning(None, "Lay", "Не удалось открыть настройку подсказок. Повтори установку Lay.")

        def _refresh_status(self) -> None:
            self._check_settings_launches()
            self._input_access_running()
            if self.update_process is not None:
                code = self.update_process.poll()
                if code is not None:
                    self.update_process = None
                    if code:
                        QMessageBox.warning(None, "Обновление Lay", "Не удалось выполнить обновление или открыть терминал. Запусти lay-update в терминале.")
            if self.recovery_process is not None:
                code = self.recovery_process.poll()
                if code is not None:
                    self.recovery_process = None
                    if code:
                        QMessageBox.warning(None, "Lay", "Не удалось запустить демон в этом сеансе XRDP. "
                                            "Откройте «Диагностика» и проверьте журнал служб.")
                    if self.config_reload_pending:
                        self._flush_menu_config()
            observation = daemon_active()
            self.missing_daemon = self.temporary and observation == "xrdp-missing"
            active = observation if isinstance(observation, bool) else None
            self.enabled_action.setChecked(active is True)
            self.enabled_action.setEnabled(active is not None and not self.temporary)
            self.tray.setIcon(panel_icon(False if self.missing_daemon else active, dark_palette(self.app)))
            status = daemon_label(observation if self.missing_daemon else active)
            label = f"Службы: {status}"
            self.tray.setToolTip(f"Lay\n{label}")
            self.status_action.setText(label)
            for operation, action in self.daemon_actions.items():
                if operation == "restart":
                    if self.recovery_process is not None:
                        action.setText("Запуск демона…")
                        action.setEnabled(False)
                        continue
                    action.setText("Восстановить демон" if self.missing_daemon else "Перезапустить демон")
                    action.setEnabled(self.missing_daemon or active is True)
                else:
                    action.setEnabled(not self.temporary and active is not None
                                      and (not active if operation == "start" else active))

        def _activated(self, reason: QSystemTrayIcon.ActivationReason) -> None:
            if reason in (QSystemTrayIcon.ActivationReason.Trigger, QSystemTrayIcon.ActivationReason.Context):
                self._build_menu()
                self.menu.popup(QCursor.pos())

        def run(self) -> int:
            return self.app.exec()

    lock = acquire_single_instance_lock()
    if lock is None:
        print("lay-kde-tray: already running", file=sys.stderr)
        return 0
    ready_dir = os.environ.pop("LAY_UPDATE_TRAY_READY_DIR", None)
    tray = LayTray()
    if ready_dir:
        def acknowledge_startup() -> None:
            try:
                (Path(ready_dir) / "ready").touch(exist_ok=False)
            except OSError as error:
                print(f"lay-kde-tray: cannot acknowledge startup: {error}", file=sys.stderr)

        QTimer.singleShot(0, acknowledge_startup)
    return tray.run()


if __name__ == "__main__":
    raise SystemExit(main())
