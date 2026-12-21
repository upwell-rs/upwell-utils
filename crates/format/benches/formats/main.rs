//! Per-format decode and encode benches, each next to the same call made directly on the crate
//! the format wraps. See `benches/README.md`.
//!
//! Every format sits behind its own feature, so the bench builds with any feature set.

#[macro_use]
mod macros;

mod codecs;
mod docs;
mod families;
mod pretty;

fn main() {
    divan::main();
}
