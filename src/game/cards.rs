//! Declarative card and unit data.
//! Gameplay numbers only; presentation keys off `CardId` / `UnitType`.

use super::types::{CardId, UnitAttack, UnitType};

/// Stats for a troop or building. Buildings set `CardKind::Building`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitStats {
    pub unit_type: UnitType,
    pub hp: f64,
    pub radius: f64,
    pub mass: f64,
    pub speed: f64,
    pub is_air: bool,
    /// TwinSlingers pair up when deployed as a pair.
    pub paired_formation: bool,
    pub damage: f64,
    pub range: f64,
    pub attack_interval: f64,
    pub attack: UnitAttack,
    pub splash_radius: f64,
    pub can_target_air: bool,
    pub targets_buildings_only: bool,
    pub lifetime: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpellStats {
    pub damage: f64,
    pub radius: f64,
    pub tower_damage_multiplier: f64,
    /// Spells with a projectile land after this many seconds; jolts resolve instantly.
    pub projectile_duration: Option<f64>,
    pub stun_duration: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardKind {
    Troop(UnitStats),
    Building(UnitStats),
    Spell(SpellStats),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardDef {
    pub id: CardId,
    pub name: &'static str,
    pub cost: u32,
    pub deploy_time: f64,
    /// Units spawned per play (1 for spells and most cards).
    pub count: usize,
    pub kind: CardKind,
}

pub const STARTER_DECK: [CardId; 8] = [
    CardId::Bulwark,
    CardId::TwinSlingers,
    CardId::Hammerwright,
    CardId::Wyrmling,
    CardId::BoneLegion,
    CardId::SentryTurret,
    CardId::BlazeOrb,
    CardId::RainOfDarts,
];

pub const ALL_CARDS: [CardId; 11] = [
    CardId::Bulwark,
    CardId::TwinSlingers,
    CardId::Hammerwright,
    CardId::Wyrmling,
    CardId::BoneLegion,
    CardId::SentryTurret,
    CardId::BlazeOrb,
    CardId::RainOfDarts,
    CardId::Vanguard,
    CardId::Jolt,
    CardId::Whirlblade,
];

const BULWARK: UnitStats = UnitStats {
    unit_type: UnitType::Bulwark,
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

const SLINGER: UnitStats = UnitStats {
    unit_type: UnitType::Slinger,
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

const HAMMERWRIGHT: UnitStats = UnitStats {
    unit_type: UnitType::Hammerwright,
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

const WYRMLING: UnitStats = UnitStats {
    unit_type: UnitType::Wyrmling,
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

const BONELING: UnitStats = UnitStats {
    unit_type: UnitType::Boneling,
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

const TURRET: UnitStats = UnitStats {
    unit_type: UnitType::Turret,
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

const VANGUARD: UnitStats = UnitStats {
    unit_type: UnitType::Vanguard,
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

const WHIRLBLADE: UnitStats = UnitStats {
    unit_type: UnitType::Whirlblade,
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

#[must_use]

pub fn card_def(id: CardId) -> CardDef {
    let troop = |name, cost, count, unit| CardDef {
        id,
        name,
        cost,
        deploy_time: 1.0,
        count,
        kind: CardKind::Troop(unit),
    };
    let spell = |name, cost, stats| CardDef {
        id,
        name,
        cost,
        deploy_time: 1.0,
        count: 1,
        kind: CardKind::Spell(stats),
    };

    match id {
        CardId::Bulwark => troop("Bulwark", 5, 1, BULWARK),
        CardId::TwinSlingers => troop("Twin Slingers", 3, 2, SLINGER),
        CardId::Hammerwright => troop("Hammerwright", 4, 1, HAMMERWRIGHT),
        CardId::Wyrmling => troop("Wyrmling", 4, 1, WYRMLING),
        CardId::BoneLegion => troop("Bone Legion", 3, 15, BONELING),
        CardId::Vanguard => troop("Vanguard", 3, 1, VANGUARD),
        CardId::Whirlblade => troop("Whirlblade", 4, 1, WHIRLBLADE),
        CardId::SentryTurret => CardDef {
            id,
            name: "Sentry Turret",
            cost: 3,
            deploy_time: 1.0,
            count: 1,
            kind: CardKind::Building(TURRET),
        },
        CardId::BlazeOrb => spell(
            "Blaze Orb",
            4,
            SpellStats {
                damage: 325.0,
                radius: 92.0,
                tower_damage_multiplier: 0.28,
                projectile_duration: Some(0.55),
                stun_duration: None,
            },
        ),
        CardId::RainOfDarts => spell(
            "Rain of Darts",
            3,
            SpellStats {
                damage: 132.0,
                radius: 132.0,
                tower_damage_multiplier: 0.28,
                projectile_duration: Some(0.36),
                stun_duration: None,
            },
        ),
        CardId::Jolt => spell(
            "Jolt",
            2,
            SpellStats {
                damage: 100.0,
                radius: 92.0,
                tower_damage_multiplier: 0.28,
                projectile_duration: None,
                stun_duration: Some(0.5),
            },
        ),
    }
}
