//! JSON through `serde_json`.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::error::Category;

use crate::formats::syntax_at;
use crate::{Decode, Encode, Format, FormatError, FormatId};

/// JSON: `.json`, `application/json`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Json;

impl Format for Json {
    const ID: FormatId = FormatId::new("json");
    const EXTENSIONS: &'static [&'static str] = &["json"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/json"];
}

impl<T: Serialize + ?Sized> Encode<T> for Json {
    fn encode(value: &T) -> Result<Vec<u8>, FormatError> {
        serde_json::to_vec(value).map_err(|e| FormatError::data(Self::ID).with_source(e))
    }
}

impl<T: DeserializeOwned> Decode<T> for Json {
    fn decode(bytes: &[u8]) -> Result<T, FormatError> {
        serde_json::from_slice(bytes).map_err(|e| match e.classify() {
            Category::Data | Category::Io => FormatError::data(Self::ID).with_source(e),
            Category::Syntax | Category::Eof => {
                let position = (e.line() > 0).then(|| (e.line(), e.column()));

                syntax_at(Self::ID, position, e)
            }
        })
    }
}
