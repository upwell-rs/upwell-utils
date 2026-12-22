//! JSON5 through `json5`.

mod codec;
mod depth;
#[cfg(test)]
mod tests;
mod tree;

pub use codec::Json5;
