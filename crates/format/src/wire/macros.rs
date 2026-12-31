//! The [`wire!`](crate::wire!) macro.

/// Gives a type with [`Wire`](crate::wire::Wire) impls serde's `Serialize` and `Deserialize`.
///
/// `wire!(Type)` uses the type's one `Wire` impl. `wire!(Type: Rule, …)` lists the rules it has an
/// impl for, and the first that applies to the running format is used, so a rule after
/// [`Any`](crate::wire::Any) is never reached. A generic type puts its parameters in brackets
/// first.
///
/// ```
/// use std::convert::Infallible;
///
/// use serde::Serialize;
/// use serde::de::DeserializeOwned;
/// use upwell_format::wire::Wire;
///
/// struct Page<T> {
///     items: Vec<T>,
///     next: Option<u32>,
/// }
///
/// impl<T: Serialize + DeserializeOwned + Clone> Wire for Page<T> {
///     type As = (Vec<T>, Option<u32>);
///     type Error = Infallible;
///
///     fn to_wire(&self) -> Self::As {
///         (self.items.clone(), self.next)
///     }
///
///     fn from_wire((items, next): Self::As) -> Result<Self, Infallible> {
///         Ok(Self { items, next })
///     }
/// }
///
/// upwell_format::wire!([T: Serialize + DeserializeOwned + Clone] Page<T>);
/// ```
#[macro_export]
macro_rules! wire {
    ([$($generics:tt)*] $type:ty $(,)?) => {
        $crate::wire!([$($generics)*] $type: $crate::wire::Any);
    };
    ([$($generics:tt)*] $type:ty: $($rule:ty),+ $(,)?) => {
        impl<$($generics)*> $crate::wire::__private::serde::Serialize for $type {
            fn serialize<__S: $crate::wire::__private::serde::Serializer>(
                &self,
                serializer: __S,
            ) -> ::core::result::Result<__S::Ok, __S::Error> {
                let target = $crate::wire::Target::of_serializer(&serializer);

                $(
                    if <$rule as $crate::wire::Rule>::applies(target) {
                        return $crate::wire::__private::write::<$rule, Self, __S>(self, serializer);
                    }
                )+

                ::core::result::Result::Err(<__S::Error as $crate::wire::__private::serde::ser::Error>::custom(
                    $crate::wire::__private::no_rule::<Self>(target),
                ))
            }
        }

        impl<'__de, $($generics)*> $crate::wire::__private::serde::Deserialize<'__de> for $type {
            fn deserialize<__D: $crate::wire::__private::serde::Deserializer<'__de>>(
                deserializer: __D,
            ) -> ::core::result::Result<Self, __D::Error> {
                let target = $crate::wire::Target::of_deserializer(&deserializer);

                $(
                    if <$rule as $crate::wire::Rule>::applies(target) {
                        return $crate::wire::__private::read::<$rule, Self, __D>(deserializer);
                    }
                )+

                ::core::result::Result::Err(<__D::Error as $crate::wire::__private::serde::de::Error>::custom(
                    $crate::wire::__private::no_rule::<Self>(target),
                ))
            }
        }
    };
    ($type:ty $(,)?) => {
        $crate::wire!([] $type);
    };
    ($type:ty: $($rule:ty),+ $(,)?) => {
        $crate::wire!([] $type: $($rule),+);
    };
}
