//! Sparse wood storage. Absolute tile coordinates stay integral; only offsets use floats.
use super::*;
#[cfg(test)]
mod tests;
use serde::{Deserialize, Serialize};
type Tile = (i32, i32);

/// Exercise the actual session envelope, collision rebuild and rollback in capture mode.
pub(crate) fn check_save(world: &mut World) {
    let p = world
        .resource::<SimulationSession>()
        .0
        .world()
        .spatial_state(&direct::actor(0))
        .unwrap()
        .position();
    let (cut, partial) = world.resource_scope(|world, mut timber: Mut<Timber>| {
        let mut c = world.resource_mut::<direct::Control>();
        let mut nodes = c
            .sites
            .iter()
            .copied()
            .filter(|n| {
                n.source == Source::Tree
                    && !c.removed.contains(n)
                    && !timber.tree_hits.contains_key(n)
            })
            .collect::<Vec<_>>();
        nodes.sort_by_key(|n| n.position().distance_squared(p));
        let (cut, partial) = (nodes[0], nodes[1]);
        for _ in 0..TREE_HITS {
            timber
                .apply_impact(WorkKind::ChopTree(cut), Vec3::ZERO, 1, &mut c)
                .unwrap();
        }
        timber
            .apply_impact(WorkKind::ChopTree(partial), Vec3::ZERO, 1, &mut c)
            .unwrap();
        (cut, partial)
    });
    let bytes = save::encode(world).unwrap();
    save::restore(world, &bytes).expect("reload felled tree and partial hits");
    let c = world.resource::<direct::Control>();
    assert!(c.removed.contains(&cut) && !c.removed.contains(&partial));
    let mut t = Timber::default();
    let snapshot = Snapshot::capture(world.resource::<Timber>());
    snapshot.restore(&mut t);
    t.stream_wood(c, p, &mut World::new().commands());
    assert_eq!(t.tree_hits.get(&partial), Some(&1));
    assert!(
        t.fallen_trees
            .iter()
            .any(|tree| c.point(tree.root) == cut.position())
    );
    println!("Debug 004 wood session roundtrip OK");
}
const SIDE: i32 = 32;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Stump {
    pub id: u64,
    pub pos: Vec3,
    pub radius: f32,
    pub bark: Vec3,
    /// Where the tree fell.
    #[serde(default)]
    pub dir: Vec2,
    #[serde(skip)]
    pub entity: Option<Entity>,
}
#[derive(Clone, Serialize, Deserialize)]
enum Piece {
    Tree(FallenTree),
    Log(TimberLog),
    Plank(TimberPlank),
    Stump(Stump),
}
impl Piece {
    fn position(&mut self) -> &mut Vec3 {
        match self {
            Self::Tree(t) => &mut t.root,
            Self::Log(l) => &mut l.pos,
            Self::Plank(p) => &mut p.pos,
            Self::Stump(s) => &mut s.pos,
        }
    }
    fn pack(mut self, origin: IVec2) -> (Tile, Self) {
        let p = self.position();
        let tile = IVec2::new(
            (p.x.floor() as i32).div_euclid(SIDE),
            (p.z.floor() as i32).div_euclid(SIDE),
        ) * SIDE;
        p.x -= tile.x as f32;
        p.z -= tile.y as f32;
        let global = tile + origin;
        ((planet::wrap(global.x), global.y), self)
    }
    fn valid(
        &self,
        key: Tile,
        ids: &mut BTreeSet<u64>,
        max: u64,
        removed: &BTreeSet<NodeId>,
    ) -> bool {
        let (id, p, valid) = match self {
            Self::Tree(t) => (
                t.id,
                t.root,
                t.limb_hits < LIMB_HITS
                    && t.dir.is_normalized()
                    && t.height.is_finite()
                    && t.height > 0.
                    && t.radius.is_finite()
                    && t.radius > 0.
                    && t.rest_angle.is_finite()
                    && t.fall_duration == FALL_DURATION
                    && (0. ..=FALL_DURATION).contains(&t.fall_age)
                    && t.bark_color.is_finite()
                    && t.wood.is_finite(),
            ),
            Self::Log(l) => (
                l.id,
                l.pos,
                l.split_hits < SPLIT_HITS
                    && l.yaw.is_finite()
                    && (1.45..=2.15).contains(&l.length)
                    && (0.13..=0.24).contains(&l.radius)
                    && l.bark.is_finite()
                    && l.wood.is_finite(),
            ),
            Self::Plank(l) => (l.id, l.pos, l.yaw.is_finite()),
            Self::Stump(s) => (
                s.id,
                s.pos,
                s.radius.is_finite() && s.radius > 0. && s.bark.is_finite() && s.dir.is_finite(),
            ),
        };
        valid
            && p.is_finite()
            && (0. ..32.).contains(&p.x)
            && (0. ..32.).contains(&p.z)
            && id > 0
            && id <= max
            && ids.insert(id)
            && (!matches!(self, Self::Tree(_) | Self::Stump(_)) || removed.contains(&node(key, p)))
    }
}
fn node(key: Tile, p: Vec3) -> NodeId {
    NodeId {
        seed: terrain::land().0,
        source: Source::Tree,
        x: key.0 * 10 + (p.x * 10.).round() as i32,
        z: key.1 * 10 + (p.z * 10.).round() as i32,
    }
}
pub(super) fn prop(c: &direct::Control, n: NodeId) -> Option<terrain::Prop> {
    let corner = IVec2::new(n.x.div_euclid(160), n.z.div_euclid(160)) * 16;
    let prop = if n.x.abs().max(n.z.abs()) <= terrain::LIMIT {
        find_prop_for_node(n)
    } else {
        c.woodland(corner, true).into_iter().find(|p| p.id() == n)
    };
    prop.or_else(|| c.water.ecology.colonists(corner).find(|p| p.id() == n))
        .map(|p| c.water.ecology.tree(p))
}
pub(super) fn zone(c: &direct::Control, n: NodeId) -> biome::Zone {
    if n.x.abs().max(n.z.abs()) <= terrain::LIMIT {
        c.water
            .ecology
            .zone(c.zone(), scene_units(n.x), scene_units(n.z))
    } else {
        planet::site(n.x.div_euclid(10), n.z.div_euclid(10)).zone()
    }
}

