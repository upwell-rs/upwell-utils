#![doc = include_str!("../README.md")]

mod secret;

#[cfg(feature = "zeroize")]
mod zeroize;

#[cfg(test)]
mod tests;

pub use secret::Secret;
