//! Where the entries of an inline table are in its text, in the order they are written, so an
//! edit changes the text of one of them and leaves the others, their comments included.
//!
//! The parser gives the place of each value. Around the values are only keys, commas, whitespace
//! and comments, which this reads itself. A comment on the line of the comma before it is about
//! the entry before that comma.

use std::ops::Range;

use toml_edit::{Document, InlineTable, Key, Value as TomlValue};

/// What the parser reads the text of an inline table as the value of.
const KEY: &str = "x = ";

/// An entry of an inline table: a value and the dotted keys that name it.
pub(super) struct Entry {
    /// The keys, from the table down.
    pub(super) keys: Vec<String>,
    /// The place of the keys.
    pub(super) key: Range<usize>,
    /// The place of the value.
    pub(super) value: Range<usize>,
    /// Where the text before the entry starts: after the comma or the brace before it.
    start: usize,
    /// Where the text after the entry ends: at the comma or the brace after it.
    end: usize,
    /// Whether a comma follows the entry.
    comma: bool,
}

/// The text of an inline table and its entries in the order they are written.
pub(super) struct Entries<'t> {
    pub(super) text: &'t str,
    pub(super) entries: Vec<Entry>,
}

impl<'t> Entries<'t> {
    /// The entries of the inline table `text`, or `None` when it is not one.
    pub(super) fn of(text: &'t str) -> Option<Self> {
        let document = Document::parse(format!("{KEY}{text}")).ok()?;
        let table = document.get("x")?.as_inline_table()?;
        let mut values = Vec::new();

        collect(table, &[], &mut values)?;
        values.sort_by_key(|(_, value)| value.start);

        let mut entries = Vec::with_capacity(values.len());
        let mut start = 1;

        for (keys, value) in values {
            let key_start = skip_blank(text, start);
            let key = text.get(key_start..value.start)?.trim_end();
            let key = key.strip_suffix('=')?.trim_end();
            let end = skip_blank(text, value.end);
            let comma = text.get(end..)?.starts_with(',');

            entries.push(Entry {
                keys,
                key: key_start..key_start + key.len(),
                value,
                start,
                end,
                comma,
            });
            start = end + 1;
        }

        Some(Self { text, entries })
    }

    /// The indexes of the entries at or below `path`, first to last.
    pub(super) fn under(&self, path: &[&str]) -> impl DoubleEndedIterator<Item = usize> {
        self.entries
            .iter()
            .enumerate()
            .filter(move |(_, entry)| {
                entry.keys.len() >= path.len() && entry.keys.iter().zip(path).all(|(l, r)| l == r)
            })
            .map(|(index, _)| index)
    }

    /// The text with `new` in `range`'s place.
    pub(super) fn replaced(&self, range: Range<usize>, new: &str) -> String {
        format!(
            "{}{new}{}",
            self.slice(0..range.start),
            self.slice(range.end..self.text.len())
        )
    }

    /// The first `count` keys of `entry` as they are written.
    pub(super) fn key_text(&self, entry: &Entry, count: usize) -> &'t str {
        let text = self.slice(entry.key.clone());
        let end = dots(text)
            .nth(count.saturating_sub(1))
            .unwrap_or(text.len());

