use serde::{Deserialize, Serialize};

use super::card_id::CardId;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SideState {
    pub elixir: f64,
    pub hand: Vec<CardId>,
    pub draw_pile: Vec<CardId>,
    pub think_in: f64,
    pub cards_played: u32,
}