#[derive(Default)]
pub(super) struct Storage {
    origin: IVec2,
    center: Option<Tile>,
    far: BTreeMap<Tile, Vec<Piece>>,
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub(crate) struct Snapshot {
    pub(crate) felled: BTreeSet<NodeId>,
    hits: Vec<(NodeId, u8)>,
    next: u64,
    pieces: Vec<(Tile, Piece)>,
}
impl Snapshot {
    pub(crate) fn capture(t: &Timber) -> Self {
        let active = t
            .fallen_trees
            .iter()
            .cloned()
            .map(Piece::Tree)
            .chain(t.logs.iter().cloned().map(Piece::Log))
            .chain(t.planks_world.iter().cloned().map(Piece::Plank))
            .chain(t.stumps.iter().cloned().map(Piece::Stump));
        Self {
            felled: t.felled_nodes.clone(),
            hits: t.tree_hits.iter().map(|(&k, &n)| (k, n)).collect(),
            next: t.next_id,
            pieces: active
                .map(|p| p.pack(t.storage.origin))
                .chain(
                    t.storage
                        .far
                        .iter()
                        .flat_map(|(&k, v)| v.iter().cloned().map(move |p| (k, p))),
                )
                .collect(),
        }
    }
    pub(crate) fn valid(&self) -> bool {
        let valid_node = |n: &NodeId| {
            n.seed == terrain::land().0
                && n.source == Source::Tree
                && n.x.unsigned_abs() < planet::EAST as u32
                && n.z.unsigned_abs() < planet::POLE as u32
        };
        let mut seen = BTreeSet::new();
        let mut ids = BTreeSet::new();
        self.next < u64::MAX - 10
            && self.felled.iter().all(valid_node)
            && self.hits.iter().all(|(n, h)| {
                valid_node(n)
                    && (1..TREE_HITS).contains(h)
                    && !self.felled.contains(n)
                    && seen.insert(n)
            })
            && self.pieces.iter().all(|&(k, ref p)| {
                k.0 % SIDE == 0
                    && k.1 % SIDE == 0
                    && k.0 >= -planet::WIDTH / 2
                    && k.0 < planet::WIDTH / 2
                    && k.1.unsigned_abs() <= planet::POLE as u32 / 10 + SIDE as u32
                    && p.valid(k, &mut ids, self.next, &self.felled)
            })
    }
    pub(crate) fn restore(self, t: &mut Timber) {
        *t = Timber::default();
        t.tree_hits = self.hits.into_iter().collect();
        t.felled_nodes = self.felled;
        t.next_id = self.next;
        for (tile, p) in self.pieces {
            t.storage.far.entry(tile).or_default().push(p);
        }
    }
}

/// The wood of the ordinary world in a saved game: what was felled and lies
/// about, and what of it is in the bag.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Kept {
    pub(crate) wood: Snapshot,
    planks: u32,
    equipped: bool,
}
impl Kept {
    /// Nothing, as long as nobody has laid hands on a tree.
    pub(crate) fn capture(t: &Timber) -> Option<Self> {
        let kept = Self {
            wood: Snapshot::capture(t),
            planks: t.planks,
            equipped: t.axe_equipped,
        };
        let any = kept.planks > 0
            || !kept.equipped
            || !kept.wood.felled.is_empty()
            || !kept.wood.hits.is_empty()
            || !kept.wood.pieces.is_empty();
        (any && t.night.is_none()).then_some(kept)
    }
}

