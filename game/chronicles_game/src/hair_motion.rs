//! Local-space guide chains. One guide drives the full width of each lock,
//! including its fine fibres. Only the Lock entity's vertex buffers change.
use super::*;
#[cfg(test)]
#[path = "hair_motion/tests.rs"]
mod tests;
use bevy::render::mesh::VertexAttributeValues;
use face::hair::{STEPS, Strip};

const SEGMENTS: usize = 5;
const N: usize = SEGMENTS + 1;
const STRIDE: usize = STEPS / SEGMENTS;
const DT: f32 = 1. / 120.;

struct Guide {
    strip: Strip,
    rest: [Vec3; N],
    at: [Vec3; N],
    velocity: [Vec3; N],
    length: [f32; N],
    reach: f32,
}

#[derive(Component)]
pub(in super::super) struct Hair {
    guides: Vec<Guide>,
    vertices: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    head: Option<(Vec3, Quat)>,
    speed: Vec3,
    skull: Vec3,
    height: f32,
    accumulated: f32,
}

#[derive(Clone, Copy)]
struct Forces {
    wind: Vec3,
    inertia: Vec3,
    spin: Vec3,
    skull: Vec3,
    height: f32,
    time: f32,
}

impl Guide {
    fn bind(strip: Strip, vertices: &[[f32; 3]]) -> Self {
        let rest = std::array::from_fn(|i| {
            let start = strip.start + i * STRIDE * strip.columns;
            (Vec3::from(vertices[start]) + Vec3::from(vertices[start + strip.columns - 1])) * 0.5
        });
        let length = std::array::from_fn(|i| rest[i].distance(rest[i.saturating_sub(1)]));
        let reach = ((length.iter().sum::<f32>() - 0.13) * 0.32).clamp(0.012, 0.11) * strip.free;
        Self {
            strip,
            rest,
            at: rest,
            velocity: [Vec3::ZERO; N],
            length,
            reach,
        }
    }

    fn reset(&mut self) {
        self.at = self.rest;
        self.velocity.fill(Vec3::ZERO);
    }

    fn step(&mut self, f: Forces) {
        if self.strip.free == 0. {
            return;
        }
        let old = self.at;
        let flutter = (self.strip.phase + f.time * 6.2).sin();
        let gust = f.wind * (1. + flutter * 0.15);
        let softness = (self.reach / 0.064).min(1.);
        // Rest curvature already includes gravity. Only free ends react
        // strongly to air resistance and to the skull changing direction.
        for i in 1..N {
            let t = i as f32 / SEGMENTS as f32;
            let free = face::ramp((t - 1. + self.strip.free) / self.strip.free);
            if free == 0. {
                continue;
            }
            let arm = self.rest[i] - f.skull;
            let stiffness = 400. - softness * 257. + (1. - t) * 190.;
            let force = gust * (1.6 + softness * 1.7) + f.inertia - f.spin.cross(arm) * 12.;
            let pull = (self.rest[i] - self.at[i]) * stiffness;
            let acceleration =
                force * free + pull - self.velocity[i] * (14. + 6. * (1. - softness));
            self.at[i] += self.velocity[i] * DT + acceleration * DT * DT;
        }
        // Pin roots, then project segment lengths and a head/neck proxy.
        // Never force a styled rest point outward just because it lies
        // inside the proxy (notably behind ears and under the gathered bun).
        for _ in 0..2 {
            for i in 1..N {
                let t = i as f32 / SEGMENTS as f32;
                let free = face::ramp((t - 1. + self.strip.free) / self.strip.free);
                if free == 0. {
                    continue;
                }
                let previous = self.at[i - 1];
                let offset = self.at[i] - previous;
                let corrected = previous + offset.normalize_or_zero() * self.length[i];
                let rest = self.rest[i];
                let mut delta = (corrected - rest).clamp_length_max(self.reach * free);
                let center = f.skull - Vec3::Y * (f.skull.y - rest.y).clamp(0., 0.059 * f.height);
                let radius = Vec3::new(0.084, 0.108 * f.height, 0.109);
                let radial = (rest - center) / radius;
                let distance = radial.length();
                let normal = (radial / radius).normalize_or_zero();
                let clearance = (distance - 1.).max(0.) * 0.080;
                delta -= normal * (delta.dot(normal) + clearance).min(0.);
                // Tangential slide along the back at shoulder height.
                if rest.y < 1.455 && rest.z < -0.07 {
                    delta.z = delta.z.min((-0.084 - rest.z).max(0.));
                }
                self.at[i] = rest + delta;
            }
        }
        for (i, &before) in old.iter().enumerate().skip(1) {
            self.velocity[i] = ((self.at[i] - before) / DT).clamp_length_max(2.6);
        }
    }

    fn frames(&self) -> [Quat; N] {
        std::array::from_fn(|i| {
            let lo = i.saturating_sub(1);
            let hi = (i + 1).min(SEGMENTS);
            let from = self.rest[hi] - self.rest[lo];
            let to = self.at[hi] - self.at[lo];
            match (from.try_normalize(), to.try_normalize()) {
                (Some(a), Some(b)) if i > 0 => Quat::from_rotation_arc(a, b),
                _ => Quat::IDENTITY,
            }
        })
    }

