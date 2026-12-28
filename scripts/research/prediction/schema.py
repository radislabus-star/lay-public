"""Offline labels for the TD-509 word-ending evaluation.

The UD and OpenCorpora mappings come from the V10 compiler. Never pass a
lemma, tag, mask width or the reference spelling to the ranking process.
"""
from functools import lru_cache
import hashlib


def slot(pos, tags):
    """Produce one indivisible reading. Keep homonyms in separate records."""
    if pos == "V":
        if "Inf" in tags:
            return "V.Inf"
        if "Imp" in tags:
            return "V.Imp." + tags.get("n", "_")
        axes = ("t", "n", "g" if "Past" == tags.get("t") else "p")
    elif pos in ("N", "A", "P", "R"):
        axes = ("c", "n", "g") if tags.get("n") != "Plur" else ("c", "n")
        if pos == "P":
            axes += ("p",)
    elif pos == "S":
        axes = ("n", "g") if tags.get("n") != "Plur" else ("n",)
    else:
        return pos
    return ".".join([pos] + [tags.get(k, "_") for k in axes])


POS = dict(NOUN="N", ADJF="A", ADJS="S", ADVB="D", INFN="V", VERB="V",
           NPRO="P", PREP="B", PRCL="T", CONJ="C", NUMR="M", GRND="G",
           PRTF="R", PRTS="S", COMP="D", PRED="D", INTJ="I")
AXES = {
    "n": dict(sing="Sing", plur="Plur"),
    "t": dict(past="Past", pres="Pres", futr="Fut"),
    "p": {"1per": "1", "2per": "2", "3per": "3"},
    "g": dict(masc="Masc", femn="Fem", neut="Neut"),
    "c": dict(nomn="Nom", gent="Gen", gen2="Gen", datv="Dat", accs="Acc",
              acc2="Acc", ablt="Ins", loct="Loc", loc2="Loc", voct="Voc"),
}


@lru_cache(maxsize=4096)
def tag_slot(label):
    pos, *tags = label.replace(",", " ").split()
    if pos not in POS:
        return None
    attrs = {key: values[token] for key, values in AXES.items()
             for token in tags if token in values}
    if pos == "INFN":
        attrs["Inf"] = True
    if "impr" in tags:
        attrs["Imp"] = True
    if {"Erro", "Infr", "Dist", "Arch", "Abbr"} & set(tags):
        return None
    return slot(POS[pos], attrs)


FAMILY = dict(NOUN="N", PROPN="N", ADJ="A", DET="A", ADV="D", VERB="V", AUX="V",
              PRON="P", ADP="B", PART="T", CCONJ="C", SCONJ="C", NUM="M", INTJ="I")

def reading(pos, features):
    attrs = dict(x.split("=", 1) for x in features.split("|") if "=" in x)
    code = FAMILY.get(pos, "X")
    if attrs.get("Variant") == "Short":
        code = "S"
    elif attrs.get("VerbForm") == "Part":
        code = "R"
    elif attrs.get("VerbForm") == "Conv":
        code = "G"
    elif attrs.get("Degree") == "Cmp":
        code = "D"
    if code == "P" and "Case" not in attrs:
        code = "D"
    labels = {q: attrs[k] for q, k in zip("ntpgc", ("Number", "Tense", "Person",
                                                     "Gender", "Case")) if k in attrs}
    if attrs.get("VerbForm") == "Inf":
        labels["Inf"] = True
    if attrs.get("Mood") == "Imp":
        labels["Imp"] = True
    return slot(code, labels)



def analyses_from(directory, manifest):
    """Match the dictionary and the reader used to build the model."""
    import pymorphy3
    from pymorphy3.opencorpora_dict import Dictionary

    paths = sorted(p for p in directory.iterdir() if p.is_file())
    listing = "".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n"
                      for p in paths)
    if hashlib.sha256(listing.encode()).hexdigest() != manifest["dictionary_hash_list_sha256"]:
        raise ValueError("unrecognized OpenCorpora data")
    if pymorphy3.__version__ != manifest["pymorphy3"]:
        raise ValueError("unexpected dictionary reader version")
    dictionary = Dictionary(str(directory))
    if str(dictionary.meta["source_revision"]) != manifest["opencorpora"]:
        raise ValueError("unexpected dictionary revision")

    @lru_cache(maxsize=4000)
    def paradigm(pid):
        return [(p, tag_slot(str(tag)), s)
                for p, tag, s in dictionary.build_paradigm_info(pid)]

    @lru_cache(maxsize=100000)
    def analyses(form):
        result = set()
        for pid, index in dictionary.words.get(form, ()):
            rows = paradigm(pid)
            left, role, right = rows[index]
            if role is None:
                continue
            stem = dictionary.build_stem(dictionary.paradigms[pid], index, form)
            if form != left + stem + right:
                raise ValueError("misaligned dictionary entry")
            first = rows[0]
            result.add((first[0] + stem + first[2], role, len(right)))
        return frozenset(result)

    return analyses


