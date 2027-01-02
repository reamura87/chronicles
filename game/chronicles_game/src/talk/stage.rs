//! Everybody's part in the scene, frame by frame: the face they wear, what
//! their body does with it, whom they look at and how near they stand.
//!
//! In a conversation the two speakers live on real time while the world
//! stands still. The listener comes up to where they like to stand, laughs,
//! weeps or folds their arms in the way that is theirs (`bearing`), and the
//! player's own figure is a person too: it looks at them, talks with its
//! hands, bends to somebody in tears and flinches from a raised hand.
//!
//! Two residents who talk with each other (`chat`) do the same, in the time
//! of the world around them: both see to the room between them.
//!
//! Outside a conversation everybody carries what they feel in the way they
//! stand and walk, gives in to it now and then, and looks up when the player
//! comes by: gladly, sorely or in fear, as things are between them.
//!
//! What somebody's body suffers (`ailing`) shows over all of it: the hand on
//! the wound, the pale face, a cough in the middle of a word. Whoever falls
//! is out of every scene until they are on their feet, and whoever looks
//! after them kneels at their side.
//!
//! An open character studio shows the face chosen there instead, just as it
//! would be shown in life, and in the full-length view the body with it.
//!
//! Nothing here reaches the simulation. A step toward the player is only
//! drawn, and it is taken back when the talk is over.
use super::bearing::{self, Gesture, Gestures, Room, Showing};
use super::style::unit;
use super::*;
use chronicles_mind::body::{frailty, shows};
use chronicles_motion::ail::{Ail, Place};
use chronicles_motion::bone;
use chronicles_motion::down::Down;
use chronicles_motion::person::Mood;
use chronicles_motion::together::Deed;

/// How far off, in metres, somebody takes notice of the player.
const NOTICE: f32 = 5.5;
/// Seconds before somebody with an idle moment decides anew whom to look at.
const GLANCE: f32 = 2.1;
/// How much of the time two who go hand in hand look at each other.
const GLANCES: f32 = 0.36;
/// Metres at which two who are about to talk look at each other.
const SEES: f32 = 5.;
/// The most a resident leaves their place for another one, in metres.
const LEANS: f32 = 0.9;
/// Metres from which a stab of pain or a cough can be read in a face.
const READS: f32 = 12.;
/// How near somebody kneels beside one who lies there, and how far off they
/// stand while that one gets up.
pub(super) const KNEELS: f32 = 0.60;
const STANDS_BACK: f32 = 1.25;
/// Metres from somebody who has fallen at which who runs to them turns to
/// them.
const TURNS_TO: f32 = 2.2;

/// One resident's part.
#[derive(Default)]
pub(super) struct Part {
    gestures: Gestures,
    listener: performance::Listener,
    /// The camera and the conversational floor may change independently of the feet.
    place: Option<GroupPlace>,
    /// Which showing of a movement in the studio this is.
    begun: u32,
    /// Seconds they have lived on this stage.
    clock: f32,
    /// The face they wore last, for what, how much of it and in which showing.
    /// It is made anew only when one of these changes.
    worn: Option<((Persona, Cue, f32, u64), figure::face::Expression)>,
    /// How near they have settled to the person they talk with.
    apart: Option<f32>,
    /// The room the player and the one they speak to have made for it.
    room: Option<Room>,
    /// Seconds until they think of their hair again.
    fuss: f32,
    /// When in the talk they last shrank from a touch.
    shrank: f32,
    /// Somebody has just raised a hand against them.
    struck: bool,
    /// They have come to where they were told somebody needs them.
    sought: bool,
    /// Where they have knelt down. It does not follow whoever gets up there.
    knelt: Vec3,
    /// Whom they have knelt down beside.
    cares: Option<usize>,
    /// The player has come near, and they have shrunk from it.
    scared: bool,
    /// What they do in the studio, how often they have, and the seconds
    /// until they do it again.
    moved: Option<(studio::Move, u32, f32)>,
}

#[derive(Default)]
pub(super) struct Stage {
    parts: Vec<Part>,
    stands: Vec<Option<Stand>>,
    // Only three performers need a history, even in a crowded village.
    attention: [cinematic::Attention; 3],
}

/// Where somebody is, as they were drawn last.
#[derive(Clone, Copy)]
#[cfg_attr(test, derive(Default))]
pub(super) struct Stand {
    home: Vec3,
    pub at: Vec3,
    pub eyes: Vec3,
    walking: bool,
    chest: Vec3,
    hips: Vec3,
    shoulders: [Vec3; 2],
}

/// Keep the triangle that was already there when the player joined. Face
/// halfway between the two partners, independent of the order of sessions.
#[derive(Clone, Copy, Debug, PartialEq)]
struct GroupPlace {
    others: [usize; 2],
    at: Vec3,
    forward: Vec3,
}

impl GroupPlace {
    fn take(i: usize, actors: [usize; 3], stands: &[Option<Stand>]) -> Option<Self> {
        let j = actors.iter().position(|&id| id == i)?;
        let mut others = [actors[(j + 1) % 3], actors[(j + 2) % 3]];
        others.sort_unstable();
        let at = stands[i]?.at;
        let axis = |id: usize| (stands[id]?.at - at).with_y(0.).try_normalize();
        let forward = (axis(others[0])? + axis(others[1])?).try_normalize()?;
        Some(Self {
            others,
            at,
            forward,
        })
    }

    fn hold(self, d: &mut figure::Direction, here: Stand) {
        d.yields = true;
        d.planted = true;
        d.aside = (self.at - here.home).with_y(0.);
        d.toward = Some(here.at + self.forward);
    }
}

impl Stand {
    pub fn of(pose: &figure::Pose) -> Self {
        Self {
            home: pose.home(),
            at: pose.at(),
            eyes: pose.eyes(),
            walking: pose.walking(),
            chest: pose.joint(bone::CHEST),
            hips: pose.joint(bone::PELVIS),
            shoulders: [0, 1].map(|k| pose.joint(bone::of(k, bone::ARM))),
        }
    }

    /// The other side of this one, seen from `from`.
    pub fn across(&self, from: Vec3) -> Vec3 {
        2. * self.chest - from
    }

    /// Where somebody who comes from `from` is beside this one, who lies
    /// there.
    pub fn beside(&self, from: Vec3, apart: f32) -> Vec3 {
        let along = (self.eyes - self.hips).with_y(0.).normalize_or(Vec3::X);
        let side = Vec3::Y.cross(along);
        let to = if (from - self.chest).dot(side) < 0. {
            -side
        } else {
            side
        };
        (self.chest + to * apart + along * 0.06).with_y(0.)
    }

    /// The shoulder a hand from `from` is laid on.
    fn shoulder(&self, from: Vec3) -> Vec3 {
        let [a, b] = self.shoulders;
        let near = |p: Vec3| (p - from).with_y(0.).length() - 0.6 * p.y;
        if near(a) < near(b) { a } else { b }
    }
}

/// How things are between a resident and the player.
#[derive(Clone, Copy, Default)]
struct Between {
    warm: f32,
    sore: f32,
    wary: f32,
}

impl Between {
    fn of(folk: &folk::Folk, one: usize, player: usize) -> Self {
        let mind = folk.society.get(folk.mind(one));
        mind.and_then(|p| p.bonds.get(folk.mind(player)))
            .map_or_else(Self::default, |b| Self {
                warm: b.affection.max(b.attraction).clamp(0., 1.),
                sore: b.resentment.max(-b.affection).clamp(0., 1.),
                wary: b.fear.clamp(0., 1.),
            })
    }

    /// The part of the time they look at the player, `near` from 0 at the
    /// edge of their notice to 1 beside them.
    fn interest(self, near: f32) -> f32 {
        let stir = self.warm.max(self.sore).max(0.8 * self.wary);
        (0.14 + 0.34 * near + 0.36 * stir).min(0.9)
    }
}

/// The feeling somebody goes about with, and how much of it there is.
fn feeling(folk: Option<&folk::Folk>, i: usize) -> Option<(Cue, f32)> {
    let person = folk?.society.get(folk?.mind(i))?;
    let (e, amount) = person.affect.dominant()?;
    Some((Cue::of_emotion(e), amount))
}

