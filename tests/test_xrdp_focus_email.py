import ast
from pathlib import Path
import re
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, call

from tests.manual import browser_ime_kde_layout as observer


ACTOR = Path(__file__).resolve().parents[1] / "tests/manual/xrdp_focus.py"
NAMES = {"ObservationBlocked", "PendingObservation", "PendingEmailObservation", "projected_mail_value",
         "snapshot", "email_burst_snapshot", "burst", "mode_read", "decoder", "verify_mode"}


class Clock:
    def __init__(self):
        self.now = 1.040
        self.sleeps = []

    def monotonic(self):
        return self.now

    def sleep(self, seconds):
        self.sleeps.append(seconds)
        self.now += seconds


def load_actor_functions():
    """Use the actor's definitions without starting any browser, DBus or input client."""
    tree = ast.parse(ACTOR.read_text(encoding="utf-8"))
    definitions = [node for node in tree.body if getattr(node, "name", None) in NAMES]
    scope = dict(client="firefox", field="email", SNAP="", _native_field=("peer", "/email"), time=Clock(), re=re)
    exec(compile(ast.Module(body=definitions, type_ignores=[]), str(ACTOR), "exec"), scope)
    return scope


def dom(text, focused=True):
    return dict(raw_text=text, text=text, focused=focused, caret=None)


