//! What removing a node changes in the text: its statements go, with the comments right above
//! them, and a table it leaves empty is shown by a header of its own.

use super::inline;
use super::layout::{Layout, Shape, StatementId};
use super::render::header_text;
use super::set::{Refusal, parse_value};
use super::splice::{Change, Insert, Splice};
use super::statement::{Step, keys};

/// What removing the node at the non-empty `path` of `layout` changes, or `None` when the
/// document holds none there.
pub(super) fn remove(layout: &Layout<'_>, path: &[Step<'_>]) -> Result<Option<Change>, Refusal> {
    let Some((_, parents)) = path.split_last() else {
        return Ok(None);
    };

    for depth in 0..parents.len() {
        let at = &path[..=depth];

        match layout.shape(at) {
            Some(Shape::Header | Shape::Implicit | Shape::Dotted) => {}
            Some(Shape::Inline) => return remove_inline(layout, at, &keys(&path[depth + 1..])),
            _ => return Ok(None),
        }
    }

    match layout.shape(path) {
        Some(_) => removed(layout, path, parents).map(Some),
        None => Ok(None),
    }
}

/// What removing the node at `path`, in the table at `parents`, changes.
fn removed(
    layout: &Layout<'_>,
    path: &[Step<'_>],
    parents: &[Step<'_>],
) -> Result<Change, Refusal> {
    let under = layout.under(path);
    let mut splice = Splice::new(layout.line_count());

    layout.drop_statements(&under, None, &mut splice);

    if needs_header(layout, parents) {
        show_emptied(layout, parents, &under, &mut splice)?;
    }

    Ok(Change::Lines(splice))
}

/// What removing `rest` below the inline table at `at` changes: the inline table, written again
/// with its spacing.
fn remove_inline(
    layout: &Layout<'_>,
    at: &[Step<'_>],
    rest: &[&str],
) -> Result<Option<Change>, Refusal> {
    let (span, mut edited) = parse_value(layout, at)?;

    if !inline::remove(&mut edited, rest) {
        return Ok(None);
    }

    Ok(Some(Change::Value {
        span,
        text: edited.to_string(),
    }))
}

/// Whether removing the only entry of the table at `table` leaves it empty with no header of
/// its own (a dotted or implicit table), so it needs one to still read as a table.
fn needs_header(layout: &Layout<'_>, table: &[Step<'_>]) -> bool {
    matches!(layout.shape(table), Some(Shape::Dotted | Shape::Implicit))
        && layout.entries(table) == 1
}

/// Writes a header for the table at `table`, which removing the node written by the statements
/// `under` leaves empty. The header goes in place of the first removed line when no entry below
/// it would move into the table, else after the last table below the one that holds its lines.
fn show_emptied(
    layout: &Layout<'_>,
    table: &[Step<'_>],
    under: &[StatementId],
    splice: &mut Splice,
) -> Result<(), Refusal> {
    let anchor = under.first().copied().ok_or(Refusal::Unwritable)?;
    let text = header_text(table, None)?;

    if layout.header_fits_at(anchor, &layout.mark(under)) {
        splice.insert(layout.statement(anchor).lines.start, Insert::plain(text));
    } else {
        let section = table
            .get(..layout.statement(anchor).section_depth())
            .ok_or(Refusal::Unwritable)?;

        splice.insert(layout.end_of(section), Insert::plain(text).spaced_before());
    }

    Ok(())
}
