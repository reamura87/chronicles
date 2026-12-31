# Bodies that move, age and suffer

Everything here is presentation. Nothing in it moves a committed position or enters a save, except weight, years, wounds and illness, which belong to a resident's mind and are kept with it.

| Where | What |
|---|---|
| `crates/chronicles_motion` | How a body stands, breathes, walks, gestures, falls and touches another one. Geometry only, without Bevy. |
| `crates/chronicles_mind/src/body.rs` | Wounds, illness, strength, shock, weight and what they do to somebody. |
| `game/chronicles_game/src/body_motion.rs`, `stride.rs` | A resident's build, ground, time and clothes for that motion. |
| `game/chronicles_game/src/talk/{bearing,stage,together,chat,ailing}.rs` | What a feeling, a talk, a touch or a wound does with the whole person. |
| `game/chronicles_game/src/body/build.rs`, `growth.rs` | What weight and years make of the shape, sculpted beside the running game. |
| `game/chronicles_game/src/tears.rs` | Tears. |

## The rig

During a conversation, `person/inflection.rs` turns the ribs toward the focus of attention after the eyes and neck begin moving. An accented word lifts the leading shoulder and shifts support. When walking, the shoulders follow the actual gait phase. This layer runs before joint limits and foot placement. Contacts, tools, falls and assisted motions retain their own paths. The effort envelope in `Act::effort` uses the same impact times as the blade and haft so that the face can tense before a blow and release during recovery.

