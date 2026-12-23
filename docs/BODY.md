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

67 bones: seven up the middle (pelvis, loin, ribs, chest, neck, nape, head) and thirty on each side (collarbone, a half joint at the shoulder, two parts of the upper arm, elbow, two parts of the forearm, hand, fifteen finger bones, hip, two parts of the thigh, knee, shin, foot, toes). The half joints at shoulder, elbow, hip and knee turn half as far as the joint they belong to and keep the volume of a deep bend. The low parts of arm and forearm carry the twist, so a turned palm does not wring the wrist.

Model space is in metres with the feet at zero, the front toward `+Z` and the figure's own left toward `+X`. Side 0 is the right one. At rest no bone is turned.

The skin is one welded mesh with four weights per point. The weights in `body/weights.rs` are baked by `tools/bind_body.py` from the CC0 MakeHuman base: ramps along the limbs, and heat from the bones for hands and hips. Every joint has limits as people have them (wrist, forearm roll, elbow, knee, neck and each finger), and the solver looks for another way round instead of going past them.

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

## Breath, laughter and weeping

Breath is under everything. Laughing and crying are ways of breathing: a laugh drives the air out in pushes until the lungs are empty, a sob takes it back in catches. Belly, chest, shoulders, head and jaw follow the same pushes, so they never disagree. A cough does it once more, with a hand that comes up in time.

## Gestures

`act.rs` holds 58 of them, written as a few moments each: where the hips, the back, the head and each hand are meant to be, and how long it takes to get there. The body travels between them by itself, so any gesture can break off at any time and flow into any other. Contacts are places on that person's own skin (`marks.rs`), read off the finished mesh. A hand meets this person's mouth, whatever their build.

`talk/bearing.rs` gives each expression its rows of gestures. A resident's expression seed picks a signature among them, so one person covers their mouth when they laugh and another holds their belly. `follows` links feelings: whoever goes from joy to a fright, to anger and to tears passes through what connects them.

Hair can be tied up, let down, tucked behind an ear and wound round a finger, with the same locks (`hair_motion/shape.rs`).

## Two people

Handshake, *salim*, hug, three kisses, walking hand in hand and carrying. Both bodies move by themselves and see each other as they were a frame ago. The posture is worked out from both builds, so hands lie on this back and faces meet without going into each other. The bellies of two very heavy people press a few centimetres into each other when they kiss. The mind decides who may touch whom. Under eighteen only a handshake and a *salim* exist, and there are no kisses on the lips between kin.

In a conversation **Tab** opens the row of touches and **1–6** choose one. Walking hand in hand and carrying last until **X** ends them. Residents let go by themselves at the edge of the valley, or when hunger, thirst or sleep calls after a while.

Two residents who love each other sometimes take hands after a talk. They walk to the lake or the river, whichever they feel like of those within 24 metres, stand side by side and look at the water for a while, and go back to their day.

## Tears

Water gathers on the lower lids until they cannot hold it or a blink presses it out. The drop goes the way that face gives it, slowly on dry skin and quickly where another has run before, and dries. The drops are drawn in the skin's shader, without a mesh of their own, so a weeping face costs hardly more than a dry one. Eyes redden and stay so for a while.

## Pain, illness and fainting

The mind keeps the account (`Society::{hurt, sicken, heal, tend}`): wounds with a place, a cause and a depth, that close or fester; colds, lung fever, wasting and wound fever that turn after some days; vigour, shock and weight. `Society::condition` sums it up for the body.

- A hand goes to the place that hurts and the trunk closes round it. A leg that hurts is spared, an arm that hurts is held. Pain comes in stabs that stop the breath.
- Faces go pale and the eyes tired. Fear, tears and shock come and go by themselves, in company less than alone.
- The ill cough, keep to their bed, and grow thin while it lasts. Whoever is dearest to them sits with them.
- Whoever has too little strength left faints: they sway, the knees give, they fall as gravity has it, lie there breathing and get up bit by bit. They fall to a side where there is room: beside a bed or a wall they come round while they fall. Residents within earshot run right to their side, turn to them while they slow down and drop to their knees. The player can help with **Enter**. Everybody else walks round whoever lies there.
- The player faints too, but is never killed by a wound or an illness. Residents can die. They lie where they fell until the day is over.

One day of the world lasts an hour of play, so all of this is slow unless it is set in the studio or with a debug word.

## Weight and years

`body/build.rs` sculpts over the shape the sliders make. Weight runs from −100 to 100. Fat gathers where it does with people: on a man over the belly and the sides, on a woman round the hips, the seat and the thighs, on both under the chin and on the upper arms. A belly hangs over the belt, and wool falls straight from the widest place. Wasting takes the belly, the seat and the cheeks first.

Years run from 18 to 100. Until forty nothing changes. After that cheeks and lids sink, folds deepen beside nose and mouth, lips grow thin, the back goes round and the legs thin. Creases and spots are drawn in the skin's shader. Hair turns grey somewhere between 30 and 45 to begin with, by each person's own draw. **Ages 0 to 17 are not modelled yet.** Nobody younger than eighteen is made by this code.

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
