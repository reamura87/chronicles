//! `--talk-preview` puts Selena beside Arthur and opens a conversation by itself,
//! so the scene can be judged without walking there. With `--capture-talk`
//! it also writes screenshots to `target/talk-preview` and closes the game.
//!
//! `--plea-preview` instead wears Luna out at work, with the children at
//! home, and lets her come over to ask Arthur for help; the player says yes.
//! `--capture-plea` writes its screenshots to `target/plea-preview`.
//!
//! `--expression-preview` shows the faces of talk on Selena, then on Luna:
//! each face in its plainest showing, then other showings of a few, so one
//! person's smile can be set against another's. `--capture-expressions`
//! writes them to `target/expression-preview`.
use super::*;
use bevy::input::ButtonState;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use chronicles_mind::dialogue::perform::Cue;

const LINE: &str = "Selamat pagi, Selena. Bagaimana kabarmu hari ini?";
/// A second line, answered with the voice already loaded.
const AGAIN: &str = "Kalau hujan deras begini, apa yang kamu khawatirkan?";
const FOLDER: &str = "target/talk-preview";

/// Fixed-rate close-up of the actual speech rig, independent of GPU speed.
#[derive(Resource, Default)]
pub(crate) struct TonguePreview {
    frame: usize,
    frames: Vec<voice::Frame>,
    pub(super) pose: Option<voice::Frame>,
}

impl Plugin for TonguePreview {
    fn build(&self, app: &mut App) {
        app.init_resource::<Self>()
            .add_systems(PreUpdate, capture_tongue.after(bevy::input::InputSystem));
    }
}

#[allow(clippy::too_many_arguments)]
fn capture_tongue(
    mut commands: Commands,
    mut shot: ResMut<TonguePreview>,
    mut editor: ResMut<studio::Editor>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut selection: ResMut<ResidentSelection>,
    mut wheel: ResMut<bevy::input::mouse::AccumulatedMouseScroll>,
    mut windows: Query<&mut Window>,
    folk: Res<folk::Folk>,
    mut exit: EventWriter<AppExit>,
) {
    use KeyCode::*;
    const DIR: &str = "target/tongue-preview";
    shot.frame += 1;
    match shot.frame {
        12 => {
            selection.0 = 1;
            keys.press(F2);
            keys.press(Insert);
        }
        13 => {
            keys.release(F2);
            keys.release(Insert);
        }
        18 => {
            let mut window = windows.single_mut().unwrap();
            // Keep the lips centred and out of the hair during camera warmup.
            editor.hide_hair = true;
            let pos = window.resolution.size() * Vec2::new(0.50, 0.735);
            window.set_cursor_position(Some(pos));
            wheel.unit = bevy::input::mouse::MouseScrollUnit::Line;
            wheel.delta.y = 8.;
            let id = folk.mind(1);
            let p = folk.society.get(id).unwrap();
            let speaker = voice::Speaker::new(
                folk.society.seed,
                &id.0,
                p.sex == chronicles_mind::soul::Sex::Male,
            );
            let mut line = Entry::said("Lalu, Nina datang. Mari kita pulang.".into());
            line.shown = 0.;
            line.npc = true;
            let (frames, pcm) = voice::preview(&line, &speaker);
            shot.frames = frames;
            std::fs::create_dir_all(DIR).expect("tongue preview directory");
            std::fs::write(format!("{DIR}/speech.s16le"), pcm).expect("save 24 kHz speech");
        }
        80.. => {
            let i = shot.frame - 80;
            // Select the most recent 10 ms block at each video frame centre.
            let tick = (i * 100 + 50) / 30;
            shot.pose = shot.frames.get(tick.saturating_sub(1)).copied();
            if tick < shot.frames.len() + 15 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(format!("{DIR}/mouth-{i:03}.png")));
            } else if tick > shot.frames.len() + 70 {
                exit.write(AppExit::Success);
            }
        }
        _ => {}
    }
}

/// Place Selena about a metre from the player, wherever the player stands.
fn stage(engine: &mut SimulationEngine, control: &direct::Control, player: usize) {
    let sena = if player == 1 { 0 } else { 1 };
    place(
        engine,
        control,
        player,
        sena,
        &[(10, 4), (-10, 4), (4, 10), (4, -10), (12, 0), (0, 12)],
    );
}