    fn deform(&self, rest: &[[f32; 3]], out: &mut [[f32; 3]], normals: bool, frames: &[Quat; N]) {
        let columns = self.strip.columns;
        for j in 0..=STEPS {
            let i = (j / STRIDE).min(SEGMENTS - 1);
            let t = (j - i * STRIDE) as f32 / STRIDE as f32;
            let rotation = frames[i].lerp(frames[i + 1], t);
            let shift = if normals {
                Vec3::ZERO
            } else {
                self.at[i].lerp(self.at[i + 1], t)
                    - rotation * self.rest[i].lerp(self.rest[i + 1], t)
            };
            let first = self.strip.start + j * columns;
            for k in first..first + columns {
                out[k] = (rotation * Vec3::from(rest[k]) + shift).to_array();
            }
        }
    }
}

impl Hair {
    pub(super) fn bind(m: &mut Paint, p: Profile) -> Self {
        let guides = std::mem::take(&mut m.guides)
            .into_iter()
            .map(|strip| Guide::bind(strip, &m.xyz))
            .collect();
        let height = 1. + p.value(5) * 0.075;
        Self {
            guides,
            vertices: m.xyz.clone(),
            normals: m.normals.clone(),
            head: None,
            speed: Vec3::ZERO,
            height,
            skull: Vec3::new(0., 1.505 + 0.135 * height, -0.005),
            accumulated: 0.,
        }
    }

    fn update(&mut self, head: Vec3, rotation: Quat, air: Vec3, dt: f32, time: f32) -> bool {
        self.accumulated += dt.min(0.066);
        if self.accumulated < DT {
            return false;
        }
        let (previous, turn) = self
            .head
            .replace((head, rotation))
            .unwrap_or((head, rotation));
        let displacement = head - previous;
        if displacement.length_squared() > 1. || dt > 0.25 {
            self.guides.iter_mut().for_each(Guide::reset);
            self.speed = Vec3::ZERO;
            self.accumulated = 0.;
            return true;
        }
        let elapsed = self.accumulated;
        let inverse = rotation.inverse();
        let speed = (displacement / elapsed).clamp_length_max(4.);
        let filtered = self.speed.lerp(speed, 1. - (-23. * elapsed).exp());
        let acceleration = (filtered - self.speed) / elapsed;
        self.speed = filtered;
        let mut f = Forces {
            wind: inverse * (air - filtered * 1.35),
            inertia: inverse * (-acceleration * 0.57).clamp_length_max(15.),
            spin: ((turn.inverse() * rotation).to_scaled_axis() / elapsed).clamp_length_max(7.),
            skull: self.skull,
            height: self.height,
            time,
        };
        while self.accumulated >= DT {
            self.accumulated -= DT;
            f.time = time - self.accumulated;
            for guide in &mut self.guides {
                guide.step(f);
            }
        }
        true
    }

    fn write(&self, mesh: &mut Mesh) {
        let frames: Vec<_> = self.guides.iter().map(Guide::frames).collect();
        for (attribute, source, normals) in [
            (Mesh::ATTRIBUTE_POSITION, &self.vertices, false),
            (Mesh::ATTRIBUTE_NORMAL, &self.normals, true),
        ] {
            if let Some(VertexAttributeValues::Float32x3(dst)) = mesh.attribute_mut(attribute) {
                for (guide, rotations) in self.guides.iter().zip(&frames) {
                    guide.deform(source, dst, normals, rotations);
                }
            }
        }
    }
}

fn air_at(
    pos: Vec2,
    t: f32,
    motor: Option<&direct::Control>,
    weather: Option<&weather::Weather>,
) -> Vec3 {
    let global = motor.map(|m| m.global(pos.x.floor() as i32, pos.y.floor() as i32));
    let local = global.is_none_or(|p| planet::home(p.x, p.y));
    let mut wind = match global {
        Some(p) if !local => breeze::advect(pos, t, climate::circulation(planet::latitude(p.y))),
        _ => breeze::velocity(pos, t),
    };
    if let Some(w) = weather {
        wind *= 1. + 0.4 * w.cloud() + 0.55 * w.rain();
        if local && w.storm.z > 0. {
            wind = wind * 0.65 + weather::vortex(w.storm, pos) * 0.16;
        }
    }
    let wind = wind.clamp_length_max(8.);
    Vec3::new(
        wind.x,
        wind.length() * 0.14 * (t * 2.7 + pos.x).sin(),
        wind.y,
    )
}

#[allow(clippy::too_many_arguments)]
pub(in super::super) fn simulate(
    time: Res<Time>,
    session: Res<SimulationSession>,
    editor: Res<studio::Editor>,
    motor: Option<Res<direct::Control>>,
    weather: Option<Res<weather::Weather>>,
    roots: Query<(&Transform, &Pose, &Visibility)>,
    mut pieces: Query<(&ChildOf, &Transform, &Visibility, &Mesh3d, &mut Hair)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (parent, part, visible, id, mut hair) in &mut pieces {
        let Ok((root, pose, shown)) = roots.get(parent.parent()) else {
            continue;
        };
        if *visible == Visibility::Hidden || *shown == Visibility::Hidden {
            hair.head = None;
            continue;
        }
        if session.0.is_paused() && !editor.open && !pose.direction.awake {
            continue;
        }
        let t = time.elapsed_secs();
        let head = root.transform_point(part.transform_point(hair.skull));
        let mut air = air_at(
            root.translation.xz(),
            t,
            motor.as_deref(),
            weather.as_deref(),
        );
        if editor.open && editor.gust {
            air += root.rotation * Vec3::new(6. + 1.4 * (t * 3.6).sin(), 0.8, -1.);
        }
        if hair.update(
            head,
            root.rotation * part.rotation,
            air,
            time.delta_secs(),
            t,
        ) && let Some(mesh) = meshes.get_mut(&id.0)
        {
            hair.write(mesh);
        }
    }
}
