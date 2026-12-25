//! From letters to what the voice should say, and how long it takes.

use crate::layers::{Memory, Norm, Room, TextReader, conv, dot, linear};
use crate::math::{After, Dense, add, each_row};
use crate::pool::Pool;
use crate::weights::Weights;
use std::io::Result;

/// Rows of a voice's style, and the numbers in each.
pub const STYLE: (usize, usize) = (50, 256);
/// The same for the part of a voice that sets its pace.
pub const TEMPO: (usize, usize) = (8, 16);
/// Numbers for each letter once it has been read.
pub const TEXT: usize = 256;

/// Tells how many seconds a voice needs for a text.
pub struct Timer {
    reader: TextReader,
    start: Vec<f32>,
    out: Dense,
    /// Two plain layers: inputs, weights by output, and shifts.
    hidden: (Vec<f32>, Vec<f32>),
    bend: f32,
    last: (Vec<f32>, f32),
}

impl Timer {
    const SIZE: usize = 64;
    const HIDDEN: usize = 128;

    pub fn new(w: &Weights) -> Result<Self> {
        let name = "tts.dp.sentence_encoder";
        let inputs = Self::SIZE + TEMPO.0 * TEMPO.1;
        let layer = |n, inputs, outputs| -> Result<_> {
            let name = format!("tts.dp.predictor.layers.{n}");
            Ok((
                w.get(&format!("{name}.weight"), inputs * outputs)?,
                w.get(&format!("{name}.bias"), outputs)?,
            ))
        };
        let last = layer(1, Self::HIDDEN, 1)?;
        Ok(Self {
            reader: TextReader::new(w, name, Self::SIZE, 2, 2, [1; 6])?,
            start: w.get(&format!("{name}.sentence_token"), Self::SIZE)?,
            out: conv(
                w,
                &format!("{name}.proj_out.net"),
                Self::SIZE,
                Self::SIZE,
                false,
                None,
            )?,
            hidden: layer(0, inputs, Self::HIDDEN)?,
            bend: w.get("tts.dp.predictor.activation.weight", 1)?[0],
            last: (last.0, last.1[0]),
        })
    }

    pub fn seconds(&self, pool: &mut Pool, ids: &[u16], tempo: &[f32], room: &mut Room) -> f32 {
        let read = self.reader.read(pool, ids, &self.start, room);
        let mut whole = vec![0.0; Self::SIZE];
        self.out
            .apply(pool, &read[..Self::SIZE], &mut whole, false, After::Nothing);
        whole.extend(tempo);
        let hidden: Vec<f32> = self
            .hidden
            .0
            .chunks_exact(whole.len())
            .zip(&self.hidden.1)
            .map(|(weights, shift)| dot(weights, &whole) + shift)
            .map(|x| if x < 0.0 { x * self.bend } else { x })
            .collect();
        (dot(&self.last.0, &hidden) + self.last.1).exp()
    }
}

/// Reads the text the way one voice would say it.
pub struct Reader {
    reader: TextReader,
    looks: [Look; 2],
    norm: Norm,
}

/// A look at the voice's style with two heads.
pub struct Look {
    query: Dense,
    keys: Vec<f32>,
    value: Dense,
    out: Dense,
}

impl Look {
    /// `size` features go in and come out.
    pub fn new(
        w: &Weights,
        node: &str,
        name: &str,
        style_keys: &[f32],
        size: usize,
        pool: &mut Pool,
    ) -> Result<Self> {
        let part = |of: &str, inputs, outputs| {
            linear(
                w,
                &format!("{node}/{of}"),
                &format!("{name}.{of}"),
                inputs,
                outputs,
            )
        };
        let key = part("W_key", STYLE.1, STYLE.1)?;
        let mut keys = vec![0.0; style_keys.len()];
        key.apply(pool, style_keys, &mut keys, false, After::Nothing);
        keys.iter_mut().for_each(|x| *x = x.tanh());
        Ok(Self {
            query: part("W_query", size, STYLE.1)?,
            keys,
            value: part("W_value", STYLE.1, STYLE.1)?,
            out: part("out_fc", STYLE.1, size)?,
        })
    }

    pub fn remember(&self, pool: &mut Pool, style: &[f32]) -> Memory {
        let mut values = vec![0.0; style.len()];
        self.value
            .apply(pool, style, &mut values, false, After::Nothing);
        Memory::new(&self.keys, values, STYLE.0)
    }

    /// Adds what is found in the style to `out`, which may be `x` itself.
    pub fn apply(&self, pool: &mut Pool, x: &[f32], style: &Memory, out: &mut [f32]) {
        let rows = x.len() / self.query.inputs;
        let mut query = vec![0.0; rows * STYLE.1];
        self.query.apply(pool, x, &mut query, false, After::Nothing);
        let mut found = vec![0.0; rows * STYLE.1];
        each_row(pool, &mut found, STYLE.1, 8, &|row, out| {
            style.look(&query[row * STYLE.1..][..STYLE.1], 2, 1.0 / 16.0, out, None);
        });
        self.out.apply(pool, &found, out, true, After::Nothing);
    }
}

impl Reader {
    pub fn new(w: &Weights, pool: &mut Pool) -> Result<Self> {
        let keys = w.get(
            "tts.ttl.style_encoder.style_token_layer.style_key",
            STYLE.0 * STYLE.1,
        )?;
        let name = "tts.ttl.speech_prompted_text_encoder";
        let mut look = |n: usize| {
            Look::new(
                w,
                &format!("/speech_prompted_text_encoder/attention{n}"),
                &format!("{name}.attention{n}"),
                &keys,
                TEXT,
                pool,
            )
        };
        Ok(Self {
            reader: TextReader::new(w, "tts.ttl.text_encoder", TEXT, 4, 4, [1, 1, 2, 2, 4, 4])?,
            looks: [look(1)?, look(2)?],
            norm: Norm::new(w, &format!("{name}.norm"), TEXT)?,
        })
    }

    /// A row of `TEXT` numbers for each letter.
    pub fn read(&self, pool: &mut Pool, ids: &[u16], style: &[f32], room: &mut Room) -> Vec<f32> {
        let plain = self.reader.read(pool, ids, &[], room);
        let [one, two] = &self.looks;
        let mut first = plain.clone();
        let memory = one.remember(pool, style);
        one.apply(pool, &plain, &memory, &mut first);
        let mut out = plain;
        let memory = two.remember(pool, style);
        two.apply(pool, &first, &memory, &mut out);
        self.norm.apply(&mut out);
        out
    }
}

/// Adds the row `x` to every row of `to`.
pub fn add_to_all(to: &mut [f32], x: &[f32]) {
    for row in to.chunks_exact_mut(x.len()) {
        add(row, x, 1.0);
    }
}
