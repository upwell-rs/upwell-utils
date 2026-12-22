//! TOML through `toml`.

mod codec;
mod reason;
#[cfg(test)]
mod tests;

pub use codec::Toml;
