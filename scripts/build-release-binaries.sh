#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
if [[ "$#" != 0 ]]; then
  echo "usage: scripts/build-release-binaries.sh" >&2
  exit 2
fi

binary_names="$("$ROOT/scripts/install-release-binaries.sh" --list-source-binaries)"
build_args=(build --release --locked --features research-tools)
while IFS= read -r binary; do
  [[ -n "$binary" ]] || { echo "empty release binary name" >&2; exit 1; }
  build_args+=(--bin "$binary")
done <<<"$binary_names"

state_dir="${XDG_STATE_HOME:-$HOME/.local/state}/lay"
mkdir -p "$state_dir"
build_log="$(mktemp "$state_dir/build-release-XXXXXXXX.log")"
printf '=== сборка устанавливаемых release-бинарников ===\n'
printf 'Первая сборка может занять несколько минут, особенно на ARM.\n'
printf 'Полный журнал: %s\n' "$build_log"

build_pid=""
logger_pid=""
build_fd=""
# The existing guard remains the sole owner of Cargo's process group and its
# termination deadline. This wrapper only forwards cancellation and drains tee.
# shellcheck disable=SC2329 # Called by signal traps.
cancel_build() {
  local status="$1"
  trap '' INT TERM HUP
  if [[ -n "$build_pid" ]]; then
    kill -TERM "$build_pid" 2>/dev/null || true
    wait "$build_pid" 2>/dev/null || true
  fi
  if [[ -n "$build_fd" ]]; then
    exec {build_fd}>&-
  fi
  if [[ -n "$logger_pid" ]]; then
    wait "$logger_pid" 2>/dev/null || true
  fi
  printf 'Сборка прервана (код %s). Журнал: %s\n' "$status" "$build_log" >&2
  exit "$status"
}
trap 'cancel_build 130' INT
trap 'cancel_build 143' TERM
trap 'cancel_build 129' HUP

# Cargo can print a single Compiling line for all ten executables. Use the
# existing reader so a quiet build needs no timer process or polling of rustc.
show_progress() {
  local interval="${LAY_BUILD_PROGRESS_SECONDS:-30}" started=$SECONDS
  local line partial="" status compiling=0
  [[ "$interval" =~ ^[1-9][0-9]{0,3}$ ]] || interval=30
  while true; do
    if IFS= read -r -t "$interval" line; then
      line="$partial$line"
      partial=""
      if [[ "$line" =~ ^[[:space:]]*(Compiling|Checking|Finished|Blocking|Ожидаю|Сборка\ продолжена)([[:space:].]|$) ]]; then
        case "${BASH_REMATCH[1]}" in
          Compiling|Checking) compiling=1 ;;
          *) compiling=0 ;;
        esac
        printf '%s\n' "$line"
      fi
    else
      status=$?
      (( status > 128 )) || return 0
      # On a timeout read may have consumed part of the next diagnostic.
      partial+="$line"
      if (( compiling )); then
        printf 'Сборка Lay продолжается. С начала прошло %d мин %02d с.\n' \
          "$(((SECONDS - started) / 60))" "$(((SECONDS - started) % 60))"
      fi
    fi
  done
}

# Keep the transcript verbatim, including multiline errors. A dedicated build
# launched from a menu needs the same scope as a development build. Keep the
# installer and its long-lived desktop processes outside the compiler scope.
lock_wait="${LAY_RELEASE_LOCK_WAIT_SECONDS:-900}"
build_command=("$ROOT/scripts/cargo-guard.sh")
if [[ "${LAY_RESOURCE_PROFILE:-}" == dedicated-20cpu &&
      ( "${LAY_RESOURCE_GUARD_ACTIVE:-0}" != 1 || "${LAY_RESOURCE_LEASE_HELD:-0}" != 1 ) ]]; then
  # The outer guard acquires the lease on this route. Cargo then inherits
  # its admission and never starts a second wait.
  build_command=("$ROOT/scripts/lay-resource-guard.sh" --wait-for-lock "$lock_wait"
                 -- "${build_command[@]}")
fi
exec {build_fd}> >(tee "$build_log" | show_progress)
logger_pid=$!
LAY_CARGO_LOCK_WAIT_SECONDS="$lock_wait" \
CARGO_TERM_COLOR=never "${build_command[@]}" "${build_args[@]}" >&"$build_fd" 2>&1 &
build_pid=$!
set +e
wait "$build_pid"
build_status=$?
build_pid=""
exec {build_fd}>&-
build_fd=""
wait "$logger_pid"
logger_status=$?
logger_pid=""
set -e
trap - INT TERM HUP
if (( build_status != 0 )); then
  cat "$build_log" >&2 || true
  printf 'Сборка не завершена (код %s). Журнал: %s\n' \
    "$build_status" "$build_log" >&2
  exit "$build_status"
fi
if (( logger_status != 0 )); then
  printf 'Не удалось сохранить журнал сборки: %s\n' "$build_log" >&2
  exit "$logger_status"
fi
warning_count="$(awk '
  /^warning(:|\[)/ && !/^warning: .* generated [0-9]+ warnings?/ { count++ }
  END { print count + 0 }
' "$build_log")"
printf 'Предупреждений компилятора: %s. Подробности в журнале.\n' "$warning_count"
printf '✓ release-сборка завершена. Журнал: %s\n' "$build_log"