/// Arrange 2+ NPCs along a conversational semi-circle arc facing `me_home`
/// with stable lateral ordering so speaker swaps never make NPCs trade places.
fn group_spots(
    me_home: Vec3,
    members: &[(usize, Vec3)],
    open: &dyn Fn(Vec3) -> bool,
) -> Vec<(usize, Vec3)> {
    let n = members.len();
    if n < 2 {
        return Vec::new();
    }
    let centroid = members.iter().fold(Vec3::ZERO, |acc, &(_, p)| acc + p) / n as f32;
    let forward = (centroid - me_home).with_y(0.).normalize_or(Vec3::Z);
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);

    let mut sorted = members.to_vec();
    sorted.sort_by(|&(ia, pa), &(ib, pb)| {
        let la = (pa - me_home).dot(right);
        let lb = (pb - me_home).dot(right);
        la.total_cmp(&lb).then_with(|| ia.cmp(&ib))
    });

    let r0 = if n >= 4 { 2.15 } else { 1.95 };
    let step = (0.56_f32).min(1.8 / (n - 1).max(1) as f32);
    let radii = [r0, 1.75, 1.55, 2.20];
    let tweaks = [0., 0.2, -0.2, 0.42, -0.42, 0.7, -0.7];
    let mut placed: Vec<(usize, Vec3)> = Vec::with_capacity(n);

    for (k, &(idx, home)) in sorted.iter().enumerate() {
        let base_theta = (k as f32 - 0.5 * (n - 1) as f32) * step;
        let clearance = |pt: Vec3| {
            let mut min_d = (pt - me_home).with_y(0.).length();
            for &(_, other) in &placed {
                min_d = min_d.min((pt - other).with_y(0.).length());
            }
            min_d
        };
        let mut chosen = None;
        let mut best: Option<(f32, Vec3)> = None;
        'search: for &r in &radii {
            for &dt in &tweaks {
                let theta = base_theta + dt;
                let dir = Quat::from_rotation_y(-theta) * forward;
                let pt = me_home + dir * r;
                if !open(pt) {
                    continue;
                }
                let clr = clearance(pt);
                if clr >= 0.85 {
                    chosen = Some(pt);
                    break 'search;
                }
                if best.is_none_or(|(b, _)| clr > b) {
                    best = Some((clr, pt));
                }
            }
        }
        let spot = chosen.or_else(|| best.map(|(_, p)| p)).unwrap_or(home);
        placed.push((idx, spot));
    }
    placed
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn play(
    talk: Res<Talk>,
    folk: Option<Res<folk::Folk>>,
    player: Res<market::Player>,
    cast: Res<figure::Cast>,
    seeds: Res<Seeds>,
    (editor, generator, booth): (Res<studio::Editor>, Res<studio::Generator>, Res<Booth>),
    shot: Option<Res<TonguePreview>>,
    (view, selection): (Option<Res<viewpoint::View>>, Option<Res<ResidentSelection>>),
    control: Option<Res<direct::Control>>,
    (sky, day, game_settings): (
        Option<Res<weather::Weather>>,
        Option<Res<daylight::Day>>,
        Option<Res<settings::Settings>>,
    ),
    (session, fauna_pet, timber, chores): (
        Option<Res<SimulationSession>>,
        Option<Res<fauna::Petting>>,
        Option<Res<crate::timber::Timber>>,
        Option<Res<crate::build::chores::Chores>>,
    ),
    (together, chats, ailing, alarm, blade, cries, duel): (
        Res<Together>,
        Res<chat::Chats>,
        Res<ailing::Ailing>,
        Res<alarm::Alarm>,
        Res<blade::Blade>,
        Res<cries::Cries>,
        Res<duel::Duel>,
    ),
    mut stage: Local<Stage>,
    mut roots: Query<(&ResidentVisual, &mut figure::Pose)>,
) {
    let Stage {
        parts,
        stands,
        attention,
    } = &mut *stage;
    let count = roster::len();
    if parts.len() < count {
        parts.resize_with(count, Part::default);
    }
    let folk = folk.as_deref();
    let me = player.index;
    let s = talk.session.as_ref();
    let rehearsal = s.filter(|s| s.job.is_some() && !editor.open);
    stands.clear();
    stands.resize(count, None);
    for (resident, pose) in &roots {
        if let Some(i) = roster::index_of(&resident.0)
            && i < count
        {
            stands[i] = Some(Stand::of(pose));
        }
    }
    let neural_on = game_settings.as_deref().is_none_or(|s| s.neural_animation);
    let in_group = s.is_some() && !talk.companions.is_empty();
    // Track the person actually speaking, including a companion finishing
    // their line after the player has moved focus to somebody else.
    let speaker = s
        .into_iter()
        .chain(talk.companions.iter())
        .find(|line| line.speaking_line().is_some() || line.resident_frame().is_some());
    // Two who open a talk in each other's arms make room first, and keep it
    // for as long as they talk. Multi-party talks use an arc around the player.
    let room = if in_group {
        None
    } else {
        s.and_then(|s| {
            let (a, b) = (stands[me]?, stands[s.partner]?);
            let homes = [a.home, b.home];
            let act = s.worn();
            let who = persona(s.partner, &cast, folk, &seeds);
            let like = bearing::distance(who, act.cue, act.strength);
            let near = parts[s.partner].apart.unwrap_or(like);
            let others: Vec<Vec3> = (0..count)
                .filter(|&k| k != me && k != s.partner)
                .filter_map(|k| Some(stands[k]?.at))
                .collect();
            let open = |to: Vec3| {
                footing(control.as_deref(), to)
                    && others.iter().all(|o| (*o - to).with_y(0.).length() > 0.55)
            };
            let kept = parts[me].room.filter(|r| r.holds(homes));
            kept.or_else(|| Room::between(homes, [a.at, b.at], near, &open))
        })
    };
    parts[me].room = room;
    let cast_ids = match (s, talk.companions.as_slice()) {
        (Some(s), [other]) if talk.trio.is_some() && !editor.open => {
            // Stable slots across a change of input focus.
            let mut ids = [me, s.partner, other.partner];
            ids.sort_unstable();
            ids.iter()
                .all(|&id| stands[id].is_some() && !together.busy(id) && !ailing.lies(id))
                .then_some(ids)
        }
        _ => None,
    };
    let group_slots: Vec<(usize, Vec3)> = if in_group
        && cast_ids.is_none()
        && let Some(me_stand) = stands[me]
    {
        let group_ids = talk.participants();
        let members: Vec<(usize, Vec3)> = group_ids
            .iter()
            .filter_map(|&idx| Some((idx, stands[idx]?.home)))
            .collect();
        let bystanders: Vec<Vec3> = (0..count)
            .filter(|&k| k != me && !group_ids.contains(&k))
            .filter_map(|k| Some(stands[k]?.at))
            .collect();
        let open = |to: Vec3| {
            footing(control.as_deref(), to)
                && bystanders
                    .iter()
                    .all(|o| (*o - to).with_y(0.).length() > 0.55)
        };
        group_spots(me_stand.home, &members, &open)
    } else {
        Vec::new()
    };
    // The listener first: the player's figure answers what they do.
    let first = s.map(|s| s.partner).filter(|&i| i < count);
    for i in first
        .into_iter()
        .chain((0..count).filter(|&i| Some(i) != first))
    {
        let id = direct::actor(i);
        let Some((_, mut pose)) = roots.iter_mut().find(|(r, _)| r.0 == id) else {
            continue;
        };
        let who = persona(i, &cast, folk, &seeds);
        let broad = pose.broad();
        let hair = pose.hairdo();
        let stiff = pose.stiff();
        let dt = pose.passed();
        let part = &mut parts[i];
        part.clock += dt;
        let done = |turn: u32| pose.done(turn);
        let mut d = figure::Direction::default();
        let mut hearing = None;
        let work = chores
            .as_deref()
            .zip(control.as_deref())
            .and_then(|(chores, c)| chores.work(i, c))
            .or_else(|| folk?.escort.work(i, control.as_deref()?, part.clock));
        let share = together.share(i);
        let glance = unit(who.seed, 991, (part.clock / GLANCE) as u64);
        let taken = share.as_ref().is_some_and(|s| s.begun || s.stand.is_some());
        let partner = s.map(|s| s.partner);
        let mut blow = None;
        // Who talks, and with whom: with the player (including group companions),
        // with another NPC during live group banter, or in background chats.
        let spoken = match talk.session_of(i) {
            Some(ses) => {
                let with = if in_group
                    && let Some(btarget) = talk.banter_target
                    && let Some(active) = s
                {
                    if i == active.partner {
                        btarget
                    } else {
                        active.partner
                    }
                } else {
                    me
                };
                Some((ses, with))
            }
            None => chats.side(i),
        };

        // Whoever looks after somebody goes down beside them.
        let cares = ailing.tends(i).and_then(|of| Some((of, stands[of]?)));
        let tends = matches!(part.gestures.doing(), Some(d) if d.act == Gesture::Tend);
        let place = cares.map(|(of, o)| match part.cares == Some(of) {
            true if tends => part.knelt,
            true => o.beside(pose.home(), STANDS_BACK),
            false => o.beside(pose.home(), KNEELS),
        });
        match (cares, place) {
            (Some((of, o)), Some(to)) if part.cares != Some(of) => {
                let there = (to - pose.at()).with_y(0.).length() < 0.2;
                let them = (o.chest - pose.at()).with_y(0.).normalize_or_zero();
                let faces = them.dot(pose.turned() * Vec3::Z) > 0.75;
                if there && faces && !pose.walking() {
                    (part.cares, part.knelt) = (Some(of), to);
                    part.gestures.answer(who, Gesture::Tend, 1.);
                }
            }
            (None, _) => part.cares = None,
            _ => {}
        }
        // Somebody who lies there is in everybody's eyes.
        let sight = (0..count)
            .filter(|&k| k != i && ailing.lies(k))
            .find_map(|k| {
                let (o, me) = (stands[k]?, stands[i]?);
                (o.at.distance(me.at) < NOTICE + 2.).then_some(o)
            });

        let whole = selection.as_ref().is_some_and(|s| s.0 == i)
            && view
                .as_ref()
                .is_some_and(|v| v.full_length() && v.study().is_none());
        // A page of the studio shows somebody as they live.
        let lives = editor.living()
            && editor.cue().is_none()
            && selection.as_ref().is_some_and(|s| s.0 == i);
        if editor.open && !lives {
            if let Some(cue) = editor.cue() {
                let mut t = generator.age();
                let mut breath = None;
                if whole {
                    // Another seed is another movement, and it shows at once.
                    if part.begun != generator.begun() {
                        part.begun = generator.begun();
                        part.gestures.anew();
                    }
                    // The body is seen: the seed shows all it does.
                    let m = part.gestures.step(
                        who,
                        broad,
                        &bearing::studio(cue, hair, stiff),
                        dt,
                        done,
                    );
                    d.awake = true;
                    d.bearing = bearing::mood(who, cue, 1.);
                    d.act = m.act;
                    d.weeping = part.gestures.weeping(who);
                    breath = part.gestures.breath(who, cue);
                    if replay(cue).is_some() {
                        t = part.gestures.since();
                    }
                    if cue == Cue::Pain {
                        // Where it hurts belongs to the seed as well.
                        let at = who.way(cue).unit(211) * Place::ALL.len() as f32;
                        d.ail = Ail {
                            place: Some(Place::ALL[at as usize]),
                            pain: 0.8,
                            weak: 0.,
                        };
                    }
                }
                d.mood = style::face(who, cue, 1., 0, (Some(t), breath), true);
                d.tears = bearing::water(who, cue, 1.);
            }
            // With the plain face the body goes its own ways.
            let moves = editor
                .moves()
                .filter(|m| whole && *m != studio::Move::Still);
            if let Some(m) = moves {
                d.awake = true;
                let (_, turn, rest) = match &mut part.moved {
                    Some(now) if now.0 == m => now,
                    new => {
                        part.gestures = Gestures::default();
                        new.insert((m, 0, m.rest(who.seed, 0)))
                    }
                };
                let act = m.act(who.seed, *turn);
                if part.gestures.idle() {
                    *rest -= dt;
                    if *rest <= 0. {
                        *turn += 1;
                        *rest = m.rest(who.seed, *turn);
                        // Short hair has nothing to tuck back.
                        if let Some(act) = act.filter(|a| bearing::can(*a, hair)) {
                            part.gestures.answer(who, act, 0.9);
                        }
                    }
                }
                let show = Showing {
                    stiff,
                    hair,
                    // What they do is chosen here and not by a feeling.
                    leisure: 1e6,
                    ..Showing::plain(Cue::Calm, 0., 0)
                };
                d.act = part.gestures.step(who, broad, &show, dt, done).act;
            } else {
                part.moved = None;
            }
            if editor.cue().is_none() && moves.is_none() || !whole {
                part.gestures = Gestures::default();
            }
            let chosen = selection.as_ref().is_some_and(|s| s.0 == i);
            if let Some((frame, cue)) = booth.frame().filter(|_| chosen) {
                (d.voiced, d.tongue) = (true, frame.tongue);
                d.mood.open = 0.;
                (d.speech, d.mood.round) = (frame.open, frame.round);
                frame.accent(&mut d.mood, cue, 1.);
            }
            if let Some(frame) = shot.as_ref().filter(|_| i == 1).and_then(|p| p.pose) {
                (d.voiced, d.tongue) = (true, frame.tongue);
                d.mood.open = 0.;
                (d.speech, d.mood.round) = (frame.open, frame.round);
            }
        } else if let Some((s, with)) = spoken {
            let real = talk.session_of(i).is_some();
            d.awake = real;
            let _ = partner;
            let other = stands[with];
            d.toward = other.map(|o| o.at);
            d.look = other.map(|o| o.eyes);
            // What is heard leads the lips; without a sound the letters do.
            let sound = s.resident_frame();
            let lips = sound.map_or_else(|| s.lips(), |f| Some((f.open, f.round)));
            let silent = sound.map_or(lips.is_none(), voice::Frame::silent);
            let act = s.worn();
            let (at, home) = (pose.at(), pose.home());
            let beside = |o: Stand, near| home + bearing::place(home, o.at, Some(near));
            let show = Showing {
                stiff,
                talking: !silent,
                clear_face: cast_ids.is_some_and(|ids| ids.contains(&i)),
                suffers: pains(&ailing, i),
                walking: pose.walking(),
                apart: other.map(|o| (o.at - at).with_y(0.).length()),
                clear: other.is_some_and(|o| footing(control.as_deref(), beside(o, 0.9))),
                stirred: s.stirred(),
                hair,
                taken,
                ..Showing::plain(act.cue, act.strength, act.variant)
            };
            if std::mem::take(&mut part.struck) {
                part.gestures.answer(who, Gesture::Start, 0.8);
            }
            let before = part.gestures.doing().copied();
            match s.recoil {
                Some((act, at)) if s.age >= at && part.shrank != at => {
                    part.gestures.answer(who, act, 0.8);
                    part.shrank = at;
                }
                None => part.shrank = 0.,
                _ => {}
            }
            let m = part.gestures.step(who, broad, &show, dt, done);
            blow = strikes(before.as_ref(), m.act.as_ref()).then_some(with);
            d.act = m.act;
            d.weeping = part.gestures.weeping(who);
            d.bearing = bearing::mood(who, act.cue, act.strength);
            d.tears = bearing::water(who, act.cue, act.strength);
            if let Some((cue, k)) = act.tint {
                d.bearing = d.bearing.lerp(&bearing::mood(who, cue, k), 0.4);
            }
            d.mood = s.expression(who, &part.gestures, silent);
            d.blink = s.blink(who);
            if let Some(frame) = sound {
                frame.accent(&mut d.mood, act.cue, s.show);
                d.tongue = frame.tongue;
                d.voiced = true;
            }
            if let Some((open, round)) = lips {
                // A bilabial can close even a surprised mouth, and lips
                // pressed or pushed out loosen to speak.
                d.mood.open = 0.;
                d.mood.press *= 0.35;
                d.mood.pout *= 0.5;
                d.speech = open;
                d.mood.round = round;
                d.articulating = true;
                if let Some(line) = s.speaking_line().filter(|line| line.holding().is_none()) {
                    performance::say(&mut d, who, line, line.shown);
                }
            } else if s.preview.is_none() {
                let source = if real {
                    speaker.filter(|line| line.partner != i && s.speaking <= 0.)
                } else {
                    chats
                        .side(with)
                        .map(|(line, _)| line)
                        .filter(|line| line.speaking_line().is_some())
                };
                if let Some(line) = source {
                    d.look = stands[line.partner].map(|o| o.eyes);
                    hearing = Some((line, act.strength));
                }
            }
            if neural_on && !skin_contact_act(d.act.map(|a| a.act)) {
                d.neural = Some(s.speech_sync(
                    &d.bearing,
                    act.cue,
                    act.strength,
                    d.act.map(|a| a.act),
                    who.seed,
                ));
            }
            if let Some(o) = other {
                // They settle where they like to stand, and shift only when
                // it is worth a step.
                let like = bearing::distance(who, act.cue, act.strength);
                let kept = part.apart.filter(|a| (a - like).abs() < 0.2);
                let near = m.apart.or(kept).unwrap_or(like);
                part.apart = Some(near);
                let there = if real || m.apart.is_some() {
                    beside(o, near)
                } else {
                    // Both see to the room between them, each to half of it.
                    let gap = (o.home - home).with_y(0.).length();
                    home + bearing::place(home, o.home, Some(0.5 * (gap + near)))
                };
                let most = if real { f32::INFINITY } else { LEANS };
                if real && let Some(&(_, spot)) = group_slots.iter().find(|&&(idx, _)| idx == i) {
                    d.aside = (spot - home).with_y(0.);
                    d.yields = true;
                } else if let Some(room) = room.filter(|_| real) {
                    let there = room.other(near);
                    // Shut in, they still do not stand in each other.
                    let blocked = !footing(control.as_deref(), there);
                    let there = if blocked {
                        room.other(room.near)
                    } else {
                        there
                    };
                    d.aside = (there - home).with_y(0.);
                    d.yields = true;
                } else if footing(control.as_deref(), there) {
                    d.aside = (there - home).clamp_length_max(most);
                }
            }
            if !real
                && lips.is_none()
                && let (Some(at), Some(o)) = (stands[i], stands[me])
                && o.at.distance(at.at) < NOTICE
                && unit(who.seed, 953, (part.clock / GLANCE) as u64) < 0.12
            {
                // Somebody stands by.
                d.look = Some(o.eyes);
            }
        } else {
            part.apart = None;
            // The body comes before the heart, unless that is very full. How
            // they bear it changes every now and then.
            let felt = feeling(folk, i);
            let fond = share.as_ref().and_then(|s| fond(s, glance));
            let felt = felt.filter(|f| f.1 > 0.4).or(fond).or(felt);
            let turn = (part.clock / (18. + 22. * unit(who.seed, 957, 0))) as u64;
            let person = folk.and_then(|f| f.society.get(f.mind(i)));
            let ails = person.and_then(|p| shows(p, unit(who.seed, 958, turn)));
            let ails = ails.filter(|a| felt.is_none_or(|f| 0.75 * f.1 < a.1));
            let frets = (sight.is_some() || ailing.helps(i)).then_some((Cue::Worried, 0.85));
            let frets = alarm.runs(i).then_some((Cue::Afraid, 0.9)).or(frets);
            let flees = blade.flees(i).map(|t| match t {
                t if t < 0. => (Cue::Surprised, 1.3),
                _ => (Cue::Afraid, 1.4),
            });
            let own = blade::killer(person, blade.armed(i));
            let frets = own.map(|(cue, k)| (cue, k / 0.7)).or(flees).or(frets);
            // A load shows, and so does having run.
            let strains = |a: Gesture| a.afoot() || matches!(a, Gesture::Lift | Gesture::PutDown);
            let bears = if i == me {
                timber
                    .as_deref()
                    .and_then(|t| t.active_act())
                    .map(|a| (a.0, a.2))
                    .or_else(|| work.as_ref().map(|w| (w.act, w.age)))
            } else {
                work.as_ref().map(|w| (w.act, w.age))
            };
            let bears = bears
                .filter(|(a, age)| strains(*a) && *age >= 0.)
                .map(|b| b.1);
            let strain = airs::strain(bears, pose.winded(), pose.hurries()).filter(|_| !lives);
            // And whoever nothing moves still has something on their mind.
            let phase = 40. * unit(who.seed, 1204, 0);
            let spell = ((part.clock + phase) / airs::lasts(who)) as u64;
            let wet = sky.as_ref().map_or(0., |w| w.rain().max(w.snow()));
            let hour = day.as_ref().map_or(12., |d| d.hour);
            let air = person.map(|p| {
                // In steps, so that a cloud does not change what they think.
                let wet = (4. * wet).round() / 4.;
                airs::wears(who, &airs::Hours::of(p, wet, hour.floor()), spell)
            });
            let faint = felt.is_none_or(|f| f.1 < 0.45);
            let aside =
                air.filter(|_| faint && (felt.is_none() || unit(who.seed, 1205, spell) < 0.5));
            let felt = aside.or(felt.map(|(cue, k)| (cue, k.max(0.45))));
            let ails = ails.map(|(cue, k)| (cue, 1.2 * k));
            let felt = frets.or(ails).or(strain).or(felt);
            let alive = session.as_ref().is_none_or(|s| identity::alive(&s.0, &id));
            let felt = felt.filter(|_| alive);
            let (cue, amount) = felt.unwrap_or((Cue::Calm, 0.));
            if felt.is_some() {
                // Held still, so the face is built once and not every frame.
                let of = (who, cue, amount * 0.7, spell % 3);
                let kept = part.worn.filter(|w| w.0 == of);
                let (_, face) = kept.unwrap_or_else(|| {
                    (of, style::face(who, of.1, of.2, of.3, (None, None), false))
                });
                part.worn = Some((of, face));
                d.mood = face;
            }
            if bears.is_some() {
                // Teeth set, eyes narrowed.
                d.mood.press = d.mood.press.max(0.42);
                d.mood.squint = d.mood.squint.max(0.30);
            }
            if !alive {
                part.gestures = Gestures::default();
            } else if let Some(s) = s.filter(|_| i == me) {
                d.awake = true;
                let other = stands[s.partner];
                d.toward = other.map(|o| o.at);
                d.look = other.map(|o| o.eyes);
                if in_group {
                    (d.aside, d.yields) = (Vec3::ZERO, true);
                } else if let Some(room) = room {
                    (d.aside, d.yields) = (room.back, true);
                }
                let speaks = s.speaking > 0.;
                if speaks && let Some((line, at)) = s.typed_line() {
                    d.articulating = true;
                    (d.speech, d.mood.round) = line.articulation(at);
                    d.mood.open = 0.;
                    d.mood.press *= 0.35;
                    d.mood.pout *= 0.5;
                    performance::say(&mut d, who, line, at);
                    if s.asker.is_some()
                        && let Some(frame) = s.narration.current()
                    {
                        d.voiced = true;
                        d.tongue = frame.tongue;
                        (d.speech, d.mood.round) = (frame.open, frame.round);
                        frame.accent(&mut d.mood, Cue::Curious, 1.);
                    }
                } else if let Some(line) = speaker.or_else(|| s.preview.is_some().then_some(s)) {
                    d.look = stands[line.partner].map(|o| o.eyes);
                    hearing = Some((line, amount));
                }
                if std::mem::take(&mut part.struck) {
                    part.gestures.answer(who, Gesture::Start, 0.8);
                }
                let show = Showing {
                    stiff,
                    talking: speaks,
                    clear_face: cast_ids.is_some(),
                    leisure: 4.,
                    taken,
                    ..Showing::plain(cue, amount * 0.7, spell % 3)
                };
                d.act = part.gestures.step(who, broad, &show, dt, done).act;
                let own = bearing::mood(who, cue, amount * 0.7);
                d.bearing = if speaks {
                    own
                } else {
                    attend(&own, speaker.unwrap_or(s))
                };
                if neural_on && !skin_contact_act(d.act.map(|a| a.act)) {
                    let intent =
                        d.act
                            .map_or_else(chronicles_motion::neural::BodyIntent::neutral, |a| {
                                chronicles_motion::neural::BodyIntent::from_act(
                                    a.act, &d.bearing, a.strength,
                                )
                            });
                    d.neural = Some(chronicles_motion::neural::NeuralDrive {
                        intent,
                        lookahead: if speaks { d.stress * 0.7 } else { 0.0 },
                        expressiveness: s.show.clamp(0.4, 1.0),
                        blend: 1.0,
                        talking: speaks,
                        seed: who.seed ^ u64::from(s.log.len() as u32),
                    });
                }
            } else {
                let suffers = pains(&ailing, i);
                let worst = suffers.into_iter().fold(0., f32::max);
                // Idle gestures may occupy both hands for several seconds.
                // When the cold dominates, reserve them for the rig's
                // warming pose. Work, conversation and urgent reactions
                // have their own paths and can still take the hands.
                let warming = !lives && frets.is_none() && share.is_none()
                    && person.zip(folk).is_some_and(|(p, f)| {
                        let cold = p.body.cold;
                        let rules = &f.society.rules.nature;
                        cold.load >= rules.shelter_danger
                            && cold.hypothermia(rules) >= worst
                    });
                let show = Showing {
                    stiff,
                    walking: pose.walking(),
                    // Whoever is in pain does not rest from it for long.
                    leisure: if lives {
                        1.4
                    } else {
                        7. - 5.6 * (1.7 * worst).min(1.)
                    },
                    suffers,
                    chill: sky
                        .as_ref()
                        .map_or(0., |w| (0.8 * w.rain() + w.snow()).min(1.)),
                    hair,
                    taken: taken || pose.hurries() || warming,
                    ..Showing::plain(cue, amount * 0.9, spell % 3)
                };
                part.fuss -= dt;
                let well = worst < 0.25 && !ailing.busy(i);
                let free = i != me && well && !taken && !pose.walking() && part.gestures.idle();
                if free && !warming && part.fuss < 0. && hair.tied.is_some() {
                    // Not everybody at the same time, and seldom.
                    part.fuss = 8. + 14. * unit(who.seed, 985, part.clock as u64);
                    let at = pose.at();
                    let (gale, rain) = sky.as_ref().map_or((0., 0.), |w| {
                        let wind = breeze::velocity(at.xz(), w.time).length();
                        (
                            (wind * (1. + 0.4 * w.cloud() + 0.55 * w.rain()) - 2.) / 5.,
                            w.rain(),
                        )
                    });
                    let hour = day.as_ref().map_or(12., |d| d.hour);
                    let wish = bearing::grooming(who, hour, gale, rain);
                    if wish.is_some() && wish != hair.tied && part.clock > 6. {
                        let act = if wish == Some(true) {
                            Gesture::TieHair
                        } else {
                            Gesture::LetDownHair
                        };
                        part.gestures.answer(who, act, 0.6);
                        part.fuss = 90.;
                    }
                }
                d.awake |= lives;
                if lives && !whole {
                    part.gestures = Gestures::default();
                } else {
                    d.act = part.gestures.step(who, broad, &show, dt, done).act;
                }
                d.bearing = bearing::mood(who, cue, amount * 0.9);
                if neural_on && !lives && !taken && !skin_contact_act(d.act.map(|a| a.act)) {
                    let intent = d.act.map_or_else(
                        || {
                            chronicles_motion::neural::BodyIntent::from_act(
                                Gesture::LeanIn,
                                &d.bearing,
                                (amount * 0.65).max(0.2),
                            )
                        },
                        |a| {
                            chronicles_motion::neural::BodyIntent::from_act(
                                a.act, &d.bearing, a.strength,
                            )
                        },
                    );
                    d.neural = Some(chronicles_motion::neural::NeuralDrive {
                        intent,
                        lookahead: 0.0,
                        expressiveness: 0.65,
                        // They stand and hold themselves their own way; this only
                        // keeps it alive.
                        blend: if pose.walking() { 0.0 } else { 0.5 },
                        talking: false,
                        seed: who.seed,
                    });
                }
                // Nobody weeps all day long. It comes over them.
                d.weeping = d
                    .act
                    .filter(|a| bearing::tearful(a.act))
                    .and_then(|_| part.gestures.weeping(who));
                d.tears = bearing::water(who, cue, amount * 0.9);
                if cue == Cue::Cry && d.weeping.is_none() {
                    d.tears = d.tears.min(0.3);
                }
                if i != me
                    && !lives
                    && let (Some(folk), Some(o)) = (folk, stands[me])
                {
                    let calls = talk.caller == Some(i);
                    let between = Between::of(folk, i, me);
                    regard(&mut d, part, between, stands[i], o, calls);
                    let far = stands[i].map_or(f32::INFINITY, |s| s.at.distance(o.at));
                    let shaken = ailing.condition(i).shock;
                    if between.wary.max(shaken) > 0.4 && between.wary > 0.25 && far < 3.4 {
                        // Whoever has been hurt has not forgotten it.
                        if !std::mem::replace(&mut part.scared, true) && !taken {
                            let act = if between.wary + shaken > 1.1 {
                                Gesture::Cower
                            } else {
                                Gesture::Shrink
                            };
                            part.gestures.answer(who, act, between.wary.max(shaken));
                        }
                    } else if far > NOTICE + 1. {
                        part.scared = false;
                    }
                }
                if let (Some(at), Some(o)) = (stands[i], chats.meets(i).and_then(|o| stands[o]))
                    && o.at.distance(at.at) < SEES
                {
                    // They have seen each other, and one of them waits.
                    d.look = Some(o.eyes);
                    if !at.walking {
                        d.toward = Some(o.at);
                    }
                }
                if let (Some(o), None) = (sight, cares) {
                    d.look = Some(o.eyes);
                }
                if alarm.runs(i) {
                    // Nothing else is in their eyes.
                    (d.toward, d.look) = (None, None);
                }
                if let (Some((spot, since)), Some(at), Some(c)) =
                    (alarm.looks(i), stands[i], control.as_deref())
                {
                    if !std::mem::replace(&mut part.sought, true) {
                        part.gestures.answer(who, Gesture::HandToChest, 0.8);
                    }
                    let spot = c.local(spot);
                    let spot = Vec3::new(spot.x, at.at.y, spot.y);
                    d.toward = Some(spot);
                    d.look = Some(at.eyes + about(spot - at.at, since, who));
                } else {
                    part.sought = false;
                }
            }
        }
        if let Some(share) = share {
            with_somebody(&mut d, &share, &pose, stands[share.other], glance);
            // Whoever is with somebody the player speaks to lets go of them.
            d.awake |= partner == Some(share.other);
        }
        if let Some(of) = ailing.comes_to(i).filter(|of| part.cares != Some(*of)) {
            d.aids = Some(of);
            if let Some(o) = stands[of].filter(|o| o.chest.distance(pose.at()) < TURNS_TO) {
                (d.toward, d.look) = (Some(o.chest), Some(o.eyes));
            }
        }
        if let (Some(at), Some(s), Some(c)) = (blade.stares(i), stands[i], control.as_deref())
            && i != me
        {
            // A noise, or something terrible before their eyes: they turn
            // to it before they do anything else.
            let at = at - Vec3::new(c.origin.x as f32, 0., c.origin.y as f32);
            d.toward = Some(at.with_y(s.at.y));
            d.look = Some(at);
        }
        if let (Some((_, o)), Some(to)) = (cares, place) {
            if footing(control.as_deref(), to) {
                d.aside = (to - pose.home()).with_y(0.);
            }
            d.toward = Some(o.chest);
            d.look = Some(o.eyes);
            d.lies = Some(o.shoulder(pose.at()) + Vec3::Y * 0.05);
        }
        if let (Some(trio), Some(ids), Some(here)) = (talk.trio.as_ref(), cast_ids, stands[i])
            && !taken
            && let Some(slot) = ids.iter().position(|&id| id == i)
        {
            if part
                .place
                .is_none_or(|p| !p.others.iter().all(|other| ids.contains(other)))
            {
                part.place = GroupPlace::take(i, ids, stands);
                attention[slot] = cinematic::Attention::from_pose(&pose.direction);
            }
            if let Some(place) = part.place {
                place.hold(&mut d, here);
                if trio.age == 0. && trio.turn.is_some() {
                    debug!(
                        "Group mark {i} at {:.4}, {:.4}, yaw {:.4}",
                        here.at.x, here.at.z, pose.facing
                    );
                }
            }
            attention[slot].direct(trio, &mut d, [i, me], who, stands, dt);
            if (trio.age == 0. && trio.turn.is_some()) || d.act.is_some_and(|a| a.age == 0.) {
                debug!(
                    "Group performance {i}: gesture {:?}, neural {}, reach {:?}",
                    d.act.map(|a| (a.act, a.age)),
                    d.neural.is_some(),
                    d.reach
                );
            }
            part.listener = default();
        } else if let Some((line, own)) = hearing.filter(|_| !taken && !ailing.lies(i)) {
            part.place = None;
            part.listener.hear(line.partner, line, dt);
            part.listener.react(&mut d, who, line.worn(), own);
        } else {
            part.place = None;
            part.listener = performance::Listener::default();
        }
        if !editor.open || whole || lives {
            let near = editor.open || d.awake || {
                let both = stands[i].zip(stands[me]);
                both.is_some_and(|(a, b)| a.at.distance(b.at) < READS)
            };
            suffer(&mut d, who, &pose, &ailing, i, near);
        }
        if let Some(a) = blade.agony(i).filter(|_| !editor.open) {
            agony(&mut d, who, &pose, &a);
        }
        if ailing.lies(i) && !editor.open {
            let helper = ailing.beside(i).and_then(|k| stands[k]);
            lie(&mut d, who, &pose, &ailing, i, helper);
            part.gestures = Gestures::default();
            if together.limp_carried(i) {
                // Keep dead face/pallor/fixed gaze, but let carry::borne drive the cradled body.
                d.down = None;
            }
            // A child that is lost is not shown: they are simply gone.
            d.buried = folk.is_some_and(|f| f.minor(i) && !f.lives(i))
                || i != me
                && folk.is_some_and(|f| {
                    let p = f.society.get(f.mind(i));
                    p.and_then(|p| p.death)
                        .is_some_and(|day| day < f.society.date)
                });
        } else if let Some(age) = together.throw_cue(i)
            && !editor.open
            && share.is_none()
        {
            d.awake = true;
            d.act = Some(chronicles_motion::person::Doing {
                act: Gesture::WardOff,
                own: who.seed,
                seed: 0x7468_726f,
                strength: 0.9,
                age,
                turn: 0x7468_726f,
            });
        } else if let Some((act, age)) = blade
            .jolted(i)
            .map(|t| (Gesture::Buckle, t))
            .or_else(|| blade.cowers(i).map(|t| (Gesture::Cower, t)))
            && blade.agony(i).is_none()
            && !editor.open
        {
            // Something has knocked against them, or they hide from it.
            d.awake = true;
            d.act = Some(chronicles_motion::person::Doing {
                act,
                own: who.seed,
                seed: 0x7761_7200,
                strength: 1.0,
                age,
                turn: 0x7761_7200 ^ act as u32,
            });
        } else if let Some(s) = blade.strike.filter(|s| s.with_axe)
            && !editor.open
            && share.is_none()
        {
            let [attacker, victim] = s.who;
            if i == attacker {
                if let Some(v) = stands[victim] {
                    d.toward = Some(v.chest);
                    d.look = Some(v.eyes);
                }
                d.awake = true;
                d.act = Some(chronicles_motion::person::Doing {
                    act: Gesture::ChopTree,
                    own: who.seed,
                    seed: 0x6178_656b,
                    strength: 1.0,
                    age: s.age,
                    turn: 0x6178_656b,
                });
                d.bearing.tense = d.bearing.tense.max(0.85);
            } else if i == victim && s.age >= s.times.hit {
                if let Some(a) = stands[attacker] {
                    d.toward = Some(a.chest);
                    d.look = Some(a.eyes);
                }
                d.awake = true;
                d.mood.squint = d.mood.squint.max(0.82);
                d.mood.open = d.mood.open.max(0.55);
                d.act = Some(chronicles_motion::person::Doing {
                    act: Gesture::Buckle,
                    own: who.seed,
                    seed: 0x6178_6576,
                    strength: 1.0,
                    age: (s.age - s.times.hit).max(0.),
                    turn: 0x6178_6576,
                });
            }
        } else if let Some((attacker, victim, age, is_punch)) = talk.strike_cue
            && !editor.open
        {
            if i == attacker && age < 0.75 {
                d.awake = true;
                d.act = Some(chronicles_motion::person::Doing {
                    act: Gesture::AlmostSlap,
                    own: who.seed,
                    seed: if is_punch { 0x7075_6e63 } else { 0x736c_6170 },
                    strength: if is_punch { 1.0 } else { 0.85 },
                    age,
                    turn: if is_punch { 0x7075_6e63 } else { 0x736c_6170 },
                });
            } else if i == victim && age > 0.12 && age < 0.85 {
                d.awake = true;
                d.mood.squint = d.mood.squint.max(0.75);
                d.mood.open = d.mood.open.max(0.45);
                d.act = Some(chronicles_motion::person::Doing {
                    act: if is_punch {
                        Gesture::Buckle
                    } else {
                        Gesture::Wince
                    },
                    own: who.seed,
                    seed: if is_punch { 0x6275_636b } else { 0x7769_6e63 },
                    strength: if is_punch { 0.95 } else { 0.80 },
                    age: age - 0.12,
                    turn: if is_punch { 0x6275_636b } else { 0x7769_6e63 },
                });
            }
        }
        if i == me && let Some(age) = talk.bow.filter(|_| !editor.open) {
            d.act = Some(chronicles_motion::person::Doing {
                act: chronicles_motion::act::Act::Bow,
                own: who.seed,
                seed: 0x626f_7773,
                strength: 1.,
                age,
                turn: 0x626f_7773,
            });
        }
        if !editor.open && !ailing.lies(i) && share.is_none() {
            let foe = |k: usize| stands[k].filter(|_| k != i);
            fences(&mut d, who, i, me, &duel, &foe);
        }
        if let Some((frame, cue)) = cries.frame(i).filter(|_| !editor.open) {
            // What pain does to the mouth stays, under what it cries.
            (d.voiced, d.tongue) = (true, frame.tongue);
            if !frame.silent() {
                d.mood.open *= 0.25;
                d.mood.press *= 0.2;
                d.speech = frame.open;
                d.mood.round = frame.round;
                frame.accent(&mut d.mood, cue, 1.);
            }
        }
        if let Some(other) = blow {
            parts[other].struck = true;
        }
        if i == me
            && !editor.open
            && s.is_none()
            && !ailing.lies(i)
            && share.is_none()
            && let Some(pet) = fauna_pet.as_deref().filter(|p| p.active)
        {
            d.toward = Some(pet.target_pos);
            d.look = Some(pet.target_pos);
            d.lies = Some(pet.target_pos);
            d.awake = true;
            d.act = Some(chronicles_motion::person::Doing {
                act: Gesture::Pet,
                own: who.seed,
                seed: u64::from(pet.turn),
                strength: 1.0,
                age: pet.age,
                turn: pet.turn,
            });
            d.mood.smile = d.mood.smile.max(0.75);
            d.mood.squint = d.mood.squint.max(0.22);
            d.bearing.toward = d.bearing.toward.max(0.5);
            d.bearing.droop = d.bearing.droop.max(0.18);
        }
        if i == me
            && !editor.open
            && s.is_none()
            && !ailing.lies(i)
            && share.is_none()
            && let Some(t) = timber.as_deref()
            && let Some((act, turn, age, target)) = t.active_act()
        {
            if let Some(pos) = target {
                d.toward = Some(pos);
                d.look = Some(pos);
                if matches!(act, Gesture::Pet | Gesture::Gather) {
                    d.lies = Some(pos);
                }
            }
            d.awake = true;
            d.act = Some(chronicles_motion::person::Doing {
                act,
                own: who.seed,
                seed: u64::from(turn),
                strength: 1.0,
                age,
                turn,
            });
            d.bearing.tense = d.bearing.tense.max(0.45);
        }
        let own = timber.as_deref().and_then(|t| t.active_act());
        if (i != me || own.is_none())
            && !editor.open
            && !ailing.lies(i)
            && share.is_none()
            && let Some(w) = work
        {
            if w.turns {
                (d.toward, d.look, d.lies) = (Some(w.at), Some(w.at), Some(w.at));
            }
            // Before zero they only turn to it.
            if w.age >= 0. {
                d.act = Some(chronicles_motion::person::Doing {
                    act: w.act,
                    own: who.seed,
                    seed: u64::from(w.turn),
                    strength: 1.0,
                    age: w.age,
                    turn: w.turn,
                });
            }
        }
        if let Some(scene) = rehearsal.filter(|_| !taken)
            && (i == me || i == scene.partner)
            && let (Some(player), Some(npc)) = (stands[me], stands[scene.partner])
        {
            let shoulder = player.shoulders[1 - pose.handed()];
            cinematic::direct(scene, &mut d, i == me, player, npc, shoulder);
        }
        if !editor.open || whole || lives {
            performance::exert(&mut d, pose.winded());
        }
        if pose.direction != d {
            pose.direction = d;
        }
    }
}

