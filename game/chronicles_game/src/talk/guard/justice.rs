//! What the watch does about a crime of the player's.
//!
//! What nobody sees has no price. What is seen puts one on their head, and
//! any guard who catches sight of them comes over: pay, talk them round, go
//! behind bars, or draw. Who runs or resists is hunted, and wakes up in the
//! cage when they are beaten down. The rules of the price are in
//! `chronicles_mind::crime`.
use super::super::cards::{Card, Cards, Deck, Of};
use super::super::cell::{self, Cell, Over};
use super::*;
use chronicles_mind::crime::Crime;
use skin::{Ink, Sign};

/// Metres at which somebody sees a crime, and a guard a face they look for.
const SEES: f32 = 24.;
/// Seconds they wait for an answer.
const PATIENCE: f32 = 16.;
/// Most who hunt somebody at a time, and from how far off they come.
const HUNTERS: usize = 4;
const HEARS: f32 = 42.;
/// Out of sight for so long, and the hunt is off.
const LOSES: f32 = 14.;
/// Seconds behind bars for a coin, at least and at most.
const PER_COIN: f32 = 0.35;
const TERM: [f32; 2] = [30., 100.];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Turn {
    #[default]
    Rest,
    /// A guard walks up to them.
    Comes {
        who: usize,
        age: f32,
        near: bool,
    },
    Asks {
        who: usize,
        age: f32,
    },
    /// Blades are out. `lost` is for how long nobody has seen them.
    Hunts {
        age: f32,
        lost: f32,
        lies: f32,
    },
    Jailed,
}

#[derive(Default)]
pub(super) struct Law {
    pub turn: Turn,
    /// Nobody looks for them for so many seconds.
    calm: f32,
    /// Whom they have hurt already: one crime each, however many blows.
    hurt: BTreeSet<usize>,
    /// They have tried to talk their way out.
    talked: bool,
}

impl Law {
    pub fn hunts(&self) -> bool {
        matches!(self.turn, Turn::Hunts { .. })
    }

    /// The guard who is busy with the player.
    pub fn sent(&self) -> Option<usize> {
        match self.turn {
            Turn::Comes { who, .. } | Turn::Asks { who, .. } => Some(who),
            _ => None,
        }
    }
}

/// How likely they are to be talked round, from 0 to 1.
fn sways(repute: i32, bounty: u64) -> f32 {
    (0.12 + 0.0065 * repute as f32 - 0.0022 * bounty as f32).clamp(0.05, 0.80)
}

fn term(bounty: u64) -> f32 {
    (bounty as f32 * PER_COIN).clamp(TERM[0], TERM[1])
}

/// What was done since, as far as somebody saw it.
fn reports(
    law: &mut Law,
    folk: &mut folk::Folk,
    engine: &SimulationEngine,
    ailing: &ailing::Ailing,
    talk: &mut Talk,
    here: Vec2,
    me: usize,
) {
    for (crime, of) in std::mem::take(&mut folk.crimes) {
        if crime == Crime::Assault && !law.hurt.insert(of) {
            continue;
        }
        let count = roster::len().min(folk.minds_slice().len());
        let sees = |i: usize| {
            let killed = matches!(crime, Crime::Murder | Crime::Mutiny);
            i != me
                && !(i == of && killed)
                && !folk.society.outlaw(folk.mind(i))
                && !folk.society.foe(folk.mind(i))
                && up(engine, ailing, i)
                && spot(engine, i).is_some_and(|p| p.distance(here) < SEES)
        };
        if !(0..count).any(sees) {
            info!("justice: nobody saw the {crime:?}");
            continue;
        }
        folk.society.offend(crime);
        let sum = folk.society.record.bounty;
        info!("justice: {crime:?} was seen, {sum} on their head");
        let text = match folk.society.lang {
            Lang::En => format!("You were seen. {sum} coins on your head"),
            Lang::Id => format!("Perbuatanmu terlihat. Kepalamu dihargai {sum} koin"),
        };
        talk.notice = Some((text, -1.));
    }
}

