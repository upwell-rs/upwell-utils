default:
    @just --list

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

# Clippy with every feature, warnings denied (the `cargo lint` alias CI runs).
clippy:
    cargo lint

build:
    cargo build --workspace --all-targets --all-features --locked

check: fmt-check clippy build bench-build deny
    cargo check --workspace --all-targets --no-default-features --locked
    just docs

deny:
    cargo deny check

docs:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked

# Builds every bench without running it (CI does the same and never gates on timings).
bench-build:
    cargo bench --no-run --workspace --all-features --locked

# Runs the upwell-format benches (Divan); see crates/format/benches/README.md.
bench:
    cargo bench -p upwell-format --all-features

test: test-unit test-doc

test-unit:
    cargo nextest run --workspace --all-features --locked --profile ci

test-doc:
    cargo test --doc --workspace --all-features --locked

test-config:
    cargo nextest show-config version --profile ci
    cargo nextest show-config test-groups --workspace --all-features --locked --profile ci

# upwell-format with no features, each feature alone, the json,float_roundtrip pair, and all of them (the CI matrix).
format-features:
    cargo test -p upwell-format --no-default-features --locked
    for feature in serde json toml yaml postcard json5 ron sonic-rs form cbor msgpack xml edit float_roundtrip json,float_roundtrip full; do \
        cargo test -p upwell-format --no-default-features --features "$feature" --locked || exit 1; \
    done
    cargo test -p upwell-format --all-features --locked

msrv:
    cargo +1.85.0 check -p upwell-secret -p upwell-live --all-targets --all-features --locked
    cargo +1.88.0 check -p upwell-format --all-targets --all-features --locked

# Once per clone: installs a post-checkout hook in the shared hooks directory that runs
# scripts/worktree-setup.sh for every new worktree, and sets up this checkout.
setup:
    scripts/install-hook.sh
    scripts/worktree-setup.sh
