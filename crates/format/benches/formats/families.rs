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

    #[divan::bench(types = [Json, SonicJson, Json5], args = ["small", "large"])]
    fn decode_plain_json<F>(bencher: Bencher, size: &str)
    where
        F: Decode<Small> + Decode<Large>,
    {
        if size == "small" {
            bencher.bench(|| <F as Decode<Small>>::decode(black_box(&SMALL)).expect("decodes"));
        } else {
            bencher.bench(|| <F as Decode<Large>>::decode(black_box(&LARGE)).expect("decodes"));
        }
    }
}

#[cfg(feature = "json5")]
#[divan::bench_group]
mod json5_syntax {
    use std::hint::black_box;
    use std::sync::LazyLock;

    use divan::Bencher;
    use upwell_format::{Decode, Json5};

    use crate::docs::{Large, SMALL_JSON5, Small, large, large_json5, small};

    static LARGE: LazyLock<String> = LazyLock::new(large_json5);

    #[divan::bench]
    fn decode_small(bencher: Bencher) {
        let decoded = <Json5 as Decode<Small>>::decode(SMALL_JSON5.as_bytes()).expect("decodes");

        assert_eq!(decoded, small(), "the JSON5 text holds the small document");
        bencher.bench(|| {
            <Json5 as Decode<Small>>::decode(black_box(SMALL_JSON5.as_bytes())).expect("decodes")
        });
    }

    #[divan::bench]
    fn decode_small_direct(bencher: Bencher) {
        bencher.bench(|| json5::from_str::<Small>(black_box(SMALL_JSON5)).expect("decodes"));
    }

    #[divan::bench]
    fn decode_large(bencher: Bencher) {
        let decoded = <Json5 as Decode<Large>>::decode(LARGE.as_bytes()).expect("decodes");

        assert_eq!(decoded, large(), "the JSON5 text holds the large document");
        bencher.bench(|| {
            <Json5 as Decode<Large>>::decode(black_box(LARGE.as_bytes())).expect("decodes")
        });
    }

    #[divan::bench]
    fn decode_large_direct(bencher: Bencher) {
        bencher.bench(|| json5::from_str::<Large>(black_box(LARGE.as_str())).expect("decodes"));
    }
}
