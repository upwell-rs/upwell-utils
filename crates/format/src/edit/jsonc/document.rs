//! The JSON family's document: opened through a dialect, edited through the syntax tree.

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstInputValue, CstObject, CstObjectProp, CstRootNode};

use super::dialect::Dialect;
use super::names::NameStyle;
use crate::edit::check::{not_a_map, single, split_checked, split_key};
use crate::edit::{Document, Value, tree};
use crate::{FormatError, Location};

/// A JSON, sonic-rs JSON or JSON5 document open for editing, as each of those formats'
/// [`Edit`](crate::edit::Edit) opens it.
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
///
/// A path through or onto a key that occurs more than once in its object is a `Data` error, for a
/// set and for a removal. The rest of such a document can be edited.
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
    pub(super) fn open(text: &str, dialect: &'static Dialect) -> Result<Self, FormatError> {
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

    /// The property of `object` named `segment`, a key of `path`, or `None` when it has none. A
    /// `Data` error when it has more than one.
    fn property(
        &self,
        object: &CstObject,
        segment: &str,
        path: &[&str],
    ) -> Result<Option<CstObjectProp>, FormatError> {
        let named = object.properties().into_iter().filter(|property| {
            property
                .name()
                .and_then(|name| name.decoded_value().ok())
                .is_some_and(|name| name == segment)
        });

        single(self.dialect.format, path, named)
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
        let (last, parents) = split_checked(format, self.dialect.limits, path, value)?;
        let mut object = self.root_object().ok_or_else(|| not_a_map(format, path))?;

        for (depth, segment) in parents.iter().enumerate() {
            let Some(property) = self.property(&object, segment, path)? else {
                self.append(&object, segment, &tree::nest(&path[depth + 1..], value));

                return Ok(());
            };

            object = property
                .object_value()
                .ok_or_else(|| not_a_map(format, path))?;
        }

        match self.property(&object, last, path)? {
            Some(property) => property.set_value(input(value)),
            None => self.append(&object, last, value),
        }

        Ok(())
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        let (last, parents) = split_key(self.dialect.format, path)?;
        let Some(mut object) = self.root.object_value() else {
            return Ok(false);
        };

        for segment in parents {
            let Some(child) = self
                .property(&object, segment, path)?
                .and_then(|property| property.object_value())
            else {
                return Ok(false);
            };

            object = child;
        }

        let Some(property) = self.property(&object, last, path)? else {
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
