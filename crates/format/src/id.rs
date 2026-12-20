//! The name of a format.

use std::fmt;

/// The stable name of a [`Format`](crate::Format), such as `json`.
///
/// An id is a `'static` string, so it is cheap to copy and compare and can be built in a `const`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FormatId(&'static str);

impl FormatId {
    /// Names a format.
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    /// The name as a string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for FormatId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
