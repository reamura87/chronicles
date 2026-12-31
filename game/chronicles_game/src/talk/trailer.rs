//! `--capture-trailer=FILE` plays a scene that a text file directs and
//! records it, pictures and sound, at thirty pictures a second however long
//! each of them takes, upright, or 16:9 with `--wide`. `ffmpeg` has to be on
//! the path. The files are in
//! `tools/trailer`, one command a line after the second it is due:
//!
//! ```text
//! 0.0  hold KeyW 3          hold a key for so many seconds, or `key KeyW`
//! 0.0  keys F11 6            the same key six times
//! 1.0  click                 the left button of the mouse, or `click right`
//! 0.0  at 120 -40           the player stands there, in tenths of a metre
//! 0.0  bank 3                the player goes to the third river from here
//! 0.0  rock                  the player stands beside the nearest boulder
//! 0.0  bring 1 9 5          resident 1 stands so far from the player
//! 0.0  join 2 13 0          the player stands so far from resident 2
//! 0.0  cam 0.8 0.2 19 1.4 0.3 24 5    from yaw, pitch, distance to others
//! 1.0  say Selamat pagi.    typed, and sent
//! 2.0  meet 2 Hug           what two do with each other
//! 2.0  scale 1.2            a smaller interface
//! 0.0  place Desert         begins there, on another part of the planet
//! 0.0  place 12             or before a town, by its number on the atlas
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

/// A film without the boards of work and trade, unless they are what it is
/// about.
pub(crate) fn bare() -> bool {
    films() && !std::env::args().any(|a| a == "--boards")
}

/// The middle of the town a film is about.
fn middle() -> IVec2 {
    static OF: std::sync::OnceLock<IVec2> = std::sync::OnceLock::new();
    *OF.get_or_init(|| {
        let town = place().filter(|_| crate::realm::read(terrain::land().0).is_some());
        let at = |p: GroundPoint| crate::country::at(IVec2::new(p.x / 10, p.z / 10));
        let here = town.map(|p| IVec2::new(p.x / 10, p.z / 10));
        match (town.and_then(at), here) {
            (Some(c), Some(p)) if c.own(p).length() > 3000. => p,
            (Some(c), _) => c.middle,
            _ => IVec2::ZERO,
        }
    })
}

/// Where the script takes place, if it says `place` and a kind of land: the
/// first such land on the planet, on a slope that is not too steep.
pub(crate) fn place() -> Option<GroundPoint> {
    let text = std::fs::read_to_string(script()?).ok()?;
    let name = text.lines().find_map(|l| {
        let l = l.trim_start_matches("0.0").trim();
        Some(l.strip_prefix("place ")?.trim().to_owned())
    })?;
    if let Ok(k) = name.parse() {
        return crate::country::gate(k);
    }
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
    /// Whom the camera goes along with, and from where.
    errand: Option<(Option<usize>, Vec3)>,
    /// The house that is shot at, or the machine, and from where.
    siege: Option<(bool, Vec3)>,
    /// Whether the errand is a noble's walk.
    court: bool,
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
            errand: None,
            siege: None,
            court: false,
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
        KeyJ,
        KeyK,
        KeyL,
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
        Semicolon,
        Quote,
        KeyZ,
        Digit0,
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
        F9,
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
    let name = if name == "0" { "Digit0" } else { name };
    let found = ALL.iter().find(|k| format!("{k:?}") == name);
    *found.unwrap_or_else(|| panic!("no key {name}"))
}

