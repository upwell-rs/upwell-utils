//! What a format's writer can hold.

/// The range of integers a format's writer can hold.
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

/// What a format's writer can hold, so a caller can check a value before writing it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct Limits {
    /// Whether the format can write a null.
    pub null: bool,
    /// The integers the format can write.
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
}

#[cfg(test)]
mod tests;
