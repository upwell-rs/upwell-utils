use super::EditSet;
use crate::edit::Edits;
use crate::edit::testing::{First, Logged, Second};
use crate::{Cons, FormatErrorKind, Nil};

type Pair = (Logged<First>, Logged<Second>);
type List = Cons<Logged<First>, Cons<Logged<Second>, Nil>>;

fn edits() -> Edits {
    let mut edits = Edits::new();

    edits.remove(&["k"]);

    edits
}

fn first_line(result: Result<String, crate::FormatError>) -> String {
    let text = result.expect("the index names a format");

    text.lines().next().unwrap_or_default().to_string()
}

#[test]
fn edit_dispatches_by_index() {
    let edits = edits();

    assert_eq!(first_line(Pair::edit(0, "t", &edits)), "first t");
    assert_eq!(first_line(Pair::edit(1, "t", &edits)), "second t");
    assert_eq!(first_line(List::edit(0, "t", &edits)), "first t");
    assert_eq!(first_line(List::edit(1, "t", &edits)), "second t");
    assert_eq!(
        first_line(Logged::<Second>::edit(0, "t", &edits)),
        "second t"
    );
}

#[test]
fn an_out_of_range_index_is_unsupported() {
    let edits = edits();

    let errors = [
        Pair::edit(2, "t", &edits),
        List::edit(2, "t", &edits),
        Logged::<First>::edit(1, "t", &edits),
        Nil::edit(0, "t", &edits),
    ];

    for error in errors {
        let error = error.expect_err("the index names no format");

        assert_eq!(error.kind(), FormatErrorKind::Unsupported);
        assert_eq!(error.reason(), Some("format index out of range"));
    }
}
