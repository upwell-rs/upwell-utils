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

    /// Whether the running format is the one named by `id` and `media_types`: it has the same id,
    /// or the same first media type, as two parsers of one format do.
    fn is(self, id: FormatId, media_types: &[&str]) -> bool {
        self.running.is_some_and(|format| {
            format.id == id
                || format
                    .media_type
                    .zip(media_types.first())
                    .is_some_and(|(running, named)| media_type_matches(running, named))
        })
    }
}

/// Which formats a [`Wire`](super::Wire) impl is for.
///
/// [`Any`], [`Text`] and [`Binary`] are rules, and so is every [`FormatSet`]: a single format, or a
/// tuple of up to six. A format in a set applies to every format with its id or its first media
/// type, so `Json` covers `SonicJson` too, but not `Json5`, whose own type is `application/json5`.
///
/// A type of your own can be a rule as well:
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
        (0..S::LEN).any(|index| S::id(index).is_some_and(|id| target.is(id, S::media_types(index))))
    }
}
