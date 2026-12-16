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
Stage 5 — Character Life Simulation (foundation).

Character life data and rules live in `chronicles_core`; orchestration and
commands/events live in `chronicles_sim`. Age is derived rather than stored,
so it cannot drift from the world calendar. Newborn creation is validated
against the current world date. Older saves deserialize with an empty life-state map; call `WorldState::migrate_character_life_defaults()` immediately after loading to initialize missing records while preserving existing ones. Health is currently a bounded value (1–100),
and death is an explicit, one-time transition recorded using the world date.
The simulation remains independent of Bevy.

## Not yet migrated
- [ ] Natural health changes, illness, injury, recovery, and aging effects
- [ ] Configurable mortality and lifespan rules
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
command handling, and event emission.
Run `cargo fmt --all -- --check`, `cargo check --workspace`,
`cargo test --workspace`, and `cargo clippy --workspace --all-targets`
locally before merging. Remote source edits do not establish that these
commands have passed.

## Migration rule
Do not delete or overwrite the Godot implementation until its behavior and data
contracts have been audited and the Rust replacement has parity tests.
