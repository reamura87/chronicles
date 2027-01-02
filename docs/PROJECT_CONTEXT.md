# Project Context — The Chronicles Rust Foundation

The [procedural face rig](FACE.md) uses CC0 head and eye data converted to Rust at the owner's request. See the source list, regeneration instructions and portrait controls there.

**Permanent project rule: all game visuals come from code.** No imported or embedded artwork, image files, traced reference pixels or precomputed image payloads. Generate meshes, sprites, alpha and material maps algorithmically. Reference pictures guide style only. Keep screenshots outside the repository.

> Persistent handoff document for maintainers and AI coding sessions.
> Keep this file aligned with the code, CI, migration status, and the legacy design.
> When a decision changes, update this document in the same pull request.

## 1. Project identity

- **Project:** The Chronicles
- **Repository:** `reamura87/chronicles` (formerly `the-chronicles-rust-foundation`)
- **Legacy/source project:** `reamura87/the-chronicles`
- **Legacy NPC design:** `design/vision/NPC_SYSTEM.md`
- **Primary purpose:** a copy of the real world as a game: residents who decide for themselves, on a planet that follows the laws of nature, where things can happen that no developer wrote. [Vision and roadmap](VISION.md) holds the owner's goals.
- **Origin:** the Rust workspace began as a migration of the simulation from the legacy Godot implementation, with a deterministic, engine-independent domain core and a Bevy client.
- **Current status:** version 0.05, in active development. Most of the vision is not built yet.

The Rust foundation should preserve the design intent of the legacy project while replacing implicit coupling with explicit domain contracts, stable identifiers, validated commands, serializable state, and deterministic orchestration.

## 2. Source-of-truth hierarchy

When information conflicts, use this order:

1. Current Rust implementation and passing CI for what is actually implemented.
2. Explicit project-owner decisions recorded in accepted project documentation.
3. Legacy design documents for intended behavior and constraints.
4. Proposed formulas and examples in legacy documents only as design ideas, never as calibrated runtime rules.
5. New implementation proposals, which must be clearly identified and reviewed before they become rules.

Do not describe a proposed feature as implemented merely because it appears in `NPC_SYSTEM.md`.
Do not treat a successful source edit, commit, open PR, or merge as proof that CI passed. Check the relevant GitHub Actions run.

## 3. Architecture

The workspace currently contains these crates:

| Crate | Responsibility | Boundary |
|---|---|---|
| `chronicles_ids` | Stable domain ID newtypes | No runtime entity identity |
| `chronicles_time` | Calendar, simulation clock, deterministic RNG, hazard sampler | No game presentation |
| `chronicles_contracts` | Shared contracts for simulation and clients | No Bevy dependency |
| `chronicles_core` | Serializable domain state, invariants, validation, domain queries | Must remain engine-independent and Bevy-free |
| `chronicles_sim` | Commands, notifications, deterministic orchestration, schedulers | Must not use Bevy Entity as persistent identity |
| `chronicles_game` | Bevy application, presentation, preview and input | May depend on simulation and Bevy |
| `chronicles_mind` | NPC souls: temperament, needs, bonds, memory, conscience, family lore, work, politics and typed dialogue judgement | Bevy-free, no networking, MSRV 1.85 |
| `chronicles_voice` | Optional local language-model voice for typed dialogue and the `talk` terminal harness | Depends on `chronicles_mind`; never changes state itself; talks only to a model server on the player's machine |

### Dependency and identity rules

- The core and simulation domain must not depend on Bevy.
- Bevy entities are transient presentation/runtime objects, never persistent character, village, event, or memory IDs.
- Use stable newtypes from `chronicles_ids` for domain identity.
- Store authoritative state in `WorldState`, not in UI components.
- Keep simulation commands and emitted notifications explicit.
- Keep presentation state (selection, camera, UI state) separate from world truth.
- Prefer deterministic ordered collections and stable query ordering where practical.
- Keep serialization backward-compatible when adding persistent fields: use an explicit migration or a carefully justified `#[serde(default)]`.
- New event kinds and domain enums should be closed and deliberate. Do not silently accept arbitrary unknown strings as domain categories. Things made in play (materials, inventions, plans) are not new categories but data: describe them by properties the simulation can compute with, so that they need no entry in a list.

## 4. Simulation principles

These are project-wide invariants:

