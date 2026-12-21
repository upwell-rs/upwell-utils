//! `EditSet`: dispatching recorded edits to the format at an index of a static set.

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

#[cfg(all(feature = "json", feature = "toml"))]
mod real_formats {
    use super::EditSet;
    use crate::edit::Edits;
    use crate::{FormatSet, Json, Key, Toml};

    const TEXT: &str = "# server settings\n[server]\nport = 80\n";
    const EDITED: &str = "# server settings\n[server]\nport = 8080\nhost = \"example.org\"\n";

    fn edits() -> Edits {
        let mut edits = Edits::new();

        edits
            .set(&["server", "port"], &8080)
            .expect("an integer is a value")
            .set(&["server", "host"], "example.org")
            .expect("a string is a value");

        edits
    }

    #[test]
    fn a_set_edits_a_document_with_the_format_found_by_extension() {
        type Pair = (Json, Toml);

        let index = Pair::find_writer(Key::Extension("toml")).expect("the set holds TOML");
        let edits = edits();

        assert_eq!(index, 1);
        assert_eq!(
            Pair::edit(index, TEXT, &edits).expect("the edit applies"),
            EDITED
        );
        assert_eq!(edits.apply::<Toml>(TEXT).expect("the edit applies"), EDITED);
    }
}

#[cfg(feature = "ron")]
mod ron_format {
    use super::EditSet;
    use crate::edit::Edits;
    use crate::{FormatSet, Key, Ron};

    const TEXT: &str = "// server settings\n(\n    server: (\n        port: 80,\n    ),\n)\n";
    const EDITED: &str = "// server settings\n(\n    server: (\n        port: 8080,\n        host: \"example.org\",\n    ),\n)\n";

    #[test]
    fn a_set_edits_a_ron_document_found_by_extension() {
        let mut edits = Edits::new();

        edits
            .set(&["server", "port"], &8080)
            .expect("an integer is a value")
            .set(&["server", "host"], "example.org")
            .expect("a string is a value");

        let index = Ron::find_writer(Key::Extension("ron"));

        assert_eq!(index, Some(0));
        assert_eq!(
            Ron::edit(0, TEXT, &edits).expect("the edit applies"),
            EDITED
        );
    }
}