        text.get(..end).unwrap_or(text).trim_end()
    }

    /// The text without the entries at `indexes`, in ascending order, each removed as
    /// [`without`](Self::without) does. The last goes first, so those before it keep their place,
    /// and only the one right before it may lose its comma.
    pub(super) fn without_all(self, indexes: &[usize]) -> Option<String> {
        let mut entries = self.entries;
        let mut text = self.text.to_string();

        for &index in indexes.iter().rev() {
            let table = Entries {
                text: &text,
                entries,
            };
            let left = table.without(index)?;

            entries = table.entries;
            entries.truncate(index);
            text = left;

            if let Some(last) = entries.last_mut() {
                last.end = skip_blank(&text, last.value.end);
                last.comma = text.get(last.end..)?.starts_with(',');
            }
        }

        Some(text)
    }

    /// The text without the entry at `index` and its comma, the comments right above it, and the
    /// one after it or its comma on their line. Any other comment stays, those on lines of their
    /// own between the entry and its comma too, and so do the entries around it. A blank line
    /// above it stays unless another follows, so a comment above that line does not end up right
    /// above the next entry.
    fn without(&self, index: usize) -> Option<String> {
        let entry = self.entries.get(index)?;
        let about_before = line_comment_end(self.text, entry.start);
        let cut = self.attached_from(about_before, entry.key.start);
        let after = if entry.comma {
            line_comment_end(self.text, entry.end + 1)
        } else {
            let tail = self.slice(entry.value.end..entry.end);

            entry.value.end + line_ends(tail).next().unwrap_or(0)
        };
        let comma_before = !entry.comma && index > 0;
        let before = entry.start - usize::from(comma_before);
        let mut left = self.slice(0..before).to_string();
        let mut right = self.slice(after..self.text.len());

        left.push_str(self.slice(entry.start..cut));

        if let Some((comments, rest)) = self.below(entry, right) {
            left.push_str(&comments);
            right = rest;
        } else if let Some(next) = next_line(right) {
            let kept = left.trim_end_matches([' ', '\t']);
            let kept = kept.strip_suffix('\n').unwrap_or(&left);

            if next.is_empty() || next.starts_with(['\r', '\n', '}']) {
                left.truncate(kept.strip_suffix('\r').unwrap_or(kept).len());
            }
        } else if self.slice(cut..entry.key.start).contains('\n') {
            let line = right.trim_start_matches([' ', '\t']);

            if !line.starts_with('}') {
                left.push_str(&self.new_line(entry));
                right = line;
            } else if about_before > entry.start {
                left.push_str(self.new_line(entry).trim_end_matches([' ', '\t']));
                right = line;
            }
        }

        left.push_str(right);

        let inner = left.strip_prefix('{')?.strip_suffix('}')?;

        Some(match inner.trim() {
            "" => "{}".to_string(),
            _ => left,
        })
    }

    /// The text with the entry `new` after the one at `index`, on a line of its own when that
    /// entry is, or as the first entry when the table has none. It goes right below the line it
    /// follows, above the comments there, so that it never counts as the entry they are about.
    pub(super) fn with(&self, index: Option<usize>, new: &str) -> String {
        let entry = index.and_then(|index| self.entries.get(index));
        let (from, comma_before, comma_after) = match entry {
            Some(entry) if entry.comma => (entry.end + 1, "", ","),
            Some(entry) => (entry.value.end, ",", ""),
            None if self.text.contains('#') => (1, "", ""),
            None => return format!("{{ {new} }}"),
        };
        let at = line_comment_end(self.text, from);
        let rest = self.slice(at..self.text.len());
        let before = match entry {
            Some(entry) => self.slice(entry.start..entry.key.start),
            None => self.slice(at..skip_space(self.text, at)),
        };
        let space = if at > from || before.contains('\n') {
            self.line_like(before)
        } else {
            " ".to_string()
        };

        format!(
            "{}{comma_before}{}{space}{new}{comma_after}{rest}",
            self.slice(0..from),
            self.slice(from..at),
        )
    }

    /// The comments on lines of their own between the value of `entry` and its comma, from the
    /// line break before them, and `right`, the text after the entry, to go after them. A blank
    /// line keeps them from ending up right above the next entry.
    fn below(&self, entry: &Entry, right: &'t str) -> Option<(String, &'t str)> {
        let tail = self.slice(entry.value.end..entry.end);
        let tail = tail.get(line_ends(tail).next()?..)?;
        let last = tail.rfind('#').filter(|_| entry.comma)?;
        let (comments, space) = tail.split_at_checked(last + line_end(tail.get(last..)?))?;
        let next = next_line(right);
        let line = next.unwrap_or(right).trim_start_matches([' ', '\t']);
        let blank = next.is_none() && space.matches('\n').count() > 1;
        let mut comments = comments.to_string();

        if !blank && !line.starts_with(['\r', '\n', '}']) {
            comments.extend(space.split_inclusive('\n').next());
        }

        if next.is_some() {
            return Some((comments, right));
        }

        comments.push_str(space);

        Some((comments, line))
    }

    /// A line break and the indentation of `entry`, when it is on a line of its own.
    fn new_line(&self, entry: &Entry) -> String {
        self.line_like(self.slice(entry.start..entry.key.start))
    }

    /// A line break and the indentation that `before`, the space before an entry or a comment,
    /// ends with.
    fn line_like(&self, before: &str) -> String {
        let indent = before.rsplit_once('\n').map_or("", |(_, indent)| indent);
        let line_break = if self.text.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };

        format!("{line_break}{indent}")
    }

    /// Where the line break before the comments right above the key at `key` is: the comments
    /// after the last blank line from `from`. The key itself when it follows on the same line.
    fn attached_from(&self, from: usize, key: usize) -> usize {
        let above = self.slice(from..key);
        let mut breaks = line_ends(above);
        let Some(mut cut) = breaks.next() else {
            return from;
        };
        let mut line = cut;

        for next in breaks {
            if above
                .get(line..next)
                .is_some_and(|line| line.trim().is_empty())
            {
                cut = next;
            }

            line = next;
        }

        from + cut
    }

    /// The text at `range`.
    fn slice(&self, range: Range<usize>) -> &'t str {
        self.text.get(range).unwrap_or_default()
    }
}

