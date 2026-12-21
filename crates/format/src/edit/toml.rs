//! `TomlDocument`: the TOML editor, through `toml_edit`, which keeps comments and layout.

use toml_edit::{
    Array, ArrayOfTables, Decor, DocumentMut, InlineTable, Item, Key, RawString, Table,
    Value as TomlValue,
};

use super::check::{Fault, check_at, not_a_map, root_replaced};
use super::{Document, Edit, Value, tree};
use crate::{Format, FormatError, Location, Toml};

/// The reason for a null, which the limits refuse first.
const NULL: &str = "the format has no null";

/// The reason for an integer outside `i64`, which the limits refuse first.
const INT_OUT_OF_RANGE: &str = "the integer is outside the format's range (i64)";

impl Edit for Toml {
    type Document = TomlDocument;

    fn open(text: &str) -> Result<TomlDocument, FormatError> {
        TomlDocument::open(text)
    }
}

/// A TOML document open for editing, as [`Toml`]'s [`Edit`] opens it.
///
/// Everything an edit does not touch is written back as it was read: comments, blank lines,
/// key order, quoting and the style of every table. A set of an existing key replaces only its
/// value and keeps the comments around it. A new key goes at the end of its table, spaced like
/// its siblings, and a new table takes the style of the table it is added to: a `[header]`
/// table in a standard table, dotted keys in a dotted one, an inline table in an inline one.
/// A removed entry takes its own comments with it, but not the comments above a blank line before
/// it, which stay where they were. A table replaced by a value keeps the comments above its
/// header, and the value is spaced like its siblings.
pub struct TomlDocument {
    document: DocumentMut,
}

impl TomlDocument {
    /// Parses `text` with `toml_edit`. An empty text is a new, empty document.
    fn open(text: &str) -> Result<Self, FormatError> {
        let document = text.parse::<DocumentMut>().map_err(|error| {
            let syntax = FormatError::syntax(Toml::ID);

            match error.span() {
                Some(span) => {
                    syntax.with_location(Location::of_offset(text.as_bytes(), span.start))
                }
                None => syntax,
            }
        })?;

        Ok(Self { document })
    }
}

impl Document for TomlDocument {
    fn set(&mut self, path: &[&str], value: &Value) -> Result<(), FormatError> {
        check_at(Toml::ID, Toml::LIMITS, path, value)?;

        let Some((last, parents)) = path.split_last() else {
            return Err(root_replaced(Toml::ID));
        };
        let failed = |fault: Fault| fault.into_error(Toml::ID, path);
        let kept = Kept::plan(self.document.as_table(), path, Some(value));
        let mut container = Container::Table(self.document.as_table_mut());

        for (depth, segment) in parents.iter().enumerate() {
            if !container.contains(segment) {
                let nested = tree::nest(&path[depth + 1..], value);

                return container.set(segment, &nested).map_err(failed);
            }

            container = container
                .into_child(segment)
                .ok_or_else(|| not_a_map(Toml::ID, path))?;
        }

        container.set(last, value).map_err(failed)?;

        if let Some(kept) = kept {
            kept.put_back(&mut self.document);
        }

        Ok(())
    }

    fn remove(&mut self, path: &[&str]) -> Result<bool, FormatError> {
        let Some((last, parents)) = path.split_last() else {
            return Err(root_replaced(Toml::ID));
        };
        let kept = Kept::plan(self.document.as_table(), path, None);
        let mut container = Container::Table(self.document.as_table_mut());

        for segment in parents {
            let Some(child) = container.into_child(segment) else {
                return Ok(false);
            };

            container = child;
        }

        let removed = container.remove(last);

        if removed && let Some(kept) = kept {
            kept.put_back(&mut self.document);
        }

        Ok(removed)
    }

    fn finish(self) -> Result<String, FormatError> {
        Ok(self.document.to_string())
    }
}

/// How a table that holds a new table writes it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    /// As a `[header]` table, below a standard table or the root.
    Header,
    /// As dotted keys (`a.b = 1`), below a dotted table.
    Dotted,
}

