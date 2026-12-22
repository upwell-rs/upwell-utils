//! Setting and removing nodes: what an edit changes, and the comments, spacing and place of
//! everything else.

use super::support::{FILE, edited};
use crate::edit::Value;
use crate::edit::testing::{Op, map, string};

#[test]
fn setting_a_key_changes_only_its_value() {
    let written = edited(FILE, vec![Op::Set("server.host", string("example.org"))]);

    assert_eq!(written, FILE.replace("\"localhost\"", "\"example.org\""));
}

#[test]
fn a_new_key_is_spaced_like_its_siblings() {
    let written = edited(FILE, vec![Op::Set("debug", Value::Bool(true))]);

    assert_eq!(
        written,
        FILE.replace("port=8080\n", "port=8080\ndebug=true\n")
    );
}

#[test]
fn a_new_table_is_a_header_table_at_the_end() {
    let written = edited(FILE, vec![Op::Set("logging.level.root", string("debug"))]);

    assert_eq!(
        written,
        format!("{FILE}\n[logging.level]\nroot = \"debug\"\n")
    );
}

#[test]
fn dotted_and_inline_tables_keep_their_style() {
    let written = edited(
        FILE,
        vec![
            Op::Set("server.tls.cert", string("c")),
            Op::Set("server.inline.c", Value::Int(2)),
        ],
    );

    assert_eq!(
        written,
        FILE.replace(
            "  tls.enabled = true\ninline = { a = 1, b = \"x\" }\n",
            "  tls.enabled = true\n  tls.cert = \"c\"\ninline = { a = 1, b = \"x\", c = 2 }\n",
        )
    );
}

#[test]
fn a_removed_key_takes_its_comments_but_not_the_ones_above_a_blank_line() {
    let written = edited(FILE, vec![Op::Remove("name")]);

    assert_eq!(written, FILE.replace("name = \"app\"   # the name\n", ""));
}

#[test]
fn removing_the_last_key_of_a_table_keeps_the_comments_above_a_blank_line() {
    let source = "[a]\nx = 1\n\n# about the section below\n\ny = 2\n";

    let written = edited(source, vec![Op::Remove("a.y")]);

    assert_eq!(written, "[a]\nx = 1\n\n# about the section below\n\n");
}

#[test]
fn removing_the_last_root_key_moves_the_comments_above_a_blank_line_to_the_next_header() {
    let source = "x = 1\n\n# about the section below\n\ny = 2\n[t]\nz = 3\n";

    let written = edited(source, vec![Op::Remove("y")]);

    assert_eq!(
        written,
        "x = 1\n\n# about the section below\n\n[t]\nz = 3\n"
    );
}

#[test]
fn removing_a_header_table_keeps_the_comments_above_a_blank_line_before_it() {
    let source = "x = 1\n\n# about x\n\n# about a\n[a]\nb = 1\n\n[c]\n";

    let written = edited(source, vec![Op::Remove("a")]);

    assert_eq!(written, "x = 1\n\n# about x\n\n[c]\n");
}

#[test]
fn a_header_table_set_to_a_value_is_spaced_like_its_siblings_and_keeps_its_comments() {
    let source = "x = 1\n\n# about a\n[a]\nb = 1\n\n[c]\n";

    let written = edited(source, vec![Op::Set("a", Value::Int(5))]);

    assert_eq!(written, "x = 1\n\n# about a\na = 5\n\n[c]\n");
}

#[test]
fn an_array_of_tables_set_to_a_value_is_spaced_like_its_siblings_and_keeps_its_comments() {
    let source = "x=1\n\n# about a\n[[a]]\nb = 1\n";

    let written = edited(source, vec![Op::Set("a", Value::Seq(Vec::new()))]);

    assert_eq!(written, "x=1\n\n# about a\na=[]\n");
}

#[test]
fn an_array_of_tables_set_to_a_map_keeps_the_place_and_comments_of_its_first_table() {
    let source = "x = 1\n\n# servers\n[[s]]\nu = 1\n";

    let written = edited(source, vec![Op::Set("s", map(vec![("u", Value::Int(2))]))]);

    assert_eq!(written, "x = 1\n\n# servers\n[s]\nu = 2\n");
}

