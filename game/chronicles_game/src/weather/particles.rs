//! A single translucent mesh. Particle paths are seeded in world cells so
//! panning across a bank does not drag the rain along with the camera.
use super::*;
use bevy::render::{mesh::PrimitiveTopology, view::NoFrustumCulling};
use std::f32::consts::TAU;

#[derive(Component)]
pub(super) struct Precipitation;

pub(super) fn setup(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.spawn((
        Precipitation,
        Name::new("Rain, snow and lightning"),
        Mesh3d::default(),
        MeshMaterial3d(materials.add(StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            unlit: true,
            fog_enabled: false,
            ..default()
        })),
        Visibility::Hidden,
        NoFrustumCulling,
        bevy::pbr::NotShadowCaster,
    ));
}

#[derive(Default)]
struct Brush {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}
impl Brush {
    fn vertex(&mut self, p: Vec3, color: Vec4) {
        self.positions.push(p.to_array());
        self.colors.push(color.to_array());
    }
    fn streak(&mut self, a: Vec3, b: Vec3, width: Vec3, tint: Vec4, tail: f32) {
        let dim = tint.with_w(tint.w * tail);
        let i = self.positions.len() as u32;
        self.vertex(a - width, tint);
        self.vertex(a + width, tint);
        self.vertex(b + width, dim);
        self.vertex(b - width, dim);
        self.indices.extend_from_slice(&[i,i+1,i+2,i+2,i+3,i]);
    }
    fn flake(&mut self, p: Vec3, right: Vec3, up: Vec3, tint: Vec4) {
        let rim = tint.with_w(0.);
        let d = (right + up) * std::f32::consts::FRAC_1_SQRT_2;
        let e = (up - right) * std::f32::consts::FRAC_1_SQRT_2;
        let center = self.positions.len() as u32;
        self.vertex(p,tint);
        for (k, arm) in [right,d,up,e,-right,-d,-up,-e].into_iter().enumerate() {
            self.vertex(p+arm,rim);
            let a = center+1+k as u32;
            let b = if k==7 {center+1} else {a+1};
            self.indices.extend_from_slice(&[center,a,b]);
        }
    }
    fn mesh(self) -> Mesh {
        let count = self.positions.len();
        // Made anew in every picture: it moves to the renderer, uncopied.
        Mesh::new(
            PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::RENDER_WORLD,
        )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(bevy::render::mesh::Indices::U32(self.indices))
    }
}

#[test]
fn rain_and_snow_share_vertices_without_changing_triangles() {
    let mut m = Brush::default();
    m.streak(Vec3::ZERO,Vec3::Y,Vec3::X,Vec4::ONE,0.);
    m.flake(Vec3::ZERO,Vec3::X,Vec3::Y,Vec4::ONE);
    assert_eq!(m.positions.len(), 4+9);
    assert_eq!(m.positions.len(),m.colors.len());
    assert_eq!(&m.indices[..6], &[0,1,2,2,3,0]);
    assert_eq!(m.indices.len(),6+8*3);
    assert_eq!(&m.indices[27..], &[4,12,5]);
    for tri in m.indices[6..].chunks_exact(3) {
        let point = |i:u32| Vec3::from_array(m.positions[i as usize]);
        assert_eq!(tri[0],4);
        assert!(point(tri[1]).cross(point(tri[2])).z>0.);
        assert_eq!(m.colors[tri[1] as usize][3],0.);
    }
}

