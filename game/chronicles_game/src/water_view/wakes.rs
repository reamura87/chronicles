//! Render-scale flow around stones. Positions and radii come from the
//! streamed rock generator. Foam never changes the simulation water budget.
use super::*;

#[derive(Component)]
pub(crate) struct Obstacles(pub Vec<Stone>);

pub(crate) struct Stone {
    pub base: Vec3,
    pub axes: Vec3,
    pub phase: f32,
}

impl Stone {
    // Raise the bow, turn the surface normal sideways at the shoulders and
    // shed alternating ripples on the downstream side.
    pub(super) fn deflect(
        &self,
        p: &mut Vec3,
        n: &mut Vec3,
        c: &mut Vec3,
        flow: Vec2,
        time: f32,
        floor: f32,
    ) {
        let delta = p.xz() - self.base.xz();
        let dist = (delta / self.axes.xz()).length();
        let immersion = (p.y - self.base.y) / self.axes.y;
        if dist > 2.65 || !(-0.62..1.08).contains(&immersion) || p.y <= floor {
            return;
        }
        let radial = delta.normalize_or_zero();
        let dir = flow.normalize_or_zero();
        let facing = dir.dot(radial);
        let side = dir.perp_dot(radial);
        let upstream = (-facing).max(0.);
        let phase = dist * 6.8 - time * 4.7 + self.phase;
        let crest = terrain::smooth(1. - (dist - 0.92).abs() * 1.6);
        let influence = terrain::smooth((2.65 - dist) * 0.8)
            * terrain::smooth((p.y - floor) * 18.)
            * (flow.length() / 36.).min(1.);
        let swirl = (phase + side * 2.7).sin();
        let bulge = upstream * crest + 0.48 * swirl * (0.32 + facing.max(0.));
        p.y += 0.038 * bulge * influence;
        let slope = radial * (0.24 * bulge) + dir.perp() * (side * swirl * 0.29);
        *n += Vec3::new(slope.x, 0., slope.y) * influence;
        *c = c.lerp(
            Vec3::new(0.52, 0.79, 0.69),
            crest * influence * (0.25 + 0.47 * upstream + 0.12 * swirl),
        );
    }
}

fn streamline(t: f32, r: f32, sign: f32, swirl: f32) -> Vec2 {
    // Wrap around the upstream half of the rock, then curl back into
    // the low velocity region behind it, trailing a pair of eddies.
    if t <= 0. {
        let a = t * TAU * 0.25;
        return Vec2::new(a.sin(), sign * a.cos()) * r;
    }
    let curl = (swirl - t * 7.).sin() * t * 0.24;
    Vec2::new(t * r * 3.8, sign * r * (1. - 0.74 * t + curl))
}

// Follow the same triangle diagonal as the water mesh, including its
// displaced bow waves. The foam ribbon may extend into coarse open water.
fn triangle(uv: Vec2, height: impl Fn(i32, i32) -> f32) -> f32 {
    let (u, v) = (uv.x, uv.y);
    if u + v <= 1. {
        height(0, 0) * (1. - u - v) + height(1, 0) * u + height(0, 1) * v
    } else {
        height(1, 1) * (u + v - 1.) + height(0, 1) * (1. - u) + height(1, 0) * (1. - v)
    }
}

