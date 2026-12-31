//! The war the ruler of the town begins, from the word to the way home.
//!
//! The cause is named on the square. The garrison goes from one to the next
//! and calls them up, the player among them; a few words, and everybody
//! follows the banner out. The other side waits before a fort of stakes. When
//! too few of them are left in the open their leader calls them in, the ram
//! goes to the gate, and it ends when he is taken, or when ours falls or
//! turns back. Whoever is caught on the way home sits in their cage.
//!
//! Why there is war and what it leaves behind is `chronicles_mind::foreign`;
//! how they fight is the watch's ([`super`]), which this only tells where to
//! stand. The fort is `fort`, the banners are `banner`.
use super::super::cards::{Card, Cards, Deck, Of};
use super::super::cell::{self, Cell, Over};
use super::super::voice::Cry;
use super::*;
use chronicles_mind::foreign::{Outcome, title};
use skin::{Ink, Sign};

pub(crate) mod banner;
pub(crate) mod board;
pub(crate) mod fort;

use fort::Fort;

/// Most who are called up, and who hold the field against them.
const CALLED: usize = 7;
const FOES: usize = 10;
/// Those who still stand behind the gate.
const HELD: usize = 3;
/// Seconds a player has to answer, and one line of a speech takes.
const ANSWER: f32 = 25.;
const LINE: f32 = 4.4;
/// Metres before the gate of the fort where the two sides meet.
const FIELD: f32 = 30.;
/// Seconds the ram needs with everybody at it.
const RAM: f32 = 24.;
/// Seconds to go through what is left on the field.
const SPOILS: f32 = 45.;
/// Whoever is so far from all of them has got away.
const AWAY: f32 = 42.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Phase {
    #[default]
    Rest,
    /// The cause is named.
    Cries,
    Calls,
    Speaks,
    Marches,
    Field,
    /// They run for the fort.
    Falls,
    Ram,
    Storm,
    Spoils,
    Flight,
    Taken,
}

#[derive(Resource, Default)]
pub(crate) struct Host {
    phase: Phase,
    age: f32,
    /// Who leads ours and theirs.
    king: Option<usize>,
    lord: Option<usize>,
    /// Where they gather, and where the two sides meet.
    square: Vec2,
    field: Vec2,
    pub(crate) fort: Option<Fort>,
    /// Whom somebody goes to call, and who goes.
    calls: Vec<(usize, usize, bool)>,
    /// Where they stand, and in which phase that was looked for.
    places: (Phase, Vec<Vec2>),
    /// Lines of the speech that have been said.
    said: usize,
    think: f32,
    /// How many of each side there were.
    came: [usize; 2],
    /// The peace before it, for the debug mode.
    waits: f32,
    /// Somebody asked for it.
    pub(crate) begins: bool,
}

impl Host {
    /// For films: how far it is, and whom to stand by.
    pub(crate) fn scene(&self) -> (String, Option<usize>) {
        (format!("{:?}", self.phase), self.king)
    }

    pub(super) fn on(&self) -> bool {
        !matches!(self.phase, Phase::Rest | Phase::Taken)
    }

    /// Places for everybody, looked for once.
    fn stand(&mut self, area: &WalkArea, at: Vec2, to: Vec2) -> Vec<Vec2> {
        if self.places.0 != self.phase || self.places.1.is_empty() {
            self.places = (self.phase, room(area, at, to, 28));
        }
        self.places.1.clone()
    }

    /// What the banner on the screen says, and where it points.
    fn goal(&self, folk: &folk::Folk) -> Option<(String, Option<Vec2>)> {
        let lang = folk.society.lang;
        let c = folk.society.foreign.campaign.as_ref()?;
        let me = c.joined == Some(true);
        let king = title(folk.society.era).get(lang);
        let (text, at) = match self.phase {
            Phase::Rest => return None,
            Phase::Cries => (
                match lang {
                    Lang::En => format!("The {king} speaks on the square"),
                    Lang::Id => format!("Pengumuman {king} di alun-alun"),
                },
                Some(self.square),
            ),
            Phase::Calls | Phase::Speaks if me => (
                lang.pick("Gather on the square", "Berkumpul di alun-alun")
                    .to_owned(),
                Some(self.square),
            ),
            Phase::Marches if me => (
                lang.pick("Follow the banner", "Ikuti panji ke medan perang")
                    .to_owned(),
                Some(self.field),
            ),
            Phase::Field if me => (
                match lang {
                    Lang::En => format!("Break the line of {}", c.town),
                    Lang::Id => format!("Pecahkan barisan {}", c.town),
                },
                Some(self.field),
            ),
            Phase::Falls | Phase::Ram if me => (
                lang.pick("Bring the ram to the gate", "Dobrak gerbang benteng")
                    .to_owned(),
                self.fort.as_ref().map(Fort::gate),
            ),
            Phase::Storm if me => (
                match lang {
                    Lang::En => format!("Take {} alive", c.lord),
                    Lang::Id => format!("Tangkap {} hidup-hidup", c.lord),
                },
                self.fort.as_ref().map(|f| f.at),
            ),
            Phase::Spoils if me => (
                lang.pick("Victory! Take what you find", "Menang! Ambil jarahanmu")
                    .to_owned(),
                None,
            ),
            Phase::Flight if me => (
                lang.pick("Beaten. Run for the town!", "Kalah. Lari ke kota!")
                    .to_owned(),
                Some(self.square),
            ),
            Phase::Taken => (
                lang.pick("A prisoner of war", "Tawanan perang").to_owned(),
                None,
            ),
            _ => return None,
        };
        Some((text, at))
    }
}

