//! The match loop. Advances the match one fixed step at a time, with overtime and tiebreaker rules.
//! Every host (window, server, headless runner) advances the match through
//! [`GameState::step_game`].

use super::constants::*;
use super::state::GameState;
use super::types::*;

impl GameState {
    /// Advances the match by `dt` seconds.
    ///
    /// `bot_side` names the side driven by the bot. `None` lets both sides run
    /// the bot, which is what headless simulations use.
    pub fn step_game(&mut self, dt: f64, bot_side: Option<Side>) {
        if self.game_over {
            return;
        }

        self.time += dt;

        if self.phase == MatchPhase::Tiebreaker {
            self.update_tiebreaker(dt);
            return;
        }

        let regeneration_interval = self.energy_interval();

        for side in Side::ALL {
            let index = side.index();
            self.sides[index].energy = (self.sides[index].energy + dt / regeneration_interval).min(MAX_ENERGY);

            if let Some(bot) = bot_side {
                if side != bot {
                    continue;
                }
            }

            self.sides[index].think_in -= dt;
            if self.sides[index].think_in <= 0.0 {
                let next_think = 0.75 + self.next_random() * 0.3;
                self.sides[index].think_in = next_think;

                if let Some(decision) = self.choose_bot_action(side) {
                    // A refused bot play just wastes the decision; the match continues.
                    let _ = self.play_card(
                        side,
                        decision.card_id,
                        decision.lane,
                        decision.target_x,
                        decision.target_y,
                        None,
                    );
                }
            }
        }

        self.update_units(dt);
        self.update_towers(dt);
        self.update_projectiles(dt);
        self.update_effects(dt);

        self.units.retain(|unit| {
            unit.hp > 0.0 && unit.x > -40.0 && unit.x < 760.0 && unit.y > -40.0 && unit.y < 1000.0
        });

        self.check_game_end();
    }

    /// Runs the match to completion with both sides bot-controlled.
    /// Returns the number of steps taken; `max_steps` is a safety cap.
    pub fn run_to_completion(&mut self, max_steps: usize) -> usize {
        let mut steps = 0;
        while !self.game_over && steps < max_steps {
            self.step_game(SIMULATION_STEP, None);
            steps += 1;
        }
        steps
    }

    /// Seconds per energy, which speeds up with double energy and in overtime.
    fn energy_interval(&self) -> f64 {
        if self.phase == MatchPhase::Overtime {
            let overtime_time = self.time - REGULATION_SECONDS;
            return if overtime_time >= OVERTIME_TRIPLE_ENERGY_AT {
                2.8 / 3.0
            } else {
                2.8 / 2.0
            };
        }

        if self.time >= DOUBLE_ENERGY_AT {
            2.8 / 2.0
        } else {
            2.8
        }
    }

    fn finish_game(&mut self, outcome: Outcome) {
        self.game_over = true;
        self.phase = MatchPhase::Finished;
        self.winner = Some(outcome);
    }

    fn begin_overtime(&mut self) {
        self.phase = MatchPhase::Overtime;
        self.overtime_start_banners = Some([
            self.banner_count(Side::Blue),
            self.banner_count(Side::Red),
        ]);
    }

    /// Sudden-death phase: the field is cleared and every tower bleeds out.
    fn begin_tiebreaker(&mut self) {
        self.phase = MatchPhase::Tiebreaker;
        self.units.clear();
        self.projectiles.clear();
        self.effects.clear();
    }

