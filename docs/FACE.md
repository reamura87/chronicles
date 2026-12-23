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
- **Lash density** controls strand count and thickness. **Lash length** adjusts the curved fans on both eyelids.
- **Brow shape** offers Straight, Angled, Soft arch, High arch and Tapered. Adjust thickness, height and angle independently.
- **Lip shape** offers Slim, Rounded, Heart, Natural, Full, M-shaped and Upturned. Selecting a style keeps the current slider adjustments. Choose Natural and set the four controls below it to 50 to restore the previous contour.
- **Upper thickness** and **Lower thickness** adjust each lip separately. **Mouth width** narrows or widens the span between the corners. **Cupid's bow** moves from a soft upper outline at 0 to two pronounced peaks at 100. The inner contact line stays in place.
- **Lip colour** blends continuously along the swatch strip. Drag from warm brown through peach and rose to deep plum. At 50 the original complexion sets the colour. The slider leaves shape, gloss, and the colour of surrounding skin intact.
- **Bridge width** shapes the upper nose independently of nose height and depth. **Lip gloss** changes the central highlight and surface roughness. Its influence fades toward the skin, corners and closed lip line. **Lip fullness** moves the lip rings while keeping the mouth seam aligned. **Philtrum** adjusts the shallow groove and two columns above the upper lip. Zero removes the extra relief. The central seam still follows the jaw.

Run `cargo run --locked -p chronicles_game -- --capture-portrait` to write comparison images to `target/portrait-preview`. It captures the four combinations below, a blink, close-ups, a clothed full-length view and a middle-button orbit. Look at `zoom.png` for the tips at maximum zoom and `pores.png` for the eye and cheek. To reproduce the four portraits in the studio, select Sena and set these values.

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
- **Random** or **R** draws another seed. It takes the least similar of four draws, so the face is seen to change.
- **-**, **+** and the mouse wheel over the panel go to the neighbouring seeds. Neighbours are as unlike as any other two.
- Type digits at any time to write a seed. **Backspace** erases a digit and **Enter** ends the number.
- **Back** or **Z** takes back the last change. A typed number is one change.
- **Reset** or **Delete** returns to the seed they were born with. The panel shows it beside a changed one.
- **Random all** draws all 28 as if the resident were born someone else, so that the faces still go together. **Reset all** returns all of them.

Changed seeds are gold in the list. The bars below the number tell what the seed makes of the expression. The first two are its kinds and the share of each, such as a smile that is 80% lopsided and 20% warm. The two marked **+** are its habits and how strong they are, such as narrow eyes or a tilted head. The bars are hidden in windows shorter than 600 pixels.

The same seed gives the same expression to anyone, on their own face. Only a thinking face also follows the mind behind it: the slow knit their brows and the quick lift them. The panel hides in the other sections, where its keys do nothing, but the chosen expression stays on. **Home** resets the sliders and leaves the expressions alone.

Run `cargo run --locked -p chronicles_game -- --capture-generator` to write screenshots of born, drawn and typed seeds to `target/generator-preview`.

### Checking the inner corners

Compare `corner-0.png`, `corner-50.png` and `corner-100.png` for the same Almond eyes at three settings. `corner-studio.png` shows the control. Compare `film-noon.png`, `film-evening.png` and `film-night.png` with the same face and camera. The studio keeps its portrait fill light enabled when previewing different times. The portrait capture also writes `eye-*.png` for each eye style under the same light, plus `eye-blink.png` for the closed lids. For a close-up check use `canthus.png`, `jade.png` and `three-quarter.png`. To reproduce the eye comparison, set Sena's eye depth to 65, opening to 50, crease to 53, iris to Jade, iris size to 53, lash density to 61 and lash length to 56. For the full portrait use Doe, opening 44, philtrum 56, smile 61, lip fullness 54 and lip gloss 78.

### NPC speech and expression timing

Talk to a resident with Enter, or run `cargo run --locked -p chronicles_game -- --capture-talk` to exercise two exchanges. F1 in a conversation shows the audio energy, relative pitch and accent of the current block. The LLM status describes the source of the words. Both built-in replies and local model replies use the same speech synthesizer. The sound volume and mute settings apply to the voice. Enter skips the current line and Escape cancels playback.

