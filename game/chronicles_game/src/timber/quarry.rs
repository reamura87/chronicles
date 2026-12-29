//! Boulders are broken with a pick, blow by blow, and the pieces are picked up
//! one after the other. Loose stones and whatever else lies about go through
//! the same hand.
use super::*;

pub(super) const MINE_DURATION: f32 = 1.10;
pub(super) const ROCK_HITS: u8 = 3;
/// Seconds the pick stays in the hand after a blow, so that it does not
/// change places with the axe between two of them.
const AT_HAND: f32 = 1.6;

/// Bending down for something that lies at `at`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pickup {
    at: Vec3,
    age: f32,
    turn: u32,
    /// It goes on as long as the key is held, and to its end once the stone
    /// has come off.
    held: bool,
    /// The piece of rubble it is for.
    piece: Option<usize>,
}

#[derive(Default)]
pub(super) struct Quarry {
    pub hits: BTreeMap<NodeId, u8>,
    /// Broken by the last blow and not yet paid out.
    pub broken: Option<NodeId>,
    pub pickup: Option<Pickup>,
    rubble: Vec<(Vec3, bool)>,
    grit: Vec<(Vec3, u8)>,
    out: f32,
}

impl Quarry {
    pub(super) fn hold_pick(&mut self) {
        self.pickup = None;
        self.out = MINE_DURATION + AT_HAND;
    }
}

/// A boulder within the player's reach, and how big it is.
fn boulder(c: &direct::Control, at: GroundPoint) -> Option<(NodeId, f32)> {
    let node = c
        .sites
        .iter()
        .copied()
        .filter(|n| n.source == Source::Boulder && n.in_reach(at) && !c.removed.contains(n))
        .min_by_key(|n| at.distance_squared(n.position()))?;
    let span = 10 * terrain::SIDE;
    let size = terrain::land()
        .props(node.x.div_euclid(span), node.z.div_euclid(span))
        .into_iter()
        .find(|p| p.id() == node)
        .map_or(1., |p| p.size);
    Some((node, size))
}

impl Timber {
    /// Only a landed pick strike exposes another layer of the deposit.
    pub(crate) fn mining_progress(&self, node: NodeId) -> u8 {
        // The last hit clears the counter before settlement runs. Keep
        // the pile gone and the HUD full in between the two systems.
        if self.quarry.broken == Some(node) {
            ROCK_HITS
        } else {
            self.quarry.hits.get(&node).copied().unwrap_or(0)
        }
    }

    pub fn pick_count(&self, engine: &SimulationEngine, player: usize) -> u32 {
        let owned = engine.world().harvest.goods(&direct::actor(player)).picks
            + u32::from(self.debug_axe)
            + u32::from(self.night.as_ref().is_some_and(|n| n.kit.pick));
        owned.max(u32::from(self.preview_pick))
    }

    pub(crate) fn reset_quarry(&mut self) {
        if self
            .swing
            .as_ref()
            .is_some_and(|w| matches!(w.kind, WorkKind::Mine(_)))
        {
            self.swing = None;
        }
        self.quarry = Quarry::default();
    }

    /// A boulder that is nearer than the next tree.
    pub(super) fn rock_at(&self, c: &direct::Control, at: GroundPoint) -> Option<(NodeId, f32)> {
        let rock = boulder(c, at)?;
        let p = c.local(at);
        let far = p.distance(c.local(rock.0.position())) - 0.6 * rock.1;
        Self::nearest_standing_tree(c, at, TREE_REACH)
            .is_none_or(|(_, d)| far < d)
            .then_some(rock)
    }