/// Somebody with a sword, or on the point of drawing one: what they do with
/// it, and whom they do not let out of their eyes.
fn fences(
    d: &mut figure::Direction,
    who: Persona,
    i: usize,
    me: usize,
    duel: &duel::Duel,
    at: &dyn Fn(usize) -> Option<Stand>,
) {
    use super::duel::Stage;
    let asks = match duel.stage {
        Stage::Comes { who, .. } | Stage::Asks { who, .. } => Some(who),
        _ => None,
    };
    let fencer = duel.fencer(i);
    let foe = match (fencer, asks) {
        (Some(f), _) => f.foe,
        (None, Some(a)) if i == me => Some(a),
        (None, Some(a)) if i == a => Some(me),
        _ => None,
    };
    if let Some(o) = foe.and_then(at) {
        (d.toward, d.look, d.aside) = (Some(o.chest), Some(o.eyes), Vec3::ZERO);
    }
    if fencer.is_some() {
        d.awake = true;
        d.fights = duel.fights() || fencer.is_some_and(|f| f.foe.is_some());
        d.act = duel.doing(i, who.seed);
        d.neural = None;
        d.bearing.tense = d.bearing.tense.max(0.7);
        // Brows down, the jaw set.
        d.mood.squint = d.mood.squint.max(0.42);
        d.mood.press = d.mood.press.max(0.45);
        d.mood.smile = d.mood.smile.min(0.);
        return;
    }
    // Before it comes to that they talk with their hands.
    let (act, age) = match duel.stage {
        Stage::Asks { who, age, .. } if who == i && age < 5. => (Gesture::Tell, age),
        Stage::Asks { who, age, .. } if who == i => (Gesture::FoldArms, age - 5.),
        _ => match duel.shouts {
            Some(t) if i == me => (Gesture::FistUp, t),
            _ => return,
        },
    };
    d.awake = true;
    d.act = Some(chronicles_motion::person::Doing {
        act,
        own: who.seed,
        seed: 0x726f_6200,
        strength: 0.9,
        age,
        turn: 0x726f_6200 ^ act as u32,
    });
}

