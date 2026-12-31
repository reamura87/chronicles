//! The children of the place: they grow up beside their parents, the small
//! ones are carried in a sling, and the band outside is a danger to them.
//!
//! Whoever is held by the band is held at its fire and made to work there
//! ([`chronicles_mind::childhood`]). It is told in short chapters and never
//! shown. It ends when they get away, when somebody pays for them, or when
//! those who hold them are beaten. A child is never fought, and one that is
//! lost to a war is simply gone.
use super::cards::{Card, Cards, Deck, Of};
use super::duel::{Duel, Stage};
use super::*;
use crate::figure::body;
use chronicles_core::ResourceAction;
use chronicles_mind::childhood::{Freed, Stage as Years, Way};
use chronicles_motion::bone;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use skin::{Ink, Sign};
use std::collections::BTreeMap;

/// Seconds between two looks at who lives here.
const LOOK: f32 = 2.;
/// So many in a place are not grown up, at most, and so many in all.
const YOUNG: usize = 6;
const MOST: usize = 34;
/// Metres one can go from the fire of those who hold one.
const ROPE: f32 = 9.;
/// Seconds until the first chapter, and between two of them.
const FIRST: f32 = 5.;
const BETWEEN: f32 = 40.;
/// One child in so many is carried off on a day when the band is there.
const DANGER: f32 = 0.07;
/// The band takes nobody this near to the player, in metres.
const SEEN: f32 = 26.;
/// How near one has to be to those who miss a child.
const HEARS: f32 = 3.4;

#[derive(Resource, Default)]
pub(crate) struct Brood {
    look: f32,
    /// The day that has been looked at.
    day: Option<i64>,
    /// Who was held when it was last looked at, and by the fire.
    held: BTreeMap<usize, bool>,
    /// Seconds until the next chapter of the player.
    wait: Option<f32>,
    /// The night in which they may try it is there.
    night: bool,
    /// Whose parents have been told that nobody pays, today.
    refused: Option<(usize, i64)>,
    /// Looks for children in tests as well.
    pub(super) tried: bool,
}

/// The resident with this mind.
fn resident(folk: &folk::Folk, mind: &CharacterId) -> Option<usize> {
    folk.minds_slice().iter().position(|m| m == mind)
}

fn lives(engine: &SimulationEngine, i: usize) -> bool {
    identity::alive(engine, &direct::actor(i))
}

fn ground(p: Vec2) -> GroundPoint {
    GroundPoint {
        x: (p.x * 10.).round() as i32,
        z: (p.y * 10.).round() as i32,
    }
}

fn flat(p: GroundPoint) -> Vec2 {
    Vec2::new(scene_units(p.x), scene_units(p.z))
}

