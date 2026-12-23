//! The editors' errors and the check of a [`Value`] against a format's [`Limits`].
//!
//! Every error built here is a `Data` [`FormatError`] with a key path and a fixed reason, and no
//! source, so it never quotes a value or the document.

use std::fmt;

use super::Value;
#[cfg(any(
    feature = "json",
    feature = "sonic-rs",
    feature = "json5",
    feature = "yaml",
    feature = "ron",
    feature = "toml"
))]
use crate::Format;
#[cfg(feature = "json5")]
use crate::formats::JSON5_DEPTH;
use crate::{FormatError, FormatId, IntRange, Limits};

/// The reason for a path that crosses a node that is not a map.
pub(crate) const NOT_A_MAP: &str = "a parent of the key is not a map";

/// The reason for an edit of the document root itself, which editors never replace.
pub(crate) const ROOT_REPLACED: &str = "the document root is not replaced";

/// The reason for a null in a format that has none.
pub(crate) const NULL: &str = "the format has no null";

/// The reason for an integer outside `i64`.
pub(crate) const INT_OUT_OF_I64: &str = "the integer is outside the format's range (i64)";

/// The reason for an infinite or NaN float in a format that cannot write one.
const NON_FINITE: &str = "the format cannot write a non-finite float";

/// The reason for a float with no fraction under a writer that prints it as an integer.
const INTEGRAL_FLOAT: &str = "the format's writer turns a float with no fraction into an integer";

/// The reason for a map that holds a key twice.
const DUPLICATE_KEY: &str = "the map repeats this key";

/// The reason for a path through or onto a key the document holds more than once.
const REPEATED: &str = "a key on the path occurs more than once in its map";

/// The reason for an edit whose written text does not read as the edit. The document stays as it
/// was.
#[allow(
    dead_code,
    reason = "only the editors that check what they wrote use it"
)]
pub(crate) const UNVERIFIED: &str = "the edit cannot be written into the document";

/// The reason for an edit nested past what the format's reader accepts.
const TOO_DEEP: &str = "the edit is nested deeper than the format reads";

/// One step of a key path: a map key or a sequence index.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Segment {
    /// A map key.
    Key(String),
    /// A sequence index.
    Index(usize),
}

/// A failure at a path inside a value, with a fixed reason. The path is collected innermost
/// first while the failure travels out of the value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Fault {
    reason: &'static str,
    path: Vec<Segment>,
}

impl Fault {
    /// A failure at the current node.
    pub(crate) const fn new(reason: &'static str) -> Self {
        Self {
            reason,
            path: Vec::new(),
        }
    }

    /// The same failure, reached through map key `key`.
    pub(crate) fn under_key(mut self, key: &str) -> Self {
        self.path.push(Segment::Key(key.to_string()));

        self
    }

    /// The same failure, reached through sequence index `index`.
    pub(crate) fn under_index(mut self, index: usize) -> Self {
        self.path.push(Segment::Index(index));

        self
    }

    /// A `Data` error of `format` for the failure in the value at key path `at`.
    pub(crate) fn into_error(self, format: FormatId, at: &[&str]) -> FormatError {
        let steps = at
            .iter()
            .map(|key| Segment::Key((*key).to_string()))
            .chain(self.path.into_iter().rev());

        FormatError::data(format)
            .with_path(dotted(steps))
            .with_reason(self.reason)
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.reason)
    }
}

impl std::error::Error for Fault {}

/// `steps` as dotted keys with `[index]` for sequence items.
fn dotted(steps: impl IntoIterator<Item = Segment>) -> String {
    let mut out = String::new();

    for (index, step) in steps.into_iter().enumerate() {
        match step {
            Segment::Key(key) => {
                if index > 0 {
                    out.push('.');
                }

                out.push_str(&key);
            }
            Segment::Index(index) => {
                out.push('[');
                out.push_str(&index.to_string());
                out.push(']');
            }
        }
    }

    out
}

/// A `Data` error of `format` at key path `path` with a fixed `reason`.
pub(crate) fn shape(format: FormatId, path: &[&str], reason: &'static str) -> FormatError {
    FormatError::data(format)
        .with_path(path.join("."))
        .with_reason(reason)
}

/// The error for an edit at `path` that crosses a node that is not a map.
pub(crate) fn not_a_map(format: FormatId, path: &[&str]) -> FormatError {
    shape(format, path, NOT_A_MAP)
}

/// The error for an edit of the document root itself: an empty path.
pub(crate) fn root_replaced(format: FormatId) -> FormatError {
    FormatError::data(format).with_reason(ROOT_REPLACED)
}

/// The only item of `named`, the nodes that a key of `path` names, or `None` when there is none.
///
/// # Errors
///
/// Returns a `Data` error of `format` at `path` when there is more than one.
#[allow(dead_code, reason = "only the JSON and YAML editors use it")]
pub(crate) fn single<T>(
    format: FormatId,
    path: &[&str],
    named: impl IntoIterator<Item = T>,
) -> Result<Option<T>, FormatError> {
    let mut named = named.into_iter();
    let first = named.next();

    match named.next() {
        Some(_) => Err(shape(format, path, REPEATED)),
        None => Ok(first),
    }
}

