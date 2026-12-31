//! Card and unit catalogue. Every value is copied from `src/cards/*/*.ts`.

use super::types::{CardId, UnitAttack, UnitType};

pub const OPENING_HAND_SIZE: usize = 4;

pub const STARTER_DECK: [CardId; 8] = [
    CardId::Giant,
    CardId::Archers,
    CardId::MiniPekka,
    CardId::BabyDragon,
    CardId::SkeletonArmy,
    CardId::Cannon,
    CardId::Fireball,
    CardId::Arrows,
];

/// Splits an 8-card deck into the opening hand and the draw pile.
#[must_use]
pub fn deal_opening_hand(deck: &[CardId]) -> (Vec<CardId>, Vec<CardId>) {
    let split = OPENING_HAND_SIZE.min(deck.len());
    (deck[..split].to_vec(), deck[split..].to_vec())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitDef {
    pub unit_type: UnitType,
    pub hp: f64,
    pub radius: f64,
    pub mass: f64,
    /// Zero for stationary units (buildings).
    pub speed: f64,
    pub is_air: bool,
    /// Two-unit cards deploy as a paired formation that steps side by side.
    pub paired_formation: bool,
    pub damage: f64,
    pub range: f64,
    pub attack_interval: f64,
    pub attack: UnitAttack,
    pub splash_radius: f64,
    pub can_target_air: bool,
    pub targets_buildings_only: bool,
    /// Seconds before the unit expires on its own (buildings only).
    pub lifetime: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpellEffect {
    pub damage: f64,
    pub radius: f64,
    pub tower_damage_multiplier: f64,
    /// Projectile flight time; `None` means the spell resolves instantly.
    pub projectile_duration: Option<f64>,
    pub stun_duration: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardKind {
    Troop(UnitDef),
    Building(UnitDef),
    Spell(SpellEffect),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardDef {
    pub id: CardId,
    pub name: &'static str,
    pub cost: f64,
    pub deploy_time: f64,
    /// How many units one play deploys (buildings and spells always 1).
    pub count: usize,
    pub kind: CardKind,
}

impl CardDef {
    #[must_use]
    pub fn is_spell(&self) -> bool {
        matches!(self.kind, CardKind::Spell(_))
    }

    #[must_use]
    pub fn is_building(&self) -> bool {
        matches!(self.kind, CardKind::Building(_))
    }

    /// The unit definition for troop and building cards.
    #[must_use]
    pub fn unit(&self) -> Option<UnitDef> {
        match self.kind {
            CardKind::Troop(unit) | CardKind::Building(unit) => Some(unit),
            CardKind::Spell(_) => None,
        }
    }

    #[must_use]
    pub fn spell(&self) -> Option<SpellEffect> {
        match self.kind {
            CardKind::Spell(effect) => Some(effect),
            _ => None,
        }
    }
}

const GIANT: UnitDef = UnitDef {
    unit_type: UnitType::Giant,
    hp: 1850.0,
    radius: 22.0,
    mass: 100.0,
    speed: 22.5,
    is_air: false,
    paired_formation: false,
    damage: 125.0,
    range: 27.0,
    attack_interval: 1.55,
    attack: UnitAttack::Melee,
    splash_radius: 0.0,
    can_target_air: false,
    targets_buildings_only: true,
    lifetime: None,
};

const ARCHER: UnitDef = UnitDef {
    unit_type: UnitType::Archer,
    hp: 285.0,
    radius: 10.0,
    mass: 1.0,
    speed: 30.0,
    is_air: false,
    paired_formation: true,
    damage: 48.0,
    range: 155.0,
    attack_interval: 1.15,
    attack: UnitAttack::Projectile { speed: 430.0 },
    splash_radius: 0.0,
    can_target_air: true,
    targets_buildings_only: false,
    lifetime: None,
};

const MINI_PEKKA: UnitDef = UnitDef {
    unit_type: UnitType::MiniPekka,
    hp: 900.0,
    radius: 14.0,
    mass: 1.0,
    speed: 45.0,
    is_air: false,
    paired_formation: false,
    damage: 245.0,
    range: 27.0,
    attack_interval: 1.45,
    attack: UnitAttack::Melee,
    splash_radius: 0.0,
    can_target_air: false,
    targets_buildings_only: false,
    lifetime: None,
};

const BABY_DRAGON: UnitDef = UnitDef {
    unit_type: UnitType::BabyDragon,
    hp: 850.0,
    radius: 17.0,
    mass: 1.0,
    speed: 45.0,
    is_air: true,
    paired_formation: false,
    damage: 88.0,
    range: 125.0,
    attack_interval: 1.4,
    attack: UnitAttack::Projectile { speed: 290.0 },
    splash_radius: 42.0,
    can_target_air: true,
    targets_buildings_only: false,
    lifetime: None,
};

const SKELETON: UnitDef = UnitDef {
    unit_type: UnitType::Skeleton,
    hp: 115.0,
    radius: 7.0,
    mass: 0.5,
    speed: 45.0,
    is_air: false,
    paired_formation: false,
    damage: 54.0,
    range: 21.0,
    attack_interval: 1.05,
    attack: UnitAttack::Melee,
    splash_radius: 0.0,
    can_target_air: false,
    targets_buildings_only: false,
    lifetime: None,
};

const CANNON: UnitDef = UnitDef {
    unit_type: UnitType::Cannon,
    hp: 1050.0,
    radius: 15.0,
    mass: 1.0,
    speed: 0.0,
    is_air: false,
    paired_formation: false,
    damage: 78.0,
    range: 185.0,
    attack_interval: 1.05,
    attack: UnitAttack::Projectile { speed: 430.0 },
    splash_radius: 0.0,
    can_target_air: false,
    targets_buildings_only: false,
    lifetime: Some(32.0),
};

const KNIGHT: UnitDef = UnitDef {
    unit_type: UnitType::Knight,
    hp: 1120.0,
    radius: 14.0,
    mass: 38.0,
    speed: 30.0,
    is_air: false,
    paired_formation: false,
    damage: 112.0,
    range: 25.0,
    attack_interval: 1.15,
    attack: UnitAttack::Melee,
    splash_radius: 0.0,
    can_target_air: false,
    targets_buildings_only: false,
    lifetime: None,
};

const VALKYRIE: UnitDef = UnitDef {
    unit_type: UnitType::Valkyrie,
    hp: 1400.0,
    radius: 16.0,
    mass: 46.0,
    speed: 30.0,
    is_air: false,
    paired_formation: false,
    damage: 120.0,
    range: 27.0,
    attack_interval: 1.35,
    attack: UnitAttack::Melee,
    splash_radius: 42.0,
    can_target_air: false,
    targets_buildings_only: false,
    lifetime: None,
};

/// All cards, in the same order as `CardId::ALL`.
pub static CARD_DEFS: [CardDef; 11] = [
    CardDef {
        id: CardId::Giant,
        name: "Giant",
        cost: 5.0,
        deploy_time: 1.0,
        count: 1,
        kind: CardKind::Troop(GIANT),
    },
    CardDef {
        id: CardId::Archers,
        name: "Archers",
        cost: 3.0,
        deploy_time: 1.0,
        count: 2,
        kind: CardKind::Troop(ARCHER),
    },
    CardDef {
        id: CardId::MiniPekka,
        name: "Mini P.E.K.K.A",
        cost: 4.0,
        deploy_time: 1.0,
        count: 1,
        kind: CardKind::Troop(MINI_PEKKA),
    },
    CardDef {
        id: CardId::BabyDragon,
        name: "Baby Dragon",
        cost: 4.0,
        deploy_time: 1.0,
        count: 1,
        kind: CardKind::Troop(BABY_DRAGON),
    },
    CardDef {
        id: CardId::SkeletonArmy,
        name: "Skeleton Army",
        cost: 3.0,
        deploy_time: 1.0,
        count: 15,
        kind: CardKind::Troop(SKELETON),
    },
    CardDef {
        id: CardId::Cannon,
        name: "Cannon",
        cost: 3.0,
        deploy_time: 1.0,
        count: 1,
        kind: CardKind::Building(CANNON),
    },
    CardDef {
        id: CardId::Fireball,
        name: "Fireball",
        cost: 4.0,
        deploy_time: 1.0,
        count: 1,
        kind: CardKind::Spell(SpellEffect {
            damage: 325.0,
            radius: 92.0,
            tower_damage_multiplier: 0.28,
            projectile_duration: Some(0.55),
            stun_duration: None,
        }),
    },
    CardDef {
        id: CardId::Arrows,
        name: "Arrows",
        cost: 3.0,
        deploy_time: 1.0,
        count: 1,
        kind: CardKind::Spell(SpellEffect {
            damage: 132.0,
            radius: 132.0,
            tower_damage_multiplier: 0.28,
            projectile_duration: Some(0.36),
            stun_duration: None,
        }),
    },
    CardDef {
        id: CardId::Knight,
        name: "Knight",
        cost: 3.0,
        deploy_time: 1.0,
        count: 1,
        kind: CardKind::Troop(KNIGHT),
    },
    CardDef {
        id: CardId::Zap,
        name: "Zap",
        cost: 2.0,
        deploy_time: 1.0,
        count: 1,
        kind: CardKind::Spell(SpellEffect {
            damage: 100.0,
            radius: 92.0,
            tower_damage_multiplier: 0.28,
            projectile_duration: None,
            stun_duration: Some(0.5),
        }),
    },
    CardDef {
        id: CardId::Valkyrie,
        name: "Valkyrie",
        cost: 4.0,
        deploy_time: 1.0,
        count: 1,
        kind: CardKind::Troop(VALKYRIE),
    },
];

#[must_use]
pub fn card_def(id: CardId) -> &'static CardDef {
    CARD_DEFS
        .iter()
        .find(|card| card.id == id)
        .expect("every CardId has a CARD_DEFS entry")
}