/// The children of those who live here come along on their own feet, one at a
/// time. A place whose people have none gets some, once.
fn grows(
    roster: &mut roster::Roster,
    engine: &mut SimulationEngine,
    folk: &mut folk::Folk,
    control: &direct::Control,
    me: usize,
) -> bool {
    let count = roster.entries.len().min(folk.minds_slice().len());
    let settled = |f: &folk::Folk, i: usize| {
        i != me && lives(engine, i) && !f.society.outlaw(f.mind(i)) && !f.society.foe(f.mind(i))
    };
    if !folk.raised {
        folk.raised = true;
        // The married first: there both of them look after one.
        let mut homes: Vec<usize> = (0..count).filter(|&i| settled(folk, i)).collect();
        let wed = |i: &usize| {
            let p = folk.society.get(folk.mind(*i));
            p.is_none_or(|p| p.spouse.is_none())
        };
        homes.sort_by_key(|i| (wed(i), folk.mind(*i).clone()));
        let few = count < 5;
        let years: &[u32] = if few { &[1, 7] } else { &[1, 6, 9, 14] };
        for (k, &age) in years.iter().enumerate() {
            let turn = k % homes.len().max(1);
            homes.rotate_left(turn);
            let parents: Vec<CharacterId> = homes.iter().map(|&i| folk.mind(i).clone()).collect();
            let has = |s: &chronicles_mind::Society| {
                let here = |p: &&CharacterId| parents.contains(p);
                s.people.iter().any(|p| {
                    let near = Years::of(p.age(s.date)) == Years::of(age);
                    p.alive() && near && p.parents.iter().any(|x| here(&x))
                })
            };
            if age < 9 && has(&folk.society) {
                continue;
            }
            let child = parents.iter().find_map(|p| folk.society.raise(p, age));
            if let Some(c) = child.and_then(|c| folk.society.get(&c)) {
                info!("brood: {} ({age}) grows up here", c.name);
            }
        }
    }
    let here = folk.minds_slice();
    let young = here[..count].iter().filter(|m| folk.society.minor(m)).count();
    if young >= YOUNG || count >= MOST {
        return false;
    }
    // Not at the fire of a band, nor with somebody who is far away now.
    let town = |i: &usize| {
        let place = engine.world().spatial_state(&direct::actor(*i));
        let about = place.is_some_and(|s| control.area.bounds.contains(s.position()));
        about && (*i == me || settled(folk, *i))
    };
    let next = (0..count).filter(|&i| lives(engine, i)).filter(town).find_map(|i| {
        let p = folk.society.get(folk.mind(i))?;
        let of = |c: &&CharacterId| {
            let stage = folk.society.stage(c);
            let walks = matches!(stage, Some(Years::Child | Years::Teen));
            walks && !here.contains(c) && folk.society.get(c).is_some_and(|c| c.alive())
        };
        Some((p.children.iter().find(of)?.clone(), i))
    });
    let Some((child, parent)) = next else {
        return false;
    };
    match roster::raise(roster, engine, folk, control, child, parent) {
        Ok(i) => info!("brood: {} goes about by themselves now", roster::name(i)),
        Err(e) => {
            warn!("brood: {e}");
            return false;
        }
    }
    true
}

/// Where those who hold `i` have their fire, if they live.
fn fire(
    roster: &roster::Roster,
    engine: &SimulationEngine,
    folk: &folk::Folk,
    i: usize,
) -> Option<(usize, GroundPoint)> {
    let b = folk.society.get(folk.mind(i))?.bondage.as_ref()?;
    let by = resident(folk, b.by.as_ref()?)?;
    lives(engine, by).then(|| (by, roster.entries[by].hangout_spot))
}

/// Whether somebody can stand there. What is in the way is known for the home
/// land only, and the fires of the bands are beyond it.
fn free(area: &chronicles_core::WalkArea, at: GroundPoint) -> bool {
    !area.bounds.contains(at) || area.open(at)
}

/// Free ground by the fire.
fn beside(control: &direct::Control, fire: GroundPoint, k: usize) -> GroundPoint {
    (0..14)
        .map(|n| ground(flat(fire) + Vec2::from_angle((k * 5 + n) as f32 * 1.3) * (2.6 + 0.2 * n as f32)))
        .find(|p| free(&control.area, *p))
        .unwrap_or(fire)
}

fn moves(engine: &mut SimulationEngine, i: usize, to: GroundPoint) {
    let _ = engine.relocate_debug(&direct::actor(i), to, &planet::bounds());
}

