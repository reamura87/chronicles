//! What a house is built from, out in the land. Wood and stone come from
//! trees and boulders as ever. Clay lies along the water and tall fibre
//! stands on the meadows, and in the wild branches, stones and ripe fruit lie
//! about: `E` picks it, and `E` beside a staked plan hands over whatever it
//! still lacks.
use super::{
    kit::{Kit, roll},
    stand::mesh_pair,
    surface::{Materials, Surface::*},
    *,
};
use crate::{hud, inventory::ItemKind};
use chronicles_core::harvest::{
    NodeId, Source,
    load::{Load, Loose, Patch},
};

/// Metres between the places that may have something.
pub(crate) const GRID: i32 = 4;
/// How many of those are looked at to each side of the player.
pub(crate) const ROUND: i32 = 9;
/// Up to this share of the places it is looked at whether something is loose.
const LOOSE: f32 = 0.5;
/// The reach of both together, in decimetres.
const CLEAR: i32 = 30;
/// What one fruit does against hunger, as in the first night.
const BITE: u8 = 18;
/// Three days of the village.
pub(crate) const REST: u64 = 3 * needs::MARKET_DAY_TICKS as u64;
/// Seconds of work for one patch.
pub(crate) const WORK: f32 = 1.3;
/// So near to a plot one can hand things over, in decimetres.
pub(crate) const BESIDE: i32 = 16;

pub(crate) const ITEMS: [ItemKind; 4] = [
    ItemKind::Wood,
    ItemKind::Stone,
    ItemKind::Clay,
    ItemKind::Fibre,
];
const NAMES: [&str; 4] = ["kayu", "batu", "lempung", "serat"];

/// "3 kayu, 2 batu"
pub(super) fn words(load: Load) -> String {
    let parts: Vec<_> = load
        .each()
        .into_iter()
        .zip(NAMES)
        .filter(|(n, _)| *n > 0)
        .map(|(n, name)| format!("{n} {name}"))
        .collect();
    parts.join(", ")
}

/// What the player finds and does out there.
#[derive(Resource, Default)]
pub(crate) struct Yard {
    /// Where the wheel hangs, if there is something to do.
    pub aim: Option<hud::Aim>,
    /// The bed one stands before with a hoe goes before all else.
    pub farms: Option<hud::Aim>,
    /// The plan one stands beside, or is near enough to read.
    pub site: Option<BuildingId>,
    around: Option<(IVec2, IVec2, usize)>,
    found: Vec<(Patch, Option<Entity>)>,
    at_work: Option<(Patch, f32)>,
    /// `E` must be let go of before the next one.
    spent: bool,
    art: Option<[Handle<Mesh>; 9]>,
    leaf: Option<Handle<breeze::Foliage>>,
}