/// Everything the law does in a frame.
#[allow(clippy::too_many_arguments)]
pub(super) fn tend(
    law: &mut Law,
    (folk, engine): (&mut folk::Folk, &mut SimulationEngine),
    (talk, duel): (&mut Talk, &mut Duel),
    (cards, cell): (&mut Cards, &mut Cell),
    ailing: &mut ailing::Ailing,
    (area, men, posts): (&WalkArea, &[usize], &[(Vec2, Vec2)]),
    // Who and where the player is, whether they can be talked to, and
    // whether a blow of theirs is still on its way.
    (me, here, fair, strikes): (usize, Vec2, bool, bool),
    dt: f32,
) {
    reports(law, folk, engine, ailing, talk, here, me);
    let lang = folk.society.lang;
    law.calm = (law.calm - dt).max(0.);
    let bounty = folk.society.record.bounty;
    let far = |engine: &SimulationEngine, i: usize| {
        spot(engine, i).map_or(f32::INFINITY, |p| p.distance(here))
    };
    let mut next = law.turn;
    if !matches!(law.turn, Turn::Asks { .. }) {
        cards.folds(Of::Law);
    }
    match law.turn {
        Turn::Rest => {
            if bounty == 0 {
                law.hurt.clear();
                return;
            }
            if law.calm > 0. || !fair || strikes || duel.fights() {
                return;
            }
            let near = men.iter().copied().filter(|&i| far(engine, i) < SEES);
            let near = near.min_by(|a, b| far(engine, *a).total_cmp(&far(engine, *b)));
            let Some(who) = near else { return };
            let text = lang.pick("Stop! Stay where you are!", "Berhenti! Diam di tempat!");
            duel.say(who, text, Cue::Angry);
            folk.take(engine, who);
            folk.duty.insert(who);
            law.talked = false;
            next = Turn::Comes {
                who,
                age: 0.,
                near: false,
            };
        }
        Turn::Comes { who, age, near } => {
            let gap = far(engine, who);
            let was = age;
            let age = age + dt;
            next = Turn::Comes {
                who,
                age,
                near: near || gap < 6.,
            };
            if !men.contains(&who) || age > 50. {
                (law.calm, next) = (15., Turn::Rest);
            } else if near && gap > 11. {
                next = flees(duel, who, lang);
            } else if gap > 2.4 {
                if (age / 0.6) as u32 != (was / 0.6) as u32 {
                    let at = spot(engine, who).unwrap_or(here + Vec2::X);
                    let way = (at - here).normalize_or(Vec2::X);
                    let goal = here + way * 1.7;
                    sends(folk, engine, area, who, goal, (gap > 6., age > 6.));
                }
            } else if fair && !strikes {
                next = Turn::Asks { who, age: 0. };
                let sum = bounty.to_string();
                duel.say(who, asks(lang, &sum), Cue::Determined);
            }
        }
        Turn::Asks { who, age } => {
            let mine = direct::actor(me);
            let purse = engine.world().resources.balance(&mine).unwrap_or(0);
            let chance = sways(folk.society.record.repute, bounty);
            let mut talks = Card::new(Sign::Talk, Ink::Main, format!("{:.0}%", 100. * chance));
            talks.off = law.talked;
            let secs = term(bounty) as u32;
            cards.lays(Deck {
                of: Of::Law,
                says: asks(lang, &bounty.to_string()),
                cards: vec![
                    Card::coins(format!("-{bounty}"), purse < bounty),
                    talks,
                    Card::new(
                        Sign::Bars,
                        Ink::Main,
                        format!("{}:{:02}", secs / 60, secs % 60),
                    ),
                    Card::new(Sign::Sword, Ink::Bad, ""),
                ],
                left: 1. - age / PATIENCE,
            });
            let age = age + dt;
            next = Turn::Asks { who, age };
            if !men.contains(&who) {
                next = Turn::Rest;
            } else if far(engine, who) > 5.5 || age > PATIENCE {
                next = flees(duel, who, lang);
            }
            match cards.takes(Of::Law) {
                Some(0) if purse >= bounty => {
                    let pays = ResourceAction::Pay {
                        from: mine,
                        to: direct::actor(who),
                        amount: bounty,
                    };
                    if needs::tries(engine, pays) {
                        folk.society.atones(bounty);
                        let text = lang.pick(
                            "The law is satisfied. We have not forgotten, mind you.",
                            "Hukum sudah terpenuhi. Tapi ingat, kami tidak lupa.",
                        );
                        duel.say(who, text, Cue::Determined);
                        talk.notice = Some((format!("-{bounty} koin"), 0.));
                        next = Turn::Rest;
                        out_of_the_watch(folk, talk, me);
                    }
                }
                Some(1) if !law.talked => {
                    law.talked = true;
                    if unit(engine.tick(), bounty, 0x1A3) < chance {
                        folk.society.record.bounty /= 2;
                        law.calm = 120.;
                        let text = lang.pick(
                            "...Fine. I did not see you today. Do not make me regret it.",
                            "...Baiklah. Hari ini aku tidak melihatmu. Jangan buat aku menyesal.",
                        );
                        duel.say(who, text, Cue::Tired);
                        next = Turn::Rest;
                    } else {
                        folk.society.earns_praise(-2);
                        let text = lang.pick(
                            "Save your breath. Pay, or come with me.",
                            "Simpan omonganmu. Bayar, atau ikut aku.",
                        );
                        duel.say(who, text, Cue::Angry);
                    }
                }
                Some(2) => next = jails(law, folk, engine, cell, area, posts, (me, who), here),
                Some(3) => {
                    let text = lang.pick("To arms! They resist!", "Ke senjata! Dia melawan!");
                    duel.say(who, text, Cue::Angry);
                    next = Turn::Hunts {
                        age: 0.,
                        lost: 0.,
                        lies: 0.,
                    };
                }
                _ => {}
            }
        }
        Turn::Hunts { age, lost, lies } => {
            let mut near: Vec<(f32, usize)> = men
                .iter()
                .map(|&i| (far(engine, i), i))
                .filter(|n| n.0 < HEARS && !ailing.busy(n.1))
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            near.truncate(HUNTERS);
            let seen = near.first().is_some_and(|n| n.0 < SEES * 0.75);
            let lost = if seen { 0. } else { lost + dt };
            let lies = if ailing.lies(me) { lies + dt } else { 0. };
            next = Turn::Hunts {
                age: age + dt,
                lost,
                lies,
            };
            let hunters: BTreeSet<usize> = near.iter().map(|n| n.1).collect();
            for &i in &hunters {
                if folk.duty.insert(i) || !folk.along(i) && folk.free(i) {
                    folk.take(engine, i);
                }
            }
            if duel.fray[1] != hunters || !duel.fray[0].is_empty() {
                duel.fray = [BTreeSet::new(), hunters];
            }
            duel.stage = if ailing.lies(me) {
                Stage::Peace
            } else {
                match duel.stage {
                    Stage::Fight { age } => Stage::Fight { age },
                    _ => Stage::Fight { age: 0. },
                }
            };
            if (age / 0.3) as u32 != ((age + dt) / 0.3) as u32 && lies == 0. {
                for &(gap, i) in &near {
                    after(folk, engine, area, i, (here, gap, duel.leads(i)), age);
                }
            }
            if lies > 2.4 {
                let who = near.first().map_or(me, |n| n.1);
                next = jails(law, folk, engine, cell, area, posts, (me, who), here);
                ailing.rouse(me, 0.8);
            } else if lost > LOSES || near.is_empty() && lost > 4. {
                let text = lang.pick("They have lost sight of you", "Mereka kehilangan jejakmu");
                talk.notice = Some((text.to_owned(), 0.));
                law.calm = 30.;
                next = Turn::Rest;
            }
            if !matches!(next, Turn::Hunts { .. }) {
                duel.fray = default();
                duel.stage = Stage::Peace;
                duel.out = false;
            }
        }
        Turn::Jailed => match cell.over() {
            Some(Over::Served | Over::Paid) => {
                folk.society.atones(bounty);
                let text = lang.pick("Free to go", "Kamu bebas");
                talk.notice = Some((text.to_owned(), 0.));
                next = Turn::Rest;
            }
            Some(Over::Fled) => {
                folk.society.offend(Crime::Theft);
                law.calm = 9.;
                let text = lang.pick("The lock gives. Run!", "Gemboknya terbuka. Lari!");
                talk.notice = Some((text.to_owned(), 0.));
                next = Turn::Rest;
            }
            None if !cell.holds() => next = Turn::Rest,
            None => {}
        },
    }
    if next != law.turn && !matches!(next, Turn::Asks { .. }) {
        cards.folds(Of::Law);
    }
    law.turn = next;
}

