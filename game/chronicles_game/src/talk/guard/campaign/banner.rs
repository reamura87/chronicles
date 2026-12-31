//! The banners of the two sides: a small one on the back of everybody, and a
//! large one with whoever leads them and those who go beside them.
use super::*;
use bevy::render::{
    mesh::{Indices, PrimitiveTopology},
    render_asset::RenderAssetUsages,
};

/// Every so many of them carries a large one.
const EACH: usize = 6;
const POLE: Color = Color::srgb(0.30, 0.20, 0.12);

/// Two colours and a figure that belong to one town.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Arms {
    ground: Vec3,
    figure: Vec3,
    kind: u32,
}

const DYES: [[f32; 3]; 6] = [
    [0.55, 0.05, 0.05],
    [0.05, 0.13, 0.42],
    [0.04, 0.26, 0.10],
    [0.62, 0.40, 0.05],
    [0.26, 0.05, 0.30],
    [0.03, 0.03, 0.035],
];

/// The arms of a town, never the colour of `other`.
pub(super) fn arms(name: &str, other: Option<Arms>) -> Arms {
    let key = chronicles_mind::rand::hash_str(name);
    let mut k = (key % DYES.len() as u64) as usize;
    if other.is_some_and(|o| o.ground == Vec3::from(DYES[k])) {
        k = (k + 1) % DYES.len();
    }
    let gold = Vec3::new(0.80, 0.60, 0.16);
    let white = Vec3::new(0.82, 0.80, 0.72);
    Arms {
        ground: DYES[k].into(),
        figure: if k == 3 || key >> 9 & 1 == 0 {
            white
        } else {
            gold
        },
        kind: (key >> 17) as u32 % 6,
    }
}

impl Arms {
    pub(super) fn color(&self, ground: bool) -> Color {
        let c = if ground { self.ground } else { self.figure };
        Color::linear_rgb(c.x, c.y, c.z)
    }

    /// What is at a point of the cloth, both from 0 to 1, y downwards.
    fn at(&self, x: f32, y: f32) -> Vec3 {
        let (u, v) = (x - 0.45, y - 0.5);
        let on = match self.kind {
            0 => u.abs() < 0.09 || v.abs() < 0.13,
            1 => (u + 0.72 * v).abs() < 0.12,
            2 => (0.18..0.34).contains(&u.hypot(0.8 * v)),
            3 => (0.33..0.67).contains(&y),
            4 => (u.abs() * 0.9 - v).abs() < 0.11,
            _ => (x < 0.45) != (y < 0.5),
        };
        if on { self.figure } else { self.ground }
    }
}

/// A pole along y with its foot at zero, and the cloth at its end in a
/// swell, `wide` metres of it.
pub(super) fn banner(arms: Arms, [low, high]: [f32; 2], [wide, tall]: [f32; 2]) -> Mesh {
    let (mut at, mut normals, mut colors) = (Vec::new(), Vec::new(), Vec::new());
    let mut index: Vec<u32> = Vec::new();
    let pole = POLE.to_linear().to_vec3();
    let r = if wide > 0.6 { 0.022 } else { 0.012 };
    for k in 0..6 {
        let a = |k: usize| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 6.);
        let n = at.len() as u32;
        for (c, y) in [(a(k), low), (a(k + 1), low), (a(k + 1), high), (a(k), high)] {
            at.push([c.x * r, y, c.y * r]);
            normals.push([c.x, 0., c.y]);
            colors.push(pole.extend(1.).to_array());
        }
        index.extend([n, n + 2, n + 1, n, n + 3, n + 2]);
    }
    let (across, down) = (30_u32, 22_u32);
    let place = |x: f32, y: f32| {
        // Cut like a tail at the free end.
        let end = 1. - 0.24 * (1. - (2. * y - 1.).abs()) * (x > 0.7) as u8 as f32 * (x - 0.7) / 0.3;
        let swell = 0.10 * wide.sqrt() * x * (x * 7.5 + 0.9 * y).sin();
        Vec3::new(
            r + wide * x * end,
            high - 0.03 - tall * y - 0.06 * x * x * tall,
            swell,
        )
    };
    let first = at.len() as u32;
    for i in 0..down {
        for j in 0..across {
            // Each square has a colour of its own, so that edges are sharp.
            let (x0, x1) = (j as f32 / across as f32, (j + 1) as f32 / across as f32);
            let (y0, y1) = (i as f32 / down as f32, (i + 1) as f32 / down as f32);
            let c = arms
                .at(0.5 * (x0 + x1), 0.5 * (y0 + y1))
                .extend(1.)
                .to_array();
            let n = first + 4 * (i * across + j);
            for (x, y) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)] {
                let p = place(x, y);
                let dx = place(x + 0.01, y) - place(x - 0.01, y);
                at.push(p.to_array());
                // Thin cloth is lit from both sides, and by the sky.
                let n = 0.45 * dx.cross(Vec3::Y).normalize_or(Vec3::Z) + Vec3::Y;
                normals.push(n.normalize().to_array());
                colors.push(c);
            }
            index.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, at);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(index));
    mesh
}

#[derive(Component)]
pub(crate) struct Banner {
    of: usize,
    great: bool,
}

