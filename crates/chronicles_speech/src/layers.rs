//! The building blocks that the four networks share.

use crate::math::{After, Dense, add, each_row, level, softmax};
use crate::pool::Pool;
use crate::weights::Weights;
use std::io::Result;

/// A product stored as a convolution of width one: outputs first.
pub fn conv(
    w: &Weights,
    name: &str,
    inputs: usize,
    outputs: usize,
    biased: bool,
    scale: Option<&[f32]>,
) -> Result<Dense> {
    let weight = w.get(&format!("{name}.weight"), inputs * outputs)?;
    let by = |o: usize| scale.map_or(1.0, |s| s[o]);
    let bias = if biased {
        let bias = w.get(&format!("{name}.bias"), outputs)?;
        Some(bias.iter().enumerate().map(|(o, b)| b * by(o)).collect())
    } else {
        None
    };
    Ok(Dense::new(
        inputs,
        outputs,
        |i, o| weight[o * inputs + i] * by(o),
        bias,
    ))
}

/// A product stored as a matrix, inputs first, under the name of its node.
pub fn linear(w: &Weights, node: &str, bias: &str, inputs: usize, outputs: usize) -> Result<Dense> {
    let weight = w.used_by(&format!("{node}/linear/MatMul"), inputs * outputs)?;
    let bias = w.get(&format!("{bias}.linear.bias"), outputs)?;
    Ok(Dense::new(
        inputs,
        outputs,
        |i, o| weight[i * outputs + o],
        Some(bias),
    ))
}

pub struct Norm {
    scale: Vec<f32>,
    shift: Vec<f32>,
}

impl Norm {
    pub fn new(w: &Weights, name: &str, size: usize) -> Result<Self> {
        Ok(Self {
            scale: w.get(&format!("{name}.norm.weight"), size)?,
            shift: w.get(&format!("{name}.norm.bias"), size)?,
        })
    }

    pub fn apply(&self, rows: &mut [f32]) {
        for row in rows.chunks_exact_mut(self.scale.len()) {
            level(row, &self.scale, &self.shift);
        }
    }
}

/// How a convolution over time treats what lies outside its rows.
#[derive(Clone, Copy)]
pub enum Edge {
    /// The rows are separate stretches of this many frames, and the first
    /// and last frame of each go on for ever.
    Repeat(usize),
    /// This many earlier rows come before the ones to work out.
    After(usize),
}

/// A ConvNeXt block: every feature is smoothed over time on its own, then
/// the features of each frame are mixed.
pub struct Block {
    size: usize,
    /// `kernel` rows of `size` weights.
    over_time: Vec<f32>,
    shift: Vec<f32>,
    norm: Norm,
    up: Dense,
    down: Dense,
    kernel: usize,
    dilation: usize,
}

impl Block {
    pub fn new(
        w: &Weights,
        name: &str,
        time: &str,
        size: usize,
        kernel: usize,
        dilation: usize,
    ) -> Result<Self> {
        let time = format!("{name}.{time}");
        let weight = w.get(&format!("{time}.weight"), size * kernel)?;
        let gamma = w.get(&format!("{name}.gamma"), size)?;
        Ok(Self {
            size,
            over_time: (0..kernel)
                .flat_map(|k| (0..size).map(move |c| (k, c)))
                .map(|(k, c)| weight[c * kernel + k])
                .collect(),
            shift: w.get(&format!("{time}.bias"), size)?,
            norm: Norm::new(w, &format!("{name}.norm"), size)?,
            up: conv(w, &format!("{name}.pwconv1"), size, size * 4, true, None)?,
            down: conv(
                w,
                &format!("{name}.pwconv2"),
                size * 4,
                size,
                true,
                Some(&gamma),
            )?,
            kernel,
            dilation,
        })
    }

    /// How many earlier rows the block needs when it runs forward in time.
    pub fn memory(&self) -> usize {
        (self.kernel - 1) * self.dilation
    }