/// Acts requiring exact procedural skin-to-skin or prop contact keep pure
/// procedural authority so hands never miss cheeks, wounds, hair, or pets.
fn skin_contact_act(act: Option<Gesture>) -> bool {
    act.is_some_and(Gesture::by_hand)
}

/// Where somebody looks, from their eyes, who has come to find somebody `way`
/// from them, for `since` seconds: there first, then all about, then there
/// once more.
fn about(way: Vec3, since: f32, who: Persona) -> Vec3 {
    let first = if unit(who.seed, 993, 0) < 0.5 {
        1.
    } else {
        -1.
    };
    let own = 0.85 + 0.3 * unit(who.seed, 993, 1);
    let (yaw, down) = match since / own {
        t if t < 1.1 => (0., 1.5),
        t if t < 2.4 => (0.95, 0.5),
        t if t < 3.8 => (-1.05, 0.5),
        _ => (-0.10, 1.4),
    };
    let way = way.with_y(0.).normalize_or(Vec3::Z);
    Quat::from_rotation_y(first * yaw) * way * 4. - Vec3::Y * down
}

/// How much somebody is in pain, out of strength and beside themselves.
fn pains(ailing: &ailing::Ailing, i: usize) -> [f32; 3] {
    let now = ailing.condition(i);
    [now.pain, now.weak, now.shock]
}