1. **World truth and observer knowledge are separate.** A shared fact is stored once; each character's beliefs and memories are observer-specific.
2. **Characters act on what they believe, not on omniscient world truth.** Misunderstandings, incomplete information, and conflicting interpretations must remain possible.
3. **No automatic consequences without explicit rules.** Recording a fact, memory, belief, condition, need, or relationship must not silently mutate unrelated systems.
4. **No invented calibration.** Do not introduce unapproved probabilities, learning rates, decay constants, half-lives, thresholds, weights, retention budgets, demographic rates, or recovery coefficients.
5. **Determinism matters.** Any future stochastic process must use seeded/keyed deterministic randomness and stable inputs.
6. **Explainability matters.** Domain transitions should be explicit and inspectable through commands, events, records, and tests.
7. **AI may propose anything; the laws of the world decide.** A language model may propose text, actions, plans, inventions and names. A proposal changes nothing until the simulation has checked it like any other action (ability, knowledge, materials, place, time) and worked out its result. Accepted proposals are saved, so that loading never asks the model again. The simulation must remain coherent and usable without an AI model. See [how the unforeseen becomes possible](VISION.md#how-the-unforeseen-becomes-possible).
8. **Preserve provenance.** Information should retain how it was acquired and, where applicable, from whom or from which shared event.
9. **Do not duplicate facts.** Observer records should point to shared event IDs rather than copying the world event.
10. **Do not silently destroy history.** Removal and cleanup policies must distinguish observer-owned data from shared historical facts.

## 5. Current implemented foundations

The following is a summary, not a substitute for the code or `docs/MIGRATION_STATUS.md`.

### World and characters

- Stable character and village IDs.
- Serializable `WorldState`.
- Character creation, lookup, removal, birth, health, and death records.
- Character age derived from birth date and world date.
- Persistent physical health conditions with explicit severity updates and resolution.
- Food, water, and sleep satisfaction state with explicit updates only.
- Persistent settlement records and aggregate population counts.
- Explicit character-to-village assignment.

### Life-course scheduling

- Date-based scheduling and cancellation for mortality, fertility, illness, and recovery checks.
- Deterministic ordering and due-check notifications.
- Scheduler entries request evaluation; they do not decide outcomes.
- No global lifespan, fertility, illness, recovery, or mortality rates are configured.

### Kinship and social relationships

- Directed parentage edges for biological, adoptive, and foster relationships.
- Cycle and biological chronology validation.
- Sparse directed observer-to-target social relationship records.
- Reverse relationships are not created automatically.
- Relationship values are stored explicitly; no automatic event weighting or decay is active.

### Shared facts and observer-specific knowledge

- Shared world event ledger with stable `EventId` values and deduplication.
- Observer-specific event memory references with witnessed, heard-from, or inferred provenance.
- Optional subjective valence and interpretation for event memories.
- Explicit memory consolidation records that reference an observer's existing event memories or earlier consolidation records.
- Consolidation graph expansion, reverse lookup, and descriptive graph statistics.
- Source memories remain intact; no automatic summary generation, salience calculation, decay, or retention policy is active.

### Belief ledger — Stage 18

The Stage 18 branch introduces an explicit observer-owned belief ledger:

- Stable `BeliefId` values, observer-local records, and typed proposition categories.
- Typed proposition subjects and entity references for characters, events, and villages.
- A small typed object-value vocabulary: entity, text, integer, and boolean.
- Explicit polarity, optional magnitude, optional time, and causal event references.
- Provenance: witnessed, heard from a character, or inferred.
- Caller-supplied normalized confidence in `[0, 1]`; it is stored only, not recalculated.
- Explicit open/closed thread status.
- Validation for references, provenance, chronology, confidence, empty predicates/text, and duplicate causal references.
- Idempotent identical writes; conflicting reuse of an observer-local ID is rejected.
- Read/query operations and explicit thread-status transitions.
- Simulation commands and notifications.

The belief ledger does **not** establish whether a proposition is true. It does not perform perception, evidence weighting, Bayesian updates, rumor propagation, automatic belief revision, appraisal, salience, emotional response, or decision-making. Those are future systems.

### Perception records — Stage 19

The core now stores explicit observer-owned observation records:

- Stable observer-local `ObservationId` values and observer partitions.
- Optional typed subject references to characters, events, or villages.
- Caller-authored neutral descriptions and a descriptive sensory channel (visual, auditory, tactile, olfactory, or other).
- Acquisition source recorded as direct or reported by a named character.
- Observation date, validated against the current world date when initialized.
- Validation for observer, subject, source, non-empty description and ID, chronology, and self-report rejection.
- Idempotent identical writes, conflicting-ID rejection, stable queries, and observer-isolated cleanup.
- Simulation command and notification integration, with backward-compatible defaulted serialization.

An observation is a record of a signal attributed to an observer, not proof that
the described thing happened. The core does not simulate sensory range,
occlusion, attention, fatigue, crowding, or detection. It does not automatically
create event memories or beliefs, interpret intent, weight evidence, resolve
contradictions, or update appraisal and affect. The sensory channel and
description are explicit inputs from a perception provider.

### Explicit observation evidence

A caller can cite an existing observation for an existing event memory or
belief held by the same observer. A citation records relevance only. It never
changes confidence, provenance, annotations, thread status or world facts.
Direct signals and named reports remain distinct even when an inferred
belief cites both. The caller decides which observations are relevant.

An observation about an event or cited for its memory must fall on or after
the event date. A citation for belief acquisition must fall on or before the
learned date. Same-day links are valid. Memory citations follow the event ID
through edits to subjective annotations. Later evidence follows the explicit review policy below.

The observer's ordered set deduplicates retries. Only a new link emits
`EvidenceLinked`. Use `evidence_for` and `evidence_targets` for stable lookup
in either direction. Removing an observer drops their links. Older saves
default to an empty evidence map.

### Explicit belief revision

Stage 20 introduces a proposed review policy for PR review. The caller
interprets one observation and supplies a direction and normalized confidence.
No source outranks another automatically. A report can challenge a direct
signal and vice versa. The core never derives contradiction from free text.
A reversal negates only the current polarity of the same proposition. A
different subject, predicate, object or time needs a separate belief.

- Reinforce and weaken require strictly higher and lower confidence respectively.
  Reverse assigns the supplied confidence to the opposite polarity.
- A review requires an open thread and the observer's own signal, recorded
  on or after acquisition and no later than review. Review dates cannot
  decrease or exceed an initialized world date. Equal dates use version order.
- One observation can contribute once per belief, across acquisition and
  revision combined. Acquisition citations and revision history stay separate.
- The expected version equals the number of accepted reviews. Exact replays
  return false even after closure. Conflicting or skipped versions fail.
  Only a new review emits `BeliefRevised` with the resulting version.
- `belief` retains the acquisition claim. Use `belief_position` for current
  polarity and confidence, `belief_position_on` for the end of a known day,
  and `revision_history` or `revision_observations` for the audit trail.
  Removing an observer clears their history. Old saves start with no reviews.

Automatic source ranking, likelihoods, contradiction detection, trust changes,
and gameplay triggers remain deferred pending explicit design decisions.

### Stage 21 — Visual perception in the settlement preview

The scene provider supplies a horizontal integer position for each resident,
opaque line segments and an explicit radius and attention limit. Simulation
uses no Bevy types, random draws or floating point distance comparisons.
A closed segment blocks sight on contact, including endpoints. Living
subjects inside the inclusive radius compete for attention in distance order,
with stable character ID ties. The observer is excluded. This is a planar
omnidirectional test without facing, height, lighting or fatigue models.

`VisualScene::inspect` returns diagnostic reasons without mutations. Only
`ScanVision` commits direct visual observations for attended subjects.
One sample ID identifies a set of sightings for one observer. Reusing it
adds newly visible subjects, skips identical sightings and rejects conflicting
records before writing any part of that observer's scan. Use a fresh key for
a new date. No belief, interpretation, memory or world event is inferred.

The original Stage 21 preview shares one position definition with the renderer at ten
integer units per scene unit. Tab changes the inspected resident. V toggles
2.5 and 4.0 scene units, F toggles one or two attention slots, and B toggles
a screen between Sena and Aru. These are demonstration settings only.
The HUD lists all candidates for debugging, including unseen characters.
The preview samples at startup and on control changes, deferring writes
while paused. A key per calendar day suppresses repeated sightings within
that day. Camera movement, selection and idle frames never add observations.
The screen uses its center line for sight checks. The landmark is scenery.

### Stage 22 — Walking and encounters

Spatial state now belongs to WorldState. Old saves default to no positions.
An initial placement cannot overwrite a different position. Assign a route
of nonzero axis-aligned legs, with explicit positive integer distance per tick.
A tick stops at the next waypoint. Repeating routes wrap to the first target.
Identical active routes preserve progress. A replacement starts at the current
committed position and cancellation leaves the character there. Death stops
motion, and removal clears spatial state. Save data includes the route cursor.

Each successful advance completes calendar processing and then walks residents
in character ID order. The preview issues SampleEncounters after each tick,
including every intermediate tick at higher speeds. Each directed contact
produces a visual record on entry. Continued visibility across days stays one
contact. Re-entry after a lost contact can add a record on a later tick.
Same-tick repeats share an ID. The contact set is session-local. A fresh
session starts a new detection pass. The explicit ScanVision command remains
available for callers supplying their own scenes.

Aru, Sena and Luma follow authored routes at three integer units per tick in
the preview. Their routes stay clear of the optional sight screen. The screen
does not implement physical collision. Rendering interpolates toward the next
step. The HUD and visual scans read committed positions. Space freezes both
movement and interpolation. No pathfinding, autonomous goal selection,
continuous collision detection or skeletal animation is included.

### Stage 23 — Need-driven visits

The preview explicitly supplies known facilities and attainable satisfaction
levels to SeekNeeds. The proposed selection policy considers only sites that
can improve the resident's current level. Lower satisfaction ranks first,
then shorter Manhattan distance, need kind, coordinates and higher target.
Order of input sites does not affect selection. This is a deterministic
preview rule pending calibration of the legacy urgency model.

A visit suspends the ordinary walking cursor. Movement follows X then Z,
applies the requested improvement only after arrival on an active tick,
and retraces the detour before resuming the original route. A resident
already at a site receives service on the next active tick. Independent
improvements are never overwritten with a lower level. The simulation emits
NeedVisitStarted, BiologicalNeedLevelChanged when applicable, and
NeedVisitCompleted at service. A new route or death cancels the detour.
World saves preserve both phases and older spatial records default to no visit.

Aru starts hungry, Sena thirsty and Luma tired. Each demo resident knows
an orange fruit stall, blue water basin and purple bed on their side of the
screen. Tab selects a resident. H, J and K set food, water and sleep
satisfaction to zero respectively while running. Planning runs initially
and after every active tick. Further deficits wait for the return leg.
The endpoints 0 and 100 are demonstration inputs only. Stage 24 adds finite servings to these facilities. No time decay, utility
curves, resource production, health consequences or pathfinding are added.

### Stage 24 — Finite servings and personal inventory

Food and water use integer servings. Stock is keyed by ground position and
resource kind. Each character has an independent bag. Missing stock is empty,
including in older saves. Sleep continues to work without consumables. The
preview explicitly supplies two servings at each food or water facility.
R tops these stores up to two while running. Empty displays lose their fruit
or water. The HUD shows the selected bag, local stocks and shortages.

Planning filters depleted options and treats a matching carried serving as a
zero-distance choice. The known site supplies the target satisfaction.
A detour does not reserve stock. On arrival a living resident with an unmet
need uses one serving only if available. Same-tick arrivals resolve in stable
character ID order. VisitOutcome distinguishes use, depletion and visits
requiring no serving. A failed arrival leaves satisfaction unchanged. The
regular return leg still runs. After all arrivals, preview residents may
collect one spare if none is carried and stock remains. This policy and
the two-serving fixture are specific to the demo.

ResourceOrder supports explicit restocking, collection, deposit and consumption.
The next sequence starts at one for each world. An immediate identical retry
is silent. Stale, conflicting or skipped sequences fail without changes.
Arrival service is part of the visit transition, separate from explicit
orders. Transfers require a living character at the exact position and
validate both balances before writing. A carried serving must improve its
matching need. Death freezes a bag. Explicit character removal clears it.
Saves preserve positions, quantities, bags and the last accepted order.

No passive production, weight limits, trade, ownership permission model,
spoilage, resource regeneration or automatic need decay is included.

### Preview verification after Stage 24

PR #24 merged at 42412de. The window and the headless control tests share
PreviewControls. Regression checks cover the pause accumulator, speed changes,
Tab selection, HUD refresh, camera movement and zoom limits. The Linux preview
workflow runs the Bevy binary in Xvfb, reads the HUD before and after key
events, and compares the scene while paused. See the bevy-preview artifact
for captures and logs. A virtual display check does not establish native
Windows performance or direct player control. Stage 25 later added player meal decisions.

### Stage 25 — Local food market and player meal choices

The Bevy client opens on market day. Aru (student) starts hungry with eight
coins. M buys one serving for three coins. C consumes it separately. Tab
inspects a resident and P transfers meal control. Other residents retain
their own decision loop. Existing visits complete even if control changes.
Space pauses transactions. H is still a demo deficit, not a passive timer.
Use `cargo run -p chronicles_game -- --patrol` for the Stage 24 fixture.

Sena (farmer) knows the eastern garden and uses its harvest before paying.
Luma (vendor) lists three portions from her bag and keeps one. The western
display reflects the listing. R replenishes public facilities and the demo
garden, never paid inventory. The price, starting cash, roles, initial
quantities and local delivery radius are preview inputs only.

ResourceOrder handles one-time wallet creation, reserving inventory and
purchasing. Matching quotes, living participants within the market's
Manhattan radius, funds, stock and overflow are checked before mutation.
Accepted orders settle in sequence order. Identical immediate retries are
silent. Each sale persists one record with sequence, date, parties and price.
Old saves default to empty wallets, stalls and purchases. Character removal
clears personal state and listings but preserves sale history.

SimulationEngine accepts an explicit offer and known harvest from the caller.
No global market search, passive decay, travel to a merchant, automated wages,
production, household sharing, inheritance or UI save/load is implied.
Control is limited to food decisions. Movement remains autonomous.

### Stage 26 — Time and activity costs

SimulationEngine::advance_with_needs accepts an explicit NeedPolicy. Ordinary
advance() remains cost-free. Elapsed costs apply to all living residents
with initialized records, including stationary residents. A change of ground
position adds walking costs once per tick, including the last step of a route.
Costs saturate at zero. The engine applies changes in character ID order,
then food, water and sleep order through existing validated commands. A
paused clock emits no changes. Arrivals resolve after costs. There is no
damage, mortality, inferred sickness or hidden fractional state.

Market day is an accelerated fixture with 120 ticks per day (60 real seconds
at 1x). Each tick costs one point of each satisfaction level. Walking costs
one additional water point. The automatic planning thresholds are food 40,
water 25 and sleep 15, inclusive. These values are demo inputs, not calibrated
rules for any era. The HUD shows simulated time and low levels. An actor may
finish a pending visit before responding. The player controls food decisions,
while water and sleep planning continue. H/J/K are optional test shortcuts.
Initial scripted deficits remain. The patrol fixture retains four ticks per
day and manual needs.

Regression coverage includes pause, completed steps, idle and dead actors,
floor suppression, date rollover, arrival event order and one full demo day
at 1x/2x/4x without forced deficit keys. Saving and restoring the running
session, scenario configuration and clock is a separate milestone.

### Stage 27 — Versioned preview sessions

F5 replaces the current scenario's quicksave. F9 restores it, even after a
restart. Market day uses `saves/market.json`, patrol uses `saves/patrol.json`
relative to the working directory. Run from the same directory each time.
These keys take priority over gameplay and time advancement for that frame.
The HUD reports the saved or restored tick, or a failure.

The chronicles-preview-v1 envelope includes an accidental-corruption checksum
and a 64 MiB limit. This is local trusted data, not authentication. A same-
directory temporary file is synced and renamed over the slot. The current
session is replaced only after decoding and validating the candidate, including
scenario, clock, roster and control IDs. Older world-only JSON remains domain
data, not a full session. No automatic overwrite on exit or autosave.

The checkpoint stores WorldState, the simulation clock, deterministic RNG,
pending life-course checks and current sight contacts. Camera, vision settings,
player and inspection IDs, speed and fractional tick are restored separately.
Bevy entities, ephemeral messages and old event notifications are not replayed.
Scenario rules and static scene geometry belong to the versioned application.
Tests compare uninterrupted and restored state through midnight during a
water trip and exercise paused sessions, failed writes, rejected loads, RNG
and scheduled checks. The virtual desktop test saves after a purchase, eats,
loads and eats the restored serving without another purchase.

### Stage 28 — Player destinations and arrival actions

In market day, Tab inspects and P takes control. Right-click the ground to
walk to a point on the 24 by 24 preview plane. G walks to the west counter
to buy one portion at the quoted price. I visits the nearest stocked water
source and O visits the nearest bed. U drinks carried water. X cancels and
holds position. L resumes patrol and automatic need planning. A yellow ring
marks the destination. M remains a local delivery order and C eats a portion.
Manual movement suspends autonomous visits for the controlled resident only.
Changing control releases the previous resident to their patrol and ordinary
NPC policy. An NPC can still purchase independently if hungry.

Movement uses validated X then Z legs and the existing per-tick costs.
There is no obstacle navigation or collision avoidance. The market uses
the displayed counter as the arrival point and the existing local trading
area to validate both parties. No funds or inventory are reserved. Arrival
submits at most one purchase and rechecks seller, price, funds and stock.
Facilities use an on-site need visit on the next tick, subject to depletion.
Water may also supply a spare after competing visits have resolved.
No travel action changes the patrol-only fixture.

Session v2 includes the manual intent and quoted price. A v1 session with
no trip resumes in automatic mode. Restoring a v2 trip validates scenario,
destination and route before replacing live state. Tests cover cancellation,
transfer, paused and fast-forward input, service, legacy loading and resuming
a purchase mid-route. The desktop smoke test exercises right-click, stop,
walking to the market and returning to automatic movement.

### Stage 29 — One directly controlled resident

The default client starts as Aru. WASD moves the resident, the camera follows,
Q/Z changes zoom, and Tab only inspects. P does not transfer control. No click
destination, automatic patrol or remote purchase is accepted in this mode.
Near the western stall, a water source or a bed, E interacts. C eats a meal.
F5/F9 use saves/player.json (chronicles-player-v1). The old Stage 28 test
scene is available with --market-preview and keeps its own saves/market.json.
The --patrol test scene remains separate. These fixtures are not the design
for switching player identity during a campaign.

Terrain clearance is supplied by the scenario in grid coordinates. The
simulation checks each unit step, world boundary, static landmark, stalls,
water sources and beds. Diagonal movement checks both sides of a corner.
The motor uses real time and the simulation samples walking costs once per
active tick. Pending costs and fractional motion survive a checkpoint.
NPCs retain earlier routes. Dynamic body collisions, NPC pathfinding,
succession and achievement eligibility are outside this stage.

### Stage 30 — Player identity and achievement eligibility

In the default scenario, Tab inspects only. While running, P previews a
change to the inspected character. Enter confirms, Esc cancels. Changing
selection, pausing, moving or acting cancels the request. No pending request
is restored. A living player's voluntary switch disables achievements for
that save lineage, even after switching back or inheriting. Loading an older
checkpoint restores its own history. There is no account-wide lock.

After death the same controls offer continuation. A living descendant
through any recorded parentage link takes priority, including descendants
through deceased children. Without a living descendant another living
resident may be chosen. An obstructed target must reach walkable ground.
Control changes in the same world. Balances, inventory and needs stay with
their owners. The prior living character resumes autonomous movement.

Player v2 stores the active and inspected character IDs, last transition
and eligibility flag in saves/player.json. Player v1 loads as Aru with
eligibility intact. Legacy preview modes are separate. The three-resident
fixture has no family links by default. Death and kinship are injected
in tests. This stage implements eligibility, not achievement awards,
procedural genealogy, time skips or a full estate system.

### Stage 31 — Procedural residents and temporary perspective

The preview uses keyed appearance v1, the scenario seed and stable character
IDs. Body frame, height, colouring, hair, jaw and clothes vary. Biological
parentage supplies skin, iris, hair pigment and jaw through the existing
graph. Names, roles and spawn points are still authored. Profiles regenerate
on load from the same seed, IDs and graph. Changing the algorithm in future
requires a compatibility plan for old saves. The palette and cuts are
demonstration clothes, without a cultural wardrobe or inventory editor.

Seven articulated mesh pieces form each adult. The default direct-control
view is orthographic isometric. Q/Z zoom, WASD remains world-aligned.
Hold T for a perspective view behind the player. Hold I to see the face
of the Tab-inspected resident. Hold left Shift with I for a full-body view.
Arrow keys orbit while held. Release to
return to isometric. These temporary views do not change NPC perception,
player identity or checkpoint format. The camera boom avoids the tall demo landmark only.
Legacy previews keep the original camera for click-to-ground tests.

### Stage 31.1 — Surface detail and leg IK

The same ten-piece model is used for world, shoulder and inspection views.
All residents share a generated sRGB albedo atlas and linear G roughness /
B metallic atlas. Skin, hair, linen, brocade, leather, brass, wool and glass
have distinct responses. Mesh UVs and vertex gradients preserve the profile
colours. Rings are rounded, with extra seams, finger shapes and boot lacing.

Hold left Shift + I for full-length inspection. Hold G there to preview the
walk in place, or tap period to advance by 1/24 cycle. Release inspection
to restore the actual pose. The inspection layer excludes foreground props. This can be used while the world is paused.

A two-link solver computes hip, knee and ankle transforms in the local
sagittal plane. Feet have separate transforms. Planted targets compensate
forward motion at full stride. Feet lift in swing and the pelvis lowers for
reach. Presentation smoothing never changes committed positions or saves.
The separate waist mesh uses a corrective shape driven by knee motion.
Flat floor only. Stage 32 should sample terrain height and slope per foot.
No general hand IK, cloth physics or facial animation. Expressions remain
a later portrait task following the Godot NPCPortraitGenerator reference.

### Stage 31.2 — Character studio and camera tracking

F2 pauses direct play for 16 sliders. Drag or use arrows, Tab to inspect, H for body, Home to clear this override, F5/F9 for the slot. Save v3 carries visual overrides by ID. Identity, control and succession are unchanged. Founder features use keyed lineage and region inputs (demo groups until world generation supplies birth data). Parametric facial layers share a surface and the material atlas derives tangent normals from procedural height. The chase target and actor use the same displayed step. Verify the studio, legacy saves and movement at multiple frame intervals before merging. Terrain and real birthplace assignment remain open.

### Stage 31.3 — Portrait refinement

Portrait inspection uses a neutral background and a camera-relative bounce light. The world camera restores the normal clear colour and disables that light. The keyed appearance, save format and IK remain unchanged. The eyelid folds follow the eye controls. Two layers of tapered hair and a continuous fabric yoke replace the old fringe and angular trim. Check all five hairstyles at slider endpoints and inspect the three residents in the Linux preview. Crowd performance and animation driven by emotional state are still open.

### Stage 31.4 — Character motion and skin

A visual-only clock per actor drives staggered blinks, breathing, head turns and secondary motion of the outer locks. Eyes and locks have their own mesh, with the scalp attached to the skull. Eye geometry changes only when the eyelid level changes. The waist, leg IK, camera target, world seed and save v3 stay independent. Pausing holds the motion clock. Studio mode presents the slider baseline. Hold B in the studio or portrait lens to inspect eyelid closure and release to return. Skin uses seeded cheek pigmentation, warmth and fine roughness. Automatic emotional acting and dense-crowd performance remain unverified.

### Stage 32 — Seeded terrain and environment

Direct play now uses one bounded 80 m valley anchored to the preview seed. Hold F3 to survey the valley. Follow the east-west track east across the dry river crossing. The lake lies northwest. Load 5 × 5 chunks around the active player with 16 × 16 one-metre cells per chunk. Shared integer borders and the same triangle split drive presentation, camera clearance and ankle offsets. The town and service points stay level. A shared WalkArea includes wet cells, steep cells, solid props and furniture. Constrained walking is opt-in for the engine. The legacy previews keep their plane and original rules.

Keep terrain v1 deterministic for existing v3 slots. R toggles a dry tile of paving. Save only the edited coordinates and rebuild affected chunks. The material is cosmetic. Earthworks, a seed selector, permanent birth-region data and a wrapping global atlas remain future work. The Godot references are scenes/world/WorldGen.gd and WorldEnvironment.gd.

### Stage 32.6 — Code-only flora

Supersedes the Stage 32.5 image-based canopy. The Godot reference is autoload/pixel_art/pa_flora.gd. Oak, pine, banyan, birch, ancient tree fern and willow use biome-weighted selection and seeded architecture. A Rust rasterizer generates 24 leaf sprays with transparent gaps in memory from the world seed. No source image is decoded. Terrain clumps and wildflowers are vertex geometry. Reuse one generated atlas and retain 3 × 3 near and 5 × 5 total chunk windows. Tree anchors and saves are unchanged. CI rejects tracked image extensions. Capture previews outside the repo. Use --flora-preview for oak, pine and birch and --flora-preview --wet for banyan, tree fern and willow. Both use the same growth functions as world chunks without touching saves.

### Stage 32.4 — Finite water

Direct play owns a closed 81 × 81 water grid. Integer litres move to lower surface heads in two passes per world tick. A metre-square sample holds one litre per millimetre. Branches share the donor budget. Evaporation moves water to a finite atmospheric reserve. Showers redistribute that reserve to basins and cuts. Default evaporation is 1 mm per 16 ticks, desert 1 mm per 2 ticks. The final 12 of 96 ticks or 3 of 960 ticks are eligible for rain, respectively. These are demonstration rates. Use --desert for the dry scenario and --water-preview for a separate cut-channel slot. F4 shows targeted and total surface water. G marks a plot. Each plot absorbs up to six litres per tick, stores up to 120 litres and loses moisture to evaporation. Its flag changes from amber to green. Remove a dry plot with G. Bank vertices are editable, original submerged beds remain protected.

The save contains litres, vapor, climate and clock. Legacy saves initialize once from seed. The renderer interpolates height, normals and moving streaks over the visible chunk window. Deep cells change route obstacles. No crop consumption, drinking supply integration, regional weather generator or groundwater yet. Next: transparent foliage and performance profiling.

### Stage 32.3 — Earthworks

F4 toggles earthworks. Arrow keys aim at a vertex two metres from the rounded player position. E cuts, R fills. Each action moves 0.25 m³ in a shared soil reserve inferred from the sparse signed height offsets, up to ±3 m at each interior vertex. Market, wet cells and perimeter are protected. Dry cuts do not generate water. Flow is deferred to 32.4.

Direct saves omit unchanged land. The edited surface feeds chunk normals, object placement, root and foot heights, shoulder camera and the shared WalkArea. Rebuild collision on each accepted edit, refresh only affected mesh chunks including neighbouring normals. Keep the original seed for source IDs. Test negative chunk corners, movement, routing, save and restore. The grove smoke test exercises digging, filling and reload.

### Stage 32.2 — Stone tools and wall frames

Direct play uses 5 for a handle (one wood), 6 for a stone axe (one handle and one stone), 7 for a wall frame (two wood and one stone, requires a reusable axe). Owning an axe halves tree time to 0.6 s. The world defaults to StoneTools for old saves and the demo. Handwork only allows handles. A full technology tree and placement remain future work. At the market use 8 for wood or 9 for stone at one coin per unit when both parties are inside the stall and the seller has gathered stock. No automatic restocking. Products belong to the crafter and count against harvested inputs during save validation. The grove smoke test checks rejection, crafting and a process restart.

### Stage 32.1 — Finite trees and stone

Each tree and boulder is identified by seed, integer coordinates and source type, independently of Bevy entities. Approach within 1.6 m, stop and hold E. The initial balance is 1.2 s for three wood and 0.9 s for two stone. Release to cancel. E at town services still uses a single tap. The nearest source indicator uses WASD directions. No axe is required at this stage. The optional --harvest-preview starts in the west grove and uses saves/grove/player.json. The window test chops a tree, breaks a rock, restarts the process and checks both balances.

WorldState owns a per-character material balance and a shared set of depleted sites. The v3 checkpoint defaults to an empty ledger for earlier saves. Loading validates catalog membership and rebuilds collision before accepting a player on a cleared cell. The client invalidates affected chunk batches only. Crafting, tool costs, regrowth and material trading are future work. Keep these activities optional for town residents.

### Stage 32.7 — Ground materials and market art

The direct-play landscape uses three runtime terrain atlases shared across chunks. F6 toggles the HUD, F3 shows the wider valley and Shift+I shows the inspected resident. Visual changes leave terrain heights, world IDs and save data intact.

### Stage 32.8 — Regional vegetation

The local valley samples 16 climate regions, with existing bank, ridge, grass and grove habitats retained for local variation. F7/F8 cycle a temporary vegetation and soil preview. Left Shift+F8 restores automatic regions. This selection never enters a save. The botanical changes preserve the resource grid, water simulation, structures and routes.

### Stage 32.9 — Expanded watershed and continuous crowns

The playable bounds are now ±128 metres. The saved 81 × 81 water grid covers only the original valley. Procedural regional water is rendered and blocks travel outside the valley without joining its closed water budget. Climate sampling uses the immutable relief. F10 cycles scenic camera locations, Esc or movement returns to the player. Keep the established taiga pine and spruce silhouette. Broadleaf crowns use a single closed, seed-deformed surface per tree.

Ctrl+F10 toggles the outdoor debug camera in direct play. It moves the rendering focus for terrain, buildings, water and atmosphere. Player coordinates, the floating origin and the observer's travel history remain tied to the simulation. A rapid horizontal flight follows the mountain grid with a small patch of detailed terrain surrounded by the stitched vista. Releasing the controls restores the configured detail.

M, / and the Peta button open the player's travel map during ordinary play. In debug flight they instead open the full atlas of the active seed. Its north-up relief uses the same projection as World Creation. The atlas caches one background and one marker layer. Zooming keeps the point under the cursor fixed. A left click on a marker resolves the chosen town's generated centre on a worker. Right clicks bypass markers. Only rendering uses the detached origin after a distant jump. Esc closes the atlas or cancels a pending jump, then a second Esc returns the camera to the player.

### Stage 32.10 — Weathering and vegetation detail

Regional relief is weathered once during generation. Keep the original valley hydrology and pre-erosion resource IDs stable. One continuous crown supports individual folded leaves at close range. Keep pine and spruce whorls. The animated foliage material uses an in-memory WGSL vertex shader in breeze.rs. No external scene or shader asset is required.

### Stage 32.11 — Open tree crowns and woodland lighting

Broadleaf crowns now use open branching shoots at both detail levels, superseding the closed surface from stages 32.9–32.10. Keep their wood and foliage aligned through the same seeded fork coordinates. Preserve pine and spruce whorls. Root shading can cross chunk boundaries and must refresh on harvest. The rock and water maps are generated in memory. F10 includes a fifth scenic view at the river bend.

The shared terrain atlas is 1024 × 1536 with five generated finishes and one neutral swatch. Bark uses cylindrical UVs around the trunk. Roots follow the editable ground. Ferns and small bank stones are decorative.

### Stage 32.12 — Leaf detail and river margins

The foliage atlas is generated at 640 × 1600. Use the shared UV helpers for sprigs, crowns and folded leaves. The riverbank uses a stable reference level for sediment and plants. The visible waterline follows interpolated simulation depth and uses additional triangles only at wet/dry boundaries.

### Stage 32.13 — Weathered stones and curved grasses

The landscape detail module generates indexed stones and herbs inside each terrain batch. Use the patch helpers when mixing indexed shapes with ordinary triangles. Grass roots sample the editable surface, and stone resolution scales with physical size. The ground atlas adds seamless grass fibres and mineral grain. These are visual changes only.

### Stage 32.14 — Wind, falling leaves and water reflections

Keep the Rust and WGSL wind functions in `breeze.rs` in sync. Landscape and foliage vertex alpha encode stiffness, with 1 for fixed geometry. The shader restores opaque vertex alpha after bending. Detached foliage belongs to each nearby tree and uses the procedural foliage atlas.

The water shader in `water_view/light.rs` reflects a procedural sky and directional lighting. The landscape supplies rock bounds to `water_view/wakes.rs`. Use one flow vector per stone across cell boundaries and sample displaced shallows for foam height. Waves and flow around stones are render effects and must leave the water budget intact.

### Stage 33 — NPC souls and typed dialogue

Requested by the project owner on 21 December 2026. Only NPC systems were added: no UI, environment or time changes. The game does not run these systems yet.

`chronicles_mind` simulates a society one day at a time with `Society::tick_day`. Each NPC has the following:

- A HEXACO-style temperament.
- Values, needs and moods.
- Directed bonds: affection, two-sided trust, respect, fear, resentment, attraction, obligation, sincerity and habits.
- Memories that keep their source (seen, told by someone, rumour).
- A household with money and food.
- A lineage with ancestors, legends and feuds.
- A culture and faith whose taboos and courtesy rules shape judgement.

A household works for wages or food, sells its surplus, buys what it lacks and borrows when short. NPCs court, marry and have children; no romance is allowed with minors.

Grievances never trigger instant revenge. `conscience.rs` moves each grievance through these stages: noticing, questioning (is it true, was I wronged first, did they mean it), brooding, then a choice that fits the person. Rumours must reach a certainty threshold before an NPC acts on them.

`politics.rs` covers offices, decrees, popularity, schemes, recruitment, exposure and planted stories. A player can hold any rank, including ruler.

All ten real-world eras are supported, from Paleolithic to Modern. Each era sets which technologies NPCs know (`era.rs`), and naming anything from a later era confuses them.

**Dialogue.** Dialogue (`dialogue/`) is free text in English or Indonesian. `analyze` reads the speech register, rudeness, speech acts, topics, mentions, claims, denials and anachronisms. `judge` scores the line against this NPC's expectations. The checks cover:

- Rank and the register a speaker of that rank is expected to use.
- Face threats and taboos.
- Repetition and flattery.
- Sincerity.
- A daily cap and a familiarity ceiling on affection from talk.
- Patience.

Spamming one line therefore stops paying off: repeated compliments and apologies wear thin.

**Ruleset.** `rules.rs` holds `SoulRules` (v1 here, v2 since Stage 33.5), which contains every tunable number. These are a *proposed calibration* requested by the owner, not values from the legacy design. The ruleset is versioned and saved with each society, so any change to it must bump the version.

**AI is not the authority.** `Conversation::prepare` builds a dossier and the moment. An optional voice may then return a `Reading` (acts, register, sincerity, hostility) and a phrased reply. `Reading::from_voice` sanitizes and clamps the reading, and `Conversation::commit` alone changes state. Without a voice, deterministic fallback replies keep the dialogue usable.

**Situation.** `dialogue/situation.rs` gives each person a reason for what they are doing now (young children, an empty larder, money, hunger, grief, faith, their trade) and what holds them back from switching. A question about their activity ("kenapa kamu mengurus rumah", "apakah kamu tidak menenun?") gets that reason. A request, suggestion or order to do something becomes a `Proposal`. They weigh it against their objection, their regard for the player and the player's authority. If they agree, `Effect::Doing` changes what they are doing. An order from someone without standing is defied. A trade that is not theirs is turned down ("Aku bukan petani"). Speaking up to a superior in Indonesian switches "aku" to "hamba" before the industrial era and to "saya" after it.

**Voice crate: local only.** The game is GPL-3.0 and open source, so the voice uses no cloud API. `chronicles_voice` talks over plain HTTP to a model server on the player's machine:

- Ollama (`/api/chat` with a JSON-schema `format` and `think: false`);
- any OpenAI-compatible server (`/v1/chat/completions` with `response_format`), such as llama.cpp `llama-server`, LM Studio, KoboldCpp, Jan or vLLM.

It finds a server on the usual local ports, loads the model before the first line, and reads answers leniently. Requests that a server rejects are retried in a simpler form. The HTTP client is `ureq` (MIT or Apache-2.0) without TLS. No model weights ship with the game. The default model is `qwen3:4b-instruct-2507-q4_K_M` (Qwen3-4B-Instruct-2507, Apache-2.0), which fits a 6 GB GPU. Players may choose any model, but documentation should recommend only models under OSI-approved licences such as Apache-2.0 or MIT. Calls run on a background thread, so a caller never blocks a frame.

| Variable | Purpose |
|---|---|
| `CHRONICLES_LLM_URL` | Server address; unset starts the game's own model in `tools/llm` (Stage 51), or without it tries ports 11434, 9931, 8080, 1234 and 5001 on 127.0.0.1 |
| `CHRONICLES_LLM_API` | `ollama` or `openai`; unset detects it |
| `CHRONICLES_LLM_MODEL` | Model name; unset uses the default on Ollama, or the model the server serves |
| `CHRONICLES_LLM_TIMEOUT_SECS` | Longest wait for one reply |
| `CHRONICLES_LLM_TEMPERATURE` | Sampling temperature |
| `CHRONICLES_LLM_CONTEXT` | Context window requested from Ollama |
| `CHRONICLES_LLM_MAX_TOKENS` | Longest answer |

The whole workspace keeps MSRV 1.85.

**Harness.** Run `setup.ps1` once (Stage 33.5; Ollama with `qwen3:4b-instruct-2507-q4_K_M` also works), then try `cargo run -p chronicles_voice --bin talk -- --era medieval --lang id`. `/cuaca <cerah|hujan|badai|siklon|banjir|kemarau>` changes the weather. Add `--offline` to run without the voice, or `--debug` to show the judgement.

**Performance.** With `chronicles_mind` at opt-level 3, one simulated day costs about 0.5 ms for 100 people and 15 ms for 1,000. Bond upkeep is spread across the week, so there is no weekly spike.

Still open: wiring societies into the Bevy game and the `WorldState` event ledger, and calibrating `SoulRules` against play.

### Stage 33.5 — NPC personality, weather reactions and the bundled local voice

Requested by the project owner on 21 December 2026: install the local model inside the project folder only (nothing on drive C, not even AppData), develop the NPC personality structure, and make NPCs react to rain, drought, flood and cyclone wind. Only `chronicles_mind`, `chronicles_voice` and `tools/llm` changed.

**Personality (`personality.rs`).** Each person gets a `Psyche`, formed once from their temperament with a keyed draw, so a seed always gives the same person. Old saves gain one in `Society::after_load`. A psyche holds:

- The 24 HEXACO facets (four per factor), drawn around their factor.
- A coping style (act, seek others, pray, endure, avoid) and a fallback for when it fails.
- An attachment style (secure, anxious, avoidant, fearful).
- Where they place control: themselves, the powers, or fate (or what their faith calls it).
- Dreads learned from disasters, which grow with harm and slowly fade, and a count of the disasters they lived through.
- Up to five self-defining moments (loss, survival, kindness, love, joy).

**Weather (`nature.rs`).** The host reports the weather with `Society::weather(Conditions)` whenever it changes: sky, season pattern (monsoon, cyclone, drought), rain, wind in m/s, flood depth in metres, drought level and lightning. Without a report nothing changes, so existing societies behave as before. Severity for each hazard (storm, flood, drought, lightning, cold) follows public reference scales held in `NatureRules`:

- Wind: the lower bounds of Beaufort 6, 8, 10 and 12 (10.8, 17.2, 24.5 and 32.7 m/s, WMO).
- Flood: 0.15 m can knock an adult down and 0.6 m can carry a car away (US National Weather Service).
- Drought: 15 days without rain is an absolute drought (UK Met Office). The 30-day drought and 60-day famine marks are proposals.

People re-decide at once when danger rises. They shelter, prepare, flee to high ground, rescue neighbours, watch the storm, pray, fetch water, repair homes or stay with family, and children stay in. Fear depends on fearfulness, dread, and composure from age and experience. At the end of the day:

- Homes take damage; sturdier eras and preparation reduce it.
- Crops are lost, and people caught outside may be hurt or die.
- Rescues become deeds that the household witnesses.
- The ruler sends relief from the treasury or loses legitimacy and is blamed.

Each person makes sense of it by coping style and blame. A great disaster becomes a family legend and a moment in survivors' lives, and elders compare new ones to it. `Event::Disaster` announces a disaster once, when it strikes, and again when it ends.

**Dialogue.** `situation` adds danger, flight, help, damage and drought as reasons. A proposal to go out in a storm is refused. An urgent "get inside" is taken as concern, not rudeness, and fear makes sheltering and fleeing easier to agree to. Fallback replies talk about the weather by hazard, fear, trade, blame, dread and remembered disasters. The voice brief adds the psyche sketch, the life story, the weather with its length and remembered disasters, the name the person prays to, and the exact form of address.

`SoulRules` is now version 2. Its new `nature` and `personality` numbers are owner-requested proposals, apart from the reference scales above.

**Bundled local voice.** `tools/llm/setup.ps1` downloads llama.cpp b13559 (MIT, Vulkan build) and `Qwen3-4B-Instruct-2507-Q4_K_M.gguf` (Apache-2.0, 2.5 GB) into `tools/llm`. Each file is checked against a pinned SHA-256, and nothing is written outside the project folder. When no model server is running, `chronicles_voice` starts `tools/llm/bin/*/llama-server` itself:

- on 127.0.0.1:9931 with `--offline`;
- on the discrete GPU picked from `--list-devices`;
- with the driver's shader cache in `tools/llm/cache` (`__GL_SHADER_DISK_CACHE_PATH`) and the log in `tools/llm/logs`;
- with no console window, and stopped again when the voice is dropped.

`tools/llm/README.md` covers the settings, Linux and macOS, and licences.

Measured on an RTX 3050 6 GB laptop GPU while another game shared it: prompts ran at 400–650 tokens/s and generation at 7–17 tokens/s, so a reply took 10–20 s. The first reply of a session waits about 8 s for the warm-up.

The Bevy game hosts a `Society` since Stage 33.6.

### Stage 33.6 — The village minds in the game

Owner request: connect `chronicles_mind` to the Bevy game, so the residents react to the game's own weather (the F12 monsoon, cyclone and drought patterns, cyclone wind and flood depth).

**Village.** In the player scenario (`direct::Control`), `folk.rs` holds a `Folk` resource. It contains a `Society` of 40 people, generated from `profile::SEED` (Medieval, RiverCurrent, Indonesian). The era, culture and size are owner-tunable proposals at the top of the file. Five days are lived before play. Three adults whose sex and age best fit the residents take the names Aru, Sena and Luma:

- Aru and Luma share the west bed, so they come from one household;
- Sena comes from another household.

**Ticks.** Each fixed tick, after the watershed step, the village hears the weather over the two homes. A new day is lived when the weather clock (`hydro::Water::clock`) reaches a multiple of `MARKET_DAY_TICKS`, so a mind day is a weather day. The weather report is taken from the same fixed-tick sources as the watershed:

| `Conditions` field | Game source |
|---|---|
| sky | `weather::Front::kind` between the homes (F11 previews are ignored) |
| season | the front's `Pattern` |
| rain | the kind's rain level |
| wind | the `vortex` speed at the homes, in 0.5 m/s steps |
| flood | `hydro::Water::depth` at the homes, in cm |
| lightning | a thunderstorm |

Conditions are reported only when they change.

**Residents.** The player's resident is never moved by the village. For the other two:

- **Shelter or Prepare:** they walk to their own bed.
- **Any choice under a roof while danger is at or above `shelter_danger`:** they also go home. The hamlet has no hall, shrine or workshop. Those who chose to watch or to help stay out.
- **Flee:** they walk to the driest, highest open site on their own side.
- **While in cover:** `needs::plan` lets them use their bag and their own bed, but not the well or the stall.
- **When the mind lets them go:** they walk to the nearest waypoint of the patrol they gave up and go on round it.

The inspect line shows what the inspected resident's mind is doing. A `Village` line shows the weather as the village feels it, and how many adults are in cover.

**Mind changes found through the game.** The game reports every half second, so danger creeps up in small steps. `Nature::braced` remembers the danger people last took cover from:

- they re-decide whenever the danger rises 0.05 above it;
- the fear felt scales with the new part of the danger, so a creeping cyclone frightens no more than a sudden one;
- when the danger falls below half of `shelter_danger` and no warning remains, an all-clear sends those in cover out again: to repairs after a damaging storm or flood, otherwise to work or home life.

**Saves.** `save::Session` has an optional `folk` field (player format only). Loading checks that each resident has a distinct mind. A player save from before this stage meets a freshly generated village.

**Measured.** The cyclone arc over the hamlet rises from rain through a gale to 50 m/s and back within one weather day. Four days of monsoon raise water at the homes to 0.16 m, and a cyclone raises it to 0.40 m.

### Stage 33.1 — Scenery reflections and local river flow

`water_view/mirror.rs` reserves render layer 2 for streamed scenery. The reflected camera renders before the player camera. Use the `MainCamera` filter for player camera queries in the landscape game. The target scales with the window up to 800 pixels on the longer axis. Only terrain and vegetation mesh instances are eligible. Exclude water and UI to avoid feedback. The reflection uses a local horizontal plane with regional clipping, so it approximates water at different elevations in the same view.

`water_view/wakes.rs` evaluates velocity around each immersed rock section. Keep the spatial lookup radius consistent with the velocity cutoff. The local pressure response deforms shallow triangles, and foam follows the combined field over those triangles. Stone positions come from streamed geometry and must never affect saved simulation state through camera movement.

### Stage 33.2 — Daylight, nature sounds and footfalls

`daylight::Day` derives fractional time from the engine tick, ticks per day and the saved tick accumulator. Use it for cues that must respect pause, speed and restore. The sky dome follows only the perspective player camera. The water shader tints reflected radiance from the directional lights.

`soundscape` runs a single Bevy audio source. The game thread publishes target levels and the controlled character's contact through atomics. The decoder synthesizes stereo frames at 24 kHz in real time. Keep synthesis independent of simulation speed to avoid pitch changes. `figure::Pose::landing` follows the displayed gait at phases 0 and 0.5. `landscape::underfoot` shares material selection with rendered terrain. The audio controls are session preferences outside the simulation save.

### Stage 33.3 — Local weather preview

`weather::forecast` reads climate and a seeded regional field sampled in 30-tick intervals. Manual F11 previews are local overrides. Camera movement, shader wetness, snow cover and F11 overrides never write to hydrology or NPC state.

`weather/particles.rs` builds a single translucent mesh near the view. `daylight` handles optical effects, `breeze` shades damp or snowy terrain and vegetation, `water_view/light.rs` generates rain impacts in world space, and `soundscape` synthesizes rain and delayed thunder. No weather textures or sound files are loaded.

### Stage 33.4 — Watershed and storm damage

`weather::Front` samples the saved water clock once per simulation tick. The camera and `hydro/watershed.rs` use the same front. Prevailing winds sample elevation differences and upwind barriers in `biome::exposure`. F12 selects monsoon, cyclone, drought or automatic weather and Shift+F12 restores automatic scheduling. Both the forced mode and its start tick are saved. Snow remains a surface effect.

Water is measured in litres over one-square-metre cells. The balance includes surface water, plots, soil retention, delayed recharge and any legacy vapour. Net exchange accounts for rain, springs, evaporation, drainage and the sea boundary. Older 81 × 81 basins expand on restore. `Earth` stores millimetres of natural sediment separately from quarter-metre player edits. A resident caught by rising water can wade out. Navigation blocks entry at 180 mm depth.

The foehn effect uses the same upwind barrier for temperature, humidity and drying. The watershed caches extra evaporation opportunities per sixteen ticks for each cell. `biome::wind_gain` interpolates that exposure for sound, rain, leaves and surface drying. Plant meshes bake it into the bending response at the root. The trunk and crown share their generated height and root position, including for young trees.

The moving vortex drives the vegetation and reflected-scene shaders, rain, leaves, wind audio and persistent tree stress. `vegetation/windfall.rs` uses the original resource IDs and a sorted damage list. It derives storm resistance from the generated tree, stores the direction at failure and rotates the wood and crown around the root over 3.4 ticks. The harvest site and collider stay at the root. All gameplay calculations are independent of streamed mesh lifetimes.

### Stage 33.7 — Circumnavigation, climate and forest succession

The executable chooses one immutable terrain seed at startup. `--seed N` accepts an unsigned decimal integer. The default retains the original player slot. Non-default seeds use `player-N.json`. Cached geography, tree anchors and the ocean cycle share that seed. The existing cast keeps its own identity seed. Stage 33.8 replaces the original 256 m loop.

A live player day uses 7,200 fixed steps at 0.5 s each. The calendar, daylight, daily village update and metabolism use that period. On load, the clock migrates old 120-tick player days while preserving calendar phase. Natural runoff normally samples every 60 ticks, with faster routing for earthworks and storms. F12 explicitly accelerates forced weather. F11 only affects presentation.

`climate.rs` combines seasonal migration of the convergence belt, Hadley, Ferrel and polar circulation, an upwind rain shadow and opposite longitudinal responses to warm and cold ENSO phases. A seeded multi-year curve approximates the oscillation. The latitudes, event rates, intensity and track equations are gameplay parameters. The model draws on NOAA's descriptions of [ENSO](https://www.climate.gov/enso), [the ITCZ](https://oceanservice.noaa.gov/facts/doldrums.html), [subtropical high pressure](https://oceanservice.noaa.gov/facts/horse-latitudes.html) and [tropical cyclone formation](https://www.aoml.noaa.gov/hrd/tcfaq/A15.html?print=yes). Automatic genesis checks sea surface temperature, humidity, shear and latitude. The manual demonstration still requires ocean and latitude but bypasses other thresholds. Run `--climate-report` to sample phases and storm counts without advancing a save.

`ecology.rs` samples the watershed six times per game day. Each 8 m cell tracks moisture history and updates habitat in discrete bands. The persisted growth list tracks harvested and toppled trees by site. Growth depends on local climate, soil, surface water and species habitat. The harvest ledger accounts for earlier yields when a recovered site becomes harvestable again.

### Stage 33.8 — Planetary travel and seed dispersal

`planet.rs` keeps signed decimetres in the simulation and save. It subtracts a moving integer origin before projecting to local Bevy positions. The 5 × 5 active tiles use 16 m sides. Longitude repeats after 40,075,264 m and latitude reaches ±90° at 10,001,920 m from the equator. This cylindrical projection preserves east–west game distance at every latitude. It uses fictional seeded geography and a common world clock. The equatorial scale approximates [Earth's circumference](https://pwg.gsfc.nasa.gov/stargaze/Srotfram1.htm).

Seeded worlds use the same continental shelf, island arcs, folded mountain belts, temperature and rainfall fields for the atlas and playable terrain. Latitude, maritime exposure and elevation shape large regions. The original river valley retains its editable soil and drainage, with its outlet facing the sea and uplands connecting to the continental interior. Only the classic test seed keeps a compressed tour of climate zones. The weather uses geographic latitude and a seasonal ocean anomaly. Ocean crossings display a generated skiff. Sailing physics and long-distance NPC routes remain future work.

Since Stage 53 new worlds take their continents, climates and towns from `planet/plates.rs`; older seeds keep the fields above. `country.rs` lays out each town and its land when somebody comes near. These towns have no simulated residents yet.

World Creation shows a north-up 2:1 world map. Its relief, biome colours and starting marker use the atlas projection and the seed resolved with the selected settlement rank and climate. The marker sits at the starting plaza. The temperature is the climate mean there. The small preview skips city placement and discards outdated drafts. Click the map or press `/` for the atlas with cities. Only **Acak** rerolls the seed.

During play `/` opens the player's travel map. Click the map to cycle through the surrounding 128 m, the local 512 m and the world. The red marker follows the simulated character. The journal records surface visits in 8 m cells and draws the immediate surroundings. In conversation, ask a resident **Tunjukkan peta** or **Show me your map**. Gold marks show places in that resident's routine and surface journeys. Visiting them replaces the marks with observed terrain. The save stores each traveller's observations and sources by character ID. New games and old saves without a journal start with the current location. The complete creation map never populates the journal.

A resident's sale sheet combines their occupation, existing career grade and recorded travel. Farmers know waterways and farmland, foragers know timber, builders know stone and workshops, scholars know landmarks, and homemakers know houses and water supplies. On generated continents each merchant, trader or driver has a seeded choice of possible markets. Career grades expand that choice. A planned destination gives no knowledge to sell.

In daylight a free trader compares the neighbouring settlements and a career-limited set of same-continent destinations. The merchant estimates resale margins on both legs per unit of straight-line distance, then tries the best road first. If it is closed the merchant tries another. A town with no food has priority when the other end has a surplus. The road starts at the resident's actual position. The simulation advances that character along successive waypoints, pauses in dangerous weather and at night, and waits at each end until the next day. Local obstacles can force a detour. Distant travel uses world time and sampled relief. Near the player the team moves at walking pace. The horse and cart rigs are created only within visual range, starting in the Bronze Age. They do not enter the player's stable.

Caravan freight uses the eight existing market wares and the same lots as bazaar stalls. The town ledger in `chronicles_sim::caravan::commerce` stores the markets touched by the settlement's trade and one manifest per travelling CharacterId. Stock is loaded into the merchant's real inventory through Supply. Personal belongings are excluded. Trade moves goods and coins between the two residents. Deliver removes the remaining cargo at the receiving gate and accounts for the raw inputs of exported goods in the harvest ledger. An interrupted journey leaves the goods with the carrier. Older saves start without freight until the next load.

Market size, climate and a seeded local speciality set normal stocks and demand. A town's price in whole coins follows the existing ware price multiplied by demand divided by availability, with one market basket added on both sides. Stock changes through work, consumption, stall transfers and cargo. Each wagon takes up to three different goods, each capped by the largest existing stall lot for that good. It draws only on surplus above the origin's demand. Each successive unit must still cover its cost at the projected receiving price. An even exchange is viable only up to outstanding demand. Goods still on the road reduce projected demand while leaving actual availability unchanged. A returning merchant cannot immediately take back the cargo just delivered. In the caravan panel, purchases use the origin's price and sales use the destination's bid after incoming stock, capped at the asking price. A displayed quote is checked again before the simulation transfers one item. Talk pauses movement. Closing the panel keeps the conversation open.

In a generated town, Folk passes a finite food supply and the local meal price into the daily Society schedule. Families sell the existing harvest surplus and buy only available portions. Fractional food carries across days. For NPCs cultivating physical beds, only the actual inventory gain on reaping can transfer. Grain, beans and cabbage feed the household first, while harvested flax goes to the town store. A farmer with beds does not also earn the abstract harvest. The player's own crop stays in the player's inventory. The player's own purchases and travellers' activities stay separate from local shifts. Completed jobs and home upkeep consume materials. Gathering depends on the biome and is capped by standing trees and remaining boulders in the starting settlement. These sites bound production capacity. Only physical gathering removes a specific site. Smiths need the wood and stone specified by the existing recipes. Stall keepers draw from the depot at restock, and a player sale is credited only on transfer out of the keeper's bag.

A household shortfall limits each resident's food satisfaction to the share eaten. Treasury relief provides purchasing power in towns with finite supplies. An adult at the existing food threshold can walk to an affordable neighbouring market during daylight. A separate saved journey keeps the walker out of ordinary work and merchant map sales. The household pays for a meal at the gate after a fresh check of stock and price. A walker without an affordable route can seek ripe fruit within the regular gathering radius, sharing the player's harvest depletion and regrowth. Food searches use the usual staggered hourly departure checks.

Each NPC's daily nutrition records the missing fraction of a ration, counting purchased meals and foraged fruit once. Beyond the existing household storage horizon (`STORE_DAYS`, eight whole rations), deficits produce non-contagious malnutrition. It can coexist with an infection. Wasting, incapacity, mortality and recovery use the existing body rules. Eating enough for a day reduces the accumulated deficit by one ration and allows gradual recovery.

The daily market close counts consecutive days of household shortfall during local scarcity. After `STORE_DAYS` such days, a household with an available adult can move once along a surveyed trade road. The player's household stays under player control. Destination markets must have cheaper food, sufficient stock for the family after other incoming households, and no local shortage. Spare meals and then distance break price ties. Named residents wait for one another on the road, travel at the slowest member's pace in safe daylight and retain their journeys across saves. Offscreen dependants share the household economy without additional actors. The last arrival commits the new village and routine anchors. Households in transit skip work and home rations. Settled households share one food balance per receiving market and contribute their own work there. Routes between the gate and the new neighbourhood are computed upon arrival and reused.

Only connected markets settle at the daily boundary. Outside the starting town, the game caches an aggregate work schedule using town size, the era's job distribution, the world seed and the atlas biome. The cache is rebuilt after loading. A delayed shipment has no effect on stock until it arrives. Consumption can empty stores while a road is blocked, even after a save and reload. The caravan counter labels the destination's shortage or empty reserve. Older depots keep their stock and start with zero fractional food.

Each trader's saved log records the current leg and the last completed outbound path to each market. Arriving at the destination gate unlocks a route. Enter opens the usual conversation beside a caravan, and an offer identifies a first trip in progress. Buying a sheet copies completed paths to the buyer, so a later detour cannot change a map already sold.

Choose **Lihat tawaran peta** or ask **Beli peta** or **Buy map** for a quote. After the speaker finishes, the priced buy button and **Batal** become available. Typed confirmation uses **Setuju beli peta** or **Confirm map purchase**. The price follows the market meal for local knowledge or a scribe's wage for a sheet with intercity routes. The game rechecks identity, life, range, available funds and new information before submitting a resource payment. The player's journal stores the purchased information by source. Offers expire on changing the speaker or topic. Between regional and world views, each purchased route has its own page with the destination, direction, distance and source. The chart follows the purchased track. Older receipts without a track retain a labelled estimate over sampled relief with water crossings in blue. It cannot steer a character or expose unexplored terrain.

Run `chronicles_game --seed 4217 --export-atlas <path.png>` to export the complete atlas outside the repository. Pass the same `--climate` and `--rank` as in World Creation when overriding the seed defaults. The atlas samples regional relief and omits local edits. The terrain mesh continues into nested mountain grids out to 16,384 m. Entering a distant mountain's region replaces the coarse grid with detailed ground sampled at the same coordinates. The previous terrain formula is retained only to recognize harvested tree IDs in older saves. Distant geography can differ when loading those saves.

Dry uplands support cave mouths. Press `.` to show the bearing and distance to a nearby entrance. Approach the low end of the ramp at normal walking speed. A second sheet of floor and ceiling triangles forms branches under the walkable hillside, using the same global decimetre position, local origin, daylight and game clock. The save records which level the player occupies. The regional generator supplies the locations and kinds of veins. Three left-click pick strikes extract one item. The harvest ledger stores one receipt per exhausted deposit and the owner of its iron, copper, gold, silver, coal or quartz. Inventory and depletion use these same receipts. In solo mode, craft a pick with `0` and open the inventory with `J`.

Each vein renders as one pile of a single mineral or a cluster of quartz crystals. Landed blows remove successive layers. Partial damage follows the current quarry session and only exhaustion persists in the save. Dripstone follows the floor and ceiling triangles. Stalagmites and joined columns grow along passage edges, with shorter stalactites above the walking route. These calcite formations are scenery. To preview mining with a temporary pick, use `--debug-004 --seed 4217 --fresh --cave-004 --ore-004` or replace `--ore-004` with `--deep-004 --crystal-004` for deep quartz. The preview pick is excluded from saves.

### Mountain terrain and climate

The planet generator places composite cones, shield volcanoes, calderas and steep ridges before routing drainage. Erosion fans, subsidiary ridges, folds, scree and glacial troughs break up the silhouette. Folded beds and rocky shelves fade out at river banks. A switchback path is cut into each mountain flank. Its centreline controls the grade, exposed soil, stones and exclusion of vegetation. Altitude, exposure, moisture, slope and temperature govern the transition from trees through heath to snow and ice. The latitude-dependent upwind profile drives precipitation, runoff, drying, gusts and vegetation. Windward air is cooler and wetter. On descent, Föhn winds warm and dry the leeward slopes.

The highlands use the saved water clock. Each vent has a deterministic phase within a 365-day game cycle. A vent emits for one sixth of a game day. The late cooling phase leaves basalt and a temporary burn scar. Three bounded downhill traces start at the rim and stop at closed basins. The same paths drive the visual flow, plant and harvest exclusions, and wildlife avoidance. Ash follows the regional prevailing wind and settles downwind. Active foreground tiles refresh at watershed steps. The GPU animates lava, the plume, ejecta and local ash on a cached mesh per visible eruption.

Cold, moist cirques feed valley ice. A weighted sample of seasonal temperature and moisture over the last month controls accumulation and ablation six times per game day. Ice follows the valley axis, with faster motion in the middle than at the sides. Surface height, fractures, snow cover, soil and runoff respond to these samples. These are bounded game models. They reconstruct a site without a persistent per-vertex history or offline fluid solver. Meltwater enters the regional runoff model, never the resident water ledger directly. Wild goats use the goat rig and avoid people.

Run `cargo run -p chronicles_game -- --debug-004 --seed 4217 --fresh --highlands-004` to start beside a highland cave with autosave disabled. Add `--mouth-004` to enter the ramp or `--cave-004 --deep-004 --crystal-004` to inspect the deep workings. To visit a generated mountain, add one of `--strato-004`, `--shield-004`, `--caldera-004`, `--peak-004`, `--trail-004` or `--snow-004`. These switches search the seeded terrain. An unsuccessful search falls back to a cave. Only `--capture-004` with this highland preview fixes the lighting at 11:00 and frames the landscape automatically.

Use `--range-004` to start at a mountain pass. Combine it with `--trail-004` for the ground-level view during capture. Where two adjacent folded peaks meet, both regions sample the same winding divide with subsidiary summits, a lower saddle and side valleys. The pass path uses the same grading and habitat exclusions as the climbing paths. The divide stays clear of the original glacial basins, volcanic vents and coastal shelf.

Use `--eruption-004` for an active composite cone, optionally combined with `--shield-004` or `--caldera-004`. Use `--lava-004` for a view beside a flowing channel. The selected vent starts partway through the eruption. Compare `--glacier-004` and `--thaw-004` on the same seed to see the same valley at the initial epoch and with a local summer offset. These debug switches require `--debug-004 --highlands-004`. Press `F6` outdoors for the landform, elevation, temperature, wind exposure, trail, ice and local eruption conditions.

On dry highland ground, freeze-thaw debris collects below exposed cliffs. The terrain atlas has separate snow and scree swatches with matching albedo, normals, roughness and cavity maps. Settled snow raises the shared watershed and walking surface. Accumulation depends on climate, shelter and trail compaction. In solo survival deep powder slows travel and limits running. Steps use the material at the feet. The last twelve snow footprints are local visual data. Fresh snowfall gradually fills the oldest impressions first, even after the ground is fully covered. Leaving snow or rebasing clears them. Caves shelter the player from falling precipitation. F6 reports the local depth. No height map or track history is stored in saves.

Use `--foothill-004` for the vegetated lower slope, `--scree-004` for the debris belt and `--snow-004` for a cold shelf on the same seeded peak. With `--capture-004` the camera stays near the character. Add `--aerial-004` for the whole mountain, or `--walk-004` with the snow capture to walk after the in-memory reload. `--snowfall-004` selects the snow shelf and explicitly previews falling snow. Natural weather continues to use the regional forecast in `--snow-004`.

Distant continental rings retain the original height samples where they meet the walkable mesh. Other joins share vertex indices and filter the crest once along each side so lighting remains continuous. Within the rings, projected bends on upland edges receive a shared monotone cubic midpoint and an adjacent triangle fan. The extra vertices reuse sampled heights and colours on a ring rebuild. They have no effect on collision, runoff or the near walking surface.

On each fixed world tick, every living resident accumulates a reversible cold load from local seasonal air, wind and wet exposure. Cold uses the taiga to polar temperature band and existing nature thresholds for shelter and hypothermia. It reduces available strength and travel speed and prevents sprinting during hypothermia. Cold is not contagious. Warm ground, caves and completed intact indoor cells allow gradual recovery without healing wounds. The building collision rebuild also indexes these cells and shelter destinations. Older saves default to zero cold load. Standing residents draw their arms across their chest when cold and release them for walking, work and contact. Shivering comes in short bursts and softens as strength falls. At the two closest detail levels exhalation drives a shared, bounded pool of wind-blown condensation.

For both the player and NPCs, exhausting the normal faint reserve triggers collapse. At the default settings this happens at 75% cold load. Once unconscious, a further 15 game minutes without improvement can kill even the player. Warming reduces the critical timer. The resident can stand again once the deficit falls to the hypothermia threshold and the ordinary faint animation has run its course. Reloading preserves the heat deficit, collapse and remaining rescue time.

The game caches insulation from each resident's actual outfit whenever the roster or clothing changes. Wind and wetness can overcome clothing. Ctrl+9 puts on or removes a fur cloak over the current outfit. Ctrl+8 builds a fire on dry, open ground or adds fuel within two metres. Each branch in solo survival or piece of carried wood in the ordinary world buys one game hour. One portable fire can burn at a time. Fuel use and the expiry tick survive saves. Flooding extinguishes it. Residents receive full warmth within two metres and progressively less up to four metres. Nearby residents can walk to a fire for shelter. The cold air still produces visible breath.

For the same summit after half a game hour of exposure, use `--hypothermia-004` in place of `--snow-004`. F6 reports the accumulated cold load. This preview uses the site's actual climate and starts in a light outfit. Use `--faint-004` for an unconscious start. With `--capture-004`, use `--campfire-004` or `--coat-004` to test the matching shortcut and load the result again. Add `--capture-004 --stability-004` from a working directory outside the repository to exercise reload and capture the breathing cycle. Use `--capture-004 --breath-film-004` to capture all 120 frames at 24 frames per second.

Use `--ash-004` to stand downwind of an active vent or `--hut-004` to place a completed test cottage in the lava channel. These use the same solo highland preview as `--lava-004`. Live heat damages residents and streamed animals, burns vegetation and weakens occupied foundation cells in completed ledger buildings. The fire solver handles spread and collapse. Saves carry the affected building parts and animal injuries. Airborne ash reduces visibility and builds reversible airway irritation. Ground deposits can outlast the breathable hazard. Older saves default to healthy airways and no fire damage.

`ecology/dispersal.rs` samples established forest and natural woodland near travelling residents at six intervals a day. A seed can drift through up to 24 cells of the simulated watershed before landing. Cold, water depth, paving, crowded sites and drought limit establishment. At most three new sites establish per interval, with a 4,096-site save limit. Each site keeps its global resource identity through growth, harvest and regrowth. Old saves default to an empty colony list.

Page Up and Page Down adjust debug speed. Home resets it and returns the player. `silhouette.rs` reuses the active character meshes and the depth prepass to tint occluded surfaces. Only the view from high above has the overlay.

### Stage 33.9 — Worldwide rivers, flooding, erosion and forest recruitment

`hydro/world.rs` chooses the steepest descending neighbour of each jittered 128 m drainage node. Contributing area includes two upstream edges. Cells without a lower outlet form pools. Tile generation uses a halo and wrapped integer coordinates. Shared channel samples supply the ground mesh, water surface, reflections, sound, boat, habitat and panel. Precipitation depends on latitude, season, ENSO, temperature, windward lift and rain shadow. The local weather and regional runoff share the same forecast function.

Regional runoff weights twelve recent weather samples and stored wetness. The natural erosion estimate uses up to 24 historical samples and extrapolates their mean for older terrain, with a bedrock limit. The save stores cumulative forced wet and dry time and a decaying water reserve. This regional approximation omits exact per-litre and sediment balance. The detailed editable basin remains a separate solver. Save files without the history field start with neutral forcing.

`ecology/wild.rs` reconstructs background tree cohorts from upwind stands and stream transport at seed release. Growing time excludes forced drought. Resident areas also retain the individually tracked growth and harvest ledger. Dry windows skip repeated water mesh uploads and reflection rendering. The 85 × 85 active sample window reuses its overlap as the player moves. A 25-bit mask includes each tile's shared edges so newly flooded tiles become active at the next hydrology update. Bounded per-worker caches keep the drainage graph independent of travel distance. In the original basin, flow routing swaps two reusable water buffers after each substep.

### Worldwide water volumes and simulation LOD

`hydro/lod.rs` follows the controlled resident on fixed world ticks. The 9 × 9 moving grid stores up to 20,736 one-square-metre columns of integer surface and root-zone litres. The central 5 × 5 tiles update every tick. The two outer rings update every four and twelve ticks. Each shared face transfers water once at the slower cadence. A scratch buffer applies equal debits and credits together. The existing settlement grid owns its original coordinates exclusively.

The ledger verifies that stored surface and soil litres equal net regional exchange plus rain minus evaporative losses. Regional exchange includes upstream supply, drainage, sea level, biome recovery and activating or retiring tiles. The reservoir outside the moving grid uses the regional climate model. This keeps local volume accounting separate from a closed ocean simulation.

Tiles leaving the grid retain two totals and their original regional reference volumes. On return, integer residuals are apportioned over the new reference profile. Only the totals survive coarsening. Local deviations relax over 1,200 world ticks, or four game hours. The ledger persists in the water save, with a default empty ledger for pre-LOD saves. Terrain guides and transfer buffers are rebuilt on demand. High-speed debug flight uses the regional model while moving at 100× or faster.

### Stage 34 — Talking with residents

Owner request: talk with NPCs inside the game, with a calm, good-looking and very easy interface, a debug mode, more varied faces from the procedural character generator, and time that stops during a conversation with visual effects that make it felt.

**Controls.** Walk within 2.2 m of a living resident. A small pill above their head reads `Enter  Bicara dengan <name>`.

- **Enter** opens the conversation. The keyboard then belongs to it: typing writes the line, Enter sends it, Backspace deletes (Ctrl+Backspace deletes a word).
- **Enter while the resident is speaking** shows the rest of the line at once.
- **Esc** ends the conversation.
- **F1** shows or hides the debug panel.

No key reaches the game while a conversation is open, so typing never walks, saves or switches resident.

**Village planning.** On the surface in ordinary building mode, `B` opens the
house plan and `V` switches between the house and village layers. The two
drafts and their undo histories stay separate. Closing with `B` discards the
unapplied village sketch. The village layer uses a movable 40 × 40 m window.
Arrows shift the window by a grid step along the world axes. `G` cycles
1, 2 and 5 m. `R` and `Shift+R` turn the grid by 15° in opposite directions.
`T` aligns it to the connected road under or near the cursor. Point at one
branch a few metres away from an ambiguous crossroads. `Home` returns to 0°.
Turning changes future strokes. Already painted cells keep their world positions.
WASD, right drag and the wheel control the camera.
Left drag paints, a right click clears, `Ctrl+Z` and `Ctrl+Y` undo and redo.
`Esc` returns to the house. `Enter` applies the whole village sketch.

- Choose **Jalan kontur** or press `C` to switch between contour and straight
  roads. Shift-click a steering point before dragging the two endpoints.
  Right-click cancels the pending point. The search stays within the grid,
  checks the entire width and favours shorter routes with less climbing.
  A quadratic through the steering point guides equal-cost alternatives.
  If the road cannot fit, the cursor turns red and the sketch stays intact.
- Houses and stores keep the survey frame used to paint their lot. Paint
  connected strokes in the same frame for an L or U. The planner retains
  connected wings and courtyards even after rotation. A rotated floor bay
  needs clearance on every world tile it touches. All touched terrain
  tiles must fit the site's 1.6 m relief allowance,
  with room for at least a 2 × 2 m interior. The preview shows unused land.
  The planner cuts 2 m alleys across oversized blocks. Each building fits
  the 20 × 20 m editor. Road-facing entrances,
  rooms and furnishings use the current era and culture. Plans enter the
  ordinary construction queue. Stand beside a staked plan and press `B`
  to revise rooms or fixtures. Supply it yourself or order **Bangun desa**.
- Draw the road first and paint up to it. For gradual tapers or bends
  with at least 2 m of overlap between rows, the blueprint stores both
  frontage edges in decimetres. Chords stay inside the reserved tiles.
  Corners, steep changes and gaps retain the actual footprint. The editor
  projects local bays onto the frontage and reverses that projection for
  picking and shelter. Older plans without a frontage keep their old shape.
- A flood from the entrance and distant usable areas assigns connected
  rooms by walking distance. Furniture leaves thresholds and narrow links
  free. Enclosed wings share one roof surface based on distance from
  exposed edges, including the edges of a courtyard. Roof construction
  and splitting long faces at bends happen when generating the meshes.
- In the house editor, `F` or **Ikuti jalan** aligns the front door with a
  nearby street. The arrows beside the angle rotate the entire plan by 15°
  around its footprint centre. `R` and `Shift+R` do the same unless a fixture
  tool is selected, in which case `R` turns the fixture. `T` toggles the roof.
  The saved blueprint holds a whole-degree bearing, defaulting to 0° for old
  saves. Walls, roofs, fixtures and cursor picks use the local grid. Ground
  heights and shelter use spatial buckets. Construction changes compile wall
  and furniture obstacles into world decimetre spans with gaps through doors.
- The house editor supports four storeys including the ground floor.
  `Ctrl+PageUp` adds a hall above the indoor footprint. `PageUp` and
  `PageDown` select a floor in cutaway. `Ctrl+PageDown` removes the selected
  top floor. Undo and redo restore the selected floor with its plan.
  Leave four clear cells along a wall and a clear cell beside each end
  for the automatic stair. Tents, sacred buildings and Paleolithic
  shelters stay outside this editor feature.
- Click the stair icons or use `J` to cycle the manual stair shapes.
  `R` rotates the ascent and `M` mirrors the bend. Click the bottom
  tread to edit the flight going up from the selected floor. On the top
  floor this edits the last incoming flight. Straight stairs take four
  cells. L stairs take five cells and U stairs take six, including the
  landing. Leave both approaches clear and a route between the flights.
  Each floor has an opening for the incoming flight. Only the outgoing
  flight determines the opening in the ceiling. Old saves share one
  flight until edited. Adding a floor repeats the last flight.
- Select **Balkon** upstairs to paint an open terrace using porch cells.
  The editor looks for a clear door location when drawing or trimming a
  terrace. An existing entrance is preserved. Manually closing the last
  door requires adding a new door or arch before staking the plan.
  The outer edge receives rails. Press `G` to toggle a rail or drag in
  a straight line. The first edge sets the state of the whole stroke.
  Railings between terrace cells can divide a balcony. Keep an open
  route to all parts of the terrace. The same tool removes and restores
  individual guards around the incoming stairwell. It leaves the normal
  stair approaches and the divider in a U turn alone.
  Room strokes upstairs can also extend the enclosed floor. The plan
  records support permission on that floor. The game derives the posts
  from the corners of each projection down to the nearest roof, terrace
  or ground. The union of all floors reserves the land, including when
  the plan is rotated. Erasing the extension removes its support posts.
  Press `P` to toggle a post at a free corner on the floor being supported.
  A removed automatic post needs a bearing one grid edge away. Add the
  replacement first. Caps show the selected floor's supports in cutaway.
  `Ctrl+P` restores automatic supports and railings on this floor.
  Shorten the upper outline to leave a roof over a lower wing.
- An unguarded edge is walkable. The player and residents upstairs fall
  to the first tread, lower floor or terrain under the crossing. The
  vertical trajectory uses game gravity and pauses with gameplay. A drop
  through one normal riser is harmless. Beyond that, fall wound depth
  increases linearly with drop height up to the height of three storeys.
  Only the first contact applies a leg wound. Deep impacts at or above
  `BodyRules::blow` fracture the leg and apply whole-body shock. Remaining
  vigour determines collapse and critical injury using the ordinary faint
  and deadly thresholds. At the default settings a healthy two-storey drop
  can cause unconsciousness and a full three-storey drop is critical.
  Contact and injury are independent of camera distance and animation LOD.
  Companions and following soldiers use stair landings and share cached
  walking areas with the player. Saves store actor and building IDs,
  floor height and pending falls. Loading rebuilds collision geometry.
  Saves without this data still start on the ground floor.
- Explicit upper plans store their own walls, cells and furnishings.
  Undo snapshots share unchanged upper plans. Legacy generated towns
  keep their original 10 m rotation frame and procedural upper rooms.
  Street meshes omit upper furnishings. Entering the house generates
  the detailed floors and per-floor walking obstacles. Contiguous planks
  and ceiling beams share a span up to the next opening.
- Roads join the walking network. Walls and gates spend carried materials
  immediately. **Gerbang** places an open gate. Clicking it again changes
  between open (yellow) and closed (red) without a second material charge.
  Closed gates and walls block movement. Clear the site before construction.
- **Ladang** reserves beds within 36 m of the **Bertani** order. **Kandang**
  reserves a level 5 × 5 m yard within 36 m of the store origin. Use
  **Beternak** near a finished store to have a keeper build the fence.
  Leave working space beside buildings. Workers continue tending existing
  beds and herds. They select designated sites for new work when available.
- **Gali** and **Timbun** share the valley's earthworks and soil balance.
  Each pass moves a vertex by 25 cm, up to 3 m from its original grade.
  A ditch needs water from the terrain or weather. A wet bank up to 25 cm
  below a neighbouring bed supplies the remaining infiltration allowance.
  Clearing an unused field releases retained water. Active beds, pastures
  and foundations are protected.

`chronicles_build::district` turns a sketch into ordinary blueprints and a
sparse ground ledger. The ledger defaults to empty on older saves. The
client rebuilds collision and road data on load. Road edges use adjoining cells
across chunk boundaries to round bends. The underlying grass exclusion mask
persists, and the extra road surface mask is derived on load. Routing reuses
height samples and search buffers while dragging. The overlay redraws the
current stroke separately from the plan. Permanent geometry is batched in
16 m chunks near the player.

**Followers in procedural worlds.** In towns and in the wilderness, press
`Enter` within talking distance and select **Rekrut** or type “Mau bergabung
denganku?” The invitation goes to the current speaker. An adult can decline
because of a bad relationship, service in the town watch, captivity, illness,
a delivery or a trip. Followers keep their existing identity, family and
belongings. The fixed casts and the solo first-night scenario stay unchanged.

Outside town, `Ctrl+8` spends one wood on a campfire. When a new fire has an
open, dry seat, a previously unseen adult from the world's population can
appear there. The ordinary local population limit applies. Refuelling the
fire leaves its visitor unchanged. The traveller joins only after a conversation.

| Indonesian control | English control | Effect |
|---|---|---|
| Rekrut | Recruit | Invite a new follower. |
| Bantu membangun | Build together | Help at the nearest supplied plan within 9 m of the player. Use `B` to plan, `Enter` to stake and `E` to deliver. Each builder at the edge contributes one more worker's time. Material costs and site clearance still apply. |
| Tebang pohon | Fell trees | Find mature trees near the order point and bring back wood. |
| Tambang batu | Mine stone | Work surface boulders for building stone. |
| Tambang mineral | Mine cave ore | Give this order above ground within 36 m of a cave mouth. The miner enters, follows galleries and ramps, works one unclaimed seam, then returns through the entrance with the ore. |
| Kumpulkan makanan | Gather food | Pick wild fruit where the habitat allows and carry a serving back. |
| Bertani | Farm crops | Work up to 20 beds near the order. Till, sow grain or cabbage, weed, water and reap. Sow beans to restore spent soil. |
| Beternak | Raise livestock | Build a pen from stored wood or branches, bring fibre, rear chicks and kids, and deliver eggs and milk to the nearest store. |
| Bangun desa | Build a village | Gather materials and work through unfinished plans within 36 m of the order point. With no plans, stake one cottage with a storage room. Surface plots can be outside the valley. Leave cave entrances, existing buildings, trees and rocks clear. Avoid water, lava and plots with over 1.6 m of relief. |
| Jadi prajurit | Serve as soldier | Carry a service blade and help against active bandits and invading soldiers nearby. This grants no town rank or wages. |
| Patroli desa | Patrol here | Walk a circuit around the order point, skip blocked stops and resume after combat. |
| Jaga desa | Guard here | Hold the order point, respond to nearby threats and return to the post. |
| Ikuti aku | Follow | Return to travelling together between tasks. |
| Lepas pengikut | Dismiss | Leave the company and resume ordinary life. |

`chronicles_sim::company` stores membership and assignments by character ID
in the world's `Folk` save, including work areas, guard posts and a record of
the goods collected on duty. Older saves start with an empty company. A worker
keeps the load until reaching the nearest finished, unscorched player building
with a Gudang (Storage) room within 768 m of the order point. Without a store,
wood and stone can go to a nearby plan. Other loads go to the player.
Builders can fetch just the missing supplies and work through multiple plans.
Cancelling one does not start an endless cycle of new cottages.

Inside the building or within 1.6 m of it, `Ctrl+E` shows the stock and
`Ctrl+Shift+E` takes it all. The harvest ledger indexes stock by building
number. A mineral changes custody on the original extraction record so
the same seam stays depleted for the player and every worker. Saved miners
retain their cave level and cargo. They reconstruct a route to the entrance
before starting another trip.

Orders for farm work use the same 36 m search area, tools, seed inventory,
soil, crop growth, watering and harvest yields as the existing farm system.
Distant beds sample their local temperature. Farm and pasture searches share
the group's staggered search budget. A store supports one starter herd. Its
first feed reserves a clear 5 × 5 m site for a hen and a doe. A keeper
fetches wood from that store or collects fallen branches between visits.
Each of the four sides consumes one wood through the construction ledger.
The last side adds a shelter and a gate. Old feeding points retain both
animal IDs and move to a checked site when the first side is installed.

The keeper pays one fibre per two living animals, rounding up. Each paid
day ends on a visit, so an unattended herd accumulates at most one batch.
The keeper fetches or cuts fibre for the present herd before expanding.
A finished yard has space for a rooster, a buck and one female offspring
of each species in addition to the starter females. The starter males
join once when both the next ration and a full bundle can be covered.
A pair must spend a fed cycle together before breeding. With a spare
bundle to cover the enlarged herd, one egg is withheld for incubation.
Hatching takes one fed day and kidding takes one grain season (two days).
Births wait through shortages. Existing young grow for two such stages
and only females already adult at the start of a cycle produce food.
An empty trough stops the next cycle without removing livestock.

The simulation saves family progress, construction, feed and the individual
offspring ordinal. Animal IDs use the building number and the high half of
the species' ordinal range. A replacement never reuses a casualty ID.
The local flock shares its meshes and rigs with the yard. Only nearby
animals are shown, with size interpolated through the current paid day.
Harvest, eggs and milk are subtotals of food, so collecting all goods or
serving daily meals cannot count them twice.

At the daily meal, the hungriest NPCs have first claim on the nearest
operating store within 36 m of their home or assignment. Travelling
companions use their current position. The player, migrants and residents
travelling between markets are excluded. A serving goes to a hungry resident
or someone whose household cannot cover today's meals. The household and
market schedule skips that mouth for the day. Farm and herd workers forgo
the abstract earnings of their old jobs. If there is no village supply,
households follow the existing food and shortage rules.

Orders use the player's position at the time of the conversation. Only the
player's explicit orders change roles. The client guides movement on world
ticks with the normal walking cost, collisions and interpolation. The group
shares one new resource search or site probe and one detour search per tick.
Miners in the same cave share an incremental route survey. Remote workers
survey one 16 m resource tile at a time when the player is away. Travelling
companions wait outside caves. A death removes that follower. The company disbands when
the leader dies, the player changes character or a new life begins.

**Mind and voice.** `talk.rs` opens a `chronicles_mind::dialogue::Conversation` between the player's mind and the resident's mind in `folk::Folk`.

- Each line is prepared by the mind, then voiced by the bundled local model (`chronicles_voice`).
- The model starts on a background thread once the world has loaded (Stage 34.1), so the first reply is usually ready.
- The mind's own template reply is used when the voice is off or broken, when no words come within 20 s of the voice getting the line, or after 75 s in all.
- A resident who ends a conversation will not talk again that day.
- While the model thinks or writes, the game draws at 24 frames a second (`WinitSettings`), leaving the graphics card to the model.

**Time stops.** `advance_simulation` returns while a conversation is open, so no tick, need, route or weather step runs. `Time<Virtual>` is paused too, which freezes rain drops in the air, foliage sway and water. The two speakers are animated on real time.

**Visual effects** (`talk/look.rs`):

- the camera swoops from the isometric view to a shot over the player's shoulder onto the resident's face. It starts as a long lens matched to the orthographic view, so there is no cut;
- the background falls out of focus (Gaussian depth of field focused on the face);
- the colour drains a little and cools (`ColorGrading`), and the fog moves back for the close shot;
- a soft key light falls on the faces;
- black bars close in at the top and bottom, hiding the game readout;
- a ripple rings out from the resident and the screen flashes faintly as time stops;
- the edges glow with the resident's mood: amber when warm, crimson when hostile, violet when afraid, steel when cold;
- the nature sounds fall to 28 percent.

**Panel.** A dark, translucent panel at the bottom holds the resident's name and current stance, the player's last line, and the reply. The reply opens with the gesture in brackets and types out at the resident's own pace (Stage 34.1). Small chips report changes in the resident's regard (`+ akrab`, `- percaya`, …) and fade after 4.5 s. While the model thinks, the stance reads `berpikir` and dots pulse. The footer shows the keys and whether the reply comes from the local model or the built-in templates. All text is ASCII, because Bevy's default font has no other glyphs; `talk::plain` maps typographic punctuation and accented letters.

**Faces.** `face.rs` gains an `Expression`: smile, mouth opening, brow height, inner brow, lids, squint, skew and gaze. Each is applied on top of the resident's own profile sliders.

- The lips are their own mesh (`Part::Mouth`), so speech rebuilds only them. Eyes and lips are rebuilt only when their quantised expression changes.
- `talk/mood.rs` gives each of the 25 dialogue stances and 12 emotions its own face.
- In a conversation the resident shows the stance of its last line, blended with its feeling. Before the first line it shows its feeling, and the player and the resident turn to face each other.
- Lips follow the letters as the reply types out (open vowels open wide; m, b and p close).
- Outside conversations every resident shows its dominant emotion faintly.

**Debug mode (F1).** A panel at the top right shows:

- the voice state and endpoint;
- the listener's age, activity and place;
- their dominant feeling, valence and stress;
- their regard for the player;
- the live face values;
- the scene depth, patience and how long the model has been thinking;
- the mind's reading of the last line (stance, acts, register against the expected register, face threat, sincerity, bond changes, whether the model or a template voiced it and in how many seconds).

Commands typed in the line while debug is on:

- `/e <name>` holds any stance or emotion face, in Indonesian or English; `/e off` releases it;
- `/suara` turns the local voice on or off;
- `/prompt` shows the brief sent to the model.

### Stage 34.1 — Quicker replies, and each person's own pace

Owner request: make the replies come faster and give the model the memory and graphics card it needs. Hide the far world in the conversation shot. Give each person their own thinking time: a slow person thinks long, but not too long, and a sharp person gives a satisfying answer. As a base, a person starts speaking within 2 s.

**Measured** on an RTX 3050 6 GB laptop with Qwen3-4B Q4_K_M, in the game (`--capture-talk`):

| | Before | After |
|---|---|---|
| First words of a reply | about 10 s, the whole answer at once | 1.0–1.1 s, then spoken as it arrives |
| First line, model already loaded | waited for the model to load | dossier read while the player types |
| Graphics memory at peak | not measured | 4.1 GB of 6 GB |

**Streaming** (`chronicles_voice`):

- The answer schema lists `gesture` and `reply` first. serde_json sorts object keys, so the schema is written by hand (`schema_text`) and put into the request text (`encode`).
- `Client::ask_streaming` reads server-sent events (OpenAI-compatible servers) or NDJSON (Ollama). A server that ignores `stream` and sends a whole message is read too.
- `partial` reads the gesture and reply out of unfinished JSON. It never shows a `Name:` prefix and never takes back text already shown.
- `Voice::heard` gives what has arrived of a line. `Voice::cancel` stops a line nobody wants any more. `Voice::prime` has the model read a system prompt and dossier into its cache. The worker drops a read-ahead when anything else is waiting. `Voice::up` reports when the model is loaded and warm.
- `launch.rs` starts llama-server with flash attention and an 8-bit key/value cache. A build that refuses them is started again without them.

**Work and the law** (`chronicles_mind::hire`). `Society::board` holds the one open contract and who stands outside of the law. Only `Society::slay` and an attack on an outlaw go without a deed; every other death by somebody's hand is a `Deed::Murder`. Wages come from `JOBS` and leave a household or the treasury. Goods and coins move only by `ResourceAction::{Trade, Pay, Earn, Supply}`.

**Outlaws are people** (`chronicles_mind::outlaw`). `Board::pasts` keeps for each of them the trade they had, their father, the year and the `Fall` that took it away. The same is in their life story (`psyche.moments`), so the dossier knows it. Never spawn an outlaw without a past.

**A fight is no killing** (`talk/duel.rs`). Blows with a sword are decided by `meets` from what both do at that moment. The simulation sees only `Society::hurt`, `slay` and `ResourceAction::Pay`. A duel never uses `Blade::strike`, last words or the close camera; those belong to the killing of a neighbour.

**Each person's wits** (`chronicles_mind::wits`):

- `quickness` from 0 to 1 is mostly innate: three rolls keyed by the person, so it is the same in every world. The rest comes from inquisitiveness and creativity, a learned trade, skill, and childhood or old age. About one adult in ten is slow and one in ten is sharp.
- `pause` is how long they think before a line: ordinary people at most 0.9 s, the slow up to 1.6 s. Prudence lengthens it, anger shortens it, and fear or shame lengthens it. Each line varies by up to 18 percent.
- `pace` is how fast they speak, 26 to 50 letters a second, from quickness and liveliness.
- `manner` adds a `Mind:` line to the dossier. The slow answer in short, plain sentences and miss hints and irony. The sharp grasp a point at once and give a concrete, well-reasoned answer.

**In the game** (`talk.rs`):

- A sent line waits for the listener's pause. If the voice has the first words by then, the reply begins at once and grows as the model writes. The mind's reading arrives a moment later and replaces the reply in place, keeping the letters already spoken.
- The voice starts once the world has loaded. A resident's dossier is read when the player walks up to them, and again when a conversation opens.
- The player may type the next line while the reply is being spoken.
- While thinking, the listener's eyes drift up and aside. A slow mind knits its brows and presses its lips; a quick one lifts its brows. While a reply is still arriving the face shows the mind's expectation of the line.
- The debug panel shows quickness and wit, the pause, the speaking pace, and when the first words and the whole answer arrived. Each answer is also logged (`talk: Sena thought 1.07 s; first words 1.01 s; ...`).

**The world behind the shot** (`talk/look.rs`, `viewpoint.rs`, `water_view/mirror.rs`):

- Once the shot settles, the far plane stops 60 m past the listener's face. The fog closes before it and turns the sky's horizon colour, so nothing is seen to be cut.
- The sky dome shrinks to sit just inside the far plane, so the sky still shows.
- The sun's shadow cascades are cut to two, reaching 36 m. They are restored when the conversation ends.
- The water reflection camera stops while the shot is settled; its last image stays on the water.
- The swoop in and out keeps the whole world, and each view starts again from its own lens afterwards.

**Preview.** `cargo run -p chronicles_game -- --talk-preview` puts Sena beside the player after ten seconds and opens a conversation by itself. `--capture-talk` also writes five screenshots to `target/talk-preview` and closes the game. Both use the `saves/talk-preview` directory.

**Not saved.** Conversations change the minds' bonds and memories, which are saved with the village. The open conversation itself, the camera shot and the overlay are not saved.

### Stage 34.2 — Residents who come to ask for help

Owner request: residents should not only answer; they may start a conversation and ask the player for help, when they have a difficulty the player could ease and know the player well. For example, someone with a crush asks a friend of both to talk to the one they love, and a spouse asks the player to buy food or mind the children. It must fit each resident's situation and must not be so frequent that it interrupts play.

**What they ask** (`chronicles_mind::favour`). A resident who knows the player well enough may ask:

- a shy lover: a good word with the one they love, if the player knows them too;
- a spouse: food from the market when the household's food runs low, or an eye on a child when they are busy or worn out;
- a neighbour after a storm, flood or cyclone: hands to mend the home;
- someone at odds with a friend of the player: a word of peace;
- a mourner or a lonely person: company.

Close kin and a spouse ask readily; friends ask in proportion to their affection, trust and familiarity, and the outgoing and the emotional more readily. Acquaintances and strangers do not ask, nor does anyone who resents or fears the player. The favour, what the player answered, and whether a promise was kept are kept in the society. A promise kept is thanked; a promise broken after two days is remembered and hurts the bond. A refusal is not asked again for four days, and nobody asks anything twice in a day.

**When they come** (`game/chronicles_game/src/talk/hail.rs`):

- not in the first minute and a half of play;
- at least four minutes between visits, and not right after a conversation;
- at most once a game day for each person, and nothing new while a promise to them is open;
- never in dangerous weather or while the player is busy.

The resident walks over and waits beside the player for 15 s; **Enter** hears them out, walking on lets them go. They open the conversation with their request, voiced by the local model or the mind's own line. The player's yes or no is read from the line. Food bought at the stall, and a while spent at the asker's home, count as keeping the promise without a conversation.

**Preview.** `--plea-preview` wears Luma out at work with the children at home, and lets her come over to ask the player for help; the player says yes. `--capture-plea` also writes screenshots to `target/plea-preview` and closes the game.

### Stage 35 — Faces that change with the words

Owner request: every expression should have very many variations, with each character's smile, laugh, sadness, anger, fear, love and jealousy drawn from their own seed. The coded face rig should give every line its expression. Residents should speak with a face, change it and go on, or speak, stop a moment to think with a face, and go on, each according to their own state.

**How a line is performed** (`chronicles_mind::dialogue::perform`). There are 27 faces (`Cue`) and two head gestures:

- faces: calm, smile, laugh, smirk, sad, cry, angry, annoyed, afraid, worried, surprised, love, shy, jealous, disgust, ashamed, proud, grateful, relieved, think, doubt, confused, curious, pleading, tired, cold and determined;
- gestures: nod and shake.

The voice writes them as tags in its reply, right before the words they colour, such as `[smile] Ah, kamu datang. [think] Soal itu... [worried] hujannya belum reda.` Stage directions between asterisks count too. Each turn's brief names the face the person likely begins with. The mind treats the tags only as proposals; `plan` removes them from the words and builds the performance:

- **Faces fit the person.** There is no laugh in grief or fear, and a smirk replaces a smile when they are hostile. A stranger gets no lover's face and no jealous one. Little anger shows as annoyance, a little fear as worry, and a little sadness as a sad face rather than tears.
- **Strength follows the person.** How strongly a face shows follows how openly the person shows feelings (`expressiveness`: liveliness, social boldness and sentimentality, less prudence) and how strongly they feel now.
- **Every reply opens with a face.** It is the feeling its first words name, or the stance's face. When the stance is a neutral one, a strong feeling shows through it.
- **Where the voice put no face, the words choose one.** Indonesian and English word lists are used, and Indonesian endings (`-kan`, `-nya`, `ke-…-an`) are recognised. A sentence that begins with "tapi" or "but" returns to the stance's face, when the stance has a feeling of its own. When the voice gave no more than an opening face, a question looks curious, and a strong feeling may show through once. A voiced `[calm]` gives way to a feeling the sentence's own words name.
- **Thinking.** They stop to think where the voice wrote `[think]`, after a trailing "...", and after a filler such as "hmm" or "anu". Now and then they also stop at a comma: more often if slow, frightened or ashamed, and hardly ever in anger. A thought lasts 0.25–1.3 s, or up to 2.2 s for the slow (`thinking`).
- **Head gestures.** They nod for a yes or when agreeable, and shake their head for a no or a refusal.
- **Pauses.** There is a laugh before the words go on, a sigh at a sad sentence, a catch in tears and a gasp of surprise. A short beat falls wherever the face changes between sentences. One reply holds at most five faces and at most 2.2 s of pauses, or 3.6 s for the slow.

**Each person's own faces** (`game/chronicles_game/src/talk/style.rs`). Each face has two to four kinds. For example, a smile may be closed and warm, a toothy beam, a polite one or a lopsided half smile. Anger may glare over pressed lips, snarl, or go cold. From the profile seed (`figure::Cast`), each person gets:

- their own mix of kinds for every face, with one kind leading;
- their own slant on each of the 18 rig controls;
- a side for one-sided expressions, and a lean of the head;
- how readily they blush, and how much fear makes them tremble;
- how fast their face changes, from 0.1 to 0.45 s.

Every showing varies again: the mix shifts, the controls jitter a little, one in ten is mirrored, and the whole face is 0.8–1.2 times as strong. So a person's smile is always theirs and unlike anyone else's, but never quite the same twice.

The faces also move:

- laughter shakes the jaw and head at 2.8–6.5 Hz between words, then settles into a smile;
- sobs catch at 1.2–2.2 Hz;
- fear trembles and darts the eyes;
- the shy and the ashamed look away and back;
- a thinking person's eyes wander to their own side;
- a nod or a shake lasts 1.4 s.

**In the conversation** (`talk.rs`):

- The listener first reacts to the player's line with their stance's face. Then they think, eyes aside, with the stance still in the face; the slow think longer.
- The reply is revealed mark by mark. It holds at every pause and changes face where the plan says, crossfading at the person's own speed. The lips close while they think.
- After the reply, the last face lingers (longer for the expressive), then eases to the person's resting face for the stance.
- Residents outside the conversation show their dominant feeling faintly, in their own style.

**Rig controls** (`face.rs`, `face/rig.rs`, `face/skin.rs`). `Expression` gains these controls:

- `sneer`: nose wings and upper lip rise, and the bridge bunches;
- `press`: the lips thin and roll in;
- `pout`: the lower lip pushes out and up, and the chin bunches;
- `stretch`: the mouth corners pull out, and the lower lip drops;
- `blush`: the cheeks deepen and warm;
- `head`: a nod, a turn and a tilt on the neck.

**Debug.**

- `/e <name> [n]` holds a face by name, in Indonesian or English, by stance or emotion; `n` picks another showing.
- `/e` alone goes to the next face, and `/e off` releases it.
- The panel shows the face, its tint, the showing number and the person's openness.
- The panel also shows the last line's performance, as in `[calm 0.77*] … [think 0.6s*] …`. A star marks a face the voice wrote; `+0.2s` is a pause.
- In the F2 studio, **E** cycles all 27 faces as the selected resident's own.
- `cargo run -p chronicles_voice --bin talk -- --debug` prints the same performance after each reply.

**Preview.** `--expression-preview` puts Sena and then Luma before the camera, with twelve faces each, three showings of Sena's smile, and a laugh and anger. `--capture-expressions` writes them to `target/expression-preview` and closes the game.

**Measured.** In the game (`--capture-talk`, RTX 3050 laptop, Qwen3-4B Q4_K_M), Sena paused 1.07 s, and her first words came 0.8–1.0 s after that.

- Her first reply went calm, then grateful, then curious, then a 0.6 s thought, then on.
- Her second reply was worried throughout, with a thought before its last sentence.
- In the terminal harness the voice wrote face tags in five replies out of five once each turn named the opening face, against one in five without it.

**Not saved.** The performance and the faces are presentation only; nothing about them is saved.

### Stage 35.1 — Expression generator in the character studio

Owner request: an expression generator in the character studio, where every expression (sad, happy, angry and the others) has its own seed that marks the character, and that seed can be changed to decide what expression the character holds.

**A seed for every expression** (`game/chronicles_game/src/talk/seeds.rs`). Each of the 27 faces of each resident has a number from 0 to 999999. The one they are born with comes from the seed of their face and the name of the expression. Its last two bits are the person's own, so all their lopsided looks still fall to one side and their head leans one way. `Seeds` holds only the numbers given in the studio; giving someone the number they were born with removes it again.

**The number alone tells the expression** (`talk/style.rs`). Everything Stage 35 drew from the face's seed now comes from the expression's: its kinds, the slant on each control, the side, the lean, how it flushes and trembles, its strength and its rhythm. So the same number gives the same expression to anyone, on their own face, and changing one leaves the other 26 as they were. There are two exceptions. A thinking face still follows how quick the mind is, and how fast faces change belongs to the person. Every showing still varies a little around the person's form.

**Seeds that can be told apart.** In Stage 35 every face was a blend of all its kinds. Side by side, sixteen seeds gave sixteen nearly equal smiles, because the blend always came out near the average. Now:

- the kinds are bolder and use most of the rig's range. The main expressions have three or four;
- a seed takes two kinds, and the first makes up at least 55% of the face;
- it adds two of 21 habits, such as crooked, narrow eyes, high brows, tight lips, a wrinkled nose, a tilted head or chin up;
- a habit that would make another feeling of the face is left out. Each habit lists the expressions it does not suit, and none may work against a control the face is made of. Anger keeps its lowered brows and sadness its raised ones, whatever the seed.

Brows can only be drawn down so far. Past that the skin between them folds in the mesh, so `expression` eases both controls there. `Face::brows` now lays every row of a brow on the skin, not only its two edges. Before, the ridge came through a broad brow as it was lowered, which showed as holes in Aru's.

The faces the three residents were born with therefore differ from those of Stage 35.

**The panel** (`studio/generator.rs`, documented in `docs/FACE.md`). It stands on the right of the F2 studio while the Face section is open. It lists all 27 expressions with their seeds, and the resident wears the chosen one. A seed can be drawn at random, typed, stepped and taken back, for one expression or for all of them. The panel also names the kinds and the habits that the seed gives.

**One path for every face** (`talk.rs`). `faces` decides what every resident shows, in the world, in a conversation and in the studio, and `persona` gives it their seeds and their quickness. The studio therefore shows what the game will show. It also counts the time from the moment an expression or a seed is chosen. Before, a laugh had always quieted into a smile by the time it was looked at.

**Saved.** Player saves gain an optional `expressions` field: the given seeds by resident and by the name of the expression. It is left out when nobody was given one, and older saves load as before. An unknown resident, an unknown expression or a number out of range is refused before anything is changed.

### Stage 36 — Bodies that feel, touch, fall ill and grow old

Owner request, in short: a fully rigged body animated as if by motion capture, with laughter, tears, anger, shyness and breath that go through the whole person; tears; one signature gesture for every expression of every character; several feelings in one reply; every sentence of the player remembered and felt in the relationship; the same between residents; hair that is tied, let down and played with; handshake, hug, kiss, carrying and walking hand in hand; wounds, illness and fainting for residents and player; fat and thin bodies; age from 18 to 100. Reuse the inverse kinematics the game already has. Performance stays first. The rig, the shape and the studio page are described in [BODY.md](BODY.md).

**A new crate, `chronicles_motion`.** Geometry without Bevy, so it is tested by itself. The two-link solver of Stage 31.1 and the contact plane of Stage 32 moved there from the game's `gait.rs` and now serve hands as well as feet. A person is stepped with their own `Ask` (mood, gesture, breath, what hurts, whom they look at) and answers with 67 joints. Nothing is played back from a clip: a gesture is a few targets, and the body gets there by springs whose speed and reach are limited like a person's. That is what lets anything break off at any time and flow into anything else.

**From feeling to body** (`talk/bearing.rs`, `talk/stage.rs`). `faces` still decides the face. `bearing` takes the same cue, strength and seed and gives it a stance, a mood of the muscles and now and then one of 58 gestures. Each expression seed has a signature among them. `follows` keeps two feelings connected: what comes after a gesture is chosen for what it follows. The two in a conversation live on real time while the world stands still. Everybody else lives on world time. Two cues are new: Pain, a face with seeds of its own like the other 27, and Cough, which passes like a nod.

**Several feelings in one reply** (`dialogue/passage.rs`, `dialogue/perform.rs`). A line that hurts in the middle of a happy talk is met by a passage: the smile stops, a fright, then anger or tears, by that person's nature. The listener's face changes while the player's words are still being taken in. The voice may still write its own tags.

**Every sentence counts** (`memory.rs`, `Said`; `WordRules`). Whatever the player says is kept with how it was meant and how deep it went. It comes back by itself (`echoes`), moves affection a little each time, colours how sincere the next words sound, and is quoted when it matters. Residents keep only the last 24 lines of each other and all of the player's. A cruel line hurts more after kind ones, and kind ones do less while a cruel one is fresh.

**Terrible news, and a player who needs somebody** (`dialogue/news.rs`, `talk/alarm.rs`; `NewsRules`). What the player says of a death, a danger, a wound, a burnt house, or of their own grief, fear and loneliness is read together with whom it is about: the player, the listener's own kin, or somebody by name. How it is taken depends on what the listener knows. A mother who hears that her child went under drops everything and runs, to the river, the lake, the well, the market, the woods or the house that was named, else to the one it is about, or home. There she looks about. Whoever was not told where asks for it first. A stranger's need sends people running as well once they know the place. She doubts somebody she does not trust, but goes when they insist. Nobody goes to bed or to the well on the way to somebody. Whoever has lied to her once does not make her run a second time. She sees for herself. If it was true, she knows whom to rely on. If not, she comes back to the player, speaks first and asks why, and later tells others of the lie. When it is the player who has lost somebody, the listener stays with that for up to six lines without losing patience, asks about the dead and may tell of a loss of their own. Whoever writes that they want to die is taken seriously by everybody, also by those who resent them. The panel then shows the help line of the Indonesian Ministry of Health until the talk ends, because it may not be part of the game.

**Residents with each other** (`dialogue/among.rs`, `talk/chat.rs`). Now and then one walks up to another and they talk: weather and work, worries, a grudge, love, or what the player said to one of them. The words are captions over their heads, readable from nearby. Both keep what was said, and the bond changes. One pair talks at a time. Two who love each other may then walk hand in hand to the lake or the river, look at the water side by side and go back to their day.

**Touch** (`dialogue/touch.rs`, `talk/together.rs`). Either side can ask. The mind answers from the bond, custom, onlookers, mood and nature: gladly, willingly, shyly, not now, or no, and a forced touch costs far more than a refused one. Under eighteen there is only a handshake and a *salim*. Kin do not kiss on the lips unless they are married.

**Bodies in the mind** (`chronicles_mind::body`; `BodyRules`). Wounds with a place and a cause, four ailments, vigour, shock and weight. The weather wounds for real, wet and hungry people fall ill, one infects the house, the old are frailer. Somebody who falls below the threshold faints. Care by a relative shortens an illness. Ordinary vigour loss spares the player. Severe environmental hypothermia and untreated critical falls can still kill them. Residents can die of it, and the engine records the death. The game tells the engine's `HealthCondition` records about each wound and illness.

**Rescue after a fall** (`body::FallState`, `talk/ailing/rescue.rs`). A critical fall uses the longest ordinary faint interval (38 simulation seconds) as a rescue window. Fixed world ticks advance it for both player and residents. Saves retain the remaining fraction, stabilization, wounds and world positions. Loading rebuilds the volunteer assignment and poses. A critical victim cannot wake on the ordinary faint timer. First aid by a volunteer or the player stops the countdown, even on a second incident the same day.

Volunteers use the existing hearing and relationship checks, at most once per victim per world tick. Unposted companions and soldiers can help between duties. They keep their place in the party. A failed approach gives another volunteer a turn. Aid on an upper floor requires someone already within reach on that floor. For an unconscious patient with a broken leg, the rescuer reserves an available healer within the existing 60 m local radius. The two-body carry rig lifts the patient before the rescuer starts the route. A healer already within reach can work on site. Both participants must be within reach at handoff. If the route fails the patient keeps the benefit of first aid. Automatic carriers do not climb stairs. Emergency splinting speeds leg recovery without charging coins or treating other conditions. The player cannot sprint until the fracture heals. The normal paid consultation stays available.

**Its director in the game** (`talk/ailing.rs`). Coughs, stabs of pain, the faint, who runs to help, what the player sees and hears of it. Whoever faints falls to a side where there is room, not into a bed or a wall. A helper runs right to their side without stepping over them, and drops to their knees. Everybody else walks round whoever lies there (`pass::skirt`). The condition enters every face: pallor, tired lids, and fear, tears or a blank look by turns.

**Weight and years** (`body/build.rs`, `growth.rs`, `Profile::lived`). `Profile` carries weight and years beside the sliders. They are never part of the slider array or of saved looks: the mind owns them. The anatomical study in the studio always shows the plain body.

**The panel and the picture** (`talk/look.rs`). A long reply is seen three rows at a time and slides on as it is spoken, like a subtitle, so the body behind it stays in view. The wheel and the arrow keys turn it back. While the voice writes, the game draws 24 frames a second whether its window is in front or not. In ten live replies (RTX 3050 laptop, Qwen3-4B Q4_K_M) the first words took 0.8–1.9 s and were there by the end of the listener's own pause every time, give or take 0.03 s.

**Order in a frame.** `approach → converse → alarm::run → hail::call → chat::tend → together::tend → ailing::tend → advance_simulation → stage::play → render_residents → animate → joints → drape → weep → blink → fasten`. `figure::populate` and `figure::grow` run right after the world step. Somebody nobody sees is not drawn: no cloth, no hair, no tears.

**Calibration, all of it proposed.** `SOUL_RULES_VERSION` is 3. It adds `WordRules`, `AmongRules`, `NewsRules` and `BodyRules` with their defaults in `rules.rs`; older saves load with those defaults. Some numbers still live beside the code that uses them and are proposals as well:

| Where | What |
|---|---|
| `dialogue/touch.rs`, `Touch::{asks, warms, offends}` | nearness a touch asks for (handshake 0, hug 0.36, kiss on the cheek 0.46, lips 0.52), affection it brings, how much it offends |
| `dialogue/among.rs`, `matters`, `hear`, `settles`, `strolls` | what presses to be said, how it is taken, when a grudge is settled |
| `dialogue/news.rs`, `DEAR`, `FRESH`, `STAYS` | closeness from which news strikes home (0.35), days for which word of a death means the one they already mourn (40), lines they stay with somebody's trouble (6) |
| `talk/alarm.rs` | a run lasts 45 s at most, a look about 5.2 s, somebody they came for is seen from 5 m |
| `dialogue/judge.rs` | plain and friendly words threaten nobody's face: closeness takes away up to all of the threat, tender words 70% |
| `body.rs`, `Condition`, `tend`, `shows` | how wounds and illness add up to pallor, weakness and pain, and which face they put on |
| `folk.rs`, `RUNS`, `BRISK`, `pace` | steps a tick: 3 on a stroll, 8 at a brisk walk, 16 or 14 at a run by years and weight, the ill 1 or 2 and twice that in haste |
| `run.rs`, `FROM` | a run begins above 2.5 m/s and ends below 2.25 |
| `talk/ailing.rs` | lying 15–38 s after a faint (the player 9–12 s), at least 100 s on one's feet before the next one |

In six villages over six years: 49–55 people living, about one illness each a year (a tenth of them lung fever), ill for 2% of the days, too weak to stand for 0.04%, one to three deaths of it.

**Not there yet.** Ages 0–17, which the owner has set aside for their own session. A sound for the cough, and a voice for residents who talk with each other. Lying in the beds of the hamlet. Hands do not push hair aside in a hug.

### Fauna and hunting

[Fauna](FAUNA.md) uses eleven procedural rigs and one shared PBR atlas. Per-instance motion drives the limbs, coat, mane and feather vanes on cached meshes. Local habitat selection reads the same regional surfaces as the terrain. The simulation owns species relationships and the casualty ledger. A world save keys a fallen animal by its region, species and spawn slot through `AnimalId`. Saves made before the ledger load with an empty one. Living movement and pet reactions remain local to the active region.

## 6. Migration stage map

The project has progressed through these foundations:

| Stage | Area | Status |
|---|---|---|
| 1–6 | Workspace, core world, character lifecycle and deterministic foundations | Implemented |
| 7 | Life-course scheduling | Implemented as explicit evaluation requests |
| 8–9 | Physical condition records and severity progression | Implemented |
| 10 | Explicit biological-need satisfaction state | Implemented; no autonomous decay |
| 11 / 11.1 | Bevy preview and resident inspection | Implemented as a presentation scaffold |
| 12 | Settlement and population foundation | Implemented |
| 13 | Kinship graph | Merged |
| 14 | Directed social relationship records | Merged |
| 15 | Shared world event ledger | Merged |
| 16 | Observer-specific event memory references | Merged |
| 17 | Explicit memory consolidation graph | Merged; CI passed |
| 18 | Observer-specific belief ledger | Merged |
| 19 | Perception records and evidence links | Merged |
| 20 | Explicit belief revision and history | Merged |
| 21 | Planar visual perception and preview controls | Merged |
| 22 | Walking routes and dynamic encounters | Merged |
| 23 | Need-driven visits and patrol resumption | Merged |
| 24 | Finite resources and inventory | Merged, PR #24 |
| 25 | Food market and individual meal choices | Merged, PR #26 |
| 26 | Time and activity costs | Merged, PR #27 |
| 27 | Versioned preview sessions | Merged, PR #28 |
| 28 | Player destinations and arrival actions | Merged, PR #29 |
| 29 | Direct control and static collisions | Merged, PR #30 |
| 30 | Player identity, eligibility and succession | Merged, PR #31 |
| 31 | Procedural figures and temporary cameras | Merged, PR #33 |
| 31.1 | Material atlases and leg IK | Merged #34 |
| 31.2 | Procedural face, studio and tracking | Merged #35 |
| 31.3 | Portrait refinement | Merged #36 |
| 31.4 | Secondary motion and skin | Merged #37 |
| 32 | Generated valley, chunk streaming, terrain IK and obstacle routing | Merged #38 |
| 32.13 | Rounded stones, curved grass, seed heads and ground texture | Local implementation |
| 32.14 | Travelling gusts, falling leaves, water reflections and rock wakes | Local implementation |
| 33 | NPC souls, society simulation and typed dialogue (`chronicles_mind`, `chronicles_voice`) | Local implementation |
| 33.1 | Reflected scenery and local currents around stones | Local implementation |
| 33.2 | Calendar lighting, synthesized outdoor ambience and surface footsteps | Local implementation |
| 33.3 | Local weather, wet surfaces, snow cover and rain ripples | Local implementation |
| 33.4 | Regional runoff, flooding, drought, weathering, rain shadows and windthrow | Local implementation |
| 33.5 | NPC personality, weather reactions and local voice | Local implementation |
| 33.6 | Village minds in the game | Local implementation |
| 33.7 | Circumnavigation, one-hour player day, ENSO and forest succession | Local implementation |
| 33.8 | Earth-scale circumference, long-range travel, wind and river dispersal, occlusion overlay | Local implementation |
| 34 | Conversations with residents: time stop, cinematic shot, expressive faces and debug panel | Local implementation |
| 34.1 | Streamed replies, a per-person thinking pause and speaking pace, the far world hidden in the conversation shot | Local implementation |
| 34.2 | Residents who come to the player to ask for help, and promises kept or broken | Local implementation |
| 35 | Faces planned with every line, each person's own expressions from their seed, face changes and thinking pauses mid-reply | Local implementation |
| 35.1 | Expression generator in the character studio: a seed for every expression of every resident, saved and used everywhere | Local implementation |
| 36 | Bodies that feel, touch, fall ill and grow old: full rig, motion for every feeling, tears, touch between two, every sentence remembered, wounds, illness, weight and age | Local implementation |
| 38 | Village architectural blueprints ("blue paper"), era & culture AI composer (`chronicles_build`), animated construction, enterable interiors & roof cutaway | Local implementation |
| 39 | Random seeded procedural worlds with many living NPCs (`roster.rs`, `life.rs`), `world-<seed>.json` saves, crowd LOD, and `--debug-001` classic mode | Local implementation |
| 33.9 | Global drainage, regional climate, persistent erosion and forest recruitment | Local implementation |
| 32.12 | Leaf profiles, venation, riverbank plants and shallow water | Local implementation |
| 32.11 | Open broadleaf crowns, woodland lighting, moss and river ripples | Local implementation |
| 32.10 | Erosion, rock faces, tree ages, shoots, shrub cover, wind and haze | Local implementation |
| 32.9 | Expanded watershed, climate and crown geometry | Local implementation |
| 32.8 | Regional vegetation and crown geometry | Local implementation |
| 32.7 | Ground materials, market architecture and tailoring | Local implementation |
| 32.6 | Code-only procedural vegetation | See PR and Actions |
| 32.5 | Procedural wood, cutout foliage and distance detail | See PR and Actions |
| 32.4 | Finite water and animated flow | See PR and Actions |
| 32.3 | Persistent cut and fill | See PR and Actions |
| 32.2 | Stone axe and frame recipes | See PR and Actions |
| 32.1 | Persistent harvesting and individual materials | See PR and Actions |

The table is intentionally high-level. Consult `docs/MIGRATION_STATUS.md` for the detailed scope of each stage and the current checklist.

## 7. Belief, memory, and appraisal boundaries

The intended conceptual pipeline in the legacy design is:

```text
Identity → Perception → Belief & Memory → Appraisal & Affect → Decision → Action
                    ↑                                  |
                    └──── Learning / consequences ─────┘
```

Keep the following distinctions:

- **World event:** a shared factual record in the world ledger.
- **Event memory:** an observer's record of knowing or remembering a shared event, including provenance and optional subjective annotations.
- **Memory consolidation:** an observer-authored grouping/summary that references existing memories; it does not erase its sources.
- **Belief:** an observer-held proposition. It can be incomplete or wrong and is not world truth.
- **Appraisal:** a later evaluation of what a perceived/remembered event means to a particular character.
- **Affect:** continuous state, not a fixed emotion label used as a decision input.
- **Relationship update:** a later consequence of beliefs, appraisal, and interaction; never an automatic side effect of merely storing a belief.

Do not collapse these layers into a single NPC-memory object.

### Calibration policy

The legacy NPC design explicitly says that many formulas and worked numbers are illustrative and uncalibrated. Therefore:

- Do not copy illustrative coefficients into runtime code.
- Do not infer a universal confidence update formula.
- Do not invent rumor discounts, source-trust weights, salience weights, decay half-lives, memory budgets, or appraisal weights.
- Keep inputs explicit until the project owner approves a calibrated ruleset.
- Prefer structural data models, validation, provenance, deterministic queries, serialization, and tests before enabling autonomous cognition.

## 8. Testing and CI

The GitHub Actions workflow is the validation authority for repository changes. It currently runs:

1. Workspace formatting.
2. Workspace compilation/check.
3. Workspace tests.
4. Clippy for all workspace targets with warnings denied.

Expected local equivalents:

```bash
cargo fmt --all
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Do not report success until the relevant run has completed successfully. If CI fails:

1. Inspect the failed step and full job logs.
2. Identify the first actionable compiler, test, formatting, or lint error.
3. Fix the implementation on the same stage branch.
4. Re-check the new commit's workflow.
5. Update the PR and project context if the design or scope changed.

Tests should cover successful transitions, invalid input, no-event-on-failure behavior, idempotent retries, stable ordering, serialization, legacy-save loading, observer isolation, and preservation of shared history.

## 9. Pull request and branch workflow

- Prefer one coherent feature stage per PR.
- Continue an existing stage branch when appropriate; do not create many short-lived branches for tiny fixes.
- Use descriptive stage branch names, such as `feat/stage-18-belief-ledger`.
- Do not merge a PR on the user's behalf unless the user explicitly asks.
- Keep PR descriptions explicit about implementation, validation, and deferred behavior.
- Keep changes cohesive; avoid unrelated refactors.
- The project owner requested substantial PRs, with roughly **1,000 added code lines as a target** when the stage genuinely warrants it. Do not pad code or create artificial abstractions just to hit a line count. Correctness, cohesion, reviewability, and test coverage take priority over the number.
- Do not ask the user to run Cargo commands while the implementation is still incomplete. Finish the stage, inspect CI, and only then ask for any user-side action that is truly required.
- Do not ask the user to repeat repository paths, architecture rules, or already-recorded decisions.

## 10. Current next work

Creator direction, 17 December 2026. One person is played until death.
WASD controls that individual. A voluntary switch mid-life disables
achievements. Death allows continuation as a descendant, or another
character when there are no descendants. The same world and consequences
persist across eras. The Sims reference concerns life activities.

Priority order after Stage 31:

- Next: check canopy visibility during close camera movement and measure GPU cost on physical hardware. Birth regions and larger-world streaming remain open.

Consult the [Godot code map](https://github.com/reamura87/the-chronicles/blob/main/docs/CODE_MAP.md),
especially WorldPopulation, NPCPortraitGenerator, WorldGen and WorldEnvironment.
Dialogue AI comes after these priorities. Other deferred areas include:

1. Automatic belief revision only after source precedence and contradiction rules are approved.
2. Additional sensory channels and condition-dependent attention after calibration.
3. Appraisal as a separate explicit layer, with formulas deferred until calibrated.
4. Relationship learning from explicit evidence and appraisal.
5. Memory salience, retention classes, decay, and budgets only after calibration and performance measurements.
6. Family unions, households, obligations, inheritance, and other still-unmigrated domains.

Do not implement these merely because they appear in this list. Each requires a focused schema, invariants, tests, and a documented policy decision.

## 11. Session handoff checklist

At the start of a new coding session:

- Read this file and `docs/MIGRATION_STATUS.md`.
- Check the current default branch and open PRs.
- Check the latest relevant workflow run; do not rely on a previous assistant's status message.
- Inspect the current code before proposing changes.
- Continue the existing stage where possible.
- Preserve the separation between world truth, observer memory, beliefs, appraisal, and decisions.
- Record new decisions and stage status here before ending the work.

At the end of a coding session:

- Update this file if the architecture, stage status, constraints, or next work changed.
- Update `docs/MIGRATION_STATUS.md` for implementation milestones.
- Report exact PR number, branch, changed-file/line totals, and CI status.
- State clearly whether the PR is open, closed, or merged.
- Never claim a check passed if it is pending or was not run.
