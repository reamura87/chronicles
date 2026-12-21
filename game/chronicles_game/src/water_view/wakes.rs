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

pub(super) type Neighborhood<'a> = std::collections::BTreeMap<(i32, i32), Vec<(&'a Stone, Vec2)>>;

impl Stone {
    fn section(&self, y: f32) -> Option<Vec2> {
        let h = (y - self.base.y) / self.axes.y;
        if !(-0.62..1.04).contains(&h) {
            return None;
        }
        Some(self.axes.xz() * (1. - 0.86 * h * h).max(0.12).sqrt())
    }

    // Potential flow in coordinates stretched to the immersed ellipse.
    // The doublet cancels normal velocity at the wall, doubles tangential
    // speed at the shoulders and decays with inverse square distance.
    fn velocity(&self, p: Vec2, axes: Vec2, flow: Vec2, time: f32) -> Vec2 {
        let q = (p - self.base.xz()) / axes;
        let r2 = q.length_squared();
        if r2 >= 16. {
            return flow;
        }
        if r2 < 0.9999 {
            return Vec2::ZERO;
        }
        let r = r2.sqrt();
        let radial = q / r;
        let incident = flow / axes;
        let dir = incident.normalize_or_zero();
        let a = dir.dot(q);
        let b = dir.perp_dot(q);
        let mut local = incident
            + (incident - 2. * radial * incident.dot(radial)) * (terrain::smooth(4. - r) / r2);
        // Reduced pressure in the lee and an alternating vortex street.
        // Shed frequency grows with current and drops for larger stones.
        if a > 0. && b.abs() < 1.65 {
            let trail = terrain::smooth((a - 0.22) * 1.6)
                * terrain::smooth((4. - r) * 0.6)
                * terrain::smooth((1.65 - b.abs()) * 0.95)
                * terrain::smooth((r - 1.) * 5.);
            let phase = a * 3.6
                - time * (flow.length() * 0.016 / axes.max_element()).clamp(0.6, 6.)
                + self.phase;
            let across = 0.53 * phase.sin() - 0.56 * b;
            local += incident.length()
                * trail
                * (dir.perp() * across - dir * (0.83 + 0.28 * (phase + b).cos()));
        }
        local * axes
    }

    pub(super) fn deflect(
        &self,
        p: &mut Vec3,
        n: &mut Vec3,
        c: &mut Vec3,
        flow: Vec2,
        time: f32,
        floor: f32,
    ) {
        if p.y <= floor {
            return;
        }
        let Some(axes) = self.section(p.y) else {
            return;
        };
        let q = (p.xz() - self.base.xz()) / axes;
        let dist = q.length();
        if dist >= 4. {
            return;
        }
        let dir = (flow / axes).normalize_or_zero();
        let radial = q.normalize_or_zero();
        let facing = dir.dot(radial);
        let side = dir.perp_dot(q);
        let upstream = (-facing).max(0.);
        let speed = flow.length().max(0.01);
        let velocity = self.velocity(p.xz(), axes, flow, time);
        let pressure = (1. - velocity.length_squared() / (speed * speed)).clamp(-1., 1.);
        let crest = terrain::smooth(1. - (dist - 1.04).abs() * 1.87);
        let influence = terrain::smooth(4. - dist)
            * terrain::smooth((p.y - floor) * 16.)
            * (speed / 36.).min(1.)
            * terrain::smooth((dist - 0.64) * 3.8);
        let phase = dist * 7. - time * (2.1 + speed.min(80.) * 0.064) + self.phase;
        let wake = facing.max(0.) * terrain::smooth(1.6 - side.abs());
        let curl = (phase + side * 2.8).sin() * wake;
        let bulge = crest * (upstream * 0.96 + 0.26 * pressure) + 0.44 * curl;
        p.y += axes.max_element().min(0.46) * 0.115 * bulge * influence;
        let slope = radial * (0.29 * bulge)
            + dir.perp() * (0.22 * curl + 0.19 * dir.perp_dot(velocity / speed));
        *n += Vec3::new(slope.x, 0., slope.y) * influence;
        let bubbles = (0.19 + 0.55 * upstream + 0.12 * phase.sin()) * crest + 0.24 * curl.max(0.);
        *c = c.lerp(Vec3::new(0.59, 0.82, 0.74), bubbles * influence);
    }
}

