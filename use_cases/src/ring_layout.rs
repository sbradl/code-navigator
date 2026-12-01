use crate::GraphLayout;

const GAP_BETWEEN_NEIGHBORS: f32 = 25.0;

pub struct RingLayout;

impl GraphLayout for RingLayout {
    fn place(&self, radii: &[f32]) -> Vec<(f32, f32)> {
        let largest = radii.iter().copied().fold(0.0, f32::max);
        (0..radii.len())
            .map(|index| position(index, radii.len(), largest))
            .collect()
    }
}

/// A single node sits at the center; more nodes share a ring, clockwise from the right.
fn position(index: usize, count: usize, largest_radius: f32) -> (f32, f32) {
    if count == 1 {
        return (0.0, 0.0);
    }
    let angle = std::f32::consts::TAU * index as f32 / count as f32;
    let radius = ring_radius(count, largest_radius);
    (radius * angle.cos(), radius * angle.sin())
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
}
