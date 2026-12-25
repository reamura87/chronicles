//! Residents who were told something terrible and go to see for themselves.
//!
//! Whoever believes that their child went under does not wait for the next
//! morning. They let go of everything and run: to the river, when they were
//! told that it was there, or to the one it is about, or home. There they
//! look about. When it was so, they know whom they can rely on. When nothing
//! has happened, they turn round, come back to whoever told them, and ask
//! why.
use super::*;
use chronicles_mind::dialogue::news::Place;
use std::f32::consts::TAU;

/// Longest run, in real seconds, before they have seen enough.
const RUNS: f32 = 45.;
/// How near, in metres, they go.
const THERE: f32 = 0.9;
/// How near they have to come to somebody to see how they are.
const SEES: f32 = 5.;
/// Real seconds they look about, and how long one look is enough of them.
const LOOKS: f32 = 5.2;
const ONE_LOOK: f32 = 2.2;
/// Farthest, in metres, that they run.
const FAR: f32 = 60.;
/// Farthest, in metres, that two go hand in hand to look at the water.
const STROLL: f32 = 24.;

/// Where somebody runs to.
#[derive(Clone, Copy)]
pub(super) struct Goal {
    /// Where they come to stand.
    pub stand: GroundPoint,
    /// What they look at from there.
    pub spot: GroundPoint,
}

/// Somebody on their way to see for themselves.
struct Run {
    index: usize,
    /// The resident it is about, when it is one of them.
    about: Option<usize>,
    /// Whether they go after that one, wherever they are.
    after: bool,
    goal: Goal,
    ran: f32,
    looked: f32,
}

#[derive(Resource, Default)]
pub(super) struct Alarm {
    runs: Vec<Run>,
}

impl Alarm {
    /// Whether nothing else may have `i` just now.
    pub fn runs(&self, i: usize) -> bool {
        self.runs.iter().any(|r| r.index == i)
    }

    /// What `i` has come to look at, and for how many seconds they have.
    pub fn looks(&self, i: usize) -> Option<(GroundPoint, f32)> {
        let run = self.runs.iter().find(|r| r.index == i)?;
        (run.looked > 0.).then_some((run.goal.spot, run.looked))
    }
}

/// The nearest place to stand at `place` for `i`, who is at `at`, with `room`
/// metres free at either hand.
fn there(
    area: &chronicles_core::WalkArea,
    i: usize,
    place: Place,
    at: GroundPoint,
    room: f32,
) -> Option<Goal> {
    // Props sit behind the place one uses them from.
    let site = |p: GroundPoint| Goal {
        stand: p,
        spot: GroundPoint { x: p.x, z: p.z - 9 },
    };
    let from = Vec2::new(scene_units(at.x), scene_units(at.z));
    let ground = |p: Vec2| GroundPoint {
        x: (p.x * 10.).round() as i32,
        z: (p.y * 10.).round() as i32,
    };
    // The first open place on the way out from what they look at.
    let edge = |spot: Vec2, way: Vec2, near: f32| {
        let hand = way.perp() * room;
        let stand = (0..9)
            .map(|k| spot + way * (near + 0.5 * k as f32))
            .find(|p| {
                [*p, *p + hand, *p - hand]
                    .iter()
                    .all(|p| area.open(ground(*p)))
            })?;
        Some(Goal {
            stand: ground(stand),
            spot: ground(spot),
        })
    };
    let round = |k: usize, of: usize| Vec2::from_angle(k as f32 / of as f32 * TAU);
    let nearest =
        |found: &mut dyn Iterator<Item = Goal>| found.min_by_key(|g| g.stand.distance_squared(at));
    let land = terrain::land();
    let goal = match place {
        Place::Well => Some(site(folk::sites(i)[1].position)),
        Place::Market => Some(site(needs::WEST[0].position)),
        Place::Home | Place::Theirs => None,
        Place::River => nearest(
            &mut (-14..=14)
                .map(|k| from.y + k as f32)
                // Where the path crosses there is no water to look at.
                .filter(|z| z.abs() > 4.)
                .filter_map(|z| {
                    let x = land.river(z);
                    edge(Vec2::new(x, z), Vec2::X * (from.x - x).signum(), 2.4)
                }),
        ),
        Place::Lake => nearest(&mut (0..24).filter_map(|k| edge(terrain::LAKE, round(k, 24), 4.8))),
        Place::Woods => (4..18).find_map(|r| {
            (0..20).map(|k| round(k, 20)).find_map(|way| {
                let p = from + way * (2 * r) as f32;
                let wood = land.biome(p.x, p.y, land.height(p.x, p.y)) == terrain::Biome::Grove;
                let stand = Some(ground(p)).filter(|p| wood && area.open(*p))?;
                Some(Goal {
                    stand,
                    spot: ground(p + way * 4.),
                })
            })
        }),
    };
    goal.filter(|g| hail::metres(g.stand, at) < FAR)
}

