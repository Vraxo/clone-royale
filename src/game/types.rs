//! Shared data types for the CloneRoyale battle core.
//!
//! Names follow the TypeScript original (`src/game/types/*.ts`): card ids are
//! `giant`, `archers`, `mini-pekka`, ... and unit types are `giant`, `archer`,
//! `mini-pekka`, `skeleton`, ... Use `as_str()` for the canonical identifiers.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Blue,
    Red,
}

impl Side {
    pub const ALL: [Side; 2] = [Side::Blue, Side::Red];

    #[must_use]
    pub fn other(self) -> Side {
        match self {
            Side::Blue => Side::Red,
            Side::Red => Side::Blue,
        }
    }

    /// Index into per-side arrays (`[blue, red]`).
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Side::Blue => 0,
            Side::Red => 1,
        }
    }

    /// Facing direction used to lay out formations: blue advances up the field.
    #[must_use]
    pub fn direction(self) -> f64 {
        match self {
            Side::Blue => -1.0,
            Side::Red => 1.0,
        }
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Side::Blue => "blue",
            Side::Red => "red",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lane {
    Left,
    Right,
}

impl Lane {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Lane::Left => "left",
            Lane::Right => "right",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CardId {
    Giant,
    Archers,
    MiniPekka,
    BabyDragon,
    SkeletonArmy,
    Cannon,
    Fireball,
    Arrows,
    Knight,
    Zap,
    Valkyrie,
}

impl CardId {
    /// Every card, in the order the collection lists them.
    pub const ALL: [CardId; 11] = [
        CardId::Giant,
        CardId::Archers,
        CardId::MiniPekka,
        CardId::BabyDragon,
        CardId::SkeletonArmy,
        CardId::Cannon,
        CardId::Fireball,
        CardId::Arrows,
        CardId::Knight,
        CardId::Zap,
        CardId::Valkyrie,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            CardId::Giant => "giant",
            CardId::Archers => "archers",
            CardId::MiniPekka => "mini-pekka",
            CardId::BabyDragon => "baby-dragon",
            CardId::SkeletonArmy => "skeleton-army",
            CardId::Cannon => "cannon",
            CardId::Fireball => "fireball",
            CardId::Arrows => "arrows",
            CardId::Knight => "knight",
            CardId::Zap => "zap",
            CardId::Valkyrie => "valkyrie",
        }
    }

    #[must_use]
    pub fn from_str(value: &str) -> Option<CardId> {
        CardId::ALL.iter().copied().find(|id| id.as_str() == value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnitType {
    Giant,
    Archer,
    MiniPekka,
    BabyDragon,
    Skeleton,
    Cannon,
    Knight,
    Valkyrie,
}

impl UnitType {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            UnitType::Giant => "giant",
            UnitType::Archer => "archer",
            UnitType::MiniPekka => "mini-pekka",
            UnitType::BabyDragon => "baby-dragon",
            UnitType::Skeleton => "skeleton",
            UnitType::Cannon => "cannon",
            UnitType::Knight => "knight",
            UnitType::Valkyrie => "valkyrie",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnitAttack {
    Melee,
    Projectile { speed: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TowerKind {
    Princess,
    King,
}

impl TowerKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            TowerKind::Princess => "princess",
            TowerKind::King => "king",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchPhase {
    Regulation,
    Overtime,
    Tiebreaker,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Winner(Side),
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchEndReason {
    KingTower,
    Crowns,
    Overtime,
    Tiebreaker,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lifetime {
    pub duration: f64,
    pub elapsed: f64,
}

/// Entity ids are unique within a match and shared by units, towers,
/// projectiles and effects (mirrors `state.nextId`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(pub u32);

/// Which side of a paired formation a unit occupies (`-1` / `+1` in TypeScript).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairSlot {
    First,
    Second,
}

impl PairSlot {
    #[must_use]
    pub fn sign(self) -> f64 {
        match self {
            PairSlot::First => -1.0,
            PairSlot::Second => 1.0,
        }
    }
}

/// A deployed troop or building. Buildings have `is_building` set and never move.
#[derive(Clone, Copy, Debug, PartialEq)]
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
    pub formation_slot: Option<PairSlot>,
    /// Seconds until the next footstep event; `None` until first set.
    pub step_cooldown: Option<f64>,

    pub damage: f64,
    pub range: f64,
    pub attack_interval: f64,
    pub attack_cooldown: f64,
    pub attack: UnitAttack,
    pub splash_radius: f64,

    pub can_target_air: bool,
    pub targets_buildings_only: bool,

    pub lifetime: Option<Lifetime>,

    /// Time before the unit lands on the field (cannot be targeted until 0).
    pub appearance_delay: f64,
    /// Remaining deploy animation time; the unit cannot act while positive.
    pub deploy_remaining: f64,
    pub stun_remaining: f64,
}

impl Unit {
    /// A unit is in play while it has hit points left.
    #[must_use]
    pub fn is_live(&self) -> bool {
        self.hp > 0.0
    }

    /// Units still in their pre-landing delay cannot be targeted or hit.
    #[must_use]
    pub fn has_appeared(&self) -> bool {
        self.appearance_delay <= 0.0
    }

    /// Air troops are only hit by air-capable attackers and splash that allows them.
    #[must_use]
    pub fn is_air_troop(&self) -> bool {
        !self.is_building && self.is_air
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tower {
    pub id: EntityId,
    pub side: Side,
    pub kind: TowerKind,
    /// `None` for the King Tower, which sits in the centre.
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
    /// Set once the King has taken damage, or a Princess Tower on its side has fallen.
    pub activated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileSource {
    Unit(UnitType),
    Spell(CardId),
    Tower(TowerKind),
}

#[derive(Clone, Copy, Debug, PartialEq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectStyle {
    Hit,
    Slash,
    Blunt,
    Spin,
    ArrowImpact,
    CannonImpact,
    Explosion,
    Fireball,
    Arrows,
    Deployment,
    Zap,
    Death,
}

/// Purely visual feedback. Effects never affect the simulation.
#[derive(Clone, Copy, Debug, PartialEq)]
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

#[derive(Clone, Debug, PartialEq)]
pub struct SideState {
    pub elixir: f64,
    pub hand: Vec<CardId>,
    pub draw_pile: Vec<CardId>,
    pub think_in: f64,
    pub cards_played: u32,
}

/// Semantic facts emitted during one simulation step. Hosts translate these
/// into sound, animation or HUD feedback; the core never does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GameEvent {
    UnitDeployed { unit_id: EntityId, unit_type: UnitType, side: Side },
    UnitAttacked { unit_id: EntityId, unit_type: UnitType, side: Side },
    UnitAttackImpact { unit_id: EntityId, unit_type: UnitType, side: Side },
    UnitDied { unit_id: EntityId, unit_type: UnitType, side: Side },
    UnitStepped { unit_id: EntityId, unit_type: UnitType, side: Side },
    SpellCast { card_id: CardId, side: Side },
    /// A Zap-style instant spell has landed.
    SpellResolved { spell: CardId, side: Side },
    /// Fireball has exploded.
    SpellExploded { side: Side },
    /// One of the three Arrows volleys has landed (`volley_index` is 0, 1 or 2).
    ProjectileVolleyLanded { volley_index: u8 },
    ProjectileHit { target_is_unit: bool, side: Side },
    TowerAttacked { tower_id: EntityId, tower_kind: TowerKind, side: Side },
    TowerActivated { tower_id: EntityId, side: Side },
    TowerDestroyed { tower_id: EntityId, tower_kind: TowerKind, side: Side },
    MatchPhaseChanged { phase: MatchPhase },
    MatchEnded { winner: Outcome },
    CountdownStarted { seconds: u8 },
    ElixirBoostStarted { multiplier: u8 },
}

/// Human-readable history of the match (the last five entries are kept).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameLogEvent {
    BattleStarted,
    CardPlayed { side: Side, card_id: CardId },
    TowerDestroyed { side: Side, tower_kind: TowerKind },
    MatchPhaseChanged { phase: MatchPhase },
    MatchEnded { winner: Outcome, reason: MatchEndReason },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScheduledGameEvent {
    pub time: f64,
    pub event: GameEvent,
}
