//! Tests for the live cell: publishing, generations under concurrency, unsized values and
//! handle lifetimes.

use std::fmt::Display;
use std::mem::size_of;
use std::sync::Arc;
use std::thread;

use super::*;

const PUBLISHERS: u64 = 8;
const LAST_GENERATION: u64 = 1000;

/// A record whose value and metadata both repeat its generation, so a reader can tell whether
/// they came from one publish.
fn record(generation: u64) -> Arc<Published<u64, u64>> {
    Arc::new(Published::new(generation, Arc::new(generation), generation))
}

/// Reads `live` until it holds `last`, checking every read against the one before.
fn read_until(live: &Live<u64, u64>, last: u64) {
    let mut seen = 0;

    while seen < last {
        let current = live.current();

        assert!(
            current.generation() >= seen,
            "generation went back from {seen} to {}",
            current.generation()
        );
        assert_eq!(**current.value(), current.generation());
        assert_eq!(*current.meta(), current.generation());
        seen = current.generation();
    }
}

#[test]
fn new_starts_at_generation_zero() {
    let publisher = Publisher::new(Arc::new("first"), ());

    let live = publisher.reader();

    assert_eq!(live.generation(), 0);
    assert_eq!(*live.get(), "first");
}

#[test]
fn from_published_keeps_the_record() {
    let publisher = Publisher::from_published(Published::new(5, Arc::new(1), "meta"));

    let current = publisher.reader().current();

    assert_eq!(current.generation(), 5);
    assert_eq!(**current.value(), 1);
    assert_eq!(*current.meta(), "meta");
}

#[test]
fn replace_returns_the_next_generation() {
    let publisher = Publisher::from_published(Published::new(5, Arc::new(1), ()));
    let live = publisher.reader();

    let first = publisher.replace(Arc::new(2), ());
    let second = publisher.replace(Arc::new(3), ());

    assert_eq!((first, second), (6, 7));
    assert_eq!(live.generation(), 7);
    assert_eq!(*live.snapshot(), 3);
}

#[test]
#[should_panic(expected = "below u64::MAX")]
fn replace_at_the_last_generation_panics() {
    let publisher = Publisher::from_published(Published::new(u64::MAX, Arc::new(1), ()));

    publisher.replace(Arc::new(2), ());
}

#[test]
fn publish_stores_only_a_newer_generation() {
    let publisher = Publisher::from_published(Published::new(3, Arc::new(3), 3));
    let live = publisher.reader();
    let newer = record(4);

    let older = publisher.publish(record(2));
    let same = publisher.publish(record(3));

    assert!(!older);
    assert!(!same);
    assert_eq!(live.generation(), 3);
    assert_eq!(*live.snapshot(), 3);

    assert!(publisher.publish(Arc::clone(&newer)));
    assert!(Arc::ptr_eq(&live.current(), &newer));
}

#[test]
fn replace_after_publish_continues_from_the_published_generation() {
    let publisher = Publisher::new(Arc::new(0), 0);

    assert!(publisher.publish(record(10)));
    assert_eq!(publisher.replace(Arc::new(11), 11), 11);
    assert!(!publisher.publish(record(11)));
}

#[test]
fn concurrent_publishers_never_move_the_generation_backwards() {
    let publisher = Publisher::new(Arc::new(0), 0);
    let live = publisher.reader();

    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| read_until(&live, LAST_GENERATION));
        }

        for offset in 1..=PUBLISHERS {
            let publisher = publisher.clone();

            scope.spawn(move || {
                for generation in (offset..=LAST_GENERATION).step_by(PUBLISHERS as usize) {
                    let _stored = publisher.publish(record(generation));
                }
            });
        }
    });

    assert_eq!(live.generation(), LAST_GENERATION);
    assert_eq!(*live.snapshot(), LAST_GENERATION);
}

