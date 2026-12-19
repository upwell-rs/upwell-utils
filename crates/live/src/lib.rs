//! A hot-reload cell: a [`Publisher`] stores values that every [`Live`] handle reads without
//! locking.
//!
//! A cell holds one [`Published`] record: a value, the generation it was published at and
//! metadata `M` published with it (`()` when there is none). Readers load the whole record at
//! once, so a value and its metadata always come from the same publish.
//!
//! - [`Publisher::replace`] stores a value at the next generation.
//! - [`Publisher::publish`] stores a prepared record only if its generation is newer than the
//!   cell's, so a publish that arrives late never overwrites a newer one. The generation a cell
//!   holds never goes backwards.
//! - [`WeakPublisher`] lets a source publish into cells it does not keep alive.
//!
//! `T` may be unsized, so `Live<dyn Trait>` works, and a `Live` is one pointer wide.
//!
//! ```
//! use std::sync::Arc;
//!
//! use upwell_live::{Published, Publisher};
//!
//! let publisher = Publisher::new(Arc::new(8080_u16), "defaults");
//! let port = publisher.reader();
//!
//! assert_eq!(*port.get(), 8080);
//!
//! assert_eq!(publisher.replace(Arc::new(9090), "reload"), 1);
//! assert_eq!(*port.get(), 9090);
//! assert_eq!(*port.current().meta(), "reload");
//!
//! let late = Arc::new(Published::new(1, Arc::new(7070), "late"));
//!
//! assert!(!publisher.publish(late));
//! assert_eq!(*port.snapshot(), 9090);
//! ```

mod live;
mod published;
mod publisher;

#[cfg(test)]
mod tests;

pub use live::{Live, LiveGuard};
pub use published::Published;
pub use publisher::{Publisher, WeakPublisher};