/// What somebody's body does to them, whatever they are about.
fn suffer(
    d: &mut figure::Direction,
    who: Persona,
    pose: &figure::Pose,
    ailing: &ailing::Ailing,
    i: usize,
    near: bool,
) {
    let now = ailing.condition(i);
    if now.pain > 0.02 {
        d.ail.place = now.site.map(|s| Place::ALL[s as usize]);
        d.ail.pain = now.pain;
    }
    let weak = now.weak.max(0.5 * now.fever).max(0.6 * frailty(now.years));
    d.ail.weak = d.ail.weak.max(weak);
    (d.pale, d.worn) = (now.pale.min(1.), now.worn.min(1.));
    // Heavy lids, and the skin round them drawn together.
    d.mood.lids -= 0.30 * d.worn;
    d.mood.squint += 0.08 * d.worn;
    d.cough = ailing.cough(i);
    if near {
        style::stab(who, &mut d.mood, pose.pang());
        if let Some(fit) = &d.cough {
            style::cough(&mut d.mood, &fit.beat(), fit.cough.strength);
        }
    }
}

/// Somebody whose legs have given way, and who knows of nothing for a while.
fn lie(
    d: &mut figure::Direction,
    who: Persona,
    pose: &figure::Pose,
    ailing: &ailing::Ailing,
    i: usize,
    helper: Option<Stand>,
) {
    let Some(down) = ailing.down(i) else { return };
    if down.wound.is_some() {
        ebbs(d, who, pose, down);
        return;
    }
    let awake = if down.gone { 0. } else { down.awake() };
    // The face goes slack, and does not know where it is afterwards.
    let slack = Expression {
        open: 0.17,
        brow: 0.06,
        inner: 0.05,
        ..default()
    };
    let (cue, k) = if down.up.is_some() {
        (Cue::Confused, 0.65)
    } else {
        (Cue::Tired, 1.)
    };
    let dazed = style::face(who, cue, k, 0, (None, None), false);
    *d = figure::Direction {
        mood: slack.lerp(dazed, awake),
        blink: down.lids(),
        awake: d.awake,
        aside: pose.aside(),
        ail: d.ail,
        pale: if down.gone { 1. } else { d.pale.max(0.85) },
        worn: d.worn.max(0.6),
        down: Some(down),
        look: helper
            .filter(|_| down.up.is_some_and(|t| t > 3.2))
            .map(|o| o.eyes),
        ..default()
    };
}

