//! Setting a value: replacing an existing value's text, or adding an entry after the last one
//! of its table in its siblings' style.

use std::borrow::Cow;

use super::document::Walk;
use super::form::{Form, INDENT, Place, entry_form};
use super::key::key;
use super::locate::{Table, Value as Located};
use super::over_none::entry_replacing;
use super::replace::{Replacement, replacement};
use super::splice::Splices;
use crate::FormatError;
use crate::edit::Value;
use crate::edit::tree::nest;

/// What the edited text must read as: `reads` at the first `depth` keys of the path.
pub(super) struct Expected<'v> {
    pub(super) depth: usize,
    pub(super) reads: Cow<'v, Value>,
}

/// The splices that set the walk's path, the key `last` under the keys `parents`, to `value`,
/// creating missing tables, and what the edited text reads back as; `None` when the document
/// already holds `value`.
pub(super) fn plan<'v>(
    walk: &Walk<'_>,
    last: &str,
    parents: &[&str],
    value: &'v Value,
) -> Result<Option<(Splices, Expected<'v>)>, FormatError> {
    let Some(root) = walk.root()? else {
        let (splices, reads) = create(walk, &nest(walk.path, value))?;

        return Ok(Some((splices, Expected { depth: 0, reads })));
    };
    let mut table = walk.table(root)?.ok_or_else(|| walk.not_a_table())?;

    for (depth, segment) in parents.iter().enumerate() {
        let Some(found) = table.entry(segment) else {
            let below = walk.path.get(depth + 1..).unwrap_or_default();
            let nested = nest(below, value);
            let (splices, reads) = add(walk, &table, segment, &nested)?;
            let reads = Cow::Owned(reads.into_owned());

            return Ok(Some((
                splices,
                Expected {
                    depth: depth + 1,
                    reads,
                },
            )));
        };
        let child = found.value;

        table = walk.table(child)?.ok_or_else(|| walk.not_a_table())?;
    }

    let (splices, reads) = match table.entry(last) {
        Some(found) => match replace(
            walk,
            found.value,
            value,
            entry_replacing(walk, &table, found.value),
        )? {
            Some(replaced) => replaced,
            None => return Ok(None),
        },
        None => add(walk, &table, last, value)?,
    };

    Ok(Some((
        splices,
        Expected {
            depth: walk.path.len(),
            reads,
        },
    )))
}

/// The document's first value, after whatever comments and attributes the text already holds,
/// and what it reads back as. Nothing in the file shows its form, so its table is a struct, the
/// config's root, unless it has a key no field can have.
fn create(walk: &Walk<'_>, value: &Value) -> Result<(Splices, Cow<'static, Value>), FormatError> {
    let text = walk.layout.text;
    let newline = walk.layout.newline();
    let separator = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        newline
    };
    let written = walk.write(value, Form::fresh(Place::Struct), "")?;
    let mut splices = Splices::default();

    splices.insert(text.len(), format!("{separator}{}{newline}", written.text));

    Ok((splices, Cow::Owned(written.reads.into_owned())))
}

/// Replaces the text of `old` with `value`, written in `form`, or `None` when it already holds
/// `value`.
fn replace<'v>(
    walk: &Walk<'_>,
    old: Located,
    value: &'v Value,
    form: Form,
) -> Result<Option<(Splices, Cow<'v, Value>)>, FormatError> {
    let Some(Replacement { range, text, reads }) = replacement(walk, old, value, form)? else {
        return Ok(None);
    };
    let mut splices = Splices::default();

    splices.replace(range, text);

    Ok(Some((splices, reads)))
}

/// Adds `name: value` after the last entry of `table`, on a line of its own when the entries
/// are on lines of their own, with a trailing comma when the last entry has one, the value
/// written in its siblings' form; and what the value reads back as.
fn add<'v>(
    walk: &Walk<'_>,
    table: &Table,
    name: &str,
    value: &'v Value,
) -> Result<(Splices, Cow<'v, Value>), FormatError> {
    let layout = walk.layout;
    let siblings = table
        .entries
        .iter()
        .map(|entry| layout.slice(entry.key.clone()))
        .collect::<Result<Vec<_>, _>>();
    let key =
        key(table.style, name, &walk.readable(siblings)?).map_err(|reason| walk.shape(reason))?;
    let form = entry_form(walk, table);
    let (Some(first), Some(last)) = (table.entries.first(), table.entries.last()) else {
        return add_first(walk, table, &key, value, form);
    };
    let newline = layout.newline();
    let indent = walk.readable(layout.indent(last.start()))?;
    let written = walk.write(value, form, indent)?;
    let entry = format!("{key}: {}", written.text);
    let after = last.end;
    let between = walk.readable(layout.slice(table.head.end..first.start()))?;
    let mut splices = Splices::default();

    if !between.contains('\n') {
        match last.comma {
            Some(_) => splices.insert(after, format!(" {entry},")),
            None => splices.insert(after, format!(", {entry}")),
        }

        return Ok((splices, written.reads));
    }

    let at = walk.readable(layout.line_break(after))?.unwrap_or(after);

    match last.comma {
        Some(_) => splices.insert(at, format!("{newline}{indent}{entry},")),
        None => {
            splices.insert(after, ",");
            splices.insert(at, format!("{newline}{indent}{entry}"));
        }
    }

    Ok((splices, written.reads))
}

/// Adds the first entry of an empty map (a struct is never empty), one level deeper than the
/// line that opens it.
fn add_first<'v>(
    walk: &Walk<'_>,
    table: &Table,
    key: &str,
    value: &'v Value,
    form: Form,
) -> Result<(Splices, Cow<'v, Value>), FormatError> {
    let layout = walk.layout;
    let newline = layout.newline();
    let outer = walk.readable(layout.indent(table.head.start))?;
    let inner = format!("{outer}{INDENT}");
    let written = walk.write(value, form, &inner)?;
    let entry = format!("{newline}{inner}{key}: {},", written.text);
    let between = table.head.end..table.close.start;
    let empty = walk
        .readable(layout.slice(between.clone()))?
        .trim()
        .is_empty();
    let mut splices = Splices::default();

    if empty {
        splices.replace(between, format!("{entry}{newline}{outer}"));
    } else {
        splices.insert(table.head.end, entry);
    }

    Ok((splices, written.reads))
}
