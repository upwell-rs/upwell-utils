//! Property tests over documents whose every line names the node it belongs to.

use super::support::{applied, tree, value_at};
use crate::edit::Value;
use crate::edit::testing::Op;

/// Documents whose every non-blank line names, in a comment, the node it belongs to (`#a.b`),
/// or `#free` for a comment that belongs to none, so a test can tell which lines an edit may
/// touch: split dotted tables, implicit parents, tables out of order, arrays of tables split by
/// other tables, multi-line values, inline tables, dotted tables with `[header]` and `[[array]]`
/// sub-tables (the TOML spec's `fruit` example, a sub-table written before its parent's header,
/// and implicit tables and arrays of tables below dotted ones), and comments at the start and
/// the end.
const TAGGED: [&str; 11] = [
    "#free top\n\nb.c = 1 #b.c\n\n#free one\n\nz = 4 #z\n\n#free two\n\n#b.d about\nb.d = 3 #b.d\nw = 1 #w\n",
    "x = 1 #x\n\n#free\n\n#a.b about\n[a.b] #a.b\nc = 1 #a.b.c\n[t] #t\ny = 1 #t.y\nq.r = 2 #t.q.r\n\n#free\n\n[a.d] #a.d\ne = 1 #a.d.e\n#free end\n",
    "#free\n\n[[s]] #s\nu = 1 #s.u\n\n#free\n\n[[s.x]] #s.x\ny = 1 #s.x.y\n\n[t] #t\nk = 1 #t.k\n\n#free\n\n[[s]] #s\nu = 2 #s.u\n[d] #d\n",
    "#a top\n#a about\n[a] #a\nx = 1 #a.x\n  d.e = 2 #a.d.e\ni = { m = 1, n = 2 } #a.i\n\n[a.sub] #a.sub\nz = 3 #a.sub.z\n[r] #r\n#r.v about\nv = [ #r.v\n  1, #r.v\n  2, #r.v\n] #r.v\n#free end",
    "[p.q] #p.q\nk = 1 #p.q.k\n\n#free\n\n[p] #p\nj = 2 #p.j\n\n#free\n\n[p.r] #p.r\n",
    "[fruit] #fruit\napple.color = \"red\" #fruit.apple.color\n\n#free\n\n#fruit.apple.texture about\n[fruit.apple.texture] #fruit.apple.texture\nsmooth = true #fruit.apple.texture.smooth\n[[fruit.apple.seeds]] #fruit.apple.seeds\nn = 1 #fruit.apple.seeds.n\n[veg] #veg\nk = 1 #veg.k\n",
    "a.b = 1 #a.b\nz = 1 #z\n[[a.s]] #a.s\nu = 1 #a.s.u\n[a.c] #a.c\nx = 1 #a.c.x\n[t] #t\nk = 1 #t.k\n",
    "[t.a.c] #t.a.c\nx = 1 #t.a.c.x\n\n#free\n\n[t] #t\na.b = 1 #t.a.b\n[u] #u\n",
    "[fruit] #fruit\napple.color = 1 #fruit.apple.color\n[fruit.apple.x.y] #fruit.apple.x.y\nk = 1 #fruit.apple.x.y.k\n",
    "[t.a.b.c] #t.a.b.c\nx = 1 #t.a.b.c.x\n[t] #t\na.b.y = 1 #t.a.b.y\n  a.q = 2 #t.a.q\n[u] #u\n",
    "a.b.c = 1 #a.b.c\n[[a.b.s]] #a.b.s\nu = 1 #a.b.s.u\n[[a.b.s]] #a.b.s\nu = 2 #a.b.s.u\n[a.b.t] #a.b.t\n",
];

/// The node `line` names, when it names one.
fn tag(line: &str) -> Option<&str> {
    let (_, comment) = line.split_once('#')?;

    comment.split_whitespace().next()
}

/// Whether `tag` names the node at `path` or a node below it.
fn tag_under(tag: &str, path: &[&str]) -> bool {
    let keys: Vec<&str> = tag.split('.').collect();

    keys.starts_with(path)
}

/// The lines of `text` that name a node not at or below `path`, blank lines dropped.
fn others(text: &str, path: &[&str]) -> Vec<String> {
    text.lines()
        .filter(|line| tag(line).is_some_and(|tag| !tag_under(tag, path)))
        .map(str::to_string)
        .collect()
}

/// The lines of `text` but those that name the node at `path` or a node below it.
fn without(text: &str, path: &[&str]) -> Vec<String> {
    text.lines()
        .filter(|line| !tag(line).is_some_and(|tag| tag_under(tag, path)))
        .map(str::to_string)
        .collect()
}

