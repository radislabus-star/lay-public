"""Execute real runtime-control startup with isolated desktop command peers."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = Path(os.environ.get('LAY_TEST_RUNTIME_CONTROL', ROOT / 'scripts/lay-runtime-control.sh'))
STUB = r'''#!/usr/bin/python3
import json, os, sys
from pathlib import Path
p = Path(os.environ['STUB_STATE']); state = json.loads(p.read_text())
name, args = Path(sys.argv[0]).name, sys.argv[1:]
expected_bus = ('unix:path=' + os.environ['XDG_RUNTIME_DIR'] + '/bus'
                if name == 'systemctl' else 'unix:path=/nonexistent-isolated-bus')
if os.environ.get('DBUS_SESSION_BUS_ADDRESS') != expected_bus:
    sys.exit(88)
with Path(os.environ['STUB_LOG']).open('a') as f:
    f.write(json.dumps([name, *args]) + '\n')
if name == 'pgrep': sys.exit(1)
if name == 'lay-ime-setup': sys.exit(0)
if name == 'systemctl': sys.exit(0)
if name == 'gsettings':
    if args[0] == 'set':
        if state.get('write_failure'): sys.exit(7)
        state['system_map'] = True; p.write_text(json.dumps(state))
    else: print('false' if state.get('readback_failure') else str(state['system_map']).lower())
    sys.exit(0)
if name == 'gdbus':
    method = args[args.index('--method') + 1]
    if method.endswith('.getLayoutsList'):
        if state.get('map_failure'): sys.exit(8)
        layouts = state['layouts']
        if state.get('transient_map_reads', 0):
            state['transient_map_reads'] -= 1
            p.write_text(json.dumps(state))
            layouts = [['us', 'English', '']]
        print(repr(([tuple(row) for row in layouts],)))
    elif method.endswith('.getLayout'):
        print('(uint32 %d,)' % state['index'])
    elif method.endswith('.CurrentLayout'):
        if state['kde']: sys.exit(1)
        print(repr((state['engine'],)))
    elif method.endswith('.ActivateLayout'):
        if state['kde']: sys.exit(1)
        state['engine'] = args[-1]; p.write_text(json.dumps(state)); print('()')
    else: sys.exit(9)
    sys.exit(0)
if name == 'ibus':
    if len(args) > 1:
        state['engine'] = args[1]
        if state.get('concurrent_group_change') and args[1].startswith('lay-ime-'):
            state['index'] = 1 - state['index']
        p.write_text(json.dumps(state))
    else: print(state['engine'])
    sys.exit(0)
sys.exit(10)
'''


class KdeImeStartupTests(unittest.TestCase):
    def run_start(self, *, layouts=None, index=0, kde=True, action=('channel', 'ime'),
                  setup=False, profile=None, **extra):
        with tempfile.TemporaryDirectory(prefix='lay-kde-startup-') as directory:
            home = Path(directory)
            bin_dir = home / 'bin'; bin_dir.mkdir()
            for command in ('systemctl', 'gdbus', 'ibus', 'gsettings', 'pgrep'):
                path = bin_dir / command; path.write_text(STUB); path.chmod(0o755)
            if setup:
                helper = home / '.local/bin/lay-ime-setup'
                helper.parent.mkdir(parents=True)
                helper.write_text(STUB)
                helper.chmod(0o755)
            state = dict(layouts=layouts or [['us', 'English', ''], ['ru', 'Russian', '']],
                         index=index, kde=kde, engine='lay-ime-us', system_map=False, **extra)
            state_path, log = home / 'state.json', home / 'commands.jsonl'
            state_path.write_text(json.dumps(state))
            env = dict(os.environ, HOME=str(home), PATH=f'{bin_dir}:/usr/bin:/bin',
                       XDG_CONFIG_HOME=str(home), XDG_RUNTIME_DIR=str(home),
                       XDG_CURRENT_DESKTOP='KDE' if kde else 'GNOME',
                       XDG_SESSION_DESKTOP='', DESKTOP_SESSION='', DISPLAY=':999',
                       XAUTHORITY=str(home / 'authority'),
                       DBUS_SESSION_BUS_ADDRESS='unix:path=/nonexistent-isolated-bus',
                       STUB_STATE=str(state_path), STUB_LOG=str(log))
            env.pop('LAY_CONFIG_PATH', None)
            if profile:
                session = home / 'session.json'
                session.write_text(json.dumps({'text_backend': profile}))
                env['LAY_CONFIG_PATH'] = str(session)
                (home / 'lay').mkdir()
                (home / 'lay/config.json').write_text('{"text_backend": "uinput"}')
            result = subprocess.run(['bash', str(SCRIPT), *action], env=env,
                                    text=True, capture_output=True, timeout=12)
            if setup and action[0] not in ('daemon-start', 'daemon-stop', 'daemon-restart'):
                deadline = time.monotonic() + 1
                while 'lay-ime-setup' not in log.read_text() and time.monotonic() < deadline:
                    time.sleep(0.01)
            return result, json.loads(state_path.read_text()), [json.loads(s) for s in log.read_text().splitlines()]

    def test_td620_profile_aliases_select_the_daemons_backend_on_both_desktops(self):
        invalid = ("uinput", "\x1cime", "ime\x1d", "\x1eauto", "IBUS\x1f", "\ufeffime")
        for profile in ("IBUS", " input-method ", " ImE ", " AUTO ", "\x85IME\xa0", *invalid):
            for kde in (False, True):
                with self.subTest(kde=kde, profile=profile):
                    result, state, calls = self.run_start(kde=kde, action=("channel",), index=1, profile=profile)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    if profile in invalid:
                        self.assertTrue(state["engine"].startswith("xkb:"))
                        self.assertFalse(any(c[0] == "gsettings" for c in calls))
                    else:
                        self.assertEqual(state["engine"], "lay-ime-ru" if kde else "lay-ime-us")
                        self.assertEqual(any(c[0] == "gsettings" for c in calls), kde)

    def test_controller_reads_the_session_profile_instead_of_another_desktops_default(self):
        result, state, calls = self.run_start(action=('channel',), index=1, profile='ime')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(state['engine'], 'lay-ime-ru')
        self.assertTrue(state['system_map'])
        self.assertIn(['ibus', 'engine', 'lay-ime-ru'], calls)

    def test_current_named_layout_selects_matching_profile_without_setting_kde(self):
        for index, expected in ((0, 'lay-ime-us'), (1, 'lay-ime-ru')):
            with self.subTest(index=index):
                result, state, calls = self.run_start(index=index)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(state['engine'], expected)
                self.assertTrue(state['system_map'])
                self.assertEqual(state['index'], index)
                self.assertFalse(any('setLayout' in ' '.join(c) for c in calls))
                write = next(i for i, c in enumerate(calls) if c[:2] == ['gsettings', 'set'])
                first_source = next(i for i, c in enumerate(calls) if c[:2] == ['ibus', 'engine'] and len(c) == 3)
                self.assertLess(write, first_source)

    def test_reordered_and_additional_layouts_keep_the_user_map(self):
        layouts = [['de', 'German', ''], ['ru', 'Russian', 'phonetic'], ['us', 'English', 'intl']]
        result, state, _ = self.run_start(layouts=layouts, index=1)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(state['engine'], 'lay-ime-ru')
        self.assertEqual(state['layouts'], layouts)

    def test_transient_out_of_range_snapshot_settles_before_source_mutation(self):
        result, state, calls = self.run_start(index=1, transient_map_reads=2)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(state['engine'], 'lay-ime-ru')
        self.assertEqual(state['transient_map_reads'], 0)
        first_source = next(i for i, c in enumerate(calls)
                            if c[:2] == ['ibus', 'engine'] and len(c) == 3)
        reads = [c for c in calls[:first_source] if 'getLayoutsList' in ' '.join(c)]
        self.assertGreaterEqual(len(reads), 4)

    def test_map_change_between_list_and_index_is_retried(self):
        result, state, calls = self.run_start(index=0, transient_map_reads=1)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(state['engine'], 'lay-ime-us')
        self.assertEqual(state['transient_map_reads'], 0)
        first_source = next(i for i, c in enumerate(calls)
                            if c[:2] == ['ibus', 'engine'] and len(c) == 3)
        reads = [c for c in calls[:first_source] if 'getLayoutsList' in ' '.join(c)]
        self.assertGreaterEqual(len(reads), 4)

    def test_unsupported_ambiguous_invalid_or_unavailable_map_refuses_before_source_mutation(self):
        cases = [dict(layouts=[['de', 'German', '']]), dict(index=99),
                 dict(layouts=[['ru', 'Russian', ''], ['ru', 'Russian', 'phonetic']]),
                 dict(map_failure=True), dict(layouts=[['us', 'invalid']])]
        for case in cases:
            with self.subTest(case=case):
                result, _, calls = self.run_start(**case)
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse(any(c[:2] == ['ibus', 'engine'] and len(c) == 3 for c in calls))

    def test_failed_preference_write_or_readback_prevents_source_mutation(self):
        for option in ('write_failure', 'readback_failure'):
            with self.subTest(option=option):
                result, _, calls = self.run_start(**{option: True})
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse(any(c[:2] == ['ibus', 'engine'] and len(c) == 3 for c in calls))

    def test_concurrent_group_change_is_not_reported_as_startup_success(self):
        result, _, _ = self.run_start(concurrent_group_change=True)
        self.assertNotEqual(result.returncode, 0)

    def test_gnome_uses_existing_activation_without_kde_preparation(self):
        result, state, calls = self.run_start(kde=False)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(state['engine'], 'lay-ime-us')
        self.assertFalse(any(c[0] == 'gsettings' or 'org.kde.keyboard' in c for c in calls))

    def test_daemon_only_controls_do_not_prepare_or_change_sources(self):
        for action in ('daemon-start', 'daemon-stop', 'daemon-restart'):
            result, _, calls = self.run_start(action=(action,))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertTrue(all(c[0] == 'systemctl' for c in calls))

    def test_incomplete_ime_start_still_opens_setup_and_preserves_failure(self):
        result, _, calls = self.run_start(setup=True, map_failure=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual([c for c in calls if c[0] == 'lay-ime-setup'],
                         [['lay-ime-setup', '--show-if-needed']])

    def test_auto_channel_runs_the_same_setup_check(self):
        result, _, calls = self.run_start(setup=True, action=('channel', 'auto'))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual([c for c in calls if c[0] == 'lay-ime-setup'],
                         [['lay-ime-setup', '--show-if-needed']])

    def test_daemon_only_control_does_not_open_setup(self):
        result, _, calls = self.run_start(setup=True, action=('daemon-restart',))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(all(c[0] == 'systemctl' for c in calls))


class HintPaintTests(unittest.TestCase):
    def test_bad_paint_does_not_consume_a_revision(self):
        import runpy
        projection = runpy.run_path(str(ROOT / 'scripts/lay-kde-tray.py'))['InlineHintProjection']()
        projection.reset(':1.3')
        frame = dict(version=1, stream=':1.3', owner='/field', revision='2',
                     text='[вет]', rect=[80, 72, 0, 16], monospace=False)
        valid = dict(light=0x214fde, dark=0x8bfae1, background=None, underline=False)
        for bad in [dict(light=-1), dict(dark=1.5), dict(background='#fff'),
                    dict(underline=1), dict(light=True), dict(light=None),
                    dict(dark=0x1000000), dict(dark=None, light=None, underline=True)]:
            offered = dict(frame, paint={**valid, **bad})
            self.assertEqual(projection.apply(json.dumps(offered)), (False, None))
        offered = dict(frame, paint=valid)
        self.assertEqual(projection.apply(json.dumps(offered)), (True, offered))
        self.assertEqual(projection.apply(json.dumps(frame)), (False, None))

    def test_editor_suffix_honors_saved_paint_then_clears_the_mask(self):
        import importlib.util
        import sys
        if not any(importlib.util.find_spec(name) for name in ('PyQt6', 'PyQt5')):
            self.skipTest('requires PyQt5 or PyQt6')
        check = """
