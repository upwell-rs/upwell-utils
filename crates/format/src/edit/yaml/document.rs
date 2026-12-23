//! `YamlDocument`: opening a text, walking a key path through its mappings, and the edits.

use std::str::FromStr;

use yaml_edit::{Mapping, MappingEntry, YamlError, YamlFile, YamlNode};

use super::anchors::{has_own_anchor, holds_anchor};
use super::comments::on_one_line;
use super::read::Read;
use crate::edit::check::{UNVERIFIED, not_a_map, shape, single, split_checked, split_key};
use crate::edit::tree::nest;
use crate::edit::{Document, Edit, Value};
use crate::{Format, FormatError, Location, Yaml};

/// The reason for a YAML text the editor cannot parse.
const SYNTAX: &str = "the text is not valid YAML";

/// The reason for an alias of an anchor that no node before it has.
const UNDEFINED_ALIAS: &str = "an alias has no anchor before it";

/// How the reader's message for an alias of an anchor that no node before it has starts.
const UNKNOWN_ANCHOR: &str = "unknown anchor";

/// The reason for a file of more than one document.
const MULTIPLE_DOCUMENTS: &str = "the YAML editor edits a file with one document";

/// The reason for a value the YAML writer cannot write.
const UNWRITABLE: &str = "the YAML writer cannot write the value";

/// The reason for a value the editor cannot read back after rendering it.
const UNREADABLE: &str = "the YAML editor cannot read the rendered value";

/// The reason for an edit of a document that the format does not read, so that no edit of it can
/// be checked.
const UNREAD: &str = "the format does not read the document";

/// The reason for a mapping whose entries the editor and the format's reader see differently.
const UNLIKE: &str = "the YAML editor cannot tell the entries of a map on the path";

/// The reason for a path that runs through an alias.
const ALIAS: &str = "the path runs through an alias";

/// The reason for a path through or onto a map that has an alias for a key.
const ALIAS_KEY: &str = "a map on the path has an alias as a key";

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
/// replaces only its value and keeps its comment: the comments between the key and a scalar or
/// flow value, the one after that value, and the one on a block scalar's first line go on the line
/// of the new value, one after the other, and those inside the value go with it. A new key goes at
/// the end of its mapping, indented like its siblings. A removed key takes its own line and comment
/// with it.
///
/// A path segment names the key that a [`Value`] reads as that text, whatever its type: `404`
/// names the entries `404: …`, `0x194: …` and `"404": …`. The key keeps its text.
///
/// A file of more than one document is refused with a `Data` error when it opens, and one with an
/// alias of an anchor that is not defined before it with a `Syntax` error.
///
/// An edit never changes what an alias reads. A path that runs through an alias or a tagged
/// node, the root included, or through or onto a node that holds an anchor, is a `Data` error
/// instead. So is a path through or onto a key that occurs more than once in its mapping, or a
/// mapping that has an alias for a key; the rest of such a document can be edited.
///
/// Every edit is checked once written: [`Yaml`] must read the edited text as the document with
/// that one change. An edit that fails the check is a `Data` error, and the document stays as it
/// was: a new key after a block scalar that ends the text without a line break, say, which would
/// give the scalar one. So is every edit of a text that opens but that [`Yaml`] does not read,
/// and one through a mapping whose entries the editor and [`Yaml`] read differently.
pub struct YamlDocument {
    text: String,
    /// What the format reads `text` as, or `None` when it does not read it.
    tree: Option<Read>,
}

impl Edit for Yaml {
    type Document = YamlDocument;

    fn open(text: &str) -> Result<YamlDocument, FormatError> {
        let file = YamlFile::from_str(text).map_err(|error| syntax_error(&error))?;

        if file.documents().nth(1).is_some() {
            return Err(FormatError::data(Yaml::ID).with_reason(MULTIPLE_DOCUMENTS));
        }

        let tree = match file.document() {
            Some(_) => read(text)?,
            None => Some(Read::Map(Vec::new())),
        };

        Ok(YamlDocument {
            text: text.to_string(),
            tree,
        })
    }
}

impl YamlDocument {
    /// The document, for the edit at `path`.
    fn draft(&self, path: &[&str]) -> Result<Draft, FormatError> {
        self.tree
            .clone()
            .and_then(|tree| Draft::of(&self.text, tree))
            .ok_or_else(|| shape(Yaml::ID, path, UNREAD))
    }

