#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
unset LAY_L2_PRODUCTIVE_V1_PACKAGE LAY_L11_MODEL_DIR LAY_L11_RECEIPT
# shellcheck source=l2-package-contract.sh
source "$ROOT/scripts/l2-package-contract.sh"
jq -e --arg model "$LAY_PRODUCTIVE_V90_NAME" --arg main "$LAY_PRODUCTIVE_V90" \
    --arg sidecar "$LAY_RECOVERY_V90" --arg lex "$LAY_LEXICAL_V9" '
    .files | INDEX(.role) |
    def pin: (.bytes|tostring) + ":" + .sha256;
    .productive_v90.relative_path == ("l2/" + $model) and
    .productive_sidecar.relative_path == ("l2/" + ($model|rtrimstr(".p2m")) + ".p2r") and
    (.productive_v90|pin) == $main and (.productive_sidecar|pin) == $sidecar and
    (.l11_package|pin) == $lex' "$ROOT/tests/fixtures/td007-package-set-v1.json" >/dev/null

verify_bundled_v90() {
    local path="$ROOT/data/l2/$1" pin="$2" hash
    if [[ -f "$path" && ! -L "$path" ]]; then
        hash="$(sha256sum <"$path")"
        if [[ "$(stat -c %s -- "$path"):${hash%% *}" == "$pin" ]]; then
            return 0
        fi
    fi
    printf 'bundled V90 package failed verification: %s\n' "$path" >&2
    return 1
}
verify_bundled_v90 "$LAY_PRODUCTIVE_V90_NAME" "$LAY_PRODUCTIVE_V90"
verify_bundled_v90 "${LAY_PRODUCTIVE_V90_NAME%.p2m}.p2r" "$LAY_RECOVERY_V90"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

SOURCE_DIR="$TMP/release"
mkdir -p "$SOURCE_DIR"
for binary in \
    lay lay-daemon lay-nanda-wave-eval lay-nanda-wave-train lay-test-input \
    lay-ngram-corpus lay-ibus-engine lay-memory-report lay-l11-restore lay-l11-serve; do
    printf '#!/usr/bin/env sh\nexit 0\n' >"$SOURCE_DIR/$binary"
    chmod +x "$SOURCE_DIR/$binary"
done
cat >"$SOURCE_DIR/lay-nanda-wave-train" <<'EOF'
#!/usr/bin/env sh
set -eu
if [ "${1:-}" = "--compile-v13-exact-sidecar" ]; then
    shift 2
    [ "${1:-}" = "--out" ]
    printf 'verified exact V13 sidecar fixture\n' >"$2"
fi
EOF
chmod +x "$SOURCE_DIR/lay-nanda-wave-train"

FIXTURE="$TMP/LAY-L2-TEST.bin"
printf 'verified canonical L2 fixture\n' >"$FIXTURE"
FIXTURE_BYTES="$(stat -c %s "$FIXTURE")"
FIXTURE_SHA256="$(sha256sum "$FIXTURE" | awk '{print $1}')"
PACKAGE_NAME="LAY-L2-TEST.bin"
SIDECAR_NAME="LAY-L2-TEST.dafsa"

run_install() {
    local home="$1"
    local lib="$home/libexec" links="$home/bin"
    if [[ "${LAY_TEST_STANDARD_INSTALL:-0}" == 1 ]]; then
        lib="$home/.local/lib/lay/bin"
        links="$home/.local/bin"
    fi
    HOME="$home" \
    LAY_RELEASE_SOURCE_DIR="$SOURCE_DIR" \
    LAY_INSTALL_LIBEXEC_DIR="$lib" \
    LAY_INSTALL_BIN_DIR="$links" \
    LAY_L2_MODEL_DIR="$home/models" \
    LAY_L2_PACKAGE_CACHE_DIR="$home/cache" \
    LAY_L2_PACKAGE_NAME="$PACKAGE_NAME" \
    LAY_EXACT_V13_SIDECAR_NAME="$SIDECAR_NAME" \
    LAY_L2_PACKAGE_SOURCE="$home/missing/$PACKAGE_NAME" \
    LAY_L2_PACKAGE_URL="file://$FIXTURE" \
    LAY_L2_PACKAGE_BYTES="$FIXTURE_BYTES" \
    LAY_L2_PACKAGE_SHA256="$FIXTURE_SHA256" \
    bash "$ROOT/scripts/install-release-binaries.sh"
}

