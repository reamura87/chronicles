# Animal calls

These original sound effects were generated for The Chronicles with OpenAI Sound. No field recordings or third-party sound libraries were imported. The project distributes the edited effects under GPL-3.0-or-later.

Each file is raw signed 16-bit little-endian PCM, mono at 24,000 Hz. The editing pass selected individual calls, removed low-frequency rumble and DC offset, resampled, adjusted peaks and faded both ends. The Rust mixer embeds the clips at compile time. Keep the rate in sync with `soundscape::synth::RATE`.

| Animal | Clips in playback order by variant |
| --- | --- |
| Chicken | crow, cluck |
| Dog | bark, barks, pant |
| Boar | boar |
| Tiger | tiger, tiger_growl |
| Deer | deer (short snort) |
| Goat | goat |
| Cat | meow, purr, mew |
| Lion | lion, lion_grunt |
| Bird | bird, chirp |
| Banteng | banteng, banteng_snort |
| Brown bear | bear, bear_huff |

The short bark and chirp are alternate edits of longer takes. The 1.56-second pant shares its duration with the canine jaw animation. Purring leaves the mouth closed. The other calls drive a smoothed jaw or bill opening from the source signal before stereo panning and distance attenuation.
