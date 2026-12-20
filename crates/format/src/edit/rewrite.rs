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
/// to it, and encodes it with [`Pretty<F>`].
///
/// It keeps every key of the document but loses comments and layout, and takes the key order
/// and style `Pretty<F>` writes. A format with a pretty form opts in to
/// [`Edit`](super::Edit) with it as its document. `Pretty<F>` encodes only the crate's formats
/// with a pretty form (`Json`, `SonicJson`, `Ron`, `Toml` and `Yaml`).
///
/// Its `Debug` prints the format, never the document.
pub struct Rewrite<F> {
    tree: Value,
    format: PhantomData<fn() -> F>,
}

impl<F: Decode<Value>> Rewrite<F> {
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
        })
    }
}

impl<F> Document for Rewrite<F>
where
    F: Decode<Value>,
    Pretty<F>: Encode<Value>,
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
        let bytes = Pretty::<F>::encode(&self.tree).map_err(|error| {
            let error = error.without_source();

            match error.reason() {
                Some(_) => error,
                None => error.with_reason(WRITER_FAILED),
            }
        })?;

        String::from_utf8(bytes).map_err(|_| FormatError::data(F::ID).with_reason(NOT_TEXT))
    }
}

impl<F: Format> fmt::Debug for Rewrite<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rewrite")
            .field("format", &F::ID)
            .finish_non_exhaustive()
    }
}

#[cfg(all(test, feature = "json"))]
mod tests;
