//! The text an edit writes: values, key-value lines and tables, rendered by `toml_edit`.

use toml_edit::{
    Array, ArrayOfTables, DocumentMut, InlineTable, Item, Key, Table, Value as TomlValue,
};

use super::super::Value;
use super::super::check::{Fault, INT_OUT_OF_I64, NULL};
use super::set::Refusal;
use super::statement::{Step, keys};

/// How a table that holds a new table writes it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    /// As a `[header]` table, below a standard table or the root.
    Header,
    /// As dotted keys (`a.b = 1`), below a dotted table.
    Dotted,
}

/// The whitespace around a key-value entry, borrowed from the document: its indentation, the
/// space before `=` and the space after it.
pub(super) struct Spacing<'a> {
    indent: &'a str,
    before_equals: &'a str,
    after_equals: &'a str,
}

impl Default for Spacing<'_> {
    /// No indentation and one space on each side of `=`.
    fn default() -> Self {
        Self::new("", " ", " ")
    }
}

impl<'a> Spacing<'a> {
    /// The spacing with `indent` before the keys, and `before` and `after` around `=`.
    pub(super) const fn new(indent: &'a str, before: &'a str, after: &'a str) -> Self {
        Self {
            indent,
            before_equals: before,
            after_equals: after,
        }
    }

    /// The line that writes `value` at the dotted `keys`.
    fn line(&self, keys: &[&str], value: &TomlValue) -> String {
        let keys: Vec<String> = keys
            .iter()
            .map(|key| Key::new(*key).display_repr().into_owned())
            .collect();

        format!(
            "{}{}{}={}{value}\n",
            self.indent,
            keys.join("."),
            self.before_equals,
            self.after_equals,
        )
    }
}

/// The lines that write `value` at the dotted `keys`, spaced by `spacing`: one line, or in the
/// dotted style a line for each value below a non-empty map.
pub(super) fn pair_text(
    spacing: &Spacing<'_>,
    keys: &[&str],
    value: &Value,
    style: Style,
) -> Result<String, Fault> {
    match value {
        Value::Map(entries) if style == Style::Dotted && !entries.is_empty() => {
            let mut text = String::new();

            for (key, item) in entries {
                let nested: Vec<&str> = keys.iter().copied().chain([key.as_str()]).collect();

                text.push_str(&pair_text(spacing, &nested, item, style)?);
            }

            Ok(text)
        }
        _ => Ok(spacing.line(keys, &inline(value)?)),
    }
}

/// The text of the table `entries` at `parents` and `key`, as `[header]` tables: its own header
/// first unless it holds only tables, then its sub-tables.
pub(super) fn table_text(
    parents: &[&str],
    key: &str,
    entries: &[(String, Value)],
) -> Result<String, Fault> {
    Ok(document_text(parents, key, Item::Table(table(entries)?)))
}

/// The text of the table at `parents` and `name` holding only `key` = `value`, as `[header]`
/// tables: its own header first unless `value` is a map, then `value`'s sub-tables.
pub(super) fn entry_table_text(
    parents: &[&str],
    name: &str,
    key: &str,
    value: &Value,
) -> Result<String, Fault> {
    let mut table = Table::new();

    table.insert(key, new_item(value)?);
    table.set_implicit(matches!(value, Value::Map(_)));

    Ok(document_text(parents, name, Item::Table(table)))
}

/// The text that writes the header of the headerless `table`, which lies in the tables of its
/// path: with `entry`, a key and its value, as the table's only entry, else with none.
pub(super) fn header_text(
    table: &[Step<'_>],
    entry: Option<(&str, &Value)>,
) -> Result<String, Refusal> {
    let ((name, _), parents) = table.split_last().ok_or(Refusal::Unwritable)?;
    let parents = keys(parents);

    Ok(match entry {
        Some((key, value)) => entry_table_text(&parents, name, key, value)?,
        None => table_text(&parents, name, &[])?,
    })
}

/// The text of one table `entries` of the array of tables at `parents` and `key`: its
/// `[[header]]` line, then its entries and sub-tables.
pub(super) fn element_text(
    parents: &[&str],
    key: &str,
    entries: &[(String, Value)],
) -> Result<String, Fault> {
    let mut array = ArrayOfTables::new();
    let mut element = table(entries)?;

    element.set_implicit(false);
    array.push(element);

    Ok(document_text(parents, key, Item::ArrayOfTables(array)))
}

/// Whether a `[header]` table of `entries` writes a header of its own: unless it holds only
/// tables.
fn writes_header(entries: &[(String, Value)]) -> bool {
    entries.is_empty()
        || entries
            .iter()
            .any(|(_, item)| !matches!(item, Value::Map(_)))
}

/// Whether `items` is a non-empty sequence of maps, which an array of tables can hold.
pub(super) fn is_tables(items: &[Value]) -> bool {
    !items.is_empty() && items.iter().all(|item| matches!(item, Value::Map(_)))
}

/// `value` as a value: a map becomes an inline table.
pub(super) fn inline(value: &Value) -> Result<TomlValue, Fault> {
    let converted = match value {
        Value::Null => return Err(Fault::new(NULL)),
        Value::Bool(boolean) => TomlValue::from(*boolean),
        Value::Int(int) => {
            let int = i64::try_from(*int).map_err(|_| Fault::new(INT_OUT_OF_I64))?;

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

/// The text of a document that holds only `item`, at `parents` and `key`, below tables that
/// write no header.
fn document_text(parents: &[&str], key: &str, item: Item) -> String {
    let mut name = key;
    let mut item = item;
    let mut document = DocumentMut::new();

    for parent in parents.iter().rev() {
        let mut table = Table::new();

        table.set_implicit(true);
        table.insert(name, item);
        item = Item::Table(table);
        name = parent;
    }

    document.as_table_mut().insert(name, item);

    document.to_string()
}

/// `value` as a new item of a `[header]` table: a map becomes a `[header]` table too.
fn new_item(value: &Value) -> Result<Item, Fault> {
    match value {
        Value::Map(entries) => Ok(Item::Table(table(entries)?)),
        _ => Ok(Item::Value(inline(value)?)),
    }
}

/// `entries` as a `[header]` table. A table holding only tables is implicit, so it gets no
/// header of its own.
fn table(entries: &[(String, Value)]) -> Result<Table, Fault> {
    let mut table = Table::new();

    for (key, item) in entries {
        table.insert(key, new_item(item)?);
    }

    table.set_implicit(!writes_header(entries));

    Ok(table)
}
