//! Poses the unit models every frame (`src/battle/render3d/battleUnitRenderer.ts`):
//! where each unit stands, which way it faces, its walk cycle and its attack swing.

use std::collections::HashMap;

use super::battle_scene::{HALF_HEIGHT, HALF_WIDTH};
use super::battle_unit_factory::{BattleUnitFactory, UnitRig};
use super::render_identity::unit_render_identity;
use super::unit_animation_state::{UnitAnimationState, UnitPosition};
use crate::game::types::{GameEvent, Unit, UnitKind, UnitType};

#[derive(Default)]
pub struct BattleUnitRenderer {
    unit_models: HashMap<u32, UnitRig>,
    unit_model_identities: HashMap<u32, String>,
    animations: UnitAnimationState,
}

impl BattleUnitRenderer {
    #[must_use]
    pub fn new() -> BattleUnitRenderer {
        BattleUnitRenderer::default()
    }

    pub fn consume_events(&mut self, events: &[GameEvent], time: f64) {
        self.animations.consume(events, time);
    }

    pub fn reset_animations(&mut self) {
        self.animations.reset();
    }

    /// The posed rig of every unit on the field, by unit id.
    #[must_use]
    pub fn unit_models(&self) -> &HashMap<u32, UnitRig> {
        &self.unit_models
    }

    /// The model each rig was built from (`kind:type:side`), by unit id.
    #[must_use]
    pub fn unit_model_identity(&self, unit_id: u32) -> Option<&str> {
        self.unit_model_identities.get(&unit_id).map(String::as_str)
    }

    pub fn sync(&mut self, units: &[Unit], time: f64, unit_factory: &BattleUnitFactory) {
        let positions: Vec<UnitPosition> = units.iter().map(UnitPosition::from).collect();
        self.animations.sync(&positions, time);

        for unit in units {
            let identity = unit_render_identity(unit);
            if self
                .unit_model_identities
                .get(&unit.id)
                .is_some_and(|known| *known != identity)
            {
                self.unit_models.remove(&unit.id);
                self.unit_model_identities.remove(&unit.id);
            }
            #[allow(clippy::map_entry)]
            if !self.unit_models.contains_key(&unit.id) {
                let Some(rig) = unit_factory.create(unit) else {
                    continue;
                };
                self.unit_models.insert(unit.id, rig);
                self.unit_model_identities.insert(unit.id, identity);
            }
            let Some(rig) = self.unit_models.get_mut(&unit.id) else {
                continue;
            };

            let is_troop = unit.kind == UnitKind::Troop;
            let moving = is_troop && self.animations.is_moving(unit.id, time);
            let airborne = is_troop && unit.movement.is_some_and(|movement| movement.is_air);
            let animation_offset = self.animations.animation_offset(unit.id);
            let attack_anim = self.animations.attack_remaining(unit.id, time);
            let phase = time * if moving { 11.0 } else { 2.2 } + animation_offset;
            let stride = if moving {
                phase.sin() * 0.62
            } else {
                phase.sin() * 0.025
            };
            let attack_progress = if attack_anim > 0.0 {
                1.0 - attack_anim / 0.32
            } else {
                0.0
            };
            // Simulation damage is applied on this tick, so the weapon begins at its contact pose
            // and follows through during the remaining animation instead of swinging after damage.
            let attack_swing = if attack_anim > 0.0 {
                (1.0 - attack_progress).max(0.0).powf(0.72) * 1.1
            } else {
                0.0
            };

            rig.root.position = [
                unit.transform.x - HALF_WIDTH,
                if airborne {
                    39.0 + (time * 5.0 + animation_offset).sin() * 4.0
                } else {
                    5.0
                },
                unit.transform.y - HALF_HEIGHT,
            ];
            let spin_progress = if attack_anim > 0.0 {
                1.0 - attack_anim / 0.32
            } else {
                0.0
            };
            let spin = if unit.r#type == UnitType::Valkyrie && attack_anim > 0.0 {
                (0.25 + spin_progress * 0.75) * std::f64::consts::PI * 2.0
            } else {
                0.0
            };

            // Simulation facing is an angle in the game XY plane; convert its direction
            // vector to a yaw for models whose forward axis is local -Z.
            let facing = unit.transform.facing;
            rig.root.rotation[1] = (-facing.cos()).atan2(-facing.sin()) + spin;
            rig.root.rotation[2] = if moving {
                (phase * 0.5).sin() * 0.035
            } else {
                0.0
            };
            let scale = match unit.r#type {
                UnitType::Giant => 1.08,
                UnitType::Skeleton => 0.9,
                _ => 1.0,
            };
            rig.root.scale = [scale, scale, scale];