    pub(super) fn mine(
        &mut self,
        c: &direct::Control,
        player: &mut market::Player,
        engine: &SimulationEngine,
        at: GroundPoint,
    ) -> bool {
        let Some((node, size)) = self.rock_at(c, at) else {
            return false;
        };
        if self.pick_count(engine, player.index) == 0 {
            player.feedback = "Butuh beliung. Rakit di Inventori [J], tab Kerajinan.".into();
            return true;
        }
        // Aimed at the side of the rock that is towards them.
        let (from, rock) = (c.local(at), c.local(node.position()));
        let near = rock + (from - rock).normalize_or_zero() * 0.42 * size;
        let y = c.floor(rock.x, rock.y, false) + 0.52 * size;
        self.quarry.pickup = None;
        self.start_swing(
            WorkKind::Mine(node),
            Vec3::new(near.x, y, near.y),
            MINE_DURATION,
        );
        self.quarry.out = MINE_DURATION + AT_HAND;
        true
    }

    /// The pick has come down on the rock.
    pub(super) fn strike(&mut self, node: NodeId, at: Vec3, turn: u32) -> Option<String> {
        let hits = self.quarry.hits.entry(node).or_insert(0);
        *hits += 1;
        let (hits, last) = (*hits, *hits >= ROCK_HITS);
        self.quarry.grit.push((at, if last { 16 } else { 8 }));
        self.events.push(TimberEvent::PlaySfx {
            sfx: if last {
                TimberSfx::BreakRock
            } else {
                TimberSfx::HitRock
            },
            variant: (turn & 3) as u8,
            gain: 0.88,
            pitch: 0.94 + (turn % 5) as f32 * 0.03,
        });
        if last {
            self.quarry.hits.remove(&node);
            self.quarry.broken = Some(node);
            return None;
        }
        let material = cave::deposit(node).map_or("batu", cave::name);
        Some(format!("{material} ({hits}/{ROCK_HITS})"))
    }

    /// Books the boulder that broke, and lays its pieces on the ground.
    pub(super) fn settle(
        &mut self,
        c: &mut direct::Control,
        player: &mut market::Player,
        engine: &mut SimulationEngine,
    ) {
        let Some(node) = self.quarry.broken.take() else {
            return;
        };
        if cave::deposit(node).is_some() {
            let actor = direct::actor(player.index);
            let pick = self.pick_count(engine, player.index) > 0;
            player.feedback = match engine.mine_deposit(&actor, node, |id| {
                c.cave.filter(|_| pick).and_then(|v| v.ore(id))
            }) {
                Ok(m) => format!("+1 {}", cave::name(m)),
                Err(_) => "Urat mineral di luar jangkauan atau sudah habis.".into(),
            };
            return;
        }
        let gained = if let Some(n) = self.night.as_mut() {
            let new = !c.removed.contains(&node) && n.mined.insert(node);
            if new {
                n.kit.stone += Source::Boulder.yield_amount().stone;
            }
            new
        } else {
            engine
                .gather(&direct::actor(player.index), node, &c.sites)
                .is_ok()
        };
        if !gained {
            player.feedback = "Batu ini tidak bisa diambil.".into();
            return;
        }
        c.removed.insert(node);
        c.area = direct::area_with_buildings(&c.removed, &c.earth, &c.water, &c.building_obstacles);
        player.feedback = format!("+{} Batu", Source::Boulder.yield_amount().stone);
        let at = c.local(node.position());
        // Towards whoever broke it, where they can reach them.
        let Some(s) = engine.world().spatial_state(&direct::actor(player.index)) else {
            return;
        };
        let way = (c.local(s.position()) - at).normalize_or(Vec2::Y);
        self.quarry.rubble = [-0.16, 0.17]
            .map(|off| {
                let p = at + way * 0.62 + way.perp() * off;
                (Vec3::new(p.x, c.floor(p.x, p.y, false) + 0.05, p.y), true)
            })
            .to_vec();
    }

    /// Stones come off by hand as well, for as long as the key is held.
    pub fn pry(&mut self, c: &direct::Control, node: Option<NodeId>) {
        let Some(node) = node.filter(|n| n.source == Source::Boulder) else {
            if self.quarry.pickup.is_some_and(|p| p.held) {
                self.quarry.pickup = None;
            }
            return;
        };
        if self.quarry.pickup.is_none() {
            let p = c.local(node.position());
            let at = Vec3::new(p.x, c.floor(p.x, p.y, false) + 0.16, p.y);
            self.reach(at, None, true);
        }
    }

