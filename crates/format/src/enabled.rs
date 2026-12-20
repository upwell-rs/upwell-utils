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
    Step4 = ("postcard", crate::formats::Postcard),
    Step3 = ("yaml", crate::formats::Yaml),
    Step2 = ("toml", crate::formats::Toml),
    Step1 = ("json", crate::formats::Json)
);

/// Every format whose feature is on, in the order `Json`, `Toml`, `Yaml`, `Postcard`, as a
/// [`Cons`](crate::Cons) list ending in [`Nil`](crate::Nil).
///
/// With all four features on, it is `Cons<Json, Cons<Toml, Cons<Yaml, Cons<Postcard, Nil>>>>`;
/// with none on, it is `Nil`. An earlier format wins a [`Key`](crate::Key) that a later one
/// also claims, so `Json` wins a key that is shared with a later format.
///
/// Its length depends on the features of the build; use it with [`FormatSet`](crate::FormatSet)
/// to look a format up among the enabled ones.
pub type Enabled = Step1;

#[cfg(test)]
mod tests;
