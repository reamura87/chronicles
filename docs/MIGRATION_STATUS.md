# Migration Status

## Current baseline
- [x] Rust workspace scaffold
- [x] Stable domain ID newtypes
- [x] Initial shared contracts
- [x] Minimal engine-independent world state
- [x] Bevy 3D application entry point

## Not yet migrated
- [ ] Existing Godot ruleset schema and loader
- [ ] Existing save/world-file schema
- [ ] NPC behavior and needs
- [ ] Calendar/time simulation
- [ ] Population, family, economy, jobs
- [ ] Procedural world generation
- [ ] Character assets and animation
- [ ] Gameplay systems

## Migration rule
Do not delete or overwrite the Godot implementation until its behavior and data
contracts have been audited and the Rust replacement has parity tests.