            let unit_type = unit.r#type;
            if !rig.is_building && unit_type != UnitType::BabyDragon {
                if let Some(left_leg) = rig.left_leg.as_mut() {
                    left_leg.rotation[0] = stride;
                }
                if let Some(right_leg) = rig.right_leg.as_mut() {
                    right_leg.rotation[0] = -stride;
                }
                if let Some(left_arm) = rig.left_arm.as_mut() {
                    left_arm.rotation[0] = -stride * 0.72
                        + attack_swing
                            * if unit_type == UnitType::Giant {
                                0.34
                            } else {
                                0.12
                            };
                }
                if let Some(right_arm) = rig.right_arm.as_mut() {
                    right_arm.rotation[0] = stride * 0.72
                        - attack_swing
                            * if unit_type == UnitType::Giant {
                                0.35
                            } else {
                                0.82
                            };
                    right_arm.rotation[2] = -attack_swing
                        * match unit_type {
                            UnitType::Valkyrie => 1.15,
                            UnitType::Giant => 0.16,
                            _ => 0.58,
                        };
                }
                if matches!(
                    unit_type,
                    UnitType::Knight | UnitType::MiniPekka | UnitType::Skeleton
                ) {
                    if let Some(weapon) = rig.weapon.as_mut() {
                        weapon.rotation[2] = -attack_swing
                            * if unit_type == UnitType::MiniPekka {
                                0.9
                            } else {
                                0.68
                            };
                        weapon.rotation[0] = attack_swing * 0.62;
                    }
                }
                if unit_type == UnitType::Valkyrie {
                    if let Some(weapon) = rig.weapon.as_mut() {
                        weapon.rotation[2] = -attack_swing * 1.25;
                    }
                }
                if unit_type == UnitType::Archer && rig.weapon.is_some() {
                    // Keep the bow planted in the support hand while the drawing arm
                    // snaps through the release pose that coincides with projectile spawn.
                    if let Some(weapon) = rig.weapon.as_mut() {
                        weapon.rotation[0] = -attack_swing * 0.08;
                        weapon.rotation[2] = attack_swing * 0.06;
                    }
                    if let Some(right_arm) = rig.right_arm.as_mut() {
                        right_arm.rotation[0] = stride * 0.72 - attack_swing * 0.48;
                        right_arm.rotation[2] = -attack_swing * 0.72;
                    }
                    if let Some(left_arm) = rig.left_arm.as_mut() {
                        left_arm.rotation[0] = -stride * 0.72 + attack_swing * 0.08;
                    }
                }
            }

            if unit_type == UnitType::BabyDragon {
                let flap = (time * 10.0 + animation_offset).sin() * 0.48;
                for (index, wing) in rig.wings.iter_mut().enumerate() {
                    wing.rotation[2] = if index == 0 { -1.0 } else { 1.0 } * (0.18 + flap);
                    wing.rotation[0] = (time * 5.0 + index as f64).sin() * 0.12;
                }
                if let Some(weapon) = rig.weapon.as_mut() {
                    let firing = attack_anim > 0.0;
                    weapon.visible = firing;
                    if firing {
                        let pulse = 0.78 + attack_swing * 0.32 + (time * 48.0).sin() * 0.06;
                        weapon.scale = [0.82 + attack_swing * 0.22, pulse, pulse];
                        weapon.rotation[0] = -0.035 + (time * 31.0).sin() * 0.025;
                    }
                }
            }

            if unit_type == UnitType::Cannon {
                let firing = attack_anim > 0.0;
                if let Some(weapon) = rig.weapon.as_mut() {
                    let recoil = if firing {
                        (1.0 - attack_progress) * (-attack_progress * 7.5).exp()
                    } else {
                        0.0
                    };
                    weapon.position[2] = -5.0 + recoil * 7.0;
                    weapon.rotation[0] = -recoil * 0.075;
                    weapon.rotation[1] = (time * 1.5 + animation_offset).sin() * 0.04;
                    if let Some(muzzle_flash) = rig.muzzle_flash.as_mut() {
                        let flash_progress = (attack_progress / 0.24).min(1.0);
                        muzzle_flash.visible = firing && attack_progress < 0.24;
                        let flash_pulse = (flash_progress * std::f64::consts::PI).sin();
                        let flash_scale = 0.62 + flash_pulse * 0.62;
                        muzzle_flash.scale = [flash_scale, flash_scale, flash_scale];
                    }
                }
            }
        }

        let is_active = |unit_id: &u32| units.iter().any(|unit| unit.id == *unit_id);
        self.unit_models.retain(|unit_id, _| is_active(unit_id));
        self.unit_model_identities
            .retain(|unit_id, _| is_active(unit_id));
    }
}