/// A table of the document, open for an edit.
enum Container<'a> {
    /// The root, a `[header]` table or a dotted table.
    Table(&'a mut Table),
    /// An inline table (`{ a = 1 }`).
    Inline(&'a mut InlineTable),
}

impl<'a> Container<'a> {
    /// Whether the table holds `key`.
    fn contains(&self, key: &str) -> bool {
        match self {
            Self::Table(table) => table.contains_key(key),
            Self::Inline(table) => table.contains_key(key),
        }
    }

    /// The table at `key`, or `None` when the node there is absent or not a table. An array of
    /// tables is not a table.
    fn into_child(self, key: &str) -> Option<Container<'a>> {
        match self {
            Self::Table(table) => match table.get_mut(key)? {
                Item::Table(child) => Some(Self::Table(child)),
                Item::Value(TomlValue::InlineTable(child)) => Some(Self::Inline(child)),
                _ => None,
            },
            Self::Inline(table) => match table.get_mut(key)? {
                TomlValue::InlineTable(child) => Some(Self::Inline(child)),
                _ => None,
            },
        }
    }

    /// Sets `key` to `value`: in place when the table holds it, else as a new last entry
    /// spaced like the entries before it.
    fn set(self, key: &str, value: &Value) -> Result<(), Fault> {
        match self {
            Self::Table(table) => set_in_table(table, key, value),
            Self::Inline(table) => set_in_inline(table, key, value),
        }
    }

    /// Removes `key`. `false` when the table does not hold it.
    fn remove(self, key: &str) -> bool {
        match self {
            Self::Table(table) => remove_from_table(table, key),
            Self::Inline(table) => remove_from_inline(table, key),
        }
    }
}

fn set_in_table(table: &mut Table, key: &str, value: &Value) -> Result<(), Fault> {
    let style = if table.is_dotted() {
        Style::Dotted
    } else {
        Style::Header
    };
    let spacing = Spacing::of_last_value(table);
    let above_old_table = table
        .get_key_value(key)
        .filter(|(_, old)| !old.is_value())
        .map(|(key, old)| leading_prefix(key, old));

    if let Some(old) = table.get_mut(key) {
        *old = replacement(old, value, style)?;

        if let Some(comments) = above_old_table
            && table.get(key).is_some_and(Item::is_value)
        {
            let spacing = spacing.unwrap_or_default();

            spacing.below(&comments).apply(table, key);
        }

        return Ok(());
    }

    table.insert(key, new_item(value, style)?);

    if let Some(spacing) = spacing {
        spacing.apply(table, key);
    }

    Ok(())
}

fn set_in_inline(table: &mut InlineTable, key: &str, value: &Value) -> Result<(), Fault> {
    let mut new = inline(value)?;

    if let Some(old) = table.get_mut(key) {
        *new.decor_mut() = std::mem::take(old.decor_mut());
        *old = new;

        return Ok(());
    }

    let closing = take_closing_space(table);

    table.insert(key, new);

    if let (Some(closing), Some(added)) = (closing, table.get_mut(key)) {
        added.decor_mut().set_suffix(closing);
    }

    Ok(())
}

/// Removes `key` from a standard or dotted table. A table left empty is shown, so it still reads
/// as an empty table.
fn remove_from_table(table: &mut Table, key: &str) -> bool {
    if table.remove(key).is_none() {
        return false;
    }

    if table.is_empty() {
        table.set_implicit(false);
        table.set_dotted(false);
    }

    true
}

/// Removes `key` from an inline table, handing the space before the closing brace to the new
/// last entry when the removed one was last.
fn remove_from_inline(table: &mut InlineTable, key: &str) -> bool {
    let was_last = table.iter().last().is_some_and(|(last, _)| last == key);
    let Some(removed) = table.remove(key) else {
        return false;
    };

    if was_last
        && let Some(closing) = removed.decor().suffix().cloned()
        && let Some((_, last)) = table.iter_mut().last()
    {
        last.decor_mut().set_suffix(closing);
    }

    true
}

/// A step from a table to a table it holds: the key, and the index when the key holds an array
/// of tables.
type Step = (String, Option<usize>);

/// A line of the document that comments can go above.
#[derive(Clone, PartialEq, Eq)]
enum Entry {
    /// The header of the table at the path.
    Header(Vec<Step>),
    /// The key-value entry with key `.1` of the table at `.0`.
    Key(Vec<Step>, String),
}

