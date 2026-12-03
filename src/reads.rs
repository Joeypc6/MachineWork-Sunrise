//! The game reads the vanilla answers are built on, in one place so they can move to dedicated reads
//! if the game adds them. Today: the block entity's saved data (`BlockEntity.saveWithoutMetadata`,
//! which holds every timer the vanilla machines keep), the engine's cooking recipe lookup and the
//! brewing recipes in force.
use mod_api::serde_json::Value;
use mod_api::*;

/// The saved data of the block entity at `at`. None for an unloaded chunk, no block entity, or
/// one taken out for its own tick.
pub(crate) fn machine_data(host: &dyn Host, at: BlockSide) -> Option<Compound> {
    host.block_entity(at.level, at.pos)?.data(host)
}

/// The recipe file's `cookingtime` of the `recipe_type` recipe (`minecraft:smelting`) that cooks
/// `input` in `at`'s level, with no station speed applied. None when nothing cooks it.
pub(crate) fn cooking_time(
    host: &mut dyn ServerHost,
    at: BlockSide,
    recipe_type: &str,
    input: &ItemResource,
) -> Option<u32> {
    let recipe_type = Identifier::parse(recipe_type).ok()?;
    let input = RecipeInput::Single(input.as_stack().clone());
    at.level
        .recipe_for(host, &recipe_type, &input)
        .ok()
        .flatten()
        .map(|found| found.processing_time)
}

/// The brewing recipes in force (`minecraft:brewing`), as their files.
pub(crate) fn brewing_recipes(host: &dyn Host) -> Vec<std::sync::Arc<Value>> {
    host.recipes_of_type("minecraft:brewing")
        .iter()
        .map(|recipe| recipe.json.clone())
        .collect()
}

/// An item's id (`minecraft:nether_wart`), empty when the item has no name.
pub(crate) fn item_id(host: &dyn Host, input: &ItemResource) -> String {
    input.as_stack().item().id(host).unwrap_or_default().to_owned()
}
