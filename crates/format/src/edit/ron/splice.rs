//! Changing the text in place: replacements of byte ranges applied together, and the layout of
//! the lines around them (indentation, line breaks, trailing comments).

use std::ops::Range;

use super::locate::Malformed;

/// One replacement of a byte range of the text; an insertion when the range is empty.
#[derive(Debug)]
struct Splice {
    range: Range<usize>,
    text: String,
}

/// Replacements planned against one text, applied together so every range stays valid.
#[derive(Debug, Default)]
pub(super) struct Splices(Vec<Splice>);

impl Splices {
    pub(super) fn replace(&mut self, range: Range<usize>, text: impl Into<String>) {
        self.0.push(Splice {
            range,
            text: text.into(),
        });
    }

    pub(super) fn insert(&mut self, at: usize, text: impl Into<String>) {
        self.replace(at..at, text);
    }

    pub(super) fn delete(&mut self, range: Range<usize>) {
        self.replace(range, "");
    }

    /// `text` with every replacement applied. Insertions at one offset land in the order they
    /// were planned, and overlapping deletions merge into one. A range that is not a range of
    /// `text` between characters is [`Malformed`].
    pub(super) fn apply(self, text: &str) -> Result<String, Malformed> {
        let mut edited = text.to_string();
        let mut splices = self.0;
        let mut merged: Vec<Splice> = Vec::with_capacity(splices.len());

        splices.sort_by_key(|splice| splice.range.start);

        for splice in splices {
            match merged.last_mut() {
                Some(last)
                    if splice.range.start < last.range.end
                        && last.text.is_empty()
                        && splice.text.is_empty() =>
                {
                    last.range.end = last.range.end.max(splice.range.end);
                }
                _ => merged.push(splice),
            }
        }

        for splice in merged.into_iter().rev() {
            if edited.get(splice.range.clone()).is_none() {
                return Err(Malformed);
            }

            edited.replace_range(splice.range, &splice.text);
        }

        Ok(edited)
    }
}

/// The lines of a text, for placing an edit among them.
#[derive(Clone, Copy)]
pub(super) struct Layout<'a> {
    pub(super) text: &'a str,
}

impl<'a> Layout<'a> {
    /// The text's line break: `\r\n` when it uses it anywhere, else `\n`.
    pub(super) fn newline(self) -> &'static str {
        if self.text.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        }
    }

    /// The text of `range`.
    pub(super) fn slice(self, range: Range<usize>) -> Result<&'a str, Malformed> {
        self.text.get(range).ok_or(Malformed)
    }

    /// The text from `at` to the end.
    fn rest(self, at: usize) -> Result<&'a str, Malformed> {
        self.slice(at..self.text.len())
    }

    /// The offset where the line holding `at` starts.
    pub(super) fn line_start(self, at: usize) -> Result<usize, Malformed> {
        let before = self.slice(0..at)?;

        Ok(before.rfind('\n').map_or(0, |newline| newline + 1))
    }

    /// The leading spaces and tabs of the line holding `at`.
    pub(super) fn indent(self, at: usize) -> Result<&'a str, Malformed> {
        let line = self.rest(self.line_start(at)?)?;
        let len = line.len() - line.trim_start_matches([' ', '\t']).len();

        line.get(..len).ok_or(Malformed)
    }

    /// Whether only spaces and tabs come before `at` on its line.
    fn starts_line(self, at: usize) -> Result<bool, Malformed> {
        let before = self.slice(self.line_start(at)?..at)?;

        Ok(before.chars().all(|c| matches!(c, ' ' | '\t')))
    }

    /// `at` moved past the spaces and tabs that follow it.
    pub(super) fn skip_spaces(self, at: usize) -> Result<usize, Malformed> {
        let rest = self.rest(at)?;

        Ok(at + rest.len() - rest.trim_start_matches([' ', '\t']).len())
    }

    /// The offset of the line break ending the line holding `at`, or the end of the text, when
    /// only spaces, tabs and a `//` comment follow `at` on it.
    pub(super) fn line_break(self, at: usize) -> Result<Option<usize>, Malformed> {
        let at = self.skip_spaces(at)?;
        let rest = self.rest(at)?;
        let line = rest.split('\n').next().unwrap_or_default();
        let tail = line.trim_end_matches('\r');

        Ok((tail.is_empty() || tail.starts_with("//")).then(|| at + tail.len()))
    }

    /// The whole lines holding `range`, line breaks included, when nothing else is on them but
    /// spaces, tabs and a trailing `//` comment.
    pub(super) fn whole_lines(
        self,
        range: Range<usize>,
    ) -> Result<Option<Range<usize>>, Malformed> {
        if !self.starts_line(range.start)? {
            return Ok(None);
        }

        let Some(end) = self.line_break(range.end)? else {
            return Ok(None);
        };
        let rest = self.rest(end)?;
        let after = if rest.starts_with("\r\n") {
            2
        } else {
            usize::from(rest.starts_with('\n'))
        };

        Ok(Some(self.line_start(range.start)?..end + after))
    }

    /// `rendered` laid out at `indent`: every line after its first indented, with the text's
    /// line break. `ron` breaks lines with `\r\n` on Windows, so either break is read as one;
    /// a string's own line breaks are escaped, never raw.
    pub(super) fn indented(self, rendered: &str, indent: &str) -> String {
        rendered
            .replace("\r\n", "\n")
            .replace('\n', &format!("{}{indent}", self.newline()))
    }
}
