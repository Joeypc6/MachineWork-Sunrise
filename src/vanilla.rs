//! The answers for vanilla machines, read from their block entities' saved data
//! ([`crate::reads`]) by the rules the game itself follows:
//!
//! - **Furnace, blast furnace, smoker** (`AbstractFurnaceBlockEntity`): progress is
//!   `cooking_time_spent` of `cooking_total_time`, one at a time, while the furnace burns with an
//!   item in its input slot. Pace is the matching recipe's `cookingtime` (`minecraft:smelting`,
//!   `minecraft:blasting` or `minecraft:smoking` for that furnace) divided by the burning fuel's
//!   speed (`speed_multiplier`) and rounded up, as the furnace works out `cookingTotalTime`; in
//!   26.3 the blast furnace and smoker are faster through their fuel's speed, not their recipes.
//!   None when no recipe of that type cooks the input.
//! - **Brewing stand** (`BrewingStandBlockEntity`): progress is `total_brew_time - BrewTime` of
//!   `total_brew_time` while `BrewTime` counts down, with the bottles in slots 0 to 2 as the batch.
//!   Pace is `ceil(400 / speed_multiplier)` for an ingredient some brewing recipe takes as its
//!   reagent; the batch is the bottles in the stand that such a recipe accepts, or 3 (the stand's
//!   bottle slots) when it holds none that do. None for an ingredient no brewing recipe takes.
//!
//! The side a machine is asked from doesn't matter. An unloaded chunk or a missing block entity
//! answers None.
use crate::reads::{brewing_recipes, cooking_time, item_id, machine_data};
use crate::{MACHINE_WORK, MachineWork, WorkPace, WorkProgress};
use mod_api::serde_json::Value;
use mod_api::*;
use std::sync::Arc;

/// The vanilla furnaces: their block entity type and the recipe type they cook.
pub const FURNACES: [(&str, &str); 3] = [
    ("minecraft:furnace", "minecraft:smelting"),
    ("minecraft:blast_furnace", "minecraft:blasting"),
    ("minecraft:smoker", "minecraft:smoking"),
];

/// The brewing stand's block entity type.
pub const BREWING_STAND: &str = "minecraft:brewing_stand";

/// A brew's ticks at speed 1 (`BrewingStandBlockEntity`'s brew time).
pub const BREW_TICKS: u32 = 400;

/// Registers the vanilla answers.
pub(crate) fn register(r: &mut dyn Registrar) {
    for (kind, recipe_type) in FURNACES {
        let key = r.block_entity_type_key(kind);
        r.block_entity_capability(&MACHINE_WORK, &key, move |_, at, _, _, offer| {
            offer.offer(|| Box::new(VanillaFurnace { at, recipe_type }) as Box<dyn MachineWork>);
        });
    }
    let key = r.block_entity_type_key(BREWING_STAND);
    r.block_entity_capability(&MACHINE_WORK, &key, |_, at, _, _, offer| {
        offer.offer(|| Box::new(VanillaBrewingStand { at }) as Box<dyn MachineWork>);
    });
}

/// A vanilla furnace's answer.
struct VanillaFurnace {
    at: BlockSide,
    recipe_type: &'static str,
}

impl MachineWork for VanillaFurnace {
    fn progress(&self, host: &mut dyn ServerHost) -> Option<WorkProgress> {
        furnace_progress(&FurnaceState::from_data(&machine_data(host, self.at)?)?)
    }
    fn pace(&self, host: &mut dyn ServerHost, input: &ItemResource) -> Option<WorkPace> {
        let state = FurnaceState::from_data(&machine_data(host, self.at)?)?;
        let time = cooking_time(host, self.at, self.recipe_type, input)?;
        Some(furnace_pace(&state, time))
    }
}

/// A vanilla brewing stand's answer.
struct VanillaBrewingStand {
    at: BlockSide,
}

