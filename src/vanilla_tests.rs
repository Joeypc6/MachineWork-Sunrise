use super::*;
use mod_api::serde_json::json;

fn item(slot: i8, id: &str, potion: Option<&str>) -> Tag {
    let mut item = Compound::new();
    item.insert("Slot".into(), Tag::Byte(slot));
    item.insert("id".into(), Tag::String(id.into()));
    item.insert("count".into(), Tag::Int(1));
    if let Some(potion) = potion {
        let mut contents = Compound::new();
        contents.insert("potion".into(), Tag::String(potion.into()));
        let mut components = Compound::new();
        components.insert("minecraft:potion_contents".into(), Tag::Compound(contents));
        item.insert("components".into(), Tag::Compound(components));
    }
    Tag::Compound(item)
}

fn data(ints: &[(&str, i32)], speed: f32, items: Vec<Tag>) -> Compound {
    let mut data = Compound::new();
    for (key, value) in ints {
        data.insert((*key).into(), Tag::Int(*value));
    }
    data.insert("speed_multiplier".into(), Tag::Float(speed.to_bits()));
    data.insert("Items".into(), Tag::List(items));
    data
}

/// A furnace's saved data as `AbstractFurnaceBlockEntity.saveAdditional` writes it.
fn furnace(spent: i32, total: i32, lit: i32, speed: f32, input: bool) -> Compound {
    let items = if input {
        vec![
            item(0, "minecraft:raw_iron", None),
            item(1, "minecraft:coal", None),
        ]
    } else {
        vec![item(1, "minecraft:coal", None)]
    };
    data(
        &[
            ("cooking_time_spent", spent),
            ("cooking_total_time", total),
            ("lit_time_remaining", lit),
            ("lit_total_time", 1600),
        ],
        speed,
        items,
    )
}

#[test]
fn a_furnace_mid_cook_reports_its_timer_of_its_total() {
    let state = FurnaceState::from_data(&furnace(40, 200, 900, 1.0, true)).unwrap();
    assert_eq!(
        furnace_progress(&state),
        Some(WorkProgress {
            done: 40,
            total: 200,
            batch: 1
        })
    );
    assert_eq!(furnace_progress(&state).unwrap().remaining(), 160);
}

#[test]
fn an_idle_furnace_reports_no_progress() {
    // Out of fuel, with an item still in.
    let unlit = FurnaceState::from_data(&furnace(40, 200, 0, 1.0, true)).unwrap();
    assert_eq!(furnace_progress(&unlit), None);
    // Burning, with nothing to cook.
    let empty = FurnaceState::from_data(&furnace(0, 200, 900, 1.0, false)).unwrap();
    assert_eq!(furnace_progress(&empty), None);
    // No total yet.
    let none = FurnaceState::from_data(&furnace(0, 0, 900, 1.0, true)).unwrap();
    assert_eq!(furnace_progress(&none), None);
}

#[test]
fn a_blast_furnace_halves_a_recipe_through_its_fuels_speed() {
    // Vanilla 26.3's blasting recipes take 200 ticks; coal in a blast furnace burns at speed 2.
    let state = FurnaceState::from_data(&furnace(10, 100, 700, 2.0, true)).unwrap();
    assert_eq!(
        furnace_pace(&state, 200),
        WorkPace {
            ticks: 100,
            batch: 1
        }
    );
    // Rounded up, as cookingTotalTime is.
    let state = FurnaceState::from_data(&furnace(0, 0, 0, 3.0, false)).unwrap();
    assert_eq!(furnace_pace(&state, 200).ticks, 67);
}

#[test]
fn data_that_is_not_a_machines_reads_as_none() {
    let chest = data(&[], 1.0, vec![item(0, "minecraft:stone", None)]);
    assert_eq!(FurnaceState::from_data(&chest), None);
    assert_eq!(BrewingState::from_data(&chest), None);
}

/// A brewing stand's saved data as `BrewingStandBlockEntity.saveAdditional` writes it.
fn stand(brew_time: i32, speed: f32, items: Vec<Tag>) -> BrewingState {
    BrewingState::from_data(&data(
        &[
            ("BrewTime", brew_time),
            ("total_brew_time", 400),
            ("Fuel", 10),
        ],
        speed,
        items,
    ))
    .unwrap()
}

#[test]
fn a_brewing_stand_counts_down_with_its_bottles_as_the_batch() {
    let brewing = stand(
        150,
        1.0,
        vec![
            item(0, "minecraft:potion", Some("minecraft:water")),
            item(2, "minecraft:potion", Some("minecraft:water")),
            item(3, "minecraft:nether_wart", None),
        ],
    );
    assert_eq!(
        brewing_progress(&brewing),
        Some(WorkProgress {
            done: 250,
            total: 400,
            batch: 2
        })
    );
    assert_eq!(brewing_progress(&stand(0, 1.0, Vec::new())), None);
}

fn brewing_recipes() -> Vec<Arc<Value>> {
    vec![
        Arc::new(json!({
            "type": "minecraft:brewing",
            "input": {"item": "minecraft:potion", "potion_contents": {"potions": "minecraft:water"}},
            "reagent": {"item": "minecraft:nether_wart"},
            "output": {"id": "minecraft:potion"}
        })),
        Arc::new(json!({
            "type": "minecraft:brewing",
            "input": {"item": ["minecraft:potion", "minecraft:splash_potion"]},
            "reagent": {"item": "minecraft:gunpowder"},
            "output": {"id": "minecraft:splash_potion"}
        })),
    ]
}

#[test]
fn a_brewing_stands_pace_counts_the_bottles_the_ingredient_brews() {
    let bottles = vec![
        item(0, "minecraft:potion", Some("minecraft:water")),
        item(1, "minecraft:potion", Some("minecraft:awkward")),
    ];
    let idle = stand(0, 1.0, bottles);
    let recipes = brewing_recipes();
    // Nether wart takes only water bottles.
    assert_eq!(
        brewing_pace(&idle, "minecraft:nether_wart", &recipes),
        Some(WorkPace {
            ticks: 400,
            batch: 1
        })
    );
    // Gunpowder takes any potion.
    assert_eq!(
        brewing_pace(&idle, "minecraft:gunpowder", &recipes).map(|pace| pace.batch),
        Some(2)
    );
    // Nothing brews with dirt.
    assert_eq!(brewing_pace(&idle, "minecraft:dirt", &recipes), None);
    // An empty stand can take three bottles; a faster fuel shortens the brew.
    assert_eq!(
        brewing_pace(
            &stand(0, 2.5, Vec::new()),
            "minecraft:nether_wart",
            &recipes
        ),
        Some(WorkPace {
            ticks: 160,
            batch: 3
        })
    );
}

#[test]
fn an_absent_block_entity_has_no_data() {
    let host = mod_api::testing::FakeHost::new();
    let at = BlockSide {
        level: host.level.level(),
        pos: [0, 64, 0],
        side: None,
    };
    assert_eq!(crate::reads::machine_data(&host, at), None);
}
