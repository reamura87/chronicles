# CLAUDE.md — The Chronicles

Entry point for Claude Code in **The Chronicles** (`reamura87/chronicles`). Machine-local Graphify rules live in `CLAUDE.local.md`.

Read [AGENTS.md](AGENTS.md) for the full crate map, debug flags, and Windows notes, and [docs/PROJECT_CONTEXT.md](docs/PROJECT_CONTEXT.md) for domain invariants.

## Five Non-Negotiable Rules

1. **100% code-generated visuals** — CI rejects any tracked image files. Never commit PNG/JPG/WebP/SVG/etc.
2. **Bevy-free deterministic simulation** — all `crates/*` stay free of Bevy, use `BTreeMap`/`BTreeSet`, seeded RNG, and `chronicles_ids` newtypes (never `Entity`).
3. **AI proposes; simulation decides** — `chronicles_voice` never mutates world state directly. Every dialogue/social feature must work without local LLM or Supertonic voice servers.
4. **World truth ≠ observer knowledge + backward-compatible saves** — preserve provenance, avoid invented calibration constants, and use `#[serde(default)]` / explicit migrations.
5. **Optimize hot paths** — avoid per-frame allocations in Bevy systems (`Local` caches, `set_if_neq`), keep queries disjoint (no `B0001`), and never emit empty meshes.

## CI Verification Commands

```bash
cargo fmt --all
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Note: This workspace uses Rust edition `2024`, MSRV `1.85`, and `GPL-3.0-or-later`.

## Project Subagents (`.claude/agents/`)

Delegate focused work to the matching subagent:

- **`sim-architect`** — core/sim/build crates, domain invariants, commands, scheduling, serde migrations, procedural blueprints.
- **`npc-mind-dialogue`** — `chronicles_mind`, `chronicles_voice`, `chronicles_speech`, `game/chronicles_game/src/talk*` (bilingual ID/EN dialogue, group chats, memory, manipulation, fallbacks).
- **`motion-rigging`** — `chronicles_motion`, `assets/mocap`, procedural rigging/body/face/cloth/hair, joint limits, smooth transitions, `train_motion`.
- **`bevy-world-perf`** — Bevy 0.16 rendering, shaders, worldgen (`geology`/`terrain`/`hydro`), fauna, timber, procedural audio, UI/HUD/inventory, LOD/culling, `--debug-001`..`--debug-005`.
- **`code-reviewer`** — read-only review of diffs for correctness, Bevy safety, determinism, performance, and CI rules.