def mask(form, lemma, pos, features, analyses):
    """Keep only a unique, strictly positive, applicable right-hand change."""
    role = reading(pos, features)
    widths = {n for base, tag, n in analyses(form) if base == lemma and tag == role}
    if not widths:
        return None, "unmatched"
    if len(widths) > 1:
        return None, "ambiguous_boundary"
    width = next(iter(widths))
    if not width:
        return None, "zero"
    if not (1 <= width <= 16 and 1 <= len(form) - width <= 18):
        return None, "outside_limits"
    return form[:-width], "matched"


def groups_for(pos, features):
    attrs = dict(item.split("=", 1) for item in features.split("|") if "=" in item)
    if "Case" in attrs:
        yield pos + "/" + attrs["Case"]
        if pos in {"NOUN", "ADJ", "DET", "PRON", "PROPN", "NUM"}:
            yield "case_any"
            yield "case/" + attrs["Case"]
    if pos == "VERB":
        verb_form = attrs.get("VerbForm", "_")
        yield "verb/" + verb_form
        if verb_form == "Fin":
            number = attrs.get("Number", "_")
            tense = attrs.get("Tense", "_")
            if attrs.get("Mood") == "Imp":
                yield "verb/Imp"
                yield "imperative/" + number
            elif tense == "Past":
                yield "verb/Past"
                yield "past/" + number + attrs.get("Gender", "")
            elif tense in ("Pres", "Fut"):
                person = attrs.get("Person", "_") + number
                yield "verb/" + tense
                yield "person/" + person
                yield tense + "/" + person


def tail_masks(form, lemma, pos, features, analyses):
    """Emit one request per width at this position. Axes may overlap."""
    axes = {}
    for hidden in range(1, 5):
        if 1 <= len(form) - hidden <= 18:
            axes[form[:-hidden]] = ["last" + str(hidden)]
    if 3 < len(form) <= 32:
        axes.setdefault(form[:3], []).append("k3")
    prefix, reason = mask(form, lemma, pos, features, analyses)
    if prefix is not None:
        axes.setdefault(prefix, []).append("ending")
    return axes, reason


def form_outcome(target, lemma, role, prefix, candidates, analyses):
    """Score only the first surface, preserving alternative dictionary readings."""
    gold = {(base, tag) for base, tag, _ in analyses(target)}
    if (lemma, role) not in gold:
        raise ValueError("unmatched reference role")
    first = candidates[0] if candidates else ""
    actual = {(base, tag) for base, tag, _ in analyses(first)} if first else set()
    roles = {tag for base, tag in actual if base == lemma}
    allowed = {tag for base, tag in gold if base == lemma}
    same = bool(roles)
    unique_lemma = same and all(base == lemma for base, _ in actual)
    offered_lemma = same or any(
        any(base == lemma for base, _, _ in analyses(word)) for word in candidates[1:]
    )
    changed = target != first
    # Only the proposed suffix can supply the hidden letters.
    matching_tail = first[len(prefix):].endswith(target[len(prefix):])
    result = dict(lemma_known=same, lemma_in_list=offered_lemma, other_form=same and changed,
                  unique_lemma=unique_lemma, exact_unique_lemma=unique_lemma and not changed,
                  exact_ambiguous_gold_same_lemma=not changed and len(allowed) > 1,
                  incompatible=same and role not in roles,
                  slot_possible=role in roles, slot_certain=actual == {(lemma, role)},
                  alternative_spelling=role in roles and changed,
                  ambiguous=len(gold) > 1, ambiguous_gold_same_lemma=len(allowed) > 1,
                  not_analyzed=bool(first) and not actual,
                  same_tail=matching_tail, same_tail_other_word=matching_tail and changed,
                  recoverable_spelling=role in roles and changed and target in candidates,
                  recoverable_unanalyzed=bool(first) and not actual and target in candidates,
                  recoverable_role=same and role not in roles and target in candidates)
    family = role.split(".", 1)[0]
    if family in {"N", "A", "P", "R"}:
        expected = role.split(".")[1]
        cases = {tag.split(".")[1] for tag in allowed if tag.startswith(family + ".")}
        observed = {tag.split(".")[1] for tag in roles if tag.startswith(family + ".")}
        result.update(case_unambiguous=len(cases) == 1, ambiguous_case=len(cases) > 1,
                      correct_unambiguous=not changed and len(cases) == 1,
                      correct_ambiguous_case=not changed and len(cases) > 1,
                      case_possible=expected in observed, case_only=observed == {expected},
                      wrong_case=bool(observed) and expected not in observed)
    return result
