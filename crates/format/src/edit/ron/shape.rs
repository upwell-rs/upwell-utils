//! What an existing value's text is, as far as writing a value like it goes, and whether
//! siblings are written alike.

use super::document::Walk;
use super::lex::Kind;
use super::locate::{Node, Style, Table, Value as Located};
use super::write::is_name;

/// What an existing value's text is, as far as writing like it goes.
pub(super) enum Shape<'a> {
    /// `Some(…)`, and what it holds.
    Some(Located),
    /// `None`.
    None,
    /// A bare name, such as a unit variant, without its `r#`.
    Variant(&'a str),
    /// A character literal.
    Char,
    /// A struct or a map.
    Table(Table),
    /// A `[…]` list, and its items.
    Seq(Vec<Located>),
    /// A `(…)` or `Name(…)` tuple of at least one item and no `key:`: its name and its items.
    Tuple(Option<&'a str>, Vec<Located>),
    /// Anything else.
    Other,
}

impl<'a> Shape<'a> {
    /// What the text of `value` is.
    pub(super) fn of(walk: &Walk<'a>, value: Located) -> Self {
        let structure = &walk.structure;

        if let Some(inner) = structure.some_inner(value) {
            return Self::Some(inner);
        }

        if let Some(items) = structure.items(value, "[") {
            return Self::Seq(items);
        }

        match structure.single(value) {
            Some((Kind::Ident, "None")) => Self::None,
            Some((Kind::Ident, text)) => match text.strip_prefix("r#") {
                Some(raw) => Self::Variant(raw),
                None if is_name(text) => Self::Variant(text),
                None => Self::Other,
            },
            Some((Kind::Char, text)) if text.starts_with('\'') => Self::Char,
            Some(_) => Self::Other,
            None => match structure.node(value) {
                Ok(Node::Table(table)) => Self::Table(table),
                _ => match structure.items(value, "(") {
                    Some(items) if !items.is_empty() => Self::Tuple(structure.name(value), items),
                    _ => Self::Other,
                },
            },
        }
    }
}

/// What a value is under its `Some(…)`s, for telling whether siblings are alike.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Base<'a> {
    None,
    Variant,
    Char,
    Struct,
    Map,
    Seq,
    /// A tuple, and its name.
    Tuple(Option<&'a str>),
    Other,
}

/// How `value` is written: as many `Some(…)` as it is inside, and what is inside them.
fn signature<'a>(walk: &Walk<'a>, value: Located) -> (usize, Base<'a>) {
    let mut somes = 0;
    let mut at = value;

    loop {
        let base = match Shape::of(walk, at) {
            Shape::Some(inner) => {
                somes += 1;
                at = inner;

                continue;
            }
            Shape::None => Base::None,
            Shape::Variant(_) => Base::Variant,
            Shape::Char => Base::Char,
            Shape::Table(table) if table.style == Style::Struct => Base::Struct,
            Shape::Table(_) => Base::Map,
            Shape::Seq(_) => Base::Seq,
            Shape::Tuple(name, _) => {
                Base::Tuple(name.map(|name| name.strip_prefix("r#").unwrap_or(name)))
            }
            Shape::Other => Base::Other,
        };

        return (somes, base);
    }
}

/// The first of `values` and how it is written, when they are all written alike; `None` when
/// there are none or they differ.
pub(super) fn alike<'a>(
    walk: &Walk<'a>,
    values: impl IntoIterator<Item = Located>,
) -> Option<(Located, (usize, Base<'a>))> {
    let mut values = values.into_iter();
    let first = values.next()?;
    let shared = signature(walk, first);

    values
        .all(|value| signature(walk, value) == shared)
        .then_some((first, shared))
}
