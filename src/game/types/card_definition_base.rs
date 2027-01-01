use super::card_id::CardId;

/// The fields every card definition shares (`id`, `name`, `cost`, `deployTime`).
///
/// TypeScript expresses this as an interface the three card definitions extend;
/// here it is a trait they all implement.
pub trait CardDefinitionBase {
    fn id(&self) -> CardId;
    fn name(&self) -> &'static str;
    fn cost(&self) -> u32;
    fn deploy_time(&self) -> Option<f64>;
}
