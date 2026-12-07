/// How a draw combines with what is already behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Blend {
    /// Covers what is behind in proportion to its alpha.
    #[default]
    Alpha,
    /// Adds its light to what is behind, so overlaps only ever get brighter:
    /// fire, lasers, magic, sparks. Alpha scales how much is added.
    ///
    /// In 3D, additive draws are hidden by opaque geometry but hide nothing
    /// themselves, and land after all of it whatever order they were made in.
    Additive,
}
