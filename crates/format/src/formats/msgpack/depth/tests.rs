use super::{MAX_DEPTH, too_deep};

/// `levels` nested one-element arrays around the integer 1.
fn nested_arrays(levels: usize) -> Vec<u8> {
    let mut bytes = vec![0x91; levels];
    bytes.push(0x01);
    bytes
}

#[test]
fn depth_lets_the_limit_through_and_stops_past_it() {
    assert_eq!(too_deep(&nested_arrays(MAX_DEPTH)), None);
    assert_eq!(too_deep(&nested_arrays(MAX_DEPTH + 1)), Some(MAX_DEPTH));
}

#[test]
fn depth_counts_empty_containers() {
    let mut bytes = vec![0x91; MAX_DEPTH];
    bytes.push(0x90);

    assert_eq!(too_deep(&bytes), Some(MAX_DEPTH));
}

#[test]
fn depth_counts_wide_headers_and_map_entries() {
    let mut bytes = Vec::new();
    for level in 0..=MAX_DEPTH {
        bytes.extend_from_slice(match level % 4 {
            0 => &[0xdc, 0x00, 0x01][..],
            1 => &[0xdd, 0x00, 0x00, 0x00, 0x01][..],
            2 => &[0xde, 0x00, 0x01, 0x01][..],
            _ => &[0xdf, 0x00, 0x00, 0x00, 0x01, 0x01][..],
        });
    }

    assert!(too_deep(&bytes).is_some());
}

#[test]
fn depth_returns_to_the_parent_after_a_finished_container() {
    let mut bytes = vec![0x92, 0x91, 0x01];
    bytes.extend(nested_arrays(MAX_DEPTH - 1));

    assert_eq!(too_deep(&bytes), None);
}

#[test]
fn depth_skips_payloads_that_look_like_arrays() {
    let mut bytes = vec![0x95];
    bytes.push(0xa5);
    bytes.extend_from_slice(&[0x91; 5]);
    bytes.extend_from_slice(&[0xc4, 0x03, 0x91, 0x91, 0x91]);
    bytes.extend_from_slice(&[0xc7, 0x02, 0x01, 0x91, 0x91]);
    bytes.extend_from_slice(&[0xd5, 0x01, 0x91, 0x91]);
    bytes.extend(nested_arrays(MAX_DEPTH - 1));

    assert_eq!(too_deep(&bytes), None);
}

#[test]
fn depth_ends_at_the_first_value() {
    let mut bytes = vec![0x01];
    bytes.extend(nested_arrays(MAX_DEPTH + 1));

    assert_eq!(too_deep(&bytes), None);
}

#[test]
fn depth_leaves_truncated_and_reserved_input_to_the_decoder() {
    assert_eq!(too_deep(&[]), None);
    assert_eq!(too_deep(&[0xdd, 0x00]), None);
    assert_eq!(too_deep(&[0x91, 0xc1]), None);
    assert_eq!(too_deep(&[0xc6, 0xff, 0xff, 0xff, 0xff, 0x91]), None);
    assert_eq!(too_deep(&[0xdd, 0xff, 0xff, 0xff, 0xff, 0x01]), None);
}
