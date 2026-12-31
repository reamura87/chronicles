//! Horses and wheels, made once by `chronicles_horse` on a thread of its own
//! and then only played, up to twelve at a time.
use super::synth::RATE;
use chronicles_horse::voice::{self, Call, Floor};
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering::Relaxed},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sfx {
    Call(Call),
    Hoof(Floor),
}

const CALLS: [Call; 5] = [
    Call::Whinny,
    Call::Nicker,
    Call::Snort,
    Call::Blow,
    Call::Squeal,
];
const FLOORS: [Floor; 5] = [
    Floor::Turf,
    Floor::Earth,
    Floor::Stone,
    Floor::Wood,
    Floor::Water,
];
/// How many of each there are.
const SAME: [usize; 2] = [4, 6];

struct Clips {
    calls: Vec<Vec<f32>>,
    hoofs: Vec<Vec<f32>>,
    wheels: [Vec<f32>; 2],
}

static CLIPS: OnceLock<Clips> = OnceLock::new();

/// Makes them all, if nobody has yet.
pub(crate) fn prepare() {
    static BEGUN: AtomicBool = AtomicBool::new(false);
    if BEGUN.swap(true, Relaxed) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("horse sounds".into())
        .spawn(|| {
            let many = |n: usize| (0..n as u64).map(|i| 0x40F5 + i * 77);
            let _ = CLIPS.set(Clips {
                calls: CALLS
                    .iter()
                    .flat_map(|c| many(SAME[0]).map(|s| voice::call(*c, s)))
                    .collect(),
                hoofs: FLOORS
                    .iter()
                    .flat_map(|f| many(SAME[1]).map(|s| voice::hoof(*f, s)))
                    .collect(),
                wheels: [voice::wheels(false), voice::wheels(true)],
            });
        });
}

/// One sound as a number: which, how loud, from where and how high.
pub(crate) fn pack(sfx: Sfx, variant: u8, gain: f32, pan: f32, pitch: f32) -> u32 {
    let clip = match sfx {
        Sfx::Call(c) => {
            CALLS.iter().position(|x| *x == c).unwrap_or(0) * SAME[0] + variant as usize % SAME[0]
        }
        Sfx::Hoof(f) => {
            CALLS.len() * SAME[0]
                + FLOORS.iter().position(|x| *x == f).unwrap_or(0) * SAME[1]
                + variant as usize % SAME[1]
        }
    };
    let part = |x: f32, n: f32| (x.clamp(0., 1.) * n).round() as u32;
    1 << 31
        | (clip as u32 & 0x7F) << 24
        | part(gain, 255.) << 16
        | part(pan * 0.5 + 0.5, 255.) << 8
        | part((pitch - 0.8) / 0.4, 255.)
}

#[derive(Clone, Copy, Default)]
struct Voice {
    on: bool,
    clip: usize,
    at: f32,
    step: f32,
    sides: [f32; 2],
}

fn clip(c: &Clips, i: usize) -> &[f32] {
    let calls = c.calls.len();
    if i < calls {
        &c.calls[i]
    } else {
        c.hoofs.get(i - calls).map_or(&[], |v| v)
    }
}

#[derive(Default)]
pub(super) struct Bank {
    voices: [Voice; 12],
    next: usize,
    wheels: [f32; 2],
    wanted: [f32; 2],
    at: usize,
}

impl Bank {
    pub fn trigger_many(&mut self, all: [u32; 8], wheels: [f32; 2]) {
        self.wanted = wheels;
        for p in all {
            if p >> 31 == 0 {
                continue;
            }
            let part = |by: u32| (p >> by & 0xFF) as f32 / 255.;
            let (gain, pan) = (part(16), part(8) * 2. - 1.);
            let free = self.voices.iter().position(|v| !v.on).unwrap_or(self.next);
            self.next = (free + 1) % self.voices.len();
            self.voices[free] = Voice {
                on: true,
                clip: (p >> 24 & 0x7F) as usize,
                at: 0.,
                step: 0.8 + 0.4 * part(0),
                sides: [
                    gain * (1. - 0.75 * pan.max(0.)),
                    gain * (1. + 0.75 * pan.min(0.)),
                ],
            };
        }
    }

    pub fn sample(&mut self) -> [f32; 2] {
        let mut out = [0.; 2];
        let idle = self.wanted == [0.; 2] && self.wheels.iter().all(|w| *w < 1e-4);
        if idle && !self.voices.iter().any(|v| v.on) {
            return out;
        }
        let Some(clips) = CLIPS.get() else {
            return out;
        };
        for v in self.voices.iter_mut().filter(|v| v.on) {
            let c = clip(clips, v.clip);
            let i = v.at as usize;
            let (Some(a), Some(b)) = (c.get(i), c.get(i + 1)) else {
                v.on = false;
                continue;
            };
            let x = a + (b - a) * v.at.fract();
            v.at += v.step;
            out[0] += x * v.sides[0];
            out[1] += x * v.sides[1];
        }
        self.at = (self.at + 1) % (RATE as usize * 60);
        for (k, w) in clips.wheels.iter().enumerate() {
            self.wheels[k] += (self.wanted[k] - self.wheels[k]) * 0.0006;
            if self.wheels[k] > 1e-4 && !w.is_empty() {
                let x = w[self.at % w.len()] * self.wheels[k];
                // The other wheel is a little later.
                let y = w[(self.at + w.len() / 3) % w.len()] * self.wheels[k];
                out[0] += x;
                out[1] += y;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_heard_and_ends() {
        prepare();
        while CLIPS.get().is_none() {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let all = CALLS
            .map(Sfx::Call)
            .into_iter()
            .chain(FLOORS.map(Sfx::Hoof));
        for sfx in all {
            for variant in 0..6 {
                let mut bank = Bank::default();
                bank.trigger_many(
                    [pack(sfx, variant, 1., -0.5, 1.), 0, 0, 0, 0, 0, 0, 0],
                    [0.; 2],
                );
                let (mut left, mut right) = (0., 0.);
                for _ in 0..RATE * 4 {
                    let [l, r] = bank.sample();
                    assert!(l.abs() <= 1.2);
                    left += l * l;
                    right += r * r;
                }
                assert!(left > 0.5 && right < left, "{sfx:?} {left} {right}");
                assert_eq!(bank.sample(), [0.; 2]);
            }
        }
    }
}