fn asks(lang: Lang, sum: &str) -> String {
    match lang {
        Lang::En => format!("We know what you did. It costs {sum} coins, or you sit it off."),
        Lang::Id => format!("Kami tahu perbuatanmu. Dendanya {sum} koin, atau kau mendekam."),
    }
}

fn flees(duel: &mut Duel, who: usize, lang: Lang) -> Turn {
    let text = lang.pick("After them!", "Kejar dia!");
    duel.say(who, text, Cue::Angry);
    Turn::Hunts {
        age: 0.,
        lost: 0.,
        lies: 0.,
    }
}

/// One of the hunters, to where a blade reaches or a step behind it.
pub(super) fn after(
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    area: &WalkArea,
    i: usize,
    (here, gap, leads): (Vec2, f32, bool),
    age: f32,
) {
    let stop = if leads { FENCES } else { RING };
    if (stop - 0.28..stop + if leads { 0.27 } else { 0.9 }).contains(&gap) {
        return;
    }
    let Some(at) = spot(engine, i) else { return };
    let way = (at - here).normalize_or(Vec2::X);
    let goes = [0., 0.5, -0.5, 1.1, -1.1, 1.8, -1.8]
        .into_iter()
        .map(|a| ground(here + Vec2::from_angle(a).rotate(way) * stop))
        .filter(|p| area.open(*p))
        .take(3)
        .any(|p| folk.bolt(engine, area, i, p));
    if goes && gap < 6. {
        folk.march(i);
    } else if !goes && gap > 5. && (age * 10.) as usize % 7 == i % 7 {
        folk.bolt_by(engine, area, i, ground(here + way * stop), true);
    }
}

