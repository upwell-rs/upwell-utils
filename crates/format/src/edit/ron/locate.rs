//! The structure of a lexed RON document: its root value, and the tables a path walks through,
//! classified exactly as `ron` reads them.
//!
//! `ron` reads a map (`{ "key": … }`) and a struct with named fields (`Name(field: …)` or
//! `(field: …)`) as a table, sees through `Some(…)`, reads a number range as a table of `start`
//! and `end`, and reads everything else (tuples, `()`, `Name()`, unit names, scalars, sequences)
//! as something other than a table.

use std::ops::Range;

use super::lex::{Kind, Token};
use super::read::key_text;

/// A token's place in the document's token list, as opposed to a byte offset into its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TokenIndex(usize);

impl TokenIndex {
    /// The token at `index` in document order.
    const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Its place in document order.
    const fn index(self) -> usize {
        self.0
    }

    /// The token `count` places after this one.
    const fn after(self, count: usize) -> Self {
        Self(self.0.saturating_add(count))
    }
}

/// A value: the tokens from `first` up to, not including, `end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Value {
    first: TokenIndex,
    end: TokenIndex,
}

/// How a table writes its keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Style {
    /// `Name(field: …)` or `(field: …)`: identifiers.
    Struct,
    /// `{ "key": … }`: quoted keys, or scalars in their natural text.
    Map,
}

/// A table of the document and its entries, in document order.
#[derive(Debug)]
pub(super) struct Table {
    pub(super) style: Style,
    /// From the start of the value to the end of its opening bracket: `Name(`, `Some(`, `(` or
    /// `{`.
    pub(super) head: Range<usize>,
    /// The closing bracket.
    pub(super) close: Range<usize>,
    pub(super) entries: Vec<Entry>,
}

impl Table {
    /// The last entry named `name`, the one `ron` reads when a key repeats.
    pub(super) fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().rev().find(|entry| entry.name == name)
    }
}

/// One `key: value` of a table.
#[derive(Debug)]
pub(super) struct Entry {
    /// The key as `ron` reads it.
    pub(super) name: String,
    /// The key's text.
    pub(super) key: Range<usize>,
    pub(super) value: Value,
    /// The comma after the value, when there is one.
    pub(super) comma: Option<Range<usize>>,
    /// Where the entry ends: after its comma, or after its value.
    pub(super) end: usize,
}

impl Entry {
    /// Where the entry starts: at its key.
    pub(super) fn start(&self) -> usize {
        self.key.start
    }
}

/// What a value is, for a path that walks into it.
#[derive(Debug)]
pub(super) enum Node {
    Table(Table),
    /// A number range: a table to `ron`, but not one the editor writes into.
    Range,
    /// Anything that is not a table.
    Other,
}

/// The document is not shaped as the editor expects valid RON to be.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Malformed;

/// A lexed document, ready to be walked.
pub(super) struct Structure<'a> {
    text: &'a str,
    tokens: &'a [Token],
}

impl<'a> Structure<'a> {
    pub(super) fn new(text: &'a str, tokens: &'a [Token]) -> Self {
        Self { text, tokens }
    }

    /// The byte span of `value`.
    pub(super) fn span(&self, value: Value) -> Result<Range<usize>, Malformed> {
        let tokens = self.tokens_of(value)?;
        let (Some(first), Some(last)) = (tokens.first(), tokens.last()) else {
            return Err(Malformed);
        };

        Ok(first.start..last.end)
    }

    /// The kind and text of `value` when it is a single token.
    pub(super) fn single(&self, value: Value) -> Option<(Kind, &'a str)> {
        match self.tokens_of(value).ok()? {
            [token] => Some((token.kind, self.text.get(token.span())?)),
            _ => None,
        }
    }

    /// The document's value after its `#![…]` attributes, or `None` when it has none.
    pub(super) fn root(&self) -> Result<Option<Value>, Malformed> {
        let at = self.attributes_end()?;

        if at.index() == self.tokens.len() {
            return Ok(None);
        }

        Ok(Some(Value {
            first: at,
            end: self.value_end(at),
        }))
    }

    /// Whether the document's `#![enable(…)]` attributes name the extension `name`.
    pub(super) fn enables(&self, name: &str) -> bool {
        let end = self.attributes_end().map_or(0, TokenIndex::index);

        (0..end).any(|index| self.is(TokenIndex::new(index), Kind::Ident, name))
    }

