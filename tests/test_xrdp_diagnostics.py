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

    def log(self, trace=True, rows=None):
        payload = base64.b64encode(gzip.compress(b'{"kind":"event"}\n')).decode()
        rows = [self.row, self.row] if rows is None else rows
        text = "RDPSRC 7\n"
        for i, row in enumerate(rows, 1):
            text += "RESULT " + json.dumps(row) + "\n"
            if trace:
                text += f"QA-EVENTS {i} {payload}\n"
        self.path.write_text(text + f"LAY END {len(rows)} {len(rows) + 1} []\n")

    def terminal_step(self, count, events):
        value = "private typo " if count == 1 else "private correction "
        return dict(count=count, events=events, text=value, expected=value,
                    mode=[["1", "lay-ime-ru"] for _ in range(count)])

    def test_terminal_ds04_final_only_pass_lacks_intermediate_transition(self):
        authorized = {"ibus_space_autocorrect///authorized": 1}
        steps = [self.terminal_step(0, authorized), self.terminal_step(2, authorized)]
        self.log(rows=[dict(name="DS04", status="PASS", steps=steps)])
        report = xrdp.report(self.path)
        self.assertEqual(report["counts"], dict(PASS=1, FAIL=0, BLOCKED=0, NOT_TESTED=1))
        self.assertEqual(report["groups"], [])
        _, redo = report["ds04_terminal_evidence"][1]
        self.assertEqual(redo["count"], 2)
        self.assertEqual(redo["finding"], "MISSING_INTERMEDIATE_TRANSITION")
        self.assertEqual(redo["undo_events"], 0)
        self.assertTrue(redo["final_matches"])

    def test_terminal_ds04_requires_initial_correction_on_each_line(self):
        zero = self.terminal_step(0, {"ibus_space_autocorrect///authorized": 1})
        one = self.terminal_step(1, {})
        two = self.terminal_step(2, {"ibus_space_autocorrect/rank//full_no_apply": 1})
        stale = self.terminal_step(2, {"double_shift_auto_undo": 2})
        self.log(rows=[dict(self.row, steps=[zero, one, two]), dict(self.row, steps=[zero, stale])])
        report = xrdp.report(self.path)
        self.assertEqual(report["counts"], dict(PASS=0, FAIL=2, BLOCKED=0, NOT_TESTED=1))
        lines = report["ds04_terminal_evidence"]
        self.assertEqual([line["finding"] for line in lines[1]],
                         ["EVENTS_CONSISTENT", "MISSING_EVIDENCE", "MISSING_INITIAL_CORRECTION"])
        self.assertEqual(lines[2][1]["finding"], "MISSING_EVIDENCE")

    def test_terminal_ds04_rank_counter_does_not_identify_the_corrected_word(self):
        rank_skip = {"ibus_space_autocorrect/rank//full_no_apply": 1}
        corrected = self.terminal_step(0, rank_skip)
        mixed_events = {
            **rank_skip,
            "ibus_space_autocorrect///authorized": 1,
            "double_shift_auto_undo": 2,
        }
        final = "private prefix correction "
        mixed = dict(self.terminal_step(2, mixed_events), text=final, expected=final)
        mismatch = dict(self.terminal_step(2, rank_skip), text="private initial typo ")
        self.log(rows=[dict(name="DS04", status="PASS", steps=[corrected, mixed]),
                       dict(self.row, steps=[mismatch])])
        lines = xrdp.report(self.path)["ds04_terminal_evidence"]
        for row, index, finding in ((1, 0, "MISSING_EVIDENCE"), (1, 1, "MISSING_EVIDENCE"),
                                    (2, 0, "MISSING_INITIAL_CORRECTION")):
            with self.subTest(row=row, index=index):
                self.assertEqual(lines[row][index]["finding"], finding)

    def test_terminal_ds04_consistent_events_keep_diagnostic_scope(self):
        steps = [self.terminal_step(count, {"ibus_space_autocorrect///authorized": 1,
                                            "double_shift_auto_undo": count})
                 for count in (0, 1, 2)]
        self.log(rows=[dict(self.row, steps=steps)])
        report = xrdp.report(self.path)
        lines = report["ds04_terminal_evidence"][1]
        self.assertEqual([(line["count"], line["undo_events"], line["finding"]) for line in lines],
                         [(0, 0, "EVENTS_CONSISTENT"), (1, 1, "EVENTS_CONSISTENT"),
                          (2, 2, "EVENTS_CONSISTENT")])
        self.assertTrue(lines[2]["ru_mode_preserved"])
        self.assertEqual(report["counts"]["FAIL"], 1)
        self.assertEqual(report["causal_evidence"], "REQUIRES_REVIEW")
        self.assertNotIn("private", json.dumps(report))

    def test_terminal_ds04_handles_malformed_steps_and_ignores_browser_steps(self):
        authorized = {"ibus_space_autocorrect///authorized": 1, "double_shift_auto_undo": 2}
        malformed = self.terminal_step(2, dict(authorized, double_shift_auto_undo="private"))
        unknown_mode = dict(self.terminal_step(2, authorized), mode=[None, "private"])
        browser_step = dict(text="private", mode=["1", "lay-ime-ru"], ms=20)
        self.log(rows=[dict(self.row, steps=[None, {"count": True}, malformed, unknown_mode]),
                       dict(self.row, steps=[browser_step])])
        report = xrdp.report(self.path)
        lines = report["ds04_terminal_evidence"]
        self.assertEqual(set(lines), {1})
        self.assertEqual([line["finding"] for line in lines[1]], ["MISSING_EVIDENCE"] * 2)
        self.assertNotIn("private", json.dumps(report))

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