/// Whoever breaks the law does not keep it for others.
fn out_of_the_watch(folk: &mut folk::Folk, talk: &mut Talk, me: usize) {
    let who = folk.mind(me).clone();
    if folk.society.discharge(&who) {
        let text = folk.society.lang.pick(
            "And you are no longer one of the watch",
            "Dan kau bukan lagi bagian dari penjaga",
        );
        talk.notice = Some((text.to_owned(), -2.));
    }
}

#[allow(clippy::too_many_arguments)]
fn jails(
    law: &mut Law,
    folk: &mut folk::Folk,
    engine: &SimulationEngine,
    cell: &mut Cell,
    area: &WalkArea,
    posts: &[(Vec2, Vec2)],
    (me, keeper): (usize, usize),
    here: Vec2,
) -> Turn {
    let _ = engine;
    let bounty = folk.society.record.bounty;
    // Beside the last of the posts, on the square.
    let about = posts.last().map_or(here, |p| p.0);
    let Some(at) = cell::place(area, about).or_else(|| cell::place(area, here)) else {
        // No room for a cage: they are let off with their name.
        folk.society.atones(bounty);
        return Turn::Rest;
    };
    let who = folk.mind(me).clone();
    folk.society.discharge(&who);
    let faint = folk.society.rules.body.faint;
    if let Some(p) = folk.society.get_mut(&who) {
        p.body.vigour = p.body.vigour.max(faint + 0.18);
    }
    law.hurt.clear();
    info!("justice: behind bars at {at} for {bounty}");
    cell.shuts(at, term(bounty), bounty, keeper);
    Turn::Jailed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_good_name_and_a_small_crime_can_be_talked_away() {
        assert!(sways(90, 25) > sways(50, 25));
        assert!(sways(50, 25) > sways(50, 180));
        for repute in [0, 50, 100] {
            for bounty in [15, 120, 2000] {
                assert!((0.05..=0.8).contains(&sways(repute, bounty)));
                assert!((TERM[0]..=TERM[1]).contains(&term(bounty)));
            }
        }
    }
}
