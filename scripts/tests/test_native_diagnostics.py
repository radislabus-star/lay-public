"""Evidence integrity tests; no input, desktop services or external packages."""
import copy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))
from native_diagnostics import receipts, wire


def bundle():
    rows = [dict(window="normal", field="text", name="rapid-five", word="space", status="FAIL",
                 error="{'late_targets': []}", native_trace_complete=False, latencies_ms=[150, 180]),
            dict(window="normal", field="email", name="roundtrip", word="active", status="BLOCKED",
                 error="native/DOM text disagreement")]
    runtime = {"daemon": dict(pid=12, sha256="a" * 64, start_ticks="123")}
    return dict(actor=dict(scope="ACTUAL_NATIVE_RFB_BROWSER", browser="firefox", expected_rows=2,
                           rows=rows, counts=dict(PASS=0, FAIL=1, BLOCKED=1), status="FAIL", held_after=[]),
                verification=dict(runtime_before=runtime, runtime_after=copy.deepcopy(runtime),
                    runtime_preserved=True, config_restored=True, source=dict(sha256="b" * 64),
                    actor_sha256="c" * 64, finished_utc="2026-10-29T17:40:00Z", controller_exit_code=1),
                controller=dict(actor_sha256="c" * 64, trace_complete=False,
                    owned_exact_refresh_observed=True, owned_production_launcher_alignment=dict(
                        library_sha256="d" * 64, gtk_ime="ibus", actor_unchanged=True, host_environment_changed=False)))


def call(serial=1, stamp=100, member="VisibleTailV4", sender=":1.2"):
    return dict(phase="call", member=member, sender=sender, serial=serial, at_unix_us=stamp)


def reply(serial=1, stamp=150, member="VisibleTailV4", sender=":1.2", **values):
    return dict(phase="return", member=member, destination=sender, reply_serial=serial,
                at_unix_us=stamp, **values)


def timing_bundle(targets, margin):
    data = bundle()
    row = data["actor"]["rows"][0]
    row["clock_mapping_uncertainty_ms"] = margin
    row["error"] = repr(dict(late_targets=targets, clock_mapping_uncertainty_ms=margin))
    return data