/// `from` turned about `at` by up to so many sixteenths of a round either way,
/// to where other houses, roofs and all, are least in the way.
fn clear(s: &Stage, at: Vec3, from: Vec3, turns: i32) -> Vec3 {
    let boxes: Vec<_> = (s.village.ledger.buildings.values())
        .filter_map(|r| {
            let r = &r.blueprint;
            let b = r.footprint_rect(8)?;
            let (a, z) = (s.control.local(b.min), s.control.local(b.max));
            let ground = s.control.floor(a.x, a.y, true);
            let top = ground + r.rise() * f32::from(r.floors) + 3.6;
            let own = Rect::from_corners(a, z);
            (!own.contains(at.xz())).then_some((own, top))
        })
        .collect();
    let hidden = |a: &Vec3| {
        (4..=40)
            .filter(|t| {
                let p = at + *a * (*t as f32 / 40.);
                boxes
                    .iter()
                    .any(|(b, top)| p.y < *top && b.contains(p.xz()))
            })
            .count()
    };
    (0..=2 * turns)
        .map(|i| if i % 2 == 0 { i / 2 } else { -(i + 1) / 2 })
        .map(|i| Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_8) * from)
        .min_by_key(hidden)
        .unwrap_or(from)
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
    mouse: ResMut<'w, ButtonInput<MouseButton>>,
    control: ResMut<'w, direct::Control>,
    player: Res<'w, market::Player>,
    cinema: ResMut<'w, cinema::Cinema>,
    rig: ResMut<'w, CameraRig>,
    selection: ResMut<'w, ResidentSelection>,
    editor: ResMut<'w, studio::Editor>,
    talk: Res<'w, Talk>,
    planner: ResMut<'w, build::Planner>,
    village: Res<'w, build::Village>,
    chores: Res<'w, build::chores::Chores>,
    stable: ResMut<'w, ride::Stable>,
    duel: ResMut<'w, super::duel::Duel>,
    band: ResMut<'w, super::bandits::Band>,
    watch: Res<'w, super::guard::Watch>,
    host: ResMut<'w, super::guard::campaign::Host>,
    cards: ResMut<'w, super::cards::Cards>,
    war: ResMut<'w, build::war::War>,
    bodies: Query<'w, 's, (&'static ResidentVisual, &'static GlobalTransform)>,
    poses: Query<'w, 's, (&'static ResidentVisual, &'static figure::Pose)>,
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
            "phase" => self.host.scene().0 == what[1],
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
    s.mouse.release_all();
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

    if let Some((who, from)) = f.errand {
        let who = if f.court {
            who.or_else(|| {
                (1..roster::len()).max_by_key(|&i| (s.folk.nobility(i), roster::len() - i))
            })
        } else {
            who.filter(|i| s.chores.laden().any(|j| j == *i))
                .or_else(|| s.chores.laden().next())
        };
        f.errand = Some((who, from));
        let of = |v: &ResidentVisual| roster::index_of(&v.0);
        if let Some((_, t)) = s.bodies.iter().find(|b| who.is_some() && of(b.0) == who) {
            let at = t.translation() + Vec3::Y;
            // From the side where no wall is in between, and no other one
            // while it can be helped.
            let open = |a: &Vec3| s.village.free(&s.control, at, at + *a, 0.3) >= 1.;
            let from = (0..8)
                .map(|i| Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_4) * from)
                .find(open)
                .unwrap_or(from);
            f.errand = Some((who, from));
            s.cinema.fixed = Some([at + from, at]);
        }
    }

    if let Some((machine, from)) = f.siege {
        let of = if machine {
            s.war.machine()
        } else {
            s.war.aimed
        };
        if let Some(at) = of {
            let o = s.control.origin;
            let at = at - Vec3::new(o.x as f32, 0., o.y as f32)
                + Vec3::Y * if machine { 3.5 } else { 0. };
            // The side that is hit is the one towards the machine.
            let way = match s.war.machine() {
                Some(m) if !machine => m - s.war.aimed.unwrap_or(m),
                _ => Vec3::Z,
            };
            let from = Quat::from_rotation_y(way.x.atan2(way.z)) * from;
            let from = clear(&s, at, from, if machine { 8 } else { 3 });
            s.cinema.fixed = Some([at + from, at]);
            f.siege = None;
        }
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
            // Dialogue consumes logical keyboard events. A simulated held
            // button alone would leave the rehearsal open after the take.
            "key"
                if matches!(
                    words[1],
                    "Escape" | "Enter" | "Tab" | "0" | "F3" | "F4" | "F6"
                ) && s.talk.still() =>
            {
                let (key_code, logical_key) = match words[1] {
                    "Tab" => (KeyCode::Tab, Key::Tab),
                    "0" => (KeyCode::Digit0, Key::Character("0".into())),
                    "F3" => (KeyCode::F3, Key::F3),
                    "F4" => (KeyCode::F4, Key::F4),
                    "F6" => (KeyCode::F6, Key::F6),
                    "Enter" => (KeyCode::Enter, Key::Enter),
                    _ => (KeyCode::Escape, Key::Escape),
                };
                s.events.write(KeyboardInput {
                    key_code,
                    logical_key,
                    state: ButtonState::Pressed,
                    text: (words[1] == "0").then(|| "0".into()),
                    repeat: false,
                    window,
                });
            }
            "key" => {
                s.keys.press(key(words[1]));
                f.held.push((key(words[1]), 1.5 * dt));
            }
            "click" if words.get(1) == Some(&"right") => s.mouse.press(MouseButton::Right),
            "click" => s.mouse.press(MouseButton::Left),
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
            // hour 21: the clock goes there, and everybody stays where they are.
            "hour" => {
                let to = number(1) as i32;
                while life::hour(&s.session.0) != to {
                    let _ = needs::advance(&mut s.session.0, Some(&s.control.area));
                }
                s.session.0.drain_events();
            }
            // Before a stall that somebody minds.
            "stall" => {
                let to = s.chores.served(number(1) as usize);
                let done = to.is_some_and(|to| s.put(me, to));
                info!("trailer: stall at {to:?} {done}");
            }
            // ride black, ride royal, ride covered in: up there at once.
            // near black: beside it, so that it can be mounted.
            // park black 1.5: it stands where the player does, and faces there.
            "park" => {
                let at = s
                    .session
                    .0
                    .world()
                    .spatial_state(&direct::actor(s.player.index))
                    .map(|s| s.position());
                if let (Some(to), Some(at)) = (s.stable.named(words[1], false), at) {
                    s.stable.bring(to, at, number(2));
                }
            }
            "ride" | "near" => {
                let inside = words.get(2).is_some_and(|w| *w == "in");
                let to = s.stable.named(words[1], inside);
                info!("trailer: ride {to:?}");
                if words[0] == "ride" {
                    s.stable.film = to;
                } else if let Some(p) = to.and_then(|to| s.stable.beside(to)) {
                    let me = s.player.index;
                    s.put(me, p);
                }
            }
            // hired smith: somebody gives the player work.
            "hired" => {
                use chronicles_mind::hire::Calling;
                let calling = match words[1] {
                    "porter" => Calling::Porter,
                    "smith" => Calling::Smith,
                    "hunter" => Calling::Hunter,
                    _ => Calling::Gatherer,
                };
                let (worker, all) = (s.folk.mind(me).clone(), s.folk.minds_slice().to_vec());
                s.folk.society.quit_work();
                if let Some(boss) = s.folk.society.employer(calling, &worker, &all) {
                    s.folk.society.hire(&boss, &worker, calling);
                }
            }
            // Where the work is, or before the nearest bandit so many metres off.
            // The player fences by themselves.
            "fences" => s.duel.alone = true,
            "job" => {
                let at = spot(&s.session.0, me).unwrap_or_default();
                let ground = |p: Vec2| GroundPoint {
                    x: (p.x * 10.) as i32,
                    z: (p.y * 10.) as i32,
                };
                let prey = (0..roster::len())
                    .filter(|&i| s.folk.society.outlaw(s.folk.mind(i)))
                    .filter(|&i| identity::alive(&s.session.0, &direct::actor(i)))
                    .find_map(|i| spot(&s.session.0, i));
                let to = match s.chores.prompt(me, ground(at), &s.control) {
                    Some(p) => Some(p.to),
                    // Where one can walk to them, on the side of the town.
                    None => prey.and_then(|p| {
                        let back = -p.normalize_or_zero() * number(1);
                        (0..24)
                            .map(|k| if k % 2 == 0 { k / 2 } else { -(k + 1) / 2 })
                            .map(|k| Vec2::from_angle(k as f32 * 0.26).rotate(back))
                            .map(|v| ground(p + v))
                            .find(|&to| s.control.area.route(ground(p), to, 48).is_some())
                    }),
                };
                let done = to.is_some_and(|to| {
                    (0..12).any(|r: i32| {
                        (-r..=r).any(|x| {
                            (-r..=r).any(|z| {
                                s.put(
                                    me,
                                    GroundPoint {
                                        x: to.x + x,
                                        z: to.z + z,
                                    },
                                )
                            })
                        })
                    })
                });
                info!("trailer: job at {to:?} {done}");
            }
            "at" => {
                let to = GroundPoint {
                    x: number(1) as i32,
                    z: number(2) as i32,
                };
                // Or as near to it as one can stand.
                let done = (0..12).find_map(|r: i32| {
                    (-r..=r)
                        .flat_map(|x| (-r..=r).map(move |z| (x, z)))
                        .filter(|(x, z)| x.abs().max(z.abs()) == r)
                        .map(|(x, z)| GroundPoint {
                            x: to.x + x,
                            z: to.z + z,
                        })
                        .find(|&p| s.put(me, p))
                });
                info!("trailer: at {to:?} {done:?}");
            }
            // bank 1: to the water of the nearest river, wherever that is;
            // bank 2 goes on to one at least ninety metres from there.
            "bank" => {
                let here = s.session.0.world().spatial_state(&direct::actor(s.player.index));
                let here = here.map(|s| s.position()).unwrap_or(GroundPoint { x: 0, z: 0 });
                let mut found: Vec<IVec2> = Vec::new();
                for r in (3..700).step_by(3) {
                    for k in 0..(r * 2) {
                        let (y, x) = (k as f32 / (r * 2) as f32 * std::f32::consts::TAU).sin_cos();
                        let q = IVec2::new(here.x / 10, here.z / 10)
                            + IVec2::new((x * r as f32) as i32, (y * r as f32) as i32);
                        let there = s.control.surface(q);
                        if there.channel
                            && there.site.water > 0.15
                            && found.iter().all(|f| f.distance_squared(q) > 90 * 90)
                        {
                            found.push(q);
                        }
                    }
                    if found.len() >= number(1) as usize {
                        break;
                    }
                }
                let to = found.last().map(|q| GroundPoint { x: q.x * 10, z: q.y * 10 });
                let done = to.and_then(|to| {
                    (0..160).step_by(10).find_map(|r: i32| {
                        (-r..=r)
                            .step_by(10)
                            .flat_map(|x| (-r..=r).step_by(10).map(move |z| (x, z)))
                            .filter(|(x, z)| x.abs().max(z.abs()) == r)
                            .map(|(x, z)| GroundPoint { x: to.x + x, z: to.z + z })
                            .filter(|p| {
                                let g = IVec2::new(p.x.div_euclid(10), p.z.div_euclid(10));
                                s.control.surface(g).site.water <= 0.
                            })
                            .collect::<Vec<_>>()
                            .into_iter()
                            .find(|&p| {
                                let id = direct::actor(me);
                                let engine = &mut s.session.0;
                                engine.relocate_debug(&id, p, &planet::bounds()).unwrap_or(false)
                            })
                    })
                });
                info!("trailer: bank {to:?} {done:?}");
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
            // Beside the boulder or tree that is nearest, or the nearest loose
            // branch, stone or fruit.
            "rock" | "tree" | "branch" | "stone" | "fruit" => {
                use chronicles_core::harvest::{Source, load::Loose};
                let here = s.at(me);
                let site = |of: Source| {
                    let all = s.control.sites.difference(&s.control.removed);
                    all.filter(|n| n.source == of)
                        .map(|n| n.position())
                        .min_by_key(|p| p.distance_squared(here))
                };
                let loose = |kind: Loose| build::loose_near(&s.control, here, kind);
                let rock = match words[0] {
                    "rock" => site(Source::Boulder),
                    "tree" => site(Source::Tree),
                    "branch" => loose(Loose::Branch),
                    "stone" => loose(Loose::Stone),
                    _ => loose(Loose::Fruit),
                };
                let done = rock.is_some_and(|rock| {
                    [(0, 12), (12, 0), (-12, 0), (0, -12)]
                        .into_iter()
                        .any(|(x, z)| {
                            let to = GroundPoint {
                                x: rock.x + x,
                                z: rock.z + z,
                            };
                            s.put(me, to)
                        })
                });
                info!("trailer: beside the rock {rock:?} {done}");
            }
            // So many metres before the mouth of the nearest cave, or in it.
            "mouth" => {
                let here = s.at(me);
                let far = number(1);
                let to = cave::nearby(here).map(|v| (v, v.point(far, 0.)));
                let done = to.is_some_and(|(v, to)| {
                    let id = direct::actor(me);
                    let bounds = planet::bounds();
                    let done = s
                        .session
                        .0
                        .relocate_debug(&id, to, &bounds)
                        .unwrap_or(false);
                    if done {
                        s.control.cave = (far > 0.).then_some(v);
                        s.control.origin = planet::origin(to);
                    }
                    done
                });
                let to = to.map(|t| t.1);
                info!("trailer: a mouth at {to:?} from {here:?} {done}");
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
            // Somebody comes against the town, today.
            "war" => {
                s.folk.society.declare(0);
            }
            // The ruler begins one. answer 0: the first of the cards.
            "campaign" => s.host.begins = true,
            // young 1 1.4 0: beside the second child, so far away. sling: with
            // somebody who carries one. held 0: the player is that child, and
            // the nearest bandit has them.
            "young" | "sling" | "held" => {
                let minds = s.folk.minds_slice();
                let carries = |i: usize| s.folk.society.minds_infant(&minds[i], minds).is_some();
                let of = |i: &usize| if words[0] == "sling" { carries(*i) } else { s.folk.minor(*i) };
                let who = (0..minds.len()).filter(|&i| i != me).filter(of).nth(number(1) as usize);
                let taker = (0..minds.len()).find(|&i| s.folk.society.bandit(&minds[i]));
                info!("trailer: {} {who:?} {:?}, bandit {taker:?}", words[0], who.map(roster::name));
                if let Some(i) = who {
                    if words[0] == "held" {
                        s.selection.0 = i;
                        s.band.takes = taker;
                    } else {
                        let p = s.at(i);
                        let far = Vec2::new(number(2), number(3)) * 10.;
                        let free = (0..24).any(|k| {
                            let d = Vec2::from_angle(k as f32 * 0.7).rotate(far) * (1. + 0.08 * k as f32);
                            let to = GroundPoint { x: p.x + d.x as i32, z: p.z + d.y as i32 };
                            s.put(me, to)
                        });
                        info!("trailer: beside them {free}");
                    }
                }
            }
            // slay: the nearest bandit falls. victim: before somebody who
            // has done nothing.
            "slay" | "victim" => {
                let prey = words[0] == "slay";
                let here = spot(&s.session.0, me).unwrap_or_default();
                let far = |i: usize| spot(&s.session.0, i).map_or(9e9, |p| p.distance(here));
                let whom = (0..roster::len())
                    .filter(|&i| i != me && s.folk.society.outlaw(s.folk.mind(i)) == prey)
                    .filter(|&i| identity::alive(&s.session.0, &direct::actor(i)))
                    .filter(|&i| prey || s.folk.nobility(i) == 0)
                    .min_by(|a, b| far(*a).total_cmp(&far(*b)));
                if let (Some(i), true) = (whom, prey) {
                    super::blade::dies(&mut s.folk, &mut s.session.0, me, i);
                } else if let Some(p) = whom.and_then(|i| spot(&s.session.0, i)) {
                    // Behind them, as they look now, if there is room.
                    let actor = direct::actor(me);
                    let body = s.poses.iter().find(|b| b.0.0 == actor);
                    let way = body.map_or(Vec3::Z, |b| b.1.turned() * Vec3::Z);
                    let back = -way.xz().normalize_or(Vec2::Y);
                    for k in 0..12 {
                        let to = p + Vec2::from_angle(k as f32 * 0.52).rotate(back) * 1.2;
                        let to = GroundPoint {
                            x: (to.x * 10.) as i32,
                            z: (to.y * 10.) as i32,
                        };
                        if s.put(me, to) {
                            break;
                        }
                    }
                }
                info!("trailer: {} {whom:?}", words[0]);
            }
            // The player puts on whatever they have taken.
            "wears" => {
                let mine = direct::actor(me);
                for _ in 0..8 {
                    if s.folk.gear.rack(&mine).is_some_and(|r| !r.bag.is_empty()) {
                        s.folk.gear.wear(&mine, 0);
                    }
                }
            }
            // Beside the nearest who fell.
            "fallen" => {
                let here = spot(&s.session.0, me).unwrap_or_default();
                let whom = (0..roster::len())
                    .filter(|&i| i != me && !identity::alive(&s.session.0, &direct::actor(i)))
                    .filter_map(|i| spot(&s.session.0, i))
                    .min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)));
                let done = whom.is_some_and(|p| {
                    (0..12).any(|k| {
                        let to = p + Vec2::from_angle(k as f32 * 0.52) * 0.9;
                        let to = GroundPoint {
                            x: (to.x * 10.) as i32,
                            z: (to.y * 10.) as i32,
                        };
                        s.put(me, to)
                    })
                });
                info!("trailer: beside {whom:?} {done}");
            }
            "answer" => s.cards.answers(number(1) as usize),
            // arms 1: the player serves. post 0: at one of the posts.
            "arms" => {
                let who = s.folk.mind(me).clone();
                if let Some(leads) = s.folk.society.commander().cloned() {
                    let joined = s.folk.society.enlist(&leads, &who);
                    info!("trailer: arms {joined:?}");
                }
            }
            "post" => {
                let to = s.watch.post(number(1) as usize);
                let done = to.is_some_and(|to| {
                    (0..14).any(|r: i32| {
                        [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, -r)]
                            .into_iter()
                            .any(|(x, z)| {
                                s.put(
                                    me,
                                    GroundPoint {
                                        x: to.x + x,
                                        z: to.z + z,
                                    },
                                )
                            })
                    })
                });
                info!("trailer: post at {to:?} {done}");
            }
            // Before the one who leads the garrison, or somebody who rules.
            "captain" | "lord" => {
                let leads = s.folk.society.commander().cloned();
                let i = if words[0] == "lord" {
                    (0..roster::len()).find(|&i| i != me && s.folk.nobility(i) > 0)
                } else {
                    leads.and_then(|c| (0..roster::len()).find(|&i| s.folk.mind(i) == &c))
                };
                if let Some(i) = i {
                    let them = s.at(i);
                    let done = [(0, 12), (12, 0), (-12, 0), (0, -12)]
                        .into_iter()
                        .any(|(x, z)| {
                            s.put(
                                me,
                                GroundPoint {
                                    x: them.x + x,
                                    z: them.z + z,
                                },
                            )
                        });
                    info!("trailer: before {i} {done}");
                }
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
            // The camera stands at x, height and z in metres, and looks at
            // another such place. Without numbers it is the player's again.
            "eye" => {
                f.errand = None;
                s.cinema.fixed = (words.len() > 1).then(|| {
                    [1, 4].map(|i| {
                        let p = Vec3::new(number(i), number(i + 1), number(i + 2));
                        // Before a town on the atlas they are told from its middle.
                        let from = middle();
                        let at = s.control.local(GroundPoint {
                            x: from.x * 10 + (p.x * 10.) as i32,
                            z: from.y * 10 + (p.z * 10.) as i32,
                        });
                        let ground = s.control.floor(at.x, at.y, true);
                        Vec3::new(at.x, ground + p.y, at.y)
                    })
                });
            }
            // A stone for the house nearest to that place, burning or not.
            "shoot" => {
                let burns = words.get(3) == Some(&"api");
                s.war.asked = Some((Vec2::new(number(1), number(2)), burns));
            }
            // The house that is shot at, or the machine that does it.
            "siege" | "machine" => {
                let from = Vec3::new(number(1), number(2), number(3));
                f.siege = Some((words[0] == "machine", from));
            }
            // Before the castle or the palace, so far from its front, so high
            // and so far aside, or in its hall before the throne.
            "keep" | "throne" => {
                let (out, up, aside) = (number(1), number(2), number(3));
                let keep = s.village.ledger.buildings.values().map(|r| &r.blueprint);
                let keep = keep
                    .filter(|bp| bp.purpose == chronicles_build::Purpose::Keep)
                    .find_map(|bp| Some((bp, bp.nave()?)));
                f.errand = None;
                let mut stands = None;
                s.cinema.fixed = keep.and_then(|(bp, n)| {
                    let o = s.control.local(bp.origin);
                    let throne = bp.holy().into_iter().next();
                    let (at, front, high) = if words[0] == "throne" {
                        let t = throne?;
                        (t.at, t.facing.step(), 1.2)
                    } else {
                        (n.at(n.long, 0.), n.front.step(), 4.)
                    };
                    let front = Vec3::new(front.0 as f32, 0., front.1 as f32);
                    let ground = s.control.floor(o.x + at[0], o.y + at[1], true);
                    let at = Vec3::new(o.x + at[0], ground, o.y + at[1]);
                    let eye = at + front * out + front.cross(Vec3::Y) * aside;
                    // What is far from the player is drawn without detail.
                    let by = at + front * if words[0] == "throne" { 2.6 } else { 7. };
                    let dm = |v: f32, o: f32, k: i32| ((v - o) * 10.) as i32 + k;
                    stands = Some(GroundPoint {
                        x: dm(by.x, o.x, bp.origin.x),
                        z: dm(by.z, o.y, bp.origin.z),
                    });
                    let at = at + Vec3::Y * high;
                    let from = eye + Vec3::Y * (up - high) - (at - Vec3::Y * high);
                    let inside = words[0] == "throne";
                    Some([at + if inside { from } else { clear(&s, at, from, 3) }, at])
                });
                if let Some(p) = stands {
                    let near = (0..12_i32).find(|&r| {
                        let at = |x, z| GroundPoint {
                            x: p.x + x,
                            z: p.z + z,
                        };
                        [(r, 0), (-r, 0), (0, r), (0, -r)]
                            .into_iter()
                            .any(|(x, z)| s.put(me, at(x, z)))
                    });
                    info!("trailer: by the castle {p:?} {near:?}");
                }
            }
            // Along with somebody who carries something, or with whoever
            // rules, that far from them.
            "errand" | "noble" => {
                f.court = words[0] == "noble";
                f.errand = Some((None, Vec3::new(number(1), number(2), number(3))));
            }
            // follow 12 1 0.5 2.5: along with the one of that number.
            "follow" => {
                f.court = true;
                let from = Vec3::new(number(2), number(3), number(4));
                f.errand = Some((Some(number(1) as usize), from));
            }
            "cam" => {
                f.camera = Some(Move {
                    from: [number(1), number(2), number(3)],
                    to: [number(4), number(5), number(6)],
                    begun: f.clock,
                    long: number(7).max(0.01),
                });
            }
            // draw Hall 2 3 6 5: with the planner's hand, in metres; one
            // place alone only shows what would be done there.
            "draw" => {
                let n: Vec<f32> = words[2..].iter().filter_map(|w| w.parse().ok()).collect();
                s.planner.by_hand(words[1], &n, &s.village, &s.control);
            }
            "free" => f.camera = None,
            // Typed and not sent yet.
            "write" => f.typed = line[5..].trim().chars().collect(),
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
            // With the king, or so many metres before the fort.
            "beside" => {
                let near = s.host.scene().1.and_then(|k| spot(&s.session.0, k));
                if let Some(p) = near {
                    let far = Vec2::new(number(1), number(2));
                    let _ = (0..12).any(|k| {
                        let to = p + far + Vec2::from_angle(k as f32 * 0.52) * 0.2 * k as f32;
                        let to = GroundPoint {
                            x: (to.x * 10.) as i32,
                            z: (to.y * 10.) as i32,
                        };
                        s.put(me, to)
                    });
                }
                info!("trailer: beside the king {near:?}");
            }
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
