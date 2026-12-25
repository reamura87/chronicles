//! `--capture-trailer=FILE` plays a scene that a text file directs and
//! records it, pictures and sound, at thirty pictures a second however long
//! each of them takes, upright, or 16:9 with `--wide`. `ffmpeg` has to be on
//! the path. The files are in
//! `tools/trailer`, one command a line after the second it is due:
//!
//! ```text
//! 0.0  hold KeyW 3          hold a key for so many seconds, or `key KeyW`
//! 0.0  keys F11 6            the same key six times
//! 0.0  at 120 -40           the player stands there, in tenths of a metre
//! 0.0  bring 1 9 5          resident 1 stands so far from the player
//! 0.0  join 2 13 0          the player stands so far from resident 2
//! 0.0  cam 0.8 0.2 19 1.4 0.3 24 5    from yaw, pitch, distance to others
//! 1.0  say Selamat pagi.    typed, and sent
//! 2.0  meet 2 Hug           what two do with each other
//! 2.0  scale 1.2            a smaller interface
//! 0.0  place Desert         begins there, on another part of the planet
//! 0.0  chat 2 1             resident 2 goes over to resident 1 to talk
//! 2.0  wait looks 2         until resident 2 has run to see for themselves
//! 2.0  wait hurt 2          until resident 2 has a wound
//! 2.0  wait replied 1       the clock stands still until it is so
//! 3.0  rec NAME / cut       recorded between the two, into target/trailer
//! 9.0  end
//! ```
use super::*;
use bevy::ecs::system::SystemParam;
use bevy::input::ButtonState;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::{PrimaryWindow, WindowResolution};
use bevy::winit::{UpdateMode, WinitSettings};
use chronicles_motion::together::Deed;
use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::time::{Duration, Instant};

const RATE: u32 = 30;
/// Upright, as telephones show it, or as a screen does.
fn size() -> [u32; 2] {
    if wide() { [1920, 1080] } else { [1080, 1920] }
}

fn wide() -> bool {
    std::env::args().any(|a| a == "--wide")
}

fn folder() -> &'static str {
    if wide() {
        "target/trailer/wide"
    } else {
        "target/trailer"
    }
}

/// The interface is as large as in a window 720 wide, unless the script has
/// another `scale`.
const SCALE: f32 = 1.5;
/// Pictures before the script begins, while the world is built up.
const START: u32 = 150;

fn script() -> Option<String> {
    std::env::args().find_map(|a| a.strip_prefix("--capture-trailer=").map(String::from))
}

pub(crate) fn films() -> bool {
    script().is_some()
}

/// Where the script takes place, if it says `place` and a kind of land: the
/// first such land on the planet, on a slope that is not too steep.
pub(crate) fn place() -> Option<GroundPoint> {
    let text = std::fs::read_to_string(script()?).ok()?;
    let name = text.lines().find_map(|l| {
        let l = l.trim_start_matches("0.0").trim();
        Some(l.strip_prefix("place ")?.trim().to_owned())
    })?;
    let step = 300_000;
    (1..4000_i32).find_map(|k| {
        let (a, r) = (k as f32 * 2.4, (k as f32).sqrt());
        let x = (a.cos() * r) as i32 * step + k * 731;
        let z = (a.sin() * r) as i32 * step + k * 397;
        if z.abs() > 9_500_000 {
            return None;
        }
        let here = planet::site(x, z);
        let near = planet::site(x + 40, z + 40);
        let fits = !here.ocean
            && here.water < 0.01
            && here.bed > 3.
            && (here.bed - near.bed).abs() < 9.
            && format!("{:?}", here.zone()) == name;
        fits.then_some(GroundPoint {
            x: x * 10,
            z: z * 10,
        })
    })
}

