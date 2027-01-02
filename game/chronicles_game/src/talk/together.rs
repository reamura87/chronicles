//! Two people and what they do with each other: hands that meet, an embrace,
//! a kiss, a walk hand in hand, and one in the arms of the other.
//!
//! The mind decides who may touch whom (`chronicles_mind::dialogue::touch`),
//! and `chronicles_motion::together` knows how two builds do it. This is the
//! director between the two. It lets them hear each other first, finds the
//! ground they come together on, starts their common clock when they are
//! near enough, and sees to it that the world goes along with two who go
//! together.
//!
//! What lasts belongs to the living world and not to a talk: two who agreed
//! on a walk take hands when the talk is over. The pair goes where the player
//! goes, whoever leads or carries, until the player lets go of it (`X`, or
//! the button that says so) or something comes between them. The place the
//! world has the resident at comes along by steps the simulation allows, and
//! afterwards they go back to what they were doing.
//!
//! Two residents do all of this with each other too (`chat`). Hand in hand
//! they go to the lake or the river, look at the water for a while, and let
//! go of each other again.
//!
//! Nothing here enters a save.
use super::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use chronicles_core::BiologicalNeedKind;
use chronicles_mind::dialogue::Speaker;
use chronicles_mind::dialogue::touch::{Answer, Touch};
use chronicles_motion::ail::Place;
use chronicles_motion::math::turn;
use chronicles_motion::together::{Common, Deed, Escort, Face, Partner, Plan, face};
use std::f32::consts::PI;

/// Their numbers begin here, so that nobody takes them for those of gestures.
const TURNS: u32 = 1 << 30;
/// Seconds after which two who do not come together let it be.
const TRIES: f32 = 7.;
/// Metres from the edge of the valley at which residents turn back.
const EDGE: f32 = 1.5;
/// How fast the player walks, as a share of the usual pace: hand in hand, and
/// with somebody in the arms.
const STROLL: f64 = 0.64;
const LADEN: f64 = 0.56;
/// Seconds two go along before anybody thinks of their own hunger, thirst or
/// sleep.
const LONG: f32 = 45.;
/// The one who is carried is up after so many seconds.
const UP: f32 = 2.25;
/// Seconds residents keep what lasts, unless the mind says otherwise.
const STROLLS: f32 = 50.;
/// Seconds two stay by the water at least when they have come to it, and how
/// many metres they go in one.
const STAYS: f32 = 14.;
const GOES: f32 = 0.6;

fn deed(touch: Touch) -> Deed {
    match touch {
        Touch::Handshake => Deed::Handshake,
        Touch::Salim => Deed::Salim,
        Touch::Hug => Deed::Hug,
        Touch::KissCheek => Deed::KissCheek,
        Touch::KissBrow => Deed::KissBrow,
        Touch::KissLips => Deed::KissLips,
        Touch::HandInHand => Deed::HandInHand,
        Touch::Carry => Deed::Carry,
        Touch::HighFive => Deed::HighFive,
        Touch::Pinky => Deed::Pinky,
        Touch::Flower => Deed::Flower,
        Touch::Avow => Deed::Avow,
        Touch::Ring => Deed::Ring,
        Touch::Vows => Deed::Vows,
        Touch::Dance => Deed::Dance,
        Touch::Foreheads => Deed::Foreheads,
    }
}

/// What two do right after it, because they cannot help it.
fn after(deed: Deed) -> Option<Deed> {
    match deed {
        Deed::Avow | Deed::Ring => Some(Deed::Hug),
        Deed::Vows => Some(Deed::Foreheads),
        _ => None,
    }
}

/// How somebody who belongs to a pair gets about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// By themselves: up to the other one, and back.
    Free,
    Leads,
    Led,
    Bears,
    Borne,
}

/// Where two come together: the middle, and the way from the first to the
/// second.
#[derive(Clone, Copy, Debug)]
struct Ground {
    middle: Vec3,
    way: f32,
}

fn ahead(yaw: f32) -> Vec3 {
    Vec3::new(yaw.sin(), 0., yaw.cos())
}

fn left(yaw: f32) -> Vec3 {
    Vec3::Y.cross(ahead(yaw))
}

impl Ground {
    /// Where each of them stands and which way they face, `apart` metres
    /// from each other and `aside` to their own left.
    fn places(&self, [apart, aside]: [f32; 2], turned: [f32; 2]) -> [(Vec3, f32); 2] {
        [0, 1].map(|k| {
            let own = self.way + PI * k as f32;
            let at = self.middle - ahead(own) * 0.5 * apart + left(own) * aside;
            (at, own + turned[k])
        })
    }

    /// The ground on which the one of the part `k` already stands at `at`.
    fn from(k: usize, at: Vec3, own: f32, [apart, aside]: [f32; 2]) -> Self {
        Self {
            middle: at + ahead(own) * 0.5 * apart - left(own) * aside,
            way: own - PI * k as f32,
        }
    }
}

