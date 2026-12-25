#!/usr/bin/env python3
"""
GPL-3.0 / Apache-2.0 compatible Video-to-BVH human motion extractor.

Converts user-owned recordings or openly licensed (Public Domain / CC0 / CC-BY)
videos into clean, temporally smoothed `.bvh` files compatible with
`crates/chronicles_motion/src/bvh.rs` — with ZERO non-commercial SMPL / GVHMR /
WHAM dependencies.

Backends:
  - rtmw3d    : OpenMMLab RTMDet + RTMW3D / RTMPose3D ONNX (Apache-2.0) via onnxruntime
  - mediapipe : MediaPipe Pose Landmarker (Apache-2.0) if installed

Usage:
  python tools/video_to_bvh.py --self-test
  python tools/video_to_bvh.py --input path/to/video.mp4 --out-dir assets/mocap/video --fps 30 --max-seconds 30
  python tools/video_to_bvh.py --input path/to/videos_dir --out-dir assets/mocap/video --fps 30 --backend mediapipe
"""

from __future__ import annotations

import argparse
import json
import math
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path
from typing import Dict, List, Optional, Tuple

import numpy as np
from scipy.ndimage import median_filter
from scipy.signal import savgol_filter
from scipy.spatial.transform import Rotation

# Canonical 17-joint BVH skeleton (meters, +Y up, +X left, +Z forward).
# Matches `crates/chronicles_motion/src/bvh.rs` RigMap directly.
JOINT_NAMES: List[str] = [
    "Hips",         # 0
    "Spine",        # 1
    "Spine1",       # 2
    "Neck",         # 3
    "Head",         # 4
    "RightArm",     # 5
    "RightForeArm", # 6
    "RightHand",    # 7
    "LeftArm",      # 8
    "LeftForeArm",  # 9
    "LeftHand",     # 10
    "RightUpLeg",   # 11
    "RightLeg",     # 12
    "RightFoot",    # 13
    "LeftUpLeg",    # 14
    "LeftLeg",      # 15
    "LeftFoot",     # 16
]

PARENTS: List[int] = [
    -1,  # Hips
    0,   # Spine
    1,   # Spine1
    2,   # Neck
    3,   # Head
    2,   # RightArm
    5,   # RightForeArm
    6,   # RightHand
    2,   # LeftArm
    8,   # LeftForeArm
    9,   # LeftHand
    0,   # RightUpLeg
    11,  # RightLeg
    12,  # RightFoot
    0,   # LeftUpLeg
    14,  # LeftLeg
    15,  # LeftFoot
]

# T-pose rest offsets in meters (+Y up, +X left, +Z forward).
REST_OFFSETS: np.ndarray = np.array([
    [0.00, 0.96, 0.00],   # Hips (root height at rest)
    [0.00, 0.14, 0.00],   # Spine
    [0.00, 0.22, 0.00],   # Spine1 (chest)
    [0.00, 0.16, 0.00],   # Neck
    [0.00, 0.14, 0.00],   # Head
    [-0.18, 0.08, 0.00],  # RightArm
    [-0.28, 0.00, 0.00],  # RightForeArm
    [-0.25, 0.00, 0.00],  # RightHand
    [0.18, 0.08, 0.00],   # LeftArm
    [0.28, 0.00, 0.00],   # LeftForeArm
    [0.25, 0.00, 0.00],   # LeftHand
    [-0.10, -0.06, 0.00], # RightUpLeg
    [0.00, -0.43, 0.00],  # RightLeg
    [0.00, -0.43, 0.00],  # RightFoot
    [0.10, -0.06, 0.00],  # LeftUpLeg
    [0.00, -0.43, 0.00],  # LeftLeg
    [0.00, -0.43, 0.00],  # LeftFoot
], dtype=np.float32)

