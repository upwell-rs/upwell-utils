//! The nesting-depth guard `json5` lacks: it recurses without a limit, so deep input overflows
//! the stack.

/// The deepest nesting of `[` and `{` the guard lets through, as `ron` and `serde_json` do.
pub(super) const MAX_DEPTH: usize = 128;

/// The byte offset of the first bracket that opens past [`MAX_DEPTH`] levels, if any.
///
/// The scan is iterative and skips `'…'` and `"…"` strings, with backslash escapes, and `//` and
/// `/* */` comments, so brackets inside them do not count.
pub(super) fn too_deep(bytes: &[u8]) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = 0;

    while let Some(&byte) = bytes.get(index) {
        match byte {
            b'[' | b'{' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Some(index);
                }
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            b'"' | b'\'' => index = end_of_string(bytes, index, byte),
            b'/' => index = end_of_comment(bytes, index),
            _ => {}
        }
        index += 1;
    }

    None
}

/// The index of the closing quote of the string opened at `start`, or the end of `bytes`.
fn end_of_string(bytes: &[u8], start: usize, quote: u8) -> usize {
    let mut index = start + 1;

    while let Some(&byte) = bytes.get(index) {
        match byte {
            b'\\' => index += 1,
            _ if byte == quote => return index,
            _ => {}
        }
        index += 1;
    }

    bytes.len()
}

/// The index of the last byte of the comment starting at `start`, or `start` when none starts
/// there.
fn end_of_comment(bytes: &[u8], start: usize) -> usize {
    match bytes.get(start + 1) {
        Some(b'/') => bytes[start..]
            .iter()
            .position(|&byte| byte == b'\n')
            .map_or(bytes.len(), |offset| start + offset),
        Some(b'*') => bytes[start + 2..]
            .windows(2)
            .position(|pair| pair == b"*/")
            .map_or(bytes.len(), |offset| start + 2 + offset + 1),
        _ => start,
    }
}
