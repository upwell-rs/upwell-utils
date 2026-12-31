//! [`Rule`]: which formats a conversion is for.

use std::iter;

use serde::{Deserializer, Serializer};

use super::Running;
use crate::set::claims;
use crate::{FormatId, FormatSet, Key};

/// What a value is written as when no format is running.
#[derive(Clone, Copy, Debug)]
pub(super) enum Fallback {
    Text,
    Binary,
}

impl Fallback {
    /// The form for serde's answer to `is_human_readable`.
    fn of(human_readable: bool) -> Self {
        if human_readable {
            Self::Text
        } else {
            Self::Binary
        }
    }
}

/// Where a value is being written to or read from: the running format, or else the kind of serde
/// (de)serializer.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Target {
    running: Option<Running>,
    binary: bool,
}

impl Target {
    /// Where a `Serialize` impl called with `serializer` writes to.
    pub fn of_serializer<S: Serializer>(serializer: &S) -> Self {
        Self::current(Fallback::of(serializer.is_human_readable()))
    }

    /// Where a `Deserialize` impl called with `deserializer` reads from.
    pub fn of_deserializer<'de, D: Deserializer<'de>>(deserializer: &D) -> Self {
        Self::current(Fallback::of(deserializer.is_human_readable()))
    }

    /// The running format, or else a target without a format that is as `fallback` says.
    pub(super) fn current(fallback: Fallback) -> Self {
        let running = Running::current();
        let binary = running.map_or(matches!(fallback, Fallback::Binary), |format| format.binary);

        Self { running, binary }
    }

    /// The id of the running format, or `None` when serde is driven outside a format of this
    /// crate and outside [`within`](super::within).
    #[must_use]
    pub fn id(self) -> Option<FormatId> {
        self.running.map(|format| format.id)
    }

    /// Whether the target is [binary](crate::Format::BINARY).
    #[must_use]
    pub fn is_binary(self) -> bool {
        self.binary
    }

    /// Whether the format at `index` of set `S` claims a name of the running format: its id, an
    /// extension or a media type.
    ///
    /// A shared name is one that a [`FormatSet`] may write with one of the two and read with the
    /// other.
    fn shares_name<S: FormatSet>(self, index: usize) -> bool {
        self.running.is_some_and(|format| {
            let extensions = format.extensions.iter().copied().map(Key::Extension);
            let media_types = format.media_types.iter().copied().map(Key::MediaType);

            iter::once(Key::Id(format.id.as_str()))
                .chain(extensions)
                .chain(media_types)
                .any(|name| claims::<S>(index, name))
        })
    }
}

/// Which formats a [`Wire`](super::Wire) impl is for.
///
/// [`Any`], [`Text`] and [`Binary`] are rules, and so is every [`FormatSet`]: a single format, or a
/// tuple of up to six. A format in a set applies to every format that shares its id, an extension or
/// a media type with it. `Json`, `SonicJson` and `Json5` all claim `.json`, so a rule for one covers
/// all three: a set may write a `.json` file with `Json` and read it with `Json5`, and the two must
/// agree on the form.
///
/// Only the formats that share a name with the rule's own format are covered. When a format from
/// outside the crate shares names with some of a group, as one that claims only `.json5` does,
/// list the others with it: `(Theirs, Json)`.
///
/// The names and [`BINARY`](crate::Format::BINARY) of a format are therefore part of how values
/// are stored: changing them can change which rule applies to data already written.
///
/// A type of your own can be a rule as well. Give formats that share a name the same answer, or a
/// value written by one may not be readable by the other:
///
/// ```
/// use upwell_format::wire::{Rule, Target};
///
/// /// Every text format but RON.
/// struct NotRon;
///
/// impl Rule for NotRon {
///     fn applies(target: Target) -> bool {
///         !target.is_binary() && target.id().is_none_or(|id| id.as_str() != "ron")
///     }
/// }
/// ```
pub trait Rule {
    /// Whether the rule is for `target`.
    fn applies(target: Target) -> bool;
}

/// The rule for every format.
#[derive(Clone, Copy, Debug)]
pub struct Any;

/// The rule for the text formats, those that are not [`BINARY`](crate::Format::BINARY).
#[derive(Clone, Copy, Debug)]
pub struct Text;

/// The rule for the [`BINARY`](crate::Format::BINARY) formats.
#[derive(Clone, Copy, Debug)]
pub struct Binary;

impl Rule for Any {
    fn applies(_target: Target) -> bool {
        true
    }
}

impl Rule for Text {
    fn applies(target: Target) -> bool {
        !target.is_binary()
    }
}

impl Rule for Binary {
    fn applies(target: Target) -> bool {
        target.is_binary()
    }
}

impl<S: FormatSet> Rule for S {
    fn applies(target: Target) -> bool {
        (0..S::LEN).any(|index| target.shares_name::<S>(index))
    }
}
