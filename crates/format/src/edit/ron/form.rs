//! How a value is written so that what read the file as its types reads the edit too: like the
//! value it replaces, like its siblings, and as a struct where a new table goes into a struct.
//!
//! A value written like an existing one keeps that value's form, all the way down: inside
//! `Some(…)`, as `Some(…)` over `None` (unless the document enables `implicit_some`), as a bare
//! name over a unit variant, as a character over a character, as a struct of the same name over
//! a struct, with each field like the field it replaces, as a map over a map, with keys of its
//! keys' type and values like their own or, for a new key or over a `None`, like the other
//! values, and as a list of items like the old ones. Siblings count when they are all written
//! alike: all `Some(Fast)`, say, makes a new string `Some(Slow)`, also over a `None` beside them.
//!
//! A new value the file shows nothing of is written as `ron` writes it, except in a struct or
//! as the document's root: a table there is an anonymous struct, `(field: …)`, which reads as
//! any named struct, and so are the tables inside it, the items of its lists included. A table
//! with a key no field can have (not even raw, `r#a-b`) is a map, the only form that holds it.

use std::borrow::Cow;

use super::alike::{alike, siblings};
use super::document::{UNWRITABLE, Walk};
use super::items::likes;
use super::key::{field, map_key};
use super::kin::Kin;
use super::locate::{Style, Table, Value as Located};
use super::over_none::over_none;
use super::shape::{Base, Shape};
use super::write::{char_literal, render, variant};
use crate::FormatError;
use crate::edit::Value;

/// The extension under which a bare value reads as `Some` of it.
const IMPLICIT_SOME: &str = "implicit_some";

/// The indentation of one level: `ron`'s own.
pub(super) const INDENT: &str = "    ";

/// What holds a value the file shows nothing of.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// A struct or the document, whose tables are structs.
    Struct,
    /// A map or a list, whose tables are maps.
    Other,
}

impl Place {
    /// What a table of `style` holds its values in.
    pub(super) fn of(style: Style) -> Self {
        match style {
            Style::Struct => Self::Struct,
            Style::Map => Self::Other,
        }
    }
}

/// How a value is written.
#[derive(Clone)]
pub(super) struct Form {
    /// The document's value to write it like, when the file shows one.
    pub(super) like: Option<Located>,
    /// What holds it, for what the file shows nothing of.
    pub(super) place: Place,
    /// The anonymous structs a value written like nothing is written beside, when it is.
    pub(super) kin: Option<Kin>,
}

impl Form {
    /// A value written like nothing in the file, held in `place`.
    pub(super) fn fresh(place: Place) -> Self {
        Self {
            like: None,
            place,
            kin: None,
        }
    }

    /// A value written like `old`, held in `place`.
    pub(super) fn like(old: Located, place: Place) -> Self {
        Self {
            like: Some(old),
            ..Self::fresh(place)
        }
    }
}

/// A value's text, laid out from column zero, and what it reads back as.
pub(super) struct Written<'v> {
    pub(super) text: String,
    /// What the text reads back as: borrowed only when it is the value written, and owned when
    /// it differs, as a unit variant reads as a null.
    pub(super) reads: Cow<'v, Value>,
}

/// How a new entry of `table` is written: like the other entries' values when they are all
/// alike in a map, whose values share a type, and when they are all bare unit variants in a
/// struct, whose fields have types of their own.
pub(super) fn entry_form(walk: &Walk<'_>, table: &Table) -> Form {
    let values = table.entries.iter().map(|entry| entry.value);

    if table.style == Style::Map {
        return siblings(walk, values, Place::Other);
    }

    let like = alike(walk, values)
        .filter(|(_, shared)| *shared == (0, Base::Variant))
        .map(|(value, _)| value);

    Form {
        like,
        ..Form::fresh(Place::Struct)
    }
}

