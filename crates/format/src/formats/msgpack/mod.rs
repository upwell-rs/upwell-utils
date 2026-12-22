//! MessagePack through `rmp-serde`.

mod codec;
mod depth;
#[cfg(test)]
mod tests;

pub use codec::MessagePack;