// Combine nearby disturbances before transporting the foam. No tracer may
// cross a second stone when the gap between two boulders closes.
fn current_at(p: Vec2, y: f32, incoming: Vec2, time: f32, rocks: &Neighborhood) -> Vec2 {
    let key = (p.x.floor() as i32, p.y.floor() as i32);
    let mut v = incoming;
    if let Some(neighbors) = rocks.get(&key) {
        for &(stone, flow) in neighbors {
            let Some(axes) = stone.section(y) else {
                continue;
            };
            let local = stone.velocity(p, axes, flow, time);
            if local == Vec2::ZERO {
                return Vec2::ZERO;
            }
            v += local - flow;
        }
    }
    v.clamp_length_max(incoming.length() * 2.1)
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

    pub(super) fn wake(
        &self,
        out: &mut Batch,
        stone: &Stone,
        current: Vec2,
        levels: &Shallows,
        rocks: &Neighborhood,
    ) {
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
        let Some(axes) = stone.section(level) else {
            return;
        };
        let radius = axes.max_element();
        let strength = (speed / 45.).clamp(0.1, 1.);
        let clock = self.time * (speed * 0.009 / radius).clamp(0.56, 2.4) + stone.phase;
        let axis = (dir / axes).normalize();
        for sign in [-1., 1.] {
            let phase = clock + sign * 1.48;
            for lane in 0..2 {
                // Follow an incoming filament using midpoint integration.
                // Sampling all neighbours lets a second rock divert the wake.
                let lateral = 0.21 + lane as f32 * 0.39 + 0.062 * (phase * 2.3).sin();
                let mut center = q + axes * (-axis * 1.44 + axis.perp() * sign * lateral);
                let dt = 0.133 * radius / speed;
                let mut prev = None;
                for j in 0..=40 {
                    let u = current_at(center, level, current, self.time, rocks);
                    let v = current_at(center + 0.5 * u * dt, level, current, self.time, rocks);
                    if v.length_squared() < 0.001 {
                        break;
                    }
                    center += v * dt;
                    let f = j as f32 / 40.;
                    let pulse = (phase - f * 3.).rem_euclid(1.);
                    let d = ((center - q) / axes).length();
                    let bow = terrain::smooth((1.54 - d) * 2.7);
                    let froth =
                        terrain::smooth((pulse - 0.42) * 5.) * terrain::smooth((1. - pulse) * 6.);
                    let crest = (0.73 * bow + 0.84 * froth).min(1.) * (f * TAU * 0.5).sin().max(0.);
                    if crest < 0.039 {
                        prev = None;
                        continue;
                    }
                    let Some(y) = self.surface_at(center, levels) else {
                        prev = None;
                        continue;
                    };
                    let wobble = (phase * 4.1 - f * 42. + sign).sin() * 0.5 + 0.5;
                    let w =
                        (0.014 + radius * 0.087) * strength.sqrt() * crest * (0.74 + 0.53 * wobble);
                    let at = Vec3::new(center.x, y + 0.006 + 0.012 * crest * strength, center.y);
                    let edge = v.normalize().perp() * w;
                    let edge = Vec3::new(edge.x, 0., edge.y);
                    let color = Vec3::new(0.63, 0.84, 0.78) * (0.56 + 0.43 * wobble);
                    if let Some((a, b)) = prev {
                        let mid = (a + b) * 0.5;
                        let rim = Vec3::new(0.107, 0.295, 0.258);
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
        let frame = Frame::new(&c, 1., 0.);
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
    fn current_stalls_at_the_bow_and_turns_tangent_to_the_rock() {
        let rock = Stone {
            base: Vec3::ZERO,
            axes: Vec3::new(0.42, 0.28, 0.34),
            phase: 1.,
        };
        let axes = rock.section(0.).unwrap();
        let flow = Vec2::X * 28.;
        for j in 0..32 {
            let radial = Vec2::from_angle(j as f32 * TAU / 32.);
            let v = rock.velocity(radial * axes, axes, flow, 1.);
            assert!(v.dot((radial / axes).normalize()).abs() < 1e-4);
        }
        assert!(rock.velocity(-Vec2::X * axes, axes, flow, 1.).length() < 0.001);
        assert!(rock.velocity(Vec2::Y * axes, axes, flow, 1.).x > flow.x * 1.8);
        assert_eq!(rock.velocity(Vec2::X * 4., axes, flow, 1.), flow);
        assert_ne!(
            rock.velocity(Vec2::X * axes * 2., axes, flow, 1.),
            rock.velocity(Vec2::X * axes * 2., axes, flow, 2.)
        );
    }
    #[test]
    fn neighboring_stones_redirect_a_filament_and_block_their_interiors() {
        let stone = Stone {
            base: Vec3::new(0.45, 0., 0.55),
            axes: Vec3::splat(0.2),
            phase: 0.,
        };
        let flow = Vec2::X * 30.;
        let rocks = Neighborhood::from([((0, 0), vec![(&stone, flow)])]);
        assert_eq!(
            current_at(stone.base.xz(), 0., flow, 0., &rocks),
            Vec2::ZERO
        );
        assert!(current_at(Vec2::new(0.25, 0.7), 0., flow, 0., &rocks).y > 0.);
        assert_eq!(current_at(Vec2::new(0.25, 0.7), 1., flow, 0., &rocks), flow);
    }
}
