//! What a document of a format can hold and read back.

/// The range of integers a document of a format can hold and read back. A serializer may write
/// more, such as a 128-bit integer, that other readers of the format would lose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum IntRange {
    /// Signed 64-bit integers.
    I64,
    /// Signed or unsigned 64-bit integers.
    I64OrU64,
    /// Signed or unsigned integers up to 128 bits.
    I128,
}

/// What a document of a format can hold and read back, so a caller can check a value before
/// writing it. A serializer may write more, such as a 128-bit integer, that other readers of the
/// format would lose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct Limits {
    /// Whether the format can write a null.
    pub null: bool,
    /// The integers a document of the format holds and reads back.
    pub ints: IntRange,
    /// Whether the format can write infinity and NaN.
    pub non_finite: bool,
    /// Whether the format keeps a float with no fraction (`1.0`) a float.
    pub integral_floats: bool,
    /// Whether the root of a document must be a map.
    pub root_map: bool,
}

impl Limits {
    /// Limits that allow everything: the default of a format that does not say.
    pub const ANY: Self = Self {
        null: true,
        ints: IntRange::I128,
        non_finite: true,
        integral_floats: true,
        root_map: false,
    };

    /// These limits with whether the format can write a null set to `null`.
    #[must_use]
    pub const fn with_null(mut self, null: bool) -> Self {
        self.null = null;

        self
    }

    /// These limits with the integers the format can write set to `ints`.
    #[must_use]
    pub const fn with_ints(mut self, ints: IntRange) -> Self {
        self.ints = ints;

        self
    }

    /// These limits with whether the format can write infinity and NaN set to `non_finite`.
    #[must_use]
    pub const fn with_non_finite(mut self, non_finite: bool) -> Self {
        self.non_finite = non_finite;

        self
    }

    /// These limits with whether the format keeps `1.0` a float set to `integral_floats`.
    #[must_use]
    pub const fn with_integral_floats(mut self, integral_floats: bool) -> Self {
        self.integral_floats = integral_floats;

        self
    }

    /// These limits with whether the root must be a map set to `root_map`.
    #[must_use]
    pub const fn with_root_map(mut self, root_map: bool) -> Self {
        self.root_map = root_map;

        self
    }
}

#[cfg(test)]
mod tests;
