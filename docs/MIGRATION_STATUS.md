# Migration Status

The [procedural face rig](FACE.md) uses CC0 head and eye data converted to Rust at the owner's request. See the source list, regeneration instructions and portrait controls there.

**Permanent project rule: all game visuals come from code.** No imported or embedded artwork, image files, traced reference pixels or precomputed image payloads. Generate meshes, sprites, alpha and material maps algorithmically. Reference pictures guide style only. Keep screenshots outside the repository.

## Current baseline
- [x] Village herders build a fenced yard from wood, manage feed reserves and rear chicks and kids. Old saves retain the starter hen and doe. See [follower orders](PROJECT_CONTEXT.md) for the feeding and breeding rules.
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

## Wildlife and animal interaction

- [x] Nine procedural rigs with shared fur, feather, skin and eye PBR maps, indexed meshes and staggered animation.
- [x] Local habitat selection, predator pursuit, flight, pet responses and spatial calls.
- [x] Hunting with Alt and left click, a saved fatal injury, collapse, blood and a stationary carcass.
- [ ] Long-term population dynamics, carcass harvesting and a weapon inventory for ranged hunting.

See [fauna controls, references and scope](FAUNA.md).

## Current stage
Stage 46 — Upper floors, landmarks, robes and errands.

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

## Stage 62 — Kept designs, beginning anew, and who can be a couple

- `studio/wardrobe.rs` keeps the last design and six others in `saves/characters.json`, written atomically and read with the same tolerance for older lists of sliders as a world. A damaged file is set aside as `characters.damaged.json`. Leaving the studio marks the world for saving; closing the window saves the world that is played. The first screen offers to go on with the world that was played last.
- The character screen (`F4`) no longer writes over the look of whoever is played: closing it gives the world its era and its character back. A new look stays if it was made for the man or the woman that they are.
- `anew.rs` in the game and `Society::begin_anew` in the mind crate make the player a stranger with nothing, for testing (`--debug-009`, `--debug-010`, or the settings). Age, looks and temperament stay. This is no rebirth: beginning again as a child among people one knows is not there yet. A world that saves by itself is copied to `world-<seed>.before-reset.json` first.
- Couples are a man and a woman. `SoulRules::same_sex_couples` (off, and stored with each society) is the one switch for whoever builds on the game and wants it otherwise. With it off, an older save's couples of one sex become the closest of friends when it is loaded.
- Whoever is played in a new town is chosen from the people of the wanted sex. Before, the sex of a resident was changed and their husband or wife stayed.

## Stage 61 — Faces carved after portraits

Owner request: Arthur, Luma and Selena are failed designs, the eyes were still the old template, and faces, light and bodies should come much closer to Crusader Kings 3. Only proportions and style were studied; no asset was copied.

- **Face** (`face/rig.rs`): `carve` rebuilds sockets, nose, cheeks, jaw and chin; the squash that kept lips flat is gone; eyes open wider, the mouth is fuller, a man's jaw is square.
- **Nose** (`carve`, `Skin::pigment`, `modelled`): a round tip, wings of their own with a groove round them, and dark nostrils told by how deep a vertex lies in the mesh, so the skin before them stays clean.
- **Lips** (`lips` in `portrait.rs`): a clear edge, a darker upper lip, a lit lower one and fine creases that fade with distance.
- **Born different** (`OWN_MEASURES` in `profile.rs`): nose, lips, brows, cheeks, jaw and chin start from a shape and measures of their own. The eyes do not: slant, narrowness, hood and curve are neutral at birth and are the player's to set in the studio (`everybody_is_born_with_ordinary_eyes`).
- **Eyes** (`face/features.rs`, `portrait.rs`): the lower lid passes into the skin, dark corners and lid shade, a stronger lash line and lashes that curl. A heavy brow drawn down no longer sinks under the fold of the lid.
- **Eyes again** (`SINK`, `ARCH` and `FOLD_AT` in `face/rig.rs`, `eyes` in `face/features.rs`): the opening was a lens with two equal halves. Its corners now lie 2.4 mm below the pupil, with a high arch above and a shallow one below, and the upper lid is a shell round the ball with a fold over it. The white is shaded by its distance from both lids and from the corners; the edge of the lower lid and the inner corner are red flesh.
- **Head, nose and mouth again** (`carve`): half-widths by height follow what was measured on portraits, so a face narrows in one curve from the cheekbone to the chin. The tip of the nose is broad and round, its wings come down past small nostrils, the upper lip is fuller and the mouth about as long as measured.
- **Skin** (`portrait.rs`): patchy blood, freckles, moles, stubble, finer relief and an oily shine. See "The carved face and its skin" in `FACE.md`.
- **Hair** (`profile/hair.rs`, `profile.rs`, `face/hair.rs`): a lower and calmer hairline, heavier locks, fewer spikes, natural colours, and dark hair with dark skin. These change how newly born people look. Saved sliders keep their meaning.
- **Outline of the head** (`deform` in `face/rig.rs`): a face was as wide at the jaw and the forehead as at the cheekbones. It is now an egg: narrower over the temples, narrowing evenly to a round chin that is its lowest point, with the edge of the jaw climbing to the ear. The neck is wider above the collar (`sturdy` in `face/skin.rs`). The test `a_face_narrows_from_its_cheekbones_to_its_chin` measures the outline.
- **Noses, jaws and skin marks** (`profile/nose.rs`, `Face::finer` in `face/rig.rs`): everybody is born with one of eight kinds of nose, such as upturned, aquiline or drooping, and varies from there. Men have a firmer corner of the jaw, women fuller cheeks. Nineteen settings are new; `Edits` still reads every older save.
- **Hairline** (`growth` in `portrait.rs`): roots, down and a soft shade on the skin join the hair to the forehead, and locks start under the scalp instead of above it.
- **Hair in cords** (`cord` in `portrait.rs`, `Lock::draw` in `face/hair.rs`): a lock was a flat ribbon that frayed into single hairs. It is now rounder, broader and made of one to three cords, each round on its back, dark where it meets the next and with a blunt tip of its own. The cap under it has them too. Of hair that falls open the first locks follow the hairline (`Path::close`), so no scalp shows over the forehead, and all locks wind over and under each other. All of that is in the shader and adds no triangles. Brows have fewer and thicker hairs, and more people are born with lighter hair.
- **Body and clothes**: sloping shoulders, wider hips on women, arms a little off the body, longer tunics for men, more bordered cloth.
- **Light**: a warm key light from the side, less fill and a strong rim light in the studio. Trees outside no longer throw shadows on people there.
- **DNA** (`profile/dna.rs`): reads ruler designer text into our sliders for test portraits.

## Stage 60 — Faces that grow old

Wrinkles were already written in the skin's shader but hardly ever drawn: `weep` took the first 3D camera it found, which could be the one of the water's reflections, and so held every face for far away. `tears.rs`, `blood.rs`, `travel.rs` and `sync_camera` now ask for the player's camera. Lines begin after thirty (`Profile::marks`), are deeper, lie in a soft shade and are joined by folds in the cheeks. The face sinks more from forty on, the skin pales and shows veins, and hair greys three years sooner. Saves are unchanged. See "Weight and years" in `BODY.md`.

## Stage 59 — Painted people: bones, beards, woven cloth and light

Owner request: characters still looked like MakeHuman, flat, without gradation or cinematic colour. They should look like those of Crusader Kings 3 or Where Winds Meet. Only the style was followed; nothing was copied from either game.

