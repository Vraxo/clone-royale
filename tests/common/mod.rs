//! Helpers shared by the parity tests: the golden-file loader, the state
//! digest (the mirror image of `Digest`/`digestState` in
//! `tools/golden/generate.mjs`) and a JSON comparison that reports the first
//! difference by path.

#![allow(dead_code)]

use std::path::PathBuf;

use clone_royale::game::bot::choose_bot_action;
use clone_royale::game::placement::{can_place_card, get_ground_deployment_zones};
use clone_royale::game::types::{
    GameEvent, GameLogEvent, GameState, ProjectileSource, Side, UnitAttack,
};
use serde::Serialize;
use serde_json::Value;

/// Loads `tests/golden/<name>`.
pub fn golden(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("cannot parse {}: {error}", path.display()))
}

/// Reads a double written as 16 hex digits of its IEEE-754 bit pattern.
pub fn from_bits(hex: &Value) -> f64 {
    let hex = hex.as_str().expect("bit patterns are hex strings");
    f64::from_bits(u64::from_str_radix(hex, 16).expect("valid hex"))
}

/// Order-sensitive digest over a canonical byte stream; identical to the
/// generator's `Digest` class.
pub struct Digest {
    a: u32,
    b: u32,
}

impl Digest {
    pub fn new() -> Digest {
        Digest {
            a: 0x811c_9dc5,
            b: 0x9747_b28c,
        }
    }

    pub fn byte(&mut self, value: u8) {
        self.a = (self.a ^ u32::from(value)).wrapping_mul(0x0100_0193);
        self.b = (self.b ^ u32::from(value)).wrapping_mul(0x85eb_ca6b);
        self.b ^= self.b >> 13;
    }

    pub fn num(&mut self, value: f64) {
        for byte in value.to_le_bytes() {
            self.byte(byte);
        }
    }

    pub fn bool(&mut self, value: bool) {
        self.byte(u8::from(value));
    }

    /// UTF-16 code units, low byte first, then a terminator.
    pub fn str(&mut self, value: &str) {
        for unit in value.encode_utf16() {
            self.byte((unit & 0xff) as u8);
            self.byte((unit >> 8) as u8);
        }
        self.byte(0xff);
    }

    pub fn opt_num(&mut self, value: Option<f64>) {
        match value {
            Some(value) => {
                self.byte(1);
                self.num(value);
            }
            None => self.byte(0),
        }
    }

    pub fn opt_str(&mut self, value: Option<&str>) {
        match value {
            Some(value) => {
                self.byte(1);
                self.str(value);
            }
            None => self.byte(0),
        }
    }

    pub fn hex(&self) -> String {
        format!("{:08x}{:08x}", self.a, self.b)
    }
}

