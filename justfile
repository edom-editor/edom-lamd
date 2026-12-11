# Run inside edom's dev shell: `nix develop ../edom -c just <recipe>`, with edom checked
# out beside this repository and patched in (`scripts/dist.sh PATH-TO-THIS-REPOSITORY
# patch` in that checkout; README, "Requires").

default: check

check: fmt-check lint test

# The package's tests: edom's core and its real Racket runtime, the package loaded with
# use-package in a sandbox, and a fake `just`.
test:
    cargo nextest run --no-fail-fast

lint:
    cargo clippy --all-targets -- -D warnings

fmt:
    cargo fmt

fmt-check:
    cargo fmt -- --check