/// `value` written in `form`.
pub(super) fn write<'v>(
    walk: &Walk<'_>,
    value: &'v Value,
    form: Form,
) -> Result<Written<'v>, FormatError> {
    let Some(like) = form.like else {
        return unlike(walk, value, &form);
    };
    let null = matches!(value, Value::Null);
    let written = match (Shape::of(walk, like), value) {
        (Shape::Some(inner), _) if !null => {
            let inside = Form {
                like: Some(inner),
                ..form
            };

            Some(wrapped(write(walk, value, inside)?))
        }
        (Shape::None, _) if !null && !walk.structure.enables(IMPLICIT_SOME) => {
            Some(wrapped(fresh(walk, value, form.place)?))
        }
        (Shape::Variant(_), Value::Str(name)) => variant(name).map(|text| Written {
            text,
            reads: Cow::Owned(Value::Null),
        }),
        (Shape::Char, Value::Str(text)) => char_literal(text).map(|text| Written {
            text,
            reads: Cow::Borrowed(value),
        }),
        (Shape::Table(table), Value::Map(entries)) => {
            table_like(walk, like, &table, value, entries)?
        }
        (Shape::Seq(items), Value::Seq(values)) => {
            let likes = likes(walk, &items, values, form.place)?;
            let form = |at: usize| {
                likes
                    .get(at)
                    .cloned()
                    .unwrap_or_else(|| Form::fresh(form.place))
            };

            Some(seq(walk, value, values, ("[", "]"), form)?)
        }
        (Shape::Tuple(name, items), Value::Seq(values)) if items.len() == values.len() => {
            let open = format!("{}(", name.unwrap_or_default());
            let form = |at: usize| Form {
                like: items.get(at).copied(),
                ..form.clone()
            };

            Some(seq(walk, value, values, (&open, ")"), form)?)
        }
        _ => None,
    };

    match written {
        Some(written) => Ok(written),
        None => fresh(walk, value, form.place),
    }
}

/// The map `value`, of `entries`, written like `table`, the value `like`: a struct of the same
/// name with each field like the one it replaces, or a map whose keys are of its keys' type and
/// whose values are like their own or the other values. `None` when it is not written like it.
fn table_like<'v>(
    walk: &Walk<'_>,
    like: Located,
    table: &Table,
    value: &'v Value,
    entries: &'v [(String, Value)],
) -> Result<Option<Written<'v>>, FormatError> {
    let old = |name: &str| table.entry(name).map(|entry| entry.value);

    if table.style == Style::Struct {
        let open = format!("{}(", walk.structure.name(like).unwrap_or_default());
        let form = |name: &str| Form {
            like: old(name),
            ..Form::fresh(Place::Struct)
        };

        if entries.is_empty() {
            return Ok(None);
        }

        return entries_text(walk, value, entries, (&open, ")"), field, form);
    }

    let keys = table
        .entries
        .iter()
        .map(|entry| walk.layout.slice(entry.key.clone()))
        .collect::<Result<Vec<_>, _>>();
    let keys = walk.readable(keys)?;
    let others = siblings(
        walk,
        table.entries.iter().map(|entry| entry.value),
        Place::Other,
    );
    let key = |name: &str| map_key(name, &keys).or_else(|| map_key(name, &[]));
    let form = |name: &str| {
        old(name).map_or_else(
            || others.clone(),
            |old| over_none(walk, old, Place::Other, || others.clone()),
        )
    };

    entries_text(walk, value, entries, ("{", "}"), key, form)
}

/// `value`, a map of `entries`, as the text of a table between `brackets`, each key written by
/// `key` and each value in the form `form` gives its key; `None` when `key` cannot write one.
fn entries_text<'v>(
    walk: &Walk<'_>,
    value: &'v Value,
    entries: &'v [(String, Value)],
    brackets: (&str, &str),
    key: impl Fn(&str) -> Option<String>,
    form: impl Fn(&str) -> Form,
) -> Result<Option<Written<'v>>, FormatError> {
    let mut texts = Vec::with_capacity(entries.len());
    let mut reads = Vec::with_capacity(entries.len());

    for (name, item) in entries {
        let Some(key) = key(name) else {
            return Ok(None);
        };
        let written = write(walk, item, form(name))?;

        texts.push(format!("{key}: {}", written.text));
        reads.push(written.reads);
    }

    let reads = if reads.iter().all(|read| matches!(read, Cow::Borrowed(_))) {
        Cow::Borrowed(value)
    } else {
        Cow::Owned(Value::Map(
            entries
                .iter()
                .zip(reads)
                .map(|((name, _), read)| (name.clone(), read.into_owned()))
                .collect(),
        ))
    };

    Ok(Some(Written {
        text: compose(brackets, &texts),
        reads,
    }))
}

