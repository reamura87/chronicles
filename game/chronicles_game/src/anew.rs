//! Beginning anew, to try the game from nothing: whoever is played knows
//! nobody and owns nothing, and is lost in the woods or a stranger at the
//! gate of the town. Everybody else forgets them too.
//!
//! `--debug-009` begins in the woods and `--debug-010` in the town. Both are
//! in the settings (`F1`) as well. Every new world begins in the woods like
//! this. It is no rebirth: age, looks, name and the world itself stay as they
//! are, but the customs and the faith of a people are gone. Only who goes on
//! as somebody else after a death has theirs.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Woods,
    Town,
}

/// Asked for, and done at the end of the frame.
#[derive(Resource, Default)]
pub struct Anew(pub Option<Start>);

pub(super) fn wanted() -> Option<Start> {
    if cfg!(test) {
        return None;
    }
    std::env::args().skip(1).find_map(|a| match a.as_str() {
        "--debug-009" => Some(Start::Woods),
        "--debug-010" => Some(Start::Town),
        _ => None,
    })
}

impl Start {
    pub(super) fn directory(self) -> &'static str {
        match self {
            Self::Woods => "saves/debug-009",
            Self::Town => "saves/debug-010",
        }
    }
}

pub struct AnewPlugin;

impl Plugin for AnewPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Anew(wanted())).add_systems(
            Last,
            begin.run_if(|a: Res<Anew>| a.0.is_some()),
        );
    }
}

const TAU: f32 = std::f32::consts::TAU;
/// Trees within so many metres make it a wood.
const STAND: i32 = 11;
const ENOUGH: usize = 9;

fn begin(world: &mut World) {
    let Some(start) = world.get_resource_mut::<Anew>().and_then(|mut a| a.0.take()) else {
        return;
    };
    let told = match apply(world, start, true) {
        Ok(()) => match start {
            Start::Woods => LOST,
            Start::Town => "Kau orang asing di kota ini. Tak seorang pun mengenalmu.",
        },
        Err(why) => why,
    };
    tell(world, told);
}

const LOST: &str = "Kau tersesat di hutan. Tak seorang pun mengenalmu.";

/// A world that has just been made begins with a stranger in the woods.
pub(super) fn arrive(world: &mut World) {
    let told = match apply(world, Start::Woods, false) {
        Ok(()) => LOST,
        Err(why) => {
            warn!("anew: the new world begins in the town ({why})");
            why
        }
    };
    tell(world, told);
}

fn tell(world: &mut World, told: &'static str) {
    if let Some(mut slot) = world.get_resource_mut::<save::Slot>() {
        slot.message = told.into();
    }
    if let Some(mut w) = world.get_resource_mut::<studio::Wardrobe>() {
        w.tell(told);
    }
}

fn apply(world: &mut World, start: Start, keep: bool) -> Result<(), &'static str> {
    let ready = world.contains_resource::<folk::Folk>()
        && world.contains_resource::<build::Village>()
        && world.get_resource::<roster::Roster>().is_some_and(|r| r.procedural);
    if !ready || terrain::solo() {
        return Err("Hanya di dunia yang punya kota");
    }
    let me = world.resource::<market::Player>().index;
    let id = direct::actor(me);
    if !identity::alive(&world.resource::<SimulationSession>().0, &id) {
        return Err("Tokoh ini sudah tiada");
    }
    let place = {
        let control = world.resource::<direct::Control>();
        let village = world.resource::<build::Village>();
        match start {
            Start::Woods => woods(control, village),
            Start::Town => gate(control, village),
        }
    }
    .ok_or("Tidak ada tempat yang cocok")?;
    if keep {
        save::set_aside(world);
    }
    // Off the horse first, for its reins hold the player.
    ride::replace(world, None);
    let mind = world.resource::<folk::Folk>().mind(me).clone();
    let mut session = world.resource_mut::<SimulationSession>();
    session.0.begin_anew(&id).map_err(|_| "Tidak bisa dimulai lagi")?;
    session
        .0
        .relocate_debug(&id, place, &planet::bounds())
        .map_err(|_| "Tidak bisa dimulai lagi")?;
    world.resource_scope(|world, mut folk: Mut<folk::Folk>| {
        world.resource_scope(|world, mut engine: Mut<SimulationSession>| {
            folk.disband(&mut engine.0, &world.resource::<direct::Control>().area);
        });
        folk.society.begin_anew(&mind);
    });
    if let Some(e) = world.resource_mut::<roster::Roster>().entries.get_mut(me) {
        // Nobody's house is theirs.
        e.home_building = None;
        e.yard_spot = None;
        e.routine_spots.clear();
        (e.spawn, e.home) = (place, place);
    }
    world.resource::<roster::Roster>().activate();
    // What was given up is settled the way a loaded save is: everything that
    // is drawn or half done begins from the world as it is now.
    let distance = world.resource::<CameraRig>().distance;
    {
        let mut c = world.resource_mut::<direct::Control>();
        c.direction = GroundPoint { x: 0, z: 0 };
        (c.fraction, c.fast) = (0., 0);
        c.occupants.clear();
        (c.trail, c.aim, c.cave, c.aloft, c.pending) = (None, None, None, None, None);
        c.action = default();
        c.motion = default();
        c.origin = planet::origin(place);
        c.nearby = None;
        c.refresh_trees(place);
        let at = c.local(place);
        let target = Vec3::new(at.x, c.ground_y(at.x, at.y), at.y);
        world.insert_resource(CameraRig { target, distance });
    }
    let mut player = world.resource_mut::<market::Player>();
    player.trip = travel::Trip::Hold;
    player.feedback.clear();
    talk::reset_transient(world);
    if let Some(mut cast) = world.get_resource_mut::<figure::Cast>() {
        cast.invalidate();
    }
    if let Some(mut slot) = world.get_resource_mut::<save::Slot>() {
        slot.dirty = true;
    }
    Ok(())
}

