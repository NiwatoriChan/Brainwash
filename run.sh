#!/usr/bin/env bash
# run.sh - Fast launcher for Brainwash on NixOS / Linux
# Usage:
#   ./run.sh [args...]           Run release binary (builds it once if missing)
#   ./run.sh --build [args...]   Rebuild release binary and run
#   ./run.sh --dev [args...]     Run debug build via cargo run
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "${SCRIPT_DIR}"

MODE="release"
PASS_ARGS=()
for arg in "$@"; do
    case "$arg" in
        --dev)
            MODE="dev"
            ;;
        --build)
            MODE="build"
            ;;
        *)
            PASS_ARGS+=("$arg")
            ;;
    esac
done

RELEASE_BIN="${SCRIPT_DIR}/target/release/brainwash"

run_in_env() {
    if [[ -n "${IN_NIX_SHELL:-}" ]] || { command -v cargo >/dev/null 2>&1 && [[ -n "${LD_LIBRARY_PATH:-}" ]]; }; then
        "$@"
    else
        nix-shell --run "$(printf '%q ' "$@")"
    fi
}

if [[ "${MODE}" == "dev" ]]; then
    run_in_env cargo run -p mybrain-app --bin brainwash -- "${PASS_ARGS[@]}"
else
    if [[ "${MODE}" == "build" ]] || [[ ! -x "${RELEASE_BIN}" ]]; then
        run_in_env cargo build --release -p mybrain-app --bin brainwash
    fi
    run_in_env "${RELEASE_BIN}" "${PASS_ARGS[@]}"
fi
