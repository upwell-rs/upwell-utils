//! [`Value`], the self-describing tree an edit writes, and its serde impls.

mod key;
mod model;
mod serializer;
#[cfg(test)]
mod tests;
mod visitor;
mod writers;

pub use model::Value;
pub(crate) use model::{insert, same_float};
pub use serializer::to_value;
pub(crate) use serializer::to_value_at;
