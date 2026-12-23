//! Removing a key: deleting its entries and their separators, and the lines they leave empty.

use super::document::Walk;
use super::locate::{Entry, Style, Table};
use super::splice::Splices;
use crate::FormatError;

/// The splices that remove the walk's path, the key `last` under the keys `parents`, or `None`
/// when the document does not hold it.
///
/// A repeated key loses every entry, since `ron` reads the last one. A struct that loses
/// its every field becomes the empty map `{}`, because `ron` reads `()` as a unit and `Name()`
/// as an empty sequence, never as an empty table.
pub(super) fn plan(
    walk: &Walk<'_>,
    last: &str,
    parents: &[&str],
) -> Result<Option<Splices>, FormatError> {
    let Some(root) = walk.root()? else {
        return Ok(None);
    };
    let Some(mut table) = walk.table(root)? else {
        return Ok(None);
    };

    for segment in parents {
        let Some(found) = table.entry(segment) else {
            return Ok(None);
        };
        let child = found.value;
        let Some(inner) = walk.table(child)? else {
            return Ok(None);
        };

        table = inner;
    }

    let doomed: Vec<usize> = table
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.name == last)
        .map(|(index, _)| index)
        .collect();

    if doomed.is_empty() {
        return Ok(None);
    }

    let mut splices = Splices::default();

    for (index, entry) in table.entries.iter().enumerate() {
        if doomed.contains(&index) {
            delete_entry(walk, &table, (index, entry), &doomed, &mut splices)?;
        }
    }

    if table.style == Style::Struct && doomed.len() == table.entries.len() {
        let Table { head, close, .. } = table;

        splices.replace(head, "{");
        splices.replace(close, "}");
    }

    Ok(Some(splices))
}

/// Deletes `entry`, at `index` of `table`, with its separator: its own comma, or, for a last
/// entry without one, the comma of the last entry before it that stays. Lines left with
/// nothing on them go too, including a `//` comment after the entry on its line.
fn delete_entry(
    walk: &Walk<'_>,
    table: &Table,
    (index, entry): (usize, &Entry),
    doomed: &[usize],
    splices: &mut Splices,
) -> Result<(), FormatError> {
    let layout = walk.layout;
    let range = entry.start()..entry.end;
    let lines = walk.readable(layout.whole_lines(range.clone()))?;
    let kept_comma = table
        .entries
        .iter()
        .enumerate()
        .take(index)
        .rev()
        .find(|(before, _)| !doomed.contains(before))
        .and_then(|(_, before)| before.comma.clone());

    match (entry.comma.is_some(), kept_comma, lines) {
        (false, Some(comma), Some(lines)) => {
            splices.delete(comma);
            splices.delete(lines);
        }
        (false, Some(comma), None) => splices.delete(comma.start..range.end),
        (_, _, Some(lines)) => splices.delete(lines),
        (_, _, None) => splices.delete(range.start..walk.readable(layout.skip_spaces(range.end))?),
    }

    Ok(())
}
