//! Per-format decode and encode benches, each next to the same call made directly on the crate
//! the format wraps. See `benches/README.md`.
//!
//! Every format sits behind its own feature, so the bench builds with any feature set.

#[macro_use]
mod macros;

mod docs;
mod families;

format_bench! {
    "json", json, upwell_format::Json, Small = small(), Large = large(),
    encode(v) => serde_json::to_vec(v).expect("encodes"),
    decode(b) => serde_json::from_slice(b).expect("decodes"),
}

format_bench! {
    "sonic-rs", sonic_json, upwell_format::SonicJson, Small = small(), Large = large(),
    encode(v) => sonic_rs::to_vec(v).expect("encodes"),
    decode(b) => sonic_rs::from_slice(b).expect("decodes"),
}

// Direct: `json5::from_str`, which reads the text straight into the target. upwell-format
// instead scans the depth and parses into its own value tree first.
format_bench! {
    "json5", json5, upwell_format::Json5, Small = small(), Large = large(),
    encode(v) => json5::to_string(&v).expect("encodes").into_bytes(),
    decode(b) => json5::from_str(std::str::from_utf8(b).expect("utf-8")).expect("decodes"),
}

format_bench! {
    "toml", toml, upwell_format::Toml, Small = small(), Large = large(),
    encode(v) => toml::to_string(v).expect("encodes").into_bytes(),
    decode(b) => toml::from_str(std::str::from_utf8(b).expect("utf-8")).expect("decodes"),
}

format_bench! {
    "yaml", yaml, upwell_format::Yaml, Small = small(), Large = large(),
    encode(v) => serde_yaml_ng::to_string(v).expect("encodes").into_bytes(),
    decode(b) => serde_yaml_ng::from_slice(b).expect("decodes"),
}

format_bench! {
    "ron", ron, upwell_format::Ron, Small = small(), Large = large(),
    encode(v) => ron::to_string(v).expect("encodes").into_bytes(),
    decode(b) => ron::from_str(std::str::from_utf8(b).expect("utf-8")).expect("decodes"),
}

format_bench! {
    "postcard", postcard, upwell_format::Postcard, Small = small(), Large = large(),
    encode(v) => postcard::to_allocvec(v).expect("encodes"),
    decode(b) => postcard::from_bytes(b).expect("decodes"),
}

// Form holds flat documents only: scalar fields, and a map of strings for the large one.
format_bench! {
    "form", form, upwell_format::Form, Flat = flat(), FlatLarge = flat_large(),
    encode(v) => serde_urlencoded::to_string(v).expect("encodes").into_bytes(),
    decode(b) => serde_urlencoded::from_bytes(b).expect("decodes"),
}

format_bench! {
    "cbor", cbor, upwell_format::Cbor, Small = small(), Large = large(),
    encode(v) => {
        let mut out = Vec::new();

        ciborium::into_writer(v, &mut out).expect("encodes");
        out
    },
    decode(b) => ciborium::from_reader(b).expect("decodes"),
}

// Direct: the decoder with the same depth limit upwell-format sets (`MAX_DEPTH + 2`, here 130),
// without the depth scan or the trailing-bytes check.
format_bench! {
    "msgpack", msgpack, upwell_format::MessagePack, Small = small(), Large = large(),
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
    "xml", xml, upwell_format::Xml, Small = small(), Large = large(),
    encode(v) => quick_xml::se::to_string_with_root("root", v).expect("encodes").into_bytes(),
    decode(b) => quick_xml::de::from_reader(b).expect("decodes"),
}

pretty_bench! {
    "json", pretty_json, upwell_format::Pretty<upwell_format::Json>,
    encode(v) => serde_json::to_vec_pretty(v).expect("encodes"),
}

pretty_bench! {
    "sonic-rs", pretty_sonic_json, upwell_format::Pretty<upwell_format::SonicJson>,
    encode(v) => sonic_rs::to_vec_pretty(v).expect("encodes"),
}

pretty_bench! {
    "toml", pretty_toml, upwell_format::Pretty<upwell_format::Toml>,
    encode(v) => toml::to_string_pretty(v).expect("encodes").into_bytes(),
}

pretty_bench! {
    "yaml", pretty_yaml, upwell_format::Pretty<upwell_format::Yaml>,
    encode(v) => serde_yaml_ng::to_string(v).expect("encodes").into_bytes(),
}

pretty_bench! {
    "ron", pretty_ron, upwell_format::Pretty<upwell_format::Ron>,
    encode(v) => ron::ser::to_string_pretty(v, ron::ser::PrettyConfig::default())
        .expect("encodes")
        .into_bytes(),
}

fn main() {
    divan::main();
}