echo "== clean checkout downloads and verifies canonical L2 =="
HOME_OK="$TMP/home-ok"
run_install "$HOME_OK" >/dev/null
cmp -s "$FIXTURE" "$HOME_OK/models/$PACKAGE_NAME"
cmp -s "$FIXTURE" "$HOME_OK/cache/$PACKAGE_NAME"
grep -q 'verified exact V13 sidecar fixture' "$HOME_OK/models/$SIDECAR_NAME"
test -x "$HOME_OK/libexec/lay"
test -L "$HOME_OK/bin/lay"
test -x "$HOME_OK/bin/lay-input-access"
for resource in scripts/setup-input-access.sh udev/70-lay-input.rules \
    udev/99-lay-uinput.legacy.rules systemd/lay-uinput.conf; do
    cmp -s "$ROOT/$resource" "$HOME_OK/libexec/input-access/$resource"
done
# Installed resource lookup must work without the source checkout.
/usr/bin/python3 - "$HOME_OK/bin/lay-input-access" "$HOME_OK/libexec" <<'PY'
import importlib.machinery, importlib.util, pathlib, sys
loader = importlib.machinery.SourceFileLoader('installed_access', sys.argv[1])
spec = importlib.util.spec_from_loader(loader.name, loader)
module = importlib.util.module_from_spec(spec)
loader.exec_module(module)
assert module.setup_helper() == pathlib.Path(sys.argv[2]) / 'input-access/scripts/setup-input-access.sh'
PY

echo "== an offline model may be supplied by a verified local symlink =="
offline_link() {
    local home="$TMP/offline-link"
    mkdir -p "$home/missing"
    ln -s "$FIXTURE" "$home/missing/$PACKAGE_NAME"
    LAY_L2_OFFLINE=1 run_install "$home" >/dev/null || return 1
    cmp "$FIXTURE" "$home/models/$PACKAGE_NAME"
}
echo "== directory collisions do not silently redirect the model or the index =="
destination_collision() {
    local home name
    for name in "$PACKAGE_NAME" "$SIDECAR_NAME"; do
        home="$TMP/directory-$name"
        mkdir -p "$home/models/$name"
        if run_install "$home" >"$TMP/directory.log" 2>&1; then return 1; fi
        test ! -e "$home/libexec/lay" && test -z "$(ls -A "$home/models/$name")" || return 1
    done
}
echo "== a blocked resource cannot leave a mixed diagnostic installation =="
resource_failure() {
    local home="$TMP/resources"
    mkdir -p "$home/libexec/input-access/udev/70-lay-input.rules"
    printf 'previous' >"$home/libexec/lay-input-access"
    if run_install "$home" >"$TMP/resource.log" 2>&1; then return 1; fi
    test "$(cat "$home/libexec/lay-input-access")" = previous &&
        test ! -e "$home/libexec/input-access/scripts/setup-input-access.sh"
}
echo "== unpaired or mismatched named V90 must stop before any release write =="
productive_mismatch() {
    local home="$TMP/productive" base="${LAY_PRODUCTIVE_V90_NAME%.p2m}" suffix
    mkdir -p "$home/models" "$home/libexec"
    printf previous >"$home/libexec/lay"
    cp "$FIXTURE" "$home/models/$PACKAGE_NAME"
    truncate -s "${LAY_RECOVERY_V90%:*}" "$home/models/$base.p2r" || return 1
    for suffix in p2r p2m; do
        # Only the recovery file, then a pair with the right sizes but wrong hashes.
        if [[ $suffix == p2m ]]; then
            truncate -s "${LAY_PRODUCTIVE_V90%:*}" "$home/models/$base.p2m" || return 1
        fi
        if run_install "$home" >"$TMP/pair.log" 2>&1; then return 1; fi
        grep -q 'V90' "$TMP/pair.log" && test "$(cat "$home/libexec/lay")" = previous &&
            test ! -e "$home/models/$SIDECAR_NAME" || return 1
    done
}
faults=0
for fault in offline_link destination_collision resource_failure productive_mismatch; do
    if "$fault"; then echo "$fault PASS"; else echo "$fault FAIL" >&2; faults=1; fi
