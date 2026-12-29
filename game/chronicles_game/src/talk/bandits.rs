//! Bandits: people from elsewhere with a fire outside the town, whom the
//! town has put outside of its law.
//!
//! They come with the contract to hunt them. To whoever comes near their
//! fire, or was sent for them, one of them goes over and asks for money, and
//! politely at first. It can be paid, answered with a threat, or with the
//! sword; whoever only stands there is attacked ([`super::duel`]). They are
//! after coins and not after lives, and what they took is on them when they
//! fall.
use super::duel::{self, Answer, Duel, Stage};
use super::style::unit;
use super::*;
use chronicles_core::ResourceAction;
use chronicles_mind::hire::Calling;
use chronicles_mind::society::Society;
use std::collections::BTreeSet;

/// Metres at which they see somebody who was sent, and anybody else.
const SPIES: [f32; 2] = [17., 7.];
/// Metres from the fire at which they turn back.
const LEASH: f32 = 42.;
/// Those who wait for their turn keep this far away.
const RING: f32 = 3.2;
/// Metres at which one of them speaks to somebody, and at which they fence.
const SPEAKS: f32 = 2.1;
const FENCES: f32 = 1.65;
/// Seconds after which another one of them takes over.
const TURNS: f32 = 9.;
/// Seconds they wait for an answer.
pub(super) const PATIENCE: f32 = 14.;
/// Whoever has that long to be left alone runs, and does not walk.
const SCARED: f32 = 200.;
/// How far from the middle of the town their fire is, in metres, nearest
/// first.
const OUTSIDE: [f32; 8] = [46., 54., 62., 70., 78., 86., 96., 108.];
/// Decimetres they keep from every house, and from the wall.
const SHY: i32 = 170;

/// So many people there can be, the dead as well.
const MOST: usize = 44;

#[derive(Resource, Default)]
pub(crate) struct Band {
    think: f32,
    /// Counts up to the next long look for a way.
    looks: u8,
    /// Seconds since anybody was near enough to fight.
    apart: f32,
    /// Who has to do with the player just now.
    pub(super) roused: BTreeSet<usize>,
    /// Who of them fights now, the others hold back; and since when.
    pub(super) leader: Option<(usize, f32)>,
    /// The player has been robbed and may come round.
    robbed: bool,
    /// Seconds for which they leave the player alone.
    calm: f32,
    /// Seconds the player has lain before them.
    loot: f32,
    emptied: BTreeSet<usize>,
}

