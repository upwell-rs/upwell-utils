//! The error every format reports.

use std::error::Error;
use std::fmt;

use crate::FormatId;

/// How an encode or decode failed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum FormatErrorKind {
    /// The input is not well formed in the format.
    Syntax,
    /// The input is well formed but does not describe the requested type, or a value cannot be
    /// represented in the format.
    Data,
    /// No format claims the request, or the format cannot handle it.
    Unsupported,
    /// Any other failure.
    Other,
}

impl fmt::Display for FormatErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Syntax => "syntax error",
            Self::Data => "data error",
            Self::Unsupported => "unsupported",
            Self::Other => "error",
        })
    }
}

/// Where in the input an error was found, counted from 1.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Location {
    /// The line, from 1.
    pub line: usize,
    /// The column, from 1.
    pub column: usize,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}, column {}", self.line, self.column)
    }
}

/// A failed encode or decode: the format, what kind of failure, where, and the parser's own error.
///
/// `Display` and `Debug` print the format, the kind and the location, never the payload, so the
/// error is safe to log. [`source`](Error::source) returns the parser's error, which may quote
/// the input: do not log it where the input is secret.
///
/// The error carries no status code. A protocol maps it to its own.
#[must_use]
pub struct FormatError {
    format: FormatId,
    kind: FormatErrorKind,
    location: Option<Location>,
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl FormatError {
    fn new(format: FormatId, kind: FormatErrorKind) -> Self {
        Self {
            format,
            kind,
            location: None,
            source: None,
        }
    }

    /// The input is not well formed in `format`.
    pub fn syntax(format: FormatId) -> Self {
        Self::new(format, FormatErrorKind::Syntax)
    }

    /// The input is well formed in `format` but does not describe the requested type, or the
    /// value cannot be represented.
    pub fn data(format: FormatId) -> Self {
        Self::new(format, FormatErrorKind::Data)
    }

    /// `format` cannot handle the request, or no format claims it.
    pub fn unsupported(format: FormatId) -> Self {
        Self::new(format, FormatErrorKind::Unsupported)
    }

    /// Any other failure in `format`.
    pub fn other(format: FormatId) -> Self {
        Self::new(format, FormatErrorKind::Other)
    }

    /// Records where in the input the error was found.
    pub fn with_location(mut self, location: Location) -> Self {
        self.location = Some(location);

        self
    }

    /// Keeps the parser's error as the [`source`](Error::source).
    ///
    /// The source may quote the input; it is never printed by this error's `Display`.
    pub fn with_source(mut self, source: impl Error + Send + Sync + 'static) -> Self {
        self.source = Some(Box::new(source));

        self
    }

    /// The format that failed.
    #[must_use]
    pub fn format(&self) -> FormatId {
        self.format
    }

    /// What kind of failure it was.
    #[must_use]
    pub fn kind(&self) -> FormatErrorKind {
        self.kind
    }

    /// Where in the input the error was found, when the parser says.
    #[must_use]
    pub fn location(&self) -> Option<Location> {
        self.location
    }
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.format, self.kind)?;

        if let Some(location) = self.location {
            write!(f, " at {location}")?;
        }

        Ok(())
    }
}

impl fmt::Debug for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FormatError")
            .field("format", &self.format)
            .field("kind", &self.kind)
            .field("location", &self.location)
            .field("has_source", &self.source.is_some())
            .finish()
    }
}

impl Error for FormatError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|source| source as _)
    }
}

#[cfg(test)]
mod tests;