/// Which of the residents somebody is.
fn index(folk: &folk::Folk, who: &CharacterId) -> Option<usize> {
    folk.minds_slice().iter().position(|m| m == who)
}

/// Places in rows, looking at `to` from `at`.
fn row(at: Vec2, to: Vec2, k: usize) -> Vec2 {
    let ahead = (to - at).normalize_or(Vec2::X);
    let side = [0., 1., -1., 2., -2., 3., -3.][k % 7] * 1.45;
    at - ahead * (1.6 * (k / 7) as f32) + ahead.perp() * side
}

/// So many places in rows that one can get to from `at`.
fn room(area: &WalkArea, at: Vec2, to: Vec2, n: usize) -> Vec<Vec2> {
    let from = ground(at);
    let ways = |p: &Vec2| {
        let p = ground(*p);
        p == from || area.open(p) && area.route(from, p, 24).is_some()
    };
    (0..4 * n + 14)
        .map(|k| row(at, to, k))
        .filter(ways)
        .take(n)
        .collect()
}

/// Everybody of a side stands at a place of their own.
fn forms(
    (folk, engine): (&mut folk::Folk, &mut SimulationEngine),
    area: &WalkArea,
    who: impl Iterator<Item = (usize, Vec2)>,
    runs: bool,
) -> usize {
    let mut there = 0;
    let mut long = 0;
    for (i, to) in who {
        let Some(at) = spot(engine, i) else { continue };
        let gap = at.distance(to);
        if gap < 1.3 {
            there += 1;
            continue;
        }
        let state = engine.world().spatial_state(&direct::actor(i));
        let still = state.is_some_and(|s| s.destination().is_none());
        // Ways that lead far are looked for a few at a time.
        if still && (gap < 14. || long < 3) {
            long += usize::from(gap >= 14.);
            sends(folk, engine, area, i, to, (runs || gap > 26., gap >= 14.));
        }
    }
    there
}

fn away(engine: &mut SimulationEngine, i: usize, k: usize) {
    let at = GroundPoint {
        x: 9_000 + 20 * (k % 40) as i32,
        z: 9_200,
    };
    let _ = engine.relocate_debug(&direct::actor(i), at, &planet::bounds());
}

