//! `Pretty<F>` encode, next to the direct pretty call on the wrapped crate.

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