/// What two have agreed on, before they set out.
#[derive(Clone, Copy, Debug)]
struct Wanted {
    who: [usize; 2],
    deed: Deed,
    warmth: f32,
    comfort: f32,
    /// Seconds until each of them sets out.
    wait: [f32; 2],
    /// The part that the world's steps belong to.
    by: usize,
    /// Who the player was, if one of the two was the player.
    of: Option<usize>,
    /// Seconds after which two residents let go of each other.
    lasting: f32,
    /// Where a blade goes.
    place: Option<Place>,
    /// True when the target actively resists unwelcome physical contact.
    resisted: bool,
    /// True when carrying a limp/dead body.
    limp: bool,
    /// What the two go on to when it is done.
    then: Option<Deed>,
}

/// Active ballistic throw of a corpse.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Thrown {
    pub who: usize,
    pub pos: Vec3,
    pub vel: Vec3,
    pub facing: f32,
    pub spin: f32,
    pub age: f32,
}

/// Two people in the middle of it.
pub(crate) struct Pair {
    /// Residents: the one who begins, gives, leads or carries, and the other.
    who: [usize; 2],
    pub common: Common,
    pub plan: Plan,
    /// How the two builds fit each other is being worked out.
    task: Option<Task<Plan>>,
    ready: bool,
    wait: [f32; 2],
    tried: f32,
    begun: bool,
    ground: Option<Ground>,
    pub escort: Option<Escort>,
    /// The part by whose place in the world both go.
    pub by: usize,
    of: Option<usize>,
    lasting: f32,
    /// How far the one who carries is from there.
    pub drift: Vec3,
    /// Hands that were let go of for a talk are taken again after it.
    again: bool,
    then: Option<Deed>,
    /// Where two residents go, and the way one looks at the water there.
    way: Vec<GroundPoint>,
    goal: Option<(GroundPoint, f32)>,
    /// The way they turn to once they are there.
    pub view: Option<f32>,
}

impl Pair {
    fn new(w: Wanted, turn: u32) -> Self {
        Self {
            who: w.who,
            common: Common {
                deed: w.deed,
                seed: 0,
                age: 0.,
                leave: None,
                warmth: w.warmth,
                comfort: w.comfort,
                turn,
                hand: 0,
                changed: f32::INFINITY,
                limp: w.limp,
                resisted: w.resisted,
                place: w.place,
            },
            plan: Plan::default(),
            task: None,
            ready: false,
            wait: w.wait,
            tried: 0.,
            begun: false,
            ground: None,
            escort: None,
            by: w.by,
            of: w.of,
            lasting: w.lasting,
            drift: Vec3::ZERO,
            again: false,
            then: w.then,
            way: Vec::new(),
            goal: None,
            view: None,
        }
    }

    /// The same once more.
    fn wanted(&self) -> Wanted {
        Wanted {
            who: self.who,
            deed: self.common.deed,
            warmth: self.common.warmth,
            comfort: self.common.comfort,
            wait: [0.2; 2],
            by: self.by,
            of: self.of,
            lasting: self.lasting,
            place: self.common.place,
            resisted: self.common.resisted,
            limp: self.common.limp,
            then: self.then,
        }
    }

    /// What the two go on to, now that this is done.
    fn next(&self) -> Option<Wanted> {
        Some(Wanted {
            deed: self.then?,
            wait: [0.05, 0.15],
            then: None,
            ..self.wanted()
        })
    }

    pub fn who(&self) -> [usize; 2] {
        self.who
    }

    fn part(&self, i: usize) -> Option<usize> {
        self.who.iter().position(|w| *w == i)
    }

    pub fn role(&self, part: usize) -> Role {
        let pick = |roles: [Role; 2]| roles[part];
        if self.escort.is_some() {
            pick([Role::Leads, Role::Led])
        } else if self.begun && self.common.aloft() {
            pick([Role::Bears, Role::Borne])
        } else {
            Role::Free
        }
    }

    /// Whether both bodies are in it.
    pub fn begun(&self) -> bool {
        self.begun
    }

    /// Only NPCs lift unconscious patients. A corpse is lifted by the
    /// player instead. The passenger never controls an emergency carry.
    fn rescue(&self) -> bool {
        self.common.limp && self.of != Some(self.who[0])
    }

    fn lasts(&self) -> bool {
        self.common.deed.lasts() && !(self.common.resisted && self.common.deed == Deed::HandInHand)
    }

    /// Lets go, or lets it be.
    fn part_ways(&mut self) {
        self.common.leave.get_or_insert(0.);
    }