/// Whether the land has something at this place of the grid.
pub(crate) fn patch(control: &direct::Control, i: i32, j: i32) -> Option<Patch> {
    let r = |k| roll(profile::SEED ^ 0x0C1A, i * 7 + k, j);
    let (x, z) = (i * GRID + (r(1) * 3.) as i32, j * GRID + (r(2) * 3.) as i32);
    let chance = r(3);
    // Beyond the valley the same climate and water as the visible land
    // determine the clay banks, fibre beds and wild fruit.
    if !planet::home(x, z) {
        if chance >= LOOSE || x.abs() >= planet::EAST/10 || z.abs() >= planet::POLE/10 {
            return None;
        }
        let g=IVec2::new(x,z);
        let s=control.surface(g).site;
        let at=GroundPoint{x:x*10+5,z:z*10+5};
        if s.ocean || s.water>0. || s.summit.lava>0. || s.summit.ice>0.1 || s.summit.trail>0.1
            || control.roofs.covers(at) || cave::at(g).is_some_and(|c|c.mouth_clear(at)) {return None;}
        let kind=if chance<0.13 {
            if [IVec2::X,IVec2::Y,IVec2::NEG_X,IVec2::NEG_Y].into_iter().any(|d|
                control.surface(g+d*3).site.water>0.) {Loose::Clay}
            else if !s.zone().bare() {Loose::Fibre}
            else {return None;}
        } else {
            if crowded(control,at) {return None;}
            crate::first_night::wild(control,x,z)?
        };
        return Some(Patch{x:at.x,z:at.z,kind});
    }
    if chance > 0.5 || control.water.blocked(x, z) {
        return None;
    }
    // Nor between the setts of a street.
    let laid = |dx: i32| (-1..=1).any(|dz| control.paving.0.contains(&(x + dx, z + dz)));
    if (-1..=1).any(laid) {
        return None;
    }
    let wet = [(3, 0), (-3, 0), (0, 3), (0, -3), (2, 2), (-2, -2)]
        .iter()
        .any(|(a, b)| control.water.blocked(x + a, z + b));
    let kind = if wet {
        Loose::Clay
    } else if chance < 0.13 {
        Loose::Fibre
    } else if chance < LOOSE {
        crate::first_night::wild(control, x, z)?
    } else {
        return None;
    };
    let at = GroundPoint {
        x: x * 10 + 5,
        z: z * 10 + 5,
    };
    if !matches!(kind, Loose::Clay | Loose::Fibre) && crowded(control, at) {
        return None;
    }
    (at.x.abs().max(at.z.abs()) < terrain::LIMIT && control.area.open(at)).then_some(Patch {
        x: at.x,
        z: at.z,
        kind,
    })
}

/// A tree or boulder is so near that `E` would be meant for it.
fn crowded(control: &direct::Control, at: GroundPoint) -> bool {
    let end = |x| NodeId {
        seed: terrain::land().0,
        x,
        z: i32::MIN,
        source: Source::Tree,
    };
    control
        .sites
        .range(end(at.x - CLEAR)..end(at.x + CLEAR + 1))
        .any(|n| n.position().distance_squared(at) <= i128::from(CLEAR).pow(2))
}

/// Look only within the existing gathering radius. Other walkers may
/// already be heading for the same fruit or have just picked it.
pub(crate) fn fruit_near(
    c: &direct::Control,
    sim: &SimulationEngine,
    at: GroundPoint,
    claimed: impl Fn(Patch) -> bool,
) -> Option<Patch> {
    let (x, z) = (at.x.div_euclid(10 * GRID), at.z.div_euclid(10 * GRID));
    (-ROUND..=ROUND)
        .flat_map(|i| (-ROUND..=ROUND).map(move |j| (x + i, z + j)))
        .filter_map(|(i, j)| patch(c, i, j))
        .filter(|p| p.kind == Loose::Fruit && !claimed(*p) && !sim.world().harvest.is_picked(*p, sim.tick()))
        .min_by_key(|p| p.position().distance_squared(at))
}

pub(crate) fn ripe(c: &direct::Control, p: Patch) -> bool {
    p.kind == Loose::Fruit && c.area.bounds.contains(p.position())
        && patch(c, p.x.div_euclid(10 * GRID), p.z.div_euclid(10 * GRID)) == Some(p)
}

/// Where the nearest thing of a kind lies, for the films.
pub(crate) fn loose_near(c: &direct::Control, at: GroundPoint, kind: Loose) -> Option<GroundPoint> {
    let (x, z) = (at.x.div_euclid(10 * GRID), at.z.div_euclid(10 * GRID));
    (-30..=30)
        .flat_map(|i| (-30..=30).map(move |j| (x + i, z + j)))
        .filter_map(|(i, j)| patch(c, i, j))
        .filter(|p| p.kind == kind)
        .map(Patch::position)
        .min_by_key(|p| p.distance_squared(at))
}

