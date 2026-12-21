use super::{DECODER_DEPTH, MAX_DEPTH, too_deep};

/// `levels` nested one-element arrays around the integer 1.
fn nested_arrays(levels: usize) -> Vec<u8> {
    let mut bytes = vec![0x91; levels];
    bytes.push(0x01);
    bytes
}

/// The header lengths of the four [`wide_containers`] levels, each map's including its key.
const WIDE_HEADERS: [usize; 4] = [3, 5, 4, 6];

/// `levels` nested containers with one item or entry each, cycling through `array16`, `array32`,
/// `map16` and `map32`, with nothing inside the innermost.
fn wide_containers(levels: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    for level in 0..levels {
        bytes.extend_from_slice(match level % 4 {
            0 => &[0xdc, 0x00, 0x01][..],
            1 => &[0xdd, 0x00, 0x00, 0x00, 0x01][..],
            2 => &[0xde, 0x00, 0x01, 0x01][..],
            _ => &[0xdf, 0x00, 0x00, 0x00, 0x01, 0x01][..],
        });
    }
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
    let past_limit = MAX_DEPTH / 4 * WIDE_HEADERS.iter().sum::<usize>();
    let mut at_limit = wide_containers(MAX_DEPTH);
    at_limit.push(0x01);

    assert_eq!(too_deep(&wide_containers(MAX_DEPTH + 1)), Some(past_limit));
    assert_eq!(too_deep(&at_limit), None);
}

#[test]
fn depth_returns_to_the_parent_after_a_finished_container() {
    let mut bytes = vec![0x92, 0x91, 0x01];
    bytes.extend(nested_arrays(MAX_DEPTH - 1));

    assert_eq!(too_deep(&bytes), None);
}

#[test]
fn depth_counts_a_key_and_a_value_per_map_entry() {
    // The `fixmap`, `map16` and `map32` headers of a one-entry map.
    let headers: &[&[u8]] = &[
        &[0x81],
        &[0xde, 0x00, 0x01],
        &[0xdf, 0x00, 0x00, 0x00, 0x01],
    ];

    for &header in headers {
        // A two-item array of the map and arrays that pass the limit by one level, so that an
        // entry counted as one item gives `None` and one counted as three moves the offset.
        let mut bytes = vec![0x92];
        bytes.extend_from_slice(header);
        bytes.extend_from_slice(&[0x01, 0x01]);
        let past_limit = bytes.len() + MAX_DEPTH - 1;
        bytes.extend(nested_arrays(MAX_DEPTH));

        assert_eq!(
            too_deep(&bytes),
            Some(past_limit),
            "marker {:#04x}",
            header[0]
        );
    }
}

#[test]
fn depth_reads_every_byte_of_a_container_count() {
    // The `array16`, `array32`, `map16` and `map32` headers of 256 items or entries, and the
    // number of items that follow, two per map entry.
    let containers: &[(&[u8], usize)] = &[
        (&[0xdc, 0x01, 0x00], 256),
        (&[0xdd, 0x00, 0x00, 0x01, 0x00], 256),
        (&[0xde, 0x01, 0x00], 512),
        (&[0xdf, 0x00, 0x00, 0x01, 0x00], 512),
    ];

    for &(header, items) in containers {
        // A two-item array of the container and arrays that pass the limit by one level.
        let mut bytes = vec![0x92];
        bytes.extend_from_slice(header);
        bytes.resize(bytes.len() + items, 0x01);
        let past_limit = bytes.len() + MAX_DEPTH - 1;
        bytes.extend(nested_arrays(MAX_DEPTH));

        assert_eq!(
            too_deep(&bytes),
            Some(past_limit),
            "marker {:#04x}",
            header[0]
        );
    }
}

#[test]
fn depth_skips_payloads_that_look_like_arrays() {
    // The marker, length and extension type of every leaf with a payload, and the payload length.
    let leaves: &[(&[u8], usize)] = &[
        (&[0xa3], 3),
        (&[0xc4, 0x03], 3),
        (&[0xc5, 0x01, 0x03], 259),
        (&[0xc6, 0x00, 0x00, 0x01, 0x03], 259),
        (&[0xc7, 0x03, 0x01], 3),
        (&[0xc8, 0x01, 0x03, 0x01], 259),
        (&[0xc9, 0x00, 0x00, 0x01, 0x03, 0x01], 259),
        (&[0xca], 4),
        (&[0xcb], 8),
        (&[0xcc], 1),
        (&[0xcd], 2),
        (&[0xce], 4),
        (&[0xcf], 8),
        (&[0xd0], 1),
        (&[0xd1], 2),
        (&[0xd2], 4),
        (&[0xd3], 8),
        (&[0xd4, 0x01], 1),
        (&[0xd5, 0x01], 2),
        (&[0xd6, 0x01], 4),
        (&[0xd7, 0x01], 8),
        (&[0xd8, 0x01], 16),
        (&[0xd9, 0x03], 3),
        (&[0xda, 0x01, 0x03], 259),
        (&[0xdb, 0x00, 0x00, 0x01, 0x03], 259),
    ];

    for &(header, payload) in leaves {
        // A two-item array of the leaf and arrays that pass the limit by one level, so that a leaf
        // skipped too short moves the offset and one skipped too long gives `None`.
        let mut bytes = vec![0x92];
        bytes.extend_from_slice(header);
        bytes.resize(bytes.len() + payload, 0x91);
        let past_limit = bytes.len() + MAX_DEPTH - 1;
        bytes.extend(nested_arrays(MAX_DEPTH));

        assert_eq!(
            too_deep(&bytes),
            Some(past_limit),
            "marker {:#04x}",
            header[0]
        );
    }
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

#[test]
fn decoder_depth_matches_the_bench_twin() {
    assert_eq!(DECODER_DEPTH, 130);
}
