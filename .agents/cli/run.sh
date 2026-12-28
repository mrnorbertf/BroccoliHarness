#!/bin/sh
# Select one implementation before dispatch. Never replay an operation on failure.
set -eu
binary=./target/broccoli-cli/release/broccoli
command=$1
shift
if [ "${BROCCOLI_USE_JS:-}" != 1 ]; then
    if ! command -v cargo >/dev/null 2>&1; then
        cargo_bin=${CARGO_HOME:-${HOME:-}/.cargo}/bin
        if [ -x "$cargo_bin/cargo" ]; then export PATH="$cargo_bin:$PATH"; fi
    fi
    fresh=1
    for input in .agents/cli/Cargo.* .agents/cli/src/*.rs .agents/cli/src/*/*.rs .agents/cli/src/*/*/*.rs .agents/design.yaml .agents/modules.yaml .agents/scripts/test-results.mjs; do
        if [ "$input" -nt "$binary" ]; then fresh=0; break; fi
    done
    if [ ! -x "$binary" ] || [ "$fresh" != 1 ]; then
        if [ ! -f .agents/cli/Cargo.toml ] || ! command -v cargo >/dev/null 2>&1; then
            echo "Rust CLI unavailable. Install Cargo and run pnpm native:build from the project root, or set BROCCOLI_USE_JS=1." >&2
            exit 1
        fi
        cargo build --quiet --release --locked --manifest-path .agents/cli/Cargo.toml --target-dir target/broccoli-cli
    fi
    exec "$binary" "$command" "$@"
fi
if [ -n "${BROCCOLI_NATIVE_ONLY:-}" ]; then
    echo "BROCCOLI_USE_JS conflicts with BROCCOLI_NATIVE_ONLY." >&2
    exit 1
fi
case "$command" in
    generator) file=scripts/broccoli.mjs ;;
    pack:cli) file=scripts/pack-cli.mjs ;;
    feedback)
        file=.agents/scripts/feedback.mjs
        if [ -f scripts/feedback.mjs ] && [ -f templates/files.txt ]; then file=scripts/feedback.mjs; fi ;;
    dashboard-local) file=.agents/scripts/dashboard.mjs ;;
    skills:check) file=.agents/scripts/skills.mjs ;;
    roles:check) file=.agents/scripts/roles.mjs ;;
    workflow|roadmap|plan|profile|artifacts|preflight|extension-cli|role-updates|skill-updates|check-runner)
        file=.agents/scripts/$command.mjs ;;
    *) echo "Unknown command" >&2; exit 1 ;;
esac
exec node "$file" "$@"
