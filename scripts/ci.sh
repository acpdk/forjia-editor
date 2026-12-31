#!/usr/bin/env sh
# The checks of each CI level. Usage: sh scripts/ci.sh fast|native|crates
set -eu
cd "$(dirname "$0")/.."

case "${1:-}" in
fast)
    python3 scripts/test_checks.py
    python3 scripts/check_repository.py
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked --document-private-items
    # The ignored test draws the window, for which lavapipe is enough.
    cargo test --workspace --locked -- --include-ignored
    ;;
native)
    # What needs no graphics driver, on the system that runs it, and the program as people get it.
    cargo test --workspace --locked
    cargo build --release --locked
    ;;
crates)
    # Needs cargo-deny and cargo-machete, and the network for the list of vulnerabilities.
    cargo deny --locked check
    cargo machete
    ;;
*)
    echo "usage: sh scripts/ci.sh fast|native|crates" >&2
    exit 2
    ;;
esac
