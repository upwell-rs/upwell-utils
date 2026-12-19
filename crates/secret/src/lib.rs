//! [`Secret<T>`]: a value that never prints itself.
//!
//! `Secret<T>` keeps a secret out of formatted output. Its `Debug` prints `Secret(..)`, and
//! reading the value takes an explicit call to [`expose`](Secret::expose) or
//! [`into_exposed`](Secret::into_exposed), which is easy to grep for in review.
//!
//! ```
//! use upwell_secret::Secret;
//!
//! let password = Secret::new("hunter2".to_string());
//!
//! assert_eq!(format!("{password:?}"), "Secret(..)");
//! assert_eq!(password.expose(), "hunter2");
//! ```
//!
//! # Features
//!
//! - `serde`: `Secret<T>` deserializes exactly like `T`.
//! - `zeroize`: `Secret<T>` implements `Zeroize` and forwards `ZeroizeOnDrop`, so
//!   `Secret<Zeroizing<T>>` wipes the value when it is dropped.
//!
//! # What it does not protect
//!
//! `Secret<T>` does not encrypt or lock memory. The value is a plain `T` inside.

mod secret;

#[cfg(feature = "zeroize")]
mod zeroize;

#[cfg(test)]
mod tests;

pub use secret::Secret;
