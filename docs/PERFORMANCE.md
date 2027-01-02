# Gameplay frame times

## Replaying a village after construction and conversations

Use `--profile-saved` with `--profile-gameplay` to start the walking test
from an existing world. In PowerShell, replace the example seed with the
number in the save file name, such as `saves/world-4217.json`.

```powershell
cargo run -p chronicles_game -- --world --seed 4217 --profile-gameplay --profile-saved --repeat-walk
```

Check for `gameplay resumed tick=` before comparing results. The initial
generation banner describes the seed before restoration. A missing or invalid
save stops the test. The benchmark disables writes to the world slot, including
manual saves and saving on exit. The walk advances the loaded world in memory
and includes its current buildings, residents and weather.

Keep the resolution, graphics settings and starting tick fixed. Compare the
first route and each shoulder segment separately. The first route is labelled
`iso` and uses the gameplay camera when cinematic mode is enabled. Each segment
gets 60 warm-up frames. The repeat continues the same simulation, so it can
cross a vegetation or erosion update even while walking on familiar ground.
Compare P99, the slowest frame and the share within 16.67 ms alongside
distance travelled. Use `--passes` separately for render diagnostics.

To test terrain and building visibility from the air, replace `--repeat-walk`
with `--profile-flight`. The same controls as **Ctrl+F10** drive two square
routes at normal and boosted speed. The benchmark reports horizontal camera
distance. Keep the window focused during the test. A result marked
`flight-inactive` means the survey camera did not stay active.

With a generated `--world`, use `--profile-atlas` in place of `--profile-flight`
to open the full debug atlas and click the settlement farthest in longitude
from the starting point. The benchmark checks the arrival against the town's
generated centre and prints both origins before timing the two flight routes.
Map generation and the initial jump are outside the timed sample.

## Testing the 60 FPS target

For a steady 60 FPS, a frame has 16.67 ms. Compare the share of frames meeting
that deadline as well as P95 and P99. A high average can hide a long stall at
a tile boundary or during a collapse. The benchmark prints the share as
`within_16_67_ms`. Its `streaming` samples are a subset of the full run.

This round uses a fresh build of the previous revision (`a4240cb`) and the
same routes, Medium preset, 1600 × 900 resolution and input seed 4217 on an
RTX 3050 Laptop GPU with 6 GB of VRAM. The town generator incorporates rank
and climate into the world seed. Check the printed seed and house count when
repeating these measurements. The battle routes use 24 residents, the current
command-line maximum. The guard test needs both views because the attack
begins after 14 seconds.

### Results

Each row compares the previous build with the updated build on Windows.
Both used the optimized development profile and warmed up for 60 frames.
Each camera ran for 12 seconds in town or 60 seconds in the wilderness.
The guard views run consecutively in one session. The siege without fire
uses two consecutive shoulder segments with `--repeat-walk`. Each build
started that test at 61 °C on the GPU. All frame times below are in ms.

| Scenario | Average FPS | Frames ≤ 16.67 ms | P95 | P99 | Slowest |
|---|---:|---:|---:|---:|---:|
| Siege, 72 houses, first segment | 48.80 → 56.99 | 33.1% → 58.6% | 31.26 → 30.43 | 68.39 → 44.83 | 139.19 → 87.07 |
| Siege, continued | 45.70 → 50.88 | 20.0% → 37.2% | 31.96 → 30.55 | 64.44 → 39.78 | 97.13 → 53.56 |
| Siege in a storm, 9 of 72 houses burning | 47.65 → 53.99 | 43.5% → 57.6% | 44.61 → 34.09 | 69.89 → 54.67 | 121.88 → 130.70 |
| Guard, isometric opening, 40 houses | 46.80 → 57.90 | 28.6% → 58.3% | 34.07 → 28.86 | 55.81 → 41.84 | 153.16 → 57.37 |
| Guard, shoulder view during the attack | 51.30 → 70.15 | 39.1% → 78.3% | 32.55 → 23.94 | 42.77 → 33.41 | 65.49 → 56.64 |
| Walk 1 | 87.00 → 82.63 | 96.1% → 85.8% | 16.06 → 18.25 | 20.87 → 20.26 | 57.40 → 164.16 |
| Walk 2 | 94.21 → 87.25 | 98.5% → 98.3% | 14.49 → 14.99 | 18.11 → 17.89 | 40.32 → 62.58 |
| Walk 3, cooled start | 94.45 → 93.64 | 98.6% → 98.6% | 14.20 → 14.58 | 17.32 → 17.76 | 47.09 → 43.56 |

The battle improved, but even the 70 FPS average missed the deadline on
about one frame in five. These runs do not establish a sustained 60 FPS.
Walking averaged 0.81 to 6.96 fewer frames per second. All walks
ended with 81 tiles and no pending work. The 164.16 ms spike occurred
outside the frames tagged as streaming.

| Walk | Distance, m | Streaming samples | Streaming frames ≤ 16.67 ms | Streaming P95, ms |
|---|---:|---:|---:|---:|
| 1 | 153.7 → 144.6 | 85 → 86 | 36.5% → 67.4% | 41.29 → 27.99 |
| 2 | 146.8 → 136.0 | 85 → 90 | 65.9% → 70.0% | 36.51 → 28.56 |
| 3 | 133.9 → 140.2 | 85 → 90 | 72.9% → 75.6% | 31.33 → 34.64 |

The share of streaming frames meeting the deadline rose on all three
walks. Streaming P95 improved in two runs and regressed in the third.
Collisions, frame timing and GPU temperature affect comparability. The
laptop reported thermal throttling at 86–87 °C during repeat testing.
Walk 3 started with the GPU at 61 °C for the original build and 55 °C for
the updated build.