/// `value`, a list of `items` between `brackets`, each written in the form `form` gives its
/// position.
fn seq<'v>(
    walk: &Walk<'_>,
    value: &'v Value,
    items: &'v [Value],
    brackets: (&str, &str),
    form: impl Fn(usize) -> Form,
) -> Result<Written<'v>, FormatError> {
    let mut texts = Vec::with_capacity(items.len());
    let mut reads = Vec::with_capacity(items.len());

    for (at, item) in items.iter().enumerate() {
        let written = write(walk, item, form(at))?;

        texts.push(written.text);
        reads.push(written.reads);
    }

    let reads = if reads.iter().all(|read| matches!(read, Cow::Borrowed(_))) {
        Cow::Borrowed(value)
    } else {
        Cow::Owned(Value::Seq(reads.into_iter().map(Cow::into_owned).collect()))
    };

    Ok(Written {
        text: compose(brackets, &texts),
        reads,
    })
}

/// `value` written like nothing in the file, in `form`: beside its kin, an anonymous struct
/// whose fields are written like theirs, inside as many `Some(…)` as they are, unless it is a
/// null, written `None`; otherwise as [`fresh`] writes it.
fn unlike<'v>(walk: &Walk<'_>, value: &'v Value, form: &Form) -> Result<Written<'v>, FormatError> {
    let Some(kin) = &form.kin else {
        return fresh(walk, value, form.place);
    };
    let written = match value {
        Value::Map(entries) if !entries.is_empty() => {
            let field_form = |name: &str| kin.field(walk, name);

            entries_text(walk, value, entries, ("(", ")"), field, field_form)?
        }
        _ => None,
    };
    let written = match written {
        Some(written) => written,
        None => fresh(walk, value, form.place)?,
    };
    let somes = if matches!(value, Value::Null) {
        0
    } else {
        kin.somes
    };

    Ok((0..somes).fold(written, |written, _| wrapped(written)))
}

/// `value` written where the file shows nothing of it, held in `place`.
fn fresh<'v>(walk: &Walk<'_>, value: &'v Value, place: Place) -> Result<Written<'v>, FormatError> {
    let inside = Form::fresh(place);

    match (place, value) {
        (Place::Struct, Value::Map(entries)) if !entries.is_empty() => {
            let form = |_: &str| inside.clone();
            let written = entries_text(walk, value, entries, ("(", ")"), field, form)?;

            if let Some(written) = written {
                return Ok(written);
            }
        }
        (Place::Struct, Value::Seq(items)) => {
            return seq(walk, value, items, ("[", "]"), |_| inside.clone());
        }
        _ => {}
    }

    let text = render(value).ok_or_else(|| walk.shape(UNWRITABLE))?;

    Ok(Written {
        text,
        reads: Cow::Borrowed(value),
    })
}

/// `written` inside `Some(…)`, which reads as what it holds.
fn wrapped(written: Written<'_>) -> Written<'_> {
    Written {
        text: format!("Some({})", written.text),
        ..written
    }
}

/// `entries` between `open` and `close` as `ron` lays them out pretty-printed: one per line,
/// one level deeper, each with a trailing comma; nothing between the brackets when there are
/// none.
fn compose((open, close): (&str, &str), entries: &[String]) -> String {
    if entries.is_empty() {
        return format!("{open}{close}");
    }

    let deeper = format!("\n{INDENT}");
    let mut text = format!("{open}\n");

    for entry in entries {
        text.push_str(INDENT);
        text.push_str(&entry.replace('\n', &deeper));
        text.push_str(",\n");
    }

    text.push_str(close);

    text
}
