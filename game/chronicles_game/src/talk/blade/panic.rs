//! What war does to the people of a town. Whoever a stone really touches is
//! knocked aside, wounded or killed by it, in the very moment it touches
//! them. The others are afraid, but only of what they notice: a noise that
//! reaches them, or what lies before their own eyes with no wall in between.
//! First they turn to it and look. Then some go down with their arms over
//! their heads, and most run, away from what they have looked at. Whoever
//! neither hears nor sees it goes on with their day.
//!
//! Fear is added up for each of them, and only a few of them a frame infect
//! those next to them, so that a whole town in flight costs next to nothing.
use super::*;
use build::war::{Din, War};
use chronicles_build::rubble::Harm;
use soundscape::timber_audio::TimberSfx;

/// How afraid somebody is before they run.
const BREAKS: f32 = 0.42;
/// Whoever is this far away from it, in metres, feels safe.
pub(super) const SAFE: f32 = 40.;
/// Seconds somebody cowers before they run after all.
pub(super) const COWERS: f32 = 6.4;
/// Ways that are looked for in one frame.
pub(super) const WAYS: usize = 1;

/// The cosine of how far to either side of where the head looks one sees.
const WIDE: f32 = 0.34;
/// Who looks round in one frame.
const LOOK_ROUND: usize = 2;

/// Out of whose eyes one looks at the world, and which way.
#[derive(Clone, Copy, Debug)]
pub(super) struct View {
    pub at: Vec3,
    pub way: Vec3,
}

impl View {
    /// Whether `to` lies before them, however far away.
    fn faces(&self, to: Vec3) -> bool {
        (to - self.at).normalize_or(self.way).dot(self.way) > WIDE
    }
}

/// The eyes of everybody, as their figures were drawn last.
#[derive(Resource, Default)]
pub(in crate::talk) struct Eyes(Vec<Option<View>>);

/// Takes them from the figures while there is something to see.
pub(in crate::talk) fn watch(
    mut eyes: ResMut<Eyes>,
    war: Option<Res<War>>,
    bodies: Query<(&ResidentVisual, &figure::Pose)>,
) {
    if !war.is_some_and(|w| w.goes_on() || w.shakes()) {
        return;
    }
    let all = &mut eyes.0;
    all.clear();
    all.resize(roster::len(), None);
    for (who, pose) in &bodies {
        if let Some(e) = roster::index_of(&who.0).and_then(|i| all.get_mut(i)) {
            *e = Some(View {
                at: pose.eyes(),
                way: pose.gaze(),
            });
        }
    }
}

/// What the senses of people go by.
#[derive(Clone, Copy)]
pub(super) struct Senses<'a> {
    pub eyes: Option<&'a Eyes>,
    pub village: Option<&'a build::Village>,
    pub control: &'a direct::Control,
}

impl Senses<'_> {
    fn view(&self, i: usize) -> Option<View> {
        *self.eyes?.0.get(i)?
    }

    /// A place of the world where figures are drawn.
    fn local(&self, at: Vec3) -> Vec3 {
        let o = self.control.origin;
        at - Vec3::new(o.x as f32, 0., o.y as f32)
    }

    /// Whether no wall is between the eyes of `i` and `at`.
    fn clear(&self, i: usize, at: Vec3) -> bool {
        let (Some(v), Some(village)) = (self.view(i), self.village) else {
            return false;
        };
        let to = self.local(at);
        let far = to.distance(v.at).max(0.1);
        // What is hit is in a wall itself.
        village.free(self.control, v.at, to, 0.05) * far > far - 1.6
    }

    /// Whether `i` has it before their eyes.
    fn sees(&self, i: usize, at: Vec3) -> bool {
        self.view(i).is_some_and(|v| v.faces(self.local(at))) && self.clear(i, at)
    }
}

/// Something to be seen for a while.
#[derive(Clone, Copy, Debug)]
struct Scene {
    at: Vec3,
    far: f32,
    much: f32,
    left: f32,
}

