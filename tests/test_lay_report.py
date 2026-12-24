"""Private counters and manual outcomes have different proof boundaries."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch, Mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from lay_report import summary


class SeriesReportTests(unittest.TestCase):
    def setUp(self):
        area = tempfile.TemporaryDirectory()
        self.addCleanup(area.cleanup)
        self.root = Path(area.name)
        self.ledger = self.root / "period.jsonl"
        self.outcomes = self.root / "quality.json"
        self.ledger.write_text("".join(json.dumps(dict(task=task,
            at=f"2026-12-20T14:0{i}:00+03:00")) + "\n" for i, task in enumerate([
                "TD-1", "TD-1+TD-2", "pause", "TD-2", "end"])))
        self.labels = {"TD-1": dict(status="accepted", returns=0, reinvestigations=0),
                       "TD-2": dict(status="reopened", returns=1, reinvestigations=2)}
        for row in self.labels.values():
            row["class"] = "tools"
        charges = {"main/TD-1": 10, "main/TD-1+TD-2": 14, "main/unassigned": 2,
                   "main/TD-2": 5, "implementation/TD-1": 3, "review/TD-2": 1}
        self.record = dict(complete=True, total={"calls": 6}, warnings=[],
            rows={key: {"calls": 1} for key in charges},
            models={key: {"model": {"credits": value}} for key, value in charges.items()},
            pricing=dict(complete=True, total_credits=35, warnings=[]))

    def result(self, runs=()):
        self.outcomes.write_text(json.dumps(self.labels))
        return summary(self.record, self.ledger, self.outcomes, runs)

    def add_charge(self, key, credits):
        self.record["rows"][key] = {"calls": 1}
        self.record["models"][key] = {"model": {"credits": credits}}
        self.record["total"]["calls"] += 1
        self.record["pricing"]["total_credits"] += credits

    def test_shared_time_and_cost_once_with_legacy_outcomes(self):
        result = self.result()
        self.assertEqual(result["time_seconds"]["TD-1+TD-2"], 60)
        self.assertEqual(result["roles"]["main"]["credits"], 31)
        self.assertEqual(result["by_task"]["TD-1"]["credits"], 13)
        self.assertEqual(result["declared_quality"]["tools"], {
            "accepted": 1, "accepted_first_time": 1, "reopened": 1, "accepted_causes": 1,
            "returns": 1, "reinvestigations": 2, "credits": 33, "credits_per_accepted": 33})
        self.assertIn("shared_cause_cost_unknown", result["warnings"])
        self.assertTrue(result["by_cause"]["TD-1"]["accepted"])
        self.assertFalse(result["by_cause"]["TD-2"]["accepted"])
        self.assertIsNone(result["by_cause"]["TD-1"]["credits"])
        self.assertIsNone(result["by_cause"]["TD-2"]["credits"])
        self.assertIsNone(result["checks"])

    def test_sibling_acceptances_share_costs_with_returns_and_a_rejected_attempt(self):
        self.labels["TD-1"]["cause"] = "probe-timeout"
        self.labels["TD-2"].update(cause="probe-timeout", status="accepted")
        self.labels["TD-3"] = {**self.labels["TD-2"], "status": "rejected"}
        self.add_charge("implementation/TD-3", 7)
        result = self.result()
        quality = result["declared_quality"]["tools"]
        self.assertEqual(quality["accepted"], 2)
        self.assertEqual(quality["rejected"], 1)
        self.assertEqual(quality["returns"], 2)
        self.assertEqual(quality["accepted_causes"], 1)
        self.assertEqual(quality["credits_per_accepted"], 40)
        self.assertEqual(result["by_cause"], {
            "probe-timeout": {"tasks": ["TD-1", "TD-2", "TD-3"], "class": "tools",
                              "accepted": True, "credits": 40}})
        self.assertEqual(result["roles"]["review"]["credits"], 1)
        self.assertEqual(result["by_task"]["unassigned"]["credits"], 2)
        self.assertEqual(result["pricing"]["total_credits"], 42)

    def test_shared_class_unknown_and_missing_outcomes_do_not_create_unit_cost(self):
        self.labels["TD-2"]["class"] = "release"
        mixed = self.result()
        self.assertIn("shared_class_cost_unknown", mixed["warnings"])
        self.assertIsNone(mixed["declared_quality"]["tools"]["credits_per_accepted"])
        self.assertIsNone(mixed["by_cause"]["TD-1"]["credits"])
        self.assertEqual(mixed["by_task"]["TD-1+TD-2"]["credits"], 14)
        self.labels["TD-1"]["cause"] = "probe-timeout"
        del self.labels["TD-2"]
        result = self.result()
        self.assertEqual(result["missing_outcomes"], ["TD-2"])
        self.assertFalse(result["complete"])
        self.assertFalse(result["outcomes_complete"])
        self.assertIsNone(result["declared_quality"]["tools"]["accepted_causes"])
        self.assertIsNone(result["declared_quality"]["tools"]["credits_per_accepted"])
        self.assertIsNone(result["by_cause"]["probe-timeout"]["credits"])
        self.assertEqual(result["pricing"]["total_credits"], 35)

    def test_explicit_cause_with_conflicting_classes_has_no_class_unit_cost(self):
        self.labels["TD-1"]["cause"] = "probe-timeout"
        self.labels["TD-2"].update(cause="probe-timeout", status="accepted")
        self.labels["TD-2"]["class"] = "input"
        result = self.result()
        self.assertIn("conflicting_cause_classes", result["warnings"])
        for quality in result["declared_quality"].values():
            self.assertEqual(quality["accepted"], 1)
            self.assertIsNone(quality["accepted_causes"])
            self.assertIsNone(quality["credits_per_accepted"])
        cause = result["by_cause"]["probe-timeout"]
        self.assertIsNone(cause["class"])
        self.assertIsNone(cause["accepted"])
        self.assertIsNone(cause["credits"])

    def test_open_sibling_leaves_shared_cause_acceptance_unresolved(self):
        self.labels["TD-3"] = self.labels["TD-1"].copy()
        self.add_charge("implementation/TD-3", 7)
        self.labels["TD-1"]["cause"] = self.labels["TD-2"]["cause"] = "probe-timeout"
        for status in ("reopened", "pending"):
            with self.subTest(status=status):
                self.labels["TD-2"]["status"] = status
                result = self.result()
                self.assertIn("ambiguous_cause_status", result["warnings"])
                self.assertIsNone(result["declared_quality"]["tools"]["credits_per_accepted"])
                self.assertEqual(result["declared_quality"]["tools"]["credits"], 40)
                self.assertIsNone(result["by_cause"]["probe-timeout"]["accepted"])
                self.assertEqual(result["by_cause"]["probe-timeout"]["credits"], 33)
                self.assertTrue(result["by_cause"]["TD-3"]["accepted"])

    def test_optional_outcomes_preserve_report_without_quality_declarations(self):
        result = summary(self.record, self.ledger, None, [])
        self.assertTrue(result["complete"])
        self.assertIsNone(result["outcomes_complete"])
        self.assertEqual(result["declared_quality"], {})
        self.assertEqual(result["by_cause"], {})
        self.assertEqual(result["roles"]["review"]["credits"], 1)

    def test_compaction_only_during_pause_keeps_attribution_without_inventing_tokens(self):
        self.record["rows"]["main/unassigned"] = dict(calls=None, compactions=1)
        del self.record["models"]["main/unassigned"]
        result = self.result()
        self.assertEqual(result["roles"]["main"]["compactions"], 1)
        self.assertEqual(result["by_task"]["unassigned"], {"compactions": 1})
        self.assertEqual(result["declared_quality"]["tools"]["credits"], 33)

    def test_unknown_price_or_label_never_counts_as_zero(self):
        self.labels["TD-1"]["cause"] = "probe-timeout"
        self.labels["TD-2"].update(cause="probe-timeout", status="rejected")
        self.record["complete"] = False
        incomplete = self.result()
        self.assertFalse(incomplete["complete"])
        self.assertIsNone(incomplete["by_cause"]["probe-timeout"]["credits"])
        self.record["complete"] = True
        self.record["pricing"].update(complete=False, total_credits=None)
        result = self.result()
        self.assertFalse(result["complete"])
        self.assertNotIn("credits", result["roles"]["review"])
        self.assertIsNone(result["by_cause"]["probe-timeout"]["credits"])
        self.assertIsNone(result["declared_quality"]["tools"]["credits_per_accepted"])
        del self.record["pricing"]
        self.assertIsNone(self.result()["pricing"])
        self.labels["TD-33"] = self.labels["TD-1"]
        with self.assertRaises(ValueError):
            self.result()

    def test_unknown_or_duplicate_outcomes_and_negative_metrics(self):
        self.outcomes.write_text('{"TD-1": {}, "TD-1":{}}')
        with self.assertRaisesRegex(ValueError, "duplicate"):
            summary(self.record, self.ledger, self.outcomes, [])
        self.labels["TD-2"]["returns"] = -1
        with self.assertRaises(ValueError):
            self.result()

    def test_ambiguous_cause_labels_and_invalid_status_are_rejected(self):
        for cause in (None, "", " probe-timeout", "TD-1", "first+second"):
            with self.subTest(cause=cause), self.assertRaisesRegex(ValueError, "cause"):
                self.labels["TD-1"]["cause"] = cause
                self.result()
        self.labels["TD-1"].update(cause="probe-timeout", status=["accepted", "reopened"])
        with self.assertRaisesRegex(ValueError, "status"):
            self.result()

    def test_reuse_only_from_verified_independent_runs(self):
        dev = Mock()
        (self.root / "transport.json").write_text(json.dumps(dict(remote="worker", remote_run="/run")))
        (self.root / "RESULT.json").write_text(json.dumps(dict(tests=dict(selected=5, executed=2, reused=3))))
        with patch("lay_report.importlib.util.module_from_spec", return_value=dev), \
                patch("lay_report.importlib.util.spec_from_file_location"):
            self.assertEqual(self.result([self.root])["checks"]["reuse_percent"], 60)
            dev.verified_run.assert_called_once()
            with self.assertRaisesRegex(ValueError, "duplicate"):
                self.result([self.root, self.root])
            dev.verified_run.side_effect = ValueError("unverified")
            with self.assertRaisesRegex(ValueError, "unverified"):
                self.result([self.root])