/// Where two who love each other go: to the lake or to the river, whichever
/// it is today, as long as it is not too far, and where there is room for
/// both.
pub(super) fn waterside(
    area: &chronicles_core::WalkArea,
    at: GroundPoint,
    seed: u64,
) -> Option<Goal> {
    let mut places = [Place::Lake, Place::River];
    places.rotate_left((seed % 2) as usize);
    let mut near = places
        .into_iter()
        .filter_map(|p| there(area, 0, p, at, 0.6));
    near.find(|g| hail::metres(g.stand, at) < STROLL)
}

/// Sends off whoever has been told something terrible, and lets them see.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn run(
    mut alarm: ResMut<Alarm>,
    mut hail: ResMut<hail::Hail>,
    mut talk: ResMut<Talk>,
    mut together: ResMut<Together>,
    mut folk: ResMut<folk::Folk>,
    mut session: ResMut<SimulationSession>,
    (ailing, chats, editor): (Res<ailing::Ailing>, Res<chat::Chats>, Res<studio::Editor>),
    blade: Res<blade::Blade>,
    (control, player): (Res<direct::Control>, Res<market::Player>),
    time: Res<Time>,
    real: Option<Res<Time<Real>>>,
    clock: Option<Res<Time<Virtual>>>,
) {
    let engine = &mut session.0;
    let still = engine.is_paused() || clock.is_some_and(|c| c.is_paused());
    if talk.session.is_some() || editor.open || still {
        return;
    }
    let dt = real.map_or(time.delta_secs(), |r| r.delta_secs()).min(0.1);
    let (me, area) = (player.index, &control.area);
    let folk = &mut *folk;
    let place = |engine: &SimulationEngine, i: usize| {
        let state = engine.world().spatial_state(&direct::actor(i))?;
        Some(state.position())
    };
    for i in 0..roster::len() {
        let able = i != me
            && !alarm.runs(i)
            && !ailing.busy(i)
            // Nobody walks out of a knife, and whoever runs from one goes on.
            && !together.stabs(i)
            && blade.flees(i).is_none()
            && identity::alive(engine, &direct::actor(i));
        let mind = folk.society.get(folk.mind(i)).filter(|_| able);
        let Some(news) = mind.and_then(|p| p.memory.tidings.iter().find(|t| t.urgent())) else {
            continue;
        };
        if together.busy(i) {
            // Not a hand in the world holds them now.
            together.part(i);
            continue;
        }
        let Some(at) = place(engine, i).filter(|_| folk.free(i) && !chats.holds(i)) else {
            continue;
        };
        let others = (0..roster::len()).filter(|&o| o != i && o != me);
        let about = { others }.find(|&o| news.people.contains(folk.mind(o)));
        let told = news.place;
        let known = told.and_then(|p| Some((p, there(area, i, p, at, 0.)?)));
        let whom = about.and_then(|o| Some((o, place(engine, o)?)));
        let home = |of: usize| {
            let spot = folk::sites(of)[2].position;
            let stand = folk::Folk::home(of);
            Goal { stand, spot }
        };
        let (goal, whither) = match (known, whom) {
            (Some((p, goal)), _) => (goal, p.at(Lang::Id).replacen("di ", "ke ", 1)),
            (None, _) if told == Some(Place::Theirs) => (home(me), "ke rumahmu".to_owned()),
            (None, Some((o, spot))) if told.is_none() => {
                let stand = hail::beside(area, spot, at);
                (
                    Goal { stand, spot },
                    format!("mencari {}", roster::name(o)),
                )
            }
            _ => (home(i), "pulang".to_owned()),
        };
        if folk.seek(engine, area, i, goal.stand) {
            folk.hasten(i);
            let who_name = roster::name(i);
            info!("talk: {} runs to see for themselves", who_name);
            hail::note(&mut talk, format!("{} berlari {whither}", who_name));
            alarm.runs.push(Run {
                index: i,
                about,
                after: known.is_none() && told.is_none() && about.is_some(),
                goal,
                ran: 0.,
                looked: 0.,
            });
        }
    }
    alarm.runs.retain_mut(|r| {
        let i = r.index;
        // What else has them by now leaves it to the next day.
        let able = i != me && !ailing.busy(i) && folk.seeking(i);
        let Some(at) = place(engine, i).filter(|_| able) else {
            return false;
        };
        r.ran += dt;
        if r.looked == 0. {
            let them = r.about.and_then(|o| place(engine, o));
            let near = them.filter(|p| hail::metres(at, *p) < SEES);
            if let Some(spot) = near {
                // There they are.
                r.goal = Goal { stand: at, spot };
                r.looked = LOOKS - ONE_LOOK;
                folk.seek(engine, area, i, at);
            } else if hail::metres(at, r.goal.stand) > THERE && r.ran < RUNS {
                if let Some(spot) = them.filter(|p| r.after && hail::metres(r.goal.spot, *p) > SEES)
                {
                    let stand = hail::beside(area, spot, at);
                    r.goal = Goal { stand, spot };
                    folk.seek(engine, area, i, stand);
                }
                return true;
            }
        }
        r.looked += dt;
        if r.looked < LOOKS {
            return true;
        }
        let (who, name) = (folk.mind(i).clone(), roster::name(i));
        let so = folk.society.look_into(&who);
        // The day may have shown it to them before they came to look.
        let lied = folk.society.deceived(&who, folk.mind(me));
        info!("talk: {name} has seen for themselves: {so:?}, lied to: {lied}");
        let back = lied
            && place(engine, me).is_some_and(|here| hail.comes_back(folk, engine, area, i, here));
        if back {
            hail::note(&mut talk, format!("{name} tahu itu bohong, dan kembali"));
        } else if so == Some(true) {
            hail::note(
                &mut talk,
                format!("{name} melihatnya sendiri. Kau berkata benar."),
            );
        }
        if !back {
            folk.release(engine, area, i);
        }
        false
    });
}

