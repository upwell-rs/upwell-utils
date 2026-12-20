use super::*;
use crate::FormatId;

/// A test format with the id `sample`, the extensions `smp` and `sample`, and the media type
/// `application/json`.
struct Sample;

impl Format for Sample {
    const ID: FormatId = FormatId::new("sample");
    const EXTENSIONS: &'static [&'static str] = &["smp", "sample"];
    const MEDIA_TYPES: &'static [&'static str] = &["application/json"];
}

/// A test format with only an id: it declares no extensions and no media types.
struct Bare;

impl Format for Bare {
    const ID: FormatId = FormatId::new("bare");
}

#[test]
fn media_type_matches_on_essence_ignoring_case_and_parameters() {
    let cases = [
        "application/json",
        "Application/JSON; charset=utf-8",
        "  application/json ;q=0.9",
        "APPLICATION/JSON;",
    ];

    for case in cases {
        assert!(Key::MediaType(case).matches::<Sample>(), "{case}");
    }

    assert!(!Key::MediaType("application/jsonl").matches::<Sample>());
    assert!(!Key::MediaType("text/json").matches::<Sample>());
    assert!(!Key::MediaType("").matches::<Sample>());
}

#[test]
fn media_type_essence_strips_parameters_and_whitespace() {
    assert_eq!(media_type_essence(" text/PLAIN ; charset=x"), "text/PLAIN");
    assert_eq!(media_type_essence("text/plain"), "text/plain");
}

#[test]
fn extension_and_id_match_exactly() {
    assert!(Key::Extension("smp").matches::<Sample>());
    assert!(Key::Extension("sample").matches::<Sample>());
    assert!(!Key::Extension("SMP").matches::<Sample>());
    assert!(!Key::Extension(".smp").matches::<Sample>());

    assert!(Key::Id("sample").matches::<Sample>());
    assert!(!Key::Id("Sample").matches::<Sample>());
}

#[test]
fn a_format_without_extensions_or_media_types_claims_only_its_id() {
    assert!(Key::Id("bare").matches::<Bare>());
    assert!(!Key::Extension("").matches::<Bare>());
    assert!(!Key::MediaType("").matches::<Bare>());
}
