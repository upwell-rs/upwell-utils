//! Which rules apply to which format.

use std::sync::mpsc;
use std::thread;

use crate::wire::rule::Fallback;
use crate::wire::{Any, Binary, Rule, Target, Text, within};
use crate::{Cons, Format, FormatId, Nil};

/// A format of the tests, named like none of the crate's.
struct Named;

impl Format for Named {
    const ID: FormatId = FormatId::new("named");
    const MEDIA_TYPES: &'static [&'static str] = &["Application/Named; v=1", "text/shared"];
}

/// Another parser of [`Named`]'s format.
struct NamedToo;

impl Format for NamedToo {
    const ID: FormatId = FormatId::new("named-too");
    const MEDIA_TYPES: &'static [&'static str] = &["application/named"];
}

/// Shares only [`Named`]'s second media type.
struct Reader;

impl Format for Reader {
    const ID: FormatId = FormatId::new("reader");
    const MEDIA_TYPES: &'static [&'static str] = &["text/shared"];
}

/// A format with an extension only.
struct Conf;

impl Format for Conf {
    const ID: FormatId = FormatId::new("conf");
    const EXTENSIONS: &'static [&'static str] = &["conf"];
}

/// Another reader of [`Conf`]'s files.
struct ConfToo;

impl Format for ConfToo {
    const ID: FormatId = FormatId::new("conf-too");
    const EXTENSIONS: &'static [&'static str] = &["cfg", "conf"];
}

/// A binary format with no media type.
struct Raw;

impl Format for Raw {
    const ID: FormatId = FormatId::new("raw");
    const BINARY: bool = true;
}

fn applies<R: Rule, F: Format>() -> bool {
    within::<F, _>(|| R::applies(Target::current(Fallback::Text)))
}

#[test]
fn text_and_binary_follow_the_running_format_not_serde() {
    assert!(applies::<Binary, Raw>());
    assert!(!applies::<Text, Raw>());
    assert!(applies::<Text, Named>());
    assert!(!applies::<Binary, Named>());
    assert!(applies::<Any, Raw>());
}

#[test]
fn text_and_binary_follow_serde_when_no_format_runs() {
    assert!(Text::applies(Target::current(Fallback::Text)));
    assert!(!Binary::applies(Target::current(Fallback::Text)));
    assert!(Binary::applies(Target::current(Fallback::Binary)));
    assert!(!Text::applies(Target::current(Fallback::Binary)));
}

#[test]
fn a_format_rule_applies_to_formats_that_share_a_name() {
    assert!(applies::<Named, Named>());
    assert!(applies::<Raw, Raw>());
    assert!(applies::<Named, NamedToo>());
    assert!(applies::<NamedToo, Named>());
    assert!(applies::<Reader, Named>());
    assert!(applies::<Conf, ConfToo>());
    assert!(!applies::<Reader, NamedToo>());
    assert!(!applies::<Conf, Named>());
    assert!(!applies::<Named, Raw>());
    assert!(!Named::applies(Target::current(Fallback::Text)));
}

#[test]
fn a_set_rule_applies_to_each_member() {
    assert!(applies::<(Reader, Raw), Raw>());
    assert!(applies::<Cons<Reader, Cons<Named, Nil>>, NamedToo>());
    assert!(!applies::<(Conf, Raw), Named>());
    assert!(!applies::<Nil, Named>());
}

#[test]
fn the_innermost_format_counts_and_the_outer_one_comes_back() {
    let id = || Target::current(Fallback::Text).id();

    within::<Named, _>(|| {
        assert_eq!(within::<Raw, _>(id), Some(Raw::ID));
        assert_eq!(id(), Some(Named::ID));
    });

    assert_eq!(id(), None);
}

#[test]
fn a_panic_ends_the_running_format() {
    /// Sends the id of the running format when it is dropped, here while the panic unwinds.
    struct Report(mpsc::Sender<Option<FormatId>>);

    impl Drop for Report {
        fn drop(&mut self) {
            let id = Target::current(Fallback::Text).id();

            self.0.send(id).expect("the test waits for the id");
        }
    }

    let (sender, receiver) = mpsc::channel();
    let ended = thread::spawn(move || {
        let _report = Report(sender);

        within::<Named, ()>(|| panic!("in the call"));
    })
    .join();

    assert!(ended.is_err());
    assert_eq!(receiver.recv(), Ok(None));
}

#[cfg(all(feature = "json", feature = "sonic-rs", feature = "json5"))]
#[test]
fn a_json_rule_covers_every_format_that_claims_json() {
    assert!(applies::<crate::Json, crate::SonicJson>());
    assert!(applies::<crate::SonicJson, crate::Json>());
    assert!(applies::<crate::Json, crate::Json5>());
    assert!(applies::<crate::Json5, crate::SonicJson>());
}