    /// The stone has come off: what the hands do now is done to its end.
    pub fn pried(&mut self) {
        if let Some(p) = &mut self.quarry.pickup {
            p.held = false;
        }
    }

    fn reach(&mut self, at: Vec3, piece: Option<usize>, held: bool) {
        let turn = self.alloc_turn();
        self.quarry.pickup = Some(Pickup {
            at,
            age: 0.,
            turn,
            held,
            piece,
        });
    }

    pub(super) fn gathers(&self) -> Option<(Act, u32, f32, Option<Vec3>)> {
        let p = self.quarry.pickup?;
        Some((Act::Gather, p.turn, p.age, Some(p.at)))
    }

    /// Whether there is a stone in the right hand.
    fn holds_stone(&self) -> bool {
        let stone =
            self.quarry.pickup.is_some() || self.night.as_ref().is_some_and(|n| n.lifts_stone());
        stone
            && self.active_act().is_some_and(|(act, _, age, _)| {
                act == Act::Gather && (Act::GRABS..Act::STOWS).contains(&age)
            })
    }

    /// The pick is in the hand rather than the axe.
    pub(super) fn picks(&self) -> bool {
        self.quarry.out > 0.
    }

    /// One frame of whatever goes on. Walking away ends it.
    fn work(&mut self, dt: f32, moving: bool) {
        self.quarry.out = (self.quarry.out - dt).max(0.);
        if moving {
            self.quarry.pickup = None;
            if self.swing.is_none() {
                self.quarry.rubble.clear();
            }
            return;
        }
        if let Some(p) = &mut self.quarry.pickup {
            p.age += dt;
            if p.held {
                // It gives way when the time is up, not before.
                p.age = p.age.min(Act::GRABS - 0.02);
            }
            let (age, piece) = (p.age, p.piece);
            if age >= Act::GRABS
                && let Some(lies) = piece.and_then(|k| self.quarry.rubble.get_mut(k))
            {
                lies.1 = false;
            }
            if age >= Act::GATHERED {
                self.quarry.pickup = None;
            }
        }
        if self.quarry.pickup.is_none() && self.swing.is_none() {
            match self.quarry.rubble.iter().position(|r| r.1) {
                Some(k) => {
                    self.quarry.out = 0.;
                    self.reach(self.quarry.rubble[k].0, Some(k), false);
                }
                None => self.quarry.rubble.clear(),
            }
        }
    }
}

/// A point at either end, bent a little down and thickest at the socket.
fn pick_head(stone: bool) -> Mesh {
    let mut b = landscape::Batch::default();
    let tint = if stone {
        Vec3::new(0.20, 0.21, 0.225)
    } else {
        Vec3::splat(0.95)
    };
    let sides = if stone { 7 } else { 8 };
    let ring = |z: f32| -> Vec<Vec3> {
        let u = (z / 0.235).abs().min(1.);
        let thick = (0.036 * (1. - u * u) + 0.003) * if stone { 1.25 } else { 1. };
        (0..sides)
            .map(|k| {
                let a = TAU * k as f32 / sides as f32;
                let chip = if stone {
                    1. + 0.16 * (a * 2. + z * 41.).sin()
                } else {
                    1.
                };
                Vec3::new(
                    0.72 * thick * chip * a.cos(),
                    0.555 - 0.85 * z * z + thick * chip * a.sin(),
                    z,
                )
            })
            .collect()
    };
    let at = |k: usize| -0.235 + 0.47 * k as f32 / 14.;
    for k in 0..14 {
        let (last, next) = (ring(at(k)), ring(at(k + 1)));
        for i in 0..sides {
            let j = (i + 1) % sides;
            for [p, q, r] in [[last[i], last[j], next[j]], [last[i], next[j], next[i]]] {
                let n = (q - p).cross(r - p).normalize_or(Vec3::Y);
                let worn = 0.85 + 0.25 * n.y.max(0.) + 0.5 * at(k).abs();
                for v in [p, q, r] {
                    b.vertex(v, n, tint * worn);
                }
            }
        }
    }
    b.mesh()
}

