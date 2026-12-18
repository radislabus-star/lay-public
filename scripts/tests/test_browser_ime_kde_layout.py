"""KDE Double Shift evidence. No browser, keyboard or session bus required."""
import importlib.util
from pathlib import Path
import unittest


PATH = Path(__file__).resolve().parents[2] / "tests/manual/browser_ime_kde_layout.py"
SPEC = importlib.util.spec_from_file_location("browser_ime_kde_layout", PATH)
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


def gesture(ru, route="ime_active_composition"):
    if route == "observed_suffix_ime_committed_tail":
        return [
            dict(kind="ibus_manual_toggle_delegation", source=route),
            dict(kind="ibus_key", stage="double_shift_defer_exact_observed_ime_tail", handled=False),
            dict(kind="ibus_manual_toggle_rpc", stage="complete", status=3, target_layout_is_ru=False),
        ]
    text = "тест" if ru else "ntcn"
    plan = dict(kind="ibus_manual_toggle_plan", route=route, source=route,
                target_layout_is_ru=ru, insert_text=text)
    reply = dict(kind="ibus_manual_toggle_rpc", stage="complete", status=1, target_layout_is_ru=ru)
    if route == "ime_committed_tail":
        return [plan, dict(kind="ibus_key", stage="double_shift_committed_tail", handled=True), reply]
    return [
        plan,
        dict(kind="ibus_preedit", stage="update", visible=True, text=text, cursor_pos=len(text)),
        dict(kind="ibus_key", stage="double_shift_owned_preedit_input_mode", handled=True),
        reply,
    ]


def sample(ru, engine="lay-ime-ru"):
    mode = "RU" if ru else "EN"
    return dict(target="ru" if ru else "us", group=int(ru), engine=engine,
                updates=[("Engine", mode), ("Panel", mode)])


class KdeLayoutTests(unittest.TestCase):
    def verify(self, events, steps, initial="lay-ime-ru", **kw):
        return MODULE.verify_kde_layouts(
            events, steps, initial_engine=initial, layouts=kw.get("layouts", ["us", "ru"]),
            complete=kw.get("complete", True), after_space=kw.get("after_space", False),
        )

    def test_eight_live_toggles_preserve_each_initial_engine(self):
        for initial in ("lay-ime-us", "lay-ime-ru"):
            targets = [initial == "lay-ime-us", initial == "lay-ime-ru"] * 4
            routes = self.verify([e for ru in targets for e in gesture(ru)],
                                 [sample(ru, initial) for ru in targets], initial)
            self.assertEqual(routes, ["ime_active_composition"] * 8)

    def test_already_committed_even_without_space(self):
        for source in ("ime_committed_tail", "observed_suffix_ime_committed_tail"):
            for space in (False, True):
                self.assertEqual(self.verify(gesture(False, source) + gesture(True, source),
                                             [sample(False, "lay-ime-us"), sample(True)],
                                             after_space=space), [source, source])
                with self.assertRaises(AssertionError):
                    self.verify(gesture(False, source), [sample(False)], after_space=space)

    def test_exact_tail_delegation_requires_its_own_receipt(self):
        events = gesture(False, "observed_suffix_ime_committed_tail")
        events[0]["source"] = "ime_committed_tail"
        with self.assertRaises(AssertionError):
            self.verify(events, [sample(False, "lay-ime-us")])
        events[1]["stage"] = "double_shift_defer_exact_ime_tail"
        self.verify(events, [sample(False, "lay-ime-us")])
        with self.assertRaises(AssertionError):
            self.verify(events, [sample(False)])
        events[0]["source"] = "daemon_word_buffer"
        with self.assertRaises(MODULE.IncompleteKdeLayout):
            self.verify(events, [sample(False, "lay-ime-us")])

    def test_retention_uses_last_verified_engine(self):
        events = gesture(False, "ime_committed_tail") + gesture(True)
        self.verify(events, [sample(False, "lay-ime-us"), sample(True, "lay-ime-us")])
        with self.assertRaises(AssertionError):
            self.verify(events, [sample(False, "lay-ime-us"), sample(True)])

    def test_wrong_live_engine_group_or_published_mode(self):
        for change in (dict(engine="lay-ime-us"), dict(group=1), dict(group=-1),
                       dict(updates=[("Engine", "EN"), ("Panel", "RU")]),
                       dict(updates=[("Engine", "RU"), ("Engine", "EN"), ("Panel", "EN")])):
            with self.subTest(change=change), self.assertRaises(AssertionError):
                self.verify(gesture(False), [dict(sample(False), **change)])
        with self.assertRaises(AssertionError):
            self.verify(gesture(False), [sample(False)], after_space=True)
        self.verify(gesture(False), [dict(sample(False), group=1)], layouts=["ru", "us"])

    def test_unrelated_or_incomplete_witness_never_passes(self):
        for events in ([], gesture(False)[:-1], gesture(False)[1:], gesture(False)[::2],
                       gesture(False) * 2, gesture(False, "unknown"), gesture(False)[::-1]):
            with self.assertRaises(MODULE.IncompleteKdeLayout):
                self.verify(events, [sample(False)])
        with self.assertRaises(MODULE.IncompleteKdeLayout):
            self.verify(gesture(False), [sample(False)], complete=False)
        with self.assertRaises(MODULE.IncompleteKdeLayout):
            self.verify(gesture(False), [dict(sample(False), updates=[("Engine", "EN")])])

    def test_stale_reply_or_wrong_preedit_cannot_confirm_ownership(self):
        for index, change in [(0, dict(target_layout_is_ru=True)), (1, dict(text="stale")),
                              (1, dict(visible=False)), (2, dict(handled=False)), (3, dict(status=3)),
                              (3, dict(target_layout_is_ru=True))]:
            events = gesture(False)
            events[index].update(change)
            with self.subTest(index=index), self.assertRaises(AssertionError):
                self.verify(events, [sample(False)])


if __name__ == "__main__":
    unittest.main()
