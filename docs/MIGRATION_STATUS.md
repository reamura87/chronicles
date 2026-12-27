# Migration Status

The [procedural face rig](FACE.md) uses CC0 head and eye data converted to Rust at the owner's request. See the source list, regeneration instructions and portrait controls there.

**Permanent project rule: all game visuals come from code.** No imported or embedded artwork, image files, traced reference pixels or precomputed image payloads. Generate meshes, sprites, alpha and material maps algorithmically. Reference pictures guide style only. Keep screenshots outside the repository.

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
Stage 39 — Seeded procedural worlds with many living NPCs, world save files, crowd LOD, and `--debug-001` classic mode.

The Rust workspace now has persistent character life state, physical conditions,
biological-need satisfaction, settlement and population records, directed
kinship and social relationship graphs, and a deduplicated world-level factual
event store. Domain state and validation live in `chronicles_core`; commands,
event notifications, scheduling, and deterministic orchestration live in
`chronicles_sim`. The simulation core remains independent of Bevy. The sections
below record the design constraints and scope boundaries for each migrated area.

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
foundation. Physical conditions are now stored as dated, persistent records
with a broad category, severity, and optional resolution date. Severity can now be explicitly revised and every change emits a lifecycle
event. Resolving a condition preserves its history. These operations do not
automatically change overall health or schedule recovery. chronicles_time
provides a configurable DailyHazard geometric waiting-time sampler and stable
keyed deterministic RNG streams. No life-course probabilities are configured
yet, and scheduled checks do not resolve outcomes.
## Stage 7 — Life-course event scheduling foundation

`chronicles_sim::LifeCourseScheduler` stores explicit date-based checks for mortality, fertility, illness, and recovery. The simulation engine accepts schedule/cancel commands, emits scheduling/cancellation events, and emits due-check events when the world date reaches the scheduled date. Checks are ordered deterministically; rescheduling replaces the previous check of the same character and kind. Killing or removing a character cancels all of that character's pending checks. These are evaluation requests only: the scheduler does not decide outcomes, invent probabilities, or mutate character state. Era/person-specific rates and condition models must be supplied before automatic life-course outcomes are enabled.

## Stage 8 — Physical health condition records

`chronicles_core` now stores illness, injury, and chronic-condition records
per character using persistent condition IDs. Each record preserves its onset,
severity (descriptive only), and optional resolution date. The simulation engine
exposes add/resolve commands and emits matching lifecycle events. Invalid IDs, severity,
future onset dates, duplicate records, and resolution of missing/already-resolved
conditions are rejected. Resolved records remain available as history. Older
saves backfill empty condition maps through `migrate_character_life_defaults()`.
No automatic health damage, recovery, or mortality effect is applied; those
rules require explicit models and calibration.

## Stage 9 — Explicit condition progression

Active condition severity can be updated through a simulation command. The
core validates the 1–100 range, rejects no-op updates and resolved conditions,
and returns the prior severity and current world date. The engine emits a
`HealthConditionSeverityChanged` event with before/after values. Conditions
must be created active; resolution is a separate dated transition. Severity
remains descriptive and can move in either direction; no recovery speed,
health delta, or probability is assumed.

## Stage 10 — Explicit biological needs state

`chronicles_core` stores three foundational physiological satisfaction levels per character: food, water, and sleep (0–100, where 100 is fully satisfied). New characters receive full initial values; older saves are backfilled without overwriting existing values. The simulation exposes an explicit set-level command and emits before/after events. No time-based decay, activity/age modifiers, urgency curves, affordance satisfaction, stress coupling, or health consequences are enabled. The legacy design labels its coefficients and example curves as illustrative and uncalibrated, so these remain deferred.

## Stage 11 — Bevy simulation preview

The Bevy client owns a `SimulationEngine` session and advances it on a real-time accumulator. The preview now spawns three named residents from stable `CharacterId` values, displays their age, health, and food/water/sleep satisfaction, and supports cycling the selected resident. Keyboard controls provide camera pan/zoom, pause/resume, and 1x/2x/4x simulation speed. The settlement and resident meshes remain placeholders; this is an inspection scaffold, not yet the migrated world renderer or autonomous NPC simulation. Biological needs remain unchanged automatically until calibrated decay rules are introduced.

## Stage 11.1 — Resident inspection and preview controls

The first preview interaction layer is in place: a small deterministic resident roster, selected-resident details, camera navigation, and explicit simulation-speed controls. Selection is presentation state only; the domain continues to identify residents with persistent CharacterId values. Simulation speed changes the rate at which fixed engine ticks are requested and does not alter simulation rules.

## Stage 12 — Persistent settlement and population foundation

`chronicles_core` now stores persistent village records keyed by `VillageId`, with the legacy world-file fields: name, ordinary-resident count (`people`), tier (camp, hamlet, village, town, city), status (alive or razed), signed founding year, and optional culture, religion, and chief references. A razed settlement remains a record; IDs are not recycled.

Ordinary residents remain an aggregate count and are not automatically expanded into `Character` records. Named residents remain individually addressable. The core exposes explicit village creation, population-count updates, and character-to-village assignment. The simulation engine wraps these operations in commands and emits village-added, population-changed, and character-moved events. These operations do not invent growth, migration probabilities, tier thresholds, merge rules, or demographic rates.

Older serialized `WorldState` data without a village map remains loadable through the defaulted field. Further migration work must validate legacy cross-references and preserve unknown historical IDs.

## Stage 13 — Persistent kinship graph foundation

`chronicles_core` now stores directed parent-to-child facts with biological, adoptive, and foster relationship kinds. Parentage uses stable character IDs, deterministic queries, and validation for self-links, duplicates, missing characters, biological birth chronology, and ancestry cycles. Sibling and ancestor views are derived rather than stored as duplicate facts. Removing a character cleans up its incident parentage edges. Older saves without the parentage map remain loadable.

This stage does not create spouses, households, romantic/social relationship scores, inheritance, family obligations, or autonomous family events. Those require separate schemas and rules; no relationship coefficients or demographic rates are inferred.

## Stage 14 — Directed social relationship records

`chronicles_core` now stores sparse observer-to-target social relationship records. Each direction is independent; no reverse relationship is created automatically. Records include Beta trust evidence, affection, fear, resentment, dependence, respect, perceived power, familiarity, signed obligation balance, romantic interest, rationalization, believed reciprocity, bond strength, last interaction date, and an optional observer-specific impression (warmth, competence, honesty, danger, confidence).

All dimensions use explicit stored values on a documented 0–100 scale (obligation balance −100–100); this is a representation range, not a simulation threshold. Trust Beta parameters must be positive. Relationships are only created or replaced through explicit commands; there is no automatic relationship creation, decay, event weighting, gossip propagation, label derivation, or social AI. Existing kinship remains represented by the parentage graph rather than duplicated as a relationship tie. Removing a character removes only their incoming and outgoing relationship records. Older saves without this map remain loadable.

The schema deliberately does not implement the illustrative coefficients in `NPC_SYSTEM.md`; appraisal, attribution, memory, traits, social-network propagation, romantic eligibility, unions, households, and inheritance remain separate migration work.

## Stage 15 — Shared world event ledger foundation

The Rust core now stores deduplicated world-level factual event records keyed by
stable `EventId` values. Each record has a closed `WorldFactKind`, unique
participants, optional settlement location, occurrence date, and optional
descriptive severity. Event IDs cannot be reused; participants and locations
must exist when the record is created; future-dated events and invalid severity
are rejected. Events are stored once in `WorldState`, queried in stable ID
order, and retained as historical facts even if a participant is later removed.

The simulation exposes an explicit record command and emits a lightweight
`WorldFactRecorded` notification containing only the stable event ID. This
separates the shared fact from future observer-specific memory or interpretation.
No social interaction generation, appraisal, salience formula, retention class,
truth/provenance model, memory decay, consolidation, or relationship update is
implemented here. The legacy NPC design marks those coefficients as
illustrative or those mechanisms as proposed; they remain separate work.

Older saves without the world-event map remain loadable. The event-kind enum is
the currently supported closed set; adding a category requires an explicit
domain migration rather than accepting arbitrary strings.


## Stage 16 — Observer-specific event memory references

The core now stores observer-specific memory records that reference a shared
world event by its stable `EventId`. Each observer can retain a different
knowledge source (witnessed, heard from another character, or inferred), an
optional subjective valence, and an optional interpretation. The shared event
itself remains stored once; observer records do not duplicate its factual data.

Memory records are explicit inputs through the simulation command path. The
core validates the observer, referenced event, heard-from source, valence
range, and non-empty interpretation. Removing an observer removes that
observer's own memory records, while shared world-event history remains intact.
Older saves without event memories remain loadable.

This stage is a persistence and provenance foundation only. It does not infer
who witnessed an event, propagate rumours, generate interpretations, calculate
salience or appraisal, model distortion, apply memory decay or consolidation,
or change relationships. Those mechanisms remain unimplemented until their
rules and calibration are specified.


## Stage 17 — Explicit memory consolidation records and source graph

The core now supports durable, observer-owned consolidation records. A record
contains a stable consolidation ID, an ordered list of source references, a
caller-authored summary, and its creation date. Sources can point to event
memories already held by that observer or to an earlier consolidation owned by
the same observer. This creates an auditable, observer-specific history graph
without copying or deleting source memories.

Consolidation writes are idempotent: replaying an identical record is a no-op,
while reusing its ID for different content is rejected. Validation checks the
observer, non-empty ID and summary, source presence and uniqueness, observer
ownership, source existence, and chronology. Failed validation leaves the
world unchanged. A consolidation can only refer to an earlier record, so
normal writes cannot introduce forward references or cycles.

Read-only graph traversal expands nested records into unique event IDs while
preserving first-seen source order. Reverse lookup identifies records that
contain an event directly or transitively. Per-observer statistics expose
record counts, direct event references, prior-record references, and unique
event coverage; these are diagnostic counts, not retention budgets.

The simulation command path emits a notification only when a new record is
inserted. Replaying an identical command does not emit a duplicate event.
Removing an observer removes that observer's event memories and consolidation
records while preserving the shared world-event ledger. Older saves without
consolidations remain loadable.