class EmailBurstSnapshotTests(unittest.TestCase):
    def setUp(self):
        self.actor = load_actor_functions()
        self.clock = self.actor["time"]
        self.row = {}
        self.sample = self.actor["email_burst_snapshot"]
        self.blocked = self.actor["ObservationBlocked"]
        self.pending = self.actor["PendingEmailObservation"]

    def reads(self, dom_values, native_values, properties, focus=(True, True, True, True)):
        samples = iter(dom_values)
        self.dom_at = []

        def observe(*_args):
            self.dom_at.append(self.clock.now)
            return next(samples)

        self.actor.update(js=Mock(side_effect=observe), native_call=Mock(side_effect=native_values),
                          native_property=Mock(side_effect=properties),
                          native_states=Mock(side_effect=[dict(focused=value) for value in focus]))

    def test_straddled_text_and_count_each_reread_all_observations_at_the_regular_point(self):
        for label, before, raw, count, reason in (
            ("text", "привет", "привет ", 7, "DOM/native observations straddle a client update"),
            ("count", "ghbdtn", "ghbdtn ", 6, "email native count changed"),
        ):
            with self.subTest(label=label):
                self.clock.now = 1.040
                self.clock.sleeps.clear()
                self.row.clear()
                self.reads([dom(before), dom("ghbdtn"), dom("ghbdtn"), dom("ghbdtn")],
                           [(raw,), (0,), ("ghbdtn ",), (0,)], [count, len(raw), 7, 7])
                state = self.sample(self.row, 5, 1.120)
                self.assertEqual((state["natural"], state["raw_text"], state["caret"], state["selection"]),
                                 ("ghbdtn ", "ghbdtn", 7, False))
                self.assertEqual(self.row["email_snapshot_retries"], [dict(gesture=5, reason=reason, retried=True)])
                self.assertEqual(self.dom_at[:2], [1.040, 1.040])
                self.assertAlmostEqual(self.dom_at[2], 1.068)
                self.assertAlmostEqual(self.dom_at[3], 1.068)
                self.assertEqual(self.actor["native_states"].call_count, 4)
                self.assertEqual(self.actor["native_property"].call_args_list,
                                 [call("CharacterCount"), call("CaretOffset")] * 2)
                self.assertEqual([request.args[3] for request in self.actor["native_call"].call_args_list],
                                 ["GetText", "GetNSelections"] * 2)

    def test_focus_loss_has_priority_over_a_text_or_count_disagreement(self):
        for values, focus in (([dom("привет", False)], ()),
                              ([dom("привет"), dom("ghbdtn", False)], (True,)),
                              ([dom("привет")], (False,)),
                              ([dom("привет"), dom("ghbdtn")], (True, False))):
            with self.subTest(values=values, focus=focus):
                self.reads(values, [("привет ",), (0,)], [6, 7], focus)
                with self.assertRaisesRegex(self.blocked, "lost focus") as caught:
                    self.sample(self.row, 5, 1.120)
                self.assertNotIsInstance(caught.exception, self.pending)
                self.assertLessEqual(self.actor["js"].call_count, 2)
                self.assertFalse(self.row)
                self.assertFalse(self.clock.sleeps)

    def test_transport_failure_and_other_clients_or_fields_do_not_retry(self):
        cases = (("firefox", "email", OSError("transport")),
                 ("firefox", "email", self.actor["PendingObservation"]("unclassified observation")),
                 ("chrome", "email", self.pending("count")),
                 ("firefox", "text", self.pending("count")))
        for client, field, error in cases:
            with self.subTest(client=client, field=field, error=error):
                snapshot = Mock(side_effect=error)
                self.actor.update(client=client, field=field, snapshot=snapshot)
                with self.assertRaises(type(error)) as caught:
                    self.sample(self.row, 5, 1.120)
                self.assertIs(caught.exception, error)
                snapshot.assert_called_once_with()
                self.assertFalse(self.row)

    def test_second_disagreement_stops_without_a_third_read(self):
        second = self.pending("second disagreement")
        snapshot = Mock(side_effect=[self.pending("first disagreement"), second, {}])
        self.actor["snapshot"] = snapshot
        with self.assertRaises(self.pending) as caught:
            self.sample(self.row, 5, 1.120)
        self.assertIs(caught.exception, second)
        self.assertEqual(snapshot.call_count, 2)
        self.assertEqual(self.row["email_snapshot_retries"], [dict(gesture=5, reason="first disagreement", retried=True)])

    def test_retry_cannot_begin_or_complete_outside_the_gesture_gap(self):
        self.clock.now = 1.120
        snapshot = Mock(side_effect=self.pending("first disagreement"))
        self.actor["snapshot"] = snapshot
        with self.assertRaisesRegex(self.blocked, "outside the original gesture gap"):
            self.sample(self.row, 5, 1.120)
        snapshot.assert_called_once_with()
        self.assertFalse(self.row["email_snapshot_retries"][0]["retried"])

        self.clock.now = 1.040
        self.row.clear()

        def slow_sample():
            if self.clock.now < 1.065:
                raise self.pending("first disagreement")
            self.clock.now += 0.055
            return dict(natural="ghbdtn ")

        self.actor["snapshot"] = snapshot = Mock(side_effect=slow_sample)
        with self.assertRaisesRegex(self.blocked, "exceeded the original gesture gap"):
            self.sample(self.row, 5, 1.120)
        self.assertEqual(snapshot.call_count, 2)
        self.assertTrue(self.row["email_snapshot_retries"][0]["retried"])

    def test_native_field_identity_must_survive_until_the_repeat(self):
        def changed_owner(_seconds):
            self.actor["_native_field"] = ("peer", "/other")
            self.clock.now = 1.068

        self.clock.sleep = changed_owner
        snapshot = Mock(side_effect=self.pending("count mismatch"))
        self.actor["snapshot"] = snapshot
        with self.assertRaisesRegex(self.blocked, "field changed before retry"):
            self.sample(self.row, 5, 1.120)
        snapshot.assert_called_once_with()