/// The face and the tears of somebody with a blade in them, or just out.
fn agony(d: &mut figure::Direction, who: Persona, pose: &figure::Pose, a: &blade::Agony) {
    let air = (Some(a.age), None);
    let own = style::face(who, a.cue, 1.05, 0, air, true);
    let pain = style::face(who, Cue::Pain, 1.1, 0, air, true);
    d.mood = own.lerp(pain, a.pain);
    // They gasp for air.
    let gasps = (0.5 + 0.5 * (std::f32::consts::TAU * 0.62 * a.age).sin()).powi(2);
    d.mood.open = d.mood.open.max(0.10 + 0.26 * gasps);
    style::stab(who, &mut d.mood, pose.pang());
    let wet = match a.cue {
        Cue::Cry => 1.,
        Cue::Sad | Cue::Pleading => 0.7,
        Cue::Afraid => 0.45,
        _ => 0.16,
    };
    d.tears = d.tears.max(wet * (a.age / 1.5).min(1.));
    d.bearing = d.bearing.lerp(&bearing::mood(who, a.cue, 1.), 0.6);
    d.ail = Ail {
        place: Some(a.place),
        pain: 1.,
        weak: d.ail.weak.max(0.35 * (a.age / 4.).min(1.)),
    };
    d.pale = d.pale.max((a.age / 14.).min(0.8));
    (d.act, d.weeping) = (None, None);
}