/// Open ground outside, from where one gets into town.
pub(super) fn camp(
    control: &direct::Control,
    village: &build::Village,
    seed: u64,
    from: GroundPoint,
) -> Option<GroundPoint> {
    let houses = village.ledger.buildings.values();
    let houses: Vec<_> = houses
        .filter_map(|b| b.blueprint.footprint_rect(SHY))
        .collect();
    let towers = village.town.iter().flat_map(|t| &t.towers);
    let wall = towers.fold([0_f32; 2], |w, t| {
        [w[0].max(t[0].abs()), w[1].max(t[1].abs())]
    });
    let wall = wall.map(|w| if w > 0. { (w * 10.) as i32 + SHY } else { 0 });
    let turn = unit(seed, 0xCA3F, 1) * std::f32::consts::TAU;
    // On a meadow if there is one, where people see each other.
    let land = terrain::land();
    let meadow = |p: GroundPoint| {
        let (x, z) = (scene_units(p.x), scene_units(p.z));
        let grass = land.biome(x, z, control.earth.height(x, z)) == terrain::Biome::Grass;
        let (cx, cz) = terrain::chunk(x, z);
        let near = |q: &terrain::Prop| (q.x - p.x).abs().max((q.z - p.z).abs()) < 75;
        let stands = (-1..=1)
            .flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j)))
            .flat_map(|(i, j)| land.props(i, j));
        // Shrubs grow in patches (`vegetation::shrubs`).
        let bare = [(0., 0.), (3., 0.), (-3., 0.), (0., 3.), (0., -3.)]
            .iter()
            .map(|d| land.noise(x + d.0, z + d.1, 6.3, 4111))
            .sum::<f32>()
            < 5. * 0.42;
        grass && bare && stands.filter(near).count() < 3
    };
    for open in [true, false] {
        let mut tries = 0;
        for (far, k) in OUTSIDE.iter().flat_map(|f| (0..32).map(move |k| (*f, k))) {
            let a = turn + k as f32 * std::f32::consts::TAU / 32.;
            let p = GroundPoint {
                x: (a.cos() * far * 10.) as i32,
                z: (a.sin() * far * 10.) as i32,
            };
            let inside = p.x.abs() < wall[0] && p.z.abs() < wall[1];
            if inside || houses.iter().any(|r| r.contains(p)) || open && !meadow(p) {
                continue;
            }
            let room = (-1..=1).all(|x| {
                (-1..=1).all(|z| {
                    let q = GroundPoint {
                        x: p.x + x * 18,
                        z: p.z + z * 18,
                    };
                    control.area.open(q)
                })
            });
            let h = |x: i32, z: i32| {
                let q = Vec2::new(scene_units(p.x + x), scene_units(p.z + z));
                control.earth.height(q.x, q.y)
            };
            let steep = (h(-20, 0) - h(20, 0)).abs();
            let steep = steep.max((h(0, -20) - h(0, 20)).abs());
            if !room || steep >= 1.4 {
                continue;
            }
            tries += 1;
            if tries > 8 {
                break;
            }
            if control.area.route_far(from, p).is_some() {
                return Some(p);
            }
        }
    }
    None
}