#[derive(Default)]
pub(super) struct Nerves {
    much: Vec<f32>,
    scenes: Vec<Scene>,
    /// Who looks round next.
    looks: usize,
    /// Who infects others next.
    turn: usize,
    /// Who was struck without a wound, and seconds since.
    jolts: Vec<(usize, f32)>,
    /// Whom a stone has wounded or killed, so that nobody is to blame.
    pub stones: Vec<usize>,
    quiet: f32,
}

impl Nerves {
    /// Whether there is something for people to see.
    pub fn watches(&self) -> bool {
        !self.scenes.is_empty()
    }

    fn shows(&mut self, new: Scene) {
        let same = |s: &&mut Scene| s.at.distance(new.at) < 3.;
        if let Some(s) = self.scenes.iter_mut().find(same) {
            (s.left, s.far) = (s.left.max(new.left), s.far.max(new.far));
            s.much = s.much.max(new.much);
        } else if self.scenes.len() < 12 {
            self.scenes.push(new);
        }
    }
}

impl Blade {
    /// What `i` has turned to in alarm, as a place of the world.
    pub(in crate::talk) fn stares(&self, i: usize) -> Option<Vec3> {
        let f = self.flees.iter().find(|f| f.who == i)?;
        let (at, late) = f.stares?;
        (f.ran >= late && f.ran < f.frozen).then_some(at)
    }

    /// Seconds since something knocked against `i`.
    pub(in crate::talk) fn jolted(&self, i: usize) -> Option<f32> {
        let j = self.nerves.jolts.iter().find(|j| j.0 == i)?;
        Some(j.1)
    }

    /// Seconds since `i` went down with the arms over the head.
    pub(in crate::talk) fn cowers(&self, i: usize) -> Option<f32> {
        let f = self.flees.iter().find(|f| f.who == i && f.cowers)?;
        (f.ran >= f.frozen).then_some(f.ran - f.frozen)
    }
}

/// Where a stone hit them, from how high up it was and the side it came from.
fn place(up: f32, draw: f32) -> Place {
    let side = usize::from(draw > 0.5);
    match up {
        u if u > 0.86 => Place::Head,
        u if u > 0.66 && draw > 0.4 && draw < 0.6 => Place::Arm(side),
        u if u > 0.62 => [Place::Chest, Place::Back][side],
        u if u > 0.45 => Place::Belly,
        _ => Place::Leg(side),
    }
}

