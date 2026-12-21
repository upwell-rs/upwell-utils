//! One group per format: decode and encode, each next to the direct call on the wrapped crate.

format_bench! {
    "json", json, upwell_format::Json, crate::docs::Small = crate::docs::small(), crate::docs::Large = crate::docs::large(),
    encode(v) => serde_json::to_vec(v).expect("encodes"),
    decode(b) => serde_json::from_slice(b).expect("decodes"),
}

format_bench! {
    "sonic-rs", sonic_json, upwell_format::SonicJson, crate::docs::Small = crate::docs::small(), crate::docs::Large = crate::docs::large(),
    encode(v) => sonic_rs::to_vec(v).expect("encodes"),
    decode(b) => sonic_rs::from_slice(b).expect("decodes"),
}

// Direct: `json5::from_str`, which reads the text straight into the target. upwell-format
// instead scans the depth and parses into its own value tree first.
format_bench! {
    "json5", json5, upwell_format::Json5, crate::docs::Small = crate::docs::small(), crate::docs::Large = crate::docs::large(),
    encode(v) => json5::to_string(&v).expect("encodes").into_bytes(),
    decode(b) => json5::from_str(std::str::from_utf8(b).expect("utf-8")).expect("decodes"),
}

format_bench! {
    "toml", toml, upwell_format::Toml, crate::docs::Small = crate::docs::small(), crate::docs::Large = crate::docs::large(),
    encode(v) => toml::to_string(v).expect("encodes").into_bytes(),
    decode(b) => toml::from_str(std::str::from_utf8(b).expect("utf-8")).expect("decodes"),
}

format_bench! {
    "yaml", yaml, upwell_format::Yaml, crate::docs::Small = crate::docs::small(), crate::docs::Large = crate::docs::large(),
    encode(v) => serde_yaml_ng::to_string(v).expect("encodes").into_bytes(),
    decode(b) => serde_yaml_ng::from_slice(b).expect("decodes"),
}

format_bench! {
    "ron", ron, upwell_format::Ron, crate::docs::Small = crate::docs::small(), crate::docs::Large = crate::docs::large(),
    encode(v) => ron::to_string(v).expect("encodes").into_bytes(),
    decode(b) => ron::from_str(std::str::from_utf8(b).expect("utf-8")).expect("decodes"),
}

format_bench! {
    "postcard", postcard, upwell_format::Postcard, crate::docs::Small = crate::docs::small(), crate::docs::Large = crate::docs::large(),
    encode(v) => postcard::to_allocvec(v).expect("encodes"),
    decode(b) => postcard::from_bytes(b).expect("decodes"),
}

// Form holds flat documents only: scalar fields, and a map of strings for the large one.
format_bench! {
    "form", form, upwell_format::Form, crate::docs::Flat = crate::docs::flat(), crate::docs::FlatLarge = crate::docs::flat_large(),
    encode(v) => serde_urlencoded::to_string(v).expect("encodes").into_bytes(),
    decode(b) => serde_urlencoded::from_bytes(b).expect("decodes"),
}

format_bench! {
    "cbor", cbor, upwell_format::Cbor, crate::docs::Small = crate::docs::small(), crate::docs::Large = crate::docs::large(),
    encode(v) => {
        let mut out = Vec::new();

        ciborium::into_writer(v, &mut out).expect("encodes");

        out
    },
    decode(b) => ciborium::from_reader(b).expect("decodes"),
}

// Direct: the decoder with the same depth limit upwell-format sets (`DECODER_DEPTH`, `MAX_DEPTH + 2`,
// here 130; a unit test in `src/formats/msgpack/depth/tests.rs` keeps the two equal),
// without the depth scan or the trailing-bytes check.
format_bench! {
    "msgpack", msgpack, upwell_format::MessagePack, crate::docs::Small = crate::docs::small(), crate::docs::Large = crate::docs::large(),
    encode(v) => rmp_serde::to_vec_named(v).expect("encodes"),
    decode(b) => {
        let mut rest = b;
        let mut decoder = rmp_serde::Deserializer::new(&mut rest);

        decoder.set_max_depth(130);

        serde::Deserialize::deserialize(&mut decoder).expect("decodes")
    },
}

// Xml writes and reads typed documents under a `root` element.
format_bench! {
    "xml", xml, upwell_format::Xml, crate::docs::Small = crate::docs::small(), crate::docs::Large = crate::docs::large(),
    encode(v) => quick_xml::se::to_string_with_root("root", v).expect("encodes").into_bytes(),
    decode(b) => quick_xml::de::from_reader(b).expect("decodes"),
}