done
test "$faults" = 0

# Substitute only the pins in a private script copy. Neither the installer
# nor its tests need to fetch large optional packages or modify a real profile.
(
    export HOME="$TMP/paired-v90" LAY_L2_OFFLINE=1 LAY_L2_PACKAGE_SOURCE="$FIXTURE"
    export LAY_L2_PACKAGE_BYTES="$FIXTURE_BYTES" LAY_L2_PACKAGE_SHA256="$FIXTURE_SHA256"
    export LAY_L2_MODEL_DIR="$HOME/models" LAY_L11_RECEIPT="$HOME/receipt"
    mkdir -p "$HOME/scripts" "$LAY_L2_MODEL_DIR"
    cp "$ROOT/scripts/"{resolve-l2-package,l2-package-contract}.sh "$HOME/scripts/"
    pin="$FIXTURE_BYTES:$FIXTURE_SHA256"
    printf 'LAY_PRODUCTIVE_V90=%s\nLAY_RECOVERY_V90=%s\nLAY_LEXICAL_V9=%s\n' \
        "$pin" "$pin" "$pin" >>"$HOME/scripts/l2-package-contract.sh"
    model="$LAY_L2_MODEL_DIR/$LAY_PRODUCTIVE_V90_NAME"
    sidecar="${model%.p2m}.p2r"
    cp "$FIXTURE" "$model"
    resolve() { bash "$HOME/scripts/resolve-l2-package.sh" >"$HOME/out" 2>"$HOME/err"; }
    refused() {
        if resolve; then echo "accepted invalid $1" >&2; exit 1; fi
        grep -q 'V90' "$HOME/err"
    }
    refused missing-recovery
    jq -n --arg name "$FIXTURE" --arg sha "${FIXTURE_SHA256^^}" --argjson n "$FIXTURE_BYTES" \
        '{schema:"lay.l11.installed-package.v1",format:"V9",installed_artifact:$name,
          artifact_sha256:$sha,artifact_bytes:$n}' >"$HOME/good"
    cp "$HOME/good" "$LAY_L11_RECEIPT"
    truncate -s "$FIXTURE_BYTES" "$sidecar"
    refused wrong-recovery
    cp "$FIXTURE" "$sidecar"
    resolve
    test "$(cat "$HOME/out")" = "$FIXTURE"
    jq '.artifact_bytes |= tostring' "$HOME/good" >"$LAY_L11_RECEIPT"
    refused string-size
    # A filtering parser would silently skip the first document and accept the second.
    { echo '{}'; cat "$HOME/good"; } >"$LAY_L11_RECEIPT"
    refused multiple-receipts
    # Change only the V9 artifact, leaving the V90 pair intact.
    jq --arg file "$HOME/lexical" '.installed_artifact=$file' "$HOME/good" >"$LAY_L11_RECEIPT"
    truncate -s "$FIXTURE_BYTES" "$HOME/lexical"
    refused changed-lexical
    echo "V90 recovery and V9 identity PASS"
)

echo "== failure on the second diagnostic resource restores earlier files =="
home="$TMP/partial"
mkdir -p "$TMP/wrapper" "$home/libexec/input-access/scripts"
printf 'original' >"$home/libexec/input-access/scripts/setup-input-access.sh"
cat >"$TMP/wrapper/mv" <<'STUB'
#!/usr/bin/env bash
[[ "${!#}" != */input-access/udev/70-lay-input.rules ]] || exit 72
exec /usr/bin/mv "$@"
STUB
chmod +x "$TMP/wrapper/mv"
if PATH="$TMP/wrapper:$PATH" run_install "$home" >"$TMP/injected.log" 2>&1; then exit 1; fi
test "$(cat "$home/libexec/input-access/scripts/setup-input-access.sh")" = original
test ! -e "$home/libexec/lay-input-access"

