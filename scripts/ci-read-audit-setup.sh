#!/bin/bash
# Run in each CI job which executes nextest binaries, after checkout/projection.
set -euo pipefail
: "${RUNNER_TEMP:?}" "${GITHUB_ENV:?}" "${GITHUB_WORKSPACE:?}"
if [ "$(id -u)" = 0 ]; then
    apt-get update
    apt-get install -y strace
else
    sudo apt-get update
    sudo apt-get install -y strace
fi
strace -V | head -1
python3 "$GITHUB_WORKSPACE/scripts/ci_read_audit.py" strace-selftest
test -s "$RUNNER_TEMP/ken-read-tree"
test -s "$RUNNER_TEMP/ken-read-full-metadata.json"
home=$(mktemp -d "$RUNNER_TEMP/ken-read-audit.XXXXXXXX")
mkdir -p "$home/trace" "$home/evidence"
cargo metadata --locked --offline --no-deps --format-version 1 > "$home/metadata.json"
{
    printf 'KEN_READ_AUDIT_TREE=%s/ken-read-tree\n' "$RUNNER_TEMP"
    printf 'KEN_READ_AUDIT_FULL_METADATA=%s/ken-read-full-metadata.json\n' "$RUNNER_TEMP"
    printf 'KEN_READ_AUDIT_HOME=%s\n' "$home"
    printf 'KEN_READ_AUDIT_DIR=%s/trace\n' "$home"
    # Keep the exact proxy entry point as well as its realpath. Matching
    # realpath of every observed executable would confuse rustc with cargo
    # on installations where both proxies are symlinks to rustup.
    printf 'KEN_READ_AUDIT_CARGO<<KEN_CARGO_PATHS\n'
    cargo_proxy=$(command -v cargo)
    printf '%s\n' "$cargo_proxy"
    realpath -- "$cargo_proxy"
    realpath -- "$(rustup which cargo)"
    printf 'KEN_CARGO_PATHS\n'
    printf 'KEN_READ_AUDIT_RUSTC<<KEN_RUSTC_PATHS\n'
    command -v rustc
    realpath -- "$(rustup which rustc)"
    printf 'KEN_RUSTC_PATHS\n'
    printf 'CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER=%s/scripts/ci-read-audit-run\n' "$GITHUB_WORKSPACE"
} >> "$GITHUB_ENV"