    /// Both have gone on by `seconds`, and this is where they are now.
    pub fn goes(&mut self, at: [Vec3; 2], facing: [f32; 2], seconds: f32) {
        let was = self.common.aloft();
        if self.begun {
            self.common.age += seconds;
            if let Some(t) = &mut self.common.leave {
                *t += seconds;
            }
            if let Some(g) = &mut self.ground {
                g.way += chronicles_motion::together::round(&self.common) * seconds;
            }
            if was && !self.common.aloft() {
                // Set down: this is where they stand now.
                self.ground = Some(Ground::from(0, at[0], facing[0], self.stance()));
            }
            return;
        }
        if !self.ready || self.wait.iter().any(|w| *w > 0.) || self.common.leave.is_some() {
            return;
        }
        let gap = (at[1] - at[0]).with_y(0.).length();
        let [apart, aside] = self.stance();
        let begins = self.common.deed.begins();
        self.begun = if self.escort.is_some() {
            gap < apart + begins
        } else if self.common.limp {
            let carrier_ok = self.ground.is_some_and(|g| {
                let places = g.places([apart, aside], self.plan.turned(&self.common));
                turn(facing[0], places[0].1).abs() < 0.70
            });
            carrier_ok && gap < apart.hypot(2. * aside) + 0.55
        } else {
            let there = self.ground.is_some_and(|g| {
                let places = g.places([apart, aside], self.plan.turned(&self.common));
                (0..2).all(|k| turn(facing[k], places[k].1).abs() < 0.45)
            });
            there && gap - apart.hypot(2. * aside) < begins
        };
    }

    fn stance(&self) -> [f32; 2] {
        self.common.stance(&self.plan)
    }
}

/// What a pair asks of one of its two.
#[derive(Clone, Copy, Debug)]
pub(super) struct Share {
    pub other: usize,
    /// Where they are to stand and which way they are to face there, while
    /// they get about by themselves.
    pub stand: Option<(Vec3, f32)>,
    /// What their eyes and lips do.
    pub face: Face,
    pub begun: bool,
    /// Seconds since both are in it, and which of the two they are.
    pub age: f32,
    pub part: usize,
    pub deed: Deed,
    /// How glad they are of each other, 0 to 1. Whoever is being comforted
    /// is not.
    pub warmth: f32,
    /// True when this interaction is unwelcome and met with resistance.
    pub resisted: bool,
    /// True when this participant is the resisting target (`part == 1`).
    pub resisting: bool,
}

/// Everybody who does something with somebody else.
#[derive(Resource, Default)]
pub(crate) struct Together {
    pub pairs: Vec<Pair>,
    /// What comes next, once those two are free for it.
    wanted: Vec<Wanted>,
    turns: u32,
    /// Corpses currently flying through the air after being thrown.
    pub thrown: Vec<Thrown>,
    /// Brief heave animation pulse for the thrower `(who, age)`.
    pub throw_pulse: Option<(usize, f32)>,
}

