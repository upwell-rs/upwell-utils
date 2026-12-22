#[cfg(all(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard",
    feature = "json5",
    feature = "ron",
    feature = "sonic-rs",
    feature = "form",
    feature = "cbor",
    feature = "msgpack",
    feature = "xml"
))]
#[test]
fn enabled_holds_every_format_when_all_are_on() {
    use crate::{Enabled, FormatSet, Key};

    let index = |id| <Enabled as FormatSet>::find_reader(Key::Id(id));

    assert_eq!(<Enabled as FormatSet>::LEN, 11);
    assert_eq!(index("sonic-json"), Some(0));
    assert_eq!(index("json"), Some(1));
    assert_eq!(index("json5"), Some(2));
    assert_eq!(index("toml"), Some(3));
    assert_eq!(index("yaml"), Some(4));
    assert_eq!(index("ron"), Some(5));
    assert_eq!(index("postcard"), Some(6));
    assert_eq!(index("form"), Some(7));
    assert_eq!(index("cbor"), Some(8));
    assert_eq!(index("msgpack"), Some(9));
    assert_eq!(index("xml"), Some(10));
}

#[cfg(not(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard",
    feature = "json5",
    feature = "ron",
    feature = "sonic-rs",
    feature = "form",
    feature = "cbor",
    feature = "msgpack",
    feature = "xml"
)))]
#[test]
fn enabled_is_empty_when_no_format_is_on() {
    use crate::{Enabled, FormatSet, Key};

    let len = <Enabled as FormatSet>::LEN;
    let found = <Enabled as FormatSet>::find_reader(Key::Id("json"));

    assert_eq!(len, 0);
    assert_eq!(found, None);
}

#[cfg(all(
    feature = "yaml",
    not(any(
        feature = "json",
        feature = "toml",
        feature = "postcard",
        feature = "json5",
        feature = "ron",
        feature = "sonic-rs",
        feature = "form",
        feature = "cbor",
        feature = "msgpack",
        feature = "xml"
    ))
))]
#[test]
fn enabled_holds_only_yaml_when_it_is_the_only_feature() {
    use crate::{Enabled, FormatSet, Key};

    let len = <Enabled as FormatSet>::LEN;
    let found = <Enabled as FormatSet>::find_reader(Key::Id("yaml"));

    assert_eq!(len, 1);
    assert_eq!(found, Some(0));
}

#[cfg(all(
    feature = "postcard",
    not(any(
        feature = "json",
        feature = "toml",
        feature = "yaml",
        feature = "json5",
        feature = "ron",
        feature = "sonic-rs",
        feature = "form",
        feature = "cbor",
        feature = "msgpack",
        feature = "xml"
    ))
))]
#[test]
fn enabled_holds_only_postcard_when_it_is_the_only_feature() {
    use crate::{Enabled, FormatSet, Key};

    let len = <Enabled as FormatSet>::LEN;
    let found = <Enabled as FormatSet>::find_reader(Key::Id("postcard"));

    assert_eq!(len, 1);
    assert_eq!(found, Some(0));
}

#[cfg(all(
    feature = "json",
    not(any(
        feature = "toml",
        feature = "yaml",
        feature = "postcard",
        feature = "json5",
        feature = "ron",
        feature = "sonic-rs",
        feature = "form",
        feature = "cbor",
        feature = "msgpack",
        feature = "xml"
    ))
))]
#[test]
fn enabled_skips_the_formats_that_are_off() {
    use crate::{Enabled, FormatSet, Key};

    let json = <Enabled as FormatSet>::find_reader(Key::Id("json"));
    let yaml = <Enabled as FormatSet>::find_reader(Key::Id("yaml"));
    let toml = <Enabled as FormatSet>::find_reader(Key::Id("toml"));

    assert_eq!(<Enabled as FormatSet>::LEN, 1);
    assert_eq!(json, Some(0));
    assert_eq!(yaml, None);
    assert_eq!(toml, None);
}

#[cfg(feature = "json5")]
#[test]
fn json5_reads_the_json_names_when_it_is_on() {
    use crate::{Enabled, FormatSet, Key};

    let by_extension = <Enabled as FormatSet>::find_reader(Key::Extension("json"));
    let by_media_type = <Enabled as FormatSet>::find_reader(Key::MediaType("application/json"));
    let by_id = <Enabled as FormatSet>::find_reader(Key::Id("json5"));

    assert!(by_id.is_some());
    assert_eq!(by_extension, by_id);
    assert_eq!(by_media_type, by_id);
}