This stage deliberately does not decide which memories should be consolidated,
generate summaries, calculate salience, assign C0/C1/C2 retention classes,
delete or rewrite source memories, apply decay, or impose a memory-size budget.
Those policies require explicit product rules and calibration. The summary is
an explicit input from a future authoring or cognition layer, not an LLM output
generated by the core.


## Stage 18 — Observer-specific belief ledger foundation

The core now stores observer-owned beliefs as propositions rather than treating
them as authoritative world facts. Each belief has a stable observer-local ID,
a typed proposition category, a typed subject reference, an optional typed
object value, polarity, optional magnitude and time, and references to causal
world events. Beliefs preserve how the observer acquired them: witnessed,
heard from a named character, or inferred. They also preserve the learning
date, an optional shared source event, caller-supplied confidence, and an
explicit open/closed thread status.

The core validates observer and entity references, provenance sources,
confidence bounds and finiteness, source-event chronology, causal-event
existence and uniqueness, non-empty predicates and text values, and world-date
constraints. Identical writes are idempotent; conflicting reuse of an
observer-local belief ID is rejected. Queries return stable ID order and can
find claims about a referenced entity. Thread status changes are explicit
simulation commands and emit notifications.

Confidence is stored as supplied in the normalized interval 0–1. No evidence
weighting, Bayesian update, source-trust discount, contradiction resolution,
rumor propagation, automatic belief revision, appraisal, salience, or
relationship update is performed. A belief is an observer-held claim, not
proof that the proposition is true. Removing an observer removes that
observer's own belief records while preserving other observers' claims and the
shared world-event ledger. Older saves without beliefs remain loadable.

See [PROJECT_CONTEXT.md](PROJECT_CONTEXT.md) for the architecture handoff,
source-of-truth hierarchy, implementation boundaries, PR workflow, and
session-continuity checklist.

## Not yet migrated
- [x] Persistent physical condition records and explicit resolution state
- [x] Explicit condition severity progression with validated command/event
- [ ] Natural health changes, illness, injury, recovery, and aging effects
- [x] Date-based life-course scheduler, engine commands/events, deterministic due processing, and stale-event cancellation
- [ ] Per-era/per-individual mortality, fertility, illness, recovery, and lifespan configuration
- [x] Persistent sparse directed social relationship records and observer-specific impressions
- [x] Shared world-level factual event records with stable IDs and deduplication
- [x] Explicit observer-owned memory consolidation records, source graph, idempotent writes, expansion, reverse lookup, and metrics
- [x] Observer-specific typed belief ledger with provenance, source references, explicit thread status, and persistence
- [ ] Relationship learning/update rules, appraisal attribution, automatic belief revision, evidence weighting, condition-dependent perception, appraisal, automatic memory selection, salience, decay, social networks, and derived labels
- [x] Observer-owned perception records with source, channel, chronology, subject references, and explicit command/event integration
- [ ] Family unions, households, obligations, and inheritance
- [x] Persistent directed kinship parentage graph (biological, adoptive, foster)
- [x] Persistent food, water, and sleep satisfaction state with explicit command/event transitions
- [ ] Autonomous need decay, calibrated urgency curves, affordances, and need-driven NPC behavior
- [x] Persistent village records, tier/status vocabulary, ordinary-resident aggregates, and explicit character home-village assignment
- [ ] Autonomous population growth, migration events, settlement merging/raze rules, and tier progression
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
engine-level due-event dispatch, physical condition validation/recording/resolution,
and engine command/event integration, including severity progression and invalid-update rejection. Belief tests cover typed proposition references, provenance, confidence bounds, chronology, idempotency, observer isolation, explicit thread transitions, serialization, and legacy-save compatibility. Observation tests cover provenance, sensory-channel metadata, subject/source validation, chronology, idempotency, stable queries, observer isolation, serialization, legacy-save compatibility, and command/event integration. Memory consolidation tests cover source validation, observer isolation, idempotent retries, chronology, immutable source preservation, nested graph traversal, stable expansion order, reverse lookup, graph statistics, serialization, and legacy-save compatibility. Biological need bounds, initialization, migration, explicit updates, and command/event integration are covered by the Stage 10 tests.
The `.github/workflows/ci.yml` workflow now runs formatting, workspace
compilation, tests, and Clippy with warnings denied on pushes and pull requests.
A source edit or an open PR is not evidence of a passing run; the GitHub Actions
result is the validation record.

## Migration rule
Do not delete or overwrite the Godot implementation until its behavior and data
contracts have been audited and the Rust replacement has parity tests.


## Stage 19 — Observer-specific perception records foundation

The core now stores explicit observer-owned observation records with stable
observer-local IDs. Each record preserves its observer, optional typed subject,
caller-authored neutral description, sensory channel, acquisition source
(direct or reported by a named character), and observation date.

Writes validate observer and optional subject references, non-empty IDs and
descriptions, source-character existence and self-source rejection, and world
date chronology. Identical retries are idempotent; conflicting reuse of an
observer-local ID is rejected. Queries provide stable ID ordering, lookup by
ID, and filtering by subject. Removing an observer removes only that
observer's observation partition. Older saves without observations remain
loadable through a defaulted world-state field.

The simulation command path records observations and emits a notification only
when a new record is inserted. This is a storage and provenance foundation:
the core does not simulate sensory range, line of sight, attention budgets,
fatigue, crowding, or modality-specific detection. It does not decide whether
an observation is accurate, convert observations into event memories or
beliefs, resolve contradictions, or update appraisal and affect. Those policies
remain deferred until the required world geometry, perception rules, and
calibration are specified.

### Explicit observation evidence

A caller can cite an existing observation for an existing event memory or
belief held by the same observer. A citation records relevance only. It never
changes confidence, provenance, annotations, thread status or world facts.
Direct signals and named reports remain distinct even when an inferred
belief cites both. The caller decides which observations are relevant.

An observation about an event or cited for its memory must fall on or after
the event date. A citation for belief acquisition must fall on or before the
learned date. Same-day links are valid. Memory citations follow the event ID
through edits to subjective annotations. Later counterevidence and belief
revision need a separate policy.

The observer's ordered set deduplicates retries. Only a new link emits
`EvidenceLinked`. Use `evidence_for` and `evidence_targets` for stable lookup
in either direction. Removing an observer drops their links. Older saves
default to an empty evidence map.

## Stage 20 — Explicit belief revision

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

## Stage 21 — Visual perception in the settlement preview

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

## Stage 22 — Walking and encounters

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

## Stage 23 — Need-driven visits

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

## Stage 24 — Finite servings and personal inventory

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
Windows performance or direct player control. Stage 25 gameplay is pending.

## Stage 25 — Local food market and player meal choices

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

## Stage 26 — Time and activity costs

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

## Stage 27 — Versioned preview sessions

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

## Stage 28 — Player destinations and arrival actions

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

## Stage 29 — One directly controlled resident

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

## Stage 30 — Player identity and achievement eligibility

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

## Stage 31 — Procedural residents and temporary perspective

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

## Stage 34 — Talking with residents

Owner request: talk with NPCs in the game, with an unobtrusive and easy interface, a debug mode, varied faces from the procedural characters, and time that stops during a conversation with visual effects. See PROJECT_CONTEXT.md, Stage 34.

| Key | Effect |
|---|---|
| Enter | Within 2.2 m of a resident: start talking. In a conversation: send the line, or show the rest of a reply |
| Esc | End the conversation |
| F1 | In a conversation: show or hide the debug panel |

- `game/chronicles_game/src/talk.rs`: conversations with the residents' minds, keyboard capture, the background start of the local voice, the template fallback, and the time stop.
- `talk/look.rs`: camera shot, depth of field, colour grading, key light, letterbox, mood vignette, ripple, panel, prompt and debug panel.
- `talk/mood.rs`: a face for every stance and emotion, the stance labels and the vignette tints, and letter-driven lip shapes.
- `talk/preview.rs`: `--talk-preview` and `--capture-talk`.
- `face.rs` / `figure.rs`: `Expression`, a separate lip mesh, residents turning to each other, and expression easing on real time.
- `soundscape.rs`: nature sounds fall while time is stopped. `viewpoint::sync` takes the conversation shot.
- `chronicles_game` now depends on `chronicles_voice` (path dependency, nothing downloaded).
- Fixed three clippy lints in earlier code (`hydro/world.rs` range check and `const` thread-local, `silhouette::sync` argument count) so the workspace passes `clippy -D warnings`.

Tests:

- `chronicles_game`: 159 pass, the whole suite. New:
  - talking holds the world still, and the mind answers without a voice: the tick does not move, the player does not walk while typing, the bond changes, and the world goes on after Esc;
  - the partner faces the player and moves its lips while speaking;
  - typed spaces survive key by key; text is kept to the font;
  - every stance and feeling has its own face within range; letters shape the lips;
  - debug faces are found by name in either language; overlay textures fade from a clear centre;
  - extreme expressions keep eyes and lips finite at slider limits.
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- The game ran with `--capture-talk` on an RTX 3050 laptop: the local model answered in 10 s, in Indonesian and aware of the rain.

## Stage 34.1 — Quicker replies, and each person's own pace

Owner request: faster replies, with memory and the graphics card given to the model; the far world hidden in the conversation shot; a thinking time for each person, long for the slow but not too long, with satisfying answers from the sharp; a base of at most 2 s before a person speaks. See PROJECT_CONTEXT.md, Stage 34.1.

- `crates/chronicles_voice`: streamed answers with the gesture and reply first (`ask_streaming`, `partial`, `schema_text`, `encode`); `Voice::heard`, `cancel`, `prime` and `up`; a read-ahead dropped when other work waits; llama-server started with flash attention and an 8-bit key/value cache, with a fallback; `examples/pace.rs` measures the pace.
- `crates/chronicles_mind/src/wits.rs`: quickness, the thinking pause, the speaking pace, and a `Mind:` line in the dossier.
- `talk.rs`: the pause before a reply, the reply spoken as it arrives and finished in place, the voice started at world load, dossiers read ahead, typing ahead, timing in the debug panel and the log. `talk/mood.rs`: a thinking face.
- `talk/look.rs`, `viewpoint.rs`, `water_view/mirror.rs`, `daylight.rs`: in the settled shot, a far plane 60 m past the face, fog to the horizon colour, a smaller sky dome, two short shadow cascades, and no reflection rendering; 24 frames a second while the voice works.
- `talk/preview.rs`: the capture waits for the voice like a player, then sends a second line.

