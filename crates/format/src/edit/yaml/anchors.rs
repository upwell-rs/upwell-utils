//! Where an entry of a mapping holds an anchor, whose node an alias elsewhere may read.

use yaml_edit::{MappingEntry, SyntaxKind};

/// Whether `entry`'s key or value holds an anchor, which an alias elsewhere may read.
pub(super) fn holds_anchor(entry: &MappingEntry) -> bool {
    yaml_edit::lex(&entry.to_string())
        .iter()
        .any(|(kind, _)| *kind == SyntaxKind::ANCHOR)
}

/// Whether the node of `entry` carries an anchor of its own (`key: &name`), rather than only
/// nodes below it: an anchor between its colon and its first content.
pub(super) fn has_own_anchor(entry: &MappingEntry) -> bool {
    let text = entry.to_string();
    let tokens = yaml_edit::lex(&text);

    tokens
        .iter()
        .skip_while(|(kind, _)| *kind != SyntaxKind::COLON)
        .skip(1)
        .take_while(|(kind, _)| {
            matches!(
                kind,
                SyntaxKind::WHITESPACE
                    | SyntaxKind::NEWLINE
                    | SyntaxKind::INDENT
                    | SyntaxKind::COMMENT
                    | SyntaxKind::ANCHOR
                    | SyntaxKind::TAG
            )
        })
        .any(|(kind, _)| *kind == SyntaxKind::ANCHOR)
}