# Primary child index used to orient each bone from 3D joint positions.
PRIMARY_CHILD: Dict[int, int] = {
    0: 1,
    1: 2,
    2: 3,
    3: 4,
    5: 6,
    6: 7,
    8: 9,
    9: 10,
    11: 12,
    12: 13,
    14: 15,
    15: 16,
}

# Apache-2.0 ONNX model URLs (downloaded on demand into tools/cache/pose_onnx/).
RTMW3D_CACHE_DIR = Path(__file__).resolve().parent / "cache" / "pose_onnx"
RTMDET_URL = "https://download.openmmlab.com/mmpose/v1/projects/rtmposev1/onnx_sdk/rtmdet_nano_8xb32-100e_coco-obj365-person-05d8511e.zip"
RTMW3D_HF_URL = "https://huggingface.co/rbarac/rtmpose3d/resolve/main/rtmw3d-l_8xb64_cocktail14-384x288.onnx"


def _normalize(v: np.ndarray, fallback: np.ndarray) -> np.ndarray:
    n = float(np.linalg.norm(v))
    if not math.isfinite(n) or n < 1e-6:
        return fallback.copy()
    return v / n


def _rot_between(a: np.ndarray, b: np.ndarray) -> Rotation:
    """Minimal-arc rotation mapping unit vector `a` onto unit vector `b`."""
    ua = _normalize(a, np.array([0.0, 1.0, 0.0], dtype=np.float64))
    ub = _normalize(b, np.array([0.0, 1.0, 0.0], dtype=np.float64))
    dot = float(np.clip(np.dot(ua, ub), -1.0, 1.0))
    if dot > 0.999999:
        return Rotation.identity()
    if dot < -0.999999:
        ortho = np.array([1.0, 0.0, 0.0], dtype=np.float64)
        if abs(ua[0]) > 0.9:
            ortho = np.array([0.0, 0.0, 1.0], dtype=np.float64)
        axis = _normalize(np.cross(ua, ortho), np.array([0.0, 0.0, 1.0]))
        return Rotation.from_rotvec(axis * math.pi)
    axis = np.cross(ua, ub)
    w = 1.0 + dot
    q = np.array([axis[0], axis[1], axis[2], w], dtype=np.float64)
    q /= np.linalg.norm(q)
    return Rotation.from_quat(q)


def clean_and_smooth_joints(
    joints_xyz: np.ndarray,
    conf: Optional[np.ndarray] = None,
    min_conf: float = 0.25,
) -> np.ndarray:
    """
    Anti-hallucination temporal cleanup:
      1. Interpolate occluded low-confidence frames linearly.
      2. Outlier median filter (kernel=5) per joint axis.
      3. Savitzky-Golay filter (window=9, polyorder=3) for C^1 smoothness.
      4. Canonical bone-length projection to remove monocular depth-scale wobble.
    """
    t, j, _ = joints_xyz.shape
    out = joints_xyz.astype(np.float64, copy=True)

    # 1. Confidence gating + linear interpolation.
    if conf is not None:
        idx_all = np.arange(t)
        for ji in range(j):
            good = (conf[:, ji] >= min_conf) & np.all(np.isfinite(out[:, ji, :]), axis=1)
            if np.any(good) and not np.all(good):
                idx_good = idx_all[good]
                for ax in range(3):
                    out[:, ji, ax] = np.interp(idx_all, idx_good, out[good, ji, ax])
            elif not np.any(good):
                out[:, ji, :] = 0.0

    # Replace any remaining non-finite values with previous valid or 0.
    bad = ~np.isfinite(out)
    if np.any(bad):
        out[bad] = 0.0

    # 2. Median filter to strip single-frame monocular pose flips.
    if t >= 5:
        out = median_filter(out, size=(5, 1, 1), mode="nearest")

    # 3. Savitzky-Golay smoothing for silky velocities.
    if t >= 9:
        out = savgol_filter(out, window_length=9, polyorder=3, axis=0, mode="interp")
    elif t >= 5:
        out = savgol_filter(out, window_length=5, polyorder=2, axis=0, mode="interp")

    # 4. Canonical bone-length enforcement in parent-to-child topological order.
    rest_lens = np.linalg.norm(REST_OFFSETS, axis=1)
    for fi in range(t):
        for ji in range(1, j):
            pi = PARENTS[ji]
            d = out[fi, ji] - out[fi, pi]
            u = _normalize(d, REST_OFFSETS[ji])
            out[fi, ji] = out[fi, pi] + u * rest_lens[ji]

    return out


