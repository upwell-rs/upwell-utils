//! RON's tokens, with their byte spans: what the editor needs to find a value without reading
//! it. Whitespace and comments are skipped, so the text between two tokens is always trivia.

use std::ops::Range;

/// What a token is, as far as finding values goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// `(`, `[` or `{`.
    Open,
    /// `)`, `]` or `}`.
    Close,
    Comma,
    Colon,
    /// An identifier, raw (`r#type`) or not.
    Ident,
    /// A string or byte string, raw or not.
    Str,
    /// A character or byte literal.
    Char,
    Number,
    /// A number range such as `1..3` or `..`, which RON reads as a table of `start` and `end`.
    Range,
    /// `#`, `!`, `=`, `+` or `-`.
    Punct,
}

/// A token and where it is in the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Token {
    pub(super) kind: Kind,
    pub(super) start: usize,
    pub(super) end: usize,
}

impl Token {
    /// The byte range of the token.
    pub(super) fn span(self) -> Range<usize> {
        self.start..self.end
    }
}

/// Text the lexer does not recognize, at the byte offset where its token or comment starts.
/// The reason never quotes the text.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct LexError {
    pub(super) offset: usize,
    pub(super) reason: &'static str,
}

/// The tokens of `text`, in order.
pub(super) fn lex(text: &str) -> Result<Vec<Token>, LexError> {
    let mut lexer = Lexer { text, at: 0 };
    let mut tokens = Vec::new();

    while let Some(token) = lexer.next()? {
        tokens.push(token);
    }

    Ok(tokens)
}

/// RON's whitespace, as `ron` skips it.
fn is_space(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t'
            | '\n'
            | '\r'
            | '\x0B'
            | '\x0C'
            | '\u{85}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// A character that can start an identifier.
fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

/// A character of an identifier after its first.
fn is_ident_continue(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// A character of a raw identifier, after `r#`.
fn is_raw_ident_char(c: char) -> bool {
    matches!(c, '.' | '+' | '-') || is_ident_continue(c)
}

/// Whether `text` is a plain identifier, keyword or not.
pub(super) fn is_ident(text: &str) -> bool {
    text.chars().next().is_some_and(is_ident_start) && text.chars().all(is_ident_continue)
}

/// Whether `text` can follow `r#` as a raw identifier.
pub(super) fn is_raw_ident(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_raw_ident_char)
}

/// A cursor over the text being lexed: `at` is the byte offset of the next token or trivia,
/// always on a character boundary.
struct Lexer<'a> {
    text: &'a str,
    at: usize,
}