#[cfg(test)]
mod tests {
    use super::super::tests::{type_line, village};
    use super::*;
    use crate::tests::{frame, keys};
    use chronicles_mind::deed::Deed;

    fn talk(app: &App) -> &Talk {
        app.world().resource::<Talk>()
    }

    /// Goes on until `done`, for at most `seconds`.
    fn until(app: &mut App, seconds: u32, done: impl Fn(&App) -> bool) -> bool {
        (0..seconds * 20).any(|_| {
            frame(app, 50);
            done(app)
        })
    }

    #[test]
    fn there_is_somewhere_to_run_to_from_wherever_they_live() {
        let area = direct::Control::default().area;
        for i in 0..roster::len() {
            for at in [roster::entry(i).spawn, folk::Folk::home(i)] {
                for place in [
                    Place::River,
                    Place::Lake,
                    Place::Well,
                    Place::Market,
                    Place::Woods,
                ] {
                    let goal = there(&area, i, place, at, 0.);
                    let goal = goal.unwrap_or_else(|| panic!("{place:?} from {at:?}"));
                    let who = format!("{place:?} from {at:?}: {:?}", goal.stand);
                    assert!(area.open(goal.stand), "{who} is not open");
                    let far = hail::metres(goal.stand, goal.spot);
                    assert!(
                        (0.8..9.5).contains(&far),
                        "{who}: {far} m from what they look at"
                    );
                    println!(
                        "{who}, {far} m from it, {} m to go",
                        hail::metres(goal.stand, at)
                    );
                }
                assert!(there(&area, i, Place::Home, at, 0.).is_none());
            }
        }
    }

