"""Projection-to-surface contract. Native KWin remains a separate check."""
import ast
import json
from pathlib import Path
import runpy
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch


TRAY = Path(__file__).resolve().parents[1] / "scripts" / "lay-kde-tray.py"


class WaylandHintTests(unittest.TestCase):
    def setUp(self):
        self.module = runpy.run_path(str(TRAY))
        node = next(n for n in ast.walk(ast.parse(TRAY.read_bytes()))
                    if isinstance(n, ast.ClassDef) and n.name == "InlineHintView")
        receive = next(n for n in node.body if isinstance(n, ast.FunctionDef) and n.name == "receive")
        receive.decorator_list.clear()
        self.module.update(QPoint=lambda x, y: (x, y), QFont=lambda f: f,
                           QFontDatabase=SimpleNamespace(FixedFont=1, systemFont=lambda _: Mock()),
                           QFontMetrics=lambda _: SimpleNamespace(height=lambda: 16,
                                                                 horizontalAdvance=lambda _: 25))
        exec(compile(ast.Module(body=[receive], type_ignores=[]), str(TRAY), "exec"), self.module)
        self.area = SimpleNamespace(x=lambda: -1280, y=lambda: 40, right=lambda: -1, bottom=lambda: 799,
                                    width=lambda: 1280, height=lambda: 760,
                                    contains=lambda x, y: -1280 <= x < 0 and 40 <= y < 800)
        self.screen = SimpleNamespace(geometry=lambda: self.area, devicePixelRatio=lambda: 1.5)
        self.label = Mock()
        self.layer = Mock()
        self.layer.place.return_value = True
        projection = self.module["InlineHintProjection"]()
        projection.reset(":1.2")
        self.view = SimpleNamespace(app=SimpleNamespace(platformName=lambda: "wayland",
                                                       screenAt=lambda _: self.screen, font=Mock()),
                                    projection=projection, hint_layer=self.layer, label=self.label)

    def offer(self, revision, text="вет", rect=(-1190, 100, 0, 40), monospace=False, **opts):
        frame = dict(version=1, revision=str(revision), stream=":1.2", text=text,
                     monospace=monospace, rect=rect, **opts)
        self.module["receive"](self.view, json.dumps(frame))

    def display(self, claimed=True):
        node = next((n for n in ast.walk(ast.parse(TRAY.read_bytes()))
                     if isinstance(n, ast.ClassDef) and n.name == "HintVisibility"), None)
        self.assertIsNotNone(node, "a displayed Wayland revision must be observable")
        self.deferred = []
        self.signals = []
        self.events = SimpleNamespace(Paint=1, Hide=2, Close=3, Expose=4, Resize=5)
        self.view.bus = Mock()
        self.view.bus.registerService.return_value = claimed
        self.view.bus.send.side_effect = lambda msg: self.signals.append(msg) is None
        self.window = self.label.windowHandle()
        self.window.isExposed.return_value = True
        self.label.isVisible.return_value = True

        class Base:
            def __init__(self, _parent):
                pass

        def targeted(*address):
            return SimpleNamespace(address=address, setArguments=Mock())

        self.module.update(QObject=Base, QEvent=SimpleNamespace(Type=self.events),
                           QTimer=SimpleNamespace(singleShot=lambda _, f: self.deferred.append(f)),
                           QDBusMessage=SimpleNamespace(createTargetedSignal=targeted))
        exec(compile(ast.Module(body=[node], type_ignores=[]), str(TRAY), "exec"), self.module)
        self.view.display = self.module["HintVisibility"](self.view)
        return self.view.display

    def event(self, watched, kind):
        self.assertFalse(self.view.display.eventFilter(watched, SimpleNamespace(type=lambda: kind)))

    def drain(self):
        while self.deferred:
            self.deferred.pop(0)()

    def check_edges(self, rect, expected, **opts):
        display = self.display()
        x, y, width, height = rect
        self.offer(1, owner="/field", rect=rect, **opts)
        self.label.show.assert_called_once()
        self.label.resize.assert_called_with(*expected[2:])
        self.label.move.assert_called_with(*expected[:2])
        self.event(self.label, self.events.Paint)
        self.drain()
        self.assertEqual(len(self.signals), 1)
        self.signals[0].setArguments.assert_called_once_with([":1.2", "/field", "1", True])
        for revision, clipped in enumerate(((x + 1, y, width, height), (x, y + 1, width, height)), 2):
            self.offer(revision, owner="/field", rect=clipped, **opts)
            self.assertIsNone(display.current)
            self.event(self.label, self.events.Paint)
            self.event(self.window, self.events.Expose)
            self.drain()
        self.label.show.assert_called_once()
        self.assertEqual(self.label.hide.call_count, 2)
        self.assertEqual(len(self.signals), 2)
        self.signals[1].setArguments.assert_called_once_with([":1.2", "/field", "1", False])

    def test_rightmost_pixel_cannot_confirm_the_complete_suffix(self):
        self.area = SimpleNamespace(right=lambda: 1919,
                                    contains=lambda x, y: 0 <= x < 1920 and 0 <= y < 1080)
        self.display()
        self.offer(1, owner="/field", rect=(1919, 100, 0, 16))
        self.event(self.label, self.events.Paint)
        self.drain()
        self.label.show.assert_not_called()
        self.assertEqual(self.signals, [])

    def test_full_centered_line_fits_on_negative_output(self):
        self.check_edges((-27, 772, 0, 40), (-27, 784, 27, 16))

    def test_terminal_uses_grid_span_instead_of_proportional_metrics(self):
        class Fixed(Mock):
            AbsoluteSpacing = 1

        self.module["QFontDatabase"].systemFont = lambda _: Fixed()
        self.module["QFontMetricsF"] = self.module["QFontMetrics"]
        self.check_edges((-30, 784, 10, 16), (-30, 784, 30, 16), monospace=True)

    def test_xwayland_editor_checks_height_before_x11_clipping(self):
        self.view.app.platformName = lambda: "xcb"
        self.view.app.screens = lambda: [self.screen]
        del self.view.hint_layer
        self.check_edges((602, 1156, 0, 24), (-25, 784, 25, 16), suffix_style={"ktexteditor": True})

    def test_xwayland_gtk_counts_ink_overhang_and_left_inset(self):
        self.view.app.platformName = lambda: "xcb"
        self.view.app.screens = lambda: [self.screen]
        del self.view.hint_layer
        gui = Mock()
        metrics = gui.QFontMetricsF.return_value
        metrics.height.return_value = 16
        metrics.horizontalAdvance.return_value = 25
        ink = metrics.tightBoundingRect.return_value
        ink.left.return_value, ink.right.return_value = -0.5, 25.25
        gtk = dict(family="Sans", points=10, weight=400, top=1156, height=24,
                   foreground=None, background=None)
        with patch.dict(sys.modules, {"PyQt6.QtCore": Mock(), "PyQt6.QtGui": gui,
                                      "PyQt6.QtWidgets": Mock()}):
            self.display()
            for rev, (x, top) in enumerate(((599, 1156), (600, 1156), (599, 1157)), 1):
                gtk["top"] = top
                self.offer(rev, owner="/field", rect=(x, top, 0, 24), suffix_style={"gtk": gtk})
                self.event(self.label, self.events.Paint)
                self.drain()
        self.label.resize.assert_called_once_with(27, 16)
        self.label.move.assert_called_once_with(-27, 784)
        self.label.show.assert_called_once()
        self.assertEqual([msg.setArguments.call_args.args[0][-1] for msg in self.signals], [True, False])

    def test_firefox_uses_the_fitted_font_before_clipping(self):
        fitted = object()
        metrics = self.module["QFontMetrics"]
        self.module["QFontMetrics"] = lambda f: (SimpleNamespace(horizontalAdvance=lambda _: 34)
                                                  if f is fitted else metrics(f))

        def render(label, _style, available, height, **_):
            label.font.return_value = fitted
            label.resize(min(34, available), height)

        with patch.dict(sys.modules, {"lay_kde_firefox_hint": SimpleNamespace(render_suffix=render)}):
            self.check_edges((-34, 784, 0, 16), (-34, 784, 34, 16), suffix_style={"font_family": "Sans"})

    def test_resize_after_paint_retires_before_the_delayed_report(self):
        self.display()
        self.label.size.return_value = (27, 16)
        self.offer(1, owner="/field")
        self.event(self.label, self.events.Paint)
        self.label.size.return_value = (1, 16)
        self.event(self.label, self.events.Resize)
        self.drain()
        self.label.hide.assert_called_once()
        self.assertEqual(self.signals, [])

    def test_paint_waits_for_exposure_then_retires_once(self):
        display = self.display()
        self.offer(1, owner="/test/a")
        self.window.isExposed.return_value = False
        self.event(self.label, self.events.Paint)
        self.drain()
        self.assertEqual(self.signals, [])
        self.window.isExposed.return_value = True
        self.event(self.window, self.events.Expose)
        self.assertEqual(self.signals, [])
        self.drain()
        self.event(self.label, self.events.Paint)
        self.drain()
        self.window.isExposed.return_value = False
        self.event(self.window, self.events.Expose)
        self.event(self.label, self.events.Hide)
        self.assertEqual(len(self.signals), 2)
        for msg, visible in zip(self.signals, (True, False)):
            self.assertEqual(msg.address, (":1.2", display.PATH, display.SERVICE, "Painted"))
            msg.setArguments.assert_called_once_with([":1.2", "/test/a", "1", visible])

    def test_delayed_callback_cannot_show_a_new_owner_or_a_closed_label(self):
        self.display()
        self.offer(3, owner="/test/a")
        self.event(self.label, self.events.Paint)
        self.offer(4, owner="/test/b")
        self.drain()
        self.assertEqual(self.signals, [])
        self.event(self.label, self.events.Paint)
        self.drain()
        self.offer(3, owner="/test/a")
        self.assertEqual(len(self.signals), 1)
        self.offer(5, owner="/test/b")
        self.event(self.label, self.events.Paint)
        self.event(self.label, self.events.Close)
        self.drain()
        self.assertEqual(len(self.signals), 2)
        for msg, visible in zip(self.signals, (True, False)):
            msg.setArguments.assert_called_once_with([":1.2", "/test/b", "4", visible])

    def test_no_display_claim_never_reports_paint(self):
        self.display(claimed=False)
        self.offer(1, owner="/test/a")
        self.event(self.label, self.events.Paint)
        self.drain()
        self.assertEqual(self.signals, [])
        self.label.show.assert_called_once()

    def test_missing_rect_or_surface_cannot_reuse_the_last_report(self):
        self.display()
        self.offer(1, owner="/test/a")
        self.event(self.label, self.events.Paint)
        self.drain()
        self.offer(2, owner="/test/a", rect=None)
        self.layer.place.return_value = False
        self.offer(3, owner="/test/a")
        self.event(self.label, self.events.Paint)
        self.drain()
        self.assertEqual(len(self.signals), 2)
        self.signals[1].setArguments.assert_called_once_with([":1.2", "/test/a", "1", False])
        self.assertEqual(self.label.hide.call_count, 2)

    def test_move_uses_final_line_and_revoked_offer_stays_hidden(self):
        self.offer(1)
        self.layer.place.assert_called_once_with(self.label, self.screen, -1190, 112)
        self.label.show.assert_called_once()
        self.offer(2, rect=None)
        self.label.hide.assert_called_once()
        self.offer(1, text="ект")
        self.layer.place.assert_called_once()
        self.label.show.assert_called_once()

    def test_unavailable_surface_suppresses_ordinary_and_fixed_editor(self):
        self.layer.place.return_value = False
        self.offer(1)
        self.offer(2, text="ект", suffix_style={"ktexteditor": True})
        self.assertEqual(self.label.hide.call_count, 2)
        self.assertEqual(self.layer.place.call_count, 2)
        self.label.show.assert_not_called()

    def test_margins_are_relative_to_the_output_and_reject_outside_points(self):
        cls = self.module["WaylandHintLayer"]
        layer = cls.__new__(cls)
        layer.margins = lambda *values: values
        layer.surface = Mock()
        layer.surface.setProperty.return_value = True
        self.assertTrue(layer.place(self.label, self.screen, -1190, 112))
        self.label.hide.assert_called_once()
        self.label.setScreen.assert_called_once_with(self.screen)
        layer.surface.setProperty.assert_called_once_with("margins", (90, 72, 0, 0))
        self.label.screen.return_value = self.screen
        self.assertTrue(layer.place(self.label, self.screen, -1280, 40))
        layer.surface.setProperty.assert_called_with("margins", (0, 0, 0, 0))
        self.label.hide.assert_called_once()
        self.assertFalse(layer.place(self.label, self.screen, 0, 40))
        self.assertFalse(layer.place(self.label, self.screen, -1190, 39))
        self.assertEqual(layer.surface.setProperty.call_count, 2)
        layer.surface.setProperty.return_value = False
        self.assertFalse(layer.place(self.label, self.screen, -1, 799))

    def test_missing_optional_binding_does_not_create_a_wayland_window(self):
        with patch.dict(sys.modules, {"PyQt6.QtQml": None}):
            layer = self.module["WaylandHintLayer"](self.label)
        self.assertFalse(layer.place(self.label, self.screen, -1190, 112))
        self.label.winId.assert_not_called()
        self.label.show.assert_not_called()


if __name__ == "__main__":
    unittest.main()
