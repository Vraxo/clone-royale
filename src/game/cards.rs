use crate::cards::archer::ARCHERS_CARD;
use crate::cards::arrows::ARROWS_CARD;
use crate::cards::baby_dragon::BABY_DRAGON_CARD;
use crate::cards::cannon::CANNON_CARD;
use crate::cards::fireball::FIREBALL_CARD;
use crate::cards::giant::GIANT_CARD;
use crate::cards::knight::KNIGHT_CARD;
use crate::cards::mini_pekka::MINI_PEKKA_CARD;
use crate::cards::skeleton::SKELETON_ARMY_CARD;
use crate::cards::valkyrie::VALKYRIE_CARD;
use crate::cards::zap::ZAP_CARD;

use super::types::{CardDefinition, CardId};

pub const OPENING_HAND_SIZE: usize = 4;

/// The opening hand and draw pile produced by [`deal_opening_hand`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpeningHand {
    pub hand: Vec<CardId>,
    pub draw_pile: Vec<CardId>,
}

/// Splits an 8-card deck into the opening hand and the draw pile.
#[must_use]
pub fn deal_opening_hand(deck: &[CardId]) -> OpeningHand {
    let split = OPENING_HAND_SIZE.min(deck.len());
    OpeningHand {
        hand: deck[..split].to_vec(),
        draw_pile: deck[split..].to_vec(),
    }
}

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

/// Every card definition, in `CardId` declaration order (the key order of the
/// TypeScript `CARDS` record).
pub static CARDS: [CardDefinition; 11] = [
    CardDefinition::Troop(GIANT_CARD),
    CardDefinition::Troop(ARCHERS_CARD),
    CardDefinition::Troop(MINI_PEKKA_CARD),
    CardDefinition::Troop(BABY_DRAGON_CARD),
    CardDefinition::Troop(SKELETON_ARMY_CARD),
    CardDefinition::Building(CANNON_CARD),
    CardDefinition::Spell(FIREBALL_CARD),
    CardDefinition::Spell(ARROWS_CARD),
    CardDefinition::Troop(KNIGHT_CARD),
    CardDefinition::Spell(ZAP_CARD),
    CardDefinition::Troop(VALKYRIE_CARD),
];

#[must_use]
pub fn card_by_id(id: CardId) -> &'static CardDefinition {
    &CARDS[id as usize]
}

#[cfg(test)]
mod tests {
    use super::{card_by_id, CARDS};
    use crate::game::types::{CardDefinitionBase, CardId};

    #[test]
    fn cards_are_indexed_by_their_own_id() {
        for (index, id) in CardId::ALL.into_iter().enumerate() {
            assert_eq!(CARDS[index].id(), id);
            assert_eq!(card_by_id(id).id(), id);
        }
    }
}
