//! The set of formats turned on by features, in a fixed order.
//!
//! Each format feature adds its format to [`Enabled`]; a feature that is off leaves it out, so
//! the set follows the features of the build.

/// Defines the steps of [`Enabled`], from its tail towards its head. `$prev` is the step
/// before the one being defined: a step is its format consed onto `$prev` when its feature is
/// on, and `$prev` itself when it is off. The chain therefore ends in [`Nil`](crate::Nil).
macro_rules! enabled_chain {
    ($prev:ty;) => {};
    (
        $prev:ty;
        $ident:ident = ($feature:literal, $ty:ty) $(, $($rest:tt)*)?
    ) => {
        #[cfg(feature = $feature)]
        type $ident = crate::Cons<$ty, $prev>;
        #[cfg(not(feature = $feature))]
        type $ident = $prev;

        enabled_chain!($ident; $($($rest)*)?);
    };
}

enabled_chain!(crate::Nil;
    Step11 = ("xml", crate::formats::Xml),
    Step10 = ("msgpack", crate::formats::MessagePack),
    Step9 = ("cbor", crate::formats::Cbor),
    Step8 = ("form", crate::formats::Form),
    Step7 = ("postcard", crate::formats::Postcard),
    Step6 = ("ron", crate::formats::Ron),
    Step5 = ("yaml", crate::formats::Yaml),
    Step4 = ("toml", crate::formats::Toml),
    Step3 = ("json5", crate::formats::Json5),
    Step2 = ("json", crate::formats::Json),
    Step1 = ("sonic-rs", crate::formats::SonicJson)
);

/// Every format whose feature is on, in the order `SonicJson`, `Json`, `Json5`, `Toml`, `Yaml`,
/// `Ron`, `Postcard`, `Form`, `Cbor`, `MessagePack`, `Xml`, as a [`Cons`](crate::Cons) list
/// ending in [`Nil`](crate::Nil).
///
/// With none on, it is `Nil`. An earlier format wins a [`Key`](crate::Key) that a later one
/// also claims, unless leniency decides: [`find_reader`](crate::FormatSet::find_reader) prefers
/// `Json5` for the JSON names and [`find_writer`](crate::FormatSet::find_writer) prefers
/// `SonicJson`, or `Json` without it. `SonicJson` is ahead of `Json`, so turning on `sonic-rs`
/// takes over plain JSON in both directions.
///
/// Its length depends on the features of the build; use it with [`FormatSet`](crate::FormatSet)
/// to look a format up among the enabled ones.
pub type Enabled = Step1;

#[cfg(test)]
mod tests;
