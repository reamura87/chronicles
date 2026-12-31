//! One immutable skinned silhouette per variant. Only the per-instance
//! mesh tag changes with the gait, wind and facial expression.
use super::mesh::RigLayout;
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::{
        mesh::MeshTag,
        render_resource::{AsBindGroup, ShaderRef},
    },
};

pub(super) type Coat = ExtendedMaterial<StandardMaterial, Flexible>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(super) struct Flexible {}

const SHADER: Handle<Shader> = bevy::asset::weak_handle!("843baf50-c723-435b-ae9e-fefa798a3063");

impl MaterialExtension for Flexible {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub(super) fn install(app: &mut App) {
    if app.world().contains_resource::<AssetServer>() {
        app.add_plugins(MaterialPlugin::<Coat>::default())
            .add_systems(Startup, |mut shaders: ResMut<Assets<Shader>>| {
                shaders.insert(
                    SHADER.id(),
                    Shader::from_wgsl(include_str!("pose.wgsl"), "chronicles_fauna.wgsl"),
                );
            });
    } else {
        // Simulation tests can run without a renderer or an asset server.
        app.init_resource::<Assets<Coat>>();
    }
}

pub(super) fn material(images: &mut Assets<Image>) -> Coat {
    Coat {
        base: super::coat::material(images),
        extension: Flexible {},
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Gait {
    pub weight: f32,
    pub fast: f32,
}

impl Gait {
    pub fn approach(&mut self, moving: bool, fast: bool, dt: f32) {
        let target = if moving { 1. } else { 0. };
        self.weight += (target - self.weight).clamp(-dt * 5., dt * 6.);
        let pace = if fast { 1. } else { 0. };
        self.fast += (pace - self.fast).clamp(-dt * 3., dt * 3.);
    }

    fn contact(self) -> f32 {
        0.61 - self.fast * 0.17
    }

    fn reach(self, rig: &RigLayout) -> f32 {
        rig.leg_swing * (0.82 + self.fast * 0.32)
    }

    pub fn frequency(self, rig: &RigLayout, speed: f32, scale: f32) -> f32 {
        // During stance the foot travels back exactly as fast as the body
        // travels forward. Cap cadence for tiny birds taking off.
        let distance = 2. * self.reach(rig) * rig.leg_pivots[0].y * scale;
        (std::f32::consts::TAU * speed * self.contact() / distance).min(rig.gait_freq * 2.9)
    }

    pub fn bob(self, phase: f32) -> f32 {
        self.weight * (0.026 + 0.024 * self.fast) * (0.5 - 0.5 * (2. * phase).cos())
    }

    /// Horizontal travel and vertical clearance, both in leg lengths.
    pub fn foot(self, rig: &RigLayout, phase: f32, i: usize, bob: f32) -> Vec2 {
        let side = if i % 2 == 0 { 0. } else { 0.5 };
        let lead = if i >= 2 { 0.75 - 0.25 * self.fast } else { 0. };
        let t = (phase / std::f32::consts::TAU + side + lead).fract();
        let support = self.contact();
        let reach = self.weight * self.reach(rig);
        let (step, lift) = if t < support {
            (1. - 2. * t / support, 0.)
        } else {
            let u = (t - support) / (1. - support);
            // Hermite return with matching velocity at toe-off and touchdown.
            let s = u * u * (3. - 2. * u);
            let slope = (1. - support) / support;
            let arch = 4. * u * (1. - u);
            (
                2. * (s + slope * (s - u)) - 1.,
                arch * arch * (0.31 + 0.10 * self.fast),
            )
        };
        Vec2::new(reach * step, reach * lift - bob)
    }
}

pub(super) fn foot_tag(offset: Vec2) -> MeshTag {
    let [z, y] = offset
        .clamp(Vec2::NEG_ONE, Vec2::ONE)
        .to_array()
        .map(|x| (x * 32767.).round() as i16 as u16);
    MeshTag(u32::from(z) | u32::from(y) << 16)
}

/// Fast upper-lid closure, slower reopening. Negative values instead cue
/// an ear flick. No random draws from the behavioural simulation.
pub(super) fn expression(clock: f32, seed: u64, pet: bool) -> f32 {
    let offset = (seed & 1023) as f32 / 1024.;
    let cycle = 3.1 + ((seed >> 10) & 255) as f32 / 104.;
    let t = (clock + offset * cycle) % cycle;
    let ease = |x: f32| {
        let u = x.clamp(0., 1.);
        u * u * (3. - u * 2.)
    };
    let blink = ease(t / 0.074) * ease((0.225 - t) / 0.151);
    if pet {
        blink.max(0.28 + 0.21 * (clock * 3.7).sin())
    } else {
        let flick = (t - 0.51 * cycle) / 0.37;
        blink - ease(flick * 3.) * ease((1. - flick) * 1.5)
    }
}

/// A display of the current behaviour, never a source of AI decisions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mood {
    #[default]
    Calm,
    Alert,
    Afraid,
    Focused,
    Content,
}

#[derive(Default, Copy, Clone)]
pub(super) struct Display {
    pub lid: f32,
    pub ears: f32,
    pub pitch: f32,
    pub tail: f32,
}

impl Display {
    pub fn approach(&mut self, mood: Mood, dt: f32) {
        // Ear rotation is signed. Forward for attention, back for
        // withdrawal. Preserve full blinking on top of any squint.
        let (lid, ears, pitch, tail) = match mood {
            Mood::Calm => (0., 0., 0., 0.),
            Mood::Alert => (-0.17, 0.96, -0.19, 0.18),
            Mood::Afraid => (-0.24, -1., -0.13, -0.69),
            Mood::Focused => (0.32, -0.62, 0.145, -0.24),
            Mood::Content => (0.54, -0.17, -0.07, 0.41),
        };
        let speed = if matches!(mood, Mood::Afraid | Mood::Alert) {
            16.
        } else {
            7.
        };
        let blend = 1. - (-dt * speed).exp();
        self.lid += (lid - self.lid) * blend;
        self.ears += (ears - self.ears) * blend;
        self.pitch += (pitch - self.pitch) * blend;
        self.tail += (tail - self.tail) * blend;
    }

    pub fn face(self, tag: MeshTag, expression: f32, mouth: f32) -> MeshTag {
        let lid = self.lid + (1. - self.lid) * expression.max(0.);
        let ear = self.ears + 0.78 * expression.min(0.);
        face_tag(tag, lid, ear, mouth)
    }
}

// Keep wind XY and bounce in the high 7, 7 and 6 bits of their bytes.
// Four low bits carry the jaw. The remaining byte independently carries
// eyelids (3 = neutral) and ear rotation, also during a call.
fn face_tag(tag: MeshTag, lid: f32, ears: f32, open: f32) -> MeshTag {
    let eye = (3. + 12. * lid.clamp(-0.25, 1.)).round() as u32;
    let ear = (7. * ears.clamp(-1., 1.)).round() as i8 as u32;
    let jaw = (open.clamp(0., 1.) * 15.).round() as u32;
    let cues = ((eye ^ 3) << 24) | (ear << 28) | (jaw & 1) | ((jaw & 2) << 7) | ((jaw & 12) << 14);
    MeshTag((tag.0 & 0x00fc_fefe) | cues)
}

pub(super) fn coat_tag(wind: Vec2, bounce: f32, face: f32) -> MeshTag {
    let pack = |v: f32| ((v.clamp(-4., 4.) * 15.75).round() as i8 as u8) << 1;
    let z = (bounce.clamp(-1., 1.) * 31.).round() as i8 as u8;
    let tag = MeshTag(u32::from_le_bytes([pack(wind.x), pack(wind.y), z << 2, 0]));
    if face == 0. {
        tag
    } else {
        face_tag(tag, face.max(0.), face.min(0.), 0.)
    }
}

pub(super) fn jaw_tag(open: f32) -> MeshTag {
    coat_tag(Vec2::ZERO, open / 0.4, 0.)
}

/// One damped response per visible animal, shared by all its materials.
/// Solve the critically damped spring in closed form. Long LOD ticks are
/// stable too, without substepping, rebuilding buffers or storing strands.
#[derive(Default)]
pub(super) struct CoatMotion {
    current: Vec3,
    velocity: Vec3,
}

impl CoatMotion {
    pub fn tag(&mut self, wind: Vec2, bounce: f32, face: f32, dt: f32) -> MeshTag {
        let target = wind.extend(bounce);
        if self.current != target || self.velocity != Vec3::ZERO {
            let rate = 18.;
            let e = (-rate * dt).exp();
            let diff = self.current - target;
            let delta = (self.velocity + diff * rate) * dt;
            self.velocity = (self.velocity - rate * delta) * e;
            self.current = target + (diff + delta) * e;
            if target == Vec3::ZERO
                && self.current.length_squared() + self.velocity.length_squared() < 1e-6
            {
                *self = Self::default();
            }
        }
        coat_tag(self.current.truncate(), self.current.z, face)
    }
}

pub(super) fn inertia(phase: f32, weight: f32, flap: f32) -> f32 {
    weight * (0.68 * (2. * phase - 0.94).sin() + 0.28 * phase.cos()) - 0.48 * flap
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fauna::{
        Species,
        mesh::{self, Appearance},
    };
    use bevy::render::mesh::VertexAttributeValues;
    use std::f32::consts::TAU;

    #[test]
    fn planted_foot_cancels_forward_speed_and_bob() {
        let gait = Gait {
            weight: 1.,
            fast: 0.,
        };
        for species in Species::ALL {
            let rig = mesh::build_species(species, 0).rig;
            let speed = species.speeds().0;
            let hz = gait.frequency(&rig, speed, 1.);
            let h = rig.leg_pivots[0].y;
            let contact = gait.contact() * TAU;
            let from = gait.foot(&rig, 0., 0, 0.);
            for i in 0..=100 {
                let t = i as f32 * TAU / 100.;
                let foot = gait.foot(&rig, t, 0, gait.bob(t));
                let clearance = foot.y + gait.bob(t);
                assert!(clearance >= -1e-6);
                if t <= contact {
                    assert!(clearance.abs() < 1e-6);
                    if hz < rig.gait_freq * 2.9 {
                        assert!(((from.x - foot.x) * h - speed * t / hz).abs() < 1e-5);
                    }
                }
                let tag = foot_tag(foot).0;
                let decoded = Vec2::new(tag as i16 as f32, (tag >> 16) as i16 as f32) / 32767.;
                assert!(decoded.distance(foot) < 0.00003);
            }
            assert!(from.distance(gait.foot(&rig, TAU, 0, 0.)) < 1e-6);
            assert_ne!(from, gait.foot(&rig, 0., 1, 0.));
        }
    }

    #[test]
    fn pause_holds_the_stride_and_rest_releases_it() {
        let mut gait = Gait::default();
        gait.approach(true, true, 0.05);
        assert!(gait.weight > 0. && gait.weight < 1. && gait.fast > 0.);
        let last = (gait.weight, gait.fast);
        gait.approach(false, false, 0.);
        assert_eq!(last, (gait.weight, gait.fast));
        for _ in 0..10 {
            gait.approach(false, false, 0.05);
        }
        assert_eq!((gait.weight, gait.fast), (0., 0.));
        assert_eq!(coat_tag(Vec2::ZERO, 0., 0.).0, 0);
        assert_eq!(foot_tag(Vec2::ZERO).0, 0);
        let flick = coat_tag(Vec2::new(-0.35, 1.2), 0.5, -1.);
        let mouth = face_tag(flick.clone(), 1., -1., 1.);
        assert_eq!(flick.0 >> 28, 9);
        assert_eq!(mouth.0 >> 28, 9);
        assert_eq!(flick.0 & 0x00fc_fefe, mouth.0 & 0x00fc_fefe);
        assert_eq!(mouth.0 & 0x0003_0101, 0x0003_0101);
        assert_eq!((mouth.0 >> 24) & 15, 15 ^ 3);
        assert_eq!(
            coat_tag(Vec2::new(-4., 4.), -1., 1.).0.to_le_bytes(),
            [130, 126, 132, 12]
        );
        assert!(expression(0.074, 0, false) > 0.99);
        assert!(expression(0.4, 0, false).abs() < 1e-5);
        assert!(expression(1.72, 0, false) < -0.9);
    }

    #[test]
    fn wind_lags_then_settles_at_any_lod_tick() {
        let mut full = CoatMotion::default();
        let mut slow = CoatMotion::default();
        for _ in 0..6 {
            full.tag(Vec2::X, 0.8, 0., 1. / 60.);
        }
        slow.tag(Vec2::X, 0.8, 0., 0.1);
        assert!(full.current.distance(slow.current) < 1e-5);
        assert!(full.current.x > 0. && full.current.x < 0.95);
        let previous = full.current;
        full.tag(Vec2::ZERO, 0., 0., 0.);
        assert_eq!(previous, full.current);
        assert_eq!(full.tag(Vec2::ZERO, 0., 0., 1.).0, 0);
        assert_eq!(full.current, Vec3::ZERO);
    }

    #[test]
    fn fear_and_relief_have_opposite_signals_and_allow_blinking() {
        let mut display = Display::default();
        display.approach(Mood::Afraid, 0.5);
        assert!(display.ears < -0.9 && display.lid < 0. && display.tail < 0.);
        let blink = display.face(MeshTag(0), 1., 0.8);
        assert_eq!(((blink.0 >> 24) & 15) ^ 3, 15);
        display.approach(Mood::Content, 1.);
        assert!(display.tail > 0. && display.lid > 0.45);
        display.approach(Mood::Alert, 0.5);
        assert!(display.ears > 0.9 && display.pitch < 0.);
    }

    fn weights(m: &Mesh) -> impl Iterator<Item = f32> + '_ {
        let Some(VertexAttributeValues::Float32x4(colors)) = m.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("missing motion weights")
        };
        colors.iter().map(|rgba| rgba[3])
    }

