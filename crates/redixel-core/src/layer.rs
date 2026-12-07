/// A 2D drawing layer. Layers draw in ascending order, each over the last and
/// each through a camera of its own.
///
/// A game may use as many as it wants, under any numbers: `Layer(-10)` for a
/// parallax backdrop, `Layer(5)` for weather. Those below zero draw behind the
/// 3D scene and the rest in front of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Layer(pub i16);

impl Layer {
    /// Where 2D draws land unless told otherwise.
    pub const WORLD: Self = Self(0);

    /// For the interface. High enough to leave room for a game's own layers
    /// between it and [`WORLD`](Self::WORLD), and above it.
    pub const UI: Self = Self(1000);
}
