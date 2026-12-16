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
- [x] Bevy 3D application entry point

## Current stage
Stage 4 — World State Integration.

The simulation crates remain independent of Bevy. `chronicles_sim` owns the
world state and clock; callers interact through simulation commands and read
world state through an immutable accessor. Persistent character identity uses
`CharacterId`, never Bevy entity identifiers.

## Not yet migrated
- [ ] Existing Godot ruleset schema and loader
- [ ] Existing save/world-file schema
- [ ] NPC behavior and needs
- [ ] Age, birth, death, and health simulation
- [ ] Family and relationships
- [ ] Population, migration, and settlement
- [ ] Economy, jobs, culture, religion, technology, and politics
- [ ] Procedural world generation
- [ ] Character assets and animation
- [ ] Gameplay systems

## Validation status
Unit tests have been added for canonical date serialization, world character
validation/removal, simulation commands, event emission, and world date
advancement. Run `cargo fmt --all -- --check`, `cargo check --workspace`,
and `cargo test --workspace` locally before merging. Remote source edits do
not establish that these commands have passed.

## Migration rule
Do not delete or overwrite the Godot implementation until its behavior and data
contracts have been audited and the Rust replacement has parity tests.
