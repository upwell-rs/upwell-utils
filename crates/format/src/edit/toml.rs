//! `TomlDocument`: the TOML editor, through `toml_edit`, which keeps comments and layout.

use toml_edit::{
    Array, ArrayOfTables, DocumentMut, InlineTable, Item, RawString, Table, Value as TomlValue,
};

use super::check::{Fault, check_at, not_a_map, root_replaced};
use super::{Document, Edit, Value, tree};
use crate::{Format, FormatError, Location, Toml};

/// The reason for a null, which the limits refuse first.
const NULL: &str = "the format has no null";

/// The reason for an integer outside `i64`, which the limits refuse first.
const INT_OUT_OF_RANGE: &str = "the integer is outside the format's range (i64)";

impl Edit for Toml {
    type Document = TomlDocument;

    fn open(text: &str) -> Result<TomlDocument, FormatError> {
        TomlDocument::open(text)
    }
}

/// A TOML document open for editing, as [`Toml`]'s [`Edit`] opens it.
///
/// Everything an edit does not touch is written back as it was read: comments, blank lines,
/// key order, quoting and the style of every table. A set of an existing key replaces only its
/// value and keeps the comments around it. A new key goes at the end of its table, spaced like
/// its siblings, and a new table takes the style of the table it is added to: a `[header]`
/// table in a standard table, dotted keys in a dotted one, an inline table in an inline one.
/// A removed key takes its own comments with it, but not the comments above a blank line before
/// it.
pub struct TomlDocument {
    document: DocumentMut,
}

impl TomlDocument {
    /// Parses `text` with `toml_edit`. An empty text is a new, empty document.
    fn open(text: &str) -> Result<Self, FormatError> {
        let document = text.parse::<DocumentMut>().map_err(|error| {
            let syntax = FormatError::syntax(Toml::ID);

            match error.span() {
                Some(span) => {
                    syntax.with_location(Location::of_offset(text.as_bytes(), span.start))
                }
                None => syntax,
            }
        })?;

        Ok(Self { document })
    }
}

impl Document for TomlDocument {
    fn set(&mut self, path: &[&str], value: &Value) -> Result<(), FormatError> {
        check_at(Toml::ID, Toml::LIMITS, path, value)?;

        let Some((last, parents)) = path.split_last() else {
            return Err(root_replaced(Toml::ID));
        };
        let failed = |fault: Fault| fault.into_error(Toml::ID, path);
        let mut container = Container::Table(self.document.as_table_mut());

        for (depth, segment) in parents.iter().enumerate() {
            if !container.contains(segment) {
                let nested = tree::nest(&path[depth + 1..], value);

                return container.set(segment, &nested).map_err(failed);
            }

            container = container
                .into_child(segment)
                .ok_or_else(|| not_a_map(Toml::ID, path))?;
        }

        container.set(last, value).map_err(failed)
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        let Some((last, parents)) = path.split_last() else {
            return Err(root_replaced(Toml::ID));
        };
        let mut container = Container::Table(self.document.as_table_mut());

        for segment in parents {
            let Some(child) = container.into_child(segment) else {
                return Ok(false);
            };

            container = child;
        }

        Ok(container.remove(last))
    }

    fn finish(self) -> Result<String, FormatError> {
        Ok(self.document.to_string())
    }
}

/// How a table that holds a new table writes it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    /// As a `[header]` table, below a standard table or the root.
    Header,
    /// As dotted keys (`a.b = 1`), below a dotted table.
    Dotted,
}

/// A table of the document, open for an edit.
enum Container<'a> {
    /// The root, a `[header]` table or a dotted table.
    Table(&'a mut Table),
    /// An inline table (`{ a = 1 }`).
    Inline(&'a mut InlineTable),
}

impl<'a> Container<'a> {
    /// Whether the table holds `key`.
    fn contains(&self, key: &str) -> bool {
        match self {
            Self::Table(table) => table.contains_key(key),
            Self::Inline(table) => table.contains_key(key),
        }
    }

    /// The table at `key`, or `None` when the node there is absent or not a table. An array of
    /// tables is not a table.
    fn into_child(self, key: &str) -> Option<Container<'a>> {
        match self {
            Self::Table(table) => match table.get_mut(key)? {
                Item::Table(child) => Some(Self::Table(child)),
                Item::Value(TomlValue::InlineTable(child)) => Some(Self::Inline(child)),
                _ => None,
            },
            Self::Inline(table) => match table.get_mut(key)? {
                TomlValue::InlineTable(child) => Some(Self::Inline(child)),
                _ => None,
            },
        }
    }

    /// Sets `key` to `value`: in place when the table holds it, else as a new last entry
    /// spaced like the entries before it.
    fn set(self, key: &str, value: &Value) -> Result<(), Fault> {
        match self {
            Self::Table(table) => set_in_table(table, key, value),
            Self::Inline(table) => set_in_inline(table, key, value),
        }
    }

    /// Removes `key`. `false` when the table does not hold it.
    fn remove(self, key: &str) -> bool {
        match self {
            Self::Table(table) => remove_from_table(table, key),
            Self::Inline(table) => remove_from_inline(table, key),
        }
    }
}

