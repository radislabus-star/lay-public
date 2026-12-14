"""Reconcile only an isolated RepeatKeys mismatch on the XRDP replay keyboard."""

import ctypes as c
from contextlib import contextmanager


class Device(c.Structure):
    # XIDeviceInfo (XInput2.h)
    _fields_ = [("id", c.c_int), ("name", c.c_char_p), ("use", c.c_int),
                ("attachment", c.c_int), ("enabled", c.c_int),
                ("num_classes", c.c_int), ("classes", c.c_void_p)]


class Controls(c.Structure):
    # XkbControlsRec (XKBstr.h), including both XkbModsRec structures.
    _fields_ = [("mouse_and_groups", c.c_ubyte * 3), ("modifiers", c.c_ushort * 4),
                ("enabled", c.c_uint), ("timings", c.c_ushort * 13),
                ("timeout_controls", c.c_uint * 2), ("repeat", c.c_ubyte * 32)]


class Keyboard(c.Structure):
    # Only the prefix of XkbDescRec. Xlib allocates the complete descriptor.
    _fields_ = [("display", c.c_void_p), ("flags", c.c_ushort), ("device", c.c_ushort),
                ("minimum", c.c_ubyte), ("maximum", c.c_ubyte), ("controls", c.POINTER(Controls))]


def devices(display):
    xi = c.CDLL("libXi.so.6")
    xi.XIQueryDevice.restype = c.POINTER(Device)
    count = c.c_int()
    rows = xi.XIQueryDevice(display, 0, c.byref(count))
    if not rows:
        raise RuntimeError("не удалось проверить устройства X11")
    try:
        def find(name, use, attachment=None):
            ids = [row.id for row in rows[:count.value] if row.name == name and row.enabled
                   and row.use == use and (attachment is None or row.attachment == attachment)]
            return ids[0] if len(ids) == 1 else None
        master = find(b"Virtual core keyboard", 2)
        if master:
            return master, find(b"xrdpKeyboard", 4, master), find(b"Virtual core XTEST keyboard", 4, master)
        return None, None, None
    finally:
        xi.XIFreeDeviceInfo(rows)


def read_controls(x, display, device):
    x.XkbAllocKeyboard.restype = c.POINTER(Keyboard)
    desc = x.XkbAllocKeyboard()
    if not desc:
        raise RuntimeError("не удалось получить дескриптор XKB")
    try:
        desc.contents.device = device
        if x.XkbGetControls(display, c.c_ulong(0xF8001FFF), desc) or not desc.contents.controls:
            raise RuntimeError("не удалось прочитать параметры XKB")
        controls = desc.contents.controls.contents
        repeat = controls.enabled & 1  # XkbRepeatKeysMask
        controls.enabled &= ~1
        return repeat, bytes(controls)
    finally:
        x.XkbFreeKeyboard(desc, 0, 1)


@contextmanager
def replay_repeat():
    """Keep the corrected bit only when the replacement starts successfully."""
    x = c.CDLL("libX11.so.6")
    x.XOpenDisplay.restype = c.c_void_p
    display = c.c_void_p(x.XOpenDisplay(None))
    if not display:
        raise RuntimeError("не удалось открыть дисплей XRDP")
    try:
        ids = devices(display)
        if not all(ids):
            yield
            return
        master, source, replay = (read_controls(x, display, device) for device in ids)
        if master != source or master == replay or master[1] != replay[1]:
            yield
            return

        def apply(value):
            if not x.XkbChangeEnabledControls(display, ids[2], 1, value[0]):
                raise RuntimeError("не удалось синхронизировать автоповтор XTEST")
            x.XSync(display, 0)
            if read_controls(x, display, ids[2]) != value:
                raise RuntimeError("не подтверждён автоповтор XTEST")

        try:
            apply(master)
            yield
        except BaseException:
            apply(replay)
            raise
    finally:
        x.XCloseDisplay(display)
