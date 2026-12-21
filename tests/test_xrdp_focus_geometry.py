import ast
from contextlib import nullcontext
import io
import json
import math
from pathlib import Path
import subprocess
from types import SimpleNamespace
import unittest
from unittest.mock import Mock


ACTOR = Path(__file__).resolve().parents[1] / "tests/manual/xrdp_focus.py"
SNAPSHOT_FIXTURE = """
const {source, states} = JSON.parse(require("node:fs").readFileSync(0, "utf8"));
const editor = {
  getBoundingClientRect: () => ({x: 0, y: 0, width: 475, height: 32}),
  value: "", selectionStart: 0, selectionEnd: 0, isContentEditable: false
};
editor.ownerDocument = {activeElement: editor, getSelection: () => ({})};
globalThis.document = {
  hasFocus: () => true,
  getElementById: () => ({
    getBoundingClientRect: () => ({x: 525, y: 449}),
    contentDocument: {getElementById: () => editor}
  })
};
globalThis.window = {
  pointerOrigin: [0, 85], screenX: 20, screenY: 10,
  outerWidth: 1240, innerWidth: 1200, outerHeight: 800, innerHeight: 683, devicePixelRatio: 1
};
const snapshot = new Function(source);
console.log(JSON.stringify(states.map(state => {
  Object.assign(window, state);
  return snapshot("iframe-input", false, false);
})));
"""


def load_actor_functions(client):
    """Load selected fixture definitions without starting the private actor."""
    names = {"js", "screen_point", "prepare", "native_prepare", "ObservationBlocked"}
    tree = ast.parse(ACTOR.read_text(encoding="utf-8"))
    snapshot = next(node for node in tree.body if isinstance(node, ast.Assign)
                    and isinstance(node.targets[0], ast.Name) and node.targets[0].id == "SNAP")
    render = next(node for node in tree.body if isinstance(node, ast.With)
                  and ast.unparse(node.items[0].context_expr) == "page.open('a')")
    functions = [node for node in tree.body if getattr(node, "name", None) in names]
    html = io.StringIO()
    scope = dict(client=client, math=math, json=json, page=SimpleNamespace(open=lambda _: nullcontext(html)))
    exec(compile(ast.Module(body=[snapshot, render, *functions], type_ignores=[]), str(ACTOR), "exec"), scope)
    return scope, html.getvalue()


class XrdpFocusGeometryTests(unittest.TestCase):
    def snapshots(self, client, *states):
        scope, html = load_actor_functions(client)
        self.assertIn("function snapshot(){\n" + scope["SNAP"] + "}", html)
        run = subprocess.run(
            ["node", "-e", SNAPSHOT_FIXTURE], input=json.dumps(dict(source=scope["SNAP"], states=states)),
            capture_output=True, text=True, timeout=10,
        )
        self.assertEqual(run.returncode, 0, run.stderr)
        return scope, json.loads(run.stdout)

    def test_firefox_iframe_click_and_setup_use_the_current_origin(self):
        scope, (before, after, scaled) = self.snapshots(
            "firefox",
            dict(mozInnerScreenX=0, mozInnerScreenY=85),
            dict(mozInnerScreenY=134, innerHeight=634),
            dict(mozInnerScreenX=10.25, mozInnerScreenY=134.25, devicePixelRatio=1.5),
        )
        self.assertEqual(scope["screen_point"](before), (762, 550))
        self.assertEqual(scope["screen_point"](scaled), (1159, 899))

        elapsed = 0.0

        def sleep(delay):
            nonlocal elapsed
            elapsed += delay

        extents = (525, 584, 475, 31)
        reply = {
            "GetMatches": ([("owner", "/field")],),
            "GetText": ("",),
            "GetExtents": (extents,),
        }
        commands = Mock()
        commands.check_output.return_value = "42"
        scope.update(
            time=SimpleNamespace(monotonic=lambda: elapsed, sleep=sleep),
            subprocess=commands, cmd=Mock(return_value="x:0 y:0"),
            js=Mock(return_value=after), focus=Mock(), xid="42", pid=42, result={},
            _a11y=object(), _native_pid=42, _native_app=("owner", "/app"),
            native_call=lambda _owner, _path, _interface, method, *_: reply[method],
            native_states=lambda: dict(
                focused=True, editable=True, showing=True, defunct=False, stale=False, readonly=False,
            ),
            projected_mail_value=lambda *_: False,
        )
        setup = scope["prepare"]("iframe-input")
        commands.check_call.assert_any_call(["xdotool", "mousemove", "762", "599", "click", "1"])
        self.assertEqual((setup["rect"], setup["setup_budget_ms"]), (extents, 750))

        scope["js"].return_value = before
        started = elapsed
        with self.assertRaisesRegex(scope["ObservationBlocked"], "native field geometry"):
            scope["native_prepare"]()
        self.assertAlmostEqual(elapsed - started, 0.76)

    def test_firefox_blocks_invalid_native_origin_even_with_pointer_sample(self):
        scope, (missing, invalid) = self.snapshots(
            "firefox", {}, dict(mozInnerScreenX=0, mozInnerScreenY="134"),
        )
        scope.update(time=SimpleNamespace(monotonic_ns=lambda: 1000), requests=Mock(), responses=Mock())
        for data in (missing, invalid, dict(screen=dict(x=0, y=None)), dict(screen=dict(x=True, y=134))):
            with self.subTest(origin=data["screen"]):
                scope["responses"].get.return_value = (1, data)
                with self.assertRaisesRegex(scope["ObservationBlocked"], "Firefox inner screen origin"):
                    scope["js"](scope["SNAP"], "iframe-input")

    def test_chrome_keeps_pointer_and_window_calibration(self):
        scope, (pointer, fallback) = self.snapshots(
            "chrome", dict(mozInnerScreenX=0, mozInnerScreenY=134, innerHeight=634),
            dict(pointerOrigin=None),
        )
        self.assertEqual(pointer["screen"], dict(x=0, y=85))
        self.assertEqual(scope["screen_point"](pointer), (762, 550))
        self.assertEqual(fallback["screen"], dict(x=40, y=176))