impl Entry {
    /// Whether this is the line of the node at `path` or a line inside it.
    fn under(&self, path: &[&str]) -> bool {
        let (steps, key) = match self {
            Self::Header(steps) => (steps, None),
            Self::Key(steps, key) => (steps, Some(key.as_str())),
        };
        let keys: Vec<&str> = steps
            .iter()
            .map(|(key, _)| key.as_str())
            .chain(key)
            .collect();

        keys.starts_with(path)
    }
}

/// The headers and key-value entries of `root` in the order the document writes them, each with
/// the text written above it and whether it is a dotted key. `toml_edit` writes the entries of a
/// dotted table together, so a dotted key may be written away from where the text had it.
fn entries(root: &Table) -> Vec<(Entry, &str, bool)> {
    let mut entries = Vec::new();

    for (steps, table) in headers(root) {
        if !steps.is_empty() {
            entries.push((
                Entry::Header(steps.clone()),
                text(table.decor().prefix()),
                false,
            ));
        }

        for (keys, _) in table.get_values() {
            let Some((key, tables)) = keys.split_last() else {
                continue;
            };
            let mut at = steps.clone();

            at.extend(tables.iter().map(|table| (table.get().to_string(), None)));
            entries.push((
                Entry::Key(at, key.get().to_string()),
                text(key.leaf_decor().prefix()),
                !tables.is_empty(),
            ));
        }
    }

    entries
}

/// The text of `raw`, empty when it has none.
fn text(raw: Option<&RawString>) -> &str {
    raw.and_then(RawString::as_str).unwrap_or("")
}

/// Which of the headers below a replaced table or array of tables its replacement writes in
/// their place, keeping their comments. A replacement writes its own key-value entries where the
/// old ones were.
enum Reuse {
    /// None: the node is removed.
    Nothing,
    /// The header of the replaced table itself.
    Own,
    /// The headers of the first this many tables of the replaced array of tables.
    Tables(usize),
    /// The first header the document writes, whose comments go above the new entry.
    First,
}

impl Reuse {
    /// What `replacement` reuses when it sets `old` to `value`.
    fn of(old: &Item, value: &Value) -> Self {
        match (old, value) {
            (Item::Table(_), Value::Map(_)) => Self::Own,
            (Item::ArrayOfTables(_), Value::Seq(items)) if is_tables(items) => {
                Self::Tables(items.len())
            }
            _ => Self::First,
        }
    }

    /// Whether `entry`, of the node at `path`, stays; `first` when it is the first header the
    /// node writes.
    fn keeps(&self, entry: &Entry, path: &[&str], first: bool) -> bool {
        match (self, entry) {
            (Self::Nothing, _) => false,
            (_, Entry::Key(..)) => true,
            (Self::Own, Entry::Header(steps)) => steps.len() == path.len(),
            (Self::Tables(count), Entry::Header(steps)) => {
                steps.len() == path.len()
                    && steps
                        .last()
                        .and_then(|(_, index)| *index)
                        .is_some_and(|index| index < *count)
            }
            (Self::First, Entry::Header(_)) => first,
        }
    }
}

/// Comments that an edit taking entries away keeps: above each run of entries it takes away, the
/// comments above a blank line, which belong to the entry before the run. Above a dotted key, which
/// may come from anywhere in its table, they are kept even inside a run.
struct Kept(Vec<Moved>);

/// Comments that go below the entry `after` (`None`: the start of the document) once the edit
/// is done, or above `before` (`None`: the end) when `after` is gone too.
struct Moved {
    comments: String,
    after: Option<Entry>,
    before: Option<Entry>,
}

impl Kept {
    /// What removing `path` from the table `root` (`value` is `None`), or setting it to `value`,
    /// keeps, or `None` when it keeps no comment.
    fn plan(root: &Table, path: &[&str], value: Option<&Value>) -> Option<Self> {
        let (last, parents) = path.split_last()?;
        let mut table = root;

        for segment in parents {
            table = table.get(segment)?.as_table()?;
        }

        let old = table.get(last)?;
        let reuse = match value {
            None => Reuse::Nothing,
            Some(_) if old.is_value() => return None,
            Some(value) => Reuse::of(old, value),
        };
        let entries = entries(root);
        let first = entries
            .iter()
            .position(|(entry, ..)| matches!(entry, Entry::Header(_)) && entry.under(path));
        let gone: Vec<bool> = entries
            .iter()
            .enumerate()
            .map(|(at, (entry, ..))| {
                entry.under(path) && !reuse.keeps(entry, path, first == Some(at))
            })
            .collect();
        let moved: Vec<Moved> = (0..entries.len())
            .filter(|&at| gone[at] && (at == 0 || !gone[at - 1] || entries[at].2))
            .filter_map(|at| {
                let comments = detached_comments(entries[at].1);

                comments
                    .lines()
                    .any(|line| !line.trim().is_empty())
                    .then(|| Moved {
                        comments,
                        after: at.checked_sub(1).map(|before| entries[before].0.clone()),
                        before: (at..entries.len())
                            .find(|&next| !gone[next])
                            .map(|next| entries[next].0.clone()),
                    })
            })
            .collect();

        (!moved.is_empty()).then_some(Self(moved))
    }