    /// Keeps the text of `draft`, edited at `path`, when the format reads it as the draft's tree,
    /// with the tree it reads. The next edit starts from both.
    fn keep(&mut self, path: &[&str], draft: &Draft) -> Result<(), FormatError> {
        let text = draft.file.to_string();
        let tree = Read::parse(&text)
            .ok()
            .filter(|read| read.same(&draft.tree))
            .ok_or_else(|| shape(Yaml::ID, path, UNVERIFIED))?;

        self.tree = Some(tree);
        self.text = text;

        Ok(())
    }
}

/// A document being edited: its syntax tree, and the tree the edited text must read as.
struct Draft {
    /// The whole file, with the comments and directives outside its document.
    file: YamlFile,
    /// The file's single document, which shares the file's syntax tree.
    document: yaml_edit::Document,
    /// What the format reads, changed as the syntax tree is.
    tree: Read,
}

/// Where a walk along a path's keys ended.
enum Walk {
    /// At the entry its last key names.
    Held(Place, MappingEntry),
    /// At a mapping that lacks the key at this index of the path.
    Missing(Place, usize),
    /// At the node this many keys down, which is absent or not a mapping.
    Stopped(usize),
}

/// A mapping on a path, in the syntax tree and in what the format reads.
struct Place {
    mapping: Mapping,
    /// The index of the entry the path takes in each mapping from the root, the last one of
    /// [`mapping`](Self::mapping) itself when it holds the path's key.
    at: Vec<usize>,
}

impl Draft {
    /// The draft of `text`, which the format reads as `tree`. `None` when it does not parse.
    fn of(text: &str, tree: Read) -> Option<Self> {
        let file = YamlFile::from_str(text).ok()?;

        Some(Self {
            document: file.ensure_document(),
            file,
            tree,
        })
    }

    /// Walks `path` through the document's mappings.
    fn walk(&mut self, path: &[&str]) -> Result<Walk, FormatError> {
        let (_, parents) = split_key(Yaml::ID, path)?;
        let mut at = Vec::new();

        if self.document.as_tagged().is_some() {
            return Err(shape(Yaml::ID, path, TAGGED));
        }

        let Some(mut mapping) = self.document.as_mapping() else {
            return Ok(Walk::Stopped(0));
        };

        for (depth, segment) in path.iter().enumerate() {
            let read = self.tree.entries_at(&at);
            let Some((index, entry)) = entry(&mapping, read, segment, path)? else {
                return Ok(Walk::Missing(Place { mapping, at }, depth));
            };

            at.push(index);

            if depth == parents.len() {
                return Ok(Walk::Held(Place { mapping, at }, entry));
            }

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

        Ok(Walk::Stopped(path.len()))
    }

    /// The entries the format reads of the mapping at `at`, for the edit at `path`.
    fn entries(
        &mut self,
        at: &[usize],
        path: &[&str],
    ) -> Result<&mut Vec<(Read, Read)>, FormatError> {
        self.tree
            .entries_at(at)
            .ok_or_else(|| shape(Yaml::ID, path, UNLIKE))
    }
}

impl Document for YamlDocument {
    fn set(&mut self, path: &[&str], value: &Value) -> Result<(), FormatError> {
        split_checked(Yaml::ID, Yaml::LIMITS, path, value)?;

        let mut draft = self.draft(path)?;
        let mut walk = draft.walk(path)?;

        if let Walk::Held(_, entry) = &walk
            && !holds_anchor(entry)
            && let Some(text) = on_one_line(&self.text, entry)
        {
            draft =
                Draft::of(&text, draft.tree).ok_or_else(|| shape(Yaml::ID, path, UNVERIFIED))?;
            walk = draft.walk(path)?;
        }

        match walk {
            Walk::Held(place, entry) => {
                let (index, parents) = held(&place, &entry, path)?;

                place.mapping.set(key(&entry, path)?, node(path, value)?);
                draft.entries(parents, path)?[index].1 = Read::from(value);
            }
            Walk::Missing(Place { mapping, at }, depth) => {
                let nested = nest(&path[depth + 1..], value);

                mapping.set(path[depth], node(path, &nested)?);
                draft
                    .entries(&at, path)?
                    .push((Read::from(path[depth]), Read::from(&nested)));
            }
            Walk::Stopped(0) => {
                let nested = nest(&path[1..], value);

                if !draft.document.set(path[0], node(path, &nested)?) {
                    return Err(not_a_map(Yaml::ID, path));
                }

                draft.tree = Read::Map(vec![(Read::from(path[0]), Read::from(&nested))]);
            }
            Walk::Stopped(_) => return Err(not_a_map(Yaml::ID, path)),
        }

        self.keep(path, &draft)
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        split_key(Yaml::ID, path)?;

        let mut draft = self.draft(path)?;
        let Walk::Held(place, entry) = draft.walk(path)? else {
            return Ok(false);
        };
        let (index, parents) = held(&place, &entry, path)?;

        place.mapping.remove(key(&entry, path)?);
        draft.entries(parents, path)?.remove(index);
        self.keep(path, &draft)?;

        Ok(true)
    }

