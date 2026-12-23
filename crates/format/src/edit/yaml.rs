//! `YamlDocument`: the YAML editor, through `yaml-edit`, which keeps comments and layout.
//!
//! The syntax tree keeps the file's comments, key order, layout and the block or flow style of
//! every mapping.

use std::str::FromStr;

use yaml_edit::{Mapping, MappingEntry, SyntaxKind, YamlError, YamlNode};

use super::check::{check_at, not_a_map, root_replaced, shape};
use super::tree::nest;
use super::{Document, Edit, Value};
use crate::{Format, FormatError, Location, Yaml};

/// The reason for a YAML text the editor cannot parse.
const SYNTAX: &str = "the text is not valid YAML";

/// The reason for a file of more than one document.
const MULTIPLE_DOCUMENTS: &str = "the YAML editor edits a file with one document";

/// The reason for a value the YAML writer cannot write.
const UNWRITABLE: &str = "the YAML writer cannot write the value";

/// The reason for a value the editor cannot read back after rendering it.
const UNREADABLE: &str = "the YAML editor cannot read the rendered value";

/// The reason for a path that runs through an alias.
const ALIAS: &str = "the path runs through an alias";

/// The reason for a path that runs through a tagged node.
const TAGGED: &str = "the path runs through a tagged node";

/// The reason for a path through a map whose node holds an anchor an alias may read.
const ANCHORED_MAP: &str = "a map on the path holds an anchor an alias may read";

/// The reason for an edit of a value that holds an anchor an alias may read.
const ANCHORED_VALUE: &str = "the value holds an anchor an alias may read";

/// A YAML document open for editing, as [`Yaml`]'s [`Edit`] opens it.
///
/// Everything an edit does not touch is written back as it was read: comments, blank lines, key
/// order, quoting, and the block or flow style of every mapping. A set of an existing key
/// replaces only its value and keeps its comment. A new key goes at the end of its mapping,
/// indented like its siblings. A removed key takes its own line and comment with it.
///
/// A file of more than one document is refused with a `Data` error when it opens.
///
/// An edit never changes what an alias reads. A path that runs through an alias or a tagged
/// node, or through or onto a node that holds an anchor, is a `Data` error instead.
pub struct YamlDocument {
    /// The whole file, with the comments and directives outside its document.
    file: yaml_edit::YamlFile,
    /// The file's single document, which shares the file's syntax tree.
    document: yaml_edit::Document,
}

impl Edit for Yaml {
    type Document = YamlDocument;

    fn open(text: &str) -> Result<YamlDocument, FormatError> {
        let file = yaml_edit::YamlFile::from_str(text).map_err(|error| syntax_error(&error))?;

        if file.documents().nth(1).is_some() {
            return Err(FormatError::data(Yaml::ID).with_reason(MULTIPLE_DOCUMENTS));
        }

        let document = file.ensure_document();

        Ok(YamlDocument { file, document })
    }
}

impl YamlDocument {
    /// The mapping holding the last segment of `path`, or the depth at which the path leaves
    /// the document's mappings: a missing key, to create from there, or a node that is not a
    /// mapping.
    fn parent(&self, path: &[&str]) -> Result<Walk, FormatError> {
        let Some(mut mapping) = self.document.as_mapping() else {
            return Ok(Walk::Stopped(0));
        };

        for (depth, segment) in path[..path.len() - 1].iter().enumerate() {
            let Some(entry) = mapping.find_entry_by_key(*segment) else {
                return Ok(Walk::Missing(mapping, depth));
            };

            if has_own_anchor(&entry) {
                return Err(shape(Yaml::ID, path, ANCHORED_MAP));
            }

            mapping = match entry.value_node() {
                Some(YamlNode::Mapping(child)) => child,
                Some(YamlNode::Alias(_)) => return Err(shape(Yaml::ID, path, ALIAS)),
                Some(YamlNode::TaggedNode(_)) => return Err(shape(Yaml::ID, path, TAGGED)),
                _ => return Ok(Walk::Stopped(depth + 1)),
            };
        }

        Ok(Walk::Found(mapping))
    }
}

/// Where a walk to the mapping holding a path's last segment ended.
enum Walk {
    /// At that mapping.
    Found(Mapping),
    /// At a mapping that lacks the segment at this index.
    Missing(Mapping, usize),
    /// At the node this many segments down, which is absent or not a mapping.
    Stopped(usize),
}

impl Document for YamlDocument {
    fn set(&mut self, path: &[&str], value: &Value) -> Result<(), FormatError> {
        check_at(Yaml::ID, Yaml::LIMITS, path, value)?;

        let Some(last) = path.last() else {
            return Err(root_replaced(Yaml::ID));
        };

        match self.parent(path)? {
            Walk::Found(mapping) => {
                if let Some(entry) = mapping.find_entry_by_key(*last)
                    && holds_anchor(&entry)
                {
                    return Err(shape(Yaml::ID, path, ANCHORED_VALUE));
                }

                mapping.set(*last, &node(path, value)?);
            }
            Walk::Missing(mapping, depth) => {
                let nested = nest(&path[depth + 1..], value);

                mapping.set(path[depth], &node(path, &nested)?);
            }
            Walk::Stopped(0) => {
                let nested = nest(&path[1..], value);

                if !self.document.set(path[0], &node(path, &nested)?) {
                    return Err(not_a_map(Yaml::ID, path));
                }
            }
            Walk::Stopped(_) => return Err(not_a_map(Yaml::ID, path)),
        }

        Ok(())
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        let Some(last) = path.last() else {
            return Err(root_replaced(Yaml::ID));
        };
        let Walk::Found(mapping) = self.parent(path)? else {
            return Ok(false);
        };
        let Some(entry) = mapping.find_entry_by_key(*last) else {
            return Ok(false);
        };

        if holds_anchor(&entry) {
            return Err(shape(Yaml::ID, path, ANCHORED_VALUE));
        }

        Ok(mapping.remove(*last).is_some())
    }

    fn finish(self) -> Result<String, FormatError> {
        Ok(self.file.to_string())
    }
}

/// `value` rendered as YAML and read back as a node to insert.
fn node(path: &[&str], value: &Value) -> Result<yaml_edit::Document, FormatError> {
    let text = serde_yaml_ng::to_string(value).map_err(|_| shape(Yaml::ID, path, UNWRITABLE))?;

    yaml_edit::Document::from_str(&text).map_err(|_| shape(Yaml::ID, path, UNREADABLE))
}

/// Whether `entry`'s key or value holds an anchor, which an alias elsewhere may read.
fn holds_anchor(entry: &MappingEntry) -> bool {
    yaml_edit::lex(&entry.to_string())
        .iter()
        .any(|(kind, _)| *kind == SyntaxKind::ANCHOR)
}

/// Whether the node of `entry` carries an anchor of its own (`key: &name`), rather than only
/// nodes below it: an anchor between its colon and its first content.
fn has_own_anchor(entry: &MappingEntry) -> bool {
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

/// `error` as a syntax error keeping its location, and dropping its message, which may quote
/// the text.
fn syntax_error(error: &YamlError) -> FormatError {
    let located = FormatError::syntax(Yaml::ID).with_reason(SYNTAX);

    match error {
        YamlError::Parse {
            line: Some(line),
            column: Some(column),
            ..
        } => match Location::new(*line, *column) {
            Some(location) => located.with_location(location),
            None => located,
        },
        _ => located,
    }
}

#[cfg(test)]
mod tests;