fn metres(x: i32, z: i32) -> GroundPoint {
    GroundPoint { x: x * 10 + 5, z: z * 10 + 5 }
}

/// Just inside of a gate, or where the streets meet if it has none.
fn gate(control: &direct::Control, village: &build::Village) -> Option<GroundPoint> {
    let town = village.town.as_ref()?;
    let area = &control.area;
    let gates = town.gates.iter().map(|g| [g[0] * 0.82, g[1] * 0.82]);
    gates
        .chain([[0., 0.]])
        .find_map(|[x, z]| near(metres(x as i32, z as i32), 60, |p| area.open(p) && !control.on_sea(p)))
}

/// The nearest place that will do, in rings of half a metre.
fn near(at: GroundPoint, far: i32, good: impl Fn(GroundPoint) -> bool) -> Option<GroundPoint> {
    (0..=far / 5).find_map(|r| {
        (0..(r * 6).max(1)).find_map(|k| {
            let (s, c) = (k as f32 / (r * 6).max(1) as f32 * TAU).sin_cos();
            let r = (r * 5) as f32;
            let p = GroundPoint { x: at.x + (c * r) as i32, z: at.z + (s * r) as i32 };
            good(p).then_some(p)
        })
    })
}

/// Deep among trees, out of sight of the town: dry ground that is neither
/// frozen nor steep. The best there is if no wood is thick enough.
pub(super) fn town_reach(village: &build::Village) -> i32 {
    village.town.as_ref().map_or(40, |t| t.reach)
}

fn woods(control: &direct::Control, village: &build::Village) -> Option<GroundPoint> {
    let reach = town_reach(village);
    let turn = terrain::land().hash(reach, 9, 5021) * TAU;
    let mut best: Option<(usize, GroundPoint)> = None;
    for ring in 0..14 {
        let away = (reach + 55 + ring * 22) as f32;
        for k in 0..20 {
            let (s, c) = (turn + (k as f32 + ring as f32 * 0.37) / 20. * TAU).sin_cos();
            let (x, z) = ((c * away) as i32, (s * away) as i32);
            if !fair(control, x, z) {
                continue;
            }
            let trees = around(control, x, z);
            if best.is_some_and(|(n, _)| n >= trees.len()) {
                continue;
            }
            let clear = |p: GroundPoint| {
                let (x, z) = (p.x.div_euclid(10), p.z.div_euclid(10));
                fair(control, x, z)
                    && (p.x.abs().max(p.z.abs()) > terrain::LIMIT || control.area.open(p))
                    && trees.iter().all(|t| t.distance_squared(p) > 13 * 13)
            };
            if let Some(p) = near(metres(x, z), 40, clear) {
                best = Some((trees.len(), p));
                if trees.len() >= ENOUGH {
                    return Some(p);
                }
            }
        }
    }
    best.map(|b| b.1)
}

