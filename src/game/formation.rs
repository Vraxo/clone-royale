#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormationOffset {
    pub x: f64,
    pub y: f64,
}

/// Returns a centered, non-overlapping deployment layout shared by the card
/// preview and the simulation's troop spawn positions.
#[must_use]
pub fn get_formation_offsets(
    count: u32,
    collision_radius: f64,
    direction: f64,
) -> Vec<FormationOffset> {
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
                x: (f64::from(column) - f64::from(items_in_row - 1) / 2.0) * spacing,
                y: (f64::from(row) - f64::from(rows - 1) / 2.0) * spacing * direction,
            }
        })
        .collect()
}
