//! Whether an edited document reads as the edit meant: the node it set holds the new value, or
//! the node it removed is gone. An edit whose text reads otherwise, such as a value written into
//! another table, is refused rather than written.

use toml_edit::{Document, Item, TableLike, Value as TomlValue};

use super::super::Value;

/// Whether the node at the non-empty `path` of `document` holds `value`.
pub(super) fn holds(document: &Document<String>, path: &[&str], value: &Value) -> bool {
    find(document, path).is_some_and(|item| item_holds(item, value))
}

/// Whether `document` has no node at the non-empty `path`.
pub(super) fn lacks(document: &Document<String>, path: &[&str]) -> bool {
    find(document, path).is_none()
}

/// The node at the non-empty `path` of `document`, found through tables and inline tables.
fn find<'d>(document: &'d Document<String>, path: &[&str]) -> Option<&'d Item> {
    let (first, rest) = path.split_first()?;
    let mut item = document.as_table().get(first)?;

    for key in rest {
        item = item.as_table_like()?.get(key)?;
    }

    (!item.is_none()).then_some(item)
}

/// Whether `item` holds `value`.
fn item_holds(item: &Item, value: &Value) -> bool {
    match (item, value) {
        (Item::Value(toml), _) => value_holds(toml, value),
        (Item::Table(table), Value::Map(entries)) => table_holds(table, entries),
        (Item::ArrayOfTables(array), Value::Seq(items)) => {
            array.len() == items.len()
                && array.iter().zip(items).all(|(table, item)| match item {
                    Value::Map(entries) => table_holds(table, entries),
                    _ => false,
                })
        }
        _ => false,
    }
}

/// Whether the value `toml` holds `value`.
pub(super) fn value_holds(toml: &TomlValue, value: &Value) -> bool {
    match (toml, value) {
        (TomlValue::Boolean(boolean), Value::Bool(expected)) => boolean.value() == expected,
        (TomlValue::Integer(int), Value::Int(expected)) => i128::from(*int.value()) == *expected,
        (TomlValue::Float(float), Value::Float(expected)) => same_float(*float.value(), *expected),
        (TomlValue::String(text), Value::Str(expected)) => text.value() == expected,
        (TomlValue::Array(array), Value::Seq(items)) => {
            array.len() == items.len()
                && array
                    .iter()
                    .zip(items)
                    .all(|(toml, item)| value_holds(toml, item))
        }
        (TomlValue::InlineTable(table), Value::Map(entries)) => table_holds(table, entries),
        _ => false,
    }
}

/// Whether `left` and `right` are the same float: the sign of zero counts, and NaN is equal to
/// NaN.
fn same_float(left: f64, right: f64) -> bool {
    left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan())
}

/// Whether `table` holds exactly the keys of `entries`, each with its value.
fn table_holds(table: &dyn TableLike, entries: &[(String, Value)]) -> bool {
    table.len() == entries.len()
        && entries
            .iter()
            .all(|(key, value)| table.get(key).is_some_and(|item| item_holds(item, value)))
}