Run `cargo run -p chronicles_game -- --debug-003 --fresh --capture-trailer=tools/trailer/acting-work.txt --wide` with FFmpeg to inspect the hands, shoulders and footwork through three swings and a change of direction. The camera pulls back during the last blow. See [the studio and conversation takes](FACE.md#reading-a-performance) for the facial controls.

67 bones: seven up the middle (pelvis, loin, ribs, chest, neck, nape, head) and thirty on each side (collarbone, a half joint at the shoulder, two parts of the upper arm, elbow, two parts of the forearm, hand, fifteen finger bones, hip, two parts of the thigh, knee, shin, foot, toes). The half joints at shoulder, elbow, hip and knee turn half as far as the joint they belong to and keep the volume of a deep bend. The low parts of arm and forearm carry the twist, so a turned palm does not wring the wrist.

Model space is in metres with the feet at zero, the front toward `+Z` and the figure's own left toward `+X`. Side 0 is the right one. At rest no bone is turned.

The skin is one welded mesh with four weights per point. The weights in `body/weights.rs` are baked by `tools/bind_body.py` from the CC0 MakeHuman base: ramps along the limbs, and heat from the bones for hands and hips. Every joint has limits as people have them (wrist, forearm roll, elbow, knee, neck and each finger), and the solver looks for another way round instead of going past them.

Arms hang from the shoulder joint at about 0.80 of the height, and the collarbone takes roughly a third of the way when an arm goes up. In the armpit the weights are spread wider than elsewhere, because the skin there is drawn out most.

### Regenerating the weights

```
python tools/convert_face.py PATH/TO/makehuman/data
python tools/bind_body.py PATH/TO/makehuman/data
```

Both need numpy, the second one scipy. The source files must carry their CC0 notice, or the script stops.

## The inverse kinematics

The game has had an analytic two-link solver for hip, knee and ankle since Stage 31.1 and a contact plane under each sole since Stage 32. Both now live in `chronicles_motion::{ik, gait}` and do more than before. The same solver takes hands to a mouth, a belly, a shoulder or somebody else's back, where the plane of the elbow is free. The promises of the old file are tests in `crates/chronicles_motion/tests/feet.rs`.

**Walking and running** (`gait.rs`, `run.rs`). Nobody plays a cycle. A foot comes off the ground when the hips have left it far enough behind and swings to where the body will be when it lands, so the same rules carry a stroll, a stop, a turn on the spot and a step to keep one's balance. A walker always has a foot down and is highest over it. A runner is off the ground between two steps and lowest over the foot that stands. The knee gives under the weight, the heel swings up behind, the elbows bend, and the trunk leans into it. Who has to go faster than 2.5 m/s breaks into a run within half a second, and walks again below 2.25. The player walks at 2 m/s and never runs. Residents run when they are needed: at 3.2 m/s, slower with years and weight, and beyond about 65 years or when very heavy only at a brisk walk. Whoever has run is out of breath for a while.

Every frame the parts settle in the order they depend on each other: what the person means to do, the feet on the ground, the pelvis between them so that the weight stays over the soles, the spine, the head and what it looks at, the legs, and last the arms. A shoulder that goes up takes the other one along, a hand that is lifted is answered by the trunk, and a head that turns brings the chest after it.

**Under the player's fingers.** `Trail::brisk` lets the player's body gather speed and stop half as quickly again as a resident does. While somebody comes round (`Walker::turns`) the steps are short and quick and stay below the hips; the foot that is furthest off the new way goes first, and one that is still down comes along on its toes rather than let the legs be pulled apart. The hips do not drop for it. `cinema.rs` looks ahead of whoever walks by exactly what it lags behind, so they keep their place in the picture when they set off, turn and stop. `tests/player.rs` leads a body by all sorts of keys and holds it to that.

**The axe** (`act::Swing`). Hands follow the haft: a blow is given as where the grip is and which way the haft points when it is ready, raised and in the wood, and both hands are worked out from that. The hips go first, then the chest, then the arms, and the blade lands 0.54 s after the click, when `timber.rs` lets the chips fly. Such acts (`Act::by_hand`) keep the learned motion off the arms. `tests/axe.rs` checks the blade, the edge and both hands. `Act::Mine` is such a blow with a pick, down on a boulder. `Act::Gather` reaches for what lies on the ground: the hand is on it at `GRABS`, it is in the bag at `STOWS`.

**Loads** (`Act::Lift`, `Carry`, `Shoulder`, `PutDown`, `Browse`). `Ask::lies` says where a load stands, on the ground or on a table; the lower it is, the more the knees do. Both hands are under it at `HOLDS`, it is up at `LIFTED`, and they let go of it at `LEAVES`. `Act::afoot` names what goes on while somebody walks: the legs take shorter steps under a load. `Pose::burden` in the game says where the load itself is, between the palms or on the right shoulder. `tests/axe.rs` checks that both hands reach it and that nothing jumps.

## Breath, laughter and weeping

Breath is under everything. Laughing and crying are ways of breathing: a laugh drives the air out in pushes until the lungs are empty, a sob takes it back in catches. Belly, chest, shoulders, head and jaw follow the same pushes, so they never disagree. A cough does it once more, with a hand that comes up in time.

## Gestures

`act.rs` holds 70 of them, written as a few moments each: where the hips, the back, the head and each hand are meant to be, and how long it takes to get there. The body travels between them by itself, so any gesture can break off at any time and flow into any other. Contacts are places on that person's own skin (`marks.rs`), read off the finished mesh. A hand meets this person's mouth, whatever their build.

`talk/bearing.rs` gives each expression its rows of gestures. A resident's expression seed picks a signature among them, so one person covers their mouth when they laugh and another holds their belly. `follows` links feelings: whoever goes from joy to a fright, to anger and to tears passes through what connects them.

Hair can be tied up, let down, tucked behind an ear and wound round a finger, with the same locks (`hair_motion/shape.rs`).

## Two people

Handshake, *salim*, hug, three kisses, walking hand in hand and carrying. Both bodies move by themselves and see each other as they were a frame ago. The posture is worked out from both builds, so hands lie on this back and faces meet without going into each other. Whoever opens a talk while standing in the other's arms makes room first, both of them at once. The bellies of two very heavy people press a few centimetres into each other when they kiss. The mind decides who may touch whom. Under eighteen only a handshake and a *salim* exist, and there are no kisses on the lips between kin.

In a conversation **Tab** opens the row of touches and **1–6** choose one. Walking hand in hand and carrying last until **X** ends them. Residents let go by themselves at the edge of the valley, or when hunger, thirst or sleep calls after a while.

Two residents who love each other sometimes take hands after a talk. They walk to the lake or the river, whichever they feel like of those within 24 metres, stand side by side and look at the water for a while, and go back to their day.

## The knife

**Y** beside somebody (**Ctrl+Y** while talking) opens the choice of a place: chest, belly, back, an arm or a leg. **1-7** or the arrows and **Enter** choose, **Escape** puts the knife away. `talk/blade.rs` directs it, `together/stab.rs` moves both bodies, `blood.rs` lets it bleed.

- A wound in the trunk kills. They stand for a moment with both hands on it, go down, and die with their eyes open. An arm or a leg does not kill at once, the second wound does. Whoever can still run, runs, and so does whoever saw it.
- How they take it comes from who they are and what the other one was to them: anger, tears, fear, a plea, clenched teeth.
- Blood soaks the clothes from the wound down, covers the hands that hold it, comes from the mouth, drips from chin and fingers, gathers in a pool, runs downhill in threads, and colours the river it reaches. Only blood is shown, nothing of what lies under the skin.
- On skin it is a liquid like the tears (`blood/rill.rs`, `blood` in the skin shader): a drop gathers, runs in fits and starts, leaves a wet track, and the next one follows the track and goes on beyond it. How thick it lies decides its colour: clear red where it is thin, dark where it stands. Its surface has highlights of its own. What lies on the ground mirrors the sky (`blood/liquid.rs`).
- It is thrown (`blood/spray.rs`): a little when the blade goes in, most of it when the blade is torn out, and then with the heartbeat for some seconds. It flies as threads and drops, leaves specks with tails on the ground, and dots clothes, arms and faces of both. The specks on people are placed by a seed; they are not the very drops that flew.
- The eyes of the dead go dull and do not follow anybody.
- Nobody under eighteen exists in this version of the game.

## Coming round

Nobody is ever set to another heading. `swivel.rs` gives a turn weight: it gathers way, is held to a top speed and slows down before it gets there. The player answers the keys quickest, whoever walks is next, whoever stands takes their time, and stiff or heavy people take longer. `Ask::bound` tells the body where the turn will end, so the eyes and the head set out first, the shoulders follow, and the hips and feet come last, step by step. What lies less than about 22° to the side is only looked at, unless the hands have something to do there.

## From one thing to the next

Whatever is shown is where the next thing starts, with the speed it has. Setting off and stopping count as such a change too, also in the middle of a gesture. The hips leave the leg they stood on in their own time instead of jumping between the feet. The learned layer (`neural.rs`) fades in and out, and it only leads arms that hang: a hand on the hip, behind the back or at the chin stays where it is. `Act::strolls` marks what can go on while the legs walk, such as a hand at the chin, arms round oneself or a wiped eye.

## What somebody goes about with

`talk/airs.rs` sees to it that no face is empty. When nothing in particular moves somebody, what they wear follows from what they are doing (`Activity`), how rested and fed they are, their strain, their nature, the rain and the hour. It holds for 9 to 18 seconds and then gives way to something else that suits the same day. Face, bearing, gestures, length of step and sway of the hips all follow it. Whoever carries something sets their teeth at first and tires after five seconds; a load and a run both leave them out of breath, and the back heaves with it until they have got it back. Everybody also has a step, a swing of the arms and a sway of their own, by their seed.

## Standing about and curves

Whoever has rested for a moment does one small thing every seven to ten seconds: a sigh, a shoulder rolled loose, a stiff neck, rocking on the soles, a look about. Low spirits sigh more, a tense body shrugs more. Whoever walks round a corner leans into it with the whole body, and the eyes are there first.

## Tears

Water gathers on the lower lids until they cannot hold it or a blink presses it out. The drop goes the way that face gives it, slowly on dry skin and quickly where another has run before, and dries. The drops are drawn in the skin's shader, without a mesh of their own, so a weeping face costs hardly more than a dry one. Eyes redden and stay so for a while.

## Pain, illness and fainting

The mind keeps the account (`Society::{hurt, sicken, heal, tend}`): wounds with a place, a cause and a depth, that close or fester; colds, lung fever, wasting and wound fever that turn after some days; vigour, shock and weight. `Society::condition` sums it up for the body.

- A hand goes to the place that hurts and the trunk closes round it. A leg that hurts is spared, an arm that hurts is held. Pain comes in stabs that stop the breath.
- Faces go pale and the eyes tired. Fear, tears and shock come and go by themselves, in company less than alone.
- The ill cough, keep to their bed, and grow thin while it lasts. Whoever is dearest to them sits with them.
- Whoever has too little strength left faints: they sway, the knees give, they fall as gravity has it, lie there breathing and get up bit by bit. They fall to a side where there is room: beside a bed or a wall they come round while they fall. Residents within earshot run right to their side, turn to them while they slow down and drop to their knees. The player can help with **Enter**. Everybody else walks round whoever lies there.
- The player faints too, but is never killed by a wound or an illness. Residents can die. They lie where they fell until the day is over.

- Wounds close by themselves, faster when they are dressed. The player makes bandages of fibre and winds them on in the inventory, pays the healer of a place (`mend.rs`), or sleeps: rest in a bed heals as much as it rests. Nobody is healed at once.

One day of the world lasts an hour of play, so all of this is slow unless it is set in the studio or with a debug word.

## Clothes

Nobody's clothes are painted on. `wear.rs` cuts each garment out of the finished skin along its own hems, lets it out, draws it taut over what is hollow and turns its edge in. It keeps the bones of the skin below, so it moves with it. The skin that cloth hides is not drawn. Narrow things (collars, the band of a halter, belts, the sash, buttons) are sheets of their own.

What is woven into a cloth or sewn on it is drawn by `cloth.rs` from the place of the threads: broken lines, rings with flowers, a key pattern, gold brocade, ermine, embroidered borders along every hem and studs on a belt. `Fabric::woven` packs the motif into the number a triangle already carries, so it adds no triangles and no textures. `Robe::adorned` settles by birth who wears what: whoever rules has gold and ermine, some of the others a border or a pattern, and about a fifth plain wool. Patterns finer than a pixel fade into their mean colour.

There are three outfits for each build that residents are born to wear, chosen with one of five sets of colours by the resident's draw: a dress with a sash and a lace hem, a blouse with braces and a pleated skirt, a halter with a tiered skirt; an open shirt, a knitted vest, a patterned tunic. The studio's Outfit slider picks any of them and one more for each, which nobody is born to wear: a short top or an open waistcoat, with jeans and a belt on the hips. These two bare the belly. "Own choice" in the middle is what the resident was born to, and saved faces keep it.

## Muscles and collar bones

The Muscle tone slider goes from nothing to clear cut. `body::definition` turns it, with sex, fat and age, into one measure. The wide forms (the straight muscle of the belly, the obliques, the chest, the back, the shoulder and the upper arm) are moved in the mesh. The furrows between them, which are narrower than its triangles, are drawn by `muscles` in the skin shader at the same places: the white line, the outer edge, three cords that nobody has quite level, the arch of the ribs, the saw muscle, the groin and the navel. Fat covers them. The collar bones are made the same way (`relief` and `bones`): clear beside the throat, and fading towards the shoulder.

## Movement in the studio

The Body page begins with Movement. "Own choice" lets the resident breathe, look about and do one of nine habits now and then. The others stand still, walk or run on the spot, or do one gesture over and over. It is a view only and is not saved.

`cloth.rs` weaves the fabrics at the start: cotton, satin, knit, leather, lace, wool, brocade and metal, with their height, tone and holes, as one texture array. Its shader lays them on in metres by the place at rest, so threads have the same size on everybody and slide nowhere when somebody moves. Fine relief fades before it is smaller than a pixel.

Sewing takes 17 to 23 ms for one person on the development machine. It is done once when a body is made or changed. `--profile-portrait` prints the present figure.

## Weight and years

`body/build.rs` sculpts over the shape the sliders make. Weight runs from −100 to 100. Fat gathers where it does with people: on a man over the belly and the sides, on a woman round the hips, the seat and the thighs, on both under the chin and on the upper arms. A belly hangs over the belt, and wool falls straight from the widest place. Wasting takes the belly, the seat and the cheeks first.

For grown people years run from 18 to 100. Until forty the shape stays the same. After that cheeks and lids sink, folds deepen beside nose and mouth, lips grow thin, the back goes round and the legs thin. The face runs ahead of the body.

The skin itself begins a little after thirty (`Profile::marks`), sooner for some than for others. The shader of the skin (`portrait.rs`, `folds`) draws lines across the forehead, between the brows, beside and under the eyes, from nose to mouth and on to the chin, over the cheeks and round the neck, each in a soft shade of its own. Fine lines follow noise, so that they do not repeat. Spots come later. Old skin is also paler, with darker eye sockets and small red veins on cheeks and nose (`face/skin.rs`). Raised brows, a frown and a smile deepen the lines they belong to. Lines are only worked out close by, and never for a young face at rest. `CHRONICLES_SHOTS=age` with the studio's gallery photographs a man and a woman at 20, 40, 55, 70, 85 and 100.

Hair turns grey somewhere between 27 and 42 to begin with, by each person's own draw. Whoever is younger than eighteen has the stature and the larger head of their age and one plain, narrow build for girls and boys (`Profile::childlike`, `chronicles_mind::childhood`). They never stand in the studio. A child is not a small grown-up: legs are shorter for the trunk (`Skeleton::legged`), the belly is round and the waist straight, and the face lies low under a large skull, with big eyes, a short flat nose, full cheeks and a small chin (`face/child.rs`). The body gets its grown proportions by sixteen, the face stays young a little longer. Those under four are carried asleep in a sling, as a whole baby made by the same code as everybody else (`infant.rs`).

Posture, stance and gait follow (`Skeleton::lived`): the old stoop, take shorter steps and spend longer on both feet; the heavy lean back against their belly, stand wide and swing their arms round it. Both squat less often when they weep or are ashamed.

A changed body is made on a background thread (`growth.rs`) while the old one still walks about, and replaces it within a single frame. Weight is redone in steps of three hundredths.

## The studio's Life page

**F2**, then **Page Down** to the fourth page: age, weight, strength, wound, pain, illness, severity and fright of the selected resident. These belong to the resident's mind and go on from there by themselves.

With debug on (**F1**), a line in a conversation that begins with `/` sets them as well. A leading `aku` means the player.

| Word | Effect |
|---|---|
| `/luka [where] [0–100]`, `/hurt` | a wound |
| `/sakit [what] [0–100]`, `/ill` | an illness, as far as it will go |
| `/pingsan`, `/faint` | too weak to stand |
| `/takut [0–100]`, `/shock` | a fright that stays |
| `/berat −100…100`, `/weight` | thin or fat |
| `/usia 18…100`, `/age` | years |
| `/sembuh`, `/heal` | well again |

## Sources

- Meshes and weights: MakeHuman base, CC0.
- The two-link solver and the contact plane: this project, Stages 31.1 and 32.
- Laughter as breathing and its body movement: Niewiadomski et al. (ICMI 2014) and Ishi et al. (2019).
- Heat weights: Baran and Popović (2007).
- The curves of a normal walk and of a run, the course of a faint and the posture of old and heavy people were set by hand from general knowledge of the literature. No motion capture data is used or shipped.
