//! The span-preserving RON editor: a lexer for RON's tokens, a structural pass that finds the
//! value at a path as `ron` reads it, and splices of the text that keep every comment and every
//! untouched byte.

mod alike;
mod document;
mod form;
mod items;
mod key;
mod kin;
mod lex;
mod locate;
mod names;
mod over_none;
mod read;
mod remove;
mod replace;
mod set;
mod shape;
mod splice;
mod write;

pub use document::RonDocument;

#[cfg(test)]
mod tests;
