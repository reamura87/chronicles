//! Each nearby deciduous tree owns a small, bounded set of leaf paths.
//! Rebuilding a streamed chunk at the same time reproduces the same paths.
use super::*;

#[derive(Component)]
pub(crate) struct Fall(Vec<Source>);

struct Source {
    path: Option<Path>,
    origin: Vec3,
    tile: usize,
    color: Vec3,
    seed: f32,
    size: f32,
    delay: f32,
}

#[derive(Clone, Copy)]
struct Path {
    pos: Vec3,
    vel: Vec3,
    elapsed: f32,
    launch: f32,
    resting: bool,
}

impl Fall {
    pub(super) fn new(key: (i32, i32), c: &direct::Control) -> Option<Self> {
        let mut sources = Vec::new();
        for prop in land().props(key.0, key.1) {
            let Some(tree) = Tree::living(prop, c) else {
                continue;
            };
            if !tree.open_crown() {
                continue;
            }
            let blossom = tree.kind == Sakura;
            let count = if blossom { 16 } else { 9 };
            for i in 0..count {
                let key = 32100 + i * 7;
                let branch = (tree.random(key) * tree.count as f32) as usize;
                let (_, origin, _) = tree.fork(branch);
                let seed = tree.random(key + 1);
                let tint = if blossom {
                    tree.leaves.lerp(Vec3::new(1., 0.68, 0.77), 0.63)
                } else {
                    tree.leaves
                        .lerp(Vec3::new(0.59, 0.24, 0.043), 0.25 + 0.61 * seed)
                };
                sources.push(Source {
                    path: None,
                    origin,
                    tile: foliage::leaf_tile(tree.kind),
                    color: tint,
                    seed,
                    size: if blossom {
                        0.067 + seed * 0.045
                    } else {
                        0.093 + 0.064 * seed
                    },
                    delay: (i as f32 + tree.random(key + 2)) / count as f32,
                });
            }
        }
        (!sources.is_empty()).then_some(Fall(sources))
    }

    pub(super) fn mesh(&mut self, c: &direct::Control, t: f32) -> Mesh {
        let mut cards = Cards::default();
        for source in &mut self.0 {
            source.emit(&mut cards, c, t);
        }
        cards.mesh()
    }
}

impl Source {
    fn emit(&mut self, out: &mut Cards, c: &direct::Control, t: f32) {
        let length = 10. + self.seed * 5.;
        let age = (t + length * self.delay).rem_euclid(length);
        let launch = t - age;
        let phase = TAU * self.seed;
        let mut pos = self.origin;
        let storm = weather::Front::new(&c.water).storm;
        let wind = breeze::velocity(pos.xz(), launch) + weather::vortex(storm, pos.xz()) * 0.19;
        pos += Vec3::new(wind.x, 0., wind.y) * 0.045;
        let mut vel = Vec3::new(0., -0.23, 0.);
        let mut elapsed = 0.;
        let mut resting = false;
        if let Some(old) = self.path {
            if (old.launch - launch).abs() < 0.002 && old.elapsed <= age {
                (pos, vel, elapsed, resting) = (old.pos, old.vel, old.elapsed, old.resting);
            }
        }
        // Integrate drag in fixed increments from the last release. A short
        // final step keeps the motion smooth even at variable frame rates.
        while !resting && elapsed < age {
            let dt = (age - elapsed).min(0.18);
            let flow = breeze::velocity(pos.xz(), launch + elapsed)
                + weather::vortex(storm, pos.xz()) * 0.19;
            let flutter = (elapsed * 4.5 + phase).sin();
            let drift = flow * 0.43 + flow.perp() * flutter * 0.62;
            let terminal = Vec3::new(drift.x, -0.68 - 0.46 * self.seed + 0.27 * flutter, drift.y);
            vel = vel.lerp(terminal, 1. - (-dt * 3.6).exp());
            pos += vel * dt;
            elapsed += dt;
            let ground = c.earth.height(pos.x, pos.z);
            if pos.y <= ground + 0.65 {
                let surface = c.earth.camera_floor(pos.x, pos.z, &c.water);
                if pos.y <= surface + 0.014 {
                    pos.y = surface + 0.014;
                    resting = true;
                }
            }
            if dt >= 0.18 || resting {
                self.path = Some(Path {
                    pos,
                    vel,
                    elapsed,
                    launch,
                    resting,
                });
            }
        }
        let size = self.size * terrain::smooth(age * 4.) * terrain::smooth((length - age) * 1.25);
        let angle = phase + elapsed * (1.25 + 1.71 * self.seed);
        let roll = if resting {
            0.
        } else {
            0.98 * (phase + elapsed * 4.7).sin()
        };
        let pitch = if resting {
            0.
        } else {
            0.48 * (phase + elapsed * 2.9).cos()
        };
        let pose = Quat::from_euler(EulerRot::YXZ, angle, pitch, roll);
        let axis = pose * Vec3::Z * size;
        let side = pose * Vec3::X * size * 0.73;
        out.basis(side, axis, pose * Vec3::Y, 6);
        for s in [-1., 1.] {
            let n = (pose * Vec3::new(s * 0.24, 1., 0.)).normalize();
            for (delta, u, v) in [
                (-axis, 0.5, 0.),
                (side * s - Vec3::Y * size * 0.069, 0.5 + 0.5 * s, 0.5),
                (axis, 0.5, 1.),
            ] {
                let mut p = pos + delta;
                if resting {
                    p.y = c.earth.camera_floor(p.x, p.z, &c.water) + 0.013 + delta.y;
                }
                out.batch.vertex(p, n, self.color * (0.76 + 0.46 * v));
                out.uv.push(foliage::uv(self.tile, u, v));
            }
        }
    }
}

