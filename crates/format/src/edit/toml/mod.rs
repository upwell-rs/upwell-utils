//! The TOML editor. It finds the lines of every table header and key-value entry with
//! `toml_edit`'s parser, and makes each edit a change of only the lines it names: a value
//! replaced in place, lines deleted, or new lines, rendered by `toml_edit`, inserted between the
//! others. The rest of the text is never written again, so it keeps its order and place. A map
//! set onto a table merges into it key by key, as a sequence of such changes.

mod document;
mod entries;
mod inline;
mod layout;
mod merge;
mod place;
mod remove;
mod render;
mod replace;
mod set;
mod splice;
mod statement;
mod verify;

pub use document::TomlDocument;

#[cfg(test)]
mod tests;
