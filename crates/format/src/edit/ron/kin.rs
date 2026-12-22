//! A new anonymous struct written beside anonymous structs whose fields differ: each of its
//! fields is written like that field in the siblings that have it, when they agree on its form
//! all the way down, and like nothing otherwise.

use std::rc::Rc;

use super::alike::{inside, siblings};
use super::document::Walk;
use super::form::{Form, Place};
use super::items::carries_name;
use super::locate::Value as Located;
use super::shape::Shape;
use crate::edit::Value;

/// The anonymous structs a new value is written beside, and how many `Some(…)` they are all
/// inside.
#[derive(Clone)]
pub(super) struct Kin {
    pub(super) somes: usize,
    pub(super) structs: Rc<[Located]>,
}

impl Kin {
    /// How the field `name` of a new struct among these is written: like the field of that
    /// name in the structs that have it (see [`siblings`]).
    pub(super) fn field(&self, walk: &Walk<'_>, name: &str) -> Form {
        siblings(walk, self.values(walk, name), Place::Struct)
    }

    /// Whether `value`, written among these, takes no name the file leaves in doubt: it is a
    /// null, written `None`, or each field is written like its siblings, or none of the
    /// siblings' values carries a name.
    pub(super) fn certain(&self, walk: &Walk<'_>, value: &Value) -> bool {
        let entries = match value {
            Value::Null => return true,
            Value::Map(entries) => entries,
            _ => return !self.structs.iter().any(|item| carries_name(walk, *item)),
        };

        entries.iter().all(|(name, item)| {
            let values = self.values(walk, name);
            let form = siblings(walk, values.iter().copied(), Place::Struct);

            match &form.kin {
                Some(kin) => kin.certain(walk, item),
                None => {
                    form.like.is_some() || !values.iter().any(|value| carries_name(walk, *value))
                }
            }
        })
    }

    /// The values of the field `name` in the structs that have it.
    fn values(&self, walk: &Walk<'_>, name: &str) -> Vec<Located> {
        self.structs
            .iter()
            .filter_map(|item| match inside(walk, *item) {
                Shape::Table(table) => table.entry(name).map(|entry| entry.value),
                _ => None,
            })
            .collect()
    }
}