impl Together {
    /// Two do what they have agreed on (or what `me` attempts despite refusal)
    /// in a talk: `other` is the one who was spoken to, and `me` the `player`
    /// or another resident. `wait` is how long each of them takes to set out.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn begin(
        &mut self,
        me: usize,
        other: usize,
        player: bool,
        a: &Answer,
        wait: [f32; 2],
        resisted: bool,
        can_overpower: bool,
    ) {
        let mut deed = deed(a.wish.touch);
        let (who, pair_wait, warmth, comfort) = if resisted {
            // A weaker initiator cannot lift a heavier target; fall back to a
            // resisted grab/hug that gets shoved off instead.
            if deed == Deed::Carry && !can_overpower {
                deed = Deed::Hug;
            }
            ([me, other], wait, 0., 0.)
        } else {
            let first = match deed {
                Deed::Handshake
                | Deed::Hug
                | Deed::HighFive
                | Deed::Pinky
                | Deed::Avow
                | Deed::Vows
                | Deed::Dance
                | Deed::Foreheads => a.by == Speaker::Player,
                // The one at the keys leads.
                Deed::HandInHand => true,
                _ => a.wish.giver == Speaker::Player,
            };
            let shy = matches!(a.welcome, chronicles_mind::dialogue::touch::Welcome::Shy);
            let warmth = a.warmth * if shy { 0.8 } else { 1. };
            (
                if first { [me, other] } else { [other, me] },
                if first { wait } else { [wait[1], wait[0]] },
                warmth,
                a.comfort,
            )
        };
        let by = if resisted {
            0
        } else {
            usize::from(who[0] != me)
        };
        self.want(Wanted {
            who,
            deed,
            warmth,
            comfort,
            wait: pair_wait,
            by,
            of: player.then_some(me),
            lasting: if player { f32::INFINITY } else { STROLLS },
            place: None,
            resisted,
            limp: false,
            then: after(deed).filter(|_| !resisted),
        });
    }

    /// `me` picks up a corpse and carries it limp in their arms.
    pub(super) fn carry_corpse(&mut self, me: usize, corpse: usize) {
        self.lift(me, corpse, Some(me));
    }

    pub(super) fn carry_patient(&mut self, by: usize, of: usize, player: usize) {
        self.lift(by, of, (of == player).then_some(player));
    }

    fn lift(&mut self, by: usize, of: usize, player: Option<usize>) {
        self.want(Wanted {
            who: [by, of],
            deed: Deed::Carry,
            warmth: 0.,
            comfort: 0.,
            wait: [0., 0.],
            by: 0,
            of: player,
            lasting: f32::INFINITY,
            place: None,
            resisted: false,
            limp: true,
            then: None,
        });
    }

    /// `me` goes at `other` with a knife, for the place `at`.
    pub(super) fn stab(&mut self, me: usize, other: usize, at: Place, player: bool) {
        self.want(Wanted {
            who: [me, other],
            deed: Deed::Stab,
            warmth: 0.,
            comfort: 0.,
            wait: [0.; 2],
            by: 0,
            of: player.then_some(me),
            lasting: f32::INFINITY,
            place: Some(at),
            resisted: false,
            limp: false,
            then: None,
        });
    }

    /// The two do it at once, for a photograph.
    pub(super) fn meet(&mut self, me: usize, other: usize, deed: Deed) {
        self.want(Wanted {
            who: [me, other],
            deed,
            warmth: 0.9,
            comfort: 0.2,
            wait: [0.; 2],
            by: 0,
            of: Some(me),
            lasting: f32::INFINITY,
            place: None,
            resisted: false,
            limp: false,
            then: None,
        });
    }

    /// Two residents go a little way hand in hand, the first of them ahead.
    pub(super) fn stroll(&mut self, who: [usize; 2], warmth: f32, seconds: f32) {
        self.want(Wanted {
            who,
            deed: Deed::HandInHand,
            warmth,
            comfort: 0.,
            wait: [0.1, 0.45],
            by: 0,
            of: None,
            lasting: seconds,
            place: None,
            resisted: false,
            limp: false,
            then: None,
        });
    }

    fn want(&mut self, w: Wanted) {
        // Who is in the middle of something finishes it, but soon.
        for p in &mut self.pairs {
            if p.who.iter().any(|i| w.who.contains(i)) {
                p.part_ways();
            }
        }
        self.wanted
            .retain(|o| !o.who.iter().any(|i| w.who.contains(i)));
        self.wanted.push(w);
    }

    /// Somebody wants to be let go of, and to be left alone.
    pub(super) fn part(&mut self, i: usize) {
        self.wanted.retain(|w| !w.who.contains(&i));
        for p in self.pairs.iter_mut().filter(|p| p.who.contains(&i)) {
            p.part_ways();
            p.again = false;
        }
    }

    /// Whether `i` carries somebody or is carried.
    pub(super) fn carries(&self, i: usize) -> bool {
        self.pair(i)
            .is_some_and(|(p, _)| p.common.deed == Deed::Carry)
    }

    /// Whether `i` is actively holding a corpse aloft and ready to place or throw.
    #[allow(dead_code)]
    pub(super) fn carries_corpse(&self, i: usize) -> bool {
        self.pair(i).is_some_and(|(p, k)| {
            k == 0
                && p.common.deed == Deed::Carry
                && p.common.limp
                && !p.rescue()
                && p.begun
                && p.common.aloft()
                && p.common.leave.is_none()
        })
    }

    /// Whether `i` is carried limp, unconscious or dead.
    pub(super) fn limp_carried(&self, i: usize) -> bool {
        self.pair(i)
            .is_some_and(|(p, k)| k == 1 && p.common.deed == Deed::Carry && p.common.limp && p.begun)
    }

    /// Active ballistic throw state for `i`, if airborne.
    pub(crate) fn thrown_state(&self, i: usize) -> Option<Thrown> {
        self.thrown.iter().copied().find(|t| t.who == i)
    }

    /// Heave pulse age for thrower `i`, if recently threw a body.
    pub(super) fn throw_cue(&self, i: usize) -> Option<f32> {
        self.throw_pulse.filter(|(who, _)| *who == i).map(|(_, age)| age)
    }

    /// Whether `i` is in the middle of it with a knife, or about to be.
    pub(super) fn stabs(&self, i: usize) -> bool {
        let stab = |w: &Wanted| w.deed == Deed::Stab && w.who.contains(&i);
        self.wanted.iter().any(stab)
            || self
                .pair(i)
                .is_some_and(|(p, _)| p.common.deed == Deed::Stab)
    }

    /// Whether `i` takes another resident along to somewhere.
    pub(super) fn leads(&self, i: usize) -> bool {
        self.pair(i)
            .is_some_and(|(p, k)| k == p.by && p.goal.is_some())
    }

    /// What `i` does with somebody, if anything.
    pub fn pair(&self, i: usize) -> Option<(&Pair, usize)> {
        self.pairs.iter().find_map(|p| Some((p, p.part(i)?)))
    }

    pub fn role(&self, i: usize) -> Option<Role> {
        self.pair(i).map(|(p, k)| p.role(k))
    }

    /// Whether the two are together, or about to be.
    pub fn with(&self, i: usize, other: usize) -> bool {
        self.pair(i).is_some_and(|(p, _)| p.who.contains(&other))
            || self
                .wanted
                .iter()
                .any(|w| w.who.contains(&i) && w.who.contains(&other))
    }

    /// Whether `i` is taken by somebody, or is about to be.
    pub fn busy(&self, i: usize) -> bool {
        self.pair(i).is_some() || self.wanted.iter().any(|w| w.who.contains(&i))
    }

    /// The body of `i` moves with somebody else's.
    pub fn joined(&self, i: usize) -> bool {
        self.pair(i).is_some_and(|(p, _)| p.begun)
    }

    /// The lips of `i` have something else to do than to speak, or the words
    /// belong after it. Resisted contact never hushes angry protest dialogue.
    pub(super) fn hush(&self, i: usize) -> bool {
        let kiss = |d: Deed| d.kiss();
        self.pair(i).is_some_and(|(p, _)| {
            let c = &p.common;
            !c.resisted && kiss(c.deed) && c.leave.is_none() && c.parting() < -0.25
        }) || self
            .wanted
            .iter()
            .any(|w| !w.resisted && w.who.contains(&i) && kiss(w.deed))
    }

    /// Whether `i` is involved in an unwelcome resisted interaction right now.
    pub(super) fn resisted(&self, i: usize) -> bool {
        self.pair(i).is_some_and(|(p, _)| p.common.resisted)
            || self.wanted.iter().any(|w| w.resisted && w.who.contains(&i))
    }

    pub(super) fn share(&self, i: usize) -> Option<Share> {
        let (p, k) = self.pair(i)?;
        let ground = p
            .ground
            .filter(|_| p.wait[k] <= 0. && p.role(k) == Role::Free);
        Some(Share {
            other: p.who[1 - k],
            stand: ground.map(|g| g.places(p.stance(), p.plan.turned(&p.common))[k]),
            face: if p.begun {
                face(&p.common, k)
            } else {
                Face::default()
            },
            begun: p.begun,
            age: p.common.age,
            part: k,
            deed: p.common.deed,
            warmth: if p.begun && !p.common.resisted {
                p.common.warmth * (1. - p.common.comfort)
            } else {
                0.
            },
            resisted: p.common.resisted,
            resisting: p.common.resisted && k == 1,
        })
    }

    /// Whether `i` and somebody give each other their hands.
    pub(super) fn hands_meet(&self, i: usize) -> bool {
        self.pair(i).is_some_and(|(p, _)| {
            let goes = p.begun || p.ground.is_some();
            goes && matches!(p.common.deed, Deed::Handshake | Deed::Salim)
        })
    }

    /// What the button that ends it says, if the player `me` can end it.
    pub(super) fn offer(&self, me: usize) -> Option<&'static str> {
        let (p, k) = self
            .pair(me)
            .filter(|(p, _)| p.lasts() && !p.rescue() && p.common.leave.is_none())?;
        Some(match (p.common.deed, k) {
            (Deed::Carry, 0) if p.common.limp && p.begun && p.common.aloft() => "Letakkan",
            (Deed::Carry, 0) if p.common.limp => "Batal angkat",
            (Deed::Carry, 0) if p.common.resisted => "Lepaskan",
            (Deed::Carry, 0) => "Turunkan",
            (Deed::Carry, _) => "Minta turun",
            _ => "Lepas tangan",
        })
    }

    /// For the debug panel.
    pub(super) fn describe(&self) -> Vec<String> {
        self.pairs
            .iter()
            .map(|p| {
                let c = &p.common;
                format!(
                    "together: {:?} {} + {}  begun {}  {:.1} s  leave {:?}  warmth {:.2}  comfort {:.2}  apart {:.2} aside {:+.2}",
                    c.deed,
                    roster::name(p.who[0]),
                    roster::name(p.who[1]),
                    p.begun,
                    c.age,
                    c.leave,
                    c.warmth,
                    c.comfort,
                    p.plan.apart,
                    p.plan.aside
                )
            })
            .collect()
    }
}

