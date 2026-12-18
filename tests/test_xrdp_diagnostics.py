"""Offline observations must not change the original verdict."""
import base64
import gzip
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from native_diagnostics import xrdp
from test_lanes.compact import diagnostic


class XrdpTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name) / "run.log"
        self.row = dict(field="text", name="DS04", phase="shift2", expected="sample",
                        actual={"text": "private text"}, native_trace_complete=True, status="FAIL")

    def log(self, trace=True):
        payload = base64.b64encode(gzip.compress(b'{"kind":"event"}\n')).decode()
        text = "RDPSRC 7\n"
        for i in (1, 2):
            text += "RESULT " + json.dumps(self.row) + "\n"
            if trace:
                text += f"QA-EVENTS {i} {payload}\n"
        self.path.write_text(text + "LAY END 2 3 []\n")

    def test_group_actual_mismatch_keep_missing_and_hide_text(self):
        self.log()
        report = xrdp.report(self.path)
        self.assertEqual(report["counts"], dict(PASS=0, FAIL=2, BLOCKED=0, NOT_TESTED=1))
        self.assertEqual(report["groups"][0]["count"], 2)
        self.assertEqual(report["groups"][0]["assertion"], "FIELD_MISMATCH")
        self.assertNotIn("private text", json.dumps(report))
        self.assertNotIn("sample", json.dumps(report))

    def test_incomplete_and_duplicate_trace(self):
        self.row.update(name="probe-eight", gesture_starts=[1], releases=[2])
        self.log()
        self.assertEqual(xrdp.report(self.path)["groups"][0]["assertion"], "UNKNOWN")
        self.log(False)
        self.assertEqual(xrdp.report(self.path)["groups"][0]["assertion"], "UNKNOWN")
        self.log()
        original = self.path.read_text()
        for text in (original.replace("EVENTS 2", "EVENTS 1"), original.replace("2 3 []", "2 1 []"),
                     original.replace("2 3 []", "2 3 [Shift]"), original.replace("RDPSRC", "RFB")):
            self.path.write_text(text)
            with self.assertRaises(ValueError):
                xrdp.report(self.path)

    def test_infrastructure_and_counts(self):
        self.path.write_text('first_failure={"failure_block":"Failed to query AppArmor policy: Read-only file system"}')
        self.assertIn("TD-204", diagnostic(self.path))
        path = self.path.with_suffix(".json")
        path.write_text(json.dumps(dict(cases=[self.row], ends=["LAY END 1 1 []"],
                                        counts={"PASS": 1}, sha256={})))
        with self.assertRaises(ValueError):
            xrdp.report(path)

    def test_legacy_and_new_actor_errors(self):
        state = {"raw_text": "private"}
        for data in (dict(error=repr(dict(expected="other", actual=state))),
                     dict(expected="other", observed_at_failure=state)):
            self.row = dict(status="FAIL", native_trace_complete=True, **data)
            self.log()
            self.assertEqual(xrdp.report(self.path)["groups"][0]["assertion"], "FIELD_MISMATCH")

    def test_engine_hint_does_not_mask_later_mismatch(self):
        observations = [dict(text="A", focused=True, ts=i + .5,
                             mode=[str(i % 2), "lay-ime-ru"]) for i in range(8)]
        row = dict(status="FAIL", name="rapid-eight", native_trace_complete=True, word="active",
                   before_probe=[[["us", "ru"], 1]], observations=observations,
                   gesture_starts=list(range(8)), releases=[i + .2 for i in range(8)],
                   matched_targets=[dict(text="A")] * 8)
        with patch.object(xrdp.observer, "_gesture_routes", return_value=[None] * 8), \
                patch.object(xrdp.observer, "_route", return_value="ime_active_composition"):
            for change, expected in (({}, "CHECK_ENGINE_EXPECTATION"), ({"caret": 0}, "CARET_MISMATCH"),
                                     ({"selection": True}, "CARET_MISMATCH"), ({"mode": ["0", "lay-ime-ru"]}, "GROUP_MISMATCH"),
                                     ({"text": "B"}, "FIELD_MISMATCH")):
                observations[-1] = dict(text="A", focused=True, ts=7.5, mode=["1", "lay-ime-ru"])
                observations[-1].update(change)
                row["error"] = repr(observations)
                self.assertEqual(xrdp._first(row, [1])[0], expected)