Measured in the game on an RTX 3050 6 GB laptop (`--capture-talk`): Sena (sharp, pause 1.07 s) began both replies 1.0–1.1 s after the line, against about 10 s before. Generation ran at 37 tokens a second in the game and 48 alone. Graphics memory peaked at 4.1 GB of 6 GB.

Tests:

- `chronicles_voice`: the schema asks for the gesture and reply first; a reply is read while still being written; a streamed reply is heard before the reading and can be stopped; the integration tests now expect streaming.
- `chronicles_mind`: most people are ordinary, the slow take longer but not too long; each kind of mind is described to the voice; a person takes a little more or less time over each line.
- `chronicles_game`: the listener thinks for their own pause, then speaks at their own pace; a reply spoken as it arrives is finished in place; a thinking face looks up, and a slow one frowns harder; the shot systems ask for disjoint data.

## Stage 34.2 — Residents who come to ask for help

Owner request: residents start conversations too, asking the player for help when they have a difficulty the player could ease and know the player well enough to ask. Examples: a shy lover asks a friend of both to put in a word; a spouse asks for food from the market or an eye on the children. It must fit each resident's situation and must not be frequent enough to interrupt play. See PROJECT_CONTEXT.md, Stage 34.2.

- `crates/chronicles_mind/src/favour.rs`: what a person would ask (`Plea`: matchmaking, an errand, childcare, mending after a storm, peacemaking, solace), how much they want to, the favour and the answer kept in the society, promises kept or broken, and the asker's first line in both languages.
- `crates/chronicles_mind/src/dialogue/mod.rs`: a conversation the listener opens, with the plea in the voice's brief; the player's yes or no is read from the line's acts.
- `game/chronicles_game/src/talk/hail.rs`: when a resident may walk over (not in the first 90 s, at least 4 min between visits, 45 s after a conversation, once a game day per person, never in dangerous weather or while the player is busy), the wait beside the player, and promises kept outside a conversation (food bought at the stall, a while spent at the asker's home).
- `talk/preview.rs`: `--plea-preview` and `--capture-plea`.

Tests: a shy lover asks a friend of both to put in a word; a spouse asks for food or minding the children only when it is needed; strangers do not ask and nobody asks twice in a day; a broken promise hurts and a refusal is not asked again soon; the asker speaks first, hears yes, and the word is carried to the beloved; every plea has an opening and a description in both languages.

## Stage 35 — Faces that change with the words

Owner request: many variations of every expression, with each character's smile, laugh, sadness, anger, fear, love and jealousy drawn from their own seed; the coded face rig driving an expression for every line; and residents who speak with one face, change it and go on, or speak, stop a moment to think with a face, and go on, each according to their own state. See PROJECT_CONTEXT.md, Stage 35.

- `crates/chronicles_mind/src/dialogue/perform.rs` (new): `Cue` (27 faces plus a nod and a head shake), `plan` turns a reply into words and marks (face, strength, pause), `expressiveness`, `thinking`, `bearing`, `first_face`.
- `dialogue/brief.rs`: the voice is asked to write face tags in its reply, and each turn names the face the person likely begins with. `dialogue/mod.rs`: `Outcome.performance` and `Conversation::perform`.
- `game/chronicles_game/src/face.rs`, `face/rig.rs`, `face/skin.rs`: new rig controls `sneer`, `press`, `pout`, `stretch`, `blush` and a head turn, nod and tilt.
- `talk/style.rs` (new): each person's own version of every face, from their profile seed, and the face's motion (laughter, sobs, trembling, glances, a wandering gaze, nods).
- `talk.rs`: a reply is spoken mark by mark; it waits at pauses, changes face where the plan says, and crossfades at the person's own speed. `talk/look.rs`: face names in both languages for `/e`; `talk/mood.rs`: the stance presets moved to `perform` and `style`.
- `studio.rs`: **E** in the F2 studio cycles all 27 faces as the resident's own.
- `talk/preview.rs`, `main.rs`: `--expression-preview` and `--capture-expressions`.
- `chronicles_voice/src/bin/talk.rs`: `--debug` prints each reply's performance script.
- Fixed `collapsible_match` (`dialogue/mod.rs`), `large_enum_variant` (`talk.rs`) and `too_many_arguments` (`overlay::readout`).

Tests:

- `chronicles_mind`: 47 unit tests (11 for `perform`) and 14 dialogue tests pass. New: tags and stage directions name faces in both languages; a reply keeps its words and opens with a face; faces change with the words when the voice gives none; a face that does not fit the person is changed into one that does; a voice that only opens with a face still changes face with the words; a reply can change face and stop to think in the middle; the slow stop to think longer than the sharp; the voice paints faces into its reply and the mind keeps only the words.
- `chronicles_game`: 191 pass. New: every face has a few kinds and only the head moves for a nod; every face of every person stays within the rig; each person smiles their own smile and laughs their own laugh; laughter and sobs move the jaw only between words; the shy look away and back and a thinker's eyes wander; a nod moves the head and then stops; a reply waits at its pauses and changes face where it is written; the listener changes face mid-reply and stops to think with closed lips; the new rig controls move what they name and nothing at rest.
- `cargo test --workspace` passes. `cargo clippy --workspace --all-targets -- -D warnings` reports only `manual_range_contains` in `hydro/lod.rs:37`, which predates this stage.
- In the game (`--capture-talk`, RTX 3050 laptop, Qwen3-4B), Sena began both replies in 0.8–1.0 s after a 1.07 s pause. The first reply went calm, grateful, curious, a 0.6 s thought, then on.

## Stage 48 — People who move like people

Owner request: motion for residents and player as in a recording of a human, idles that differ from person to person, no flat faces, a walk and a face that suit mood and situation, breath, turns that nobody is simply rotated through, and a smooth way from every movement to every other. All of it is computed; no recording is played back.

- **Turning** (`crates/chronicles_motion/src/swivel.rs`): a turn gathers way, has a top speed and slows down before it arrives. Eyes and head go first, then the shoulders, then hips and feet. Player, walkers, standing and stiff people have their own measure (`Manner`).
- **From one thing to the next** (`person.rs`, `actor.rs`): setting off and stopping are changes with a glide of their own, also in the middle of a gesture. The hips used to jump 12 cm in 0.1 s whenever somebody began to walk; they now leave the leg they stood on by a spring. The learned layer fades instead of stopping, and leaves hands alone that rest somewhere.
- **Breath**: it lifts shoulders and head in everybody at all times, and the whole back heaves in whoever has run or carried.
- **Idles**: weight, hands, glances and small habits change more often and differ by seed. People look about while walking.
- **Mood and situation** (`game/chronicles_game/src/talk/airs.rs`): when nothing in particular moves somebody, their face, bearing, step and gestures follow from what they do, lack and are, from the rain and the hour. A load sets the teeth and then tires. Gestures that leave the legs free go on in walking (`Act::strolls`).
- **Two people**: whoever is touched holds still, and an arm that strikes swings its elbow round sooner. The knife test measures from 0.15 s after the hit instead of 0.10 s, and a kiss on cheek or brow may be 3.0 cm off instead of 2.6: which leg somebody stood on before now changes more often.
- **Gowns** (`skirt.rs`): the cloth over a thigh no longer stands out like a shelf at the height of the hips in a brisk walk. The test against a leg left out how high a point was, so the knee pushed out all that hung straight above it. Now cloth is pushed by what is level with it. In front it stood up to 15 cm beyond a straight line from belt to knee at 1.9 m/s; it is 5 cm now (`tests/gown.rs`). The leg under the cloth also has a calf now: in the back swing skin used to show through the folds above the hem.
- **Tests**: any movement to any other without a leap, the head leads into a turn, every activity shows on the face, rest and food are seen, a load wears out.

## Stage 39 — Seeded procedural worlds, living NPCs, world saves, crowd LOD, and `--debug-001`

Owner request: default gameplay should generate a random seeded world without Aru/Sena/Luma, populated with many living NPCs that have their own daily lives, persist extra NPCs inside the world save file, prioritize optimization, and keep the classic Aru/Sena/Luma world behind `--debug-001`.

- `game/chronicles_game/src/terrain.rs`: `is_debug_001()` and random clock-seeded `LAND` generation (explicit `--seed` still overrides; `--debug-001` & preview/test flags keep `profile::SEED`).
- `game/chronicles_game/src/roster.rs` (new): dynamic `Roster`, `LifeRole`, `ResidentEntry`, thread-local race-free mirror (`sync_active`), `build_procedural_world` (default 16 residents, 4–5 completed procedural houses, distinct era/culture/names with zero Aru/Sena/Luma), and `add_new_npc` (`Insert` key).
- `game/chronicles_game/src/life.rs` (new): autonomous daily routines (`Sleep`, `Morning`, `Work`, `Social`, `Evening`) evaluated every 20 ticks; builders visit active construction sites, others work/socialize and return inside their procedural homes at night.
- Dynamic `Vec` refactor across `folk.rs`, `blood.rs`, `stride.rs`, `growth.rs`, `figure.rs`, `market.rs`, `needs.rs`, `direct.rs`, `identity.rs`, `travel.rs`, `build/mod.rs`, `studio.rs`, `studio/generator.rs`, and `talk/*` (replacing hardcoded 3-resident arrays).
- Crowd performance LOD in `figure.rs`, `hair_motion.rs`, `body_motion.rs`, `tears.rs`, `growth.rs`, and `talk/chat.rs`: distance tiers (0 near full detail, 1 mid staggered 2×, 2 far staggered 4×, 3 culled), max 2 concurrent body-growth tasks, and spatial pre-filter for NPC-to-NPC chats.
- `save.rs`: optional `roster` field persisted to `saves/world-<seed>.json` for procedural worlds (omitted for classic `--debug-001` saves so existing byte-identity guarantees remain unchanged).
- `main.rs`: default random procedural world startup, `--debug-001` classic Aru/Sena/Luma mode, `--residents N`, and `--profile-crowd` benchmark.

## Stage 38 — Procedural architectural blueprints, AI composer, animated construction, and enterable interiors

Owner request: procedural code-only village buildings designed first on an architectural blueprint ("blue paper") like *The Sims*, automatically arranged/adapted by AI to match era and culture (deferring resource costs for now), animated through era-appropriate construction phases before completion, with real walkable interiors for both player and NPCs — prioritizing optimization.

- `crates/chronicles_build` (new, Bevy-free):
  - `blueprint.rs`: 10 × 10 m grid `Blueprint`, `RoomKind`, `WallEdge`/`WallKind` (`Solid`, `Doorway`, `Window`, `Arch`), `RoofStyle`, interior & exterior `FixtureKind`, BFS connectivity validation, and decimetre `WalkRect` wall colliders with open 0.7 m doorways.
  - `style.rs`: `ArchitecturalStyle` covering all 10 real-world `Era`s × 6 `CultureKey`s (foundations: earth ring, stilts, stone plinth, brick footing, concrete slab; scaffolding: sapling poles, timber poles, timber planks, steel tubular; roof profiles, glazing, palettes).
  - `architect.rs`: deterministic AI architectural composer (`generate_house`, `adapt_to_era_culture`, `apply_proposal`) completing walls, exterior/interior doorways, era-appropriate windows, room furnishings with walkway clearance, exterior fixtures, and Indonesian architectural notes.
  - `construction.rs`: 5-stage era-adapted construction progression (`SitePrep` → `Framing` → `WallsAndOpenings` → `Roofing` → `Finishing` → `Complete`) with site cordon during construction and open interior on completion.
- `game/chronicles_game/src/build/` (new):
  - `mod.rs`: `VillageBuild` plugin, `B` shortcut to open Blueprint Mode, live translucent 3D terrain ghost, shared material handles (1 opaque + 1 ghost pair), 12 Hz quantized mesh updates during construction (0 rebuilds once complete), O(1) Sims-style roof cutaway when inside, distance-culled shadowless interior lighting, `--build-preview`, and `--profile-build`.
  - `mesh.rs`: code-only procedural `shell` + `roof` welded meshes (foundations, stilts/plinths, era scaffolding, timber/log/brick/modern walls, open hinged doors, shuttered/glazed windows, 5 roof profiles, interior furniture & exterior props).
  - `ui.rs`: Prussian-blue Sims-style 10 × 10 drafting sheet + Era/Culture/Roof/Tool/AI panel with strict dirty-flag updates.
  - `ai.rs`: optional non-blocking local LLM architectural consultant (falls back cleanly to deterministic AI when offline).
- Integration: `direct.rs` & `planet.rs` (wall collision + elevated interior `ground_y`), `cinema.rs` (cursor release in Blueprint Mode + wall camera collision), `folk.rs` (NPCs shelter inside completed village buildings via doorways), and `save.rs` (backward-compatible optional `buildings` ledger).

## Stage 37 — Feelings learned from actors, and voices with levels of detail

Owner request: learn from recordings how anger, sorrow, joy and pain are spoken, keep the characters' own voices, and spend little on it, with levels of detail for voices.

- **`tools/voice/acting.bin`** (155 kB): what six Indonesian actors share in six feelings, learned through the unchanged networks of Supertonic 3 from 491 recordings under CC BY 4.0. It is added to the voice of whoever speaks and costs no work while they do. See `tools/voice/README.md`.
- Strong feelings break a line at every sign and are silent for longer. In a long sad line the silences went from 12% to about 28% of the time; the actors have 26%.
- **Four levels of detail** (`Detail` in `voice/human.rs`), see FACE.md. Work for each second of speech on the development machine: 78 ms for residents among themselves, 102 ms for ordinary talk, 127 ms with feeling, 221 ms for tears, pain, terror and rage. Before, every phrase but the first took 221 ms.
- **Residents who talk with each other are heard** within 12 m, one voice at a time. The player's talk and every cry take the word from them.

- **Stabbed, and quieter.** The scream is 6.6 dB and the wounded line about 5.5 dB softer than before. The line stammers, breaks off, bubbles and is coughed through (`Blood` in `voice/strain.rs`). A recogniser no longer understands every word of it; the caption shows them.

Open: whether the feelings sound natural is for the owner's ear. Laughter is the least clear (93% of the letters). The actors never recorded pain; it is mixed from fear and anger. A film in the public domain was searched for screams and gave none that could be told from its music, so the cry at a stab is unchanged.

## Stage 36.9 — Room to talk, sound that stays, and a voice in pain

Owner request: two who go through each other, the sound of the game that disappears after a stabbing, and a wounded voice that is hoarse, natural and strong.

- **Talks opened from too near.** The one spoken to stepped back 0.6 m at most, and not at all if both stood in one place or something was behind them, while the player's figure went back to its own place. Now both make room (`bearing::Room`): each goes half the way, or one of them all of it, or to the side, wherever there is ground. From 0.34 m they are 1.17 m apart after a second.
- **Silence after a stabbing.** One cry in six held a single sample that was no number, and the echo of the room kept it for good. The cry no longer makes one, and `Reader` and `Room` let none through.
- **A voice in pain** (`voice/strain.rs`): see FACE.md. All voices are also about 1.6 dB stronger.
- Kisses on a cheek or the forehead wait until the heads have arrived.
- `--capture-knife` also takes `--gap=N` (a talk from N tenths of a metre) and `--deed=N`, with `--sena` and `--in-talk`.

Recordings from games and films are not used: they belong to their makers and actors, and the repository is public under the GPL. The scream collections that were looked at (VIVAE, Nonspeech7k, Deeply) are for non-commercial use only, which does not go with the GPL either. (Stage 37 found two corpora of actors that are free, and trains without the model's own code.) Open: whether the voice is natural enough is for the owner's ear. By a rough measure a nose still sinks up to 2.5 cm into the forehead it kisses.

## Stage 36.8 — A camera for the mouse, and blood that runs and is thrown

Owner request: keep the film camera as the camera of the game, move it with the mouse and zoom with the wheel, a cry only at the stab, and blood as real as the tears that also splashes.

- `cinema.rs`: the mouse takes the camera round the player and up and down, the wheel from 1.4 to 12 metres. It stops before the stone house, stalls, wells, beds and the ground. Trees and people do not stop it. In the close scenes the mouse takes over from the automatic angle.
- The window keeps the pointer while the game is played. **Esc** gives it back, a click takes it again. Conversations and the studio free it by themselves. **K** still shows the view from above.
- **WASD** goes by where the camera looks, at any angle, and slides along walls (`Control::roam`). In the view from above the keys mean what they did.
- One cry when the blade goes in, then the spoken line, then silence.
- Blood runs, drips, splashes and shines: see BODY.md.
- `--capture-knife` also takes `--turns`, `--fine`, `--near`, `--face` and `--luma`.

The whole scene took 42 to 48 s to play and photograph, as it did before; the splash itself has not been measured alone. Open: the mouse has been checked in tests and through a scripted camera, not by a hand in a running window. Blood in deep shade is very dark, and a crowd has not been measured.

## Stage 36.7 — Closer touches, a camera like a film, and the knife

Owner request: finer and smoother animation for two people, a cinematic camera and world while playing, and killing with a knife: a place to choose, blood, pain and feelings that depend on the character, a frightening aftermath, dead eyes, and blood that reaches the ground and the river. Blood only, no gore.

- Hugs and kisses begin with a look and a hand, lean and sway together, and end in a slow letting go.
- `cinema.rs`: a camera low behind the player that goes near when two people touch or a knife is drawn, slows time at the blow and looks for the side from which the victim's face is seen. **K** switches between it and the view from above.
- `cinema/film.rs`: glow, split tones, grain, soft edges and depth of field. After a killing the colour drains except for red, the picture beats with the heart and doubles.
- `soundscape/dread.rs`: the blow, the fall, heartbeat, ringing ears, breath and a low hum, all made in code.
- `talk/blade.rs`, `blood.rs`, `together/stab.rs`: see BODY.md. `talk/cries.rs`, `voice/cry.rs`: see FACE.md.
- `--capture-knife` plays it all and writes pictures to `target/knife-preview`. `--at-river`, `--only-love`, `--only-walk`, `--place=0..6` and `--no-film` change what it plays.

Measured on the development machine (RTX 3050 laptop, development build): the blood takes 0.03 ms of a frame, 0.2 ms in the slowest twentieth. The same 1200 frames of the scene took 20.0 s with the film camera and 21.5 s without. The two show different pictures, so this only says that the film costs no more than it saves. A cry is ready about 0.28 s after it is asked for. Open: nobody but a measuring program has listened to the cries yet, the cries and voices are not accepted as natural, a crowd has not been measured, and a killing is remembered by those who saw it and they run, but nobody comes to judge it.

## Stage 36.6 — Smoother hair, muscles and movement in the studio

Owner request: hair as smooth and tidy as in the references, softer collar bones, belly muscles that follow the slider, and the body's movement back in the studio.

- People in the studio breathe, gesture, walk and run again. Movement on the Body page chooses what they do.
- Muscle tone shapes the belly, chest, back and arms in the mesh and draws the furrows between them in the skin shader. Fat and age cover them.
- Outfit chooses the clothes. A short top and an open waistcoat with jeans are new and bare the belly. Residents keep what they were born to wear.
- Hair is combed: even colour, finer strands, one band of light, fuller fringes without gaps, a closed parting and front locks cut in layers.

Measured on the development machine (RTX 3050 laptop): building the hair takes 3.0 ms instead of 2.2 ms, once per change, with about a fifth more vertices. The graphics load in a portrait was 42 to 44 % against 40 to 43 % before, close to what two runs differ by. The skin shader takes 3 to 4 s to compile at the first start after a change, and the skin is missing until then. Open: a boot can cut through the leg of the jeans in a long stride, and crowds have not been measured.

## Stage 36.5 — Clothes, proportions and hair

Clothes are cut and sewn as a mesh of their own (`wear.rs`) from eight woven fabrics (`cloth.rs`) and no longer painted on the skin. The covered skin is left out. Shoulders, arms, waist, hips and legs have new proportions, the shoulder has a new joint table, and the head is five hundredths smaller. Collarbones, the notch between them, shoulder blades and knees show, less on the fat and more on the thin. Eight cuts of hair join the nine, among them braids with ribbons. Portraits have a side light and a grey backdrop. Saves are unchanged. Residents nobody edited look different, since their cut is drawn from a new list.

Checked at −90 and 90 in weight and at 85 years, with every cut, in the studio and in a talk. The spiky and tousled cuts were then rebuilt as wedges that lie over the head like tiles and lift off it at their points, and thin shadows on skin are softened. Open: hands sometimes miss the cheeks by a few centimetres, and crowds have not been measured.

## Stage 36.4 — Finer skin, eyes, lashes, brows and hair

Owner request, with pictures of a character from another game as the measure: skin and proportions of that level of detail, more of it around the eyes, and finer, softer lashes, brows and hair. The pictures set the level, not the likeness. Everything still comes from the seed and the sliders.

- `face/rig.rs`, `features.rs`, `skin.rs`: smaller eyes and irises, a slimmer nose with a round ridge, fuller lips and a narrower mouth, lower and wider brows, softer colour in the sockets, shade under the hair and under the upper lid.
- `portrait.rs`: strands, lashes and brow hairs are drawn by the shader, for every sample of a pixel. Highlights along the strands, light under the skin, grain, uneven colour, the fold of the lid, fibres of the iris.
- `face/hair.rs`, `hair_motion.rs`: tangents along the locks, also while they move. The cap on the skull has the material of the locks.
- `surface.rs`: the neck ends in the tone of the body, which removes a jagged seam. A smaller pupil.
- `studio.rs`: `--capture-portrait` also shows a man and two old people.
- Median CPU work per update, on an i5-12450HX: head 1.77 to 1.90 ms, eyes 0.107 to 0.113 ms, building the hair 1.57 to 1.65 ms. Triangles of the hair are unchanged.
- Hair and lashes cast shadows strand by strand (`portrait.rs`), in portraits (`viewpoint.rs`) and settled conversations (`talk/look.rs`), where the sun's shadow map now goes to the people. Light under the skin no longer turns blue where such a shadow ends.
- The outline of the hair is round: the rows of a lock lie closer together over the head, and strands thin out at the rim. No triangle was added.
- Not there yet beside the pictures: long locks still bend in visible steps where they hang, and a small dark gap can show at the hairline under a fringe.

## Stage 36.3 — Voices learned from people

Owner request, after no voice made by rule sounded natural enough: use an open AI voice, many voices blended by seed, expressive, optimised in Rust, and never out of step with text and animation. The owner approved the download of Supertonic 3 (Supertone, OpenRAIL-M, 401 MB).

- `crates/chronicles_speech` (new): runs the model without ONNX Runtime. Its output differs from ONNX Runtime by less than 0.00012 at the most. Only `serde_json` is needed.
- `talk/voice/human.rs` (new): a mixture of the model's voices for every seed, moods, phrases taken from a reply that is still being written, letter times for captions, lips and tongue. `stream.rs`: its place on the thread "npc voice". `voice.rs`, `room.rs`, `soundscape.rs`: the device gets 48 kHz.
- `tools/voice/setup.ps1` and `README.md` (new). The model is not committed. Without it the game speaks as before.
- The studio has the engine **AI**, which is the usual one once the model is there. `--voice-say` speaks lines into files. A conversation shows "Suara dibuat AI".
- Measured on an i5-12450HX with four threads: a phrase is heard 0.12 to 0.17 s after its first sign has been written, up to 0.21 s while the game runs beside it. Eight steps need about a fifth of the time that the speech lasts. The model adds about 0.4 GB of memory.
- An Indonesian recogniser misheard 0 to 2.4% of the letters in ordinary sentences, against about 22% with the engines by rule. Letters appear 20 ms from where it hears them, nine in ten within 50 ms. It cannot say whether a voice sounds natural. The owner listened to six people in seven moods on 23 December 2026: the voices stay for now, but are not yet as natural as wanted.
- The recogniser, its scripts and its measurements are not part of the repository.

## Stage 36.2 — Two more speech engines and a sound generator

Owner request: speech that is clear, moves naturally and is neither halting nor singing, by code alone, compared fairly with the engine there is; and a page in the studio to give a voice by its seed and to hear it say what is typed.

- `talk/voice/{spell,speech,mouth,formant,stream}.rs` (new): Indonesian spelling to sounds, planning by phrase, continuous movement, an LF source with moving resonances, and a hybrid with the tube. `talk/voice/{lab.rs,lab.html}` (new): `--voice-lab` writes the page to compare them on.
- `talk/booth.rs`, `studio/sound.rs` (new): the voices given in the studio and the page **Voice**. `save.rs`: the optional `voices` field. `main.rs`: `--voice-lab` and `--capture-voice`.
- The tube remained the engine of the game. `CHRONICLES_VOICE=forman` or the page **Voice** changes it.
- Measured over eight calm sentences of a woman: the range of the pitch is 4.9 semitones instead of 12.1, and it turns 3.1 times a second instead of 6.2. Work is 0.35% of one core at 24 kHz, and the first block is ready 0.2 ms after the words, without the delay of the sound card. The hybrid needs four times as much and turns more often. Nobody but the owner can say whether it sounds natural.
- A shouting woman first ran into the limiter with 8.5% of her samples. A soft compressor before it left 0.07%.

## Stage 36.1 — The generator shows the body, and speech has a rhythm

Owner request: see the body's movement in the expression generator, and a voice that sounds less like a robot.

- `studio/generator.rs`, `studio.rs`: an expression is shown on the whole body. **Face**, **Body** and **Replay**, keys **H** and **P**. Another seed begins its movement at once.
- `talk/voice/prosody.rs`: words differ in weight, length and height, and long sentences fall into groups.
- The owner wants no speech model: voices stay procedural, each from the seed of its resident, and women and men must be told apart.
- `talk/voice/tract.rs`: the length of throat and mouth varies freely between people. Before, it was rounded to one of two sizes, and some women had a man's. The wave now runs at the speaker's own rate.
- `talk/voice/synth.rs`: the folds shut firmly, so that vowels ring up to 4 kHz where there was only hiss. Less hiss, softer bursts, a melody of 6 to 8 semitones instead of 3 to 4, soft endings, creak at the low end of a sentence. The folds move at the full 24 kHz, and high sounds leave through the lips instead of ringing on.
- `talk/voice.rs`, `articulation.rs`: the tongue glides from sound to sound, open vowels last longer than close ones, neighbouring consonants share their time, and no two vowels last quite the same.
- Measured beside samples of VocalTractLab (GPL-3.0), the owner's voices were clear but hardly moved. Lips and tongue now overlap from sound to sound, pitch and loudness move more, and feelings act on mouth, melody and endings, towards the manner of a voice actor.
- `talk/voice/room.rs` (new): faint echoes from the ground and surroundings, a little different in each ear.

## Stage 36 — Bodies that feel, touch, fall ill and grow old

Owner request: a rigged body with natural, connected motion for every feeling, breath under everything, tears, several feelings in one reply, every sentence remembered, the same between residents, hair that is tied and let down, touch between two people, wounds, illness, fainting, weight and age from 18 to 100. See PROJECT_CONTEXT.md, Stage 36, and BODY.md.

- `crates/chronicles_motion` (new): rig, skin weights, breath, walking and running, 58 gestures, touch between two bodies, pain, fainting, cloth of the skirt. The leg solver and the contact plane of `game/chronicles_game/src/gait.rs` moved here and that file is gone; what it promised is tested in `tests/feet.rs`.
- `tools/bind_body.py` and `body/weights.rs` (new): the weights of the whole skin.
- `body_motion.rs`, `stride.rs`, `body/build.rs`, `growth.rs`, `tears.rs`, `hair_motion/shape.rs` (new): the living body in the game, two who move as one, weight and years, tears, ways to wear hair.
- `talk/{bearing,stage,together,chat,ailing,alarm}.rs`, `studio/life.rs` (new): what a feeling does with the body, everybody's part in a scene, touch, residents' own talks, wounds and illness, running to see whether terrible news is true, the Life page.
- `chronicles_mind`: `body.rs`, `dialogue/{touch,passage,among,news}.rs` (new); `memory.rs` keeps every line with its tone; `rules.rs` is version 3.
- `save.rs`: the optional `hair` field (who wears it tied). Weight, years, wounds, illness, words and bonds are part of the village's own save.
- Fixed on the way: a new mesh appeared one frame before its clothes did (`figure::announce`); someone who had stopped went on turning; lines round the neck where head and body meet.
- The figure now gathers pace and slows down, and steps round people, also round those who lie on the ground. For a moment it is drawn up to half a metre behind its committed place, a runner up to 0.9 m.
- `folk.rs`: whoever is on the way to somebody does not turn aside to bed or well, and runs from the first step on, also round an obstacle.

Tests: 785 pass and none fails: 345 of the game, 440 of the other crates, 45 of them for the new motion crate. Four that only measure or print are ignored. Clippy with CI's settings finds nothing. An older finding in `hydro/lod.rs` and one in `talk/voice/synth.rs` were put right on the way. Gestures, touches, falls and bodies of different years and weight were drawn in a test renderer or filmed in the running game, and judged by eye. Three conversations were held in the game with the local language model.

## Stage 35.1 — Expression generator in the character studio

Owner request: an expression generator in the character studio, where every expression has its own seed that marks the character, and that seed can be changed to decide what expression the character holds.

- `game/chronicles_game/src/talk/seeds.rs` (new): `Seeds`, a number from 0 to 999999 for each of the 27 faces of each resident; `natural`, the one they are born with.
- `talk/style.rs`: every trait of an expression is drawn from its own seed. A seed takes two of the expression's kinds, now bolder, and two of 21 habits that suit it. `blend` names them, `another` draws a seed that is seen to differ, `replay` says when a laugh starts over.
- `face/features.rs`: a lowered brow follows the ridge it lies on, so no skin comes through it.
- `studio/generator.rs` (new): the panel beside the Face section, its keys and mouse, and the history behind **Back**.
- `talk.rs`: `faces` now also shows the studio's chosen face, and `persona` gives everyone their seeds. `figure.rs` no longer has a preview path of its own.
- `save.rs`: the optional `expressions` field.
- `main.rs`: the panel's systems and `--capture-generator`.

Tests:

- `chronicles_game`: 221 pass. New for the seeds: everyone is born with their own for every face; a given one stays with its owner and its face until taken back; they are saved by the name of the face, damaged ones are refused and older saves leave everyone with their own; a seed given in the studio is the face they show in life.
- New for the expressions: a seed takes two kinds of a face and two habits; the seed alone tells the expression, and another is seen to differ; two seeds are told apart at a glance; no seed makes another feeling of a face, over 500 seeds of each of the 27; a brow drawn down stays in front of the skin.
- New for the panel: a seed is typed, stepped, drawn and taken back; it belongs to one resident and one face; the panel takes no keys while hidden; it shows every seed and marks the changed ones; everything fits the window and every button answers for itself.
- `--capture-generator` was run on an RTX 3050 laptop at 1280 × 720 and 960 × 540. The panel stays clear of the face in both. All 81 faces the three residents are born with, and a sheet of random seeds for every expression, were looked at side by side.
- The depth lookup under a brow fell from 0.50 to 0.20 ms in the test build. It reads twice as many points, but skips the skin that the brow does not cover.
- `cargo test --workspace` passes: 560 tests. `cargo clippy --workspace --all-targets` reports nothing in the code of this stage. It reports `manual_range_contains` in `hydro/lod.rs:37` as before, and five argument-count and type-complexity lints in the uncommitted body and studio work (`studio.rs`, `studio/panel.rs` and `figure::populate`).
## Water simulation LOD

The direct control mode activates litre-based flow on remote continents and coasts. Use `cargo run -p chronicles_game -- --seed 42 --river-preview`, then F6 to inspect surface litres, soil litres and the update interval at the player. F12 cycles accelerated weather. Shift+F12 restores automatic weather. The simulation pauses with the game and during conversations.

| Area around the resident | Volume representation | Update cadence at 1× |
|---|---|---|
| Central 5 × 5 tiles | Litres per m² | 0.5 s |
| Next ring through 7 × 7 | Litres per m² | 2 s |
| Outer ring through 9 × 9 | Litres per m² | 6 s |
| Recently unloaded tiles | Surface and soil totals per 16 × 16 m tile | Reconstructed on return, with four game hours of recovery |
| Remaining planet | Regional drainage and climate, sampled to the nearest litre per m² | On demand |

`--profile-watershed` also times the litre solver for stationary, moving, wet and long-distance workloads. It checks the budget after each step. These CPU timings exclude the renderer and other world systems.

## Stage 33.9 — Worldwide rivers, flooding, erosion and forest recruitment

Run `cargo run -p chronicles_game -- --seed 42 --river-preview` to visit a river on another continent. The preview uses the `saves/river-preview` directory. F6 shows local depth, estimated discharge, root-zone moisture and signed bed change. Walk along the river or use Page Up to explore. F12 cycles through the accelerated weather demonstrations. During monsoon, water can spread beyond the channel. Drought drains the channel while preserving erosion. Shift+F12 restores automatic weather. F11 remains visual only.

The original watershed retains detailed litre-based routing. Other regions use a seeded downhill drainage graph and estimate runoff from local climate, recent rain and upstream area. Bank wear and tree recruitment depend on elapsed simulation time. Re-entering a region reconstructs its state, including periods without a player nearby. Background forests use deterministic seed cohorts. Harvested trees and individual established sites retain their saved identities.

Run `cargo run -p chronicles_game -- --seed 42 --profile-watershed` to compare repeated sampling of the same 81 × 81 surface with and without the moving window. The command checks equal results and builds a terrain and water mesh in memory. It reports separate CPU times for sampling, a stationary window, one-tile crossings, rain changes and 300 km jumps. These measurements exclude GPU rendering and the full simulation tick.

The regional water renderer skips dry tiles. It reuses the sample window for depth, bed and current. A forced cyclone contributes additional runoff only in eligible tropical regions exposed to warm coastal water. Use monsoon for a flood demonstration on inland rivers.

## Stage 33.8 — Planetary travel and seed dispersal

The procedural cylinder now spans 40,075,264 m around the equator and 20,003,840 m from north to south. Longitude wraps at the date line. Polar travel stops at the boundary. The layout of continents, ocean, elevations and vegetation depends on the world seed. The original 256 m square retains its editable watershed, village, local climate demonstration and detailed hydrology.

| Control | Effect |
|---|---|
| WASD | Walk or cross the sea with an automatic wooden skiff |
| Page Up / Page Down | Change debug travel speed by factors of ten from 1× to 1,000,000× |
| Home | Return to the starting point at normal speed |
| F6 | Show the panel with latitude, longitude and speed multiplier |
| F5 / F9 | Save or restore the global position. Loading resets the speed multiplier |

Accelerated travel skips intermediate collision checks. At 100× and above, distant woodland detail returns when movement stops. At maximum speed a straight east–west circuit takes about 20 seconds of simulated frame time. A translucent silhouette follows the player behind opaque terrain.

Run `cargo run -p chronicles_game -- --seed 42 --expedition-preview` to start on a distant continent. Use `--ocean-preview` instead for a crossing. Each preview uses its own save directory.

Every four game hours, adult trees can seed new sites downwind. The watershed carries seeds along currents and deposits them on banks. Viable sites grow through the existing sapling stages and eventually produce wood and seeds. The save holds up to 4,096 new sites. See PROJECT_CONTEXT.md for simulation boundaries.

## Stage 33.7 — Circumnavigation, climate and forest succession

Stage 33.7 introduced a 256 m test circumference, expanded in Stage 33.8. At normal speed a full calendar day lasts one real hour. The market and patrol previews keep their original demonstration clocks.

Run `cargo run -p chronicles_game -- --seed 42` to play a specific world. Each non-default seed uses its own player save. Run `cargo run -p chronicles_game -- --seed 42 --climate-report` to inspect twelve years of climate phases and cyclone starts without loading or modifying a game.

The climate varies with latitude, season, relief, ocean exposure and a regional ENSO signal. The ITCZ migrates, subtropical high-pressure belts suppress rainfall, and circulation changes direction by latitude. Automatic cyclones require conducive ocean and atmospheric conditions. F12 remains an accelerated manual demonstration.

Habitat memory affects ground pigment, grasses, shrubs and tree species. Damaged and harvested forest sites recover through ten growth intervals. Extreme cold, flooding, drought and paving can prevent recovery. Mature sites can supply wood again. The simulation does not grow replacement boulders.

## Stage 33.6 — The village minds in the game

Owner request: connect the NPC minds to the Bevy game, so the residents react to its weather. See PROJECT_CONTEXT.md, Stage 33.6.

- `game/chronicles_game/src/folk.rs`: a 40-person `Society` beside the simulation in the player scenario.
  - It is fed each fixed tick from `weather::Front`, the cyclone `vortex` and `hydro::Water::depth` at the homes, and lives a day per weather day.
  - Aru, Sena and Luma are three of its villagers.
  - Non-player residents take cover at home, flee to dry ground, wait out the weather (bag and own bed only) and rejoin their patrol afterwards.
- `chronicles_mind`: `Nature::braced` makes frequent, small weather reports work. An all-clear lets people out of cover.
- `chronicles_core`: `SpatialState::route()` exposes the committed patrol.
- Saves carry the village (optional `folk` field). Older player saves get a fresh village.
- The panel's inspect line shows the mind's activity, with a `Village` line for the weather and the number of adults in cover.

Tests:

- `chronicles_mind` nature tests: 9. New: a storm that creeps up in 0.5 m/s steps still sends people in, frightens them no more than a sudden one, and the all-clear lets them out to repair.
- `chronicles_game`: 128 pass, the whole suite. Three are new:
  - the cast is deterministic, sex and age fit, and housemates share a household;
  - a cyclone day sends both neighbours into cover while the player's resident is untouched, and after it they walk their own rounds again;
  - the village survives save and load, a damaged village is refused before any swap, and old saves meet a fresh village.
- The game ran for 75 s (one village day) without errors.
- Fixed: `weather::front::tests::mountain_has_wet_approaches_and_a_warm_rain_shadow` had never passed since Stage 33.4, and it was a bug in the climate, not an outdated test.
  - `biome::climate` added the windward and lee terms inside the same clamp as the regional moisture.
  - On the western mountains that regional moisture is far below zero, so every windward slope was clamped to 0.
  - The regional supply is now clamped first; the terms are added after. Windward is now 0.191 and lee 0.003 in the test area.
  - Cells whose supply already lay between 0 and 1 are unchanged, and no zone changed anywhere on the map.

## Stage 33.5 — NPC personality, weather reactions and the bundled local voice

Owner request: install the local model inside the project folder only, develop the NPC personality structure, and make NPCs react to rain, drought, flood and cyclone wind. See PROJECT_CONTEXT.md, Stage 33.5.

- `chronicles_mind/personality.rs`: a `Psyche` per person with 24 HEXACO facets, coping and attachment styles, locus of control, dreads, disasters lived through and self-defining moments. Old saves gain one on load.
- `chronicles_mind/nature.rs`: `Society::weather(Conditions)`. Severity follows the Beaufort scale (WMO), US National Weather Service flood depths and the UK Met Office absolute drought. People shelter, prepare, flee, rescue, watch, pray, fetch water and repair. Homes, crops and health take damage, rulers send relief or are blamed, and great disasters become legends.
- Dialogue reasons, refusals and replies about the weather. `SoulRules` v2 adds `nature` and `personality` proposals.
- `tools/llm/setup.ps1` installs llama.cpp b13559 (MIT, Vulkan) and Qwen3-4B-Instruct-2507 Q4_K_M (Apache-2.0) into `tools/llm`, verified by SHA-256. `chronicles_voice` starts and stops that server by itself and keeps its shader cache and log in the folder.

Tests:

- `chronicles_mind`: 27 unit tests, 13 dialogue tests, 5 life tests (1 ignored) and 8 nature tests. The nature tests cover: no change without a weather report, cyclone shelter and fear, temperament deciding who hides, drought harvests and the return of rain, flight from deep water and learned dread, refusing to go out in a storm, old saves and determinism.
- `chronicles_voice`: 4 unit tests (device choice, finding an install) and 5 against an in-process HTTP server.
- Run with the real model through `talk` on an RTX 3050 6 GB: the server started from `tools/llm`, ran on the NVIDIA card, and stopped with the harness.
- A `chronicles_game` test, `weather::front::tests::mountain_has_wet_approaches_and_a_warm_rain_shadow`, failed here (Stage 33.4 code). It was fixed in Stage 33.6.

Since Stage 33.6 the Bevy game hosts a `Society` and calls `Society::weather`.

## Stage 33.4 — Watershed, mountain climate and windthrow

The main game now simulates runoff on a 257 × 257 metre-sample grid. Rain fills soil and irrigation plots, collects in depressions and can overtop the banks. A dry spell can expose riverbeds and stop the waterfall. The sea maintains its own level. Erosion and coastal abrasion alter the ground separately from digging and filling.

Prevailing westerlies create wetter mountain approaches and warmer, drier lee slopes. The foehn accelerates soil and surface drying on the lee side and increases the response of grass, shrubs, trunks, crowns, airborne leaves and rain to the wind. A moving cyclone bends vegetation and can topple trees along its local wind vector. Tree damage, direction, ground changes and water stores survive saves. Fallen trees remain harvestable at the root. Collision still represents the root, so the length of the fallen trunk does not block paths.

Press F12 to cycle the actual world through monsoon, cyclone, drought and automatic weather. Shift+F12 returns to automatic weather. A forced event affects the saved game and returning to automatic leaves the damage in place. F11 remains a visual override. Press F10 five times from the initial view to inspect the wooded river. F4 shows depth and natural sediment at the target, regional rainfall and flow under the crossing.

Stage 33.7 supersedes the compressed twelve-day weather schedule. Wind exposure uses the generated relief. Snow is visual only. Sediment mass accounting and fully resolved ocean waves remain future work.

## Stage 33.3 — Local weather preview

The landscape game starts in automatic weather mode. Local temperature, moisture, elevation, biome, time of day and seeded regional variation influence the forecast. Rain and snow drift with the wind. Overcast skies soften direct light, fog obscures distant details, and storms produce a branching bolt, a short pulse of light and delayed thunder. Rain wets exposed surfaces and generates expanding rings in water. Wet surfaces dry gradually and snow lingers briefly on upward-facing surfaces.

Press F11 to cycle through rain, thunderstorm, fog, snow, overcast, clear and automatic weather. The asterisk denotes a manual preview, including when the selection would be unusual in that biome. Shift+F11 restores automatic weather immediately. F10 cycles through camera landmarks. The wooded riverbank on the fifth press is convenient for viewing rain ripples.

Manual visual previews do not modify water stores. Stage 33.4 connects the underlying regional forecast to the simulation.

## Stage 33.2 — Daylight, nature sounds and footfalls

In the main game the sun, moon, ambient light, shadow direction, fog and water tint follow the existing day clock. The perspective view also has a procedural sky and stars. A day spans 7,200 half-second ticks, or one hour at normal speed. Use 1, 2 and 4 to change the simulation speed. Pause freezes daylight, and restoring the simulation also restores the time of day. The portrait studio keeps neutral lighting.

Outdoor ambience uses live stereo synthesis. Wind follows the same field as vegetation. Bird calls and insect trills respond to daylight and biome. River sounds, waterfall noise and waves respond to the listener's location. Rain follows the simulated shower. The F10 scenery camera moves the listener to its landmark.

The controlled character's heel strikes trigger different sounds on stone, soil, grass, sand, snow and in shallow water. The game fades sound out on pause and in portrait mode. Press N to mute or unmute and use the minus and equals keys to change the session volume. No imported music, samples or visual art are required.

## Stage 33.1 — Scenery reflections and local river flow

The water renderer uses a reflected camera to draw streamed vegetation, banks, cliffs and stones into a transparent target. The pass shares mesh and atlas handles with the world and uses the same wind deformation. The water shader distorts the result with small waves and mixes it with sky and sun highlights. Fast white water, the vertical waterfall face and the edges of the target fade towards the base water material.

River stones expose an elliptical section at the local water height. A potential-flow approximation slows the current at the bow and accelerates it along the sides. Alternating eddies disturb the downstream surface. Foam traces the combined velocity field of neighbouring stones using midpoint integration. The local surface model takes its incoming flow from the water renderer. It does not feed visual displacements into the metre-scale water budget, saves or navigation.

From the initial isometric view, press F10 once for the waterfall, twice for the estuary or five times for the wooded riverbank. Q and E adjust the zoom. The reflection pass stays off in portrait mode.

## Stage 33 — NPC souls and typed dialogue

New crates `chronicles_mind` (Bevy-free) and `chronicles_voice` (optional local LLM voice through Ollama or an OpenAI-compatible local server, plus the `talk` harness). No cloud API is used. See PROJECT_CONTEXT.md, Stage 33.

These ideas were ported from the Godot repository `reamura87/the-chronicles` and rewritten in Rust:

- Culture and faith profiles that shape names, taboos and the expected speech register.
- Lineage lore with ancestors and legends.
- Gossip with source trust.
- Revenge that is deliberated rather than instant.
- The register rule from the Godot design: a commoner speaking plainly to a noble loses affection, while courtly or polite speech is expected.

Every number lives in the owner-requested `SoulRules` v1 proposal, not in the legacy illustrative formulas.

Tests:

- `chronicles_mind`: 24 unit tests, 13 dialogue tests and 5 life tests (1 performance test ignored). The dialogue tests cover spam caps, register penalties, memory of insults, rumours, anachronisms and minors. The life tests cover determinism, deliberate revenge, rulers legislating, all eras and self-fed households.
- `chronicles_mind` also replays the owner's terminal session: a why-question, an urging, a negated question, a bare order, and a request outside the person's trade.
- `chronicles_voice`: 7 tests against an in-process HTTP server playing Ollama and an OpenAI-compatible server.

No real local model has been run yet. The game does not call these crates yet.

## Stage 32.14 — Wind, falling leaves and water reflections

Tapered grass blades have finer sampling along the bend. The vertex shader keeps the roots fixed and lets tips and seed heads follow travelling gusts. Vegetation and shadow passes share the same deformation. Nearby trees release leaves or blossoms from their branches. Their paths follow the same wind field until they settle on land or water and fade.

Water uses the existing procedural material with a Fresnel sky term, directional highlights and moving ripple normals. Streamed stones contribute their position and dimensions to the water renderer. Near the surface, the flow raises a small upstream wave and splits into streaks that curl downstream. Foam follows the displaced triangles around the stones. A gentle visual drift keeps the main channel moving at equilibrium.

These effects are local to rendering. Water storage, terrain collision, harvesting and save data are unchanged. All materials and geometry are generated in code. No architecture was added.

## Stage 32.13 — Weathered stones and curved grasses

Loose stones, river rocks and boulders share a seeded surface generator. Size determines the number of rings and samples. Adjacent faces share vertices, with area-weighted normals and a continuous disk projection into the crag swatch. Stones at the natural waterline have smoother relief and a darker foot. Surface colour combines mineral seams, grain and moss in suitable climates.

Short grass, meadow grasses, sedges, reeds and lavender use curved, tapering blades. Each blade samples the terrain under its root. Separate stems support rounded reed spikes, small seed heads and wildflowers. Low rosettes use curved leaf margins. Fine grass fibres are generated in the periodic meadow surface before normals and mipmaps are computed.

Indexed geometry shares the existing chunk mesh with the original triangles. Resource anchors, navigation, water simulation and saves are unchanged. No architecture or imported artwork was added.

## Stage 32.12 — Leaf detail and river margins

The foliage atlas has eight additional procedural silhouettes on its last two rows. Folded blades carry a midrib, branching veins and small colour variations. Oak lobes, maple points, narrow willow leaves and five-petalled cherry blossoms share the same two-triangle layout. Both canopy detail levels use the same profiles. Pine and spruce keep their existing sprays.

The landscape samples the local bank slope and long-term waterline for patches of silt, sedges, stone shelves and gravel. Water cells that straddle wet and dry samples receive a finer visual mesh following the original terrain diagonal. Shallow colours respond to the local depth. Bank scatter is decorative, and shoreline rendering leaves the simulation grid, save format and collision data unchanged.

## Stage 32.11 — Open tree crowns and woodland lighting

Eight broadleaf species now grow folded leaf clusters from seeded branch tips and side forks. Gaps in the mesh allow light through the crown at both detail levels. Trunk rings share vertices along twisting grooves. Pine and spruce retain their earlier branch arrangement. Cypress and heather retain a dense crown surface.

Lower sun and fill intensities, cooler shade and softer haze keep the forest legible in sunlight. Removing a resource refreshes the ground tint across nearby chunk boundaries. Crags and stones use the generated relief maps, with patchy moss on upward faces in suitable climates. Small stones along the banks are decorative. A periodic wave field supplies the moving water colour and normal maps. Wind and ripples are visual effects and leave water accounting, movement and save formats unchanged.

The terrain atlas also covers bark. Its albedo, surface normals and cavity shading share the same generated fissures. A separate neutral swatch preserves the vertex colours of small plants. Roots sample the editable terrain along each buttress. Low ferns have bowed stems and alternating leaflets, with size and colour influenced by the local patch.

F10 cycles through the waterfall, estuary, uplands, woodland and river bend before returning to play. The environment uses only generated geometry, textures and shaders. No structures were added.

## Stage 32.10 — Terrain weathering and foliage detail

The cached world grid receives five deterministic passes of downhill runoff, sediment transfer and slope relaxation. The original basin, main paths, banks and coast stay protected. Old harvest identities sample the original relief. Traversal and rendering use the weathered grid. Steep surfaces receive fractured rock faces and talus. Scattered boulders use irregular rings.

Age is a seeded visual cohort. It changes height, girth and branch count at generation time. Near crowns have small folded leaf blades attached to shoots on their existing geometry. Shrub patches follow biome, exposure to water and path clearance. The foliage vertex shader animates crowns and shrubs with a continuous gust field. The shadow pass uses resting geometry. Sun and sky fill are rebalanced and distance fog follows the camera mode. This stage adds no growth clock, runtime erosion, dynamic weather system or new structures.

## Stage 32.9 — Expanded watershed and continuous crowns

The map spans 256 × 256 m. A 5 × 5 chunk window follows the active camera. Resource and collision generation cover the larger bounds. NPC routing tries smaller search corridors before a bounded full-map search. F10 visits the waterfall, estuary, uplands and forest then returns to play. Esc or walking exits the scenic camera. This camera leaves the simulation running and never teleports a resident.

The 16 regions now follow an illustrative static climate model. Latitude, elevation and seeded noise drive temperature. The east-west gradient, noise, water proximity and altitude determine moisture. These values appear in the player HUD. F7/F8 still override visuals alone. The north river crosses a 6.4 m ledge and drains to a southern beach. The outer waterways use authored stage curves with animated flow and foam. Only the original ±40 m basin supports conserved water, irrigation and excavation. Regional water does not exchange litres with that basin.

Broadleaf trees, cypress and shrubs use one continuous deformed surface per crown with two tessellation levels. The extra opaque leaf texture occupies the bottom of the shared atlas. Pine and spruce retain their original whorls, and palms and tree ferns keep separate fronds. Tests cover closed edges, deterministic shape, variation by anchor, regional coverage, channel depth and navigation beyond the old bounds.

## Stage 32.8 — Regional vegetation and canopy revision

The 80 m playable square compresses four climate belts into a demonstration world. Seeded domain warping bends the boundaries. In increasing Z and then increasing X within each belt, the regions are

- Polar, tundra, taiga, alpine
- Plains, western Europe, cherry blossom, temperate forest
- Grassland, Mediterranean, tropical, rainforest
- Badlands, desert, savanna, wetland

Tree growth uses regional species weights and local habitat at each stable resource point. Irregular canopy volumes, surface leaf sprays, arching fronds, rosettes, grasses, flower heads and petal scatter are generated in memory. Six botanical texture families serve sixteen growth forms. Treeless polar sites retain wood as dead snags. Desert cacti, shrubs and dead wood still use the existing wood harvesting rules. Water, weather, walkable heights, architecture and saved inventories are unchanged. F7/F8 cycle the visual override, Left Shift+F8 clears it. The existing --desert scenario defaults to desert and retains its dry water cycle.

## Stage 32.7 — Ground materials and market art

Four repeating surfaces cover meadow, earth, crag and paving. Seeded fields generate 1024 × 1024 sRGB albedo, tangent normals and linear occlusion/roughness atlases in memory, each with five mip levels. The market has a timber landmark with tiled roof, awnings, well frames and bed trim. The slender adult rig has a linen blouse, shoulder straps, high waist, pleated wool skirt and dark boots. The camera boom accounts for the taller landmark. F6 toggles the direct-play HUD.

The house remains a single exterior landmark. Settlement generation, interiors, new topography, GPU profiling and larger regional streaming remain open.

## Stage 32.6 — Code-only flora

Supersedes the Stage 32.5 image-based canopy. The Godot reference is autoload/pixel_art/pa_flora.gd. Oak, pine, banyan, birch, ancient tree fern and willow use biome-weighted selection and seeded architecture. A Rust rasterizer generates 24 leaf sprays with transparent gaps in memory from the world seed. No source image is decoded. Terrain clumps and wildflowers are vertex geometry. Reuse one generated atlas and retain 3 × 3 near and 5 × 5 total chunk windows. Tree anchors and saves are unchanged. CI rejects tracked image extensions. Capture previews outside the repo. Use --flora-preview for oak, pine and birch and --flora-preview --wet for banyan, tree fern and willow. Both use the same growth functions as world chunks without touching saves.

## Stage 32.4 — Finite water

Direct play owns a closed 81 × 81 water grid. Integer litres move to lower surface heads in two passes per world tick. A metre-square sample holds one litre per millimetre. Branches share the donor budget. Evaporation moves water to a finite atmospheric reserve. Showers redistribute that reserve to basins and cuts. Default evaporation is 1 mm per 16 ticks, desert 1 mm per 2 ticks. The final 12 of 96 ticks or 3 of 960 ticks are eligible for rain, respectively. These are demonstration rates. Use --desert for the dry scenario and --water-preview for a separate cut-channel slot. F4 shows targeted and total surface water. G marks a plot. Each plot absorbs up to six litres per tick, stores up to 120 litres and loses moisture to evaporation. Its flag changes from amber to green. Remove a dry plot with G. Bank vertices are editable, original submerged beds remain protected.

The save contains litres, vapor, climate and clock. Legacy saves initialize once from seed. The renderer interpolates height, normals and moving streaks over the visible chunk window. Deep cells change route obstacles. No crop consumption, drinking supply integration, regional weather generator or groundwater yet. Next: transparent foliage and performance profiling.

## Stage 32.3 — Earthworks

F4 toggles earthworks. Arrow keys aim at a vertex two metres from the rounded player position. E cuts, R fills. Each action moves 0.25 m³ in a shared soil reserve inferred from the sparse signed height offsets, up to ±3 m at each interior vertex. Market, wet cells and perimeter are protected. Dry cuts do not generate water. Flow is deferred to 32.4.

Direct saves omit unchanged land. The edited surface feeds chunk normals, object placement, root and foot heights, shoulder camera and the shared WalkArea. Rebuild collision on each accepted edit, refresh only affected mesh chunks including neighbouring normals. Keep the original seed for source IDs. Test negative chunk corners, movement, routing, save and restore. The grove smoke test exercises digging, filling and reload.

## Stage 32.2 — Stone tools and wall frames

Direct play uses 5 for a handle (one wood), 6 for a stone axe (one handle and one stone), 7 for a wall frame (two wood and one stone, requires a reusable axe). Owning an axe halves tree time to 0.6 s. The world defaults to StoneTools for old saves and the demo. Handwork only allows handles. A full technology tree and placement remain future work. At the market use 8 for wood or 9 for stone at one coin per unit when both parties are inside the stall and the seller has gathered stock. No automatic restocking. Products belong to the crafter and count against harvested inputs during save validation. The grove smoke test checks rejection, crafting and a process restart.

## Stage 32.1 — Finite trees and stone

Each tree and boulder is identified by seed, integer coordinates and source type, independently of Bevy entities. Approach within 1.6 m, stop and hold E. The initial balance is 1.2 s for three wood and 0.9 s for two stone. Release to cancel. E at town services still uses a single tap. The nearest source indicator uses WASD directions. No axe is required at this stage. The optional --harvest-preview starts in the west grove and uses saves/grove/player.json. The window test chops a tree, breaks a rock, restarts the process and checks both balances.

WorldState owns a per-character material balance and a shared set of depleted sites. The v3 checkpoint defaults to an empty ledger for earlier saves. Loading validates catalog membership and rebuilds collision before accepting a player on a cleared cell. The client invalidates affected chunk batches only. Crafting, tool costs, regrowth and material trading are future work. Keep these activities optional for town residents.

## Stage 32 — Seeded terrain and environment

Direct play now uses one bounded 80 m valley anchored to the preview seed. Hold F3 to survey the valley. Follow the east-west track east across the dry river crossing. The lake lies northwest. Load 5 × 5 chunks around the active player with 16 × 16 one-metre cells per chunk. Shared integer borders and the same triangle split drive presentation, camera clearance and ankle offsets. The town and service points stay level. A shared WalkArea includes wet cells, steep cells, solid props and furniture. Constrained walking is opt-in for the engine. The legacy previews keep their plane and original rules.

Keep terrain v1 deterministic for existing v3 slots. R toggles a dry tile of paving. Save only the edited coordinates and rebuild affected chunks. The material is cosmetic. Earthworks, a seed selector, permanent birth-region data and a wrapping global atlas remain future work. The Godot references are scenes/world/WorldGen.gd and WorldEnvironment.gd.

## Stage 31.4 — Character motion and skin

A visual-only clock per actor drives staggered blinks, breathing, head turns and secondary motion of the outer locks. Eyes and locks have their own mesh, with the scalp attached to the skull. Eye geometry changes only when the eyelid level changes. The waist, leg IK, camera target, world seed and save v3 stay independent. Pausing holds the motion clock. Studio mode presents the slider baseline. Hold B in the studio or portrait lens to inspect eyelid closure and release to return. Skin uses seeded cheek pigmentation, warmth and fine roughness. Automatic emotional acting and dense-crowd performance remain unverified.

## Stage 31.3 — Portrait refinement

Portrait inspection uses a neutral background and a camera-relative bounce light. The world camera restores the normal clear colour and disables that light. The keyed appearance, save format and IK remain unchanged. The eyelid folds follow the eye controls. Two layers of tapered hair and a continuous fabric yoke replace the old fringe and angular trim. Check all five hairstyles at slider endpoints and inspect the three residents in the Linux preview. Crowd performance and animation driven by emotional state are still open.

## Stage 31.2 — Character studio and camera tracking

F2 pauses direct play for 16 sliders. Drag or use arrows, Tab to inspect, H for body, Home to clear this override, F5/F9 for the slot. Save v3 carries visual overrides by ID. Identity, control and succession are unchanged. Founder features use keyed lineage and region inputs (demo groups until world generation supplies birth data). Parametric facial layers share a surface and the material atlas derives tangent normals from procedural height. The chase target and actor use the same displayed step. Verify the studio, legacy saves and movement at multiple frame intervals before merging. Terrain and real birthplace assignment remain open.

## Stage 31.1 — Surface detail and leg IK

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