/// A bank of wet clay with lumps that came loose, or a stand of flax.
fn draw(clay: bool, seed: u64) -> Mesh {
    let mut k = Kit::new(1., false, true);
    let r = |a, b| roll(seed, a, b);
    match clay {
        true => {
            let tone = |n| Vec3::new(1.02, 0.70, 0.52) * (0.72 + 0.34 * r(n, 9));
            k.stone(
                Vec3::Y * -0.05,
                Vec3::new(0.62, 0.17, 0.52),
                seed,
                Earth,
                tone(1),
            );
            for n in 0..11 {
                let a = n as f32 * 2.4 + r(n, 1);
                let far = 0.15 + 0.50 * r(n, 2);
                let size = 0.06 + 0.10 * r(n, 3);
                let at = Vec3::new(a.cos() * far, 0.12 * (1. - far) + size * 0.3, a.sin() * far);
                k.stone(
                    at,
                    Vec3::new(size * 1.25, size * 0.8, size),
                    seed ^ n as u64,
                    Daub,
                    tone(n + 20),
                );
            }
        }
        false => {
            for n in 0..46 {
                let a = n as f32 * 2.4;
                let far = 0.045 * (n as f32).sqrt();
                let high = 0.72 + 0.42 * r(n, 1);
                let out = Vec3::new(a.cos(), 0., a.sin());
                let lean = 0.10 + 0.34 * far + 0.10 * r(n, 2);
                let foot = out * far - Vec3::Y * 0.05;
                let ripe = r(n, 3);
                let tone = Vec3::new(0.62 + 0.45 * ripe, 0.86, 0.34 + 0.20 * ripe);
                let path = [
                    (foot, 0.007),
                    (foot + out * lean * 0.35 + Vec3::Y * high * 0.6, 0.006),
                    (foot + out * lean + Vec3::Y * high, 0.003),
                ];
                k.tube(&path, 3, Thatch, tone);
                // Narrow leaves along the stalk, and what it bears on top.
                for l in 0..3 {
                    let t = 0.25 + 0.2 * l as f32;
                    let from = foot + out * lean * t * t + Vec3::Y * high * t;
                    let turn = Quat::from_rotation_y(a + 2.1 * l as f32);
                    let way = turn * Vec3::new(0.13, 0.12, 0.);
                    let wide = turn * Vec3::Z * 0.009;
                    k.quad(
                        [
                            from - wide,
                            from + way - wide * 0.2,
                            from + way + wide * 0.2,
                            from + wide,
                        ],
                        [
                            Vec2::ZERO,
                            Vec2::X * 0.2,
                            Vec2::new(0.2, 0.02),
                            Vec2::Y * 0.02,
                        ],
                        Thatch,
                        tone * Vec3::new(0.62, 0.95, 0.55),
                    );
                }
                let top = path[2].0;
                k.stone(
                    top,
                    Vec3::new(0.014, 0.022, 0.014),
                    n as u64,
                    Thatch,
                    Vec3::new(0.92, 0.66, 0.36),
                );
            }
        }
    }
    k.mesh()
}

