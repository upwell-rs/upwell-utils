//! A [`Value`] as the RON text an edit writes: `ron`'s pretty form, with a null as `None`.

use ron::ser::PrettyConfig;
use serde::ser::{Error, SerializeMap, SerializeSeq};
use serde::{Serialize, Serializer};

use crate::edit::Value;

/// `value` as `ron` writes it pretty-printed, or `None` when `ron` cannot write it.
pub(super) fn render(value: &Value) -> Option<String> {
    ron::ser::to_string_pretty(&Written(value), PrettyConfig::default()).ok()
}

/// A [`Value`] that serializes a null as `None`, which RON reads back as a null.
struct Written<'a>(&'a Value);

impl Serialize for Written<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Value::Null => serializer.serialize_none(),
            Value::Bool(value) => serializer.serialize_bool(*value),
            Value::Int(value) => match (i64::try_from(*value), u64::try_from(*value)) {
                (Ok(int), _) => serializer.serialize_i64(int),
                (_, Ok(int)) => serializer.serialize_u64(int),
                _ => Err(S::Error::custom("an integer outside i64 and u64")),
            },
            Value::Float(value) => serializer.serialize_f64(*value),
            Value::Str(value) => serializer.serialize_str(value),
            Value::Seq(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;

                for item in items {
                    seq.serialize_element(&Written(item))?;
                }

                seq.end()
            }
            Value::Map(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;

                for (key, item) in entries {
                    map.serialize_entry(key, &Written(item))?;
                }

                map.end()
            }
        }
    }
}
