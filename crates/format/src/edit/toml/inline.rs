//! Edits inside an inline table (`{ a = 1 }`), which keep its spacing.

use toml_edit::{InlineTable, RawString, Value as TomlValue};

use super::super::check::Fault;
use super::super::{Value, tree};
use super::render::inline;
use super::set::Refusal;

/// Sets the node at the non-empty `path` below the inline table `table` to `value`, creating
/// missing tables.
pub(super) fn set(table: &mut TomlValue, path: &[&str], value: &Value) -> Result<(), Refusal> {
    let Some((last, parents)) = path.split_last() else {
        return Err(Refusal::Unwritable);
    };
    let Some(mut table) = table.as_inline_table_mut() else {
        return Err(Refusal::NotAMap);
    };

    for (depth, segment) in parents.iter().enumerate() {
        if !table.contains_key(segment) {
            let nested = tree::nest(&path[depth + 1..], value);

            return set_in(table, segment, &nested).map_err(Refusal::Fault);
        }

        table = match table.get_mut(segment) {
            Some(TomlValue::InlineTable(child)) => child,
            _ => return Err(Refusal::NotAMap),
        };
    }

    set_in(table, last, value).map_err(Refusal::Fault)
}

/// Removes the node at the non-empty `path` below the inline table `table`. `false` when it
/// holds none.
pub(super) fn remove(table: &mut TomlValue, path: &[&str]) -> bool {
    let Some((last, parents)) = path.split_last() else {
        return false;
    };
    let Some(mut table) = table.as_inline_table_mut() else {
        return false;
    };

    for segment in parents {
        table = match table.get_mut(segment) {
            Some(TomlValue::InlineTable(child)) => child,
            _ => return false,
        };
    }

    remove_from(table, last)
}

/// Sets `key` of `table` to `value`: in place, keeping the spacing around it, when the table
/// holds it, else as a new last entry.
fn set_in(table: &mut InlineTable, key: &str, value: &Value) -> Result<(), Fault> {
    let mut new = inline(value)?;

    if let Some(old) = table.get_mut(key) {
        *new.decor_mut() = std::mem::take(old.decor_mut());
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

/// Removes `key` from `table`, handing the space before the closing brace to the new last entry
/// when the removed one was last.
fn remove_from(table: &mut InlineTable, key: &str) -> bool {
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

/// Takes the space before the closing brace off the last entry of `table`, for the entry added
/// after it.
fn take_closing_space(table: &mut InlineTable) -> Option<RawString> {
    let (_, last) = table.iter_mut().last()?;
    let closing = last.decor().suffix().cloned();

    last.decor_mut().set_suffix("");

    closing
}