    #[test]
    fn two_find_a_way_to_the_water_with_room_for_both() {
        let area = direct::Control::default().area;
        let (mut ways, mut slow) = (0, 0.);
        for (x, z) in (-6..=6).flat_map(|x| (-6..=6).map(move |z| (30 * x, 30 * z))) {
            let from = GroundPoint { x, z };
            if !area.open(from) {
                continue;
            }
            for seed in 0..2 {
                let Some(goal) = waterside(&area, from, seed) else {
                    continue;
                };
                let start = std::time::Instant::now();
                let way = folk::way_for_two(&area, from, goal.stand);
                slow = f32::max(slow, start.elapsed().as_secs_f32());
                ways += 1;
                let mut at = from;
                for to in way {
                    // Step by step in the open.
                    while at != to {
                        at.x += (to.x - at.x).signum();
                        at.z += (to.z - at.z).signum();
                        assert!(area.open(at), "{at:?} from {from:?} to {:?}", goal.stand);
                    }
                }
                assert_eq!(at, goal.stand);
            }
        }
        println!("{ways} ways, {:.2} ms at most", 1e3 * slow);
        assert!(ways > 60, "only {ways} ways");
    }

    #[test]
    fn a_lie_about_their_child_sends_them_running_and_brings_them_back() {
        let mut app = village();
        let luma = app.world().resource::<folk::Folk>().mind(2).clone();
        {
            let area = direct::Control::default().area;
            let mut session = app.world_mut().resource_mut::<SimulationSession>();
            let id = direct::actor(2);
            session
                .0
                .execute(SimulationCommand::SetWalkingRoute {
                    character: id.clone(),
                    route: None,
                })
                .unwrap();
            let near = GroundPoint { x: 10, z: 0 };
            session.0.relocate_debug(&id, near, &area).unwrap();
        }
        frame(&mut app, 16);
        assert_eq!(talk(&app).near, Some(2));
        keys(&mut app, &[KeyCode::Enter], 16);
        let line = "Anak kita tenggelam di sungai!";
        type_line(&mut app, line);
        let stance = |app: &App| talk(app).session.as_ref().and_then(|s| s.stance);
        let answered = |app: &App| {
            let last = talk(app).session.as_ref().and_then(|s| s.log.last());
            last.is_some_and(|e| e.npc && e.done())
        };
        assert!(until(&mut app, 30, answered));
        assert_eq!(stance(&app), Some(Stance::Shaken));
        type_line(&mut app, "Cepat!");
        assert!(
            until(&mut app, 25, |a| talk(a).session.is_none()),
            "she goes"
        );

        let alarm = |app: &App| app.world().resource::<Alarm>().looks(2);
        assert!(until(&mut app, 2, |a| a
            .world()
            .resource::<Alarm>()
            .runs(2)));
        // She runs to where she was told it is, and looks at the water.
        let place = |app: &App| {
            let engine = &app.world().resource::<SimulationSession>().0;
            let state = engine.world().spatial_state(&direct::actor(2)).unwrap();
            let p = state.position();
            Vec2::new(scene_units(p.x), scene_units(p.z))
        };
        let from = place(&app);
        let mut seconds = 0.;
        while alarm(&app).is_none() && seconds < 20. {
            frame(&mut app, 50);
            seconds += 0.05;
        }
        let to = place(&app);
        let bank = (to.x - terrain::land().river(to.y)).abs();
        assert!(
            alarm(&app).is_some() && bank < 5.,
            "{to}, {bank} m from the river"
        );
        // The way goes along two sides of a corner.
        let way = (to - from).abs().element_sum();
        assert!(way > 9. && way / seconds > 2.6, "{way} m in {seconds} s");
        assert!(
            until(&mut app, 60, |a| talk(a).caller == Some(2)),
            "she comes back"
        );
        let society = &app.world().resource::<folk::Folk>().society;
        let mind = society.get(&luma).unwrap();
        assert_eq!(mind.memory.player.count(Deed::Lie), 1);
        // She is tired, but comes to the player before she goes to bed.
        let engine = &app.world().resource::<SimulationSession>().0;
        let needs = engine.world().biological_needs(&direct::actor(2)).unwrap();
        assert_eq!(needs.sleep, 0);
        assert!(until(&mut app, 25, |a| talk(a).near == Some(2)));
        keys(&mut app, &[KeyCode::Enter], 16);
        let first = |app: &App| {
            let s = talk(app).session.as_ref().unwrap();
            s.log.first().map(|e| (e.npc, e.text.clone()))
        };
        assert!(until(&mut app, 12, |a| first(a).is_some()));
        let (npc, text) = first(&app).unwrap();
        assert!(npc && text.contains(line), "{text}");
        assert!(matches!(stance(&app), Some(Stance::Hurt | Stance::Angry)));
    }
}
