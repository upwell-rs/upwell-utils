//! Edits inside an inline table (`{ a = 1 }`), each a change of the text of the entry it names:
//! the entries around it keep their text, order and comments. A map set onto an inline table
//! merges into it key by key.

use toml_edit::Value as TomlValue;

use super::super::{Value, tree};
use super::entries::{Entries, key_repr};
use super::merge::stale;
use super::render::inline;
use super::set::Refusal;
use super::verify::value_holds;

/// The node at a path of an inline table.
enum Node {
    /// None.
    Absent,
    /// The value of the entry at this index.
    Value(usize),
    /// A table written only as the dotted keys below it.
    Dotted,
}

/// The value written as `text` set to `value`: unchanged when it holds `value`, merged into when
/// both are tables.
pub(super) fn set_value(text: &str, value: &Value) -> Result<String, Refusal> {
    let old: TomlValue = text.parse().map_err(|_| Refusal::Unwritable)?;

    if value_holds(&old, value) {
        return Ok(text.to_string());
    }

    match (old, value) {
        (TomlValue::InlineTable(_), Value::Map(entries)) => merge(text, &[], entries),
        _ => Ok(inline(value)?.to_string()),
    }
}

/// The inline table `text` with the node at the non-empty `path` below it set to `value`,
/// creating missing tables.
pub(super) fn set(text: &str, path: &[&str], value: &Value) -> Result<String, Refusal> {
    let table = Entries::of(text).ok_or(Refusal::NotAMap)?;

    for depth in 1..=path.len() {
        let (at, rest) = path.split_at(depth);

        match node(&table, at) {
            Node::Absent => return insert(&table, at, &tree::nest(rest, value)),
            Node::Value(index) => {
                let place = table.entries[index].value.clone();
                let old = &text[place.clone()];
                let new = if rest.is_empty() {
                    set_value(old, value)?
                } else {
                    set(old, rest, value)?
                };

                return Ok(table.replaced(place, &new));
            }
            Node::Dotted if rest.is_empty() => {
                return match value {
                    Value::Map(entries) => merge(text, at, entries),
                    _ => collapse(text, at, at, &inline(value)?.to_string()),
                };
            }
            Node::Dotted => {}
        }
    }

    Err(Refusal::Unwritable)
}

/// The inline table `text` without the node at the non-empty `path` below it, or `None` when it
/// holds none. A dotted table this leaves empty is written as `{}`.
pub(super) fn remove(text: &str, path: &[&str]) -> Result<Option<String>, Refusal> {
    let Some(table) = Entries::of(text) else {
        return Ok(None);
    };

    for depth in 1..=path.len() {
        let (at, rest) = path.split_at(depth);

        match node(&table, at) {
            Node::Absent => return Ok(None),
            Node::Value(index) if !rest.is_empty() => {
                let place = table.entries[index].value.clone();
                let new = remove(&text[place.clone()], rest)?;

                return Ok(new.map(|new| table.replaced(place, &new)));
            }
            _ if !rest.is_empty() => {}
            _ => return delete(&table, at).map(Some),
        }
    }

    Ok(None)
}

/// What `table` holds at the non-empty `path`, whose parents are the table itself or dotted.
fn node(table: &Entries<'_>, path: &[&str]) -> Node {
    match table.under(path).next() {
        None => Node::Absent,
        Some(index) if table.entries[index].keys.len() == path.len() => Node::Value(index),
        Some(_) => Node::Dotted,
    }
}

/// The inline table `text` with `entries` merged into its table at `at`, itself or a dotted
/// table, key by key: a key it holds is set in place, a new key goes after its last entry, and a
/// key `entries` lacks is removed.
fn merge(text: &str, at: &[&str], entries: &[(String, Value)]) -> Result<String, Refusal> {
    let table = Entries::of(text).ok_or(Refusal::Unwritable)?;
    let held = table
        .under(at)
        .filter_map(|index| table.entries[index].keys.get(at.len()))
        .map(String::as_str);
    let stale = stale(held, entries);
    let mut merged = text.to_string();

    for (key, value) in entries {
        merged = set(&merged, &below(at, key), value)?;
    }

    if entries.is_empty() && !at.is_empty() {
        return collapse(text, at, at, "{}");
    }

    let table = Entries::of(&merged).ok_or(Refusal::Unwritable)?;
    let deleted: Vec<usize> = table
        .under(at)
        .filter(|index| {
            table.entries[*index]
                .keys
                .get(at.len())
                .is_some_and(|key| stale.contains(key))
        })
        .collect();

    table.without_all(&deleted).ok_or(Refusal::Unwritable)
}

/// The path of `key` in the table at `at`.
fn below<'k>(at: &[&'k str], key: &'k str) -> Vec<&'k str> {
    at.iter().copied().chain([key]).collect()
}

/// `table` with `value` at the non-empty `path`, which it does not hold, after the last entry of
/// the table that holds it.
fn insert(table: &Entries<'_>, path: &[&str], value: &Value) -> Result<String, Refusal> {
    let (key, parents) = path.split_last().ok_or(Refusal::Unwritable)?;
    let last = table.under(parents).next_back();
    let mut keys = key_repr(key);

    if let Some(last) = last.filter(|_| !parents.is_empty()) {
        let written = table.key_text(&table.entries[last], parents.len());

        keys = format!("{written}.{keys}");
    }

    table
        .with(last, &format!("{keys} = {}", inline(value)?))
        .ok_or(Refusal::Unwritable)
}

/// `table` without its node at the non-empty `path`.
fn delete(table: &Entries<'_>, path: &[&str]) -> Result<String, Refusal> {
    let (_, parents) = path.split_last().ok_or(Refusal::Unwritable)?;
    let emptied = !parents.is_empty() && table.under(parents).count() == table.under(path).count();

    if emptied {
        return collapse(table.text, path, parents, "{}");
    }

    delete_under(table.text, path, 0)
}

/// The inline table `text` with the entries at or below `path` replaced by one, in the place of
/// the first of them: `value` at `at`, which is `path` or its parent.
fn collapse(text: &str, path: &[&str], at: &[&str], value: &str) -> Result<String, Refusal> {
    let text = delete_under(text, path, 1)?;
    let table = Entries::of(&text).ok_or(Refusal::Unwritable)?;
    let first = table.under(path).next().ok_or(Refusal::Unwritable)?;
    let entry = &table.entries[first];
    let key = table.key_text(entry, at.len());
    let equals = &text[entry.key.end..entry.value.start];

    Ok(table.replaced(
        entry.key.start..entry.value.end,
        &format!("{key}{equals}{value}"),
    ))
}

/// The inline table `text` without the entries at or below `path`, but for the first `kept`.
fn delete_under(text: &str, path: &[&str], kept: usize) -> Result<String, Refusal> {
    let table = Entries::of(text).ok_or(Refusal::Unwritable)?;
    let deleted: Vec<usize> = table.under(path).skip(kept).collect();

    table.without_all(&deleted).ok_or(Refusal::Unwritable)
}
