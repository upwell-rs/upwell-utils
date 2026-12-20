# upwell-live

A hot-reload cell. A `Publisher` stores values that every `Live` handle reads without locking, and
the generation a cell holds never goes backwards.

- `Live<T, M>` is the read handle: `get` returns a short-lived guard, `snapshot` an owned `Arc<T>`,
  and `current` the whole `Published` record (value, generation and metadata from one publish).
- `Publisher<T, M>` is the write half: `replace` stores a value at the next generation, and
  `publish` stores a prepared record only when its generation is newer than the cell's, so a
  publish that arrives late never overwrites a newer one.
- `WeakPublisher<T, M>` lets a source publish into cells without keeping them alive.
- `T` may be unsized (`Live<dyn Trait>`), and a `Live` is one pointer wide.
- `M` is metadata published with the value in the same step; it defaults to `()`.

## Example

```rust
use std::sync::Arc;

use upwell_live::{Published, Publisher};

let publisher = Publisher::new(Arc::new(8080_u16), "defaults");
let port = publisher.reader();

assert_eq!(*port.get(), 8080);

assert_eq!(publisher.replace(Arc::new(9090), "reload"), 1);
assert_eq!(*port.get(), 9090);
assert_eq!(*port.current().meta(), "reload");

let late = Arc::new(Published::new(1, Arc::new(7070), "late"));

assert!(!publisher.publish(late));
assert_eq!(*port.snapshot(), 9090);
```

The cell is built on [`arc-swap`](https://crates.io/crates/arc-swap), its only dependency.

## License

MIT OR Apache-2.0
