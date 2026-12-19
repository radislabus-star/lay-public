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
