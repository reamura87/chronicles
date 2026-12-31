//! `--capture-knife` plays the scenes two people have with each other and
//! photographs them into `target/knife-preview`, at a fixed rate: the camera
//! that follows, an embrace and a kiss, a knife, what comes of it, and blood
//! that reaches the river. `--at-river` stands them on its bank, `--near`
//! goes up to them, `--face` stands before their face and `--fine` takes every third frame of the thrust;
//! `--turns` lets the mouse go round the player, `--gap=N` opens a talk from
//! N tenths of a metre, and `--deed=N` shows one of `Deed::ALL`, with
//! `--sena` and `--in-talk`.
use super::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use chronicles_motion::together::Deed;

const FOLDER: &str = "target/knife-preview";
/// Pictures a second.
pub(crate) const RATE: f64 = 30.;

#[derive(Resource)]
struct Reel {
    frame: u32,
    /// The scene that is on, and the frame it began.
    scene: usize,
    from: u32,
    left: Vec<Scene>,
}

#[derive(Clone, Copy, Debug)]
enum Scene {
    /// The player walks.
    Follows,
    /// And the camera is turned while they do.
    Turns,
    Close(Deed),
    /// The player speaks to somebody who is so many tenths of a metre away.
    Speaks(i32),
    /// The place on the menu.
    Knife(usize),
}

pub(crate) struct Scenes;

