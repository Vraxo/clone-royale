use super::projectiles::add_projectile;
use super::targets::{distance_between, Point};
use super::types::{
    EffectStyle, GameEvent, GameState, ProjectileSource, Side, Tower, Unit, UnitAttack, UnitType,
};

/// What an attack is aimed at: the id and position of a unit or tower.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackTarget {
    pub id: u32,
    pub x: f64,
    pub y: f64,
}

impl From<&Unit> for AttackTarget {
    fn from(unit: &Unit) -> AttackTarget {
        AttackTarget {
            id: unit.id,
            x: unit.transform.x,
            y: unit.transform.y,
        }
    }
}

impl From<&Tower> for AttackTarget {
    fn from(tower: &Tower) -> AttackTarget {
        AttackTarget {
            id: tower.id,
            x: tower.x,
            y: tower.y,
        }
    }
}

fn position_of(target: AttackTarget) -> Point {
    Point {
        x: target.x,
        y: target.y,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingMeleeAttack {
    pub target_id: u32,
    pub damage: f64,
    pub side: Side,
    pub x: f64,
    pub y: f64,
    pub splash_radius: f64,
    /// `"slash" | "blunt" | "spin"`.
    pub effect_style: EffectStyle,
}

pub fn attack_unit(
    state: &mut GameState,
    unit: &mut Unit,
    target: AttackTarget,
    pending_melee_attacks: &mut Vec<PendingMeleeAttack>,
) {
    unit.combat.attack_cooldown = unit.combat.attack_interval;
    state.simulation_events.push(GameEvent::UnitAttacked {
        unit_id: unit.id,
        unit_type: unit.r#type,
        side: unit.side,
    });

    let UnitAttack::Projectile { speed } = unit.combat.attack else {
        let target_position = position_of(target);
        pending_melee_attacks.push(PendingMeleeAttack {
            target_id: target.id,
            damage: unit.combat.damage,
            side: unit.side,
            x: target_position.x,
            y: target_position.y,
            splash_radius: unit.combat.splash_radius,
            effect_style: match unit.r#type {
                UnitType::Valkyrie => EffectStyle::Spin,
                UnitType::Giant => EffectStyle::Blunt,
                _ => EffectStyle::Slash,
            },
        });
        state.simulation_events.push(GameEvent::UnitAttackImpact {
            unit_id: unit.id,
            unit_type: unit.r#type,
            side: unit.side,
        });
        return;
    };

    let target_position = position_of(target);
    let distance = distance_between(target_position, unit.transform);
    add_projectile(
        state,
        unit.side,
        unit.transform.x,
        unit.transform.y,
        Some(target.id),
        target_position.x,
        target_position.y,
        unit.combat.damage,
        unit.combat.splash_radius,
        ProjectileSource::Unit {
            unit_type: unit.r#type,
        },
        distance / speed,
        1.0,
    );
}
