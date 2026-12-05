# Parity audit: Machine Work

Audited 2026-12-05. Original: none: NeoForge and the Java game have no counterpart, so the rows are the library's own documented features, and "Same" means the value equals vanilla's own field.

**Parity: 38% (6 of 16 rows are Same).**

Same 6, Differs 0, Missing 5, Engine-blocked 0, Untested 5.

Parity is the number of Same rows divided by all rows, rounded to a whole number. A row without test or in-game evidence is Untested and does not count as Same.

"Same" rows have a unit test in vanilla_tests.rs (not re-run for this audit); nothing was run in game for this audit.

| Area | Feature | Status | Notes |
|---|---|---|---|
| Capability | Block capability machine_work:machine_work (progress and pace, read-only, server side) | Untested | Defined in code; no in-game run on this audit. |
| Capability | progress(): ticks done, total ticks, operations at once; None when idle | Same | Unit tests: mid-cook furnace and idle furnace. |
| Capability | pace(input): ticks one operation takes now, with batch | Same | Unit tests: blast furnace halving, brewing bottle count. |
| Vanilla machines | Furnace | Same | Unit tests read cookingTimer and cookingTotalTime. |
| Vanilla machines | Blast furnace (speed through the fuel) | Same | Unit test. |
| Vanilla machines | Smoker | Untested | Same code path as the furnace; no test of its own. |
| Vanilla machines | Brewing stand (brewTime, bottles as the batch) | Same | Unit tests. |
| Vanilla machines | Non-machine data and absent block entities read as None | Same | Unit tests. |
| Vanilla machines | Campfire and other cooking blocks | Missing | Not covered. |
| Vanilla machines | A mod can answer first for the vanilla machines (block_entity_capability_before_game) | Untested | Documented; not tested. |
| Readers | AE2 crafting ETA reads it | Untested | AE2 and Iron Furnaces answer or read it, not re-run on 814d486. |
| Readers | Iron Furnaces answers it | Untested | Iron Furnaces builds it as an optional feature; not re-run on 814d486. |
| Readers | Jade progress lines | Missing | Jade does not read it yet. |
| Readers | Recipe viewer showing a machine's real time | Missing | No reader exists yet. |
| Build | Builds and runs on Sunrise Dev 814d486 | Missing | The manifest is still pinned to the Nightly of 2026-11-17 (2d81263); not rebased. |
| Build | Downloadable release | Missing | None published. |
