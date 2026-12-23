//! Map keys that name unit variants, such as `{Fast: 1}`, which `ron` reads as units without
//! their names: the editor reads them through a copy of the text that quotes each one.

use std::borrow::Cow;

use ron::error::{Position, SpannedError};

use super::lex::{Kind, Token, lex};
use super::write::KEYWORDS;
use crate::Location;

/// A bracket the token scan is inside.
#[derive(Clone, Copy)]
struct Frame {
    /// A `{ … }` map.
    map: bool,
    /// Whether the next identifier is a map key, or the inside of a `Some(…)` of one.
    key: bool,
}

/// The document's text with every unit variant map key quoted, and where it grew.
pub(super) struct Named<'a> {
    pub(super) text: Cow<'a, str>,
    /// The offset in `text` after each quoted key, and the bytes the quotes added before it.
    grown: Vec<(usize, usize)>,
}

impl<'a> Named<'a> {
    /// `text` with every map key that is a unit variant's name, bare or inside `Some(…)`,
    /// written as the string of that name. A text that does not lex is kept as it is.
    pub(super) fn new(text: &'a str) -> Self {
        let keys = lex(text)
            .map(|tokens| unit_keys(text, &tokens))
            .unwrap_or_default();

        if keys.is_empty() {
            Self {
                text: Cow::Borrowed(text),
                grown: Vec::new(),
            }
        } else {
            quote(text, &keys)
        }
    }

    /// `error`, an error in the quoted text, located in the text as written.
    pub(super) fn relocate(&self, original: &str, mut error: SpannedError) -> SpannedError {
        error.span.start = self.position(original, error.span.start);
        error.span.end = self.position(original, error.span.end);

        error
    }

    /// The position in `original` of `position` in the quoted text.
    fn position(&self, original: &str, position: Position) -> Position {
        let offset = offset_of(&self.text, position);
        let grown: usize = self
            .grown
            .iter()
            .filter(|(end, _)| *end <= offset)
            .map(|(_, by)| by)
            .sum();
        let Location { line, column } =
            Location::of_offset(original.as_bytes(), offset.saturating_sub(grown));

        Position { line, col: column }
    }
}

/// The identifiers of `tokens` that are map keys naming a unit variant: in a map's key
/// position, bare or inside `Some(…)`, not a keyword, and not followed by a bracket.
fn unit_keys(text: &str, tokens: &[Token]) -> Vec<Token> {
    let mut frames: Vec<Frame> = Vec::new();
    let mut keys = Vec::new();
    let mut after_some = false;

    for (index, token) in tokens.iter().enumerate() {
        let word = text.get(token.span()).unwrap_or_default();
        let in_key = frames.last().is_some_and(|frame| frame.key);
        let opens = tokens
            .get(index + 1)
            .is_some_and(|next| next.kind == Kind::Open);

        match token.kind {
            Kind::Open => frames.push(Frame {
                map: word == "{",
                key: word == "{" || (after_some && word == "("),
            }),
            Kind::Close => {
                frames.pop();
            }
            Kind::Comma | Kind::Colon => {
                if let Some(frame) = frames.last_mut().filter(|frame| frame.map) {
                    frame.key = token.kind == Kind::Comma;
                }
            }
            Kind::Ident if in_key && !opens && !KEYWORDS.contains(&word) => keys.push(*token),
            _ => {}
        }

        after_some = in_key && token.kind == Kind::Ident && word == "Some";
    }

    keys
}

/// `text` with each of `keys`, identifier tokens, written as the string of its name.
fn quote<'a>(text: &str, keys: &[Token]) -> Named<'a> {
    let mut quoted = String::with_capacity(text.len() + 2 * keys.len());
    let mut grown = Vec::with_capacity(keys.len());
    let mut at = 0;

    for key in keys {
        let name = text.get(key.span()).unwrap_or_default();
        let string = ron::to_string(name.strip_prefix("r#").unwrap_or(name)).unwrap_or_default();

        quoted.push_str(text.get(at..key.start).unwrap_or_default());
        quoted.push_str(&string);
        at = key.end;
        grown.push((quoted.len(), string.len().saturating_sub(name.len())));
    }

    quoted.push_str(text.get(at..).unwrap_or_default());

    Named {
        text: Cow::Owned(quoted),
        grown,
    }
}

/// The byte offset of `position`, a line and a column in characters, in `text`.
fn offset_of(text: &str, position: Position) -> usize {
    let line_start: usize = text
        .split_inclusive('\n')
        .take(position.line.saturating_sub(1))
        .map(str::len)
        .sum();
    let line = text.get(line_start..).unwrap_or_default();
    let column = line
        .char_indices()
        .nth(position.col.saturating_sub(1))
        .map_or(line.len(), |(offset, _)| offset);

    line_start + column
}
