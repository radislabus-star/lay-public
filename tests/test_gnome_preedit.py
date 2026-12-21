import unittest

from tests.manual.gnome_preedit import verify_preedit, verify_tab


ANCHOR = "".join(f'{{"kind":"fixture","line":{i}}}\n' for i in range(12))


def snapshot(text, caret, now, **overrides):
    state = dict(field="text", text=text, raw_text=text, caret=caret,
                 focused=True, selection=False, now=now)
    state.update(overrides)
    return state


def preedit(word, cursor, **overrides):
    record = dict(kind="ibus_preedit", stage="update", visible=True,
                  chars=len(word), cursor_pos=cursor, text=word)
    record.update(overrides)
    return record


def tab_dispatch(**overrides):
    receipt = dict(field="text", key="Tab", started_at_ns=420, sent_at_ns=440)
    receipt.update(overrides)
    return receipt


class GnomePreeditTests(unittest.TestCase):
    def setUp(self):
        self.record = preedit("проверить", 4)
        self.event = dict(id="text", kind="compositionupdate", trusted=True, data="проверить", t=20)
        self.inputs = dict(field="text", prefix="", typed="пров", typing_started_at=10,
                           first=snapshot("проверить", 4, 25),
                           second=snapshot("проверить", 4, 33, observed_by_ns=330),
                           composition=[self.event], trace_anchor=ANCHOR, trace=([self.record], True))

    def check(self, **overrides):
        return verify_preedit(**dict(self.inputs, **overrides))

    def test_delayed_trace_confirms_the_same_offer_before_tab(self):
        clear = dict(kind="ibus_preedit", stage="clear", visible=False, chars=0, cursor_pos=0, text=None)
        delayed = self.check(trace=([self.record, clear], True))
        self.assertEqual(delayed.status, "WAIT_TRACE")
        self.assertIsNone(delayed.offer)
        result = self.check(second=snapshot("проверить", 4, 40, observed_by_ns=400),
                            trace=([clear, self.record], True))
        self.assertEqual(result.status, "READY")
        self.assertEqual((result.offer.word, result.offer.caret, result.offer.observed_at), ("проверить", 4, 40))

        after = snapshot("проверить ", 10, 55, requested_at_ns=500)
        accepted = verify_tab(result.offer, after, tab_dispatch=tab_dispatch(), old_expected_word="проверка")
        self.assertEqual(accepted.status, "PASS")
        self.assertIs(accepted.model_matches, False)

    def test_second_word_preserves_unicode_prefix_and_dom_caret(self):
        prefix = "🙂 привет "
        shown = prefix + "явно"
        earlier_tab = dict(id="text", kind="keyup", key="Tab", trusted=True, t=8)
        result = self.check(prefix=prefix, typed="яв", first=snapshot(shown, 12, 25),
                            second=snapshot(shown, 12, 33, observed_by_ns=330),
                            composition=[earlier_tab, dict(self.event, data="явно")],
                            trace=([preedit("явно", 2, stage="show")], True))
        self.assertEqual(result.status, "READY")
        self.assertEqual(result.offer.full_text, shown)
        after = snapshot(shown + " ", 15, 50, requested_at_ns=500)
        accepted = verify_tab(result.offer, after, tab_dispatch=tab_dispatch(), old_expected_word="явно")
        self.assertEqual(accepted.status, "PASS")
        self.assertIs(accepted.model_matches, True)
        self.assertEqual(verify_tab(result.offer, dict(after, caret=14), tab_dispatch=tab_dispatch()).status, "FAIL")

    def test_retry_rejects_changed_field_focus_selection_text_or_caret(self):
        before = self.inputs["second"]
        for change in (dict(field="other"), dict(focused=False), dict(selection=True), dict(caret=5),
                       dict(text="проверка", raw_text="проверка"), dict(now=self.inputs["first"]["now"])):
            with self.subTest(change=change):
                result = self.check(second=dict(before, **change))
                self.assertEqual(result.status, "BLOCKED")
                self.assertIsNone(result.offer)

    def test_composition_must_be_current_trusted_and_from_the_observed_field(self):
        for change in (dict(trusted=False), dict(id="other"), dict(t=10), dict(t=34), dict(t=30),
                       dict(data="пров"), dict(data="проверка")):
            with self.subTest(change=change):
                self.assertEqual(self.check(composition=[dict(self.event, **change)]).status, "BLOCKED")
        ended = dict(self.event, kind="compositionend", t=29)
        self.assertEqual(self.check(composition=[self.event, ended]).status, "BLOCKED")

    def test_dom_focus_round_trip_blocks_between_matching_snapshots(self):
        for leave, enter in (("blur", "focus"), ("focusout", "focusin")):
            with self.subTest(leave=leave):
                events = [self.event, dict(id="text", kind=leave, t=26), dict(id="text", kind=enter, t=30)]
                result = self.check(composition=events)
                self.assertEqual((result.status, result.reason), ("BLOCKED", "dom_focus_changed"))
                self.assertIsNone(result.offer)

    def test_dom_input_round_trip_blocks_between_matching_snapshots(self):
        events = [self.event, dict(kind="input", id="text", t=26, text="X"),
                  dict(kind="input", id="text", t=30, text="проверить")]
        result = self.check(composition=events)
        self.assertEqual((result.status, result.reason), ("BLOCKED", "dom_text_changed"))
        self.assertIsNone(result.offer)

    def test_dom_input_before_the_first_snapshot_preserves_the_offer(self):
        events = [self.event, dict(kind="input", id="text", t=24, text="проверить")]
        result = self.check(composition=events)
        self.assertEqual(result.status, "READY")
        self.assertEqual(result.offer.word, "проверить")

    def test_ibus_focus_reset_and_disable_block_old_offer_even_if_republished(self):
        out = dict(kind="ibus_focus", stage="focus_out")
        entered = dict(kind="ibus_focus", stage="focus_in_id", receipt="new")
        reset = dict(kind="ibus_focus", stage="reset")
        disable = dict(kind="ibus_focus", stage="disable")
        for events in ([out, entered], [entered], [reset], [disable]):
            for republished in ([], [self.record]):
                with self.subTest(events=events, republished=bool(republished)):
                    result = self.check(trace=([self.record, *events, *republished], True))
                    self.assertEqual((result.status, result.reason), ("BLOCKED", "ibus_context_changed"))
                    self.assertIsNone(result.offer)

    def test_new_typing_attempt_after_focus_return_can_confirm_the_same_word(self):
        history = [self.event, dict(id="text", kind="blur", t=26), dict(id="text", kind="focus", t=30)]
        fresh_anchor = "".join(f'{{"kind":"fixture","line":{i}}}\n' for i in range(12, 24))
        same_focus = dict(kind="ibus_focus", stage="focus_in_id", receipt="same")
        result = self.check(typing_started_at=35, first=snapshot("проверить", 4, 45),
                            second=snapshot("проверить", 4, 50), composition=[*history, dict(self.event, t=40)],
                            trace_anchor=fresh_anchor, trace=([self.record, same_focus], True))
        self.assertEqual(result.status, "READY")
        self.assertEqual(result.offer.observed_at, 50)

    def test_anchored_trace_must_contain_the_current_visible_preedit_before_the_key(self):
        for changes in (dict(trace_anchor=""), dict(trace_anchor=ANCHOR.split("\n", 1)[1]),
                        dict(trace=([self.record], False)), dict(trace=([self.record], 1)),
                        dict(trace=([dict(self.record, cursor_pos=9)], True)),
                        dict(trace=([dict(self.record, chars=8)], True))):
            with self.subTest(changes=changes):
                self.assertEqual(self.check(**changes).status, "BLOCKED")
        stale = preedit("проверка", 4)
        self.assertEqual(self.check(trace=([stale], True)).status, "WAIT_TRACE")
        for stage in ("tab", "double_shift_commit"):
            key = dict(kind="ibus_key", stage=stage, keyval=0)
            with self.subTest(stage=stage):
                self.assertEqual(self.check(trace=([key, self.record], True)).status, "BLOCKED")

    def test_tab_result_requires_the_proved_spelling_focus_caret_and_separator(self):
        offer = self.check().offer
        after = snapshot("проверить ", 10, 50, requested_at_ns=500)
        self.assertEqual(verify_tab(None, after).status, "BLOCKED")
        self.assertEqual(verify_tab(offer, dict(after, now=30), tab_dispatch=tab_dispatch()).status, "BLOCKED")
        wrong_word = verify_tab(offer, snapshot("проверка ", 9, 50, requested_at_ns=500),
                                tab_dispatch=tab_dispatch(), old_expected_word="проверка")
        self.assertEqual(wrong_word.status, "FAIL")
        self.assertIs(wrong_word.model_matches, False)
        for change in (dict(field="other"), dict(focused=False), dict(selection=True), dict(caret=9),
                       dict(text="проверить", raw_text="проверить")):
            with self.subTest(change=change):
                self.assertEqual(verify_tab(offer, dict(after, **change), tab_dispatch=tab_dispatch()).status, "FAIL")

    def test_tab_requires_a_dispatch_for_this_field_strictly_between_observations(self):
        offer = self.check().offer
        after = snapshot("проверить ", 10, 50, requested_at_ns=500)
        for dispatch in (None, tab_dispatch(field="other"), tab_dispatch(key="Return"),
                         tab_dispatch(started_at_ns=330), tab_dispatch(started_at_ns=200),
                         tab_dispatch(sent_at_ns=None), tab_dispatch(sent_at_ns=500),
                         tab_dispatch(sent_at_ns=520), tab_dispatch(sent_at_ns=410)):
            with self.subTest(dispatch=dispatch):
                self.assertEqual(verify_tab(offer, after, tab_dispatch=dispatch).status, "BLOCKED")
        unmarked = snapshot("проверить", 4, 33)
        self.assertEqual(verify_tab(self.check(second=unmarked).offer, after,
                                    tab_dispatch=tab_dispatch()).status, "BLOCKED")
        self.assertEqual(verify_tab(offer, dict(after, requested_at_ns=None),
                                    tab_dispatch=tab_dispatch()).status, "BLOCKED")
        self.assertEqual(verify_tab(offer, after, tab_dispatch=tab_dispatch()).status, "PASS")
