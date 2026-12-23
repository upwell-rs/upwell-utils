//! The nesting-depth guard `rmp-serde` lacks: it never counts enums toward its depth limit, and
//! its default limit of 1024 is deeper than a 2 MiB thread stack holds, so deep input overflows
//! the stack.

#[cfg(test)]
mod tests;

/// The deepest nesting of arrays and maps the guard lets through, as `ron` and `serde_json` do.
pub(super) const MAX_DEPTH: usize = 128;

/// The depth limit handed to `rmp-serde`, so that the scan is the only limit that applies.
///
/// `rmp-serde` fails when its counter reaches zero, so it allows one level less than it is
/// given, and it counts an extension value as one more level than the scan does. Two above
/// [`MAX_DEPTH`] lets every input the scan passes through.
pub(super) const DECODER_DEPTH: usize = MAX_DEPTH + 2;

/// The byte offset of the first array or map that opens past [`MAX_DEPTH`] levels, if any.
///
/// The scan is iterative and walks the first value in `bytes`. It keeps one count of remaining
/// items per open array or map, a map counting two per entry, and skips strings, binaries,
/// extensions and fixed-size scalars by their length, without allocating from a length header.
/// A truncated header, a length past the end or a reserved marker ends the scan with `None`, so
/// the decoder reports it.
pub(super) fn too_deep(bytes: &[u8]) -> Option<usize> {
    let mut open: Vec<u64> = Vec::new();
    let mut index = 0;

    loop {
        let item = Item::at(bytes, index)?;

        if let Item::Container { items, .. } = item {
            if open.len() == MAX_DEPTH {
                return Some(index);
            }

            if items > 0 {
                open.push(items);
                index += item.header_len();
                continue;
            }
        }

        index = index.checked_add(item.len())?;

        if close_finished(&mut open) {
            return None;
        }
    }
}

/// Counts one finished item against the open containers, closing every container it completes.
/// Returns whether the outermost value is finished.
fn close_finished(open: &mut Vec<u64>) -> bool {
    while let Some(remaining) = open.last_mut() {
        *remaining -= 1;

        if *remaining > 0 {
            return false;
        }

        open.pop();
    }

    true
}

/// One MessagePack item, read from its marker and length header.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Item {
    /// A value with no nested items: `header` bytes of marker and length, then `payload` bytes.
    Leaf { header: usize, payload: usize },
    /// An array or map: `header` bytes, then `items` nested items, two per map entry.
    Container { header: usize, items: u64 },
}

impl Item {
    /// The item whose marker is at `index`, or `None` when its header is cut short or its marker
    /// is reserved.
    fn at(bytes: &[u8], index: usize) -> Option<Self> {
        let marker = *bytes.get(index)?;
        let length = |width: usize| read_length(bytes, index + 1, width);
        let leaf = |header: usize, payload: usize| Some(Self::Leaf { header, payload });
        let container = |header: usize, items: u64| Some(Self::Container { header, items });

        match marker {
            0x00..=0x7f | 0xc0 | 0xc2 | 0xc3 | 0xe0..=0xff => leaf(1, 0),
            0x80..=0x8f => container(1, 2 * u64::from(marker & 0x0f)),
            0x90..=0x9f => container(1, u64::from(marker & 0x0f)),
            0xa0..=0xbf => leaf(1, usize::from(marker & 0x1f)),
            0xc1 => None,
            0xc4 => leaf(2, length(1)?),
            0xc5 => leaf(3, length(2)?),
            0xc6 => leaf(5, length(4)?),
            0xc7 => leaf(3, length(1)?),
            0xc8 => leaf(4, length(2)?),
            0xc9 => leaf(6, length(4)?),
            0xca => leaf(1, 4),
            0xcb => leaf(1, 8),
            0xcc | 0xd0 => leaf(1, 1),
            0xcd | 0xd1 => leaf(1, 2),
            0xce | 0xd2 => leaf(1, 4),
            0xcf | 0xd3 => leaf(1, 8),
            0xd4 => leaf(2, 1),
            0xd5 => leaf(2, 2),
            0xd6 => leaf(2, 4),
            0xd7 => leaf(2, 8),
            0xd8 => leaf(2, 16),
            0xd9 => leaf(2, length(1)?),
            0xda => leaf(3, length(2)?),
            0xdb => leaf(5, length(4)?),
            0xdc => container(3, u64::try_from(length(2)?).ok()?),
            0xdd => container(5, u64::try_from(length(4)?).ok()?),
            0xde => container(3, 2 * u64::try_from(length(2)?).ok()?),
            0xdf => container(5, 2 * u64::try_from(length(4)?).ok()?),
        }
    }

    /// The length of the marker and length header.
    fn header_len(self) -> usize {
        match self {
            Self::Leaf { header, .. } | Self::Container { header, .. } => header,
        }
    }

    /// The length of a leaf with its payload, or of an empty container's header.
    fn len(self) -> usize {
        match self {
            Self::Leaf { header, payload } => header.saturating_add(payload),
            Self::Container { header, .. } => header,
        }
    }
}

/// The big-endian length of `width` bytes at `start`, or `None` past the end of `bytes`.
fn read_length(bytes: &[u8], start: usize, width: usize) -> Option<usize> {
    let field = bytes.get(start..start.checked_add(width)?)?;

    field.iter().try_fold(0usize, |length, &byte| {
        length.checked_mul(256)?.checked_add(usize::from(byte))
    })
}
