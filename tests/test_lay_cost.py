"""Pricing follows observed models and the existing interval and identity rules."""

import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from lay_cost import priced
from lay_usage import aggregate


def at(second):
    return f"2026-12-20T13:00:{second:02d}+03:00"


def event(kind, second, **payload):
    return dict(type=kind, timestamp=at(second), payload=payload)


def usage(second, ident, model="model-a", *, thread="main-private", turn_id=None,
          incoming=1_000_000, cached=0, outgoing=0):
    record = event("token_usage_record", second, response_id=ident, thread_id=thread,
                   usage=dict(input_tokens=incoming, cached_input_tokens=cached, output_tokens=outgoing))
    if model is not None:
        record["payload"]["model"] = model
    if turn_id is not None:
        record["payload"]["turn_id"] = turn_id
    return record


def function(second, name, ident):
    return event("response_item", second, type="function_call", name=name, call_id=ident,
                 arguments="message-private mentioning spawn_agent and wait_agent")


class CostTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        self.ledger = root / "marks-private"
        self.main = root / "rollout-private"
        self.rates = root / "rates-private"
        self.review = root / "review-private"
        self.impl = root / "implementation-private"
        self.write(self.ledger, [dict(at=at(second), task=task) for second, task in (
            (0, "TD-8"), (10, "pause"), (20, "TD-9+TD-10"), (30, "end"),
        )])
        self.rates.write_text('{"model-a":[2,0.5,4],"model-b":[3,1,6],"model-free":[0,0,0]}')

    @staticmethod
    def write(path, records):
        path.write_text("".join(json.dumps(record) + "\n" for record in records))

    def rollout(self, path, *records, thread="main-private", parent=None):
        self.write(path, [dict(type="session_meta", payload=dict(id=thread, parent_thread_id=parent)),
                          *records])

    def price(self, reviews=(), implementations=()):
        return priced(self.ledger, self.main, reviews, implementations, self.rates)

    def test_exact_prices_and_context_for_mixed_models_roles_and_shared_intervals(self):
        repeat = usage(10, "same-private", turn_id="turn-private", cached=150_000, outgoing=100_000)
        self.rollout(
            self.main,
            event("turn_context", 0, model="model-b", effort="high", turn_id="initial-private"),
            usage(0, "start-private", None),
            function(0, "followup_task", "outside-private"),
            function(7, "spawn_agent", "spawn-private"),
            usage(8, "first-private", "model-b", turn_id="initial-private", incoming=500_000, cached=200_000),
            function(8, "some_other_tool", "other-private"),
            event("turn_context", 9, model="model-a", effort="max", turn_id="turn-private"),
            repeat, repeat,
            function(10, "collaboration.spawn_agent", "spawn-private"),
            usage(20, "pause-private", incoming=200_001, cached=200_001),
            function(21, "collaboration.wait_agent", "wait-private"),
            event("turn_context", 22, model="model-b", effort="xhigh", turn_id="next-private"),
            event("compacted", 29),
            usage(30, "last-private", "model-b", turn_id="different-private",
                  incoming=400_000, cached=300_000, outgoing=50_000),
            usage(31, "late-private", None),
            function(31, "interrupt_agent", "late-call-private"),
        )
        self.rollout(self.review, usage(25, "reviewed-private", thread="reviewer-private"),
                     function(26, "spawn_agent", "child-call-private"),
                     thread="reviewer-private", parent="main-private")
        self.rollout(self.impl, usage(20, "built-private", "model-b", thread="worker-private"),
                     usage(30, "free-private", "model-free", thread="worker-private"),
                     thread="worker-private", parent="main-private")
        reviews, implementations = [f"TD-9={self.review}"], [f"TD-9+TD-10={self.impl}"]
        data = self.price(reviews, implementations)
        baseline = aggregate(self.ledger, self.main, reviews, implementations=implementations)
        self.assertEqual({key: data[key] for key in baseline}, baseline)
        self.assertEqual(data["pricing"], dict(complete=True, total_credits=9.2750005, warnings=[]))
        self.assertEqual(data["models"]["main/TD-8"], {
            "model-a": dict(calls=1, new_input=850_000, cached_input=150_000,
                            output=100_000, efforts=["max"], credits=2.175),
            "model-b": dict(calls=1, new_input=300_000, cached_input=200_000,
                            output=0, efforts=["high"], credits=1.1),
        })
        self.assertEqual(data["models"]["main/TD-9+TD-10"]["model-b"]["efforts"], [])
        self.assertNotIn("main/TD-9", data["models"])
        self.assertNotIn("main/TD-10", data["models"])
        self.assertEqual(data["models"]["main/unassigned"]["model-a"]["credits"], 0.1000005)
        self.assertEqual(data["models"]["review/TD-9"]["model-a"]["credits"], 2)
        self.assertEqual(data["models"]["implementation/TD-9+TD-10"]["model-b"]["credits"], 3)
        self.assertEqual(data["models"]["implementation/TD-9+TD-10"]["model-free"]["credits"], 0)
        self.assertEqual(data["main_context"], dict(
            calls=4, input_tokens_total=2_100_001, input_tokens_max=1_000_000,
            input_tokens_first=500_000, input_tokens_last=400_000,
            cached_input_above_150k=3, cached_input_above_200k=2, agent_management_calls=2,
        ))
        self.assertNotIn("-private", json.dumps(data))

    def test_missing_model_is_unknown_even_with_turn_context(self):
        self.rollout(self.main, event("turn_context", 1, model="model-a", effort="max"),
                     usage(5, "missing-private", None), usage(25, "priced-private"))
        data = self.price()
        self.assertTrue(data["complete"])
        self.assertEqual(data["pricing"], dict(complete=False, total_credits=None,
                                              warnings=["main/TD-8/missing_model"]))
        self.assertNotIn("main/TD-8", data["models"])
        self.assertEqual(data["models"]["main/TD-9+TD-10"]["model-a"]["credits"], 2)
        self.assertEqual(data["main_context"]["calls"], 2)

    def test_unpriced_exact_model_does_not_fall_back_to_another_rate(self):
        self.rollout(self.main, usage(5, "missing-rate-private", "model-A"), usage(25, "priced-private"))
        data = self.price()
        self.assertEqual(data["pricing"], dict(complete=False, total_credits=None,
                                              warnings=["main/TD-8/missing_rate"]))
        self.assertIsNone(data["models"]["main/TD-8"]["model-A"]["credits"])

    def test_same_response_with_conflicting_models_is_never_priced(self):
        self.rollout(self.main, usage(5, "conflict-private"), usage(5, "conflict-private", "model-b"),
                     usage(25, "priced-private"))
        data = self.price()
        self.assertTrue(data["complete"])
        self.assertEqual(data["total"]["calls"], 2)
        self.assertEqual(data["pricing"], dict(complete=False, total_credits=None,
                                              warnings=["main/TD-8/conflicting_model"]))
        self.assertIsNone(data["models"]["main/TD-8"]["model-a"]["credits"])

    def test_cross_role_response_is_deduplicated_and_leaves_total_unknown(self):
        self.rollout(self.main, usage(5, "duplicate-private"), usage(25, "unique-private"))
        self.rollout(self.review, usage(5, "duplicate-private", thread="reviewer-private"),
                     thread="reviewer-private", parent="main-private")
        data = self.price([f"TD-8={self.review}"])
        self.assertEqual(data["total"]["calls"], 2)
        self.assertIn("review/TD-8/conflicting_usage", data["warnings"])
        self.assertNotIn("review/TD-8", data["models"])
        self.assertEqual(data["pricing"], dict(complete=False, total_credits=None,
                                              warnings=["incomplete_usage"]))

    def test_missing_interval_or_source_leaves_total_unknown(self):
        self.rollout(self.main, usage(5, "only-private"))
        data = self.price(implementations=[f"TD-8={self.impl}"])
        self.assertIn("main/TD-9+TD-10/no_usage_interval_3", data["warnings"])
        self.assertIn("implementation/TD-8/missing_source", data["warnings"])
        self.assertEqual(data["pricing"], dict(complete=False, total_credits=None,
                                              warnings=["incomplete_usage"]))

    def test_duplicate_td_numbers_in_shared_labels_are_rejected(self):
        self.rollout(self.main, usage(5, "first-private"), usage(25, "last-private"))
        duplicate_review = [f"TD-9+TD-9={self.review}"]
        with self.assertRaisesRegex(ValueError, "duplicate TD number"):
            aggregate(self.ledger, self.main, duplicate_review)
        with self.assertRaises(ValueError):
            self.price(duplicate_review)
        self.write(self.ledger, [dict(at=at(0), task="TD-9+TD-9"), dict(at=at(30), task="end")])
        with self.assertRaisesRegex(ValueError, "duplicate TD number"):
            aggregate(self.ledger, self.main)
        with self.assertRaises(ValueError):
            self.price()

    def test_noncanonical_review_labels_are_rejected_with_valid_usage(self):
        self.write(self.ledger, [dict(at=at(0), task="TD-9"), dict(at=at(30), task="end")])
        self.rollout(self.main, usage(5, "main-call-private"))
        self.rollout(self.review, usage(10, "reviewed-private", thread="reviewer-private"),
                     thread="reviewer-private", parent="main-private")
        self.assertTrue(self.price([f"TD-9={self.review}"])["pricing"]["complete"])
        for alias in ("TD-09", "TD-0", "TD-\u0669", "TD-9+TD-09"):
            with self.subTest(alias=alias):
                with self.assertRaisesRegex(ValueError, "canonical positive ASCII TD numbers"):
                    aggregate(self.ledger, self.main, [f"{alias}={self.review}"])
                with self.assertRaises(ValueError):
                    self.price([f"{alias}={self.review}"])

    def test_agent_management_requires_direct_call_evidence(self):
        first, last = usage(5, "first-private"), usage(25, "last-private")
        fake = event("response_item", 12, type="message", name="spawn_agent", call_id="message-private")
        for records, expected in (
            ([fake], None),
            ([function(12, "other_tool", "tool-private"), fake], 0),
            ([function(12, "spawn_agent", None)], None),
        ):
            with self.subTest(expected=expected):
                self.rollout(self.main, first, *records, last)
                data = self.price()
                self.assertTrue(data["pricing"]["complete"])
                self.assertEqual(data["main_context"]["agent_management_calls"], expected)

    def test_agent_model_listing_counts_once_per_direct_call(self):
        self.rollout(self.main, usage(5, "first-private"),
                     function(12, "list_agent_models", "lookup-a-private"),
                     function(13, "functions.list_agent_models", "lookup-b-private"),
                     function(14, "functions.list_agent_models", "lookup-a-private"),
                     usage(25, "last-private"))
        self.assertEqual(self.price()["main_context"]["agent_management_calls"], 2)

    def test_invalid_rate_inputs_are_refused(self):
        self.rollout(self.main, usage(5, "first-private"), usage(25, "last-private"))
        for values in (
            '[]', '{', '{"model-a":[1,2]}', '{"model-a":[1,2,3,4]}',
            '{"model-a":[1,-2,3]}', '{"model-a":[true,2,3]}', '{"model-a":["1",2,3]}',
            '{"model-a":[NaN,2,3]}', '{"model-a":[Infinity,2,3]}', '{"model-a":[1e400,2,3]}',
            '{"model-a":[1,2,3],"model-a":[4,5,6]}',
        ):
            with self.subTest(values=values):
                self.rates.write_text(values)
                with self.assertRaises(ValueError):
                    self.price()

    def test_unrepresentable_price_preserves_counters_and_leaves_total_unknown(self):
        self.rates.write_text('{"model-a":[1e308,0,0]}')
        self.rollout(self.main, usage(5, "big-private", incoming=10_000_000), usage(25, "last-private"))
        data = self.price()
        self.assertEqual(data["total"]["new_input"], 11_000_000)
        self.assertIsNone(data["models"]["main/TD-8"]["model-a"]["credits"])
        self.assertEqual(data["pricing"], dict(complete=False, total_credits=None,
                                              warnings=["main/TD-8/price_out_of_range"]))


if __name__ == "__main__":
    unittest.main()
