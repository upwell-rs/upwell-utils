//! `JsonDocument`: the editor of the JSON family (`Json`, `SonicJson` and `Json5`), through
//! `jsonc-parser`, which keeps comments and layout.

mod names;

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstInputValue, CstObject, CstObjectProp, CstRootNode};

use self::names::NameStyle;

use super::{Document, Edit, Value, check, tree};
use crate::{Format, FormatError, FormatId, Limits, Location};

/// How a dialect writes a new key.
#[derive(Clone, Copy)]
pub(super) enum Keys {
    /// In double quotes, as JSON requires.
    AlwaysQuoted,
    /// In the style of its siblings' keys, as JSON5 allows.
    LikeSiblings,
}

/// What one format of the JSON family writes. Every dialect reads the lenient syntax.
struct Dialect {
    /// The format, for errors.
    format: FormatId,
    /// What the format writes.
    limits: Limits,
    /// How a new key is written.
    keys: Keys,
}

/// A JSON, sonic-rs JSON or JSON5 document open for editing, as each of those formats'
/// [`Edit`] opens it.
///
/// The text opens with comments, unquoted and single-quoted keys, trailing commas and the other
/// JSON5 extensions allowed, whatever the format, and everything an edit does not touch is
/// written back as it was read: comments, whitespace and key order. A set of an existing key
/// replaces only its value. A new key goes at the end of its object, indented like its siblings;
/// an object written on one line is spread over several first. A removed key takes its comma and
/// the comments on its own line with it.
///
/// What an edit writes is the format's: JSON writes strict JSON, with quoted keys and no
/// non-finite float, and JSON5 writes a new key without quotes, or in single quotes, when the
/// object's first key is written that way.
pub struct JsonDocument {
    root: CstRootNode,
    dialect: &'static Dialect,
    /// The added properties whose keys are written in another style than the editor's double
    /// quotes. They are restyled when the document is finished, since the syntax tree can only
    /// look a key up while it is quoted.
    restyled: Vec<(NameStyle, CstObjectProp)>,
}

impl JsonDocument {
    /// Parses `text` with the lenient options. An empty text is a new, empty document.
    fn open(text: &str, dialect: &'static Dialect) -> Result<Self, FormatError> {
        let root = CstRootNode::parse(text, &options()).map_err(|error| {
            let location = Location::of_offset(text.as_bytes(), error.range().start);

            FormatError::syntax(dialect.format)
                .with_location(location)
                .with_reason("the text is not well formed")
        })?;

        Ok(Self {
            root,
            dialect,
            restyled: Vec::new(),
        })
    }

    /// The root object, created in an empty document, or `None` when the root is another value.
    fn root_object(&self) -> Option<CstObject> {
        match self.root.value() {
            Some(_) => self.root.object_value(),
            None => Some(self.root.object_value_or_set()),
        }
    }

    /// Adds `key` with `value` as the last property of `object`, its keys to be written in the
    /// style of the object's first key.
    fn append(&mut self, object: &CstObject, key: &str, value: &Value) {
        let style = NameStyle::of(object, self.dialect.keys);
        let added = object.append(key, input(value));

        if style != NameStyle::Double {
            self.restyled.push((style, added));
        }
    }
}

/// `value` as a node to insert.
fn input(value: &Value) -> CstInputValue {
    match value {
        Value::Null => CstInputValue::Null,
        Value::Bool(boolean) => CstInputValue::Bool(*boolean),
        Value::Int(int) => CstInputValue::Number(int.to_string()),
        Value::Float(float) => CstInputValue::Number(number(*float)),
        Value::Str(text) => CstInputValue::String(text.clone()),
        Value::Seq(items) => CstInputValue::Array(items.iter().map(input).collect()),
        Value::Map(entries) => CstInputValue::Object(
            entries
                .iter()
                .map(|(key, item)| (key.clone(), input(item)))
                .collect(),
        ),
    }
}