echo "== the installed updater can identify an interrupted binary promotion =="
home="$TMP/interrupted"
mkdir -p "$home/.local/lib/lay/verify" "$home/.local/lib/lay/bin" "$home/.local/bin"
echo 'raise RuntimeError("legacy verifier")' >"$home/.local/lib/lay/verify/lay_update_runtime.py"
cat >"$TMP/wrapper/mv" <<'STUB'
#!/usr/bin/env bash
[[ "${!#}" != */lay-nanda-wave-eval ]] || exit 73
exec /usr/bin/mv "$@"
STUB
chmod +x "$TMP/wrapper/mv"
cp "$SOURCE_DIR/lay" "$TMP/plain-cli"
printf '#!/bin/sh\necho "lay 1.0.166"\n' >"$SOURCE_DIR/lay"
if PATH="$TMP/wrapper:$PATH" LAY_TEST_STANDARD_INSTALL=1 run_install "$home" >"$TMP/mixed.log" 2>&1; then exit 1; fi
test -s "$home/.local/lib/lay/bin/.next-release-sha256"
test "$(HOME="$home" /usr/bin/python3 -B "$home/.local/lib/lay/verify/lay_update_runtime.py" identify)" = "lay 1.0.166"
mv "$TMP/plain-cli" "$SOURCE_DIR/lay"

echo "== a broken release cannot replace even the first binary =="
cp "$SOURCE_DIR/lay" "$TMP/previous"
printf 'new version\n' >> "$SOURCE_DIR/lay"
mv "$SOURCE_DIR/lay-l11-serve" "$TMP/hold"
if run_install "$HOME_OK" >"$TMP/late.log" 2>&1; then exit 1; fi
cmp "$TMP/previous" "$HOME_OK/libexec/lay"
mv "$TMP/hold" "$SOURCE_DIR/lay-l11-serve"
mv "$SOURCE_DIR/lay-nanda-wave-train" "$TMP/compiler"
cp "$TMP/previous" "$SOURCE_DIR/lay-nanda-wave-train"
if run_install "$HOME_OK" >"$TMP/compile.log" 2>&1; then exit 1; fi
cmp "$TMP/previous" "$HOME_OK/libexec/lay"
mv "$TMP/compiler" "$SOURCE_DIR/lay-nanda-wave-train"
mv "$HOME_OK/bin/lay-ibus-engine" "$TMP/old-link"
mkdir "$HOME_OK/bin/lay-ibus-engine"
if run_install "$HOME_OK" >"$TMP/link.log" 2>&1; then exit 1; fi
cmp "$TMP/previous" "$HOME_OK/libexec/lay"
rmdir "$HOME_OK/bin/lay-ibus-engine"
mv "$TMP/old-link" "$HOME_OK/bin/lay-ibus-engine"
(cd "$HOME_OK/libexec" && test "$(wc -l <.release-sha256)" -eq 10 &&
    sha256sum --check --strict --quiet .release-sha256)

