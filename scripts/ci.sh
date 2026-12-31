#!/usr/bin/env sh
# The checks of each CI level. Usage: sh scripts/ci.sh fast|full|mutants|native|crates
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
full)
    # An optimized build has other times and other arithmetic.
    cargo test --workspace --release --locked -- --include-ignored
    # A mistake put on purpose in a line that changed has to make a test fail.
    changes=target/changes.diff
    new=$(git ls-files --others --exclude-standard '*.rs')
    if [ -n "$new" ]; then
        echo "git does not know these files yet, so add them first: $new" >&2
        exit 1
    fi
    since=${SINCE:-$(git merge-base origin/main HEAD)}
    git diff --text --no-renames "$since" > "$changes"
    if grep -aqE '^\+\+\+ b/.*\.rs' "$changes"; then
        cargo mutants --in-diff "$changes" -- --locked
    fi
    ;;
mutants)
    # The same mistakes in every line of the files of `.cargo/mutants.toml`.
    cargo mutants -- --locked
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
    echo "usage: sh scripts/ci.sh fast|full|mutants|native|crates" >&2
    exit 2
    ;;
esac