fn horn(sound: Option<&soundscape::Sound>, own: u64) {
    if let Some(sound) = sound {
        let what = soundscape::timber_audio::TimberSfx::WarHorn;
        sound.trigger_timber(what, (own % 4) as u8, 0.8, 0., 1.);
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(crate) fn tend(
    (mut host, mut watch): (ResMut<Host>, ResMut<Watch>),
    mut duel: ResMut<Duel>,
    mut talk: ResMut<Talk>,
    mut folk: ResMut<folk::Folk>,
    mut session: ResMut<SimulationSession>,
    roster: Option<ResMut<roster::Roster>>,
    (mut control, village): (ResMut<direct::Control>, Res<build::Village>),
    player: Res<market::Player>,
    mut ailing: ResMut<ailing::Ailing>,
    together: Res<Together>,
    (mut cards, mut cell): (ResMut<Cards>, ResMut<Cell>),
    sound: Option<Res<soundscape::Sound>>,
    time: Res<Time>,
) {
    let engine = &mut session.0;
    let Some(mut roster) = roster.filter(|r| r.procedural && watch.on) else {
        return;
    };
    let Some(town) = village.town.clone().filter(|_| !engine.is_paused()) else {
        return;
    };
    let host = &mut *host;
    let watch = &mut *watch;
    let folk = &mut *folk;
    let dt = time.delta_secs().min(0.1);
    let me = player.index;
    let lang = folk.society.lang;
    let sound = sound.as_deref();
    let Some(here) = spot(engine, me) else { return };

    if folk.society.foreign.campaign.is_none() {
        if host.phase != Phase::Rest {
            // Another world, or it was called off.
            leaves(host, watch, &mut duel, &mut control);
        }
        host.waits += dt;
        let asked = std::mem::take(&mut host.begins) || wanted_war() && host.waits > 12.;
        let calm = watch.front.is_none() && folk.society.army.war.is_none();
        if asked && calm {
            host.waits = f32::NEG_INFINITY;
            let k = folk.society.worst().unwrap_or(0);
            folk.society.wages_war(k);
        }
        if let Some(f) = &mut host.fort {
            // It stands empty until nobody is near it.
            f.age += dt;
            if f.age > 60. && f.at.distance(here) > 45. {
                f.falls(&mut control);
                host.fort = None;
            }
        }
        return;
    }
    if let Some(f) = &host.fort {
        f.stands(&mut control);
    }

    watch.mustered = host.on();
    let was = host.age;
    host.age += dt;
    let beat = {
        host.think -= dt;
        let due = host.think <= 0.;
        if due {
            host.think = 0.35;
        }
        due
    };
    let count = roster.entries.len().min(folk.minds_slice().len());
    let fit = |engine: &SimulationEngine, ailing: &ailing::Ailing, i: usize| up(engine, ailing, i);
    let men: Vec<usize> = (0..count)
        .filter(|&i| i != me && folk.society.serves(folk.mind(i)).is_some())
        .filter(|&i| fit(engine, &ailing, i))
        .collect();
    let foes: Vec<usize> = (0..count)
        .filter(|&i| i != me && folk.society.foe(folk.mind(i)))
        .filter(|&i| fit(engine, &ailing, i))
        .collect();
    if host.on() {
        for &i in &men {
            if folk.duty.insert(i) || folk.free(i) {
                folk.take(engine, i);
            }
        }
    }
    let joined = folk
        .society
        .foreign
        .campaign
        .as_ref()
        .and_then(|c| c.joined);
    let mut next = None;
    match host.phase {
        Phase::Rest => {
            // By day, and when nothing else is going on.
            let calm = watch.front.is_none()
                && !watch.law.hunts()
                && !cell.holds()
                && !duel.fights()
                && talk.session.is_none();
            let day = !life::night(engine) || wanted_war();
            let near = here.length() < 130.;
            if !calm || !day {
                return;
            }
            if !near {
                misses(host, folk, &mut talk);
                return;
            }
            // Whoever is left of another war is in the way.
            for i in 0..count {
                if folk.society.foe(folk.mind(i)) {
                    away(engine, i, i);
                }
            }
            let Some(fort) = Fort::finds(&control, &town, roster.world_seed) else {
                warn!("campaign: nowhere to fight");
                folk.society.foreign.campaign = None;
                return;
            };
            let gate = fort.gate();
            host.field = fort.muster + (gate - fort.muster).normalize_or(Vec2::X) * 5.;
            host.square = (0..24)
                .map(|k| Vec2::from_angle(k as f32 * 0.9) * (3. + 0.4 * k as f32))
                .find(|p| control.area.open(ground(*p)))
                .unwrap_or(Vec2::ZERO);
            host.fort = Some(fort);
            host.lord = None;
            host.king = folk.society.warlord().and_then(|w| index(folk, &w));
            if let Some(i) = host.king {
                let who = folk.mind(i).clone();
                folk.society.calls_up(&who);
                if let Some(s) = folk.society.army.men.get_mut(&who) {
                    s.grade = Grade::Captain;
                }
            }
            horn(sound, engine.tick());
            let text = folk.society.casus_belli(lang).unwrap_or_default();
            info!("campaign: {text}");
            talk.notice = Some((text, -7.));
            next = Some(Phase::Cries);
        }
        Phase::Cries => {
            if beat {
                gathers(host, folk, engine, &control.area, &men);
            }
            if was < 5.
                && host.age >= 5.
                && let (Some(i), Some(text)) = (host.king, folk.society.casus_belli(lang))
            {
                duel.say(i, text, Cue::Angry);
            }
            if host.age > 11. {
                calls(host, folk, engine, &men, me);
                next = Some(Phase::Calls);
            }
        }
        Phase::Calls => {
            if beat {
                gathers(host, folk, engine, &control.area, &men);
            }
            let mut left = std::mem::take(&mut host.calls);
            for (whom, who, spoken) in &mut left {
                let Some((a, b)) = spot(engine, *who).zip(spot(engine, *whom)) else {
                    *spoken = true;
                    continue;
                };
                let gap = a.distance(b);
                if *whom == me {
                    asks(
                        host,
                        folk,
                        engine,
                        (&mut duel, &mut cards),
                        me,
                        *who,
                        gap,
                        spoken,
                    );
                    if !*spoken && gap > 2.2 && beat {
                        let to = b + (a - b).normalize_or(Vec2::X) * 1.6;
                        sends(folk, engine, &control.area, *who, to, (gap > 6., true));
                    }
                    continue;
                }
                if *spoken {
                    continue;
                }
                if gap < 2.4 || host.age > 16. {
                    *spoken = true;
                    let name = folk.society.name_of(folk.mind(*whom));
                    let short = name.split(' ').next().unwrap_or(&name).to_owned();
                    let line = match lang {
                        Lang::En => format!("{short}! You are called up. Take a blade."),
                        Lang::Id => format!("{short}! Namamu dipanggil. Ambil senjatamu."),
                    };
                    duel.say(*who, line, Cue::Determined);
                    let mind = folk.mind(*whom).clone();
                    if !ailing.busy(*whom) && !together.busy(*whom) {
                        folk.society.calls_up(&mind);
                    }
                } else if beat {
                    let to = b + (a - b).normalize_or(Vec2::X) * 1.5;
                    sends(folk, engine, &control.area, *who, to, (true, gap > 14.));
                }
            }
            let done = left.iter().all(|c| c.2);
            host.calls = left;
            let answered = folk.society.foreign.campaign.as_ref();
            let answered = answered.is_none_or(|c| c.joined.is_some());
            if done && answered && host.age > 8. || host.age > 48. {
                cards.folds(Of::Call);
                if let Some(c) = folk.society.foreign.campaign.as_mut() {
                    c.joined.get_or_insert(false);
                }
                host.calls.clear();
                next = Some(Phase::Speaks);
            }
        }
        Phase::Speaks => {
            if beat {
                gathers(host, folk, engine, &control.area, &men);
            }
            let words = folk.society.speech(lang);
            let start = 6.;
            if let Some(line) = words.get(host.said)
                && host.age > start + LINE * host.said as f32
            {
                host.said += 1;
                if let Some(i) = host.king {
                    talk.notice = Some((format!("{}: \"{line}\"", roster::name(i)), 0.));
                    duel.say(i, line.clone(), Cue::Proud);
                }
            }
            if host.age > start + LINE * words.len() as f32 {
                cheers(&mut duel, &men, host.king);
                horn(sound, engine.tick() + 1);
                next = Some(Phase::Marches);
            }
        }
        Phase::Marches => {
            let theirs = host.fort.as_ref().map_or(host.field, |f| f.at);
            let start = host.fort.as_ref().map_or(host.field, |f| f.muster);
            let spots = host.stand(&control.area, start, theirs);
            let place = |k: usize| spots.get(k).copied().unwrap_or(start);
            let all = leads_first(&men, host.king);
            let there = if beat {
                let places = all.iter().enumerate();
                let places = places.map(|(k, &i)| (i, place(k)));
                forms((folk, engine), &control.area, places, false)
            } else {
                0
            };
            if there * 10 >= all.len() * 7 && beat || host.age > 100. {
                for (k, &i) in all.iter().enumerate() {
                    // Whoever has lost the way is there as well.
                    let to = place(k);
                    let far = |p: Option<Vec2>, q: Vec2| p.is_none_or(|p| p.distance(q) > 22.);
                    if far(spot(engine, i), to) && far(spot(engine, i), here) {
                        let _ = engine.relocate_debug(&direct::actor(i), ground(to), &control.area);
                    }
                }
                // Four for every five of these, who have worked in the fields
                // until today, and one for the player.
                let n = all.len() * 4 / 5 + usize::from(joined == Some(true));
                let n = n.clamp(3, FOES);
                let minds = folk.society.opposes(n);
                let both = (&*control, &*village);
                let door = host.fort.as_ref().map_or(theirs, Fort::before);
                joins(&mut roster, folk, engine, both, minds, door, false);
                let lord = folk.society.foreign.campaign.as_ref();
                let lord = lord.and_then(|c| c.king.clone());
                host.lord = lord.and_then(|l| index(folk, &l));
                let came = (0..folk.minds_slice().len())
                    .filter(|&i| folk.society.foe(folk.mind(i)))
                    .filter(|&i| identity::alive(engine, &direct::actor(i)))
                    .count();
                host.came = [all.len(), came];
                if came < 2 {
                    warn!("campaign: nobody came");
                    next = Some(Phase::Spoils);
                } else {
                    watch.front = Some(Front {
                        town: String::new(),
                        step: Step::Marches,
                        age: 0.,
                        came,
                        gate: host.field,
                        camp: ground(theirs),
                        felled: 0,
                        field: Some(Lines {
                            goals: [host.field; 2],
                            truce: false,
                            waits: host.lord,
                        }),
                    });
                    horn(sound, engine.tick() + 2);
                    if let Some(i) = host.king {
                        let text = lang.pick(
                            "There are their banners! Forward!",
                            "Itu panji mereka! Maju!",
                        );
                        duel.say(i, text, Cue::Angry);
                    }
                    next = Some(Phase::Field);
                }
            }
        }
        Phase::Field | Phase::Storm => {
            let storm = host.phase == Phase::Storm;
            let lord_lies = host.lord.is_none_or(|i| !foes.contains(&i));
            let king_lies = host.king.is_none_or(|i| !men.contains(&i));
            let alone = men.len() + usize::from(duel.fights());
            let few = |n: usize, of: usize| n * 3 <= of;
            // Without a leader, or with nobody to lead.
            let lost = host.age > 2. && (king_lies || few(men.len(), host.came[0]) && alone < 3);
            let rest = foes.iter().filter(|i| Some(**i) != host.lord).count();
            if storm && (lord_lies || rest == 0 && host.age > 60.) {
                next = Some(Phase::Spoils);
            } else if lost {
                next = Some(Phase::Flight);
            } else if !storm && host.age > 2. && few(rest, host.came[1]) {
                next = Some(Phase::Falls);
            } else if host.age > 240. {
                let better = men.len() > foes.len();
                next = Some(match (better, storm) {
                    (true, true) => Phase::Spoils,
                    (true, false) => Phase::Falls,
                    _ => Phase::Flight,
                });
            }
            match next {
                Some(Phase::Falls) => {
                    if let Some(i) = host.lord {
                        let text = lang.pick("Back! Into the fort!", "Mundur! Masuk ke benteng!");
                        duel.say(i, text, Cue::Angry);
                    }
                    let text = lang.pick(
                        "Their leader calls them back",
                        "Pemimpin mereka memerintahkan mundur",
                    );
                    talk.notice = Some((text.to_owned(), -2.));
                }
                Some(Phase::Flight) => {
                    let who = host.king.filter(|i| men.contains(i));
                    if let Some(i) = who.or(men.first().copied()) {
                        let text = lang.pick(
                            "Back! It is lost! Back to the town!",
                            "Mundur! Kita kalah! Kembali ke kota!",
                        );
                        duel.say(i, text, Cue::Afraid);
                    }
                    horn(sound, engine.tick());
                }
                Some(Phase::Spoils) => {
                    if let Some(i) = host.lord {
                        captures(folk, engine, &mut ailing, i);
                    }
                    cheers(&mut duel, &men, host.king);
                    let lord = folk.society.foreign.campaign.as_ref();
                    let (lord, town) =
                        lord.map_or_else(Default::default, |c| (c.lord.clone(), c.town.clone()));
                    let text = match lang {
                        Lang::En => format!("{lord} of {town} is taken. The war is over!"),
                        Lang::Id => format!("{lord} dari {town} tertangkap. Perang usai!"),
                    };
                    info!("campaign: {text}");
                    talk.notice = Some((text, -5.));
                    horn(sound, engine.tick() + 3);
                }
                _ => {}
            }
        }
        Phase::Falls | Phase::Ram => {
            let Some((gate, at)) = host.fort.as_ref().map(|f| (f.gate(), f.at)) else {
                return;
            };
            let out = (gate - at).normalize_or(Vec2::X);
            let spots = host.stand(&control.area, gate + out * 11., gate);
            let Some(fort) = host.fort.as_mut() else {
                return;
            };
            if let Some(l) = watch.front.as_mut().and_then(|f| f.field.as_mut()) {
                l.truce = true;
                l.goals = [gate + out * 11., fort.at];
            }
            if host.phase == Phase::Falls {
                let inside = |p: Vec2| fort.holds(p);
                let all = foes.iter().all(|&i| spot(engine, i).is_some_and(inside));
                if all && host.age > 3. || host.age > 14. {
                    for (k, &i) in foes.iter().enumerate() {
                        let to = fort.at + Vec2::from_angle(k as f32 * 2.4) * 2.4;
                        if spot(engine, i).is_some_and(|p| !fort.holds(p)) {
                            let who = direct::actor(i);
                            let _ = engine.relocate_debug(&who, ground(to), &control.area);
                        }
                    }
                    let minds = folk.society.reinforces(HELD);
                    let both = (&*control, &*village);
                    joins(&mut roster, folk, engine, both, minds, fort.at, false);
                    fort.shuts(&mut control);
                    next = Some(Phase::Ram);
                }
            } else {
                // Those at the ram, and the player if they lend a hand.
                let ram = fort.ram();
                let crew: Vec<usize> = men.iter().copied().take(4).collect();
                if beat {
                    for (k, &i) in crew.iter().enumerate() {
                        let side = if k % 2 == 0 { 1.1 } else { -1.1 };
                        let along = if k < 2 { 0.4 } else { 2. };
                        let to = ram + out * along + out.perp() * side;
                        if spot(engine, i).is_some_and(|p| p.distance(to) > 0.9) {
                            sends(folk, engine, &control.area, i, to, (false, false));
                        }
                    }
                    let rest = men.iter().copied().filter(|i| !crew.contains(i));
                    let places: Vec<_> = rest
                        .enumerate()
                        .filter_map(|(k, i)| Some((i, *spots.get(k)?)))
                        .collect();
                    forms((folk, engine), &control.area, places.into_iter(), false);
                    let goal = foes.iter().enumerate().map(|(k, &i)| {
                        let at = if Some(i) == host.lord { -4. } else { 4.2 };
                        (i, row(fort.at + out * at, gate, k))
                    });
                    let goal: Vec<_> = goal.collect();
                    forms((folk, engine), &control.area, goal.into_iter(), false);
                }
                let near = |i: usize| spot(engine, i).is_some_and(|p| p.distance(ram) < 4.5);
                let hands = crew.iter().filter(|&&i| near(i)).count() as f32;
                let helps = if here.distance(ram) < 4.5 && !ailing.lies(me) {
                    1.6
                } else {
                    0.
                };
                let hits = fort.rams(dt, (hands + helps) / 4., RAM);
                if hits && let Some(s) = sound {
                    use soundscape::timber_audio::TimberSfx;
                    let loud = 1. / (1. + (here.distance(gate) / 24.).powi(2));
                    s.trigger_timber(TimberSfx::ChopWood, 1, loud, 0., 0.55);
                    s.trigger_timber(TimberSfx::LimbSnap, 2, 0.6 * loud, 0., 0.7);
                }
                // Nobody waits for ever, whoever carries it.
                if fort.broken() || host.age > 75. {
                    fort.opens(&mut control);
                    if let Some(f) = watch.front.as_mut() {
                        f.gate = fort.at;
                        f.field = Some(Lines {
                            goals: [fort.at; 2],
                            truce: false,
                            waits: None,
                        });
                    }
                    host.came = [men.len(), foes.len()];
                    cheers(&mut duel, &men, host.king);
                    let text = lang.pick("The gate is down!", "Gerbangnya jebol! Serbu!");
                    if let Some(i) = host.king {
                        duel.say(i, text, Cue::Angry);
                    }
                    next = Some(Phase::Storm);
                }
            }
        }
        Phase::Spoils => {
            if host.age <= dt {
                watch.front = None;
                duel.fray = default();
                duel.stage = Stage::Peace;
                rises(folk, &mut ailing, me);
            }
            // Those who are left lay down their arms and go.
            if beat {
                for (k, &i) in foes.iter().enumerate() {
                    let far = spot(engine, i).is_none_or(|p| p.distance(here) > 40.);
                    if far && host.age > 12. {
                        away(engine, i, k);
                    } else if folk.free(i) {
                        folk.take(engine, i);
                    }
                }
                let at = host.fort.as_ref().map_or(host.field, Fort::gate);
                let places = men.iter().enumerate();
                let places = places.map(|(k, &i)| {
                    (
                        i,
                        at + Vec2::from_angle(k as f32 * 2.4) * (4. + (k % 4) as f32),
                    )
                });
                let places: Vec<_> = places.collect();
                if host.age < 3. {
                    forms((folk, engine), &control.area, places.into_iter(), false);
                }
            }
            if host.age > SPOILS && !ailing.busy(me) {
                over(host, watch, folk, engine, &mut talk, me, Outcome::Won);
                home(host, folk, engine, &control.area, &men, count);
                if let Some(f) = &mut host.fort {
                    f.age = 0.;
                }
                leaves(host, watch, &mut duel, &mut control);
                return;
            }
        }
        Phase::Flight => {
            if host.age <= dt {
                watch.front = None;
                if joined != Some(true) {
                    // Nobody is after somebody who only looked on.
                    next = Some(Phase::Rest);
                }
            }
            if beat {
                let gate = watch.posts.first().map_or(host.square, |p| p.0);
                let places = men.iter().enumerate();
                let places: Vec<_> = places
                    .map(|(k, &i)| (i, row(gate, Vec2::ZERO, k)))
                    .collect();
                forms((folk, engine), &control.area, places.into_iter(), true);
            }
            let mut near: Vec<(f32, usize)> = foes
                .iter()
                .filter_map(|&i| Some((spot(engine, i)?.distance(here), i)))
                .filter(|n| Some(n.1) != host.lord || n.0 < 4.)
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let least = near.first().map_or(f32::INFINITY, |n| n.0);
            near.truncate(3);
            let after: BTreeSet<usize> = near.iter().map(|n| n.1).collect();
            let lies = ailing.lies(me);
            if duel.fray[1] != after {
                duel.fray = [BTreeSet::new(), after];
            }
            if !lies && least < 14. && !duel.fights() {
                duel.stage = Stage::Fight { age: 0. };
            } else if lies || least > 18. {
                duel.stage = Stage::Peace;
            }
            if beat && !lies {
                for &(gap, i) in &near {
                    let leads = duel.leads(i);
                    justice::after(folk, engine, &control.area, i, (here, gap, leads), host.age);
                }
            }
            if lies && host.age > 3. {
                next = Some(Phase::Taken);
            } else if least > AWAY || here.length() < 40. || host.age > 90. {
                next = Some(Phase::Rest);
            }
            match next {
                Some(Phase::Taken) => {
                    duel.fray = default();
                    duel.stage = Stage::Peace;
                    duel.out = false;
                    let keeper = near.first().map_or(me, |n| n.1);
                    let at = host.fort.as_ref().map_or(host.field, |f| f.at);
                    let at = cell::place(&control.area, at).unwrap_or(at);
                    revives(folk, me);
                    ailing.rouse(me, 0.8);
                    cell.shuts(at, 80., 120, keeper);
                    for &i in &men {
                        folk.release(engine, &control.area, i);
                    }
                }
                Some(_) => {
                    if joined == Some(true) {
                        let text = lang.pick(
                            "The war is lost, but you got away",
                            "Perang ini kalah, tapi kamu lolos",
                        );
                        talk.notice = Some((text.to_owned(), -3.));
                    }
                    lost(
                        host,
                        watch,
                        folk,
                        engine,
                        &mut talk,
                        me,
                        count,
                        &control.area,
                        &men,
                    );
                    leaves(host, watch, &mut duel, &mut control);
                    return;
                }
                None => {}
            }
        }
        Phase::Taken => match cell.over() {
            Some(Over::Fled) => {
                let text = lang.pick("The lock gives. Run!", "Gemboknya terbuka. Lari!");
                talk.notice = Some((text.to_owned(), 0.));
                next = Some(Phase::Flight);
            }
            Some(_) => {
                let text = lang.pick("They let you go", "Mereka melepaskanmu");
                talk.notice = Some((text.to_owned(), -2.));
                lost(
                    host,
                    watch,
                    folk,
                    engine,
                    &mut talk,
                    me,
                    count,
                    &control.area,
                    &men,
                );
                leaves(host, watch, &mut duel, &mut control);
                return;
            }
            None if !cell.holds() => next = Some(Phase::Flight),
            None => {
                // They sit round, and one looks this way now and then.
                if beat && let Some(f) = &host.fort {
                    let places = foes.iter().enumerate();
                    let places: Vec<_> = places
                        .map(|(k, &i)| (i, f.at + Vec2::from_angle(k as f32 * 1.7) * 6.2))
                        .collect();
                    forms((folk, engine), &control.area, places.into_iter(), false);
                }
            }
        },
    }
    if let Some(next) = next {
        info!("campaign: {next:?} after {:.0} s", host.age);
        // One who has broken out of a cage has a moment's start.
        host.age = 0.;
        host.phase = next;
        host.said = 0;
    }
}

/// `--debug-011`: the ruler has had enough of a neighbour, at once.
pub(crate) fn wanted_war() -> bool {
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| !cfg!(test) && std::env::args().any(|a| a == "--debug-011"))
}

/// The one who leads them stands in the first row, in the middle.
fn leads_first(men: &[usize], king: Option<usize>) -> Vec<usize> {
    let first = king.into_iter().filter(|k| men.contains(k));
    first
        .chain(men.iter().copied().filter(|i| Some(*i) != king))
        .collect()
}

/// Everybody before whoever leads them.
fn gathers(
    host: &mut Host,
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    area: &WalkArea,
    men: &[usize],
) {
    let gate = host.field.normalize_or(Vec2::X);
    let stands = host.square + gate * 4.6;
    let spots = host.stand(area, host.square, stands);
    let sent = |i: &usize| host.calls.iter().any(|c| c.1 == *i && !c.2);
    let rest = men
        .iter()
        .copied()
        .filter(|i| Some(*i) != host.king && !sent(i))
        .enumerate()
        .filter_map(|(k, i)| Some((i, *spots.get(k)?)));
    let all: Vec<_> = host
        .king
        .map(|i| (i, stands))
        .into_iter()
        .chain(rest)
        .collect();
    forms((folk, engine), area, all.into_iter(), false);
}

/// Whom the garrison goes to: the player first, then whoever is near.
fn calls(host: &mut Host, folk: &folk::Folk, engine: &SimulationEngine, men: &[usize], me: usize) {
    let core: Vec<usize> = men
        .iter()
        .copied()
        .filter(|i| Some(*i) != host.king)
        .collect();
    host.calls.clear();
    if core.is_empty() {
        return;
    }
    let far = |i: usize| spot(engine, i).map_or(f32::INFINITY, |p| p.distance(host.square));
    let count = roster::len().min(folk.minds_slice().len());
    let mut all: Vec<usize> = (0..count)
        .filter(|&i| i != me && identity::alive(engine, &direct::actor(i)))
        .filter(|&i| folk.nobility(i) == 0 && Some(i) != host.king)
        .filter(|&i| {
            let who = folk.mind(i);
            let s = &folk.society;
            s.serves(who).is_none() && !s.outlaw(who) && !s.foe(who)
        })
        .filter(|&i| {
            let p = folk.society.get(folk.mind(i));
            p.is_some_and(|p| p.age(folk.society.date) < 58 && p.body.vigour > 0.55)
        })
        .filter(|&i| far(i) < 90.)
        .collect();
    all.sort_by(|a, b| far(*a).total_cmp(&far(*b)));
    all.truncate(CALLED);
    let serves = folk.society.serves(folk.mind(me)).is_some();
    let me = (!serves).then_some(me);
    let whom = me.into_iter().chain(all);
    host.calls = whom
        .enumerate()
        .map(|(k, i)| (i, core[k % core.len()], false))
        .collect();
}

/// One of the garrison stands before the player and waits for an answer.
#[allow(clippy::too_many_arguments)]
fn asks(
    host: &Host,
    folk: &mut folk::Folk,
    engine: &SimulationEngine,
    (duel, cards): (&mut Duel, &mut Cards),
    me: usize,
    who: usize,
    gap: f32,
    spoken: &mut bool,
) {
    let _ = engine;
    let lang = folk.society.lang;
    let Some(c) = &folk.society.foreign.campaign else {
        return;
    };
    if c.joined.is_some() {
        *spoken = true;
        cards.folds(Of::Call);
        return;
    }
    if gap > 3.2 && host.age < 14. && !*spoken {
        return;
    }
    let king = title(folk.society.era).get(lang);
    let says = match lang {
        Lang::En => format!(
            "The {king} marches on {}. Every house gives one. Will you carry a blade?",
            c.town
        ),
        Lang::Id => format!(
            "{} berangkat memerangi {}. Setiap rumah mengirim satu orang. Kau ikut angkat senjata?",
            king[..1].to_uppercase() + &king[1..],
            c.town
        ),
    };
    if !std::mem::replace(spoken, true) {
        duel.say(who, says.clone(), Cue::Determined);
    }
    let started = if host.age < 14. { host.age } else { 14. };
    cards.lays(Deck {
        of: Of::Call,
        says,
        cards: vec![
            Card::new(Sign::Banner, Ink::Good, lang.pick("March", "Ikut perang")),
            Card::new(Sign::Cross, Ink::Bad, lang.pick("Stay", "Menolak")),
        ],
        left: 1. - (host.age - started) / ANSWER,
    });
    let answer = cards
        .takes(Of::Call)
        .map(|k| k == 0)
        .or((host.age - started > ANSWER).then_some(false));
    let Some(yes) = answer else { return };
    cards.folds(Of::Call);
    let mine = folk.mind(me).clone();
    if yes {
        folk.society.calls_up(&mine);
        let text = lang.pick(
            "Good. Draw with [1] and stay by the banner.",
            "Bagus. Cabut pedang dengan [1], tetap dekat panji.",
        );
        duel.say(who, text, Cue::Smile);
    } else {
        folk.society.earns_praise(-6);
        let text = lang.pick("We will remember that.", "Kami akan mengingat ini.");
        duel.say(who, text, Cue::Annoyed);
    }
    if let Some(c) = folk.society.foreign.campaign.as_mut() {
        c.joined = Some(yes);
    }
}

fn cheers(duel: &mut Duel, men: &[usize], king: Option<usize>) {
    let some = men.iter().copied().filter(|i| Some(*i) != king);
    for (k, i) in some.take(3).enumerate() {
        duel.cry(i, Cry::War, Cue::Proud, 0.1 + 0.25 * k as f32);
    }
}

/// Somebody who lies there is brought round.
fn revives(folk: &mut folk::Folk, i: usize) {
    let faint = folk.society.rules.body.faint;
    let who = folk.mind(i).clone();
    if let Some(p) = folk.society.get_mut(&who) {
        p.body.vigour = p.body.vigour.max(faint + 0.16);
    }
}

fn rises(folk: &mut folk::Folk, ailing: &mut ailing::Ailing, me: usize) {
    for i in 0..roster::len().min(folk.minds_slice().len()) {
        let ours = i == me || folk.society.serves(folk.mind(i)).is_some();
        if ours && ailing.lies(i) && !ailing.dying(i) {
            revives(folk, i);
            ailing.rouse(i, 2. + (i % 5) as f32);
        }
    }
}

/// Their leader gets up again with others round him.
fn captures(
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    ailing: &mut ailing::Ailing,
    lord: usize,
) {
    if identity::alive(engine, &direct::actor(lord)) {
        revives(folk, lord);
        ailing.rouse(lord, 5.);
        folk.take(engine, lord);
    }
}

/// What the war leaves behind, and what the player gets for it.
fn over(
    host: &mut Host,
    watch: &mut Watch,
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    talk: &mut Talk,
    me: usize,
    outcome: Outcome,
) {
    watch.front = None;
    let count = roster::len().min(folk.minds_slice().len());
    for i in 0..count {
        if folk.society.foe(folk.mind(i)) && identity::alive(engine, &direct::actor(i)) {
            away(engine, i, i);
        }
    }
    let pay = folk.society.ends_campaign(outcome);
    let lang = folk.society.lang;
    if pay > 0 {
        let character = direct::actor(me);
        if needs::tries(
            engine,
            ResourceAction::Earn {
                character,
                amount: pay,
            },
        ) {
            let text = match lang {
                Lang::En => format!("Your share of the spoils: +{pay} coins"),
                Lang::Id => format!("Bagianmu dari rampasan perang: +{pay} koin"),
            };
            talk.notice = Some((text, -5.));
        }
    }
    host.king = None;
    host.lord = None;
}

#[allow(clippy::too_many_arguments)]
fn lost(
    host: &mut Host,
    watch: &mut Watch,
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    talk: &mut Talk,
    me: usize,
    count: usize,
    area: &WalkArea,
    men: &[usize],
) {
    over(host, watch, folk, engine, talk, me, Outcome::Lost);
    home(host, folk, engine, area, men, count);
}

/// Everybody goes back to what they did before.
fn home(
    _host: &Host,
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    area: &WalkArea,
    men: &[usize],
    _count: usize,
) {
    for &i in men {
        folk.duty.remove(&i);
        folk.release(engine, area, i);
    }
}

fn leaves(host: &mut Host, watch: &mut Watch, duel: &mut Duel, control: &mut direct::Control) {
    if watch.front.as_ref().is_some_and(|f| f.field.is_some()) {
        watch.front = None;
    }
    watch.mustered = false;
    duel.fray = default();
    duel.stage = Stage::Peace;
    if let Some(f) = &mut host.fort {
        f.opens(control);
        f.age = 0.;
    }
    *host = Host {
        fort: host.fort.take(),
        waits: host.waits,
        ..default()
    };
}

/// The player is out in the country when it happens.
fn misses(host: &mut Host, folk: &mut folk::Folk, talk: &mut Talk) {
    let Some(c) = &folk.society.foreign.campaign else {
        return;
    };
    if folk.society.day <= c.said {
        return;
    }
    let ours = folk.society.army.men.len() + CALLED;
    let theirs = folk.society.foreign.cities.get(c.city);
    let theirs = theirs.map_or(12., |c| c.soldiers as f32);
    let luck = unit(c.said as u64, 0xCA39, 1);
    let won = ours as f32 * (0.5 + luck) > theirs;
    let town = c.town.clone();
    if let Some(c) = folk.society.foreign.campaign.as_mut() {
        c.joined = Some(false);
    }
    folk.society
        .ends_campaign(if won { Outcome::Won } else { Outcome::Lost });
    let text = match (won, folk.society.lang) {
        (true, Lang::En) => format!("The town has beaten {town} without you"),
        (true, Lang::Id) => format!("Kotamu mengalahkan {town} tanpamu"),
        (false, Lang::En) => format!("The town has lost its war with {town}"),
        (false, Lang::Id) => format!("Kotamu kalah perang melawan {town}"),
    };
    talk.notice = Some((text, -4.));
    host.phase = Phase::Rest;
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bit {
    Plate,
    Text,
    Far,
}

/// What the player is in the middle of, at the top of the picture.
pub(crate) fn spawn(mut commands: Commands) {
    use super::super::hire::{row, square, write};
    if bare() {
        return;
    }
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(14.),
                left: Val::Px(0.),
                right: Val::Px(0.),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Bit::Plate,
            GlobalZIndex(20),
            Visibility::Hidden,
        ))
        .with_children(|all| {
            all.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(14.), Val::Px(6.)),
                    ..row(10.)
                },
                BorderRadius::all(Val::Px(6.)),
                skin::Tone::Button,
            ))
            .with_children(|p| {
                p.spawn((skin::Drawn(Sign::Banner, Ink::Accent), square(34.)));
                p.spawn((Bit::Text, write(17., Ink::Main)));
                p.spawn((Bit::Far, write(15., Ink::Faint)));
            });
        });
}