/// `key=value` pairs with the keys sorted, built from the event's JSON form.
/// Besides feeding the digest this pins the serialized shape of every event
/// (tag and property names) to the original's.
fn event_text(event: &impl Serialize) -> String {
    let value = serde_json::to_value(event).expect("events serialize");
    let object = value.as_object().expect("events are objects");
    let mut keys: Vec<&String> = object.keys().collect();
    keys.sort();
    keys.into_iter()
        .map(|key| {
            let text = match &object[key] {
                Value::String(text) => text.clone(),
                Value::Number(number) => number
                    .as_u64()
                    .expect("event numbers are small integers")
                    .to_string(),
                other => panic!("unexpected event field {key}: {other}"),
            };
            format!("{key}={text}")
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn game_event_text(event: &GameEvent) -> String {
    event_text(event)
}

fn log_event_text(event: &GameLogEvent) -> String {
    event_text(event)
}

/// Everything in the state except `transform.facing`, in the generator's order.
pub fn digest_state(d: &mut Digest, state: &GameState) {
    d.num(state.time);
    d.str(state.phase.as_str());
    d.bool(state.game_over);
    d.opt_str(state.winner.map(|winner| winner.as_str()));
    d.num(f64::from(state.next_id));
    d.num(state.seed);
    match state.overtime_start_crowns {
        Some(crowns) => {
            d.byte(1);
            d.num(f64::from(crowns.blue));
            d.num(f64::from(crowns.red));
        }
        None => d.byte(0),
    }
    for runtime in [&state.sides.blue, &state.sides.red] {
        d.num(runtime.elixir);
        d.num(runtime.think_in);
        d.num(f64::from(runtime.cards_played));
        d.num(runtime.hand.len() as f64);
        for card in &runtime.hand {
            d.str(card.as_str());
        }
        d.num(runtime.draw_pile.len() as f64);
        for card in &runtime.draw_pile {
            d.str(card.as_str());
        }
    }

    d.num(state.towers.len() as f64);
    for tower in &state.towers {
        d.num(f64::from(tower.id));
        d.str(tower.side.as_str());
        d.str(tower.kind.as_str());
        let lane = serde_json::to_value(tower.lane).expect("lanes serialize");
        d.str(lane.as_str().expect("lanes are strings"));
        d.num(tower.x);
        d.num(tower.y);
        d.num(tower.hp);
        d.num(tower.max_hp);
        d.num(tower.radius);
        d.num(tower.damage);
        d.num(tower.range);
        d.num(tower.attack_interval);
        d.num(tower.attack_cooldown);
        d.opt_num(tower.stun_remaining);
        d.bool(tower.activated);
    }

    d.num(state.units.len() as f64);
    for unit in &state.units {
        d.num(f64::from(unit.id));
        d.str(unit.side.as_str());
        d.str(unit.card_id.as_str());
        d.str(unit.r#type.as_str());
        d.str(unit.lane.as_str());
        d.num(unit.transform.x);
        d.num(unit.transform.y);
        d.num(unit.health.hp);
        d.num(unit.health.max_hp);
        d.num(unit.collision.radius);
        d.opt_num(unit.collision.mass);
        d.num(unit.combat.damage);
        d.num(unit.combat.range);
        d.num(unit.combat.attack_interval);
        d.num(unit.combat.attack_cooldown);
        match unit.combat.attack {
            UnitAttack::Melee => {
                d.str("melee");
                d.opt_num(None);
            }
            UnitAttack::Projectile { speed } => {
                d.str("projectile");
                d.opt_num(Some(speed));
            }
        }
        d.num(unit.combat.splash_radius);
        d.bool(unit.targeting.can_target_air);
        d.bool(unit.targeting.targets_buildings_only);
        match unit.lifetime {
            Some(lifetime) => {
                d.byte(1);
                d.num(lifetime.duration);
                d.num(lifetime.elapsed);
            }
            None => d.byte(0),
        }
        d.num(unit.deployment.appearance_delay);
        d.num(unit.deployment.duration);
        d.num(unit.deployment.remaining);
        d.opt_num(unit.stun_remaining);
        d.str(if unit.is_building() {
            "building"
        } else {
            "troop"
        });
        match unit.movement {
            Some(movement) => {
                d.byte(1);
                d.num(movement.speed);
                d.bool(movement.is_air);
                d.opt_num(movement.formation_slot.map(f64::from));
                d.opt_num(movement.step_cooldown);
            }
            None => d.byte(0),
        }
    }

    d.num(state.projectiles.len() as f64);
    for projectile in &state.projectiles {
        d.num(f64::from(projectile.id));
        d.str(projectile.side.as_str());
        match projectile.source {
            ProjectileSource::Unit { unit_type } => {
                d.str("unit");
                d.str(unit_type.as_str());
            }
            ProjectileSource::Spell { card_id } => {
                d.str("spell");
                d.str(card_id.as_str());
            }
            ProjectileSource::Tower { tower_kind } => {
                d.str("tower");
                d.str(tower_kind.as_str());
            }
        }
        d.num(projectile.start_x);
        d.num(projectile.start_y);
        d.opt_num(projectile.target_id.map(f64::from));
        d.num(projectile.target_x);
        d.num(projectile.target_y);
        d.num(projectile.age);
        d.num(projectile.duration);
        d.num(projectile.damage);
        d.num(projectile.splash_radius);
        d.num(projectile.tower_damage_multiplier);
    }

    d.num(state.effects.len() as f64);
    for effect in &state.effects {
        d.num(f64::from(effect.id));
        d.num(effect.x);
        d.num(effect.y);
        d.num(effect.age);
        d.num(effect.lifetime);
        d.num(effect.radius);
        let style = serde_json::to_value(effect.style).expect("styles serialize");
        d.str(style.as_str().expect("styles are strings"));
        d.opt_str(effect.side.map(|side| side.as_str()));
    }

    d.num(state.scheduled_events.len() as f64);
    for scheduled in &state.scheduled_events {
        d.num(scheduled.time);
        d.str(&game_event_text(&scheduled.event));
    }
    d.num(state.events.len() as f64);
    for event in &state.events {
        d.str(&log_event_text(event));
    }
    d.num(state.simulation_events.len() as f64);
    for event in &state.simulation_events {
        d.str(&game_event_text(event));
    }
}

/// How far `facing` may differ from the original (see the note in `golden.rs`).
const FACING_TOLERANCE: f64 = 1e-12;

/// Compares two JSON documents structurally. Numbers must be the same double
/// (`5` and `5.0` are equal); only `facing` gets a tolerance. Returns the path
/// of the first difference.
pub fn compare_json(path: &str, ours: &Value, theirs: &Value) -> Result<(), String> {
    match (ours, theirs) {
        (Value::Object(ours), Value::Object(theirs)) => {
            let our_keys: Vec<&String> = ours.keys().collect();
            let their_keys: Vec<&String> = theirs.keys().collect();
            if our_keys != their_keys {
                return Err(format!("{path}: keys {our_keys:?} != {their_keys:?}"));
            }
            for (key, value) in ours {
                compare_json(&format!("{path}.{key}"), value, &theirs[key])?;
            }
            Ok(())
        }
        (Value::Array(ours), Value::Array(theirs)) => {
            if ours.len() != theirs.len() {
                return Err(format!("{path}: {} items != {}", ours.len(), theirs.len()));
            }
            for (index, (ours, theirs)) in ours.iter().zip(theirs).enumerate() {
                compare_json(&format!("{path}[{index}]"), ours, theirs)?;
            }
            Ok(())
        }
        (Value::Number(ours), Value::Number(theirs)) => {
            let (ours, theirs) = (
                ours.as_f64().unwrap_or(f64::NAN),
                theirs.as_f64().unwrap_or(f64::NAN),
            );
            let equal = if path.ends_with(".facing") {
                (ours - theirs).abs() <= FACING_TOLERANCE
            } else {
                ours == theirs
            };
            if equal {
                Ok(())
            } else {
                Err(format!("{path}: {ours:?} != {theirs:?}"))
            }
        }
        _ if ours == theirs => Ok(()),
        _ => Err(format!("{path}: {ours} != {theirs}")),
    }
}

const PROBE_POINTS: [(f64, f64); 8] = [
    (105.0, 735.0),
    (435.0, 225.0),
    (270.0, 480.0),
    (105.0, 405.0),
    (435.0, 555.0),
    (20.0, 20.0),
    (520.0, 940.0),
    (5.0, 480.0),
];

/// The pure queries the generator folds into the digest (`digestQueries`).
pub fn digest_queries(d: &mut Digest, state: &GameState) {
    for side in Side::ALL {
        match choose_bot_action(state, side) {
            Some(decision) => {
                d.byte(1);
                d.str(decision.card_id.as_str());
                d.str(decision.lane.as_str());
                d.opt_num(decision.target_x);
                d.opt_num(decision.target_y);
            }
            None => d.byte(0),
        }
        for radius in [10.0, 24.0, 45.0] {
            let zones = get_ground_deployment_zones(state, side, radius);
            d.num(zones.len() as f64);
            for zone in zones {
                d.num(zone.min_x);
                d.num(zone.max_x);
                d.num(zone.min_y);
                d.num(zone.max_y);
            }
        }
        for card_id in &state.sides[side].hand {
            for (x, y) in PROBE_POINTS {
                d.bool(can_place_card(state, side, *card_id, x, y));
            }
        }
    }
}
