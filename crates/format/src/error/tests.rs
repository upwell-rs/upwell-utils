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
