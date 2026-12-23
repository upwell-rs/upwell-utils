//! Editing a document of a format in place: the per-format editor, the recorded edits replayed
//! onto it, the static edit sets that dispatch to it, and the whole-document rewrite.
//!
//! An edit writes a [`Value`], which any `Serialize` value becomes through [`to_value`]. A format
//! that [`Edit`]s opens its own text as a [`Document`], sets and removes nodes by key path, and
//! writes the text back. The layout-keeping editors keep comments and layout; [`Rewrite`]
//! rewrites the whole document in the format's pretty form.
//!
//! Every error an editor returns is a [`FormatError`](crate::FormatError) with the key path, a
//! fixed reason and no [`source`](std::error::Error::source), so it never quotes the document.

mod check;
mod document;
mod edits;
#[cfg(any(feature = "json", feature = "json5", feature = "sonic-rs"))]
mod jsonc;
mod rewrite;
#[cfg(feature = "ron")]
mod ron;
mod set;
#[cfg(test)]
mod testing;
#[cfg(feature = "toml")]
mod toml;
mod tree;
mod value;
#[cfg(feature = "yaml")]
mod yaml;

pub use document::{Document, Edit};
pub use edits::Edits;
#[cfg(any(feature = "json", feature = "json5", feature = "sonic-rs"))]
pub use jsonc::JsonDocument;
pub use rewrite::Rewrite;
#[cfg(feature = "ron")]
pub use ron::RonDocument;
pub use set::EditSet;
#[cfg(feature = "toml")]
pub use toml::TomlDocument;
pub use value::{Value, to_value};
#[cfg(feature = "yaml")]
pub use yaml::YamlDocument;

/// The layout-keeping editors' parsers are dependencies of the `edit` feature, used only when
/// their format's feature is on too.
use jsonc_parser as _;
use toml_edit as _;
use yaml_edit as _;
