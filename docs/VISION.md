# Vision and roadmap

The Chronicles aims to be a copy of the real world as a game: people who decide for themselves, on a planet that follows the laws of nature, where things can happen that nobody wrote.

This is more than one person can build. That is why the project is open source, and why this page says where it is going, what exists today, and [which parts you can take](#where-you-can-help).

The goals are the project owner's. The tables describe the code as of December 2026. The designs under "How" are proposals: discuss them in an issue before building something large.

## The six goals

### 1. People who decide for themselves

Residents should be as realistic as possible and choose their own actions.

| Today | Missing |
|---|---|
| Temperament, needs, memories, bonds, conscience, family, work | Actions come from fixed lists, such as `Activity` and `Response` |
| Each acts on what they know and believe, not on the truth | Plans of several steps towards a goal of their own |
| They start conversations, ask for favours, court, forgive and plot | Shared occasions, songs and customs that they make themselves |

### 2. A world that follows the real one

Climate, oceans, geology, plate movement and astronomy should work as they do in nature. Mining belongs here: what lies in the ground decides which era people can reach.

| Today | Missing |
|---|---|
| A planet of Earth's circumference, with seeded geography | Plates, and the mountains, volcanoes and earthquakes they cause |
| Climate with trade winds, rain shadow, El Niño and La Niña, cyclones | Rock types, ores, mining |
| Rivers, floods, droughts, erosion, ocean temperature | Ocean currents, tides, salinity |
| Day, night and seasons | A moon and planets with real orbits. The moon is only drawn in the sky |

### 3. Plants and animals that breed

Flora and fauna should be generated, and should cross and inherit.

| Today | Missing |
|---|---|
| Plants made by code, chosen by habitat | Genes, inheritance and crossing |
| Seeds drift, and forests grow, die and recover | Selection: what suits a place spreads there |
| Six animals with several coats | Food chains, birth and death of animals, new forms |

### 4. Things the developers did not think of

The game should be able to surprise its makers. If a resident or the player invents something nobody built in, it should be generated and appear in the player's interface.

| Today | Missing |
|---|---|
| A few fixed recipes: handle, stone axe, wall frame | Materials with physical properties |
| Ten eras, chosen when a world is made | Eras that are reached through discoveries |
| | Experiments, inventions, and an interface that can show an object it has never seen |

### 5. A place to try out decisions

Someone with an ambition, in politics for example, should be able to try it here first, and see how people react to the way it is worded.

| Today | Missing |
|---|---|
| Residents judge typed words by who they are and what they remember | Speaking to a crowd |
| Offices, laws, factions, rumours and plots | Trying the same moment again with other words, and comparing the reactions |
| | A clear account of why each person reacted as they did |

**This is not a forecast.** It can show reactions that are possible, and the reasons for them. It has not been tested against how real people behaved, and a language model brings biases of its own. The game must say so wherever it shows such results. Comparing it with real data is part of the work.

### 6. Language AI as part of the world

The procedural simulation carries the game today. Language AI is meant to take a growing part in it, not only to put words to what has been decided.

| Today | Missing |
|---|---|
| A local model helps to read the player's words and writes the answers | Proposals for actions, plans, inventions and names |
| The game works without a model | A choice of which moments deserve the model's time |

The model runs on the player's own computer, and its licence must allow use with an open source game.

## How the unforeseen becomes possible

One principle holds the goals together:

> **Anyone may propose anything. The laws of the world decide whether it works.**

A resident, the player or a language model may propose an action or an experiment that is on no list. The simulation then works out what comes of it.

**An invention.** Nobody writes a recipe called "bronze". Copper and tin have melting points, hardness and rules for mixing. A resident with a hot enough fire tries them together. The simulation calculates a metal that is harder than both. A model, or a generator without one, gives it a name and a description. The recipe is now something that one person knows, and can teach, sell or take to the grave.

**An action.** A model proposes that a widow opens her house to travellers. The simulation checks whether she has a house and food, whether she knows how, whether it fits her values, and whether she dares. Only then does it happen, with its real costs.

For this to stay a simulation, and not a story:

1. **A proposal changes nothing by itself.** It passes the same checks as any other action: ability, knowledge, materials, place, time.
2. **Results come from properties, not from words.** Calling a sword unbreakable does not make it so.
3. **What was accepted is saved.** Loading a world never asks the model again, so the same save gives the same history.
4. **It can be explained.** For each event, one can look up who proposed it, what was checked and why it succeeded or failed.
5. **It works without a model.** Residents then propose from what they know, with seeded variation. There is less variety, but the world still runs.
6. **It stays quick.** A local model cannot think for everybody all the time. It serves the moments that matter; the simulation carries everyday life.

## Roadmap

The order follows what depends on what. There are no dates.

| Step | What | First useful result |
|---|---|---|
| 1 | **Geology and materials.** Rocks and ores from the history of the land, properties of materials, mining | Dig, find ore, and see why it lies there |
| 2 | **Experiments and discoveries.** Knowledge held by people, inventions, eras that are reached | A village finds a metal that nobody put in a list |
| 3 | **Proposals from language AI.** Residents get ideas that are on no list, and the world checks them | A resident does something unforeseen, and the game can say why |
| 4 | **Genes and crossing.** Plants first, then animals | Two plants crossed by a farmer give a new one |
| 5 | **A place to test words.** Speeches, crowds, trying again and comparing | One speech in two wordings, and the reactions side by side |

Step 4 depends on none of the others and can start at any time. So can astronomy, tides and ocean currents. The parts of step 5 that repeat and compare a conversation can also start now.

## Where you can help

Each of these can be done on its own:

| Task | Useful knowledge | Start at |
|---|---|---|
| Plates, rock types and ore deposits from a seed | Geology | `game/chronicles_game/src/planet.rs`, `landscape.rs`, `hydro/world.rs` |
| A table of materials with sourced physical properties | Materials science, chemistry | A new crate without Bevy |
| Orbits of the moon and planets, phases, tides | Astronomy | `game/chronicles_game/src/daylight.rs`, `climate.rs` |
| Ocean currents and salinity | Oceanography | `game/chronicles_game/src/climate.rs`, `hydro/` |
| Genes for plants | Genetics, botany | `game/chronicles_game/src/growth.rs`, `vegetation.rs`, `ecology/` |
| Genes, birth and food for animals | Genetics, zoology | `game/chronicles_game/src/fauna/` |
| Replaying a conversation with other words | Rust, game interfaces | `crates/chronicles_mind/src/dialogue/`, `game/chronicles_game/src/talk/` |
| Checking residents' reactions against published studies | Psychology, political science | `crates/chronicles_mind/src/rules.rs`, `conscience.rs`, `politics.rs` |
| Testing small local models on proposals | Language models | `crates/chronicles_voice/` |

New simulation code belongs in a crate that does not depend on Bevy, so that it can be tested without a window. Cite the source of each scientific value, and say so where a value is chosen for play.

Read [Contributing](../README.md#contributing) and the [simulation principles](PROJECT_CONTEXT.md#4-simulation-principles) first, then open an issue saying what you would like to take.
