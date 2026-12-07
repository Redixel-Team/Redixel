/// An opaque handle to a font the engine has been asked to load.
///
/// Drawing with a handle whose font failed to parse is not an error; it draws
/// nothing. Only meaningful to the engine instance that issued it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontId(u32);

impl FontId {
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    pub const fn index(self) -> u32 {
        self.0
    }
}
