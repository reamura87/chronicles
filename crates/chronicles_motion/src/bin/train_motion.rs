//! Offline CLI to record the procedural dataset (all 59 `Act`s, transitions,
//! and speech prosody), combine it with GPL-3.0-compatible real human BVH MoCap
//! clips (`cmu`, `100style`, `video`, etc.), train the contraction-stable
//! Conditional MoE Motion VAE (v3), verify 10-second rollout interior stability
//! and smoothness, and benchmark runtime latency.
//!
//! Usage:
//!   cargo run --release -p chronicles_motion --bin train_motion
//!   cargo run --release -p chronicles_motion --bin train_motion -- --mocap assets/mocap --epochs 30 --out assets/neural_motion.bin

use chronicles_motion::bvh::load_mocap_dir;
use chronicles_motion::corpus::{CorpusConfig, load_corpus, record_procedural_corpus, save_corpus};
use chronicles_motion::neural::{LATENT_DIM, NeuralMotion};
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let mut corpus_path = PathBuf::from("saves/motion_corpus.bin");
    let mut mocap_dir = PathBuf::from("assets/mocap");
    let mut out_path = PathBuf::from("assets/neural_motion.bin");
    let mut epochs: usize = 30;
    let mut samples_per_act: usize = 48;
    let mut bench_only = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--corpus" => {
                if let Some(v) = args.next() {
                    corpus_path = PathBuf::from(v);
                }
            }
            "--mocap" => {
                if let Some(v) = args.next() {
                    mocap_dir = PathBuf::from(v);
                }
            }
            "--out" => {
                if let Some(v) = args.next() {
                    out_path = PathBuf::from(v);
                }
            }
            "--epochs" => {
                if let Some(v) = args.next().and_then(|s| s.parse().ok()) {
                    epochs = v;
                }
            }
            "--samples-per-act" => {
                if let Some(v) = args.next().and_then(|s| s.parse().ok()) {
                    samples_per_act = v;
                }
            }
            "--bench-only" => {
                bench_only = true;
            }
            _ => {}
        }
    }

    let (samples, model) = if bench_only {
        let samples = load_corpus(&corpus_path).expect("load motion corpus");
        let model = NeuralMotion::load(&out_path).expect("load neural model");
        println!(
            "Bench-only mode: loaded {} samples from {} and model from {}",
            samples.len(),
            corpus_path.display(),
            out_path.display()
        );
        (samples, model)
    } else {
        let t0 = Instant::now();
        let mut samples = record_procedural_corpus(&CorpusConfig {
            samples_per_act,
            include_transitions: true,
            include_idle_speech: true,
            seed: 2026_0505,
        });
        let proc_count = samples.len();
        let proc_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t_mc = Instant::now();
        let mut total_mc_samples = 0_usize;
        let mut total_mc_files = 0_usize;
        let mut total_mc_raw = 0_usize;
        let mut total_mc_filtered = 0_usize;

        if mocap_dir.exists() {
            let mut subdirs: Vec<PathBuf> = std::fs::read_dir(&mocap_dir)
                .into_iter()
                .flatten()
                .filter_map(|e| e.ok().map(|x| x.path()))
                .filter(|p| p.is_dir())
                .collect();
            subdirs.sort();
            if subdirs.is_empty() {
                subdirs.push(mocap_dir.clone());
            }
            for sub in subdirs {
                let label = sub
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("mocap");
                let Ok((sub_samples, st)) = load_mocap_dir(&sub) else {
                    continue;
                };
                if st.files > 0 {
                    println!(
                        "  mocap/{label}: {} files | {} raw frames | {} filtered | {} samples",
                        st.files, st.raw_frames, st.filtered_frames, st.samples
                    );
                    total_mc_files += st.files;
                    total_mc_raw += st.raw_frames;
                    total_mc_filtered += st.filtered_frames;
                    total_mc_samples += st.samples;
                    samples.extend(sub_samples);
                }
            }
        }
        let mc_ms = t_mc.elapsed().as_secs_f64() * 1000.0;

        save_corpus(&corpus_path, &samples).expect("save motion corpus");
        println!(
            "Recorded {} procedural ({:.1} ms) + {} real human BVH mocap ({} files, {} raw frames, {} filtered, {:.1} ms) = {} total -> {}",
            proc_count,
            proc_ms,
            total_mc_samples,
            total_mc_files,
            total_mc_raw,
            total_mc_filtered,
            mc_ms,
            samples.len(),
            corpus_path.display()
        );

        let t1 = Instant::now();
        let (model, stats) = NeuralMotion::train(&samples, epochs, 2026);
        let train_s = t1.elapsed().as_secs_f64();
        println!(
            "Trained contraction-stable MoE Motion VAE v3 ({} epochs) in {:.2} s | loss {:.5} -> {:.5}",
            stats.epochs, train_s, stats.initial_loss, stats.final_loss
        );
        (samples, model)
    };

    // 10-second autoregressive rollout stability, interiority & smoothness check (300 steps @ 30 Hz).
    // Advance DeepPhase oscillators just like runtime `NeuralStepper`.
    let mut pose = samples[0].prev_pose;
    let base_cond = samples[0].cond;
    let mut max_abs = 0.0_f32;
    let mut min_fwd = f32::INFINITY;
    let mut max_elbow = f32::NEG_INFINITY;
    let mut sum_fwd = 0.0_f64;
    let mut sum_elbow = 0.0_f64;
    let mut sum_shift_x = 0.0_f64;
    let mut max_arm_step = 0.0_f32;
    let mut sum_arm_step = 0.0_f64;
    let mut peg_count = 0_usize;
    let mut p0 = 0.0_f32;
    let mut p1 = 0.0_f32;
    let dt = 1.0_f32 / 30.0_f32;

    for step in 0..300 {
        p0 = (p0 + dt * std::f32::consts::TAU * 0.42) % std::f32::consts::TAU;
        p1 = (p1 + dt * std::f32::consts::TAU * 0.95) % std::f32::consts::TAU;
        let mut cond = base_cond;
        cond[20] = p0.sin();
        cond[21] = p0.cos();
        cond[22] = p1.sin();
        cond[23] = p1.cos();

        let mut z = [0.0_f32; LATENT_DIM];
        for (i, zi) in z.iter_mut().enumerate() {
            *zi = ((step as f32 * 0.11 + i as f32).sin()) * 0.35;
        }
        let prev = pose;
        pose = model.forward(&pose, &cond, &z);
        for &v in &pose {
            assert!(v.is_finite(), "non-finite rollout value at step {step}");
            max_abs = max_abs.max(v.abs());
        }
        if pose[0].abs() >= 0.099 {
            peg_count += 1;
        }
        sum_shift_x += f64::from(pose[0]);
        for side in 0..2 {
            let off = 22 + side * 7;
            min_fwd = min_fwd.min(pose[off]);
            max_elbow = max_elbow.max(pose[off + 3]);
            sum_fwd += f64::from(pose[off]);
            sum_elbow += f64::from(pose[off + 3]);
            assert!((-0.021..=0.841).contains(&pose[off]), "arm forward out of bounds: {}", pose[off]);
            assert!((0.069..=0.581).contains(&pose[off + 1]), "arm out out of bounds: {}", pose[off + 1]);
            assert!((0.239..=1.481).contains(&pose[off + 3]), "elbow out of bounds: {}", pose[off + 3]);
            for k in 0..7 {
                let d = (pose[off + k] - prev[off + k]).abs();
                max_arm_step = max_arm_step.max(d);
                sum_arm_step += f64::from(d);
            }
        }
    }
    let avg_fwd = sum_fwd / 600.0;
    let avg_elbow = sum_elbow / 600.0;
    let avg_shift_x = sum_shift_x / 300.0;
    let mean_arm_vel = sum_arm_step / (300.0 * 14.0);
    println!(
        "10s rollout check: OK | max |val|={max_abs:.3} | shift.x avg={avg_shift_x:.4} (pegged {peg_count}/300) | arm fwd min={min_fwd:.3} avg={avg_fwd:.3} | elbow avg={avg_elbow:.3} max={max_elbow:.3} | max_arm_step={max_arm_step:.4} | mean_arm_vel={mean_arm_vel:.5}"
    );

    assert!(peg_count < 30, "shift.x pegged to boundary too often: {peg_count}/300");
    assert!(avg_fwd > 0.00 && avg_fwd < 0.80, "arm forward drifted to boundary: avg={avg_fwd:.3}");
    assert!(avg_elbow > 0.28 && avg_elbow < 1.42, "elbow drifted to boundary: avg={avg_elbow:.3}");
    assert!(max_arm_step <= 0.14, "arm step jitter too large: {max_arm_step:.4}");
    assert!(mean_arm_vel > 0.0005, "rollout appears frozen: mean_arm_vel={mean_arm_vel:.6}");

    // Inference latency benchmark (50 warmup + 1,000 timed steps with advancing phase).
    let z = [0.1_f32; LATENT_DIM];
    let mut sink = samples[0].prev_pose;
    let mut bp0 = 0.0_f32;
    let mut bp1 = 0.0_f32;
    for _ in 0..50 {
        bp0 = (bp0 + dt * std::f32::consts::TAU * 0.42) % std::f32::consts::TAU;
        bp1 = (bp1 + dt * std::f32::consts::TAU * 0.95) % std::f32::consts::TAU;
        let mut cond = base_cond;
        cond[20] = bp0.sin();
        cond[21] = bp0.cos();
        cond[22] = bp1.sin();
        cond[23] = bp1.cos();
        sink = model.forward(&sink, &cond, &z);
    }
    let t2 = Instant::now();
    for _ in 0..1000 {
        bp0 = (bp0 + dt * std::f32::consts::TAU * 0.42) % std::f32::consts::TAU;
        bp1 = (bp1 + dt * std::f32::consts::TAU * 0.95) % std::f32::consts::TAU;
        let mut cond = base_cond;
        cond[20] = bp0.sin();
        cond[21] = bp0.cos();
        cond[22] = bp1.sin();
        cond[23] = bp1.cos();
        sink = model.forward(&sink, &cond, &z);
    }
    let us_per_step = t2.elapsed().as_secs_f64() * 1e6 / 1000.0;
    println!("Inference benchmark: {:.1} us / step (sample[0]={:.4})", us_per_step, sink[0]);

    if !bench_only {
        model.save(&out_path).expect("save neural model");
        let bytes = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
        println!("Saved weights -> {} ({:.1} KB)", out_path.display(), bytes as f64 / 1024.0);
    }
}