/// Take every trunk, log and stump out of the world and lay out these.
pub(crate) fn replace(world: &mut World, kept: Option<Kept>) {
    clear(world);
    let Some(mut t) = world.get_resource_mut::<Timber>() else {
        return;
    };
    let (debug_axe, laid_by) = (t.debug_axe, t.laid_by);
    match kept {
        Some(k) => {
            k.wood.restore(&mut t);
            (t.planks, t.axe_equipped) = (k.planks, k.equipped);
        }
        None => *t = Timber::default(),
    }
    (t.debug_axe, t.laid_by) = (debug_axe, laid_by);
}

/// Drop trunks with their crowns, logs, stumps and chips, but not the axe in
/// the hand.
pub(crate) fn clear(world: &mut World) {
    let mut roots =
        world.query_filtered::<Entity, (With<TimberVisual>, Without<ChildOf>, Without<AxeRoot>)>();
    for entity in roots.iter(world).collect::<Vec<_>>() {
        world.despawn(entity);
    }
    if let Some(mut c) = world.get_resource_mut::<direct::Control>() {
        (c.pace, c.drags) = (1., false);
    }
}

impl Timber {
    pub(super) fn stream_wood(
        &mut self,
        c: &direct::Control,
        p: GroundPoint,
        commands: &mut Commands,
    ) {
        let center = (
            p.x.div_euclid(SIDE * 10) * SIDE,
            p.z.div_euclid(SIDE * 10) * SIDE,
        );
        let old = self.storage.origin;
        if self.storage.center == Some(center) && old == c.origin {
            return;
        }
        self.storage.center = Some(center);
        self.storage.origin = c.origin;
        let near = |key: Tile| {
            planet::wrap(key.0 - center.0).abs() <= SIDE * 2 && (key.1 - center.1).abs() <= SIDE * 2
        };
        let mut park = |item: Piece, entities: [Option<Entity>; 2]| {
            let (key, piece) = item.pack(old);
            if old == c.origin && near(key) {
                return true;
            }
            for e in entities.into_iter().flatten() {
                commands.entity(e).try_despawn();
            }
            self.storage.far.entry(key).or_default().push(piece);
            false
        };
        self.fallen_trees
            .retain(|t| park(Piece::Tree(t.clone()), [t.trunk_entity, t.stump_entity]));
        self.logs
            .retain(|l| park(Piece::Log(l.clone()), [l.entity, None]));
        self.planks_world
            .retain(|l| park(Piece::Plank(l.clone()), [l.entity, None]));
        self.stumps
            .retain(|s| park(Piece::Stump(s.clone()), [s.entity, None]));
        if old != c.origin {
            if let Some(w) = &mut self.swing {
                w.target_pos.x += planet::wrap(old.x - c.origin.x) as f32;
                w.target_pos.z += (old.y - c.origin.y) as f32;
            }
            self.stand = None;
        }
        for i in -2..=2 {
            for j in -2..=2 {
                let key = (planet::wrap(center.0 + SIDE * i), center.1 + SIDE * j);
                let Some(pieces) = self.storage.far.remove(&key) else {
                    continue;
                };
                for mut piece in pieces {
                    let n = node(key, *piece.position());
                    let pos = piece.position();
                    pos.x += planet::wrap(key.0 - c.origin.x) as f32;
                    pos.z += (key.1 - c.origin.y) as f32;
                    match piece {
                        Piece::Tree(mut t) => {
                            t.trunk_entity = None;
                            t.body = default();
                            t.stump_entity = None;
                            let prop = prop(c, n).unwrap_or(terrain::Prop {
                                x: n.x,
                                z: n.z,
                                size: 1.,
                                rock: false,
                                tint: 0.5,
                            });
                            self.events.push(TimberEvent::SpawnFallen {
                                id: t.id,
                                prop,
                                root: t.root,
                                dir: t.dir,
                                zone: zone(c, n),
                            });
                            self.fallen_trees.push(t);
                        }
                        Piece::Log(mut l) => {
                            l.entity = None;
                            self.events.push(TimberEvent::SpawnLogsFromTree {
                                trunk_entity: None,
                                log_ids: [l.id, 0],
                            });
                            self.logs.push(l);
                        }
                        Piece::Plank(mut l) => {
                            l.entity = None;
                            self.events.push(TimberEvent::SpawnPlanksFromLog {
                                log_entity: None,
                                plank_ids: [l.id, 0, 0],
                            });
                            self.planks_world.push(l);
                        }
                        Piece::Stump(mut s) => {
                            s.entity = None;
                            self.stumps.push(s);
                        }
                    }
                }
            }
        }
        if self
            .dragging
            .is_some_and(|d| !self.logs.iter().any(|l| l.id == d.log_id))
        {
            self.dragging = None
        }
    }
}