/// Somebody who bleeds to death. What they feel is still in their face when
/// they lie there, and leaves it with them. The eyes stay open, and rest
/// where they happened to look.
fn ebbs(d: &mut figure::Direction, who: Persona, pose: &figure::Pose, down: Down) {
    let awake = down.awake();
    let own = |k: u64| unit(who.seed, 0xdead, k);
    // The jaw drops and nothing holds the brows any more.
    let slack = Expression {
        open: 0.13 + 0.12 * own(0),
        brow: 0.03,
        inner: 0.04,
        ..default()
    };
    let dead = down.gone && down.dead.is_none_or(|t| t > 0.25);
    let rests = Vec2::new(0.55 * own(1) - 0.28, 0.12 + 0.34 * own(2));
    *d = figure::Direction {
        mood: slack.lerp(d.mood, awake),
        blink: down.lids(),
        awake: d.awake,
        aside: pose.aside(),
        ail: d.ail,
        tears: if down.gone { 0. } else { d.tears },
        pale: if down.gone { 1. } else { d.pale.max(0.75) },
        worn: d.worn.max(0.75),
        down: Some(down),
        look: d.look.filter(|_| !dead && awake > 0.6),
        fixed: dead.then_some(rests),
        ..default()
    };
}

/// What shows in the face of somebody who has somebody dear at hand, by their
/// own way of showing it, and more so while they look at each other.
fn fond(share: &together::Share, glance: f32) -> Option<(Cue, f32)> {
    if share.resisting {
        return Some((Cue::Angry, 0.90));
    }
    if share.resisted {
        return None;
    }
    if let Some(moved) = moved(share) {
        return Some(moved);
    }
    let near = !matches!(share.deed, Deed::Handshake | Deed::Salim);
    let cue = if near && share.warmth > 0.6 {
        Cue::Love
    } else {
        Cue::Smile
    };
    let looks = if glance > GLANCES { 0. } else { 0.15 };
    (share.warmth > 0.35).then_some((cue, 0.30 + 0.40 * share.warmth + looks))
}