    #[test]
    fn weights_separate_legs_lids_and_soft_tissue() {
        for species in Species::ALL {
            let raw = mesh::build_species(species, 0);
            assert!(weights(&raw.head).any(|c| c > 3. && c < 4.));
            if species != Species::Dog {
                assert!(weights(&raw.head).any(|c| c > 4.), "{species:?}");
            }
            assert!(weights(&raw.body).any(|c| c > 0. && c < 1.));
            for (i, leg) in raw.legs.iter().enumerate() {
                let kind = if raw.wings.is_some() { 2. } else { i as f32 };
                let height = raw.rig.leg_pivots[i * raw.rig.leg_pivots.len() / 2].y;
                assert!(
                    weights(leg).all(|c| (c + kind * 2. + height).abs() < 0.00001),
                    "{species:?}"
                );
            }
            for m in [&raw.body, &raw.head, &raw.tail]
                .into_iter()
                .chain(raw.wings.iter().flatten())
            {
                assert!(weights(m).all(|c| (0.0..=6.0).contains(&c)));
            }
            if species == Species::Lion {
                assert!(weights(&raw.head).any(|c| (0.14..0.5).contains(&c)));
                assert!(weights(&raw.body).any(|c| (0.14..0.5).contains(&c)));
            }
            if let Some(wings) = raw.wings {
                for wing in wings {
                    assert!(weights(&wing).any(|c| c > 5.02));
                    assert!(weights(&wing).any(|c| c == 0.));
                }
            }
        }
    }
}