/// `key` as an inline table writes it.
pub(super) fn key_repr(key: &str) -> String {
    Key::new(key).display_repr().into_owned()
}

/// Adds the values of `table`, at the dotted keys `at`, to `values`, each with its keys and its
/// place in the text of the table the walk started at. `None` when one has no place.
fn collect(
    table: &InlineTable,
    at: &[String],
    values: &mut Vec<(Vec<String>, Range<usize>)>,
) -> Option<()> {
    for (key, value) in table {
        let keys: Vec<String> = at.iter().cloned().chain([key.to_string()]).collect();

        match value {
            TomlValue::InlineTable(child) if child.is_dotted() => collect(child, &keys, values)?,
            _ => {
                let span = value.span()?;
                let start = span.start.checked_sub(KEY.len())?;

                values.push((keys, start..span.end.checked_sub(KEY.len())?));
            }
        }
    }

    Some(())
}

/// The places of the dots between the dotted keys `text`.
fn dots(text: &str) -> impl Iterator<Item = usize> {
    let mut quote = None;
    let mut escaped = false;

    text.char_indices().filter_map(move |(at, c)| {
        match quote {
            Some('"') if escaped => escaped = false,
            Some('"') if c == '\\' => escaped = true,
            Some(open) if c == open => quote = None,
            None if matches!(c, '"' | '\'') => quote = Some(c),
            None if c == '.' => return Some(at),
            _ => {}
        }

        None
    })
}

/// The place of the first character of `text` from `from` that is not in whitespace or a
/// comment.
fn skip_blank(text: &str, from: usize) -> usize {
    let mut at = from;

    loop {
        at = skip_space(text, at);

        match text.get(at..) {
            Some(comment) if comment.starts_with('#') => at += line_end(comment),
            _ => return at,
        }
    }
}

/// The place of the first character of `text` from `from` that is not whitespace.
fn skip_space(text: &str, from: usize) -> usize {
    let rest = text.get(from..).unwrap_or_default();

    from + rest.len() - rest.trim_start().len()
}

/// The end of the comment of `text` that starts on the line of `from` with only spaces before
/// it, or `from` when there is none.
fn line_comment_end(text: &str, from: usize) -> usize {
    let rest = text.get(from..).unwrap_or_default();

    if rest.trim_start_matches([' ', '\t']).starts_with('#') {
        from + line_end(rest)
    } else {
        from
    }
}

/// The line of `text` after the first, without its indentation, when the first is blank.
fn next_line(text: &str) -> Option<&str> {
    let (line, rest) = text.split_once('\n')?;

    line.trim()
        .is_empty()
        .then(|| rest.trim_start_matches([' ', '\t']))
}

/// The length of the first line of `text`, without its line break.
fn line_end(text: &str) -> usize {
    line_ends(text).next().unwrap_or(text.len())
}

/// Where each line of `text` that has a line break ends, before the break.
fn line_ends(text: &str) -> impl Iterator<Item = usize> {
    text.match_indices('\n').map(|(at, _)| {
        let crlf = text.get(..at).is_some_and(|line| line.ends_with('\r'));

        at - usize::from(crlf)
    })
}
