"""Small offline checks for the exact generation carried by the executable."""

import hashlib
import json
import unittest

import package


class PredictionPackage(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data = package.DEFAULT.read_bytes()
        cls.manifest = json.loads(package.DEFAULT.with_suffix(".json").read_text())
        cls.parts = package.verify(cls.data, cls.manifest)
        cls.inventory = cls.manifest["inventory_sha256"]

    def test_manifest_requires_the_adaptation_license(self):
        missing = dict(self.manifest)
        self.assertEqual(missing.pop("license"), "CC-BY-SA-4.0")
        for manifest in (missing, dict(missing, license=None), dict(missing, license="MIT"),
                         dict(missing, license="CC-BY-SA-3.0")):
            with self.subTest(license=manifest.get("license", "missing")):
                with self.assertRaisesRegex(ValueError, "license"):
                    package.verify(self.data, manifest)

    def test_published_notice_matches_the_embedded_attribution(self):
        notice = package.DEFAULT.with_name("notice.txt").read_bytes()
        self.assertEqual(self.parts["notice.txt"], notice)
        for label in (b"CC BY-SA 4.0", b"CC BY-SA 3.0"):
            with self.subTest(label=label), self.assertRaisesRegex(ValueError, "attribution"):
                package.encode({**self.parts, "notice.txt": notice.replace(label, b"")}, self.inventory)

    def test_suffixed_or_legacy_short_bands_cannot_claim_current_layout(self):
        for name in ("grammar.bin", "resolver.bin"):
            body = self.parts[name][:-32]
            flag = len(package.PARTS[name]) + 40
            self.assertEqual(body[flag], 2)
            legacy = body[:flag] + bytes([1]) + body[flag + 1:]
            for corrupt, error in ((legacy, "representation"), (body + bytes(52), "length"),
                                   (body[:-52], "length")):
                with self.subTest(section=name, difference=len(corrupt) - len(body)):
                    resealed = corrupt + hashlib.sha256(corrupt).digest()
                    with self.assertRaisesRegex(ValueError, error):
                        package.encode({**self.parts, name: resealed}, self.inventory)

    def test_substituted_context_models_require_the_same_training_inventory(self):
        for name in ("grammar.bin", "resolver.bin", "spelling.bin"):
            body = bytearray(self.parts[name][:-32])
            body[len(package.PARTS[name])] ^= 1
            mixed = bytes(body) + hashlib.sha256(body).digest()
            with self.assertRaisesRegex(ValueError, "grammatical inventory|spelling context"):
                package.encode({**self.parts, name: mixed}, self.inventory)

    def test_assembly_is_bound_to_reviewed_training_sections(self):
        metadata = {k: v for k, v in self.manifest.items() if k != "payload"}
        with self.assertRaisesRegex(ValueError, "reviewed training"):
            package.assemble(self.parts, metadata)
        metadata["reviewed_sections"] = {
            k: v["sha256"] for k, v in self.manifest["payload"]["sections"].items()
        }
        data, manifest = package.assemble(self.parts, metadata)
        self.assertEqual((data, manifest), (self.data, self.manifest))
        for name in ("resolver.bin", "lexical.dawg"):
            cut = self.parts[name][:60]
            changed = {**self.parts, name: cut + hashlib.sha256(cut).digest()}
            with self.assertRaisesRegex(ValueError, "reviewed training"):
                package.assemble(changed, metadata)

    def test_verified_v10_terminal_prefix_and_distinct_yo(self):
        import struct
        # Three spellings: ел, ела, ёж. Nodes are in child-before-parent order.
        end = 1 << 33
        nodes = [end | (1 << 34), end | (2 << 34) | 1,
                 (1 << 39) | (2 << 34) | (1 << 11),
                 (2 << 39) | (1 << 34) | (1 << 6),
                 (3 << 39) | (3 << 34) | (1 << 5) | (1 << 32)]
        body = self.parts["lexical.dawg"][:40] + struct.pack(
            "<II5Q5I", 5, 5, *nodes, 0, 1, 0, 2, 3)
        parts = {**self.parts, "lexical.dawg": body + hashlib.sha256(body).digest()}
        data = package.encode(parts, self.inventory)
        manifest = dict(self.manifest, payload=package.describe(data, parts))
        with self.assertRaisesRegex(ValueError, "identity"):
            package.verified_v10_membership(data, self.manifest)
        contains = package.verified_v10_membership(data, manifest)
        for word in ("ел", "ела", "ёж", "ел"):
            self.assertTrue(contains(word), word)
        for word in ("е", "ё", "еж", "ёл", "еl", "Ёж", "ел.", "", "а" * 33):
            self.assertFalse(contains(word), word)

    def test_round_trip(self):
        self.assertEqual(self.data, package.encode(self.parts, self.inventory))
        self.assertEqual(list(self.parts), list(package.PARTS))

    def test_truncation_trailer_and_manifest_disagreement(self):
        for bad in [self.data[:9], self.data[:-1], self.data + b"\0"]:
            with self.assertRaises(ValueError):
                package.verify(bad, self.manifest)
        wrong = dict(self.manifest, payload=dict(self.manifest["payload"], bytes=1))
        with self.assertRaisesRegex(ValueError, "identity"):
            package.verify(self.data, wrong)

    def test_missing_attribution_reordering_and_mismatched_inventory(self):
        with self.assertRaisesRegex(ValueError, "attribution"):
            package.encode({**self.parts, "notice.txt": b"Lay Russian data"}, self.inventory)
        with self.assertRaisesRegex(ValueError, "inventory"):
            package.encode(dict(reversed(self.parts.items())), self.inventory)
        with self.assertRaisesRegex(ValueError, "prefix inventory"):
            package.encode(self.parts, "0" * 64)

    def test_swapping_one_training_section_breaks_binding_even_with_valid_digest(self):
        for section in ("forms.bin", "relations.bin"):
            body = bytearray(self.parts[section][:-32])
            body[-1] ^= 1
            invalid = {**self.parts, section: bytes(body) + self.parts[section][-32:]}
            with self.assertRaisesRegex(ValueError, "checksum"):
                package.encode(invalid, self.inventory)
            valid_but_different = bytes(body) + hashlib.sha256(body).digest()
            with self.assertRaisesRegex(ValueError, "ranking inventories"):
                package.encode({**self.parts, section: valid_but_different}, self.inventory)


class EndingEvaluation(unittest.TestCase):
    def test_tail_lengths_and_morphology_overlap_without_repeat_input(self):
        from schema import tail_masks
        masks, result = tail_masks("машинами", "машина", "NOUN",
                                   "Case=Ins|Number=Plur",
                                   lambda _: {("машина", "N.Ins.Plur", 3)})
        self.assertEqual(result, "matched")
        self.assertEqual(masks, {"машинам": ["last1"], "машина": ["last2"],
                                 "машин": ["last3", "ending"], "маши": ["last4"],
                                 "маш": ["k3"]})
        masks, result = tail_masks("тишина", "тишина", "NOUN", "_", lambda _: set())
        self.assertEqual(result, "unmatched")
        self.assertEqual(masks["тиш"], ["last3", "k3"])

    def test_ending_agreement_alone_does_not_identify_a_word(self):
        from schema import form_outcome
        table = {"делаем": {("делать", "V.Pres.Plur.1", 3)},
                 "делают": {("делать", "V.Pres.Plur.3", 3)},
                 "держим": {("держать", "V.Pres.Plur.1", 2)}}

        def lookup(s):
            return table.get(s, set())

        def score(*choices):
            return form_outcome("делаем", "делать", "V.Pres.Plur.1", "де", choices, lookup)

        self.assertTrue(score("делаем")["slot_certain"])
        self.assertTrue(score("делают", "делаем")["recoverable_role"])
        self.assertFalse(score("держим")["lemma_known"])
        self.assertFalse(score()["lemma_known"])
        # Exact left prefix and exact tail alone need not identify the stem.
        table["доделаем"] = {("доделать", "V.Pres.Plur.1", 3)}
        other = form_outcome("делаем", "делать", "V.Pres.Plur.1", "д", ["доделаем"], lookup)
        self.assertTrue(other["same_tail_other_word"])
        self.assertFalse(other["slot_possible"])

    def test_only_unique_nonzero_agreeing_boundary_is_accepted(self):
        from schema import mask, reading, tag_slot

        features = "VerbForm=Fin|Number=Plur|Tense=Pres|Person=1"
        role = reading("VERB", features)
        self.assertEqual(role, tag_slot("VERB,impf,tran plur,1per,pres,indc"))
        other = tag_slot("VERB,impf,tran plur,3per,pres,indc")

        def select(*variants):
            return mask("пишем", "писать", "VERB", features, lambda _: variants)

        row = ("писать", role, 2)
        self.assertEqual(select(row, row, ("писать", other, 1)), ("пиш", "matched"))
        self.assertEqual(select(("писать", other, 2), ("пить", role, 1)), (None, "unmatched"))
        self.assertEqual(select(row, ("писать", role, 3)), (None, "ambiguous_boundary"))
        self.assertEqual(select(("писать", role, 0)), (None, "zero"))
        self.assertEqual(select(("писать", role, 5)), (None, "outside_limits"))

    def test_pairs_keep_one_position_per_axis_and_grammatical_slice(self):
        from evaluate import Request, paired_changes

        row = Request("рядом", "дом", "дома",
                      ("ambiguous", "independent", "pos_NOUN", "case/Gen"),
                      ("last1", "k3", "ending"), "дом", "N.Gen.Sing")
        labels = list(row.labels())
        self.assertEqual(len(labels), len(set(labels)))
        changed = paired_changes([row] * 4, [0, 1, 3, 1], [1, 2, 0, 1])
        for key in ("k3", "ending", "ending/independent/ambiguous/pos_NOUN",
                    "ending/ambiguous/case/Gen", "ending/independent/case/Gen"):
            self.assertEqual(changed[key], {"gain": 1, "loss": 1, "same": 2})
        self.assertNotIn("ending/independent/unambiguous", changed)
        with self.assertRaises(ValueError):
            paired_changes([row], [1], [])

    def test_an_ambiguous_case_can_have_a_unique_lemma(self):
        from schema import form_outcome

        table = {"дома": {("дом", "N.Gen.Sing", 1), ("дом", "N.Nom.Plur", 1)},
                 "домик": {("домик", "N.Nom.Sing", 0)}}

        def score(*choices):
            return form_outcome("дома", "дом", "N.Gen.Sing", "дом", choices, table.get)

        result = score("дома")
        self.assertTrue(result["unique_lemma"] and result["correct_ambiguous_case"])
        self.assertFalse(result["slot_certain"] or result["correct_unambiguous"])
        result = score("домик", "дома")
        self.assertFalse(result["lemma_known"] or result["correct_ambiguous_case"])
        self.assertTrue(result["lemma_in_list"])
        table["дома"].add(("дома", "D", 0))
        self.assertFalse(score("дома")["unique_lemma"])
        self.assertFalse(score()["lemma_in_list"])

    def test_tail_does_not_count_typed_letters(self):
        from schema import form_outcome

        def outcome(first):
            return form_outcome("ванна", "ванна", "N.Nom.Sing", "ван", [first],
                                lambda word: {("ванна", "N.Nom.Sing", 2)} if word == "ванна" else set())

        self.assertFalse(outcome("вана")["same_tail"])
        self.assertTrue(outcome("ванна")["same_tail"])
        self.assertFalse(outcome("ванна")["same_tail_other_word"])
        self.assertTrue(outcome("ванилина")["same_tail_other_word"])

    def test_sentence_overlap_is_measured_without_changing_population(self):
        from pathlib import Path
        from unittest.mock import patch
        from evaluate import cases, sentence_key

        a, b, c = [[(word, word, "NOUN", "Case=Nom")] for word in ("окно", "лампа", "солнце")]
        train = ({sentence_key(a)}, set(), set(), set())
        development = {sentence_key(b)}
        counted = set()
        path = Path("ru_gsd-ud-test.conllu")
        with patch("evaluate.sentences", return_value=[a, b, c, c]):
            rows, counts = cases(path, train, development=development, counted=counted)
        self.assertEqual(counts["train_sentence"], 1)
        self.assertEqual(counts["used_sentence"], 3)
        self.assertEqual(counts["dev_overlap"], 1)
        self.assertEqual(counts["test_repeat"], 1)
        self.assertEqual(counts["independent"], 1)
        self.assertEqual([r.target for r in rows if "k3" in r.axes], ["лампа", "солнце", "солнце"])
        self.assertEqual([r.target for r in rows if "k3" in r.axes and "independent" in r.groups],
                         ["солнце"])
        with patch("evaluate.sentences", return_value=[c]):
            _, second = cases(path, train, development=development, counted=counted)
        self.assertEqual(second["test_repeat"], 1)

    def test_context_and_features_have_separate_consumers(self):
        from evaluate import events
        from schema import groups_for, reading

        sentence = [("вчера", "вчера", "ADV", "_"), ("!", "!", "PUNCT", "_"),
                    ("в", "в", "ADP", "_"), ("школе", "школа", "NOUN", "Case=Loc|Number=Sing")]
        left, form, lemma, pos, attrs = list(events(sentence))[-1]
        self.assertEqual((left, form, lemma), (("в",), "школе", "школа"))
        self.assertIn("NOUN/Loc", groups_for(pos, attrs))
        self.assertNotEqual(reading(pos, attrs), reading(pos, "Case=Dat|Number=Sing"))
        self.assertIn("person/1Plur", groups_for("VERB", "VerbForm=Fin|Number=Plur|Tense=Fut|Person=1"))


if __name__ == "__main__":
    unittest.main()
