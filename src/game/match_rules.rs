/// The shape of [`MATCH_RULES`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatchRules {
    pub regulation_seconds: f64,
    pub overtime_seconds: f64,
    pub double_elixir_starts_at: f64,
    pub overtime_triple_elixir_starts_at: f64,
    pub tiebreaker_damage_per_second: f64,
}

pub const MATCH_RULES: MatchRules = MatchRules {
    regulation_seconds: 180.0,
    overtime_seconds: 120.0,
    double_elixir_starts_at: 120.0,
    overtime_triple_elixir_starts_at: 60.0,
    tiebreaker_damage_per_second: 1200.0,
};
