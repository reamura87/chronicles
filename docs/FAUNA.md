# Fauna in The Chronicles

Run `cargo run -p chronicles_game -- --fauna-preview` for a neutral-light inspection of all eleven rigs. The gallery scales the animals independently to make small features legible. In the world the models use metre-scale proportions. In the gallery, **Space** toggles walking, **W** toggles wind and **S** toggles future calls. Press **E** to cycle through calm, alert, afraid, focused and content. The title bar shows the selected expression. Use **Tab** or **Shift+Tab** to inspect one face at a time. The left and right arrows rotate the camera. **Esc** restores the group. Only the selected animal starts new calls in close-up. The gallery plays one animal at a time so you can check its mouth movements.

## Playing

- Walk close to a calm domestic animal and press **F** when the hand appears. Movement cancels a stroke. Dogs sometimes pant and sometimes wag and lean in. Cats can purr.
- Hold **Alt** and left-click a wild animal within 34 metres to hunt. Both the player and the camera need a clear line across the terrain and building obstacles. This is a direct hit interaction with no weapon or ammunition requirement. Domestic animals are excluded.
- Use **F5** to save and **F9** to reload. A fatal hit starts a 3.65-second collapse. The animal stops taking actions, its legs fold, the body falls onto its side, breathing fades and blood collects on the ground. Death and progress through the fall persist. A fallen animal cannot be killed again.
- **F7** and **F8** preview biome choices. Shift and F8 restore regional selection. The solo survival scenario has wild animals only.

## Scope and cost

The active region has up to 29 candidate slots. An independent random stream for each slot keeps a failed placement from shifting all later animals. The client checks dry ground, slope, habitat and local obstacles before building any missing mesh. The village supplies domestic animals. Big cats need suitable prey in the region. Tigers use forest and wetland cover, lions use savanna or grassland, and both can target deer, boar or goats. Banteng live in tropical woodland, rainforest and savanna. Tigers can hunt them. Brown bears forage in temperate forest and taiga and can pursue deer. Domestic cats pursue small birds while they are on the ground. Prey can flee. A predator that has caught prey feeds and leaves other animals alone while its kill is recorded.

This models local encounters. It does not model continental species ranges, population growth, sustained hunger, carcass decay or harvesting. Live poses, positions and petting progress reset when the region is rebuilt. The simulation saves casualties and the identity of the predator. The active region advances the collapse timer. No Bevy entity ID enters a save.

Pivots drive the head, wings, tail and canine mandible. The gait alternates support and swing phases. A shared vertex shader bends the legs, rolls the toes and offsets planted feet against body motion. Each pair of mammal legs shares a mesh while the legs move independently. The mesh cache stores one set per species and coat variant. The renderer staggers distant poses and hides animals behind the camera.

In play, the animal's current behaviour drives the pose. An alert animal lifts its head and turns toward a nearby threat or player. A fleeing animal opens its eyes and draws its ears back. A stalking predator narrows its eyes. Stroking softens the eyes and lifts the tail. Ear rotation, blinking, jaw motion and wind share one per-instance mesh tag, so a calling animal can still blink and move its ears.

The male lion's mane uses a solid undercoat shaped by twelve cross sections from the crown to the chest. A second surface filters light through a procedural hair mask. The grain is mapped by row and column so it follows the contour as it tapers. Groups of fine guard hairs break up the outline. Those at the rear follow the shoulders as the head turns. The remaining coat and feather details use the same mipmapped PBR atlas for pigment, normal, occlusion and roughness.

A damped spring filters wind, travel and footfalls once per visible animal. Varying the displacement from root to tip lets the mane settle after a gust. The feather shader also twists both edges of a vane around the shaft. The winding and tangent sign keep the two sides together. The same deformation runs in depth and shadow passes. Meshes remain cached, motion fades with distance and there is no per-hair physics solver.

The four-voice 24 kHz spatial mixer interpolates [21 embedded calls](../assets/fauna/README.md) with small pitch variations, equal-power stereo panning and high-frequency attenuation. The jaw or lower bill follows an envelope of the same waveform, independent of listener volume. A dog can pant when walking or being stroked. A purring cat keeps its mouth closed.

## Natural history references

Geometry and material maps are generated in Rust. The sound effects were created with OpenAI Sound for this project. The following studies and descriptions informed the animation and modelling.

- [Cat forelimb kinematics](https://physoc.onlinelibrary.wiley.com/doi/full/10.1113/JP287448) informed the separation of swing and stance. The game uses a simplified gait curve.
- [Zebra finch song and beak movements](https://pubmed.ncbi.nlm.nih.gov/11707499/) informed the changing aperture during a call. Signal intensity is a visual approximation.
- The University of Michigan's [banteng profile](https://animaldiversity.org/accounts/Bos_javanicus/) informed the horns, coat variations, pale muzzle, white stockings and rump patch.
- The National Park Service describes the [brown bear's shoulder hump, rounded ears and claws](https://www.nps.gov/noca/learn/nature/grizzly-bears.htm).
- The [San Diego Zoo lion profile](https://animals.sandiegozoo.org/animals/lion) describes the mane around the neck and variation in its colour and fullness.
- Cornell Lab of Ornithology describes [feather structure and types](https://academy.allaboutbirds.org/feathers-article/). The wing and tail geometry uses a raised shaft and asymmetric vanes.
- Penn State describes [chicken combs and wattles](https://extension.psu.edu/programs/4-h/opportunities/projects/animal-science/poultry/raising-rearing/viii-other-online-resources/the-chicken/biology-of-the-fowl).
- The University of Michigan's Animal Diversity Web covers [tiger habitat and hunting](https://animaldiversity.org/accounts/Panthera_tigris/), [lion anatomy, habitat and prey](https://animaldiversity.org/accounts/Panthera_leo/) and [domestic cat predation](https://animaldiversity.org/accounts/Felis_catus/). The game approximates those relationships with the animals and biomes available in the region.
- Cornell's veterinary college explains [panting during exertion and excitement](https://www.vet.cornell.edu/departments-centers-and-institutes/riney-canine-health-center/canine-health-topics/recognizing-and-responding-canine-respiratory-distress).
