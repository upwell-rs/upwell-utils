//! What replacing a table or an array of tables by a node of another kind changes: its
//! statements go, with the comments right above them, and the new node is written where its
//! first line was. Comments above a blank line are not about what follows them, so they stay
//! where they are. An array of tables set to tables keeps the tables it has and is resized.

use super::super::Value;
use super::layout::{Layout, Shape, StatementId};
use super::render::{Style, element_text, header_text, pair_text, table_text};
use super::set::{Refusal, dotted_entry, header_pair_text};
use super::splice::{Change, Insert, Splice};
use super::statement::{Line, Step, child, keys};

/// What setting `key` of the table at `table`, a table or an array of tables of shape `old`, to
/// `value` changes, when [`merge`](super::merge) does not merge `value` into it.
pub(super) fn replace(
    layout: &Layout<'_>,
    table: &[Step<'_>],
    key: &str,
    old: Shape,
    value: &Value,
) -> Result<Change, Refusal> {
    let path = child(table, key);
    let under = layout.under(&path);
    let first = under.first().copied().ok_or(Refusal::Unwritable)?;
    let mut splice = Splice::new(layout.line_count());

    match (old, value) {
        (Shape::Dotted, _) => {
            let anchor = layout.first_dotted_pair(&path).ok_or(Refusal::Unwritable)?;
            let keys = path
                .get(layout.statement(anchor).section_depth()..)
                .map(keys)
                .ok_or(Refusal::Unwritable)?;
            let spacing = layout.spacing(anchor).unwrap_or_default();
            let text = pair_text(&spacing, &keys, value, Style::Dotted)?;

            layout.drop_statements(&under, Some(anchor), &mut splice);
            layout.swap_statement(anchor, text, &mut splice);
        }
        (_, Value::Map(entries)) => {
            let text = table_text(&keys(table), key, entries)?;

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
    path: &[Step<'_>],
    value: &Value,
    under: &[StatementId],
    anchor: StatementId,
    splice: &mut Splice,
) -> Result<(), Refusal> {
    let ((key, _), table) = path.split_last().ok_or(Refusal::Unwritable)?;
    let shape = layout.shape(table).ok_or(Refusal::Unwritable)?;

    layout.drop_statements(under, Some(anchor), splice);

    match shape {
        Shape::Implicit => {
            let text = header_text(table, Some((key, value)))?;

            layout.swap_statement(anchor, text, splice);

            Ok(())
        }
        Shape::Dotted => {
            let (line, text) = dotted_entry(layout, table, key, value)?;

            move_statement(
                layout,
                anchor,
                &text,
                |moved| (line, Insert::plain(moved)),
                splice,
            );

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
    path: &[Step<'_>],
    value: &Value,
    under: &[StatementId],
    anchor: StatementId,
    splice: &mut Splice,
) -> Result<(), Refusal> {
    let ((key, _), table) = path.split_last().ok_or(Refusal::Unwritable)?;
    let shape = layout.shape(table).ok_or(Refusal::Unwritable)?;
    let text = header_pair_text(layout, table, shape, key, value)?;

    if layout.pair_fits_at(table, anchor, &layout.mark(under)) {
        layout.swap_statement(anchor, text, splice);
    } else {
        let place = |moved| layout.pair_slot(table, moved);

        move_statement(layout, anchor, &text, place, splice);
    }

    Ok(())
}

/// Deletes statement `anchor` and writes `text`, with the comments right above `anchor`, where
/// `place` puts it.
fn move_statement(
    layout: &Layout<'_>,
    anchor: StatementId,
    text: &str,
    place: impl FnOnce(String) -> (Line, Insert),
    splice: &mut Splice,
) {
    let moved = format!("{}{text}", layout.attached_text(anchor));
    let (line, insert) = place(moved);

    layout.drop_statement(anchor, splice);
    splice.insert(line, insert);
}

/// What resizing the array of tables at `path`, of `count` tables, to the tables `items`
/// changes, once its tables at the indexes both have are set: its tables past the end of `items`
/// go, and new ones follow its last.
pub(super) fn resize(
    layout: &Layout<'_>,
    path: &[Step<'_>],
    count: usize,
    items: &[Value],
) -> Result<Change, Refusal> {
    let ((key, _), table) = path.split_last().ok_or(Refusal::Unwritable)?;
    let parents = keys(table);
    let added = items
        .iter()
        .skip(count)
        .filter_map(|item| match item {
            Value::Map(entries) => Some(element_text(&parents, key, entries)),
            _ => None,
        })
        .collect::<Result<Vec<_>, _>>()?;
    let dropped: Vec<StatementId> = layout
        .under(path)
        .into_iter()
        .filter(|&id| {
            layout
                .statement(id)
                .index_at(path.len())
                .is_some_and(|index| index >= items.len())
        })
        .collect();
    let mut splice = Splice::new(layout.line_count());

    layout.drop_statements(&dropped, None, &mut splice);

    if !added.is_empty() {
        let insert = Insert::plain(added.join("\n")).spaced_before();

        splice.insert(layout.end_of(path), insert);
    }

    Ok(Change::Lines(splice))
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