impl Document for JsonDocument {
    fn set(&mut self, path: &[&str], value: &Value) -> Result<(), FormatError> {
        let format = self.dialect.format;

        check::check_at(format, self.dialect.limits, path, value)?;

        let Some((last, parents)) = path.split_last() else {
            return Err(check::root_replaced(format));
        };
        let mut object = self
            .root_object()
            .ok_or_else(|| check::not_a_map(format, path))?;

        for (depth, segment) in parents.iter().enumerate() {
            let Some(property) = object.get(segment) else {
                self.append(&object, segment, &tree::nest(&path[depth + 1..], value));

                return Ok(());
            };

            object = property
                .object_value()
                .ok_or_else(|| check::not_a_map(format, path))?;
        }

        match object.get(last) {
            Some(property) => property.set_value(input(value)),
            None => self.append(&object, last, value),
        }

        Ok(())
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        let Some((last, parents)) = path.split_last() else {
            return Err(check::root_replaced(self.dialect.format));
        };
        let Some(mut object) = self.root.object_value() else {
            return Ok(false);
        };

        for segment in parents {
            let Some(child) = object
                .get(segment)
                .and_then(|property| property.object_value())
            else {
                return Ok(false);
            };

            object = child;
        }

        let Some(property) = object.get(last) else {
            return Ok(false);
        };

        property.remove();

        Ok(true)
    }

    fn finish(self) -> Result<String, FormatError> {
        for (style, property) in &self.restyled {
            style.restyle(property);
        }

        Ok(self.root.to_string())
    }
}

/// The parser options of every dialect: JSON5's syntax, with a missing comma still an error.
fn options() -> ParseOptions {
    ParseOptions {
        allow_missing_commas: false,
        ..ParseOptions::default()
    }
}

/// `float` as a number that reads back as the same float: with a fraction or an exponent, so
/// it stays a float, and as JSON5's `Infinity` and `NaN` when it is not finite. A format without
/// those refuses them before this, by its limits.
fn number(float: f64) -> String {
    if float.is_nan() {
        return "NaN".to_string();
    }

    if float.is_infinite() {
        let sign = if float < 0.0 { "-" } else { "" };

        return format!("{sign}Infinity");
    }

    format!("{float:?}")
}

#[cfg(feature = "json")]
static JSON: Dialect = Dialect {
    format: crate::Json::ID,
    limits: crate::Json::LIMITS,
    keys: Keys::AlwaysQuoted,
};

/// Edits the document in place with `jsonc-parser`, keeping its comments, key order and layout,
/// and writing strict JSON.
#[cfg(feature = "json")]
impl Edit for crate::Json {
    type Document = JsonDocument;

    fn open(text: &str) -> Result<Self::Document, FormatError> {
        JsonDocument::open(text, &JSON)
    }
}

#[cfg(feature = "sonic-rs")]
static SONIC: Dialect = Dialect {
    format: crate::SonicJson::ID,
    limits: crate::SonicJson::LIMITS,
    keys: Keys::AlwaysQuoted,
};

/// Edits the document in place with `jsonc-parser`, keeping its comments, key order and layout,
/// and writing strict JSON.
#[cfg(feature = "sonic-rs")]
impl Edit for crate::SonicJson {
    type Document = JsonDocument;

    fn open(text: &str) -> Result<Self::Document, FormatError> {
        JsonDocument::open(text, &SONIC)
    }
}

#[cfg(feature = "json5")]
static JSON5: Dialect = Dialect {
    format: crate::Json5::ID,
    limits: crate::Json5::LIMITS.with_integral_floats(true),
    keys: Keys::LikeSiblings,
};

/// Edits the document in place with `jsonc-parser`, keeping its comments, key order and layout,
/// and writing JSON5.
#[cfg(feature = "json5")]
impl Edit for crate::Json5 {
    type Document = JsonDocument;

    fn open(text: &str) -> Result<Self::Document, FormatError> {
        JsonDocument::open(text, &JSON5)
    }
}

#[cfg(test)]
mod tests;
