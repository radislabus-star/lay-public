#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ "${1:-}" == --compact ]]; then
  [[ $# == 1 ]] || { echo "unexpected extra arguments" >&2; exit 2; }
  exec python3 -B "$ROOT/scripts/test_lanes/compact.py" "$ROOT/scripts/check-lay-full.sh"
fi
if [[ "${LAY_RESOURCE_GUARD_ACTIVE:-0}" != "1" ]]; then
  exec "$ROOT/scripts/lay-resource-guard.sh" -- \
    "$ROOT/scripts/check-lay-full.sh" "$@"
fi
cd "$ROOT"

with_check_and_replay=false
if [[ "${1:-}" == --with-check-and-replay ]]; then
  with_check_and_replay=true
  shift
fi
base=HEAD
if [[ "${1:-}" == --base && $# == 2 ]]; then base="$2"; fi
python3 scripts/check_architecture_canon.py --base "$base"
python3 -m unittest discover -s tests -p test_architecture_canon.py

cargo() {
  "$ROOT/scripts/cargo-guard.sh" "$@"
}

if [[ "${LAY_AUDIT_50:-0}" == "1" ]]; then
  # The first two audit checks already run check-architecture and cargo fmt --all.
  echo "== scripts/check-lay-audit-50.sh =="
  scripts/check-lay-audit-50.sh
else
  echo "== cargo fmt --all --check =="
  cargo fmt --all --check
  echo "== scripts/check-architecture.sh =="
  scripts/check-architecture.sh
fi

# Run independent desktop checks before fetching or compiling Rust work.
echo "== node --check GNOME extension =="
python3 -m json.tool extension/lay@radislabus-star.github.io/metadata.json >/dev/null
node --check extension/lay@radislabus-star.github.io/lay-impl.js
node --check extension/lay@radislabus-star.github.io/extension.js

echo "== python compile desktop helpers =="
python3 -m py_compile scripts/*.py
for file in install.sh update.sh dev-reload.sh scripts/*.sh; do bash -n "$file"; done

echo "== Firefox compatibility adapter regressions =="
python3 -m unittest tests.test_firefox_compat_adapter tests.test_firefox_double_shift_probe

echo "== KDE IME startup regressions =="
python3 -m unittest tests.test_kde_ime_startup
python3 -m unittest tests.test_ime_client_setup

if "$with_check_and_replay"; then
  source "$ROOT/scripts/check-lay-changed.sh"
  check_cargo_and_replay
fi

echo "== hermetic Rust test-lane contracts =="
scripts/check-lay-tests.sh self-test
scripts/check-lay-tests.sh fetch
LAY_TEST_REUSE=1 scripts/check-lay-tests.sh all
if [[ "${LAY_CHECK_PERFORMANCE:-0}" == "1" ]]; then
  echo "== serialized Rust performance lane =="
  scripts/check-lay-tests.sh performance
else
  echo "== skip performance lane (set LAY_CHECK_PERFORMANCE=1) =="
fi

echo "== scripts/check-lay-lints.sh =="
scripts/check-lay-lints.sh

echo "== CLI explain smoke =="
LAY_CONFIG_PATH="$ROOT/scripts/proof/autocorrect-proof-config.json" \
  cargo run --quiet --bin lay -- --explain-correct 'кторое ' | grep -F 'confidence:' >/dev/null

echo "== cargo build --release --bins --features research-tools =="
cargo build --release --bins --features research-tools

if [[ "${LAY_CHECK_NGRAM:-0}" == "1" ]]; then
  NGRAM_CHECK_CACHE="${LAY_NGRAM_CHECK_CACHE:-${HOME:-}/.cache/lay/ngram_ru_v1.json}"
  if [[ -n "$NGRAM_CHECK_CACHE" && -f "$NGRAM_CHECK_CACHE" ]]; then
    echo "== cargo run --quiet --bin lay-ngram-corpus -- check-cache =="
    cargo run --quiet --features research-tools --bin lay-ngram-corpus -- check-cache --cache "$NGRAM_CHECK_CACHE"
  else
    echo "== cargo run --quiet --bin lay-ngram-corpus -- cache/check-cache target =="
    NGRAM_CHECK_CACHE="target/lay-full-ngram-ru.json"
    cargo run --quiet --features research-tools --bin lay-ngram-corpus -- cache --out "$NGRAM_CHECK_CACHE"
    cargo run --quiet --features research-tools --bin lay-ngram-corpus -- check-cache --cache "$NGRAM_CHECK_CACHE"
  fi
else
  echo "== skip ngram cache check (set LAY_CHECK_NGRAM=1) =="
fi

if [[ "${LAY_AUDIT_50:-0}" != "1" ]]; then
  echo "== git diff --check =="
  git diff --check
fi

if [[ "${LAY_RUNTIME_SMOKE:-0}" == "1" ]]; then
  if [[ "${LAY_RUNTIME_SMOKE_MANAGED_DESKTOP:-0}" != "1" ]]; then
    echo "LAY_RUNTIME_SMOKE_MANAGED_DESKTOP=1 is required for live desktop mutation" >&2
    exit 1
  fi
  echo "== scripts/run_runtime_smoke.py =="
  scripts/run_runtime_smoke.py \
    --managed-desktop \
    --ime-managed \
    --verify-ime-trace
fi

echo "== lay full check OK =="
