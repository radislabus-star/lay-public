#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cargo() {
  "$ROOT/scripts/cargo-guard.sh" "$@"
}
cd "$ROOT"

fail=0
pass=0
EXPECTED_PASSES=50
AUDIT_TMP_DIR="${XDG_RUNTIME_DIR:-$ROOT/target/tmp}"
mkdir -p "$AUDIT_TMP_DIR"
OUT_FILE="$(mktemp "$AUDIT_TMP_DIR/lay-audit-out.XXXXXX")"
ERR_FILE="$(mktemp "$AUDIT_TMP_DIR/lay-audit-err.XXXXXX")"
HIT_FILE="$(mktemp "$AUDIT_TMP_DIR/lay-audit-hit.XXXXXX")"
trap 'rm -f "$OUT_FILE" "$ERR_FILE" "$HIT_FILE"' EXIT

check() {
  local name="$1"
  shift
  pass=$((pass + 1))
  if "$@" >"$OUT_FILE" 2>"$ERR_FILE"; then
    printf '%02d OK  %s\n' "$pass" "$name"
  else
    printf '%02d BAD %s\n' "$pass" "$name"
    cat "$OUT_FILE" >&2 || true
    cat "$ERR_FILE" >&2 || true
    fail=1
  fi
}

no_grep() {
  local pattern="$1"
  shift
  ! grep -RInE -- "$pattern" "$@" >"$HIT_FILE" 2>/dev/null
}

no_live_abusive_snippets() {
  python3 scripts/architecture_scope_gate.py abusive
}

no_runtime_tmp_lay_paths() {
  python3 scripts/architecture_scope_gate.py tmp-path
}

one_owner() {
  local pattern="$1"
  local owner="$2"
  local hits count
  hits="$(grep -RInF -- "$pattern" src || true)"
  count="$(printf '%s\n' "$hits" | sed '/^$/d' | wc -l)"
  [[ "$count" == "1" ]] && printf '%s\n' "$hits" | grep -F -- "$owner" >/dev/null
}

max_lines() {
  local file="$1"
  local max="$2"
  (( $(wc -l < "$file") <= max ))
}

no_runtime_sleep_outside_output() {
  python3 scripts/architecture_scope_gate.py sleep
}

# A file can outlive its module. Check both the module chain and the
# registered library suite. The daemon has its own scoped-tail tests below.
registered_library_tests() {
  local source="$1" prefix="$2"
  grep -Eq '^[[:space:]]*#\[test\]' "$source" &&
    grep -Fq "\"name\": \"$prefix::" scripts/test-lanes/manifest.json
}

correction_core_tests_declared() {
  grep -Fxq 'pub mod correction_core;' src/lib.rs &&
    grep -Fxq 'include!("correction_core/tests.rs");' src/correction_core.rs &&
    grep -Fxq 'mod tests {' src/correction_core/tests.rs &&
    registered_library_tests src/correction_core/tests.rs correction_core::tests
}

scoped_tail_tests_declared() {
  grep -Fxq 'pub(crate) mod scoped_tail;' src/lib.rs &&
    grep -Fxq 'mod completed_word;' src/scoped_tail.rs &&
    grep -Fxq 'mod tests {' src/scoped_tail/completed_word.rs &&
    registered_library_tests src/scoped_tail/completed_word.rs scoped_tail::completed_word::tests
}

gdbus_fallback_only() {
  ! grep -RInE -- 'Command::new\("gdbus"|gdbus call' src \
    | grep -Ev '(^src/bin/lay_daemon/layout_controller(\.rs|/)|^src/bin/lay_test_input(\.rs|/))'
}

private_file_open_centralized() {
  python3 scripts/architecture_scope_gate.py open-options
}

chmod_centralized() {
  python3 scripts/architecture_scope_gate.py permissions
}