/// Place a resident at the first free spot of `offsets` around the player.
pub(super) fn place(
    engine: &mut SimulationEngine,
    control: &direct::Control,
    player: usize,
    who: usize,
    offsets: &[(i32, i32)],
) {
    let sena = direct::actor(who);
    let Some(here) = engine
        .world()
        .spatial_state(&direct::actor(player))
        .map(|s| s.position())
    else {
        return;
    };
    let _ = engine.execute(SimulationCommand::SetWalkingRoute {
        character: sena.clone(),
        route: None,
    });
    for &(dx, dz) in offsets {
        let to = GroundPoint {
            x: here.x + dx,
            z: here.z + dz,
        };
        if engine
            .relocate_debug(&sena, to, &control.area)
            .unwrap_or(false)
        {
            return;
        }
    }
}

#[derive(Resource, Default)]
struct Script {
    clock: f32,
    step: usize,
    capture: bool,
    /// Seconds the voice has been up, or known to be missing.
    settled: f32,
}

pub(crate) struct Preview {
    pub capture: bool,
    /// Someone comes over to ask, instead of the player starting the talk.
    pub plea: bool,
    /// The faces of talk, shown one by one on two residents.
    pub faces: bool,
}

impl Plugin for Preview {
    fn build(&self, app: &mut App) {
        app.insert_resource(Script {
            capture: self.capture,
            ..default()
        });
        if self.faces {
            app.add_systems(Update, faces.before(super::approach));
        } else if self.plea {
            app.add_systems(Update, plea.before(super::approach));
        } else {
            app.add_systems(Update, run.before(super::approach));
        }
    }
}

fn type_text(
    events: &mut EventWriter<KeyboardInput>,
    window: Entity,
    key: Key,
    text: Option<&str>,
) {
    events.write(KeyboardInput {
        key_code: KeyCode::Unidentified(bevy::input::keyboard::NativeKeyCode::Unidentified),
        logical_key: key,
        state: ButtonState::Pressed,
        text: text.map(Into::into),
        repeat: false,
        window,
    });
}

fn shot(commands: &mut Commands, name: &str) {
    shot_in(commands, FOLDER, name);
}

fn shot_in(commands: &mut Commands, folder: &str, name: &str) {
    let _ = std::fs::create_dir_all(folder);
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("{folder}/{name}.png")));
}

const PLEA_FOLDER: &str = "target/plea-preview";