pub(crate) fn window() -> WindowPlugin {
    let text = script().and_then(|p| std::fs::read_to_string(p).ok());
    let scale = text.iter().flat_map(|t| t.lines()).find_map(|l| {
        let much = l.trim_start_matches("0.0").trim().strip_prefix("scale ")?;
        much.trim().parse().ok()
    });
    WindowPlugin {
        primary_window: Some(Window {
            title: "The Chronicles".into(),
            resolution: WindowResolution::new(size()[0] as f32, size()[1] as f32)
                .with_scale_factor_override(scale.unwrap_or(SCALE)),
            decorations: false,
            // It stays behind whatever the owner works with.
            focused: false,
            window_level: bevy::window::WindowLevel::AlwaysOnBottom,
            resizable: false,
            position: WindowPosition::At(IVec2::ZERO),
            ..default()
        }),
        ..default()
    }
}

/// One picture and the number it has.
type Shot = (u64, TextureFormat, Vec<u8>);

/// What is being recorded.
struct Take {
    shots: SyncSender<Shot>,
    asked: u64,
    done: Mutex<Receiver<u64>>,
    sound: std::io::BufWriter<std::fs::File>,
}

struct Move {
    from: [f32; 3],
    to: [f32; 3],
    begun: f32,
    long: f32,
}

#[derive(Resource)]
struct Film {
    left: VecDeque<(f32, String)>,
    frame: u32,
    clock: f32,
    held: Vec<(KeyCode, f32)>,
    typed: VecDeque<char>,
    sends: bool,
    camera: Option<Move>,
    take: Option<Take>,
    ending: Vec<(Take, u32)>,
    waited: f32,
    ends: Option<u32>,
    last: Option<Instant>,
}

/// The sound of the game, taken picture by picture instead of by a device.
#[derive(Resource, Default)]
struct Tape(Option<soundscape::Stream>);

pub(crate) struct Trailer;

impl Plugin for Trailer {
    fn build(&self, app: &mut App) {
        let path = script().unwrap_or_default();
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let left = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| {
                let (at, what) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
                let at = at.parse().unwrap_or_else(|_| panic!("{path}: {l}"));
                (at, what.trim().to_owned())
            })
            .collect();
        app.insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::Continuous,
        })
        .insert_resource(Film {
            left,
            frame: 0,
            clock: 0.,
            held: Vec::new(),
            typed: VecDeque::new(),
            sends: false,
            camera: None,
            take: None,
            ending: Vec::new(),
            waited: 0.,
            ends: None,
            last: None,
        })
        .init_resource::<Tape>()
        .add_systems(
            PreUpdate,
            direct
                .after(bevy::input::InputSystem)
                .before(super::capture)
                .before(blade::choose)
                .before(studio::listen),
        )
        .add_systems(Last, record);
    }
}

fn key(name: &str) -> KeyCode {
    use KeyCode::*;
    const ALL: &[KeyCode] = &[
        KeyA,
        KeyB,
        KeyC,
        KeyD,
        KeyE,
        KeyF,
        KeyG,
        KeyH,
        KeyI,
        KeyK,
        KeyM,
        KeyN,
        KeyO,
        KeyP,
        KeyQ,
        KeyR,
        KeyS,
        KeyT,
        KeyU,
        KeyV,
        KeyW,
        KeyX,
        KeyY,
        KeyZ,
        Digit1,
        Digit2,
        Digit3,
        Digit4,
        Digit5,
        Digit6,
        Digit7,
        Digit8,
        Digit9,
        F1,
        F2,
        F3,
        F4,
        F6,
        F7,
        F8,
        F10,
        F11,
        F12,
        Enter,
        Escape,
        Tab,
        Space,
        Insert,
        Home,
        End,
        PageUp,
        PageDown,
        ArrowUp,
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        BracketLeft,
        BracketRight,
        ShiftLeft,
        ControlLeft,
        Period,
    ];
    let found = ALL.iter().find(|k| format!("{k:?}") == name);
    *found.unwrap_or_else(|| panic!("no key {name}"))
}

