//! [`Live`], the read handle of a cell, and the [`LiveGuard`] its reads return.

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use arc_swap::{ArcSwap, Guard};

use crate::published::Published;

/// The shared cell behind every [`Live`] and [`Publisher`](crate::Publisher) of one value.
pub(crate) type Cell<T, M> = ArcSwap<Published<T, M>>;

/// A read handle onto a cell that a [`Publisher`](crate::Publisher) writes.
///
/// Cloning is cheap, and every clone reads the same cell. Each read is a lock-free load of the
/// record the latest publish stored, so the value and its metadata always come from one publish.
/// Two separate reads can fall on either side of a concurrent publish; read
/// [`current`](Self::current) once to get the value, its generation and its metadata together.
///
/// The handle is one pointer wide, even for `Live<dyn Trait>`.
pub struct Live<T: ?Sized, M = ()> {
    cell: Arc<Cell<T, M>>,
}

impl<T: ?Sized, M> Live<T, M> {
    pub(crate) fn from_cell(cell: Arc<Cell<T, M>>) -> Self {
        Self { cell }
    }

    /// A guard on the current value, dereferencing to `T`, for short reads.
    ///
    /// The guard keeps the value it loaded, even when a later publish replaces it. Prefer
    /// [`snapshot`](Self::snapshot) for a value held for long, or across an `.await`.
    pub fn get(&self) -> LiveGuard<T, M> {
        LiveGuard {
            guard: self.cell.load(),
        }
    }

    /// An owned handle on the current value.
    pub fn snapshot(&self) -> Arc<T> {
        Arc::clone(self.cell.load().value())
    }

    /// The generation of the current value.
    pub fn generation(&self) -> u64 {
        self.cell.load().generation()
    }

    /// The current record: value, generation and metadata from one publish.
    pub fn current(&self) -> Arc<Published<T, M>> {
        self.cell.load_full()
    }

    /// Whether both handles read the same cell.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.cell, &other.cell)
    }
}

impl<T: ?Sized, M> Clone for Live<T, M> {
    fn clone(&self) -> Self {
        Self {
            cell: Arc::clone(&self.cell),
        }
    }
}

impl<T: ?Sized + fmt::Debug, M> fmt::Debug for Live<T, M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        debug_cell("Live", &self.cell, formatter)
    }
}

/// A loaded value of a [`Live`], dereferencing to `T`.
///
/// It holds the record it loaded, so the value stays alive and unchanged while the guard does.
/// It is meant for short reads: holding many guards at once makes loads slower.
#[must_use = "a LiveGuard reads the value only while it is held"]
pub struct LiveGuard<T: ?Sized, M = ()> {
    guard: Guard<Arc<Published<T, M>>>,
}

impl<T: ?Sized, M> Deref for LiveGuard<T, M> {
    type Target = T;

    fn deref(&self) -> &T {
        self.guard.value()
    }
}

impl<T: ?Sized + fmt::Debug, M> fmt::Debug for LiveGuard<T, M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, formatter)
    }
}

/// Writes the `Debug` form shared by [`Live`] and [`Publisher`](crate::Publisher): the
/// generation and the value of one load.
pub(crate) fn debug_cell<T: ?Sized + fmt::Debug, M>(
    name: &str,
    cell: &Cell<T, M>,
    formatter: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    let current = cell.load();

    formatter
        .debug_struct(name)
        .field("generation", &current.generation())
        .field("value", &&**current.value())
        .finish()
}