/// Lay out what is near, and take away what was picked or left behind.
#[allow(clippy::too_many_arguments)]
pub(super) fn lay(
    mut commands: Commands,
    mut yard: ResMut<Yard>,
    control: Res<direct::Control>,
    village: Res<Village>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    mats: Option<Res<Materials>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    mut leaves: Option<ResMut<Assets<breeze::Foliage>>>,
) {
    if terrain::solo() {
        return;
    }
    let world = session.0.world();
    let Some(at) = world.spatial_state(&direct::actor(player.index)) else {
        return;
    };
    let at = at.position();
    let cell = IVec2::new(at.x.div_euclid(10 * GRID), at.z.div_euclid(10 * GRID));
    let now = session.0.tick();
    // It is looked at again when somebody walks on, or something was picked
    // or has grown back.
    let here = (
        cell,
        control.origin,
        world.harvest.picked(now) + 1000 * village.ledger.len(),
    );
    if yard.around == Some(here) {
        return;
    }
    yard.around = Some(here);
    let yard = &mut *yard;
    let mut want = Vec::new();
    // Nothing grows through a floor.
    let under = |p: GroundPoint| {
        village
            .ledger
            .buildings
            .values()
            .any(|r| beside(&r.blueprint, p).is_some_and(|d| d < 8))
    };
    for j in -ROUND..=ROUND {
        for i in -ROUND..=ROUND {
            if let Some(p) = patch(&control, cell.x + i, cell.y + j)
                && !world.harvest.is_picked(p, now)
                && !under(p.position())
            {
                want.push(p);
            }
        }
    }
    let mut old = std::mem::take(&mut yard.found);
    let mut meshes = meshes;
    for p in want {
        let had = old
            .iter()
            .position(|o| o.0 == p)
            .map(|k| old.swap_remove(k));
        let at = control.local(p.position());
        let place = Transform::from_xyz(at.x, control.floor(at.x, at.y, false), at.y)
            .with_rotation(Quat::from_rotation_y(6.3 * roll(7, p.x, p.z)))
            .with_scale(Vec3::splat(0.85 + 0.35 * roll(8, p.x, p.z)));
        let e = match (had.and_then(|h| h.1), &mats, &mut meshes) {
            (Some(e), ..) => {
                commands.entity(e).insert(place);
                Some(e)
            }
            (None, Some(mats), Some(meshes)) => {
                let art = yard.art.get_or_insert_with(|| {
                    std::array::from_fn(|k| {
                        meshes.add(match k {
                            0..3 => draw(true, 77 + k as u64),
                            3..6 => draw(false, 77 + k as u64),
                            6 => crate::first_night::loose(Loose::Branch),
                            7 => crate::first_night::loose(Loose::Stone),
                            _ => crate::first_night::loose(Loose::Fruit),
                        })
                    })
                });
                let look = (p.x + p.z).rem_euclid(3) as usize;
                let shape = art[match p.kind {
                    Loose::Clay => look,
                    Loose::Fibre => 3 + look,
                    Loose::Branch => 6,
                    Loose::Stone => 7,
                    Loose::Fruit => 8,
                }]
                .clone();
                if matches!(p.kind, Loose::Clay | Loose::Fibre) {
                    Some(commands.spawn((mesh_pair(shape, mats), place)).id())
                } else {
                    leaves.as_deref_mut().map(|all| {
                        let leaf = yard.leaf.get_or_insert_with(|| {
                            all.add(breeze::Foliage {
                                base: StandardMaterial {
                                    base_color: Color::WHITE,
                                    perceptual_roughness: 0.83,
                                    cull_mode: None,
                                    reflectance: 0.22,
                                    ..default()
                                },
                                extension: default(),
                            })
                        });
                        commands
                            .spawn((Mesh3d(shape), MeshMaterial3d(leaf.clone()), place))
                            .id()
                    })
                }
            }
            _ => None,
        };
        yard.found.push((p, e));
    }
    for (_, e) in old {
        if let Some(e) = e {
            commands.entity(e).despawn();
        }
    }
}

/// Eat what hangs there, if they are hungry at all.
pub(crate) fn eat_fruit(
    engine: &mut SimulationEngine,
    id: &CharacterId,
    patch: Patch,
) -> Result<(), &'static str> {
    use chronicles_core::BiologicalNeedKind::Food;
    let Ok(level) = engine.world().biological_needs(id).map(|n| n.level(Food)) else {
        return Err("Belum bisa makan.");
    };
    if level >= 100 {
        return Err("Masih kenyang.");
    }
    if patch.kind != Loose::Fruit || engine.pick(id, patch, REST).is_none() {
        return Err("Belum bisa makan.");
    }
    engine.execute(SimulationCommand::SetBiologicalNeedLevel {
        character: id.clone(),
        kind: Food,
        level: level.saturating_add(BITE).min(100),
    }).map_err(|_| "Belum bisa makan.")
}

