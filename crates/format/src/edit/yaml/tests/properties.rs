//! The rule every edit follows: the edited text reads as the old tree with that one change, and
//! the comments about other nodes stay.

use crate::edit::testing::{map, string};
use crate::edit::{Document, Edit, Value, tree};
use crate::{Decode, Yaml};

/// Documents whose every comment names the node it is about (`#a.b`), or `#free`: keys of every
/// type and style, block and flow mappings, sequences, block scalars, empty values, directives
/// and nested mappings.
const TAGGED: [&str; 9] = [
    "#free top\n\na: 1 #a\n#b about\nb:\n  c: x #b.c\n  d: {e: 1, f: [1, 2]} #b.d\ng: 'q' #g\n",
    "responses:\n  404: missing #responses.404\n  500: {a: 1, 7: x}\n  true: yes #responses.true\n0x10: {b: 1}\n",
    "a:\n  |\n  * item\n  *two\nb: >-\n  folded #text\n  *x\nc: 1 #c\n",
    "{a: 1, 2: {b: [], c: {}}, \"d e\": 'x'}\n",
    "%YAML 1.2\n---\na: 1 #a\nb:\nc:\n  d:\n    e:\n      f: 1 #c.d.e.f\n      g: 2\n...\n",
    "l:\n- 1\n- x: 1 #l\n  y: 2\nm:\n  - - 1\n    - 2\nn: ~\n",
    "? a\n: 1 #a\n? 2\n: b: 1\nc: 3 #c\n",
    "a: &k 1\nb: *k\nc:\n  d: 1 #c.d\n  e: \"*k\" #c.e\nf: 2\n",
    "a:\n    b: x\n      y\n\n    c: \"m\n      n\"\n\nd: 1",
];

/// The comments of `text` that are about no node at or below `path`.
fn others(text: &str, path: &[String]) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.split_once('#'))
        .map(|(_, comment)| comment.trim_end())
        .filter(|comment| {
            let node = comment.split_whitespace().next().unwrap_or_default();
            let keys: Vec<&str> = node.split('.').collect();

            node != "text"
                && !keys.starts_with(&path.iter().map(String::as_str).collect::<Vec<_>>())
        })
        .map(str::to_string)
        .collect()
}

/// The path of every node below `value`, parents first, and of a new key in every map.
fn paths(value: &Value, at: &[String]) -> Vec<Vec<String>> {
    let Value::Map(entries) = value else {
        return Vec::new();
    };
    let below =
        |key: &str| -> Vec<String> { at.iter().cloned().chain([key.to_string()]).collect() };
    let mut found = vec![below("new"), below("77")];

    for (key, value) in entries {
        let path = below(key);

        found.extend(paths(value, &path));
        found.push(path);
    }

    found
}

/// `text` as its reader gives it.
fn read(text: &str) -> Value {
    Yaml::decode(text.as_bytes()).expect("the text is YAML")
}

/// The text of `source` with the node at `path` set to `value`, or removed, `None` when it holds
/// none. An edit refused for what an alias may read is `Err`.
fn edited(source: &str, path: &[&str], value: Option<&Value>) -> Result<Option<String>, ()> {
    let mut document = Yaml::open(source).expect("the fixture opens");
    let changed = match value {
        Some(value) => document.set(path, value).map(|()| true),
        None => document.remove(path),
    };

    match changed {
        Ok(changed) => Ok(changed.then(|| document.finish().expect("the document writes"))),
        Err(error) => {
            let reason = error.reason().expect("a refusal has a reason");

            assert!(reason.contains("alias"), "{path:?} of {source}: {reason}");

            Err(())
        }
    }
}

#[test]
fn an_edit_reads_back_as_the_tree_with_that_change() {
    let values = [
        Value::Int(7),
        string("two\n*lines: x"),
        map(vec![
            ("p", Value::Null),
            ("9", Value::Seq(vec![string("true")])),
        ]),
    ];

    for source in TAGGED
        .iter()
        .flat_map(|source| [source.to_string(), source.replace('\n', "\r\n")])
    {
        let before = read(&source);

        for path in paths(&before, &[]) {
            let keys: Vec<&str> = path.iter().map(String::as_str).collect();

            for value in [None].into_iter().chain(values.iter().map(Some)) {
                let mut expected = before.clone();
                let held = match value {
                    Some(value) => tree::set(&mut expected, &keys, value.clone()).is_ok(),
                    None => tree::remove(&mut expected, &keys),
                };
                let Ok(written) = edited(&source, &keys, value) else {
                    continue;
                };

                assert_eq!(written.is_some(), held, "{keys:?} of {source}");

                let Some(written) = written else {
                    continue;
                };

                assert_eq!(read(&written), expected, "{keys:?} of {source}:\n{written}");
                assert_eq!(
                    others(&written, &path),
                    others(&source, &path),
                    "{keys:?} of {source}:\n{written}"
                );
            }
        }
    }
}

/// A document kept open for many edits, some of them refused, writes what one opened again for
/// each edit does.
#[test]
fn edits_in_turn_are_the_same_as_edits_of_the_text_each_leaves() {
    let nine = Value::Int(9);
    let edits: [(&[&str], Option<&Value>); 9] = [
        (&["a"], Some(&nine)),
        (&["k"], Some(&nine)),
        (&["a", "x"], Some(&nine)),
        (&["m", "new", "x"], Some(&nine)),
        (&["d", "x"], Some(&nine)),
        (&["m", "y"], None),
        (&["absent"], None),
        (&["m", "new"], Some(&nine)),
        (&["a"], None),
    ];
    let mut text =
        "a: [1, # in\n  2] # keep\nk: &k 1\nm:\n  x: *k\n  y: 1.0\nd: 1\nd: 2\n".to_string();
    let mut open = Yaml::open(&text).expect("the fixture opens");
    let mut refused = 0;

    for (path, value) in edits {
        let mut again = Yaml::open(&text).expect("the edited text opens");
        let results = [&mut open, &mut again].map(|document| match value {
            Some(value) => document.set(path, value).map(|()| true),
            None => document.remove(path),
        });
        let [result, expected] = results.map(|result| result.map_err(|error| error.to_string()));

        assert_eq!(result, expected, "{path:?} of {text}");
        refused += usize::from(result.is_err());
        text = again.finish().expect("the document writes");
    }

    assert_eq!(refused, 3);
    assert_eq!(open.finish().expect("the document writes"), text);
    assert_eq!(text, "k: &k 1\nm:\n  x: *k\n  new: 9\nd: 1\nd: 2\n");
}