/// Whether the ground is good to stand on.
pub(crate) fn footing(control: Option<&direct::Control>, to: Vec3) -> bool {
    control.is_none_or(|c| !c.afloat(to.x, to.z) && c.area.open(c.point(to)))
}

/// Builds that fit each other are worked out beside the game: it takes up to
/// sixty milliseconds.
fn fit(common: Common, a: Partner, b: Partner) -> Result<Task<Plan>, Box<Plan>> {
    match AsyncComputeTaskPool::try_get().filter(|_| !cfg!(test)) {
        Some(pool) => Ok(pool.spawn(async move { Plan::new(&common, &a, &b) })),
        None => Err(Box::new(Plan::new(&common, &a, &b))),
    }
}

/// Takes the place the world has a resident at to where they are drawn, by
/// steps the simulation allows.
pub(super) fn follow(engine: &mut SimulationEngine, c: &direct::Control, i: usize, at: Vec3) {
    roster::with_active(|r| {
        if let Some(e) = r.entries.get(i) {
            follow_body(engine, c, &e.id, c.point(at));
        }
    });
}

fn follow_body(
    engine: &mut SimulationEngine,
    c: &direct::Control,
    id: &chronicles_ids::CharacterId,
    goal: GroundPoint,
) {
    if !identity::alive(engine, id) {
        let _ = engine.move_body(id, goal, &c.area);
        return;
    }
    for _ in 0..8 {
        let Some(p) = engine.world().spatial_state(id).map(|s| s.position()) else {
            return;
        };
        let (dx, dz) = (goal.x - p.x, goal.z - p.z);
        if (dx, dz) == (0, 0) {
            return;
        }
        if dx.abs().max(dz.abs()) > 15 {
            let _ = engine.relocate_debug(id, goal, &c.area);
            return;
        }
        let ways = [
            (dx.signum(), dz.signum()),
            (dx.signum(), 0),
            (0, dz.signum()),
        ];
        let went = ways.into_iter().filter(|d| *d != (0, 0)).any(|(x, z)| {
            let step = engine.step_on_map(id, GroundPoint { x, z }, &c.area, false);
            matches!(step, Ok(true))
        });
        if !went {
            return;
        }
    }
}

