//! A fort of stakes that the leader of the other side has put up before the
//! town: four walls, a gate in the one that looks at it, tents inside, and
//! the ram that is brought to it.
use super::*;
use chronicles_build::town::Town;
use chronicles_core::WalkRect;
use chronicles_mind::era::Age;

/// Half as wide as the fort, and as its gate.
const HALF: f32 = 8.6;
const GATE: f32 = 1.6;
const HIGH: f32 = 2.7;
/// Seconds between two blows of the ram.
const SWING: f32 = 2.6;

pub(crate) struct Fort {
    pub at: Vec2,
    /// From the middle to the gate, along one of the axes.
    out: Vec2,
    /// Where those who come against it form up. There is a way to it.
    pub muster: Vec2,
    /// What one cannot walk through, and the gate while it is shut.
    walls: Vec<WalkRect>,
    door: WalkRect,
    shut: bool,
    down: bool,
    /// How much of the gate is left, and where the ram is in its swing.
    whole: f32,
    swing: f32,
    /// How far the ram has still to come.
    comes: f32,
    pub age: f32,
}

fn rect(a: Vec2, b: Vec2, thick: f32) -> WalkRect {
    let (lo, hi) = (a.min(b) - thick, a.max(b) + thick);
    WalkRect {
        min: ground(lo),
        max: ground(hi),
    }
}

impl Fort {
    fn new(at: Vec2) -> Self {
        let out = if at.x.abs() > at.y.abs() {
            Vec2::new(-at.x.signum(), 0.)
        } else {
            Vec2::new(0., -at.y.signum())
        };
        let side = out.perp();
        let corner = |a: f32, b: f32| at + out * a * HALF + side * b * HALF;
        let post = |b: f32| at + out * HALF + side * b * GATE;
        let thick = 0.35;
        Self {
            at,
            out,
            muster: at + out * (HALF + FIELD),
            walls: vec![
                rect(corner(-1., -1.), corner(-1., 1.), thick),
                rect(corner(-1., -1.), corner(1., -1.), thick),
                rect(corner(-1., 1.), corner(1., 1.), thick),
                rect(corner(1., -1.), post(-1.), thick),
                rect(post(1.), corner(1., 1.), thick),
            ],
            door: rect(post(-1.), post(1.), thick),
            shut: false,
            down: false,
            whole: 1.,
            swing: 0.,
            comes: 1.,
            age: 0.,
        }
    }