/// Luna comes over to ask Arthur for help, and Arthur says yes.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn plea(
    mut commands: Commands,
    mut script: ResMut<Script>,
    mut folk: ResMut<folk::Folk>,
    mut hail: ResMut<hail::Hail>,
    real: Res<Time<Real>>,
    talk: Res<Talk>,
    speech: Res<Speech>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut events: EventWriter<KeyboardInput>,
    windows: Query<Entity, With<bevy::window::PrimaryWindow>>,
    mut exit: EventWriter<AppExit>,
) {
    use chronicles_mind::favour::Plea;
    script.clock += real.delta_secs();
    if !matches!(speech.state(), VoiceState::Idle | VoiceState::Starting) {
        script.settled += real.delta_secs();
    }
    let t = script.clock;
    let window = windows.single().unwrap_or(Entity::PLACEHOLDER);
    let replied = |count: usize| {
        talk.session.as_ref().is_some_and(|s| {
            s.waiting.is_none()
                && s.log.iter().filter(|e| e.npc).count() >= count
                && s.log.last().is_some_and(|e| e.npc && e.done())
        })
    };
    let capture = script.capture;
    let shot = |commands: &mut Commands, name: &str| {
        if capture {
            shot_in(commands, PLEA_FOLDER, name);
        }
    };
    match script.step {
        // Once the voice is up, Luna is worn out at work, with the children
        // at home, and the quiet minutes are skipped.
        0 if t > 9. && script.settled > 2. => {
            use chronicles_mind::person::Activity;
            use chronicles_mind::soul::Need;
            let luma = folk.mind(2).clone();
            if let Some(p) = folk.society.get_mut(&luma) {
                p.doing = Activity::Work;
                p.needs.set(Need::Rest, 0.15);
                p.affect.stress = 0.5;
            }
            hail.hurry();
            script.clock = 0.;
            script.step += 1;
        }
        1 if talk.caller.is_some() => {
            script.clock = 0.;
            script.step += 1;
        }
        2 if t > 1. => {
            shot(&mut commands, "1-coming");
            script.step += 1;
        }
        // She is beside the player: they stop to listen.
        3 if talk.near.is_some() && talk.near == talk.caller => {
            script.clock = 0.;
            script.step += 1;
        }
        4 if t > 1.2 => {
            shot(&mut commands, "2-wants-to-talk");
            keys.press(KeyCode::Enter);
            script.clock = 0.;
            script.step += 1;
        }
        5 => {
            keys.release(KeyCode::Enter);
            script.step += 1;
        }
        6 if t > 0.5 => {
            shot(&mut commands, "3-gathering");
            script.step += 1;
        }
        7 if replied(1) => {
            script.clock = 0.;
            script.step += 1;
        }
        8 if t > 0.8 => {
            shot(&mut commands, "4-asks");
            let child = talk
                .session
                .as_ref()
                .and_then(|s| s.conversation.favour)
                .and_then(|id| chronicles_mind::favour::get(&folk.society, id))
                .and_then(|f| match &f.plea {
                    Plea::Childcare { child } => folk.society.get(child).map(|c| c.name.clone()),
                    _ => None,
                });
            let line = match child {
                Some(child) => {
                    format!("Tentu, biar aku yang menjaga {child}. Kamu istirahatlah dulu.")
                }
                None => "Baik, akan kubantu.".to_owned(),
            };
            for c in line.chars() {
                let text = c.to_string();
                let key = if c == ' ' {
                    Key::Space
                } else {
                    Key::Character(text.clone().into())
                };
                type_text(&mut events, window, key, Some(&text));
            }
            script.clock = 0.;
            script.step += 1;
        }
        9 if t > 1.2 => {
            type_text(&mut events, window, Key::Enter, None);
            script.step += 1;
        }
        10 if replied(2) => {
            script.clock = 0.;
            script.step += 1;
        }
        11 if t > 0.5 => {
            shot(&mut commands, "5-promise");
            type_text(&mut events, window, Key::F1, None);
            script.clock = 0.;
            script.step += 1;
        }
        12 if t > 0.6 => {
            shot(&mut commands, "6-debug");
            script.clock = 0.;
            script.step += 1;
        }
        13 if t > 1.5 && capture => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn run(
    mut commands: Commands,
    mut script: ResMut<Script>,
    mut session: ResMut<SimulationSession>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    real: Res<Time<Real>>,
    talk: Res<Talk>,
    speech: Res<Speech>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut events: EventWriter<KeyboardInput>,
    windows: Query<Entity, With<bevy::window::PrimaryWindow>>,
    mut exit: EventWriter<AppExit>,
) {
    script.clock += real.delta_secs();
    if !matches!(speech.state(), VoiceState::Idle | VoiceState::Starting) {
        script.settled += real.delta_secs();
    }
    let t = script.clock;
    let window = windows.single().unwrap_or(Entity::PLACEHOLDER);
    let replied = |count: usize| {
        talk.session.as_ref().is_some_and(|s| {
            s.waiting.is_none()
                && s.log.iter().filter(|e| e.npc).count() >= count
                && s.log.last().is_some_and(|e| e.npc && e.done())
        })
    };
    let type_line = |events: &mut EventWriter<KeyboardInput>, line: &str| {
        for c in line.chars() {
            let text = c.to_string();
            let key = if c == ' ' {
                Key::Space
            } else {
                Key::Character(text.clone().into())
            };
            type_text(events, window, key, Some(&text));
        }
    };
    match script.step {
        // Let the world load and settle, then look at the prompt.
        0 if t > 9. => {
            if script.capture {
                shot(&mut commands, "1-prompt");
            }
            script.step += 1;
        }
        1 if t > 10. => {
            stage(&mut session.0, &control, player.index);
            script.step += 1;
        }
        // Wait until the prompt offers someone, then press Enter.
        2 if talk.near.is_some() => {
            keys.press(KeyCode::Enter);
            script.step += 1;
        }
        3 => {
            keys.release(KeyCode::Enter);
            script.step += 1;
        }
        // Type a few seconds after the voice is up (or known to be missing),
        // as a player would after walking over; the world has been loading
        // it all along.
        4 if t > 12. && script.settled > 3. => {
            type_line(&mut events, LINE);
            script.clock = 0.;
            script.step += 1;
        }
        5 if t > 0.6 => {
            if script.capture {
                shot(&mut commands, "2-typed");
            }
            script.step += 1;
        }
        6 if t > 1. => {
            type_text(&mut events, window, Key::Enter, None);
            script.step += 1;
        }
        // Still thinking: every pause is at least half a second.
        7 if t > 1.4 => {
            if script.capture {
                shot(&mut commands, "3-thinking");
            }
            script.step += 1;
        }
        8 if replied(1) => {
            script.clock = 0.;
            script.step += 1;
        }
        9 if t > 0.8 => {
            if script.capture {
                shot(&mut commands, "4-reply");
            }
            type_text(&mut events, window, Key::F1, None);
            script.clock = 0.;
            script.step += 1;
        }
        10 if t > 0.6 => {
            if script.capture {
                shot(&mut commands, "5-debug");
            }
            script.clock = 0.;
            script.step += 1;
        }
        // A second line, with the voice loaded and the listener known.
        11 if t > 1. => {
            type_line(&mut events, AGAIN);
            script.step += 1;
        }
        12 if t > 1.5 => {
            type_text(&mut events, window, Key::Enter, None);
            script.clock = 0.;
            script.step += 1;
        }
        13 if t > 1.2 => {
            if script.capture {
                shot(&mut commands, "6-speaking");
            }
            script.step += 1;
        }
        14 if replied(2) => {
            script.clock = 0.;
            script.step += 1;
        }
        15 if t > 0.5 => {
            if script.capture {
                shot(&mut commands, "7-second-reply");
            }
            script.clock = 0.;
            script.step += 1;
        }
        16 if t > 1.5 && script.capture => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

const FACES_FOLDER: &str = "target/expression-preview";

/// The faces shown on each resident, then other showings of the smile, the
/// laugh and anger on the first.
fn showings(first: bool) -> Vec<(Cue, u64)> {
    use Cue::*;
    let mut out: Vec<(Cue, u64)> = [
        Smile, Laugh, Sad, Cry, Angry, Afraid, Love, Jealous, Shy, Surprised, Disgust, Think,
    ]
    .into_iter()
    .map(|c| (c, 0))
    .collect();
    if first {
        out.extend([(Smile, 1), (Smile, 2), (Smile, 3), (Laugh, 1), (Angry, 1)]);
    }
    out
}

/// Talk with Selena, then with Luna, and show each face in turn.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn faces(
    mut commands: Commands,
    mut script: ResMut<Script>,
    mut session: ResMut<SimulationSession>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    real: Res<Time<Real>>,
    mut talk: ResMut<Talk>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut events: EventWriter<KeyboardInput>,
    windows: Query<Entity, With<bevy::window::PrimaryWindow>>,
    mut exit: EventWriter<AppExit>,
    mut shown: Local<usize>,
) {
    script.clock += real.delta_secs();
    let t = script.clock;
    // Both residents shown: close the game once the last shot is written.
    if script.step >= 20 {
        if t > 0.5 && script.capture {
            exit.write(AppExit::Success);
        }
        return;
    }
    let window = windows.single().unwrap_or(Entity::PLACEHOLDER);
    let me = player.index;
    let (sena, luma) = ([1, 0][usize::from(me == 1)], [2, 0][usize::from(me == 2)]);
    let first = script.step < 10;
    let partner = if first { sena } else { luma };
    let list = showings(first);
    match script.step % 10 {
        // Let the world load, then bring the resident over and talk.
        0 if t > 9. || (!first && t > 1.5) => {
            if !first {
                // Selena steps back so that Luna is the one spoken to.
                place(
                    &mut session.0,
                    &control,
                    me,
                    sena,
                    &[(60, 0), (-60, 0), (0, 60), (0, -60)],
                );
            }
            place(
                &mut session.0,
                &control,
                me,
                partner,
                &[(10, 4), (-10, 4), (4, 10), (4, -10), (12, 0), (0, 12)],
            );
            script.step += 1;
        }
        1 if talk.near == Some(partner) => {
            keys.press(KeyCode::Enter);
            script.step += 1;
        }
        2 => {
            keys.release(KeyCode::Enter);
            script.clock = 0.;
            *shown = 0;
            script.step += 1;
        }
        // Each face, once the shot has settled on the listener.
        3 if t > 2.5 => {
            if let Some(s) = talk.session.as_mut() {
                s.preview_started = s.age;
                s.preview = list.get(*shown).copied();
            }
            script.clock = 0.;
            script.step += 1;
        }
        4 if t > 0.9 => {
            let (cue, showing) = list[*shown];
            let name = format!(
                "{}-{:02}-{}{}",
                roster::name(partner).to_lowercase(),
                *shown,
                cue.key(),
                if showing > 0 {
                    format!("-{showing}")
                } else {
                    String::new()
                }
            );
            info!("expression preview: {name}");
            if script.capture {
                shot_in(&mut commands, FACES_FOLDER, &name);
            }
            *shown += 1;
            if *shown < list.len() {
                // The next face at once: the shot has long settled.
                script.step -= 1;
                script.clock = 3.;
            } else {
                script.step += 2;
                script.clock = 0.;
            }
        }
        // Done with this resident: leave, and talk with the next.
        6 if t > 0.6 => {
            type_text(&mut events, window, Key::Escape, None);
            script.step += 1;
        }
        7 if talk.session.is_none() => {
            script.clock = 0.;
            script.step = if first { 10 } else { 20 };
        }
        _ => {}
    }
}
