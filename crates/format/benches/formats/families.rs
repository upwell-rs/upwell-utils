//! The JSON family side by side on the same input, and `Json5` on JSON5-only syntax.

#[cfg(all(feature = "json", feature = "sonic-rs", feature = "json5"))]
#[divan::bench_group]
mod json_family {
    use std::hint::black_box;
    use std::sync::LazyLock;

    use divan::Bencher;
    use upwell_format::{Decode, Encode, Json, Json5, SonicJson};

    use crate::docs::{Large, Small, large, small};

    static SMALL: LazyLock<Vec<u8>> =
        LazyLock::new(|| <Json as Encode<Small>>::encode(&small()).expect("encodes"));
    static LARGE: LazyLock<Vec<u8>> =
        LazyLock::new(|| <Json as Encode<Large>>::encode(&large()).expect("encodes"));

    #[divan::bench(types = [Json, SonicJson, Json5])]
    fn decode_small<F: Decode<Small>>(bencher: Bencher) {
        let bytes = SMALL.as_slice();

        bencher.bench(|| <F as Decode<Small>>::decode(black_box(bytes)).expect("decodes"));
    }

    #[divan::bench(types = [Json, SonicJson, Json5])]
    fn decode_large<F: Decode<Large>>(bencher: Bencher) {
        let bytes = LARGE.as_slice();

        bencher.bench(|| <F as Decode<Large>>::decode(black_box(bytes)).expect("decodes"));
    }
}

#[cfg(feature = "json5")]
#[divan::bench_group]
mod json5_syntax {
    use std::fmt::Debug;
    use std::hint::black_box;
    use std::sync::LazyLock;

    use divan::Bencher;
    use serde::de::DeserializeOwned;
    use upwell_format::{Decode, Json5};

    use crate::docs::{Large, SMALL_JSON5, Small, large, large_json5, small};

    static LARGE: LazyLock<String> = LazyLock::new(large_json5);

    /// Checks that `text` holds `expected`, then times `Json5` on it.
    fn through<T>(bencher: Bencher, text: &str, expected: &T)
    where
        T: DeserializeOwned + PartialEq + Debug,
        Json5: Decode<T>,
    {
        let bytes = text.as_bytes();
        let decoded = <Json5 as Decode<T>>::decode(bytes).expect("decodes");

        assert_eq!(&decoded, expected, "the JSON5 text holds the document");
        bencher.bench(|| <Json5 as Decode<T>>::decode(black_box(bytes)).expect("decodes"));
    }

    /// Times `json5::from_str` on `text`, after the `from_utf8` check `Json5::decode` also runs.
    fn direct<T: DeserializeOwned>(bencher: Bencher, text: &str) {
        let bytes = text.as_bytes();

        bencher.bench(|| {
            let text = std::str::from_utf8(black_box(bytes)).expect("utf-8");

            json5::from_str::<T>(text).expect("decodes")
        });
    }

    #[divan::bench]
    fn decode_small(bencher: Bencher) {
        through(bencher, SMALL_JSON5, &small());
    }

    #[divan::bench]
    fn decode_small_direct(bencher: Bencher) {
        direct::<Small>(bencher, SMALL_JSON5);
    }

    #[divan::bench]
    fn decode_large(bencher: Bencher) {
        through(bencher, LARGE.as_str(), &large());
    }

    #[divan::bench]
    fn decode_large_direct(bencher: Bencher) {
        direct::<Large>(bencher, LARGE.as_str());
    }
}
