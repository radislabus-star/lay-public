"""Read-only navigation must not hide a change or reuse a stale investigation."""
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

SCRIPTS = Path(__file__).resolve().parents[1] / "scripts"
sys.path.insert(0, str(SCRIPTS))
spec = importlib.util.spec_from_file_location("lay_work", SCRIPTS / "lay-work.py")
work = importlib.util.module_from_spec(spec)
spec.loader.exec_module(work)
from lay_usage import aggregate
from lay_progress import guide, next_step


class UsageTests(unittest.TestCase):
    def setUp(self):
        area = tempfile.TemporaryDirectory()
        self.addCleanup(area.cleanup)
        root = Path(area.name)
        self.ledger, self.main, self.agent = [root / name for name in ("marks", "main", "agent")]
        self.ledger.write_text("".join(json.dumps(dict(task=name, at=self.time(n))) + "\n"
                                      for n, name in enumerate(
                                          ("TD-8", "pause", "TD-9+TD-10", "end"))))

    @staticmethod
    def time(minute):
        return f"2026-12-19T13:0{minute}:00+03:00"

    def write(self, dest, thread, parent, records):
        with dest.open("w") as out:
            print(json.dumps(dict(type="session_meta", payload=dict(
                id=thread, parent_thread_id=parent))), file=out)
            for n, name in records:
                data = dict(response_id=name, thread_id=thread, usage=dict(
                    input_tokens=13, cached_input_tokens=10, output_tokens=2))
                print(json.dumps(dict(type="token_usage_record" if name else "compacted",
                                      timestamp=self.time(n), payload=data)), file=out)

    def test_exact_boundaries_duplicate_pause_shared_and_independent_review(self):
        self.write(self.main, "root", None, [(0, "x"), (1, "a"), (1, "a"), (2, "b"),
                                             (3, ""), (3, "c"), (4, "z")])
        self.write(self.agent, "other", "root", [(1, "d")])
        data = aggregate(self.ledger, self.main, ["TD-8=" + str(self.agent)])
        self.assertTrue(data["complete"])
        self.assertEqual(data["total"], dict(calls=4, new_input=12, cached_input=40,
                                             output=8, compactions=1))
        self.assertEqual(data["rows"]["main/TD-9+TD-10"]["compactions"], 1)
        self.assertEqual(data["rows"]["main/unassigned"]["calls"], 1)
        self.assertEqual(data["rows"]["review/TD-8"]["calls"], 1)
        self.assertNotIn("other", json.dumps(data))

    def test_usage_cli_reports_implementation_and_review(self):
        second = self.agent.with_name("second")
        reviewer = self.agent.with_name("reviewer")
        self.write(self.main, "root", None, [(1, "a"), (3, "b")])
        self.write(self.agent, "worker", "root", [(0, "x"), (2, "c"), (3, ""), (4, "z")])
        self.write(second, "second", "root", [(3, "d")])
        self.write(reviewer, "reviewer", "root", [(1, "e")])
        command = [sys.executable, "-B", work.__file__, "usage", str(self.ledger),
                   str(self.main), "--implementation", f"TD-8={self.agent}"]
        one_call = dict(calls=1, new_input=3, cached_input=10, output=2, compactions=0)
        single = json.loads(subprocess.check_output(command))
        self.assertTrue(single["complete"])
        self.assertEqual(single["rows"], {
            "main/TD-8": one_call, "main/TD-9+TD-10": one_call,
            "implementation/TD-8": dict(one_call, compactions=1),
        })
        data = json.loads(subprocess.check_output([
            *command, "--implementation", f"TD-9={second}", "--review", f"TD-8={reviewer}",
        ]))
        self.assertTrue(data["complete"])
        self.assertEqual(data["rows"], {
            **single["rows"], "implementation/TD-9": one_call, "review/TD-8": one_call,
        })
        self.assertEqual(data["total"], dict(calls=5, new_input=15, cached_input=50,
                                             output=10, compactions=1))

    def test_implementation_excludes_duplicate_role_and_foreign_parent(self):
        foreign = self.agent.with_name("foreign")
        self.write(self.main, "root", None, [(1, "a"), (3, "b")])
        self.write(self.agent, "worker", "root", [(1, "c")])
        self.write(foreign, "foreign", "unrelated", [(1, "d")])
        data = aggregate(self.ledger, self.main, [f"TD-8={self.agent}"],
                         implementations=[f"TD-8={self.agent}", f"TD-9={foreign}"])
        self.assertFalse(data["complete"])
        self.assertEqual(data["total"]["calls"], 3)
        self.assertEqual(set(data["rows"]), {"main/TD-8", "main/TD-9+TD-10", "review/TD-8"})
        self.assertEqual(data["warnings"], ["implementation/TD-8/duplicate_source",
                                           "implementation/TD-9/unverified_parent"])

    def test_missing_counters_unknown_and_unrelated_reviews_excluded(self):
        self.write(self.main, "root", None, [(1, "")])
        self.write(self.agent, "other", "unknown", [(1, "d")])
        data = aggregate(self.ledger, self.main, ["TD-8=" + str(self.agent)])
        self.assertFalse(data["complete"])
        self.assertIsNone(data["total"])
        self.assertIn("review/TD-8/unverified_parent", data["warnings"])
        self.assertIn("main/no_usage", data["warnings"])
        self.ledger.write_text(self.ledger.read_text() * 2)
        with self.assertRaises(ValueError):
            aggregate(self.ledger, self.main)

    def test_partial_interval_and_late_record_type(self):
        self.write(self.main, "root", None, [(1, "a"), (1, "b"), (3, "")])
        lines = self.main.read_text().splitlines()
        lines[2] = json.dumps({"padding": "x" * 210, **json.loads(lines[2])})
        self.main.write_text("\n".join(lines))
        data = aggregate(self.ledger, self.main)
        self.assertEqual(data["total"]["calls"], 2)
        self.assertFalse(data["complete"])
        self.assertEqual(data["rows"]["main/TD-9+TD-10"], dict(calls=None, compactions=1))
        self.ledger.write_text(self.ledger.read_text().replace("TD-9+TD-10", "TD-8"))
        self.assertIn("main/TD-8/no_usage_interval_3", aggregate(self.ledger, self.main)["warnings"])


class WorkTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        root = patch.object(work, "ROOT", self.root)
        root.start()
        self.addCleanup(root.stop)
        work.git("init", "-q", "-b", "trial")
        self.put("src/shared.rs", "old\n")
        self.put("graphify-out/graph.json", "{}\n")
        self.commit()
        self.base = work.revision("HEAD")
        self.put(work.HANDOFF, f"## TD-171 · work\nBranch trial base {self.base}\nnext action\n## older\n")
        self.put(work.HISTORY, f"### TD-171 · old\nMap @{self.base} src/shared.rs\ncheck\n### TD-1710\nother")
        self.put(work.REGISTER, "| TD-171 | Verified |\n")
        self.commit()

    def put(self, path, text):
        file = self.root / path
        file.parent.mkdir(exist_ok=True, parents=True)
        file.write_text(text)

    def commit(self):
        work.git("add", ".")
        work.git("-c", "user.name=Test", "-c", "user.email=t@example.org",
                 "commit", "-qm", "trial")

    def test_next_keeps_ambiguous_jobs_link_loss_and_pause_out_of_dispatch(self):
        state = work.resume()
        job = self.root / "job"
        def step(runs, **flags):
            return next_step("TD-171", state, {}, runs, **flags)
        self.assertEqual(step([job, job])["next"], "ambiguous_runs")
        self.put("job/request.json", "{}")
        self.assertEqual(step([job])["next"], "running_or_interrupted")
        self.put("job/transport.json", '{"result_fetched":false}')
        self.assertEqual(step([job])["next"], "connection_lost")
        self.put("job/transport.json", '{"result_fetched":true,"returncode":1}')
        self.put("job/RESULT.json", '{"returncode":1,"verdict":"FAIL"}')
        self.assertEqual(step([job])["next"], "failed")
        with patch("lay_progress.subprocess.check_output") as run:
            result = guide(self.root, "TD-171", state, [job], True, False)
            self.assertEqual(result["next"], "paused")
            run.assert_not_called()

    def test_scoped_pause_in_actual_handoff_heading(self):
        state = work.resume()
        state["note"] = ["## 2026-12-20 · TD-268 · Пауза по просьбе пользователя"]
        with patch("lay_progress.subprocess.check_output",
                   return_value=b'{"changed":["scripts/lay-work.py"]}') as planner:
            self.assertEqual(guide(self.root, "TD-268", state, [], False, False)["next"], "paused")
            planner.assert_not_called()
            result = guide(self.root, "TD-26", state, [], False, False)
            self.assertEqual(result["next"], "affected_check")
            self.assertEqual(result["command"], ["python3", "-B", "scripts/dev-check.py", "check", "--no-tooling"])
            planner.assert_called_once_with(
                [sys.executable, "-B", str(self.root / "scripts/dev-check.py"), "plan", "--no-tooling"],
                cwd=self.root)

    def test_next_does_not_skip_input_proof_or_accept_changed_results(self):
        state = work.resume()
        job = self.root / "verified"
        self.put("verified/request.json", "{}")
        self.put("verified/transport.json", '{"result_fetched":true,"returncode":0}')
        self.put("verified/RESULT.json", '{"returncode":0,"verdict":"PASS"}')
        plan = dict(changed=["scripts/lay-work.py"], review=dict(basis="unchanged", changes={}))
        def step(**kwargs):
            return next_step("TD-171", state, plan, [job], **kwargs)["next"]
        self.assertEqual(step(), "independent_review")
        self.assertEqual(step(feedback=True), "resolve_review")
        plan["changed"] = []
        plan["review"]["prior_changes"] = ["src/lib.rs"]
        self.assertEqual(step(), "verify_input_evidence")
        plan["changed"] = [work.HISTORY]
        plan["review"].update(basis="notes", changes={work.HISTORY: "content"})
        self.assertEqual(step(), "verify_input_evidence")
        plan["changed"] = ["src/generated/architecture_graph_receipt.json", "scripts/lay-work.py"]
        plan.update(review=dict(basis="verify_dependencies", changes={"tests/tools.py": "content"}))
        result = next_step("TD-171", state, plan, [job], feedback=True)
        self.assertEqual(result["next"], "affected_check")
        self.assertEqual(result["command"], ["python3", "-B", "scripts/dev-check.py", "check", "--since-pass", str(job)])
        self.assertEqual(next_step("TD-171", state, {}, [job])["next"], "unverified_completion")
        plan["changed"].append("src/lib.rs")
        self.assertEqual(step(), "verify_input_evidence")
        plan.update(changed=[work.HISTORY], review=dict(basis="notes", changes={work.HISTORY: "content"}))
        self.assertEqual(step(), "check_notes")
        state["warnings"].append("CHANGED_SINCE_SNAPSHOT")
        self.assertEqual(step(), "inspect_drift")

    def test_command_drops_completed_steps_if_checkout_changes_during_plan(self):
        state = work.resume()
        with patch.object(sys, "argv", ["lay-work.py", "next", "TD-171"]), \
                patch.object(work, "resume", side_effect=[state, dict(state, worktree="different")]), \
                patch("lay_progress.guide", return_value=dict(completed=["all_target_source_check"])), \
                patch("builtins.print") as output:
            work.main()
        response = json.loads(output.call_args.args[0])
        self.assertEqual(response["next"], "inspect_drift")
        self.assertEqual(response["completed"], [])

    def test_only_exact_known_generated_paths_are_folded(self):
        self.put("graphify-out/graph.json", "changed\n")
        self.put("graphify-out/unknown.json", "new\n")
        self.put("src/space and\ttab", "new\n")
        self.commit()
        report = work.review("HEAD^", "HEAD")
        self.assertEqual(report["generated"]["files"], 1)
        self.assertEqual(report["generated"]["lines"], 2)
        self.assertEqual(report["authored"]["files"], 2)
        self.put("untracked", "new")
        self.assertIn(["untracked", "untracked", "-"], work.review("HEAD")["authored"]["paths"])
        self.assertFalse(work.review("HEAD", "HEAD")["authored"]["paths"])

    def test_resume_and_causal_map_detect_stale_context(self):
        self.assertEqual(work.resume()["warnings"], [])
        self.assertEqual(work.inspect_task("TD-171")["section_count"], 2)
        with self.assertRaises(ValueError):
            work.inspect_task("TD-17")
        self.put("src/shared.rs", "changed")
        self.assertEqual(work.inspect_task("TD-171")["inspect_first"], ["src/shared.rs"])
        self.assertIn("DIRTY_CHECKOUT", work.resume()["warnings"])
        self.commit()
        work.git("checkout", "-qb", "other")
        self.assertEqual(work.resume()["warnings"], ["BRANCH_CHANGED", "HEAD_MOVED_SINCE_HANDOFF"])
        self.assertEqual(work.inspect_task("TD-171")["recheck_count"], 1)

    def test_brief_gives_counts_and_pointers_without_history(self):
        self.put(work.REGISTER, "# Register\n| TD-171 | Verified | Retain target | Detailed note |\n")
        self.put(work.HANDOFF, f"## TD-171 · work\nBranch trial base {self.base}\nDetailed handoff\n")
        self.put("src/shared.rs", "changed\n")
        self.put("graphify-out/graph.json", "changed\n")
        self.put("graphify-out/unknown.json", "new\n")
        for i in range(12):
            self.put(f"a/{i}.py", "new\n")
        result = work.brief("TD-171")
        self.assertEqual(result["checkout"], str(self.root))
        self.assertEqual(result["section_count"], 2)
        self.assertEqual(result["register"], dict(file=work.REGISTER, line=2, status="Verified",
                                                  summary="Retain target"))
        self.assertEqual(result["evidence"], [dict(file=work.HANDOFF, line=1),
                                              dict(file=work.HISTORY, line=1)])
        self.assertEqual(result["changes"], dict(authored=16, generated=1))
        self.assertLessEqual(len(result["inspect_first"]), 12)
        self.assertEqual(result["inspect_first"][0], "src/shared.rs")
        self.assertNotIn("graphify-out/graph.json", result["inspect_first"])
        self.assertNotIn("Detailed", json.dumps(result))

    def test_brief_compare_keeps_warnings_and_detects_dirty_byte_drift(self):
        self.put(work.HANDOFF, f"## TD-171 · Пауза\nBranch trial base {self.base}\n")
        self.put("src/shared.rs", "one\n")
        snapshot = self.root.with_suffix(".json")
        self.addCleanup(snapshot.unlink, missing_ok=True)
        first = work.brief("TD-171")
        snapshot.write_text(json.dumps(first))
        same = work.brief("TD-171", previous=snapshot)
        self.assertEqual(same["drift"], [])
        self.assertEqual(same["warnings"], ["DIRTY_CHECKOUT", "PAUSED"])
        self.assertEqual(same["head"], first["head"])
        for key in ("register", "handoff", "evidence", "inspect_first"):
            self.assertNotIn(key, same)
        snapshot.write_text(json.dumps(same))
        self.assertNotIn("CHANGED_SINCE_SNAPSHOT", work.resume(snapshot)["warnings"])
        self.assertEqual(work.brief("TD-171", previous=snapshot), same)
        self.put("src/shared.rs", "two\n")
        changed = work.brief("TD-171", previous=snapshot)
        self.assertEqual(changed["changes"], first["changes"])
        self.assertEqual(changed["drift"], ["worktree"])
        self.assertEqual(changed["warnings"], ["DIRTY_CHECKOUT", "PAUSED", "CHANGED_SINCE_SNAPSHOT"])
        self.assertIn("register", changed)
        self.assertIn("CHANGED_SINCE_SNAPSHOT", work.resume(snapshot)["warnings"])

    def test_brief_rejects_checkout_changes_during_readout(self):
        snapshot = self.root.with_suffix(".json")
        self.addCleanup(snapshot.unlink, missing_ok=True)
        snapshot.write_text(json.dumps(work.brief("TD-171")))
        inspect_task = work.inspect_task

        def edit_register(*args, **kwargs):
            self.put(work.REGISTER, "| TD-171 | Reopened |\n")
            return inspect_task(*args, **kwargs)

        with patch.object(work, "inspect_task", side_effect=edit_register), \
                self.assertRaisesRegex(ValueError, "checkout changed during brief preparation"):
            work.brief("TD-171", previous=snapshot)
        updated = work.brief("TD-171", previous=snapshot)
        self.assertEqual(updated["drift"], ["worktree"])
        self.assertEqual(updated["register"]["status"], "Reopened")

    def test_brief_run_keeps_interruption_and_first_failure_visible(self):
        area = tempfile.TemporaryDirectory()
        self.addCleanup(area.cleanup)
        run = Path(area.name)
        report = run / "RESULT.json"
        self.assertEqual(work.brief("TD-171", run=run)["run"]["status"], "missing_request")
        (run / "request.json").write_text("{}")
        report.write_text('{"returncode":0,"verdict":"PASS"}')
        argv = ["lay-work.py", "brief", "TD-171", "--run", str(run)]
        with patch.object(sys, "argv", argv), patch("builtins.print") as output, \
                patch("lay_progress.guide") as plan, patch("lay_batch.dispatch") as dispatch:
            work.main()
            plan.assert_not_called()
            dispatch.assert_not_called()
        first = json.loads(output.call_args.args[0])
        self.assertEqual(first["run"], dict(status="running_or_interrupted", report=str(report)))
        snapshot = run / "brief.json"
        snapshot.write_text(json.dumps(first))
        transport = run / "transport.json"
        transport.write_text('{"returncode":1,"result_fetched":true}')
        report.write_text(json.dumps(dict(returncode=1, verdict="FAIL",
                                          tests=dict(selected=2, executed=2, failed=2, passed=True),
                                          test_failures=[dict(target="ime", test="x" * 240,
                                                              failure_block="raw secret"),
                                                         dict(target="other", test="later failure")])))
        failed = work.brief("TD-171", previous=snapshot, run=run)
        self.assertEqual(failed["drift"], ["run"])
        self.assertEqual(failed["run"], dict(status="failed", report=str(report),
                                            counts=dict(selected=2, executed=2, failed=2),
                                            first_failure=dict(target="ime", test="x" * 160)))
        transport.write_text('{"returncode":0,"result_fetched":true}')
        report.write_text('{"returncode":0,"verdict":"PASS"}')
        completed = work.brief("TD-171", run=run)["run"]
        self.assertEqual(completed, dict(status="compare", report=str(report)))

    def test_baseline_with_checkout_path_and_malformed_suffix(self):
        def warnings(suffix):
            self.put(work.HANDOFF, f"## TD-268\nBranch trial base {self.base}{suffix}\n")
            return work.resume()["warnings"]
        self.assertNotIn("MISSING_BASELINE", warnings(" in " + str(self.root)))
        self.assertNotIn("MISSING_BASELINE", warnings(""))
        self.assertIn("MISSING_BASELINE", warnings("x in /checkout"))
        self.assertIn("MISSING_BASELINE", warnings(" in ../other"))

    def test_map_inputs_beyond_excerpt_and_snapshot_content(self):
        self.put(work.HISTORY, f"### TD-171\nMap @{self.base} src/shared.rs\nnext\nmore\nnotes/file.md `Cargo.toml`\n")
        self.put("Cargo.toml", "changed")
        self.put("notes/file.md", "one")
        snapshot = self.root.parent / (self.root.name + ".json")
        self.addCleanup(snapshot.unlink, missing_ok=True)
        snapshot.write_text(json.dumps(work.resume()))
        self.assertNotIn("CHANGED_SINCE_SNAPSHOT", work.resume(snapshot)["warnings"])
        self.put("notes/file.md", "two")
        self.assertIn("CHANGED_SINCE_SNAPSHOT", work.resume(snapshot)["warnings"])
        snapshot.write_text(json.dumps(work.resume()))
        (self.root / "notes/file.md").chmod(0o755)
        self.assertIn("CHANGED_SINCE_SNAPSHOT", work.resume(snapshot)["warnings"])
        self.assertEqual(work.inspect_task("TD-171")["inspect_first"], ["Cargo.toml", "notes/file.md"])
        self.assertEqual(len(work.inspect_task("TD-171", index=True)), 2)

    def test_exact_task_links_and_active_register_boundary(self):
        self.put(work.REGISTER, (
            "| TD-1600 | neighbor |\n"
            "| TD-162 | see [TD-160](related.md) |\n"
            "| [TD-160](160-task.md) | active |\n"
            "| [TD-161](161-task.md) extra | malformed |\n"
            "## Архив\n"
            "| TD-160 | obsolete |\n"
            "| TD-161 | obsolete |\n"
            "| [TD-163](old.md) | obsolete |\n"
        ))
        self.assertEqual(work.inspect_task("TD-160")["register"],
                         "| [TD-160](160-task.md) | active |")
        self.assertEqual(work.inspect_task("TD-160", index=True), [])
        self.assertIn("see [TD-160]", work.inspect_task("TD-162")["register"])
        for task in ("TD-16", "TD-161", "TD-163"):
            with self.subTest(task=task), self.assertRaisesRegex(ValueError, "unknown task"):
                work.inspect_task(task)

    def test_patch_includes_new_files(self):
        self.put("new file.py", "sample_change\n")
        code = ("import sys, runpy, pathlib; sys.path.insert(0,sys.argv[1]); "
                "review=runpy.run_path(sys.argv[2])['review']; "
                "review.__globals__['ROOT']=pathlib.Path.cwd(); review('HEAD', patch=True)")
        output = subprocess.check_output([sys.executable, "-B", "-c", code, SCRIPTS, work.__file__],
                                         cwd=self.root, text=True)
        self.assertIn("+sample_change", output)