/// They sit round their fire when somebody is sent for them.
fn arrive(
    folk: &mut folk::Folk,
    engine: &mut SimulationEngine,
    roster: &mut roster::Roster,
    (control, village): (&direct::Control, &build::Village),
    me: usize,
) {
    let there = |r: &roster::Roster, f: &folk::Folk| {
        (0..r.entries.len()).find(|&i| f.society.bandit(f.mind(i)))
    };
    let old = there(roster, folk).map(|i| roster.entries[i].hangout_spot);
    let from = engine.world().spatial_state(&direct::actor(me));
    let from = from.map_or(GroundPoint { x: 0, z: 0 }, |s| s.position());
    let seed = roster.world_seed ^ u64::from(folk.society.board.given);
    let Some(fire) = old.or_else(|| camp(control, village, seed, from)) else {
        // Nowhere to be: the town was mistaken, and nobody loses by it.
        warn!("bandits: no room for a camp");
        folk.society.quit_work();
        folk.society.board.place(Calling::Hunter, false);
        return;
    };
    folk.society.band();
    // Also those who found no place the last time.
    let here: BTreeSet<_> = folk.minds_slice().iter().cloned().collect();
    let outlaws = folk.society.board.outlaws.iter().cloned();
    let alive = |m: &CharacterId| folk.society.get(m).is_some_and(|p| p.alive());
    let new: Vec<_> = outlaws.filter(|m| !here.contains(m) && alive(m)).collect();
    for (k, mind) in new.into_iter().enumerate() {
        let a = k as f32 * 2.1 + 0.6;
        let at = GroundPoint {
            x: fire.x + (a.cos() * 21.) as i32,
            z: fire.z + (a.sin() * 21.) as i32,
        };
        match roster::join(roster, engine, folk, control, mind, at, fire) {
            Ok(name) => info!("bandits: {name} is at the fire"),
            Err(e) => {
                warn!("bandits: {e}");
                folk.society.quit_work();
                return;
            }
        }
    }
    let full = roster.entries.len() + 3 > MOST;
    folk.society.board.place(Calling::Hunter, !full);
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn tend(
    mut band: ResMut<Band>,
    mut duel: ResMut<Duel>,
    mut talk: ResMut<Talk>,
    mut folk: ResMut<folk::Folk>,
    mut session: ResMut<SimulationSession>,
    roster: Option<ResMut<roster::Roster>>,
    (control, village): (Res<direct::Control>, Res<build::Village>),
    player: Res<market::Player>,
    together: Res<Together>,
    mut ailing: ResMut<ailing::Ailing>,
    time: Res<Time>,
) {
    let Some(mut roster) = roster else { return };
    let engine = &mut session.0;
    if engine.is_paused() {
        return;
    }
    if !roster.procedural {
        // Three people in a valley have no bandits.
        folk.society.board.place(Calling::Hunter, false);
        return;
    }
    if duel.at_war() {
        // They keep away from that.
        band.roused.clear();
        return;
    }
    let me = player.index;
    let hunts = |f: &folk::Folk| {
        let open = f.society.board.open.as_ref();
        let c = open.filter(|c| c.calling == Calling::Hunter)?;
        Some(c.goal - c.done)
    };
    if folk.society.board.outlaws.is_empty() && hunts(&folk).is_none() {
        if duel.stage != Stage::Peace {
            duel.stage = Stage::Peace;
        }
        return;
    }
    let outlaws: Vec<usize> = (0..roster.entries.len())
        .filter(|&i| i != me && folk.society.bandit(folk.mind(i)))
        .collect();
    let (alive, dead): (Vec<usize>, Vec<usize>) = outlaws
        .into_iter()
        .partition(|&i| identity::alive(engine, &direct::actor(i)));
    if hunts(&folk).is_some_and(|n| n as usize > alive.len()) {
        arrive(&mut folk, engine, &mut roster, (&control, &village), me);
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let mine = direct::actor(me);
    let purse = |engine: &SimulationEngine, id: &CharacterId| {
        engine.world().resources.balance(id).unwrap_or(0)
    };
    // What the dead took is taken back.
    for i in dead {
        band.roused.remove(&i);
        if band.emptied.insert(i) {
            let from = direct::actor(i);
            let amount = purse(engine, &from);
            let to = mine.clone();
            if amount > 0 && needs::tries(engine, ResourceAction::Pay { from, to, amount }) {
                talk.notice = Some((format!("+{amount} koin dari kantong bandit"), 0.));
            }
        }
    }
    for &i in &alive {
        if folk.free(i) {
            folk.take(engine, i);
        }
    }
    let Some(here) = spot(engine, me) else {
        return;
    };
    let lives = identity::alive(engine, &mine);
    let fair = lives
        && control.rides.is_none()
        && !ailing.busy(me)
        && !together.busy(me)
        && talk.session.is_none();
    let mut near: Vec<(f32, usize)> = alive
        .iter()
        .filter(|&&i| !ailing.busy(i) && !together.busy(i))
        .filter_map(|&i| Some((spot(engine, i)?.distance(here), i)))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    band.roused.retain(|i| near.iter().any(|n| n.1 == *i));
    let first = near.iter().copied().find(|n| band.roused.contains(&n.1));
    let fire = alive.first().map_or(here, |&i| {
        let p = roster.entries[i].hangout_spot;
        Vec2::new(scene_units(p.x), scene_units(p.z))
    });
    let away = here.distance(fire);

    band.calm = (band.calm - dt).max(0.);
    let peace = duel.stage == Stage::Peace;
    duel.prey = near
        .first()
        .filter(|n| peace && fair && n.0 < duel::NEAR)
        .map(|n| n.1);
    goes(
        &mut band,
        &mut duel,
        &mut talk,
        (&mut folk, engine),
        Place {
            me,
            first,
            near: &near,
            away,
            lives,
            fair,
            lies: ailing.lies(me),
            dt,
        },
    );

    if std::mem::take(&mut band.robbed) {
        ailing.rouse(me, 3.);
    }
    // One at a time goes for the player, and not whoever is nearest just now.
    band.leader = band.leader.map(|(i, t)| (i, t + dt));
    let up = |i: usize| {
        let there = near.iter().find(|n| n.1 == i && band.roused.contains(&i));
        there.map(|n| n.0)
    };
    let kept = band.leader.filter(|&(i, t)| {
        let far = up(i).unwrap_or(f32::INFINITY);
        let next = near.iter().find(|n| n.1 != i && up(n.1).is_some());
        far.is_finite() && (t < TURNS || next.is_none()) && far < next.map_or(99., |n| n.0) + 3.5
    });
    let next = near
        .iter()
        .filter(|n| band.leader.is_none_or(|l| l.0 != n.1))
        .chain(&near)
        .find(|n| up(n.1).is_some())
        .map(|n| (n.1, 0.));
    let leads = kept.or(next).filter(|_| duel.fights());
    band.leader = leads;

    band.think -= dt;
    if band.think > 0. {
        return;
    }
    band.think = 0.25;
    band.looks = (band.looks + 1) % 5;
    let looks = band.looks == 0;
    let stands = |engine: &SimulationEngine, i: usize| {
        let state = engine.world().spatial_state(&direct::actor(i));
        state.is_some_and(|s| s.destination().is_none())
    };
    if duel.stage == Stage::Peace && fair && band.calm <= 0. && away < LEASH {
        let sent = |i: usize| folk.society.lawful(folk.mind(me), folk.mind(i));
        let sees = |n: &&(f32, usize)| n.0 < SPIES[usize::from(!sent(n.1))];
        if let Some(&(_, who)) = near.iter().find(sees) {
            // One goes over to them, and the others come along.
            band.roused.extend(near.iter().map(|n| n.1));
            duel.stage = Stage::Comes { who, age: 0. };
        }
    }
    let leader = match duel.stage {
        Stage::Peace => None,
        Stage::Comes { who, .. } | Stage::Asks { who, .. } => Some(who),
        Stage::Fight { .. } => band.leader.map(|l| l.0),
    };
    let ground = |p: Vec2| GroundPoint {
        x: (p.x * 10.).round() as i32,
        z: (p.y * 10.).round() as i32,
    };
    let fights = duel.fights();
    let ahead = leader
        .and_then(|i| spot(engine, i))
        .map_or(Vec2::X, |at| (at - here).normalize_or(Vec2::X));
    let mut side = 0;
    for &(far, i) in &near {
        let Some(at) = spot(engine, i) else { continue };
        if !band.roused.contains(&i) {
            if at.distance(fire) > 4. && (!folk.seeking(i) || stands(engine, i)) {
                let home = roster.entries[i].home;
                folk.bolt(engine, &control.area, i, home);
                if band.calm < SCARED {
                    folk.march(i);
                }
            }
            continue;
        }
        if ailing.lies(me) {
            // They let them lie, and stand up again.
            continue;
        }
        let leads = leader == Some(i);
        let (stop, angle) = if leads {
            let stop = if fights { FENCES } else { SPEAKS };
            // Breast to breast nobody can use a sword.
            if (stop - 0.28..stop + 0.27).contains(&far) {
                continue;
            }
            (stop, 0.)
        } else {
            // The others come round on both sides, and wait.
            side += 1;
            let turn = if side % 2 == 1 { 1.15 } else { -1.15 };
            (RING, turn)
        };
        let at_ring = |a: f32| here + Vec2::from_angle(a).rotate(ahead) * stop;
        if !leads && at.distance(at_ring(angle)) < 0.9 {
            continue;
        }
        let mut goals = [0., 0.4, -0.4, 0.9, -0.9, 1.6, -1.6, 2.4, -2.4]
            .into_iter()
            .map(|a| ground(at_ring(angle + a)))
            .filter(|p| control.area.open(*p));
        let first = goals.next();
        let mut goes = first.is_some_and(|p| folk.bolt(engine, &control.area, i, p))
            || goals.any(|p| folk.bolt(engine, &control.area, i, p));
        // Round a stone or a pond, if there is no other way. Once in a while.
        if let Some(p) = first.filter(|_| !goes && far > 4. && looks) {
            goes = folk.bolt_by(engine, &control.area, i, p, true);
        }
        if goes && far < 7. {
            folk.march(i);
        }
    }
}

/// How the player and the band stand to each other in this frame.
struct Place<'a> {
    me: usize,
    /// The nearest of those who are up in arms.
    first: Option<(f32, usize)>,
    near: &'a [(f32, usize)],
    /// Metres from their fire.
    away: f32,
    lives: bool,
    fair: bool,
    lies: bool,
    dt: f32,
}

/// From good words to blows, and to an end of it.
fn goes(
    band: &mut Band,
    duel: &mut Duel,
    talk: &mut Talk,
    (folk, engine): (&mut folk::Folk, &mut SimulationEngine),
    p: Place,
) {
    let lang = folk.society.lang;
    let mine = direct::actor(p.me);
    let purse = engine.world().resources.balance(&mine).unwrap_or(0);
    let draw = |k: u64| unit(engine.tick(), 0xBA4D, k);
    let answer = duel.answer.take();
    let mut says = |duel: &mut Duel, who: usize, text: String, cue: Cue| {
        let name = roster::name(who);
        talk.notice = Some((format!("{name}: \"{text}\""), -3.5));
        duel.say(who, text, cue);
    };
    let pays = |engine: &mut SimulationEngine, to: usize, amount: u64| {
        let (from, to) = (mine.clone(), direct::actor(to));
        amount > 0 && needs::tries(engine, ResourceAction::Pay { from, to, amount })
    };
    if answer == Some(Answer::Strikes) && !duel.fights() && p.fair {
        // Whoever strikes first has no more talk to expect.
        band.roused.extend(p.near.iter().map(|n| n.1));
        (band.calm, band.loot) = (0., 0.);
        duel.breaks_out(p.near.first().map(|n| n.1));
        return;
    }
    if !p.lives {
        (duel.stage, band.calm) = (Stage::Peace, 60.);
        band.roused.clear();
        return;
    }
    let gone = p.away > LEASH * 1.25;
    match duel.stage {
        Stage::Peace => (band.loot, band.apart) = (0., 0.),
        Stage::Comes { who, age } => {
            let far = p.near.iter().find(|n| n.1 == who).map(|n| n.0);
            let Some(far) = far.filter(|_| !gone && p.fair) else {
                duel.stage = Stage::Peace;
                band.roused.clear();
                return;
            };
            if far > SPEAKS + 0.8 {
                duel.stage = Stage::Comes {
                    who,
                    age: age + p.dt,
                };
                return;
            }
            let sum = Society::toll(purse);
            if sum == 0 {
                let text = lang.pick(
                    "An empty purse. Be on your way, there is nothing to be had from you.",
                    "Kantongmu kosong. Pergilah, tidak ada yang bisa diambil darimu.",
                );
                says(duel, who, text.to_owned(), Cue::Sad);
                (duel.stage, band.calm) = (Stage::Peace, 60.);
                band.roused.clear();
                return;
            }
            // To be read beside the answers.
            (duel.asked, duel.heard) = (folk.society.robs(folk.mind(who), sum, lang), false);
            duel.say(who, duel.asked.clone(), Cue::Smirk);
            duel.stage = Stage::Asks { who, sum, age: 0. };
        }
        Stage::Asks { who, sum, age } => {
            let there: Vec<CharacterId> = p.near.iter().map(|n| folk.mind(n.1).clone()).collect();
            let me = folk.mind(p.me).clone();
            duel.chance = folk.society.daunts(&me, &there);
            let far = p.near.iter().find(|n| n.1 == who).map_or(99., |n| n.0);
            let mut ends = |duel: &mut Duel, calm: f32| {
                (duel.stage, band.calm) = (Stage::Peace, calm);
                band.roused.clear();
            };
            match answer {
                Some(Answer::Pays) => {
                    let sum = sum.min(purse);
                    if pays(engine, who, sum) {
                        talk.notice = Some((format!("-{sum} koin"), 0.));
                    }
                    let text = lang.pick(
                        "A pleasure. Safe travels, friend.",
                        "Senang berurusan denganmu. Hati-hati di jalan, kawan.",
                    );
                    duel.say(who, text, Cue::Smile);
                    ends(duel, 150.);
                }
                // They have a past, and somebody wants to know it. That is
                // worth a little patience, once.
                Some(Answer::Wonders) if !duel.heard => {
                    duel.heard = true;
                    let them = folk.mind(who).clone();
                    if let Some(tells) = folk.society.confesses(&them, lang) {
                        duel.asked = tells;
                        duel.say(who, duel.asked.clone(), Cue::Sad);
                    }
                    if let Some(p) = folk.society.get_mut(&them) {
                        let bond = p.bond(&me);
                        bond.familiarity = (bond.familiarity + 0.1).min(1.);
                    }
                    duel.stage = Stage::Asks { who, sum, age: 0. };
                }
                Some(Answer::Threatens) => {
                    duel.shouts = Some(0.);
                    if folk.society.threaten(&me, &there, draw(2)) {
                        let text = lang.pick(
                            "A-all right, all right! We are leaving!",
                            "B-baik, baik! Kami pergi! Jangan ikuti kami!",
                        );
                        says(duel, who, text.to_owned(), Cue::Afraid);
                        ends(duel, SCARED + 120.);
                    } else {
                        let text = lang.pick(
                            "You think that scares us? Get him!",
                            "Kau pikir kami takut? Serang!",
                        );
                        says(duel, who, text.to_owned(), Cue::Angry);
                        duel.breaks_out(Some(who));
                    }
                }
                _ if age > PATIENCE || far > 7. => {
                    let text = lang.pick("Enough talk! Attack!", "Cukup bicaranya! Serang!");
                    says(duel, who, text.to_owned(), Cue::Angry);
                    duel.breaks_out(Some(who));
                }
                _ => {
                    duel.stage = Stage::Asks {
                        who,
                        sum,
                        age: age + p.dt,
                    }
                }
            }
        }
        Stage::Fight { .. } => {
            let close = p.first.is_none_or(|f| f.0 < 4.);
            band.apart = if close { 0. } else { band.apart + p.dt };
            if p.lies {
                // They wanted coins, and here they are.
                band.loot += p.dt;
                if band.loot < 2.2 {
                    return;
                }
                if let Some((_, who)) = p.first {
                    let sum = Society::toll(purse);
                    if pays(engine, who, sum) {
                        let name = roster::name(who);
                        talk.notice = Some((format!("{name} merampas {sum} koin"), -3.));
                    }
                    let text = lang.pick(
                        "You should have paid. Let us go!",
                        "Seharusnya kau bayar saja tadi. Ayo pergi!",
                    );
                    duel.say(who, text, Cue::Smirk);
                }
                // With so little blood left they get up again, and no more.
                let faint = folk.society.rules.body.faint;
                let me = folk.mind(p.me).clone();
                if let Some(p) = folk.society.get_mut(&me) {
                    p.body.vigour = p.body.vigour.max(faint + 0.12);
                }
                band.robbed = true;
                (duel.stage, band.calm) = (Stage::Peace, 180.);
                band.roused.clear();
            } else if band.apart > 14. {
                // There is no way to them. So be it.
                (duel.stage, band.calm) = (Stage::Peace, 8.);
                band.roused.clear();
            } else if p.first.is_none() {
                // Nobody is left standing.
                (duel.stage, band.calm) = (Stage::Peace, 0.);
            } else if gone {
                if let Some((_, who)) = p.first {
                    let text = lang.pick("Run, coward!", "Lari sana, pengecut!");
                    says(duel, who, text.to_owned(), Cue::Smirk);
                }
                (duel.stage, band.calm) = (Stage::Peace, 20.);
                band.roused.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronicles_mind::era::Era;

    #[test]
    #[allow(clippy::type_complexity)]
    fn they_take_a_payment_a_threat_or_the_sword_for_an_answer() {
        let (r, mut eng, _, _, mut f) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed: profile::SEED,
                era: Era::Medieval,
                culture: None,
                resident_count: 16,
                player_name: None,
                player_male: None,
                city: false,
            });
        assert!(r.entries.len() > 4);
        let near = [(2., 1), (3., 2), (3.4, 3)];
        let purse = |e: &SimulationEngine| {
            let id = direct::actor(0);
            e.world().resources.balance(&id).unwrap()
        };
        let mut talk = Talk::default();
        let mut go = |band: &mut Band,
                      duel: &mut Duel,
                      eng: &mut SimulationEngine,
                      f: &mut folk::Folk,
                      (lies, dt): (bool, f32)| {
            let first = near.iter().copied().find(|n| band.roused.contains(&n.1));
            let place = Place {
                me: 0,
                first,
                near: &near,
                away: 1.,
                lives: true,
                fair: !lies,
                lies,
                dt,
            };
            goes(band, duel, &mut talk, (f, eng), place);
        };
        // One comes over, and asks for a part of it.
        let asks = |eng: &mut SimulationEngine,
                    f: &mut folk::Folk,
                    go: &mut dyn FnMut(
            &mut Band,
            &mut Duel,
            &mut SimulationEngine,
            &mut folk::Folk,
            (bool, f32),
        )| {
            let (mut band, mut duel) = (Band::default(), Duel::default());
            band.roused.extend([1, 2, 3]);
            duel.stage = Stage::Comes { who: 1, age: 0. };
            go(&mut band, &mut duel, eng, f, (false, 0.1));
            let Stage::Asks { who: 1, sum, .. } = duel.stage else {
                panic!("{:?}", duel.stage);
            };
            assert!(sum > 0 && sum <= purse(eng));
            assert!(duel.asked.contains(&sum.to_string()));
            (band, duel, sum)
        };
        let had = purse(&eng);
        assert!(had > 3, "{had}");

        // Asked how it came to this, they wait a little longer, once.
        let (mut band, mut duel, _) = asks(&mut eng, &mut f, &mut go);
        for age in [0., 0.5] {
            duel.answer = Some(Answer::Wonders);
            go(&mut band, &mut duel, &mut eng, &mut f, (false, 0.5));
            let Stage::Asks { age: now, .. } = duel.stage else {
                panic!("{:?}", duel.stage);
            };
            assert!(duel.heard && now == age, "{now}");
        }

        // Paid, they leave.
        let (mut band, mut duel, sum) = asks(&mut eng, &mut f, &mut go);
        duel.answer = Some(Answer::Pays);
        go(&mut band, &mut duel, &mut eng, &mut f, (false, 0.1));
        assert_eq!(purse(&eng), had - sum);
        assert!(duel.stage == Stage::Peace && band.calm > 60. && band.roused.is_empty());

        // Nobody answers, and they lose their patience.
        let (mut band, mut duel, _) = asks(&mut eng, &mut f, &mut go);
        go(
            &mut band,
            &mut duel,
            &mut eng,
            &mut f,
            (false, PATIENCE + 1.),
        );
        assert!(matches!(duel.stage, Stage::Asks { .. }));
        go(&mut band, &mut duel, &mut eng, &mut f, (false, 0.1));
        assert!(duel.fights());
        assert!(
            duel.lines
                .iter()
                .any(|l| l.cry == Some(super::super::voice::Cry::War))
        );

        // Whoever lies there is robbed once, and gets up again.
        let before = purse(&eng);
        let me = f.mind(0).clone();
        f.society.get_mut(&me).unwrap().body.vigour = 0.1;
        for _ in 0..40 {
            go(&mut band, &mut duel, &mut eng, &mut f, (true, 0.1));
        }
        assert!(purse(&eng) < before && duel.stage == Stage::Peace);
        assert_eq!(purse(&eng), before - Society::toll(before));
        let them = f.society.get(&me).unwrap();
        assert!(them.body.vigour > f.society.rules.body.faint);
        assert!(them.alive() && band.robbed);

        // A threat works or it does not, and there is nothing between.
        let (mut band, mut duel, _) = asks(&mut eng, &mut f, &mut go);
        let left = purse(&eng);
        duel.answer = Some(Answer::Threatens);
        go(&mut band, &mut duel, &mut eng, &mut f, (false, 0.1));
        let worked = f.society.board.nerve == 1;
        assert!((0. ..=1.).contains(&duel.chance));
        assert_eq!(duel.fights(), !worked);
        assert_eq!(band.calm > SCARED, worked);
        assert_eq!(purse(&eng), left);

        // The first blow ends all talk.
        let (mut band, mut duel, _) = asks(&mut eng, &mut f, &mut go);
        duel.answer = Some(Answer::Strikes);
        go(&mut band, &mut duel, &mut eng, &mut f, (false, 0.1));
        assert!(duel.fights() && band.roused.len() == 3);
    }

    #[test]
    fn they_camp_outside_and_the_mandate_covers_the_hunt() {
        let all = [Era::Paleolithic, Era::Classical, Era::Medieval];
        for era in all {
            let (mut r, mut eng, c, v, mut f) =
                roster::build_procedural_world_with_options(roster::WorldOptions {
                    seed: profile::SEED,
                    era,
                    culture: None,
                    resident_count: 16,
                    player_name: None,
                    player_male: None,
                    city: true,
                });
            let n = r.entries.len();
            // Said to whoever has it to give, and taken with a card.
            let me = f.mind(0).clone();
            let all: Vec<_> = f.minds_slice().to_vec();
            let boss = f.society.employer(Calling::Hunter, &me, &all).unwrap();
            let boss = (0..n).find(|&i| f.mind(i) == &boss).unwrap();
            let who = [0, boss];
            let line = "Ada pekerjaan untukku?";
            let (reply, _) = hire::answer(&mut f, &mut eng, who, None, line, None).unwrap();
            let chronicles_mind::hire::Reply::Offers(list) = reply else {
                panic!("{era:?}: {reply:?}");
            };
            assert!(list.contains(&Calling::Hunter), "{era:?}: {list:?}");
            let take = Some(hire::Means::Take(Calling::Hunter));
            hire::answer(&mut f, &mut eng, who, None, "", take).unwrap();
            arrive(&mut f, &mut eng, &mut r, (&c, &v), 0);
            assert_eq!(r.entries.len(), n + 3, "{era:?}");
            arrive(&mut f, &mut eng, &mut r, (&c, &v), 0);
            assert_eq!(r.entries.len(), n + 3, "{era:?}: twice");
            for i in n..n + 3 {
                let at = spot(&eng, i).unwrap();
                assert!((40. ..115.).contains(&at.length()), "{era:?} {at}");
                assert!(f.society.bandit(f.mind(i)));
                super::super::blade::dies(&mut f, &mut eng, 0, i);
                assert!(!identity::alive(&eng, &direct::actor(i)));
            }
            let murder = chronicles_mind::deed::Deed::Murder;
            let told = |p: &chronicles_mind::person::Person| {
                let e = &p.memory.episodes;
                e.iter().any(|e| e.actor == me && e.deed == murder)
            };
            assert!(!f.society.people.iter().any(told), "{era:?}: a crime");
            // Then the wage, once.
            let purse =
                |e: &SimulationEngine| e.world().resources.balance(&direct::actor(0)).unwrap();
            let had = purse(&eng);
            let pays = Some(hire::Means::Work);
            hire::answer(&mut f, &mut eng, who, None, "", pays).unwrap();
            let pay = f.society.pay_for(Calling::Hunter) as u64;
            assert_eq!(purse(&eng), had + pay, "{era:?}");
            assert!(f.society.board.open.is_none());
        }
    }
}
