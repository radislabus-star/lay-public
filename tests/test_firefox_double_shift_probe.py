"""Source checks of the manual observer; no browser or production IME launch."""
from html.parser import HTMLParser
from pathlib import Path
import csv
import subprocess
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
PAGE = ROOT / "tests/manual/firefox_double_shift.html"
PROOF = ROOT / "tests/manual/firefox_double_shift.test.cjs"
BROWSER_FIELDS = ("text", "search", "url", "tel", "email", "textarea", "rich", "plain",
                  "iframe-input", "iframe-rich")


class Fields(HTMLParser):
    def __init__(self):
        super().__init__()
        self.fields = []
        self.elements = {}

    def handle_starttag(self, tag, attrs):
        record = dict(attrs)
        if "data-field" in record:
            self.fields.append(record["data-field"])
        if "id" in record:
            if record["id"] in self.elements:
                raise ValueError("Duplicate editor ID: " + record["id"])
            self.elements[record["id"]] = (tag, record)


class FirefoxDoubleShiftProbeTests(unittest.TestCase):
    def worksheet(self, *args):
        run = subprocess.run([sys.executable, str(PAGE.with_name("window_checklist.py")),
                              "--session", "KDE XRDP", *args], capture_output=True,
                             text=True, timeout=10)
        self.assertEqual(run.returncode, 0, run.stderr)
        rows = list(csv.DictReader(run.stdout.splitlines(), delimiter="\t"))
        keys = {(r["target"], r["mode"], r["field"], r["case"]) for r in rows}
        self.assertEqual(len(keys), len(rows))
        for row in rows:
            self.assertEqual(row["session"], "KDE XRDP")
            self.assertEqual(row["status"], "NOT_TESTED")
            for name in ("focus", "caret_selection", "committed", "typed_ime", "suggestion",
                         "actual", "layout_next_key", "latency_ms", "first_failure", "evidence"):
                self.assertEqual(row[name], "")
            self.assertTrue(row["action"] and row["expected"])
        return rows

    def test_quick_worksheet_starts_with_shift_then_tab_per_target(self):
        rows = self.worksheet("--target", "Konsole/Bash", "--target", "Kitty/Bash",
                              "--target", "Kitty/Zsh")
        self.assertEqual(len(rows), 33)
        for target in ("Konsole/Bash", "Kitty/Bash", "Kitty/Zsh"):
            self.assertEqual([r["case"] for r in rows if r["target"] == target],
                             ["DS01", "DS02", "DS15", "DS16", "DS03", "DS04", "DS05",
                              "TAB01", "TAB02", "TAB03", "VIS01"])

    def test_full_worksheet_separates_fields_modes_and_actual_clients(self):
        rows = self.worksheet("--full", "--browser", "Firefox", "--browser", "Chrome",
                              "--target", "KWrite")
        self.assertEqual(len(rows), (2 * (3 * 10 + 1) + 1) * 35)
        expected_cases = [
            "DS01", "DS02", "DS15", "DS16", "DS03", "DS04", "DS05", "DS06", "DS07", "DS08",
            "DS09", "DS10", "DS11", "DS12", "DS13", "DS14",
            "TAB01", "TAB02", "TAB03", "TAB04", "TAB05", "TAB06", "VIS01",
            "SPC01", "SPC02", "SPC03", "SPC04", "SPC05", "SPC06",
            "HYP01", "HYP02", "HYP03", "EDIT01", "FOCUS01", "SAFE01",
        ]
        expected_windows = {("KWrite", "", "")}
        for browser in ("Firefox", "Chrome"):
            expected_windows.add((browser, "application", "whatsapp-web-draft"))
            expected_windows.update((browser, mode, field)
                                    for mode in ("normal", "private", "fullscreen")
                                    for field in BROWSER_FIELDS)
        cases_by_window = {}
        for row in rows:
            window = (row["target"], row["mode"], row["field"])
            cases_by_window.setdefault(window, []).append(row["case"])
        self.assertEqual(set(cases_by_window), expected_windows)
        for window, cases in cases_by_window.items():
            with self.subTest(window=window):
                self.assertEqual(cases, expected_cases)

        positions = [r for r in rows if r["case"] == "SPC01"]
        self.assertEqual(len(positions), 2 * (3 * 10 + 1) + 1)
        for word in ("ghbdtn", "дфн", "max", "ult", "tot", "rfr"):
            self.assertIn(word, positions[0]["action"])
        self.assertIn("the tot", positions[0]["expected"])
        self.assertNotIn("wechat-e", str(rows))

    def test_worksheet_refuses_an_empty_run(self):
        run = subprocess.run([sys.executable, str(PAGE.with_name("window_checklist.py")),
                              "--session", "KDE XRDP"], capture_output=True, text=True, timeout=10)
        self.assertNotEqual(run.returncode, 0)
        self.assertEqual(run.stdout, "")

    def test_observer_semantic_contract(self):
        result = subprocess.run(["node", "--test", "--test-reporter=tap", str(PROOF)], cwd=ROOT,
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        counts = dict(re.findall(r"^# (tests|pass|fail|skipped) (\d+)$", result.stdout, re.M))
        self.assertEqual(counts, {"tests": "66", "pass": "66", "fail": "0", "skipped": "0"}, result.stdout)

    def test_page_has_all_ten_expected_field_cards(self):
        parser = Fields()
        parser.feed(PAGE.read_text())
        self.assertEqual(parser.fields, list(BROWSER_FIELDS))
        for field in ["text", "search", "url", "tel", "email"]:
            tag, attrs = parser.elements[field]
            self.assertEqual((tag, attrs.get("type")), ("input", field))
        self.assertEqual(parser.elements["textarea"][0], "textarea")
        for field, mode in [("rich", "true"), ("plain", "plaintext-only")]:
            tag, attrs = parser.elements[field]
            self.assertEqual((tag, attrs.get("contenteditable")), ("div", mode))
        for field, expected in [("iframe-input", ("input", "text", None)),
                                ("iframe-rich", ("div", None, "true"))]:
            tag, attrs = parser.elements[field]
            self.assertEqual(tag, "iframe")
            nested = Fields()
            nested.feed(attrs["srcdoc"])
            editor_tag, editor_attrs = nested.elements["field"]
            self.assertEqual((editor_tag, editor_attrs.get("type"), editor_attrs.get("contenteditable")), expected)

    def test_case_catalog_loads_before_the_observer(self):
        page = PAGE.read_text()
        parser = Fields()
        parser.feed(page)
        self.assertEqual(parser.elements["test-case"][0], "select")
        self.assertLess(page.index('src="browser_ime_cases.js"'),
                        page.index('src="firefox_double_shift.js"'))
        result = subprocess.run(["node", "-e",
                                 "const c=require('./tests/manual/browser_ime_cases.js');console.log(JSON.stringify(c.CASES.map(x=>x.id)));"],
                                cwd=ROOT, capture_output=True, text=True, timeout=10)
        self.assertEqual(result.returncode, 0, result.stderr)
        import json
        self.assertEqual(json.loads(result.stdout), ["greeting", "short", "long", "mixed-case", "previous-word", "english-first", "hyphen",
                        "space-en-ru", "space-ru-en", "clean-en", "typo-undo", "moved-boundary", "completion-tab",
                        "caret-edit", "selection-replace", "focus-return",
                        "typo-cycle", "layout-cycle", "completion-tab-second", "completion-tab-next",
                        "short-first", "short-context", "hyphen-clean", "hyphen-flip",
                        "hint-shift", "hint-shift-second"])

    def test_chrome_entry_uses_the_same_page_and_observer(self):
        entry = (ROOT / "tests/manual/chrome_double_shift.html").read_text()
        self.assertIn('content="0;url=firefox_double_shift.html?browser=chrome"', entry)
        self.assertIn('href="firefox_double_shift.html?browser=chrome"', entry)
        page = PAGE.read_text()
        self.assertIn('id="sequence"', page)
        self.assertIn('value="burst5"', page)
        self.assertIn('id="speed"', page)


if __name__ == "__main__":
    unittest.main()
