//! The arithmetic: matrix products and the few functions between them.
//!
//! Everything is laid out as rows of frames (or letters) by columns of
//! features. Processors with AVX2 and FMA, which is nearly every PC since
//! 2013, get their own version of each loop; others run the plain one.

use crate::pool::Pool;
use std::ops::Range;

/// Columns worked out together: two AVX2 registers.
const WIDE: usize = 16;
/// Rows worked out together.
const TALL: usize = 6;
/// Inputs summed before moving on, so that a panel stays in the first cache.
const DEEP: usize = 512;

#[derive(Clone, Copy)]
#[repr(align(64))]
struct Lane([f32; WIDE]);

/// What happens to each number after the product.
#[derive(Clone, Copy, PartialEq)]
pub enum After {
    Nothing,
    Relu,
    Gelu,
}

/// A raw pointer that may be shared: every part writes its own columns.
#[derive(Clone, Copy)]
struct Out(*mut f32);
unsafe impl Send for Out {}
unsafe impl Sync for Out {}
impl Out {
    fn at(self, index: usize) -> *mut f32 {
        self.0.wrapping_add(index)
    }
}

pub fn fast() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

#[inline(always)]
fn mad<const F: bool>(a: f32, b: f32, c: f32) -> f32 {
    if F { a.mul_add(b, c) } else { a * b + c }
}