    /// Puts the comments in the edited `document`, each run's above the entry that now follows
    /// the one before the run, in place of the blank lines that began it.
    fn put_back(self, document: &mut DocumentMut) {
        let now: Vec<Entry> = entries(document.as_table())
            .into_iter()
            .map(|(entry, ..)| entry)
            .collect();

        for moved in self.0.into_iter().rev() {
            let target = match &moved.after {
                None => now.first(),
                Some(after) => match now.iter().position(|entry| entry == after) {
                    Some(at) => now.get(at + 1),
                    None => moved.before.as_ref().filter(|before| now.contains(before)),
                },
            };

            put_above(document, target, &moved.comments);
        }
    }
}

/// Puts `comments` above `target`, or at the end of `document` when it is `None`.
fn put_above(document: &mut DocumentMut, target: Option<&Entry>, comments: &str) {
    let root = document.as_table_mut();

    match target {
        Some(Entry::Header(steps)) => {
            if let Some(table) = table_at_mut(root, steps) {
                prepend(table.decor_mut(), comments);
            }
        }
        Some(Entry::Key(steps, key)) => {
            if let Some(mut key) = table_at_mut(root, steps).and_then(|table| table.key_mut(key)) {
                prepend(key.leaf_decor_mut(), comments);
            }
        }
        None => {
            let trailing = joined(comments, text(Some(document.trailing())));

            document.set_trailing(trailing);
        }
    }
}

/// The tables of `root` that show a header, with the root first, in the order the document
/// writes them (the order `toml_edit` writes them in).
fn headers(root: &Table) -> Vec<(Vec<Step>, &Table)> {
    let mut found = Vec::new();

    collect_headers(root, &mut Vec::new(), &mut 0, &mut found);
    found.sort_by_key(|(position, steps, _)| (!steps.is_empty(), *position));

    found
        .into_iter()
        .map(|(_, steps, table)| (steps, table))
        .collect()
}

/// Adds `table`, at `steps`, and the tables below it to `found`, each with its position: its own,
/// or that of the last table before it that has one.
fn collect_headers<'t>(
    table: &'t Table,
    steps: &mut Vec<Step>,
    position: &mut isize,
    found: &mut Vec<(isize, Vec<Step>, &'t Table)>,
) {
    if !table.is_dotted() {
        *position = table.position().unwrap_or(*position);

        if steps.is_empty() || !table.is_implicit() || !table.get_values().is_empty() {
            found.push((*position, steps.clone(), table));
        }
    }

    for (key, item) in table.iter() {
        let children: Vec<_> = match item {
            Item::Table(child) => vec![(None, child)],
            Item::ArrayOfTables(array) => array
                .iter()
                .enumerate()
                .map(|(i, t)| (Some(i), t))
                .collect(),
            _ => continue,
        };

        for (index, child) in children {
            steps.push((key.to_string(), index));
            collect_headers(child, steps, position, found);
            steps.pop();
        }
    }
}

/// The table at `steps` below `table`.
fn table_at_mut<'t>(mut table: &'t mut Table, steps: &[Step]) -> Option<&'t mut Table> {
    for (key, index) in steps {
        let item = table.get_mut(key)?;

        table = match index {
            None => item.as_table_mut()?,
            Some(index) => item.as_array_of_tables_mut()?.get_mut(*index)?,
        };
    }

    Some(table)
}

/// Puts `comments` at the start of `decor`'s prefix.
fn prepend(decor: &mut Decor, comments: &str) {
    let prefix = joined(
        comments,
        decor.prefix().and_then(RawString::as_str).unwrap_or(""),
    );

    decor.set_prefix(prefix);
}