import math
import os
import runpy
import sys
try:
    from PyQt6.QtCore import QPoint, Qt
    from PyQt6.QtGui import QColor, QFont, QFontMetrics, QPalette
    from PyQt6.QtWidgets import QApplication, QLabel
except ImportError:
    from PyQt5.QtCore import QPoint, Qt
    from PyQt5.QtGui import QColor, QFont, QFontMetrics, QPalette
    from PyQt5.QtWidgets import QApplication, QLabel
sys.path.insert(0, 'scripts')
render = runpy.run_path('scripts/lay-kde-tray.py')['render_ktexteditor_suffix']
app = QApplication([])
roles = getattr(QPalette, 'ColorRole', QPalette)
palette = app.palette()
matte = QColor('#272c35')
palette.setColor(roles.Base, matte)
palette.setColor(roles.Text, QColor('#e9e9ee'))
app.setPalette(palette)
label = QLabel(None, getattr(Qt, 'WindowType', Qt).FramelessWindowHint)
label.setTextFormat(getattr(Qt, 'TextFormat', Qt).PlainText)
font = QFont('monospace')
font.setPixelSize(18)
rect = [100, 100, 0, QFontMetrics(font).height()]

def check_glyph_mask():
    actual = label.mask()
    label.clearMask()
    reference = label.grab().toImage()
    label.setMask(actual)
    scale = reference.devicePixelRatio()
    assert scale == float(os.environ['QT_SCALE_FACTOR']), scale
    assert reference.pixelColor(0, 0) == matte
    assert label.rect().contains(actual.boundingRect()), (scale, label.rect(), actual.boundingRect())
    # Reduce the independent device-pixel ink footprint to logical cells.
    expected = {(min(label.width() - 1, math.floor((x + 0.5) / scale)),
                 min(label.height() - 1, math.floor((y + 0.5) / scale)))
                for y in range(reference.height()) for x in range(reference.width())
                if reference.pixelColor(x, y) != matte}
    visible = {(x, y) for y in range(label.height()) for x in range(label.width())
               if actual.contains(QPoint(x, y))}
    assert expected and visible
    center = QPoint((min(x for x, _ in expected) + max(x for x, _ in expected)) // 2,
                    (min(y for _, y in expected) + max(y for _, y in expected)) // 2)
    assert (center.x(), center.y()) not in expected and not actual.contains(center), (scale, center)
    if scale == 1:
        assert visible == expected, (visible - expected, expected - visible)
    else:
        # A device-pixel edge can belong to either adjacent logical cell after rounding.
        for glyph, shape in ((expected, visible), (visible, expected)):
            assert all(any((x + dx, y + dy) in shape for dx in (-1, 0, 1) for dy in (-1, 0, 1))
                       for x, y in glyph), (scale, len(visible), len(expected))

for text, paint, css, masked in [
    ('[вет]', dict(light=None, dark=None, background=None, underline=False), 'border: none', True),
    ('O', dict(light=0x214fde, dark=0x8bfae1, background=None, underline=False), 'color: #8bfae1;', True),
    ('‹вет›', dict(light=0x123456, dark=0xfedcba, background=0x000102, underline=True), 'color: #fedcba;', False),
    ('вет', dict(light=0, dark=0, background=0xffffff, underline=False), 'color: #000000; background: #ffffff;', False),
]:
    render(label, QFont(font), QFontMetrics, text, rect, 180, paint)
    assert label.text() == text and css in label.styleSheet(), label.styleSheet()
    assert label.font().underline() == paint['underline']
    assert label.mask().isEmpty() != masked
    assert label.width() == QFontMetrics(label.font()).horizontalAdvance(text)
    if text == 'O':
        check_glyph_mask()
"""
        for scale in ('1', '1.5', '2'):
            with self.subTest(scale=scale):
                result = subprocess.run([sys.executable, '-c', check], cwd=ROOT, timeout=15,
                                        env={**os.environ, 'QT_QPA_PLATFORM': 'offscreen', 'QT_SCALE_FACTOR': scale},
                                        text=True, capture_output=True)
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_firefox_suffix_preserves_legacy_mask_and_profile_transitions_in_qt(self):
        import importlib.util
        import sys
        if not any(importlib.util.find_spec(name) for name in ('PyQt6', 'PyQt5')):
            self.skipTest('requires PyQt5 or PyQt6')
        check = """
import ast
import json
import math
import os
from pathlib import Path
import runpy
import sys
from types import SimpleNamespace
try:
    from PyQt6.QtCore import QPoint, Qt
    from PyQt6.QtGui import QColor, QFont, QFontMetrics, QPalette
    from PyQt6.QtWidgets import QApplication, QLabel
except ImportError:
    from PyQt5.QtCore import QPoint, Qt
    from PyQt5.QtGui import QColor, QFont, QFontMetrics, QPalette
    from PyQt5.QtWidgets import QApplication, QLabel

source = Path('scripts/lay-kde-tray.py')
sys.path.insert(0, str(source.parent))
tray = runpy.run_path(str(source))
view = next(node for node in ast.walk(ast.parse(source.read_bytes()))
            if isinstance(node, ast.ClassDef) and node.name == 'InlineHintView')
handler = next(node for node in view.body if isinstance(node, ast.FunctionDef) and node.name == 'receive')
handler.decorator_list.clear()
tray.update(QPoint=QPoint, QFont=QFont, QFontMetrics=QFontMetrics)
exec(compile(ast.Module(body=[handler], type_ignores=[]), str(source), 'exec'), tray)

app = QApplication(['lay-firefox-suffix-test'])
roles = getattr(QPalette, 'ColorRole', QPalette)
palette = app.palette()
palette.setColor(roles.Base, QColor('#272c35'))
palette.setColor(roles.Text, QColor('#e9e9ee'))
app.setPalette(palette)
label = QLabel(None, getattr(Qt, 'WindowType', Qt).FramelessWindowHint)
label.setTextFormat(getattr(Qt, 'TextFormat', Qt).PlainText)
projection = tray['InlineHintProjection']()
projection.reset(':1.3')
fixture = SimpleNamespace(app=app, label=label, projection=projection)
frame = dict(version=1, stream=':1.3', owner='/field', monospace=False,
             rect=[80, 72, 0, 24], suffix_style={'font_family': 'monospace'})

def offer(revision, text='OOO', **changes):
    tray['receive'](fixture, json.dumps(dict(frame, revision=str(revision), text=text, **changes)))
    app.processEvents()

def check_mask(matte, counters):
    mask = label.mask()
    assert not mask.isEmpty()
    assert label.rect().contains(mask.boundingRect()), (label.rect(), mask.boundingRect())
    label.clearMask()
    image = label.grab().toImage()
    label.setMask(mask)
    scale = image.devicePixelRatio()
    assert scale == float(os.environ['QT_SCALE_FACTOR']), scale
    assert image.pixelColor(0, 0) == matte
    ink = {(min(label.width() - 1, math.floor((x + 0.5) / scale)),
            min(label.height() - 1, math.floor((y + 0.5) / scale)))
           for y in range(image.height()) for x in range(image.width()) if image.pixelColor(x, y) != matte}
    shown = {(x, y) for y in range(label.height()) for x in range(label.width())
             if mask.contains(QPoint(x, y))}
    assert ink and shown
    for column in range(counters):
        center = ((2 * column + 1) * label.width() // (2 * counters), label.height() // 2)
        assert center not in ink and center not in shown, (scale, center)
    if scale == 1:
        assert shown == ink, (len(shown), len(ink))
    else:
        for glyph, shape in ((ink, shown), (shown, ink)):
            assert all(any((x + dx, y + dy) in shape for dx in (-1, 0, 1) for dy in (-1, 0, 1))
                       for x, y in glyph), (scale, len(shown), len(ink))

def check_legacy():
    assert 'color: #888888; background: #ffffff;' in label.styleSheet(), label.styleSheet()
    assert label.isVisible() and label.text() == 'OOO' and label.font().family() == 'monospace'
    assert (label.x(), label.y(), label.height()) == (80, 72, 24)
    assert label.width() == QFontMetrics(label.font()).horizontalAdvance(label.text())
    check_mask(QColor('#ffffff'), 3)

offer(1)
check_legacy()
offer(2, paint=dict(light=0, dark=0, background=0xffffff, underline=False))
assert 'color: #000000; background: #ffffff;' in label.styleSheet() and label.mask().isEmpty()
offer(3, text='[O]', paint=dict(light=None, dark=None, background=None, underline=False))
assert label.text() == '[O]' and 'color: #e9e9ee; background: #272c35;' in label.styleSheet()
check_mask(QColor('#272c35'), 1)
offer(4)
check_legacy()
offer(5, text='', rect=None)
assert not label.isVisible()
"""
        for scale in ('1', '1.5', '2'):
            with self.subTest(scale=scale):
                result = subprocess.run([sys.executable, '-c', check], cwd=ROOT, timeout=15,
                                        env={**os.environ, 'QT_QPA_PLATFORM': 'offscreen', 'QT_SCALE_FACTOR': scale},
                                        text=True, capture_output=True)
                self.assertEqual(result.returncode, 0, result.stderr)

    def _check_suffix_in_qt(self, check):
        import importlib.util
        import sys
        if not any(importlib.util.find_spec(name) for name in ('PyQt6', 'PyQt5')):
            self.skipTest('requires PyQt5 or PyQt6')
        setup = """
import ast
import json
import math
import os
from pathlib import Path
import runpy
import sys
from types import SimpleNamespace
try:
    from PyQt6.QtCore import QPoint, QRect, Qt
    from PyQt6.QtGui import QColor, QFont, QFontDatabase, QFontMetrics, QFontMetricsF, QPalette
    from PyQt6.QtWidgets import QApplication, QLabel
except ImportError:
    from PyQt5.QtCore import QPoint, QRect, Qt
    from PyQt5.QtGui import QColor, QFont, QFontDatabase, QFontMetrics, QFontMetricsF, QPalette
    from PyQt5.QtWidgets import QApplication, QLabel

source = Path('scripts/lay-kde-tray.py')
sys.path.insert(0, str(source.parent))
tray = runpy.run_path(str(source))
view = next(node for node in ast.walk(ast.parse(source.read_bytes()))
            if isinstance(node, ast.ClassDef) and node.name == 'InlineHintView')
handler = next(node for node in view.body if isinstance(node, ast.FunctionDef) and node.name == 'receive')
handler.decorator_list.clear()
tray.update(QPoint=QPoint, QFont=QFont, QFontDatabase=QFontDatabase,
            QFontMetrics=QFontMetrics, QFontMetricsF=QFontMetricsF)
exec(compile(ast.Module(body=[handler], type_ignores=[]), str(source), 'exec'), tray)

app = QApplication(['lay-terminal-mask-test'])
scale = app.primaryScreen().devicePixelRatio()
assert scale == float(os.environ['QT_SCALE_FACTOR']), scale
label = QLabel(None, getattr(Qt, 'WindowType', Qt).FramelessWindowHint)
label.setTextFormat(getattr(Qt, 'TextFormat', Qt).PlainText)
projection = tray['InlineHintProjection']()
projection.reset(':1.3')
fixture = SimpleNamespace(label=label, projection=projection, app=SimpleNamespace(
    platformName=lambda: 'xcb', screens=app.screens, screenAt=app.screenAt, font=app.font))
cell_width = round(9 * scale)
cell_height = 20
frame = dict(version=1, stream=':1.3', owner='/field', monospace=True,
             rect=[round(80 * scale), round(72 * scale), cell_width, round(cell_height * scale)])
revision = 0

def send_frame(text, **changes):
    global revision
    revision += 1
    tray['receive'](fixture, json.dumps(dict(frame, revision=str(revision), text=text, **changes)))
    app.processEvents()

def offer(text, **changes):
    send_frame(text, **changes)
    assert label.isVisible() and label.text() == text
    if fixture.app.platformName() == 'xcb':
        expected = (80, 72, round(cell_width * len(text) / scale), cell_height)
    else:
        x, y, width, height = frame['rect']
        expected = (x, y, width * len(text), height)
    assert (label.x(), label.y(), label.width(), label.height()) == expected

roles = getattr(QPalette, 'ColorRole', QPalette)
custom = dict(light=0x214fde, dark=0x8bfae1, background=None, underline=False)
brackets = dict(light=None, dark=None, background=None, underline=False)
contrast = dict(light=0, dark=0, background=0xffffff, underline=False)
"""
        for scale in ('1', '1.5', '2'):
            with self.subTest(scale=scale):
                result = subprocess.run([sys.executable, '-c', setup + check], cwd=ROOT, timeout=15,
                                        env={**os.environ, 'QT_QPA_PLATFORM': 'offscreen', 'QT_SCALE_FACTOR': scale},
                                        text=True, capture_output=True)
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_terminal_suffix_keeps_solid_ink_on_transparent_masks_in_qt(self):
        self._check_suffix_in_qt("""
def solid_mask(color, underline=False):
    mask = label.mask()
    assert not mask.isEmpty() and label.rect().contains(mask.boundingRect())
    assert not mask.contains(QPoint(0, 0))
    assert not mask.contains(QPoint(label.width() // 2, label.height() // 2)), 'the O counter is covered'
    image = label.grab().toImage()
    ratio = image.devicePixelRatio()
    colors = {image.pixelColor(math.floor((x + 0.5) * ratio), math.floor((y + 0.5) * ratio)).name()
              for y in range(label.height()) for x in range(label.width()) if mask.contains(QPoint(x, y))}
    assert colors == {color}, (color, sorted(colors)[:12], len(colors))
    assert label.font().underline() == underline
    return mask

for base, text_color, manual in (('#ffffff', '#151515', '#214fde'), ('#191b20', '#ededed', '#8bfae1')):
    palette = app.palette()
    palette.setColor(roles.Base, QColor(base))
    palette.setColor(roles.Text, QColor(text_color))
    app.setPalette(palette)
    offer('‹OOO›', paint=custom)
    bare = solid_mask(manual)
    offer('‹OOO›', paint=dict(custom, underline=True))
    assert not solid_mask(manual, underline=True).subtracted(bare).isEmpty()
    offer('[OOO]', paint=brackets)
    solid_mask('#808080')
    offer('OOO', paint=contrast)
    assert label.mask().isEmpty() and not label.font().underline()
    assert 'color: #000000; background: #ffffff;' in label.styleSheet()
    offer('OOO')
    assert label.mask().isEmpty() and not label.font().underline()
    assert 'color: #000000; background: #ffffff;' in label.styleSheet()
""")

    def test_terminal_suffix_remains_readable_without_a_visual_mask_in_qt(self):
        self._check_suffix_in_qt("""
attributes = getattr(Qt, 'WidgetAttribute', Qt)
label.setAttribute(attributes.WA_TranslucentBackground)
label.setAttribute(attributes.WA_NoSystemBackground, False)
clear_base = label.palette()
clear_base.setColor(roles.Window, QColor(0, 0, 0, 0))
label.setPalette(clear_base)

def stroke_in(pixels, ink, background):
    expected = QColor(ink).getRgb()[:3]
    if background is None:
        return sum(pixel.alpha() >= 128
                   and all(abs(a - b) <= 1 for a, b in zip(pixel.getRgb(), expected))
                   for pixel in pixels)
    base = QColor(background).getRgb()[:3]
    axis = [ink_channel - base_channel for ink_channel, base_channel in zip(expected, base)]
    length_squared = sum(channel ** 2 for channel in axis)

    def antialiased_stroke(pixel):
        if pixel.alpha() != 255:
            return False
        offset = [channel - base_channel for channel, base_channel in zip(pixel.getRgb(), base)]
        coverage = sum(a * b for a, b in zip(offset, axis)) / length_squared
        # A visible stroke can consist entirely of antialiased pixels at 1x.
        return (0.6 <= coverage <= 1.05
                and all(abs(a - coverage * b) <= 12 for a, b in zip(offset, axis)))

    return sum(antialiased_stroke(pixel) for pixel in pixels)

def visible_glyph_and_counter(ink, background):
    mask = label.mask()
    label.clearMask()
    image = label.grab().toImage()
    label.setMask(mask)
    width, height = image.width(), image.height()
    # Check both outer edges and the middle O where the terminal must show through.
    for x, y in ((0, 0), (width - 1, 0), (width // 2, height // 2)):
        pixel = image.pixelColor(x, y)
        if background is None:
            assert pixel.alpha() == 0, (fixture.app.platformName(), label.text(), x, y,
                                       'opaque background or counter', pixel.getRgb())
        else:
            assert pixel == QColor(background), (label.text(), x, y, pixel.getRgb())
    if background is None:
        assert mask.isEmpty(), 'Wayland must not depend on a window mask for its visual shape'
    pixels = (image.pixelColor(x, y) for y in range(height) for x in range(width))
    count = stroke_in(pixels, ink, background)
    assert count >= len(label.text()), (fixture.app.platformName(), label.text(), 'missing glyph', ink, count)

for base, text_color, manual, fill in (('#ffffff', '#151515', '#214fde', 0xe9f0f8),
                                      ('#191b20', '#ededed', '#8bfae1', 0x112237)):
    palette = app.palette()
    palette.setColor(roles.Base, QColor(base))
    palette.setColor(roles.Text, QColor(text_color))
    app.setPalette(palette)
    for platform in ('wayland', 'eglfs'):
        fixture.app.platformName = lambda: platform
        bare = None if platform == 'wayland' else base
        offer('[OOO]', paint=brackets)
        visible_glyph_and_counter('#808080', bare)
        offer('‹OOO›', paint=dict(custom, underline=True))
        visible_glyph_and_counter(manual, bare)
        assert label.font().underline()
        offer('mOm', paint=custom)
        visible_glyph_and_counter(manual, bare)
        offer('OOO', paint=dict(custom, background=fill))
        visible_glyph_and_counter(manual, f'#{fill:06x}')
        assert label.mask().isEmpty() and not label.font().underline()
        offer('[OOO]', paint=brackets)
        visible_glyph_and_counter('#808080', bare)
""")

    def test_terminal_small_grid_mask_keeps_neighboring_glyphs_separate_in_qt(self):
        self._check_suffix_in_qt("""
cell_width, cell_height = round(8 * scale), 15
frame['rect'][2:] = [cell_width, round(cell_height * scale)]

def painted_cells():
    mask = label.mask()
    assert not mask.isEmpty() and label.rect().contains(mask.boundingRect())
    assert not mask.contains(QPoint(0, 0))
    return {(x, y) for y in range(label.height()) for x in range(label.width())
            if mask.contains(QPoint(x, y))}

def check_fringe(cells):
    mask, css = label.mask(), label.styleSheet()
    label.clearMask()
    label.setStyleSheet('color: #000000; background: #ffffff; border: none; margin: 0; padding: 0;')
    raster = label.grab().toImage()
    label.setStyleSheet(css)
    label.setMask(mask)
    if raster.size() != label.size():
        raster = raster.scaled(label.size(), getattr(Qt, 'AspectRatioMode', Qt).IgnoreAspectRatio,
                               getattr(Qt, 'TransformationMode', Qt).SmoothTransformation)
    pale = {(x, y) for y in range(label.height()) for x in range(label.width())
            if 192 <= min(raster.pixelColor(x, y).getRgb()[:3]) < 255}
    assert pale and not cells & pale, (scale, 'pale antialias fringe became solid ink', len(cells & pale))

for base, paint in (('#ffffff', brackets), ('#191b20', custom)):
    palette = app.palette()
    palette.setColor(roles.Base, QColor(base))
    app.setPalette(palette)
    for text in ('[ерка]', '[OOO]'):
        offer(text, paint=paint)
        cells = painted_cells()
        for column in range(len(text)):
            assert any(x // 8 == column for x, _ in cells), (scale, text, column, 'missing glyph')
            if text[column] == 'O':
                assert (column * 8 + 4, cell_height // 2) not in cells, (scale, text, column, 'filled counter')
            if column:
                edge = column * 8
                assert not any((edge - 1, y) in cells and any((edge, y + dy) in cells for dy in (-1, 0, 1))
                               for y in range(cell_height)), (scale, text, column, 'joined glyphs')
        check_fringe(cells)
""")

    def test_xcb_editor_suffix_converts_physical_geometry_once_in_qt(self):
        self._check_suffix_in_qt("""
main = QRect(0, 0, 320, 240)
left = QRect(-800, 100, 320, 200)
screens = [SimpleNamespace(geometry=lambda area=area: area, devicePixelRatio=lambda: scale)
           for area in (main, left)]
lookups = []

def screen_at(point):
    lookups.append((point.x(), point.y()))
    return next((screen for screen in screens if screen.geometry().contains(point)), None)

fixture.app.screens = lambda: screens
fixture.app.screenAt = screen_at

def present(rect, style, expected):
    lookups.clear()
    send_frame('[ерка]', monospace=False, rect=rect, suffix_style=style, paint=brackets)
    if expected is None:
        assert not label.isVisible(), (scale, style, rect, label.geometry())
        return
    assert label.isVisible() and label.text() == '[ерка]', (scale, style, rect)
    assert (label.x(), label.y(), label.height()) == expected, (scale, style, rect, label.geometry(), expected)
    lookup_point = tuple(rect[:2]) if style is None else expected[:2]
    assert all(point == lookup_point for point in lookups), lookups

firefox = {'font_family': 'monospace'}
kate = {'ktexteditor': True}
firefox_rect = [round(34 * scale), round(133 * scale), 0, round(12 * scale)]
for style in (firefox, {'font_family': None}, {}):
    present(firefox_rect, style, (34, 133, 12))
    assert not label.mask().isEmpty()
present([round(202 * scale), round(195 * scale), 2, round(16 * scale)], kate, (202, 195, 16))

for style in (firefox, kate):
    present([-800 + math.floor(33 * scale) + 1, 100 + round(65 * scale), 0, round(16 * scale)],
            style, (-766, 165, 16))
    present([math.floor(319 * scale), round(100 * scale), 0, round(16 * scale)], style, (319, 100, 16))
    assert label.width() == 1
    present([round(320 * scale), round(100 * scale), 0, round(16 * scale)], style, None)
    if scale > 1:
        present([round(320 * scale) - 1, round(100 * scale), 0, round(16 * scale)], style, None)
    if scale == 2:
        present([40, 479, 0, 32], style, None)

theme_height = QFontMetrics(app.font()).height()
logical_box = round(40 / scale)
plain_height = min(logical_box, theme_height)
present([85, 110, 0, 40], None,
        (math.ceil(85 / scale), round(110 / scale) + (logical_box - plain_height) // 2, plain_height))
fixture.app.platformName = lambda: 'wayland'
for style in (firefox, kate):
    present([85, 110, 0, 18], style, (85, 110, 18))
plain_height = min(40, theme_height)
present([85, 110, 0, 40], None, (85, 110 + (40 - plain_height) // 2, plain_height))
send_frame('', rect=None)
assert not label.isVisible()
""")

    def test_xcb_plain_suffix_centers_physical_browser_rows_in_qt(self):
        self._check_suffix_in_qt("""
main = QRect(0, 0, 512, 384)
left = QRect(-900, 20, 384, 260)
screens = [SimpleNamespace(geometry=lambda area=area: area, devicePixelRatio=lambda: scale)
           for area in (main, left)]
fixture.app.screens = lambda: screens
fixture.app.screenAt = lambda point: next(
    (screen for screen in screens if screen.geometry().contains(point)), None)
theme_height = QFontMetrics(app.font()).height()

def present(rect, expected):
    send_frame('[ерка]', monospace=False, outlined=False, rect=rect, paint=brackets)
    if expected is None:
        assert not label.isVisible(), (scale, rect, label.geometry())
        return
    x, y, box = expected
    height = min(box, theme_height)
    assert label.isVisible() and label.text() == '[ерка]', (scale, rect)
    assert (label.x(), label.y(), label.height()) == (x, y + (box - height) // 2, height), (
        scale, rect, label.geometry(), expected)
    assert not label.mask().isEmpty()

for rect, expected in (
    ([68, 266, 0, 24], {1: (68, 266, 24), 1.5: (46, 177, 16), 2: (34, 133, 12)}),
    ([180, 424, 0, 50], {1: None, 1.5: (120, 283, 33), 2: (90, 212, 25)}),
    ([168, 330, 0, 32], {1: (168, 330, 32), 1.5: (112, 220, 21), 2: (84, 165, 16)}),
):
    present(rect, expected[scale])
present([-900 + math.floor(80 * scale) + 1, 20 + round(70 * scale), 0, round(40 * scale)],
        (-819, 90, 40))
send_frame('', rect=None)
assert not label.isVisible()
""")

    def test_xcb_editor_suffix_searches_next_screen_after_rounding_in_qt(self):
        self._check_suffix_in_qt("""
for first_area, second_area, rect, rejected in (
    (QRect(0, 0, 911, 512), QRect(1366, 0, 1024, 768), [1366, 100, 0, 24], (911, 67)),
    (QRect(0, 0, 512, 911), QRect(0, 1366, 1024, 768), [100, 1366, 0, 24], (67, 911)),
):
    first = SimpleNamespace(geometry=lambda: first_area, devicePixelRatio=lambda: 1.5)
    second = SimpleNamespace(geometry=lambda: second_area, devicePixelRatio=lambda: 1)
    assert tray['terminal_coordinates']([first, second], rect) == (first, *rejected, 1.5)
    for style in ({'font_family': None}, {'ktexteditor': True}):
        for screens in ([first, second], [second, first]):
            fixture.app.screens = lambda: screens
            send_frame('[ерка]', monospace=False, rect=rect, suffix_style=style, paint=brackets)
            assert label.isVisible(), (rect, style, screens)
            assert (label.x(), label.y(), label.height()) == (rect[0], rect[1], 24), label.geometry()
        fixture.app.screens = lambda: [first]
        send_frame('[ерка]', monospace=False, rect=rect, suffix_style=style, paint=brackets)
        assert not label.isVisible(), (rect, style, label.geometry())
""")

    def test_xcb_editor_suffix_clips_height_to_screen_bottom_in_qt(self):
        self._check_suffix_in_qt("""
screen = SimpleNamespace(geometry=lambda: QRect(0, 0, 512, 385), devicePixelRatio=lambda: 2)
fixture.app.screens = lambda: [screen]
for style in ({'font_family': 'monospace'}, {'ktexteditor': True}):
    for physical_y, y, height in ((738, 369, 16), (739, 370, 15)):
        send_frame('[ерка]', monospace=False, rect=[68, physical_y, 0, 31], suffix_style=style, paint=brackets)
        assert label.isVisible(), (physical_y, style)
        assert (label.x(), label.y(), label.height()) == (34, y, height), label.geometry()
        assert label.geometry().bottom() == screen.geometry().bottom()

font = QFont(app.font())
for pixels in (24, 12):
    font.setPixelSize(pixels)
    app.setFont(font)
    theme_height = QFontMetrics(app.font()).height()
    for physical_y, physical_height, y, box in ((738, 31, 369, 16), (739, 31, 370, 15), (747, 23, 374, 11)):
        send_frame('[ерка]', monospace=False, outlined=False, rect=[68, physical_y, 0, physical_height], paint=brackets)
        height = min(box, theme_height)
        expected = (34, y + (box - height) // 2, height)
        assert label.isVisible() and label.text() == '[ерка]', (physical_y, pixels)
        assert (label.x(), label.y(), label.height()) == expected, (physical_y, pixels, label.geometry(), expected)
        assert label.geometry().bottom() <= screen.geometry().bottom()
""")

    def test_xcb_editor_suffix_prefers_screen_away_from_fractional_edge_in_qt(self):
        self._check_suffix_in_qt("""
for top_area, top_scale, lower_area, lower_scale, rect, top_point, expected in (
    (QRect(0, 0, 512, 385), 2, QRect(0, 769, 1024, 768), 1,
     [68, 769, 0, 24], (34, 384), (68, 769, 24)),
    (QRect(-900, -1538, 512, 385), 4, QRect(-900, 0, 920, 640), 1.5,
     [-832, 0, 0, 24], (-883, -1154), (-854, 0, 16)),
):
    top = SimpleNamespace(geometry=lambda: top_area, devicePixelRatio=lambda: top_scale)
    lower = SimpleNamespace(geometry=lambda: lower_area, devicePixelRatio=lambda: lower_scale)
    assert tray['terminal_coordinates']([top, lower], rect) == (top, *top_point, top_scale)
    assert tray['terminal_coordinates']([lower, top], rect)[0] is lower
    assert tray['terminal_coordinates']([top], rect, require_logical_point=True) == (top, *top_point, top_scale)
    for style in ({'font_family': None}, {'ktexteditor': True}):
        for screens in ([top, lower], [lower, top]):
            fixture.app.screens = lambda: screens
            send_frame('[ерка]', monospace=False, rect=rect, suffix_style=style, paint=brackets)
            assert label.isVisible(), (rect, style)
            assert (label.x(), label.y(), label.height()) == expected, (rect, style, label.geometry(), expected)
""")


class FieldHintTests(unittest.TestCase):
    def test_widget_height_does_not_scale_up_text(self):
        import runpy
        line = runpy.run_path(str(ROOT / 'scripts/lay-kde-tray.py'))['field_hint_line']
        self.assertEqual(line(382, 32, 16), (390, 16))
        self.assertEqual(line(390, 16, 16), (390, 16))
        self.assertEqual(line(120, 12, 16), (120, 12))
        self.assertEqual(line(-50, 37, 17), (-40, 17))


class GtkHintTests(unittest.TestCase):
    def test_bad_gtk_style_does_not_consume_a_revision(self):
        import runpy
        projection = runpy.run_path(str(ROOT / 'scripts/lay-kde-tray.py'))['InlineHintProjection']()
        projection.reset(':1.3')
        gtk = dict(family='Sans', points=15, weight=400, top=359, height=30,
                   foreground=0xe5e5e5, background=0x202020)
        frame = dict(version=1, stream=':1.3', owner='/field', revision='2',
                     text='[вет]', rect=[80, 352, 0, 46], monospace=False,
                     suffix_style={'gtk': gtk})
        invalid_metrics = (
            {'family': ''}, {'family': ' \u2003 '}, {'family': 'A\x85B'}, {'family': '\ud800'},
            {'family': '数' * 129}, {'family': 12}, {'points': 4}, {'points': 197},
            {'points': 15.0}, {'points': True}, {'weight': 99}, {'weight': 1001},
            {'weight': False}, {'top': 349}, {'top': True}, {'height': 5}, {'height': 513},
            {'height': 42}, {'height': 30.0}, {'foreground': -1}, {'foreground': True},
            {'background': 0x1000000}, {'background': '#fff'}, {'extra': None},
        )
        invalid = [dict(frame, suffix_style={'gtk': {**gtk, **change}}) for change in invalid_metrics]
        for key in gtk:
            invalid.append(dict(frame, suffix_style={'gtk': {k: v for k, v in gtk.items() if k != key}}))
        invalid.extend((
            dict(frame, suffix_style={'gtk': None}),
            dict(frame, suffix_style={'gtk': gtk, 'font_family': 'Other'}),
            dict(frame, suffix_style={'gtk': gtk, 'ktexteditor': True}),
            dict(frame, monospace=True), dict(frame, outlined=True),
            dict(frame, rect=None), dict(frame, rect=[80, 352, 1, 46]),
            dict(frame, paint=dict(light=0, dark=0, background=None, underline=1)),
        ))
        for offered in invalid:
            with self.subTest(offered=offered):
                self.assertEqual(projection.apply(json.dumps(offered)), (False, None))
                self.assertEqual(projection.revision, -1)

        valid = dict(frame, suffix_style={'gtk': dict(gtk, family='数' * 128,
                     points=196, weight=1000, top=350, height=50, foreground=None, background=None)})
        self.assertEqual(projection.apply(json.dumps(valid)), (True, valid))
        self.assertEqual(projection.apply(json.dumps(frame)), (False, None))
        old = {key: value for key, value in frame.items() if key != 'suffix_style'}
        old['revision'] = '3'
        self.assertEqual(projection.apply(json.dumps(old)), (True, old))

    def test_gtk_coordinates_round_physical_row_edges(self):
        import runpy
        from types import SimpleNamespace
        locate = runpy.run_path(str(ROOT / 'scripts/lay-kde-tray.py'))['gtk_hint_coordinates']
        area = SimpleNamespace(x=lambda: -1024, y=lambda: 400,
                               width=lambda: 1024, height=lambda: 768)
        screen = SimpleNamespace(geometry=lambda: area, devicePixelRatio=lambda: 1.5)
        self.assertEqual(locate([screen], -903, 457, 459, 32), (screen, -943, 439, 22))
        self.assertEqual(locate([screen], -903, 457, 460, 32), (screen, -943, 440, 21))
        self.assertIsNone(locate([screen], -1025, 457, 459, 32))

    def test_gtk_suffix_uses_field_palette_geometry_and_glyph_mask_in_qt(self):
        import importlib.util
        import sys
        if not any(importlib.util.find_spec(name) for name in ('PyQt6', 'PyQt5')):
            self.skipTest('requires PyQt5 or PyQt6')
        check = """
import ast
import json
import math
import os
from pathlib import Path
import runpy
import sys
from types import SimpleNamespace
try:
    from PyQt6.QtCore import QPoint, Qt
    from PyQt6.QtGui import QColor, QFont, QFontMetrics, QFontMetricsF, QPalette
    from PyQt6.QtWidgets import QApplication, QLabel
except ImportError:
    from PyQt5.QtCore import QPoint, Qt
    from PyQt5.QtGui import QColor, QFont, QFontMetrics, QFontMetricsF, QPalette
    from PyQt5.QtWidgets import QApplication, QLabel

# Exercise the tray's frame handler without starting its D-Bus or menu services.
source = Path('scripts/lay-kde-tray.py')
tray = runpy.run_path(str(source))
view = next(node for node in ast.walk(ast.parse(source.read_text()))
            if isinstance(node, ast.ClassDef) and node.name == 'InlineHintView')
handler = next(node for node in view.body if isinstance(node, ast.FunctionDef) and node.name == 'receive')
handler.decorator_list.clear()
tray.update(QPoint=QPoint, QFont=QFont, QFontMetrics=QFontMetrics, QFontMetricsF=QFontMetricsF)
sys.path.insert(0, 'scripts')
exec(compile(ast.Module(body=[handler], type_ignores=[]), str(source), 'exec'), tray)

app = QApplication(['lay-gtk-suffix-test'])
app.setFont(QFont('Sans Serif', 8))
roles = getattr(QPalette, 'ColorRole', QPalette)
palette = app.palette()
palette.setColor(roles.Base, QColor('#f9f9f9'))
palette.setColor(roles.Text, QColor('#212121'))
app.setPalette(palette)
screen = app.primaryScreen()
scale = screen.devicePixelRatio()
assert scale == float(os.environ['QT_SCALE_FACTOR']), scale

def physical(pixel):
    return round(pixel * scale)

label = QLabel(None, getattr(Qt, 'WindowType', Qt).FramelessWindowHint)
label.setTextFormat(getattr(Qt, 'TextFormat', Qt).PlainText)
projection = tray['InlineHintProjection']()
projection.reset(':1.3')
fixture = SimpleNamespace(label=label, projection=projection, app=SimpleNamespace(
    screenAt=app.screenAt, screens=lambda: [screen], platformName=lambda: 'xcb', font=app.font))
frame = dict(version=1, stream=':1.3', owner='/field', text='[Дфу]',
             rect=[physical(80), physical(72), 0, physical(48)], monospace=False)
gtk = dict(family='Sans Serif', points=15, weight=400, top=physical(77), height=physical(30),
           foreground=0xedeeee, background=0x202020)
custom = dict(light=0x214fde, dark=0x8bfae1, background=None, underline=False)
plain = dict(light=None, dark=None, background=None, underline=False)

def offer(revision, **changes):
    tray['receive'](fixture, json.dumps(dict(frame, revision=str(revision), **changes)))
    app.processEvents()

def masked_ink(color, background=None, check_hole=False):
    assert f'color: {color};' in label.styleSheet(), label.styleSheet()
    mask = label.mask()
    assert not mask.isEmpty() and label.rect().contains(mask.boundingRect())
    assert not mask.contains(QPoint(0, 0))
    if check_hole:
        assert not mask.contains(mask.boundingRect().center()), mask.boundingRect()
    image = label.grab().toImage()
    ratio = image.devicePixelRatio()
    pixels = [image.pixelColor(math.floor((x + 0.5) * ratio), math.floor((y + 0.5) * ratio))
              for y in range(label.height()) for x in range(label.width()) if mask.contains(QPoint(x, y))]
    ink = QColor(color)
    if background is None:
        assert pixels and all(pixel == ink for pixel in pixels), set(pixel.name() for pixel in pixels)
        return

    # Subpixel antialiasing can blend every pixel of a thin stroke.
    matte = QColor(background)
    edges = [pixel for pixel in pixels if pixel not in (ink, matte)]
    assert edges, 'the glyph mask shows only hard-edged ink'
    for pixel in edges:
        assert all(min(a, b) <= value <= max(a, b)
                   for a, b, value in zip(ink.getRgb(), matte.getRgb(), pixel.getRgb())), pixel.name()
    if ratio == 1:
        assert matte not in pixels, 'the glyph mask exposes pixels with no ink'

offer(1, suffix_style={'gtk': gtk}, paint=custom)
masked_ink('#8bfae1', '#202020')
assert label.isVisible() and label.text() == frame['text'] and label.indent() == 0
assert (label.x(), label.y(), label.height()) == (80, 77, 30)
assert label.font().family() == gtk['family'] and label.font().pointSizeF() == 15
metrics = QFontMetricsF(label.font())
assert metrics.height() <= label.height()
ink = metrics.tightBoundingRect(label.text())
assert label.width() >= math.ceil(max(metrics.horizontalAdvance(label.text()), ink.right()) - min(0, ink.left()))

offer(2, suffix_style={'gtk': gtk}, paint=plain, text='O')
masked_ink('#edeeee', '#202020', check_hole=True)

bold = dict(gtk, family='Serif', points=21, weight=700, top=physical(72), height=physical(48))
offer(3, suffix_style={'gtk': bold}, paint=dict(custom, background=0xf5f5f5, underline=True))
assert 'color: #214fde; background: #f5f5f5;' in label.styleSheet(), label.styleSheet()
assert label.mask().isEmpty() and label.font().underline() and label.font().bold()
assert label.font().family() == 'Serif' and label.font().pointSizeF() == 21
assert (label.x(), label.y(), label.height()) == (80, 72, 48)

uncolored = dict(gtk, foreground=None, background=None)
offer(4, suffix_style={'gtk': uncolored}, paint=plain)
masked_ink('#212121')
assert not label.font().underline() and not label.font().bold()
offer(5, suffix_style={'gtk': uncolored}, paint=custom)
masked_ink('#214fde')

offer(6, suffix_style={'gtk': gtk})
assert 'color: #000000; background: #ffffff;' in label.styleSheet(), label.styleSheet()
assert label.mask().isEmpty() and label.font().pointSizeF() == 15 and label.height() == 30

def check_plain_row(x, y, widget_height):
    metrics = QFontMetrics(app.font())
    height = metrics.height()
    assert label.isVisible() and label.text() == frame['text']
    assert label.mask().isEmpty() and label.font().pointSizeF() == 8
    assert (label.x(), label.y(), label.height()) == (x, y + (widget_height - height) // 2, height)
    assert label.width() == metrics.horizontalAdvance(frame['text']) + 2

offer(7)
check_plain_row(80, 72, 48)
offer(8, suffix_style={'gtk': gtk}, paint=plain)
assert not label.mask().isEmpty()
fixture.app.platformName = lambda: 'wayland'
offer(9)
check_plain_row(physical(80), physical(72), physical(48))
offer(10, text='', rect=None)
assert not label.isVisible()
"""
        for scale in ('1', '1.5', '2'):
            with self.subTest(scale=scale):
                result = subprocess.run([sys.executable, '-c', check], cwd=ROOT, timeout=15,
                                        env={**os.environ, 'QT_QPA_PLATFORM': 'offscreen', 'QT_SCALE_FACTOR': scale},
                                        text=True, capture_output=True)
                self.assertEqual(result.returncode, 0, result.stderr)


class KTextEditorHintTests(unittest.TestCase):
    def test_editor_style_requires_an_exact_plain_frame(self):
        import runpy
        projection_type = runpy.run_path(str(ROOT / 'scripts/lay-kde-tray.py'))['InlineHintProjection']
        projection = projection_type()
        projection.reset(':1.8')
        frame = dict(version=1, stream=':1.8', owner='/field', revision='1',
                     text='ерка', rect=[80, 72, 0, 16], monospace=False)
        editor = {'ktexteditor': True}
        invalid = (
            {'suffix_style': [editor]},
            {'suffix_style': {'ktexteditor': False}},
            {'suffix_style': {'ktexteditor': 1}},
            {'suffix_style': {'ktexteditor': 'true'}},
            {'suffix_style': {'ktexteditor': None}},
            {'suffix_style': {**editor, 'font_family': 'Observed Font'}},
            {'suffix_style': {**editor, 'extra': None}},
            {'suffix_style': editor, 'monospace': True},
            {'suffix_style': editor, 'outlined': True},
        )
        for overrides in invalid:
            with self.subTest(overrides=overrides):
                self.assertEqual(projection.apply(json.dumps(dict(frame, **overrides))), (False, None))
                self.assertEqual(projection.revision, -1)

        valid = (
            {'suffix_style': editor, 'outlined': False},
            {},
            {'monospace': True},
            {'outlined': True},
            {'suffix_style': {'font_family': 'Observed Font'}},
        )
        for revision, overrides in enumerate(valid, start=1):
            with self.subTest(overrides=overrides):
                offered = dict(frame, revision=str(revision), **overrides)
                self.assertEqual(projection.apply(json.dumps(offered)), (True, offered))
        clear = dict(frame, revision=str(len(valid) + 1), text='', rect=None)
        self.assertEqual(projection.apply(json.dumps(clear)), (True, None))

    def test_editor_suffix_paints_fixed_font_at_caret_in_qt(self):
        import importlib.util
        import sys
        if not any(importlib.util.find_spec(name) for name in ('PyQt6', 'PyQt5')):
            self.skipTest('requires PyQt5 or PyQt6')
        check = """
import runpy
try:
    from PyQt6.QtCore import Qt
    from PyQt6.QtGui import QColor, QFont, QFontDatabase, QFontMetrics, QRegion
    from PyQt6.QtWidgets import QApplication, QLabel
except ImportError:
    from PyQt5.QtCore import Qt
    from PyQt5.QtGui import QColor, QFont, QFontDatabase, QFontMetrics, QRegion
    from PyQt5.QtWidgets import QApplication, QLabel
app = QApplication(['lay-editor-suffix-test'])
render = runpy.run_path('scripts/lay-kde-tray.py')['render_ktexteditor_suffix']
label = QLabel(None, getattr(Qt, 'WindowType', Qt).FramelessWindowHint)
label.setMask(QRegion(0, 0, 1, 1))
font = QFontDatabase.systemFont(getattr(QFontDatabase, 'SystemFont', QFontDatabase).FixedFont)
metrics = QFontMetrics(font)
suffix = 'ерка'
height = metrics.height()
render(label, QFont(font), QFontMetrics, suffix, [80, 72, 0, height], 200)
app.processEvents()
assert label.isVisible() and label.text() == suffix and label.mask().isEmpty()
assert (label.x(), label.y(), label.height()) == (80, 72, height)
assert label.font().family() == font.family() and label.font().weight() == font.weight()
assert label.font().pointSizeF() == font.pointSizeF() and label.font().pixelSize() == font.pixelSize()
assert label.width() == metrics.horizontalAdvance(suffix)
image = label.grab().toImage()
colors = [image.pixelColor(x, y) for y in range(image.height()) for x in range(image.width())]
assert QColor('#215e95') in colors
assert any(color.red() > 160 for color in colors)
line = metrics.height() + 1
render(label, QFont(font), QFontMetrics, suffix, [88, 98, 1, line], 200)
assert label.height() == line and label.x() == 88 and label.y() == 98
assert label.indent() == 0
assert QFontMetrics(label.font()).height() <= line + 1
assert label.width() == QFontMetrics(label.font()).horizontalAdvance(suffix)

short_height = metrics.height() - 1
render(label, QFont(font), QFontMetrics, suffix, [120, 115, 0, short_height], 7)
assert (label.x(), label.y(), label.width(), label.height()) == (120, 115, 7, short_height)
assert QFontMetrics(label.font()).height() <= short_height
"""
        result = subprocess.run([sys.executable, '-c', check], cwd=ROOT, timeout=15,
                                env={**os.environ, 'QT_QPA_PLATFORM': 'offscreen'},
                                text=True, capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr)


class TerminalHintTests(unittest.TestCase):
    def test_x11_terminal_grid_preserves_screen_origin_and_never_rounds_over_typed_text(self):
        import runpy
        from unittest.mock import Mock
        locate = runpy.run_path(str(ROOT / 'scripts/lay-kde-tray.py'))['terminal_coordinates']
        screen = Mock()
        screen.devicePixelRatio.return_value = 2.
        area = screen.geometry.return_value
        area.x.return_value, area.y.return_value = -1280, 100
        area.width.return_value, area.height.return_value = 640, 512
        self.assertEqual(locate([screen], [-1019, 514, 8, 15]), (screen, -1149, 307, 2.))
        self.assertEqual(locate([screen], [-21, 100, 8, 15]), (screen, -650, 100, 2.))
        self.assertIsNone(locate([screen], [0, 514, 8, 15]))
        screen.devicePixelRatio.return_value = 1.
        self.assertEqual(locate([screen], [-1019, 514, 8, 15]), (screen, -1019, 514, 1.))

    def test_terminal_hint_fits_measured_cells_in_qt(self):
        import importlib.util
        import sys
        if not any(importlib.util.find_spec(name) for name in ('PyQt6', 'PyQt5')):
            self.skipTest('requires PyQt5 or PyQt6')
        # A private Qt process avoids taking focus or sharing a QApplication.
        check = """
import runpy
try:
    from PyQt6.QtGui import QFontDatabase, QFontMetricsF, QGuiApplication
except ImportError:
    from PyQt5.QtGui import QFontDatabase, QFontMetricsF, QGuiApplication
app = QGuiApplication(['lay-terminal-grid-test'])
fit = runpy.run_path('scripts/lay-kde-tray.py')['fit_terminal_hint']
fixed = getattr(QFontDatabase, 'SystemFont', QFontDatabase).FixedFont
grids = ((8, 15, 1), (9, 18, 1), (10, 22, 1), (8, 15, 1.5), (8, 15, 2))
suffixes = ('ривет', 'ет', 'ello', '[вет]', '(lo)', '{end}', '‹вет›', '‹lo›')
for width, height, scale in grids:
    for text in suffixes:
        font = QFontDatabase.systemFont(fixed)
        actual = fit(font, QFontMetricsF, text, width, height, scale)
        expected = round(width * len(text) / scale)
        assert actual == expected, (text, width, height, scale, actual, expected)
        metrics = QFontMetricsF(font)
        for cells in range(1, len(text) + 1):
            advance = metrics.horizontalAdvance(text[:cells])
            assert abs(advance - width * cells / scale) < 0.25, (text, scale, cells, advance)
        assert metrics.height() <= round(height / scale)
        if scale == 2:
            assert font.bold()

for width, height in ((0, 0), (1, 16)):
    assert fit(QFontDatabase.systemFont(fixed), QFontMetricsF, 'abc', width, height) is None
for scale in (1, 1.5, 2):
    for text in ('漢', '＜vet＞', '«вет»', 'e\\u0301', 'a\\x00b', 'a\\tb', 'a\\nb', 'a\\x7fb'):
        assert fit(QFontDatabase.systemFont(fixed), QFontMetricsF, text, 8, 15, scale) is None, (text, scale)
"""
        result = subprocess.run([sys.executable, '-c', check], cwd=ROOT, timeout=15,
                                env={**os.environ, 'QT_QPA_PLATFORM': 'offscreen'},
                                text=True, capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == '__main__':
    unittest.main()
