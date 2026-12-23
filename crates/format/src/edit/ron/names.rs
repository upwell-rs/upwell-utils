//! Map keys that name unit variants, such as `{Fast: 1}`, which `ron` reads as units without
//! their names: the editor reads them through a copy of the text that quotes each one.

use std::borrow::Cow;
use std::collections::HashMap;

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
    /// Where a key in it is.
    place: Place,
}

/// Where a map key is: keys with the same name at the same place are the same path segment.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Place {
    /// The index of the token that opens the map.
    map: usize,
    /// How many `Some(…)` the key is inside.
    somes: usize,
}

/// A map key that is a string or a unit variant's name, bare or inside `Some(…)`.
struct NamedKey {
    token: Token,
    place: Place,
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
            .map(|tokens| {
                named_keys(text, &tokens)
                    .into_iter()
                    .map(|key| key.token)
                    .filter(|token| token.kind == Kind::Ident)
                    .collect::<Vec<_>>()
            })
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

/// The first key of a map in `tokens` that is a unit variant's name while an earlier key of that
/// map is a string of the same name, or the other way around. Quoting the names hides the
/// difference from the reader.
pub(super) fn collision(text: &str, tokens: &[Token]) -> Option<Token> {
    let mut kinds = HashMap::new();

    named_keys(text, tokens)
        .into_iter()
        .find(|NamedKey { token, place }| {
            let word = text.get(token.span()).unwrap_or_default();
            let name = match token.kind {
                Kind::Ident => Some(unraw(word).to_string()),
                _ => ron::from_str(word).ok(),
            };

            name.is_some_and(|name| {
                *kinds.entry((*place, name)).or_insert(token.kind) != token.kind
            })
        })
        .map(|key| key.token)
}

/// The name of the identifier `word`, raw (`r#type`) or not.
fn unraw(word: &str) -> &str {
    word.strip_prefix("r#").unwrap_or(word)
}

/// The keys of the maps in `tokens` that are strings, or identifiers naming a unit variant: in a
/// map's key position, bare or inside `Some(…)`, not a keyword, and not followed by a bracket.
fn named_keys(text: &str, tokens: &[Token]) -> Vec<NamedKey> {
    let mut frames: Vec<Frame> = Vec::new();
    let mut keys = Vec::new();
    let mut after_some = false;

    for (index, token) in tokens.iter().enumerate() {
        let word = text.get(token.span()).unwrap_or_default();
        let place = frames.last().map(|frame| frame.place).unwrap_or_default();
        let in_key = frames.last().is_some_and(|frame| frame.key);
        let opens = tokens
            .get(index + 1)
            .is_some_and(|next| next.kind == Kind::Open);

        match token.kind {
            Kind::Open if word == "{" => frames.push(Frame {
                map: true,
                key: true,
                place: Place {
                    map: index,
                    somes: 0,
                },
            }),
            Kind::Open => frames.push(Frame {
                map: false,
                key: after_some && word == "(",
                place: Place {
                    somes: place.somes + 1,
                    ..place
                },
            }),
            Kind::Close => {
                frames.pop();
            }
            Kind::Comma | Kind::Colon => {
                if let Some(frame) = frames.last_mut().filter(|frame| frame.map) {
                    frame.key = token.kind == Kind::Comma;
                }
            }
            Kind::Str if in_key => keys.push(NamedKey {
                token: *token,
                place,
            }),
            Kind::Ident if in_key && !opens && !KEYWORDS.contains(&word) => keys.push(NamedKey {
                token: *token,
                place,
            }),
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
        let string = ron::to_string(unraw(name)).unwrap_or_default();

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
