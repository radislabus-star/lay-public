#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

profile="${1:-}"
case "$profile" in
  msrv)
    toolchain="1.89.0"
    rustc_release="1.89.0"
    rustc_commit="29483883eed69d5fb4db01964cdf2af4d86e9cb2"
    cargo_version="cargo 1.89.0 (c24e10642 2025-06-23)"
    ;;
  lint)
    toolchain="1.97.1"
    rustc_release="1.97.1"
    rustc_commit="8bab26f4f68e0e26f0bb7960be334d5b520ea452"
    cargo_version="cargo 1.97.1 (c980f4866 2026-06-30)"
    ;;
  *)
    echo "usage: scripts/verify-rust-toolchain.sh msrv|lint" >&2
    exit 2
    ;;
esac

rustc_command=(rustc)
cargo_command=(cargo)
clippy_command=(clippy-driver)
rustfmt_command=(rustfmt)
if [[ "$profile" == "msrv" ]]; then
  rustc_command+=("+$toolchain")
  cargo_command+=("+$toolchain")
fi

rustc_identity="$("${rustc_command[@]}" -Vv)"
cargo_identity="$("${cargo_command[@]}" -V)"

grep -Fxq "release: $rustc_release" <<<"$rustc_identity"
grep -Fxq "commit-hash: $rustc_commit" <<<"$rustc_identity"
grep -Eq '^host: .+' <<<"$rustc_identity"
[[ "$cargo_identity" == "$cargo_version" ]]

if [[ "$profile" == "lint" ]]; then
  [[ "$("${clippy_command[@]}" -V)" == "clippy 0.1.97 (8bab26f4f6 2026-07-14)" ]]
  [[ "$("${rustfmt_command[@]}" -V)" == "rustfmt 1.9.0-stable (8bab26f4f6 2026-07-14)" ]]
fi

printf 'toolchain_profile=%s\n%s\n%s\n' "$profile" "$rustc_identity" "$cargo_identity"
