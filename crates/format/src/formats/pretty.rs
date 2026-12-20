//! `Pretty<F>`, a format that writes `F` in its pretty form.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use crate::{Format, FormatId, Limits};

/// A format with `F`'s identity that writes `F`'s pretty form and reads as `F` does.
pub struct Pretty<F>(PhantomData<fn() -> F>);

impl<F> Pretty<F> {
    /// Creates the marker value.
    #[must_use]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<F: Format> Format for Pretty<F> {
    const ID: FormatId = F::ID;
    const EXTENSIONS: &'static [&'static str] = F::EXTENSIONS;
    const MEDIA_TYPES: &'static [&'static str] = F::MEDIA_TYPES;
    const LIMITS: Limits = F::LIMITS;
    const LENIENT: bool = F::LENIENT;
}

impl<F> Clone for Pretty<F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<F> Copy for Pretty<F> {}

impl<F> Default for Pretty<F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<F> PartialEq for Pretty<F> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<F> Eq for Pretty<F> {}

impl<F> Hash for Pretty<F> {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

impl<F> fmt::Debug for Pretty<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Pretty")
    }
}
