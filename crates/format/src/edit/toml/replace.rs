//! What replacing a table or an array of tables changes: its statements go, with the comments
//! right above them, and the new node is written where its first line was. Comments above a
//! blank line are not about what follows them, so they stay where they are.

use super::super::Value;
use super::layout::{Layout, Shape};
use super::render::{
    Style, element_text, entry_table_text, is_tables, pair_text, table_text, writes_header,
};
use super::set::{Refusal, dotted_entry};
use super::splice::{Change, Insert, Splice};
use super::statement::StatementId;

/// What setting `key` of the table at `table`, a table or an array of tables of shape `old`, to
/// `value` changes.
pub(super) fn replace(
    layout: &Layout<'_>,
    table: &[&str],
    key: &str,
    old: Shape,
    value: &Value,
) -> Result<Change, Refusal> {
    let path: Vec<&str> = table.iter().copied().chain([key]).collect();
    let under = layout.under(&path);
    let first = under.first().copied().ok_or(Refusal::Unwritable)?;
    let mut splice = Splice::new(layout.line_count());

    match (old, value) {
        (Shape::Tables(count), Value::Seq(items)) if is_tables(items) => {
            tables(layout, &path, count, items, &under, &mut splice)?;
        }
        (Shape::Dotted, _) => {
            let anchor = layout.first_dotted_pair(&path).ok_or(Refusal::Unwritable)?;
            let keys = path
                .get(layout.statement(anchor).section_depth()..)
                .ok_or(Refusal::Unwritable)?;
            let spacing = layout.spacing(anchor).unwrap_or_default();
            let text = pair_text(&spacing, keys, value, Style::Dotted)?;

            layout.drop_statements(&under, Some(anchor), &mut splice);
            layout.swap_statement(anchor, text, &mut splice);
        }
        (Shape::Header, Value::Map(entries)) => {
            let anchor = own_header(layout, &under, path.len())?;
            let text = table_text(table, key, entries)?;

            layout.drop_statements(&under, Some(anchor), &mut splice);

            if writes_header(entries) {
                write_body(layout, anchor, &text, &mut splice);
            } else {
                layout.swap_statement(anchor, text, &mut splice);
            }
        }
        (_, Value::Map(entries)) => {
            let text = table_text(table, key, entries)?;

            layout.drop_statements(&under, Some(first), &mut splice);
            layout.swap_statement(first, text, &mut splice);
        }
        _ => {
            let anchor = match old {
                Shape::Header => own_header(layout, &under, path.len())?,
                _ => first,
            };

            to_value(layout, &path, value, &under, anchor, &mut splice)?;
        }
    }

    Ok(Change::Lines(splice))
}

/// Replaces the table or array of tables at `path`, written by the statements `under`, with the
/// value `value`, written where its line `anchor` was when the table that holds it reaches there,
/// else after that table's last entry with the comments right above `anchor`. A table with no
/// header of its own gets one in place of `anchor`; a dotted table gets a dotted key after its
/// last one, with the comments right above `anchor`.
fn to_value(
    layout: &Layout<'_>,
    path: &[&str],
    value: &Value,
    under: &[StatementId],
    anchor: StatementId,
    splice: &mut Splice,
) -> Result<(), Refusal> {
    let (key, table) = path.split_last().ok_or(Refusal::Unwritable)?;
    let shape = layout.shape(table).ok_or(Refusal::Unwritable)?;

    layout.drop_statements(under, Some(anchor), splice);

    match shape {
        Shape::Implicit => {
            let (name, parents) = table.split_last().ok_or(Refusal::Unwritable)?;
            let text = entry_table_text(parents, name, key, value)?;

            layout.swap_statement(anchor, text, splice);

            Ok(())
        }
        Shape::Dotted => {
            let (line, text) = dotted_entry(layout, table, key, value)?;
            let moved = format!("{}{text}", layout.attached_text(anchor));

            layout.drop_statement(anchor, splice);
            splice.insert(line, Insert::plain(moved));

            Ok(())
        }
        _ => into_table(layout, path, value, under, anchor, splice),
    }
}

/// Writes `value` at `path` as a key-value entry of the root or the `[header]` table that holds
/// it: in place of statement `anchor` when that table reaches there once the statements `under`
/// are deleted, else after its last entry with the comments right above `anchor`.
fn into_table(
    layout: &Layout<'_>,
    path: &[&str],
    value: &Value,
    under: &[StatementId],
    anchor: StatementId,
    splice: &mut Splice,
) -> Result<(), Refusal> {
    let (key, table) = path.split_last().ok_or(Refusal::Unwritable)?;
    let shape = layout.shape(table).ok_or(Refusal::Unwritable)?;
    let spacing = layout.sibling_spacing(table, shape);
    let text = pair_text(&spacing, &[key], value, Style::Header)?;

    if layout.pair_fits_at(table, anchor, &layout.mark(under)) {
        layout.swap_statement(anchor, text, splice);
    } else {
        let moved = format!("{}{text}", layout.attached_text(anchor));
        let (line, insert) = layout.pair_slot(table, moved);

        layout.drop_statement(anchor, splice);
        splice.insert(line, insert);
    }

    Ok(())
}

/// Replaces the array of tables at `path`, of `count` tables written by the statements `under`,
/// with the tables `items`. Each table at an index both have keeps its `[[header]]` line, with
/// the new entries below it; the tables past the end of `items` go, and new ones follow the last.
fn tables(
    layout: &Layout<'_>,
    path: &[&str],
    count: usize,
    items: &[Value],
    under: &[StatementId],
    splice: &mut Splice,
) -> Result<(), Refusal> {
    let (key, table) = path.split_last().ok_or(Refusal::Unwritable)?;
    let added = items
        .iter()
        .skip(count)
        .filter_map(|item| match item {
            Value::Map(entries) => Some(element_text(table, key, entries)),
            _ => None,
        })
        .collect::<Result<Vec<_>, _>>()?;

    for index in 0..count {
        let element: Vec<StatementId> = under
            .iter()
            .copied()
            .filter(|&id| layout.statement(id).index_at(path.len()) == Some(index))
            .collect();

        match items.get(index) {
            Some(Value::Map(entries)) => {
                let anchor = own_header(layout, &element, path.len())?;
                let text = element_text(table, key, entries)?;

                layout.drop_statements(&element, Some(anchor), splice);
                write_body(layout, anchor, &text, splice);
            }
            _ => layout.drop_statements(&element, None, splice),
        }
    }

    if !added.is_empty() {
        let insert = Insert::plain(added.join("\n")).spaced_before();

        splice.insert(layout.end_of(path), insert);
    }

    Ok(())
}

/// Writes `text` but its first line, the header line `anchor` already has, below `anchor`.
fn write_body(layout: &Layout<'_>, anchor: StatementId, text: &str, splice: &mut Splice) {
    let body = text.split_once('\n').map_or("", |(_, body)| body);

    if !body.is_empty() {
        splice.insert(
            layout.statement(anchor).lines.end,
            Insert::plain(body.to_string()),
        );
    }
}

/// The header, among the statements `under`, of the table at a path of `depth` keys.
fn own_header(
    layout: &Layout<'_>,
    under: &[StatementId],
    depth: usize,
) -> Result<StatementId, Refusal> {
    under
        .iter()
        .copied()
        .find(|&id| {
            let statement = layout.statement(id);

            statement.is_header() && statement.depth() == depth
        })
        .ok_or(Refusal::Unwritable)
}
