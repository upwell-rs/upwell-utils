//! [`Rule`]: which formats a conversion is for.

use super::Running;
use crate::{FormatId, FormatSet, media_type_matches};

/// Where a value is being written to or read from.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    running: Option<Running>,
    binary: bool,
}

impl Target {
    /// The running format, or else a target without a format that is binary when serde's
    /// (de)serializer is not `human_readable`.
    #[doc(hidden)]
    #[must_use]
    pub fn current(human_readable: bool) -> Self {
        let running = Running::current();

        Self {
            running,
            binary: running.map_or(!human_readable, |format| format.binary),
        }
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

    /// Whether the running format is the one at `index` of set `S`, or shares a name with it: its
    /// id, an extension or a media type.
    ///
    /// A shared name is one that a [`FormatSet`] may write with one of the two and read with the
    /// other, so both must convert a value by the same rule.
    fn shares_name<S: FormatSet>(self, index: usize) -> bool {
        self.running.is_some_and(|format| {
            S::id(index) == Some(format.id)
                || S::extensions(index)
                    .iter()
                    .any(|extension| format.extensions.contains(extension))
                || S::media_types(index).iter().any(|named| {
                    format
                        .media_types
                        .iter()
                        .any(|running| media_type_matches(running, named))
                })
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