    /// Changes `x` in place, except for earlier rows, which are only read.
    pub fn apply(&self, pool: &mut Pool, x: &mut [f32], edge: Edge, room: &mut Room) {
        let size = self.size;
        let first = match edge {
            Edge::Repeat(_) => 0,
            Edge::After(rows) => rows,
        };
        let rows = x.len() / size - first;
        let [thin, wide] = &mut room.0;
        thin.resize(rows * size, 0.0);
        wide.resize(rows * size * 4, 0.0);
        let from = &*x;
        each_row(pool, thin, size, 8, &|row, out| {
            out.copy_from_slice(&self.shift);
            for k in 0..self.kernel {
                let row = match edge {
                    Edge::After(first) => {
                        (row + first).saturating_sub((self.kernel - 1 - k) * self.dilation)
                    }
                    Edge::Repeat(length) => {
                        let start = row - row % length;
                        let at = (row % length + k * self.dilation) as isize
                            - (self.kernel / 2 * self.dilation) as isize;
                        start + at.clamp(0, length as isize - 1) as usize
                    }
                };
                weigh(
                    out,
                    &from[row * size..][..size],
                    &self.over_time[k * size..][..size],
                );
            }
            level(out, &self.norm.scale, &self.norm.shift);
        });
        self.up.apply(pool, thin, wide, false, After::Gelu);
        self.down
            .apply(pool, wide, &mut x[first * size..], true, After::Nothing);
    }
}

fn weigh(to: &mut [f32], x: &[f32], by: &[f32]) {
    for ((to, x), by) in to.iter_mut().zip(x).zip(by) {
        *to += x * by;
    }
}

/// Working memory that the blocks take turns to use.
#[derive(Default)]
pub struct Room([Vec<f32>; 2]);

/// What is looked up during attention: `heads` tables of `length` keys, each
/// turned on its side, and as many values.
pub struct Memory {
    pub length: usize,
    keys: Vec<f32>,
    values: Vec<f32>,
}

impl Memory {
    pub fn new(keys: &[f32], values: Vec<f32>, length: usize) -> Self {
        let size = keys.len() / length;
        let keys = (0..size)
            .flat_map(|d| (0..length).map(move |l| keys[l * size + d]))
            .collect();
        Self {
            length,
            keys,
            values,
        }
    }

    /// Looks `query` up with every head and puts what it finds in `out`.
    /// `seen` names a head, and is told how much it looked at each entry.
    pub fn look(
        &self,
        query: &[f32],
        heads: usize,
        by: f32,
        out: &mut [f32],
        mut seen: Option<(usize, &mut [f32])>,
    ) {
        let (length, size) = (self.length, query.len());
        let mut shares = [0.0; 512];
        let shares = &mut shares[..length];
        out.fill(0.0);
        for head in 0..heads {
            let range = head * size / heads..(head + 1) * size / heads;
            shares.fill(0.0);
            for d in range.clone() {
                add(shares, &self.keys[d * length..][..length], query[d] * by);
            }
            softmax(shares);
            for (l, &share) in shares.iter().enumerate() {
                add(
                    &mut out[range.clone()],
                    &self.values[l * size..][range.clone()],
                    share,
                );
            }
            if let Some((_, seen)) = seen.as_mut().filter(|(watched, _)| *watched == head) {
                seen.copy_from_slice(shares);
            }
        }
    }
}

/// The longest text one `Memory` can look over.
pub const LONGEST: usize = 512;

/// How far apart two letters may be for their distance to matter.
const NEAR: usize = 4;

/// One layer of the transformer that reads the letters.
struct Layer {
    query: Dense,
    key: Dense,
    value: Dense,
    out: Dense,
    near_keys: Vec<f32>,
    near_values: Vec<f32>,
    norms: [Norm; 2],
    up: Dense,
    down: Dense,
    heads: usize,
}

/// The networks' readers of letters: six blocks and a transformer.
pub struct TextReader {
    size: usize,
    letters: Vec<f32>,
    blocks: Vec<Block>,
    layers: Vec<Layer>,
}

/// How many characters the networks know.
const LETTERS: usize = 8322;