/// Writes a loop twice, once for AVX2 and FMA, and picks one when called.
macro_rules! tuned {
    ($(#[$note:meta])* $name:ident($($arg:ident: $kind:ty),*) $body:block) => {
        $(#[$note])*
        #[inline]
        pub fn $name($($arg: $kind),*) {
            #[inline(always)]
            fn either<const F: bool>($($arg: $kind),*) $body
            #[cfg(target_arch = "x86_64")]
            #[target_feature(enable = "avx2,fma")]
            fn quick($($arg: $kind),*) {
                either::<true>($($arg),*);
            }
            #[cfg(target_arch = "x86_64")]
            if fast() {
                // SAFETY: the processor was just seen to have both features.
                unsafe { quick($($arg),*) };
                return;
            }
            either::<false>($($arg),*);
        }
    };
}

#[inline(always)]
fn exp<const F: bool>(x: f32) -> f32 {
    let x = x.clamp(-87.0, 88.0);
    let n = mad::<F>(x, std::f32::consts::LOG2_E, 0.5).floor();
    let r = mad::<F>(n, 2.121_944_4e-4, mad::<F>(n, -0.693_359_4, x));
    let mut y = 1.987_569_1e-4;
    for c in [
        1.398_199_9e-3,
        8.333_452e-3,
        4.166_579_6e-2,
        0.166_666_65,
        0.5,
    ] {
        y = mad::<F>(y, r, c);
    }
    let y = mad::<F>(y, r * r, r) + 1.0;
    y * f32::from_bits(((n as i32 + 127) << 23) as u32)
}

/// The Gaussian error linear unit, by formula 7.1.26 of Abramowitz and Stegun.
#[inline(always)]
fn gelu<const F: bool>(x: f32) -> f32 {
    let z = x.abs() * std::f32::consts::FRAC_1_SQRT_2;
    let t = 1.0 / mad::<F>(z, 0.327_591_1, 1.0);
    let mut y = 1.061_405_4;
    for c in [-1.453_152, 1.421_413_7, -0.284_496_74, 0.254_829_6] {
        y = mad::<F>(y, t, c);
    }
    let erf = 1.0 - y * t * exp::<F>(-z * z);
    0.5 * (x + x.abs() * erf)
}

tuned! {
    /// Turns scores into shares that add up to one.
    softmax(x: &mut [f32]) {
        let top = x.iter().fold(f32::MIN, |a, &b| if a > b { a } else { b });
        for x in x.iter_mut() {
            *x = exp::<F>(*x - top);
        }
        let sum: f32 = x.iter().sum();
        for x in x.iter_mut() {
            *x /= sum;
        }
    }
}

tuned! {
    /// Adds `x` times `by` to `to`.
    add(to: &mut [f32], x: &[f32], by: f32) {
        for (to, &x) in to.iter_mut().zip(x) {
            *to = mad::<F>(x, by, *to);
        }
    }
}

tuned! {
    activate(x: &mut [f32], after: After) {
        match after {
            After::Nothing => {}
            After::Relu => x.iter_mut().for_each(|x| *x = x.max(0.0)),
            After::Gelu => x.iter_mut().for_each(|x| *x = gelu::<F>(*x)),
        }
    }
}

tuned! {
    /// Brings a row to mean zero and spread one, then scales and shifts it.
    level(row: &mut [f32], scale: &[f32], shift: &[f32]) {
        let mut sums = [[0.0_f32; 8]; 2];
        for eight in row.chunks_exact(8) {
            for (sum, &x) in sums[0].iter_mut().zip(eight) {
                *sum += x;
            }
        }
        let count = row.len() as f32;
        let mean = sums[0].iter().sum::<f32>() / count;
        for eight in row.chunks_exact(8) {
            for (sum, &x) in sums[1].iter_mut().zip(eight) {
                *sum = mad::<F>(x - mean, x - mean, *sum);
            }
        }
        let by = 1.0 / (sums[1].iter().sum::<f32>() / count + 1e-6).sqrt();
        for ((x, &scale), &shift) in row.iter_mut().zip(scale).zip(shift) {
            *x = mad::<F>((*x - mean) * by, scale, shift);
        }
    }
}

/// A matrix product with fixed weights, stored in the order it reads them.
pub struct Dense {
    pub inputs: usize,
    pub outputs: usize,
    lanes: Vec<Lane>,
    bias: Vec<f32>,
}

impl Dense {
    /// `weight(input, output)` gives each number.
    pub fn new(
        inputs: usize,
        outputs: usize,
        weight: impl Fn(usize, usize) -> f32,
        bias: Option<Vec<f32>>,
    ) -> Self {
        assert_eq!(outputs % WIDE, 0, "outputs come in sixteens");
        let mut lanes = Vec::with_capacity(inputs * outputs / WIDE);
        for panel in (0..outputs).step_by(WIDE) {
            for input in 0..inputs {
                lanes.push(Lane(std::array::from_fn(|n| weight(input, panel + n))));
            }
        }
        Self {
            inputs,
            outputs,
            lanes,
            bias: bias.unwrap_or_else(|| vec![0.0; outputs]),
        }
    }

    /// Puts the product of every row of `x` in `out`, or adds it to what is
    /// there already.
    pub fn apply(&self, pool: &mut Pool, x: &[f32], out: &mut [f32], onto: bool, after: After) {
        let rows = x.len() / self.inputs;
        assert_eq!(x.len(), rows * self.inputs);
        assert_eq!(out.len(), rows * self.outputs);
        let panels = self.outputs / WIDE;
        // About a hundred thousand products are worth a helper.
        let each = (100_000 / (rows * self.inputs * WIDE).max(1)).clamp(1, panels);
        let out = Out(out.as_mut_ptr());
        pool.run(panels.div_ceil(each), &|part| {
            for panel in part * each..panels.min((part + 1) * each) {
                // SAFETY: the sizes were checked above, and each panel is
                // worked out once, writing only its own columns.
                unsafe { self.panel(panel, x, rows, out, onto) };
                for row in 0..rows {
                    let start = out.at(row * self.outputs + panel * WIDE);
                    let row = unsafe { std::slice::from_raw_parts_mut(start, WIDE) };
                    let bias = &self.bias[panel * WIDE..][..WIDE];
                    for (x, bias) in row.iter_mut().zip(bias) {
                        *x += bias;
                    }
                    if after != After::Nothing {
                        activate(row, after);
                    }
                }
            }
        });
    }

    unsafe fn panel(&self, panel: usize, x: &[f32], rows: usize, out: Out, onto: bool) {
        let lanes = &self.lanes[panel * self.inputs..][..self.inputs];
        for start in (0..self.inputs).step_by(DEEP) {
            let lanes = &lanes[start..self.inputs.min(start + DEEP)];
            let keep = onto || start > 0;
            for row in (0..rows).step_by(TALL) {
                let from = x[row * self.inputs + start..].as_ptr();
                let to = out.at(row * self.outputs + panel * WIDE);
                let (i, o) = (self.inputs, self.outputs);
                // SAFETY: `rows` rows lie behind both pointers.
                unsafe {
                    match rows - row {
                        1 => tile::<1>(lanes, from, i, to, o, keep),
                        2 => tile::<2>(lanes, from, i, to, o, keep),
                        3 => tile::<3>(lanes, from, i, to, o, keep),
                        4 => tile::<4>(lanes, from, i, to, o, keep),
                        5 => tile::<5>(lanes, from, i, to, o, keep),
                        _ => tile::<TALL>(lanes, from, i, to, o, keep),
                    }
                }
            }
        }
    }
}

#[inline]
unsafe fn tile<const R: usize>(
    lanes: &[Lane],
    x: *const f32,
    x_step: usize,
    out: *mut f32,
    out_step: usize,
    keep: bool,
) {
    #[cfg(target_arch = "x86_64")]
    if fast() {
        // SAFETY: the processor was just seen to have both features.
        unsafe { tile_quick::<R>(lanes, x, x_step, out, out_step, keep) };
        return;
    }
    let mut sums = [[0.0_f32; WIDE]; R];
    for (n, lane) in lanes.iter().enumerate() {
        for (row, sums) in sums.iter_mut().enumerate() {
            let x = unsafe { *x.add(row * x_step + n) };
            for (sum, &w) in sums.iter_mut().zip(&lane.0) {
                *sum += x * w;
            }
        }
    }
    for (row, sums) in sums.iter().enumerate() {
        let out = unsafe { std::slice::from_raw_parts_mut(out.add(row * out_step), WIDE) };
        for (out, &sum) in out.iter_mut().zip(sums) {
            *out = if keep { *out + sum } else { sum };
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn tile_quick<const R: usize>(
    lanes: &[Lane],
    x: *const f32,
    x_step: usize,
    out: *mut f32,
    out_step: usize,
    keep: bool,
) {
    use std::arch::x86_64::*;
    unsafe {
        let mut sums = [[_mm256_setzero_ps(); 2]; R];
        for (n, lane) in lanes.iter().enumerate() {
            let low = _mm256_load_ps(lane.0.as_ptr());
            let high = _mm256_load_ps(lane.0.as_ptr().add(8));
            for (row, sums) in sums.iter_mut().enumerate() {
                let x = _mm256_broadcast_ss(&*x.add(row * x_step + n));
                sums[0] = _mm256_fmadd_ps(x, low, sums[0]);
                sums[1] = _mm256_fmadd_ps(x, high, sums[1]);
            }
        }
        for (row, sums) in sums.iter().enumerate() {
            for (half, &sum) in sums.iter().enumerate() {
                let out = out.add(row * out_step + half * 8);
                let sum = if keep {
                    _mm256_add_ps(sum, _mm256_loadu_ps(out))
                } else {
                    sum
                };
                _mm256_storeu_ps(out, sum);
            }
        }
    }
}

/// Runs `work` for every row of `out`, a few rows to each part.
pub fn each_row(
    pool: &mut Pool,
    out: &mut [f32],
    columns: usize,
    together: usize,
    work: &(dyn Fn(usize, &mut [f32]) + Sync),
) {
    let rows = out.len() / columns;
    let out = Out(out.as_mut_ptr());
    pool.run(rows.div_ceil(together), &|part| {
        let rows: Range<usize> = part * together..rows.min((part + 1) * together);
        for row in rows {
            // SAFETY: every row is visited once, and rows do not overlap.
            let slice = unsafe { std::slice::from_raw_parts_mut(out.at(row * columns), columns) };
            work(row, slice);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(count: usize) -> Vec<f32> {
        let mut state = 7_u32;
        (0..count)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 8) as f32 / 8_388_608.0 - 1.0
            })
            .collect()
    }

    #[test]
    fn products_match_the_schoolbook_for_every_height() {
        let mut pool = Pool::new(3);
        let (inputs, outputs) = (700, 48);
        let (weight, bias) = (noise(inputs * outputs), noise(outputs));
        let dense = Dense::new(
            inputs,
            outputs,
            |i, o| weight[i * outputs + o],
            Some(bias.clone()),
        );
        for rows in [1, 2, 5, 6, 7, 13] {
            let x = noise(rows * inputs);
            let mut out = vec![1.0; rows * outputs];
            dense.apply(&mut pool, &x, &mut out, true, After::Relu);
            for (n, &got) in out.iter().enumerate() {
                let (row, o) = (n / outputs, n % outputs);
                let sum: f32 = (0..inputs)
                    .map(|i| x[row * inputs + i] * weight[i * outputs + o])
                    .sum();
                let want = (1.0 + sum + bias[o]).max(0.0);
                assert!((got - want).abs() < 1e-3, "{got} {want}");
            }
        }
    }

    #[test]
    fn gelu_and_softmax_match_known_values() {
        let mut x = [-3.0, -1.0, 0.0, 0.5, 2.0, 9.0, -20.0];
        activate(&mut x, After::Gelu);
        let known = [
            -0.004_049_7,
            -0.158_655_3,
            0.0,
            0.345_731_2,
            1.954_499_7,
            9.0,
            0.0,
        ];
        for (got, want) in x.iter().zip(known) {
            assert!((got - want).abs() < 2e-6, "{got} {want}");
        }
        let mut x = [1.0, 2.0, 3.0, -400.0];
        softmax(&mut x);
        for (got, want) in x.iter().zip([0.090_030_6, 0.244_728_5, 0.665_240_9, 0.0]) {
            assert!((got - want).abs() < 1e-6, "{got} {want}");
        }
    }
}
