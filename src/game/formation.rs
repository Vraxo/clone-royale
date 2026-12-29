//! Centered, non-overlapping spawn layouts. Shared by the simulation's spawns and
//! the presentation's placement preview.

/// Offsets from the formation centre, in field units. `direction` flips rows
/// so that a side's formation grows away from the river.
#[must_use]
pub fn formation_offsets(count: usize, collision_radius: f64, direction: f64) -> Vec<(f64, f64)> {
    if count == 0 {
        return Vec::new();
    }

    let columns = count.min(5);
    let rows = (count + columns - 1) / columns;
    let spacing = (collision_radius * 2.0 + 8.0).max(18.0);

    (0..count)
        .map(|index| {
            let row = index / columns;
            let row_start = row * columns;
            let items_in_row = columns.min(count - row_start);
            let column = index - row_start;

            let x = (column as f64 - (items_in_row as f64 - 1.0) / 2.0) * spacing;
            let y = (row as f64 - (rows as f64 - 1.0) / 2.0) * spacing * direction;
            (x, y)
        })
        .collect()
}
