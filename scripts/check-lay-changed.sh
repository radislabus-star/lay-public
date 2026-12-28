#!/usr/bin/env bash

check_cargo_and_replay() {
  echo "== cargo check --lib --bins =="
  cargo check --lib --bins

  local recent_actions="${XDG_DATA_HOME:-$HOME/.local/share}/lay/recent_actions.jsonl"
  if [[ -s "$recent_actions" ]]; then
    echo "== transition replay release gate =="
    cargo run --quiet --bin lay-debug-actions -- --transition-replay

    echo "== unsafe edit release gate =="
    cargo run --quiet --bin lay-debug-actions -- --unsafe-gate
  else
    echo "== transition replay release gate skipped: no recent_actions.jsonl =="
  fi
}

# The full gate sources these checks for a combined release.
if [[ "${BASH_SOURCE[0]}" != "$0" ]]; then
  return 0
fi

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
case "${1:-}" in
  --compact|--release)
    mode=()
    if [[ "$1" == --release ]]; then mode=(--release-verbose); fi
    shift
    exec python3 -B "$ROOT/scripts/test_lanes/compact.py" "$ROOT/scripts/check-lay-changed.sh" "${mode[@]}" "$@"
    ;;
  ""|--release-verbose) ;;
  *) echo "usage: $0 [--compact | --release [BASE] | --release-verbose [BASE]]" >&2; exit 2 ;;
esac
if [[ "${LAY_RESOURCE_GUARD_ACTIVE:-0}" != "1" ]]; then
  exec "$ROOT/scripts/lay-resource-guard.sh" -- \
    "$ROOT/scripts/check-lay-changed.sh" "$@"
fi
cd "$ROOT"