/// The ground two come together on. In a talk both take a step. The one who
/// is not to move (`rests`) is walked up to.
fn meets(
    p: &Pair,
    at: [Vec3; 2],
    facing: [f32; 2],
    rests: Option<usize>,
    open: &dyn Fn(Vec3) -> bool,
) -> Option<Ground> {
    let stance = p.stance();
    let across = (at[1] - at[0]).with_y(0.);
    let way = if across.length() > 0.05 {
        across.x.atan2(across.z)
    } else {
        facing[0]
    };
    let fits = |g: &Ground| {
        let places = g.places(stance, [0.; 2]);
        (0..2).all(|k| rests == Some(k) || open(places[k].0))
    };
    let turns = [
        0., 0.4, -0.4, 0.8, -0.8, 1.3, -1.3, 1.9, -1.9, 2.5, -2.5, PI,
    ];
    match rests {
        Some(k) => turns
            .into_iter()
            .map(|by| Ground::from(k, at[k], way + PI * k as f32 + by, stance))
            .find(fits),
        None => {
            let far = 0.5 * across.length();
            let middle = 0.5 * (at[0] + at[1]);
            [0., 0.25, -0.25, 0.5, -0.5, 0.75, -0.75, 1., -1.]
                .into_iter()
                .map(|by| Ground {
                    middle: middle + ahead(way) * by * far,
                    way,
                })
                .find(fits)
        }
    }
}