impl Frame<'_> {
    fn surface_at(&self, q: Vec2, levels: &Shallows) -> Option<f32> {
        let x = q.x.floor() as i32;
        let z = q.y.floor() as i32;
        let uv = q - q.floor();
        let y = if let Some(grid) = levels.get(&(x, z)) {
            let cell = uv * N as f32;
            let origin = cell.floor().min(Vec2::splat((N - 1) as f32));
            triangle(cell - origin, |i, j| {
                grid[origin.y as usize + j as usize][origin.x as usize + i as usize]
            })
        } else {
            triangle(uv, |i, j| self.sample(x + i, z + j).0.y)
        };
        (y > self.c.earth.height(q.x, q.y) + 0.008).then_some(y)
    }

    pub(super) fn wake(&self, out: &mut Batch, stone: &Stone, current: Vec2, levels: &Shallows) {
        let q = stone.base.xz();
        let speed = current.length();
        let dir = current / speed;
        let side = dir.perp();
        let r = 0.5 * (stone.axes.x + stone.axes.z);
        let Some(level) = self
            .surface_at(q, levels)
            .or_else(|| self.surface_at(q + side * r, levels))
            .or_else(|| self.surface_at(q - side * r, levels))
        else {
            return;
        };
        let relative = (level - stone.base.y) / stone.axes.y;
        if !(-0.65..1.04).contains(&relative) {
            return;
        }
        let radius = r * (1. - relative * relative * 0.8).max(0.19).sqrt();
        let strength = (speed / 45.).clamp(0.12, 1.);
        let clock = self.time * (1.02 + 0.87 * strength) + stone.phase;
        let focus = q + Vec2::new(stone.phase.cos(), stone.phase.sin()) * radius * 0.06;
        for sign in [-1., 1.] {
            let phase = clock + sign * 1.48;
            // A narrow standing bow wave and short, broken travelling streaks.
            for lane in 0..3 {
                let pulse = (phase * 0.61 + 0.37 * lane as f32).rem_euclid(1.);
                let offset = if lane == 0 {
                    1.055
                } else {
                    1.13 + 0.19 * lane as f32
                };
                let mut prev = None;
                for j in 0..=14 {
                    let f = j as f32 / 14.;
                    let t = if lane == 0 {
                        f * 1.69 - 1.
                    } else {
                        pulse * 1.69 - 0.96 + f * 0.33
                    };
                    let path = streamline(t, radius * offset, sign, phase);
                    let center = focus + dir * path.x + side * path.y;
                    let Some(y) = self.surface_at(center, levels) else {
                        prev = None;
                        continue;
                    };
                    let wobble = (phase * 3.7 - t * 16.).sin() * 0.5 + 0.5;
                    let across = if t < 0. {
                        (center - focus).normalize_or_zero()
                    } else {
                        side * sign
                    };
                    let arc = (f * TAU * 0.5).sin().max(0.);
                    let crest = if lane == 0 {
                        0.48 + 0.52 * wobble
                    } else {
                        (TAU * 0.5 * pulse).sin()
                    };
                    let w = (0.007 + radius * 0.049) * strength.sqrt() * crest * arc;
                    let at = Vec3::new(center.x, y + 0.009 + 0.016 * crest * strength, center.y);
                    let edge = Vec3::new(across.x, 0., across.y) * w;
                    let color = Vec3::new(0.44, 0.69, 0.62) * (0.49 + 0.54 * wobble);
                    if let Some((a, b)) = prev {
                        let mid = (a + b) * 0.5;
                        let rim = Vec3::new(0.074, 0.23, 0.197);
                        for (p, tint) in [
                            (a, rim),
                            (at - edge, rim),
                            (mid, color),
                            (mid, color),
                            (at - edge, rim),
                            (at, color),
                            (mid, color),
                            (at, color),
                            (b, rim),
                            (b, rim),
                            (at, color),
                            (at + edge, rim),
                        ] {
                            out.vertex(p, (Vec3::Y + edge * 7.).normalize(), tint);
                        }
                    }
                    prev = Some((at - edge, at + edge));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bow_wave_follows_flow_and_leaves_deep_or_dry_stones_alone() {
        let stone = Stone {
            base: Vec3::ZERO,
            axes: Vec3::splat(0.5),
            phase: 0.,
        };
        let wave = |x: f32, y: f32, flow: f32| {
            let mut p = Vec3::new(x, y, 0.);
            stone.deflect(
                &mut p,
                &mut Vec3::Y.clone(),
                &mut Vec3::ZERO.clone(),
                Vec2::X * flow,
                0.,
                -0.8,
            );
            p.y - y
        };
        assert!(wave(-0.46, 0., 36.) > 0.025);
        assert!(wave(0.46, 0., -36.) > 0.025);
        for (x, y) in [(0.46, 0.9), (0.46, -0.6), (2., 0.)] {
            assert_eq!(wave(x, y, 36.), 0.);
        }
    }
    #[test]
    fn foam_follows_both_triangles_of_a_deformed_surface() {
        let c = direct::Control::default();
        let frame = Frame {
            c: &c,
            alpha: 1.,
            time: 0.,
        };
        let mut grid = [[20.; N + 1]; N + 1];
        grid[2][1] += 1.;
        grid[3][2] += 2.;
        let levels = Shallows::from([((-1, 0), grid)]);
        for (t, h) in [(0.25, 20.5), (0.75, 21.)] {
            let q = Vec2::new(1. + t, 2. + t) / N as f32 - Vec2::X;
            assert!((frame.surface_at(q, &levels).unwrap() - h).abs() < 1e-5);
        }
    }
    #[test]
    fn streamlines_split_and_rejoin_behind_a_stone() {
        for s in [-1., 1.] {
            let front = streamline(-1., 0.3, s, 0.);
            let flank = streamline(0., 0.3, s, 0.);
            let wake = streamline(1., 0.3, s, 0.);
            assert!(front.x < 0. && front.y.abs() < 0.0001);
            assert_eq!(flank.y, s * 0.3);
            assert!(wake.x > 0. && wake.y.abs() < flank.y.abs());
        }
    }
}
