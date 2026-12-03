//! Machine Work: a block capability through which a machine says how far its current operation is
//! and how long one takes, so other mods can read it without knowing that machine. AE2's crafting
//! CPU uses it to estimate a processing job, Jade to draw a progress line, a recipe viewer to show
//! a machine's real time.
//!
//! - [`MACHINE_WORK`] is the key (`machine_work:machine_work`), [`MachineWork`] its handler.
//! - Read-only and on the server: it takes no transaction and changes nothing.
//! - Machine mods answer it for their block entities with
//!   `r.block_entity_capability(&machine_work::MACHINE_WORK, &kind, …)`, as for `ENERGY`.
//! - This mod answers it for the vanilla furnace, blast furnace, smoker and brewing stand
//!   ([`vanilla`]). A mod that wants to answer for those instead registers
//!   `block_entity_capability_before_game`, which is asked first.
//! - Readers ask `level.capability(host, &machine_work::MACHINE_WORK, pos, None)`; the side is
//!   ignored by the vanilla answers.
use mod_api::*;

mod reads;
pub mod vanilla;

/// Machine progress, as a block capability: a block entity's current operation and the time one
/// takes on a given input. NeoForge has no counterpart; the vanilla fields it reads are
/// `AbstractFurnaceBlockEntity.cookingTimer`/`cookingTotalTime` and
/// `BrewingStandBlockEntity.brewTime`.
pub const MACHINE_WORK: CapabilityKey<dyn MachineWork> =
    CapabilityKey::new("machine_work:machine_work");

/// A machine's work: stateless, given the host, and read-only.
pub trait MachineWork: Send + Sync {
    /// The operation running now: ticks done, ticks it takes at the machine's present speed, and
    /// how many operations run at once. None when idle.
    fn progress(&self, host: &mut dyn ServerHost) -> Option<WorkProgress>;
    /// How many ticks one operation on `input` would take now (upgrades, tier and fuel counted)
    /// and how many run at once. None when the machine can't work on `input`.
    fn pace(&self, host: &mut dyn ServerHost, input: &ItemResource) -> Option<WorkPace>;
}

/// The operation running now ([`MachineWork::progress`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WorkProgress {
    /// Ticks done.
    pub done: u32,
    /// Ticks the whole operation takes at the present speed.
    pub total: u32,
    /// Operations running at once (a brewing stand's bottles).
    pub batch: u32,
}

impl WorkProgress {
    /// Ticks left: `total - done`, never below 0.
    pub fn remaining(&self) -> u32 {
        self.total.saturating_sub(self.done)
    }
}

/// The time one operation takes ([`MachineWork::pace`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WorkPace {
    /// Ticks one operation takes now.
    pub ticks: u32,
    /// Operations run at once.
    pub batch: u32,
}

#[derive(Default)]
struct Mod;

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        vanilla::register(r);
    }
}
