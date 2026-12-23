//! The YAML editor, [`YamlDocument`]: a hand-checked use of `yaml-edit`, whose syntax tree keeps
//! comments, key order and layout.
//!
//! `read` reads a text as the format reads it, within the limit `budget` sets. The editor finds a path's entries in that tree and
//! edits the entry of the syntax tree at the same place, then checks the text it wrote against it.

mod anchors;
mod budget;
mod comments;
mod document;
mod read;
#[cfg(test)]
mod tests;

pub use document::YamlDocument;