In a separate siege with fire using `--passes --repeat-walk`, summed vertex
shader invocations across the three sun cascades fell from 13.80 million to
7.24 million. Their combined mean GPU time fell from 6.59 to 3.69 ms.
Preparing render assets fell from 7.20 to 4.39 ms. Pass diagnostics include
startup work and are excluded from the frame time table.

Two remaining cases warrant separate investigation. In the fire test,
33 frames tagged as streaming still reached 102.90 ms at P95. The long
walk spike happened with no streaming flag. Capture asset upload, simulation
and GPU timings on those individual frames before changing draw distances
or scheduling more terrain work.

For a visual check, `--seed 4217 --debug-004 --capture-004 --forest-004
--stability-004` produced byte-identical PNGs at 1600 × 900 for all four
canopy captures and the first night capture. This checks a fixed forest
scene. The timing runs use real time and cover different camera paths.

### Work removed

- Each independent resident solves joint motion in parallel after everyone
  chooses a path from the same crowd positions. Contact pairs still solve
  together. The existing pose frequency and detail distances are unchanged.
- Animated meshes can reuse their vertex and index ranges if all draw
  metadata matches. A new mesh, a different layout, a change of index width
  or a morph target uses Bevy's normal allocator. Tests compare vertex bytes
  with Bevy's packer.
- Each sun cascade tests building and character bounds against the region
  that can cast into the view. Offscreen objects on a sun ray remain eligible.
  Shadow resolution, cascade count and blending distances are unchanged.
- Ordinary square terrain windows predict the next edge from camera target
  motion. Workers prepare the outer strip, trees and the stitched horizon.
  Only one candidate horizon is kept. A missed prediction uses the existing
  synchronous path. Cached road and field lookups expire with the terrain.
- Burning buildings share their immutable floor plan with rendering jobs.
  The fire and structural simulation still visit neighbours in the same order.

## Earlier measurements

These local measurements use the optimized development build on Windows, the Medium preset at 1600 × 900, default world detail and seed 4217. The original and updated executables ran separately. Each view warmed up for 60 frames and then followed the same timed key sequence for 12 seconds. Different frame rates and collisions produce slightly different paths. Each row is one paired run. Small differences can vary between runs.

| Scenario | Average FPS before → after | P95 ms before → after | P99 ms before → after | Slowest frame ms before → after |
|---|---:|---:|---:|---:|
| Siege and fire, shoulder, 24 residents, 72 houses | 33.16 → 43.96 | 71.04 → 46.91 | 108.48 → 84.67 | 181.72 → 140.55 |
| Guard scenario, isometric opening, 24 residents, 40 houses | 39.74 → 42.55 | 39.34 → 39.70 | 60.58 → 55.42 | 99.74 → 145.67 |
| Guard scenario, shoulder during the attack | 38.30 → 47.12 | 40.81 → 32.97 | 60.26 → 45.26 | 79.25 → 60.24 |
| Solo walk, shoulder | 77.13 → 76.99 | 19.97 → 21.60 | 40.10 → 32.03 | 54.88 → 47.75 |

P95 and P99 are frame durations. Lower values mean fewer long pauses. At 60 FPS a frame has about 16.67 ms. The siege still exceeds that target. The isometric opening had a worse single stall. The solo walk kept essentially the same average, with a higher P95 and a lower P99. While terrain was pending on that walk, the P95 fell from 49.14 to 33.36 ms. Pending work spanned 56 frames after the change and 28 before it.

In a separate 60-second straight walk, the updated game covered 134.7 m of camera target movement at 75.40 FPS, with P95 of 18.21 ms and P99 of 23.94 ms. All 81 terrain tiles were resident at the end and none were pending. This route was added with the optimization and has no earlier comparison.

### What changed in the earlier round

- Characters reacting to danger had been requesting close-up surface animation even when their faces were tiny or outside the camera. The camera now limits that work while the solver continues to handle movement. Portraits and conversations retain detailed sampling. Crowd and clothing systems reuse their temporary storage.
- Fire light and sound now share a calculation for each damaged house. Impacts, ignition, lava and fire updates invalidate it. Rain streaks and snowflakes share vertices within each particle, preserving the triangle positions and opacity.
- At ordinary terrain settings the background workers can prepare changes of detail while the previous tile remains on screen. The existing upload limit applies to these replacements. New areas still need foreground coverage. Turning back cancels obsolete work.

A separate siege run with `--passes` showed the estimated mesh bytes submitted per frame for face, waist clothing and hair together dropping from 11,432 KiB to 5,793 KiB. The weather mesh fell from 873 to 640 KiB. The diagnostic counters include startup work and measure mesh sizes, so use them to locate costly updates. Use runs without `--passes` for frame-time comparisons.

## Reproducing the measurements

Build once from the repository root. Run one scenario at a time with the same graphics settings. The benchmark turns off autosave and exits on completion.

```powershell
cargo build -p chronicles_game
target/debug/chronicles_game.exe --debug-006 --seed 4217 --era pertengahan --rank town --residents 24 --profile-gameplay --shoulder-only --repeat-walk
target/debug/chronicles_game.exe --debug-006 --burning-006 --seed 4217 --era pertengahan --rank town --residents 24 --profile-gameplay --shoulder-only
target/debug/chronicles_game.exe --debug-008 --seed 4217 --residents 24 --era pertengahan --profile-gameplay
target/debug/chronicles_game.exe --debug-004 --seed 4217 --profile-gameplay --shoulder-only
target/debug/chronicles_game.exe --debug-004 --seed 4217 --profile-gameplay --shoulder-only --long-walk
```

For further tuning, keep an eye on the worst frame during an isometric camera change or a siege. Compare the same seed and view several times, including the distance travelled and the number of frames with pending terrain. The straight walk uses ordinary collision rules, so a short measured distance can indicate a blocked path.
