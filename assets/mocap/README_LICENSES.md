# Motion Capture Dataset License Audit (GNU GPL v3.0 Project)

This project is licensed under **GNU GPL v3.0** (`LICENSE`). Only datasets whose
terms explicitly permit redistribution, modification, and commercial/open-source
use (Public Domain, CC0, MIT, BSD, Apache-2.0, GPL-3.0, CC BY 3.0/4.0, or CMU
MoCap terms) are bundled or trained directly into `assets/neural_motion.bin`.

## Included Datasets

| Folder | Source | License | GPL-3.0 Status | Notes |
| --- | --- | --- | --- | --- |
| `assets/mocap/cmu/` | [CMU Graphics Lab MoCap Database](http://mocap.cs.cmu.edu/) via [`una-dinosauria/cmu-mocap`](https://github.com/una-dinosauria/cmu-mocap) | Free for all commercial & non-commercial uses (do not resell raw mocap files) | Compatible | Primary real-human BVH dataset: conversation, arguing, idle/waiting, greetings, bow, shrug, wave, emotions, daily work, expressive walks |
| `assets/mocap/video/` | User-supplied CC0/CC-BY/own recordings processed with `tools/video_to_bvh.py` | Apache-2.0 / GPL-3.0 pipeline (`ffmpeg` + `onnxruntime` + `RTMDet`/`RTMW3D`) | Compatible | Optional drop-in folder for video-to-BVH animations |

## Optional External GPL-3.0-Compatible Dataset (Not Bundled Due to Size)

- **100STYLE** (Ian Mason, Sebastian Starke, Taku Komura — **CC BY 4.0**):
  - Official archive: <https://zenodo.org/records/8127870> (`100STYLE.zip`, `1.4 GB` — too large to auto-bundle in git).
  - If you download it manually and extract selected styles (`Neutral`, `Happy`, `Angry`, `Depressed`, `Old`, `Proud`, `Nervous`, `Tired`) into `assets/mocap/100style/`, `train_motion` will automatically detect, retarget, filter, and train on them.
  - Required attribution: *Ian Mason, Sebastian Starke, and Taku Komura, "Real-Time Style Modelling of Human Locomotion via Feature-Wise Transformations and Local Motion Phases", Proc. ACM Comput. Graph. Interact. Tech. (I3D 2022).*

## Strictly Excluded Datasets & Models

| Name | Reason Excluded |
| --- | --- |
| Bandai Namco Research Motion Dataset | `CC BY-NC 4.0` (Non-Commercial — incompatible with GPL-3.0) |
| BEAT / ZeroEGGS / LAFAN1 / SFU | `CC BY-NC` / `CC BY-NC-ND` (Non-Commercial) |
| GVHMR / WHAM / SMPL / AMASS checkpoints | Non-Commercial SMPL body-model license |
| `CreativeInquiry/BVH-Examples` | No explicit LICENSE file in repository |
| `evgeny-m/MoCapDataset` | No explicit LICENSE file in repository |
| Commercial movies & copyrighted game cutscenes | Copyrighted material (not GPL-3.0 compatible) |

## Video-to-Animation Tooling

Use `tools/video_to_bvh.py` to convert **your own recordings** or **CC0 / Public Domain / CC-BY** videos (e.g. Wikimedia Commons, Blender Open Movies) into clean, smoothed `.bvh` files under `assets/mocap/video/`, then rerun:

```powershell
cargo run --release -p chronicles_motion --bin train_motion
```