#[test]
fn concurrent_replaces_each_get_their_own_generation() {
    let publisher = Publisher::new(Arc::new(0), 0);
    let per_thread = LAST_GENERATION / PUBLISHERS;

    let mut generations: Vec<u64> = thread::scope(|scope| {
        let workers: Vec<_> = (0..PUBLISHERS)
            .map(|_| {
                scope.spawn(|| {
                    (0..per_thread)
                        .map(|_| publisher.replace(Arc::new(0), 0))
                        .collect::<Vec<_>>()
                })
            })
            .collect();

        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a replacing thread finishes"))
            .collect()
    });

    generations.sort_unstable();

    assert_eq!(
        generations,
        (1..=per_thread * PUBLISHERS).collect::<Vec<_>>()
    );
    assert_eq!(publisher.reader().generation(), per_thread * PUBLISHERS);
}

#[test]
fn dyn_display_reads_through_get_and_snapshot() {
    let publisher: Publisher<dyn Display> = Publisher::new(Arc::new(42), ());
    let live = publisher.reader();

    assert_eq!(live.get().to_string(), "42");

    publisher.replace(Arc::new("reloaded"), ());

    assert_eq!(live.snapshot().to_string(), "reloaded");
}

#[test]
fn live_is_one_pointer_wide() {
    assert_eq!(size_of::<Live<dyn Display>>(), size_of::<usize>());
    assert_eq!(
        size_of::<Publisher<dyn Display, String>>(),
        size_of::<usize>()
    );
}

#[test]
fn guard_keeps_the_value_it_loaded() {
    let publisher = Publisher::new(Arc::new(1), ());
    let live = publisher.reader();

    let guard = live.get();

    publisher.replace(Arc::new(2), ());

    assert_eq!(*guard, 1);
    assert_eq!(*live.get(), 2);
}

#[test]
fn clones_share_one_cell() {
    let publisher = Publisher::new(Arc::new(1), ());
    let other = Publisher::new(Arc::new(1), ());

    let live = publisher.reader();
    let copy = live.clone();

    publisher.clone().replace(Arc::new(2), ());

    assert_eq!(*copy.get(), 2);
    assert!(live.ptr_eq(&copy));
    assert!(!live.ptr_eq(&other.reader()));
    assert!(publisher.ptr_eq(&publisher.clone()));
    assert!(!publisher.ptr_eq(&other));
}

#[test]
fn weak_publisher_is_alive_while_any_handle_is() {
    let publisher = Publisher::new(Arc::new(1), ());
    let live = publisher.reader();
    let weak = publisher.downgrade();

    drop(publisher);

    assert!(weak.is_alive());

    let upgraded = weak.clone().upgrade().expect("a Live keeps the cell");
    upgraded.replace(Arc::new(2), ());

    assert_eq!(*live.get(), 2);

    drop(upgraded);
    drop(live);

    assert!(!weak.is_alive());
    assert!(weak.upgrade().is_none());
}

#[test]
fn debug_prints_the_generation_and_the_value() {
    let publisher = Publisher::new(Arc::new("value"), ());
    let live = publisher.reader();

    publisher.replace(Arc::new("next"), ());

    assert_eq!(
        format!("{live:?}"),
        r#"Live { generation: 1, value: "next" }"#
    );
    assert_eq!(
        format!("{publisher:?}"),
        r#"Publisher { generation: 1, value: "next" }"#
    );
    assert_eq!(
        format!("{:?}", live.current()),
        r#"Published { generation: 1, value: "next", .. }"#
    );
    assert_eq!(format!("{:?}", live.get()), r#""next""#);
    assert_eq!(
        format!("{:?}", publisher.downgrade()),
        "WeakPublisher { alive: true }"
    );
}

#[test]
fn handles_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<Live<dyn Display + Send + Sync, String>>();
    assert_send_sync::<LiveGuard<dyn Display + Send + Sync, String>>();
    assert_send_sync::<Publisher<dyn Display + Send + Sync, String>>();
    assert_send_sync::<WeakPublisher<dyn Display + Send + Sync, String>>();
    assert_send_sync::<Published<dyn Display + Send + Sync, String>>();
}
