//! The network that turns noise into speech, a step at a time.
//!
//! Each step looks at the sound so far and says which way it should change
//! to sound more like the text in this voice. The same question is asked a
//! second time without text or voice; moving away from that answer keeps the
//! words clear.

use crate::layers::{Block, Edge, Memory, Norm, Room, conv, linear};
use crate::math::{After, Dense, each_row};
use crate::pool::Pool;
use crate::reading::{Look, STYLE, TEXT, add_to_all};
use crate::weights::Weights;
use std::io::Result;

/// Numbers in one frame of sound.
pub const FRAME: usize = 144;
const SIZE: usize = 512;
const HEADS: usize = 8;
/// How strongly to move towards the text, and away from the answer without.
const TOWARDS: f32 = 4.0;
/// The stage and the head that look at the very letter being spoken. Of all
/// of them this one comes closest to where people hear the letters: half of
/// them within 17 milliseconds, nine in ten within 46.
const FOLLOWS: (usize, usize) = (2, 5);

struct Stage {
    wide: Vec<Block>,
    time: Dense,
    before: Block,
    text: Text,
    text_norm: Norm,
    between: Block,
    style: Look,
    style_norm: Norm,
    /// What the style look finds without a voice.
    no_style: Memory,
}

struct Text {
    query: Dense,
    key: Dense,
    value: Dense,
    out: Dense,
    /// What the text look finds without a text: always the same.
    nothing: Vec<f32>,
}

pub struct Flow {
    start: Dense,
    pace: Vec<f32>,
    time: [Dense; 2],
    turns: Vec<f32>,
    stages: Vec<Stage>,
    last: Vec<Block>,
    end: Dense,
}

/// A text in a voice, prepared for every step.
pub struct Prompt {
    letters: usize,
    text: Vec<Memory>,
    style: Vec<Memory>,
}

impl Flow {
    pub fn new(w: &Weights, pool: &mut Pool) -> Result<Self> {
        let field = "vector_estimator.tts.ttl.vector_field";
        let mask = "vector_estimator.tts.ttl.uncond_masker";
        let style = STYLE.0 * STYLE.1;
        let keys = w.get("/vector_estimator/Expand_output_0", style)?;
        let no_text = w.get(&format!("{mask}.text_special_token"), TEXT)?;
        let no_keys = w.get(&format!("{mask}.style_key_special_token"), style)?;
        let no_values = w.get(&format!("{mask}.style_value_special_token"), style)?;
        let block = |name: String, dilation| Block::new(w, &name, "dwconv", SIZE, 5, dilation);
        let mut stages = Vec::new();
        for first in (0..24).step_by(6) {
            let main = |n: usize| format!("{field}.main_blocks.{}", first + n);
            let node =
                |n: usize| format!("/vector_estimator/vector_field/main_blocks.{}", first + n);
            let part = |of: &str, inputs, outputs| {
                linear(
                    w,
                    &format!("{}/attn/{of}", node(3)),
                    &format!("{}.attn.{of}", main(3)),
                    inputs,
                    outputs,
                )
            };
            let mut text = Text {
                query: part("W_query", SIZE, SIZE)?,
                key: part("W_key", TEXT, SIZE)?,
                value: part("W_value", TEXT, SIZE)?,
                out: part("out_fc", SIZE, SIZE)?,
                nothing: vec![0.0; SIZE],
            };
            let mut value = vec![0.0; SIZE];
            text.value
                .apply(pool, &no_text, &mut value, false, After::Nothing);
            text.out
                .apply(pool, &value, &mut text.nothing, false, After::Nothing);
            let (style_node, style_name) = (
                format!("{}/attention", node(5)),
                format!("{}.attention", main(5)),
            );
            let no_style = Look::new(w, &style_node, &style_name, &no_keys, SIZE, pool)?
                .remember(pool, &no_values);
            stages.push(Stage {
                wide: [1, 2, 4, 8]
                    .iter()
                    .enumerate()
                    .map(|(n, &d)| block(format!("{}.convnext.{n}", main(0)), d))
                    .collect::<Result<_>>()?,
                time: linear(
                    w,
                    &format!("{}/linear", node(1)),
                    &format!("{}.linear", main(1)),
                    64,
                    SIZE,
                )?,
                before: block(format!("{}.convnext.0", main(2)), 1)?,
                text,
                text_norm: Norm::new(w, &format!("{}.norm", main(3)), SIZE)?,
                between: block(format!("{}.convnext.0", main(4)), 1)?,
                style: Look::new(w, &style_node, &style_name, &keys, SIZE, pool)?,
                style_norm: Norm::new(w, &format!("{}.norm", main(5)), SIZE)?,
                no_style,
            });
        }
        let time = |n, inputs, outputs| {
            let name = format!("{field}.time_encoder.mlp.{n}.linear");
            conv(w, &name, inputs, outputs, true, None)
        };
        Ok(Self {
            start: conv(w, &format!("{field}.proj_in.net"), FRAME, SIZE, false, None)?,
            pace: w.get(
                "/vector_estimator/vector_field/time_encoder/sinusoidal/Constant_3_output_0",
                32,
            )?,
            time: [time(0, 64, 256)?, time(2, 256, 64)?],
            turns: w.get(&format!("{field}.main_blocks.3.attn.theta"), 32)?,
            stages,
            last: (0..4)
                .map(|n| block(format!("{field}.last_convnext.convnext.{n}"), 1))
                .collect::<Result<_>>()?,
            end: conv(
                w,
                &format!("{field}.proj_out.net"),
                SIZE,
                FRAME,
                false,
                None,
            )?,
        })
    }

