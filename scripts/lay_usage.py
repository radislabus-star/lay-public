"""Local aggregate counters. No messages, tool arguments, usage IDs or paths in reports."""
import bisect
import datetime as dt
import json
from pathlib import Path
import re


def stamp(value):
    instant = dt.datetime.fromisoformat(value.replace("Z", "+00:00"))
    if instant.utcoffset() is None:
        raise ValueError("timezone required")
    return instant


def label(value):
    if not re.fullmatch(r"TD-[1-9][0-9]*(?:\+TD-[1-9][0-9]*)*", value):
        raise ValueError("expected canonical positive ASCII TD numbers")
    parts = value.split("+")
    if len(set(parts)) != len(parts):
        raise ValueError("duplicate TD number in shared label")
    return value


def intervals(path):
    times, tasks = [], []
    for line in path.read_text().splitlines():
        mark = json.loads(line)
        name = mark["task"]
        instant = stamp(mark["at"])
        if times and (instant <= times[-1] or tasks[-1] == "end"):
            raise ValueError("unordered marks or mark after end")
        times.append(instant)
        tasks.append(name if name in {"pause", "unassigned", "end"} else label(name))
    if len(times) < 2 or tasks[-1] != "end":
        raise ValueError("expected at least one interval and an end")
    return times, tasks


def counters():
    return dict(calls=0, new_input=0, cached_input=0, output=0, compactions=0)


def aggregate(ledger, main, reviews=(), *, implementations=(), _observe=None):
    """Use (start, end] for each event. Deduplicate across roles before summing."""
    times, tasks = intervals(ledger)
    totals, seen, threads = counters(), {}, set()
    rows, warnings = {}, set()
    observed_main = set()
    parent = None
    sources = [("main", None, main)]
    for role, args in (("review", reviews), ("implementation", implementations)):
        for arg in args:
            name, file = arg.split("=", 1)
            sources.append((role, label(name), Path(file)))
    for role, assigned, path in sources:
        tag = role + ("/" + assigned if assigned else "")
        if not path.is_file():
            warnings.add(tag + "/missing_source")
            continue
        with path.open("rb") as stream:
            meta = json.loads(stream.readline())["payload"]
            thread = meta["id"]
            if role == "main":
                parent = thread
            elif not parent or meta.get("parent_thread_id") != parent:
                warnings.add(tag + "/unverified_parent")
                continue
            if thread in threads:
                warnings.add(tag + "/duplicate_source")
                continue
            threads.add(thread)
            start_count = totals["calls"]
            context = None
            for line in stream:
                # Extra observations are opt-in. Avoid decoding other response items.
                accounting = b"token_usage_record" in line or b"compacted" in line
                context_line = _observe is not None and b'"turn_context"' in line
                function_line = (_observe is not None and role == "main"
                                 and b'"response_item"' in line and b'"function_call"' in line)
                if not (accounting or context_line or function_line):
                    continue
                try:
                    record = json.loads(line)
                    kind = record["type"]
                    if context_line and kind == "turn_context":
                        context = _observe.turn_context(record)
                        continue
                    function = (function_line and kind == "response_item"
                                and record["payload"]["type"] == "function_call")
                    if not function and kind not in {"token_usage_record", "compacted"}:
                        continue
                    instant = stamp(record["timestamp"])
                    index = bisect.bisect_left(times, instant) - 1
                    if index < 0 or index >= len(times) - 1:
                        continue
                    if function:
                        _observe.function_call(record["payload"])
                        continue
                    task = tasks[index]
                    if task == "pause":
                        task = "unassigned"
                    key = role + "/" + (assigned or task)
                    bucket = rows.setdefault(key, counters())
                    if kind == "compacted":
                        bucket["compactions"] += 1
                        totals["compactions"] += 1
                        continue
                    item = record["payload"]
                    ident, usage = item["response_id"], item["usage"]
                    values = tuple(usage[k] for k in (
                        "input_tokens", "cached_input_tokens", "output_tokens"))
                    incoming, cached, outgoing = values
                    if (item["thread_id"] != thread or not isinstance(ident, str) or not ident
                            or any(type(v) is not int or v < 0 for v in values) or cached > incoming):
                        raise ValueError("inconsistent usage")
                    model = _observe.model(key, item) if _observe is not None else None
                    if ident in seen:
                        previous_key, previous_values, previous_model = seen[ident]
                        if previous_key != key or previous_values != values:
                            warnings.add(tag + "/conflicting_usage")
                        elif model != previous_model:
                            _observe.conflicting_model(key)
                        continue
                    seen[ident] = (key, values, model)
                    if role == "main":
                        observed_main.add(index)
                    if _observe is not None:
                        _observe.usage(key, model, instant, item, values, context)
                    for group in (totals, bucket):
                        group["calls"] += 1
                        group["new_input"] += incoming - cached
                        group["cached_input"] += cached
                        group["output"] += outgoing
                except (KeyError, ValueError, TypeError, AttributeError):
                    if accounting:
                        warnings.add(tag + "/invalid_record")
                    if context_line:
                        context = None
                    if function_line:
                        _observe.unreliable_function_calls = True
            if totals["calls"] == start_count:
                warnings.add(tag + "/no_usage")
    for i, task in enumerate(tasks[:-1]):
        if task not in ("pause", "unassigned") and i not in observed_main:
            warnings.add(f"main/{task}/no_usage_interval_{i + 1}")
            rows.setdefault("main/" + task, counters())
    return {"scope": "observed_records", "complete": not warnings,
            "total": totals if totals["calls"] else None,
            "rows": {k: v if v["calls"] else {"calls": None, "compactions": v["compactions"]}
                     for k, v in rows.items()},
            "warnings": sorted(warnings)}