fn set_in_table(table: &mut Table, key: &str, value: &Value) -> Result<(), Fault> {
    let style = if table.is_dotted() {
        Style::Dotted
    } else {
        Style::Header
    };

    if let Some(old) = table.get_mut(key) {
        *old = replacement(old, value, style)?;

        return Ok(());
    }

    let spacing = Spacing::of_last_value(table);

    table.insert(key, new_item(value, style)?);

    if let Some(spacing) = spacing {
        spacing.apply(table, key);
    }

    Ok(())
}

fn set_in_inline(table: &mut InlineTable, key: &str, value: &Value) -> Result<(), Fault> {
    let mut new = inline(value)?;

    if let Some(old) = table.get_mut(key) {
        *new.decor_mut() = old.decor().clone();
        *old = new;

        return Ok(());
    }

    let closing = take_closing_space(table);

    table.insert(key, new);

    if let (Some(closing), Some(added)) = (closing, table.get_mut(key)) {
        added.decor_mut().set_suffix(closing);
    }

    Ok(())
}

/// Removes `key` from a standard or dotted table. Comments above a blank line before it belong
/// to what precedes it, so they move to the next key. A table left empty is shown, so it still
/// reads as an empty table.
fn remove_from_table(table: &mut Table, key: &str) -> bool {
    let detached = table
        .key(key)
        .and_then(|removed| removed.leaf_decor().prefix())
        .and_then(RawString::as_str)
        .map(detached_comments)
        .unwrap_or_default();
    let next = next_value_key(table, key);

    if table.remove(key).is_none() {
        return false;
    }

    if let Some(mut next) = next.as_deref().and_then(|next| table.key_mut(next))
        && !detached.is_empty()
    {
        let decor = next.leaf_decor_mut();
        let prefix = decor.prefix().and_then(RawString::as_str).unwrap_or("");

        decor.set_prefix(format!("{detached}{prefix}"));
    }

    if table.is_empty() {
        table.set_implicit(false);
        table.set_dotted(false);
    }

    true
}

/// Removes `key` from an inline table, handing the space before the closing brace to the new
/// last entry when the removed one was last.
fn remove_from_inline(table: &mut InlineTable, key: &str) -> bool {
    let was_last = table.iter().last().is_some_and(|(last, _)| last == key);
    let Some(removed) = table.remove(key) else {
        return false;
    };

    if was_last
        && let Some(closing) = removed.decor().suffix().cloned()
        && let Some((_, last)) = table.iter_mut().last()
    {
        last.decor_mut().set_suffix(closing);
    }

    true
}

/// The key of the first key-value entry after `key` in `table`, which the comments above `key`
/// may move to.
fn next_value_key(table: &Table, key: &str) -> Option<String> {
    table
        .iter()
        .skip_while(|(other, _)| *other != key)
        .skip(1)
        .find(|(_, item)| item.is_value())
        .map(|(next, _)| next.to_string())
}

/// The part of a key's `prefix` up to its last blank line: what is separated from the key, and
/// so is not about it.
fn detached_comments(prefix: &str) -> String {
    let mut end = 0;
    let mut offset = 0;

    for line in prefix.split_inclusive('\n') {
        offset += line.len();

        if line.ends_with('\n') && line.trim().is_empty() {
            end = offset;
        }
    }

    prefix[..end].to_string()
}

/// Takes the space before an inline table's closing brace off its last entry, for the entry
/// added after it.
fn take_closing_space(table: &mut InlineTable) -> Option<RawString> {
    let (_, last) = table.iter_mut().last()?;
    let closing = last.decor().suffix().cloned();

    last.decor_mut().set_suffix("");

    closing
}

/// The whitespace around a key-value entry: its indentation, the space before `=` and the
/// space after it.
struct Spacing {
    indent: String,
    before_equals: String,
    after_equals: String,
}

impl Spacing {
    /// The spacing of the last key-value entry of `table`, or `None` when it has none.
    fn of_last_value(table: &Table) -> Option<Self> {
        let (key, value) = table
            .iter()
            .filter_map(|(key, item)| Some((key, item.as_value()?)))
            .last()?;
        let leaf = table.key(key)?.leaf_decor();
        let indent = leaf
            .prefix()
            .and_then(RawString::as_str)
            .map(|prefix| prefix.rsplit('\n').next().unwrap_or(prefix))
            .filter(|indent| indent.trim().is_empty())
            .unwrap_or("");

        Some(Self {
            indent: indent.to_string(),
            before_equals: whitespace(leaf.suffix()).unwrap_or(" ").to_string(),
            after_equals: whitespace(value.decor().prefix())
                .unwrap_or(" ")
                .to_string(),
        })
    }

