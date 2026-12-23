//! Edits inside an inline table (`{ a = 1 }`), which keep its spacing. A map set onto an inline
//! table merges into it key by key.

use toml_edit::{InlineTable, RawString, Value as TomlValue};

use super::super::check::Fault;
use super::super::{Value, tree};
use super::render::inline;
use super::set::Refusal;
use super::verify::value_holds;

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
    match table.as_inline_table_mut() {
        Some(table) => remove_below(table, path),
        None => false,
    }
}

/// Removes the node at `path` below `table`, writing a dotted table it leaves empty as `{}`.
fn remove_below(table: &mut InlineTable, path: &[&str]) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return false;
    };

    if rest.is_empty() {
        return remove_from(table, first);
    }

    let Some(TomlValue::InlineTable(child)) = table.get_mut(first) else {
        return false;
    };
    let removed = remove_below(child, rest);

    show_emptied(child);

    removed
}

/// Merges `entries` into `table` key by key: a key it holds is set in place, a new key goes
/// after its last entry, and a key `entries` lacks is removed.
pub(super) fn merge(table: &mut InlineTable, entries: &[(String, Value)]) -> Result<(), Fault> {
    let stale: Vec<String> = table
        .iter()
        .map(|(key, _)| key)
        .filter(|key| entries.iter().all(|(new, _)| new != key))
        .map(str::to_string)
        .collect();

    for (key, value) in entries {
        set_in(table, key, value)?;
    }

    for key in stale {
        remove_from(table, &key);
    }

    show_emptied(table);

    Ok(())
}

/// Writes `table` as `{}` instead of dotted keys when it is empty, since an empty dotted table
/// is written as nothing.
fn show_emptied(table: &mut InlineTable) {
    if table.is_empty() && table.is_dotted() {
        table.set_dotted(false);
    }
}

/// Sets `key` of `table` to `value`: in place when the table holds it, else as a new last entry.
fn set_in(table: &mut InlineTable, key: &str, value: &Value) -> Result<(), Fault> {
    match table.get_mut(key) {
        Some(old) => replace_in(old, value),
        None => append_to(table, key, value),
    }
}

/// Sets the entry `old` to `value`, keeping the spacing around it: unchanged when it holds
/// `value`, merged into when both are tables.
fn replace_in(old: &mut TomlValue, value: &Value) -> Result<(), Fault> {
    if value_holds(old, value) {
        return Ok(());
    }

    if let (TomlValue::InlineTable(table), Value::Map(entries)) = (&mut *old, value) {
        return merge(table, entries);
    }

    let mut new = inline(value)?;

    *new.decor_mut() = std::mem::take(old.decor_mut());
    *old = new;

    Ok(())
}

/// Adds `key` = `value` to `table`, which does not hold `key`, after its last entry, with the
/// space before the closing brace.
fn append_to(table: &mut InlineTable, key: &str, value: &Value) -> Result<(), Fault> {
    let new = inline(value)?;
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
