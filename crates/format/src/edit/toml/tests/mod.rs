//! The TOML editor: each edit changes only the lines it names, keeps the comments and layout of
//! the rest, and reads back as the tree with the edit made.

mod adding;
mod examples;
mod inline;
mod merging;
mod properties;
mod support;
mod tables;
