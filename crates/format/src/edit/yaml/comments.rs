//! The comments around a value that spans lines, which the syntax tree would drop with the value.

use yaml_edit::{MappingEntry, SyntaxKind, TextPosition, YamlNode};

/// `text` with the value of its `entry` as a placeholder on one line, and the comments around
/// that value after it on that line, in their order, where a set of the entry keeps them. The
/// comments inside the value go. The comment on a block scalar's first line is around it.
///
/// `None` when the value is on one line or has no comment around or inside it, and when it is a
/// block collection: a set keeps the comment on its key's line, and those below are inside it.
pub(super) fn on_one_line(text: &str, entry: &MappingEntry) -> Option<String> {
    let from = entry.key_node()?.byte_range().end as usize;
    let value = content(&entry.value_node()?)?;
    let written = text.get(value.start as usize..value.end as usize)?;
    let end = value.start as usize + written.trim_end_matches([' ', '\t', '\r', '\n']).len();
    let block = written.starts_with(['|', '>']);
    let header = yaml_edit::lex(
        written
            .split(['\n', '\r'])
            .next()
            .filter(|_| block)
            .unwrap_or_default(),
    );
    let head = yaml_edit::lex(text.get(from..value.start as usize)?);
    let colon = head
        .iter()
        .position(|(kind, _)| *kind == SyntaxKind::COLON)?;
    let (key, before) = head.split_at(colon + 1);
    let from = from + key.iter().map(|(_, token)| token.len()).sum::<usize>();
    let after = comment_after(text.get(end..entry.byte_range().end as usize)?);
    let end = end + after.len();
    let old = text.get(from..end)?;

    let gap = if after.starts_with('#') { " " } else { "" };
    let comments = comments(before) + &comments(&header) + gap + after;
    let commented = !comments.is_empty()
        || !block
            && yaml_edit::lex(old)
                .iter()
                .any(|(kind, _)| *kind == SyntaxKind::COMMENT);

    if !commented || !old.contains(['\n', '\r']) {
        return None;
    }

    let rest = text.get(end..)?;
    let line_break = if comments.is_empty() || rest.is_empty() || rest.starts_with(['\n', '\r']) {
        ""
    } else if old.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };

    Some(format!(
        "{} 0{comments}{line_break}{rest}",
        text.get(..from)?
    ))
}

/// The place of the scalar or flow collection `node` is, without its tag, or `None` for a block
/// collection.
fn content(node: &YamlNode) -> Option<TextPosition> {
    match node {
        YamlNode::Scalar(scalar) => Some(scalar.byte_range()),
        YamlNode::Mapping(mapping) => mapping.is_flow_style().then(|| mapping.byte_range()),
        YamlNode::Sequence(items) => items.is_flow_style().then(|| items.byte_range()),
        YamlNode::Alias(_) => Some(node.byte_range()),
        YamlNode::TaggedNode(tagged) => {
            let inner = tagged
                .value()
                .map(YamlNode::Scalar)
                .or_else(|| tagged.as_mapping().map(YamlNode::Mapping))
                .or_else(|| tagged.as_sequence().map(YamlNode::Sequence))?;

            content(&inner)
        }
    }
}

/// The comments of `tokens`, each after the space before it on its line, or after one space.
fn comments(tokens: &[(SyntaxKind, &str)]) -> String {
    let mut comments = String::new();
    let mut space = " ";

    for (kind, token) in tokens {
        match kind {
            SyntaxKind::WHITESPACE => space = token,
            SyntaxKind::COMMENT => {
                comments.push_str(space);
                comments.push_str(token);
                space = " ";
            }
            _ => space = " ",
        }
    }

    comments
}

/// The comment that `text` starts with, after spaces on its line, with those spaces, or nothing.
fn comment_after(text: &str) -> &str {
    let end = text.find(['\n', '\r']).unwrap_or(text.len());

    text.get(..end)
        .filter(|line| line.trim_start_matches([' ', '\t']).starts_with('#'))
        .unwrap_or_default()
}
