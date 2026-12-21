# lay lexicon data

This directory contains lexical data for the deterministic correction engine.
The Rust core should load these lists through `src/lexicon.rs` instead of
embedding word lists directly in production logic.

Regression examples from user logs belong in `tests/`, not here, unless they
are intentionally promoted into a user-visible dictionary or configuration file.

`ru_technical_loanwords*.txt` is for Russian-written forms of technical English
loanwords that should be treated as valid words. They protect normal mixed tech
speech from typo rules such as adjacent transposition. The stem/suffix pair is
for small regular paradigms; do not use it as a broad chat-log dictionary.

`l2_surface_hot_ru.txt` is the hot Russian surface bank for NANDA L2 center
memory. It is generated from a broad local corpus by balanced first-letter
sampling, then mixed with curated positive cases at build time. Keep it as
lexical substrate, not as a place for one-off autocorrect patches.

`l3_context_phase_v1.nwpc` is compact phase/context memory compiled from
natural Russian sentences. The raw corpus is not committed and raw words are
not stored in the artifact. Rebuild it with `scripts/build-l3-context-phase.sh`.
The default source is the Tatoeba Russian sentence export, released under
CC BY 2.0 FR; exact source hashes and heldout ablations are recorded in the
adjacent manifest. An alphabetical word list is lexical input, not valid L3
context training data.

## Exact technical forms at a word boundary

`ru_boundary_tech_forms.txt` is a separately licensed extract by
[Russian Wiktionary contributors](https://ru.wiktionary.org/) under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), obtained
through [Wiktextract](https://kaikki.org/ruwiktionary/rawdata.html),
Russian edition, dump dated 2026-12-02. The extract retains the same license.
Each page and its revision history can be found by looking up the nominative
in Russian Wiktionary. The generator selects complete singular paradigms of
inanimate computing nouns, drops stress marks, retains ё alongside its
unaccented spelling with е and deduplicates
the recorded forms. It never predicts a form from a suffix.

Reproduce the sorted inventory from the pinned compressed archive with
`python3 scripts/build-boundary-forms.py raw-wiktextract-data.jsonl.gz data/lexicon/ru_boundary_tech_forms.txt`.
The generator checks the archive digest before writing. A different dump
requires explicit review of the inventory and the boundary controls.
