# The Chronicles

[![Rust CI](https://github.com/reamura87/chronicles/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/reamura87/chronicles/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)

A life simulation in a world made entirely by code. Every world grows from a seed: its land, rivers, weather, houses and the people who live there. The residents remember what you say, feel something about it, and answer in their own voice.

The aim is a copy of the real world: people who decide for themselves, on a planet that follows the laws of nature, where things can happen that nobody wrote. Most of that is still ahead. The [vision and roadmap](docs/VISION.md) says what exists, what is missing and where you can help.

Built in Rust with [Bevy](https://bevyengine.org) 0.16. Version 0.05, in active development.

**New in 0.05:** children who grow up, fields to farm, war between towns, trading caravans, famine and migration, horses and carriages, armour and loot, a larger character studio, and fewer stutters in busy towns. The [migration status](docs/MIGRATION_STATUS.md) lists every stage.

### Debug 004 · Malam pertama

Run `cargo run -p chronicles_game -- --debug-004` for a random solo start. Add
`--seed 4217` to revisit a particular world. F5 saves and F9 loads in
`saves/debug-004/world-<seed>.json`. F6 shows the seed.

Walk with WASD, hold Shift to sprint. Shallow water slows movement and deep water blocks it.
Stop within two metres of a marked find and press E. Movement cancels the action.
J opens inventory and C eats ripe fruit when hungry.

1. Gather two hard stones. Press 5 to chip a head and keep the hammerstone.
2. Gather two bundles of plant fibre. Press 6 to twist a cord.
3. Find a forked branch. Press 7 to bind the head to the handle.
4. Left-click near a tree to use the stone axe.
5. Press 0 to make a pick from a branch, two stones and two bundles of fibre.
   Left-click near a boulder to mine it.

The starting patch is checked for reachable materials. Beyond it, foraging
uses a moving 3 × 3 window of 16 m tiles. Look for stones on slopes and river
banks, branches in woods and along shores, fibre on grassland or damp ground,
and fruit in warmer, moist areas. Some terrain offers very little. At high
debug travel speeds, stop to let the local resources appear.

Left-click a fallen tree twice to cut logs. G starts or stops dragging a log.
Left-click a log twice to split it into boards. Collect boards with E or a click.
Press F5 before leaving. F9 restores harvested locations, landed axe hits,
fall progress, stumps, logs and loose boards. Dragging and unfinished swings
stop on load. Older Debug 004 saves keep their inventory and starting patch.
Wood positions that older builds never recorded cannot be recovered.

[![Scenes from the game: the village, a conversation, the character studio, the weather, other lands, a river and a house being built](https://github.com/reamura87/chronicles/releases/download/v0.01/preview.webp)](https://github.com/reamura87/chronicles/releases/download/v0.01/preview.mp4)

**[Watch the preview with sound](https://github.com/reamura87/chronicles/releases/download/v0.01/preview.mp4)** (48 seconds, 1080p, recorded in version 0.01)

> **For adults (21+).** The game can show violence and blood. The game's text is mostly Indonesian.

## What is in it

- **Seeded worlds.** A planet the size of the Earth with 16 kinds of land, from polar to rainforest, with rivers, oceans, seasons, storms and floods. Each new world has its own residents, era and culture.
- **Residents with minds.** Temperament, needs, memories, bonds, conscience, family, work and politics. They sleep, work, meet each other, fall in love, fall ill and grow old.
- **Conversation in your own words.** Type anything, or pick one of three suggested lines with `1` to `3`. The simulation decides what a resident thinks of it. A language model on your own computer can put the answer into words, but the game also works without one.
- **Voices and faces.** Each resident has a voice, and expressions drawn from their own seed. Lips follow the words.
- **Bodies.** They breathe, walk on uneven ground, gesture, embrace, weep, age and get hurt.
- **Followers.** Press `Enter` beside a resident and choose **Recruit**. Outside town, light a fresh campfire with `Ctrl+8` and one wood to meet a traveller. Talk again to choose their next task. **Fell trees**, **Mine stone** and **Gather food** send them out for supplies. Choose **Mine cave ore** outside a cave within 36 m of its mouth. Miners follow the tunnels down to available seams and carry the ore back out. **Serve as soldier** protects you, **Patrol here** walks a circuit and **Guard here** holds the post where you gave the order. Use **Follow** to resume travelling or **Dismiss** to part ways.
- **Farm and raise livestock.** Recruit a worker, stand on open farmland and choose **Bertani** (Farm crops). The worker cares for up to 20 beds, replants and carries the harvest to a finished store. Once a day nearby households short of food and hungry NPCs receive portions from the store, hungriest first.
- **Build a livestock pen.** Talk to a follower with `Enter` and choose **Beternak** (Raise livestock) near a finished store. Leave a clear, level 5 × 5 m plot. The keeper feeds a hen and a doe, collects four pieces of wood from the store or fallen branches, and builds a fenced yard with a shelter. A rooster and a buck join once the yard has enough fodder. When fibre runs low, the keeper looks for more and pauses breeding, keeping the current herd. A chick grows up in two fed days and a kid in four. Each yard has space for six animals. Inspect construction, young, daily rations, eggs and milk with `Ctrl+E` at the store.
- **Plan a village.** Open the house editor with `B`, then press `V` for **Desa**. Use `G` for 1, 2 or 5 m spacing and the arrows to shift the 40 × 40 m grid. Hover over a street and press `T` to align the grid, or turn it with `R` and `Shift+R`. `Home` resets the angle. Drag to shape houses and stores. The planner fits each floor to connected land, leaving roads, open water and steep banks clear. Mark fields or a 5 × 5 m pen, draw walls and click with **Gerbang** to set, close or reopen a gate. In the valley, **Gali** cuts a ditch and **Timbun** reuses the soil. Undo with `Ctrl+Z`, redo with `Ctrl+Y` and apply with `Enter`. Houses still need supplies and labour. Approach an unfinished plan and press `B` to edit it.
- **Shape a courtyard.** Use the same grid angle for several adjoining house or store strokes. Leave the inside of an L or U clear. For a taper, narrow the strokes one tile at a time. To follow a bend, draw the road first and paint up to it. The planner keeps the street clear and fits sloping walls where the lot is wide enough. The roof follows the wings. Rooms remain editable on the local grid.
- **Build upstairs.** In the house editor (`B`), use a plot up to 20 × 20 m. Try **Wisma Besar** in the medieval era for a 14 × 12 m house with an L-shaped upper floor. Leave four consecutive indoor squares free against a wall, plus the square beside each end. Press `Ctrl+PageUp` to add a floor with stairs, up to four floors including the ground floor. Switch with `PageUp` and `PageDown`. Erase part of the upper outline to step the building back. Draw rooms and place furniture separately on each floor. Press `T` to check the roofs or `Ctrl+PageDown` on the top floor to remove it.
- **Place stairs by hand.** In `B`, click a stair icon or press `J` to cycle through straight, L and U stairs. Turn with `R` and mirror the bend with `M`. Click the first step on the plan. Leave a free square at each end of the arrow. A single-storey house gains an upper hall. Choose the departure floor with `PageUp` or `PageDown`. Each flight can have its own position, turn and shape. On the top floor you edit the flight arriving there. Keep a path between landings. Undo with `Ctrl+Z`.
- **Extend a floor.** Go upstairs with `PageUp`. Drag **Balkon** alongside a room to draw an open terrace with railings, or extend a room past the floor below. Posts appear beneath the overhang. Press `P` and click a grid corner to add or remove a support. Put a replacement beside a required post before removing it. Press `G` to toggle a railing or drag along balcony and stairwell edges. An open edge lets people fall. A balcony or stair tread below can break the fall. Companions and following soldiers use the stairs to reach you. `Ctrl+P` restores automatic supports and railings for the selected floor. If the wall has no clear opening, add a door between the room and the terrace. Use `T` to check the exterior and `Enter` to stake the plan.
- **Falls and rescue.** A heavy landing can break a leg and knock out either the player or a resident. A critical victim dies without first aid. A nearby adult, including a companion, can run over and kneel to stabilize them. Upstairs, someone already within reach can help on the same floor. On the ground, the rescuer can carry an unconscious patient with a broken leg to an available healer. A healer already there can set the leg on site. Without a route or a healer, first aid still helps. Emergency splinting costs no coins and the patient walks slowly while the leg heals. Sprinting becomes available again once the fracture heals. You can also approach a fallen resident and press `Enter` to help.
- **Face the street.** In **Desa**, align the grid before painting a lot. New houses and stores keep that angle when the grid turns again. In the house editor, press `F` or click **Ikuti jalan** to point the entrance towards the nearest street. Use `R` and `Shift+R` to turn the house by 15°. When placing an object, `R` turns that object. The arrows beside the angle always turn the building. Use `T` to hide the roof and edit the rooms.
- **Follow the terrain.** Inside **Desa**, press `C` to switch between straight roads and **Jalan kontur**. For a bend, hold Shift and click the place you want to pass through, then drag from the start of the road to its end. Right-click to cancel a pending bend. Use `G` to narrow the road if a pass is too tight. Press `Enter` to apply. Residents use the new road after construction and after loading a save.
- **Found a village.** Choose a dry, clear plot on the surface, including land outside the starting valley. **Build a village** gathers supplies for nearby plans or starts a cottage with a storage room. **Build together** helps with a supplied plan beside the player. To draw your own storehouse, open `B`, add a **Gudang** (Storage) room and stake the plan with `Enter`. Once finished, the nearest store within 768 m of a work order receives the workers' loads. Builders draw the materials their plans still need. Stand inside or within 1.6 m of the building and press `Ctrl+E` to inspect the stock or `Ctrl+Shift+E` to collect it all.
- **Building.** Draw a house room by room on the spot where it is to stand, stake it out, bring the wood, stone, clay and fibre it takes, and walk in when it is done.
- **Towns of three ages.** Stone Age camps, classical cities with temples and medieval towns with churches, laid out anew from every seed. Climb the stairs of the houses, and watch people shop, carry loads and bring things to each other's doors.
- **Six kinds of place.** From a baron's hamlet of ten houses to an emperor's walled capital of three hundred, amid fields, paddies, pastures and roads that suit the climate.
- **A new map every time.** Continents, ranges, deserts and forests from the seed, with more than a hundred towns on each continent. Click the map in World Creation for the complete atlas. In play, press **M** or **/**, or click **Peta [M]** at the top right. Click the map to cycle through local, regional, purchased routes and world views. Close it with **M**, **/** or **Esc**. Explore to fill it in, or ask a resident “Tunjukkan peta” or “Show me your map” for free directions.
- **Survey a generated town.** Outdoors, press **Ctrl+F10** to fly above the player. Use **WASD** to move horizontally, **E** to climb and **Q** to descend. Turn with the mouse or arrow keys. The wheel adjusts speed from 2 to 128 m/s. Hold **Shift** for 8× speed. Release the movement keys for full terrain detail. The world keeps running and the travel map stays with the character. **Esc** closes an open map first, then returns the camera to the player. **F10** alone still cycles scenic views.
- **Fly to any part of the world.** In debug flight, **M**, **/** or **Peta [M]** opens the complete atlas. The white ring marks the camera, turquoise the start, red the capitals, gold the cities and cream the smaller settlements. Hover for names and use the wheel to zoom at the pointer. Left-click a marker to fly above the generated town centre or click elsewhere to go there. Right-click for the exact map position even beside a marker. The first map or town may take a moment to load. The character stays in place and the travel journal keeps its own discoveries.
- **Maps for sale.** Talk to a nearby resident and choose **Lihat tawaran peta** or **See map offer**. Once the seller has described the map, choose the buy button with the price or cancel. You can also type “Beli peta” or “Buy map” and then “Setuju beli peta” or “Confirm map purchase”. Local sheets cost the price of a meal. A sheet with intercity routes costs a scribe's daily wage. Click the travel map past the regional view to inspect each purchased route. The surrounding terrain stays hidden until you explore.
- **Merchant caravans.** In a generated world, look along the roads outside the gates during daylight. From the Bronze Age onward a travelling trader leads two horses and a covered cart. Press **Enter** by the trader marked **Karavan** to talk. A merchant can sell a road once they reach the destination. You can meet them there, on the way home or on a later trip. The map keeps the bends and detours of the trip they sold you.
- **Trade on the road.** Press **Enter** beside a caravan, choose **Berdagang** or type “Trade”. The panel shows the route, both purses, quantities, and unit prices in coins. The last column shows the destination price and flags low or exhausted reserves (**langka**, **habis**). Click a row to buy one, or switch to **Jual barang** to sell one. You can also type “Beli kayu” or “Sell wood” while viewing the corresponding offer. The destination receives only the remaining load. Its merchants may send different wares on the return journey.
- **Local supplies.** Household purchases and stall restocks draw on the same town store as outgoing caravans. Work shifts, harvests, repairs and available materials affect supplies. If a route closes, demand can exhaust imports and raise prices. Opening the road allows deliveries to resume. The town receives stock when the carrier reaches its gate. Caravans compare expected profit and distance for both legs. They keep local reserves and prioritise food deliveries to empty markets.
- **Food shortages.** When a household runs short, hungry adults can walk to a neighbouring market. They pay the going price on arrival. If no affordable road is available, they can look for wild fruit. The inspection panel shows what they are looking for.
- **Famine and migration.** Prolonged hunger can make NPCs ill and eventually kill them. Regular meals allow gradual recovery. After eight straight days of short rations in a town with scarce food, an NPC household can travel together to a better supplied neighbour. They settle only once everyone reaches the gate. From then on their work and purchases affect the new market.
- **Children.** Babies sleep in a sling on a parent's back, children look and move like children, and teenagers grow into adults. They run about, ask questions and learn from their parents. Play as a child, and what happens to you shapes who you become. Nobody under eighteen takes part in romance, and no weapon can be drawn on them.
- **Farming.** Take the hoe (`Shift+K`) and choose grain, cabbage, flax or beans. Till, sow, water, weed and harvest with `E`. Growth depends on water, weeds and weather, and residents keep fields of their own.
- **Families, nobles and a guard.** Residents know their grandparents, parents and children, whom they learned their work from and what happened to them: ask, or press **F6** in a conversation. Nobles expect the right words and a bow (**F4**), and lose patience. Soldiers patrol the gates; join them, keep watch for pay, and hold the gate when another town comes.
- **Work and a market.** Ask a resident for work: carry loads, gather, forge, or hunt the bandits outside with a mandate from the town. Spend the wage at a market with traders and shoppers. At night the stalls are covered and everybody goes home.
- **Sword fights.** Bandits were somebody once: each has a family, a lost trade and a reason. They ask for money first. Pay (`1`), threaten (`2`), fight (`3`) or ask how it came to this (`4`). In a fight the left button cuts, the right button thrusts, and holding `F` wards off; a ward raised in time throws the other blade back. A sword of your own hangs at your hip: buy one at the market or make one (`3`), and draw it or put it away with `1`.
- **Armour and loot.** Take what a fallen bandit wore and carried (`E` beside them): mail, a breastplate, a helmet, a sword. Every piece has its own protection against edge and point, weight and wear, and once you put it on (`U`) you look as they did.
- **Crime and its price.** Bandits roam the country without any errand. You can strike down anybody, but what is seen is not forgotten: the watch comes, and you pay, talk your way out, go to the cell or fight. Prices rise, people flee you, and your name in the town falls.
- **War between towns.** Towns like or hate each other. When it comes to war the ruler names the cause on the square, soldiers call up the citizens one by one, you among them, and after a short speech everybody follows the banner to the enemy's fort: the open field, the ram at the gate, and the capture of their leader. Win, and you get your share and the spoils. Lose, and you run or sit in their cage.
- **Wounds and healing.** Dress a wound with a bandage, pay the healer of the town, or sleep it off. Hunger, cold and illness weaken people, too.
- **Character studio.** Shape eyes, nose, cheeks, jaw and forehead with numbered sliders, mix colours on a wheel, choose among 33 cuts or design one, grow one of nine beards, and change body, age and voice. Expressions and voices can be generated from a seed.
- **Animals, trees and stone.** Pet the animals, gather wood and stone, make tools and trade at the market.

All visuals are generated by code: no image files, no imported artwork. The head and body start from CC0 data that was converted to Rust.

## Run it

You need [Rust](https://rustup.rs) (stable, 1.85 or later) and a graphics card that Bevy supports. On Debian or Ubuntu, install these first:

```bash
sudo apt-get install pkg-config libasound2-dev libudev-dev libx11-dev libxi-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev
```

Then run the game from the root of the repository:

```bash
git clone https://github.com/reamura87/chronicles.git
cd chronicles
cargo run -p chronicles_game
```

The first build takes a while. The game opens with the screen for a new world, where you choose the world and your character.

Everything is in this one world: the town of your age with its people, work and market, the woods and boulders around it, and the caves beyond. Pick up branches, stones and fruit with `E`, make a handle (`5`), an axe (`6`), a pick (`0`) and a sword (`3`), fell trees and split them into boards for building, and press `.` for the way to the nearest cave. The debug modes below only show single parts of it.

| Option | What it does |
|---|---|
| `--seed 42` | Starts from this world seed |
| `--era medieval` | Starts in this era: `paleolithic`, `neolithic`, `bronze`, `iron`, `axial`, `classical`, `medieval`, `renaissance`, `industrial` or `modern` |
| `--rank capital` | Size of your town: `hamlet`, `village`, `town`, `large-town`, `city` or `capital` |
| `--climate tropical` | Where it lies: `cold`, `mild`, `mediterranean`, `dry` or `tropical` |
| `--residents 24` | Number of residents, 4 to 24 (default 16) |
| `--skip-creation` | Goes straight into the world |
| `--profile-gameplay` | Measures frame times during a walk in `--world`, `--debug-004` or a town scenario. Add `--shoulder-only` for one camera and `--passes` for a separate graphics breakdown. Autosave is disabled during measurement. |
| `--long-walk` | With `--profile-gameplay`, hold one direction for 60 seconds per view. Obstacles still block movement. Check `distance_m` to confirm how much terrain was actually crossed. |
| `--debug-001` | The small test village with Arthur, Selena and Luna |
| `--debug-005 --era purba\|klasik\|pertengahan` | Looks at one town after the other, and saves nothing by itself. `;` goes on to the next age, `'` to another world. `--seed N` brings one back |
| `--debug-006 --era klasik\|pertengahan` | The same town under siege. `,` shoots the trebuchet at the house in view, Shift+`,` throws a burning stone, Ctrl+`,` turns the bombardment on and off |
| `--debug-007` | A medieval village where everybody is single and can fall for the player. **F3** calls somebody over; in a conversation it makes them ready for the next step |
| `--debug-008` | A medieval village at war: the player serves in its guard, and enemies come to the gate after 14 seconds |
| `--debug-011` | The ruler of the town goes to war with a neighbour right away. Works with `--world` and an era |
| `--debug-009` | Begin anew, lost in the woods: the character you designed last knows nobody, is known to nobody and owns nothing |
| `--debug-010` | The same, as a stranger at the gate of the town. Both are in the settings (**F1**) of any world too |

Options go after `--`, for example:

```bash
cargo run -p chronicles_game -- --seed 42 --era medieval --skip-creation
```

Worlds are saved in `saves/` with **F5**, with the town, what you built and the trees you felled.

See [gameplay frame times](docs/PERFORMANCE.md) for measured siege and walking results and the commands to reproduce them.

**The build ends with `LNK1120` and names that contain `.llvm.`?** The code is fine; the cache of an earlier build is damaged. Delete the cache and build again. That takes some minutes once:

```powershell
Remove-Item -Recurse -Force target\debug\incremental
```

### The residents' language model and voices

Both are part of the game and run on your own computer. Nothing is sent to the cloud. They are too large for this repository, so install them once. On Windows:

```powershell
powershell -ExecutionPolicy Bypass -File setup.ps1
```

| | Download | If a computer cannot run it |
|---|---|---|
| [Language model](tools/llm/README.md) (Qwen3 4B, llama.cpp) | about 2.6 GB | Residents answer with the mind's own replies |
| [Voices](tools/voice/README.md) (Supertonic 3) | about 400 MB | Residents speak with voices made by rule |

The game starts the language model with the world, starts it again if it fails, and ends it when you quit. Everything stays inside the project folder. The linked pages cover Linux and macOS.

## Controls

| Key | Action |
|---|---|
| **W A S D**, mouse, wheel | Walk, look around, zoom |
| **Shift** with W A S D | Sprint, while the wind lasts. The wheel with the runner shows how much is left |
| **E** beside a horse or carriage | Get on, or off again |
| **W A S D** in the saddle or on the box | Ride or drive. **Shift** gallops, **Ctrl** keeps to a walk |
| **H** while riding | The horse calls; standing still it rears |
| **X** in a carriage | Change between the box and the seats inside |
| **Enter** | Talk with the resident beside you, and send what you typed |
| **Tab** in a conversation | Handshake, hug, dance and other touches |
| **F6** in a conversation | Their family, work and life |
| **F4** before a noble | Bow |
| **0** with that menu open, or a click on the picture that beats | Ask for the next step: friend, best friend, flower, sweetheart, ring, wedding. If they asked for it, this says yes |
| **L** | The towns round yours: who likes you, who hates you, and how many swords they have |
| **U** | What you wear and carry: put on, take off, drop |
| **E** beside a fallen bandit | Take their armour, helmet and sword |
| **1**–**4** when cards are shown | Answer the watch, the recruiter or the gaoler |
| **E** | Use what is near: drink, rest, buy food, hold to gather wood, stone, clay and fibre, or bring them to a staked plan |
| **C** | Eat |
| **E** at a stall | Buy and sell with the trader, **1**–**7** or a click |
| **E** at work | Lift, put down, strike the iron |
| **F2** in a conversation | Ask for work, or for the wage |
| **Left click** | Fell a tree, cut a log, or mine a boulder with a pick |
| **J** | Inventory and crafting |
| **5 6 7 0** | Make a handle, a stone axe, a wall frame, a pick |
| **8 9** | Buy wood, buy stone |
| **F** | Pet an animal |
| **B** | Draw the plan of a house. Left mouse draws, right mouse turns the view or takes away, **WASD** and the wheel move it, **F** faces a street, **R** turns the house or the selected furniture, **T** toggles the roof, **Ctrl+Z / Y** undo and redo, **Enter** stakes it out |
| **Y** | Attack the resident beside you |
| **Tab**, then **P** and **Enter** | Choose another resident and play as them |
| **Space**, **1 2 4** | Pause, and speed of time |
| **K**, **Esc** | Film camera on or off, free the mouse |
| **M**, **/** | Open or close the travel map. In debug flight this opens the full atlas |
| **Ctrl+F10** | Toggle outdoor debug flight. **Esc** returns to the player |
| **Wheel**, **left click**, **right click** in the flight atlas | Zoom, fly to a town or point, fly to exact coordinates |
| **Shift+K** | Take the hoe and choose what to sow, **E** works the bed, **Delete** gives it up |
| **N**, **- =** | Mute, volume |
| **F1** | Settings |
| **F2** | Character studio |
| **F4** | New world |
| **F5**, **F9** | Save, load |
| **F6** | Show or hide the panel with everything in words |

For trying things out: **\\** adds a resident, **[ ]** change the hour, **Insert** makes it noon, **End** returns to the real hour, **F7 / F8** preview another kind of land and **F11** changes the weather.

## How the code is organised

The simulation does not depend on Bevy. The game only shows it and passes on what the player does.

| Crate | Responsibility |
|---|---|
| [`chronicles_game`](game/chronicles_game) | The Bevy game: rendering, sound, input, interface |
| [`chronicles_sim`](crates/chronicles_sim) | Commands, schedulers and the order of the simulation |
| [`chronicles_core`](crates/chronicles_core) | The state of the world and its rules |
| [`chronicles_mind`](crates/chronicles_mind) | The residents' minds, society and dialogue |
| [`chronicles_motion`](crates/chronicles_motion) | How bodies stand, walk, gesture and touch |
| [`chronicles_horse`](crates/chronicles_horse) | The horse: anatomy, coats, gaits, tack and voice |
| [`chronicles_build`](crates/chronicles_build) | Blueprints, architecture and construction |
| [`chronicles_voice`](crates/chronicles_voice) | The local language model |
| [`chronicles_speech`](crates/chronicles_speech) | Text to speech in plain Rust |
| [`chronicles_time`](crates/chronicles_time) | Calendar, clock and seeded randomness |
| [`chronicles_contracts`](crates/chronicles_contracts), [`chronicles_ids`](crates/chronicles_ids) | Shared data and stable identifiers |

More to read:

- [Vision and roadmap](docs/VISION.md): the goals, what is missing and what you can take
- [Project context](docs/PROJECT_CONTEXT.md): architecture, principles and decisions
- [Migration status](docs/MIGRATION_STATUS.md): what each stage added, and what is still missing
- [Faces, hair and voices](docs/FACE.md) and [bodies](docs/BODY.md)

## Contributing

Looking for something to do? The roadmap lists [parts you can take](docs/VISION.md#where-you-can-help), for people who know geology, astronomy, biology or politics as well as Rust.

Run what CI runs before you open a pull request:

```bash
cargo fmt --all
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Three rules matter most:

1. **Visuals come from code.** CI rejects image files.
2. **Simulation crates stay free of Bevy**, and give the same result for the same seed.
3. **A language model may propose, the simulation decides.** The game must also work without a model.

The scenes of the preview are scripts in [`tools/trailer`](tools/trailer). With `ffmpeg` on the path, `--capture-trailer=tools/trailer/walk.txt --wide` records one of them.

## Licence

The code is licensed under the [GNU General Public License](LICENSE), version 3 or later (`GPL-3.0-or-later`).

Some parts have their own terms:

- **Motion capture** in `assets/mocap`: [CMU Graphics Lab database](assets/mocap/README_LICENSES.md)
- **Face and body data**: CC0, from [MakeHuman Community](docs/FACE.md)
- **Voice model** and `tools/voice/acting.bin`: OpenRAIL-M, learned in part from recordings under CC BY 4.0. [Terms and credits](tools/voice/README.md#licence)
- **Language model and llama.cpp**: Apache-2.0 and MIT, [downloaded separately](tools/llm/README.md#licences)
