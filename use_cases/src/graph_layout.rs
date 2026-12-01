/// Places circles without overlap.
pub trait GraphLayout {
    /// The centers for circles of the given radii, side by side.
    fn place(&self, radii: &[f32]) -> Vec<(f32, f32)>;
    /// The radius and the centers, relative to the parent's center, for
    /// `count` equal circles inside a circle of `radius`.
    fn place_inside(&self, count: usize, radius: f32) -> (f32, Vec<(f32, f32)>);
}
