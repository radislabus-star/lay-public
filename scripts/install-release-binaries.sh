#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=l2-package-contract.sh
source "$ROOT/scripts/l2-package-contract.sh"
SOURCE_DIR="${LAY_RELEASE_SOURCE_DIR:-$ROOT/target/release}"
INSTALL_DIR="${LAY_INSTALL_LIBEXEC_DIR:-$HOME/.local/lib/lay/bin}"
LINK_DIR="${LAY_INSTALL_BIN_DIR:-$HOME/.local/bin}"
L2_PACKAGE_NAME="${LAY_L2_PACKAGE_NAME:-$LAY_CANONICAL_L2_PACKAGE_NAME}"
L2_PACKAGE_BYTES="${LAY_L2_PACKAGE_BYTES:-$LAY_CANONICAL_L2_PACKAGE_BYTES}"
L2_PACKAGE_SHA256="${LAY_L2_PACKAGE_SHA256:-$LAY_CANONICAL_L2_PACKAGE_SHA256}"
L2_PACKAGE_DIR="${LAY_L2_MODEL_DIR:-$HOME/.local/share/lay/nanda_wave/l2}"
EXACT_V13_SIDECAR_NAME="${LAY_EXACT_V13_SIDECAR_NAME:-LAY-L2-RU-FULL-v13.dafsa}"

binaries=(
  lay
  lay-daemon
  lay-nanda-wave-eval
  lay-nanda-wave-train
  lay-test-input
  lay-ngram-corpus
  lay-ibus-engine
  lay-memory-report
)

if [[ "$#" == 1 && "$1" == --list-source-binaries ]]; then
  printf '%s\n' "${binaries[@]}" lay-l11-restore lay-l11-serve
  exit 0
elif [[ "$#" != 0 ]]; then
  echo "usage: scripts/install-release-binaries.sh [--list-source-binaries]" >&2
  exit 2
fi

for name in "$L2_PACKAGE_NAME" "$EXACT_V13_SIDECAR_NAME"; do
  if [[ ! "$name" =~ ^[a-zA-Z0-9][a-zA-Z0-9._-]*$ || -d "$L2_PACKAGE_DIR/$name" ]]; then
    echo "invalid L2 file destination: $name" >&2
    exit 1
  fi
done
[[ "$L2_PACKAGE_NAME" != "$EXACT_V13_SIDECAR_NAME" ]] || {
  echo "model and index must have distinct names" >&2; exit 1;
}
L2_PACKAGE_SOURCE="$("$ROOT/scripts/resolve-l2-package.sh")"

mkdir -p "$INSTALL_DIR" "$LINK_DIR"

mkdir -p "$L2_PACKAGE_DIR"
L2_PACKAGE_DESTINATION="$L2_PACKAGE_DIR/$L2_PACKAGE_NAME"
EXACT_V13_SIDECAR_DESTINATION="$L2_PACKAGE_DIR/$EXACT_V13_SIDECAR_NAME"
stage="$(mktemp -d "$INSTALL_DIR/.release-XXXXXXXX")"
trap 'rm -rf -- "$stage" "${model_stage:-}"' EXIT
model_stage="$(mktemp -d "$L2_PACKAGE_DIR/.model-XXXXXXXX")"
L2_PACKAGE_TEMPORARY="$model_stage/$L2_PACKAGE_NAME"
EXACT_V13_SIDECAR_TEMPORARY="$model_stage/$EXACT_V13_SIDECAR_NAME"
names=()
stage_binary() {
  local source="$SOURCE_DIR/$1" name="$2"
  if [[ ! -f "$source" || ! -x "$source" ]]; then
    echo "release binary missing: $source" >&2
    exit 1
  fi
  if [[ -d "$INSTALL_DIR/$name" || -d "$LINK_DIR/$name" ]]; then
    echo "release destination is a directory: $name" >&2
    exit 1
  fi
  install -m 0755 "$source" "$stage/$name"
  cmp -s -- "$source" "$stage/$name"
  names+=("$name")
}

for binary in "${binaries[@]}"; do
  stage_binary "$binary" "$binary"
done
stage_binary lay-l11-restore lay-l1.1-restore
stage_binary lay-l11-serve lay-l1.1-serve
(cd "$stage" && sha256sum -- "${names[@]}") > "$stage/.release-sha256"

install -m 0644 "$L2_PACKAGE_SOURCE" "$L2_PACKAGE_TEMPORARY"
actual_bytes="$(stat -c %s -- "$L2_PACKAGE_TEMPORARY")"
actual_sha256="$(sha256sum -- "$L2_PACKAGE_TEMPORARY" | awk '{print $1}')"
if [[ "$actual_bytes" != "$L2_PACKAGE_BYTES" || "$actual_sha256" != "$L2_PACKAGE_SHA256" ]]; then
  echo "canonical L2 package changed during installation" >&2
  exit 1