/// What a step from one thing to the next does to a face while it is taken:
/// whoever offers is shy about it, whoever is asked cannot believe it at
/// first, and in the end both are happy.
pub(super) fn moved(share: &together::Share) -> Option<(Cue, f32)> {
    if !share.begun || share.resisted {
        return None;
    }
    let (t, gives) = (share.age, share.part == 0);
    Some(match share.deed {
        Deed::HighFive => (Cue::Laugh, 0.75),
        Deed::Pinky if t < 0.9 => (Cue::Curious, 0.6),
        Deed::Pinky => (Cue::Smile, 0.95),
        Deed::Flower if gives && t < 2.6 => (Cue::Shy, 0.9),
        Deed::Flower if gives => (Cue::Relieved, 0.85),
        Deed::Flower if t < 1.5 => (Cue::Surprised, 0.8),
        Deed::Flower => (Cue::Love, 0.9),
        Deed::Avow if gives && t < 1.6 => (Cue::Shy, 0.85),
        Deed::Avow if !gives && t < 0.9 => (Cue::Surprised, 0.6),
        Deed::Avow => (Cue::Love, 1.),
        Deed::Ring if gives && t < 3.1 => (Cue::Pleading, 0.7),
        Deed::Ring if gives => (Cue::Love, 1.),
        Deed::Ring if t < 1.9 => (Cue::Surprised, 1.),
        Deed::Ring if t < 4.6 => (Cue::Grateful, 1.),
        Deed::Ring => (Cue::Laugh, 0.8),
        Deed::Vows if t < 2.2 => (Cue::Proud, 0.7),
        Deed::Vows => (Cue::Love, 1.),
        // By turns, so that they do not laugh as one.
        Deed::Dance if (t * 0.28 + 0.5 * share.part as f32).fract() < 0.4 => (Cue::Laugh, 0.75),
        Deed::Dance => (Cue::Smile, 1.),
        Deed::Foreheads => (Cue::Love, 0.95),
        _ => return None,
    })
}

/// What it changes that two do something together. `glance` is new every
/// couple of seconds.
fn with_somebody(
    d: &mut figure::Direction,
    share: &together::Share,
    pose: &figure::Pose,
    other: Option<Stand>,
    glance: f32,
) {
    if let Some((stand, facing)) = share.stand {
        d.aside = stand - pose.home();
        d.toward = Some(pose.at() + Quat::from_rotation_y(facing) * Vec3::Z * 2.);
    }
    if let Some(o) = other {
        // Two who go somewhere look where they go, and at each other now and
        // then.
        d.look = match share.deed {
            Deed::HandInHand if glance > GLANCES => None,
            Deed::Carry if share.stand.is_none() && glance > 0.55 => None,
            _ => Some(o.eyes),
        };
    }
    d.blink = d.blink.max(share.face.lids);
    // Lips that kiss are neither open nor drawn into a smile.
    let lips = share.face.lips;
    d.mood.pout = d.mood.pout.max(0.85 * lips);
    d.mood.smile *= 1. - 0.7 * lips;
    d.mood.open *= 1. - lips;
    d.mood.press *= 1. - lips;
    d.speech *= 1. - lips;
}

/// Whether the blow that is held back has just come.
fn strikes(before: Option<&bearing::Doing>, now: Option<&bearing::Doing>) -> bool {
    // A flinch begins while the hand is still on its way.
    const AHEAD: f32 = 0.10;
    let (Some(a), Some(b)) = (before, now) else {
        return false;
    };
    let at = b.act.blow(b.seed).map(|t| t - AHEAD);
    a.turn == b.turn && at.is_some_and(|t| a.age < t && b.age >= t)
}

/// How the player's figure stands before what it sees.
fn attend(own: &Mood, s: &Session) -> Mood {
    let act = s.worn();
    let k = act.strength.min(1.);
    let mut m = own.lerp(&Mood::default(), 0.5);
    match act.cue {
        // Bends toward somebody in tears or in shame.
        Cue::Cry | Cue::Sad | Cue::Pleading | Cue::Ashamed => {
            m.toward += 0.55 * k;
            m.droop += 0.15 * k;
        }
        Cue::Angry => {
            m.toward -= 0.45 * k;
            m.tense += 0.35 * k;
        }
        Cue::Smirk | Cue::Disgust => m.toward -= 0.25 * k,
        Cue::Laugh | Cue::Love | Cue::Smile => m.toward += 0.2 * k,
        _ => {}
    }
    m
}

/// What the player's coming by does to somebody who goes about their day.
fn regard(
    d: &mut figure::Direction,
    part: &Part,
    between: Between,
    me: Option<Stand>,
    player: Stand,
    calls: bool,
) {
    let Some(me) = me else { return };
    let far = (player.at - me.at).with_y(0.).length();
    if far > NOTICE {
        return;
    }
    let near = ((NOTICE - far) / (NOTICE - 1.2)).clamp(0., 1.);
    // Whom they look at is settled anew every couple of seconds, for each
    // person at their own times.
    let own = me.home.x.abs().fract();
    let turn = (part.clock / GLANCE + own).floor();
    let draw = unit(turn as u64, 951, 0);
    if calls || draw < between.interest(near) {
        d.look = Some(player.eyes);
    }
    let beside = far < REACH + 0.3;
    if calls || beside && !me.walking && between.sore < 0.45 {
        // Somebody who comes that close is faced, unless they are not
        // welcome.
        d.toward = Some(player.at);
    }
    // Who is afraid of the player draws back from them.
    let shy = between.wary * near;
    d.bearing.toward -= 0.8 * shy;
    d.bearing.closed = (d.bearing.closed + 0.5 * shy).min(1.);
    d.bearing.tense = (d.bearing.tense + 0.4 * shy + 0.3 * between.sore * near).min(1.);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_places_keep_both_feet_and_heading_between_all_speaker_cuts() {
        let mut stands = [
            Vec3::ZERO,
            Vec3::new(-0.8, 0., -1.4),
            Vec3::new(0.8, 0., -1.4),
        ]
        .map(|at| {
            Some(Stand {
                home: at,
                at,
                eyes: at + Vec3::Y * 1.55,
                ..default()
            })
        });
        for i in 0..3 {
            let place = GroupPlace::take(i, [0, 1, 2], &stands).unwrap();
            assert_eq!(Some(place), GroupPlace::take(i, [0, 2, 1], &stands));
            let mut d = figure::Direction::default();
            for target in [1, 2, 0, 2, 1, 0] {
                stands[target].as_mut().unwrap().eyes.y += 0.03;
                let look = stands[target].unwrap().eyes;
                d.look = Some(look);
                let here = stands[i].unwrap();
                place.hold(&mut d, here);
                assert_eq!(d.look, Some(look));
                assert!(d.planted);
                assert_eq!(d.aside, Vec3::ZERO);
                assert_eq!(d.toward, Some(here.at + place.forward));
            }
        }
    }

    #[test]
    fn group_spots_separates_npcs_and_preserves_seat_order_across_speaker_swaps() {
        let me = Vec3::ZERO;
        let pair_ab = [
            (1, Vec3::new(-0.8, 0., -1.4)),
            (2, Vec3::new(0.8, 0., -1.4)),
        ];
        let pair_ba = [
            (2, Vec3::new(0.8, 0., -1.4)),
            (1, Vec3::new(-0.8, 0., -1.4)),
        ];
        let spots_ab = group_spots(me, &pair_ab, &|_| true);
        let spots_ba = group_spots(me, &pair_ba, &|_| true);
        assert_eq!(spots_ab.len(), 2);
        assert_eq!(
            spots_ab, spots_ba,
            "seat order must not swap when active speaker changes"
        );
        let d_pair = (spots_ab[0].1 - spots_ab[1].1).with_y(0.).length();
        assert!(d_pair >= 0.85, "two NPCs too close: {d_pair}");
        for &(_, p) in &spots_ab {
            assert!(
                (p - me).with_y(0.).length() >= 0.85,
                "NPC too close to player: {p}"
            );
        }

        let trio = [
            (1, Vec3::new(-1.0, 0., -1.5)),
            (2, Vec3::new(0.0, 0., -1.6)),
            (3, Vec3::new(1.0, 0., -1.5)),
        ];
        let spots_trio = group_spots(me, &trio, &|_| true);
        assert_eq!(spots_trio.len(), 3);
        for i in 0..spots_trio.len() {
            assert!((spots_trio[i].1 - me).with_y(0.).length() >= 0.85);
            for j in (i + 1)..spots_trio.len() {
                let d = (spots_trio[i].1 - spots_trio[j].1).with_y(0.).length();
                assert!(d >= 0.85, "trio NPCs {i} and {j} too close: {d}");
            }
        }
    }

    #[test]
    fn group_spots_never_falls_back_to_blocked_candidate() {
        let me = Vec3::ZERO;
        let home_a = Vec3::new(-0.9, 0., -1.2);
        let home_b = Vec3::new(0.9, 0., -1.2);
        let spots = group_spots(me, &[(1, home_a), (2, home_b)], &|_| false);
        assert_eq!(spots, vec![(1, home_a), (2, home_b)]);
    }
}