impl MachineWork for VanillaBrewingStand {
    fn progress(&self, host: &mut dyn ServerHost) -> Option<WorkProgress> {
        brewing_progress(&BrewingState::from_data(&machine_data(host, self.at)?)?)
    }
    fn pace(&self, host: &mut dyn ServerHost, input: &ItemResource) -> Option<WorkPace> {
        let state = BrewingState::from_data(&machine_data(host, self.at)?)?;
        let reagent = item_id(host, input);
        brewing_pace(&state, &reagent, &brewing_recipes(host))
    }
}

/// What a furnace's saved data says about its work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FurnaceState {
    /// `cooking_time_spent`.
    pub cooking_timer: u32,
    /// `cooking_total_time`.
    pub cooking_total: u32,
    /// `lit_time_remaining`.
    pub lit_remaining: u32,
    /// `speed_multiplier`, the burning fuel's speed.
    pub speed: f32,
    /// Whether the input slot holds an item.
    pub has_input: bool,
}

impl FurnaceState {
    /// Read from a furnace's saved data; None when it isn't one.
    pub fn from_data(data: &Compound) -> Option<Self> {
        Some(Self {
            cooking_timer: int(data, "cooking_time_spent")?,
            cooking_total: int(data, "cooking_total_time")?,
            lit_remaining: int(data, "lit_time_remaining")?,
            speed: float(data, "speed_multiplier").unwrap_or(1.0),
            has_input: slots(data).any(|(slot, _)| slot == 0),
        })
    }
}

/// A furnace's operation: while it burns with an input and a total time.
pub fn furnace_progress(state: &FurnaceState) -> Option<WorkProgress> {
    (state.lit_remaining > 0 && state.has_input && state.cooking_total > 0).then_some(
        WorkProgress {
            done: state.cooking_timer.min(state.cooking_total),
            total: state.cooking_total,
            batch: 1,
        },
    )
}

/// One operation of a recipe of `cooking_time` ticks at the furnace's present fuel speed.
pub fn furnace_pace(state: &FurnaceState, cooking_time: u32) -> WorkPace {
    WorkPace {
        ticks: at_speed(cooking_time, state.speed),
        batch: 1,
    }
}

/// `time` at `speed`, rounded up, as the furnace and the brewing stand work out their totals;
/// `time` itself for no speed.
fn at_speed(time: u32, speed: f32) -> u32 {
    if speed > 0.0 {
        (time as f32 / speed).ceil() as u32
    } else {
        time
    }
}

/// A bottle in a brewing stand: its item and potion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bottle {
    /// The item (`minecraft:potion`).
    pub item: String,
    /// Its `potion_contents` potion (`minecraft:water`), if any.
    pub potion: Option<String>,
}

/// What a brewing stand's saved data says about its work.
#[derive(Clone, Debug, PartialEq)]
pub struct BrewingState {
    /// `BrewTime`: ticks left of the brew, 0 when idle.
    pub brew_time: u32,
    /// `total_brew_time`.
    pub total_brew_time: u32,
    /// `speed_multiplier`, the fuel's speed.
    pub speed: f32,
    /// Slots 0 to 2.
    pub bottles: [Option<Bottle>; 3],
}

impl BrewingState {
    /// Read from a brewing stand's saved data; None when it isn't one.
    pub fn from_data(data: &Compound) -> Option<Self> {
        let mut bottles: [Option<Bottle>; 3] = Default::default();
        for (slot, item) in slots(data) {
            if let Some(place) = bottles.get_mut(slot as usize) {
                *place = bottle(item);
            }
        }
        Some(Self {
            brew_time: int(data, "BrewTime")?,
            total_brew_time: int(data, "total_brew_time").unwrap_or(BREW_TICKS),
            speed: float(data, "speed_multiplier").unwrap_or(1.0),
            bottles,
        })
    }
    fn bottle_count(&self) -> u32 {
        self.bottles.iter().flatten().count() as u32
    }
}

