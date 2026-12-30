"""Task declarations preserve ownership and refuse ambiguous simultaneous work."""

import json
import os
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from lay_cards import MAX_PLAN_BYTES, card, load_plan, parallel, template


class CardTests(unittest.TestCase):
    def setUp(self):
        area = tempfile.TemporaryDirectory()
        self.addCleanup(area.cleanup)
        self.root = Path(area.name).resolve()
        (self.root / "src").mkdir()
        (self.root / "src/main.rs").write_text("source\n")
        self.state = dict(checkout=str(self.root), branch="codex/test", head="a" * 40,
                          worktree="b" * 64, warnings=[])

    @staticmethod
    def task(number):
        return dict(task=number, register=f"| {number} | В работе | Scope | Observation |",
                    handoff=[dict(file="docs/handoff.md", line=23, title="First failure",
                                  excerpt=["Observation " + "a" * 300] * 8)],
                    history=[], section_count=1, map_base="c" * 40,
                    recheck_count=2, recheck_paths=["src/main.rs", "scripts/lay_cards.py"],
                    inspect_first=["src/main.rs"])

    def plan(self, number="TD-275", state=None, **changes):
        plan = template(number, self.state if state is None else state)
        plan.update(implementer="sol-cards", reviewer="astra-review",
                    allowed_files=["scripts/lay_cards.py"], read_files=["src/main.rs"],
                    first_failure="The handoff lacks a bounded task scope.",
                    controls=["Repeat for a second task.", "The context view remains available."],
                    invariants=["The registry owns status."],
                    acceptance=["The assignment reflects the current checkout."],
                    evidence=["docs/handoff.md:23"], next_step="Inspect the focused card tests.")
        plan.update(changes)
        return plan

    def declaration(self, number="TD-275", state=None, **changes):
        current = self.state if state is None else state
        return card(self.task(number), current, self.plan(number, current, **changes))

    def test_context_view_and_template_preserve_snapshot_without_assigning_work(self):
        number = "TD-275"
        task = self.task(number)
        saved = card(task, self.state)
        self.assertEqual(saved["register"], task["register"])
        self.assertNotIn("register_source", saved)
        self.assertFalse(saved["ready"])
        self.assertIsNone(saved["assignment"])
        latest = saved["context"]["handoff"][0]
        self.assertEqual(latest["line"], 23)
        self.assertEqual(len(latest["excerpt"]), 5)
        self.assertEqual(len(latest["excerpt"][0]), 180)
        self.assertEqual(saved["context"]["inspect_first"], ["src/main.rs"])
        draft = template(number, self.state)
        for field in ("checkout", "branch", "head", "worktree"):
            self.assertEqual(draft[field], self.state[field])
        self.assertFalse(card(task, self.state, draft)["ready"])

    def test_card_keeps_register_row_and_source(self):
        task = self.task("TD-275")
        task["register_source"] = dict(file="tech_debt/closed.md", line=24)
        saved = card(task, self.state)
        self.assertEqual(saved["register"], task["register"])
        self.assertEqual(saved["register_source"], task["register_source"])

    def test_complete_plan_keeps_revisit_trigger_and_supplied_fix_evidence(self):
        rejected = dict(hypothesis="A missing cache causes the review drift.",
                        evidence="docs/evidence.md:19", revisit_when="A matching trace shows a cache read.")
        feedback = dict(finding="Ordinary report has no scope.", evidence="review.diff:12",
                        required_check="Repeat the old invocation.", fix_evidence=["proof.log:5"])
        declaration = self.declaration(rejected_hypotheses=[rejected], feedback=[feedback])
        self.assertTrue(declaration["ready"])
        self.assertIsNone(declaration["return_to"])
        self.assertEqual(declaration["assignment"]["rejected_hypotheses"], [rejected])
        self.assertEqual(declaration["assignment"]["feedback"], [feedback])
        self.assertIn("В работе", declaration["register"])

    def test_only_outstanding_review_feedback_returns_to_implementer(self):
        outstanding = dict(finding="Path aliases can bypass the overlap check.",
                           evidence="review.diff:14", required_check="Declare a symlink.")
        addressed = dict(finding="An empty scope caused a crash.", evidence="review.diff:21",
                         required_check="Use a read-only card.", fix_evidence=["proof.log:8"])
        for finding in (outstanding, outstanding | {"fix_evidence": []}):
            with self.subTest(finding=finding):
                declaration = self.declaration(feedback=[addressed, finding])
                self.assertEqual(declaration["return_to"], "sol-cards")
                self.assertEqual(declaration["assignment"]["feedback"], [addressed, finding])

    def test_incomplete_or_conflicting_plan_is_blocked(self):
        task = self.task("TD-275")
        for field in ("checkout", "branch", "resources", "read_files", "depends_on", "allowed_files"):
            with self.subTest(field=field):
                plan = self.plan()
                del plan[field]
                result = card(task, self.state, plan)
                self.assertFalse(result["ready"])
                self.assertIn(field, result["blockers"][0])
        changes = [dict(controls=["Only the second example."]), dict(reviewer="SOL-CARDS"),
                   dict(depends_on=["TD-275"]), dict(depends_on=["TD-0276"]),
                   dict(head="a" * 8), dict(worktree="c" * 64), dict(task="TD-276"),
                   dict(status="Закрыт"), dict(resources=["gui:mini"]),
                   dict(rejected_hypotheses=[dict(hypothesis="a", evidence="b")]),
                   dict(feedback=[dict(finding="a", evidence="b", required_check="c",
                                       return_to="another-agent")])]
        for change in changes:
            with self.subTest(change=change):
                self.assertFalse(card(task, self.state, self.plan() | change)["ready"])

    def test_exact_snapshot_binding_and_checkout_warnings(self):
        ordinary = self.state | {"warnings": ["DIRTY_CHECKOUT", "HEAD_MOVED_SINCE_HANDOFF"]}
        self.assertTrue(self.declaration(state=ordinary)["ready"])
        changed = self.state | {"warnings": ["CHANGED_SINCE_SNAPSHOT"]}
        self.assertFalse(self.declaration(state=changed)["ready"])
        moved = self.state | {"worktree": "d" * 64}
        other = self.declaration("TD-276", state=moved, allowed_files=["scripts/another.py"])
        self.assertTrue(other["ready"])
        result = parallel([self.declaration(), other])
        self.assertFalse(result["compatible"])
        self.assertIn("different checkout snapshots", result["blockers"][0])

    def test_plan_cannot_cross_checkouts_or_branches_at_the_same_commit(self):
        other_root = self.root / "other-checkout"
        (other_root / "src").mkdir(parents=True)
        (other_root / "src/main.rs").write_bytes((self.root / "src/main.rs").read_bytes())
        plan = self.plan()
        for field, value in (("checkout", str(other_root)), ("branch", "codex/other")):
            with self.subTest(field=field):
                other_state = self.state | {field: value}
                declaration = card(self.task("TD-275"), other_state, plan)
                self.assertFalse(declaration["ready"])
                self.assertIn(f"current snapshot ({field})", declaration["blockers"][0])
                self.assertTrue(self.declaration(state=other_state)["ready"])
                other_task = self.declaration("TD-276", state=other_state, allowed_files=["next.py"])
                self.assertFalse(parallel([self.declaration(), other_task])["compatible"])

    def test_draft_rejects_an_aliased_checkout(self):
        link = self.root / "checkout-link"
        link.symlink_to(self.root, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, "canonical directory"):
            template("TD-275", self.state | {"checkout": str(link)})

    def test_nonliteral_and_aliased_paths_are_blocked_in_either_scope(self):
        (self.root / "alias").symlink_to("src")
        (self.root / "alias.rs").symlink_to("src/main.rs")
        os.link(self.root / "src/main.rs", self.root / "hardlink.rs")
        bad = ["src/*", "src/[ab].rs", "src/./future.rs", "src/../file.rs", "src//future.rs",
               "src\\future.rs", "src/", "src", "/src/future.rs", ".git", ".git/HEAD",
               "alias/future.rs", "alias.rs", "hardlink.rs"]
        for name in bad:
            with self.subTest(name=name):
                for field in ("allowed_files", "read_files"):
                    scope = dict(read_files=[], allowed_files=[])
                    scope[field] = [name]
                    self.assertFalse(self.declaration(**scope)["ready"])
        self.assertTrue(self.declaration(read_files=[], allowed_files=[".gitignore"])["ready"])
        self.assertFalse(self.declaration(read_files=["new"], allowed_files=["new/file"])["ready"])

    def test_shared_reads_with_distinct_writes_and_graphical_sessions_are_compatible(self):
        left = self.declaration(resources=["gui:mini/c1"])
        right = self.declaration("TD-276", allowed_files=["scripts/another.py"],
                                 resources=["gui:mini/c2"])
        result = parallel([left, right])
        self.assertEqual(result, dict(compatible=True, tasks=["TD-275", "TD-276"], blockers=[]))
        self.assertIsNone(left["return_to"])

    def test_parallel_reports_conflicts_in_both_directions_and_exclusive_resources(self):
        left = self.declaration(allowed_files=["future", "scripts/shared.py"],
                                resources=["gui:mini/c1", "worker:mini"])
        right = self.declaration("TD-276", allowed_files=["src/main.rs", "scripts/shared.py"],
                                 read_files=["future/file"], depends_on=["TD-275"],
                                 resources=["gui:mini/c1", "worker:mini"])
        result = parallel([left, right])
        self.assertFalse(result["compatible"])
        for conflict in ("TD-276 depends on TD-275", "gui:mini/c1", "worker:mini",
                         "TD-275 writes files that TD-276 writes (scripts/shared.py)",
                         "TD-275 writes files that TD-276 reads (future <> future/file)",
                         "TD-276 writes files that TD-275 reads (src/main.rs)"):
            self.assertTrue(any(conflict in reason for reason in result["blockers"]), result)
        self.assertFalse(parallel([left, left])["compatible"])
        self.assertFalse(parallel([left, card(self.task("TD-276"), self.state)])["compatible"])
        self.assertFalse(parallel([left])["compatible"])

    def test_plan_file_loader_rejects_duplicate_keys_and_large_or_nonobject_input(self):
        path = self.root / "plan.json"
        plan = self.plan()
        path.write_text(json.dumps(plan))
        self.assertEqual(load_plan(path), plan)
        for raw, error in ((b'{"head": 1, "head": 2}', "duplicate JSON key"),
                           (b'{"record": {"evidence": 1, "evidence": 2}}', "duplicate JSON key"),
                           (b" " * (MAX_PLAN_BYTES + 1), "at most"), (b"[]", "JSON object"),
                           (b'{"evidence": NaN}', "invalid JSON constant")):
            with self.subTest(error=error):
                path.write_bytes(raw)
                with self.assertRaisesRegex(ValueError, error):
                    load_plan(path)


if __name__ == "__main__":
    unittest.main()
