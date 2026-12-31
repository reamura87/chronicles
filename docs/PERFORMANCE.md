# Gameplay frame times

These local measurements use the optimized development build on Windows, the Medium preset at 1600 × 900, default world detail and seed 4217. The original and updated executables ran separately. Each view warmed up for 60 frames and then followed the same timed key sequence for 12 seconds. Different frame rates and collisions produce slightly different paths. Each row is one paired run. Small differences can vary between runs.

| Scenario | Average FPS before → after | P95 ms before → after | P99 ms before → after | Slowest frame ms before → after |
|---|---:|---:|---:|---:|
| Siege and fire, shoulder, 24 residents, 72 houses | 33.16 → 43.96 | 71.04 → 46.91 | 108.48 → 84.67 | 181.72 → 140.55 |
| Guard scenario, isometric opening, 24 residents, 40 houses | 39.74 → 42.55 | 39.34 → 39.70 | 60.58 → 55.42 | 99.74 → 145.67 |
| Guard scenario, shoulder during the attack | 38.30 → 47.12 | 40.81 → 32.97 | 60.26 → 45.26 | 79.25 → 60.24 |
| Solo walk, shoulder | 77.13 → 76.99 | 19.97 → 21.60 | 40.10 → 32.03 | 54.88 → 47.75 |

P95 and P99 are frame durations. Lower values mean fewer long pauses. At 60 FPS a frame has about 16.67 ms. The siege still exceeds that target. The isometric opening had a worse single stall. The solo walk kept essentially the same average, with a higher P95 and a lower P99. While terrain was pending on that walk, the P95 fell from 49.14 to 33.36 ms. Pending work spanned 56 frames after the change and 28 before it.

In a separate 60-second straight walk, the updated game covered 134.7 m of camera target movement at 75.40 FPS, with P95 of 18.21 ms and P99 of 23.94 ms. All 81 terrain tiles were resident at the end and none were pending. This route was added with the optimization and has no earlier comparison.

## What changed

- Characters reacting to danger had been requesting close-up surface animation even when their faces were tiny or outside the camera. The camera now limits that work while the solver continues to handle movement. Portraits and conversations retain detailed sampling. Crowd and clothing systems reuse their temporary storage.
- Fire light and sound now share a calculation for each damaged house. Impacts, ignition, lava and fire updates invalidate it. Rain streaks and snowflakes share vertices within each particle, preserving the triangle positions and opacity.
- At ordinary terrain settings the background workers can prepare changes of detail while the previous tile remains on screen. The existing upload limit applies to these replacements. New areas still need foreground coverage. Turning back cancels obsolete work.

A separate siege run with `--passes` showed the estimated mesh bytes submitted per frame for face, waist clothing and hair together dropping from 11,432 KiB to 5,793 KiB. The weather mesh fell from 873 to 640 KiB. The diagnostic counters include startup work and measure mesh sizes, so use them to locate costly updates. Use runs without `--passes` for frame-time comparisons.

## Reproducing the measurements

Build once from the repository root. Run one scenario at a time with the same graphics settings. The benchmark turns off autosave and exits on completion.

```powershell
cargo build -p chronicles_game
target/debug/chronicles_game.exe --debug-006 --burning-006 --seed 4217 --era pertengahan --rank town --residents 24 --profile-gameplay --shoulder-only
target/debug/chronicles_game.exe --debug-008 --seed 4217 --residents 24 --era pertengahan --profile-gameplay
target/debug/chronicles_game.exe --debug-004 --seed 4217 --profile-gameplay --shoulder-only
target/debug/chronicles_game.exe --debug-004 --seed 4217 --profile-gameplay --shoulder-only --long-walk
```

For further tuning, keep an eye on the worst frame during an isometric camera change or a siege. Compare the same seed and view several times, including the distance travelled and the number of frames with pending terrain. The straight walk uses ordinary collision rules, so a short measured distance can indicate a blocked path.