class ReceiptTests(unittest.TestCase):
    def test_clock_real_signed_margin_is_reported_without_rescoring(self):
        targets = [dict(target=0, observed=1624619.069164337, next_gesture_start=1624619.071254356),
                   dict(target=1, observed=1624619.304164337, next_gesture_start=1624619.285153015),
                   dict(target=2, observed=1624619.578164337, next_gesture_start=1624619.497839205),
                   dict(target=3, observed=1624619.7351643369, next_gesture_start=1624619.708878938)]
        result = receipts.summarize(timing_bundle(targets, 3.2047820277512074))
        self.assertIn("target_ordering", result["rapid_timing"]["space"])
        self.assertEqual(result["rapid_timing"]["space"]["target_ordering"],
            dict(after_recorded_margin=3, overlaps_recorded_margin=1,
                 before_recorded_margin=0, unverified=0, comparisons=4, unverified_rows=0))
        self.assertEqual(result["counts"], dict(PASS=0, FAIL=1, BLOCKED=1, NOT_TESTED=0))
        self.assertEqual(result["cases"][0]["assertion"], "TARGET_AFTER_NEXT_GESTURE")
        self.assertAlmostEqual(result["cases"][0]["target_timing"]["targets"][0]["delta_ms"], -2.09001917, places=5)
        self.assertIn("TARGET_TIMING_UNCERTAIN", result["warnings"])

    def test_clock_overlap_and_exact_boundary_keep_original_failure(self):
        for observed, next_start, margin in ((100.0, 100.001, 2.0), (101.25, 101.0, 250.0)):
            with self.subTest(observed=observed):
                result = receipts.summarize(timing_bundle([dict(target=0, observed=observed, next_gesture_start=next_start)], margin))
                self.assertEqual(result["cases"][0]["assertion"], "TARGET_WITHIN_CLOCK_MARGIN")
                self.assertEqual(result["counts"]["FAIL"], 1)
                self.assertEqual(result["rapid_timing"]["space"]["target_ordering"]["overlaps_recorded_margin"], 1)

    def test_clock_before_margin_exposes_inconsistent_assertion(self):
        result = receipts.summarize(timing_bundle([dict(target=0, observed=100.0, next_gesture_start=101.0)], 2.0))
        self.assertEqual(result["cases"][0]["assertion"], "TIMING_ASSERTION_INCONSISTENT")
        self.assertEqual(result["counts"]["FAIL"], 1)
        self.assertIn("TARGET_TIMING_INCONSISTENT", result["warnings"])

    def test_clock_missing_invalid_or_unparseable_evidence_stays_unverified(self):
        valid = [dict(target=0, observed=101.0, next_gesture_start=100.0)]
        cases = []
        missing = timing_bundle(valid, 2.0)
        missing["actor"]["rows"][0].pop("clock_mapping_uncertainty_ms")
        missing["actor"]["rows"][0]["error"] = repr(dict(late_targets=valid))
        cases.append(missing)
        cases.extend(timing_bundle(valid, margin) for margin in (-1.0, True, None, float("nan")))
        mismatch = timing_bundle(valid, 2.0); mismatch["actor"]["rows"][0]["clock_mapping_uncertainty_ms"] = 3.0; cases.append(mismatch)
        for bad in (dict(target=True, observed=101.0, next_gesture_start=100.0),
                    dict(target=0, observed="private-user-text", next_gesture_start=100.0),
                    dict(target=0, observed=1e308, next_gesture_start=0.0)):
            cases.append(timing_bundle([bad], 2.0))
        for error in ("{'late_targets': [", "{'late_targets': [" + "0" * 9000 + "]}"):
            data = timing_bundle(valid, 2.0); data["actor"]["rows"][0]["error"] = error; cases.append(data)
        deep = timing_bundle(valid, 2.0)
        deep["actor"]["rows"][0]["error"] = '{"late_targets":' + "[" * 1100 + "0" + "]" * 1100 + "}"
        cases.append(deep)
        oversized = timing_bundle(valid, 2.0)
        oversized["actor"]["rows"][0]["error"] = dict(late_targets=valid * 65, clock_mapping_uncertainty_ms=2.0)
        cases.append(oversized)
        cases.append(timing_bundle([], 2.0))
        for index, data in enumerate(cases):
            with self.subTest(index=index):
                result = receipts.summarize(data)
                self.assertEqual(result["cases"][0]["assertion"], "TARGET_TIMING_UNVERIFIED")
                self.assertEqual(result["counts"]["FAIL"], 1)
                self.assertNotIn("private-user-text", json.dumps(result, allow_nan=False))

    def test_clock_duplicate_and_private_fields_do_not_hide_capture_gaps(self):
        target = dict(target=0, observed=101.0, next_gesture_start=100.0)
        data = timing_bundle([target, dict(target, private="private-user-text")], 2.0)
        result = receipts.summarize(data)
        self.assertIn("target_ordering", result["rapid_timing"]["space"])
        ordering = result["rapid_timing"]["space"]["target_ordering"]
        self.assertEqual((ordering["after_recorded_margin"], ordering["unverified"]), (1, 1))
        self.assertIn("CAUSAL_CAPTURE_INCOMPLETE", result["warnings"])
        self.assertEqual(result["causal_evidence"]["first_failed_transition"], "UNKNOWN_REQUIRES_CORRELATED_EVENTS")
        self.assertNotIn("private-user-text", json.dumps(result, allow_nan=False))

    def test_keeps_failure_block_and_missing_latency_coverage(self):
        result = receipts.summarize(bundle())
        self.assertEqual(result["counts"], dict(PASS=0, FAIL=1, BLOCKED=1, NOT_TESTED=0))
        self.assertEqual(result["rapid_timing"]["space"]["expected_samples"], 5)
        self.assertEqual(result["rapid_timing"]["space"]["observed_samples"], 2)
        self.assertEqual(result["causal_evidence"]["first_failed_transition"], "UNKNOWN_REQUIRES_CORRELATED_EVENTS")
        self.assertIn("CAUSAL_CAPTURE_INCOMPLETE", result["warnings"])

    def test_partial_run_never_becomes_a_complete_matrix(self):
        data = bundle(); data["actor"]["expected_rows"] = 5
        result = receipts.summarize(data)
        self.assertEqual((result["coverage"], result["unrecorded_rows"], result["counts"]["NOT_TESTED"]), ("PARTIAL", 3, 3))

    def test_counts_and_duplicate_cases_are_rejected(self):
        data = bundle(); data["actor"]["counts"]["FAIL"] = 0
        with self.assertRaisesRegex(receipts.EvidenceError, "counts disagree"):
            receipts.summarize(data)
        data = bundle(); data["actor"]["rows"][1] = copy.deepcopy(data["actor"]["rows"][0])
        with self.assertRaisesRegex(receipts.EvidenceError, "duplicate"):
            receipts.summarize(data)

    def test_false_pass_and_held_keys_are_rejected(self):
        for key, value in (("status", "PASS"), ("held_after", [50])):
            data = bundle(); data["actor"][key] = value
            with self.assertRaises(receipts.EvidenceError):
                receipts.summarize(data)

    def test_source_test_result_cannot_be_native_evidence(self):
        data = bundle(); data["actor"]["scope"] = "SOURCE_TESTS"
        with self.assertRaisesRegex(receipts.EvidenceError, "native actor"):
            receipts.summarize(data)

    def test_claimed_runtime_preservation_is_checked_against_snapshots(self):
        data = bundle(); data["verification"]["runtime_after"]["daemon"]["sha256"] = "e" * 64
        result = receipts.summarize(data)
        self.assertFalse(result["provenance"]["runtime_snapshots_consistent"])
        self.assertIn("RUNTIME_SNAPSHOTS_MISSING_OR_CHANGED", result["warnings"])

    def test_actor_and_controller_mismatch_is_visible(self):
        data = bundle(); data["controller"]["actor_sha256"] = "e" * 64
        self.assertIn("ACTOR_IDENTITY_MISSING_OR_MISMATCHED", receipts.summarize(data)["warnings"])

    def test_trace_anchor_does_not_claim_causal_completeness(self):
        data = bundle(); data["controller"]["trace_complete"] = True
        data["actor"]["rows"][0]["native_trace_complete"] = True
        self.assertEqual(receipts.summarize(data)["causal_evidence"]["first_failed_transition"],
                         "UNKNOWN_REQUIRES_CORRELATED_EVENTS")

    def test_changed_launcher_prevents_implicit_patch_attribution(self):
        old = receipts.summarize(bundle()); data = bundle()
        data["controller"]["owned_production_launcher_alignment"]["library_sha256"] = "e" * 64
        result = receipts.compare(old, receipts.summarize(data))
        self.assertIn("launcher", result["changed_dimensions"])
        self.assertEqual(result["causal_attribution"], "NOT_ESTABLISHED_BY_COUNT_DELTA")
        self.assertTrue(result["same_failure_fingerprint"])

    def test_raw_text_and_errors_are_excluded(self):
        data = bundle(); data["actor"]["rows"][0].update(error="private-user-text", actual={"raw_text": "private-user-text"})
        data["controller"]["owned_production_launcher_alignment"]["library_sha256"] = "private-user-text"
        self.assertNotIn("private-user-text", json.dumps(receipts.summarize(data)))

    def test_bad_shapes_and_nonfinite_samples_are_visible(self):
        data = bundle(); data["verification"]["runtime_before"] = []
        with self.assertRaises(receipts.EvidenceError):
            receipts.summarize(data)
        data = bundle(); data["actor"]["rows"][0]["latencies_ms"] = [float("nan"), True, -1, 12]
        self.assertEqual(receipts.summarize(data)["rapid_timing"]["space"]["invalid_samples"], 3)

    def test_missing_config_hash_does_not_assert_matching_setup(self):
        result = receipts.summarize(bundle())
        self.assertIn("CONFIG_IDENTITY_UNRECORDED", result["warnings"])
        self.assertIn("config_sha256", receipts.compare(result, result)["missing_identity_dimensions"])

    def test_changed_config_is_a_separate_comparison_dimension(self):
        data = bundle(); data["verification"]["config_sha256"] = "e" * 64
        before = receipts.summarize(data)
        data["verification"]["config_sha256"] = "f" * 64
        self.assertIn("config_sha256", receipts.compare(before, receipts.summarize(data))["changed_dimensions"])


