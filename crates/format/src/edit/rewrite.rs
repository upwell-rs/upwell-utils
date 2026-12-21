//! [`Rewrite`]: the whole-document editor of a format with no layout-keeping one.

use std::fmt;
use std::marker::PhantomData;

use super::check::{check_at, not_a_map, root_replaced};
use super::{Document, Value, tree};
use crate::{Decode, Encode, Format, FormatError, Pretty};

/// The reason for a writer whose output is not UTF-8 text.
const NOT_TEXT: &str = "the format's writer did not write UTF-8 text";

/// The reason for a writer that failed without one of its own.
const WRITER_FAILED: &str = "the format's writer failed";

/// A document rewritten whole: it decodes the text with `F` into a [`Value`], applies the edits
/// to it, and encodes it with the writer `W`.
///
/// `W` is the writer, [`Pretty<F>`] by default. The document keeps every key but loses comments
/// and layout, and takes the key order and style `W` writes. A format with a pretty form opts in
/// to [`Edit`](super::Edit) with it as its document. `Pretty<F>` encodes only the crate's
/// formats with a pretty form (`Json`, `SonicJson`, `Ron`, `Toml` and `Yaml`), so a format
/// outside the crate names its own writer, for example its compact form, or
/// `Rewrite<Self, Self>` when the format encodes [`Value`] itself.
///
/// Its `Debug` prints the format, never the document.
pub struct Rewrite<F, W = Pretty<F>> {
    tree: Value,
    format: PhantomData<fn() -> F>,
    writer: PhantomData<fn() -> W>,
}

impl<F: Decode<Value>, W> Rewrite<F, W> {
    /// Opens `text` by decoding it with `F`. A text that is empty or only whitespace is a new,
    /// empty document.
    ///
    /// # Errors
    ///
    /// Returns `F`'s decode error without its source when `text` does not decode.
    pub fn open(text: &str) -> Result<Self, FormatError> {
        let tree = if text.trim().is_empty() {
            Value::Map(Vec::new())
        } else {
            F::decode(text.as_bytes()).map_err(FormatError::without_source)?
        };

        Ok(Self {
            tree,
            format: PhantomData,
            writer: PhantomData,
        })
    }
}

impl<F, W> Document for Rewrite<F, W>
where
    F: Decode<Value>,
    W: Encode<Value>,
{
    fn set(&mut self, path: &[&str], value: &Value) -> Result<(), FormatError> {
        if path.is_empty() {
            return Err(root_replaced(F::ID));
        }

        check_at(F::ID, F::LIMITS, path, value)?;

        tree::set(&mut self.tree, path, value.clone()).map_err(|_| not_a_map(F::ID, path))
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        if path.is_empty() {
            return Err(root_replaced(F::ID));
        }

        Ok(tree::remove(&mut self.tree, path))
    }

    fn finish(self) -> Result<String, FormatError> {
        let bytes = W::encode(&self.tree).map_err(|error| {
            let error = error.without_source();

            match error.reason() {
                Some(_) => error,
                None => error.with_reason(WRITER_FAILED),
            }
        })?;

        String::from_utf8(bytes).map_err(|_| FormatError::data(F::ID).with_reason(NOT_TEXT))
    }
}

impl<F: Format, W> fmt::Debug for Rewrite<F, W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rewrite")
            .field("format", &F::ID)
            .finish_non_exhaustive()
    }
}

#[cfg(all(test, feature = "json"))]
mod tests;
