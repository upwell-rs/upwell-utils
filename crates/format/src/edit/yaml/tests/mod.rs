//! The YAML editor: each edit changes only its own text, keeps comments and layout, and leaves
//! alone what an alias may read.

mod aliases;
mod bom;
mod comments;
mod edits;
mod keys;
mod properties;
