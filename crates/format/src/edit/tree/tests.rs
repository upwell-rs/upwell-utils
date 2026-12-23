use super::{nest, remove, set};
use crate::edit::Value;

fn map(entries: Vec<(&str, Value)>) -> Value {
    Value::Map(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

#[test]
fn set_creates_missing_maps_and_replaces_in_place() {
    let mut root = map(vec![("a", Value::Int(1)), ("z", Value::Int(2))]);

    set(&mut root, &["b", "c"], Value::Bool(true)).expect("the path is free");
    set(&mut root, &["a"], Value::Int(3)).expect("the key exists");

    assert_eq!(
        root,
        map(vec![
            ("a", Value::Int(3)),
            ("z", Value::Int(2)),
            ("b", map(vec![("c", Value::Bool(true))])),
        ])
    );
}

#[test]
fn set_through_a_scalar_reports_its_depth_and_changes_nothing() {
    let mut root = map(vec![("a", map(vec![("b", Value::Int(1))]))]);
    let before = root.clone();

    assert_eq!(set(&mut root, &["a", "b", "c"], Value::Null), Err(2));
    assert_eq!(root, before);
}

#[test]
fn remove_reports_whether_the_node_was_there() {
    let mut root = map(vec![("a", map(vec![("b", Value::Int(1))]))]);

    assert!(remove(&mut root, &["a", "b"]));
    assert!(!remove(&mut root, &["a", "b"]));
    assert!(!remove(&mut root, &["x", "y"]));
    assert_eq!(root, map(vec![("a", map(vec![]))]));
}

#[test]
fn nest_wraps_the_value_outermost_first() {
    assert_eq!(
        nest(&["a", "b"], &Value::Int(1)),
        map(vec![("a", map(vec![("b", Value::Int(1))]))])
    );
}