#[cfg(feature = "sonic-rs")]
#[test]
fn sonic_json_writes_json_when_it_is_on() {
    use crate::{Enabled, FormatSet, Key};

    let found = <Enabled as FormatSet>::find_writer(Key::Extension("json"));
    let sonic = <Enabled as FormatSet>::find_writer(Key::Id("sonic-json"));

    assert_eq!(found, sonic);
    assert_eq!(found, Some(0));
}

#[cfg(all(feature = "json", not(feature = "sonic-rs")))]
#[test]
fn json_writes_json_without_sonic_json() {
    use crate::{Enabled, FormatSet, Key};

    let found = <Enabled as FormatSet>::find_writer(Key::Extension("json"));
    let json = <Enabled as FormatSet>::find_writer(Key::Id("json"));

    assert_eq!(found, json);
    assert_eq!(found, Some(0));
}

#[cfg(all(feature = "json5", not(any(feature = "json", feature = "sonic-rs"))))]
#[test]
fn json5_writes_json_when_no_strict_json_format_is_on() {
    use crate::{Enabled, FormatSet, Key};

    let found = <Enabled as FormatSet>::find_writer(Key::Extension("json"));

    assert_eq!(found, Some(0));
}

#[cfg(feature = "json5")]
#[test]
fn json5_alone_claims_the_json5_extension() {
    use crate::{Enabled, FormatSet, Key};

    let reader = <Enabled as FormatSet>::find_reader(Key::Extension("json5"));
    let writer = <Enabled as FormatSet>::find_writer(Key::Extension("json5"));
    let json5 = <Enabled as FormatSet>::find_reader(Key::Id("json5"));

    assert_eq!(reader, json5);
    assert_eq!(writer, json5);
}

#[cfg(feature = "ron")]
#[test]
fn ron_is_found_by_its_extension() {
    use crate::{Enabled, FormatSet, Key};

    let found = <Enabled as FormatSet>::find_reader(Key::Extension("ron"));

    assert_eq!(found, <Enabled as FormatSet>::find_reader(Key::Id("ron")));
    assert!(found.is_some());
}

#[cfg(feature = "form")]
#[test]
fn form_is_found_by_its_media_type() {
    use crate::{Enabled, FormatSet, Key};

    let found =
        <Enabled as FormatSet>::find_reader(Key::MediaType("application/x-www-form-urlencoded"));

    assert_eq!(found, <Enabled as FormatSet>::find_reader(Key::Id("form")));
    assert!(found.is_some());
}

#[cfg(feature = "cbor")]
#[test]
fn cbor_is_found_by_its_extension() {
    use crate::{Enabled, FormatSet, Key};

    let found = <Enabled as FormatSet>::find_reader(Key::Extension("cbor"));

    assert_eq!(found, <Enabled as FormatSet>::find_reader(Key::Id("cbor")));
    assert!(found.is_some());
}

#[cfg(feature = "msgpack")]
#[test]
fn msgpack_is_found_by_each_of_its_media_types() {
    use crate::{Enabled, FormatSet, Key};

    let by_id = <Enabled as FormatSet>::find_reader(Key::Id("msgpack"));

    for media_type in [
        "application/msgpack",
        "application/vnd.msgpack",
        "application/x-msgpack",
    ] {
        let found = <Enabled as FormatSet>::find_reader(Key::MediaType(media_type));

        assert_eq!(found, by_id);
    }

    assert!(by_id.is_some());
}

#[cfg(feature = "xml")]
#[test]
fn xml_is_found_by_its_extension_and_both_media_types() {
    use crate::{Enabled, FormatSet, Key};

    let by_id = <Enabled as FormatSet>::find_reader(Key::Id("xml"));

    assert_eq!(
        <Enabled as FormatSet>::find_reader(Key::Extension("xml")),
        by_id
    );
    assert_eq!(
        <Enabled as FormatSet>::find_reader(Key::MediaType("application/xml")),
        by_id
    );
    assert_eq!(
        <Enabled as FormatSet>::find_reader(Key::MediaType("text/xml")),
        by_id
    );
    assert!(by_id.is_some());
}