/// What a node of a fixture is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Node {
    /// A value, an inline table included.
    Value,
    /// A table that is not inline.
    Table,
    /// An array of tables.
    Tables,
}

/// The key path of every node of `source` that an edit can name, parents first, and what each
/// is.
fn paths(source: &str) -> Vec<(Vec<String>, Node)> {
    fn walk(table: &toml_edit::Table, at: &[String], found: &mut Vec<(Vec<String>, Node)>) {
        for (key, item) in table.iter() {
            let path: Vec<String> = at.iter().cloned().chain([key.to_string()]).collect();
            let node = match item {
                toml_edit::Item::Table(_) => Node::Table,
                toml_edit::Item::ArrayOfTables(_) => Node::Tables,
                _ => Node::Value,
            };

            found.push((path.clone(), node));

            if let toml_edit::Item::Table(child) = item {
                walk(child, &path, found);
            }
        }
    }

    let document = source
        .parse::<toml_edit::DocumentMut>()
        .expect("the fixture opens");
    let mut found = Vec::new();

    walk(document.as_table(), &[], &mut found);

    found
}

/// The table at `parents` below `table`, whose every parent is a table.
fn parent_mut<'t>(table: &'t mut ::toml::Table, parents: &[&str]) -> &'t mut ::toml::Table {
    parents.iter().fold(table, |current, key| {
        current
            .get_mut(*key)
            .and_then(::toml::Value::as_table_mut)
            .expect("a parent table")
    })
}

/// `table` without the node at the non-empty `path`.
fn tree_without(mut table: ::toml::Table, path: &[&str]) -> ::toml::Table {
    let (last, parents) = path.split_last().expect("a non-empty path");

    parent_mut(&mut table, parents).remove(*last);

    table
}

/// `table` with the node at the non-empty `path`, whose parents are tables, set to `value`.
fn tree_with(mut table: ::toml::Table, path: &[&str], value: ::toml::Value) -> ::toml::Table {
    let (last, parents) = path.split_last().expect("a non-empty path");

    parent_mut(&mut table, parents).insert((*last).to_string(), value);

    table
}

/// Removing a node, removing it and setting it again, and setting it to its own value each leave
/// every line of every other node, and every comment of none, as it was and in its order, and
/// the edited text reads as the tree with the edit made.
#[test]
fn an_edit_leaves_every_line_of_every_other_node_in_place() {
    for source in TAGGED {
        for (path, _) in paths(source) {
            let dotted = path.join(".");
            let keys: Vec<&str> = path.iter().map(String::as_str).collect();
            let value = value_at(source, &keys);
            let cases = [
                vec![Op::Remove(&dotted)],
                vec![Op::Remove(&dotted), Op::Set(&dotted, value.clone())],
                vec![Op::Set(&dotted, value)],
            ];

            for (case, ops) in cases.iter().enumerate() {
                let written = applied(source, ops);
                let expected = match case {
                    0 => tree_without(tree(source), &keys),
                    _ => tree(source),
                };

                assert_eq!(tree(&written), expected, "{dotted} #{case}:\n{written}");
                assert_eq!(
                    others(&written, &keys),
                    others(source, &keys),
                    "{dotted} #{case}:\n{written}"
                );
                assert!(
                    !written.starts_with('\n') || source.starts_with('\n'),
                    "{dotted} #{case}:\n{written}"
                );
            }
        }
    }
}

/// Setting a value changes its own lines only: every other line, blank ones included, stays
/// byte for byte.
#[test]
fn setting_a_value_leaves_every_other_line_as_it_was() {
    for source in TAGGED {
        for (path, node) in paths(source) {
            if node != Node::Value {
                continue;
            }

            let dotted = path.join(".");
            let keys: Vec<&str> = path.iter().map(String::as_str).collect();
            let written = applied(source, &[Op::Set(&dotted, Value::Int(7))]);

            assert_eq!(
                value_at(&written, &keys),
                Value::Int(7),
                "{dotted}:\n{written}"
            );
            assert_eq!(
                without(&written, &keys),
                without(source, &keys),
                "{dotted}:\n{written}"
            );
        }
    }
}

/// Setting any node, a table or an array of tables included, to a plain value leaves every line
/// of every other node, and every comment of none, in place, and the edited text reads as the
/// tree with the node replaced.
#[test]
fn setting_every_node_to_a_value_leaves_every_other_node_in_place() {
    for source in TAGGED {
        for (path, _) in paths(source) {
            let dotted = path.join(".");
            let keys: Vec<&str> = path.iter().map(String::as_str).collect();
            let written = applied(source, &[Op::Set(&dotted, Value::Int(7))]);

            assert_eq!(
                tree(&written),
                tree_with(tree(source), &keys, ::toml::Value::Integer(7)),
                "{dotted}:\n{written}"
            );
            assert_eq!(
                others(&written, &keys),
                others(source, &keys),
                "{dotted}:\n{written}"
            );
        }
    }
}