/// The stones that hit somebody since the last frame, and the fear.
#[allow(clippy::too_many_arguments)]
pub(super) fn shake(
    blade: &mut Blade,
    (folk, engine): (&mut folk::Folk, &mut SimulationEngine),
    ailing: &mut Ailing,
    cast: &figure::Cast,
    war: &mut War,
    senses: Senses,
    din: Option<&mut Din>,
    sound: Option<&soundscape::Sound>,
    me: usize,
    dt: f32,
) {
    let n = roster::len();
    blade.ensure(n);
    blade.nerves.much.resize(n, 0.);
    for j in &mut blade.nerves.jolts {
        j.1 += dt;
    }
    blade.nerves.jolts.retain(|j| j.1 < 1.6);
    let hits = std::mem::take(&mut war.hits);
    for h in hits {
        let i = h.who;
        if i >= n || !identity::alive(engine, &direct::actor(i)) || ailing.dying(i) {
            continue;
        }
        let seed = cast
            .profiles
            .get(&direct::actor(i))
            .map_or(i as u64, |p| p.seed);
        let own = seed ^ engine.tick();
        let at = place(h.up, unit(own, 0x570e, 0));
        // Who plays is hurt by it, but does not lose their life to a game of
        // chance.
        let harm = if i == me && h.harm == Harm::Kill {
            Harm::Hurt
        } else {
            h.harm
        };
        info!(
            "war: {} is struck: {harm:?} at {at:?} ({:.1} m/s)",
            roster::name(i),
            h.way.length()
        );
        let from = spot(engine, i).unwrap_or_default() - h.way.xz();
        if harm == Harm::Knock {
            blade.nerves.jolts.push((i, 0.));
            if i != me {
                blade.scares(i, from, 0.5);
            }
            continue;
        }
        let mind = folk.mind(i).clone();
        if folk.minor(i) {
            // A child is thrown off their feet, or is gone in the dust from
            // one moment to the next. No wound and no body is ever shown.
            blade.nerves.jolts.push((i, 0.));
            if harm == Harm::Kill {
                folk.society.die(&mind, None);
                let _ = engine.execute(SimulationCommand::KillCharacter(direct::actor(i)));
            }
            continue;
        }
        if let Some(p) = folk.society.get(&mind) {
            blade.tempers[i] = Some(Temper::of(p, &mind, own));
            blade.said[i] = false;
        }
        let kills = harm == Harm::Kill;
        let deep = if kills {
            0.95
        } else {
            0.30 + 0.25 * unit(own, 0x570e, 1)
        };
        folk.society
            .hurt(&mind, site(at), deep, Cause::Blow, None, Witnesses::Nearby);
        blade.cuts[i].push(Cut {
            place: at,
            age: 0.,
            out: Some(0.),
            inward: kills,
        });
        if !blade.nerves.stones.contains(&i) {
            blade.nerves.stones.push(i);
        }
        if kills {
            // It takes them off their feet at once.
            ailing.dooms(
                i,
                Mortal {
                    place: at,
                    by: i,
                    stands: 0.,
                    lives: 0.3 + 2.2 * unit(own, 0x570e, 2).powi(2),
                },
            );
        } else if i != me {
            blade.scares(i, from, 1.3);
        }
    }

    let frights = std::mem::take(&mut war.frights);
    let mut screams = None;
    let nature = |folk: &folk::Folk, i: usize| {
        let own = folk.society.get(folk.mind(i));
        own.map_or(1., |p| 1. + 0.7 * p.traits.emotionality - 0.7 * p.stoic())
    };
    let able = |engine: &SimulationEngine, ailing: &Ailing, i: usize| {
        i != me && !ailing.busy(i) && identity::alive(engine, &direct::actor(i))
    };
    // What is loud reaches everybody in its range at once.
    if !frights.is_empty() {
        for i in 0..n {
            let Some(here) = spot(engine, i).filter(|_| able(engine, ailing, i)) else {
                continue;
            };
            let felt = frights
                .iter()
                .map(|f| (f, 1. - here.distance(f.at.xz()) / f.loud.max(0.01)))
                .filter(|f| f.1 > 0.)
                .map(|(f, near)| (if f.much >= 1. { f.much } else { f.much * near }, f.at))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let Some((much, at)) = felt else { continue };
            let weak = nature(folk, i);
            blade.nerves.much[i] += if much >= 1. { much } else { much * weak };
            if blade.nerves.much[i] > BREAKS {
                let seen = senses.clear(i, at);
                if blade.panics(i, (here, at), seen, engine.tick(), weak) {
                    screams = Some(here);
                }
            }
        }
    }
    for f in frights.iter().filter(|f| f.seen > 0.) {
        blade.nerves.shows(Scene {
            at: f.at,
            far: f.seen,
            much: f.much,
            left: if f.much >= 1. { 5. } else { 0.8 },
        });
    }
    // Whoever did not hear it may still have it before their eyes. A few look
    // round in each frame.
    if blade.nerves.watches() {
        for _ in 0..LOOK_ROUND.min(n) {
            let i = blade.nerves.looks % n;
            blade.nerves.looks += 1;
            if !able(engine, ailing, i) || blade.flees.iter().any(|f| f.who == i) {
                continue;
            }
            let Some(here) = spot(engine, i) else {
                continue;
            };
            let near = |s: &&Scene| here.distance(s.at.xz()) < s.far;
            let mut scenes = blade.nerves.scenes.iter().filter(near);
            let Some(s) = scenes.find(|s| senses.sees(i, s.at)).copied() else {
                continue;
            };
            let weak = nature(folk, i);
            // A fire far away is watched for a while before one runs.
            blade.nerves.much[i] += if s.much >= 1. { s.much } else { 0.25 * weak };
            if blade.nerves.much[i] > BREAKS
                && blade.panics(i, (here, s.at), true, engine.tick(), weak)
            {
                screams = Some(here);
            }
        }
        for s in &mut blade.nerves.scenes {
            s.left -= dt;
        }
        blade.nerves.scenes.retain(|s| s.left > 0.);
    }
    // Fear goes from one to the next.
    for _ in 0..3.min(n) {
        let k = blade.nerves.turn % n;
        blade.nerves.turn += 1;
        let runs = blade.flees.iter().find(|f| f.who == k && f.ran > f.frozen);
        let Some((from, danger)) = runs.and_then(|f| Some((f.from?, f.stares))) else {
            continue;
        };
        let Some(at) = spot(engine, k) else { continue };
        for i in (0..n).filter(|&i| i != me && i != k) {
            let near = spot(engine, i).filter(|p| p.distance(at) < 7.);
            let Some(here) = near.filter(|_| able(engine, ailing, i)) else {
                continue;
            };
            if blade.flees.iter().any(|f| f.who == i) {
                continue;
            }
            // They see them run past, or hear them scream close by.
            let runner = Vec3::new(at.x, 1.4, at.y);
            let runner = senses.view(k).map_or(runner, |v| {
                let o = senses.control.origin;
                v.at + Vec3::new(o.x as f32, 0., o.y as f32)
            });
            if here.distance(at) > 3. && !senses.sees(i, runner) {
                continue;
            }
            blade.nerves.much[i] += 0.16;
            // And look where the others come from.
            let to = danger.map_or(Vec3::new(from.x, 3., from.y), |d| d.0);
            if blade.nerves.much[i] > BREAKS
                && blade.panics(i, (here, to), senses.clear(i, to), engine.tick(), 1.)
            {
                screams = Some(at);
            }
        }
    }
    for m in &mut blade.nerves.much {
        *m = (*m - 0.07 * dt).clamp(0., 1.5);
    }

    let here = spot(engine, me).unwrap_or_default();
    blade.nerves.quiet -= dt;
    if let (Some(at), Some(sound)) = (screams, sound)
        && blade.nerves.quiet <= 0.
    {
        let draw = unit(engine.tick(), 0x5c4ea, 0);
        blade.nerves.quiet = 0.35 + 1.1 * draw;
        let far = at.distance(here);
        let loud = 0.7 / (1. + (far / 17.).powi(2));
        sound.trigger_timber(
            TimberSfx::Scream,
            (draw * 3.99) as u8,
            loud,
            ((at.x - here.x) / far.max(4.)).clamp(-0.7, 0.7),
            0.94 + 0.14 * draw,
        );
    }
    if let Some(din) = din {
        let all: f32 = blade
            .flees
            .iter()
            .filter(|f| f.from.is_some())
            .filter_map(|f| spot(engine, f.who))
            .map(|p| 1. / (1. + (p.distance(here) / 16.).powi(2)))
            .sum();
        let goal = (all / 6.).min(1.);
        din.crowd += (goal - din.crowd) * (1.6 * dt).min(1.);
        if din.crowd < 0.004 {
            din.crowd = 0.;
        }
    }
}

