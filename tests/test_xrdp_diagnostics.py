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
from native_diagnostics import receipts, xrdp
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

    def test_compact_evidence_locates_both_failures_and_only_post_toggle_samples(self):
        def field(n):
            return dict(kind="ibus_surrounding_text", text_chars=n, cursor_pos=n)
        stop = dict(kind="ibus_manual_toggle_rpc")
        traces = {1: [field(1), stop, field(7), field(16), stop], 2: [stop, field(16), stop]}
        rows = [self.row, self.row, dict(self.row, status="BLOCKED")]
        with patch.object(xrdp, "_load", return_value=(rows, traces, ["LAY END 3 4 []"], None, [])):
            report = xrdp.report(self.path)
        summary = receipts.compact_groups(report)
        self.assertIn("UNKNOWN_TRACE_ROWS=1", report["warnings"])
        self.assertEqual(report["counts"], dict(PASS=0, FAIL=2, BLOCKED=1, NOT_TESTED=1))
        self.assertEqual(summary["blocked_rows"], {"OBSERVATION_BLOCKED": [3]})
        group, = summary["failure_groups"]
        self.assertEqual(group["rows"], [1, 2])
        self.assertEqual(group["first_observation"]["minimum"], [3, 7, 7])
        self.assertEqual(group["other_minima"][2], [2, 16, 16])
        self.assertEqual(report["observations"][2]["between_last_two_replies"], [[2, 16, 16]])
        self.assertEqual(summary["additional_failure_rows"], 1)
        self.assertNotIn("private", json.dumps(report))

    def test_partial_stage_timing_unions_spans_and_keeps_unknowns(self):
        self.log()
        self.assertEqual(set(xrdp.report(self.path)["stages_ms"].values()), {None})
        self.row.update(focus_span=[1, 1.5], exercise_span=[2, 4], gesture_starts=[2.5],
                        releases=[2.8], steps=[{"ms": 123.45}])
        self.log()
        with self.path.open("a") as out:
            out.write("LAY-SPAN profile 0 0.6\nLAY-SPAN profile 0.4 0.8\n")
        stages = xrdp.report(self.path)["stages_ms"]
        self.assertEqual(stages, dict(guard=None, profile=800, launch=None, focus=500, exercise=2000,
                                      gesture=300, observation=123.45, cleanup=None))
        blocked = xrdp.stage_times([dict(status="BLOCKED", focus_span=[2, 2.5])], [])
        self.assertEqual(blocked["stages_ms"]["focus"], 500)
        self.assertIsNone(blocked["stages_ms"]["gesture"])
        with self.assertRaises(ValueError):
            xrdp.stage_times([], [("guard", 2, 1)])

    def test_partial_burst_retains_both_latency_sources_and_disjoint_total(self):
        trial = dict(exercise_span=[1, 5], gesture_starts=[1, 1.5], releases=[1.25, 1.75])
        data = xrdp.stage_times([dict(trial, name="rapid-eight", latencies_ms=[12, 14]),
                                 dict(trial, name="probe-eight", steps=[dict(ms=16)])], [])
        self.assertEqual(data["measured_union_ms"], 4000)
        self.assertEqual(data["stage_coverage"]["expected_gestures"], 16)
        self.assertEqual(data["stage_coverage"]["gestures"], 4)
        self.assertEqual(data["stage_coverage"]["observations"], 3)
        self.assertEqual(data["stage_coverage"]["observation_sources"],
                         {"mapped_dom_event": 2, "matched_field": 1})

    def test_interrupted_ds04_with_and_without_declared_plan(self):
        trial = dict(name="DS04", gesture_starts=[1], releases=[1.25])
        self.assertIsNone(xrdp.stage_times([trial], [])["stage_coverage"]["expected_gestures"])
        data = xrdp.stage_times([dict(trial, planned_gestures=2)], [])["stage_coverage"]
        self.assertEqual((data["gestures"], data["expected_gestures"]), (1, 2))

    def test_compact_keeps_first_failure_before_trimming_groups(self):
        groups = [dict(rows=[i], status="FAIL", assertion="UNKNOWN", count=1, phase=str(i))
                  for i in range(6, 0, -1)]
        summary = receipts.compact_groups(dict(groups=groups))
        self.assertEqual(summary["failure_groups"][0]["phase"], "1")
        self.assertEqual(summary["failure_groups"][-1]["rows"], [6])
        self.assertEqual(summary["additional_failure_rows"], 1)

    def test_legacy_and_new_actor_errors(self):
        state = {"raw_text": "private"}
        for data in (dict(error=repr(dict(expected="other", actual=state))),
                     dict(expected="other", observed_at_failure=state)):
            self.row = dict(status="FAIL", native_trace_complete=True, **data)
            self.log()
            self.assertEqual(xrdp.report(self.path)["groups"][0]["assertion"], "FIELD_MISMATCH")
            self.assertEqual(xrdp.report(self.path)["observations"][1]["observed_chars"], 7)
            self.assertEqual(xrdp.report(self.path)["observations"][1]["expected_chars"], 5)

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