fi
if [[ "${LAY_SKIP_EXACT_V13_SIDECAR:-0}" != "1" ]]; then
  "$stage/lay-nanda-wave-train" \
    --compile-v13-exact-sidecar "$L2_PACKAGE_TEMPORARY" \
    --out "$EXACT_V13_SIDECAR_TEMPORARY"
  if [[ ! -s "$EXACT_V13_SIDECAR_TEMPORARY" ]]; then
    echo "exact V13 sidecar compiler did not produce an artifact" >&2
    exit 1
  fi
  chmod 0644 "$EXACT_V13_SIDECAR_TEMPORARY"
fi
models=("$L2_PACKAGE_NAME")
if [[ "${LAY_SKIP_EXACT_V13_SIDECAR:-0}" != "1" ]]; then
  models+=("$EXACT_V13_SIDECAR_NAME")
fi
(cd "$model_stage" && sha256sum -- "${models[@]}") > "$stage/.release-l2-sha256"

# Finish provisioning checks before publishing any part of the diagnostic.
resources=(scripts/setup-input-access.sh udev/70-lay-input.rules
           udev/99-lay-uinput.legacy.rules systemd/lay-uinput.conf)
for dest in "$INSTALL_DIR/lay-input-access" "$LINK_DIR/lay-input-access" \
    "$INSTALL_DIR/.release-sha256" "$INSTALL_DIR/.release-l2-sha256" \
    "$INSTALL_DIR/.next-release-sha256" "${resources[@]/#/$INSTALL_DIR/input-access/}"; do
  [[ ! -d "$dest" ]] || { echo "release destination is a directory: $dest" >&2; exit 1; }
done
install -m 0755 "$ROOT/scripts/lay-input-access.py" "$stage/lay-input-access"
for resource in "${resources[@]}"; do
  install -D -m 0644 "$ROOT/$resource" "$stage/input-access/$resource"
  mkdir -p "$INSTALL_DIR/input-access/$(dirname "$resource")"
done
# Keep the old bundle recoverable if a later resource cannot be published.
(
  published=()
  restore_diagnostic() {
    local file
    for file in "${published[@]}"; do
      if [[ -e "$stage/old/$file" || -L "$stage/old/$file" ]]; then
        mv -fT -- "$stage/old/$file" "$INSTALL_DIR/$file"
      else
        rm -f -- "$INSTALL_DIR/$file"
      fi
    done
  }
  trap restore_diagnostic EXIT
  for file in "${resources[@]/#/input-access/}" lay-input-access; do
    if [[ -e "$INSTALL_DIR/$file" || -L "$INSTALL_DIR/$file" ]]; then
      mkdir -p "$stage/old/$(dirname "$file")"
      cp -aT -- "$INSTALL_DIR/$file" "$stage/old/$file"
    fi
    mv -fT -- "$stage/$file" "$INSTALL_DIR/$file"
    published+=("$file")
  done
  ln -sfnT -- "$INSTALL_DIR/lay-input-access" "$LINK_DIR/lay-input-access"
  trap - EXIT
)
for name in "${models[@]}"; do
  mv -fT -- "$model_stage/$name" "$L2_PACKAGE_DIR/$name"
done
mv -fT -- "$stage/.release-l2-sha256" "$INSTALL_DIR/.release-l2-sha256"
# An interrupted install can identify a promoted binary without treating
# the uncommitted set as a complete release.
verify_dir="$HOME/.local/lib/lay/verify"
if [[ "$INSTALL_DIR" == "$HOME/.local/lib/lay/bin" &&
      -f "$verify_dir/lay_update_runtime.py" && ! -L "$verify_dir" ]]; then
  # The 1.0.165 updater invokes this helper on every retry. Publish support
  # for the provisional manifest before replacing its first witness.
  install -m 0644 "$ROOT/scripts/lay_update_runtime.py" "$stage/verifier"
  mv -fT -- "$stage/verifier" "$verify_dir/lay_update_runtime.py"
fi
mv -fT -- "$stage/.release-sha256" "$INSTALL_DIR/.next-release-sha256"

# A failed build, corrupt model or incomplete staging must not publish the CLI.
for name in "${names[@]}"; do
  dest="$INSTALL_DIR/$name"
  if [[ ! -f "$dest" || -L "$dest" || ! -x "$dest" ]] || ! cmp -s -- "$stage/$name" "$dest"; then
    mv -fT -- "$stage/$name" "$dest"
  fi
  ln -sfnT -- "$dest" "$LINK_DIR/$name"
  [[ -L "$LINK_DIR/$name" && "$LINK_DIR/$name" -ef "$dest" ]]
done
(cd "$INSTALL_DIR" && sha256sum --strict --quiet --check .next-release-sha256)
mv -fT -- "$INSTALL_DIR/.next-release-sha256" "$INSTALL_DIR/.release-sha256"


printf 'Installed %s release binaries in %s\n' "$(( ${#binaries[@]} + 2 ))" "$INSTALL_DIR"
printf 'Installed canonical L2 package in %s\n' "$L2_PACKAGE_DESTINATION"
if [[ "${LAY_SKIP_EXACT_V13_SIDECAR:-0}" != "1" ]]; then
  printf 'Installed exact V13 sidecar in %s\n' "$EXACT_V13_SIDECAR_DESTINATION"
fi