#[test]
fn an_implicit_table_set_to_a_value_keeps_the_comments_above_its_first_header() {
    let source = "x = 1\n\n# detached\n\n# about\n[a.b]\nc = 1\n[d]\n";

    let written = edited(source, vec![Op::Set("a", Value::Int(5))]);

    assert_eq!(written, "x = 1\n\n# detached\n\n# about\na = 5\n[d]\n");
}

#[test]
fn removing_a_table_split_across_the_document_keeps_the_comments_of_every_section() {
    let source = "[a]\nx=1\n[b]\ny=1\n\n# keep\n\n[a.c]\nz=1\n[d]\n";

    let written = edited(source, vec![Op::Remove("a")]);

    assert_eq!(written, "[b]\ny=1\n\n# keep\n\n[d]\n");
}

#[test]
fn removing_an_array_of_tables_split_across_the_document_keeps_the_comments_of_every_table() {
    let source = "[[s]]\nu=1\n[t]\nx=1\n\n# keep\n\n[[s]]\nu=2\n[d]\n";

    let written = edited(source, vec![Op::Remove("s")]);

    assert_eq!(written, "[t]\nx=1\n\n# keep\n\n[d]\n");
}

/// A dotted table whose keys are split by other entries and comments.
const SPLIT_DOTTED: &str = "b.c = 1\n\n# keep\n\nz = 4\n\n# kept too\n\nb.d = 3\nw=1\n";

/// Each run of the dotted keys goes from its own place: the comments between them stay in
/// source order, and the document does not start with the blank line that followed `b.c`.
#[test]
fn removing_a_dotted_table_split_across_its_table_keeps_the_comments_of_every_run() {
    let written = edited(SPLIT_DOTTED, vec![Op::Remove("b")]);

    assert_eq!(written, "# keep\n\nz = 4\n\n# kept too\n\nw=1\n");
}

#[test]
fn setting_a_key_beside_a_split_dotted_table_leaves_the_table_where_it_is() {
    let written = edited(SPLIT_DOTTED, vec![Op::Set("w", Value::Int(2))]);

    assert_eq!(written, SPLIT_DOTTED.replace("w=1", "w=2"));
}

#[test]
fn a_split_dotted_table_set_to_a_map_is_written_in_place_of_its_first_key() {
    let written = edited(
        SPLIT_DOTTED,
        vec![Op::Set("b", map(vec![("c", Value::Int(2))]))],
    );

    assert_eq!(written, "b.c = 2\n\n# keep\n\nz = 4\n\n# kept too\n\nw=1\n");
}

#[test]
fn a_dotted_table_set_to_a_map_keeps_the_comments_above_it() {
    let b = map(vec![("c", Value::Int(2))]);
    let root = edited(
        "q=0\n\n# keep\n\nb.c = 1\nz = 4\n",
        vec![Op::Set("b", b.clone())],
    );
    let nested = edited(
        "[t]\nq=1\n\n# keep\n\nb.c=1\nw=1\n",
        vec![Op::Set("t.b", b)],
    );

    assert_eq!(root, "q=0\n\n# keep\n\nb.c = 2\nz = 4\n");
    assert_eq!(nested, "[t]\nq=1\n\n# keep\n\nb.c=2\nw=1\n");
}

#[test]
fn a_table_set_to_fewer_entries_keeps_the_comments_of_what_it_drops_in_place() {
    let source = "[a]\nx=1\ny=2\n\n# k\n\n[a.c]\nz=1\n[d]\n";

    let written = edited(source, vec![Op::Set("a", map(vec![("x", Value::Int(2))]))]);

    assert_eq!(written, "[a]\nx=2\n\n# k\n\n[d]\n");
}

#[test]
fn a_shorter_array_of_tables_keeps_the_comments_of_the_tables_it_drops_in_place() {
    let first = Value::Seq(vec![map(vec![("u", Value::Int(3))])]);
    let split = edited(
        "[[s]]\nu=1\nv=2\n\n# k2\n\n[[s]]\nu=2\n[t]\nx=1\n",
        vec![Op::Set("s", first.clone())],
    );
    let nested = edited(
        "[[s]]\nu=1\n\n# k\n\n[[s.x]]\ny=1\n\n# k2\n\n[[s]]\nu=2\n[d]\n",
        vec![Op::Set("s", first)],
    );

    assert_eq!(split, "[[s]]\nu=3\n\n# k2\n\n[t]\nx=1\n");
    assert_eq!(nested, "[[s]]\nu=3\n\n# k\n\n# k2\n\n[d]\n");
}