echo "== offline update reuses the verified installed package =="
rm -rf "$HOME_OK/cache"
mv "$FIXTURE" "$TMP/fixture-away"
HOME="$HOME_OK" \
LAY_RELEASE_SOURCE_DIR="$SOURCE_DIR" \
LAY_INSTALL_LIBEXEC_DIR="$HOME_OK/libexec" \
LAY_INSTALL_BIN_DIR="$HOME_OK/bin" \
LAY_L2_MODEL_DIR="$HOME_OK/models" \
LAY_L2_PACKAGE_CACHE_DIR="$HOME_OK/cache" \
LAY_L2_PACKAGE_NAME="$PACKAGE_NAME" \
LAY_EXACT_V13_SIDECAR_NAME="$SIDECAR_NAME" \
LAY_L2_PACKAGE_SOURCE="$HOME_OK/missing/$PACKAGE_NAME" \
LAY_L2_PACKAGE_URL="file://$FIXTURE" \
LAY_L2_PACKAGE_BYTES="$FIXTURE_BYTES" \
LAY_L2_PACKAGE_SHA256="$FIXTURE_SHA256" \
LAY_L2_OFFLINE=1 \
bash "$ROOT/scripts/install-release-binaries.sh" >/dev/null
cmp -s "$TMP/fixture-away" "$HOME_OK/models/$PACKAGE_NAME"
grep -q 'verified exact V13 sidecar fixture' "$HOME_OK/models/$SIDECAR_NAME"
mv "$TMP/fixture-away" "$FIXTURE"

echo "== unavailable package fails before partial binary installation =="
HOME_FAIL="$TMP/home-fail"
if HOME="$HOME_FAIL" \
    LAY_RELEASE_SOURCE_DIR="$SOURCE_DIR" \
    LAY_INSTALL_LIBEXEC_DIR="$HOME_FAIL/libexec" \
    LAY_INSTALL_BIN_DIR="$HOME_FAIL/bin" \
    LAY_L2_MODEL_DIR="$HOME_FAIL/models" \
    LAY_L2_PACKAGE_CACHE_DIR="$HOME_FAIL/cache" \
    LAY_L2_PACKAGE_NAME="$PACKAGE_NAME" \
    LAY_EXACT_V13_SIDECAR_NAME="$SIDECAR_NAME" \
    LAY_L2_PACKAGE_SOURCE="$HOME_FAIL/missing/$PACKAGE_NAME" \
    LAY_L2_PACKAGE_BYTES="$FIXTURE_BYTES" \
    LAY_L2_PACKAGE_SHA256="$FIXTURE_SHA256" \
    LAY_L2_OFFLINE=1 \
    bash "$ROOT/scripts/install-release-binaries.sh" >"$TMP/fail.log" 2>&1; then
    echo "offline install unexpectedly succeeded without the model" >&2
    exit 1
fi
grep -q 'canonical L2 package is not available offline' "$TMP/fail.log"
test ! -e "$HOME_FAIL/libexec/lay"

echo "== corrupt download is rejected before binary installation =="
HOME_BAD="$TMP/home-bad"
printf 'corrupt\n' >"$TMP/corrupt.bin"
if HOME="$HOME_BAD" \
    LAY_RELEASE_SOURCE_DIR="$SOURCE_DIR" \
    LAY_INSTALL_LIBEXEC_DIR="$HOME_BAD/libexec" \
    LAY_INSTALL_BIN_DIR="$HOME_BAD/bin" \
    LAY_L2_MODEL_DIR="$HOME_BAD/models" \
    LAY_L2_PACKAGE_CACHE_DIR="$HOME_BAD/cache" \
    LAY_L2_PACKAGE_NAME="$PACKAGE_NAME" \
    LAY_EXACT_V13_SIDECAR_NAME="$SIDECAR_NAME" \
    LAY_L2_PACKAGE_SOURCE="$HOME_BAD/missing/$PACKAGE_NAME" \
    LAY_L2_PACKAGE_URL="file://$TMP/corrupt.bin" \
    LAY_L2_PACKAGE_BYTES="$FIXTURE_BYTES" \
    LAY_L2_PACKAGE_SHA256="$FIXTURE_SHA256" \
    bash "$ROOT/scripts/install-release-binaries.sh" >"$TMP/bad.log" 2>&1; then
    echo "corrupt canonical L2 download unexpectedly succeeded" >&2
    exit 1
fi
grep -q 'canonical L2 package failed verification' "$TMP/bad.log"
test ! -e "$HOME_BAD/libexec/lay"

python3 -B "$ROOT/tests/test_l2_productive_repair.py"
echo "release installer canonical L2 regressions: PASS"