    fn check_game_end(&mut self) {
        let blue_keep_hp = self
            .towers
            .iter()
            .find(|tower| tower.side == Side::Blue && tower.kind == TowerKind::Keep)
            .map(|tower| tower.hp);
        let red_keep_hp = self
            .towers
            .iter()
            .find(|tower| tower.side == Side::Red && tower.kind == TowerKind::Keep)
            .map(|tower| tower.hp);

        if let Some(hp) = blue_keep_hp {
            if hp <= 0.0 {
                self.finish_game(Outcome::Winner(Side::Red));
                return;
            }
        }
        if let Some(hp) = red_keep_hp {
            if hp <= 0.0 {
                self.finish_game(Outcome::Winner(Side::Blue));
                return;
            }
        }

        if self.phase == MatchPhase::Regulation && self.time >= REGULATION_SECONDS {
            let blue_banners = self.banner_count(Side::Blue);
            let red_banners = self.banner_count(Side::Red);

            if blue_banners != red_banners {
                let winner = if blue_banners > red_banners {
                    Side::Blue
                } else {
                    Side::Red
                };
                self.finish_game(Outcome::Winner(winner));
                return;
            }

            self.begin_overtime();
            return;
        }

        if self.phase == MatchPhase::Overtime {
            if let Some(start) = self.overtime_start_banners {
                let blue_took_tower = self.banner_count(Side::Blue) > start[Side::Blue.index()];
                let red_took_tower = self.banner_count(Side::Red) > start[Side::Red.index()];

                if blue_took_tower != red_took_tower {
                    let winner = if blue_took_tower {
                        Side::Blue
                    } else {
                        Side::Red
                    };
                    self.finish_game(Outcome::Winner(winner));
                    return;
                }
            }

            if self.time >= REGULATION_SECONDS + OVERTIME_SECONDS {
                self.begin_tiebreaker();
            }
        }
    }