- F1 also shows the 16-digit hexadecimal voice seed and resting pitch in hertz. At conversation start, `Speaker::new` derives the seed from the saved society seed and the speaker's stable mind ID in the `npc.voice.v1` domain. The high bit selects the register. The other bits distinguish speakers within it. Reloading the world, editing appearance or changing expression seeds leaves the voice intact. Existing saves need no migration.
- `talk/voice/synth.rs` models two coupled masses on one side of a symmetric glottis. The lower and lighter upper edges have independent displacement and velocity. Pressure-dependent Rayleigh excitation, damping, a coupling spring and contact stiffness determine their motion. This simplified model uses normalized quantities. It does not solve the full fluid dynamics of the larynx.
- A semi-implicit Euler step advances both masses at 12 kHz. The mucosal cover uses three relaxation stages from the lower edge to the upper edge. Tissue tension changes the propagation delay. The cover travels over the two bulk masses without allocating a surface mesh.
- In normalized units the Bernoulli jet target is the minimum open area times the square root of the pressure difference. The inlet velocity squared reduces the static load on the lower mass. A small entrance correction keeps the calculation finite near contact. The jet separates at the narrowest point. This model omits downstream pressure recovery. When the cover closes, the target flow becomes zero and the inertial flow decays.
- The mean flow affects the next block's inlet. The derivative of flow is interpolated to 24 kHz before aspiration and tract filtering. Aspiration follows jet flow and exit divergence. Jitter and shimmer update on upward crossings of the lower edge. The speaker seed and a private noise stream keep playback reproducible without consuming simulation randomness.
- `talk/voice/tract.rs` propagates pressure waves from the glottis to the lips through 11 or 12 sections, with an eight-section nasal branch at the soft palate. Tongue height and frontness interpolate between vowel shapes. The pharynx follows more slowly than the tongue tip and lips. The velum can open ahead of a nasal consonant. The lip, alveolar, palatal and velar closures distinguish m, n, ny and ng. Shape and reflection targets update once per block, and the per-sample path interpolates the reflections and skips a closed nasal branch. All delay lines have fixed sizes.
- The same approximate tongue posture drives the acoustic tract and the visible tongue. Voiced stops include a low murmur during closure. Rounding shifts the noise spectrum of sibilants. A second broad resonance runs only during frication. Run `cargo test --locked -p chronicles_game talk::voice` to check the acoustics and playback timing.
- A damped oral wall couples the two pressure waves behind the tongue. Its broad resonance is tuned around 230 Hz scaled by the speaker's tract. This is a single acoustic approximation of soft tissue. The coefficients are computed once per speaker and the two filter states are cleared on silence.
- `Airway` tracks normalized air reserve, lung pressure and oral back pressure. It advances once per 10 ms block, splitting a block at a stop release. The oral constriction and nasal opening control drainage. The pressure difference changes vocal fold closure, aspiration and gain. Intake during a breath restores the reserve. These quantities are relative synthesis controls without calibrated physiological units.
- Pitch turns follow vowel counts near punctuation, so the rise in “Kita pulang?” begins before the final ng. Short spaces preserve phrase pressure and pitch. Longer clauses increase breath intensity and recovery time at unmarked breaks. Inhalation has a faster onset and a longer decay, with silence on both sides.
- `talk/voice/articulation.rs` plans the current phone, the next phone and the constriction noise once per segment. Releases use fractional block times for the labial, dental and velar stops. The synthesizer also models a short tongue tap for r and a longer fricative release for c and j. Voiced endings can carry through one space when the next word is known. Breath breaks, explicit marks, punctuation and the end of streamed text interrupt the connection. Caption offsets still refer to the written characters.
- `talk/voice/prosody.rs` handles Indonesian vowels, common exceptions for e pepet and e taling, selected diphthongs, and word-final k. The score groups ng, ny, kh and sy without changing caption offsets. Questions rise, statements fall, and emotional cues shape stress, tremor and the timing of breaths between phrases. Explicit pause marks take priority. Spelling alone can be ambiguous, especially for names and unfamiliar words. The result is stylized synthetic speech. No recorded voices, microphone, speech model or audio files are needed.
- `talk/voice.rs` prepares at most 180 ms of speech. Each 10 ms block carries the caption position, mouth shape, actual signal energy, pitch contour and accent. The stereo decoder reports blocks as it consumes them. The face follows this playhead even when the simulation is paused. Device buffering and display timing can still add latency. Mute preserves the clock. After 400 ms without a playback report the line continues on text timing.
- Emotional cues set vocal effort and pitch. Accents and pitch excursions modulate the existing expression, including the brows, eyelids, smile and head. The audio clock uses the generated speech channel before weather and footsteps are mixed in. This path is specific to the built-in synthesizer. It does not analyze imported recordings or external speech streams.

