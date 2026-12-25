//! Wind loading is evaluated for all seeded trees, including unloaded chunks.
use super::*;
use chronicles_core::harvest::NodeId;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock, RwLock};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stress {
    id: NodeId,
    health: u16,
    down: Option<(u64, [i16; 2])>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Windfall(Vec<Stress>);

fn trees() -> Arc<(u64, Vec<(NodeId, f32)>)> {
    type TreeCache = OnceLock<RwLock<Option<Arc<(u64, Vec<(NodeId, f32)>)>>>>;
    let region = terrain::land();
    static CACHE: TreeCache = OnceLock::new();
    let lock = CACHE.get_or_init(|| RwLock::new(None));
    if let Some(hit) = lock
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .filter(|c| c.0 == region.0)
        .cloned()
    {
        return hit;
    }
    let mut list = vec![];
    let earth = terrain::Earth::default();
    for i in -terrain::CHUNKS..terrain::CHUNKS {
        for j in -terrain::CHUNKS..terrain::CHUNKS {
            for p in region.props(i, j).into_iter().filter(|p| !p.rock) {
                let t = Tree::new(p, &earth, None);
                // Wind torque grows with crown area and lever arm. Trunk
                // resistance grows with section modulus (radius cubed).
                let leverage = (t.height * t.spread.powi(2) / 13.) * (0.17 / t.radius).powi(3);
                list.push((p.id(), leverage.clamp(0.32, 2.3)));
            }
        }
    }
    list.sort_unstable_by_key(|v| v.0);
    let built = Arc::new((region.0, list));
    *lock.write().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(built.clone());
    built
}

impl Windfall {
    pub fn decay(&mut self,id:NodeId) {
        self.0.retain(|s|s.id!=id);
    }
    pub fn valid(&self, clock: u64) -> bool {
        let tree_list = trees();
        self.0.windows(2).all(|w| w[0].id < w[1].id)
            && self.0.iter().all(|s| {
                tree_list.1.binary_search_by_key(&s.id, |v| v.0).is_ok()
                    && match s.down {
                        None => (1..1000).contains(&s.health),
                        Some((t, d)) => s.health == 0 && t <= clock && d != [0, 0],
                    }
            })
    }
    fn fall(&self, id: NodeId) -> Option<(u64, [i16; 2])> {
        self.0
            .binary_search_by_key(&id, |s| s.id)
            .ok()
            .and_then(|i| self.0[i].down)
    }
    pub fn fallen(&self, id: NodeId) -> bool {
        self.fall(id).is_some()
    }
    pub fn toppled(&self) -> impl Iterator<Item = (NodeId, u64, [i16; 2])> + '_ {
        self.0
            .iter()
            .filter_map(|s| s.down.map(|(t, d)| (s.id, t, d)))
    }
    pub fn advance(
        &mut self,
        front: weather::Front,
        removed: &gathering::Sites,
        soil: &[u8],
        water: &[u32],
    ) {
        if front.storm.z < 20. {
            if front.tick % 12 == 0 {
                self.0.retain_mut(|s| {
                    if s.down.is_none() {
                        s.health += 5;
                    }
                    s.health < 1000 && !removed.contains(&s.id)
                });
            }
            return;
        }
        for &(id, lever) in trees().1.iter() {
            let p = Vec2::new(scene_units(id.x), scene_units(id.z));
            let air = weather::vortex(front.storm, p);
            let pressure = air.length_squared() - 22. * 22.;
            if pressure <= 0. || removed.contains(&id) {
                continue;
            }
            let i = hydro::index(p.x.round() as i32, p.y.round() as i32);
            let wet = 1. + (soil[i] as f32 / 70.) + (water[i] as f32 / 200.).min(0.45);
            let damage = (pressure * 0.023 * lever * wet).round() as u16;
            if damage == 0 {
                continue;
            }
            let k = self
                .0
                .binary_search_by_key(&id, |s| s.id)
                .unwrap_or_else(|k| {
                    self.0.insert(
                        k,
                        Stress {
                            id,
                            health: 1000,
                            down: None,
                        },
                    );
                    k
                });
            let state = &mut self.0[k];
            if state.down.is_some() {
                continue;
            }
            state.health = state.health.saturating_sub(damage);
            if state.health == 0 {
                let d = air.normalize() * 10000.;
                state.down = Some((front.tick, [d.x.round() as i16, d.y.round() as i16]));
            }
        }
    }
}

#[derive(Component)]
pub(crate) struct Falling {
    start: u64,
    root: Vec3,
    axis: Vec3,
    angle: f32,
}
impl Falling {
    fn pose(&self, age: f32) -> Transform {
        let t = (age / 3.4).clamp(0., 1.);
        let turn = Quat::from_axis_angle(self.axis, self.angle * t.powf(1.9));
        Transform::from_translation(self.root - turn * self.root).with_rotation(turn)
    }
}

pub(crate) fn animate(
    c: Res<direct::Control>,
    ticks: Res<TickAccumulator>,
    mut q: Query<(&Falling, &mut Transform)>,
) {
    for (tree, mut transform) in &mut q {
        let age = c.water.clock.saturating_sub(tree.start) as f32 + ticks.0 / TICK_SECONDS;
        let pose = tree.pose(age);
        if *transform != pose {
            *transform = pose;
        }
    }
}

pub(super) fn spawn(
    key: (i32, i32),
    parent: Entity,
    c: &direct::Control,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    wood: &Handle<breeze::Foliage>,
    leaf: &Handle<breeze::Foliage>,
) {
    for prop in land().props(key.0, key.1) {
        let Some((start, [x, z])) = c.water.forest.fall(prop.id()) else {
            continue;
        };
        if c.removed.contains(&prop.id()) {
            continue;
        }
        let tree = Tree::new(prop, &c.earth, c.zone());
        let root = tree.base;
        let dir = Vec3::new(x as f32, 0., z as f32).normalize();
        let mut angle = 2.2f32;
        for step in 1..=8 {
            let reach = tree.height * step as f32 / 8.;
            let p = root + dir * reach;
            let support = c.earth.height(p.x, p.z) - root.y + tree.radius * 0.7;
            angle = angle.min(reach.atan2(support));
        }
        let falling = Falling {
            start,
            root,
            axis: Vec3::Y.cross(dir),
            angle,
        };
        let pose = falling.pose(c.water.clock.saturating_sub(start) as f32);
        let mut trunk = Batch::default();
        tree.wood(&mut trunk, None);
        let id = commands
            .spawn((
                ChildOf(parent),
                Mesh3d(meshes.add(trunk.mesh())),
                MeshMaterial3d(wood.clone()),
                pose,
                falling,
                Name::new("Windthrow"),
            ))
            .id();
        let mut crown = Cards::default();
        tree.shade(&mut crown, false, c.water.desert);
        if !crown.uv.is_empty() {
            let mesh = crown
                .batch
                .mesh()
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, crown.uv);
            commands.spawn((
                ChildOf(id),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(leaf.clone()),
                Transform::default(),
            ));
        }
    }
}