impl TextReader {
    pub fn new(
        w: &Weights,
        name: &str,
        size: usize,
        heads: usize,
        layers: usize,
        dilations: [usize; 6],
    ) -> Result<Self> {
        let near = (2 * NEAR + 1) * size / heads;
        Ok(Self {
            size,
            letters: w.get(
                &format!("{name}.text_embedder.char_embedder.weight"),
                LETTERS * size,
            )?,
            blocks: dilations
                .iter()
                .enumerate()
                .map(|(n, &d)| {
                    Block::new(
                        w,
                        &format!("{name}.convnext.convnext.{n}"),
                        "dwconv",
                        size,
                        5,
                        d,
                    )
                })
                .collect::<Result<_>>()?,
            layers: (0..layers)
                .map(|n| {
                    let part = |part: &str| format!("{name}.attn_encoder.{part}");
                    let attn = |of: &str| part(&format!("attn_layers.{n}.{of}"));
                    let ffn = |of: &str| part(&format!("ffn_layers.{n}.{of}"));
                    let same = |of: &str| conv(w, &attn(of), size, size, true, None);
                    Ok(Layer {
                        query: same("conv_q")?,
                        key: same("conv_k")?,
                        value: same("conv_v")?,
                        out: same("conv_o")?,
                        near_keys: w.get(&attn("emb_rel_k"), near)?,
                        near_values: w.get(&attn("emb_rel_v"), near)?,
                        norms: [
                            Norm::new(w, &part(&format!("norm_layers_1.{n}")), size)?,
                            Norm::new(w, &part(&format!("norm_layers_2.{n}")), size)?,
                        ],
                        up: conv(w, &ffn("conv_1"), size, size * 4, true, None)?,
                        down: conv(w, &ffn("conv_2"), size * 4, size, true, None)?,
                        heads,
                    })
                })
                .collect::<Result<_>>()?,
        })
    }

    /// Reads `ids`, after `first` if there is one: a row for each.
    pub fn read(&self, pool: &mut Pool, ids: &[u16], first: &[f32], room: &mut Room) -> Vec<f32> {
        let mut x = first.to_vec();
        for &id in ids {
            x.extend(&self.letters[usize::from(id) * self.size..][..self.size]);
        }
        let rows = x.len() / self.size;
        for block in &self.blocks {
            block.apply(pool, &mut x, Edge::Repeat(rows), room);
        }
        let plain = x.clone();
        for layer in &self.layers {
            layer.apply(pool, &mut x, rows);
        }
        add(&mut x, &plain, 1.0);
        x
    }
}

impl Layer {
    fn apply(&self, pool: &mut Pool, x: &mut [f32], rows: usize) {
        let size = x.len() / rows;
        let each = size / self.heads;
        let mut parts = [&self.query, &self.key, &self.value].map(|dense| {
            let mut out = vec![0.0; x.len()];
            dense.apply(pool, x, &mut out, false, After::Nothing);
            out
        });
        let by = 1.0 / (each as f32).sqrt();
        let [query, key, value] = &mut parts;
        let mut found = vec![0.0; x.len()];
        each_row(pool, &mut found, size, 4, &|row, out| {
            let mut shares = vec![0.0; rows];
            for head in 0..self.heads {
                let range = head * each..(head + 1) * each;
                let query = &query[row * size..][range.clone()];
                let nearby = row.saturating_sub(NEAR)..rows.min(row + NEAR + 1);
                let apart = |other: usize| (other + NEAR - row) * each;
                for (other, share) in shares.iter_mut().enumerate() {
                    *share = dot(query, &key[other * size..][range.clone()]);
                }
                for other in nearby.clone() {
                    shares[other] += dot(query, &self.near_keys[apart(other)..][..each]);
                }
                shares.iter_mut().for_each(|share| *share *= by);
                softmax(&mut shares);
                let out = &mut out[range.clone()];
                for (other, &share) in shares.iter().enumerate() {
                    add(out, &value[other * size..][range.clone()], share);
                }
                for other in nearby {
                    add(
                        out,
                        &self.near_values[apart(other)..][..each],
                        shares[other],
                    );
                }
            }
        });
        self.out.apply(pool, &found, x, true, After::Nothing);
        self.norms[0].apply(x);
        let mut wide = vec![0.0; x.len() * 4];
        self.up.apply(pool, x, &mut wide, false, After::Relu);
        self.down.apply(pool, &wide, x, true, After::Nothing);
        self.norms[1].apply(x);
    }
}

/// Eight sums at a time, which the compiler can turn into one register.
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut sums = [0.0_f32; 8];
    for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        for ((sum, a), b) in sums.iter_mut().zip(a).zip(b) {
            *sum += a * b;
        }
    }
    sums.iter().sum()
}