### Checking the mouth

The acoustic model sends tongue advancement, elevation and tip contact on the same decoded 10 ms frame as jaw opening and lip rounding. The tongue follows the lower jaw and lifts towards the upper ridge for l, n, t and d. The tip taps briefly for r. The model uses the same vowel anticipation and stop release times as the synthesizer. When only the tongue moves, the renderer writes the final patch of the oral mesh using a reusable buffer. At rest or during text-only fallback the tongue rests on the moving jaw.

Run `cargo run --locked -p chronicles_game -- --capture-tongue` for a close-up of Sena speaking “Lalu, Nina datang. Mari kita pulang.” The capture runs at 30 frames per simulated second and hides the hair in the studio. It writes numbered PNGs and a mono 24 kHz signed 16-bit little-endian audio stream under `target/tongue-preview`. It samples the same synthesized packets as dialogue on a fixed clock so slow rendering cannot change articulation timing. Normal conversations use the audio decoder clock. No recorded voice is used in either mode.

Pitch follows a smoothed pressure envelope with seeded variations. Stress can carry over into the next sound. The last syllable lengthens before punctuation. Explicit pause marks still set their own duration.

Use the same portrait capture to inspect `lips.png`, `lips-neutral.png`, `lips-smile.png` and `lips-open.png`. Check that the corners follow the cheeks, the line between the lips stays dark at rest and the lower lip blends into the chin.

The same run writes `lip-slim.png`, `lip-rounded.png`, `lip-heart.png`, `lip-natural.png`, `lip-full.png`, `lip-m.png` and `lip-upturned.png` with neutral expression and all four adjustments at 50. Compare the paired 0 and 100 captures for `lip-upper`, `lip-lower`, `lip-width` and `lip-bow` on Natural. Only the head surface needs updating for these edits. The teeth and tongue remain attached to their original pivots. Compare the seven `tint-<value>.png` close-ups on Natural and the `tint-onset.png` and `tint-smile.png` frames at colour 60. The portrait shader follows rest-pose UVs for the fine lip creases. It fades the secondary lines first and skips both layers at a distance.

### Face and motion integration

Keep the signed lip rings, lid indices and 57 × 9 corneal cap layout stable. The medial taper is applied in `Face::deform` before the shared closure arc so that the cornea, eyelids and lash roots agree. `caruncle` modifies the first cap in place after UV projection, without appending vertices. The alpha channel of the eye cap stores normalized distance from the moving lower lid. The meniscus follows that contour even while the iris moves. The film thickens with the rig's pout channel and vanishes at full closure. Keep this channel intact when adding separate tear drops. The three rest poses are smoothed once with the eyelid and inner lip boundaries pinned. Outer lip rings blend into the skin. The face vertex alpha carries inverse lip wetness through the subdivision pass. The shader reads this channel independently of the continuous skin UVs. The facial sliders do not rebind the body.

## Geometry and motion

Use `cargo run --locked -p chronicles_game -- --profile-portrait` for a CPU-only check. The report shows the number of vertices at rest and median work per update over seven batches. Head and eye measurements cycle through the thirteen blink steps, while the hair measurement builds and binds the moving locks. The report excludes GPU rendering and frame scheduling.