/// The most maps and sequences, one inside the other, that the reader of `format` accepts, or
/// `None` when it has no such limit or is not one of the crate's text formats.
///
/// RON's reader accepts 128, and reading a [`Value`] takes two for each map or sequence. TOML's
/// readers limit a header, a dotted key and a value each to 80 of their own, not their sum, so
/// 80 for the path and the value together is safe in any mix of them, but fewer than the readers
/// accept in some: they read `a` set to 80 arrays, one inside the other, which are 81 here.
fn deepest(format: FormatId) -> Option<usize> {
    match format {
        #[cfg(feature = "json")]
        crate::Json::ID => Some(127),
        #[cfg(feature = "sonic-rs")]
        crate::SonicJson::ID => Some(254),
        #[cfg(feature = "json5")]
        crate::Json5::ID => Some(JSON5_DEPTH),
        #[cfg(feature = "yaml")]
        crate::Yaml::ID => Some(128),
        #[cfg(feature = "ron")]
        crate::Ron::ID => Some(64),
        #[cfg(feature = "toml")]
        crate::Toml::ID => Some(80),
        _ => None,
    }
}

/// Checks that `format`, with `limits`, can write `value` as the node at key path `at` and read
/// it back at that depth, naming an offending node by its path from the document root.
///
/// # Errors
///
/// Returns a `Data` error with the path and a fixed reason, and no source.
pub(crate) fn check_at(
    format: FormatId,
    limits: Limits,
    at: &[&str],
    value: &Value,
) -> Result<(), FormatError> {
    let below = deepest(format)
        .unwrap_or(usize::MAX)
        .checked_sub(at.len())
        .ok_or_else(|| shape(format, at, TOO_DEEP))?;

    check(limits, below, value).map_err(|fault| fault.into_error(format, at))
}

/// The last key of a non-empty key path, and the keys before it.
pub(crate) type Split<'p, 'k> = (&'p &'k str, &'p [&'k str]);

/// Splits `path` into its last key and the keys before it, the guard of an edit that must name a
/// key: the document root has none.
///
/// # Errors
///
/// Returns the [`root_replaced`] error of `format` for an empty `path`.
pub(crate) fn split_key<'p, 'k>(
    format: FormatId,
    path: &'p [&'k str],
) -> Result<Split<'p, 'k>, FormatError> {
    path.split_last().ok_or_else(|| root_replaced(format))
}

/// [`check_at`] for a set, then [`split_key`]: the guard every editor's `set` starts with.
///
/// # Errors
///
/// Returns the error of [`check_at`], else the one of [`split_key`].
#[allow(dead_code, reason = "only the layout-keeping editors use it")]
pub(crate) fn split_checked<'p, 'k>(
    format: FormatId,
    limits: Limits,
    path: &'p [&'k str],
    value: &Value,
) -> Result<Split<'p, 'k>, FormatError> {
    check_at(format, limits, path, value)?;

    split_key(format, path)
}

/// Checks `value` and its children against `limits`, and that it nests at most `levels` maps and
/// sequences.
fn check(limits: Limits, levels: usize, value: &Value) -> Result<(), Fault> {
    match value {
        Value::Seq(_) | Value::Map(_) if levels == 0 => Err(Fault::new(TOO_DEEP)),
        Value::Null if !limits.null => Err(Fault::new(NULL)),
        Value::Int(int) => check_int(limits.ints, *int),
        Value::Float(float) => check_float(limits, *float),
        Value::Seq(items) => items.iter().enumerate().try_for_each(|(index, item)| {
            check(limits, levels - 1, item).map_err(|fault| fault.under_index(index))
        }),
        Value::Map(entries) => check_entries(limits, levels - 1, entries),
        _ => Ok(()),
    }
}

fn check_int(ints: IntRange, int: i128) -> Result<(), Fault> {
    let fits_i64 = i64::try_from(int).is_ok();
    let fits_u64 = u64::try_from(int).is_ok();

    match ints {
        IntRange::I64 if !fits_i64 => Err(Fault::new(INT_OUT_OF_I64)),
        IntRange::I64OrU64 if !fits_i64 && !fits_u64 => Err(Fault::new(
            "the integer is outside the format's range (i64 or u64)",
        )),
        _ => Ok(()),
    }
}

fn check_float(limits: Limits, float: f64) -> Result<(), Fault> {
    if !float.is_finite() && !limits.non_finite {
        return Err(Fault::new(NON_FINITE));
    }

    if float.is_finite() && !limits.integral_floats && float.fract() == 0.0 {
        return Err(Fault::new(INTEGRAL_FLOAT));
    }

    Ok(())
}

/// Checks the keys of `entries` for repeats, and each value as [`check`] does.
fn check_entries(limits: Limits, levels: usize, entries: &[(String, Value)]) -> Result<(), Fault> {
    for (index, (key, item)) in entries.iter().enumerate() {
        if entries[..index].iter().any(|(earlier, _)| earlier == key) {
            return Err(Fault::new(DUPLICATE_KEY).under_key(key));
        }

        check(limits, levels, item).map_err(|fault| fault.under_key(key))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests;