/// A brewing stand's brew: while `BrewTime` counts down, all its bottles at once.
pub fn brewing_progress(state: &BrewingState) -> Option<WorkProgress> {
    (state.brew_time > 0).then(|| {
        let total = state.total_brew_time.max(state.brew_time);
        WorkProgress {
            done: total - state.brew_time,
            total,
            batch: state.bottle_count(),
        }
    })
}

/// A brew with `reagent` (an item id) as the ingredient, against the brewing recipes' files.
pub fn brewing_pace(
    state: &BrewingState,
    reagent: &str,
    recipes: &[Arc<Value>],
) -> Option<WorkPace> {
    let takes: Vec<&Value> = recipes
        .iter()
        .map(|recipe| &**recipe)
        .filter(|recipe| names(&recipe["reagent"]["item"]).any(|id| id == reagent))
        .collect();
    if takes.is_empty() {
        return None;
    }
    let accepted = state
        .bottles
        .iter()
        .flatten()
        .filter(|bottle| takes.iter().any(|recipe| accepts(&recipe["input"], bottle)))
        .count() as u32;
    Some(WorkPace {
        ticks: at_speed(BREW_TICKS, state.speed),
        batch: if accepted > 0 { accepted } else { 3 },
    })
}

/// Whether a brewing recipe's `input` takes `bottle`: its item, and its potion when it names some.
fn accepts(input: &Value, bottle: &Bottle) -> bool {
    names(&input["item"]).any(|id| id == bottle.item)
        && match input.get("potion_contents").map(|c| &c["potions"]) {
            None | Some(Value::Null) => true,
            Some(potions) => bottle
                .potion
                .as_deref()
                .is_some_and(|potion| names(potions).any(|id| id == potion)),
        }
}

/// The ids a recipe field names, as one id or a list, namespaced (`minecraft:` when bare). Tags
/// (`#…`) name no single item and are left out.
fn names(value: &Value) -> impl Iterator<Item = String> + '_ {
    let list: Vec<&Value> = match value {
        Value::Array(values) => values.iter().collect(),
        value => vec![value],
    };
    list.into_iter()
        .filter_map(Value::as_str)
        .filter(|id| !id.starts_with('#'))
        .map(namespaced)
}

fn namespaced(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

/// A saved item as a bottle: its id and its `minecraft:potion_contents` potion, which saves as
/// a compound with `potion` or as the potion id alone.
fn bottle(item: &Tag) -> Option<Bottle> {
    let id = string(item.get("id")?)?;
    let potion = item
        .get("components")
        .and_then(|components| components.get("minecraft:potion_contents"))
        .and_then(|contents| match contents {
            Tag::Compound(_) => contents.get("potion").and_then(string),
            other => string(other),
        });
    Some(Bottle {
        item: namespaced(&id),
        potion: potion.map(|potion| namespaced(&potion)),
    })
}

fn string(tag: &Tag) -> Option<String> {
    match tag {
        Tag::String(value) => Some(value.to_string_lossy()),
        _ => None,
    }
}

fn int(data: &Compound, key: &str) -> Option<u32> {
    match data.get(&key.into()) {
        Some(&Tag::Int(value)) => Some(value.max(0) as u32),
        _ => None,
    }
}

fn float(data: &Compound, key: &str) -> Option<f32> {
    match data.get(&key.into()) {
        Some(&Tag::Float(bits)) => Some(f32::from_bits(bits)),
        _ => None,
    }
}

/// The saved `Items`: each item's slot and its tag.
fn slots(data: &Compound) -> impl Iterator<Item = (u8, &Tag)> {
    let items: &[Tag] = match data.get(&"Items".into()) {
        Some(Tag::List(items)) => items,
        _ => &[],
    };
    items.iter().filter_map(|item| match item.get("Slot") {
        Some(&Tag::Byte(slot)) => Some((slot as u8, item)),
        _ => None,
    })
}

#[cfg(test)]
#[path = "vanilla_tests.rs"]
mod tests;