# Only this invocation can delegate common checks. There is no persisted PASS
# or environment switch that can suppress a standalone gate.
release=false
if [[ "${1:-}" == --release-verbose ]]; then
  release=true
  (( $# <= 2 )) || { echo "expected at most one release base" >&2; exit 2; }
  base="${2:-}"
  if [[ -z "$base" ]]; then
    base="$(git describe --tags --abbrev=0 --match 'v[0-9]*.[0-9]*.[0-9]*' HEAD)" ||
      { echo "supply the previous stable commit as the release base" >&2; exit 2; }
  fi
  base="$(git rev-parse --verify --end-of-options "$base^{commit}")"
  git merge-base --is-ancestor "$base" HEAD
  echo "release_base=$base"
  # The full audit checks unstaged edits. Cover the two other ranges here.
  git diff --check "$base" HEAD --
  git diff --check --cached --
else
  python3 scripts/check_architecture_canon.py --base HEAD
  python3 -m unittest discover -s tests -p test_architecture_canon.py
fi

installer_checked=false
finish() {
  if "$release"; then
    # Another login can replace the installed files between releases even
    # when this revision has no installer changes. Name each test explicitly.
    if ! "$installer_checked"; then
      echo "== XRDP cross-login upgrade and session ownership =="
      python3 tests/test_update_menu.py \
        UpdateMenuTests.test_xrdp_new_tag_repairs_only_existing_stale_pair_before_checkout \
        UpdateMenuTests.test_xrdp_new_tag_stops_if_pair_stays_stale_or_owner_changes_during_repair \
        UpdateMenuTests.test_xrdp_refresh_is_bounded_to_the_proven_pair_and_checks_reloaded_files \
        UpdateMenuTests.test_xrdp_refuses_missing_or_ambiguous_live_input \
        UpdateMenuTests.test_xrdp_new_tag_refuses_unverified_pair_files_and_incomplete_other_login
    fi
    LAY_AUDIT_50=1 LAY_CHECK_PERFORMANCE=1 scripts/check-lay-full.sh "$@" --base "$base"
  fi
  echo "== lay changed check OK =="
  exit 0
}

cargo() {
  "$ROOT/scripts/cargo-guard.sh" "$@"
}

# Route removed files too, including the former name of a renamed file.
# Check Git's exit status before interpreting an empty list as a clean tree.
paths="$(mktemp)"
trap 'rm -f -- "$paths"' EXIT
if "$release"; then git diff --name-only --no-renames -z "$base" HEAD -- >> "$paths"; fi
git diff --name-only --no-renames -z --cached -- >> "$paths"
git diff --name-only --no-renames -z -- >> "$paths"
git ls-files --others --exclude-standard -z >> "$paths"
sort -zu -o "$paths" "$paths"
mapfile -d '' -t files < "$paths"

if [[ "${#files[@]}" == "0" ]]; then
  echo "== no modified files =="
  finish
fi

work_changes=0
diagnostic_changes=0
tooling_only=0
if ! "$release"; then
  tooling_selection="$(PYTHONPATH="$ROOT/scripts" python3 -B -m test_lanes.tooling "$paths")"
  read -r work_changes diagnostic_changes tooling_only <<< "$tooling_selection"
fi

has_file_matching() {
  local pattern="$1"
  local file
  for file in "${files[@]}"; do
    if [[ "$file" =~ $pattern ]]; then
      return 0
    fi
  done
  return 1
}

changed_list_for_ext() {
  local ext="$1"
  local file
  for file in "${files[@]}"; do
    if [[ "$file" == *"$ext" && -f "$file" ]]; then
      if "$release" && [[ "$file" =~ ^scripts/[^/]+\.(py|sh)$ ]]; then continue; fi
      printf '%s\0' "$file"
    fi
  done
}

echo "== changed files =="
printf '  %s\n' "${files[@]}"

if ! "$release"; then
  echo "== git diff --check =="
  git diff --check
fi

mapfile -d '' -t shell_files < <(changed_list_for_ext ".sh")
if [[ "${#shell_files[@]}" -gt 0 ]]; then
  echo "== bash -n changed shell files =="
  for file in "${shell_files[@]}"; do
    if "$release" && [[ "$file" =~ ^(install|update|dev-reload)\.sh$ ]]; then continue; fi
    bash -n "$file"
  done
fi

mapfile -d '' -t python_files < <(changed_list_for_ext ".py")
if [[ "${#python_files[@]}" -gt 0 ]]; then
  echo "== py_compile changed python files =="
  python3 -m py_compile "${python_files[@]}"
fi

if ! "$release" && has_file_matching '(^scripts/compat/|^tests/test_firefox_(compat_adapter|double_shift_probe)\.py$|^tests/manual/(firefox_double_shift\.|chrome_double_shift\.|browser_ime_standard\.|browser_ime_cases\.))'; then
  echo "== Firefox compatibility adapter regressions =="
  python3 -m unittest tests.test_firefox_compat_adapter tests.test_firefox_double_shift_probe
fi

if ! "$release" && has_file_matching '(^scripts/lay-runtime-control\.sh$|^tests/test_kde_ime_startup\.py$)'; then
  echo "== KDE IME startup regressions =="
  python3 -m unittest tests.test_kde_ime_startup
fi

if ! "$release" && has_file_matching '(^scripts/lay-ime-client-setup\.py$|^tests/test_ime_client_setup\.py$|^install\.sh$|^uninstall\.sh$)'; then
  echo "== ordinary terminal IME startup regressions =="
  python3 -m unittest tests.test_ime_client_setup
fi

if has_file_matching '(^scripts/install-live-release-[0-9.]+\.sh$|^scripts/lay-release-l11-guard\.py$|^tests/test_release_(live_install_controller|l11_process_guard)\.py$)'; then
  echo "== live release controller regressions =="
  python3 -m unittest \
    tests.test_release_live_install_controller \
    tests.test_release_l11_process_guard
fi

if ! "$release" && has_file_matching '^extension/.*\.json$'; then
  echo "== json check changed GNOME metadata =="
  python3 -m json.tool extension/lay@radislabus-star.github.io/metadata.json >/dev/null
fi

if has_file_matching '(^install\.sh$|^update\.sh$|^uninstall\.sh$|^scripts/(install-remote|build-release-binaries|test-public-issues)\.sh$)' ||
   has_file_matching '(^scripts/compat/lay_xrdp_(install|refresh|xkb)\.py$|^tests/test_(auto_update|update_menu|xrdp_install|public_release_build)\.py$)'; then
  echo "== public install/update/uninstall issue regressions =="
  scripts/test-public-issues.sh
  installer_checked=true
fi

if has_file_matching '^scripts/(install-l2-transition-phase-package|install-release-binaries|test-install-l2-transition-phase-package)\.sh$'; then
  echo "== L2 transition phase package install regressions =="
  scripts/test-install-l2-transition-phase-package.sh
fi

if has_file_matching '^scripts/(install-l11-shadow-package|test-install-l11-shadow-package)\.sh$'; then
  echo "== L1.1 package installer integrity regressions =="
  scripts/test-install-l11-shadow-package.sh
fi

if has_file_matching '(^install\.sh$|^scripts/(install-release-binaries|resolve-l2-package|l2-package-contract|test-install-release-binaries)\.sh$)'; then
  echo "== canonical L2 release package install regressions =="
  scripts/test-install-release-binaries.sh
fi

if has_file_matching '^extension/.*\.js$'; then
  echo "== node --check changed GNOME JS =="
  mapfile -d '' -t js_files < <(changed_list_for_ext ".js")
  for file in "${js_files[@]}"; do
    if "$release" && [[ "$file" =~ ^extension/lay@radislabus-star\.github\.io/(lay-impl|extension)\.js$ ]]; then continue; fi
    node --check "$file"
  done
fi

if ! "$release" && { [[ "$work_changes" == "1" ]] ||
     has_file_matching '(^scripts/(lay-resource-guard|cargo-guard|check-lay-tests)\.sh$|^scripts/test_lanes/|^scripts/test-lanes/|^scripts/test-lanes\.py$|^scripts/dev-check\.py$|^scripts/proof/ime-client/|^tests/test_(test_lanes|resource_guard|focused_lanes|dev_check|ime_client_harness)\.py$)'; }; then
  echo "== hermetic test-lane self-check =="
  scripts/check-lay-tests.sh self-test
fi

if [[ "$diagnostic_changes" == "1" ]]; then
  echo "== native diagnostics regressions =="
  python3 -m unittest tests.test_native_diagnostics_suite tests.test_xrdp_diagnostics
fi

# The full 'all' action already calls prepare() and verifies the manifest.
if ! "$release" && has_file_matching '(^scripts/test_lanes/|^scripts/test-lanes/|^scripts/test-lanes\.py$|^tests/test_test_lanes\.py$)'; then
  echo "== hermetic test-lane manifest =="
  scripts/check-lay-tests.sh manifest
fi

if has_file_matching '(^Cargo\.toml$|^Cargo\.lock$|^VERSIONING\.md$|^extension/)'; then
  echo "== lay version consistency =="
  python3 - <<'PY'
import json
import pathlib
import re
import sys

root = pathlib.Path(".")
cargo = (root / "Cargo.toml").read_text(encoding="utf-8")
match = re.search(r'^version = "([^"]+)"', cargo, re.M)
if not match:
    print("Cargo.toml package version not found", file=sys.stderr)
    sys.exit(1)
version = match.group(1)

metadata_path = root / "extension/lay@radislabus-star.github.io/metadata.json"
metadata = json.loads(metadata_path.read_text(encoding="utf-8"))
metadata_version = metadata.get("version-name")
if metadata_version != version:
    print(f"metadata version-name drift: {metadata_version} != {version}", file=sys.stderr)
    sys.exit(1)

try:
    major, minor, patch = map(int, version.split("."))
except ValueError:
    print(f"version is not numeric semver: {version}", file=sys.stderr)
    sys.exit(1)
extension_version = patch if major == 0 else major * 1_000_000 + minor * 1_000 + patch
if metadata.get("version") != extension_version:
    print(f"metadata numeric version drift: {metadata.get('version')} != {extension_version}", file=sys.stderr)
    sys.exit(1)

version_decl = re.compile(r"^(?:export\s+)?const\s+APP_VERSION\s*=\s*['\"]([^'\"]+)['\"]\s*;", re.M)
date_decl = re.compile(r"^(?:export\s+)?const\s+APP_RELEASE_DATE\s*=\s*['\"]([^'\"]+)['\"]\s*;", re.M)
release_dates = set()
for path in sorted((root / "extension/lay@radislabus-star.github.io").glob("*.js")):
    text = path.read_text(encoding="utf-8")
    for app_version in version_decl.findall(text):
        if app_version != version:
            print(f"{path}: APP_VERSION drift: {app_version} != {version}", file=sys.stderr)
            sys.exit(1)
    release_dates.update(date_decl.findall(text))
if len(release_dates) > 1:
    print(f"APP_RELEASE_DATE drift: {sorted(release_dates)}", file=sys.stderr)
    sys.exit(1)
PY
fi

if [[ "$work_changes" == "1" || "$diagnostic_changes" == "1" ]]; then
  if [[ "$tooling_only" == "1" && "${LAY_CHANGED_PERFORMANCE:-0}" != "1" &&
        "${LAY_CHANGED_CLIPPY:-0}" != "1" && "${LAY_CHANGED_RELEASE:-0}" != "1" &&
        -z "${CI:-}" && -z "${GITHUB_ACTIONS:-}" && -z "${LAY_FORCE_FRESH:-}" ]]; then
    echo "== development tooling checks complete =="
    finish
  fi
elif ! has_file_matching '(^src/|^tests/|^data/|^vendor/|^LICENSE$|^Cargo\.toml$|^Cargo\.lock$)'; then
  echo "== no Rust/data/test changes =="
  finish
fi

if "$release"; then
  finish --with-check-and-replay
fi

echo "== cargo fmt --check =="
cargo fmt --check

echo "== hermetic Rust correctness and package lanes =="
LAY_TEST_REUSE=1 scripts/check-lay-tests.sh all
if [[ "${LAY_CHANGED_PERFORMANCE:-0}" == "1" ]]; then
  echo "== serialized Rust performance lane =="
  scripts/check-lay-tests.sh performance
fi

check_cargo_and_replay

if [[ "${LAY_CHANGED_CLIPPY:-0}" == "1" ]]; then
  echo "== Lay lint contract =="
  scripts/check-lay-lints.sh
fi

if [[ "${LAY_CHANGED_RELEASE:-0}" == "1" ]]; then
  echo "== cargo build --release --bins --features research-tools =="
  cargo build --release --bins --features research-tools
fi

finish
