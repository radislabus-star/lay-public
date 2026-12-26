"""KDE Firefox suffix typography and glyph masks shared by KDE hints."""


def logical_glyph_mask(raster, size, matte, *, threshold_coverage=False):
    """Exclude the background and express the X11 shape in widget coordinates."""
    try:
        from PyQt6.QtCore import Qt
        from PyQt6.QtGui import QBitmap
    except ImportError:
        from PyQt5.QtCore import Qt
        from PyQt5.QtGui import QBitmap

    if raster.size() != size:
        raster = raster.scaled(size, getattr(Qt, "AspectRatioMode", Qt).IgnoreAspectRatio,
                               getattr(Qt, "TransformationMode", Qt).SmoothTransformation)
    raster.setDevicePixelRatio(1.0)
    if threshold_coverage:
        # The solid terminal stencil is black on white. Keep only the darker
        # half of its coverage so faint edges cannot connect neighboring glyphs.
        flags = getattr(Qt, "ImageConversionFlag", Qt).ThresholdDither
        return QBitmap.fromImage(raster.toImage(), flags)
    return raster.createMaskFromColor(matte, getattr(Qt, "MaskMode", Qt).MaskInColor)


def render_suffix(label, style, available: int, height: int, *, legacy_colors: bool = True) -> None:
    try:
        from PyQt6.QtGui import QColor, QFontMetrics
    except ImportError:
        from PyQt5.QtGui import QColor, QFontMetrics

    font = label.font()
    if style.get("font_family"):
        font.setFamily(style["font_family"])
    # Native character bounds carry actual device-pixel line metrics. AT-SPI
    # point sizes are rounded, so fit the font's line height instead of using
    # a fixed fraction or an assumed CSS font size.
    low, high = 1, height
    while low < high:
        middle = (low + high + 1) // 2
        font.setPixelSize(middle)
        if QFontMetrics(font).height() <= height:
            low = middle
        else:
            high = middle - 1
    font.setPixelSize(low)
    label.setFont(font)
    label.resize(max(1, min(available, QFontMetrics(font).horizontalAdvance(label.text()))), height)
    if not legacy_colors:
        return
    label.setStyleSheet(
        "color: #888888; background: #ffffff; border: none; margin: 0; padding: 0;"
    )
    # Reuse the previously source-proved XShape path: only suffix glyphs
    # remain visible even when the KDE compositor is disabled. No opacity.
    label.clearMask()
    label.setMask(logical_glyph_mask(label.grab(), label.size(), QColor("#ffffff")))
