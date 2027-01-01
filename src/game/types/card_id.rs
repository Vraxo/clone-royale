use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Card identifiers, spelled exactly as in the TypeScript `CardId` union
/// (`"giant"`, `"archers"`, `"mini-pekka"`, ...). Declaration order matches the
/// original union and the `CARDS` record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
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
    /// Every card id in declaration order.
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
    pub const fn as_str(self) -> &'static str {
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
    pub fn parse(value: &str) -> Option<CardId> {
        CardId::ALL.into_iter().find(|id| id.as_str() == value)
    }
}

impl fmt::Display for CardId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for CardId {
    type Err = ();

    fn from_str(value: &str) -> Result<CardId, ()> {
        CardId::parse(value).ok_or(())
    }
}
