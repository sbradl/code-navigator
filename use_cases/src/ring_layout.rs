use crate::GraphLayout;

const GAP_BETWEEN_NEIGHBORS: f32 = 25.0;
/// Children keep the rest of their parent's radius free, at its edge, for the parent's name.
const INNER_SHARE: f32 = 0.78;
/// Up to this many children share one ring; more fill the circle in a spiral.
const RING_LIMIT: usize = 8;

/// Nodes on a ring, or, when there are many, in a sunflower spiral; children inside their parent.
pub struct RingLayout;

impl GraphLayout for RingLayout {
    fn place(&self, radii: &[f32]) -> Vec<(f32, f32)> {
        let largest = radii.iter().copied().fold(0.0, f32::max);
        if radii.len() > RING_LIMIT {
            return sunflower(radii.len(), disc_radius(radii.len(), largest)).1;
        }
        (0..radii.len())
            .map(|index| position(index, radii.len(), largest))
            .collect()
    }

    fn place_inside(&self, count: usize, radius: f32) -> (f32, Vec<(f32, f32)>) {
        let inner = radius * INNER_SHARE;
        match count {
            0 => (0.0, Vec::new()),
            1 => (inner * 0.7, vec![(0.0, 0.0)]),
            count if count <= RING_LIMIT => inner_ring(count, inner),
            count => sunflower(count, inner),
        }
    }
}

/// Neighbors almost touch, and the ring touches the edge.
fn inner_ring(count: usize, inner: f32) -> (f32, Vec<(f32, f32)>) {
    let sine = (std::f32::consts::PI / count as f32).sin();
    let touching = inner * sine / (1.0 + sine);
    let ring = inner - touching;
    let centers = (0..count)
        .map(|index| on_circle(index, count, ring))
        .collect();
    (touching * 0.85, centers)
}

/// Evenly spread over the disc; the factor keeps a gap of a tenth of a radius between neighbors.
fn sunflower(count: usize, inner: f32) -> (f32, Vec<(f32, f32)>) {
    let golden_angle = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    let radius = 0.68 * inner / ((count as f32).sqrt() + 1.0);
    let reach = inner - radius;
    let centers = (0..count)
        .map(|index| {
            let distance = reach * ((index as f32 + 0.5) / count as f32).sqrt();
            let angle = index as f32 * golden_angle;
            (distance * angle.cos(), distance * angle.sin())
        })
        .collect();
    (radius, centers)
}

fn on_circle(index: usize, count: usize, radius: f32) -> (f32, f32) {
    let angle = std::f32::consts::TAU * index as f32 / count as f32;
    (radius * angle.cos(), radius * angle.sin())
}

/// A single node sits at the center; more nodes share a ring, clockwise from the right.
fn position(index: usize, count: usize, largest_radius: f32) -> (f32, f32) {
    if count == 1 {
        return (0.0, 0.0);
    }
    on_circle(index, count, ring_radius(count, largest_radius))
}

/// The disc whose sunflower circles are as large as the largest node plus half the gap.
fn disc_radius(count: usize, largest_radius: f32) -> f32 {
    (largest_radius + GAP_BETWEEN_NEIGHBORS / 2.0) * ((count as f32).sqrt() + 1.0) / 0.68
}

/// Neighbors sit one chord apart: two of the largest radii plus the gap.
fn ring_radius(node_count: usize, largest_radius: f32) -> f32 {
    let chord = 2.0 * largest_radius + GAP_BETWEEN_NEIGHBORS;
    chord / (2.0 * (std::f32::consts::PI / node_count as f32).sin())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_near(actual: (f32, f32), expected: (f32, f32)) {
        let near = (actual.0 - expected.0).abs() < 1e-3 && (actual.1 - expected.1).abs() < 1e-3;
        assert!(near, "expected {expected:?}, got {actual:?}");
    }

    #[test]
    fn no_circles_get_no_places() {
        assert!(RingLayout.place(&[]).is_empty());
    }

    #[test]
    fn a_single_circle_sits_at_the_center() {
        assert_eq!(RingLayout.place(&[50.0]), vec![(0.0, 0.0)]);
    }

    #[test]
    fn two_circles_sit_opposite_on_a_ring() {
        let places = RingLayout.place(&[50.0, 50.0]);

        assert_near(places[0], (62.5, 0.0));
        assert_near(places[1], (-62.5, 0.0));
    }

    #[test]
    fn six_circles_leave_a_gap_between_neighbors_measured_by_the_largest() {
        let places = RingLayout.place(&[50.0, 50.0, 50.0, 50.0, 50.0, 30.0]);

        for (x, y) in places {
            assert_near((x.hypot(y), 0.0), (125.0, 0.0));
        }
    }

    fn assert_inside_without_overlap(count: usize) {
        let (radius, centers) = RingLayout.place_inside(count, 100.0);
        for (index, a) in centers.iter().enumerate() {
            assert!(
                a.0.hypot(a.1) + radius <= 100.0 * INNER_SHARE + 1e-3,
                "{count}: outside"
            );
            for b in &centers[index + 1..] {
                assert!(
                    (a.0 - b.0).hypot(a.1 - b.1) >= 2.0 * radius,
                    "{count}: overlap"
                );
            }
        }
    }

    #[test]
    fn many_circles_fill_a_disc_without_overlap() {
        let places = RingLayout.place(&[80.0; 50]);
        let ring = ring_radius(50, 80.0);
        for (index, a) in places.iter().enumerate() {
            assert!(a.0.hypot(a.1) < ring, "farther out than a ring");
            for b in &places[index + 1..] {
                assert!((a.0 - b.0).hypot(a.1 - b.1) >= 160.0, "overlap");
            }
        }
    }

    #[test]
    fn children_fit_inside_their_parent_without_overlap() {
        for count in [1, 2, 3, 8, 9, 50, 400] {
            assert_inside_without_overlap(count);
        }
    }
}
