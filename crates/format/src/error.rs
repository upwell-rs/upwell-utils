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
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Location {
    /// The line, from 1.
    pub line: usize,
    /// The column, from 1.
    pub column: usize,
}

impl Location {
    /// A location at `line` and `column`, both counted from 1, or `None` when either is 0.
    #[must_use]
    pub const fn new(line: usize, column: usize) -> Option<Self> {
        if line == 0 || column == 0 {
            None
        } else {
            Some(Self { line, column })
        }
    }

    /// The location of the byte `offset` in `input`, counting the column in characters.
    ///
    /// An `offset` past the end of `input` is the end of `input`, and one inside a multi-byte
    /// character is the start of that character.
    #[must_use]
    pub fn of_offset(input: &[u8], offset: usize) -> Self {
        let mut offset = offset.min(input.len());

        for _ in 0..3 {
            if offset < input.len()
                && offset > 0
                && input[offset] & 0xC0 == 0x80
                && input[offset - 1] >= 0x80
            {
                offset -= 1;
            }
        }

        let before = &input[..offset];
        let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
        let line_start = before
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |at| at + 1);
        let column = before[line_start..]
            .iter()
            .filter(|&&b| b & 0xC0 != 0x80)
            .count()
            + 1;

        Self { line, column }
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}, column {}", self.line, self.column)
    }
}

/// A failed encode or decode: the format, what kind of failure, where, and the parser's own error.
///
/// `Display` and `Debug` print the format, the kind, the location, the path and the reason, never
/// the payload, so the error is safe to log. The path is supplied by the caller: it holds key
/// names, which come from the input, and never values. `Display` prints it escaped, so a key
/// cannot forge or split a log line. [`source`](Error::source) returns the parser's error, which may quote
/// the input: do not log it where the input is secret.
///
/// The error carries no status code. A protocol maps it to its own.
#[must_use]
pub struct FormatError {
    format: FormatId,
    kind: FormatErrorKind,
    location: Option<Location>,
    path: Option<String>,
    reason: Option<&'static str>,
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl FormatError {
    fn new(format: FormatId, kind: FormatErrorKind) -> Self {
        Self {
            format,
            kind,
            location: None,
            path: None,
            reason: None,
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

    /// Records where in the input the error was found, when the parser gives a position.
    #[allow(
        dead_code,
        reason = "only the formats and editors that locate their errors use it"
    )]
    pub(crate) fn located(self, location: Option<Location>) -> Self {
        match location {
            Some(location) => self.with_location(location),
            None => self,
        }
    }

    /// Records the dotted key path where an edit or encode failed.
    ///
    /// The caller supplies the path. It must hold key names only, never values. Key names come
    /// from the input, so `Display` prints the path escaped.
    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());

        self
    }

    /// Records a fixed reason for the failure, which holds no input text.
    pub fn with_reason(mut self, reason: &'static str) -> Self {
        self.reason = Some(reason);

        self
    }

    /// Drops the [`source`](Error::source): the form to keep when the input may hold secrets.
    pub fn without_source(mut self) -> Self {
        self.source = None;

        self
    }

    /// Keeps an already boxed error as the [`source`](Error::source).
    ///
    /// The source may quote the input; it is never printed by this error's `Display`.
    pub fn with_boxed_source(mut self, source: Box<dyn Error + Send + Sync>) -> Self {
        self.source = Some(source);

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

    /// The dotted key path where an edit or encode failed, when known.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// The fixed reason for the failure, when one is known.
    #[must_use]
    pub fn reason(&self) -> Option<&'static str> {
        self.reason
    }
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.format, self.kind)?;

        if let Some(location) = self.location {
            write!(f, " at {location}")?;
        }

        if let Some(path) = &self.path {
            write!(f, " at {path:?}")?;
        }

        if let Some(reason) = self.reason {
            write!(f, ": {reason}")?;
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
            .field("path", &self.path)
            .field("reason", &self.reason)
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