pub(crate) fn animate(
    time: Res<Time>,
    control: Res<direct::Control>,
    talk: Option<Res<talk::Talk>>,
    mut accum: Local<f32>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut query: Query<(&mut Fall, &Mesh3d, &InheritedVisibility)>,
) {
    if talk.is_some_and(|t| t.still()) {
        return;
    }
    let dt = time.delta_secs();
    if dt > 0.0 {
        *accum += dt;
        if *accum < 1.0 / 24.0 {
            return;
        }
        *accum = 0.0;
    }
    for (mut fall, handle, inherited) in &mut query {
        if !inherited.get() {
            continue;
        }
        if let Some(mesh) = meshes.get_mut(&handle.0) {
            *mesh = fall.mesh(&control, time.elapsed_secs_wrapped());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_move_with_wind_then_rest_on_terrain() {
        let c = direct::Control::default();
        let origin = Vec3::new(0., 3., 0.);
        let mut leaf = Source {
            path: None,
            origin,
            tile: foliage::leaf_tile(Oak),
            color: Vec3::ONE,
            seed: 0.47,
            size: 0.14,
            delay: 0.,
        };
        let mut cards = Cards::default();
        leaf.emit(&mut cards, &c, 1.);
        let flying = leaf.path.unwrap();
        assert!(flying.pos.y < origin.y && flying.pos.y > 0. && flying.pos.xz().length() > 0.05);
        leaf.emit(&mut cards, &c, 7.);
        let landed = leaf.path.unwrap();
        assert!(landed.resting);
        assert!((landed.pos.y - c.earth.height(landed.pos.x, landed.pos.z) - 0.014).abs() < 0.001);
        leaf.emit(&mut cards, &c, 8.);
        assert_eq!(landed.pos, leaf.path.unwrap().pos);
        assert_eq!(cards.uv.len(), cards.batch.mesh().count_vertices());
    }

    #[test]
    fn harvested_canopies_leave_no_emitter() {
        let mut c = direct::Control::default();
        let key = (-2, 0);
        c.preview_zone = Some(biome::Zone::Cherry);
        assert!(Fall::new(key, &c).is_some());
        for prop in land().props(key.0, key.1) {
            c.removed.insert(prop.id());
        }
        assert!(Fall::new(key, &c).is_none());
    }
}
