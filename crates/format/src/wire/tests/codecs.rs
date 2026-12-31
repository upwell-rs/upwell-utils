//! Every codec says that it is running, for writing and for reading.

/// Tests that a rule for `$rule` applies while format `$format`, of feature `$feature`, writes and
/// reads.
macro_rules! runs {
    ($($name:ident: $feature:literal, $rule:ident, $format:ty;)+) => {
        $(
            #[cfg(feature = $feature)]
            #[test]
            fn $name() {
                use std::convert::Infallible;

                use crate::formats::testing::round_trip;
                use crate::wire::{Any, Wire};
                use crate::{Encode, $rule};

                /// Text that says which rule wrote it.
                #[derive(Debug, PartialEq)]
                struct Mark;

                impl Wire<$rule> for Mark {
                    type As = String;
                    type Error = &'static str;

                    fn to_wire(&self) -> String {
                        "named".to_owned()
                    }

                    fn from_wire(text: String) -> Result<Self, Self::Error> {
                        (text == "named").then_some(Self).ok_or("another rule wrote it")
                    }
                }

                impl Wire for Mark {
                    type As = String;
                    type Error = Infallible;

                    fn to_wire(&self) -> String {
                        "other".to_owned()
                    }

                    fn from_wire(_text: String) -> Result<Self, Infallible> {
                        panic!("the rule for the format applies")
                    }
                }

                crate::wire!(Mark: $rule, Any);

                /// A root that every format can write.
                #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
                struct Root {
                    mark: Mark,
                }

                let root = Root { mark: Mark };
                let bytes = <$format as Encode<Root>>::encode(&root).expect("the root encodes");

                assert!(bytes.windows(5).any(|part| part == b"named"), "{bytes:?}");
                round_trip::<$format, _>(&root);
            }
        )+
    };
}

runs! {
    json_runs: "json", Json, Json;
    pretty_json_runs: "json", Json, crate::Pretty<Json>;
    sonic_json_runs: "sonic-rs", SonicJson, SonicJson;
    pretty_sonic_json_runs: "sonic-rs", SonicJson, crate::Pretty<SonicJson>;
    json5_runs: "json5", Json5, Json5;
    yaml_runs: "yaml", Yaml, Yaml;
    pretty_yaml_runs: "yaml", Yaml, crate::Pretty<Yaml>;
    toml_runs: "toml", Toml, Toml;
    pretty_toml_runs: "toml", Toml, crate::Pretty<Toml>;
    ron_runs: "ron", Ron, Ron;
    pretty_ron_runs: "ron", Ron, crate::Pretty<Ron>;
    xml_runs: "xml", Xml, Xml;
    form_runs: "form", Form, Form;
    cbor_runs: "cbor", Cbor, Cbor;
    msgpack_runs: "msgpack", MessagePack, MessagePack;
    postcard_runs: "postcard", Postcard, Postcard;
}
