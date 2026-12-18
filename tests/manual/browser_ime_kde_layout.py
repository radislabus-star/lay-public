"""KDE mode evidence for a scoped browser run. No runtime input or mutation."""


class IncompleteKdeLayout(ValueError):
    """Report BLOCKED when ownership or a required observation is unknown."""


def _check(condition, reason):
    if not condition:
        raise AssertionError(reason)


def _gesture_routes(events):
    # A scenario name or the observed engine cannot establish who owns a word.
    plan = key = preedit = None
    for event in events:
        kind = event["kind"]
        if kind in ("ibus_manual_toggle_plan", "ibus_manual_toggle_delegation"):
            if plan is not None:
                raise IncompleteKdeLayout("overlapping gesture receipts")
            plan = event
        elif kind == "ibus_preedit" and plan is not None:
            preedit = event
        elif kind == "ibus_key" and event.get("stage", "").startswith("double_shift_"):
            if plan is None or key is not None:
                raise IncompleteKdeLayout("unpaired gesture execution")
            key = event
        elif kind == "ibus_manual_toggle_rpc":
            if plan is None or key is None or event.get("stage") != "complete":
                raise IncompleteKdeLayout("missing gesture execution or completion")
            yield plan, preedit, key, event
            plan = key = preedit = None
    if plan is not None:
        raise IncompleteKdeLayout("missing gesture reply")


def _route(receipt, target):
    plan, preedit, key, reply = receipt
    source = plan.get("source")
    if plan["kind"] == "ibus_manual_toggle_delegation":
        # DelegateExactImeTail has no target bit. Verify the actual target below.
        stage = {
            "observed_suffix_ime_committed_tail": "double_shift_defer_exact_observed_ime_tail",
            "ime_committed_tail": "double_shift_defer_exact_ime_tail",
        }.get(source)
        if stage is None:
            raise IncompleteKdeLayout("unsupported delegation")
        _check(key["stage"] == stage and key.get("handled") is False
               and reply.get("status") == 3 and reply.get("target_layout_is_ru") is False,
               "wrong delegation")
        return source
    if source not in ("ime_active_composition", "ime_committed_tail") or plan.get("route") != source:
        raise IncompleteKdeLayout("unknown manual toggle plan")
    _check(reply.get("status") == 1 and key.get("handled") is True, "gesture not handled locally")
    _check(all(e.get("target_layout_is_ru") is (target == "ru") for e in (plan, reply)),
           "wrong gesture direction")
    if source == "ime_active_composition":
        if preedit is None:
            raise IncompleteKdeLayout("missing composition update")
        text = plan.get("insert_text")
        _check(key["stage"] == "double_shift_owned_preedit_input_mode"
               and preedit.get("stage") == "update" and preedit.get("visible") is True
               and isinstance(text, str) and text and preedit.get("text") == text
               and preedit.get("cursor_pos") == len(text), "unconfirmed preedit replacement")
    else:
        _check(key["stage"] == "double_shift_committed_tail", "wrong committed action")
    return source


def verify_kde_layouts(events, steps, *, initial_engine, layouts, complete, after_space):
    """Check one uninterrupted series, returning the confirmed route for each gesture.

    The caller pins the runtime, focus, complete trace interval and layout map.
    Each step has an independent expected target, observed group and engine, and
    (publisher, InputMode) pairs from that gesture only. Text, timing, physical
    decoder probes and held keys remain separate mandatory actor checks.
    """
    if complete is not True or not steps or initial_engine not in ("lay-ime-us", "lay-ime-ru"):
        raise IncompleteKdeLayout("missing trace, gestures or initial engine")
    receipts = list(_gesture_routes(events))
    if len(receipts) != len(steps):
        raise IncompleteKdeLayout("gesture count differs from observations")
    routes = []
    expected_engine = initial_engine
    for receipt, step in zip(receipts, steps):
        target, group = step["target"], step["group"]
        if target not in ("us", "ru") or layouts.count(target) != 1:
            raise IncompleteKdeLayout("unknown or ambiguous target group")
        route = _route(receipt, target)
        if route == "ime_active_composition":
            _check(not after_space, "composition still owns a completed word")
        else:
            expected_engine = "lay-ime-" + target
        _check(type(group) is int and 0 <= group < len(layouts) and layouts[group] == target,
               "wrong KDE keyboard group")
        _check(step["engine"] == expected_engine, "wrong selected IBus engine")
        updates = step["updates"]
        if {actor for actor, _ in updates} != {"Engine", "Panel"}:
            raise IncompleteKdeLayout("missing Engine or Panel InputMode")
        mode = "RU" if target == "ru" else "EN"
        _check(all(value == mode for _, value in updates), "wrong published InputMode")
        routes.append(route)
    return routes