    fn finish(self) -> Result<String, FormatError> {
        Ok(self.text)
    }
}

/// The index of `entry`, the one `place` ends at, and the place of its mapping, for an edit at
/// `path` that replaces or removes the entry's value. A `Data` error when it holds an anchor.
fn held<'p>(
    place: &'p Place,
    entry: &MappingEntry,
    path: &[&str],
) -> Result<(usize, &'p [usize]), FormatError> {
    if holds_anchor(entry) {
        return Err(shape(Yaml::ID, path, ANCHORED_VALUE));
    }

    place
        .at
        .split_last()
        .map(|(index, parents)| (*index, parents))
        .ok_or_else(|| shape(Yaml::ID, path, UNLIKE))
}

/// The key of `entry` as it is written, by which the syntax tree finds the entry.
fn key(entry: &MappingEntry, path: &[&str]) -> Result<YamlNode, FormatError> {
    entry
        .key_node()
        .ok_or_else(|| shape(Yaml::ID, path, UNLIKE))
}

/// The entry of `mapping` whose key the format reads as `segment` of `path`, with its index, or
/// `None` when there is none. `read` is what the format reads the mapping as.
///
/// # Errors
///
/// Returns a `Data` error when more than one entry has that key, when a key is an alias, and when
/// `read` does not have the entries of `mapping`.
fn entry(
    mapping: &Mapping,
    read: Option<&mut Vec<(Read, Read)>>,
    segment: &str,
    path: &[&str],
) -> Result<Option<(usize, MappingEntry)>, FormatError> {
    let written: Vec<MappingEntry> = mapping.entries().collect();
    let read = read
        .filter(|read| read.len() == written.len())
        .ok_or_else(|| shape(Yaml::ID, path, UNLIKE))?;

    if written
        .iter()
        .any(|entry| matches!(entry.key_node(), Some(YamlNode::Alias(_))))
    {
        return Err(shape(Yaml::ID, path, ALIAS_KEY));
    }

    let named = written
        .into_iter()
        .zip(read)
        .enumerate()
        .filter(|(_, (_, (key, _)))| key.segment().as_deref() == Some(segment))
        .map(|(index, (entry, _))| (index, entry));

    single(Yaml::ID, path, named)
}

/// What the format reads `text` as, or `None` when it does not read it.
///
/// # Errors
///
/// Returns a `Syntax` error for the first alias whose anchor no node before it has, where the
/// format's reader finds it. The parser accepts such an alias, and may see one in a text that
/// has none, so only the reader decides.
fn read(text: &str) -> Result<Option<Read>, FormatError> {
    match Read::parse(text) {
        Ok(tree) => Ok(Some(tree)),
        Err(error) if error.to_string().starts_with(UNKNOWN_ANCHOR) => {
            Err(FormatError::syntax(Yaml::ID)
                .with_reason(UNDEFINED_ALIAS)
                .located(Yaml::location(&error)))
        }
        Err(_) => Ok(None),
    }
}

/// `value` rendered as YAML and read back as a node to insert.
fn node(path: &[&str], value: &Value) -> Result<yaml_edit::Document, FormatError> {
    let text = serde_yaml_ng::to_string(value).map_err(|_| shape(Yaml::ID, path, UNWRITABLE))?;

    yaml_edit::Document::from_str(&text).map_err(|_| shape(Yaml::ID, path, UNREADABLE))
}

/// `error` as a syntax error keeping its location, and dropping its message, which may quote
/// the text.
fn syntax_error(error: &YamlError) -> FormatError {
    let location = match error {
        YamlError::Parse {
            line: Some(line),
            column: Some(column),
            ..
        } => Location::new(*line, *column),
        _ => None,
    };

    FormatError::syntax(Yaml::ID)
        .with_reason(SYNTAX)
        .located(location)
}
