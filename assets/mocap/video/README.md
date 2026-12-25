# Video-to-BVH Drop-In Folder

Place `.bvh` clips extracted from **your own recordings** or **GPL-3.0-compatible videos**
(Public Domain / CC0 / CC-BY, such as Wikimedia Commons or Blender Open Movies) here.

> Do **not** extract copyrighted commercial movies or game cutscenes into a GPL-3.0 repo.

Generate a clean, smoothed BVH clip using `tools/video_to_bvh.py` (Apache-2.0 / GPL-3.0 pipeline):

```powershell
python tools/video_to_bvh.py --input path\to\video.mp4 --out-dir assets\mocap\video --fps 30
cargo run --release -p chronicles_motion --bin train_motion
```

`train_motion` automatically discovers, filters (T-pose / glitch / inverted-body removal),
retargets, and mixes every `.bvh` file in this folder with the procedural corpus and CMU MoCap.