/// A stone as big as a fist, with flat broken sides.
fn cobble() -> Mesh {
    let mut b = landscape::Batch::default();
    let point = |i: usize, j: usize| {
        let (v, u) = (
            std::f32::consts::PI * i as f32 / 5.,
            TAU * (j % 7) as f32 / 7.,
        );
        let r = 1. + 0.15 * (3. * u + 2. * v).sin() * v.sin();
        Vec3::new(
            0.064 * r * v.sin() * u.cos(),
            0.044 * r * v.cos(),
            0.054 * r * v.sin() * u.sin(),
        )
    };
    for i in 0..5 {
        for j in 0..7 {
            let [a, c, d, e] = [
                point(i, j),
                point(i, j + 1),
                point(i + 1, j + 1),
                point(i + 1, j),
            ];
            for [p, q, r] in [[a, c, d], [a, d, e]] {
                let n = (q - p).cross(r - p);
                if n.length_squared() < 1e-12 {
                    continue;
                }
                let n = n.normalize();
                let n = if n.dot(p + q + r) < 0. { -n } else { n };
                let tint = Vec3::new(0.42, 0.42, 0.40) * (0.86 + 0.18 * n.y);
                let order = if (q - p).cross(r - p).dot(n) > 0. {
                    [p, q, r]
                } else {
                    [p, r, q]
                };
                for v in order {
                    b.vertex(v, n, tint);
                }
            }
        }
    }
    b.mesh()
}

#[derive(Default)]
pub(crate) struct Art {
    stone: Handle<Mesh>,
    grit: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    /// The pick, the stone in the hand and two pieces of rubble.
    all: Option<[Entity; 4]>,
}