/// `comments`, which end in a blank line, then `prefix` without the blank lines it starts with.
fn joined(comments: &str, prefix: &str) -> String {
    let mut rest = prefix;

    while let Some((line, after)) = rest.split_once('\n')
        && line.trim().is_empty()
    {
        rest = after;
    }

    format!("{comments}{rest}")
}

/// What is written above the first line of the entry `key` = `old`: above its first header for
/// a table (an implicit table has none of its own) or an array of tables, above its first entry
/// for a dotted table.
fn leading_prefix(key: &Key, old: &Item) -> String {
    let prefix = match old {
        Item::Table(table) if table.is_dotted() => table
            .get_values()
            .into_iter()
            .next()
            .and_then(|(keys, _)| keys.last().copied())
            .and_then(|key| key.leaf_decor().prefix()),
        Item::Table(table) => headers(table)
            .into_iter()
            .find(|(steps, shown)| !steps.is_empty() || !shown.is_implicit())
            .and_then(|(_, shown)| shown.decor().prefix()),
        Item::ArrayOfTables(array) => array.get(0).and_then(|table| table.decor().prefix()),
        _ => key.leaf_decor().prefix(),
    };

    prefix.and_then(RawString::as_str).unwrap_or("").to_string()
}

/// The part of a key's `prefix` up to its last blank line: what is separated from the key, and
/// so is not about it.
fn detached_comments(prefix: &str) -> String {
    let mut end = 0;
    let mut offset = 0;

    for line in prefix.split_inclusive('\n') {
        offset += line.len();

        if line.ends_with('\n') && line.trim().is_empty() {
            end = offset;
        }
    }

    prefix[..end].to_string()
}

/// Takes the space before an inline table's closing brace off its last entry, for the entry
/// added after it.
fn take_closing_space(table: &mut InlineTable) -> Option<RawString> {
    let (_, last) = table.iter_mut().last()?;
    let closing = last.decor().suffix().cloned();

    last.decor_mut().set_suffix("");

    closing
}

/// The whitespace around a key-value entry: its indentation, the space before `=` and the
/// space after it.
struct Spacing {
    indent: String,
    before_equals: String,
    after_equals: String,
}

impl Default for Spacing {
    /// No indentation and one space on each side of `=`.
    fn default() -> Self {
        Self {
            indent: String::new(),
            before_equals: " ".to_string(),
            after_equals: " ".to_string(),
        }
    }
}

impl Spacing {
    /// This spacing below `comments`: their lines, up to the last line break, go above the
    /// indentation.
    fn below(mut self, comments: &str) -> Self {
        let lines = comments.rfind('\n').map_or(0, |end| end + 1);

        self.indent = format!("{}{}", &comments[..lines], self.indent);

        self
    }

    /// The spacing of the last key-value entry of `table`, or `None` when it has none.
    fn of_last_value(table: &Table) -> Option<Self> {
        let (key, value) = table
            .iter()
            .filter_map(|(key, item)| Some((key, item.as_value()?)))
            .last()?;
        let leaf = table.key(key)?.leaf_decor();
        let indent = leaf
            .prefix()
            .and_then(RawString::as_str)
            .map(|prefix| prefix.rsplit('\n').next().unwrap_or(prefix))
            .filter(|indent| indent.trim().is_empty())
            .unwrap_or("");

        Some(Self {
            indent: indent.to_string(),
            before_equals: whitespace(leaf.suffix()).unwrap_or(" ").to_string(),
            after_equals: whitespace(value.decor().prefix())
                .unwrap_or(" ")
                .to_string(),
        })
    }

    /// Spaces the entry at `key` of `table` this way.
    fn apply(self, table: &mut Table, key: &str) {
        if let Some(value) = table.get_mut(key).and_then(Item::as_value_mut) {
            value.decor_mut().set_prefix(self.after_equals);
        } else {
            return;
        }

        if let Some(mut added) = table.key_mut(key) {
            let decor = added.leaf_decor_mut();

            decor.set_prefix(self.indent);
            decor.set_suffix(self.before_equals);
        }
    }
}

/// `raw` when it is only whitespace.
fn whitespace(raw: Option<&RawString>) -> Option<&str> {
    raw.and_then(RawString::as_str)
        .filter(|text| text.trim().is_empty())
}