impl Lexer<'_> {
    /// The text not lexed yet.
    fn rest(&self) -> &str {
        self.text.get(self.at..).unwrap_or_default()
    }

    /// The next character.
    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    /// An error at the cursor.
    fn error(&self, reason: &'static str) -> LexError {
        LexError {
            offset: self.at,
            reason,
        }
    }

    /// Moves past every leading character that `keep` accepts.
    fn skip_while(&mut self, keep: impl Fn(char) -> bool) {
        let len = self
            .rest()
            .find(|c: char| !keep(c))
            .unwrap_or(self.rest().len());

        self.at += len;
    }

    /// The next token, or `None` at the end of the text.
    fn next(&mut self) -> Result<Option<Token>, LexError> {
        self.skip_trivia()?;

        let start = self.at;
        let Some(c) = self.peek() else {
            return Ok(None);
        };
        let kind = self.token(c).map_err(|error| LexError {
            offset: start,
            ..error
        })?;

        Ok(Some(Token {
            kind,
            start,
            end: self.at,
        }))
    }

    /// Moves past whitespace and comments.
    fn skip_trivia(&mut self) -> Result<(), LexError> {
        loop {
            self.skip_while(is_space);

            if self.rest().starts_with("//") {
                self.skip_while(|c| c != '\n');
            } else if self.rest().starts_with("/*") {
                self.block_comment()?;
            } else {
                return Ok(());
            }
        }
    }

    /// Moves past a block comment, nested ones included.
    fn block_comment(&mut self) -> Result<(), LexError> {
        let start = self.at;
        let mut depth = 0_usize;

        loop {
            let rest = self.rest();

            if rest.starts_with("/*") {
                depth += 1;
                self.at += 2;
            } else if rest.starts_with("*/") {
                depth -= 1;
                self.at += 2;

                if depth == 0 {
                    return Ok(());
                }
            } else if let Some(c) = rest.chars().next() {
                self.at += c.len_utf8();
            } else {
                return Err(LexError {
                    offset: start,
                    reason: "unclosed block comment",
                });
            }
        }
    }

    /// Moves past the token that starts with `c`, and names its kind.
    fn token(&mut self, c: char) -> Result<Kind, LexError> {
        let rest = self.rest();

        if rest.starts_with("b'") {
            self.at += 1;
            return self.quoted('\'', Kind::Char);
        }

        if rest.starts_with("b\"") {
            self.at += 1;
            return self.quoted('"', Kind::Str);
        }

        if rest.starts_with("br\"") || rest.starts_with("br#") {
            self.at += 2;
            return self.raw_string();
        }

        if rest.starts_with("r\"") || rest.starts_with("r#\"") || rest.starts_with("r##") {
            self.at += 1;
            return self.raw_string();
        }

        if rest.starts_with("r#") {
            self.at += 2;
            self.skip_while(is_raw_ident_char);
            return Ok(Kind::Ident);
        }

        if rest.starts_with("..") || c.is_ascii_digit() || rest.starts_with('.') {
            return Ok(self.number());
        }

        if is_ident_start(c) {
            self.skip_while(is_ident_continue);
            return Ok(Kind::Ident);
        }

        let kind = match c {
            '(' | '[' | '{' => Kind::Open,
            ')' | ']' | '}' => Kind::Close,
            ',' => Kind::Comma,
            ':' => Kind::Colon,
            '#' | '!' | '=' | '+' | '-' => Kind::Punct,
            '"' => return self.quoted('"', Kind::Str),
            '\'' => return self.quoted('\'', Kind::Char),
            _ => return Err(self.error("unexpected character")),
        };

        self.at += c.len_utf8();

        Ok(kind)
    }

    /// A string or character from its opening `quote` to the closing one, skipping escapes.
    fn quoted(&mut self, quote: char, kind: Kind) -> Result<Kind, LexError> {
        let mut chars = self.rest().char_indices().skip(1);

        while let Some((offset, c)) = chars.next() {
            if c == '\\' {
                chars.next();
            } else if c == quote {
                self.at += offset + 1;
                return Ok(kind);
            }
        }

        Err(self.error("unclosed string"))
    }

    /// A raw string from its `#`s and opening quote, after the `r`, to the closing quote and as
    /// many `#`s.
    fn raw_string(&mut self) -> Result<Kind, LexError> {
        let hashes = self.rest().len() - self.rest().trim_start_matches('#').len();

        if !self
            .rest()
            .get(hashes..)
            .is_some_and(|rest| rest.starts_with('"'))
        {
            return Err(self.error("malformed raw string"));
        }

        let close = format!("\"{}", "#".repeat(hashes));
        let body = hashes + 1;
        let Some(len) = self.rest().get(body..).and_then(|rest| rest.find(&close)) else {
            return Err(self.error("unclosed raw string"));
        };

        self.at += body + len + close.len();

        Ok(Kind::Str)
    }

    /// A number in any of RON's notations (`0x1F`, `1_000`, `1.5e-3`, `.5`, `1u8`), or a range.
    fn number(&mut self) -> Kind {
        let start = self.at;
        let hex = self.rest().starts_with("0x") || self.rest().starts_with("0X");
        let mut previous = '\0';

        while let Some(c) = self.peek() {
            let exponent_sign = !hex && matches!(c, '+' | '-') && matches!(previous, 'e' | 'E');

            if !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.') || exponent_sign) {
                break;
            }

            previous = c;
            self.at += 1;
        }

        if self
            .text
            .get(start..self.at)
            .is_some_and(|text| text.contains(".."))
        {
            Kind::Range
        } else {
            Kind::Number
        }
    }
}
