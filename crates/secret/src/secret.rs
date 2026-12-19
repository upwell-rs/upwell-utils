//! The [`Secret`] type and its core impls.

use std::fmt;

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer};

/// A value whose `Debug` output is redacted.
///
/// `Secret<T>` implements neither `Display`, `Serialize`, `PartialEq` nor `Hash`, so a secret
/// cannot be printed, dumped back into a file or a response, or compared, by accident. Without
/// `Display`, `secret.to_string()` does not compile. Compare or serialize the exposed value when
/// that is really what you want.
///
/// ```
/// use upwell_secret::Secret;
///
/// #[derive(Debug)]
/// struct Database {
///     password: Secret<String>,
/// }
///
/// let database = Database {
///     password: Secret::new("hunter2".to_string()),
/// };
///
/// assert_eq!(database.password.expose(), "hunter2");
/// assert_eq!(format!("{database:?}"), "Database { password: Secret(..) }");
/// ```
#[derive(Clone, Default)]
pub struct Secret<T>(pub(crate) T);

impl<T> Secret<T> {
    /// Wraps `value`.
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// The secret value. Every read of a secret goes through this method or
    /// [`into_exposed`](Self::into_exposed), so a search for `expose` finds them all.
    pub const fn expose(&self) -> &T {
        &self.0
    }

    /// Consumes the wrapper and returns the secret value.
    pub fn into_exposed(self) -> T {
        self.0
    }
}

impl<T> From<T> for Secret<T> {
    fn from(value: T) -> Self {
        Self(value)
    }
}

impl<T> fmt::Debug for Secret<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(..)")
    }
}

#[cfg(feature = "serde")]
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Secret<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(deserializer).map(Self)
    }
}