#[derive(SystemParam)]
struct Stage<'w, 's> {
    session: ResMut<'w, SimulationSession>,
    folk: ResMut<'w, folk::Folk>,
    together: ResMut<'w, Together>,
    chats: ResMut<'w, chat::Chats>,
    alarm: Res<'w, alarm::Alarm>,
    blade: Res<'w, blade::Blade>,
    keys: ResMut<'w, ButtonInput<KeyCode>>,
    control: Res<'w, direct::Control>,
    player: Res<'w, market::Player>,
    cinema: ResMut<'w, cinema::Cinema>,
    rig: ResMut<'w, CameraRig>,
    selection: ResMut<'w, ResidentSelection>,
    editor: ResMut<'w, studio::Editor>,
    talk: Res<'w, Talk>,
    speech: Res<'w, Speech>,
    windows: Query<'w, 's, Entity, With<PrimaryWindow>>,
    events: EventWriter<'w, KeyboardInput>,
}

impl Stage<'_, '_> {
    fn put(&mut self, who: usize, to: GroundPoint) -> bool {
        let moved = self
            .session
            .0
            .relocate_debug(&direct::actor(who), to, &self.control.area);
        moved.unwrap_or(false)
    }

    fn at(&self, who: usize) -> GroundPoint {
        let state = self.session.0.world().spatial_state(&direct::actor(who));
        state.map_or(GroundPoint { x: 0, z: 0 }, |s| s.position())
    }

    /// Whether something the script waits for has come about.
    fn is(&self, what: &[&str]) -> bool {
        let n = || what.get(1).and_then(|n| n.parse().ok()).unwrap_or(1_usize);
        match what[0] {
            "model" => matches!(
                self.speech.state(),
                VoiceState::Ready(_) | VoiceState::Off(_)
            ),
            "talk" => self.talk.session.is_some(),
            "replied" => self.talk.session.as_ref().is_some_and(|s| {
                s.waiting.is_none()
                    && s.log.iter().filter(|e| e.npc).count() >= n()
                    && s.log.last().is_some_and(|e| e.npc && e.done())
            }),
            "speaks" => self
                .talk
                .session
                .as_ref()
                .is_some_and(|s| s.log.iter().filter(|e| e.npc).count() >= n()),
            "chat" => self.chats.side(n()).is_some(),
            "looks" => self.alarm.looks(n()).is_some(),
            "hurt" => !self.blade.cuts(n()).is_empty(),
            other => panic!("nothing to wait for: {other}"),
        }
    }
}

