//! Test-only editing formats that log the edits they receive.

use std::marker::PhantomData;

use super::{Document, Edit, Value};
use crate::{Format, FormatError, FormatId};

/// The text that [`Logged::open`] rejects with a syntax error that keeps a source.
pub(super) const BAD_TEXT: &str = "bad";

/// The first path segment that [`Log::set`] rejects with a data error that keeps a source.
pub(super) const BAD_KEY: &str = "fail";

/// The name of a [`Logged`] format.
pub(super) trait Name: 'static {
    /// The format's id.
    const NAME: &'static str;
}

/// A format named `N` whose documents log every edit as a line.
pub(super) struct Logged<N>(PhantomData<N>);

/// The format name `first`.
pub(super) struct First;

impl Name for First {
    const NAME: &'static str = "first";
}

/// The format name `second`.
pub(super) struct Second;

impl Name for Second {
    const NAME: &'static str = "second";
}

impl<N: Name> Format for Logged<N> {
    const ID: FormatId = FormatId::new(N::NAME);
}

impl<N: Name> Edit for Logged<N> {
    type Document = Log;

    fn open(text: &str) -> Result<Log, FormatError> {
        if text == BAD_TEXT {
            return Err(FormatError::syntax(Self::ID).with_source(std::fmt::Error));
        }

        Ok(Log {
            format: Self::ID,
            lines: vec![format!("{} {text}", N::NAME)],
        })
    }
}

/// A document that logs the edits it receives.
pub(super) struct Log {
    format: FormatId,
    lines: Vec<String>,
}

impl Document for Log {
    fn set(&mut self, path: &[&str], value: &Value) -> Result<(), FormatError> {
        if path.first() == Some(&BAD_KEY) {
            return Err(FormatError::data(self.format).with_source(std::fmt::Error));
        }

        self.lines.push(format!("set {} {value:?}", path.join(".")));

        Ok(())
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        self.lines.push(format!("remove {}", path.join(".")));

        Ok(true)
    }

    fn finish(self) -> Result<String, FormatError> {
        Ok(self.lines.join("\n"))
    }
}
