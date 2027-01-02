# AGENTS.md — The Chronicles

Persistent instructions for OpenAI Codex CLI and other AI coding agents working on **The Chronicles** (`reamura87/chronicles`).

Read [docs/PROJECT_CONTEXT.md](docs/PROJECT_CONTEXT.md) for full domain invariants and source-of-truth rules. When docs conflict with code, trust the current Rust implementation and passing CI first.

## Workspace Crate Map

| Crate | Responsibility | Boundary |
|---|---|---|
| `crates/chronicles_ids` | Stable domain ID newtypes | No Bevy, no runtime `Entity` IDs |
| `crates/chronicles_time` | Calendar, clock, deterministic seeded RNG, hazard sampler | No Bevy, no presentation |
| `crates/chronicles_contracts` | Shared simulation/client contracts | No Bevy |
| `crates/chronicles_core` | Authoritative `WorldState`, invariants, validation, queries | Strictly Bevy-free, deterministic |
| `crates/chronicles_sim` | Commands, notifications, schedulers, deterministic orchestration | Strictly Bevy-free, no `Entity` identity |
| `crates/chronicles_build` | Procedural blueprints, architecture, construction staging | Strictly Bevy-free, deterministic |
| `crates/chronicles_mind` | NPC temperament, needs, bonds, memories, conscience, dialogue judgement | Strictly Bevy-free, no networking, MSRV 1.85 |
| `crates/chronicles_motion` | Procedural pose/gait/gesture/touch solver & neural motion training | Strictly Bevy-free |
| `crates/chronicles_horse` | The horse: flesh and mesh, coats, hair, gaits with hooves held to the ground, tack, voice | Strictly Bevy-free, deterministic |
| `crates/chronicles_voice` | Optional local LLM bridge (`llama.cpp` / Qwen3) | Depends on `chronicles_mind`; never mutates world state directly |
| `crates/chronicles_speech` | Pure-Rust text-to-speech synthesis | Strictly Bevy-free |
| `game/chronicles_game` | Bevy 0.16 client: rendering, audio, input, UI, worldgen, fauna, timber | Presentation layer only; calls simulation commands |

## Permanent Project Rules

1. **100% code-generated visuals.** CI rejects any tracked image file (`png`, `jpg`, `webp`, `bmp`, `tiff`, `tga`, `svg`, `avif`, `dds`, `ktx2`, `exr`, `hdr`, `ico`, `psd`, `qoi`). Generate meshes, alpha maps, sprites, and materials in Rust/WGSL. Keep screenshots outside the repo.
2. **Simulation crates stay Bevy-free and deterministic.** Same seed + same inputs must produce the same result. Use `BTreeMap`/`BTreeSet`, seeded RNG, and `chronicles_ids` newtypes (never Bevy `Entity`) for persistent identity.
3. **AI proposes; the simulation decides.** A language model may propose dialogue, actions, plans, or names, but cannot mutate world truth directly. Every feature must remain coherent and playable with **no** local LLM or Supertonic voice server.
4. **World truth ≠ observer knowledge.** Store shared events once. Keep beliefs, memories, and observations observer-owned with provenance. Do not invent unapproved calibration constants (rates, decay, weights, budgets). Keep persistent serialization backward-compatible (`#[serde(default)]` or explicit migration). Player-specific memories belong in per-world saves (`saves/`), not hardcoded in core files.
5. **Optimize hot paths.** Zero per-frame heap allocations in Bevy UI/update loops (use `Local` caches, `set_if_neq`, stack buffers), respect LOD/culling, and keep procedural mesh generation bounded and non-empty.
6. **License compliance.** Code is `GPL-3.0-or-later`. Any added motion/dataset/audio reference must be GPL-3 compatible (see `assets/mocap/README_LICENSES.md`).

## Build, Test & CI Commands

Always run what CI checks (`.github/workflows/ci.yml`):

```bash
cargo fmt --all
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Targeted fast checks:

```bash
cargo test -p chronicles_mind
cargo test -p chronicles_game -- talk timber inventory
cargo run --release -p chronicles_motion --bin train_motion -- --epochs 20 --samples-per-act 36
```

The ordinary game has the town, felling, foraging and caves in one world. `--world` takes it for `--capture-trailer` and `--profile-gameplay` too. `--rank hamlet|village|town|large-town|city|capital` and `--climate cold|mild|mediterranean|dry|tropical` choose the place.

Debug scenarios (arguments go after `--`):

- `--debug-001` — small test village with Arthur, Selena, and Luna
- `--debug-002` — midday multi-party dialogue (Luna & Selena)
- `--debug-003` — axe felling, limbing, log dragging, splitting, plank inventory
- `--debug-004` — solo survival start (`--seed 4217` optional; F5 save / F9 load)
- `--debug-005 --era purba|klasik|pertengahan` — seeded era town preview
- `--debug-006 --era purba|klasik|pertengahan` — the same town under siege (`,` shoot, Shift+`,` burning, Ctrl+`,` bombardment on/off)
- `--debug-007` — medieval village where everybody is single; F3 calls somebody over, or in a talk makes them ready for the next step (own saves in `saves/debug-007`)
- `--debug-008` — medieval village at war: the player serves in the guard, enemies come after 14 s (own saves in `saves/debug-008`)
- `--debug-006 --burning-006 [--rain-004]` — nine houses of that town burn at once in a storm (or plain rain), to measure speed and memory

Windows notes:
- Workspace uses Rust edition `2024`, MSRV `1.85`, Windows PowerShell 5.1.
- If linking fails with `LNK1120` mentioning `.llvm.`, delete `target\debug\incremental` and rebuild.
- If `tools/graphify/bin/graphify.exe` and `graphify-out/graph.json` exist locally, prefer querying code structure with `tools/graphify/bin/graphify.exe` before broad searches, and confirm callers with plain text search before renaming/removing symbols.

## Subagent Delegation

Custom Codex subagents live in `.codex/agents/*.toml` (and matching Claude Code subagents live in `.claude/agents/*.md`):

| Agent | Role & Scope | Sandbox / Mode |
|---|---|---|
| `sim-architect` | `chronicles_ids`, `time`, `contracts`, `core`, `sim`, `build` — domain state, determinism, serde, blueprints | write |
| `npc-mind-dialogue` | `chronicles_mind`, `voice`, `speech`, `game/.../talk*` — bilingual dialogue, memory, group chat, LLM-free fallbacks | write |
| `motion-rigging` | `chronicles_motion`, `assets/mocap`, `game/.../{body,face,hair_motion,cloth,wear,stride,figure,skin,tears}*` — rigging, joint limits, smooth transitions, motion training | write |
| `bevy-world-perf` | `game/chronicles_game` rendering, worldgen (`geology`, `terrain`, `hydro`, `biome`), fauna, timber, audio, UI, inventory, debug scenarios | write |
| `code-reviewer` | Read-only audit for architecture rules, Bevy safety, determinism, perf allocations, and CI compliance | read-only |
