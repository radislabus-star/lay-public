"""Price observed usage with a supplied rate table and summarize main-session input."""

from decimal import Decimal, DecimalException
import json
import math
import re

from lay_usage import aggregate, stamp


AGENT_TOOLS = frozenset({
    "followup_task", "interrupt_agent", "list_agent_models", "list_agents", "send_message",
    "spawn_agent", "wait_agent",
})


def _model_name(value):
    if isinstance(value, str) and value and value.isprintable() and value == value.strip():
        return value
    return None


def _unique_models(items):
    models = {}
    for model, rates in items:
        if model in models:
            raise ValueError("duplicate model in rates")
        models[model] = rates
    return models


def _json_number(value):
    number = float(value)
    return number if math.isfinite(number) and (number or not value) else None


def _load_rates(path):
    try:
        values = json.loads(path.read_text(encoding="utf-8"), parse_float=Decimal,
                            object_pairs_hook=_unique_models)
    except OSError:
        raise ValueError("cannot read rates file") from None
    except (UnicodeError, json.JSONDecodeError, DecimalException):
        raise ValueError("invalid rates JSON") from None
    if not isinstance(values, dict):
        raise ValueError("rates must be an object keyed by exact model name")
    for model, triplet in values.items():
        if _model_name(model) is None or not isinstance(triplet, list) or len(triplet) != 3:
            raise ValueError("expected three rates per model")
        if any(type(rate) not in (int, Decimal) for rate in triplet):
            raise ValueError("rates must be finite nonnegative numbers")
        decimals = tuple(Decimal(rate) for rate in triplet)
        if any(rate < 0 or _json_number(rate) is None for rate in decimals):
            raise ValueError("rates must be finite nonnegative numbers")
        values[model] = decimals
    return values


class _Observation:
    def __init__(self):
        self.models = {}
        self.warnings = set()
        self.conflicts = set()
        self.main = dict(calls=0, input_tokens_total=0, input_tokens_max=0,
                         input_tokens_first=None, input_tokens_last=None,
                         cached_input_above_150k=0, cached_input_above_200k=0)
        self.first_input_at = self.last_input_at = None
        self.function_calls_seen = False
        self.unreliable_function_calls = False
        self.agent_calls = {}

    def model(self, key, item):
        model = _model_name(item.get("model"))
        if model is None:
            self.warnings.add(key + "/missing_model")
        return model

    def conflicting_model(self, key):
        self.warnings.add(key + "/conflicting_model")
        self.conflicts.add(key)

    @staticmethod
    def turn_context(record):
        item = record["payload"]
        effort = item.get("effort")
        if isinstance(effort, str) and re.fullmatch(r"[a-z][a-z0-9_-]*", effort):
            return stamp(record["timestamp"]), _model_name(item.get("model")), item.get("turn_id"), effort
        return None

    def function_call(self, item):
        name = item.get("name")
        if not isinstance(name, str) or not name:
            self.unreliable_function_calls = True
            return
        self.function_calls_seen = True
        name = name.removeprefix("collaboration.")
        if name == "functions.list_agent_models":
            name = "list_agent_models"
        if name in AGENT_TOOLS:
            ident = item.get("call_id")
            if not isinstance(ident, str) or not ident or self.agent_calls.setdefault(ident, name) != name:
                self.unreliable_function_calls = True

    def usage(self, key, model, instant, item, values, context):
        incoming, cached, outgoing = values
        if key.startswith("main/"):
            self.main["calls"] += 1
            self.main["input_tokens_total"] += incoming
            self.main["input_tokens_max"] = max(self.main["input_tokens_max"], incoming)
            self.main["cached_input_above_150k"] += cached > 150_000
            self.main["cached_input_above_200k"] += cached > 200_000
            if self.first_input_at is None or instant < self.first_input_at:
                self.first_input_at = instant
                self.main["input_tokens_first"] = incoming
            if self.last_input_at is None or instant >= self.last_input_at:
                self.last_input_at = instant
                self.main["input_tokens_last"] = incoming
        if model is None:
            return
        group = self.models.setdefault(key, {}).setdefault(
            model, dict(calls=0, new_input=0, cached_input=0, output=0, efforts=set()))
        group["calls"] += 1
        group["new_input"] += incoming - cached
        group["cached_input"] += cached
        group["output"] += outgoing
        if context is not None:
            at, context_model, turn_id, effort = context
            usage_turn = item.get("turn_id")
            if at <= instant and context_model == model and (usage_turn is None or usage_turn == turn_id):
                group["efforts"].add(effort)

    def main_context(self):
        values = self.main if self.main["calls"] else dict.fromkeys(self.main)
        seen = self.function_calls_seen and not self.unreliable_function_calls
        return {**values, "agent_management_calls": len(self.agent_calls) if seen else None}


def priced(ledger, main, reviews, implementations, rates):
    """Use explicit credits per million tokens. Leave an incomplete total unknown."""
    table = _load_rates(rates)
    observation = _Observation()
    try:
        result = aggregate(ledger, main, reviews, implementations=implementations, _observe=observation)
    except (OSError, KeyError, ValueError, TypeError, AttributeError):
        raise ValueError("invalid cost ledger or rollout metadata") from None
    if not result["complete"]:
        observation.warnings.add("incomplete_usage")

    subtotal = Decimal(0)
    for key, models in observation.models.items():
        for model, group in models.items():
            group["efforts"] = sorted(group["efforts"])
            group["credits"] = None
            if model not in table:
                observation.warnings.add(key + "/missing_rate")
            elif result["complete"] and key not in observation.conflicts:
                tokens = (group["new_input"], group["cached_input"], group["output"])
                credits = sum(rate * count for rate, count in zip(table[model], tokens)) / 1_000_000
                group["credits"] = _json_number(credits)
                if group["credits"] is None:
                    observation.warnings.add(key + "/price_out_of_range")
                subtotal += credits
    total_credits = None
    if not observation.warnings:
        total_credits = _json_number(subtotal)
        if total_credits is None:
            observation.warnings.add("total_price_out_of_range")
    return {**result, "models": observation.models, "main_context": observation.main_context(),
            "pricing": dict(complete=not observation.warnings, total_credits=total_credits,
                            warnings=sorted(observation.warnings))}