/// Keeps what is held and what lies about where it belongs.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(crate) fn show(
    time: Res<Time>,
    mut timber: ResMut<Timber>,
    mut art: Local<Art>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    roots: Query<(&ResidentVisual, &figure::Pose)>,
    mut seen: Query<(&mut Transform, &mut Visibility), With<AxeRoot>>,
) {
    let moving = control.direction.x != 0 || control.direction.z != 0;
    timber.work(time.delta_secs().min(0.1), moving);
    let art = &mut *art;
    let [pick, held, one, two] = *art.all.get_or_insert_with(|| {
        let stone = terrain::solo();
        art.stone = meshes.add(cobble());
        art.grit = meshes.add(Cuboid::new(0.030, 0.022, 0.026));
        art.mat = materials.add(StandardMaterial {
            perceptual_roughness: 0.9,
            reflectance: 0.25,
            ..default()
        });
        let wood = materials.add(StandardMaterial {
            base_color: Color::srgb(0.46, 0.30, 0.16),
            perceptual_roughness: 0.68,
            ..default()
        });
        let head = if stone {
            art.mat.clone()
        } else {
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.30, 0.31, 0.33),
                metallic: 0.85,
                perceptual_roughness: 0.42,
                ..default()
            })
        };
        let layers = RenderLayers::layer(0).with(1);
        let mut parts = vec![
            (meshes.add(build_axe_handle()), wood),
            (meshes.add(pick_head(stone)), head),
        ];
        if stone {
            parts.push((meshes.add(first_night::axe(true)), art.mat.clone()));
        }
        let pick = commands
            .spawn((
                TimberVisual,
                AxeRoot,
                Transform::default(),
                Visibility::Hidden,
                Name::new("Pick"),
            ))
            .with_children(|all| {
                for (mesh, mat) in parts {
                    all.spawn((
                        TimberVisual,
                        Mesh3d(mesh),
                        MeshMaterial3d(mat),
                        layers.clone(),
                    ));
                }
            })
            .id();
        let [held, one, two] = std::array::from_fn(|_| {
            commands
                .spawn((
                    TimberVisual,
                    AxeRoot,
                    Mesh3d(art.stone.clone()),
                    MeshMaterial3d(art.mat.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                    layers.clone(),
                    Name::new("Stone"),
                ))
                .id()
        });
        [pick, held, one, two]
    });
    for (at, count) in std::mem::take(&mut timber.quarry.grit) {
        for i in 0..count {
            let a = f32::from(i) * 2.4;
            let v = 1.2 + f32::from(i % 4) * 0.55;
            commands.spawn((
                TimberVisual,
                WoodChip {
                    vel: Vec3::new(a.cos() * v, 1.6 + f32::from(i % 3) * 0.7, a.sin() * v),
                    ..default()
                },
                Mesh3d(art.grit.clone()),
                MeshMaterial3d(art.mat.clone()),
                Transform::from_translation(at).with_scale(Vec3::splat(0.7 + 0.2 * a.sin())),
                bevy::pbr::NotShadowCaster,
            ));
        }
    }
    let id = direct::actor(player.index);
    let pose = roots.iter().find(|(r, _)| r.0 == id).map(|(_, p)| p);
    let mut put = |e: Entity, at: Option<Transform>| {
        let Ok((mut t, mut v)) = seen.get_mut(e) else {
            return;
        };
        v.set_if_neq(if at.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if let Some(at) = at {
            *t = at;
        }
    };
    put(pick, pose.filter(|_| timber.picks()).map(|p| p.axe()));
    let stone = pose.filter(|_| timber.holds_stone()).map(|p| p.fist());
    put(held, stone);
    for (k, e) in [one, two].into_iter().enumerate() {
        let lies = timber.quarry.rubble.get(k).filter(|r| r.1);
        put(
            e,
            lies.map(|r| {
                Transform::from_translation(r.0).with_rotation(Quat::from_rotation_y(k as f32 * 2.))
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boulder_breaks_after_three_blows_and_is_picked_up() {
        let mut engine = preview_engine(false);
        let mut player = direct::initialize(&mut engine);
        let mut c = direct::Control::default();
        let node = *c
            .sites
            .iter()
            .find(|n| n.source == Source::Boulder)
            .unwrap();
        let at = (-14..=14)
            .flat_map(|x| (-14..=14).map(move |z| (x, z)))
            .map(|(x, z)| GroundPoint {
                x: node.x + x,
                z: node.z + z,
            })
            .find(|p| {
                node.in_reach(*p) && c.area.open(*p) && boulder(&c, *p).is_some_and(|b| b.0 == node)
            })
            .expect("a place beside the rock");
        engine
            .relocate_debug(&direct::actor(player.index), at, &c.area)
            .unwrap();
        let mut t = Timber::default();
        // Bare hands do not swing a pick.
        t.handle_input(&mut c, &mut player, &mut engine, true, false, false, false);
        assert!(t.swing.is_none());
        t.debug_axe = true;
        let bag = |e: &SimulationEngine| e.world().harvest.carried(&direct::actor(0)).stone;
        let before = bag(&engine);
        for blow in 0..ROCK_HITS {
            t.handle_input(&mut c, &mut player, &mut engine, true, false, false, false);
            assert!(matches!(t.active_act(), Some((Act::Mine, ..))));
            assert_eq!(bag(&engine), before, "paid out before blow {blow}");
            for _ in 0..12 {
                t.advance_swing(0.1, &mut c);
                t.work(0.1, false);
            }
        }
        t.handle_input(&mut c, &mut player, &mut engine, false, false, false, false);
        assert_eq!(bag(&engine), before + 2);
        assert!(c.removed.contains(&node) && c.area.open(node.position()));
        assert!(engine.world().harvest_valid());
        // Both pieces go through the hand, one after the other.
        let mut lifted = 0;
        let mut held = false;
        for _ in 0..80 {
            t.work(0.05, false);
            lifted += u32::from(t.holds_stone() && !held);
            held = t.holds_stone();
        }
        assert_eq!(lifted, 2);
        assert!(t.active_act().is_none() && t.quarry.rubble.is_empty());
    }

    #[test]
    fn the_pick_and_the_stone_are_finite() {
        for mesh in [pick_head(true), pick_head(false), cobble()] {
            let at = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(!at.is_empty() && at.iter().flatten().all(|v| v.is_finite()));
        }
    }
}