    /// Spaces the entry at `key` of `table` this way.
    fn apply(self, table: &mut Table, key: &str) {
        if let Some(value) = table.get_mut(key).and_then(Item::as_value_mut) {
            value.decor_mut().set_prefix(self.after_equals);
        } else {
            return;
        }

        if let Some(mut added) = table.key_mut(key) {
            let decor = added.leaf_decor_mut();

            decor.set_prefix(self.indent);
            decor.set_suffix(self.before_equals);
        }
    }
}

/// `raw` when it is only whitespace.
fn whitespace(raw: Option<&RawString>) -> Option<&str> {
    raw.and_then(RawString::as_str)
        .filter(|text| text.trim().is_empty())
}

/// `value` as a new item of a table in `style`.
fn new_item(value: &Value, style: Style) -> Result<Item, Fault> {
    match value {
        Value::Map(entries) if style == Style::Header || !entries.is_empty() => {
            Ok(Item::Table(table(entries, style)?))
        }
        _ => Ok(Item::Value(inline(value)?)),
    }
}

/// `value` in place of `old`, written as `old` was: a table keeps its style, decoration and
/// place in the document, an array of tables stays one, and a value keeps the comments and
/// spacing around it.
fn replacement(old: &Item, value: &Value, style: Style) -> Result<Item, Fault> {
    match (old, value) {
        (Item::Table(old), Value::Map(entries)) => {
            let style = if old.is_dotted() {
                Style::Dotted
            } else {
                Style::Header
            };
            let mut new = table(entries, style)?;

            *new.decor_mut() = old.decor().clone();
            new.set_position(old.position());

            Ok(Item::Table(new))
        }
        (Item::ArrayOfTables(old), Value::Seq(items)) if is_tables(items) => {
            Ok(Item::ArrayOfTables(array_of_tables(old, items)?))
        }
        (Item::Value(old), _) => {
            let mut new = inline(value)?;

            *new.decor_mut() = old.decor().clone();

            Ok(Item::Value(new))
        }
        _ => new_item(value, style),
    }
}

/// `value` as a value: a map becomes an inline table.
fn inline(value: &Value) -> Result<TomlValue, Fault> {
    let converted = match value {
        Value::Null => return Err(Fault::new(NULL)),
        Value::Bool(boolean) => TomlValue::from(*boolean),
        Value::Int(int) => {
            let int = i64::try_from(*int).map_err(|_| Fault::new(INT_OUT_OF_RANGE))?;

            TomlValue::from(int)
        }
        Value::Float(float) => TomlValue::from(*float),
        Value::Str(text) => TomlValue::from(text.as_str()),
        Value::Seq(items) => {
            TomlValue::Array(items.iter().map(inline).collect::<Result<Array, _>>()?)
        }
        Value::Map(entries) => TomlValue::InlineTable(
            entries
                .iter()
                .map(|(key, item)| Ok((key.as_str(), inline(item)?)))
                .collect::<Result<InlineTable, _>>()?,
        ),
    };

    Ok(converted)
}

/// `entries` as a table in `style`. A header table holding only tables is implicit, so it
/// gets no header of its own.
fn table(entries: &[(String, Value)], style: Style) -> Result<Table, Fault> {
    let mut table = Table::new();

    table.set_dotted(style == Style::Dotted);

    for (key, item) in entries {
        table.insert(key, new_item(item, style)?);
    }

    let only_tables = entries
        .iter()
        .all(|(_, item)| matches!(item, Value::Map(_)));

    table.set_implicit(style == Style::Header && !entries.is_empty() && only_tables);

    Ok(table)
}

/// Whether `items` is a non-empty sequence of maps, which an array of tables can hold.
fn is_tables(items: &[Value]) -> bool {
    !items.is_empty() && items.iter().all(|item| matches!(item, Value::Map(_)))
}

/// `items`, all maps, as an array of tables, each keeping the decoration and place of the
/// table of `old` at its index.
fn array_of_tables(old: &ArrayOfTables, items: &[Value]) -> Result<ArrayOfTables, Fault> {
    let mut array = ArrayOfTables::new();

    for (index, item) in items.iter().enumerate() {
        let Value::Map(entries) = item else {
            continue;
        };
        let mut new = table(entries, Style::Header)?;

        if let Some(old) = old.get(index) {
            *new.decor_mut() = old.decor().clone();
            new.set_position(old.position());
        }

        array.push(new);
    }

    Ok(array)
}

#[cfg(test)]
mod tests;
