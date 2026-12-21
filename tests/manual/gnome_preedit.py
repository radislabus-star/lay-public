"""Verify one GNOME browser offer from pre-key DOM and anchored IBus observations."""

from collections.abc import Mapping
from dataclasses import dataclass


@dataclass(frozen=True)
class PreeditOffer:
    field: str
    word: str
    full_text: str
    caret: int
    observed_at: float
    observed_by_ns: int | None = None


@dataclass(frozen=True)
class PreeditCheck:
    status: str
    reason: str
    offer: PreeditOffer | None = None


@dataclass(frozen=True)
class TabCheck:
    status: str
    reason: str
    model_matches: bool | None = None


def _dom_length(text):
    return len(text.encode("utf-16-le", errors="surrogatepass")) // 2


def _time(value):
    return type(value) in (int, float) and 0 <= value < float("inf")


def _actor_time(value):
    return type(value) is int and value >= 0


def _field_matches(observation, field, text, caret):
    raw = observation.get("raw_text")
    if not isinstance(raw, str):
        return False
    # The actor exposes this same space projection for rich editors.
    observed = raw.replace("\u00a0", " ") if observation.get("rich") is True else raw
    return (observation.get("field") == field and observation.get("focused") is True
            and observation.get("selection") is False and type(observation.get("caret")) is int
            and observation["caret"] == caret and observation.get("text") == observed == text)


def _latest_composition(events, field, started_at, first_at, observed_at):
    last = None
    previous_time = started_at
    for event in events:
        if not isinstance(event, Mapping):
            return None, "invalid_browser_event"
        kind = event.get("kind")
        tab = kind in ("keydown", "keyup") and event.get("key") == "Tab"
        focus = kind in ("blur", "focus", "focusout", "focusin")
        field_input = kind == "input" and event.get("id") == field
        if kind not in ("compositionstart", "compositionupdate", "compositionend") and not (tab or focus or field_input):
            continue
        at = event.get("t")
        if not _time(at) or at > observed_at:
            return None, "invalid_browser_event"
        if at < started_at:
            continue
        if focus:
            return None, "dom_focus_changed"
        if field_input:
            if at >= first_at:
                return None, "dom_text_changed"
            continue
        if at == started_at and not tab:
            continue
        if tab or at < previous_time:
            return None, "composition_unverified"
        previous_time = at
        last = event
    return last, None