pub(crate) fn show(
    host: Res<Host>,
    folk: Option<Res<folk::Folk>>,
    session: Option<Res<SimulationSession>>,
    player: Res<market::Player>,
    busy: crate::build::hired::Busy,
    mut bits: Query<(&Bit, Option<&mut Visibility>, Option<&mut Text>)>,
) {
    let goal = folk
        .as_ref()
        .and_then(|f| host.goal(f))
        .filter(|_| !busy.is());
    let far = goal
        .as_ref()
        .and_then(|g| g.1)
        .zip(session)
        .and_then(|(to, s)| {
            let far = spot(&s.0, player.index)?.distance(to);
            (far > 8.).then(|| format!("{} m", (far / 5.).round() * 5.))
        });
    for (bit, seen, text) in &mut bits {
        if let Some(mut seen) = seen {
            seen.set_if_neq(match (bit, goal.is_some()) {
                (Bit::Plate, false) => Visibility::Hidden,
                _ => Visibility::Inherited,
            });
        }
        let to = match bit {
            Bit::Plate => continue,
            Bit::Text => goal.as_ref().map_or("", |g| &g.0),
            Bit::Far => far.as_deref().unwrap_or(""),
        };
        if let Some(mut text) = text
            && text.0 != to
        {
            to.clone_into(&mut text.0);
        }
    }
}

#[cfg(test)]
mod tests;