    /// What `value` is.
    pub(super) fn node(&self, value: Value) -> Result<Node, Malformed> {
        let first = value.first;
        let tokens = self.tokens_of(value)?;
        let token = tokens.first().ok_or(Malformed)?;
        let opens = first.after(1) < value.end && self.is(first.after(1), Kind::Open, "(");
        let ranged = tokens.iter().any(|token| token.kind == Kind::Range);

        match token.kind {
            Kind::Open if self.is(first, Kind::Open, "{") => self.table(first, first, Style::Map),
            Kind::Open if self.is_struct(first) => self.table(first, first, Style::Struct),
            Kind::Ident if opens && self.is_struct(first.after(1)) => {
                self.table(first, first.after(1), Style::Struct)
            }
            Kind::Ident if opens && self.is(first, Kind::Ident, "Some") => {
                let inner = first.after(2);

                if inner >= value.end || self.kind(inner) == Some(Kind::Close) {
                    return Ok(Node::Other);
                }

                self.node(Value {
                    first: inner,
                    end: self.value_end(inner),
                })
            }
            Kind::Number | Kind::Range | Kind::Punct if ranged => Ok(Node::Range),
            _ => Ok(Node::Other),
        }
    }

    /// What `Some(…)` holds: the value between its brackets, without a trailing comma, or `None`
    /// when `value` is not a `Some(…)` of one value.
    pub(super) fn some_inner(&self, value: Value) -> Option<Value> {
        let first = value.first;

        if !self.is(first, Kind::Ident, "Some") || !self.is(first.after(1), Kind::Open, "(") {
            return None;
        }

        let close = self.closing(first.after(1)).ok()?;
        let inner = first.after(2);
        let end = self.value_end(inner);
        let only = end == close || (self.kind(end) == Some(Kind::Comma) && end.after(1) == close);

        (inner < end && only && close.after(1) == value.end).then_some(Value { first: inner, end })
    }

    /// The identifier `value` starts with, such as a struct's name, or `None` when it starts
    /// with something else.
    pub(super) fn name(&self, value: Value) -> Option<&'a str> {
        let token = self.tokens_of(value).ok()?.first()?;