def verify_preedit(*, field, prefix, typed, typing_started_at, first, second, composition,
                   trace_anchor, trace):
    """Use two pre-key snapshots and the actor's events261 result for this typing attempt.

    The actor takes the twelve-line anchor before typing and supplies field IDs
    on both DOM snapshots. A retry retains the first snapshot and anchor, reads
    the trace again, then observes the field again before the tested key gesture.
    Supply the ordered composition, focus, and input events for the whole attempt.
    """
    if (not isinstance(field, str) or not field or not isinstance(prefix, str)
            or not isinstance(typed, str) or not typed or any(char.isspace() for char in typed)
            or not isinstance(first, Mapping) or not isinstance(second, Mapping)
            or not isinstance(composition, (list, tuple))):
        return PreeditCheck("BLOCKED", "missing_field_evidence")
    first_at, second_at = first.get("now"), second.get("now")
    observed_by_ns = second.get("observed_by_ns")
    if (not all(_time(value) for value in (typing_started_at, first_at, second_at))
            or not typing_started_at < first_at < second_at
            or (observed_by_ns is not None and not _actor_time(observed_by_ns))):
        return PreeditCheck("BLOCKED", "observation_order")

    event, interruption = _latest_composition(composition, field, typing_started_at, first_at, second_at)
    if interruption:
        return PreeditCheck("BLOCKED", interruption)
    if (event is None or event.get("id") != field or event.get("kind") != "compositionupdate"
            or event.get("trusted") is not True or event["t"] > first_at):
        return PreeditCheck("BLOCKED", "composition_unverified")
    word = event.get("data")
    if (not isinstance(word, str) or not word.startswith(typed) or word == typed
            or any(char.isspace() for char in word)):
        return PreeditCheck("BLOCKED", "composition_is_not_an_extension")
    full_text = prefix + word
    caret = _dom_length(prefix + typed)
    if (not _field_matches(first, field, full_text, caret)
            or not _field_matches(second, field, full_text, caret)
            or first["raw_text"] != second["raw_text"]):
        return PreeditCheck("BLOCKED", "field_state_changed")

    if (not isinstance(trace_anchor, str) or not trace_anchor.endswith("\n")
            or len(trace_anchor.splitlines()) != 12
            or not all(line.strip() for line in trace_anchor.splitlines())
            or not isinstance(trace, tuple) or len(trace) != 2 or trace[1] is not True
            or not isinstance(trace[0], (list, tuple))):
        return PreeditCheck("BLOCKED", "trace_anchor_unverified")
    latest = None
    for record in trace[0]:
        if not isinstance(record, Mapping):
            return PreeditCheck("BLOCKED", "invalid_trace_record")
        kind, stage = record.get("kind"), record.get("stage")
        if kind == "ibus_key" and (stage == "tab" or record.get("keyval") in (0xff09, 0xfe20)
                                   or isinstance(stage, str) and stage.startswith("double_shift_")):
            return PreeditCheck("BLOCKED", "key_already_recorded")
        if kind == "ibus_focus" and (
            stage in ("focus_out", "reset", "disable")
            or (stage == "focus_in" and record.get("receipt") != "same_path")
            or (stage == "focus_in_id" and record.get("receipt") != "same")
        ):
            return PreeditCheck("BLOCKED", "ibus_context_changed")
        if kind == "ibus_preedit":
            latest = record
    if latest is None or latest.get("visible") is not True or latest.get("text") != word:
        return PreeditCheck("WAIT_TRACE", "current_preedit_pending")
    if (latest.get("stage") not in ("show", "update") or type(latest.get("chars")) is not int
            or latest["chars"] != len(word) or type(latest.get("cursor_pos")) is not int
            or latest["cursor_pos"] != len(typed)):
        return PreeditCheck("BLOCKED", "preedit_shape_mismatch")
    offer = PreeditOffer(field, word, full_text, caret, second_at, observed_by_ns)
    return PreeditCheck("READY", "confirmed", offer)


def verify_tab(offer, after, *, tab_dispatch=None, old_expected_word=None):
    """Check the result of a successful Tab dispatch bounded by both snapshots.

    On the actor's monotonic clock, observed_by_ns follows the second pre-key
    snapshot and requested_at_ns precedes the post-key snapshot. Record field,
    key="Tab", started_at_ns and sent_at_ns around the successful driver call.
    """
    if not isinstance(offer, PreeditOffer):
        return TabCheck("BLOCKED", "offer_unverified")
    model_matches = None if old_expected_word is None else offer.word == old_expected_word
    after_at = after.get("now") if isinstance(after, Mapping) else None
    if not _time(after_at) or after_at <= offer.observed_at:
        return TabCheck("BLOCKED", "post_tab_observation_unverified", model_matches)
    if (not isinstance(tab_dispatch, Mapping) or tab_dispatch.get("field") != offer.field
            or tab_dispatch.get("key") != "Tab"):
        return TabCheck("BLOCKED", "tab_dispatch_unverified", model_matches)
    started_at_ns, sent_at_ns = tab_dispatch.get("started_at_ns"), tab_dispatch.get("sent_at_ns")
    requested_at_ns = after.get("requested_at_ns")
    if (not all(_actor_time(value) for value in (offer.observed_by_ns, started_at_ns, sent_at_ns, requested_at_ns))
            or not offer.observed_by_ns < started_at_ns <= sent_at_ns < requested_at_ns):
        return TabCheck("BLOCKED", "tab_dispatch_order", model_matches)
    expected = offer.full_text + " "
    if not _field_matches(after, offer.field, expected, _dom_length(expected)):
        return TabCheck("FAIL", "tab_result_mismatch", model_matches)
    return TabCheck("PASS", "accepted_offer", model_matches)