struct Field<'a> {
    center: Vec2,
    eye: &'a Transform,
    control: &'a direct::Control,
    weather: &'a Weather,
    height: f32,
    day: f32,
    portrait_lens: bool,
}
impl Field<'_> {
    fn shower(&self, m: &mut Brush, snow: bool, amount: f32) {
        if amount < 0.015 {
            return;
        }
        let t = self.weather.time;
        let extent = (self.height * 1.53 + 6.).min(44.);
        let step = if self.height > 16. {
            0.76
        } else if self.height > 7. {
            0.38
        } else {
            0.24
        };
        let radius = (extent / step).ceil() as i32;
        let origin = (self.center / step).floor().as_ivec2();
        let right = *self.eye.right();
        let up = *self.eye.up();
        let air = self.weather.air(self.center, t)+vortex(self.weather.storm,self.center)*0.13;
        let wind = air * (0.55 + self.weather.rain() * 0.97);
        let brightness = 0.50 + 0.5 * self.day;
        let region = land();
        let forward = self.eye.forward();
        for j in origin.y - radius..=origin.y + radius {
            for i in origin.x - radius..=origin.x + radius {
                let rand = |key| region.hash(i, j, key);
                let fade = smooth((amount - rand(6051)) * 6.);
                if fade == 0. {
                    continue;
                }
                let speed = if snow {
                    0.67 + rand(6053) * 0.75
                } else {
                    7.5 + rand(6053) * 4.
                };
                let phase = (rand(6052) + t * speed / 8.).fract();
                let h = 8. * (1. - phase);
                let mut q = Vec2::new(i as f32 + rand(6054), j as f32 + rand(6055)) * step;
                q -= wind * h / speed * if snow { 0.48 } else { 1. };
                if snow {
                    let angle = TAU * rand(6056) + t * 1.53;
                    q += Vec2::new(angle.sin(), (angle * 0.85).cos()) * 0.24;
                }
                let edge = smooth((extent - q.distance(self.center)) * 0.48);
                if edge == 0. {
                    continue;
                }
                // Whatever is off to the side is so at any height, and need
                // not ask for the ground, which is most of the work.
                let flat = (q - self.eye.translation.xz()).extend(0.).xzy();
                let ahead = forward.dot(flat) + forward.y.abs() * 30.;
                let widest = if self.portrait_lens {
                    ahead * 0.81
                } else {
                    self.height
                };
                if ahead < 0.3 || flat.dot(right).abs() > widest * 1.36 {
                    continue;
                }
                let floor = self.control.floor(q.x,q.y,true);
                let p = Vec3::new(q.x, floor + h, q.y);
                let delta = p - self.eye.translation;
                let depth = forward.dot(delta);
                if depth < 0.3 {
                    continue;
                }
                let height = if self.portrait_lens {
                    depth * 0.81
                } else {
                    self.height
                };
                if delta.dot(up).abs() > height * 0.59 || delta.dot(right).abs() > height * 1.36 {
                    continue;
                }
                let scale = (height / 9.).clamp(0.52, 2.1);
                let opacity = fade * edge * smooth(phase * 9.) * brightness;
                if snow {
                    let r = (0.024 + 0.047 * rand(6057)) * scale;
                    let alpha = opacity * (0.54 + 0.46 * rand(6058)) * smooth(h * 3.);
                    m.flake(p, right * r, up * r, Vec4::new(0.93, 0.98, 1., alpha));
                } else {
                    let tail = Vec3::new(-wind.x, speed, -wind.y) * (0.023 + rand(6057) * 0.022);
                    let width = right * scale * (0.0032 + 0.0045 * rand(6058));
                    let alpha = opacity * (0.22 + 0.30 * rand(6059));
                    m.streak(p, p + tail, width, Vec4::new(0.65, 0.82, 0.97, alpha), 0.);
                    if h < 0.24 {
                        let at = p - Vec3::Y * (h - 0.025);
                        let r = 0.047 * scale;
                        m.flake(
                            at,
                            right * r,
                            up * r * 0.68,
                            Vec4::new(0.80, 0.91, 1., opacity * 0.82),
                        );
                    }
                }
            }
        }
    }

    fn lightning(&self, m: &mut Brush) {
        let w = self.weather;
        if w.flash < 0.035 {
            return;
        }
        let right = *self.eye.right();
        let front = self.eye.forward().xz().normalize_or_zero();
        let q = self.center
            + front * self.height * 0.10
            + right.xz() * self.height * (0.40 - land().hash(w.serial, 5, 600) * 0.8);
        let root = Vec3::new(
            q.x,
            self.control.floor(q.x,q.y,true),
            q.y,
        );
        let size = self.height.clamp(5., 24.);
        // Displace progressively shorter spans. Broad bends stay continuous
        // while the finer forks get narrower towards their ends.
        let arc = |m: &mut Brush, base: Vec3, span: Vec3, width: f32, seed: i32| {
            let mut offsets = [0.; 65];
            let mut stride = 32;
            while stride > 0 {
                for j in (stride..64).step_by(2 * stride) {
                    let random = land().hash(j as i32, seed, 602) - 0.5;
                    offsets[j] = (offsets[j - stride] + offsets[j + stride]) * 0.5
                        + random * span.length() * 0.014 * stride as f32;
                }
                stride /= 2;
            }
            let mut a = base;
            for (j, offset) in offsets.iter().enumerate().skip(1) {
                let t = j as f32 / 64.;
                let b = base + span * t + right * *offset;
                let taper = if seed == w.serial { 1. } else { 1. - t * 0.87 };
                let half = size * width * taper;
                let line = right * half;
                for (scale, alpha) in [(9., 0.055), (3., 0.22), (1., 1.)] {
                    let color = if scale == 1. {
                        Vec3::new(0.91, 0.98, 1.)
                    } else {
                        Vec3::new(0.37, 0.57, 1.)
                    };
                    m.streak(
                        a,
                        b,
                        line * scale,
                        color.extend((w.flash * alpha * 1.5).min(1.)),
                        1.,
                    );
                }
                a = b;
            }
            offsets
        };
        let span = size * (Vec3::Y * 1.33 + right * 0.17);
        let offsets = arc(m, root, span, 0.0022, w.serial);
        for (k, j) in [11, 17, 23, 33, 41].into_iter().enumerate() {
            let at = root + span * (j as f32 / 64.) + right * offsets[j];
            let seed = w.serial.wrapping_add(1 + k as i32);
            let dir = if k % 2 == 0 { 1. } else { -1. };
            let spread = 0.103 + land().hash(seed, 2, 720) * 0.19;
            let length = 0.14 + land().hash(seed, 5, 718) * 0.14;
            arc(
                m,
                at,
                size * (right * dir * spread - Vec3::Y * length),
                0.00125,
                seed,
            );
        }
        m.flake(
            root,
            right * size * 0.092,
            *self.eye.up() * size * 0.057,
            Vec4::new(0.62, 0.81, 1., w.flash * 0.74),
        );
    }
}

