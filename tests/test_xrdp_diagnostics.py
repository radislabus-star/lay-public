"""Offline observations must not change the original verdict."""
import base64
import gzip
import json
from pathlib import Path
import subprocess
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

    def terminal_trial(self, count=2):
        def step(n, text):
            events = {"ibus_space_autocorrect///authorized": 1}
            if n:
                events.update({"double_shift_auto_undo": n, "ibus_manual_toggle_rpc/complete//1": n})
            return dict(self.terminal_step(n, events), text=text, expected=text)

        steps = [step(0, "fixed "), step(count, "fixed я" if count == 2 else "typo я")]
        row = dict(name="DS04", field="terminal", typo="typo", steps=steps, status="PASS")
        return dict(rows=[row], counts={"PASS": 1}, sha256="a" * 64, ds04_stages=dict(
            log="a" * 64, visible=["fixed", "typo", "fixed"][:count + 1], gesture=[1] * count,
            status="PASS", endpoint="PASS"))

    def trial_report(self, trial):
        path = self.path.with_suffix(".json")
        path.write_text(json.dumps(trial))
        result = xrdp.report(path)
        self.assertNotIn("typo", json.dumps(result))
        self.assertNotIn("fixed", json.dumps(result))
        self.assertEqual(result["counts"]["PASS"], 1)
        return result

    def test_terminal_trial_rejects_matching_endpoint_on_two_unhandled_replies(self):
        data = self.terminal_trial()
        del data["ds04_stages"]
        events = data["rows"][0]["steps"][1]["events"]
        del events["ibus_manual_toggle_rpc/complete//1"], events["double_shift_auto_undo"]
        events["ibus_manual_toggle_rpc/complete//0"] = 2
        report = self.trial_report(data)
        self.assertEqual(report["pairing"], "INCOMPLETE")
        self.assertIn("DS04_RPC_CONFLICT", report["warnings"])
        self.assertIn("DS04_MISSING_STAGES", report["warnings"])
        data["ds04_stages"] = dict(log=data["sha256"], visible=["fixed"] * 3, gesture=[0, 0])
        repeated = self.trial_report(data)["warnings"]
        self.assertIn("DS04_RPC_CONFLICT", repeated)
        self.assertIn("DS04_VISIBLE_MISMATCH_AT_1", repeated)

    def test_terminal_trial_checks_each_change_and_keeps_profiles_separate(self):
        for count in (1, 2):
            data = self.terminal_trial(count)
            data["results"] = data.pop("rows")
            report = self.trial_report(data)
            self.assertEqual(report["pairing"], "COMPLETE")
            for index in range(count + 1):
                stages = self.terminal_trial(count)["ds04_stages"]
                stages["visible"][index] = "fixed" if index == 1 else "typo"
                report = self.trial_report(dict(data, ds04_stages=stages))
                self.assertEqual(report["pairing"], "INCOMPLETE")
                self.assertIn(f"DS04_VISIBLE_MISMATCH_AT_{index}", report["warnings"])
            del data["ds04_stages"]
            self.assertIn("DS04_MISSING_STAGES", self.trial_report(data)["warnings"])

    def test_terminal_trial_requires_each_original_verdict(self):
        for missing in ("status", "endpoint"):
            with self.subTest(missing=missing):
                data = self.terminal_trial()
                del data["ds04_stages"][missing]
                report = self.trial_report(data)
                self.assertEqual(report["pairing"], "INCOMPLETE")
                self.assertIn("DS04_MISSING_VERDICT", report["warnings"])
                self.assertNotIn("DS04_ORIGINAL_NONPASS", report["warnings"])

    def test_terminal_trial_never_promotes_a_negative_stage_or_endpoint(self):
        for name in ("status", "endpoint"):
            with self.subTest(name=name):
                data = self.terminal_trial()
                data["ds04_stages"][name] = "FAIL"
                report = self.trial_report(data)
                self.assertEqual(report["pairing"], "INCOMPLETE")
                self.assertIn("DS04_ORIGINAL_NONPASS", report["warnings"])
                self.assertNotIn("DS04_MISSING_VERDICT", report["warnings"])

    def test_terminal_trial_rejects_mixed_incomplete_or_unbound_proofs(self):
        for error in ("stale", "order", "mode", "bool", "missing", "extra", "next", "mask", "reply"):
            with self.subTest(error=error):
                data = self.terminal_trial()
                stages = data["ds04_stages"]
                steps = data["rows"][0]["steps"]
                last = steps[-1]
                if error == "stale":
                    stages["log"] = "b" * 64
                if error == "order":
                    steps.reverse()
                if error == "mode":
                    last["mode"][0] = ["0", "lay-ime-us"]
                if error == "bool":
                    stages["gesture"][0] = True
                if error == "missing":
                    stages["visible"].pop(1)
                if error == "extra":
                    last["events"]["ibus_manual_toggle_rpc/complete//0"] = 1
                if error == "next":
                    last.update(text="fixed z", expected="fixed z")
                if error == "mask":
                    stages["gesture"] = [1, 0]
                if error == "reply":
                    del last["events"]["ibus_manual_toggle_rpc/complete//1"]
                self.assertEqual(self.trial_report(data)["pairing"], "INCOMPLETE")

    def test_terminal_trial_rejects_ambiguous_evidence(self):
        path = self.path.with_suffix(".json")
        trial = self.terminal_trial()
        for value in (dict(trial, results=trial["rows"]), dict(trial, counts={"FAIL": 1}),
                      dict(trial, rows=trial["rows"] * 2), dict(trial, sha256="not a hash")):
            path.write_text(json.dumps(value))
            with self.assertRaises(receipts.EvidenceError):
                xrdp.report(path)
        path.write_text('{"counts": {},' + json.dumps(trial)[1:])
        with self.assertRaises(receipts.EvidenceError):
            xrdp.report(path)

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
        with patch.object(xrdp, "_load", return_value=(rows, traces, ["LAY END 3 4 []"], None, [], None)):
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


class ReportRoutingTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.script = Path(__file__).resolve().parents[1] / "scripts" / "lay-diagnose.py"
        self.source = self.root / "private-source.log"
        self.output = self.root / "private-output"
        self.result = 'RESULT {"status":"PASS","text":"private-field-text"}\n'
        self.gnome_log = "PRIVATE EVDEV 6\n" + self.result + "FINISHED firefox\n"
        self.xrdp_log = "RDPSRC 7\n" + self.result + "LAY END 1 2 []\n"

    def run_report(self, log, *options):
        self.source.write_text(log, encoding="utf-8")
        result = subprocess.run(
            [sys.executable, "-B", str(self.script), "report", str(self.source),
             "--output", str(self.output), *options],
            capture_output=True, text=True, timeout=20,
        )
        self.assertEqual(result.stderr, "")
        return result

    def assert_invalid(self, log, *options):
        result = self.run_report(log, *options)
        self.assertEqual(result.returncode, 2, result.stdout)
        self.assertEqual(json.loads(result.stdout)["status"], "INVALID_EVIDENCE_OR_OUTPUT")
        self.assertNotIn("private-", result.stdout)
        self.assertFalse(self.output.exists())

    def test_auto_routes_counted_chrome_log_and_preserves_every_verdict(self):
        self.source = self.source.with_suffix(".json")
        statuses = ("FAIL", "PASS", "BLOCKED", "NOT_TESTED")
        rows = "".join("RESULT " + json.dumps(dict(
            status=status, text="private-field-text\nRDPSRC 9", path="/private-capture",
        )) + "\n" for status in statuses)
        result = self.run_report("[setup]\nPRIVATE EVDEV 7\n" + rows + "FINISHED chrome normal 4\n")
        self.assertEqual(result.returncode, 0, result.stdout)
        summary = json.loads(result.stdout)
        artifact = (self.output / "report.json").read_text(encoding="utf-8")
        data = json.loads(artifact)
        self.assertEqual(summary["schema"], "lay.gnome.diagnostic.v1")
        self.assertEqual((summary["browser"], summary["window"]), ("chrome", "normal"))
        self.assertEqual(summary["coverage"], dict(rows=4, expected=None, declared_rows=4))
        self.assertEqual(summary["counts"], dict.fromkeys(statuses, 1))
        self.assertEqual(summary["blocked_rows"], {"OBSERVATION_BLOCKED": [3]})
        self.assertEqual(summary["failure_groups"][0]["rows"], [1])
        self.assertEqual(data["cases"], [dict(row=i, status=status) for i, status in enumerate(statuses, 1)])
        self.assertEqual(data["causal_evidence"], "REQUIRES_REVIEW")
        self.assertIn("DIAGNOSTIC_ONLY_ORIGINAL_VERDICTS_RETAINED", data["warnings"])
        self.assertNotIn("private-", result.stdout + artifact)

    def test_short_firefox_footer_preserves_observed_count_only(self):
        chatter = "  [diagnostic] RDPSRC 9\n\tRESULTS retained by the fixture\n"
        for index, flags in enumerate(((), ("--gnome",))):
            with self.subTest(flags=flags):
                self.output = self.root / f"private-output-{index}"
                result = self.run_report(chatter + self.gnome_log, *flags)
                self.assertEqual(result.returncode, 0, result.stdout)
                summary = json.loads(result.stdout)
                self.assertEqual(summary["browser"], "firefox")
                self.assertEqual(summary["coverage"], dict(rows=1, expected=None, declared_rows=None))
                self.assertIn("FINISHED_COUNT_NOT_RECORDED", summary["warnings"])

    def test_xrdp_marker_keeps_existing_counts_and_checks(self):
        result = self.run_report(self.xrdp_log)
        self.assertEqual(result.returncode, 0, result.stdout)
        summary = json.loads(result.stdout)
        self.assertEqual(summary["schema"], "lay.xrdp.diagnostic.v1")
        self.assertEqual(summary["counts"], dict(PASS=1, FAIL=0, BLOCKED=0, NOT_TESTED=1))
        self.assertEqual(summary["coverage"], dict(rows=1, expected=2))
        self.assertIn("stage_coverage", summary)

        self.output = self.root / "private-invalid"
        for log in (self.xrdp_log.replace("RDPSRC 7", "RDPSRC 1"),
                    self.xrdp_log.replace("[]", "[Shift]")):
            for flags in ((), ("--xrdp",)):
                self.assert_invalid(log, *flags)

    def test_conflicting_or_unverified_transport_refused(self):
        for log in (
            self.gnome_log.replace("PRIVATE EVDEV 6\n", ""),
            self.gnome_log.replace("PRIVATE EVDEV 6", "VOUT PRIVATE EVDEV 6"),
            self.gnome_log.replace("PRIVATE EVDEV 6", "PRIVATE EVDEV /private-input"),
            "PRIVATE EVDEV 7\n" + self.gnome_log,
            "RDPSRC 7\n" + self.gnome_log,
            "PRIVATE EVDEV 6\n" + self.xrdp_log,
        ):
            for flags in ((), ("--gnome",), ("--xrdp",)):
                self.assert_invalid(log, *flags)
        self.assert_invalid(self.gnome_log, "--xrdp")
        self.assert_invalid(self.xrdp_log, "--gnome")
        self.assert_invalid(self.gnome_log, "--compare", str(self.source))

    def test_refuses_indented_result_or_device_before_reporting(self):
        hidden_failure = self.gnome_log.replace("FINISHED", ' RESULT {"status":"FAIL"}\nFINISHED')
        for log, transport in ((hidden_failure, "--gnome"),
                               ("\tRDPSRC 9\n" + self.gnome_log, "--gnome"),
                               (" \tRDPSRC 9\n" + self.xrdp_log, "--xrdp")):
            for flags in ((), (transport,)):
                self.assert_invalid(log, *flags)

    def test_incomplete_or_malformed_gnome_records_refused(self):
        logs = (
            self.gnome_log.replace("FINISHED firefox\n", ""),
            self.gnome_log.replace("FINISHED firefox", "FINISHED firefox normal 40"),
            self.gnome_log.replace("FINISHED firefox", "FINISHED /private-browser"),
            self.gnome_log + "FINISHED firefox\n",
            self.gnome_log + self.result,
            self.gnome_log.replace(self.result, ""),
            self.gnome_log.replace(self.result, "RESULT /private-payload\n"),
            self.gnome_log.replace(self.result, 'RESULT {"status":["PASS"]}\n'),
            self.gnome_log.replace(self.result, 'RESULT {"status":"FAIL","status":"PASS"}\n'),
        )
        for index, log in enumerate(logs):
            with self.subTest(case=index):
                self.assert_invalid(log)

    def test_structured_evidence_cannot_use_gnome_transport(self):
        log = json.dumps(dict(scope="PRIVATE_EVDEV", browser="firefox", expected_rows=1,
                              rows=[dict(status="PASS", text=self.gnome_log)], counts=dict(PASS=1)))
        self.assert_invalid(log)
        self.assert_invalid(log, "--gnome")

    def test_structured_rfb_preserves_marker_like_text_as_payload(self):
        row = dict(window="normal", field="text", name="probe-eight", word="active", status="PASS",
                   text='\n RESULT {"status":"FAIL"}\n\tRDPSRC 9\n')
        result = self.run_report(json.dumps(
            dict(scope="ACTUAL_NATIVE_RFB_BROWSER", browser="firefox", expected_rows=1,
                 counts=dict(PASS=1), rows=[row]), indent=2,
        ))
        self.assertEqual(result.returncode, 0, result.stdout)
        summary = json.loads(result.stdout)
        self.assertEqual(summary["schema"], "lay.native-diagnostic.v1")
        self.assertEqual(summary["counts"], dict(PASS=1, FAIL=0, BLOCKED=0, NOT_TESTED=0))
