"""A single, fixed remote dispatch. An interruption must not become an automatic retry."""
import json
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from lay_batch import SCOPE, dispatch


class DispatchTests(unittest.TestCase):
    def setUp(self):
        self.root = Path("/workspace")
        self.state = dict(head="a", branch="main", worktree="1")
        self.advice = dict(task="TD-277", next="affected_check", command=["ignore-me"])
        self.receipt = dict(status="PASS", tests=dict(executed=3, reused=7), scope=SCOPE,
                            report="/artifacts/new/RESULT.json")
        self.resume = Mock(return_value=self.state)
        self.worker = self.mock("lay_batch.subprocess.run")
        self.guide = self.mock("lay_batch.guide", autospec=True)
        self.guide.return_value = dict(next="independent_review")
        self.finish()

    def mock(self, name, **options):
        target = patch(name, **options)
        self.addCleanup(target.stop)
        return target.start()

    def finish(self, code=0, **changes):
        self.worker.return_value = subprocess.CompletedProcess([], code, json.dumps(dict(self.receipt, **changes)))

    def dispatch(self, *runs):
        return dispatch(self.root, self.state, self.advice, list(runs), self.resume)

    def test_one_fixed_dispatch_verified_against_final_checkout(self):
        result = self.dispatch(Path("/prior"))
        self.assertEqual((result["status"], result["next"]), ("PASS", "independent_review"))
        self.assertEqual(result["tests"], self.receipt["tests"])
        self.worker.assert_called_once_with(
            [sys.executable, "-B", "/workspace/scripts/dev-check.py", "check", "--since-pass", "/prior"],
            cwd=self.root, capture_output=True, text=True)
        self.guide.assert_called_once_with(self.root, "TD-277", self.state, [Path("/artifacts/new")], False, False)

    def test_initial_dispatch_requires_evidence_beyond_tooling_scope(self):
        result = self.dispatch()
        self.assertEqual((result["status"], result["next"]), ("PASS", "independent_review"))
        self.worker.assert_called_once_with(
            [sys.executable, "-B", "/workspace/scripts/dev-check.py", "check", "--no-tooling"],
            cwd=self.root, capture_output=True, text=True)

    def test_no_execution_on_pending_checks_review_unknown_or_pause(self):
        for reason in ("paused", "inspect_drift", "ambiguous_runs", "running_or_interrupted",
                       "verify_input_evidence", "unverified_completion", "connection_lost",
                       "check_notes", "failed", "resolve_review"):
            self.advice["next"] = reason
            self.assertEqual(self.dispatch()["status"], "BLOCKED")
        self.advice["next"] = "independent_review"
        self.assertEqual(self.dispatch(Path("/finished"))["status"], "ALREADY_CHECKED")
        for status in ("Закрыт", "Отложен", "Проверено"):
            self.advice.update(next="affected_check", register_status=status)
            self.assertEqual(self.dispatch()["next"], "inspect_register")
        self.worker.assert_not_called()

    def test_failures_preserved_no_poll_or_retry(self):
        self.finish(1, status="FAIL", failures=["first"], error="evidence")
        result = self.dispatch()
        self.assertEqual((result["status"], result["failures"]), ("FAIL", ["first"]))
        self.worker.assert_called_once()
        self.guide.assert_not_called()

    def test_no_acceptance_from_malformed_missing_or_unconfirmed_result(self):
        self.worker.return_value = subprocess.CompletedProcess([], 0, "partial")
        self.assertEqual(self.dispatch()["status"], "BLOCKED")
        for bad in (dict(report=None), dict(report="relative/RESULT.json"), dict(scope="unit_sample_only"),
                    dict(scope="development_tooling_only", tests=None)):
            self.finish(**bad)
            self.assertEqual(self.dispatch()["status"], "BLOCKED")
        self.finish(1)
        self.assertEqual(self.dispatch()["status"], "BLOCKED")
        self.guide.assert_not_called()
        self.finish()
        self.guide.return_value = dict(next="unverified_completion")
        self.assertEqual(self.dispatch()["status"], "BLOCKED")

    def test_changed_during_dispatch_or_revalidation_drops_pass(self):
        changed = dict(self.state, worktree="next")
        self.resume.return_value = changed
        self.assertEqual(self.dispatch()["next"], "inspect_drift")
        self.guide.assert_not_called()
        self.resume.side_effect = [self.state, changed]
        self.assertEqual(self.dispatch()["next"], "inspect_drift")
