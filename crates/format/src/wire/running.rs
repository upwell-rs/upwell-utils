//! The format that is running on this thread.

use std::cell::Cell;

use crate::{Format, FormatId};

thread_local! {
    static RUNNING: Cell<Option<Running>> = const { Cell::new(None) };
}

/// What the rules need to know of the running format.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Running {
    pub(super) id: FormatId,
    pub(super) extensions: &'static [&'static str],
    pub(super) media_types: &'static [&'static str],
    pub(super) binary: bool,
}

impl Running {
    /// The running format, when there is one.
    pub(super) fn current() -> Option<Self> {
        RUNNING.get()
    }

    /// Makes `F` the running format until the guard is dropped.
    pub(crate) fn enter<F: Format>() -> Restore {
        Restore(RUNNING.replace(Some(Self {
            id: F::ID,
            extensions: F::EXTENSIONS,
            media_types: F::MEDIA_TYPES,
            binary: F::BINARY,
        })))
    }
}

/// Brings back the format that was running before, on a panic too.
#[must_use = "the format stops running when the guard is dropped"]
pub(crate) struct Restore(Option<Running>);

impl Drop for Restore {
    fn drop(&mut self) {
        RUNNING.set(self.0);
    }
}

/// Runs `call` with `F` as the format the [rules](super::Rule) see.
///
/// The formats of this crate do this themselves. A format that drives a serde library on its own
/// wraps its encoding and decoding in it, and sets [`BINARY`](Format::BINARY) when it is binary. A
/// format that calls another one, as [`Pretty`](crate::Pretty) does, need not: the innermost
/// format counts.
///
/// It reaches only the thread `call` runs on, and only until `call` returns. Work that `call` hands
/// to another thread or leaves for later needs a `within` of its own.
///
/// `to_value` does not know which document the value goes into, so this says that it is YAML:
///
/// ```
/// # #[cfg(all(feature = "edit", feature = "yaml"))]
/// # fn main() -> Result<(), upwell_format::FormatError> {
/// use upwell_format::Yaml;
/// use upwell_format::edit::to_value;
/// use upwell_format::wire::within;
///
/// let value = within::<Yaml, _>(|| to_value(&true))?;
/// # let _ = value;
/// # Ok(())
/// # }
/// # #[cfg(not(all(feature = "edit", feature = "yaml")))]
/// # fn main() {}
/// ```
pub fn within<F: Format, R>(call: impl FnOnce() -> R) -> R {
    let _running = Running::enter::<F>();

    call()
}
