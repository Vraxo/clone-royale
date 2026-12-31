//! Centred, non-overlapping deployment layouts (`src/game/formation.ts`).
//! The card preview and the simulation share this so previews match spawns.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormationOffset {
    pub x: f64,
    pub y: f64,
}

#[must_use]
pub fn formation_offsets(count: usize, collision_radius: f64, direction: f64) -> Vec<FormationOffset> {
    if count == 0 {
        return Vec::new();
    }

    let columns = count.min(5);
    let rows = count.div_ceil(columns);
    let spacing = (collision_radius * 2.0 + 8.0).max(18.0);

    (0..count)
        .map(|index| {
            let row = index / columns;
            let row_start = row * columns;
            let items_in_row = columns.min(count - row_start);
            let column = index - row_start;

            FormationOffset {
                x: (column as f64 - (items_in_row as f64 - 1.0) / 2.0) * spacing,
                y: (row as f64 - (rows as f64 - 1.0) / 2.0) * spacing * direction,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::formation_offsets;

    #[test]
    fn single_unit_sits_on_the_centre_line() {
        let offsets = formation_offsets(1, 10.0, 1.0);
        assert_eq!(offsets.len(), 1);
        assert_eq!(offsets[0].x, 0.0);
        assert_eq!(offsets[0].y, 0.0);
    }

    #[test]
    fn two_units_are_symmetric_side_by_side() {
        let offsets = formation_offsets(2, 10.0, 1.0);
        assert!((offsets[0].x + offsets[1].x).abs() < 1e-9);
        assert!(offsets[1].x > offsets[0].x);
        assert_eq!(offsets[0].y, 0.0);
    }

    #[test]
    fn large_formations_wrap_into_rows_of_five() {
        let offsets = formation_offsets(15, 7.0, 1.0);
        assert_eq!(offsets.len(), 15);
        let distinct_rows: std::collections::BTreeSet<i64> =
            offsets.iter().map(|o| (o.y * 100.0).round() as i64).collect();
        assert_eq!(distinct_rows.len(), 3);
    }

    #[test]
    fn direction_flips_row_order() {
        let up = formation_offsets(6, 7.0, 1.0);
        let down = formation_offsets(6, 7.0, -1.0);
        for (a, b) in up.iter().zip(down.iter()) {
            assert!((a.y + b.y).abs() < 1e-9);
            assert!((a.x - b.x).abs() < 1e-9);
        }
    }
}
