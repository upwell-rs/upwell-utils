# upwell-secret

`Secret<T>`: a value that never prints itself. Its `Debug` output is `Secret(..)`, and reading the
value takes an explicit call to `expose` or `into_exposed`, so every read is easy to find in review.

It has no `Display`, `Serialize`, `PartialEq` or `Hash`, so a secret cannot be printed, dumped or
compared by accident.

## Features

- `serde`: `Secret<T>` deserializes exactly like `T`.
- `zeroize`: `Secret<T>` implements `Zeroize` and forwards `ZeroizeOnDrop` when `T: ZeroizeOnDrop`, so
  `Secret<Zeroizing<T>>` wipes the value when it is dropped.

No features are enabled by default.

## Example

```rust
use upwell_secret::Secret;

let password = Secret::new("hunter2".to_string());

assert_eq!(format!("{password:?}"), "Secret(..)");
assert_eq!(password.expose(), "hunter2");
```

`Secret<T>` keeps a value out of formatted output. It does not encrypt or lock memory.

## License

MIT OR Apache-2.0