class EmailBurstCadenceTests(unittest.TestCase):
    def burst_fixture(self, *, early_fifth=False, wrong_text=False, wrong_mode=False, wrong_engine=False,
                      observation_count=None, late_mode=False):
        actor = load_actor_functions()
        clock = actor["time"]
        row = {}
        layouts = ["ru", "us"]
        events, reads, release_at = [], [], []
        sleep = clock.sleep

        def sample_delay(seconds):
            sleep(0.040 if early_fifth and seconds == 0.068 and len(events) == 5 else seconds)

        def double_shift(starts, scheduled):
            if scheduled is not None:
                clock.now = scheduled
            starts.append(clock.now)
            released = clock.now + 0.160
            release_at.append(released)
            word = "ghbdtn" if len(events) % 2 == 0 else "привет"
            events.append(dict(id="email", text=word, t=(released + 0.080) * 1000))
            clock.now = released + 0.036
            return released

        def snapshot(include_events=False):
            if include_events and observation_count is not None:
                if observation_count == 0:
                    row.pop("observations", None)
                else:
                    del row["observations"][observation_count:]
            if include_events or not events or len(row.get("literal_burst", [])) == 8:
                return dict(now=clock.now * 1000, events=events)
            gesture = len(events)
            reads.append((gesture, clock.now))
            if early_fifth and gesture == 5 and clock.now < release_at[-1] + 0.100:
                raise actor["PendingEmailObservation"]("email native count changed")
            word = "привет" if wrong_text and gesture == 5 else events[-1]["text"]
            return dict(natural=word + " ", raw_text=word, caret=len(word) + 1,
                        selection=False, focused=True)

        def current_layout():
            return "ru" if len(events) % 2 == 0 or (wrong_mode and len(events) == 5) else "us"

        def cmd(*args):
            if args == ("qdbus6", "org.kde.keyboard", "/Layouts", "getLayout"):
                if late_mode and len(events) == 8:
                    clock.now += 0.055
                return str(layouts.index(current_layout()))
            self.assertEqual(args, ("ibus", "engine"))
            if wrong_engine and len(events) == 5:
                return "lay-ime-ru"
            return "lay-ime-" + current_layout()

        def check_output(args, **_kwargs):
            if args[-1] == "org.kde.KeyboardLayouts.getLayoutsList":
                return repr(([(name,) for name in layouts],))
            self.assertEqual(args[-1], "org.kde.KeyboardLayouts.getLayout")
            return f"(uint32 {layouts.index(current_layout())},)"

        clock.sleep = sample_delay
        actor.update(snapshot=snapshot, clear=Mock(), type_text=Mock(), target=Mock(),
                     double_shift=double_shift, rows=[row], cmd=cmd, ast=ast,
                     subprocess=SimpleNamespace(check_output=check_output), physical_keycode=Mock(), tap=Mock())
        return actor, row, reads, release_at

    def verify_burst_mode(self, actor, row, initial_mode):
        row.update(name="rapid-eight", field="email", word="space", before_mode=initial_mode,
                   native_trace_complete=True)
        events, wire = [], []
        route = "ime_committed_tail"
        for i, released in enumerate(row["releases"]):
            ru = bool(i % 2)
            events.extend([
                dict(kind="ibus_manual_toggle_plan", route=route, source=route, target_layout_is_ru=ru),
                dict(kind="ibus_key", stage="double_shift_committed_tail", handled=True),
                dict(kind="ibus_manual_toggle_rpc", stage="complete", status=1, target_layout_is_ru=ru),
            ])
            mode = 'string "RU"' if ru else 'string "EN"'
            for publisher in ("Engine", "Panel"):
                wire.extend([
                    f"signal time={released + 0.050:.6f} interface=org.freedesktop.IBus.{publisher}; member=UpdateProperty",
                    'string "InputMode"', mode, mode,
                ])
        return actor["verify_mode"](row, events, wire, 0, 0, observer)

    def test_regular_and_early_fifth_reads_keep_the_same_eight_gesture_schedule(self):
        schedules = []
        for early_fifth in (False, True):
            with self.subTest(early_fifth=early_fifth):
                actor, row, reads, release_at = self.burst_fixture(early_fifth=early_fifth)
                initial_mode = actor["mode_read"]()
                actor["burst"](True, row)
                schedules.append(row["gesture_starts"])
                verified = self.verify_burst_mode(actor, row, initial_mode)
                self.assertEqual(verified["routes"], ["ime_committed_tail"] * 8)
                self.assertEqual(len(row["matched_targets"]), 8)
                self.assertEqual(len(row["observations"]), 8)
                self.assertEqual(len(row["literal_burst"]), 8)
                self.assertEqual(row["before_probe"], [[["ru", "us"], 0]])
                actor["physical_keycode"].assert_called_once_with(52)
                for i, (observation, literal) in enumerate(zip(row["observations"], row["literal_burst"])):
                    self.assertEqual(observation["text"], literal["native"])
                    self.assertEqual(row["matched_targets"][i]["native_text"], literal["native"])
                    self.assertEqual(row["matched_targets"][i]["text"], literal["dom"])
                    self.assertTrue(observation["text"].endswith(" "))
                    self.assertEqual(observation["caret"], len(observation["text"]))
                    self.assertIs(observation["focused"], True)
                    self.assertIs(observation["selection"], False)
                    self.assertEqual(observation["mode"], ["0", "lay-ime-ru"] if i % 2 else ["1", "lay-ime-us"])
                    self.assertLessEqual(literal["ts"], observation["ts"])
                    self.assertLess(observation["ts"], release_at[i] + 0.036 + 0.120)
                self.assertEqual(len(reads), 9 if early_fifth else 8)
                fifth_reads = [at for number, at in reads if number == 5]
                self.assertEqual(len(fifth_reads), 2 if early_fifth else 1)
                self.assertAlmostEqual(fifth_reads[-1], release_at[4] + 0.104)
                self.assertEqual(bool(row.get("email_snapshot_retries")), early_fifth)
        self.assertEqual(schedules[0], schedules[1])

    def test_coherent_wrong_text_is_not_resampled(self):
        actor, row, reads, _ = self.burst_fixture(wrong_text=True)
        with self.assertRaises(AssertionError):
            actor["burst"](True, row)
        self.assertEqual(len(reads), 8)
        self.assertEqual(row["observations"][4]["text"], "привет ")
        self.assertNotIn("email_snapshot_retries", row)

    def test_wrong_mode_halfway_through_fails_with_all_eight_text_matches(self):
        actor, row, _, _ = self.burst_fixture(wrong_mode=True)
        with self.assertRaises(AssertionError) as caught:
            actor["burst"](True, row)
        self.assertEqual(len(row["matched_targets"]), 8)
        self.assertEqual(len(row["observations"]), 8)
        self.assertEqual(row["observations"][4]["mode"], ["0", "lay-ime-ru"])
        self.assertEqual(caught.exception.args[0], row["observations"])

    def test_verify_mode_rejects_the_wrong_engine_after_eight_matched_email_gestures(self):
        actor, row, _, _ = self.burst_fixture(wrong_engine=True)
        initial_mode = actor["mode_read"]()
        actor["burst"](True, row)
        self.assertEqual(len(row["observations"]), 8)
        self.assertEqual(row["observations"][4]["mode"], ["1", "lay-ime-ru"])
        with self.assertRaisesRegex(AssertionError, "wrong selected IBus engine"):
            self.verify_burst_mode(actor, row, initial_mode)

    def test_verify_mode_requires_exact_email_dom_native_projection(self):
        for defect in ("missing_native_text", "lost_native_space", "wrong_dom_text"):
            with self.subTest(defect=defect):
                actor, row, _, _ = self.burst_fixture()
                initial_mode = actor["mode_read"]()
                actor["burst"](True, row)
                self.assertEqual(len(row["observations"]), 8)
                matched = row["matched_targets"][4]
                if defect == "missing_native_text":
                    del matched["native_text"]
                    error, message = observer.IncompleteKdeLayout, "missing native text"
                else:
                    if defect == "lost_native_space":
                        matched["native_text"] = matched["text"]
                        row["observations"][4].update(text=matched["text"], caret=len(matched["text"]))
                    else:
                        matched["text"] = "привет"
                    error, message = AssertionError, "inconsistent email DOM/native projection"
                with self.assertRaisesRegex(error, message):
                    self.verify_burst_mode(actor, row, initial_mode)

    def test_missing_or_short_observation_series_blocks_even_with_eight_text_matches(self):
        for count in (0, 7):
            with self.subTest(count=count):
                actor, row, _, _ = self.burst_fixture(observation_count=count)
                with self.assertRaisesRegex(actor["ObservationBlocked"], f"expected 8 gesture observations, got {count}"):
                    actor["burst"](True, row)
                self.assertEqual(len(row["matched_targets"]), 8)
                actor["physical_keycode"].assert_not_called()

    def test_mode_read_after_the_gesture_gap_blocks_the_burst(self):
        actor, row, _, release_at = self.burst_fixture(late_mode=True)
        with self.assertRaisesRegex(actor["ObservationBlocked"], "extra read exceeded existing fixed gesture interval"):
            actor["burst"](True, row)
        self.assertTrue(row["overran_sample_budget"])
        self.assertGreater(row["observations"][-1]["ts"], release_at[-1] + 0.036 + 0.120)
