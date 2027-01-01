"""Independent construction and rejection checks for continuation_roles."""
from collections import Counter, defaultdict
import hashlib
from pathlib import Path
import tempfile
import unittest

import continuation_roles as roles


def sentence(number="Plur"):
    return list(roles.sentences(
        "1\tЭти\tэтот\tNOUN\t_\tCase=Acc\t0\troot\t_\t_\n"
        f"2\tВещи\tвещь\tNOUN\t_\tCase=Gen|Number={number}\t1\tnmod\t_\t_"
    ))[0]


class Roles(unittest.TestCase):
    def test_dependency_direction_and_clean_number(self):
        rows = sentence()
        self.assertEqual(list(roles.relations(rows)), [("эти", "этот", "вещь", True)])
        self.assertEqual(list(roles.relations(sentence("Sing"))), [("эти", "этот", "вещь", False)])
        for field, value in [(3, "VERB"), (5, "Case=Dat|Number=Plur"), (6, "0"), (7, "obj"),
                             (9, "CorrectForm=вещей"), (5, "Case=Gen|Typo=Yes|Number=Plur")]:
            altered = sentence()
            altered[-1][field] = value
            self.assertFalse(list(roles.relations(altered)))

    def test_generalization_requires_two_distinct_partners_per_role(self):
        counts = {"dep1": Counter({True: 3, False: 4})}
        pairs = [("a", "head1", "dep1", True), ("b", "head1", "dep1", True)]
        self.assertFalse(roles.compile_keys(pairs * 20, counts)[0])
        pairs.extend([("a", "head1", "dep2", True), ("c", "head2", "dep1", True)])
        expected = sorted(hashlib.sha256(x).digest() for x in (b"G\0a\0head1", b"D\0dep1"))
        self.assertEqual(roles.compile_keys(pairs, counts)[0], b"".join(expected))
        self.assertEqual(roles.compile_keys(reversed(pairs), counts), roles.compile_keys(pairs, counts))

        # Repeated singular evidence with another form of the same head
        # issues one veto. No positive pairing is ever serialized.
        singular = [("plural", "head1", "dep1", False), ("other", "head2", "dep2", False)]
        got, stats = roles.compile_keys(pairs + singular * 2, counts)
        expected.append(hashlib.sha256(b"S\0head1\0dep1").digest())
        self.assertEqual(got, b"".join(sorted(expected)))
        self.assertEqual(stats["S"], 1)
        self.assertFalse(roles.compile_keys(pairs + singular, {})[1].get("D"))
        uncertain = pairs + [("a", "head2", "dep1", False)]
        self.assertFalse(roles.compile_keys(uncertain, counts)[1].get("G"))
        counts["dep1"] = Counter({True: 2, False: 98})
        counts["else"] = Counter({True: 98, False: 2})
        self.assertFalse(roles.compile_keys(pairs + singular, counts)[1].get("S"))

    def test_genitive_baseline_keeps_number_and_rejects_bad_rows(self):
        counts = defaultdict(Counter)
        for form in ["Plur", "Sing", "Plur", "None", "Sing|Typo=Yes"]:
            roles.count_genitives(sentence(form), counts)
        self.assertEqual(counts, {"вещь": Counter({True: 2, False: 1})})

    def test_number_scarcity(self):
        self.assertTrue(roles.governed_number_observed(1, 4, 50, 100))
        self.assertTrue(roles.governed_number_observed(98, 100, 50, 100))
        self.assertFalse(roles.governed_number_observed(4, 100, 50, 100))

    def test_deduplicate_exclude_and_reserve(self):
        seen = set()
        for i in range(60):
            rows = sentence()
            rows[0][1] = str(i)
            digest = roles.signature(rows)
            held_out = int.from_bytes(bytes.fromhex(digest)[:4], "little") % 10 == 0
            self.assertFalse(roles.train(rows, {digest}, set()))
            self.assertEqual(roles.train(rows, set(), seen), not held_out)
            rows[1][1] = rows[1][1].lower()
            self.assertFalse(roles.train(rows, set(), seen))
        self.assertTrue(0 < len(seen) < 60)

    def test_invalid_source(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            (path / "ru-ud-train.conllu").write_bytes(b"bad")
            for name in ["ru-ud-dev.conllu", "ru-ud-train.conllu"]:
                with self.assertRaises(ValueError):
                    roles.build(path, {name: "0" * 64}, set())


if __name__ == "__main__":
    unittest.main()