fn fair(control: &direct::Control, x: i32, z: i32) -> bool {
    let p = metres(x, z);
    if control.on_sea(p) {
        return false;
    }
    if planet::home(x, z) {
        return control.water.depth(x, z) <= 0. && biome::climate(x as f32, z as f32).temp > 2.;
    }
    let s = control.surface(IVec2::new(x, z)).site;
    let east = control.surface(IVec2::new(x + 2, z)).site;
    s.water <= 0. && s.climate.temp > 2. && s.exposed_soil() && (s.bed - east.bed).abs() < 1.2
}

/// The trunks that stand near a place.
fn around(control: &direct::Control, x: i32, z: i32) -> Vec<GroundPoint> {
    let at = metres(x, z);
    let mut out: Vec<GroundPoint> = Vec::new();
    let tile = IVec2::new(x.div_euclid(16), z.div_euclid(16));
    for i in -1..=1 {
        for j in -1..=1 {
            let t = tile + IVec2::new(i, j);
            let corner = t * 16;
            if planet::home(corner.x + 8, corner.y + 8) {
                let props = terrain::land().props(t.x, t.y);
                out.extend(
                    props
                        .iter()
                        .filter(|p| !p.rock && !control.removed.contains(&p.id()))
                        .map(|p| p.id().position()),
                );
            } else {
                out.extend(control.woodland(corner, true).iter().map(|p| p.id().position()));
            }
        }
    }
    let far = i128::from(STAND * 10);
    out.retain(|p| p.distance_squared(at) < far * far);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronicles_mind::era::Era;
    use chronicles_mind::soul::Rank;
    use chronicles_mind::tie::Tie;

    fn town(seed: u64) -> App {
        // No frame is run: the threads that systems run on would keep this
        // roster for the tests after it.
        let mut app = crate::tests::direct_app();
        let (r, engine, control, village, folk) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed,
                era: Era::Medieval,
                culture: None,
                resident_count: 8,
                player_name: Some("Rin".into()),
                player_male: Some(false),
                city: true,
            });
        r.activate();
        app.insert_resource(r)
            .insert_resource(SimulationSession(engine))
            .insert_resource(control)
            .insert_resource(village)
            .insert_resource(folk)
            .insert_resource(market::Player {
                index: 0,
                trip: travel::Trip::Hold,
                feedback: String::new(),
                closed: false,
            });
        app
    }

    #[test]
    fn a_stranger_in_the_woods_or_at_the_gate_is_known_to_nobody() {
        let seed = realm::begin(0x5151_2024, None, None);
        terrain::elsewhere(Some(seed));
        let mut app = town(seed);
        for start in [Start::Woods, Start::Town] {
            apply(app.world_mut(), start, false).unwrap();
            let w = app.world();
            let folk = w.resource::<folk::Folk>();
            let mind = folk.mind(0).clone();
            for p in &folk.society.people {
                assert_eq!(Tie::of(p.bonds.get(&mind)), Tie::Acquaintance);
                assert!(!p.bonds.contains_key(&mind) && p.spouse.as_ref() != Some(&mind));
            }
            let p = folk.society.get(&mind).unwrap();
            assert!(p.bonds.is_empty() && p.job.is_none() && p.rank == Rank::Commoner);
            assert!(p.rootless && p.faith == chronicles_mind::culture::FaithKey::Unbelief);
            assert_eq!((p.name.as_str(), p.sex), ("Rin", chronicles_mind::soul::Sex::Female));
            let id = direct::actor(0);
            let engine = w.resource::<SimulationSession>().0.world();
            assert!(engine.resources.balance(&id).is_none_or(|n| n == 0));
            let at = engine.spatial_state(&id).unwrap().position();
            let control = w.resource::<direct::Control>();
            let (x, z) = (at.x.div_euclid(10), at.z.div_euclid(10));
            assert!(!control.on_sea(at));
            let far = (x as f32).hypot(z as f32) as i32;
            let reach = w.resource::<build::Village>().town.as_ref().unwrap().reach;
            let trees = around(control, x, z).len();
            println!("{start:?} {far} m from the middle of {reach}, {trees} trees");
            match start {
                Start::Woods => assert!(far > reach + 40 && trees >= 4, "{far} {trees}"),
                Start::Town => assert!(far <= reach && control.area.open(at)),
            }
            // It is a world like any other: it can be saved, loaded and played.
            let bytes = save::encode(w).unwrap();
            save::restore(app.world_mut(), &bytes).unwrap();
            assert!(save::encode(app.world()).unwrap() == bytes);
        }
        terrain::elsewhere(None);
        roster::Roster::classic().activate();
    }
}