fn direct(mut film: ResMut<Film>, mut s: Stage, mut exit: EventWriter<AppExit>) {
    let f = &mut *film;
    f.frame += 1;
    if f.frame < START {
        return;
    }
    let dt = 1. / RATE as f32;
    let me = s.player.index;
    f.held.retain_mut(|(k, left)| {
        *left -= dt;
        if *left <= 0. {
            s.keys.release(*k);
        }
        *left > 0.
    });
    // Two letters a picture are a quick but possible hand.
    let window = s.windows.single().unwrap_or(Entity::PLACEHOLDER);
    let mut press = |logical_key: Key, text: Option<String>| {
        s.events.write(KeyboardInput {
            key_code: KeyCode::Unidentified(bevy::input::keyboard::NativeKeyCode::Unidentified),
            logical_key,
            state: ButtonState::Pressed,
            text: text.map(Into::into),
            repeat: false,
            window,
        });
    };
    if f.typed.is_empty() && std::mem::take(&mut f.sends) {
        press(Key::Enter, None);
    }
    for c in f
        .typed
        .drain(..f.typed.len().min(1 + (f.frame % 3 == 0) as usize))
    {
        let text = c.to_string();
        let key = match c {
            ' ' => Key::Space,
            _ => Key::Character(text.as_str().into()),
        };
        press(key, Some(text));
    }

    let mut waits = false;
    while let Some((at, line)) = f.left.front().cloned() {
        if at > f.clock + 1e-4 {
            break;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |i: usize| -> f32 {
            words
                .get(i)
                .and_then(|w| w.parse().ok())
                .unwrap_or_else(|| panic!("a number is missing: {line}"))
        };
        match words[0] {
            "key" => {
                s.keys.press(key(words[1]));
                f.held.push((key(words[1]), 1.5 * dt));
            }
            // The same key a few times over, as fast as a hand does it.
            "keys" => {
                for i in 0..number(2) as u32 {
                    let line = format!("key {}", words[1]);
                    f.left.push_back((at + 0.1 * i as f32, line));
                }
                let rest = f.left.make_contiguous();
                rest[1..].sort_by(|a, b| a.0.total_cmp(&b.0));
            }
            "hold" => {
                s.keys.press(key(words[1]));
                f.held.push((key(words[1]), number(2)));
            }
            "at" => {
                let to = GroundPoint {
                    x: number(1) as i32,
                    z: number(2) as i32,
                };
                let done = s.put(me, to);
                info!("trailer: at {to:?} {done}");
            }
            // To the bank of the river, so many metres north or south.
            "river" => {
                let z = number(1);
                let to = GroundPoint {
                    x: ((terrain::land().river(z) + number(2)) * 10.) as i32,
                    z: (z * 10.) as i32,
                };
                let done = s.put(me, to);
                info!("trailer: at {to:?} {done}");
            }
            "join" => {
                let them = s.at(number(1) as usize);
                let to = GroundPoint {
                    x: them.x + number(2) as i32,
                    z: them.z + number(3) as i32,
                };
                let done = s.put(me, to);
                info!("trailer: at {to:?} beside {them:?} {done}");
            }
            "bring" => {
                let who = number(1) as usize;
                if !s.folk.along(who) {
                    s.folk.take(&mut s.session.0, who);
                }
                let here = s.at(me);
                let (x, z) = (number(2) as i32, number(3) as i32);
                let done = [(x, z), (-x, z), (z, x), (x, -z)]
                    .into_iter()
                    .any(|(x, z)| {
                        let to = GroundPoint {
                            x: here.x + x,
                            z: here.z + z,
                        };
                        s.put(who, to)
                    });
                info!("trailer: {who} beside {here:?} {done}");
            }
            "cam" => {
                f.camera = Some(Move {
                    from: [number(1), number(2), number(3)],
                    to: [number(4), number(5), number(6)],
                    begun: f.clock,
                    long: number(7).max(0.01),
                });
            }
            "free" => f.camera = None,
            "say" => {
                f.typed = line[3..].trim().chars().collect();
                f.sends = true;
            }
            "meet" => {
                let deed = Deed::ALL.iter().find(|d| format!("{d:?}") == words[2]);
                let deed = *deed.unwrap_or_else(|| panic!("no deed {}", words[2]));
                s.together.meet(me, number(1) as usize, deed);
            }
            // The window was opened with it.
            "scale" | "place" => {}
            // Resident 1 goes over to resident 2.
            "chat" => {
                let who = [number(1) as usize, number(2) as usize];
                let (folk, engine) = (&mut s.folk, &mut s.session.0);
                s.chats.send(folk, engine, &s.control.area, who, 2);
            }
            "select" => s.selection.0 = number(1) as usize,
            "wear" => s.editor.wear(number(1) as usize),
            "wait" => {
                f.waited += dt;
                if !s.is(&words[1..]) && f.waited < 60. {
                    waits = true;
                    break;
                }
                info!("trailer: waited {:.1} s for {}", f.waited, words[1]);
                f.waited = 0.;
            }
            "rec" => f.take = Some(begin(words[1])),
            "cut" => {
                let frame = f.frame;
                f.ending.extend(f.take.take().map(|t| (t, frame)));
            }
            "end" => f.ends = Some(f.frame),
            other => panic!("no such command: {other}"),
        }
        f.left.pop_front();
    }
    if !waits {
        f.clock += dt;
    }
    if let Some(m) = &f.camera {
        let t = smoothly((f.clock - m.begun) / m.long);
        let [yaw, pitch, far] = std::array::from_fn(|i| m.from[i] + (m.to[i] - m.from[i]) * t);
        s.cinema.stand(yaw, pitch, far / 19.);
        s.rig.distance = far;
    }
    if f.ends.is_some() && f.ending.is_empty() && f.take.is_none() {
        exit.write(AppExit::Success);
    }
}

fn smoothly(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Opens the files of a take, and the thread that writes its pictures.
fn begin(name: &str) -> Take {
    std::fs::create_dir_all(folder()).expect("the folder of the trailer");
    let (shots, taken) = sync_channel::<Shot>(6);
    let (tell, done) = channel();
    let to = format!("{}/{name}.mp4", folder());
    std::thread::spawn(move || write(&to, &taken, &tell));
    let sound = std::fs::File::create(format!("{}/{name}.f32", folder())).expect("a sound file");
    Take {
        shots,
        asked: 0,
        done: Mutex::new(done),
        sound: std::io::BufWriter::new(sound),
    }
}

fn write(to: &str, taken: &Receiver<Shot>, tell: &Sender<u64>) {
    let mut child: Option<Child> = None;
    let mut early = BTreeMap::new();
    let mut next = 0;
    for (n, format, bytes) in taken {
        early.insert(n, (format, bytes));
        while let Some((format, bytes)) = early.remove(&next) {
            let ffmpeg = child.get_or_insert_with(|| {
                let bgra = matches!(
                    format,
                    TextureFormat::Bgra8Unorm | TextureFormat::Bgra8UnormSrgb
                );
                let [wide, high] = size();
                let size = format!("{wide}x{high}");
                Command::new("ffmpeg")
                    .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt"])
                    .args([if bgra { "bgra" } else { "rgba" }, "-s", &size, "-r"])
                    .args([&RATE.to_string(), "-i", "-", "-c:v", "libx264", "-preset"])
                    .args(["veryfast", "-crf", "14", "-pix_fmt", "yuv420p", to])
                    .stdin(Stdio::piped())
                    .spawn()
                    .expect("ffmpeg")
            });
            let pipe = ffmpeg.stdin.as_mut().expect("the way into ffmpeg");
            pipe.write_all(&bytes).expect("ffmpeg takes the picture");
            next += 1;
            let _ = tell.send(next);
        }
    }
    if let Some(mut child) = child {
        drop(child.stdin.take());
        let _ = child.wait();
    }
    let _ = tell.send(u64::MAX);
}

fn record(
    mut commands: Commands,
    mut film: ResMut<Film>,
    mut tape: ResMut<Tape>,
    sound: Option<Res<soundscape::Sound>>,
) {
    // The voices are made by the clock on the wall, so no picture may be
    // over sooner than it is shown.
    let each = Duration::from_secs_f64(1. / f64::from(RATE));
    if let Some(rest) = film.last.and_then(|l| each.checked_sub(l.elapsed())) {
        std::thread::sleep(rest);
    }
    film.last = Some(Instant::now());

    if let Some(sound) = sound {
        let tape = tape.0.get_or_insert_with(|| sound.decoder());
        let samples: Vec<f32> = tape.take(2 * 48_000 / RATE as usize).collect();
        if let Some(take) = &mut film.take {
            for x in samples {
                let _ = take.sound.write_all(&x.to_le_bytes());
            }
        }
    }
    if let Some(take) = &mut film.take {
        let (to, n) = (take.shots.clone(), take.asked);
        take.asked += 1;
        commands.spawn(Screenshot::primary_window()).observe(
            move |shot: Trigger<ScreenshotCaptured>| {
                let image = &shot.event().0;
                let format = image.texture_descriptor.format;
                let bytes = image.data.clone().unwrap_or_default();
                let _ = to.send((n, format, bytes));
            },
        );
    }
    // A take is over when its last picture is on the disk.
    let now = film.frame;
    let ending = std::mem::take(&mut film.ending);
    for (mut take, since) in ending {
        let _ = take.sound.flush();
        let written = {
            let done = take.done.lock().unwrap_or_else(|e| e.into_inner());
            done.try_iter().last().unwrap_or(0)
        };
        if written >= take.asked || now > since + 600 {
            info!("trailer: {} pictures of {}", written, take.asked);
            let Take { shots, done, .. } = take;
            let done = done.into_inner().unwrap_or_else(|e| e.into_inner());
            drop(shots);
            // Until ffmpeg has closed the file.
            while done
                .recv_timeout(Duration::from_secs(20))
                .is_ok_and(|n| n != u64::MAX)
            {}
        } else {
            film.ending.push((take, since));
        }
    }
}
