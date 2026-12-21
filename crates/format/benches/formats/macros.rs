//! The macros that generate one Divan group per format.
//!
//! A group holds the same work done through upwell-format and directly with the crate it wraps,
//! so Divan prints the pairs side by side: `decode_small` against `decode_small_direct`, and so
//! on. The difference is upwell-format's own work.

/// Generates an encode bench and its `_direct` twin for the document `$doc`, a `&$ty`.
///
/// The expansion needs `Bencher`, `black_box` and `Encode` in scope.
#[allow(unused_macros, reason = "unused when no format feature is on")]
macro_rules! encode_pair {
    ($through:ident, $direct:ident, $format:ty, $ty:ty, $doc:expr, $v:ident, $encode:expr) => {
        #[divan::bench]
        fn $through(bencher: Bencher) {
            let doc: &$ty = $doc;

            bencher.bench(|| <$format as Encode<$ty>>::encode(black_box(doc)).expect("encodes"));
        }

        #[divan::bench]
        fn $direct(bencher: Bencher) {
            let $v: &$ty = $doc;

            bencher.bench(|| {
                let $v = black_box($v);

                $encode
            });
        }
    };
}

/// Generates the decode and encode benches of one format on a small and a large document.
///
/// `encode(v) => expr` and `decode(b) => expr` are the direct calls, `v` being the document and
/// `b` the bytes. The decode input is what upwell-format encodes, checked to round-trip first.
#[allow(unused_macros, reason = "unused when no format feature is on")]
macro_rules! format_bench {
    (
        $feature:literal, $name:ident, $format:ty, $small:ty = $small_doc:expr, $large:ty = $large_doc:expr,
        encode($v:ident) => $encode:expr,
        decode($b:ident) => $decode:expr $(,)?
    ) => {
        #[cfg(feature = $feature)]
        #[divan::bench_group]
        mod $name {
            use std::hint::black_box;
            use std::sync::LazyLock;

            use divan::Bencher;
            use upwell_format::{Decode, Encode};

            static SMALL: LazyLock<($small, Vec<u8>)> = LazyLock::new(|| prepare($small_doc));
            static LARGE: LazyLock<($large, Vec<u8>)> = LazyLock::new(|| prepare($large_doc));

            fn prepare<T>(doc: T) -> (T, Vec<u8>)
            where
                T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
                $format: Encode<T> + Decode<T>,
            {
                let bytes = <$format as Encode<T>>::encode(&doc).expect("the document encodes");
                let back = <$format as Decode<T>>::decode(&bytes).expect("the bytes decode");

                assert_eq!(back, doc, "the document round-trips");

                (doc, bytes)
            }

            encode_pair!(encode_small, encode_small_direct, $format, $small, &SMALL.0, $v, $encode);
            encode_pair!(encode_large, encode_large_direct, $format, $large, &LARGE.0, $v, $encode);
            format_bench!(@decode decode_small, decode_small_direct, $format, $small, SMALL, $b, $decode);
            format_bench!(@decode decode_large, decode_large_direct, $format, $large, LARGE, $b, $decode);
        }
    };
    (@decode $through:ident, $direct:ident, $format:ty, $ty:ty, $doc:ident, $b:ident, $decode:expr) => {
        #[divan::bench]
        fn $through(bencher: Bencher) {
            let bytes = &$doc.1;

            bencher.bench(|| <$format as Decode<$ty>>::decode(black_box(bytes)).expect("decodes"));
        }

        #[divan::bench]
        fn $direct(bencher: Bencher) {
            let bytes = &$doc.1;

            bencher.bench(|| {
                let $b = black_box(bytes.as_slice());
                let value: $ty = $decode;

                value
            });
        }
    };
}

/// Generates the encode benches of `Pretty<F>` on a small and a large document.
macro_rules! pretty_bench {
    (
        $feature:literal, $name:ident, $format:ty,
        encode($v:ident) => $encode:expr $(,)?
    ) => {
        #[cfg(feature = $feature)]
        #[divan::bench_group]
        mod $name {
            use std::hint::black_box;
            use std::sync::LazyLock;

            use divan::Bencher;
            use upwell_format::Encode;

            use crate::docs::{Large, Small, large, small};

            static SMALL: LazyLock<Small> = LazyLock::new(small);
            static LARGE: LazyLock<Large> = LazyLock::new(large);

            encode_pair!(
                encode_small,
                encode_small_direct,
                $format,
                Small,
                &*SMALL,
                $v,
                $encode
            );
            encode_pair!(
                encode_large,
                encode_large_direct,
                $format,
                Large,
                &*LARGE,
                $v,
                $encode
            );
        }
    };
}
