//! Which rules apply to which format.

use crate::wire::{Any, Binary, Rule, Target, Text, within};
use crate::{Cons, Format, FormatId, Nil};

/// A format of the tests, named like none of the crate's.
struct Named;

impl Format for Named {
    const ID: FormatId = FormatId::new("named");
    const MEDIA_TYPES: &'static [&'static str] = &["Application/Named; v=1", "text/shared"];
}

/// Another parser of [`Named`]'s format.
struct NamedToo;

impl Format for NamedToo {
    const ID: FormatId = FormatId::new("named-too");
    const MEDIA_TYPES: &'static [&'static str] = &["application/named"];
}

/// Reads [`Named`]'s second media type, which is not its own.
struct Reader;

impl Format for Reader {
    const ID: FormatId = FormatId::new("reader");
    const MEDIA_TYPES: &'static [&'static str] = &["text/shared"];
}

/// A binary format with no media type.
struct Raw;

impl Format for Raw {
    const ID: FormatId = FormatId::new("raw");
    const BINARY: bool = true;
}

fn applies<R: Rule, F: Format>() -> bool {
    within::<F, _>(|| R::applies(Target::current(true)))
}

#[test]
fn text_and_binary_follow_the_running_format_not_serde() {
    assert!(applies::<Binary, Raw>());
    assert!(!applies::<Text, Raw>());
    assert!(applies::<Text, Named>());
    assert!(!applies::<Binary, Named>());
    assert!(applies::<Any, Raw>());
}

#[test]
fn text_and_binary_follow_serde_when_no_format_runs() {
    assert!(Text::applies(Target::current(true)));
    assert!(!Binary::applies(Target::current(true)));
    assert!(Binary::applies(Target::current(false)));
    assert!(!Text::applies(Target::current(false)));
}

#[test]
fn a_format_rule_applies_by_id_or_own_media_type() {
    assert!(applies::<Named, Named>());
    assert!(applies::<Raw, Raw>());
    assert!(applies::<Named, NamedToo>());
    assert!(applies::<NamedToo, Named>());
    assert!(!applies::<Reader, Named>());
    assert!(!applies::<Named, Raw>());
    assert!(!Named::applies(Target::current(true)));
}

#[test]
fn a_set_rule_applies_to_each_member() {
    assert!(applies::<(Reader, Raw), Raw>());
    assert!(applies::<Cons<Reader, Cons<Named, Nil>>, NamedToo>());
    assert!(!applies::<(Reader, Raw), Named>());
    assert!(!applies::<Nil, Named>());
}

#[test]
fn the_innermost_format_counts_and_the_outer_one_comes_back() {
    let id = || Target::current(true).id();

    within::<Named, _>(|| {
        assert_eq!(within::<Raw, _>(id), Some(Raw::ID));
        assert_eq!(id(), Some(Named::ID));
    });

    assert_eq!(id(), None);
}

#[test]
fn a_panic_ends_the_running_format() {
    let caught = std::panic::catch_unwind(|| within::<Named, _>(|| panic!("in the call")));

    assert!(caught.is_err());
    assert_eq!(Target::current(true).id(), None);
}

#[cfg(all(feature = "json", feature = "sonic-rs", feature = "json5"))]
#[test]
fn a_json_rule_covers_both_json_parsers_but_not_json5() {
    assert!(applies::<crate::Json, crate::SonicJson>());
    assert!(applies::<crate::SonicJson, crate::Json>());
    assert!(!applies::<crate::Json, crate::Json5>());
}
