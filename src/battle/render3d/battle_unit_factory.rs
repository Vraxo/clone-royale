//! Where unit models come from (`src/battle/render3d/battleUnitFactory.ts`).
//!
//! The original assembles each model from primitives in code. Those models are
//! stored in `assets/arena/unit-models.json`, written by `tools/golden/scene.mjs`
//! from the original's factory; this module reads them and hands out a fresh
//! rig per unit.

use std::collections::HashMap;

use serde::Deserialize;

use super::render_identity::unit_render_identity;
use super::scene_graph::SceneNode;
use crate::game::types::Unit;

/// The placement of one movable part of a model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartTransform {
    pub position: [f64; 3],
    /// Euler angles in radians, in X, Y, Z order.
    pub rotation: [f64; 3],
    pub scale: [f64; 3],
    pub visible: bool,
}

impl From<&SceneNode> for PartTransform {
    fn from(node: &SceneNode) -> PartTransform {
        PartTransform {
            position: node.position,
            rotation: node.rotation,
            scale: node.scale,
            visible: node.visible,
        }
    }
}

/// The parts of a unit's model that the renderer moves (`UnitRig`).
#[derive(Clone, Debug, PartialEq)]
pub struct UnitRig {
    pub is_building: bool,
    pub root: PartTransform,
    pub left_leg: Option<PartTransform>,
    pub right_leg: Option<PartTransform>,
    pub left_arm: Option<PartTransform>,
    pub right_arm: Option<PartTransform>,
    pub weapon: Option<PartTransform>,
    pub muzzle_flash: Option<PartTransform>,
    pub wings: Vec<PartTransform>,
}

impl UnitRig {
    /// The part with the given rig name (`leftLeg`, `weapon`, `wing0`, ...), as in the model files.
    #[must_use]
    pub fn part(&self, name: &str) -> Option<&PartTransform> {
        match name {
            "leftLeg" => self.left_leg.as_ref(),
            "rightLeg" => self.right_leg.as_ref(),
            "leftArm" => self.left_arm.as_ref(),
            "rightArm" => self.right_arm.as_ref(),
            "weapon" => self.weapon.as_ref(),
            "muzzleFlash" => self.muzzle_flash.as_ref(),
            _ => name
                .strip_prefix("wing")
                .and_then(|index| index.parse::<usize>().ok())
                .and_then(|index| self.wings.get(index)),
        }
    }
}

/// A unit model as stored: the object tree and whether it is a building.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitModel {
    pub is_building: bool,
    pub root: SceneNode,
}

fn find_part<'a>(node: &'a SceneNode, name: &str) -> Option<&'a SceneNode> {
    if node.rig.as_deref() == Some(name) {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| find_part(child, name))
}

impl UnitModel {
    /// A rig in the model's rest pose.
    #[must_use]
    pub fn rig(&self) -> UnitRig {
        let part = |name: &str| find_part(&self.root, name).map(PartTransform::from);
        let mut wings = Vec::new();
        while let Some(wing) = part(&format!("wing{}", wings.len())) {
            wings.push(wing);
        }
        UnitRig {
            is_building: self.is_building,
            root: PartTransform::from(&self.root),
            left_leg: part("leftLeg"),
            right_leg: part("rightLeg"),
            left_arm: part("leftArm"),
            right_arm: part("rightArm"),
            weapon: part("weapon"),
            muzzle_flash: part("muzzleFlash"),
            wings,
        }
    }
}

/// The unit models, by render identity (`troop:knight:blue`).
#[derive(Clone, Debug, Default)]
pub struct BattleUnitFactory {
    models: HashMap<String, UnitModel>,
}

impl BattleUnitFactory {
    /// Reads the models from the text of `assets/arena/unit-models.json`.
    pub fn from_json(text: &str) -> Result<BattleUnitFactory, serde_json::Error> {
        Ok(BattleUnitFactory {
            models: serde_json::from_str(text)?,
        })
    }

    #[must_use]
    pub fn model(&self, identity: &str) -> Option<&UnitModel> {
        self.models.get(identity)
    }

    #[must_use]
    pub fn identities(&self) -> Vec<&str> {
        let mut identities: Vec<&str> = self.models.keys().map(String::as_str).collect();
        identities.sort_unstable();
        identities
    }

    /// A fresh rig for `unit`, or `None` when there is no model for it.
    #[must_use]
    pub fn create(&self, unit: &Unit) -> Option<UnitRig> {
        self.model(&unit_render_identity(unit)).map(UnitModel::rig)
    }
}
