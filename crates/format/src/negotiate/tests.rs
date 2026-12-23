use super::*;

const OFFERS: [&[&str]; 3] = [
    &["application/json", "text/json"],
    &["application/yaml"],
    &[],
];

fn pick(accept: Option<&str>) -> Option<usize> {
    negotiate(accept, OFFERS.len(), |index| OFFERS[index])
}

#[test]
fn a_missing_header_gives_the_first_offer() {
    assert_eq!(pick(None), Some(0));
    assert_eq!(negotiate(None, 0, |_| &[]), None);
}

#[test]
fn the_highest_weight_wins() {
    assert_eq!(
        pick(Some("application/yaml, application/json;q=0.5")),
        Some(1)
    );
    assert_eq!(
        pick(Some("application/yaml;q=0.5, application/json")),
        Some(0)
    );
}

#[test]
fn equal_weights_keep_the_earlier_offer() {
    assert_eq!(pick(Some("application/yaml, application/json")), Some(0));
    assert_eq!(pick(Some("*/*")), Some(0));
}

#[test]
fn a_specific_range_beats_a_wildcard() {
    assert_eq!(pick(Some("*/*;q=0.1, application/yaml;q=0.9")), Some(1));
    assert_eq!(
        pick(Some("application/*;q=0.2, application/yaml;q=0.3")),
        Some(1)
    );
    assert_eq!(
        pick(Some("application/*;q=0.5, application/json;q=0.1")),
        Some(1)
    );
}

#[test]
fn q_zero_excludes_a_type() {
    assert_eq!(pick(Some("*/*, application/json;q=0")), Some(0));
    assert_eq!(pick(Some("application/json;q=0")), None);
    assert_eq!(pick(Some("text/json;q=0, application/yaml;q=0.1")), Some(1));
    assert_eq!(pick(Some("text/json;q=0, */*;q=0.1")), Some(0));
}

#[test]
fn weights_count_in_thousandths() {
    assert_eq!(
        pick(Some("application/json;q=0.0004, application/yaml;q=0.001")),
        Some(1)
    );
}

#[test]
fn a_malformed_weight_counts_as_one() {
    assert_eq!(
        pick(Some("application/json;q=abc, application/yaml;q=0.9")),
        Some(0)
    );
    assert_eq!(
        pick(Some("application/json;q=NaN, application/yaml;q=0.9")),
        Some(0)
    );
}

#[test]
fn matching_ignores_case_and_parameters() {
    assert_eq!(pick(Some("APPLICATION/YAML ; charset=utf-8")), Some(1));
    assert_eq!(pick(Some("image/png")), None);
}

#[test]
fn a_strict_offer_beats_an_equally_ranked_lenient_one() {
    let lenient = |index: usize| index == 0;
    let media = |_: usize| -> &[&str] { &["application/json"] };

    assert_eq!(negotiate_offers(Some("*/*"), 2, media, lenient), Some(1));
    assert_eq!(negotiate_offers(None, 2, media, lenient), Some(1));
    assert_eq!(negotiate_offers(None, 1, media, lenient), Some(0));
    assert_eq!(
        negotiate_offers(Some("application/json;q=0.5"), 2, media, |_| true),
        Some(0)
    );
}

#[test]
fn a_comma_inside_a_quoted_parameter_does_not_split_the_item() {
    let accept = r#"application/json;profile="a,b";q=0, application/yaml;q=0.5"#;

    assert_eq!(pick(Some(accept)), Some(1));
}

#[test]
fn a_semicolon_inside_a_quoted_parameter_is_not_a_weight() {
    let accept = r#"application/json;profile="a;q=0.1;b";q=0, application/yaml;q=0.5"#;

    assert_eq!(pick(Some(accept)), Some(1));
}

#[test]
fn an_escaped_quote_does_not_end_a_quoted_parameter() {
    let accept = r#"application/json;profile="a\",q=1";q=0, application/yaml;q=0.5"#;

    assert_eq!(pick(Some(accept)), Some(1));
}