/// Who of the parents is here.
fn parents(folk: &folk::Folk, engine: &SimulationEngine, i: usize) -> Vec<usize> {
    let p = folk.society.get(folk.mind(i));
    let all = p.map_or(&[][..], |p| &p.parents[..]);
    all.iter()
        .filter_map(|m| resident(folk, m))
        .filter(|&k| lives(engine, k))
        .collect()
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn tend(
    mut brood: ResMut<Brood>,
    mut band: ResMut<bandits::Band>,
    duel: Res<Duel>,
    mut cards: ResMut<Cards>,
    mut talk: ResMut<Talk>,
    mut folk: ResMut<folk::Folk>,
    mut session: ResMut<SimulationSession>,
    roster: Option<ResMut<roster::Roster>>,
    mut control: ResMut<direct::Control>,
    player: Res<market::Player>,
    time: Res<Time>,
) {
    let Some(mut roster) = roster else { return };
    let engine = &mut session.0;
    if engine.is_paused() || !roster.procedural || terrain::solo() {
        return;
    }
    let brood = &mut *brood;
    let me = player.index;
    let dt = time.delta_secs().min(0.1);

    // The player, as a child, in the hands of the band.
    let own = folk.mind(me).clone();
    // Not in the middle of a sentence.
    if talk.session.is_none()
        && let Some(by) = band.takes.take()
        && lives(engine, me)
        && let captor = folk.mind(by).clone()
        && folk.society.capture(&own, Some(captor))
    {
        let to = beside(&control, roster.entries[by].hangout_spot, me);
        moves(engine, me, to);
        control.trail = None;
        (brood.wait, brood.night) = (Some(FIRST), false);
        info!("brood: {} is carried off by {}", roster::name(me), roster::name(by));
        talk.notice = Some((
            folk.society
                .lang
                .pick(
                    "They throw you over a saddle. When you wake there is a strange fire.",
                    "Mereka membawamu pergi. Saat kau terbangun, ada api unggun asing di depanmu.",
                )
                .to_owned(),
            -3.,
        ));
    }
    let bound = folk.society.get(&own).is_some_and(|p| p.bondage.is_some());
    if bound {
        band.rests(20.);
        holds(brood, &mut cards, &mut talk, (&mut folk, engine), &roster, &mut control, me, dt);
    } else if brood.wait.take().is_some() {
        cards.folds(Of::Captive);
    }

    brood.look -= dt;
    if brood.look <= 0. && (!cfg!(test) || brood.tried) {
        brood.look = LOOK;
        if grows(&mut roster, engine, &mut folk, &control, me) {
            return;
        }
        others(brood, &mut talk, (&mut folk, engine), &roster, &control, me, duel.stage == Stage::Peace);
    }
    if !bound && (!cfg!(test) || brood.tried) {
        pleads(brood, &mut cards, &mut talk, (&mut folk, engine), &roster, me);
    }
}

/// A day at the fire of others, chapter by chapter.
#[allow(clippy::too_many_arguments)]
fn holds(
    brood: &mut Brood,
    cards: &mut Cards,
    talk: &mut Talk,
    (folk, engine): (&mut folk::Folk, &mut SimulationEngine),
    roster: &roster::Roster,
    control: &mut direct::Control,
    me: usize,
    dt: f32,
) {
    let own = folk.mind(me).clone();
    let lang = folk.society.lang;
    let Some((by, at)) = fire(roster, engine, folk, me) else {
        // Nobody is left to hold them.
        folk.society.set_free(&own, Freed::Rescued);
        cards.folds(Of::Captive);
        let text = lang.pick(
            "Those who held you are gone. You are free.",
            "Mereka yang menawanmu sudah tiada. Kau bebas.",
        );
        talk.notice = Some((text.to_owned(), -3.));
        return;
    };
    let here = spot(engine, me).unwrap_or(flat(at));
    let off = here - flat(at);
    if off.length() > ROPE + 0.1 {
        let to = ground(flat(at) + off.normalize() * (ROPE - 0.3));
        let to = if free(&control.area, to) { to } else { beside(control, at, me) };
        moves(engine, me, to);
        control.trail = None;
    }
    let wait = brood.wait.get_or_insert(FIRST);
    *wait -= dt;
    if *wait > 0. {
        return;
    }
    let Some(b) = folk.society.get(&own).and_then(|p| p.bondage.clone()) else {
        return;
    };
    let sum = folk.society.ransom(&own).unwrap_or(0);
    let purse = |i: usize| {
        let all = &engine.world().resources;
        all.balance(&direct::actor(i)).unwrap_or(0)
    };
    // Their own coins, or those of a mother or a father.
    let mut pays = parents(folk, engine, me);
    pays.push(me);
    let payer = pays.into_iter().find(|&i| purse(i) >= sum);
    if !brood.night {
        let now = b.now();
        if let Some(k) = cards.takes(Of::Captive) {
            let way = Way::ALL[k.min(2)];
            folk.society.endure(&own, way);
            let ready = folk.society.get(&own).and_then(|p| p.bondage.as_ref());
            brood.night = ready.is_some_and(|b| b.ready());
            brood.wait = Some(if brood.night { 6. } else { BETWEEN });
            cards.folds(Of::Captive);
            return;
        }
        let sign = [Sign::Shield, Sign::Eye, Sign::Heart];
        let cards_of = |k: usize| Card::new(sign[k], Ink::Main, now.ways[k].get(lang));
        cards.lays(Deck {
            of: Of::Captive,
            says: now.told.get(lang).to_owned(),
            cards: (0..3).map(cards_of).collect(),
            left: 1.,
        });
        return;
    }
    let text = match cards.takes(Of::Captive) {
        Some(0) if folk.society.flee_bondage(&own) => {
            leaves(engine, control, me, by, at);
            lang.pick(
                "Under the rope, past the sleeper, and then you run. You are free.",
                "Lolos dari tali, melewati penjaga yang tertidur, lalu kau berlari. Kau bebas.",
            )
        }
        Some(0) => lang.pick(
            "A hand on your collar. Not tonight. But now you know where they stand.",
            "Kerahmu dicengkeram. Bukan malam ini. Tetapi kini kau tahu di mana mereka berjaga.",
        ),
        Some(1) if payer.is_some_and(|i| pay(engine, i, by, sum)) => {
            folk.society.set_free(&own, Freed::Ransomed);
            leaves(engine, control, me, by, at);
            lang.pick(
                "Coins are counted by the fire, and somebody calls you by your own name.",
                "Koin dihitung di dekat api, lalu seseorang memanggilmu dengan namamu sendiri.",
            )
        }
        Some(_) => lang.pick(
            "Not yet. You lie awake and count their steps.",
            "Belum saatnya. Kau berbaring terjaga dan menghitung langkah mereka.",
        ),
        None => {
            let odds = (b.chance() * 100.).round() as i32;
            cards.lays(Deck {
                of: Of::Captive,
                says: lang
                    .pick(
                        "The fire has burned low. Is this the night?",
                        "Api tinggal bara. Apakah malam ini saatnya?",
                    )
                    .to_owned(),
                cards: vec![
                    Card::new(Sign::Run, Ink::Main, format!("{odds}%")),
                    Card::coins(format!("-{sum}"), payer.is_none()),
                    Card::new(Sign::Moon, Ink::Main, lang.pick("Wait", "Tunggu")),
                ],
                left: 1.,
            });
            return;
        }
    };
    cards.folds(Of::Captive);
    talk.notice = Some((text.to_owned(), -3.));
    (brood.night, brood.wait) = (false, Some(BETWEEN));
}

/// Out of the light of the fire, on the side of the town.
fn leaves(
    engine: &mut SimulationEngine,
    control: &mut direct::Control,
    i: usize,
    by: usize,
    fire: GroundPoint,
) {
    let home = -flat(fire).normalize_or(Vec2::X);
    let to = (0..24)
        .map(|k| {
            let side = [0., 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.6][k % 8];
            ground(flat(fire) + Vec2::from_angle(side).rotate(home) * (26. - 4. * (k / 8) as f32))
        })
        .find(|p| free(&control.area, *p));
    info!("brood: {} gets away from {}", roster::name(i), roster::name(by));
    if let Some(to) = to {
        moves(engine, i, to);
        control.trail = None;
    }
}

fn pay(engine: &mut SimulationEngine, from: usize, to: usize, amount: u64) -> bool {
    let (from, to) = (direct::actor(from), direct::actor(to));
    needs::tries(engine, ResourceAction::Pay { from, to, amount })
}

/// The other children: the band takes one now and then, keeps them by its
/// fire, and those who are free go home.
fn others(
    brood: &mut Brood,
    talk: &mut Talk,
    (folk, engine): (&mut folk::Folk, &mut SimulationEngine),
    roster: &roster::Roster,
    control: &direct::Control,
    me: usize,
    peace: bool,
) {
    let count = roster.entries.len().min(folk.minds_slice().len());
    let lang = folk.society.lang;
    // Somebody of the band fell: whoever they held is free at once.
    let mut held = BTreeMap::new();
    for i in (0..count).filter(|&i| i != me) {
        let bound = folk.society.get(folk.mind(i)).is_some_and(|p| p.alive() && p.bondage.is_some());
        if !bound {
            continue;
        }
        let Some((_, at)) = fire(roster, engine, folk, i) else {
            let mind = folk.mind(i).clone();
            folk.society.set_free(&mind, Freed::Rescued);
            let name = roster::name(i);
            talk.notice = Some((
                match lang {
                    Lang::Id => format!("{name} bebas dan boleh pulang."),
                    Lang::En => format!("{name} is free and goes home."),
                },
                -3.,
            ));
            continue;
        };
        held.insert(i, true);
        if !folk.along(i) && !folk.seeking(i) {
            folk.take(engine, i);
        }
        let far = spot(engine, i).map_or(f32::INFINITY, |p| p.distance(flat(at)));
        if far > ROPE + 3. {
            // Saved on the way there, or the fire is somewhere else now.
            moves(engine, i, beside(control, at, i));
        }
    }
    for (&i, _) in brood.held.iter().filter(|(i, _)| !held.contains_key(i)) {
        if i < count && lives(engine, i) {
            folk.release(engine, &control.area, i);
        }
    }
    brood.held = held;

    let day = folk.society.day;
    if brood.day.replace(day).is_none_or(|d| d == day) || !peace || !brood.held.is_empty() {
        return;
    }
    let Some(by) = (0..count).find(|&i| i != me && folk.society.bandit(folk.mind(i)) && lives(engine, i))
    else {
        return;
    };
    let here = spot(engine, me).unwrap_or_default();
    let taken = (0..count).filter(|&i| i != me && lives(engine, i)).find(|&i| {
        let mind = folk.mind(i);
        let walks = matches!(folk.society.stage(mind), Some(Years::Child | Years::Teen));
        let draw = style::unit(roster.world_seed ^ i as u64, day as u64, 0x7A4E);
        let far = spot(engine, i).is_some_and(|p| p.distance(here) > SEEN);
        walks && far && draw < DANGER && !folk.society.outlaw(mind)
    });
    let Some(i) = taken else { return };
    let (child, captor) = (folk.mind(i).clone(), folk.mind(by).clone());
    if folk.society.capture(&child, Some(captor)) {
        folk.take(engine, i);
        moves(engine, i, beside(control, roster.entries[by].hangout_spot, i));
        brood.held.insert(i, true);
        let name = roster::name(i);
        info!("brood: {name} has been carried off");
        talk.notice = Some((
            match lang {
                Lang::Id => format!("{name} dibawa bandit ke api unggun mereka di luar kota!"),
                Lang::En => format!("{name} has been carried off to the fire of the bandits!"),
            },
            -4.,
        ));
    }
}

/// Whoever misses a child asks the player: for the coins, or for more.
fn pleads(
    brood: &mut Brood,
    cards: &mut Cards,
    talk: &mut Talk,
    (folk, engine): (&mut folk::Folk, &mut SimulationEngine),
    roster: &roster::Roster,
    me: usize,
) {
    let day = folk.society.day;
    let found = spot(engine, me).filter(|_| talk.session.is_none()).and_then(|here| {
        brood.held.keys().copied().find_map(|i| {
            if brood.refused == Some((i, day)) {
                return None;
            }
            let near = |&k: &usize| {
                k != me && spot(engine, k).is_some_and(|p| p.distance(here) < HEARS)
            };
            let who = parents(folk, engine, i).into_iter().find(near)?;
            Some((i, who, fire(roster, engine, folk, i)?.0))
        })
    });
    let Some((i, who, by)) = found else {
        cards.folds(Of::Plea);
        return;
    };
    let lang = folk.society.lang;
    let child = folk.mind(i).clone();
    let sum = folk.society.ransom(&child).unwrap_or(0);
    let purse = engine.world().resources.balance(&direct::actor(me)).unwrap_or(0);
    let name = roster::name(i);
    match cards.takes(Of::Plea) {
        Some(0) if pay(engine, me, by, sum) => {
            folk.society.set_free(&child, Freed::Ransomed);
            let player = folk.mind(me).clone();
            let family = parents(folk, engine, i);
            let mut minds: Vec<_> = family.iter().map(|&k| folk.mind(k).clone()).collect();
            minds.push(child.clone());
            for mind in minds {
                if let Some(p) = folk.society.get_mut(&mind) {
                    let b = p.bond(&player);
                    b.affection = (b.affection + 0.45).min(1.);
                    b.trust_good += 3.;
                    b.familiarity = b.familiarity.max(0.5);
                }
            }
            cards.folds(Of::Plea);
            talk.notice = Some((
                match lang {
                    Lang::Id => format!("{}: \"{name} akan pulang! Ini takkan pernah kulupakan.\"", roster::name(who)),
                    Lang::En => format!("{}: \"{name} is coming home! I will never forget this.\"", roster::name(who)),
                },
                -3.,
            ));
        }
        Some(_) => {
            brood.refused = Some((i, day));
            cards.folds(Of::Plea);
        }
        None => cards.lays(Deck {
            of: Of::Plea,
            says: match lang {
                Lang::Id => format!("{}: \"Bandit membawa {name}! Tolong, bawa pulang anakku.\"", roster::name(who)),
                Lang::En => format!("{}: \"The bandits took {name}! Please, bring my child home.\"", roster::name(who)),
            },
            cards: vec![
                Card::coins(format!("-{sum}"), purse < sum),
                Card::new(Sign::Sword, Ink::Main, lang.pick("I will get them", "Akan kujemput")),
                Card::new(Sign::Cross, Ink::Main, lang.pick("Not me", "Aku tak bisa")),
            ],
            left: 1.,
        }),
    }
}

/// A child in a sling, by who carries it.
#[derive(Component)]
pub(crate) struct Sling {
    who: usize,
    /// Whom, and how old: it is made anew when they have grown.
    of: (CharacterId, u32),
}

/// One that is being made, and whom it is of.
type Made = ((CharacterId, u32), Task<figure::Infant>);

/// The infants, on the backs of those who look after them.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn carries(
    mut commands: Commands,
    folk: Option<Res<folk::Folk>>,
    cast: Res<figure::Cast>,
    roster: Option<Res<roster::Roster>>,
    roots: Query<(&figure::Pose, &ResidentVisual)>,
    joints: Query<(Entity, &ChildOf, &body::Joint)>,
    slings: Query<(Entity, &ChildOf, &Sling)>,
    mut art: (ResMut<Assets<Mesh>>, ResMut<Assets<crate::portrait::Portrait>>),
    (mut look, mut making): (Local<f32>, Local<BTreeMap<usize, Made>>),
    time: Res<Time>,
) {
    let Some(folk) = folk.filter(|_| roster.is_some_and(|r| r.procedural)) else {
        return;
    };
    *look -= time.delta_secs();
    if *look > 0. {
        return;
    }
    *look = if making.is_empty() { 1. } else { 0.1 };
    let here = folk.minds_slice();
    let mut wanted: BTreeMap<usize, (CharacterId, u32)> = BTreeMap::new();
    for (i, mind) in here.iter().enumerate() {
        if let Some(c) = folk.society.minds_infant(mind, here) {
            wanted.insert(i, (c.id.clone(), c.age(folk.society.date)));
        }
    }
    for (e, _, s) in &slings {
        if wanted.get(&s.who) == Some(&s.of) {
            wanted.remove(&s.who);
        } else {
            commands.entity(e).despawn();
        }
    }
    making.retain(|i, made| wanted.get(i) == Some(&made.0));
    for (i, of) in wanted {
        let id = direct::actor(i);
        let Some(profile) = cast.profiles.get(&id) else { continue };
        let chest = joints.iter().find(|(_, parent, joint)| {
            joint.0 == bone::CHEST
                && roots.get(parent.parent()).is_ok_and(|r| r.1.0 == id && !r.0.buried())
        });
        let Some((chest, ..)) = chest else { continue };
        // It takes a while to make one, and that is done beside the game.
        let (parent, years) = (*profile, of.1.min(3) as u8);
        let seed = chronicles_mind::rand::hash_str(&of.0.0);
        let make = move || figure::Infant::new(parent, years, seed);
        let infant = match AsyncComputeTaskPool::try_get().filter(|_| !cfg!(test)) {
            Some(pool) => {
                let (_, task) = making
                    .entry(i)
                    .or_insert_with(|| (of.clone(), pool.spawn(async move { make() })));
                let Some(infant) = block_on(poll_once(task)) else { continue };
                making.remove(&i);
                infant
            }
            None => make(),
        };
        commands.entity(chest).insert(Visibility::Inherited);
        let mut sling = commands.spawn((
            Sling { who: i, of },
            ChildOf(chest),
            Transform::default(),
            Visibility::Inherited,
        ));
        infant.lay(&mut sling, &cast, &mut art.0, &mut art.1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_gets_children_who_live_with_their_parents() {
        let (mut roster, mut engine, control, _, mut folk) = roster::build_procedural_world(77, 12);
        let grown = roster.entries.len();
        for _ in 0..12 {
            grows(&mut roster, &mut engine, &mut folk, &control, 0);
        }
        let years: Vec<u32> = (grown..roster.entries.len())
            .map(|i| folk.society.get(folk.mind(i)).unwrap().age(folk.society.date))
            .collect();
        assert!(years.len() >= 2 && years.len() <= YOUNG, "{years:?}");
        assert!(years.iter().all(|y| (4..18).contains(y)), "{years:?}");
        for i in grown..roster.entries.len() {
            assert!(folk.minor(i) && !parents(&folk, &engine, i).is_empty());
        }
        // And one who is still carried.
        let here = folk.minds_slice().to_vec();
        assert!(here.iter().any(|m| folk.society.minds_infant(m, &here).is_some()));
        // It is not done twice.
        let people = folk.society.people.len();
        grows(&mut roster, &mut engine, &mut folk, &control, 0);
        assert_eq!(folk.society.people.len(), people);
    }

    /// A place with a child, and somebody who may hold it.
    #[allow(clippy::type_complexity)]
    fn place() -> (roster::Roster, SimulationEngine, direct::Control, folk::Folk, usize, usize) {
        let (mut roster, mut engine, control, _, mut folk) = roster::build_procedural_world(77, 12);
        for _ in 0..12 {
            grows(&mut roster, &mut engine, &mut folk, &control, 0);
        }
        let child = (0..roster.entries.len()).find(|&i| folk.minor(i)).unwrap();
        let by = (1..roster.entries.len()).find(|&i| !folk.minor(i) && !parents(&folk, &engine, child).contains(&i));
        (roster, engine, control, folk, child, by.unwrap())
    }

    #[test]
    fn who_is_held_goes_home_when_the_band_falls_or_is_paid() {
        for paid in [false, true] {
            let (roster, mut engine, control, mut folk, i, by) = place();
            let (mut brood, mut talk) = (Brood::default(), Talk::default());
            let (child, captor) = (folk.mind(i).clone(), folk.mind(by).clone());
            assert!(folk.society.capture(&child, Some(captor.clone())));
            others(&mut brood, &mut talk, (&mut folk, &mut engine), &roster, &control, 0, true);
            assert!(brood.held.contains_key(&i) && folk.along(i));
            let fire = flat(roster.entries[by].hangout_spot);
            assert!(spot(&engine, i).unwrap().distance(fire) < ROPE);
            if paid {
                let mum = parents(&folk, &engine, i)[0];
                let to = engine.world().spatial_state(&direct::actor(mum)).unwrap().position();
                moves(&mut engine, 0, to);
                // Coins enough for it.
                let sum = folk.society.ransom(&child).unwrap();
                for k in 1..roster.entries.len() {
                    let has = engine.world().resources.balance(&direct::actor(k)).unwrap_or(0);
                    if k != by && has > 0 {
                        pay(&mut engine, k, 0, has);
                    }
                }
                assert!(engine.world().resources.balance(&direct::actor(0)).unwrap() >= sum);
                let mut cards = Cards::default();
                let mut asks = |cards: &mut Cards, folk: &mut folk::Folk, engine: &mut SimulationEngine| {
                    pleads(&mut brood, cards, &mut talk, (folk, engine), &roster, 0);
                };
                asks(&mut cards, &mut folk, &mut engine);
                assert_eq!(cards.deck.as_ref().map(|d| (d.of, d.cards.len())), Some((Of::Plea, 3)));
                cards.picks(Of::Plea, 0);
                asks(&mut cards, &mut folk, &mut engine);
                assert!(cards.deck.is_none());
            } else {
                folk.society.die(&captor, None);
                let _ = engine.execute(SimulationCommand::KillCharacter(direct::actor(by)));
            }
            others(&mut brood, &mut talk, (&mut folk, &mut engine), &roster, &control, 0, true);
            assert!(folk.society.get(&child).unwrap().bondage.is_none(), "{paid}");
            assert!(brood.held.is_empty() && !folk.along(i));
        }
    }

    #[test]
    fn a_captive_child_lives_through_it_and_gets_away() {
        let (roster, mut engine, mut control, mut folk, me, by) = place();
        let own = folk.mind(me).clone();
        folk.society.player = Some(own.clone());
        let captor = folk.mind(by).clone();
        assert!(folk.society.capture(&own, Some(captor)));
        let (mut brood, mut talk, mut cards) = (Brood::default(), Talk::default(), Cards::default());
        let mut chapters = 0;
        for k in 0..60_000 {
            let world = (&mut folk, &mut engine);
            holds(&mut brood, &mut cards, &mut talk, world, &roster, &mut control, me, 0.1);
            if folk.society.get(&own).unwrap().bondage.is_none() {
                break;
            }
            if let Some(d) = &cards.deck {
                assert!(d.of == Of::Captive && d.cards.len() == 3 && !d.says.is_empty());
                chapters += usize::from(!brood.night);
                // Each way in turn, and always the attempt to flee.
                cards.picks(Of::Captive, if brood.night { 0 } else { k % 3 });
            }
        }
        assert!(folk.society.get(&own).unwrap().bondage.is_none());
        assert!(chapters >= 3, "{chapters}");
        let fire = flat(roster.entries[by].hangout_spot);
        assert!(spot(&engine, me).unwrap().distance(fire) > ROPE);
    }

    #[test]
    fn a_child_in_a_sling_is_whole_and_behind_the_back() {
        let all = profile::generate(preview_engine(true).world(), profile::SEED);
        for (years, p) in all.into_values().take(4).enumerate() {
            let infant = figure::Infant::new(p, years as u8, 5 + years as u64);
            let mut deep = 0_f32;
            for (m, at) in infant.meshes() {
                let xyz = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                assert!(!xyz.is_empty() && xyz.iter().flatten().all(|v| v.is_finite()));
                // It is put there as it is, and not moved by joints.
                assert!(m.attribute(Mesh::ATTRIBUTE_JOINT_INDEX).is_none());
                for v in xyz {
                    let v = at.transform_point((*v).into());
                    deep = deep.min(v.z);
                    // Clear of the ground and below the crown of who carries it.
                    assert!((0.55..1.72).contains(&v.y), "{years}: {v}");
                }
            }
            assert!((-0.62..-0.18).contains(&deep), "{deep}");
        }
    }

    #[test]
    fn a_captive_sits_beside_a_fire_outside_the_home_land_too() {
        let mut control = direct::Control::default();
        let wide = control.area.bounds.max.x;
        let fire = GroundPoint { x: wide + 1500, z: -wide - 2400 };
        for k in 0..6 {
            let far = flat(beside(&control, fire, k)).distance(flat(fire));
            assert!((2.4..6.).contains(&far), "{far} m from the fire");
        }
        // At home nobody is put into a wall.
        let wall = direct::rect(0, 0, 40, 40);
        control.area.obstacles.push(wall);
        assert!(!free(&control.area, GroundPoint { x: 0, z: 0 }));
    }
}