    /// Flat and open ground outside, with room before the gate.
    pub fn finds(control: &direct::Control, town: &Town, seed: u64) -> Option<Self> {
        let most = terrain::LIMIT as f32 / 10. - HALF - 4.;
        let least = (town.reach as f32 + HALF + 26.).min(most - 6.);
        let area = &control.area;
        let turn = unit(seed, 0xF027, 1) * std::f32::consts::TAU;
        let mut all: Vec<(f32, Vec2)> = Vec::new();
        for r in 0..4 {
            let far = least + (most - least).min(30.) * r as f32 / 3.;
            for k in 0..24 {
                let way = Vec2::from_angle(turn + k as f32 * std::f32::consts::TAU / 24.);
                let at = (way * far).round();
                if at.abs().max_element() > most {
                    continue;
                }
                let f = Self::new(at);
                let field = f.gate() + f.out * FIELD * 0.6;
                let high = |p: Vec2| control.earth.height(p.x, p.y);
                let mut bad = 0.;
                for x in -3..=3 {
                    for z in -3..=3 {
                        let d = Vec2::new(x as f32, z as f32);
                        bad += f32::from(u8::from(!area.open(ground(at + d * 2.7))));
                        bad += 0.5 * f32::from(u8::from(!area.open(ground(field + d * 3.2))));
                    }
                }
                let slope = [Vec2::X, Vec2::Y]
                    .map(|d| (high(at + d * HALF) - high(at - d * HALF)).abs())
                    .into_iter()
                    .fold(0., f32::max);
                all.push((bad + 3. * slope, at));
            }
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        // From the square, as it is where everybody meets, or from a gate.
        let square = (0..60).map(|k| Vec2::from_angle(k as f32 * 0.9) * 0.4 * k as f32);
        let gates = town.gates.iter().map(|g| Vec2::from(*g));
        let gates = gates.flat_map(|g| [0.9, 1.12, 0.7].map(|k| g * k));
        let roomy = |p: &Vec2| room(area, *p, Vec2::ZERO, 6).len() == 6;
        let mut starts = gates.chain(square).filter(|p| area.open(ground(*p)));
        let from = ground(starts.find(roomy)?);
        let leads = |a: GroundPoint, b: Vec2| {
            let b = ground(b);
            area.open(b) && area.route_far(a, b).is_some()
        };
        // Where there is less room fewer stand in the first rows.
        let tries = all.iter().take(10).map(|(_, at)| (*at, 12));
        let tries = tries.chain(all.iter().map(|(_, at)| (*at, 6)));
        tries.into_iter().find_map(|(at, many)| {
            let mut f = Self::new(at);
            let side = f.out.perp();
            let spots = [0., -5., 5., -10.].into_iter().flat_map(|d| {
                [0., -4., 4., -8., 8.].map(|s| f.gate() + f.out * (FIELD + d) + side * s)
            });
            // Room for a whole troop, and a way on to the gate.
            let wide = |p: &Vec2| room(area, *p, f.gate(), many).len() == many;
            let mut spots = spots.filter(|p| area.open(ground(*p))).filter(wide).take(2);
            f.muster = spots.find(|p| leads(from, *p) && leads(ground(*p), f.before()))?;
            Some(f)
        })
    }

    pub fn gate(&self) -> Vec2 {
        self.at + self.out * HALF
    }

    /// Where they come out.
    pub fn before(&self) -> Vec2 {
        self.gate() + self.out * 3.
    }

    pub fn holds(&self, p: Vec2) -> bool {
        (p - self.at).abs().max_element() < HALF - 0.3
    }

    /// Where the men at the ram stand.
    pub fn ram(&self) -> Vec2 {
        self.gate() + self.out * (3.4 + 9. * self.comes)
    }

    pub fn broken(&self) -> bool {
        self.whole <= 0.
    }

    /// The walls stay where they are, whatever is built or dug elsewhere.
    pub fn stands(&self, control: &mut direct::Control) {
        let all = &mut control.area.obstacles;
        for r in self.walls.iter().chain(self.shut.then_some(&self.door)) {
            if !all.contains(r) {
                all.push(*r);
            }
        }
    }

    pub fn shuts(&mut self, control: &mut direct::Control) {
        self.shut = true;
        self.stands(control);
    }

    pub fn opens(&mut self, control: &mut direct::Control) {
        self.down |= self.shut;
        self.shut = false;
        control.area.obstacles.retain(|r| *r != self.door);
    }

    pub fn falls(&mut self, control: &mut direct::Control) {
        self.shut = false;
        let gone = |r: &WalkRect| *r == self.door || self.walls.contains(r);
        control.area.obstacles.retain(|r| !gone(r));
    }

    /// The ram, with so many of the hands it needs. Whether it strikes now.
    pub fn rams(&mut self, dt: f32, hands: f32, seconds: f32) -> bool {
        self.comes = (self.comes - dt * hands.min(1.) / 7.).max(0.);
        if self.comes > 0. || hands <= 0. {
            return false;
        }
        self.whole -= dt * hands.min(1.4) / seconds;
        let was = self.swing;
        self.swing += dt / SWING * (0.6 + 0.4 * hands.min(1.4));
        was.fract() < 0.72 && self.swing.fract() >= 0.72
            || self.swing.floor() > was.floor() && was.fract() < 0.72
    }

    /// How far the ram is from where it hangs, forward and back.
    fn reach(&self) -> f32 {
        let t = self.swing.fract();
        if t < 0.55 {
            // Slowly back, and then all at once.
            -0.9 * (t / 0.55 * std::f32::consts::FRAC_PI_2).sin()
        } else if t < 0.72 {
            let k = (t - 0.55) / 0.17;
            -0.9 + 1.55 * k * k
        } else {
            0.65 * (1. - (t - 0.72) / 0.28)
        }
    }
}

fn join(all: Vec<Mesh>) -> Mesh {
    let mut all = all.into_iter();
    let mut out = all.next().expect("a mesh of something");
    for m in all {
        let _ = out.merge(&m);
    }
    out
}

fn stake(at: Vec3, high: f32, thick: f32, lean: Quat) -> [Mesh; 2] {
    let shaft = Cylinder::new(thick, high).mesh().resolution(7).build();
    let tip = Cone::new(thick, 0.34).mesh().resolution(7).build();
    let place = |m: Mesh, y: f32| {
        m.translated_by(Vec3::Y * y)
            .rotated_by(lean)
            .translated_by(at)
    };
    [
        place(shaft, 0.5 * high - 0.3),
        place(tip, high - 0.3 + 0.17),
    ]
}

/// The walls, seen from the middle of the fort. `floor` is how high the
/// ground is there.
fn walls(out: Vec2, floor: impl Fn(Vec2) -> f32) -> Mesh {
    let side = out.perp();
    let mut all = Vec::new();
    let mut line = |a: Vec2, b: Vec2, key: u64| {
        let n = (a.distance(b) / 0.27).ceil() as usize;
        for k in 0..=n {
            let own = |s: u64| unit(key, k as u64, s);
            let p = a.lerp(b, k as f32 / n as f32);
            let at = Vec3::new(p.x, floor(p), p.y);
            let lean = Quat::from_euler(
                EulerRot::XYZ,
                0.06 * (own(1) - 0.5),
                own(2) * 3.,
                0.06 * (own(3) - 0.5),
            );
            all.extend(stake(at, HIGH + 0.5 * own(4), 0.115 + 0.03 * own(5), lean));
        }
        // Two beams that hold them together.
        let long = a.distance(b);
        for y in [0.7, 1.9] {
            let (u, v) = (floor(a) + y, floor(b) + y);
            let way = Vec3::new(b.x - a.x, v - u, b.y - a.y);
            let turn = Quat::from_rotation_arc(Vec3::X, way.normalize_or(Vec3::X));
            let mid = Vec3::new(0.5 * (a.x + b.x), 0.5 * (u + v), 0.5 * (a.y + b.y));
            let inward = -mid.with_y(0.).normalize_or_zero() * 0.17;
            let beam = Mesh::from(Cuboid::new(long, 0.12, 0.09));
            all.push(beam.rotated_by(turn).translated_by(mid + inward));
        }
    };
    let corner = |a: f32, b: f32| (out * a + side * b) * HALF;
    let post = |b: f32| out * HALF + side * b * GATE;
    line(corner(-1., -1.), corner(-1., 1.), 1);
    line(corner(-1., -1.), corner(1., -1.), 2);
    line(corner(-1., 1.), corner(1., 1.), 3);
    line(corner(1., -1.), post(-1.), 4);
    line(post(1.), corner(1., 1.), 5);
    // The frame of the gate.
    for b in [-1., 1.] {
        let p = post(b);
        let up = Mesh::from(Cuboid::new(0.34, HIGH + 1.4, 0.34));
        all.push(up.translated_by(Vec3::new(p.x, floor(p) + 0.5 * HIGH + 0.3, p.y)));
    }
    let p = post(0.);
    let turn = Quat::from_rotation_arc(Vec3::X, Vec3::new(side.x, 0., side.y));
    let over = Mesh::from(Cuboid::new(2. * GATE + 0.8, 0.3, 0.36));
    let top = floor(p) + HIGH + 0.55;
    all.push(
        over.rotated_by(turn)
            .translated_by(Vec3::new(p.x, top, p.y)),
    );
    join(all)
}

/// Tents along the back wall.
fn tents(out: Vec2, floor: impl Fn(Vec2) -> f32) -> Mesh {
    let side = out.perp();
    let spots = [(-0.52, -0.55, 1.7), (-0.60, 0., 2.2), (-0.52, 0.55, 1.7)];
    let all = spots.map(|(a, b, r)| {
        let p = (out * a + side * b) * HALF;
        let cone = Cone::new(r, 1.35 * r).mesh().resolution(9).build();
        cone.translated_by(Vec3::new(p.x, floor(p) + 0.66 * r, p.y))
    });
    join(all.into())
}

/// One wing of the gate, hung at its left edge and reaching along x.
fn wing() -> Mesh {
    let mut all = Vec::new();
    for k in 0..6 {
        let wide = GATE / 6.;
        let plank = Mesh::from(Cuboid::new(wide - 0.02, HIGH - 0.1, 0.09));
        all.push(plank.translated_by(Vec3::new((k as f32 + 0.5) * wide, 0.5 * HIGH, 0.)));
    }
    for y in [0.5, HIGH - 0.6] {
        let beam = Mesh::from(Cuboid::new(GATE - 0.05, 0.16, 0.08));
        all.push(beam.translated_by(Vec3::new(0.5 * GATE, y, -0.08)));
    }
    join(all)
}

/// The log and the frame it hangs in; the way to the gate is -z.
fn ram() -> [Mesh; 2] {
    let along = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let log = Cylinder::new(0.21, 4.2).mesh().resolution(12).build();
    let tip = Cone::new(0.25, 0.5).mesh().resolution(12).build();
    let log = join(vec![
        log.rotated_by(along).translated_by(Vec3::Y * 0.95),
        tip.rotated_by(along)
            .translated_by(Vec3::new(0., 0.95, -2.3)),
    ]);
    let mut all = Vec::new();
    for z in [-0.9, 1.3] {
        for x in [-1., 1.] {
            let leg = Mesh::from(Cuboid::new(0.12, 2.35, 0.12));
            let lean = Quat::from_rotation_z(0.22 * x);
            all.push(
                leg.rotated_by(lean)
                    .translated_by(Vec3::new(0.52 * x, 1.05, z)),
            );
            let wheel = Cylinder::new(0.34, 0.09).mesh().resolution(14).build();
            let turn = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
            all.push(
                wheel
                    .rotated_by(turn)
                    .translated_by(Vec3::new(0.92 * x, 0.34, z)),
            );
        }
        let rope = Mesh::from(Cuboid::new(0.05, 1.05, 0.05));
        all.push(rope.translated_by(Vec3::new(0., 1.62, z)));
    }
    let ridge = Mesh::from(Cuboid::new(0.16, 0.16, 2.9));
    all.push(ridge.translated_by(Vec3::new(0., 2.16, 0.2)));
    for x in [-1., 1.] {
        let beam = Mesh::from(Cuboid::new(0.12, 0.12, 2.9));
        all.push(beam.translated_by(Vec3::new(0.74 * x, 0.42, 0.2)));
    }
    [log, join(all)]
}

#[derive(Component)]
pub(crate) struct Raised(Vec2, IVec2);

#[derive(Component, Clone, Copy)]
pub(crate) enum Part {
    /// 1 or -1.
    Wing(f32),
    Ram,
    Log,
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub(crate) fn show(
    mut commands: Commands,
    host: Res<Host>,
    control: Option<Res<direct::Control>>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    old: Query<(Entity, &Raised)>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility)>,
    (time, mut fallen): (Res<Time>, Local<f32>),
) {
    let Some(control) = control else { return };
    let fort = host.fort.as_ref();
    let same = |r: &Raised| fort.is_some_and(|f| f.at == r.0) && r.1 == control.origin;
    let mut there = false;
    for (e, r) in &old {
        if same(r) && !there {
            there = true;
        } else {
            commands.entity(e).despawn();
        }
    }
    let Some(fort) = fort else {
        *fallen = 0.;
        return;
    };
    let mid = fort.at - control.origin.as_vec2();
    let floor = |p: Vec2| control.floor(mid.x + p.x, mid.y + p.y, false);
    let side = fort.out.perp();
    // -z looks into the fort.
    let turn = Quat::from_rotation_arc(Vec3::Z, Vec3::new(fort.out.x, 0., fort.out.y));
    if there {
        *fallen = if fort.down {
            (*fallen + time.delta_secs() * 1.7).min(1.)
        } else {
            0.
        };
        for (part, mut t, mut seen) in &mut parts {
            let to = match *part {
                Part::Wing(s) => {
                    let p = fort.out * HALF + side * s * GATE;
                    let hung = Vec3::new(p.x, floor(p), p.y);
                    let along = Vec3::new(-side.x * s, 0., -side.y * s);
                    let base = Quat::from_rotation_arc(Vec3::X, along);
                    // Open they stand back against the wall inside.
                    let into = -Vec3::new(fort.out.x, 0., fort.out.y);
                    let open = if fort.shut || fort.down { 0. } else { 1.9 };
                    let way = along.cross(into).y.signum();
                    // Broken it lies down inwards, about its foot.
                    let drop = Quat::from_axis_angle(-along * way, 1.5 * *fallen * *fallen);
                    Transform::from_translation(hung + Vec3::Y * 0.06 * *fallen)
                        .with_rotation(drop * Quat::from_rotation_y(way * open) * base)
                }
                Part::Ram => {
                    let shown = matches!(host.phase, Phase::Ram | Phase::Storm | Phase::Spoils);
                    seen.set_if_neq(if shown {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    });
                    let p = fort.out * (HALF + 2.9 + 9. * fort.comes);
                    Transform::from_xyz(p.x, floor(p), p.y).with_rotation(turn)
                }
                Part::Log => Transform::from_xyz(0., 0., -fort.reach()),
            };
            t.set_if_neq(to);
        }
        return;
    }
    let mut paint = |r: f32, g: f32, b: f32, two: bool| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 0.92,
            reflectance: 0.2,
            double_sided: two,
            cull_mode: if two {
                None
            } else {
                Some(bevy::render::render_resource::Face::Back)
            },
            ..default()
        })
    };
    let age = skin::age();
    let wood = paint(0.27, 0.18, 0.105, false);
    let bright = paint(0.38, 0.26, 0.155, false);
    let cloth = match age {
        Age::Stone => paint(0.42, 0.31, 0.21, true),
        _ => paint(0.66, 0.60, 0.47, true),
    };
    let [log, frame] = ram();
    commands
        .spawn((
            Raised(fort.at, control.origin),
            Transform::from_xyz(mid.x, 0., mid.y),
            Visibility::default(),
            Name::new("Fort"),
        ))
        .with_children(|f| {
            f.spawn((
                Mesh3d(meshes.add(walls(fort.out, floor))),
                MeshMaterial3d(wood.clone()),
            ));
            f.spawn((
                Mesh3d(meshes.add(tents(fort.out, floor))),
                MeshMaterial3d(cloth),
            ));
            let leaf = meshes.add(wing());
            for s in [-1., 1.] {
                f.spawn((
                    Part::Wing(s),
                    Mesh3d(leaf.clone()),
                    MeshMaterial3d(bright.clone()),
                    Transform::default(),
                ));
            }
            f.spawn((
                Part::Ram,
                Mesh3d(meshes.add(frame)),
                MeshMaterial3d(wood),
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_child((
                Part::Log,
                Mesh3d(meshes.add(log)),
                MeshMaterial3d(bright),
                Transform::default(),
                Visibility::default(),
            ));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gate_shuts_breaks_and_leaves_a_way_in() {
        let mut control = direct::Control::default();
        let before = control.area.obstacles.len();
        for at in [Vec2::new(90., 10.), Vec2::new(-20., -88.)] {
            let f = Fort::new(at);
            assert!(f.gate().length() < at.length(), "it looks at the town");
            f.stands(&mut control);
            f.stands(&mut control);
            assert_eq!(control.area.obstacles.len(), before + 5);
            let shut = |c: &direct::Control| {
                c.area.obstacles[before..]
                    .iter()
                    .any(|r| r.contains(ground(f.gate())))
            };
            assert!(!shut(&control));
            assert!(
                f.walls
                    .iter()
                    .any(|r| r.contains(ground(f.at - f.out * HALF)))
            );
            let mut f = Fort::new(at);
            f.shuts(&mut control);
            assert!(control.area.obstacles.contains(&f.door));
            let (mut hits, mut t) = (0, 0.);
            while !f.broken() {
                hits += u32::from(f.rams(0.05, 1., 24.));
                t += 0.05;
                assert!(t < 60.);
            }
            assert!((8..=14).contains(&hits) && t > 24., "{hits} in {t}");
            f.opens(&mut control);
            assert!(!control.area.obstacles.contains(&f.door));
            f.falls(&mut control);
            assert_eq!(control.area.obstacles.len(), before);
        }
    }

    #[test]
    fn nothing_of_it_is_an_empty_mesh() {
        let flat = |_: Vec2| 0.;
        let [log, frame] = ram();
        for m in [
            walls(Vec2::X, flat),
            tents(Vec2::X, flat),
            wing(),
            log,
            frame,
        ] {
            assert!(
                (40..40_000).contains(&m.count_vertices()),
                "{}",
                m.count_vertices()
            );
        }
    }
}