- **Faces** (`face/rig.rs`): the softening of cheeks and jaw and the big eyes are taken back, and brow ridge, cheekbones, jaw corners, chin and nose are carved by `planes`, bolder for men and different by seed. The CC0 mesh is still the raw topology that the rig needs.
- **Skin** (`face/skin.rs`): zones of colour for forehead, cheeks, nose, ears, hollows and beard shadow.
- **Beards** (`profile/beard.rs`, `face/beard.rs`): nine kinds with a measure of length, by birth or in the studio's Hair section. They move with the jaw.
- **Cloth** (`cloth.rs`, `wear/robe.rs`): zigzag, rings, key pattern, gold brocade and ermine, embroidered borders, belts with studs and a hanging end, deeper medieval dyes. No triangles or images are added for patterns.
- **Light and colour**: warmer key light, less fill, cooler rim light and a dark backdrop in the studio; the film look also works there at about half strength; conversations keep their colour; `painted` in the face and cloth shaders deepens cool shade and warms light on people alone.
- **Pictures**: `--capture-sculpt` also writes every beard and eight faces. `CHRONICLES_SHOTS=beard,face-1` limits it to the names that start so.
- **Speed**: medieval village, RTX 3050 laptop, no other program compiling, mean of two runs: 59.9 FPS from above and 55.1 over the shoulder, against 57.9 and 56.0 before. Single runs over the shoulder ranged from 50.8 to 60.8 while this was tuned, so that difference is noise. After an update the driver compiles the longer skin shader once, and skin is missing for a few seconds of that first start.
- **Not yet**: stone-age hides and modern clothes have no motifs.

## Stage 58 — Finer faces, more hair, colour wheel and a man's chest

Owner request: ambient occlusion and depth on characters, control of the nose, more hair styles, men in the Stone Age who do not have a woman's chest, eyes, cheeks, jaw and forehead that are shaped by value and not only by name, and colours chosen on a wheel. And before that: find where the frame rate went.

- **Faces** (`profile/sculpt.rs`, `face/rig.rs`): 28 new measures from 0 to 100 for the eyes, nose, cheeks, jaw, chin, forehead, brow and ears. 50 is the face as born, so older saves look as they did. The studio has ten tabs in two rows; **T** draws the open page of the face by chance.
- **Hair** (`profile/hair.rs`, `face/hair/flow.rs`): 16 more ready cuts, 33 in all, and three measures for hair of one's own: how high it is shorn, how tight it curls, how far it is combed back.
- **Colour wheel** (`studio/wheel.rs`): hue and strength on a disc, light on a bar beside it, for skin, hair, eyes, lips and clothes. It is in the studio (**Colour**) and on the new-world screen, where **Ukir Wajah Rinci** opens the studio. Skin keeps to what skin can be.
- **Occlusion** (`face/depth.rs`): how much sky each point of head and body sees is worked out once for men and once for women, and is in the colour of the skin. It costs nothing per frame.
- **Bodies** (`body.rs`): a man's chest is one broad, flat plate and his waist goes in less. Women's hides of the Stone Age now cover the whole trunk. A surcoat no longer lets the shirt under it through above the belt.
- **Speed** (medieval village, RTX 3050 laptop, no other program compiling, mean of two runs): 57.9 FPS from above and 56.0 over the shoulder; the build of the day before measured 58.9 and 54.3 (one run). While another build was compiling the same game measured 37.6 and 25.1. Hitches came from the far landscape, which was rebuilt in a single frame every 128 m (34-53 ms, and 23-36 ms for the ranges behind it); both are now prepared ahead (`landscape/vista.rs`, `daylight/peaks.rs`).
- **Pictures**: `--capture-sculpt` writes the cuts, the measures and the wheel to `target/sculpt-preview`.
- **Not yet**: the occlusion belongs to the body at rest and does not follow an arm that is raised. The wheel dyes the main cloth of an outfit, not each piece.

## Stage 57 — Families, manners and the town's guard

Owner request: give residents lore (family tree, family status, work), a way to talk with nobles, and soldiers who guard the town and go to war.

- **Lore** (`chronicles_mind::lore`): every resident has grandparents, parents, brothers and sisters, a partner, children and in-laws, the dead among them with their years. The living ones are the real residents. Work has a level (apprentice, journeyman, master), years, and whoever taught it. A life has chapters with a year: birth, work, wedding, children, losses, joining the guard. Residents answer questions about all of it in both languages, with or without a language model.
- **Family panel** (`talk/lineage.rs`): **F6** in a conversation. Pictures for the people, the bond, the work and each chapter; pointing at a chapter tells it. Strangers do not give names away.
- **Manners** (`chronicles_mind::courtesy`): a noble expects their form of address, a greeting, formal words, and no orders or jokes about them. Slips cost respect and patience; when that runs out they end the conversation. Friends, kin and sweethearts may speak as they like, and nobody insists in a storm or with a fever. **F4** bows. A card at the side shows the form of address and the patience left. Whoever walks off without a goodbye is thought less of.
- **The guard** (`chronicles_mind::army`, `talk/guard.rs`): 2 to 10 in arms by the size of the town, under a captain, by day and by night. They go from gate to gate, help against bandits, and fine a player who hurts somebody before their eyes.
- **Serving**: ask the captain, a sergeant or whoever rules to take you in, or to let you go. A minute at a post is a day's watch, with pay, and leads up to sergeant.
- **War**: another town has a reason, a horn sounds and says when they come. People go home, soldiers run to the gate, and two sides fight with the swords of stage 50. The attackers have families and names too, and those who get away come back. Losing costs half the treasury. Many of the beaten on the town's side only faint. While it lasts nobody stands about to chat.
- **Dress** (`wear/robe.rs`): surcoats and iron helmets in the Middle Ages, cloaks and crested bronze helmets in the classical age, red for the town and green for whoever comes. Stone age people fight in their furs.
- **To try**: `--debug-008` enlists the player and brings a war after 14 seconds. It saves in `saves/debug-008`. Film words: `war`, `arms`, `post N`, `captain`, `lord`.
- **Speed** (medieval village, RTX 3050 laptop, mean of two runs each): from above 50.5 FPS without the garrison and 46.7 with it, over the shoulder 51.6 and 50.5. Runs of the same build differ by up to 6 FPS, so the cost is small but not exact. The whole game measured 57.4 and 61.8 before this stage; the garrison does not explain all of that difference. Stage 58 traced the rest.
- **Not yet**: the player cannot send soldiers against another town, there are no siege engines, bows or cavalry, and the frame rate during a battle has not been measured.

## Stage 56 — From acquaintance to spouse

Owner request: use the cinematic conversations everywhere, think faster, keep words and voice together, a relationship system from acquaintance to marriage with a debug world of singles, more for two to do, and residents who begin the conversation.

- **Cinematic everywhere** (`talk/cinematic.rs`, `everywhere`): the camera work, subtitles and black bars of the rehearsals now belong to every conversation. The panel gives way while somebody thinks or speaks and while the two do something that has pictures of its own.
- **Thinking ahead** (`talk/foresee.rs`): when the player stops typing for 0.35 s the language model already begins on the line as it stands. If it is sent unchanged, the answer is on its way or there. If it changes, that work is thrown away. While the voice server is still starting, the mind's own reply comes after 1.2 s.
- **Words and voice**: the player's line is spoken too, and the resident begins only after it. The letters go on following the sound.
- **Seven steps** (`chronicles_mind::tie`): acquaintance, friend, best friend, smitten, sweetheart, betrothed, married. They are read from the bond that was there before, so old saves need nothing. Each step is asked for and can be refused, or put off when it comes too soon. Bonds can end (**Putus** in the menu). The row of pictures at the top shows where the two are; the next one beats (`talk/tie.rs`).
- **Eight new things for two** (`chronicles_motion::together::court`): high five, little fingers, a flower, saying it, a ring on one knee, vows, foreheads and a dance with a turn. One leads into the next, such as from the ring into an embrace. Flower and ring are made by code (`talk/gift.rs`) and go from hand to hand; how far they leap when they do is tested.
- **Faces**: whoever offers and whoever is asked show something else, and it changes as it goes on (`talk/stage.rs`, `moved`).
- **Residents begin** (`talk/hail.rs`): they come over to say hello, because days have passed, for a joke, a compliment, out of worry, to have something out, to make peace, or to ask for the next step. Each does so once a day at most. They speak first once the player stands still beside them. **Enter** is no longer needed.
- **Singles** (`--debug-007`): nobody is married or promised, and every adult can fall for the player. **F3** calls somebody over; in a conversation it makes them ready for the next step. It saves in `saves/debug-007`.
- **Speed** (RTX 3050 laptop, Qwen3-4B, one take): first words 0.67 s after Enter, and 0.03 s when the player had paused before sending. The resident still takes a moment before speaking: 0.99 s and 0.49 s. The village of stage 55 runs at 55-57 FPS from above and 60-62 over the shoulder, as before.
- **Not yet**: residents do not court each other with the new gestures, there is no wedding feast, a spouse does not move in, and rings are not worn afterwards.

