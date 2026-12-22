use super::*;

const JSON: FormatId = FormatId::new("json");

#[test]
fn display_never_contains_payload() {
    let payload = br#"{"pw": "hunter2""#;
    let parse = serde_json::from_slice::<serde_json::Value>(payload)
        .expect_err("truncated JSON should not parse");
    let error = FormatError::syntax(JSON)
        .with_location(Location {
            line: parse.line(),
            column: parse.column(),
        })
        .with_source(parse);

    assert!(!error.to_string().contains("hunter2"));
    assert!(!format!("{error:?}").contains("hunter2"));
    assert_eq!(error.kind(), FormatErrorKind::Syntax);
    assert!(error.source().is_some());
}

#[test]
fn display_names_format_kind_and_location() {
    let plain = FormatError::data(JSON);
    let located = FormatError::syntax(JSON).with_location(Location { line: 3, column: 7 });

    assert_eq!(plain.to_string(), "json: data error");
    assert_eq!(
        located.to_string(),
        "json: syntax error at line 3, column 7"
    );
}

#[test]
fn constructors_set_the_kind() {
    assert_eq!(FormatError::syntax(JSON).kind(), FormatErrorKind::Syntax);
    assert_eq!(FormatError::data(JSON).kind(), FormatErrorKind::Data);
    assert_eq!(
        FormatError::unsupported(JSON).kind(),
        FormatErrorKind::Unsupported
    );
    assert_eq!(FormatError::other(JSON).kind(), FormatErrorKind::Other);
    assert_eq!(FormatError::other(JSON).format(), JSON);
    assert_eq!(FormatError::other(JSON).location(), None);
    assert!(FormatError::other(JSON).source().is_none());
}

#[test]
fn error_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync + 'static>() {}

    assert_send_sync::<FormatError>();
}

#[test]
fn location_new_rejects_zero() {
    assert_eq!(Location::new(0, 3), None);
    assert_eq!(Location::new(3, 0), None);
    assert_eq!(Location::new(2, 3), Some(Location { line: 2, column: 3 }));
}

#[test]
fn location_of_offset_counts_characters() {
    assert_eq!(
        Location::of_offset("a\nbé c".as_bytes(), 5),
        Location { line: 2, column: 3 }
    );
}

/// The `serde_json` error for the truncated input `{`.
fn truncated_json_error() -> serde_json::Error {
    serde_json::from_slice::<serde_json::Value>(b"{").expect_err("truncated JSON should not parse")
}

#[test]
fn without_source_drops_the_source() {
    let parse = truncated_json_error();
    let error = FormatError::syntax(JSON).with_source(parse);

    assert!(error.source().is_some());
    assert!(error.without_source().source().is_none());
}

#[test]
fn with_boxed_source_keeps_the_source() {
    let parse = truncated_json_error();
    let error = FormatError::syntax(JSON).with_boxed_source(Box::new(parse));

    assert!(error.source().is_some());
}

#[test]
fn display_appends_path_and_reason_after_the_location() {
    let error = FormatError::data(JSON)
        .with_location(Location { line: 1, column: 2 })
        .with_path("a.b")
        .with_reason("not a table");

    assert_eq!(
        error.to_string(),
        r#"json: data error at line 1, column 2 at "a.b": not a table"#
    );
    assert_eq!(error.path(), Some("a.b"));
    assert_eq!(error.reason(), Some("not a table"));
}

#[test]
fn display_escapes_the_path() {
    let error = FormatError::data(JSON).with_path("a\n'b");

    assert_eq!(error.to_string(), r#"json: data error at "a\n'b""#);
    assert!(!error.to_string().contains('\n'));
}

#[test]
fn location_of_offset_inside_a_character_is_its_start() {
    let expected = Location { line: 1, column: 1 };

    assert_eq!(Location::of_offset("é".as_bytes(), 1), expected);
    assert_eq!(Location::of_offset("é".as_bytes(), 0), expected);
    assert_eq!(
        Location::of_offset("é".as_bytes(), 2),
        Location { line: 1, column: 2 }
    );
    assert_eq!(
        Location::of_offset("a€".as_bytes(), 3),
        Location { line: 1, column: 2 }
    );
}

#[test]
fn location_of_a_stray_continuation_byte_stays_on_its_line() {
    assert_eq!(
        Location::of_offset(b"a\n\x80", 2),
        Location { line: 2, column: 1 }
    );
    assert_eq!(
        Location::of_offset(b"a\x80", 1),
        Location { line: 1, column: 2 }
    );
}

#[test]
fn format_ids_are_ordered_by_name() {
    assert!(FormatId::new("json") < FormatId::new("yaml"));
    assert_eq!(FormatId::new("a").as_str(), "a");
}
