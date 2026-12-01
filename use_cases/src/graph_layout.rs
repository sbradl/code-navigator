/// Places circles of the given radii without overlap; returns their centers.
pub trait GraphLayout {
    fn place(&self, radii: &[f32]) -> Vec<(f32, f32)>;
}