## Stage 55 — Horses and carriages

Owner request: transport with horses and carriages, in detail and with PBR materials; horses with animation, inverse kinematics, sound and several colours; an ordinary wagon, a caravan with a roof and a royal carriage that one can ride in.

- **The horse** (`crates/chronicles_horse`): muscles, tendons, veins and joints are rounded shapes joined into one smooth surface, from which the mesh is grown at start in three levels of detail. Mane, forelock and tail are thousands of locks. Black, white, bay, chestnut and dapple grey, each with its own markings by seed. Withers at 1.57 m.
- **How it goes** (`gait.rs`): walk, trot, canter and gallop are one cycle whose feet fall at other moments, so each grows out of the one before. A hoof on the ground stays where it is and the leg over it is solved from the ground up, on slopes too. It also grazes, looks round, flicks its ears and tail, breathes, calls and rears.
- **The rider** (`chronicles_motion::seat`): feet in the stirrups, hands on the reins, rising at the trot, leaning over the neck at a gallop. Getting on and off and changing seats are moves of their own, without a leap.
- **Carriages** (`build/carriage.rs`): open wagon with its load, covered wagon with hoops and canvas, royal carriage with gilding, curtains, lanterns and a crown. Each has two horses, a turning front axle, wheels that roll as far as it goes, and a body on springs.
- **Riding and driving** (`ride/`): W A S D by the camera, Shift, Ctrl, H and X; E gets on and off. The horse brakes for people and walls by itself. The wheel of wind shows that of the horse. Horses stand in the streets from the Bronze Age on, or on open ground nearby where the streets are full; before that a few run free. A save keeps them and who sits where; older saves load as before.
- **Sound** (`soundscape/horse_audio.rs`): hooves by ground and gait, whinny, nicker, snort and rolling wheels, all worked out by code.
- **Films**: `ride NAME`, `near NAME` and `park NAME YAW` in a `--capture-trailer` script.
- Sources: [equine gaits](https://www.mdpi.com/2076-2615/9/10/763), [the whinny](https://link.springer.com/10.1038/srep09989), [conformation](https://extension.umn.edu/horse-care-and-management/conformation-horse).
- **Not yet**: residents do not ride or drive, nobody rides pillion, and there is no trade in horses. The paces and the wind are set for play.
- **Speed** (RTX 3050 laptop, 1600 x 900, medium, village of 32 houses, twelve horses and three carriages, two runs each): 57 FPS from above and 60 over the shoulder, against 58-61 and 61-65 without them. The horses' own work takes 0.14 ms a frame. Not measured while riding.
- Tests: hooves do not slide, joints bend the way a horse's do, hair and tack face outwards, a rider gets up and down without a leap, a save keeps who sits where, and all systems can run beside each other.

## Stage 54 — Sprinting

Owner request: a sprint mode with a running animation.

- **The mode** (`game/chronicles_game/src/sprint.rs`): Shift held while walking. The pace builds up to 2.6 times that of a walk, about 5.2 m/s, and falls back to it. A fresh runner lasts 14 s; the wind is back after 7 s standing or 12 s walking. Who has run out of it walks until 30 % is back.
- **Not possible** while lying, with a load or a log, hand in hand, badly hurt, in a duel, or in water deeper than 45 cm. They slow the walk (`Control::pace`) or are told to it (`drags`, `laden`), and below 0.85 of the usual pace nobody sprints. Dragging a log now really slows the walk to 0.72: `together.rs` used to undo that in the next frame. A save does not keep the wind: it is full after loading.
- **The body** (`chronicles_motion::run`): `fast` goes from 0 at 3.7 m/s to 1 at 5.1 m/s. With it the heel comes up to the seat, the knee is thrown higher, the foot is on the ground for less of the stride, hips and shoulders turn further, arms pump wider and the trunk leans more. The walk, the easy run and the sprint are blended by speed, so one goes over into the other.
- **Meanwhile**: no gestures while running, and a set jaw; the tired face and the panting come after it. The lens opens by up to 7 degrees, and feet come down louder.
- **Skirts** no longer let a thigh through: every drawn point of the cloth is kept off the legs (`skirt::Cloth::over`), not only the points of the coarse net.
- **The wheel** of wind stands beside food, water and sleep, and only while there is less than all of it.
- Tests: `sprint::tests`, `feet::a_sprint_throws_the_knees_and_leans_and_ends_well`, and `who_has_to_be_quick_runs` at 5.2 m/s.
- **Speed** (RTX 3050 laptop, 1600 x 900, medium, village of 32 houses, walking): 61 FPS from above, 65 over the shoulder. Not measured during a sprint.
- **Films** show the wheels with `CHRONICLES_FILM_WHEELS=1`.
- The numbers for pace and wind are set for play, not taken from measurements of people.

## Stage 53 — Continents, a thousand towns and open country

Owner request: towns of six sizes with their nobles, in wide open country that fits the climate; and a new map for every seed, with at least a hundred towns on each continent, climates that follow latitude, and mountains one can climb.

- **Six kinds of place** (`chronicles_mind::standing`): hamlet (baron), village (viscount), town (count), large town (duke), city (king), capital (emperor). A count ranks above a viscount. Other ages have titles of their own. About 10 to 320 houses, and walls from the town upwards. `chronicles_build::town` lays them out for a climate (`Clime`).
- **Choice**: pictures in the opening screen, or `--rank` and `--climate`. Both are part of the seed (`realm.rs`), so a save needs no new field. Worlds without that mark keep their old land and town.
- **Open country** (`country.rs`, `landscape/crops.rs`): fields, paddies, pastures, hay and roads round every town, neighbouring towns, and woods kept back from the fields. Three tiles away and more, `landscape/vista.rs` draws the worked land with points 2 m apart. `landscape/woods.rs` draws trees out to 680 m with a few triangles each; no difference in speed could be measured with and without them.
- **Continents** (`planet/plates.rs`): masses, island arcs and polar caps from the seed. Warmth follows latitude and height, rain follows the trade winds and the lee of ranges. A cold height under a warm sky is alpine, never polar.
- **Towns of the world**: 110 to 320 on each continent. Climate and geography give each its culture, name and building style. Every one stands where the atlas (`/`) shows it and is laid out when one comes near.
- **Mountains**: what is seen far off and what is walked on have the same heights. `one_can_climb_the_mountains_of_a_new_world` walks up a range in every climate and allows no step above 3 m per metre.
- **Films**: `place N` in a `--capture-trailer` script goes to town N of the atlas, `place Alpine` to a kind of land.
- **Repairs outside people**: a town wall no longer breaks off at a ditch or misses a piece, glint on sea and rivers has no lattice, water without texture coordinates compiles, river silt lies only on banks, snow lies by temperature, and four unread river grids and the unread region fields are gone.
- **Speed** (RTX 3050 laptop, 1600 × 900, medium): village with 32 houses 60 FPS; capitals with 276 and 286 houses 61-67 FPS from above and 42-59 FPS over the shoulder. Single frames of 40 to 140 ms still occur.
- **Not made**: people, open doors and trade in the towns beyond the first one, and travel by ship or cart.

## Stage 52 — One world: town, woods, caves and foraging in the ordinary game

Owner request: the town, felling and caves were each shown by a debug mode of their own; `cargo run -p chronicles_game` was to have them all.

- **Town**: every procedural world now has one (`WorldOptions.city`), from the opening screen (`creation.rs`) as well as with `--skip-creation`. Without `--seed`, and with the dice of the opening screen, the seed is one with room for a town (`town::new_seed`). A seed that is typed in is kept as it is.
- **Felling**: trees round the town are felled, limbed, dragged and split as in `--debug-003`, with an axe that is made first (`5`, `6`). Stumps stay, and wood is parked by the tile when the player travels on, as in `--debug-004`. The boards count as wood for a building.
- **Foraging** (`build/materials.rs`): `Loose` in `chronicles_core` also knows branches, stones and ripe fruit. They lie where the rules of the first night put them, are picked with `E` and are back after three days. Branches and stones go into the bag as wood and stone and are booked as brought, so the ledger still balances. Fruit is eaten on the spot and only when hungry.
- **Caves**: the button with the cave in the corner, or `.`, points to the nearest mouth. Ore needs a pick (`0`).
- **Saves**: `town` (the plan is drawn again from the seed, see `town::again`, and only the houses are stored), `cleared` (sites that went under houses and streets) and `wood` (`timber::Kept`). Before this, felled trees and boards were lost on loading. Saves without these fields keep the few houses they had.
- **`--world`** takes the ordinary game for `--capture-trailer` and `--profile-gameplay`, which otherwise use the fixed valley.
- **Still apart**: the siege (`--debug-006`), because its ruins are not saved, and the lonely first night (`--debug-004`), which is another way to begin.
- Tests: `save::tests::{a_town_its_walls_and_its_felled_trees_come_back_from_a_save, worlds_saved_before_there_were_towns_keep_their_few_houses}`, `build::town::tests::{every_age_and_every_land_gets_a_place_to_live, trees_boulders_and_a_cave_lie_within_a_walk_of_the_town}`, `harvest::load::tests::loose_wood_and_stone_are_accounted_for`.

## Stage 51 — Quicker talk, more different voices, and a model of the game's own

**Reading ahead** (`Conversation::ahead`). Every brief now begins with what is known before the player's line: the talk so far and how things stand. The model reads that while the player types or the resident speaks. Only the line and what depends on it are left to read.

**Short answers.** llama.cpp gets a grammar (`chronicles_voice::grammar`) without blanks, with each beat of the body as a row of values. Other servers still get the schema. Measured on an RTX 3050 with four lines:

| | Before | Now |
|---|---|---|
| Reply begins | 0.52-0.69 s | 0.34-0.36 s |
| Whole answer | 4.7-4.9 s | 2.0-3.2 s |
| Tokens written | 198-217 | 83-140 |

**Thinking** (`wits.rs`). Ordinary people think at most 0.9 s and the slow 1.6 s, instead of 2 s and 4.8 s. Once the first words are there, nobody waits longer than 0.3 s.

**Voices** (`talk/voice/human.rs`, `timbre.rs`). By seed, each person has two mixtures of the five voices for different rows of the table, a third for rhythm, a wider range of size, pace and pauses, a habitual mood, and their own chest, throat, mouth, air and roughness. Age makes a voice slower, duller and shakier. The networks do no extra work.

**One system** (`launch.rs`). The game always starts its own model, before looking at any other server, starts it again if it fails, and ends it with itself. `setup.ps1` installs both models. They stay outside the repository because of their size.

**Limits.** Timbres are mixed from five recorded voices, so somebody may still sound related to somebody else. Rough voices are a little harder to understand. The first line right after a talk opens can wait about a second longer, while the dossier is still being read.

## Stage 50 — Sword fights with bandits

**Rules** (`talk/duel.rs`). A fight is its own mode. Everybody in it is in one act: guard, slash, backslash, thrust, parry, deflect, rebound, reel, draw or sheathe. When an edge arrives, `meets` decides whether it finds air, a ward, a blade held up too long, another cut, or a body. A ward raised in time throws the other blade back, and whoever is thrown back stands open. A thrust goes past a blade that is only held up. One bandit fights at a time and the others circle; after nine seconds or a fall another takes over.

**Motion** (`chronicles_motion::sword`). Ten new acts as keyed paths of the hilt, the blade, the free hand, the trunk and the step, joined by smooth curves. Tests hold the reach, the lead of the edge, and the absence of jerks, also between any two acts and while walking.

**Before the blows** (`talk/bandits.rs`). One of them walks over and politely asks for up to half of the purse. Cards and keys: 1 pays, 2 threatens, 3 attacks, 4 asks how it came to this. After 14 seconds without an answer, or when the player walks off, they attack. `Society::daunts` gives the chance of a threat from steadiness, manner, strength and practice against the number and nerve of the band. Whoever faints is robbed, not killed, and gets up again.

**Their past** (`chronicles_mind::outlaw`). Each comes from a house with ancestors, had a father and a trade, and lost it to debt, hunger, banishment, war, raiders, or by going along with a sibling. It is in their life story, shapes their honesty and kindness, and is what they say.

**On the screen.** A health bar above the three wheels, a small one over the opponent, the cards, and signs for the hands. The camera steps back and shows both fighters until the mouse turns it. No close shot of the dead and no message about a last breath.

**Sound.** Swing, clash, hit and draw are synthesised in `timber_audio.rs`; the war cry is `Cry::War`, made from the bandit's own voice.

**Limits.** Blades do not collide physically with bodies or trees. Only bandits fight this way; residents do not. The contract's picture on the board is still an axe.

The camera of a fight stops at the town wall and its towers
(`build::town::unwalled`), and leaves right before the lens are cut away.
Camps keep 17 m from walls and prefer ground without shrubs. A bandit with no
short way to the player looks for a longer one now and then; if nobody comes
near for 14 s, the fight ends.

## Stage 49 — Work, wages and a market that closes at night

**Work** (`chronicles_mind::hire`). Whoever plays can ask a resident for work in their own words, or with F2 in a conversation, which lays a card for each trade on the board. Four trades: porter (three loads), gatherer (wood, stone, fibre or clay), smith (two pieces) and bandit hunter (three bandits). Who gives which work follows their trade and rank, and whether they can pay. Those who fear or resent the player refuse. The wage is a day's wage of that trade in that age, from the same table residents are paid by. It leaves the employer's household, or the treasury for a hunt, and is paid when the player comes back. One contract at a time. If the employer dies, somebody else answers for it. The contract is part of the society and is saved; older saves have none.

**Doing it** (`build/chores.rs`, `build/hired.rs`). The player does the errands that residents do: E lifts a load at a store, E puts it down at a stall. At the forge every E is a blow, five for a piece. A small board at the upper left shows the trade, how much is done, the wage, and an arrow with the distance to the next place. Every town has a forge; in the Stone Age it is a stone among flint flakes. Trades a place has no room for are not offered.

**Bandits** (`talk/bandits.rs`). They come with the contract, camp outside the town around a fire, and go for whoever hunts them or comes close. One strikes at a time, at the limbs. They rob, they do not kill. The coins come back when they fall. `Board::outlaws` puts them outside of the law: striking or killing one is no assault, no murder, leaves no witness with a grudge and does not haunt. Anybody else stays under it, also during a hunt.

**The market** (`build/bazaar.rs`). Open from 8 to 18. Up to a quarter of the residents mind the stalls nearest to the square, others buy from them with their own coins. E at a stall with somebody behind it opens a board of pictures: three things to buy, raw goods to sell. Goods and coins change hands in one step in the ledger (`ResourceAction::Trade`) or not at all. What a trader has comes into town in the morning (`Supply`) and is counted as such. Prices are given for the scenario, as the starting coins are: a meal 3, a piece of material 1, a tool its material and a day of a toolmaker.

**Night.** From 18 the tables are covered. From 19 to 5 everybody goes home, and nobody sets out to the well or to a stall.

**Ways round a block.** Residents on their way to water or bed looked for the next step at every step. Where two ways round a block were nearly as long, some went back and forth between them without end. Now the whole way is planned once (`WalkArea::route_far` where the short search finds none).

**Limits.** The bandits of a world are at most as many as fit below 44 residents, the dead included; after that no hunt is offered. A gatherer's goods go to the employer without a price. Residents do not hire each other this way.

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

## Stage 47 — A town under siege, a castle, and those who rule

Owner request: buildings that turn to rubble by the laws of physics, a trebuchet to try it with, fire that spreads from part to part, sound, mass panic, rubble that hurts or kills only whom it really touches, blood without gore, castles or palaces with nobles, and European names. Speed comes first.

- **What holds what** (`crates/chronicles_build/src/ruin.rs`): a house is a set of parts, each with a mass, a strength and what it rests on. A stone spends its energy in the walls it meets. Whatever has nothing left to rest on falls: hit in the middle, the top comes down and the foot of the house stays. Fire climbs from part to part, weakens what it burns, and is held back by rain.
- **Rubble** (`rubble.rs`): pieces fall, turn, slide and come to rest on each other. A heap is no steeper than loose rubble lies and loses no volume. Whoever is struck is struck by a piece that touches the body in that step; mass and speed decide between a knock, a wound and death.
- **In the game** (`game/chronicles_game/src/build/war.rs`, `war/{shards,engine,fume}.rs`): the house a stone is meant for is cut up on another thread while the stone still flies. At most 170 pieces are in the air, nine fires burn at a time and four give light. Settled pieces become one still mesh. Heaps are in the way of walkers, break street things and raise dust. The trebuchet is a small simulation of its own: a counterweight, an arm and a sling.
- **What people notice** (`talk/blade/panic.rs`): everybody looks out of the eyes of their own figure, the way the head is turned, about 70° to either side, and walls are in the way. Every noise has a range: the throw 30 m, a hit 38 m, a collapse 30 m and more with its size, fire 11 to 21 m. Whoever is in range, or has it before their eyes, first turns to it and looks for one to two seconds, longer when a wall hides it. Only then do they cower or run, away from it. Whoever neither hears nor sees anything goes on with their day. Fear passes only to those who see somebody run or stand within 3 m of them, and they turn first as well. Two people look round per frame and three are asked about fear.
- **Panic**: people cower, flee, take others along, end their chats and drop what they carry. A way out is looked for once, as straight legs, and not again at every step. Whoever does not get on for 0.9 s tries another side, and after six of them hides where they are. The player is hurt by stones but never killed by them.
- **A burning stone** sets light to whatever still stands nearest to the hole and has something to burn. Soot goes over softly from part to part.
- **Speed** (1600x900, medium, RTX 3050 laptop, seed 11, camera over the shoulder, under siege): 50, 58 and 50 pictures a second in the stone, classical and medieval age, and 95 of 100 pictures within 29 to 33 ms. Before, it was 38, 48 and 42, and 50 to 58 ms: rubble that settled made the whole town be measured anew (64 ms), and many faces were shaped in one picture. Now only the rubble is exchanged (`move_heaps`), and two faces are shaped per picture, by turns.
- **A town that burns in the rain** (medieval, nine houses alight, same machine): 51 pictures a second from above and 85 over the shoulder, with nothing else compiling. What cost most was copying meshes to the graphics card. A burning house is drawn anew for its soot every 1.2 s near by and every 2.6 s farther off, but at once when three or more parts fall. In a crowd at most four garments and three heads of hair are renewed in one picture, whoever waited longest first; the player and whoever is spoken with always are. The ground under a skirt is asked for on a small grid instead of at every point, drops of blood ask only close to the floor, and rain outside the view does not ask at all.
- **Memory** stays level at 3.0 to 3.2 GB over 72 s of that fire. Loose shards are dropped 20 s after a house has come to rest. On Windows a `llama-server` that the game started now ends with the game, also after a crash (`tie` in `chronicles_voice/src/launch.rs`); before, it stayed behind with 3 GB.
- **Fire blooms**: the heart of a flame and its sparks are brighter than the screen can show, so the bloom of the camera (Settings, Bloom) spreads them. A soft light (`Kind::Halo` in `war/fume.rs`) lies on the walls round it, plain at night and faint by day. It is drawn, not a lamp: it does not cast shadows. About 0.1 ms on the card.
- **Sound**: the throw, the hit, collapse, debris, creaking, fire and a crowd, all synthesised (`soundscape/synth.rs`, `timber_audio.rs`).
- **Castle and palace** (`crates/chronicles_build/src/sacred.rs`, `game/chronicles_game/src/build/sacred.rs`): `Purpose::Keep` is a castle of stone with round corner towers, battlements, a gate with a portcullis and banners in the Middle Ages, and a palace with a painted pediment, gilded pilasters and hangings in the classical age. Both have a hall with a throne one can walk to.
- **Nobles** (`roster.rs`, `folk.rs::nobility`, `wear/robe.rs`): up to five of those who rule live in the castle, with titles, brocade, ermine and a crown, a ring or a wreath of gold. They carry no loads.
- **Names** (`chronicles_mind/src/culture.rs`): European first names. The three of the test village are Arthur, Selena and Luna. Old saves keep the names they have.
- **To see it**: `--debug-006 --era klasik|pertengahan [--seed N]`. `,` shoots at the house in view, Shift+`,` a burning stone, Ctrl+`,` turns the bombardment on and off; it begins by itself after 14 s. `--burning-006` sets nine houses alight at once under a storm, and `--rain-004` with it makes that plain rain. Script words for the camera: `shoot x z [api]`, `siege`, `machine`, `keep`, `throne`, `noble`.
- **Not done**: damage is not saved, and nobody builds a house up again.

## Stage 46 — Upper floors, landmarks, robes and errands

Owner request: enter the upper floors, clothes of the age, no plants in paving or houses, more to look at such as statues, a temple or a church, and people who shop, carry, deliver and talk, with smoother movement, all of it made by code and cheap.

- **Upper floors** (`crates/chronicles_build/src/storeys.rs`, `game/chronicles_game/src/build/aloft.rs`): every house of more than one floor has a flight of stairs the player can climb. Each floor has walls, furniture and an area to walk in of its own, and the camera cuts away what lies above. Residents use the ground floor only.
- **Clothes** (`game/chronicles_game/src/wear/robe.rs`): chiton, stola, peplos, palla, tunic, toga and chlamys in the classical age; kirtle, apron, surcoat, hood, cote, cowl, tabard and jerkin in the Middle Ages. Dyes, hems and folds follow the seed.
- **Landmarks** (`crates/chronicles_build/src/sacred.rs`, `game/chronicles_game/src/build/{sacred,statue}.rs`): a temple with a statue of its god, braziers and figures in the pediment; a church of dressed stone with buttresses, a steeple, a bell, coloured glass, pews, an altar and candles. Both can be entered. Statues in five poses, riders, busts, obelisks, crosses, shrines, altars, sundials, benches and carved trunks stand in the streets.
- **Errands** (`game/chronicles_game/src/build/chores.rs`): residents look over the wares and carry something home, move boxes and sacks between piles, bring things to a door, and mind a stall. What is bought comes into their hands off the table and is not there before. New acts `Lift`, `Carry`, `Shoulder`, `PutDown` and `Browse` in `chronicles_motion`. At most one way is looked for every 0.35 s for the whole town. Errands are not saved.
- **Movement**: bodies at a distance still take a step every second or third frame, but their joints now glide between the steps instead of standing still in between.
- **Plants**: paving and floors are kept clear. What still stood between the setts was no grass but flax to be picked for building (`materials.rs::patch`), which looked for water and walls only and now for paving too. Grass still grows on bare earth beside a house.
- **Camera** (`sight.rs`, `cinema.rs`): steps are something a lens cannot go through, and in a tight room it looks past the shoulder only so far that the character stays in the picture.
- **Long gowns** (`body_motion.rs`): a skirt below the knees goes on moving up to the second distance step. Before, legs came out through it.
- **To see it**: `--debug-005 --era klasik --seed 11 --capture-trailer=tools/trailer/errand.txt --wide`. The script word `errand x y z` keeps the camera that far from somebody with a load.

## Stage 45 — A town for every age

Owner request: a debug mode that shows a town of each age, laid out by code, in a new world every time, with varied houses close together.

- **Layout** (`crates/chronicles_build/src/town.rs`): the land says where one can walk, streets come first and houses fill the plots along them, each with its door to the street. The Stone Age has clans round fires, the classical age a grid round a forum, the Middle Ages crooked streets, a market and a wall with towers. Temples, churches, towers, halls and homes of one to four floors differ by seed. No town of stone stands on piles.
- **World** (`game/chronicles_game/src/build/town.rs`): the best of up to 24 random worlds is taken. Bridges join the banks of a river: logs in the oldest days, arches of stone later. `hydro::Water::decks` keeps their tiles open to walkers. A house that nobody can walk to is taken away again.
- **Mode**: `--debug-005 --era purba|klasik|pertengahan [--seed N]`, saved nowhere by itself. `;` is the next age, `'` another world. It starts at 11:00 with half the usual mist.
- **Cost**: far houses are bare shells, near ones get their detail and lights only close by. Streets are meshes of 16 m made on another thread. `render_residents` looked for the way of every resident in every frame; now once per step. With a town cut in two by a river that took a classical town from 8 to 83 FPS. Measured on an RTX 3050 laptop at 1600x900, medium: 52 to 65 FPS in the Stone Age, 81 to 83 classical, 49 to 68 medieval.

Upper floors and the clothes of the later ages came with Stage 46.

## Stage 44 — Houses with structure, plans, and what they are made of

Owner request: houses of the three ages in detail and with roughness, all of it made by code, a plan as detailed as in The Sims, material from the land before anything is built, houses everybody can enter, a camera that works indoors, and nobody walking through walls.

- **Houses** (`game/chronicles_game/src/build/`): `frame.rs` lays out posts, bays and rafters; `walls.rs`, `roof.rs`, `hut.rs` and `home.rs` make them. A hunters' tent has bent poles, lashings and hides. A classical house has columns, a coffered ceiling, painted plaster and mosaics. A medieval one has an oak frame with pegs and braces, daub, leaded windows and tiles. Foundations and steps follow the ground.
- **Surfaces** (`surface.rs`): 19 materials with colour, relief, roughness and hollows, painted into texture arrays on another thread at the start. One material draws every house, so rain and snow lie on all of them.
- **Cost.** Meshes are made on another thread, a fine one near by and a coarse one from 46 to 58 m on. A finished house costs nothing per frame but its lights, which are off beyond 26 m.
- **The plan** (`draft.rs`, `ui.rs`, `symbols.rs`): B shows the plot from above. Trees between the camera and the plot are left out. Rooms are dragged out, walls, doors and windows are set along edges, furniture cell by cell, and what the hand is about to do is already in the drawing. The signs on the buttons are drawn by code.
- **Material** (`crates/chronicles_build/src/bill.rs`, `materials.rs`, `harvest/load.rs`): Enter only stakes the plan out. Clay lies along water and fibre on meadows; both grow back after three village days. E beside the stakes hands over what is lacking, sawn boards first. The house grows as far as the material reaches. B beside an unfinished plan draws it anew, and what it no longer takes comes back. An empty plan takes the stakes out.
- **Walls** (`walk.rs`): walls, posts, rails and furniture block walkers and doors are open. Whoever stands in a wall after a load or when a house is done steps out to the nearest free place.
- **Camera** (`sight.rs`, `cinema.rs`): it stops before walls, lintels, open doors and ceilings, looks past the shoulder in tight rooms, and turns to where there is room.

Houses that were finished or begun before this stage need no material. Residents do not bring any yet.

## Stage 43 — A tree that is felled, not swapped

Owner request: a fallen tree with the bark and detail of the standing one, a truer fall and cut with the inside of the stump, a work wheel that stays off the character, and the unfinished work on speed and clouds.

- **The same tree.** `vegetation/felled.rs` cuts the shape of the standing tree in two at the wound. Trunk, boughs and leaves keep their shapes and share the bark and leaf material of the wood around them. Stumps in saved worlds are made again from their own tree.
- **The cut.** Every blow opens the trunk further where the player stands: hacked wood first, then a notch. The stump and the butt show heartwood, sapwood, year rings and cracks, with a torn hinge between them. `timber/grain.rs` works out the end grain and long grain, also for logs, the crack in a log and the planks.
- **The fall.** `timber/topple.rs`: the tree creaks, leans away from the player, gathers speed, tears off its hinge, drops off the stump, bounces and lies still. Boughs trail behind and bend on the ground, leaves come down, and the thud has a sound of its own (`TreeThud`).
- **Work wheel.** It hangs over the thing being worked, moves aside before it covers the character, and shrinks and goes as the player walks away (`hud.rs`).
- **Speed.** Plants further off are drawn in fewer points and none are left out (3.88 to 0.83 million points over 49 chunks). Shadows of leaves come from lighter shapes on a render layer of their own.
- **Clouds.** `sky.wgsl` and `daylight/fields.rs`: clouds with volume that light passes through, and a cumulonimbus with a tower and a ragged anvil.

Measured on the development machine (RTX 3050 laptop, development build, 1600 x 900, High, detail 100 %, 320 m): the shoulder camera ran at 37 frames a second before and at 60 to 65 now, the camera from above at 125 to 130. Chunks built for the camera from above used to keep their heavy shadows, which held the shoulder camera at 50 after a change of view; they are now made again in the background. The slowest one frame in twenty still takes 23 to 30 ms, and a falling tree has not been measured by itself.

`--debug-003 --capture-trailer=tools/trailer/tree.txt --wide` films one tree from the first blow to the planks.

## Stage 42 — Three ages, a pick, and pictures for words

Owner request: fewer eras to choose from without losing any, animations for picking up stones and for mining, a better inventory and crafting, a picture of every object made by code, and an interface that looks like the age.

- **Three ages.** A new world is offered in the Stone Age, Classical Antiquity or the Middle Ages (`era::Age`). All ten eras are still there: `--era` and saved worlds take any of them, and `Era::age()` says which of the three an era belongs to.
- **Mining.** A pick (key 0: a handle and a stone, or a branch, two stones and two fibres on the first night) breaks a boulder in three blows (`timber/quarry.rs`, `Act::Mine`). The two stones are booked when it breaks and picked up one after the other. Holding E by a boulder still works without a tool.
- **Picking up.** `Act::Gather` goes down on bent knees, takes the thing where it lies, looks at it and puts it in the bag. Whatever is found on the first night goes through the same hand.
- **Pictures.** `item_art.rs` makes one of each of the 14 things: a small solid given as a distance, lit and looked at once. Axe, pick, food and money differ by age.
- **The interface.** Nodes say what they are for (`skin::Tone`, `skin::Ink`, `skin::Shows`) and `skin.rs` dresses them: slate with chalk and ochre, papyrus on rollers, or a book on a wooden board. `skin/paint.rs` works out the grounds. Everything is painted once per age on a thread of its own. The conversation, the character studio and the building plan keep their own look.
- **Inventory.** Tiles with pictures and counts, recipes shown as what goes in and what comes out, and the thing picked out at the side.
- **Work wheel.** `hud.rs` hangs a ring in the air above the tree, rock, log or find. It fills with the blows, closes when the thing gives way, and carries the picture of the tool and what to press; a cross means the tool is missing. One small shader (`hud/wheel.wgsl`).
- **Pictures for words.** Food, water and sleep are three small wheels, whatever is gained flies up as a picture, and on the first night a strip shows the next tool, its parts and an arrow to the nearest one. Signs (`skin::Sign`) are drawn in chalk or ink. The panel with everything in words starts hidden; F6 shows it.
- **Movement.** `skin::Spring`: buttons give way under the mouse, a slab is set down, papyrus unrolls, a book falls open, and tiles jump when something is added.

`--ui-pictures` saves pictures of the interface in `target` and leaves.

## Stage 41 — Moving under the player's fingers

Owner request: walking and turning without the legs being pulled apart, a picture in time with the walk, and better, smoother chopping and expressions.

- **Turning.** Short, quick steps below the hips while somebody comes round, and feet that never stay behind further than a leg can follow. Measured with keys changed in quick taps: the hips move up and down at 1.2 m/s at worst (5.2 before) and sink 0.15 m (0.34 before). The body trails the player's place by 0.23 m on a straight way (0.36 before).
- **Camera.** It looks ahead by just what it lags behind, so whoever walks keeps their place in the picture.
- **Chopping.** Felling, limbing and splitting are blows with a wind-up, a drive from the hips and a moment in which the blade sticks. They had hardly been seen: the learned motion took the arms, and a general rule stretched every blow after the first. Both now leave a blow alone.
- **Expressions.** Two eases in a row instead of one, so no muscle starts with a jerk; the eyes come before the mouth and the blush last. Near faces move in 32 steps instead of 16.

Tests: `chronicles_motion/tests/{player,axe}.rs`, `cinema::tests`, `face::tests`. `--debug-003 --capture-trailer=tools/trailer/chop.txt --wide` films a tree being felled and the turns after it.

## Stage 40 — Hair of one's own

Owner request: finer, smoother hair for the player and the residents, procedural and light, not picked from a list but varied and open to be made by hand.

- `profile/hair.rs` (new): a design of twelve measures and a tone. Every resident nobody edited draws theirs from their seed. `like` turns each of the 17 older cuts into a starting point.
- `face/hair/flow.rs` (new): lays the locks of a design, loose and tied.
- Studio, Hair page: 18 rows, **R** for a design by chance. Older saves keep their cut.
- `portrait.rs`: strands taper to points with gaps and shades between them, loose single hairs, and no more pattern from the atlas on the hair.

Measured on the development machine (RTX 3050 laptop, development build): one long design has 15,600 vertices and is built in 1.9 ms, against 22,464 and 2.6 ms for a ready cut (long layers). Walking alone in the same world ran at 83 to 90 frames a second, against 82 to 83 before. Open: a crowd with the new hair has not been measured.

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

The landscape samples the local bank slope and long-term waterline for patches of silt, sedges (the stone shelves and gravel went in stage 68). Water cells that straddle wet and dry samples receive a finer visual mesh following the original terrain diagonal. Shallow colours respond to the local depth. Bank scatter is decorative, and shoreline rendering leaves the simulation grid, save format and collision data unchanged.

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

## Stage 63 — A wardrobe of pieces

- `profile/dress.rs` lists what can be worn: twelve ready sets for a man and for a woman in each age (`set_names`), 25 kinds of headwear, and pieces that change any set: sleeves, length of the skirt, what goes over it, pattern, belt, jewellery and a long cloak. Sliders 132 to 139 hold them. The middle of each means "as the set and the rank have it", so older saves look as they did (`clothes_of_older_saves_stay_what_they_were`).
- `wear/robe.rs` cuts all new sets as a `Robe` with other measures (`Robe::more`). Clothes that are cut otherwise become the nearest robe when sleeves or a pattern are chosen (`Robe::like`). Men's clothes of the later ages are straight and go over trousers.
- `wear/hat.rs` draws the headwear. Hair is pressed under a hat and left out under a hood or a veil (`Cover`); its mesh keeps its points, so nothing about its motion changes.
- `wear/cloak.rs` sews a cloak to the body down to the belt; below it hangs from the net of the skirt and swings with it. `wear/jewel.rs` lays necklaces and brooches on the skin.
- Residents draw their clothes and headwear at birth from their own seed (`Profile::born_dressed`). `Folk::dress` uses the same, so that how warm somebody is follows what is seen.
- Hair that is combed back grows out of the skin strand by strand along the hairline (`Path::hairline` in `face/hair/flow.rs`).
- `--capture-sculpt` with `CHRONICLES_SHOTS=set-,piece-,head-,nape-` photographs all of it, and `--era` says in which age.

## Stage 64 — Fair hair, smooth skin and paint

- **Lines round the eyes.** Fine relief on the skin was projected from the front, so that it was drawn out into streaks from the corner of the eye to the ear, and its directions came from each triangle, which broke it along every edge. Now `round_the_side` in `face/skin.rs` hands the shader the distance along the skin (`unrolled` there), and the directions (`level`) come from the rounded normal and a tangent that turns smoothly round the temples (`Paint::indexed_tangent`).
- **The step before the ears.** `Face::carve` stopped widening the face where its front ends, which left a step of half a centimetre. It runs out behind the ears now (`the_sides_of_a_face_have_no_step_before_the_ears`).
- **Fair, grey and white hair** deepens in its own colour in the shades instead of only getting darker (`steeped`), is darker at the roots and between the locks, and has a narrower and stronger band of light. Each lock is drawn as wisps within wisps. They fade out where a pixel cannot show them.
- `profile/paint.rs` adds six settings, 140 to 145: the shade of the brows, streaks, the ends of the hair, paint round the eyes, paint on the face and its colour. The middle of each is what they were born with. `daub` in `portrait.rs` draws the paint. It costs nothing on bare skin.
- Some residents of the oldest ages are painted from birth (`Profile::born_painted`).
- `--capture-sculpt` with `CHRONICLES_SHOTS=hue-,lid-,daub-,tint-` photographs all of it.

## Stage 65 — Riding through woods, a stranger's start, a sword and clear water

- **The horse finds its way out.** `ride/drive.rs` knows the trunks round the horse (`Thicket`). When it gets no further for 0.3 s it plans a way for the whole length of the body, with steps on, back, to the side and turning (`Thicket::plan`), and follows it as long as the rider wants to go. A ridden horse is also no longer left behind when the world is loaded far from where the camera was.
- **Trees have to be felled.** `E` at a standing tree gives no wood.
- **A new world begins in the woods**, with nothing owned and nobody known. Such a person has no people and no faith (`Person::rootless`, `customs()`). Whoever goes on after death as another resident keeps what that resident has.
- **A sword of one's own.** `Goods::swords`, `Ware::Sword`, and a recipe with flint for the stone age and with ore for later ages. It hangs at the hip, `1` draws it, and the buttons of the mouse cut and thrust anywhere. It strikes bandits and enemies of the town only.
- **Nothing follows a killing any more:** no shot of the dead, no grey, blurred or doubled picture. Blood stays.
- **Water.** The mirror takes the height of the nearest water, a river far above or below that height shows no picture that is not its own, and only the sea blends into the ring of sea outside. The waterline follows a rounded bank instead of the metre-wide triangles of the ground (`SMOOTH` in `water_view.rs`).

## Stage 66 — Bandits, loot, justice and war between towns

- **Bandits without an errand** (`talk/bandits.rs`). Bands stay in the country round the town and in the woods, whether or not anybody pays for their heads.
- **Gear** (`gear.rs`, `gear/panel.rs`). A `Piece` keeps the settings of the body it changes, so what was taken from somebody looks on the player as it did on them. Guard against edge and point, weight and wear belong to the piece. The dead keep their shirt. Saved in `Folk::gear`. Nobody buys looted gear yet.
- **Justice** (`talk/guard/justice.rs`, `talk/cell.rs`, `talk/cards.rs`, `chronicles_mind::crime`). Only what somebody saw is a crime. The watch comes with cards: pay, persuade, cell or resist. Bounty and reputation change prices, talk and who runs away.
- **War** (`chronicles_mind::foreign`, `talk/guard/campaign.rs`). `Foreign` keeps the tie to every neighbour; a quarrel with the worst of them becomes a `Campaign`. Phases: Cries, Calls, Speaks, Marches, Field, Falls, Ram, Storm, Spoils, or Flight and Taken. It is fought at a fort of stakes (`campaign/fort.rs`) that the enemy leader puts up within the walking range of the home town, because residents cannot walk to another town. Leaders are taken, not killed. A saved war begins again with the call. If the player is far away it is decided by numbers.
- **Banners** (`campaign/banner.rs`). Two colours and a figure from the name of each town, one mesh for a small and one for a large banner on each side.

## Stage 67 — Trees at LOD MAX and a picture with depth

- **`LodQuality::Max`** gives every tile within the render distance its full detail, the vista crowns of leaf sprays (`far_crown`) and the far woods rounder crowns. It is the dearest setting; the others are as they were.
- **The film pass works in play** (`cinema/film.rs`, setting `Shader`: off, soft, rich). It reads the depth prepass for shade in corners and on the ground, draws shafts of a low sun, and parts light and shade into warm and cool. Portraits and the studio keep their neutral light.

## Stage 68 — The edge of the town and stones for the taking

- **Walking in over the edge of the town's land** (`direct.rs`, `Control::step`). The corner check asked whether the place one comes from lies within the bounds of the town, which it never does from outside, so nobody could enter on foot on any side. A step over the edge now checks only the corners that lie within. Test: `the_town_can_be_entered_from_every_side`.
- **No stone for the looks alone.** The loose stones of river banks, cliffs, meadows, scree, mountain paths and outcrops are no longer drawn. `planet::rocks` puts real boulders into the open country instead, few in meadows and most on the heights. They block the way, are broken with a pick or by hand, stay away once taken and are valid in saves. Test: `every_stone_in_sight_can_be_taken`. Cliff faces and cave walls are ground and stay.

## Stage 69 — Rivers in their beds, calm weather, friendlier talk and bandits who fight

- **Rivers keep to the land** (`hydro/world.rs`, `Reach::settle`). A stream was the straight line between two nodes of the drainage 128 m apart, and stood as a dam over every hollow between them. It now looks at the ground at 17 places along its way and never runs much above it. Worlds from before the drainage was changed (`validating_old_sites`, `original`) keep the old line. Test: `no_river_stands_over_the_land_it_runs_through`.
- **Weather** (`weather.rs`, `weather/front.rs`). One field of pressure serves the town and the land outside (`front::pressure`), and passes from one state to the next in 20 minutes instead of jumping every 90 seconds. The sky follows a change after 45 seconds and slowly. Fog comes between 4:30 and 8 only, by the clock people have (`Water::day`) and not by that of the water, is grey and leaves about 100 m of sight. The erosion of long ago keeps its own forcing (`bygone`).
- **Talk.** "I don't know" and its like are read as `Analysis::shrugs`: the matter is dropped, and after a few of them, or when the patience is gone, the other one says goodbye. After `STAYS` seconds without a word from the player they go (`Session::departs`); whoever writes holds them back as before. The voice asks less, does not begin every line alike (`Conversation::freshly`) and always says goodbye (`reply::goodbye`). Villagers pass on only what can be called a topic (`Society::speakable`), and a greeting gets the answer that belongs to it.
- **Bandits** (`talk/bandits.rs`). How far the player had run was measured from the place the band was walking to, so that a fight on their way ended in the same frame, with a jeer, again and again. It is measured from where they met. A drawn sword within 8 m is answered with swords.
- **`Y`** in a conversation is a letter. `Ctrl+Y` or the button draws the knife there; outside of conversations it is still `Y`.
- **Large towns have bandits too.** `camp` found no place that was 17 m from every house of a town with 200 of them, and no band ever came. It now looks as far as the corners of the land, and at last 8 m from the houses.
- **Nobody is seen through.** The film pass read the depth of the prepass, which has no people in it, and laid the shade of the grass and walls behind them on them. It now reads the depth of the finished picture (`cinema/film.rs`). The blue shape of the player behind things (`silhouette.rs`) is drawn only from high above. The depth pass of skin and hair (`portrait.rs`) writes how they move, so that TAA no longer mixes them with what was behind them.

## Stage 70 — Healing, loot for sale, singles, carts outside the gate and lines to choose from

- **Bandages** (`harvest/craft.rs`, `Recipe::Bandage`). Two bundles of fibre make one, by hand, in every era. "Balut luka" in the inventory winds it about the wound that bleeds or hurts most (`Society::bind`). A bound wound closes faster and festers less (`BodyRules::dressing`).
- **The healer** (`chronicles_mind::mend`, `talk/healer.rs`). Every place has one. "Obati lukaku" is answered with a treatment for coins, with the price if there are too few, or with who does it and where they are. **Sleep** in a bed heals as much as it rests (`Society::slept`, `BodyRules::night`).
- **Loot** lies in the inventory as pictures, below the rest (the wheel turns the page), and is sold at the stalls for what it guards or cuts, less what is torn (`Piece::worth`).
- **Singles.** Nobody under 24 begins a new world married, and about two fifths of the residents have nobody yet. Saved worlds keep their marriages.
- **Carts wait outside of the gate** (`ride/caravan.rs`, `Berth`). They followed the merchant, who goes on foot, through streets a person fits through. The cart now stands beside the road outside of the town, follows the merchant from there and is left there again. At most two merchants of a town are under way (`ABROAD`) and nobody in the first two hours of a world. Test: `carts_keep_out_of_houses`.
- **Three lines to choose from** (`talk/quick.rs`, `dialogue/options.rs`). While the answer is being spoken the language model writes three things the player might say next (`Voice::suggest`); it stops as soon as somebody types. `1` to `3` or a click says one. Without a model, or after 2.5 seconds, the mind has its own. A healer's first line is the treatment and its price.

## Stage 71 — Streets that are walked, fields, children and people who notice

- **Streets** (`chronicles_core::movement::lanes`, `Lanes`). Every square of the town is street, path or grass, and a way across the grass costs more than one along the street. Residents, porters and workers take the streets where they are not far out of the way (`life.rs`, `whole_way`). Test: `people_walk_in_the_streets`.
- **Farming** (`chronicles_core::farm`, `build/farm.rs`). `Shift+K` takes the hoe and goes through grain, cabbage, flax and beans, `E` does what the bed before the player wants next (till, sow, water, weed, harvest), and `Delete` gives it up. Growth depends on water, weeds and weather. Harvest is food, fibre and seed. Up to three residents have fields of their own. The hours of growth and the yields are proposals, not measurements.
- **Children** (`chronicles_mind::childhood`, `talk/brood.rs`). Up to three they are carried in a sling, up to ten they are children and until eighteen teenagers, with the stature and the head of their age (`Profile::childlike`, `Skeleton::head`). Residents' children come along by themselves once they are four, and a place whose people have none gets some, once (`Folk::raised`), in old saves as well.
- **What does not happen to anybody under eighteen:** no romance, no marriage, no studio, no undressing and no sword or knife drawn on them. The body of a child has no grown build.
- **Captivity** (`Bondage`). Bandits carry children off, and the player too if they are a child. Seven chapters with three ways each (defy, learn, care) shape will, craft and ties, and these the traits, values and memories of the grown up. It ends by escape, by ransom or when the band falls. It is told in words and nothing done to anybody is shown.
- **War.** A child struck by falling stone is gone at once. No wound and no body is drawn (`blade/panic.rs`).
- **People notice who passes** (`chronicles_mind::regard`, `talk/regard.rs`): a greeting by how they know the player, or a word about a wound, a drawn sword, work in the field, rain or the late hour. Children come over with questions (`Overture::Curious`). None of it needs a language model.

## Stage 72 — Children who look like children, and a town without hitches

- **Children** (`face/child.rs`, `Skeleton::{legged, level}`, `body.rs`, `childhood::legs`). Face and proportions follow the age instead of a grown body made smaller. The mesh keeps its grown layout (`Skeleton::bind`) and is stretched in the pose, so that marks, skirts and wounds stay where they belong.
- **Babies** (`infant.rs`, `talk/brood.rs`). The blocks in the sling are replaced by a sleeping child with skin, face, hair and clothes, made on another thread.
- **A way round is remembered** (`SpatialState::detour`). One resident who crossed the town searched the whole map again at every step, and the picture did the same once more: 75 ms each, twice a second. The corners found are kept until the goal is reached or something is built across them. Older saves lack the field and load.
- **Newcomers** (`Cast::coming`) are made on other threads, 110 ms each before. The far mountains stay until the new ones are done. A face that is turned away from the camera is not made anew for a blink (`Pose::away`).
- **Horses** that were never moved, as when a talk holds the world still, are put on the ground and no longer drawn at the middle of the scene.
- **Speed** (medieval town, seed 3256427154205002185, 1600x900, medium, RTX 3050 laptop, development build, one or two runs each): from above 35 to 46 FPS, over the shoulder 24 to 39. 95 of 100 pictures come within 30 and 37 ms, before 145 and 164 ms. What is left is mostly cloth, hair and skin sent to the graphics card, and the card itself.