impl Plugin for Scenes {
    fn build(&self, app: &mut App) {
        let asked = |a: &str| std::env::args().any(|b| a == b);
        let mut left = if asked("--at-river") {
            vec![Scene::Knife(1)]
        } else if asked("--only-love") {
            vec![
                Scene::Close(Deed::Hug),
                Scene::Close(Deed::KissLips),
                Scene::Close(Deed::KissBrow),
            ]
        } else if let Some(k) =
            std::env::args().find_map(|a| a.strip_prefix("--deed=")?.parse::<usize>().ok())
        {
            vec![Scene::Close(Deed::ALL[k])]
        } else if let Some(gap) =
            std::env::args().find_map(|a| a.strip_prefix("--gap=")?.parse().ok())
        {
            vec![Scene::Speaks(gap)]
        } else if asked("--only-walk") {
            vec![Scene::Follows]
        } else if asked("--turns") {
            vec![Scene::Turns]
        } else {
            let k = std::env::args().find_map(|a| a.strip_prefix("--place=")?.parse().ok());
            vec![Scene::Knife(k.unwrap_or(1))]
        };
        left.reverse();
        app.insert_resource(Reel {
            frame: 0,
            scene: 0,
            from: 0,
            left,
        })
        .add_systems(
            PreUpdate,
            play.after(bevy::input::InputSystem).before(blade::choose),
        );
    }
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn play(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    mut session: ResMut<SimulationSession>,
    mut folk: ResMut<folk::Folk>,
    mut together: ResMut<Together>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    mut cinema: ResMut<cinema::Cinema>,
    poses: Query<(&ResidentVisual, &figure::Pose)>,
    mut exit: EventWriter<AppExit>,
) {
    const START: u32 = 150;
    let r = &mut *reel;
    r.frame += 1;
    let me = player.index;
    // Luna for love, Selena for the knife.
    let other = |s: &Scene| match s {
        Scene::Close(_) if !std::env::args().any(|a| a == "--sena") => (me + 2) % 3,
        Scene::Close(_) => (me + 1) % 3,
        _ if std::env::args().any(|a| a == "--luma") => (me + 2) % 3,
        _ => (me + 1) % 3,
    };
    let Some(&scene) = r.left.last() else {
        if r.frame > r.from + 30 {
            exit.write(AppExit::Success);
        }
        return;
    };
    if r.scene == 0 {
        if r.frame == 20 && std::env::args().any(|a| a == "--at-river") {
            let z = 13.;
            let x = terrain::land().river(z) - 3.0;
            let to = GroundPoint {
                x: (x * 10.) as i32,
                z: (z * 10.) as i32,
            };
            let id = direct::actor(me);
            let _ = session.0.relocate_debug(&id, to, &control.area);
        }
        // Noon under a clear sky, unless asked otherwise.
        let day = !std::env::args().any(|a| a == "--as-it-is");
        if day && (20..32).contains(&r.frame) {
            if r.frame % 2 == 0 {
                keys.press(KeyCode::F11);
            } else {
                keys.release(KeyCode::F11);
            }
        }
        if day && r.frame == 40 {
            keys.press(KeyCode::Insert);
        }
        if day && r.frame == 41 {
            keys.release(KeyCode::Insert);
        }
        if r.frame < START {
            return;
        }
        r.scene = 1;
        r.from = r.frame;
    }
    let who = other(&scene);
    let t = r.frame - r.from;
    if t == 1 && !matches!(scene, Scene::Follows | Scene::Turns) {
        let engine = &mut session.0;
        if !folk.along(who) {
            folk.take(engine, who);
        }
        let here = engine.world().spatial_state(&direct::actor(me));
        if let Some(here) = here.map(|s| s.position()) {
            let around = match scene {
                Scene::Speaks(g) => [(g, 0), (-g, 0), (0, g), (0, -g), (g, g)],
                _ => [(9, 5), (-9, 5), (5, 9), (5, -9), (0, 11)],
            };
            for (dx, dz) in around {
                let to = GroundPoint {
                    x: here.x + dx,
                    z: here.z + dz,
                };
                let id = direct::actor(who);
                if engine
                    .relocate_debug(&id, to, &control.area)
                    .unwrap_or(false)
                {
                    break;
                }
            }
        }
    }
    let mut shoot = |name: String| {
        let _ = std::fs::create_dir_all(FOLDER);
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("{FOLDER}/{name}.png")));
    };
    let ends = match scene {
        Scene::Follows => {
            if t == 40 {
                keys.press(KeyCode::KeyA);
            }
            if t == 190 {
                keys.release(KeyCode::KeyA);
            }
            if [30, 100, 170, 260].contains(&t) {
                shoot(format!("walk-{t:03}"));
            }
            270
        }
        Scene::Turns => {
            // Out, round and up, in, and forward the way it looks then.
            match t {
                30..60 => cinema.steer(Vec2::ZERO, -0.10),
                60..150 => cinema.steer(Vec2::new(9., 1.5), 0.),
                150..190 => cinema.steer(Vec2::new(0., -5.), 0.35),
                _ => {}
            }
            if t == 200 {
                keys.press(KeyCode::KeyW);
            }
            if (200..290).contains(&t) {
                cinema.steer(Vec2::new(-8., 0.), -0.08);
            }
            if t == 300 {
                keys.release(KeyCode::KeyW);
            }
            if t % 30 == 0 {
                shoot(format!("turns-{t:03}"));
            }
            330
        }
        Scene::Speaks(_) => {
            if t == 4 {
                keys.press(KeyCode::Enter);
            }
            if t == 5 {
                keys.release(KeyCode::Enter);
            }
            let of = |i: usize| poses.iter().find(|(r, _)| r.0 == direct::actor(i));
            if let (Some((_, a)), Some((_, b))) = (of(me), of(who)) {
                let gap = |a: Vec3, b: Vec3| (a - b).with_y(0.).length();
                if t % 6 == 0 {
                    info!(
                        "reel: {t} {:.2} m apart, {:.2} m between their places, faces {:.2} m",
                        gap(a.at(), b.at()),
                        gap(a.home(), b.home()),
                        a.eyes().distance(b.eyes())
                    );
                }
            }
            if t % 10 == 6 {
                shoot(format!("speaks-{t:03}"));
            }
            130
        }
        Scene::Close(deed) => {
            // Where it mostly happens: in the middle of a talk.
            let talks = std::env::args().any(|a| a == "--in-talk");
            let t = if talks {
                if t == 10 {
                    keys.press(KeyCode::Enter);
                }
                if t == 11 {
                    keys.release(KeyCode::Enter);
                }
                t.saturating_sub(120)
            } else {
                t
            };
            if t == 2 {
                together.meet(me, who, deed);
            }
            if let Some((p, _)) = together.pair(me).filter(|(p, _)| p.begun()) {
                let of = |i: usize| poses.iter().find(|(r, _)| r.0 == direct::actor(i));
                let [a, b] = p.who().map(|i| of(i).map(|p| p.1));
                if let (Some(a), Some(b)) = (a, b) {
                    let (x, y) = (a.places(), b.places());
                    let far = y.map(|q| (100. * q.distance(x[0])).round());
                    let [apart, aside] = p.common.stance(&p.plan);
                    let gap = (a.at() - b.at()).with_y(0.).length();
                    info!(
                        "reel: {:.2} s, lips to mouth, brow and cheeks {far:?} cm, {gap:.3} of {:.3} m apart",
                        p.common.age,
                        apart.hypot(2. * aside)
                    );
                }
            }
            if together.with(me, who) && !folk.along(who) {
                // In a talk, where this belongs, nobody else goes about.
                folk.take(&mut session.0, who);
            }
            let every = if std::env::args().any(|a| a == "--fine") {
                8
            } else {
                30
            };
            if t > 40 && t % every == 0 {
                shoot(format!("{deed:?}-{t:03}"));
            }
            if talks { 380 } else { 330 }
        }
        Scene::Knife(place) => {
            if t == 30 {
                keys.press(KeyCode::KeyY);
            }
            if t == 31 {
                keys.release(KeyCode::KeyY);
            }
            if t == 60 {
                shoot("knife-menu".into());
            }
            let key = [
                KeyCode::Digit1,
                KeyCode::Digit2,
                KeyCode::Digit3,
                KeyCode::Digit4,
                KeyCode::Digit5,
                KeyCode::Digit6,
                KeyCode::Digit7,
            ][place];
            if t == 66 {
                keys.press(key);
            }
            // Closely at first, and then as it goes on.
            let asked = |a: &str| std::env::args().any(|b| a == b);
            if asked("--near") && t == 300 {
                cinema.steer(Vec2::ZERO, 9.);
            }
            // Before their face, wherever that goes.
            let face = poses.iter().find(|(r, _)| r.0 == direct::actor(who));
            if let Some((_, pose)) = face.filter(|_| asked("--face") && t > 262) {
                let way = pose.eyes() - pose.joint(chronicles_motion::bone::HEAD);
                let low = if t < 420 { 0.05 } else { 0.9 };
                cinema.stand(way.x.atan2(way.z) + 0.35, low, 0.36);
            }
            let every = match t {
                0..90 => 0,
                160..260 if asked("--fine") => 3,
                90..240 => 10,
                240..480 => 40,
                _ => 120,
            };
            if every > 0 && t % every == 0 {
                shoot(format!("knife-{t:04}"));
            }
            1450
        }
    };
    if t > ends {
        r.left.pop();
        r.from = r.frame;
    }
}
