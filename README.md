# The Chronicles — Rust Foundation

Initial Rust + Bevy workspace scaffold for the full migration.

## Requirements
- Rust stable (edition 2024 compatible)
- Cargo
- A graphics-capable desktop environment for running the Bevy client

## Run
```bash
cargo check --workspace
cargo test --workspace
cargo run -p chronicles_game
```

## Architecture rules
- `chronicles_ids`: stable domain identifiers.
- `chronicles_contracts`: shared data exchanged between simulation and clients.
- `chronicles_core`: engine-independent simulation domain.
- `chronicles_game`: Bevy presentation/application layer.

Simulation crates must not depend on Bevy. Bevy entities are runtime representations,
never persistent identities. Rulesets and save formats must be versioned.

This is a foundation scaffold, not a completed port of the Godot game.