The eye surface uses the same subdivided boundary as the head and inserts a cubic midpoint between each pair of samples. The crease, lower lid pad and its shadow are part of the facial skin. Indexed patches share adjacent vertices. The forehead faces used to project the brows are selected once for each of the two topologies.

Inside F2, press **V** to hide or restore hair for inspection. Hold **A** or **D** to orbit the camera and hold **W** to test a crosswind. Releasing **W** restores the local breeze. These controls are excluded from saved appearance data.

## Full body and movement

Press **F2** and **H** for a full-length view. Hold **G** to walk in place or press **.** to advance one of 24 phases. Use **A/D** for the side and rear views. The `--capture-body` command-line flag captures the dressed front, walking, rear and broad-build views in `target/body-preview` and exits.

Clothing is the default. **U** toggles a stylized anatomical study in the studio for the selected adult. The simulation must confirm age 18 or older. If the village is present the linked person must also be at least 18. Missing records, a younger age, changing residents, resetting, loading, or closing the studio turn the study off. This is a local display option. It never enters the appearance sliders or save data.

The two builds use the same 12,234 control points and 12,188 quads. The head and torso share 46 indices at the neck. The renderer smooths the transition between the shoulder and head registrations, then subdivides the complete surface. Since Stage 36 the shader blends 67 joints, with a bone for every part of every finger. [BODY.md](BODY.md) describes the rig, how bodies move, and what weight and years do to them. Facial expressions update the head portion of the vertex buffer. Garment seams duplicate texture coordinates while retaining matching positions, normals and weights.

`body.rs` generates the proportions, fitted garment shapes, foot lasts, joint weights and skin shading. The anatomical view adds stylized, low-relief details with local chest and pelvic pigment, normal and roughness maps. The skirt is a net of points that hangs from the belt, lies on the legs and is pushed by hands. The belt of trousers is pulled taut round the hips of whoever wears it.

## Hair and daylight

The hair style slider selects nine cuts. High ponytail, waves, pixie and twin tails join the original swept crop, bob, shoulder length, long layers and coiled bun. Length and volume adjust the chosen style within its silhouette. Colour uses the existing profile swatch. Rust generates the locks, flyaways, scalp, surface fibres and normals in `face/hair.rs` and `surface.rs`. The fragment shader in `portrait.rs` evaluates strand tips at screen resolution. Visible locks draw after the opaque skin, blend fractional edge coverage and write depth. The shadow pass retains the less expensive atlas mask. The eye material shares these three texture atlases. The lash ribbons use pixel-filtered edges and the brow bed blends fine strokes into the skin at its boundary. The shader also maps fine pore relief, tint and roughness to the skin's rest UVs. The pore calculation fades out beyond the resolvable distance. The face converter does not provide any hair geometry.

`hair_motion.rs` simulates short guide chains in head space with a 120 Hz fixed step. The roots are pinned. Position constraints limit stretch and approximate contact with the head and shoulders. Spring forces preserve each cut, while filtered translation, head rotation, the regional wind and nearby weather vortices affect the free lengths. Each lock uses a single sampled curve to orient its cross sections. Four procedural fibre patterns break up the edges and ends. Guide weights and contact planes are computed when the cut is first fitted, then reused at every physics step. The scalp and brows remain opaque. Positions and normals share one set of rotations per guide. The world view limits hair updates to 30 Hz for the player and 18 Hz for other residents. Portrait and active dialogue shots run at the rendering cadence. This approximation does not resolve individual fibres colliding with one another.

**Insert** holds sunlight at noon. **[** and **]** step the preview backward or forward by an hour. **End** restores live solar time. A load also clears the override. The on-screen clock marks a held sun. The calendar, simulation ticks, weather, ecology and save files continue to use the actual time. Portrait mode normally uses neutral noon lighting. Outside the studio, the weather can still obscure the sun. Use **F11** to cycle weather previews and **Shift+F11** to restore local weather.

For a visual check, run `cargo run --locked -p chronicles_game -- --capture-hair`. The game opens the studio at noon, tests the crosswind, orbits the camera and exits. The three screenshots go to `target/hair-preview`.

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