impl Blade {
    fn scares(&mut self, i: usize, from: Vec2, frozen: f32) {
        self.flees.retain(|f| f.who != i);
        self.flees.push(Flight {
            who: i,
            frozen,
            ran: 0.,
            from: Some(from),
            cowers: false,
            wait: 0.,
            tries: 0,
            at: (Vec2::ZERO, 0.),
            stares: None,
        });
    }

    /// `i`, who is at `here`, has noticed what is at `at`, and can bear it no
    /// more. They turn to it and look, longer when a wall is in the way, and
    /// then they run. Whether that is new.
    fn panics(
        &mut self,
        i: usize,
        (here, at): (Vec2, Vec3),
        seen: bool,
        tick: u64,
        weak: f32,
    ) -> bool {
        self.nerves.much[i] = 0.;
        if let Some(f) = self.flees.iter_mut().find(|f| f.who == i) {
            // On and on, and away from whatever is nearest.
            let nearer = f
                .from
                .is_none_or(|old| here.distance(at.xz()) < here.distance(old) + 4.);
            if nearer {
                f.from = Some(at.xz());
            }
            f.ran = f.ran.min(f.frozen + 5.);
            return false;
        }
        let draw = |k| unit(tick ^ (i as u64) << 24, 0xfea4, k);
        // Sound takes its time, and so does whoever hears it.
        let late = 0.10 + 0.22 * draw(2) + here.distance(at.xz()) / 343.;
        let looks = if seen { 0.75 } else { 1.35 } + 0.9 * draw(0) * weak.clamp(0.4, 1.5);
        self.scares(i, at.xz(), late + looks);
        debug!(
            "war: {} turns to what is {:.0} m away ({}), and looks for {looks:.1} s",
            roster::name(i),
            here.distance(at.xz()),
            if seen { "in sight" } else { "behind walls" },
        );
        if let Some(f) = self.flees.last_mut() {
            f.cowers = draw(1) < 0.13 * weak;
            f.stares = Some((at, late));
        }
        true
    }
}

