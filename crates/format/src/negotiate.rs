//! Choosing a format to write from an `Accept` header.

use crate::media_type_essence;

/// How specifically an `Accept` range names a media type: `*/*` is 0, `type/*` is 1 and an exact
/// match is 2. `None` when the range does not cover the media type.
fn specificity(range: &str, media_type: &str) -> Option<u8> {
    let (kind, subtype) = media_type.split_once('/').unwrap_or((media_type, ""));
    let (range_kind, range_subtype) = range.split_once('/')?;

    if range_kind == "*" && range_subtype == "*" {
        return Some(0);
    }

    if !range_kind.eq_ignore_ascii_case(kind) {
        return None;
    }

    if range_subtype == "*" {
        return Some(1);
    }

    range_subtype.eq_ignore_ascii_case(subtype).then_some(2)
}

/// Splits `text` on `delimiter` outside double-quoted strings, where `\` escapes the next byte.
/// An unterminated quote runs to the end.
fn split_unquoted(text: &str, delimiter: u8) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);

    std::iter::from_fn(move || {
        let current = rest?;
        let mut quoted = false;
        let mut escaped = false;

        for (index, byte) in current.bytes().enumerate() {
            if escaped {
                escaped = false;
            } else if quoted && byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = !quoted;
            } else if byte == delimiter && !quoted {
                rest = Some(&current[index + 1..]);

                return Some(&current[..index]);
            }
        }

        rest = None;

        Some(current)
    })
}

/// Parses a `q` weight into thousandths. A missing or malformed weight means 1.0.
fn weight(params: &str) -> u16 {
    for param in split_unquoted(params, b';') {
        let Some((name, value)) = param.split_once('=') else {
            continue;
        };

        if name.trim().eq_ignore_ascii_case("q") {
            return value
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|q| !q.is_nan())
                .map_or(1000, |q| (q.clamp(0.0, 1.0) * 1000.0).round() as u16);
        }
    }

    1000
}

/// The weight the header gives `media_type`, through the most specific range that covers it, or
/// `None` when no range does.
fn rank(accept: &str, media_type: &str) -> Option<u16> {
    let mut best: Option<(u8, u16)> = None;

    for item in split_unquoted(accept, b',') {
        let mut parts = split_unquoted(item, b';');
        let range = parts.next().unwrap_or_default();
        let params = item.get(range.len() + 1..).unwrap_or_default();
        let Some(specific) = specificity(range.trim(), media_type) else {
            continue;
        };

        if best.is_none_or(|(current, _)| specific > current) {
            best = Some((specific, weight(params)));
        }
    }

    best.map(|(_, weight)| weight)
}

/// The best weight the header gives any of `media_types`, ignoring those it excludes with `q=0`.
fn best_weight(accept: &str, media_types: &[&str]) -> Option<u16> {
    media_types
        .iter()
        .filter_map(|media_type| rank(accept, media_type_essence(media_type)))
        .filter(|&weight| weight > 0)
        .max()
}

/// Picks the offer that best fits `accept`, where an offer is a list of media types and may be
/// lenient. Among equal weights a strict offer beats a lenient one, then the earlier one wins.
pub(crate) fn negotiate_offers<'a>(
    accept: Option<&str>,
    len: usize,
    media_types: impl Fn(usize) -> &'a [&'a str],
    lenient: impl Fn(usize) -> bool,
) -> Option<usize> {
    let Some(accept) = accept else {
        return (0..len)
            .find(|&index| !lenient(index))
            .or((len > 0).then_some(0));
    };

    let mut best: Option<(usize, (u16, bool))> = None;

    for index in 0..len {
        let Some(weight) = best_weight(accept, media_types(index)) else {
            continue;
        };
        let score = (weight, !lenient(index));

        if best.is_none_or(|(_, current)| score > current) {
            best = Some((index, score));
        }
    }

    best.map(|(index, _)| index)
}

/// Picks the index of the offer that best fits an `Accept` header.
///
/// `media_types(index)` lists the media types the offer at `index` can be served as, for `index`
/// below `len`. The header's `q` weights count in thousandths, `*/*` and `type/*` rank below an
/// exact match, and `q=0` excludes a type. Among offers with the same weight the earlier one
/// wins, so order the offers by preference. Without a header the first offer wins, and an offer
/// with no media types never matches a header. Returns `None` when `len` is 0 or no offer fits.
#[must_use]
pub fn negotiate<'a>(
    accept: Option<&str>,
    len: usize,
    media_types: impl Fn(usize) -> &'a [&'a str],
) -> Option<usize> {
    negotiate_offers(accept, len, media_types, |_| false)
}

#[cfg(test)]
mod tests;
