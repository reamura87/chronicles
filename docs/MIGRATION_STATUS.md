# Migration Status

## Current baseline
- [x] Rust workspace scaffold
- [x] Stable domain ID newtypes
- [x] Shared contracts use the canonical `chronicles_time::GameDate`
- [x] Serializable canonical calendar date
- [x] Minimal engine-independent world state
- [x] Character add, lookup, removal, and basic validation
- [x] Simulation engine owns and advances WorldState
- [x] Character lifecycle commands emit simulation events
- [x] Character age is derived from birth date and current world date
- [x] Birth command validates that birth occurs on the current world date
- [x] Character life state tracks bounded health and recorded death date
- [x] Health changes and death are exposed as simulation commands/events
- [x] Bevy 3D application entry point

## Current stage
Stage 7 — Life-course Event Scheduling (foundation).

Character life data and rules live in `chronicles_core`; orchestration and
commands/events live in `chronicles_sim`. Age is derived rather than stored,
so it cannot drift from the world calendar. Newborn creation is validated
against the current world date. Older saves deserialize with an empty life-state map; call `WorldState::migrate_character_life_defaults()` immediately after loading to initialize missing records while preserving existing ones. Health is currently a bounded value (1–100),
and death is an explicit, one-time transition recorded using the world date.
The simulation remains independent of Bevy.

## Life-course design constraints carried from the Godot design

The legacy NPC design describes slow life-course events (birth, ageing, and
death) as scheduled hazard-rate processes, not as a single global birth/death
probability or a hard-coded universal lifespan. Reproduction and infant or
maternal mortality depend on era, nutrition, and health services; fertility
also depends on age, health, stress, and culture. These are design constraints,
not calibrated numeric rules. The Rust migration must preserve deterministic
outcomes through seeded/keyed randomness and must not invent rates until the
relevant data model and calibration are specified.

The current Rust CharacterLife is therefore only a persistent state
foundation. chronicles_time now provides a configurable DailyHazard geometric
waiting-time sampler and stable keyed deterministic RNG streams, so one
character's random stream does not depend on population iteration order. No
life-course probabilities are configured yet. The engine can dispatch scheduled
checks, but does not yet resolve natural mortality, illness, injury, recovery,
or fertility outcomes.
## Stage 7 — Life-course event scheduling foundation

`chronicles_sim::LifeCourseScheduler` stores explicit date-based checks for mortality, fertility, illness, and recovery. The simulation engine accepts schedule/cancel commands, emits scheduling/cancellation events, and emits due-check events when the world date reaches the scheduled date. Checks are ordered deterministically; rescheduling replaces the previous check of the same character and kind. Killing or removing a character cancels all of that character's pending checks. These are evaluation requests only: the scheduler does not decide outcomes, invent probabilities, or mutate character state. Era/person-specific rates and condition models must be supplied before automatic life-course outcomes are enabled.

## Not yet migrated
- [ ] Natural health changes, illness, injury, recovery, and aging effects
- [x] Date-based life-course scheduler, engine commands/events, deterministic due processing, and stale-event cancellation
- [ ] Per-era/per-individual mortality, fertility, illness, recovery, and lifespan configuration
- [ ] Family and relationships
- [ ] NPC behavior and needs
- [ ] Population, migration, and settlement
- [ ] Economy, jobs, culture, religion, technology, and politics
- [ ] Existing Godot ruleset schema and loader
- [ ] Existing save/world-file schema
- [ ] Procedural world generation
- [ ] Character assets and animation
- [ ] Gameplay systems

## Validation status
Tests cover age calculation, pre-birth age, legacy-save life-state backfill,
newborn date validation, initial health, health bounds, one-time death,
command handling, event emission, keyed RNG repeatability, hazard-rate
validation and waiting-time determinism, scheduler ordering/rescheduling/cancellation,
and engine-level due-event dispatch.
Run `cargo fmt --all -- --check`, `cargo check --workspace`,
`cargo test --workspace`, and `cargo clippy --workspace --all-targets`
locally before merging. Remote source edits do not establish that these
commands have passed.

## Migration rule
Do not delete or overwrite the Godot implementation until its behavior and data
contracts have been audited and the Rust replacement has parity tests.
