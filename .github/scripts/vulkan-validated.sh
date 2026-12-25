#!/usr/bin/env bash
# Runs a program that logs through env_logger with the Vulkan validation layers on, and
# fails on any error logged, or if the layers never loaded or Vulkan was not the backend used.
#
#   vulkan-validated.sh <command> [args...]
set -euo pipefail

log=$(mktemp)
trap 'rm -f "$log"' EXIT

fail() {
  echo "::error::$1"
  exit 1
}

# The layer announces itself at info level, which wgpu-hal logs as debug.
export RUST_LOG=info,wgpu_hal::vulkan::instance=debug RUST_LOG_STYLE=never
export WGPU_VALIDATION=1 WGPU_DEBUG=1

"$@" 2>&1 | tee "$log" || fail "$1 failed"

grep -q 'Khronos Validation Layer Active' "$log" || fail "the Vulkan validation layers did not load"
grep -q 'GPU adapter: .* / Vulkan\]' "$log" || fail "the renderer did not run on Vulkan"
! grep -qE '^\[[^]]* ERROR ' "$log" || fail "errors were logged, see above"