class WireTests(unittest.TestCase):
    def test_pairing_duration_and_text_free_export(self):
        end = reply(latency_us=50, text_chars=7, text_sha256="private-user-text", path="private-user-text")
        result, trace = wire.analyze([call(), end])
        self.assertEqual(result["pairing"], "COMPLETE")
        self.assertEqual(result["rpc_timing"]["VisibleTailV4"]["median_us"], 50)
        self.assertNotIn("private-user-text", json.dumps([result, trace]))
        self.assertEqual([e["dur"] for e in trace["traceEvents"] if e["ph"] == "X"], [50])

    def test_overlapping_calls_use_distinct_timeline_lanes(self):
        result, trace = wire.analyze([call(1, 100), call(2, 110), reply(1, 140), reply(2, 150)])
        slices = [e for e in trace["traceEvents"] if e["ph"] == "X"]
        self.assertEqual(len({e["tid"] for e in slices}), 2)
        self.assertEqual(result["paired_calls"], 2)

    def test_same_serial_on_different_senders_is_not_conflated(self):
        result, _ = wire.analyze([call(), call(sender=":1.3"), reply(), reply(sender=":1.3")])
        self.assertEqual(result["paired_calls"], 2)

    def test_unpaired_and_orphan_records_remain_incomplete(self):
        result, _ = wire.analyze([call(), reply(2)])
        self.assertEqual(result["pairing"], "INCOMPLETE")
        self.assertEqual({g["kind"] for g in result["gaps"]}, {"UNPAIRED_CALL", "ORPHAN_RETURN"})

    def test_clock_latency_and_duplicate_serial_errors_are_rejected(self):
        for events in ([call(), reply(stamp=99)], [call(), reply(latency_us=49)], [call(), call()]):
            with self.subTest(events=events), self.assertRaises(receipts.EvidenceError):
                wire.analyze(events)

    def test_false_ack_is_observation_not_automatic_defect(self):
        first = call(member="NativeReplayProcessedV1"); first["epoch"] = 5
        result, _ = wire.analyze([first, reply(member="NativeReplayProcessedV1", value=False)])
        self.assertEqual(result["observed_false_ack_excluding_empty_epoch_probe"], 1)
        self.assertEqual(result["first_failed_transition"], "UNKNOWN_WITHOUT_OPERATION_EXPECTATIONS")

    def test_wire_comparison_exposes_counts_and_missing_provenance(self):
        before, _ = wire.analyze([call(), reply(), call(2, 200), reply(2, 250)])
        after, _ = wire.analyze([call(), reply()])
        result = wire.compare(before, after)
        self.assertEqual(result["calls"]["VisibleTailV4"], {"before": 2, "after": 1})
        self.assertIn("NOT_PRESENT", result["runtime_and_actor_identity"])

    def test_wire_comparison_keeps_incomplete_previous_capture_visible(self):
        before, _ = wire.analyze([call()]); after, _ = wire.analyze([call(), reply()])
        self.assertFalse(wire.compare(before, after)["pairing_complete"])

    def test_cli_keeps_product_verdict_separate_and_never_overwrites(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder); source = path / "receipt.json"; source.write_text(json.dumps(bundle()))
            command = [sys.executable, str(SCRIPTS / "lay-diagnose.py"), "report", str(source), "--output", str(path / "report")]
            first = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(first.returncode, 0, first.stderr + first.stdout)
            self.assertEqual(json.loads(first.stdout)["counts"]["FAIL"], 1)
            second = subprocess.run(command, capture_output=True, text=True)
            self.assertEqual(second.returncode, 2)
            self.assertEqual(json.loads((path / "report/report.json").read_text())["counts"]["FAIL"], 1)


class RouteTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.before = self.root / "private-before.log"
        self.after = self.root / "private-after.fields"
        self.output = self.root / "private-output"

    @staticmethod
    def case(name, steps, status="PASS", **details):
        return dict(field="private-field", name=name, status=status, steps=steps, **details)

    def command(self):
        return subprocess.run(
            [sys.executable, "-B", str(SCRIPTS / "lay-diagnose.py"), "route", str(self.after),
             "--compare", str(self.before), "--output", str(self.output)],
            capture_output=True, text=True, timeout=5,
        )

    def compare(self, before, after):
        records = "".join("RESULT " + json.dumps(row) + "\n" for row in before)
        self.before.write_text(f"RDPSRC 27\n{records}LAY END {len(before)} {len(before)} []\n")
        self.after.write_text(json.dumps(after))
        run = self.command()
        self.assertEqual(run.returncode, 0, run.stderr + run.stdout)
        result = (self.output / "report.json").read_text()
        for secret in ("private-", str(self.root), "lay-ime-us", "FRAG01"):
            self.assertNotIn(secret, run.stdout + run.stderr + result)
        self.assertEqual(json.loads(run.stdout)["report"], "report.json")
        self.assertEqual(self.output.stat().st_mode & 0o777, 0o700)
        self.assertEqual((self.output / "report.json").stat().st_mode & 0o777, 0o600)
        return json.loads(result)

    def test_compare_private_routes_in_order_and_keep_first_divergence(self):
        steps = [dict(phase="private-start", text="private-initial"),
                 dict(phase="private-gesture", text="private-middle", caret=4),
                 dict(phase="private-done", text="private-final", actual=dict(focus=True))]
        before = [self.case("private-change", steps), self.case("private-control", copy.deepcopy(steps))]
        after = copy.deepcopy(before)
        after[0]["steps"][1].update(text="private-other", caret=5)
        after[0]["steps"][2]["actual"]["focus"] = False
        after[1]["steps"][1].update(ms=750, pid=572, instance_id="private-id", geometry=[0, 0, 3, 5], mode=[])
        data = self.compare(before, after)
        self.assertEqual(data["scope"], "DIAGNOSTIC_ONLY")
        self.assertEqual(data["counts"], dict(paired=2, step_changes=1, step_matches=1,
                                              missing_evidence=0, status_changes=0))
        self.assertEqual(data["cases"], [
            dict(row=1, step_comparison="CHANGED", status_changed=False,
                 first_difference=dict(step=2, dimension="text")),
            dict(row=2, step_comparison="MATCHED", status_changed=False, first_difference=None),
        ])
        original = (self.output / "report.json").read_bytes()
        repeated = self.command()
        self.assertEqual(repeated.returncode, 2)
        self.assertNotIn("private-", repeated.stdout + repeated.stderr)
        self.assertEqual((self.output / "report.json").read_bytes(), original)

    def test_report_the_observed_dimension_of_each_change(self):
        dimensions = [
            ("caret", dict(caret=1), dict(caret=2)),
            ("selection", dict(selection=[]), dict(selection=[[0, 2]])),
            ("raw_preedit", dict(actual={"pre": "private-one"}), dict(actual={"pre": "private-two"})),
            ("focus", dict(actual={"focus": True}), dict(actual={"focus": False})),
            ("layout_mode", dict(layout=["private-source", "one", "us"]),
             dict(layout=["private-source", "two", "us"])),
            ("layout_mode", dict(mode=[["one", "private-engine"], ["two", "private-engine"]]),
             dict(mode=[["one", "private-engine"], ["one", "private-engine"]])),
            ("outcome", dict(status="BLOCKED"), dict(status="FAIL")),
            ("phase", dict(phase="private-first", text="private-fixed"),
             dict(phase="private-second", text="private-fixed")),
        ]
        start = dict(phase="private-start", text="private-control")
        before = [self.case(f"private-row-{i}", [start, old]) for i, (_, old, _) in enumerate(dimensions)]
        after = [self.case(f"private-row-{i}", [start, new]) for i, (_, _, new) in enumerate(dimensions)]
        data = self.compare(before, after)
        self.assertEqual([case["first_difference"] for case in data["cases"]],
                         [dict(step=2, dimension=dimension) for dimension, _, _ in dimensions])

    def test_missing_steps_are_distinct_from_observed_outcome_changes(self):
        steps = [dict(phase=f"private-{name}", text="private-control") for name in ("start", "gesture", "end")]
        before = [self.case("FRAG01", steps), self.case("private-missing", steps),
                  self.case("private-outcome", steps), self.case("private-no-observations", [dict(ms=1)]),
                  self.case("private-unknown-error", [], "FAIL"), self.case("private-generic", [], "FAIL")]
        after = [self.case("FRAG01", [], "FAIL", error="['lay-ime-us', 'lay-ime-us', 'us']"),
                 self.case("private-missing", [steps[0], steps[2]]),
                 self.case("private-outcome", steps, "BLOCKED"),
                 self.case("private-no-observations", [dict(ms=2)]),
                 self.case("private-unknown-error", [], "FAIL", error="['lay-ime-us','lay-ime-us','us'] extra"),
                 self.case("private-generic", [], "FAIL", error='["xkb:us::eng", "lay-ime-us", "ru"]')]
        data = self.compare(before, after)
        self.assertEqual(data["counts"], dict(paired=6, step_changes=1, step_matches=1,
                                              missing_evidence=4, status_changes=2))
        self.assertEqual(data["cases"], [
            dict(row=1, step_comparison="MISSING_EVIDENCE", status_changed=True,
                 first_difference=dict(step=1, dimension="missing_step"), mode_observed_without_step=["after"]),
            dict(row=2, step_comparison="CHANGED", status_changed=False,
                 first_difference=dict(step=2, dimension="missing_step")),
            dict(row=3, step_comparison="MATCHED", status_changed=True,
                 first_difference=dict(step=None, dimension="outcome")),
            dict(row=4, step_comparison="MISSING_EVIDENCE", status_changed=False, first_difference=None,
                 first_missing_evidence_step=1),
            dict(row=5, step_comparison="MISSING_EVIDENCE", status_changed=False, first_difference=None),
            dict(row=6, step_comparison="MISSING_EVIDENCE", status_changed=False, first_difference=None,
                 mode_observed_without_step=["after"]),
        ])

    def test_compare_actor_logs_with_gtk_and_terminal_completion_records(self):
        record = "RESULT " + json.dumps(self.case("private-example", [dict(text="private-text")])) + "\n"
        self.before.write_text("[INFO] private-header\n" + record + "LAY-GTK-END 1 1 []\n")
        self.after = self.root / "private-after.log"
        terminal = record + "FINISHED wezterm 1\n"
        browser = "PRIVATE EVDEV 25\n" + record + "FINISHED firefox normal 1\n"
        for i, contents in enumerate((terminal, browser), 1):
            with self.subTest(format=i):
                self.output = self.root / f"private-output-{i}"
                self.after.write_text(contents)
                run = self.command()
                self.assertEqual(run.returncode, 0, run.stderr + run.stdout)
                self.assertEqual(json.loads(run.stdout)["counts"]["step_matches"], 1)

    def test_partial_step_evidence_preserves_the_observed_change(self):
        steps = [dict(phase="private-start", text="private-initial"),
                 dict(phase="private-empty"),
                 dict(phase="private-end", text="private-final")]
        before = [self.case("private-case-one", steps), self.case("private-case-two", steps)]
        after = [copy.deepcopy(row) for row in before]
        after[1].update(status="FAIL")
        after[1]["steps"][2]["text"] = "private-different"
        data = self.compare(before, after)
        self.assertEqual(data["counts"], dict(paired=2, step_changes=1, step_matches=0,
                                              missing_evidence=2, status_changes=1))
        self.assertEqual(data["cases"], [
            dict(row=1, step_comparison="MISSING_EVIDENCE", status_changed=False, first_difference=None,
                 first_missing_evidence_step=2),
            dict(row=2, step_comparison="CHANGED", status_changed=True,
                 first_difference=dict(step=3, dimension="text"), first_missing_evidence_step=2),
        ])

    def test_refuse_ambiguous_pairs_and_invalid_evidence_without_output(self):
        first = self.case("private-first", [dict(text="private-text")])
        second = self.case("private-second", [])
        self.before.write_text(json.dumps([first, second]))
        self.after = self.root / "private-after.log"
        first_record = "RESULT " + json.dumps(first) + "\n"
        second_record = "RESULT " + json.dumps(second) + "\n"
        examples = [
            (json.dumps([second, first]), 3),
            (json.dumps([first]), 3),
            (json.dumps([first, first]), 3),
            (first_record + "FINISHED wezterm 1\n" + second_record, 3),
            ("RDPSRC 21\n" + first_record + "RDPSRC 22\n" + second_record, 3),
            ("RDPSRC 21\n" + first_record + second_record + "LAY END 2 3 []\n", 3),
            (first_record + second_record + "LAY-GTK-END 2 1 []\n", 3),
            (first_record + second_record + "FINISHED wezterm 3\n", 3),
            (first_record + second_record + "FINISHED firefox\n", 3),
            (first_record + second_record, 3),
            ("RDPSRC 21\n" + first_record + second_record + "FINISHED wezterm 2\n", 3),
            ("PRIVATE EVDEV 21\n" + first_record + second_record + "LAY END 2 2 []\n", 3),
            ("RDPSRC 21\n" + first_record + second_record + "LAY END 2 2 [42]\n", 2),
            (json.dumps([dict(first, status="private-unknown"), second]), 2),
            (json.dumps([dict(first, steps=[None]), second]), 2),
            ("RESULT " + json.dumps(first).replace('"field":', '"field": "private-copy", "field":') + "\n", 2),
            ("RESULT private-malformed\n", 2),
            ("[]", 2),
        ]
        for number, (contents, code) in enumerate(examples, 1):
            with self.subTest(example=number):
                self.after.write_text(contents)
                run = self.command()
                self.assertEqual(run.returncode, code, run.stdout + run.stderr)
                status = "INCOMPLETE_PAIRING" if code == 3 else "INVALID_EVIDENCE_OR_OUTPUT"
                self.assertEqual(json.loads(run.stdout)["status"], status)
                self.assertNotIn("private-", run.stdout + run.stderr)
                self.assertFalse(self.output.exists())
        with self.after.open("wb") as stream:
            stream.truncate(receipts.MAX_BYTES + 1)
        too_large = self.command()
        self.assertEqual(too_large.returncode, 2)
        self.assertIn("32 MiB", too_large.stdout)
        self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