/// How far a point is from a plot, in decimetres.
pub(crate) fn beside(bp: &Blueprint, p: GroundPoint) -> Option<i32> {
    if bp.shaped() {
        return bp.distance_to_floor(p);
    }
    let r = bp.footprint_rect(0)?;
    let dx = (r.min.x - p.x).max(p.x - r.max.x).max(0);
    let dz = (r.min.z - p.z).max(p.z - r.max.z).max(0);
    Some(dx.max(dz))
}

/// The unfinished plan nearest to a point, within `far` decimetres.
pub(super) fn plan_near(village: &Village, p: GroundPoint, far: i32) -> Option<BuildingId> {
    village
        .ledger
        .buildings
        .iter()
        .filter(|(_, r)| r.stock.is_some() && !r.is_complete())
        .filter_map(|(&id, r)| Some((beside(&r.blueprint, p)?, id)))
        .filter(|(d, _)| *d <= far)
        .min()
        .map(|(_, id)| id)
}

/// Pick, and hand over.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
#[allow(clippy::type_complexity)]
pub(super) fn work(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut yard: ResMut<Yard>,
    mut village: ResMut<Village>,
    mut session: ResMut<SimulationSession>,
    mut player: ResMut<market::Player>,
    control: Res<direct::Control>,
    mut timber: Option<ResMut<timber::Timber>>,
    planner: Res<Planner>,
    (editor, talk, creation, settings, inv): (
        Option<Res<studio::Editor>>,
        Option<Res<talk::Talk>>,
        Option<Res<creation::Creation>>,
        Option<Res<settings::Settings>>,
        Option<Res<inventory::Inventory>>,
    ),
) {
    let yard = &mut *yard;
    yard.aim = None;
    yard.site = None;
    let busy = terrain::solo()
        || keys.any_pressed([KeyCode::ControlLeft,KeyCode::ControlRight])
        || control.cave.is_some()
        || planner.open
        || editor.is_some_and(|e| e.open)
        || talk.is_some_and(|t| t.session.is_some())
        || creation.is_some_and(|c| c.open)
        || settings.is_some_and(|s| s.open)
        || inv.is_some_and(|i| i.busy())
        || control.aim.is_some()
        || control.lies
        || control.pending.is_some()
        || session.0.is_paused();
    if !keys.pressed(KeyCode::KeyE) {
        yard.spent = false;
    }
    let id = direct::actor(player.index);
    let at = session.0.world().spatial_state(&id).map(|s| s.position());
    let Some(at) = at.filter(|_| !busy && identity::alive(&session.0, &id)) else {
        yard.at_work = None;
        return;
    };
    yard.site = plan_near(&village, at, 90);
    if let Some(aim) = yard.farms.take() {
        yard.at_work = None;
        yard.aim = Some(aim);
        return;
    }
    // Whatever has always answered to E goes first.
    let taken = direct::nearby(player.index, &session.0).is_some()
        || session
            .0
            .world()
            .harvest
            .nearest(at, &control.sites)
            .is_some_and(|n| n.in_reach(at))
        || timber.as_deref().is_some_and(|t| {
            t.at_work() && yard.at_work.is_none()
                || t.aim(&session.0, &control, player.index, at).is_some()
        });
    if taken {
        yard.at_work = None;
        return;
    }
    let pressed = keys.pressed(KeyCode::KeyE) && !yard.spent;

    if let Some(site) = plan_near(&village, at, BESIDE)
        && let Some(r) = village.ledger.buildings.get_mut(&site)
    {
        let lacks = r.lacks();
        if !lacks.is_empty() {
            yard.at_work = None;
            let held = session.0.world().harvest.load(&id);
            let planks = timber.as_deref().map_or(0, |t| t.planks);
            let could = held.plus(Load {
                wood: planks,
                ..Load::default()
            });
            let give = could.least(lacks);
            // It shows what there is most of to give, or else what is missing.
            let most = |l: Load| (0..4).max_by_key(|&k| (l.each()[k], 4 - k)).unwrap_or(0);
            let show = if give.is_empty() {
                most(lacks)
            } else {
                most(give)
            };
            let near = r.blueprint.footprint_rect(0).map_or(at, |f| GroundPoint {
                x: at.x.clamp(f.min.x, f.max.x),
                z: at.z.clamp(f.min.z, f.max.z),
            });
            let p = control.local(near);
            yard.aim = Some(hud::Aim {
                at: Vec3::new(p.x, control.floor(p.x, p.y, false) + 1.5, p.y),
                face: hud::Face::Item(ITEMS[show]),
                done: r.reach(),
                press: hud::Press::Key("E"),
                lacks: give.is_empty(),
                drags: false,
            });
            if pressed {
                yard.spent = true;
                player.feedback = if give.is_empty() {
                    format!("Masih perlu {}", words(lacks))
                } else {
                    // Sawn boards first: they are of no other use.
                    let boards = planks.min(give.wood);
                    let rest = Load {
                        wood: give.wood - boards,
                        ..give
                    };
                    let from_bag = session.0.hand_over(&id, rest);
                    if let Some(t) = timber.as_deref_mut() {
                        t.planks -= boards;
                    }
                    let given = from_bag.plus(Load {
                        wood: boards,
                        ..Load::default()
                    });
                    if let Some(s) = &mut r.stock {
                        s.brought = s.brought.plus(given);
                        s.planks += boards;
                    }
                    let left = r.lacks();
                    if left.is_empty() {
                        format!("Bahan {} lengkap", r.blueprint.name)
                    } else {
                        format!("Diserahkan {}. Masih perlu {}", words(given), words(left))
                    }
                };
            }
            return;
        }
    }

    let near = yard
        .found
        .iter()
        .map(|f| f.0)
        .filter(|_| village.player_inside.is_none())
        .filter(|p| p.in_reach(at) && !session.0.world().harvest.is_picked(*p, session.0.tick()))
        .min_by_key(|p| p.position().distance_squared(at));
    let Some(patch) = near else {
        yard.at_work = None;
        return;
    };
    let still = control.direction.x == 0 && control.direction.z == 0;
    let mut done = yard
        .at_work
        .filter(|w| w.0 == patch && pressed && still)
        .map_or(0., |w| w.1);
    if pressed && still {
        done += time.delta_secs();
        yard.at_work = Some((patch, done));
        player.feedback.clear();
        // Down on the knees, as for a loose stone.
        if let Some(t) = timber.as_deref_mut() {
            t.pry(
                &control,
                Some(NodeId {
                    seed: 0,
                    x: patch.x,
                    z: patch.z,
                    source: Source::Boulder,
                }),
            );
        }
        if done >= WORK {
            yard.spent = true;
            yard.at_work = None;
            if let Some(t) = timber.as_deref_mut() {
                t.pried();
            }
            player.feedback = if patch.kind == Loose::Fruit {
                match eat_fruit(&mut session.0, &id, patch) {
                    Ok(()) => "Memakan buah liar.",
                    Err(reason) => reason,
                }.into()
            } else if let Some(gain) = session.0.pick(&id, patch, REST) {
                format!("+{}", words(gain))
            } else {
                String::new()
            };
        }
    } else {
        yard.at_work = None;
    }
    let p = control.local(patch.position());
    let up = if patch.kind == Loose::Fibre { 1.5 } else { 0.9 };
    yard.aim = Some(hud::Aim {
        at: Vec3::new(p.x, control.floor(p.x, p.y, false) + up, p.y),
        face: hud::Face::Item(match patch.kind {
            Loose::Clay => ItemKind::Clay,
            Loose::Fibre => ItemKind::Fibre,
            Loose::Branch => ItemKind::Branch,
            Loose::Stone => ItemKind::Stone,
            Loose::Fruit => ItemKind::Fruit,
        }),
        done: (done / WORK).min(1.),
        press: hud::Press::Key("E"),
        lacks: false,
        drags: false,
    });
}
