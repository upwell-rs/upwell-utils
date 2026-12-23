#[cfg(all(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard"
))]
#[test]
fn enabled_holds_every_format_when_all_are_on() {
    use crate::{Enabled, FormatSet, Key};

    let len = <Enabled as FormatSet>::LEN;
    let yaml_index = <Enabled as FormatSet>::find_reader(Key::Extension("yml"));

    assert_eq!(len, 4);
    assert_eq!(yaml_index, Some(2));
}

#[cfg(not(any(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard"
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
    not(any(feature = "json", feature = "toml", feature = "postcard"))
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
    not(any(feature = "json", feature = "toml", feature = "yaml"))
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
    feature = "yaml",
    not(any(feature = "toml", feature = "postcard"))
))]
#[test]
fn enabled_skips_the_formats_that_are_off() {
    use crate::{Enabled, FormatSet, Key};

    let len = <Enabled as FormatSet>::LEN;
    let json = <Enabled as FormatSet>::find_reader(Key::Id("json"));
    let yaml = <Enabled as FormatSet>::find_reader(Key::Id("yaml"));
    let toml = <Enabled as FormatSet>::find_reader(Key::Id("toml"));

    assert_eq!(len, 2);
    assert_eq!(json, Some(0));
    assert_eq!(yaml, Some(1));
    assert_eq!(toml, None);
}
