//! From frames to samples. Nothing here looks ahead, so the first tenth of
//! a second can be played while the rest is still being worked out.

use crate::flow::FRAME;
use crate::layers::{Block, Edge, Room, conv};
use crate::math::{After, Dense};
use crate::pool::Pool;
use crate::weights::Weights;
use std::io::Result;

const SIZE: usize = 512;
const BANDS: usize = 24;
/// Rows in each frame.
const ROWS: usize = FRAME / BANDS;
/// Samples made from each row.
const HOP: usize = 512;
const START: usize = 7;
const HEAD: usize = 3;

pub struct Vocoder {
    scale: f32,
    mean: Vec<f32>,
    spread: Vec<f32>,
    start: Dense,
    blocks: Vec<Block>,
    level: Vec<(f32, f32)>,
    head: Dense,
    bend: f32,
    end: Dense,
}

/// The last rows that went into each layer.
#[derive(Default)]
pub struct Past(Vec<Vec<f32>>);

impl Past {
    /// Puts `memory` earlier rows in front of `x`, repeating the very first
    /// row at the start, and keeps the last rows for the next time.
    fn join(&mut self, layer: usize, x: &[f32], size: usize, memory: usize) -> Vec<f32> {
        if self.0.len() <= layer {
            self.0.push(x[..size].repeat(memory));
        }
        let mut whole = std::mem::take(&mut self.0[layer]);
        whole.extend(x);
        self.0[layer] = whole[whole.len() - memory * size..].to_vec();
        whole
    }
}

/// Lays every `kernel` neighbouring rows end to end.
fn windows(x: &[f32], size: usize, kernel: usize) -> Vec<f32> {
    let rows = x.len() / size + 1 - kernel;
    (0..rows)
        .flat_map(|row| &x[row * size..][..kernel * size])
        .copied()
        .collect()
}

impl Vocoder {
    pub fn new(w: &Weights) -> Result<Self> {
        let name = "tts.ae.decoder";
        let wide = |weight: &[f32], inputs: usize, outputs, kernel: usize, bias| {
            Dense::new(
                inputs * kernel,
                outputs,
                |i, o| weight[(o * inputs + i % inputs) * kernel + i / inputs],
                Some(bias),
            )
        };
        let norm = |of: &str| w.get(&format!("{name}.final_norm.norm.{of}"), SIZE);
        let (scale, shift) = (norm("weight")?, norm("bias")?);
        let (mean, spread) = (norm("running_mean")?, norm("running_var")?);
        Ok(Self {
            scale: w.get("tts.ttl.normalizer.scale", 1)?[0],
            mean: w.get("tts.ae.latent_mean", BANDS)?,
            spread: w.get("tts.ae.latent_std", BANDS)?,
            start: wide(
                &w.used_by("/decoder/embed/net/Conv", BANDS * SIZE * START)?,
                BANDS,
                SIZE,
                START,
                w.get("onnx::Conv_1442", SIZE)?,
            ),
            blocks: [1, 2, 4, 1, 2, 4, 1, 1, 1, 1]
                .iter()
                .enumerate()
                .map(|(n, &d)| {
                    Block::new(w, &format!("{name}.convnext.{n}"), "dwconv.net", SIZE, 7, d)
                })
                .collect::<Result<_>>()?,
            level: (0..SIZE)
                .map(|n| {
                    let by = scale[n] / (spread[n] + 1e-5).sqrt();
                    (by, shift[n] - mean[n] * by)
                })
                .collect(),
            head: wide(
                &w.get(
                    &format!("{name}.head.layer1.net.weight"),
                    SIZE * SIZE * 4 * HEAD,
                )?,
                SIZE,
                SIZE * 4,
                HEAD,
                w.get(&format!("{name}.head.layer1.net.bias"), SIZE * 4)?,
            ),
            bend: w.used_by("/decoder/head/act/PRelu", 1)?[0],
            end: conv(
                w,
                &format!("{name}.head.layer2"),
                SIZE * 4,
                HOP,
                false,
                None,
            )?,
        })
    }

    /// Adds the sound of `frames`, which follow the ones in `past`.
    pub fn speak(
        &self,
        pool: &mut Pool,
        frames: &[f32],
        past: &mut Past,
        room: &mut Room,
        out: &mut Vec<f32>,
    ) {
        if frames.is_empty() {
            return;
        }
        let mut bands = Vec::with_capacity(frames.len());
        for frame in frames.chunks_exact(FRAME) {
            for row in 0..ROWS {
                for band in 0..BANDS {
                    let x = frame[band * ROWS + row] / self.scale;
                    bands.push(x * self.spread[band] + self.mean[band]);
                }
            }
        }
        let rows = bands.len() / BANDS;
        let bands = windows(&past.join(0, &bands, BANDS, START - 1), BANDS, START);
        let mut x = vec![0.0; rows * SIZE];
        self.start
            .apply(pool, &bands, &mut x, false, After::Nothing);
        for (n, block) in self.blocks.iter().enumerate() {
            let memory = block.memory();
            let mut whole = past.join(n + 1, &x, SIZE, memory);
            block.apply(pool, &mut whole, Edge::After(memory), room);
            x.copy_from_slice(&whole[memory * SIZE..]);
        }
        for row in x.chunks_exact_mut(SIZE) {
            for (x, (by, shift)) in row.iter_mut().zip(&self.level) {
                *x = *x * by + shift;
            }
        }
        let x = windows(
            &past.join(self.blocks.len() + 1, &x, SIZE, HEAD - 1),
            SIZE,
            HEAD,
        );
        let mut wide = vec![0.0; rows * SIZE * 4];
        self.head.apply(pool, &x, &mut wide, false, After::Nothing);
        for x in &mut wide {
            if *x < 0.0 {
                *x *= self.bend;
            }
        }
        let start = out.len();
        out.resize(start + rows * HOP, 0.0);
        self.end
            .apply(pool, &wide, &mut out[start..], false, After::Nothing);
    }
}