/// `value` as a new item of a table in `style`.
fn new_item(value: &Value, style: Style) -> Result<Item, Fault> {
    match value {
        Value::Map(entries) if style == Style::Header || !entries.is_empty() => {
            Ok(Item::Table(table(entries, style)?))
        }
        _ => Ok(Item::Value(inline(value)?)),
    }
}

/// `value` in place of `old`, written as `old` was: a table keeps its style, decoration and
/// place in the document, an array of tables stays one, and a value keeps the comments and
/// spacing around it. An array of tables that becomes a table keeps the place of its first one.
fn replacement(old: &mut Item, value: &Value, style: Style) -> Result<Item, Fault> {
    match (old, value) {
        (Item::Table(old), Value::Map(entries)) => {
            let style = if old.is_dotted() {
                Style::Dotted
            } else {
                Style::Header
            };
            let mut new = table(entries, style)?;

            keep_place(&mut new, old);

            Ok(Item::Table(new))
        }
        (Item::ArrayOfTables(old), Value::Seq(items)) if is_tables(items) => {
            Ok(Item::ArrayOfTables(array_of_tables(old, items)?))
        }
        (Item::ArrayOfTables(old), Value::Map(entries)) => {
            let mut new = table(entries, Style::Header)?;

            if let Some(first) = old.get_mut(0) {
                keep_place(&mut new, first);
            }

            Ok(Item::Table(new))
        }
        (Item::Value(old), _) => {
            let mut new = inline(value)?;

            *new.decor_mut() = std::mem::take(old.decor_mut());

            Ok(Item::Value(new))
        }
        _ => new_item(value, style),
    }
}

/// `value` as a value: a map becomes an inline table.
fn inline(value: &Value) -> Result<TomlValue, Fault> {
    let converted = match value {
        Value::Null => return Err(Fault::new(NULL)),
        Value::Bool(boolean) => TomlValue::from(*boolean),
        Value::Int(int) => {
            let int = i64::try_from(*int).map_err(|_| Fault::new(INT_OUT_OF_RANGE))?;

            TomlValue::from(int)
        }
        Value::Float(float) => TomlValue::from(*float),
        Value::Str(text) => TomlValue::from(text.as_str()),
        Value::Seq(items) => {
            TomlValue::Array(items.iter().map(inline).collect::<Result<Array, _>>()?)
        }
        Value::Map(entries) => TomlValue::InlineTable(
            entries
                .iter()
                .map(|(key, item)| Ok((key.as_str(), inline(item)?)))
                .collect::<Result<InlineTable, _>>()?,
        ),
    };

    Ok(converted)
}

/// `entries` as a table in `style`. A header table holding only tables is implicit, so it
/// gets no header of its own.
fn table(entries: &[(String, Value)], style: Style) -> Result<Table, Fault> {
    let mut table = Table::new();

    table.set_dotted(style == Style::Dotted);

    for (key, item) in entries {
        table.insert(key, new_item(item, style)?);
    }

    let only_tables = entries
        .iter()
        .all(|(_, item)| matches!(item, Value::Map(_)));

    table.set_implicit(style == Style::Header && !entries.is_empty() && only_tables);

    Ok(table)
}

/// Whether `items` is a non-empty sequence of maps, which an array of tables can hold.
fn is_tables(items: &[Value]) -> bool {
    !items.is_empty() && items.iter().all(|item| matches!(item, Value::Map(_)))
}

/// `items`, all maps, as an array of tables, each keeping the decoration and place of the
/// table of `old` at its index.
fn array_of_tables(old: &mut ArrayOfTables, items: &[Value]) -> Result<ArrayOfTables, Fault> {
    let tables = items
        .iter()
        .filter_map(|item| match item {
            Value::Map(entries) => Some(table(entries, Style::Header)),
            _ => None,
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut array = ArrayOfTables::new();

    for (index, mut new) in tables.into_iter().enumerate() {
        if let Some(old) = old.get_mut(index) {
            keep_place(&mut new, old);
        }

        array.push(new);
    }

    Ok(array)
}

/// Moves the decoration of `old`, the comments above its header among it, to `new`, and puts
/// `new` in `old`'s place in the document.
fn keep_place(new: &mut Table, old: &mut Table) {
    *new.decor_mut() = std::mem::take(old.decor_mut());
    new.set_position(old.position());
}

#[cfg(test)]
mod tests;