no_clipboard_in_correction_hot_path() {
  ! grep -RInE -- "clipboard|xclip|xsel|wl-copy|wl-paste" src/bin src/*.rs \
    | grep -Ev '(^src/main\.rs:|^src/bin/lay_daemon/tests(\.rs|/)|^src/bin/lay_daemon/focus_guard\.rs:)'
}

no_runtime_user_phrase_rules() {
  ! grep -RInE -- \
    '(token|word|core|original|input|phrase)\s*==\s*"[^"]{3,}"|matches!\([^)]*"[^"]{3,}"' \
      src/typing_replacements.rs \
      src/typing_rule_graph.rs \
      src/typing_pipeline.rs \
      src/ru_typo.rs \
      src/phrase_reader.rs
}

check "architecture guard" bash scripts/check-architecture.sh
check "format check" cargo fmt --all --check
check "no profanity/live abusive snippets" no_live_abusive_snippets
check "no runtime /tmp lay paths" no_runtime_tmp_lay_paths
check "daemon orchestrator <=500 lines" max_lines src/bin/lay_daemon.rs 500
check "typing facade <=80 lines" max_lines src/typing_assist.rs 80
check "phrase reader <=800 lines" max_lines src/phrase_reader.rs 800
check "ru typo <=900 lines" max_lines src/ru_typo.rs 900
check "no sleeps outside output/layout/test" no_runtime_sleep_outside_output
check "gdbus fallback only" gdbus_fallback_only

check "split ws single owner" one_owner "fn split_ws_segments" "src/word_reader.rs"
check "candidate ranking single owner" one_owner "fn rank_typing_candidates" "src/typing_candidate/ranking.rs"
check "layout letter implementation single owner" one_owner "pub(crate) fn is_ascii_layout_letter_symbol" "src/layout_autoswitch/ascii/symbols.rs"
check "layout letter facade single owner" one_owner "pub fn is_ascii_layout_letter_symbol" "src/typing_cpu/candidate.rs"
check "shift layout symbol single owner" one_owner "fn is_ascii_shift_letter_symbol" "src/layout_autoswitch/ascii/symbols.rs"
check "private/package open owners explicit" private_file_open_centralized
check "file/socket permission owners explicit" chmod_centralized
check "scoped tail independent from public facade" bash -c '! grep -nF "use crate::typing_assist" src/scoped_tail.rs'
check "typing pipeline independent from scoped tail" bash -c '! grep -nF "use crate::scoped_tail" src/typing_pipeline.rs'
check "llm facade no transport crates" bash -c '! grep -nE "ureq::|llama_cpp|serde::" src/llm.rs'

check "typing context tests declared" test -f src/typing_context_tests.rs
check "dict tests declared" grep -RInF -- "mod tests" src/dict.rs
check "typing candidate tests declared" test -f src/typing_candidate_tests.rs
check "text edit tests declared" test -f src/text_edit_tests.rs
check "decoder tests declared" test -f src/decoder_tests.rs
check "word reader tests declared" test -f src/word_reader_tests.rs
check "word recognizer tests declared" test -f src/word_recognizer_tests.rs
check "phrase reader tests declared" test -f src/phrase_reader_tests.rs
check "ru typo tests declared" test -d src/ru_typo
check "mixed corpus integration declared" test -f tests/typing_assist_mixed_corpus.rs

check "no previous-last format allocation" no_grep 'format!\("\{previous\} \{last\}"' src
check "space preservation helper exists" grep -RInF -- "committed_separator_is_preserved" src
check "replacement plan helper exists" grep -RInF -- "apply_replacement_plan_to_text" src
check "no clipboard in correction hot path" no_clipboard_in_correction_hot_path
check "no user phrase rules in runtime rule sources" no_runtime_user_phrase_rules
check "typing rules centralized" grep -RInF -- "static RULES" src/typing_rule_graph
check "pipeline default centralized" grep -RInF -- "default_typing_assist_rules" src/config
check "layout-only policy exists" grep -RInF -- "enabled_without_auto_replace" src/typing_rule_graph
check "strict policy exists" grep -RInF -- "TypingRuleRequiredSafety::Normal" src/typing_rule_graph
check "experimental policy exists" grep -RInF -- "TypingRuleRequiredSafety::Experimental" src/typing_rule_graph

check "correction core tests declared" correction_core_tests_declared
check "engine tests declared" test -f src/engine_tests.rs
check "keyboard tests declared" test -f src/keyboard_tests.rs
check "library scoped tail tests declared" scoped_tail_tests_declared
check "token language tests declared" test -f src/token_language_tests.rs
check "typing pipeline tests declared" test -f src/typing_pipeline_tests.rs
check "typing rule graph tests declared" grep -RInF -- "typing_rule_graph" src/typing_pipeline_tests.rs src/typing_rule_graph.rs
check "daemon scoped tail tests declared" test -d src/bin/lay_daemon/tests/scoped_tail
check "daemon typing assist tests declared" test -d src/bin/lay_daemon/tests/typing_assist_rules
check "git diff whitespace" git diff --check

if [[ "$pass" != "$EXPECTED_PASSES" ]]; then
  printf 'audit error: expected %d checks, ran %d\n' "$EXPECTED_PASSES" "$pass" >&2
  fail=1
fi

if [[ "$fail" != "0" ]]; then
  exit 1
fi

echo "lay 50-pass audit OK"