        (token.kind == Kind::Ident)
            .then(|| self.text.get(token.span()))
            .flatten()
    }

    /// The items of `value` when it is opened by `open`, `[` for a sequence or `(` for a tuple,
    /// which may follow a name.
    pub(super) fn items(&self, value: Value, open: &str) -> Option<Vec<Value>> {
        let named = open == "(" && self.kind(value.first) == Some(Kind::Ident);
        let first = value.first.after(usize::from(named));

        self.is(first, Kind::Open, open).then_some(())?;

        let close = self.closing(first).ok()?;
        let mut items = Vec::new();
        let mut at = first.after(1);

        while at < close {
            let end = self.value_end(at);

            if end == at {
                return None;
            }

            items.push(Value { first: at, end });
            at = match self.kind(end) {
                Some(Kind::Comma) => end.after(1),
                _ => end,
            };
        }

        (close.after(1) == value.end).then_some(items)
    }

    /// The tokens of `value`.
    fn tokens_of(&self, value: Value) -> Result<&'a [Token], Malformed> {
        self.tokens
            .get(value.first.index()..value.end.index())
            .ok_or(Malformed)
    }

    /// The first token after the document's `#![…]` attributes.
    fn attributes_end(&self) -> Result<TokenIndex, Malformed> {
        let mut at = TokenIndex::new(0);

        while self.is(at, Kind::Punct, "#") {
            if !self.is(at.after(1), Kind::Punct, "!") || !self.is(at.after(2), Kind::Open, "[") {
                return Err(Malformed);
            }

            at = self.closing(at.after(2))?.after(1);
        }

        Ok(at)
    }

    /// Whether the token at `index` is of `kind` and reads `text`.
    fn is(&self, index: TokenIndex, kind: Kind, text: &str) -> bool {
        self.tokens
            .get(index.index())
            .is_some_and(|token| token.kind == kind && self.text.get(token.span()) == Some(text))
    }

    /// The kind of the token at `index`, or `None` past the last token.
    fn kind(&self, index: TokenIndex) -> Option<Kind> {
        self.tokens.get(index.index()).map(|token| token.kind)
    }

    /// The token at `index`.
    fn token(&self, index: TokenIndex) -> Result<Token, Malformed> {
        self.tokens.get(index.index()).copied().ok_or(Malformed)
    }

    /// Whether the `(` at `open` starts a struct with named fields, as `ron` decides it: its
    /// first token is an identifier followed by `:`.
    fn is_struct(&self, open: TokenIndex) -> bool {
        self.kind(open.after(1)) == Some(Kind::Ident)
            && self.kind(open.after(2)) == Some(Kind::Colon)
    }

    /// The end of the value starting at `first`: the next `,` or closing bracket outside
    /// brackets, or the end of the document.
    fn value_end(&self, first: TokenIndex) -> TokenIndex {
        self.scan(first, Kind::Comma)
    }

    /// The index of the first `stop` or closing bracket at the depth of `first`.
    fn scan(&self, first: TokenIndex, stop: Kind) -> TokenIndex {
        let mut depth = 0_usize;

        for (index, token) in self.tokens.iter().enumerate().skip(first.index()) {
            match token.kind {
                Kind::Open => depth += 1,
                Kind::Close if depth == 0 => return TokenIndex::new(index),
                Kind::Close => depth -= 1,
                kind if kind == stop && depth == 0 => return TokenIndex::new(index),
                _ => {}
            }
        }

        TokenIndex::new(self.tokens.len())
    }

    /// The bracket that closes the one at `open`.
    fn closing(&self, open: TokenIndex) -> Result<TokenIndex, Malformed> {
        let close = self.scan(open.after(1), Kind::Close);

        match self.kind(close) {
            Some(Kind::Close) => Ok(close),
            _ => Err(Malformed),
        }
    }

    /// The table whose value starts at token `first` and whose entries open at `open`.
    fn table(&self, first: TokenIndex, open: TokenIndex, style: Style) -> Result<Node, Malformed> {
        let mut entries = Vec::new();
        let mut at = open.after(1);

        loop {
            match self.kind(at) {
                Some(Kind::Close) => break,
                Some(_) => {}
                None => return Err(Malformed),
            }

            let entry = self.entry(at, style)?;

            at = match &entry.comma {
                Some(_) => entry.value.end.after(1),
                None => entry.value.end,
            };

            entries.push(entry);
        }

        Ok(Node::Table(Table {
            style,
            head: self.token(first)?.start..self.token(open)?.end,
            close: self.token(at)?.span(),
            entries,
        }))
    }

    /// The entry whose key starts at token `first`.
    fn entry(&self, first: TokenIndex, style: Style) -> Result<Entry, Malformed> {
        let colon = match style {
            Style::Struct if self.kind(first) == Some(Kind::Ident) => first.after(1),
            Style::Struct => return Err(Malformed),
            Style::Map => self.scan(first, Kind::Colon),
        };

        if colon == first || self.kind(colon) != Some(Kind::Colon) {
            return Err(Malformed);
        }

        let key = self.span(Value { first, end: colon })?;
        let text = self.text.get(key.clone()).ok_or(Malformed)?;
        let name = match style {
            Style::Struct => text.strip_prefix("r#").unwrap_or(text).to_string(),
            Style::Map => map_key(text)?,
        };
        let value = Value {
            first: colon.after(1),
            end: self.value_end(colon.after(1)),
        };
        let value_end = self.span(value)?.end;
        let comma = match self.token(value.end)? {
            token if token.kind == Kind::Comma => Some(token.span()),
            token if token.kind == Kind::Close => None,
            _ => return Err(Malformed),
        };

        Ok(Entry {
            name,
            key,
            value,
            end: comma.as_ref().map_or(value_end, |comma| comma.end),
            comma,
        })
    }
}

/// A map key as `ron` reads it: a plain string's text, or, for anything else (escapes, raw
/// strings, characters, numbers, booleans), the key `ron` itself reads from a map of one.
fn map_key(key: &str) -> Result<String, Malformed> {
    if let Some(plain) = key
        .strip_prefix('"')
        .and_then(|key| key.strip_suffix('"'))
        .filter(|inner| !inner.contains(['\\', '"']))
    {
        return Ok(plain.to_string());
    }

    key_text(key).ok_or(Malformed)
}
