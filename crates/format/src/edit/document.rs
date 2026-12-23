//! The per-format editor: a format that opens its own text as a document to edit.

use super::Value;
use crate::{Format, FormatError};

/// A format that writes edits back into a document of its own.
///
/// Opt-in: a format that does not implement it cannot be edited, and a set containing it is not
/// an [`EditSet`](super::EditSet). The editors that keep comments and layout implement it for
/// their formats; a format with a pretty form and no such editor can use
/// [`Rewrite`](super::Rewrite), which rewrites the whole document:
///
/// ```
/// # #[cfg(feature = "json")]
/// # fn main() -> Result<(), upwell_format::FormatError> {
/// use upwell_format::Json;
/// use upwell_format::edit::{Document, Rewrite, Value};
///
/// let mut document = Rewrite::<Json>::open(r#"{"port": 80}"#)?;
///
/// document.set(&["port"], &Value::Int(8080))?;
///
/// assert_eq!(document.finish()?, "{\n  \"port\": 8080\n}");
/// # Ok(())
/// # }
/// # #[cfg(not(feature = "json"))]
/// # fn main() {}
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot edit its documents",
    note = "implement `upwell_format::edit::Edit` for it; `type Document = Rewrite<Self>` rewrites whole documents in the format's pretty form"
)]
pub trait Edit: Format {
    /// A document of this format, open for editing.
    type Document: Document;

    /// Opens `text` for editing. An empty text is a new, empty document.
    ///
    /// # Errors
    ///
    /// Returns a [`FormatError`] of kind `Syntax` when `text` is not well formed in the format,
    /// and of kind `Data` when it is but the editor cannot edit it, with no source.
    fn open(text: &str) -> Result<Self::Document, FormatError>;
}

/// A document open for editing.
///
/// Paths are key segments from the root, and never empty: the root itself is not replaced.
/// Every segment but the last names a map, or a map to create.
pub trait Document {
    /// Sets the node at `path` to `value`, creating missing maps.
    ///
    /// # Errors
    ///
    /// Returns a [`FormatError`] of kind `Data`, with the path and a fixed reason, when a parent
    /// of the key is not a map, when `path` is empty, or when the format cannot hold `value`. The
    /// crate's editors also refuse an edit nested deeper than one of the crate's own formats
    /// reads, or for TOML deeper than 80 levels, the path included; the depth of a format outside
    /// the crate is not checked. An editor also refuses a
    /// path it cannot edit without doubt, such as one through or onto a key that occurs more
    /// than once in its map; its own docs list them.
    fn set(&mut self, path: &[&str], value: &Value) -> Result<(), FormatError>;

    /// Removes the node at `path`. `false` when it was absent.
    ///
    /// # Errors
    ///
    /// Returns a [`FormatError`] of kind `Data`, with the path and a fixed reason, when the
    /// document cannot remove the node, for example because a key on the path occurs more than
    /// once in its map.
    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError>;

    /// The edited text.
    ///
    /// # Errors
    ///
    /// Returns a [`FormatError`] with no source when the document cannot be written.
    fn finish(self) -> Result<String, FormatError>;
}