pub(super) fn draw(
    w: Res<Weather>,
    view: Res<viewpoint::View>,
    control: Res<direct::Control>,
    day: Res<daylight::Day>,
    camera: Single<(&Transform, &Projection), water_view::mirror::MainCamera>,
    mut emitter: Single<(&mut Mesh3d, &mut Visibility), With<Precipitation>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (mesh, visible) = &mut *emitter;
    if control.cave.is_some() || view.portrait() || w.rain().max(w.snow()).max(w.flash) < 0.015 {
        **visible = Visibility::Hidden;
        return;
    }
    let (eye, lens) = *camera;
    let height = match lens {
        Projection::Orthographic(o) => o.area.height().max(4.),
        _ => 12.,
    };
    let field = Field {
        center: w.focus.unwrap_or_default(),
        eye,
        control: &control,
        weather: &w,
        height,
        day: day.light,
        portrait_lens: matches!(lens, Projection::Perspective(_)),
    };
    let mut m = Brush::default();
    field.shower(&mut m, false, w.rain());
    field.shower(&mut m, true, w.snow());
    field.lightning(&mut m);
    if m.positions.is_empty() {
        **visible = Visibility::Hidden;
        return;
    }
    **visible = Visibility::Visible;
    if mesh.0 == Handle::default() {
        mesh.0 = meshes.add(m.mesh());
    } else {
        meshes.insert(mesh.0.id(), m.mesh());
        // Insert reports Added; Modified frees what the card had before.
        let _ = meshes.get_mut(&mesh.0);
    }
}