    pub fn prepare(&self, pool: &mut Pool, text: &[f32], style: &[f32]) -> Prompt {
        let letters = text.len() / TEXT;
        let mut product = |dense: &Dense| {
            let mut out = vec![0.0; letters * SIZE];
            dense.apply(pool, text, &mut out, false, After::Nothing);
            out
        };
        let memories = self
            .stages
            .iter()
            .map(|stage| {
                let mut keys = product(&stage.text.key);
                self.turn(&mut keys);
                Memory::new(&keys, product(&stage.text.value), letters)
            })
            .collect();
        Prompt {
            letters,
            text: memories,
            style: self
                .stages
                .iter()
                .map(|stage| stage.style.remember(pool, style))
                .collect(),
        }
    }

    /// Turns each row by its place between the start and the end, so that
    /// looking for a letter at the same place is easiest.
    fn turn(&self, rows: &mut [f32]) {
        let count = rows.len() / SIZE;
        for (n, row) in rows.chunks_exact_mut(SIZE).enumerate() {
            let place = n as f32 / count as f32;
            let turns: Vec<_> = self.turns.iter().map(|t| (t * place).sin_cos()).collect();
            for head in row.chunks_exact_mut(SIZE / HEADS) {
                let (a, b) = head.split_at_mut(turns.len());
                for ((a, b), (sin, cos)) in a.iter_mut().zip(b).zip(&turns) {
                    (*a, *b) = (*a * cos - *b * sin, *a * sin + *b * cos);
                }
            }
        }
    }

    /// Which way `sound` should change at `time`, from 0 for noise to 1 for
    /// speech. To `seen` is added how much each frame looked at each letter.
    /// Asked only once, without `guide`, it takes half the work, and the words
    /// are less clear.
    #[allow(clippy::too_many_arguments)] // all of them differ from call to call
    pub fn step(
        &self,
        pool: &mut Pool,
        sound: &[f32],
        time: f32,
        guide: bool,
        prompt: &Prompt,
        room: &mut Room,
        seen: Option<&mut Vec<f32>>,
    ) -> Vec<f32> {
        let frames = sound.len() / FRAME;
        let half = frames * SIZE;
        let times = if guide { 2 } else { 1 };
        let mut x = vec![0.0; half * times];
        self.start
            .apply(pool, sound, &mut x[..half], false, After::Nothing);
        if guide {
            x.copy_within(..half, half);
        }
        let time = self.moment(pool, time);
        let edge = Edge::Repeat(frames);
        let mut looked = seen;
        if let Some(looked) = &mut looked {
            looked.resize(frames * prompt.letters, 0.0);
        }
        let mut query = vec![0.0; half];
        // Room for what was found, and for how much each letter was seen.
        let wide = SIZE + prompt.letters;
        let mut both = vec![0.0; frames * wide];
        let mut found = vec![0.0; half];
        for (n, stage) in self.stages.iter().enumerate() {
            for block in &stage.wide {
                block.apply(pool, &mut x, edge, room);
            }
            let mut shift = vec![0.0; SIZE];
            stage
                .time
                .apply(pool, &time, &mut shift, false, After::Nothing);
            add_to_all(&mut x, &shift);
            stage.before.apply(pool, &mut x, edge, room);

            let (said, unsaid) = x.split_at_mut(half);
            stage
                .text
                .query
                .apply(pool, said, &mut query, false, After::Nothing);
            self.turn(&mut query);
            each_row(pool, &mut both, wide, 4, &|row, out| {
                let (out, seen) = out.split_at_mut(SIZE);
                let query = &query[row * SIZE..][..SIZE];
                prompt.text[n].look(query, HEADS, 1.0 / 16.0, out, Some((FOLLOWS.1, seen)));
            });
            for (row, both) in both.chunks_exact(wide).enumerate() {
                found[row * SIZE..][..SIZE].copy_from_slice(&both[..SIZE]);
                if let Some(looked) = looked.as_mut().filter(|_| n == FOLLOWS.0) {
                    let to = &mut looked[row * prompt.letters..][..prompt.letters];
                    crate::math::add(to, &both[SIZE..], 1.0);
                }
            }
            stage
                .text
                .out
                .apply(pool, &found, said, true, After::Nothing);
            add_to_all(unsaid, &stage.text.nothing);
            stage.text_norm.apply(&mut x);
            stage.between.apply(pool, &mut x, edge, room);

            let plain = x.clone();
            let (said, unsaid) = x.split_at_mut(half);
            stage
                .style
                .apply(pool, &plain[..half], &prompt.style[n], said);
            if guide {
                stage
                    .style
                    .apply(pool, &plain[half..], &stage.no_style, unsaid);
            }
            stage.style_norm.apply(&mut x);
        }
        for block in &self.last {
            block.apply(pool, &mut x, edge, room);
        }
        let mut out = vec![0.0; frames * FRAME * times];
        self.end.apply(pool, &x, &mut out, false, After::Nothing);
        let (said, unsaid) = out.split_at_mut(frames * FRAME);
        for (said, unsaid) in said.iter_mut().zip(unsaid) {
            *said = TOWARDS * *said - (TOWARDS - 1.0) * *unsaid;
        }
        out.truncate(frames * FRAME);
        out
    }

    fn moment(&self, pool: &mut Pool, time: f32) -> Vec<f32> {
        let waves = self.pace.iter().map(|p| (time * 1000.0 * p).sin());
        let waves: Vec<f32> = waves
            .chain(self.pace.iter().map(|p| (time * 1000.0 * p).cos()))
            .collect();
        let mut wide = vec![0.0; 256];
        self.time[0].apply(pool, &waves, &mut wide, false, After::Nothing);
        for x in &mut wide {
            *x *= x.exp().ln_1p().tanh();
        }
        let mut out = vec![0.0; 64];
        self.time[1].apply(pool, &wide, &mut out, false, After::Nothing);
        out
    }
}
