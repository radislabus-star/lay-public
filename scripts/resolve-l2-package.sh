#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=l2-package-contract.sh
source "$ROOT/scripts/l2-package-contract.sh"

mode=verify
installer_rollback=false
install_command=()
case "${1-}" in
    --plan-installed-v90) mode=plan; shift ;;
    --verify-restored-v90) mode=restored; shift ;;
    --repair-installed-v90)
        mode=repair
        shift
        if [[ ${1-} == --installer-rollback ]]; then
            installer_rollback=true
            shift
            (( $# )) || exit 2
        fi
        install_command=("$@")
        set -- ;;
esac
if (( $# )); then
    echo "usage: resolve-l2-package.sh [--plan-installed-v90 | --verify-restored-v90 | --repair-installed-v90 [--installer-rollback] [installer...]]" >&2
    exit 2
fi
repair_pending=false

PACKAGE_NAME="${LAY_L2_PACKAGE_NAME:-$LAY_CANONICAL_L2_PACKAGE_NAME}"
EXPECTED_BYTES="${LAY_L2_PACKAGE_BYTES:-$LAY_CANONICAL_L2_PACKAGE_BYTES}"
EXPECTED_SHA256="${LAY_L2_PACKAGE_SHA256:-$LAY_CANONICAL_L2_PACKAGE_SHA256}"
PACKAGE_URL="${LAY_L2_PACKAGE_URL:-$LAY_CANONICAL_L2_PACKAGE_URL}"
PACKAGE_SOURCE="${LAY_L2_PACKAGE_SOURCE:-$ROOT/data/l2/$PACKAGE_NAME}"
PACKAGE_DIR="${LAY_L2_MODEL_DIR:-$HOME/.local/share/lay/nanda_wave/l2}"
CACHE_DIR="${LAY_L2_PACKAGE_CACHE_DIR:-$HOME/.cache/lay/models}"
CACHE_PATH="$CACHE_DIR/$PACKAGE_NAME"
INSTALLED_PATH="$PACKAGE_DIR/$PACKAGE_NAME"

package_matches_contract() {
    local path="$1"
    local actual_bytes actual_sha256
    [[ -f "$path" ]] || return 1
    actual_bytes="$(stat -Lc %s -- "$path")"
    [[ "$actual_bytes" == "${2:-$EXPECTED_BYTES}" ]] || return 1
    actual_sha256="$(sha256sum -- "$path" | awk '{print $1}')"
    [[ "$actual_sha256" == "${3:-$EXPECTED_SHA256}" ]]
}

describe_mismatch() {
    local path="$1"
    local actual_bytes actual_sha256
    actual_bytes="$(stat -Lc %s -- "$path" 2>/dev/null || printf 'unreadable')"
    actual_sha256="$(sha256sum -- "$path" 2>/dev/null | awk '{print $1}')"
    printf 'canonical L2 package failed verification: %s\n' "$path" >&2
    printf 'expected bytes=%s sha256=%s\n' "$EXPECTED_BYTES" "$EXPECTED_SHA256" >&2
    printf 'actual   bytes=%s sha256=%s\n' "$actual_bytes" "${actual_sha256:-unreadable}" >&2
}

verify_optional_generation() {
    local model="${LAY_L2_PRODUCTIVE_V1_PACKAGE-$PACKAGE_DIR/$LAY_PRODUCTIVE_V90_NAME}"
    local recovery="${model%.p2m}.p2r" receipt artifact
    # Separately named research packages have their own admission contract.
    [[ "${model##*/}" == "$LAY_PRODUCTIVE_V90_NAME" ]] || return 0
    if [[ ! -v LAY_L2_PRODUCTIVE_V1_PACKAGE && ! -e "$model" && ! -L "$model" &&
          ! -e "$recovery" && ! -L "$recovery" ]]; then
        if [[ $mode == restored ]] || (( ${#install_command[@]} )); then
            echo "Lay: комплект V90 исчез во время сборки. Повторите обновление." >&2
            return 1
        fi
        return 0
    fi
    if ! package_matches_contract "$model" "${LAY_PRODUCTIVE_V90%:*}" "${LAY_PRODUCTIVE_V90#*:}" ||
       ! package_matches_contract "$recovery" "${LAY_RECOVERY_V90%:*}" "${LAY_RECOVERY_V90#*:}"; then
        if [[ ($mode == plan || $mode == repair) && ! -v LAY_L2_PRODUCTIVE_V1_PACKAGE && ! -v LAY_L2_MODEL_DIR ]]; then
            repair_pending=true
        else
            printf 'Lay: восстановите оба файла модели V90 из одного проверенного комплекта: %s, %s.\n' \
                "$model" "$recovery" >&2
            return 1
        fi
    fi
    # Only check identity here. Runtime admission and proof validation stay in L1.1.
    receipt="${LAY_L11_RECEIPT-${LAY_L11_MODEL_DIR-$HOME/.local/share/lay/nanda_wave/l1.1}/active.installed.json}"
    if [[ ! -v LAY_L11_RECEIPT && ! -e "$receipt" && ! -L "$receipt" ]]; then
        # A V13-only installation need not have an L1.1 directory at all.
        if { ! "$repair_pending" && [[ $mode != restored ]]; } ||
           [[ ! -v LAY_L11_MODEL_DIR && ! -e "${receipt%/*}" && ! -L "${receipt%/*}" ]]; then
            return 0
        fi
    fi
    if [[ ! -f "$receipt" ]] ||
       ! artifact="$(jq -ser --argjson bytes "${LAY_LEXICAL_V9%:*}" --arg sha "${LAY_LEXICAL_V9#*:}" '
           select(length == 1) | .[0] |
           select(.schema == "lay.l11.installed-package.v1" and (.format | startswith("V9"))
                  and .artifact_bytes == $bytes and (.artifact_sha256 | ascii_downcase) == $sha)
           | .installed_artifact | select(startswith("/"))' -- "$receipt")" ||
       ! package_matches_contract "$artifact" "${LAY_LEXICAL_V9%:*}" "${LAY_LEXICAL_V9#*:}"; then
        printf 'Lay: для модели V90 проверьте пакет L1.1 V9 и его запись %s.\n' "$receipt" >&2
        return 1
    fi
    if "$repair_pending"; then
        # A binding present at preflight must remain present through activation.
        export LAY_L11_RECEIPT="$receipt"
    fi
}

finish_resolution() {
    # No replacement until the lexical binding and the base package have passed.
    if "$repair_pending"; then
        if [[ $mode == plan ]]; then
            python3 -B "$ROOT/scripts/compat/lay_l2_repair.py" --check \
                "$LAY_PRODUCTIVE_V90_NAME" "$LAY_PRODUCTIVE_V90" "$LAY_RECOVERY_V90" >&2
            echo "Lay: комплект V90 будет восстановлен после сборки." >&2
            printf '%s\n' "$1"
            exit 76
        fi
        echo "Lay: восстанавливаю оба файла V90 из текущего выпуска." >&2
        local pair=("$LAY_PRODUCTIVE_V90_NAME" "$LAY_PRODUCTIVE_V90" "$LAY_RECOVERY_V90")
        if "$installer_rollback"; then
            "${install_command[@]}" --repair-v90 "${pair[@]}" >&2
        else
            python3 -B "$ROOT/scripts/compat/lay_l2_repair.py" "${pair[@]}" "${install_command[@]}" >&2
        fi
        echo "✓ Lay: оба файла V90 проверены после замены." >&2
    elif (( ${#install_command[@]} )); then
        "${install_command[@]}" >&2
    fi
    printf '%s\n' "$1"
}

verify_optional_generation
for candidate in "$PACKAGE_SOURCE" "$INSTALLED_PATH" "$CACHE_PATH"; do
    if package_matches_contract "$candidate"; then
        printf 'canonical L2 package verified: %s\n' "$candidate" >&2
        finish_resolution "$candidate"
        exit 0
    fi
done

if [[ -n "${LAY_L2_PACKAGE_SOURCE:-}" && -f "$PACKAGE_SOURCE" ]]; then
    describe_mismatch "$PACKAGE_SOURCE"
    exit 1
fi

if [[ "${LAY_L2_OFFLINE:-0}" == "1" ]]; then
    printf 'canonical L2 package is not available offline: %s\n' "$PACKAGE_NAME" >&2
    printf 'expected a verified copy in %s, %s, or %s\n' \
        "$PACKAGE_SOURCE" "$INSTALLED_PATH" "$CACHE_PATH" >&2
    exit 1
fi

mkdir -p "$CACHE_DIR"
temporary="$CACHE_DIR/.${PACKAGE_NAME}.part.$$"
trap 'rm -f "$temporary"' EXIT

printf 'downloading canonical L2 package (%s bytes)...\n' "$EXPECTED_BYTES" >&2
case "$PACKAGE_URL" in
    file://*)
        cp -- "${PACKAGE_URL#file://}" "$temporary"
        ;;
    https://*)
        if command -v curl >/dev/null 2>&1; then
            curl --proto '=https' --tlsv1.2 --fail --location --show-error \
                --progress-bar --retry 5 --retry-delay 2 \
                "$PACKAGE_URL" --output "$temporary"
        elif command -v wget >/dev/null 2>&1; then
            wget --https-only --output-document="$temporary" "$PACKAGE_URL"
        else
            echo "cannot download canonical L2 package: install curl or wget" >&2
            exit 1
        fi
        ;;
    *)
        printf 'canonical L2 package URL must use HTTPS: %s\n' "$PACKAGE_URL" >&2
        exit 1
        ;;
esac

if ! package_matches_contract "$temporary"; then
    describe_mismatch "$temporary"
    exit 1
fi

mv -f "$temporary" "$CACHE_PATH"
trap - EXIT
printf 'canonical L2 package downloaded and verified: %s\n' "$CACHE_PATH" >&2
finish_resolution "$CACHE_PATH"
