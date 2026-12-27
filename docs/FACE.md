# Procedural NPC faces and bodies

Use **F2** to inspect the selected resident, **Tab** to change residents and **B** to hold a blink. The existing eyelid, brow, smile, jaw and mouth controls still use the saved appearance sliders. Hold **I** outside the editor for the portrait camera and use the arrow keys to orbit. In a conversation with debug on (F1), `/e <name> [n]` holds a face by name and `n` picks another showing, `/e` advances to the next face and `/e off` returns to the NPC's own.

## Character Studio

Select **Face**, **Body**, **Hair** or **Life** with the mouse or **Page Up / Page Down**. [BODY.md](BODY.md#the-studios-life-page) describes the last one. Scroll the wheel over the panel to reveal more controls. Arrow up and down select a row, left and right change it. The active row stays visible when navigating with the keyboard. Drag a slider to set its value. **Home** resets the selected resident. **F5** saves.

Over the canvas, scroll to zoom around the pointer. Hold the middle mouse button and drag horizontally or vertically to orbit. A drag that starts on a panel leaves the camera alone. **C** recentres the camera without changing the profile or time of day. Face, Body, Hair and the eye inspection each keep their own zoom until you recenter or exit. At high magnification the field of view narrows so the camera stays outside the model.

The **Face** section has 34 of the studio's 51 controls. Hold **Ctrl** here to hide both panels and inspect the eye area, use **A/D** to orbit and hold **B** to check a closed blink. Release **Ctrl** to return to the previous framing.

- **Eye shape** offers Sharp, Hooded, Lifted, Cat eye, Almond, Doe, Round, Soft oval and Downturned. **Eye opening** sets the gap between the lids. **Lid crease** moves the fold above them.
- **Inner corner** adjusts how far the upper and lower lids meet toward the nose. Use 0 for the shortest corner, 50 for the previous contour or 100 for the longest. This works on all nine shapes and leaves the iris centre and outer corner in place.
- **Eye depth** recesses both sockets and moves their gaze pivots with them. All nine shapes taper toward the nasal bridge. The pink caruncle is anchored to the medial part of the eye opening. It stays in place during a glance and disappears when the lids close.
- **Under-eye bags** adjusts both the shallow roll below the lid and the groove beneath it. Zero removes the added contour. The previous profile strength is 50.
- **Iris colour** selects one of twelve swatches. The centre stop, **Auto**, uses the resident's original iris colour. **Iris size** changes the radius without scaling the eye socket.
- The pattern of an iris is not a control: it comes from the resident's seed.
- **Lash density** controls strand count and thickness. **Lash length** adjusts the curved fans on both eyelids.
- **Brow shape** offers Straight, Angled, Soft arch, High arch and Tapered. Adjust thickness, height and angle independently.
- **Lip shape** offers Slim, Rounded, Heart, Natural, Full, M-shaped and Upturned. Selecting a style keeps the current slider adjustments. Choose Natural and set the four controls below it to 50 to restore the previous contour.
- **Upper thickness** and **Lower thickness** adjust each lip separately. **Mouth width** narrows or widens the span between the corners. **Cupid's bow** moves from a soft upper outline at 0 to two pronounced peaks at 100. The inner contact line stays in place.
- **Lip colour** blends continuously along the swatch strip. Drag from warm brown through peach and rose to deep plum. At 50 the original complexion sets the colour. The slider leaves shape, gloss, and the colour of surrounding skin intact.
- **Bridge width** shapes the upper nose independently of nose height and depth. **Lip gloss** changes the central highlight and surface roughness. Its influence fades toward the skin, corners and closed lip line. **Lip fullness** moves the lip rings while keeping the mouth seam aligned. **Philtrum** adjusts the shallow groove and two columns above the upper lip. Zero removes the extra relief. The central seam still follows the jaw.

Run `cargo run --locked -p chronicles_game -- --capture-portrait` to write comparison images to `target/portrait-preview`. It captures the four combinations below, a blink, close-ups, a clothed full-length view, a middle-button orbit, and last a man, and a man and a woman of about ninety. Look at `zoom.png` for the tips at maximum zoom and `pores.png` for the eye and cheek. To reproduce the four portraits in the studio, select Sena and set these values.

| Eye shape | Iris colour | Opening | Crease | Lash density | Brow shape | Bridge width | Lip gloss |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: |
| Almond | Chestnut | 55 | 65 | 68 | Soft arch | 30 | 82 |
| Round | Steel blue | 60 | 78 | 50 | Straight | 40 | 60 |
| Sharp | Jade | 40 | 20 | 84 | Angled | 84 | 40 |
| Lifted | Copper | 58 | 63 | 64 | High arch | 10 | 100 |

Under-eye bags are 35, 0, 90 and 35 in table order. The four portraits share iris size 59, eye spacing 46, lash length 65, brow thickness 47, nose depth 39 and lip fullness 66. Hair uses Long layers and colour 4. Skin uses Soft and tone 12. Other values come from Sena's original profile.

The body controls include hip width, **Chest build** for the rib cage, **Breast size** for local volume, muscle tone, neck length and width, shoulder width, waist, arm and leg build, stature and skin tone. **Skin type** changes the grain, normal and roughness of the visible skin and face together. Smooth, Soft, Natural, Dry and Rough share the same three runtime atlases. Loading 16-field, 28-field, 40-field, 42-field, 44-field, 45-field or 50-field saves retains the previous haircut and eye style. Newly added controls start at 50.

Run `cargo run --locked -p chronicles_game -- --capture-studio` for a desktop render check. It draws the player overlay in the world, visits all three sections, edits the resident, cycles the four new styles and returns to the world. Screenshots go to `target/studio-preview`. The translucent player overlay shares the original skin's joints and inverse bind poses. The cap supplies the hair outline without a second fine-strand pass.

## Expression generator

The panel on the right of the **Face** section lists the 28 expressions beside their seeds. A seed is a number from 000000 to 999999. It decides the whole of that expression: which two of its kinds it is made of, two habits that go with it, the side it falls to and the rhythm it moves in. The resident wears the chosen expression while you try seeds, just as it would be shown in life. A laugh starts over every few seconds.

Everyone is born with a seed for each expression, drawn from the seed of their own face. A seed you give them stays with that resident. They then show it in conversations and in the village, and **F5** saves it.

- Click an expression, or press **E** and **Q** for the next and the previous one.
- The resident then stands in full length, for the seed also decides what the body does. The line **Body:** names the movement. **Face** and **Body** at the top, or **H**, change between close by and full length, and the choice stays while you go through the expressions.
- Another seed begins its movement at once. **Replay** or **P** shows the same one again.
- **Random** or **R** draws another seed. It takes the least similar of four draws, so the face is seen to change.
- **-**, **+** and the mouse wheel over the panel go to the neighbouring seeds. Neighbours are as unlike as any other two.
- Type digits at any time to write a seed. **Backspace** erases a digit and **Enter** ends the number.
- **Back** or **Z** takes back the last change. A typed number is one change.
- **Reset** or **Delete** returns to the seed they were born with. The panel shows it beside a changed one.
- **Random all** draws all 28 as if the resident were born someone else, so that the faces still go together. **Reset all** returns all of them.

Changed seeds are gold in the list. The bars below the number tell what the seed makes of the expression. The first two are its kinds and the share of each, such as a smile that is 80% lopsided and 20% warm. The two marked **+** are its habits and how strong they are, such as narrow eyes or a tilted head. The bars are hidden in windows shorter than 600 pixels.

The same seed gives the same expression to anyone, on their own face. Only a thinking face also follows the mind behind it: the slow knit their brows and the quick lift them. The panel hides in the other sections, where its keys do nothing, but the chosen expression stays on. **Home** resets the sliders and leaves the expressions alone.

Run `cargo run --locked -p chronicles_game -- --capture-generator` to write screenshots of born, drawn and typed seeds to `target/generator-preview`.

Run `cargo run --locked -p chronicles_game -- --capture-eyes` to write close-ups of the eyes by day, by night, afraid, angry, from the side and of the other two residents to `target/eyes-preview`.

Run it with `--capture-lids` to write the lids and the skin round them, without hair, to `target/lids-preview`.

Run it with `--capture-skin` to write the skin in light from the front, the side and behind to `target/skin-preview`. The hair is hidden there, so that the ears show.

### Checking the inner corners

Compare `corner-0.png`, `corner-50.png` and `corner-100.png` for the same Almond eyes at three settings. `corner-studio.png` shows the control. Compare `film-noon.png`, `film-evening.png` and `film-night.png` with the same face and camera. The studio keeps its portrait fill light enabled when previewing different times. The portrait capture also writes `eye-*.png` for each eye style under the same light, plus `eye-blink.png` for the closed lids. For a close-up check use `canthus.png`, `jade.png` and `three-quarter.png`. To reproduce the eye comparison, set Sena's eye depth to 65, opening to 50, crease to 53, iris to Jade, iris size to 53, lash density to 61 and lash length to 56. For the full portrait use Doe, opening 44, philtrum 56, smile 61, lip fullness 54 and lip gloss 78.

### NPC speech and expression timing

Talk to a resident with Enter, or run `cargo run --locked -p chronicles_game -- --capture-talk` to exercise two exchanges. F1 in a conversation shows the audio energy, relative pitch and accent of the current block. The LLM status describes the source of the words. Both built-in replies and local model replies use the same speech synthesizer. The sound volume and mute settings apply to the voice. Enter skips the current line and Escape cancels playback.

- F1 also shows the 16-digit hexadecimal voice seed and resting pitch in hertz. At conversation start, `Speaker::new` derives the seed from the saved society seed and the speaker's stable mind ID in the `npc.voice.v2` domain. The high bit tells a man from a woman. Men rest between 87 and 155 Hz and women between 192 and 286 Hz, and a woman's throat and mouth are about a fifth smaller, so every resonance lies higher. The two never overlap. The other bits give each person a pitch, a size and proportion of throat, palate and lips, firmness of the folds, brightness, breath, liveliness, pace, pauses, nasality, creak, roughness and carrying edge of their own. Reloading the world, editing appearance or changing expression seeds leaves the voice intact. Existing saves need no migration.
- `talk/voice/synth.rs` models two coupled masses on one side of a symmetric glottis. The lower and lighter upper edges have independent displacement and velocity. Pressure-dependent Rayleigh excitation, damping, a coupling spring and contact stiffness determine their motion. This simplified model uses normalized quantities. It does not solve the full fluid dynamics of the larynx.
- A semi-implicit Euler step advances both masses at 24 kHz. The mucosal cover uses three relaxation stages from the lower edge to the upper edge. Tissue tension changes the propagation delay. The cover travels over the two bulk masses without allocating a surface mesh.
- In normalized units the Bernoulli jet target is the minimum open area times the square root of the pressure difference. The inlet velocity squared reduces the static load on the lower mass. A small entrance correction keeps the calculation finite near contact. The jet separates at the narrowest point. This model omits downstream pressure recovery. When the cover closes, the target flow becomes zero and the inertial flow decays.
- The mean flow affects the next block's inlet. The derivative of flow is interpolated to 24 kHz before aspiration and tract filtering. Aspiration follows jet flow and exit divergence. Jitter and shimmer update on upward crossings of the lower edge. The speaker seed and a private noise stream keep playback reproducible without consuming simulation randomness.
- `talk/voice/tract.rs` propagates pressure waves from the glottis to the lips through 12 sections at a rate that follows the speaker's size, with an eight-section nasal branch at the soft palate. Tongue height and frontness interpolate between vowel shapes. The pharynx follows more slowly than the tongue tip and lips. The velum can open ahead of a nasal consonant. The lip, alveolar, palatal and velar closures distinguish m, n, ny and ng. Shape and reflection targets update once per block, and the per-sample path interpolates the reflections and skips a closed nasal branch. All delay lines have fixed sizes.
- The same approximate tongue posture drives the acoustic tract and the visible tongue. Voiced stops include a low murmur during closure. Rounding shifts the noise spectrum of sibilants. A second broad resonance runs only during frication. Run `cargo test --locked -p chronicles_game talk::voice` to check the acoustics and playback timing.
- A damped oral wall couples the two pressure waves behind the tongue. Its broad resonance is tuned around 230 Hz scaled by the speaker's tract. This is a single acoustic approximation of soft tissue. The coefficients are computed once per speaker and the two filter states are cleared on silence.
- `Airway` tracks normalized air reserve, lung pressure and oral back pressure. It advances once per 10 ms block, splitting a block at a stop release. The oral constriction and nasal opening control drainage. The pressure difference changes vocal fold closure, aspiration and gain. Intake during a breath restores the reserve. These quantities are relative synthesis controls without calibrated physiological units.
- Pitch turns follow vowel counts near punctuation, so the rise in “Kita pulang?” begins before the final ng. Short spaces preserve phrase pressure and pitch. Longer clauses increase breath intensity and recovery time at unmarked breaks. Inhalation has a faster onset and a longer decay, with silence on both sides.
- Lips, tip and back of the tongue each follow their own aim in `talk/voice/tract.rs` and set out for the next sound before the present one ends, so the resonances bend through every vowel. A closure also narrows the sections beside it.
- Feelings act on the voice in `Delivery::new`. A smile shortens the mouth by up to 4.5%, tender and sad people draw out the last vowel of a phrase, and angry ones cut it short.
- Methods taken from open research code and written anew in Rust: movement towards an aim through several stages and the small rise and fall of pitch beside consonants from [VocalTractLab](https://github.com/TUD-STKS/VocalTractLabBackend-dev) and [Microprosody](https://github.com/TUD-STKS/Microprosody) (TU Dresden, GPL-3.0), and the flutter of Klatt and Klatt (1990). No recording and no trained model is used.
- `talk/voice/room.rs` adds the air around the speaker after the volume is applied: six faint, dulled echoes for each ear within 55 ms and a short tail. It changes neither captions nor the mouth.
- `talk/voice/articulation.rs` plans the current phone, the next phone and the constriction noise once per segment. Releases use fractional block times for the labial, dental and velar stops. The synthesizer also models a short tongue tap for r and a longer fricative release for c and j. Voiced endings can carry through one space when the next word is known. Breath breaks, explicit marks, punctuation and the end of streamed text interrupt the connection. Caption offsets still refer to the written characters.
- `talk/voice/prosody.rs` handles Indonesian vowels, common exceptions for e pepet and e taling, selected diphthongs, and word-final k. The score groups ng, ny, kh and sy without changing caption offsets. Questions rise, statements fall, and emotional cues shape stress, tremor and the timing of breaths between phrases. Within a sentence the words differ in weight, length and height. Small words such as *di*, *yang* and *sudah* hurry by, the last word carries the point, and before words such as *dan* or *karena* the voice stays up and then starts afresh. The words themselves decide this, so a sentence always sounds the same. `cargo test -p chronicles_game -- --ignored voices_to_listen_to` writes four sentences each from three women and three men to `target/voice-preview`. Explicit pause marks take priority. Spelling alone can be ambiguous, especially for names and unfamiliar words. The result is stylized synthetic speech. No recorded voices, microphone, speech model or audio files are needed.
- `talk/voice.rs` prepares at most 180 ms of speech. Each 10 ms block carries the caption position, mouth shape, actual signal energy, pitch contour and accent. The stereo decoder reports blocks as it consumes them. The face follows this playhead even when the simulation is paused. Device buffering and display timing can still add latency. Mute preserves the clock. After 400 ms without a playback report the line continues on text timing.
- Emotional cues set vocal effort and pitch. Accents and pitch excursions modulate the existing expression, including the brows, eyelids, smile and head. The audio clock uses the generated speech channel before weather and footsteps are mixed in. This path is specific to the built-in synthesizer. It does not analyze imported recordings or external speech streams.

### Voices learned from people

Once `tools/voice/setup.ps1` has fetched the model (401 MB, see `tools/voice/README.md`), residents speak with it. It runs on the processor of the player's own machine, inside the game, without a server or the network. Without it they speak with the engines below, which make up every sound by rule.

- `crates/chronicles_speech` runs the four networks of Supertonic 3 with arithmetic written for them alone. There is no ONNX Runtime to install. It gives the same sound as ONNX Runtime and works for a shorter time.
- `talk/voice/human.rs` mixes a voice for everybody. The seed decides how much each of the model's five women or five men has in it and a pitch up to one and a half semitones higher or lower. A seed is always the same voice.
- Feelings are acted as six Indonesian actors act them: `tools/voice/acting.bin` holds what anger, sorrow, joy, fear, surprise and ease add to any voice (see `tools/voice/README.md`), and `feelings` in `human.rs` says how much of each a cue has. Strong feelings also stop at every sign and are silent for longer.
- Without that file a mood leans the mixture up to 45% of the way towards the voices that carry it best: bright and lively for joy, crisp for anger, warm and gentle for sadness. It also changes pace, loudness, pauses and the sign at the end of the sentence. Laughter is heard before the words, and fear and tears tremble.
- The first phrase ends at the first sign, so that it is heard soon. Later phrases are longer and are made while the ones before them are being heard. All of this happens on the thread "npc voice", in pieces of less than a tenth of a second, so a line can be interrupted at any time. The render thread and the audio callback never wait for it.
- Voices have four levels of detail (`Detail` in `human.rs`), counted in passes of the network for each phrase:

  | Level | When | Passes | Letters a recogniser understands |
  | --- | --- | --- | --- |
  | `Aside` | residents who talk with each other | 4 | 93% |
  | `Plain` | ordinary talk with the player | 6 | 99% |
  | `Moved` | talk with feeling | 8 | 99.6% |
  | `Scene` | tears, pain, terror, rage | 16, or 8 if there is no time | 99.8% |

- There is one voice at a time in the world. Residents who talk with each other are heard within 12 m if nobody else speaks, fainter and duller the farther off they are. Whoever talks with the player, and every cry, takes the word from them. Beyond that distance nothing is made at all.
- The model shows which letter each moment of sound belongs to. Captions, lips, tongue and jaw move on those times and advance only with blocks that were played, so a slow frame cannot part them.
- The device now gets 48 kHz. Scenery and the engines below are still made at 24 kHz.
- `--voice-say <file>` speaks lines into sound files, one JSON object per line (see `talk/voice/lab.rs`). With `"live": 60` the words arrive 60 letters a second and it measures the delays by the clock.
- The model's licence asks that listeners be told. The hints under a conversation say "Suara dibuat AI", and the studio calls the engine **AI**.

### Three engines without a model

Everything above that section describes the first engine, the tube. Two more were written to be compared with it. The **Voice** page of the character studio changes the engine for as long as the game runs, also in conversations. `CHRONICLES_VOICE=tabung`, `forman`, `hibrida` or `ai` chooses it at the start. None of the three uses a recording, a trained model or the network.

| | Tube | Formant | Hybrid |
| --- | --- | --- | --- |
| Source | two coupled masses | LF pulse (Liljencrants and Fant 1985) shaped by Rd | as Formant |
| Filter | waveguide of 12 sections | moving resonances after Klatt (1980) | the waveguide, its resonances corrected to the targets |
| Work per second of speech at 24 kHz | 1.2 ms | 3.5 ms | 15 ms |

- `talk/voice/spell.rs` turns Indonesian spelling into sounds and syllables. `speech.rs` plans whole phrases ahead: how long each sound lasts, the melody and the breaths. `mouth.rs` turns the plan into continuous movements of jaw, lips, tongue, soft palate and folds. `formant.rs` makes the sound and `stream.rs` runs it.
- The melody follows what has been measured in Indonesian and Betawi Malay (Roosman 2006, van Zanten and van Heuven, Rahyono): a slowly sinking line on which most words stay nearly flat, one movement at the point of the sentence, a last syllable that is drawn out, a rise at the end of a question, and a high, strong start for a shout. Earlier every word had its own hump, which sounded halting.
- Feelings and states set the folds as well as the pitch: how pressed or breathy they are, how much air passes, how fast and how wide the voice moves. Whispering, shouting, drowsiness and shortness of breath exist in the new engines only.
- The new engines run on a thread of their own, which fills a queue of at most 320 ms and looks 300 ms ahead. The frame rate does not touch the sound. Captions, lips and tongue follow the blocks that were played, as with the tube. What has been played is never made again when more words arrive.
- `cargo run --release --locked -p chronicles_game -- --voice-lab [folder]` writes a page, `target/voice-page/index.html` by default, on which the three engines say the same eight sentences for two women and two men in up to 13 states, at equal loudness and, if wished, without their names. It shows the wave, spectrum, planned resonances and pitch, and measures the work and the time to the first block. The time adds nothing for the sound card, and memory is not measured.

### Cries

Somebody who is stabbed cries out in the voice they talk with (`talk/cries.rs`, `voice/cry.rs`). A model that reads aloud reads a scream aloud as well, so it is asked for one open vowel only. The periods of that vowel are laid out anew at the pitch of a scream (about three times that of their speech), or a groan through the teeth, unevenly and with air in it. The cry is made while the knife is on its way and held back until it goes in. It is the only one: nobody moans or calls out afterwards. What they have to say follows after 2.4 seconds, together with its caption, through the same engine as a conversation. The lips follow all of it. `--voice-say` takes `"cry": "Scream"` or `"Grunt"` in place of a text.

That line is spoken in pain (`voice/strain.rs`). The voice is followed period by period: every other beat of the folds is weaker and none comes quite on time, which is heard as hoarseness; air rushes past them, the sound is pressed and trembles, and in every pause they fight for air. Phrases are short. Somebody who has been stabbed also has blood in the throat: some words need a second start ("Ke... kenapa", while the caption waits), the voice is shut off for a moment and flaps and bubbles, and in the pauses they cough and choke. All of it is turned down once it is made: the line is about as loud as calm speech, a scream about 2 dB louder. Whoever talks with `Cue::Pain` in a conversation has half of it. `--voice-say` takes `"strain"` from 0 to 1.

### Sound generator

In the character studio (F2) the **Voice** page belongs to the seed of the selected resident's voice.

- Click the number and type up to six digits, or use **-**, **+** and **Random** (R). **Reset** (Delete) gives back the voice they were born with. A man keeps a man's voice and a woman a woman's, whatever the seed. A changed seed is gold.
- The bars show what the seed decides: pitch, brightness, warmth, liveliness and pace for the AI voices; pitch, length of the throat, breath, roughness and pace for the others.
- **<** and **>** choose the feeling, and E takes the next one.
- Click the box, type and press Enter or **Speak**. While the box is open every key belongs to it; Escape closes it. The resident says the line through the same engine and queue as in a conversation, with the face, lips and tongue that go with it.
- The seed given here is the voice they have in conversations and is saved in the optional `voices` field. The number somebody was born with is short for a longer seed, so typed for somebody else it gives another voice.
- `--capture-voice` writes screenshots of the page to `target/voice-panel`.

### Checking the mouth

The acoustic model sends tongue advancement, elevation and tip contact on the same decoded 10 ms frame as jaw opening and lip rounding. The tongue follows the lower jaw and lifts towards the upper ridge for l, n, t and d. The tip taps briefly for r. The model uses the same vowel anticipation and stop release times as the synthesizer. When only the tongue moves, the renderer writes the final patch of the oral mesh using a reusable buffer. At rest or during text-only fallback the tongue rests on the moving jaw.

Run `cargo run --locked -p chronicles_game -- --capture-tongue` for a close-up of Sena speaking “Lalu, Nina datang. Mari kita pulang.” The capture runs at 30 frames per simulated second and hides the hair in the studio. It writes numbered PNGs and a mono 24 kHz signed 16-bit little-endian audio stream under `target/tongue-preview`. It samples the same synthesized packets as dialogue on a fixed clock so slow rendering cannot change articulation timing. Normal conversations use the audio decoder clock. With the AI voices installed, both modes use them.

Pitch follows a smoothed pressure envelope with seeded variations. Stress can carry over into the next sound. The last syllable lengthens before punctuation. Explicit pause marks still set their own duration.

Use the same portrait capture to inspect `lips.png`, `lips-neutral.png`, `lips-smile.png` and `lips-open.png`. Check that the corners follow the cheeks, the line between the lips stays dark at rest and the lower lip blends into the chin.

The same run writes `lip-slim.png`, `lip-rounded.png`, `lip-heart.png`, `lip-natural.png`, `lip-full.png`, `lip-m.png` and `lip-upturned.png` with neutral expression and all four adjustments at 50. Compare the paired 0 and 100 captures for `lip-upper`, `lip-lower`, `lip-width` and `lip-bow` on Natural. Only the head surface needs updating for these edits. The teeth and tongue remain attached to their original pivots. Compare the seven `tint-<value>.png` close-ups on Natural and the `tint-onset.png` and `tint-smile.png` frames at colour 60. The portrait shader follows rest-pose UVs for the fine lip creases. It fades the secondary lines first and skips both layers at a distance.

### Face and motion integration

A resident's face is made anew only when the feeling, its strength or its showing changes (`Part::worn` in `talk/stage.rs`), so that everybody can wear one without costing a mesh every frame. Near by, eyes that nothing holds go from one thing to another about every two seconds.

Keep the signed lip rings, lid indices and 57 × 9 corneal cap layout stable. The medial taper is applied in `Face::deform` before the shared closure arc so that the cornea, eyelids and lash roots agree. `caruncle` modifies the first cap in place after UV projection, without appending vertices. The alpha channel of the eye cap stores normalized distance from the moving lower lid. The meniscus follows that contour even while the iris moves. The film thickens with the rig's pout channel and vanishes at full closure. Keep this channel intact when adding separate tear drops. The three rest poses are smoothed once with the eyelid and inner lip boundaries pinned. Outer lip rings blend into the skin. The face vertex alpha carries inverse lip wetness through the subdivision pass. The shader reads this channel independently of the continuous skin UVs. The facial sliders do not rebind the body.

## Geometry and motion

Use `cargo run --locked -p chronicles_game -- --profile-portrait` for a CPU-only check. The report shows the number of vertices at rest and median work per update over seven batches. Head and eye measurements cycle through the thirteen blink steps, while the hair measurement builds and binds the moving locks. The report excludes GPU rendering and frame scheduling.

The eye surface uses the same subdivided boundary as the head and inserts a cubic midpoint between each pair of samples. The crease, lower lid pad and its shadow are part of the facial skin. Indexed patches share adjacent vertices. The forehead faces used to project the brows are selected once for each of the two topologies.

Inside F2, press **V** to hide or restore hair for inspection. Hold **A** or **D** to orbit the camera and hold **W** to test a crosswind. Releasing **W** restores the local breeze. These controls are excluded from saved appearance data.

## Full body and movement

Press **F2** and **H** for a full-length view. Hold **G** to walk in place or press **.** to advance one of 24 phases. Use **A/D** for the side and rear views. The `--capture-body` command-line flag captures the dressed front, walking, rear and broad-build views in `target/body-preview` and exits.

Clothing is the default. **U** toggles a stylized anatomical study in the studio for the selected adult. The simulation must confirm age 18 or older. If the village is present the linked person must also be at least 18. Missing records, a younger age, changing residents, resetting, loading, or closing the studio turn the study off. This is a local display option. It never enters the appearance sliders or save data.

The two builds use the same 12,234 control points and 12,188 quads. The head and torso share 46 indices at the neck. The renderer smooths the transition between the shoulder and head registrations, then subdivides the complete surface. Since Stage 36 the shader blends 67 joints, with a bone for every part of every finger. [BODY.md](BODY.md) describes the rig, how bodies move, and what weight and years do to them. Facial expressions update the head portion of the vertex buffer. Clothes are a mesh of their own over it.

`body.rs` generates the proportions, the bones that show through the skin and its pigment. What is narrower than a cell of the mesh, such as the collarbones, the shader adds (`bones` in `portrait.rs`). What people wear is described in [BODY.md](BODY.md#clothes). The anatomical view adds stylized, low-relief details with local chest and pelvic pigment, normal and roughness maps. The skirt is a net of points that hangs from the belt, lies on the legs and is pushed by hands. The belt of trousers is pulled taut round the hips of whoever wears it.

## Hair and daylight

The hair style slider selects 17 cuts. Spikes, curtain bob, long straight, side braids, low ponytail, long waves, tousled crop and shoulder braid lie halfway between the nine older ones, which keep their places on the slider, so an edited face keeps its hair. Residents nobody edited draw their cut anew from a list for their build. Length and volume adjust the chosen style within its silhouette. Colour uses the existing profile swatch. Rust generates the locks, flyaways, scalp, surface fibres and normals in `face/hair.rs` and `surface.rs`. The eye material shares these three texture atlases. The face converter does not provide any hair geometry.

The fragment shader in `portrait.rs` draws what is finer than the triangles:

- **Hair:** a lock is a strip on which the shader draws 9 to 56 strands, each with its own shade, width and end. It decides for each of the four samples of a pixel whether a strand covers it, so locks need no sorting and no blending. From afar fewer, thicker strands stand for the many. Light glances off along the strands, which the tangents of the mesh give: a pale band and, further towards the tip, a wider one in the colour of the hair. The cap on the skull uses the same material without gaps.
- **Lashes:** a ribbon carries three lashes that lean together at their tips. Men have shorter ones.
- **Brows:** the bed on the skin holds several layers of crossing hairs. A few more stand off it.
- **Skin:** pores, a grain between them, uneven blood and pigment, oily zones. Light goes some way through it (`scatter` in `portrait.rs`): red goes the farthest, so the edge of a shade is soft and warm, wider round the nose, the lids and the lips than over a cheek, and the pores show less in red than in blue. The fold of the upper lid is a sharp line that follows the resident's own lid. Everything fades out beyond the distance at which it can be seen.
- **Lids:** in the mesh the skin climbs from the cheek to a ridge before the lower lid (`ridge` in `face/rig.rs`). Behind it the edge of the lid is a pink, moist shelf that slopes back to the eye, and the lower lashes root in front of it. On top of that `orbit` in `portrait.rs` draws, in millimetres on the face at rest: skin that hangs over the fold of the upper lid, a second fold that does not go all the way, fine creases, the fold and the hollow under the eye, the cord at the inner corner and the line past the outer one. No two eyes have them quite alike, age deepens them, and they fade out where a pixel is wider than 1.4 to 2.6 mm.
- **Lashes and brows** are blended over the skin by how much of a pixel each hair covers, so a hair finer than a pixel grows fainter and does not fall apart into dots. Their ribbons use only the middle 80% of their strip of the atlas (`inset`, and `wide` in the shader): a pixel on the edge of a ribbon would otherwise be read from the strip beside it.
- **Light from behind:** `THIN` in `face/skin.rs` measures once, on the face at rest, how much light comes through each point of the head: up to about a half through the rim of an ear, a little through the nose, none elsewhere. The skin carries it in the fourth number of its tangent, above 1. The shader lets the sun or the moon through where its shadow map says that the other side is lit. The dead and the very pale glow less.
- **Iris:** fibres finer than the picture in the atlas. Close by, the iris lies behind the cornea: the look is bent by it (refraction index 1.336) and goes on to the iris, which is 0.46 of its radius deep in the middle. It therefore shifts with the point of view, and the side away from the lamp is lit from within. The fibres are stretched between the pupil and the rim. The seed gives the bundles, the inner ring with its colour, the gaps and now and then a freckle. All of this fades out where a pixel is wider than 0.07 to 0.15 of the iris.
- **Pupil:** `pupil.rs` sets its width from the daylight, the clouds, a flash of lightning, age and the seed. Fear, surprise, tenderness and pain widen it; anger and disgust narrow it. It closes about three times as fast as it opens and is never quite still. Residents who are seen so large that the picture is less than 1.9 m high where they stand get an eye material of their own, and give it back beyond 2.5 m; all others share one. The eyes of the dead stay wide.

Hair and lashes also cast the sun's shadow strand by strand: the shadow pass runs the same functions as the picture (`STRANDS` in `portrait.rs`, `CAST` for the pass). They show where the sun map is fine enough. In a portrait `viewpoint::shade` gives the person all of the map, in a settled conversation `talk/look.rs` gives the first of three maps to the two who talk, and both bring the shadow closer to what casts it. Leaving either restores the maps of the world view. The fill and rim lights cast none, so a face turned from the sun has no strand shadows. Beside that `Face::pigment` darkens the skin near the hair a little, whatever the light.

A braid is three tubes over and under one another with a ribbon, and hangs from one guide chain. Spikes and the tousled crop are tufts of 10 rows, laid over the head like tiles in a spiral that begins elsewhere on everybody. Three locks lean together into the point of each like the sides of a wedge. A tuft follows the head from its root and lifts off it towards its end, most at the crown and hardly over the brow and the nape. They cost about half of what long hair does.

Combed hair is lit as one: the normals of a lock lean two thirds of the way towards the shape of the head, so neighbouring locks share one band of light instead of each having its own. Tufts lean about half of the way. A strand passes softly into the next, and locks of one head hardly differ in colour. What winds a strand round a finger therefore takes the direction of a lock from its corners and not from its normals.

A lock has 25 rows. Where it lies over the head they are closer together than where it hangs (`Lock::shares`), and at the rim, where the head turns away from the eye, the shader leaves out some of the strands. So the outline is round without more triangles.

`hair_motion.rs` simulates short guide chains in head space with a 120 Hz fixed step. The roots are pinned. Position constraints limit stretch and approximate contact with the head and shoulders. Spring forces preserve each cut, while filtered translation, head rotation, the regional wind and nearby weather vortices affect the free lengths. Each lock uses a single sampled curve to orient its cross sections. Four procedural fibre patterns break up the edges and ends. Guide weights and contact planes are computed when the cut is first fitted, then reused at every physics step. The scalp and brows remain opaque. Positions and normals share one set of rotations per guide. The world view limits hair updates to 30 Hz for the player and 18 Hz for other residents. Portrait and active dialogue shots run at the rendering cadence. This approximation does not resolve individual fibres colliding with one another.

**Insert** holds sunlight at noon. **[** and **]** step the preview backward or forward by an hour. **End** restores live solar time. A load also clears the override. The on-screen clock marks a held sun. The calendar, simulation ticks, weather, ecology and save files continue to use the actual time. Portrait mode normally uses neutral noon lighting. Outside the studio, the weather can still obscure the sun. Use **F11** to cycle weather previews and **Shift+F11** to restore local weather.

For a visual check, run `cargo run --locked -p chronicles_game -- --capture-hair`. The game opens the studio at noon, tests the crosswind, orbits the camera and exits. The three screenshots go to `target/hair-preview`.

Portraits are lit like a studio: a key light from one side, a weak fill, a rim light and a grey wall behind (`Backdrop` in `viewpoint.rs`). None of it exists outside portrait mode. Where skin is in shade it looks at three places around for light (`scatter` in `portrait.rs`), which softens the shadow of a single tip of hair and leaves a broad one.

The renderer builds the head from a compact, indexed control cage in Rust. The cage has 3,060 points and 2,992 quads. It contains three registered rest shapes, signed eyelid influences, lip loops and the rim mask. A profile's seed, broad build and sliders choose the blend and local proportions. Hair, eyes, the oral cavity and the overskirt or belt use separate draws.

- `game/chronicles_game/src/face/rig.rs` poses the jaw, eye pivots, cheeks, brows, mouth corners and upper and lower lips in millimetres. The jaw rotates about a hinge behind the cheeks. The signed lip loops keep opposing edges independent when closed. Since Stage 35, `sneer` lifts the nose wings and upper lip, `press` thins and rolls in the lips, `pout` pushes the lower lip and chin, and `stretch` pulls the corners out. `blush` deepens the cheek colour in `face/skin.rs`, and `head` nods, turns and tilts the head in `figure.rs`.
- `face/skin.rs` applies one Catmull-Clark pass after skinning. The subdivision topology is shared across residents. Positions, normals and colours use indexed vertices. Cheek colour, eyelid shading and lip pigment follow the same moving surface.
- `face/features.rs` builds the eye surfaces, lashes, brows, oral vault, two dental arches and tongue. Every row of a brow is laid on the posed skin, so a lowered brow bends over the ridge. The visible corneal caps interpolate the same subdivided margins as the lids. The cap computes its UVs and normals in a single pass, with contact shading that follows each lid. Inverse eye rotations steer the iris coordinates. The lower teeth and tongue follow the jaw.
- `surface.rs` constructs skin, freckles, radial iris detail, pupils, highlights, normals and material properties at runtime. The iris occupies 88 pixels across each 128-pixel tile. Radial fibres fade through the limbal ring into the sclera. The iris atlas stores pigment only. The eye shader in `portrait.rs` computes a view-dependent reflection from the scene's directional lights, shadows, ambient light and horizon colour. It approximates the surrounding sky without rendering the scene again. Objects in the scene do not appear as distinct mirrored images.
- `figure.rs` samples mouth opening, rounding and smile in 1/96 steps during conversations and in portrait mode. Other expressions retain 1/16 steps and blinks retain 1/12 steps. A damped response smooths smile onset and release. Jaw-only speech updates reuse pigment, UVs, brow geometry, and indices. A horizontal glance updates only the eyes. `talk.rs` blends adjacent letter shapes for typed player lines and for the silent fallback. The NPC uses the procedural voice stream when audio is available.

The facial rig is evaluated on the CPU and the skeleton uses Bevy GPU skinning. There is no exported animation skeleton or DCC dependency. Runtime and Cargo builds require only the checked-in Rust code. No model loader, network request or resource file is needed for the head.

## Source and regeneration

The face and body use the same CC0 control mesh. All five data files below explicitly declare a September 2020 [CC0](https://creativecommons.org/publicdomain/zero/1.0/) release in their headers. Source repository [MakeHuman Community](https://github.com/makehumancommunity/makehuman/tree/master/makehuman/data). Credits in the source headers include Manuel Bastioni, Data Collection AB, Joel Palmius and Jonas Hauquier. This use is limited to those data files. No MakeHuman application code, illustrations, photographs, hair, garments or textures are bundled.

| File relative to `makehuman/data` | Git blob SHA-1 |
| --- | --- |
| [3dobjs/base.obj](https://github.com/makehumancommunity/makehuman/blob/master/makehuman/data/3dobjs/base.obj) | `d26635e9326e3cca30778fd7b9c00062b03cce09` |
| [eyes/high-poly/high-poly.obj](https://github.com/makehumancommunity/makehuman/blob/master/makehuman/data/eyes/high-poly/high-poly.obj) | `01562a9caf4dca9ebb1fd5c24db083c17e724330` |
| [targets/macrodetails/asian-female-young.target](https://github.com/makehumancommunity/makehuman/blob/master/makehuman/data/targets/macrodetails/asian-female-young.target) | `f862c96add11c31ab1ca75c69e1c67ae5e0e3d5f` |
| [targets/macrodetails/caucasian-female-young.target](https://github.com/makehumancommunity/makehuman/blob/master/makehuman/data/targets/macrodetails/caucasian-female-young.target) | `9d1f0cbeedc9a6a51abe33f1ebb5fa7c5a7edbf1` |
| [targets/macrodetails/caucasian-male-young.target](https://github.com/makehumancommunity/makehuman/blob/master/makehuman/data/targets/macrodetails/caucasian-male-young.target) | `c3b82f92c5ced85599199cd184b0faf3b3fc6881` |

To regenerate both `game/chronicles_game/src/face/anatomy.rs` and `game/chronicles_game/src/body/data.rs`, run the following from the workspace root with a matching MakeHuman checkout.

```sh
python tools/convert_face.py /path/to/makehuman/makehuman/data
cargo test --locked -p chronicles_game figure::
```

The offline converter uses Python's standard library. It selects HM08 head quads, removes the socket and throat interiors, registers each morph to the eye line and chin, aligns lid and lip margins, diffuses corrections over neighbouring edges and resamples a meridian of the eye mesh. Head coordinates use hundredths of a millimetre. The companion script `tools/convert_body.py` uses the source joint centres to retarget the arms, aligns the feet to the gait rig and reuses the head indices at the neck. Body coordinates use tenths of a millimetre. The conversion depends on the source vertex numbering. Check the listed blobs before substituting another topology.
