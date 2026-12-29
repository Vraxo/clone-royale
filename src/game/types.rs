//! Plain data shared by the simulation. 

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Side {
    Blue,
    Red,
}

impl Side {
    pub const ALL: [Side; 2] = [Side::Blue, Side::Red];

    pub fn other(self) -> Side {
        match self {
            Side::Blue => Side::Red,
            Side::Red => Side::Blue,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Side::Blue => 0,
            Side::Red => 1,
        }
    }

    /// Direction the side's troops face and formations fan out in.
    pub fn direction(self) -> f64 {
        match self {
            Side::Blue => -1.0,
            Side::Red => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Lane {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum CardId {
    Bulwark,
    TwinSlingers,
    Hammerwright,
    Wyrmling,
    BoneLegion,
    Turret,
    Blaze,
    Darts,
    Vanguard,
    Jolt,
    Whirlblade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum UnitType {
    Bulwark,
    Slinger,
    Hammerwright,
    Wyrmling,
    Boneling,
    Turret,
    Vanguard,
    Whirlblade,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum UnitAttack {
    Melee,
    Projectile { speed: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TowerKind {
    Watchtower,
    Keep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MatchPhase {
    Regulation,
    Overtime,
    Tiebreaker,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Outcome {
    Winner(Side),
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Lifetime {
    pub duration: f64,
    pub elapsed: f64,
}

/// A troop or building on the field.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Unit {
    pub id: EntityId,
    pub side: Side,
    pub card_id: CardId,
    pub unit_type: UnitType,
    pub lane: Lane,
    pub is_building: bool,

    pub x: f64,
    pub y: f64,
    pub facing: f64,

    pub hp: f64,
    pub max_hp: f64,

    pub radius: f64,
    pub mass: f64,

    /// Zero for buildings.
    pub speed: f64,
    pub is_air: bool,
    /// Which of the two members of a paired formation this unit is.
    pub formation_slot: Option<PairSlot>,

    pub damage: f64,
    pub range: f64,
    pub attack_interval: f64,
    pub attack_cooldown: f64,
    pub attack: UnitAttack,
    pub splash_radius: f64,

    pub can_target_air: bool,
    pub targets_buildings_only: bool,

    pub lifetime: Option<Lifetime>,

    /// Time left before the unit becomes targetable (spawn animation).
    pub appearance_delay: f64,
    /// Time left in the deploy animation; the unit cannot act while > 0.
    pub deploy_remaining: f64,

    pub stun_remaining: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tower {
    pub id: EntityId,
    pub side: Side,
    pub kind: TowerKind,
    /// `None` for the keep tower, which sits at the lane centre.
    pub lane: Option<Lane>,
    pub x: f64,
    pub y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub radius: f64,
    pub damage: f64,
    pub range: f64,
    pub attack_interval: f64,
    pub attack_cooldown: f64,
    pub stun_remaining: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ProjectileSource {
    Unit(UnitType),
    Spell(CardId),
    Tower(TowerKind),
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Projectile {
    pub id: EntityId,
    pub side: Side,
    pub source: ProjectileSource,
    pub start_x: f64,
    pub start_y: f64,
    pub target_id: Option<EntityId>,
    pub target_x: f64,
    pub target_y: f64,
    pub age: f64,
    pub duration: f64,
    pub damage: f64,
    pub splash_radius: f64,
    pub tower_damage_multiplier: f64,
}

/// Short-lived visual feedback. Presentation reads these; they never affect rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EffectStyle {
    Hit,
    Slash,
    Blunt,
    Spin,
    ArrowImpact,
    TurretImpact,
    Explosion,
    Blaze,
    Darts,
    Deployment,
    Jolt,
    Death,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Effect {
    pub id: EntityId,
    pub x: f64,
    pub y: f64,
    pub age: f64,
    pub lifetime: f64,
    pub radius: f64,
    pub style: EffectStyle,
    pub side: Option<Side>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SideState {
    pub energy: f64,
    pub hand: Vec<CardId>,
    pub draw_pile: Vec<CardId>,
    pub think_in: f64,
    pub cards_played: u32,
}

/// Identifies a unit, tower, projectile or effect. Ids come from one allocator,
/// so an id is unique within a match and cannot be confused with a plain number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct EntityId(pub u32);

/// The two members of a paired formation (for example, twin slingers).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PairSlot {
    First,
    Second,
}

impl PairSlot {
    /// Side of the pair's centre line: -1 for the first member, 1 for the second.
    pub fn sign(self) -> f64 {
        match self {
            PairSlot::First => -1.0,
            PairSlot::Second => 1.0,
        }
    }
}

/// Why a card could not be played. Returned by `GameState::play_card`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlayError {
    /// The card is not in the side's hand.
    NotInHand,
    /// The side does not have enough energy for the card.
    Unaffordable,
}
