//! [`Publisher`], the write half of a cell, and its [`WeakPublisher`].

use std::fmt;
use std::sync::{Arc, Weak};

use arc_swap::{ArcSwap, Guard};

use crate::live::{Cell, Live, debug_cell};
use crate::published::Published;

/// The write half of a cell: publishes values that every [`Live`] of the cell reads.
///
/// Cloning is cheap, and every clone writes the same cell. A publish stores the value and its
/// metadata in one step, and the generation a cell holds never goes backwards, even when several
/// publishers race.
pub struct Publisher<T: ?Sized, M = ()> {
    cell: Arc<Cell<T, M>>,
}

impl<T: ?Sized, M> Publisher<T, M> {
    /// A new cell holding `value` and `meta` at generation `0`.
    pub fn new(value: Arc<T>, meta: M) -> Self {
        Self::from_published(Published::new(0, value, meta))
    }

    /// A new cell holding `record`, at the record's generation. A record at generation
    /// `u64::MAX` is the cell's last: every later [`replace`](Self::replace) panics.
    pub fn from_published(record: Published<T, M>) -> Self {
        Self {
            cell: Arc::new(ArcSwap::from_pointee(record)),
        }
    }

    /// A read handle onto this cell.
    pub fn reader(&self) -> Live<T, M> {
        Live::from_cell(Arc::clone(&self.cell))
    }

    /// Stores `value` and `meta` at the current generation plus one, and returns that
    /// generation.
    ///
    /// # Panics
    ///
    /// Panics when the cell's generation is `u64::MAX`, since no later generation exists.
    pub fn replace(&self, value: Arc<T>, meta: M) -> u64 {
        let current = self.cell.load();
        let mut next = Arc::new(Published::new(next_generation(&current), value, meta));

        let stored = self.swap_until_stored(current, &mut next, |current, next| {
            Arc::get_mut(next)
                .expect("a record that failed to store is not shared")
                .generation = next_generation(current);

            true
        });

        debug_assert!(stored, "replace always stores");

        next.generation
    }

    /// Stores `next` if its generation is newer than the cell's, and returns whether it did.
    ///
    /// A publish that arrives late, after a newer one, leaves the cell as it is, so a reader
    /// never sees an older generation than one it has already seen. A record at generation
    /// `u64::MAX` is the cell's last: every later [`replace`](Self::replace) panics.
    #[must_use = "a publish older than the cell's generation is not stored"]
    pub fn publish(&self, mut next: Arc<Published<T, M>>) -> bool {
        let current = self.cell.load();

        if !is_newer(&next, &current) {
            return false;
        }

        self.swap_until_stored(current, &mut next, |current, next| is_newer(next, current))
    }

    /// Swaps `next` in for `current`, retrying against whatever a racing publisher stored.
    ///
    /// The caller builds `next` for `current`. After every failed swap, `retarget` sees the record
    /// the cell now holds and may adjust `next`; it returns false to give up. Returns whether
    /// `next` was stored.
    ///
    /// Note: a failed compare_and_swap drops the candidate it was given (arc-swap 1.9,
    /// strategy/hybrid.rs), so `next` is unshared again when the swap fails and `get_mut`
    /// in [`replace`](Self::replace) succeeds. concurrent_replaces_each_get_their_own_generation
    /// covers this path.
    fn swap_until_stored(
        &self,
        mut current: Guard<Arc<Published<T, M>>>,
        next: &mut Arc<Published<T, M>>,
        mut retarget: impl FnMut(&Published<T, M>, &mut Arc<Published<T, M>>) -> bool,
    ) -> bool {
        loop {
            let previous = self.cell.compare_and_swap(&current, Arc::clone(next));

            if Arc::ptr_eq(&previous, &current) {
                return true;
            }

            current = previous;

            if !retarget(&current, next) {
                return false;
            }
        }
    }

    /// A weak handle that does not keep the cell alive.
    pub fn downgrade(&self) -> WeakPublisher<T, M> {
        WeakPublisher {
            cell: Arc::downgrade(&self.cell),
        }
    }

    /// Whether both publishers write the same cell.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.cell, &other.cell)
    }
}

impl<T: ?Sized, M> Clone for Publisher<T, M> {
    fn clone(&self) -> Self {
        Self {
            cell: Arc::clone(&self.cell),
        }
    }
}

impl<T: ?Sized + fmt::Debug, M> fmt::Debug for Publisher<T, M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        debug_cell("Publisher", &self.cell, formatter)
    }
}

/// A [`Publisher`] that does not keep its cell alive.
///
/// The cell lives while any [`Live`] or [`Publisher`] of it does. A source that publishes into
/// cells it does not own holds this, and stops once every handle is gone.
pub struct WeakPublisher<T: ?Sized, M = ()> {
    cell: Weak<Cell<T, M>>,
}

impl<T: ?Sized, M> WeakPublisher<T, M> {
    /// The publisher, while a [`Live`] or [`Publisher`] still holds the cell.
    pub fn upgrade(&self) -> Option<Publisher<T, M>> {
        self.cell.upgrade().map(|cell| Publisher { cell })
    }

    /// Whether a [`Live`] or [`Publisher`] still holds the cell.
    pub fn is_alive(&self) -> bool {
        self.cell.strong_count() > 0
    }
}

impl<T: ?Sized, M> Clone for WeakPublisher<T, M> {
    fn clone(&self) -> Self {
        Self {
            cell: Weak::clone(&self.cell),
        }
    }
}

impl<T: ?Sized, M> fmt::Debug for WeakPublisher<T, M> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WeakPublisher")
            .field("alive", &self.is_alive())
            .finish()
    }
}

/// Whether `next` is at a newer generation than `current`.
fn is_newer<T: ?Sized, M>(next: &Published<T, M>, current: &Published<T, M>) -> bool {
    next.generation > current.generation
}

/// The generation after the one `current` holds.
fn next_generation<T: ?Sized, M>(current: &Published<T, M>) -> u64 {
    current
        .generation
        .checked_add(1)
        .expect("a cell's generation is below u64::MAX")
}
