use crate::{Enabled, FormatSet, Key};

#[cfg(all(
    feature = "json",
    feature = "toml",
    feature = "yaml",
    feature = "postcard"
))]
#[test]
fn enabled_holds_every_format_when_all_are_on() {
    let len = <Enabled as FormatSet>::LEN;
    let yaml_index = <Enabled as FormatSet>::find(Key::Extension("yml"));

    assert_eq!(len, 4);
    assert_eq!(yaml_index, Some(2));
}