def _torso_frame(frame_xyz: np.ndarray) -> Rotation:
    """Build canonical torso basis (+X left, +Y up, +Z forward) from one frame."""
    hips = frame_xyz[0]
    chest = frame_xyz[2]
    r_sh = frame_xyz[5]
    l_sh = frame_xyz[8]

    up = _normalize(chest - hips, np.array([0.0, 1.0, 0.0]))
    left_raw = l_sh - r_sh
    left_proj = left_raw - up * float(np.dot(left_raw, up))
    left = _normalize(left_proj, np.array([1.0, 0.0, 0.0]))
    fwd = _normalize(np.cross(left, up), np.array([0.0, 0.0, 1.0]))
    left = _normalize(np.cross(up, fwd), np.array([1.0, 0.0, 0.0]))
    mat = np.column_stack([left, up, fwd])
    return Rotation.from_matrix(mat)


def joints_to_bvh(joints_xyz: np.ndarray, fps: float, out_path: Path) -> None:
    """Solve hierarchical parent-relative ZYX Euler rotations and export `.bvh`."""
    t, j, _ = joints_xyz.shape
    assert j == len(JOINT_NAMES), f"expected {len(JOINT_NAMES)} joints, got {j}"
    frame_time = 1.0 / max(fps, 1.0)

    # Pre-index children for clean recursive HIERARCHY formatting.
    children: List[List[int]] = [[] for _ in range(j)]
    for ji in range(1, j):
        children[PARENTS[ji]].append(ji)

    lines: List[str] = ["HIERARCHY"]

    def write_joint(idx: int, depth: int) -> None:
        indent = "\t" * depth
        kind = "ROOT" if idx == 0 else "JOINT"
        lines.append(f"{indent}{kind} {JOINT_NAMES[idx]}")
        lines.append(f"{indent}{{")
        off = REST_OFFSETS[idx]
        if idx == 0:
            lines.append(f"{indent}\tOFFSET 0.00000 0.00000 0.00000")
            lines.append(
                f"{indent}\tCHANNELS 6 Xposition Yposition Zposition Zrotation Yrotation Xrotation"
            )
        else:
            lines.append(f"{indent}\tOFFSET {off[0]:.5f} {off[1]:.5f} {off[2]:.5f}")
            lines.append(f"{indent}\tCHANNELS 3 Zrotation Yrotation Xrotation")
        if children[idx]:
            for ch in children[idx]:
                write_joint(ch, depth + 1)
        else:
            end_dir = _normalize(off, np.array([0.0, 0.05, 0.0])) * 0.08
            lines.append(f"{indent}\tEnd Site")
            lines.append(f"{indent}\t{{")
            lines.append(
                f"{indent}\t\tOFFSET {end_dir[0]:.5f} {end_dir[1]:.5f} {end_dir[2]:.5f}"
            )
            lines.append(f"{indent}\t}}")
        lines.append(f"{indent}}}")

    write_joint(0, 0)
    lines.append("MOTION")
    lines.append(f"Frames: {t}")
    lines.append(f"Frame Time: {frame_time:.7f}")

    # Solve per-frame world rotations -> parent-relative ZYX Euler degrees.
    prev_eulers = np.zeros((j, 3), dtype=np.float64)
    for fi in range(t):
        pts = joints_xyz[fi]
        world_rot: List[Rotation] = [Rotation.identity()] * j
        world_rot[0] = _torso_frame(pts)

        # Solve rotations in topological order (parents always precede children).
        for ji in range(1, j):
            pi = PARENTS[ji]
            ch = PRIMARY_CHILD.get(ji)
            if ch is None:
                world_rot[ji] = world_rot[pi]
                continue
            rest_dir = REST_OFFSETS[ch]
            cur_dir = pts[ch] - pts[ji]
            # Map rest direction through parent world rot first for minimal twist.
            pred_dir = world_rot[pi].apply(rest_dir)
            delta = _rot_between(pred_dir, cur_dir)
            world_rot[ji] = delta * world_rot[pi]

        # Root position in centimeters for wide BVH compatibility (scaled cleanly by Rust).
        root_pos = pts[0]
        row: List[str] = [f"{root_pos[0]:.5f}", f"{root_pos[1]:.5f}", f"{root_pos[2]:.5f}"]
        for ji in range(j):
            pi = PARENTS[ji]
            local_rot = world_rot[ji] if pi < 0 else world_rot[pi].inv() * world_rot[ji]
            zyx = local_rot.as_euler("ZYX", degrees=True)
            # Unwrap Euler angles against previous frame to avoid +/-180 flips.
            if fi > 0:
                diff = zyx - prev_eulers[ji]
                zyx = zyx - 360.0 * np.round(diff / 360.0)
            prev_eulers[ji] = zyx
            row.append(f"{zyx[0]:.4f}")
            row.append(f"{zyx[1]:.4f}")
            row.append(f"{zyx[2]:.4f}")
        lines.append(" ".join(row))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def _probe_video_dims(video_path: Path) -> Tuple[int, int]:
    cmd = [
        "ffprobe",
        "-v", "error",
        "-select_streams", "v:0",
        "-show_entries", "stream=width,height",
        "-of", "json",
        str(video_path),
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    info = json.loads(res.stdout)["streams"][0]
    return int(info["width"]), int(info["height"])


def decode_video_rgb(video_path: Path, fps: float, max_seconds: float) -> Tuple[np.ndarray, int, int]:
    """Decode video frames as RGB24 numpy array via ffmpeg (no OpenCV required)."""
    w, h = _probe_video_dims(video_path)
    # Clamp processing resolution to max width 640 while preserving even dimensions.
    if w > 640:
        scale_h = max(2, int(round(h * (640.0 / w) / 2.0)) * 2)
        w, h = 640, scale_h
    cmd = [
        "ffmpeg",
        "-v", "error",
        "-i", str(video_path),
        "-t", f"{max_seconds:.2f}",
        "-vf", f"fps={fps},scale={w}:{h}",
        "-f", "rawvideo",
        "-pix_fmt", "rgb24",
        "-",
    ]
    proc = subprocess.run(cmd, capture_output=True, check=True)
    frame_bytes = w * h * 3
    n_frames = len(proc.stdout) // frame_bytes
    if n_frames < 2:
        raise RuntimeError(f"Video produced fewer than 2 frames: {video_path}")
    arr = np.frombuffer(proc.stdout[: n_frames * frame_bytes], dtype=np.uint8)
    return arr.reshape((n_frames, h, w, 3)), w, h


def _download_file(url: str, dst: Path) -> Path:
    dst.parent.mkdir(parents=True, exist_ok=True)
    if not dst.exists():
        print(f"Downloading Apache-2.0 model: {url} -> {dst}")
        urllib.request.urlretrieve(url, dst)
    return dst


def _extract_rtmw3d(frames: np.ndarray) -> Tuple[np.ndarray, np.ndarray]:
    """
    Extract 3D whole-body pose using Apache-2.0 RTMW3D / RTMPose3D ONNX via
    onnxruntime. Returns (joints_17_xyz, confidence_17).
    """
    import onnxruntime as ort  # Installed in environment

    model_path = _download_file(RTMW3D_HF_URL, RTMW3D_CACHE_DIR / "rtmw3d-l.onnx")
    providers = ["CUDAExecutionProvider", "CPUExecutionProvider"]
    available = set(ort.get_available_providers())
    providers = [p for p in providers if p in available] or ["CPUExecutionProvider"]
    sess = ort.InferenceSession(str(model_path), providers=providers)
    inp_name = sess.get_inputs()[0].name

    t, h, w, _ = frames.shape
    joints_out = np.zeros((t, len(JOINT_NAMES), 3), dtype=np.float64)
    conf_out = np.zeros((t, len(JOINT_NAMES)), dtype=np.float64)

    # Full-frame letterbox resize (384x288, ImageNet normalization) using numpy bilinear sampling.
    th, tw = 384, 288
    mean = np.array([123.675, 116.28, 103.53], dtype=np.float32)
    std = np.array([58.395, 57.12, 57.375], dtype=np.float32)
    ys = np.linspace(0, h - 1, th).astype(np.int32)
    xs = np.linspace(0, w - 1, tw).astype(np.int32)

    # COCO-WholeBody / RTMW3D 133-keypoint indices:
    # 5:LShoulder, 6:RShoulder, 7:LElbow, 8:RElbow, 9:LWrist, 10:RWrist,
    # 11:LHip, 12:RHip, 13:LKnee, 14:RKnee, 15:LAnkle, 16:RAnkle, 0:Nose
    for fi in range(t):
        img = frames[fi][ys][:, xs].astype(np.float32)
        blob = ((img - mean) / std).transpose(2, 0, 1)[None, ...]
        outputs = sess.run(None, {inp_name: blob})
        # SimCC RTMW3D returns (simcc_x, simcc_y, simcc_z); decode argmax coordinates.
        sx, sy, sz = outputs[0][0], outputs[1][0], outputs[2][0]
        kx = (np.argmax(sx, axis=-1) / max(sx.shape[-1] - 1, 1) - 0.5) * 2.0
        ky = -(np.argmax(sy, axis=-1) / max(sy.shape[-1] - 1, 1) - 0.5) * 2.0  # +Y up
        kz = (np.argmax(sz, axis=-1) / max(sz.shape[-1] - 1, 1) - 0.5) * 2.0
        kp = np.stack([kx, ky, kz], axis=-1)
        sc = np.minimum(np.max(sx, axis=-1), np.max(sy, axis=-1))

        # Map into canonical 17-joint skeleton (+X left, +Y up, +Z forward).
        l_hip, r_hip = kp[11], kp[12]
        l_sh, r_sh = kp[5], kp[6]
        hips = 0.5 * (l_hip + r_hip)
        chest = 0.5 * (l_sh + r_sh)
        spine = 0.5 * (hips + chest)
        neck = chest + 0.16 * (kp[0] - chest)
        head = kp[0]

        pts = np.stack([
            hips, spine, chest, neck, head,
            r_sh, kp[8], kp[10],
            l_sh, kp[7], kp[9],
            r_hip, kp[14], kp[16],
            l_hip, kp[13], kp[15],
        ], axis=0)
        # Convert to meters relative to hips (~1.0m torso-to-shoulder scale).
        pts -= hips
        scale = max(float(np.linalg.norm(chest - hips)), 1e-3)
        pts *= 0.44 / scale
        pts[:, 1] += 0.96

        c_hips = min(sc[11], sc[12])
        c_chest = min(sc[5], sc[6])
        confs = np.array([
            c_hips, 0.5 * (c_hips + c_chest), c_chest, 0.5 * (c_chest + sc[0]), sc[0],
            sc[6], sc[8], sc[10],
            sc[5], sc[7], sc[9],
            sc[12], sc[14], sc[16],
            sc[11], sc[13], sc[15],
        ], dtype=np.float64)
        joints_out[fi] = pts
        conf_out[fi] = confs

    return joints_out, conf_out


def _extract_mediapipe(frames: np.ndarray) -> Tuple[np.ndarray, np.ndarray]:
    """Optional Apache-2.0 MediaPipe Pose backend (if `mediapipe` is installed)."""
    import mediapipe as mp  # type: ignore

    pose = mp.solutions.pose.Pose(
        static_image_mode=False,
        model_complexity=2,
        enable_segmentation=False,
        min_detection_confidence=0.4,
        min_tracking_confidence=0.4,
    )
    t = frames.shape[0]
    joints_out = np.zeros((t, len(JOINT_NAMES), 3), dtype=np.float64)
    conf_out = np.zeros((t, len(JOINT_NAMES)), dtype=np.float64)
    try:
        for fi in range(t):
            res = pose.process(frames[fi])
            if not res.pose_world_landmarks:
                continue
            lm = res.pose_world_landmarks.landmark
            def v(i: int) -> np.ndarray:
                # MediaPipe world: +Y down, +Z away -> convert to +Y up, +Z forward.
                return np.array([-lm[i].x, -lm[i].y, -lm[i].z], dtype=np.float64)
            def c(i: int) -> float:
                return float(getattr(lm[i], "visibility", 1.0))
            l_hip, r_hip = v(23), v(24)
            l_sh, r_sh = v(11), v(12)
            hips = 0.5 * (l_hip + r_hip)
            chest = 0.5 * (l_sh + r_sh)
            spine = 0.5 * (hips + chest)
            nose = v(0)
            neck = chest + 0.35 * (nose - chest)
            joints_out[fi] = np.stack([
                hips, spine, chest, neck, nose,
                r_sh, v(14), v(16),
                l_sh, v(13), v(15),
                r_hip, v(26), v(28),
                l_hip, v(25), v(27),
            ], axis=0)
            joints_out[fi] -= hips
            joints_out[fi, :, 1] += 0.96
            conf_out[fi] = np.array([
                min(c(23), c(24)), 0.5 * (min(c(23), c(24)) + min(c(11), c(12))),
                min(c(11), c(12)), 0.5 * (min(c(11), c(12)) + c(0)), c(0),
                c(12), c(14), c(16),
                c(11), c(13), c(15),
                c(24), c(26), c(28),
                c(23), c(25), c(27),
            ], dtype=np.float64)
    finally:
        pose.close()
    return joints_out, conf_out


def process_video(video_path: Path, out_dir: Path, fps: float, backend: str, max_seconds: float) -> Path:
    frames, w, h = decode_video_rgb(video_path, fps=fps, max_seconds=max_seconds)
    print(f"Decoded {frames.shape[0]} frames ({w}x{h} @ {fps} fps) from {video_path.name}")
    if backend == "mediapipe":
        raw_xyz, conf = _extract_mediapipe(frames)
    else:
        raw_xyz, conf = _extract_rtmw3d(frames)
    smooth_xyz = clean_and_smooth_joints(raw_xyz, conf)
    out_path = out_dir / f"{video_path.stem}_video.bvh"
    joints_to_bvh(smooth_xyz, fps=fps, out_path=out_path)
    print(f"Exported clean BVH -> {out_path}")
    return out_path


def run_self_test() -> int:
    """Offline deterministic test: synthetic talking motion -> smooth -> BVH export -> sanity check."""
    fps = 30.0
    n_frames = 90
    t = np.arange(n_frames, dtype=np.float64) / fps
    # Build global rest positions from REST_OFFSETS.
    rest_world = np.zeros((len(JOINT_NAMES), 3), dtype=np.float64)
    for ji in range(len(JOINT_NAMES)):
        pi = PARENTS[ji]
        rest_world[ji] = REST_OFFSETS[ji] if pi < 0 else rest_world[pi] + REST_OFFSETS[ji]

    joints = np.repeat(rest_world[None, :, :], n_frames, axis=0)
    # Natural relaxed talking arms forward/bent with mild synthetic jitter.
    rng = np.random.default_rng(2026)
    for fi, sec in enumerate(t):
        wave = math.sin(sec * 2.2)
        sway = math.sin(sec * 1.1)
        # Right arm down & gently bent forward
        joints[fi, 5] = joints[fi, 2] + np.array([-0.18, 0.08, 0.00])
        joints[fi, 6] = joints[fi, 5] + np.array([-0.06, -0.25, 0.11])
        joints[fi, 7] = joints[fi, 6] + np.array([0.04, -0.05 + 0.07 * wave, 0.23])
        # Left arm down & gently swaying
        joints[fi, 8] = joints[fi, 2] + np.array([0.18, 0.08, 0.00])
        joints[fi, 9] = joints[fi, 8] + np.array([0.05, -0.26, 0.08])
        joints[fi, 10] = joints[fi, 9] + np.array([-0.03, -0.07 + 0.04 * sway, 0.22])
        # Slight torso breathing & head nod
        joints[fi, 4, 2] += 0.025 * wave
    noisy = joints + rng.normal(0.0, 0.012, size=joints.shape)
    conf = np.full((n_frames, len(JOINT_NAMES)), 0.95, dtype=np.float64)
    # Inject a simulated occluded frame and outlier spike.
    noisy[25, 7, :] += np.array([0.8, -0.9, 0.7])
    conf[25, 7] = 0.05

    cleaned = clean_and_smooth_joints(noisy, conf)
    assert np.all(np.isfinite(cleaned)), "cleaned joints contain NaN/Inf"
    # Verify outlier spike was cleanly eliminated.
    spike_err = np.linalg.norm(cleaned[25, 7] - joints[25, 7])
    assert spike_err < 0.08, f"outlier spike survived smoothing: err={spike_err:.3f}"

    with tempfile.TemporaryDirectory() as tmp:
        out_bvh = Path(tmp) / "selftest_talk.bvh"
        joints_to_bvh(cleaned, fps=fps, out_path=out_bvh)
        text = out_bvh.read_text(encoding="utf-8")
        assert text.startswith("HIERARCHY\n"), "missing HIERARCHY header"
        assert "MOTION\n" in text, "missing MOTION block"
        assert f"Frames: {n_frames}" in text, "wrong frame count"
        motion_lines = [ln for ln in text.split("MOTION\n", 1)[1].splitlines()[2:] if ln.strip()]
        assert len(motion_lines) == n_frames, f"expected {n_frames} rows, got {len(motion_lines)}"
        expected_cols = 3 + len(JOINT_NAMES) * 3
        assert len(motion_lines[0].split()) == expected_cols, "channel column count mismatch"
        assert np.all(np.isfinite(np.fromstring(motion_lines[0], sep=" "))), "non-finite BVH values"

    print(f"video_to_bvh self-test: OK ({n_frames} frames, {len(JOINT_NAMES)} joints, spike_err={spike_err:.4f} m)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="GPL-3.0/Apache-2.0 Video-to-BVH motion extractor")
    parser.add_argument("--input", type=Path, help="Input video file or directory of videos")
    parser.add_argument("--out-dir", type=Path, default=Path("assets/mocap/video"))
    parser.add_argument("--fps", type=float, default=30.0)
    parser.add_argument("--backend", choices=["rtmw3d", "mediapipe"], default="rtmw3d")
    parser.add_argument("--max-seconds", type=float, default=30.0)
    parser.add_argument("--self-test", action="store_true", help="Run offline deterministic pipeline check")
    args = parser.parse_args()

    if args.self_test:
        return run_self_test()

    if args.input is None:
        parser.error("--input is required unless --self-test is passed")

    if args.input.is_dir():
        exts = {".mp4", ".mov", ".mkv", ".webm", ".avi"}
        videos = sorted(p for p in args.input.iterdir() if p.suffix.lower() in exts)
        if not videos:
            print(f"No video files found in {args.input}", file=sys.stderr)
            return 1
        for vid in videos:
            process_video(vid, args.out_dir, args.fps, args.backend, args.max_seconds)
    else:
        process_video(args.input, args.out_dir, args.fps, args.backend, args.max_seconds)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
