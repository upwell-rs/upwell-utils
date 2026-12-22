//! `JsonDocument`: the editor of the JSON family (`Json`, `SonicJson` and `Json5`), through
//! `jsonc-parser`, which keeps comments and layout.

mod dialect;
mod document;
mod names;
#[cfg(test)]
mod tests;

pub use document::JsonDocument;