#[test]
fn an_array_of_tables_set_to_a_value_keeps_the_comments_of_every_table_in_place() {
    let source = "q=1\n\n# k\n\n[[s]]\nu=1\n\n# k2\n\n[[s]]\nu=2\n[t]\nx=1\n";

    let written = edited(source, vec![Op::Set("s", Value::Int(1))]);

    assert_eq!(written, "q=1\n\n# k\n\ns=1\n\n# k2\n\n[t]\nx=1\n");
}

#[test]
fn a_table_set_to_a_value_below_another_table_moves_to_its_own_with_its_comments() {
    let source = "[x]\ny=1\n\n# about a\n[a]\nb=1\n";

    let written = edited(source, vec![Op::Set("a", Value::Int(5))]);

    assert_eq!(written, "# about a\na = 5\n\n[x]\ny=1\n");
}

#[test]
fn a_value_set_in_an_implicit_table_gives_it_a_header_above_its_sub_tables() {
    let source = "x = 1\n\n# keep\n\n[a.b]\nc = 1\n[d]\n";

    let written = edited(source, vec![Op::Set("a.z", Value::Int(1))]);

    assert_eq!(
        written,
        "x = 1\n\n# keep\n\n[a]\nz = 1\n\n[a.b]\nc = 1\n[d]\n"
    );
}

#[test]
fn a_dotted_table_left_empty_before_other_keys_gets_its_header_after_its_table() {
    let source = "[t]\nb.c = 1\nw = 2\n\n[u]\n";

    let written = edited(source, vec![Op::Remove("t.b.c")]);

    assert_eq!(written, "[t]\nw = 2\n\n[t.b]\n\n[u]\n");
}

#[test]
fn a_longer_array_of_tables_adds_its_new_tables_after_its_last() {
    let source = "[[s]]\nu = 1 # one\n[t]\n";
    let servers = Value::Seq(vec![
        map(vec![("u", Value::Int(1))]),
        map(vec![("u", Value::Int(2))]),
    ]);

    let written = edited(source, vec![Op::Set("s", servers)]);

    assert_eq!(written, "[[s]]\nu = 1 # one\n\n[[s]]\nu = 2\n[t]\n");
}

#[test]
fn comments_kept_by_a_removal_go_above_a_dotted_parent_left_empty() {
    let source = "a = 1\n\n# keep\n\nb.c = 2\n";

    let written = edited(source, vec![Op::Remove("b.c")]);

    assert_eq!(written, "a = 1\n\n# keep\n\n[b]\n");
}

#[test]
fn comments_kept_by_a_removal_go_above_an_implicit_parent_left_empty() {
    let source = "x = 1\n\n# keep\n\n[a.b]\nc = 1\n[d]\n";

    let written = edited(source, vec![Op::Remove("a.b")]);

    assert_eq!(written, "x = 1\n\n# keep\n\n[a]\n[d]\n");
}

#[test]
fn a_shorter_array_of_tables_keeps_the_comments_of_the_tables_it_drops() {
    let source = "[[s]]\nu = 1\n\n# about two\n\n[[s]]\nu = 2\n";
    let servers = Value::Seq(vec![map(vec![("u", Value::Int(9))])]);

    let written = edited(source, vec![Op::Set("s", servers)]);

    assert_eq!(written, "[[s]]\nu = 9\n\n# about two\n\n");
}

#[test]
fn a_table_set_to_a_table_keeps_the_comments_of_its_other_sections() {
    let source = "[a]\nx=1\n[b]\ny=1\n\n# keep\n\n[a.c]\nz=1\n[d]\n";
    let a = map(vec![("x", Value::Int(2))]);

    let written = edited(source, vec![Op::Set("a", a)]);

    assert_eq!(written, "[a]\nx=2\n[b]\ny=1\n\n# keep\n\n[d]\n");
}