/// Adding a key to any table, the root included, adds only that key: every tagged line stays
/// in its order, and the edited text reads as the tree with the key added.
#[test]
fn adding_a_key_to_every_table_leaves_every_other_node_in_place() {
    for source in TAGGED {
        let tables = paths(source)
            .into_iter()
            .filter(|(_, node)| *node == Node::Table)
            .map(|(path, _)| path);

        for table in std::iter::once(Vec::new()).chain(tables) {
            let path: Vec<String> = table.into_iter().chain(["added".to_string()]).collect();
            let dotted = path.join(".");
            let keys: Vec<&str> = path.iter().map(String::as_str).collect();
            let written = applied(source, &[Op::Set(&dotted, Value::Int(7))]);

            assert_eq!(
                tree(&written),
                tree_with(tree(source), &keys, ::toml::Value::Integer(7)),
                "{dotted}:\n{written}"
            );
            assert_eq!(
                others(&written, &keys),
                others(source, &keys),
                "{dotted}:\n{written}"
            );
        }
    }
}

/// The tables and arrays of tables of `source`, each with its value.
fn tables(source: &str) -> Vec<(Vec<String>, Value)> {
    paths(source)
        .into_iter()
        .filter(|(_, node)| *node != Node::Value)
        .map(|(path, _)| {
            let keys: Vec<&str> = path.iter().map(String::as_str).collect();
            let value = value_at(source, &keys);

            (path, value)
        })
        .collect()
}

/// `value`, a table or an array of tables, with each value that is not a table in it, or in its
/// first table, set to 7 in turn: the key path below `value` and the changed value.
fn changed_keys(value: &Value) -> Vec<(Vec<String>, Value)> {
    let (entries, prefix) = match value {
        Value::Map(entries) => (entries, None),
        Value::Seq(items) => match items.first() {
            Some(Value::Map(entries)) => (entries, Some(0)),
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let changed = |at: usize| {
        let entries: Vec<(String, Value)> = entries
            .iter()
            .enumerate()
            .map(|(index, (key, item))| {
                let item = if index == at {
                    Value::Int(7)
                } else {
                    item.clone()
                };

                (key.clone(), item)
            })
            .collect();

        match (prefix, value) {
            (Some(_), Value::Seq(items)) => Value::Seq(
                std::iter::once(Value::Map(entries))
                    .chain(items.iter().skip(1).cloned())
                    .collect(),
            ),
            _ => Value::Map(entries),
        }
    };

    entries
        .iter()
        .enumerate()
        .filter(|(_, (_, item))| !is_table_like(item))
        .map(|(at, (key, _))| (vec![key.clone()], changed(at)))
        .collect()
}

/// Whether `value` is a map, or a sequence of maps, which may be written as tables.
fn is_table_like(value: &Value) -> bool {
    match value {
        Value::Map(_) => true,
        Value::Seq(items) => items.iter().any(|item| matches!(item, Value::Map(_))),
        _ => false,
    }
}

/// `source` after setting the table or array of tables at `path` to `value`: the dotted path and
/// the written text.
fn set_table(source: &str, path: &[String], value: Value) -> (String, String) {
    let dotted = path.join(".");
    let written = applied(source, &[Op::Set(&dotted, value)]);

    (dotted, written)
}

/// Setting any table or array of tables to the value it holds
/// leaves the document byte for byte as it was: the value merges into it key by key.
#[test]
fn setting_every_table_to_its_own_value_leaves_the_document_as_it_was() {
    for source in TAGGED {
        for (path, value) in tables(source) {
            let (dotted, written) = set_table(source, &path, value);

            assert_eq!(written, source, "{dotted}:\n{written}");
        }
    }
}

/// Setting any table or array of tables to its value with one key changed changes only the
/// lines of that key: every other line, blank ones included, stays byte for byte.
#[test]
fn setting_every_table_with_one_key_changed_changes_only_that_key() {
    for source in TAGGED {
        for (path, value) in tables(source) {
            for (key, changed) in changed_keys(&value) {
                let full: Vec<String> = path.iter().cloned().chain(key).collect();
                let keys: Vec<&str> = full.iter().map(String::as_str).collect();
                let (dotted, written) = set_table(source, &path, changed.clone());

                assert_eq!(
                    value_at(
                        &written,
                        &path.iter().map(String::as_str).collect::<Vec<_>>()
                    ),
                    changed,
                    "{dotted}:\n{written}"
                );
                assert_eq!(
                    without(&written, &keys),
                    without(source, &keys),
                    "{dotted}:\n{written}"
                );
            }
        }
    }
}