    /// Every tower loses HP each tick. The side whose last tower drops first loses.
    fn update_tiebreaker(&mut self, dt: f64) {
        let damage = TIEBREAKER_DAMAGE_PER_SECOND * dt;

        let lowest_blue = self
            .towers
            .iter()
            .filter(|tower| tower.side == Side::Blue && tower.hp > 0.0)
            .map(|tower| tower.hp)
            .fold(f64::INFINITY, f64::min);
        let lowest_red = self
            .towers
            .iter()
            .filter(|tower| tower.side == Side::Red && tower.hp > 0.0)
            .map(|tower| tower.hp)
            .fold(f64::INFINITY, f64::min);

        let blue_loses = lowest_blue <= damage;
        let red_loses = lowest_red <= damage;

        for tower in self.towers.iter_mut() {
            tower.hp = (tower.hp - damage).max(0.0);
        }

        if blue_loses && red_loses {
            self.finish_game(Outcome::Draw);
        } else if blue_loses {
            self.finish_game(Outcome::Winner(Side::Red));
        } else if red_loses {
            self.finish_game(Outcome::Winner(Side::Blue));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::cards::card_def;

    #[test]
    fn new_match_has_six_towers_and_starter_hands() {
        let state = GameState::new(7);
        assert_eq!(state.towers.len(), 6);
        assert_eq!(state.towers.iter().filter(|t| t.kind == TowerKind::Keep).count(), 2);
        assert_eq!(state.side(Side::Blue).hand.len(), 4);
        assert_eq!(state.side(Side::Blue).draw_pile.len(), 4);
        assert_eq!(state.side(Side::Red).energy, STARTING_ENERGY);
        assert_eq!(state.time, 0.0);
    }

    #[test]
    fn zero_seed_is_mapped_to_one() {
        assert_eq!(GameState::new(0).seed, 1);
    }

    #[test]
    fn rng_matches_recorded_sequence() {
        // First five draws for seed 20261116, recorded from this generator.
        // Values from an independent Node run of the same generator.
        let expected = [
            0.24904050142504275,
            0.10314120398834348,
            0.48695939942263067,
            0.3814465287141502,
            0.5169158889912069,
        ];
        let mut state = GameState::new(20261116);
        for value in expected {
            assert!((state.next_random() - value).abs() < 1e-12);
        }
    }

    #[test]
    fn playing_a_troop_spends_energy_and_cycles_the_hand() {
        let mut state = GameState::new(3);
        let hand_before = state.side(Side::Blue).hand.clone();
        let card = hand_before[0];
        let cost = card_def(card).cost as f64;
        let energy_before = state.side(Side::Blue).energy;

        let placed = state.play_card(Side::Blue, card, Lane::Left, None, None, Some((105.0, 600.0)));
        assert_eq!(placed, Ok(()));
        assert!((state.side(Side::Blue).energy - (energy_before - cost)).abs() < 1e-9);
        assert!(!state.side(Side::Blue).hand.contains(&card));
        assert_eq!(state.side(Side::Blue).hand.len(), 4);
        assert!(state.side(Side::Blue).draw_pile.contains(&card));
        assert_eq!(state.side(Side::Blue).cards_played, 1);
    }

    #[test]
    fn cannot_play_a_card_that_is_not_in_hand_or_unaffordable() {
        let mut state = GameState::new(3);
        assert_eq!(
            state.play_card(Side::Blue, CardId::Whirlblade, Lane::Left, None, None, None),
            Err(PlayError::NotInHand)
        );

        state.side_mut(Side::Blue).energy = 0.0;
        let card = state.side(Side::Blue).hand[0];
        assert_eq!(
            state.play_card(Side::Blue, card, Lane::Left, None, None, None),
            Err(PlayError::Unaffordable)
        );
    }

    #[test]
    fn energy_regenerates_up_to_the_cap() {
        let mut state = GameState::new(9);
        state.run_steps_for_test(1200);
        for side in Side::ALL {
            assert!(state.side(side).energy <= MAX_ENERGY + 1e-9);
        }
    }

    #[test]
    fn bot_matches_always_finish_within_the_match_cap() {
        // Regulation + overtime + tiebreaker, at 30 Hz, with headroom.
        let max_steps = ((REGULATION_SECONDS + OVERTIME_SECONDS + 60.0) / SIMULATION_STEP) as usize;
        for seed in 1..=4u32 {
            let mut state = GameState::new(seed * 7919);
            let steps = state.run_to_completion(max_steps);
            assert!(state.game_over, "seed {seed} did not finish after {steps} steps");
            assert!(state.winner.is_some());
        }
    }

    #[test]
    fn tiebreaker_ends_the_match_when_towers_are_worn_down() {
        let mut state = GameState::new(11);
        state.phase = MatchPhase::Tiebreaker;
        state.time = REGULATION_SECONDS + OVERTIME_SECONDS;
        for _ in 0..(60 * 30) {
            if state.game_over {
                break;
            }
            state.step_game(SIMULATION_STEP, None);
        }
        assert!(state.game_over);
    }

    impl GameState {
        fn run_steps_for_test(&mut self, steps: usize) {
            for _ in 0..steps {
                self.step_game(SIMULATION_STEP, Some(Side::Red));
            }
        }
    }
}

#[cfg(test)]
mod invariant_tests {
    use crate::game::{GameState, Side, MAX_ELIXIR, SIMULATION_STEP, STARTER_DECK};

    /// Runs full matches for many seeds and checks rules that must always hold.
    #[test]
    fn invariants_hold_across_seeded_matches() {
        for seed in 1..=20u32 {
            let mut state = GameState::new(seed);
            for _ in 0..9_000 {
                state.step_game(SIMULATION_STEP, Some(Side::Red));

                for side in Side::ALL {
                    let runtime = state.side(side);
                    assert!(runtime.energy >= 0.0 && runtime.energy <= MAX_ELIXIR + 1e-9);
                    assert_eq!(runtime.hand.len(), 4, "seed {seed}: hand size");
                    assert_eq!(
                        runtime.hand.len() + runtime.draw_pile.len(),
                        STARTER_DECK.len(),
                        "seed {seed}: cards are neither lost nor duplicated"
                    );
                }
                for tower in &state.towers {
                    assert!(tower.hp >= 0.0 && tower.hp <= tower.max_hp, "seed {seed}: tower hp");
                }
                for unit in &state.units {
                    assert!(unit.hp.is_finite(), "seed {seed}: unit hp is finite");
                }
                if state.game_over {
                    break;
                }
            }
        }
    }
}