/// The four meshes: small and large, of ours and of theirs.
pub(crate) struct Cloths {
    key: (String, String),
    meshes: [[Handle<Mesh>; 2]; 2],
    look: Handle<StandardMaterial>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(crate) fn show(
    mut commands: Commands,
    (host, watch): (Res<Host>, Res<Watch>),
    folk: Option<Res<folk::Folk>>,
    ailing: Res<ailing::Ailing>,
    player: Res<market::Player>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    poses: Query<(&ResidentVisual, &figure::Pose)>,
    mut all: Query<(Entity, &Banner, &mut Transform, &mut Visibility)>,
    mut cloths: Local<Option<Cloths>>,
    time: Res<Time>,
) {
    let out = host.on() || host.phase == Phase::Taken || watch.front.is_some();
    let Some(folk) = folk.filter(|_| out) else {
        for (e, ..) in &all {
            commands.entity(e).despawn();
        }
        return;
    };
    let s = &folk.society;
    let theirs = s.foreign.campaign.as_ref().map(|c| c.town.clone());
    let theirs = theirs
        .or_else(|| s.army.war.as_ref().map(|w| w.town.clone()))
        .or_else(|| s.army.rival.clone())
        .unwrap_or_default();
    let key = (s.realm.name.clone(), theirs);
    if cloths.as_ref().is_none_or(|c| c.key != key) {
        for (e, ..) in &all {
            commands.entity(e).despawn();
        }
        let ours = arms(&key.0, None);
        let both = [ours, arms(&key.1, Some(ours))].map(|a| {
            [
                meshes.add(banner(a, [0., 1.15], [0.40, 0.30])),
                meshes.add(banner(a, [-0.95, 2.05], [1.25, 0.85])),
            ]
        });
        *cloths = Some(Cloths {
            key,
            meshes: both,
            look: materials.add(StandardMaterial {
                base_color: Color::linear_rgb(0.7, 0.7, 0.7),
                perceptual_roughness: 0.85,
                reflectance: 0.2,
                double_sided: false,
                cull_mode: None,
                ..default()
            }),
        });
        return;
    }
    let Some(cloths) = cloths.as_ref() else {
        return;
    };
    let side = |i: usize| {
        let who = folk.mind(i);
        if folk.society.serves(who).is_some() {
            Some(0)
        } else {
            folk.society.foe(who).then_some(1)
        }
    };
    let leads = |i: usize| Some(i) == host.king || Some(i) == host.lord;
    let great = |i: usize| leads(i) || i % EACH == 0 && i != player.index;
    let mut have = BTreeSet::new();
    let t = time.elapsed_secs();
    for (e, b, mut place, mut seen) in &mut all {
        let on = b.of < folk.minds_slice().len() && side(b.of).is_some() && great(b.of) == b.great;
        let pose = poses
            .iter()
            .find(|(r, _)| roster::index_of(&r.0) == Some(b.of))
            .map(|p| p.1);
        let Some(pose) = pose.filter(|_| on) else {
            commands.entity(e).despawn();
            continue;
        };
        have.insert(b.of);
        // One who lies there has let go of it.
        seen.set_if_neq(if ailing.lies(b.of) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        let chest = pose.joint(chronicles_motion::bone::CHEST);
        let turned = pose.turned();
        let size = pose.size();
        let sways = t * 1.7 + b.of as f32;
        let back = turned * Vec3::new(-0.10, -0.05, -0.17) * size;
        let lean = Quat::from_rotation_x(-0.10 + 0.02 * sways.sin())
            * Quat::from_rotation_z(0.05 + 0.02 * (0.8 * sways).cos());
        // The cloth goes with the wind, and not with whoever carries it.
        let wind = Quat::from_rotation_y(0.7 + 0.22 * (0.6 * t + 0.4 * b.of as f32).sin());
        let up = turned * lean * turned.inverse();
        place.set_if_neq(Transform {
            translation: chest + back,
            rotation: up * wind,
            scale: Vec3::splat(size),
        });
    }
    for (r, pose) in &poses {
        let Some(i) = roster::index_of(&r.0) else {
            continue;
        };
        if have.contains(&i) || i >= folk.minds_slice().len() {
            continue;
        }
        let Some(of) = side(i) else { continue };
        let great = great(i);
        commands.spawn((
            Banner { of: i, great },
            Mesh3d(cloths.meshes[of][usize::from(great)].clone()),
            MeshMaterial3d(cloths.look.clone()),
            Transform::from_translation(pose.joint(chronicles_motion::bone::CHEST)),
            Name::new("Banner"),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_towns_never_have_the_same_colours() {
        let names = [
            "Ashford", "Whitby", "Bergmann", "Drake", "Rossi", "Penrose", "Steiner",
        ];
        let mut kinds = BTreeSet::new();
        for a in names {
            let ours = arms(a, None);
            kinds.insert(ours.kind);
            for b in names.into_iter().filter(|b| *b != a) {
                assert_ne!(arms(b, Some(ours)).ground, ours.ground);
            }
            for kind in 0..6 {
                let a = Arms { kind, ..ours };
                let n = (0..100)
                    .filter(|k| a.at((k % 10) as f32 / 10., (k / 10) as f32 / 10.) == a.figure);
                assert!((8..80).contains(&n.count()), "{kind}");
            }
        }
        assert!(kinds.len() > 2);
        let m = banner(arms("Drake", None), [0., 1.15], [0.4, 0.3]);
        assert_eq!(m.count_vertices(), 24 + 4 * 660);
    }
}