/// Sees to all pairs, a frame at a time, before the world goes on.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn tend(
    mut together: ResMut<Together>,
    mut talk: ResMut<Talk>,
    mut folk: ResMut<folk::Folk>,
    mut session: ResMut<SimulationSession>,
    mut control: ResMut<direct::Control>,
    (player, editor): (Res<market::Player>, Res<studio::Editor>),
    (chats, ailing): (Res<chat::Chats>, Res<ailing::Ailing>),
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Query<&Interaction, (Changed<Interaction>, With<look::Release>)>,
    (time, real): (Res<Time>, Option<Res<Time<Real>>>),
    cast: Res<figure::Cast>,
    poses: Query<(Entity, &ResidentVisual, &figure::Pose)>,
    mut bodies: Local<Vec<Option<Entity>>>,
) {
    let engine = &mut session.0;
    let talking = talk.session.is_some();
    let partner = talk.session.as_ref().map(|s| s.partner);
    // The player's time goes on in a talk, everybody else's stands still.
    let world = time.delta_secs().min(0.1);
    let own = real
        .filter(|_| talking)
        .map_or(world, |r| r.delta_secs().min(0.1));
    let count = roster::len();
    if !together.pairs.is_empty() || !together.wanted.is_empty() {
        bodies.clear();
        bodies.resize(count, None);
        for (entity, resident, _) in &poses {
            if let Some(i) = roster::index_of(&resident.0)
                && i < count
            {
                bodies[i] = Some(entity);
            }
        }
    }
    let me = player.index;
    let pressed = buttons.iter().any(|i| *i == Interaction::Pressed);
    let enough = !talking && (pressed || keys.just_pressed(KeyCode::KeyX));
    let walks = control.direction.x != 0 || control.direction.z != 0;
    control.pace = 1.;

    let Together {
        pairs,
        wanted,
        turns,
        thrown,
        throw_pulse,
    } = &mut *together;
    let mut thrown_new = Vec::new();
    let throw_key = !talking && keys.just_pressed(KeyCode::KeyG);
    let free = |pairs: &[Pair], w: &Wanted| {
        !pairs
            .iter()
            .any(|p| p.who.iter().any(|i| w.who.contains(i)))
    };
    wanted.retain(|w| {
        let delay_for_talk = talking && w.deed.lasts() && !w.resisted && !w.limp && w.of.is_some();
        if !free(pairs, w) || delay_for_talk {
            return true;
        }
        *turns = turns.wrapping_add(1) % TURNS;
        pairs.push(Pair::new(*w, TURNS + *turns));
        false
    });

    let mut again = Vec::new();
    pairs.retain_mut(|p| {
        let mine = p.who.contains(&me);
        let companion = p.who[1 - p.by];
        let (deed, lasts, is_limp) = (p.common.deed, p.lasts(), p.common.limp);
        let rescue = p.rescue();
        // A patient can be unconscious. A carrier must still be standing.
        let stands = |i: usize| ailing::alive(engine, i) && !ailing.lies(i);
        let [Some(a), Some(b)] = p.who.map(|i| {
            let entity = (*bodies.get(i)?)?;
            Some(poses.get(entity).ok()?.2)
        }) else {
            return false;
        };
        let alive = if is_limp && deed == Deed::Carry {
            stands(p.who[0])
                && !b.buried()
                && (!rescue || (ailing.lies(p.who[1]) && ailing::alive(engine, p.who[1])))
        } else {
            p.who.iter().all(|&i| stands(i))
        };
        // The player has become somebody else, or one of them.
        let changed = p.of.map_or(mine, |i| i != me);
        // The player has a word with one of them.
        let spoken_to = !mine && partner.is_some_and(|i| p.who.contains(&i));
        let dt = if mine || spoken_to { own } else { world };
        if !alive || editor.open || changed {
            return false;
        }
        let (at, facing) = ([a.at(), b.at()], [a.facing, b.facing]);

        // Throwing a carried corpse with G launches it on a ballistic arc.
        if mine
            && !rescue
            && is_limp
            && deed == Deed::Carry
            && p.begun
            && p.common.aloft()
            && p.common.leave.is_none()
            && throw_key
        {
            let ground_y = control.ground_y(at[0].x, at[0].z);
            let fwd = ahead(facing[0]);
            thrown_new.push(Thrown {
                who: p.who[1],
                pos: Vec3::new(at[0].x, ground_y + 0.92, at[0].z) + fwd * 0.42,
                vel: fwd * 4.4 + Vec3::Y * 2.15,
                facing: facing[0] + std::f32::consts::FRAC_PI_2,
                spin: 2.4,
                age: 0.,
            });
            *throw_pulse = Some((me, 0.));
            talk.notice = Some((format!("Melempar tubuh {}", roster::name(p.who[1])), 0.));
            return false;
        }

        // What makes them let go.
        let place = control.point(at[p.by]);
        let edge = place.x.abs().max(place.z.abs()) as f32 > terrain::LIMIT as f32 - EDGE * 10.;
        let wet = control.afloat(at[p.by].x, at[p.by].z);
        let far = (at[1] - at[0]).with_y(0.).length() > 6.;
        // Nobody goes along for ever: hunger, thirst and sleep call (corpses have no needs).
        let long = lasts && !is_limp && p.common.age > LONG && p.common.leave.is_none();
        let calls = if long {
            needs::pressing(engine, companion)
        } else {
            None
        };
        // Two residents have their own day to get on with.
        let own_way = lasts && !is_limp && (p.common.age > p.lasting || folk.danger());
        let enough = if rescue {
            false
        } else if mine {
            (talking && !(p.common.resisted && deed == Deed::Carry)) || enough
        } else {
            spoken_to || own_way
        };
        if let Some(need) = calls.filter(|_| mine) {
            let name = roster::name(companion);
            let why = match need {
                BiologicalNeedKind::Food => "sudah lapar sekali",
                BiologicalNeedKind::Water => "haus sekali",
                BiologicalNeedKind::Sleep => "sudah mengantuk sekali",
            };
            talk.notice = Some((format!("{name} {why} dan pamit sebentar"), 0.));
        }
        let off = lasts && (edge || wet || !rescue && control.fast > 0 || calls.is_some()) || far;
        if off && lasts && edge && p.common.leave.is_none() && mine {
            let name = roster::name(companion);
            talk.notice = Some((format!("{name} tidak mau pergi lebih jauh dari lembah"), 0.));
        }
        // Whoever walks away from an embrace has had enough of it.
        // Nobody takes back what is done with a knife.
        let stab = deed == Deed::Stab;
        let gone = !lasts && mine && !talking && walks && !(stab && p.begun);
        let over = mine && talk.session.as_ref().is_some_and(|s| s.leaving && !s.ended);
        if lasts && mine && talking && p.common.leave.is_none() {
            // They face each other to talk.
            p.again = deed == Deed::HandInHand;
        }
        if off || gone || !lasts && (over || spoken_to) || lasts && enough {
            p.part_ways();
        }
        if p.common.leave.is_some() && !p.begun {
            again.extend(p.again.then(|| p.wanted()));
            return false;
        }

        for w in &mut p.wait {
            *w -= dt;
        }
        if !p.ready {
            p.ready = match &mut p.task {
                None => {
                    let seed =
                        |i: usize| cast.profiles.get(&direct::actor(i)).map_or(0, |p| p.seed);
                    let mix = seed(p.who[0]) ^ seed(p.who[1]).rotate_left(23);
                    p.common.seed = mix ^ hash_str(&format!("{deed:?}"));
                    match fit(p.common, a.seen(), b.seen()) {
                        Ok(task) => {
                            p.task = Some(task);
                            false
                        }
                        Err(plan) => {
                            p.plan = *plan;
                            true
                        }
                    }
                }
                Some(task) => match block_on(poll_once(task)) {
                    Some(plan) => {
                        (p.plan, p.task) = (plan, None);
                        true
                    }
                    None => false,
                },
            };
        }
        let sets_out = p.ready && p.wait.iter().any(|w| *w <= 0.);
        if sets_out && lasts && !is_limp && !folk.along(companion) {
            folk.take(engine, companion);
        }
        let leader = p.who[p.by];
        let place = |engine: &SimulationEngine| {
            let state = engine.world().spatial_state(&direct::actor(leader));
            state.map(|s| s.position())
        };
        if sets_out && deed == Deed::HandInHand && !p.common.resisted {
            if p.escort.is_none() {
                let from = place(engine).filter(|_| p.of.is_none());
                let mut ahead = facing[0];
                let water = |at| Some((at, alarm::waterside(&control.area, at, p.common.seed)?));
                if let Some((from, g)) = from.and_then(water) {
                    let way = |a: GroundPoint, b: GroundPoint| {
                        let [x, z] = [b.x - a.x, b.z - a.z].map(|v| v as f32);
                        x.atan2(z)
                    };
                    p.goal = Some((g.stand, way(g.stand, g.spot)));
                    p.way = folk::way_for_two(&control.area, from, g.stand);
                    // They take hands with the way before them.
                    ahead = p.way.first().map_or(ahead, |to| way(from, *to));
                }
                p.escort = Some(Escort::new(at[1], at[0], ahead));
            }
        } else if sets_out && p.ground.is_none() {
            let open = |to: Vec3| footing(Some(&control), to);
            let rests = (lasts && !(mine && talking)).then_some(p.by);
            let rests = if stab || is_limp { Some(1) } else { rests };
            p.ground = meets(p, at, facing, rests, &open);
            if p.ground.is_none() {
                return false;
            }
        }
        if !p.begun && p.wait.iter().all(|w| *w <= 0.) {
            p.tried += dt;
            if p.tried > TRIES {
                return false;
            }
        }

        // The world goes along.
        let role = p.role(1 - p.by);
        if role != Role::Free {
            follow(engine, &control, companion, at[1 - p.by]);
        }
        if !mine && !rescue && lasts && p.begun && p.common.leave.is_none() && folk.along(leader) {
            if let Some(mut at) = place(engine).filter(|_| !p.way.is_empty()) {
                folk.lead(engine, leader, &p.way);
                // Long enough to get there and to stay a little.
                let mut far = 0.;
                for to in &p.way {
                    far += hail::metres(at, *to);
                    at = *to;
                }
                p.lasting = p.lasting.max(p.common.age + far / GOES + STAYS);
                let [a, b] = [leader, companion].map(roster::name);
                info!("talk: {a} and {b} go to the water hand in hand");
            } else {
                // The one who leads goes the way they always go.
                folk.release(engine, &control.area, leader);
            }
        }
        p.view = p.goal.filter(|g| place(engine) == Some(g.0)).map(|g| g.1);
        if stab && mine && (p.begun || p.ground.is_some()) {
            control.pace = 0.;
        }
        if lasts && mine {
            let c = &p.common;
            control.pace = match deed {
                Deed::HandInHand if c.leave.is_some() => 1.,
                Deed::HandInHand => STROLL,
                // Nobody walks off while somebody is lifted or set down.
                _ if c.leave.is_some() || c.age < UP => 0.,
                _ => LADEN,
            };
        }
        if p.begun && a.done(p.common.turn) && b.done(p.common.turn) {
            again.extend(p.again.then(|| p.wanted()));
            // Unless somebody has walked off in the middle of it.
            again.extend(p.next().filter(|_| !gone && !over));
            if deed == Deed::Carry && p.by == 1 {
                // The player stands where they were set down.
                follow(engine, &control, me, at[1]);
            }
            return false;
        }
        true
    });
    wanted.extend(again);
    thrown.extend(thrown_new);
    if let Some((_, age)) = throw_pulse {
        *age += own;
        if *age > 0.55 {
            *throw_pulse = None;
        }
    }
    thrown.retain_mut(|t| {
        t.age += own;
        t.vel.y -= 9.81 * own;
        let next = t.pos + t.vel * own;
        if !control.area.open(control.point(next)) && !control.afloat(next.x, next.z) {
            t.vel.x = 0.;
            t.vel.z = 0.;
            t.pos.y = next.y;
        } else {
            t.pos = next;
        }
        t.facing += t.spin * own;
        follow(engine, &control, t.who, t.pos);
        let ground_y = control.ground_y(t.pos.x, t.pos.z);
        if t.pos.y <= ground_y || t.age > 3.0 {
            t.pos.y = ground_y;
            follow(engine, &control, t.who, t.pos);
            return false;
        }
        true
    });
    // Whoever is alone again, or was saved like that, goes back to what they
    // were doing.
    for i in 0..count {
        let alone = !chats.holds(i) && !ailing.busy(i) && !pairs.iter().any(|p| p.who.contains(&i));
        if folk.along(i) && alone && !folk.bound(i) {
            folk.release(engine, &control.area, i);
        }
    }
}

#[cfg(test)]
mod tests;