/// A way out: as far from it as there is open ground. Nothing for whoever
/// is far enough already.
pub(super) fn away(
    area: &chronicles_core::WalkArea,
    i: usize,
    here: Vec2,
    from: Vec2,
    turn: u64,
    tries: usize,
) -> Option<GroundPoint> {
    if here.distance(from) > SAFE {
        return None;
    }
    let away = (here - from).normalize_or(Vec2::X);
    // Not all of them the same way.
    let own = 0.35 * (unit(i as u64, 0xfea5, turn) - 0.5);
    [0., 0.5, -0.5, 1., -1., 1.6, -1.6, 2.3, -2.3]
        .into_iter()
        .flat_map(|a| {
            [27., 18., 11., 6.].map(|far| {
                let p = here + Vec2::from_angle(a + own).rotate(away) * far;
                GroundPoint {
                    x: (p.x * 10.).round() as i32,
                    z: (p.y * 10.).round() as i32,
                }
            })
        })
        .filter(|p| area.open(*p))
        // Not what has turned out to be no way.
        .nth(tries % 24)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fear_adds_up_and_passes() {
        let mut b = Blade::default();
        b.nerves.much.resize(4, 0.);
        let here = Vec2::new(9., 0.);
        assert!(b.panics(2, (here, Vec3::ZERO), true, 5, 1.));
        let next = Vec3::new(1., 0., 1.);
        assert!(!b.panics(2, (here, next), true, 6, 1.), "they run already");
        assert_eq!(b.flees.len(), 1);
        assert_eq!(b.flees[0].from, Some(Vec2::ONE));
        assert!(b.flees(2).is_some() && b.flees(1).is_none());
    }

    #[test]
    fn one_turns_to_it_and_looks_before_one_runs() {
        for seen in [true, false] {
            let mut b = Blade::default();
            b.nerves.much.resize(2, 0.);
            let at = Vec3::new(0., 5., 20.);
            b.panics(1, (Vec2::ZERO, at), seen, 77, 1.);
            assert_eq!(b.stares(1), None, "nobody turns before they hear it");
            b.flees[0].ran = 0.5;
            assert_eq!(b.stares(1), Some(at));
            assert!(b.flees[0].frozen > if seen { 0.8 } else { 1.4 });
            b.flees[0].ran = b.flees[0].frozen + 0.1;
            assert_eq!(b.stares(1), None, "now they run");
        }
    }

    #[test]
    fn nobody_sees_what_is_behind_them_or_behind_a_wall() {
        let control = direct::Control::default();
        let village = build::Village::default();
        let eyes = Eyes(vec![Some(View {
            at: Vec3::new(0., 1.6, 0.),
            way: Vec3::Z,
        })]);
        let s = Senses {
            eyes: Some(&eyes),
            village: Some(&village),
            control: &control,
        };
        assert!(s.sees(0, Vec3::new(2., 4., 20.)));
        assert!(!s.sees(0, Vec3::new(2., 4., -20.)));
        assert!(s.clear(0, Vec3::new(2., 4., -20.)), "they could turn");
        assert!(!s.sees(3, Vec3::Z), "nobody is there");
    }

    #[test]
    fn a_stone_from_above_hits_the_head_and_a_rolling_one_a_leg() {
        for k in 0..10 {
            let d = k as f32 / 10.;
            assert_eq!(place(0.95, d), Place::Head);
            assert!(matches!(place(0.2, d), Place::Leg(_)));
        }
    }
}
