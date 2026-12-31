//! The sound generator: the seed of the selected resident's voice, and a box
//! to type into. They say what is written there with that voice, with the
//! face that is chosen, through the engine the conversations use.
use super::panel::{GOLD, INK, JADE, LIGHT, LINE, MUTED, ORIGIN, WIDTH, X, place};
use super::*;
use bevy::input::keyboard::{Key, KeyboardInput};
use chronicles_mind::rand::hash_str;
use talk::{Booth, Engine, SEEDS, Tone, Voices};

/// The page of the studio it stands on.
pub(super) const PAGE: usize = 4;
const TRAITS: usize = 5;
/// How the traits of a voice are left out where the window is too short.
const TRAIT: f32 = 17.;
const LINES: [f32; 2] = [60., 84.];
/// Letters that fit in the box.
const FITS: usize = 150;
const HOVER: Color = Color::srgb(0.26, 0.36, 0.38);
const WELL: Color = Color::srgb(0.030, 0.050, 0.060);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Less,
    Seed,
    More,
    Random,
    Reset,
    Engine(usize),
    Before,
    After,
    Words,
    Speak,
    Stop,
}
use Target::*;

const TARGETS: [(Target, &str); 14] = [
    (Less, "-"),
    (Seed, ""),
    (More, "+"),
    (Random, "Random"),
    (Reset, "Reset"),
    (Target::Engine(0), "AI"),
    (Target::Engine(1), "Tube"),
    (Target::Engine(2), "Formant"),
    (Target::Engine(3), "Hybrid"),
    (Before, "<"),
    (After, ">"),
    (Words, ""),
    (Speak, "Speak"),
    (Stop, "Stop"),
];

/// Where everything is, from the top left of the page.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Layout {
    traits: bool,
}

impl Layout {
    pub fn new(window: Option<&Window>) -> Self {
        Self {
            traits: window.is_none_or(|w| w.height() >= 656.),
        }
    }

    fn under(&self) -> f32 {
        44. + if self.traits {
            TRAITS as f32 * TRAIT + 8.
        } else {
            0.
        }
    }

    /// The box of words is lower in a low window.
    fn lines(&self) -> f32 {
        LINES[usize::from(self.traits)]
    }

    pub fn height(&self) -> f32 {
        self.under() + 100. + self.lines() + 8.
    }

    fn rect(&self, target: Target) -> Rect {
        let (y, lines) = (self.under(), self.lines());
        let (x, y, w, h) = match target {
            Less => (0., 0., 28., 30.),
            Seed => (32., 0., 92., 30.),
            More => (128., 0., 28., 30.),
            Random => (162., 0., 56., 30.),
            Reset => (222., 0., 46., 30.),
            Target::Engine(i) => (i as f32 * 68., y, 64., 24.),
            Before => (0., y + 30., 28., 24.),
            After => (240., y + 30., 28., 24.),
            Words => (0., y + 60., WIDTH, lines),
            Speak => (0., y + 66. + lines, 176., 28.),
            Stop => (182., y + 66. + lines, 86., 28.),
        };
        Rect::new(X + x, y, X + x + w, y + h)
    }

    fn hit(&self, at: Vec2) -> Option<Target> {
        TARGETS
            .iter()
            .map(|t| t.0)
            .find(|t| self.rect(*t).contains(at))
    }
}

/// What the keyboard writes into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Seed,
    Words,
}

#[derive(Resource)]
pub struct Desk {
    words: String,
    digits: String,
    field: Option<Field>,
    hover: Option<Target>,
    /// Enter was pressed while the box had the keyboard.
    sent: bool,
    draws: u64,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            words: "Selamat pagi, bagaimana kabarmu hari ini?".into(),
            digits: String::new(),
            field: None,
            hover: None,
            sent: false,
            draws: 0,
        }
    }
}

/// While something is typed the keyboard belongs to it, so no letter walks,
/// saves or changes the face.
pub fn listen(
    editor: Res<Editor>,
    mut desk: ResMut<Desk>,
    mut events: EventReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
) {
    if !editor.voicing() {
        desk.field = None;
    }
    let Some(field) = desk.field else {
        events.clear();
        return;
    };
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    for e in events.read().filter(|e| e.state.is_pressed()) {
        let desk = &mut *desk;
        match (&e.logical_key, field) {
            (Key::Escape, _) => desk.field = None,
            (Key::Enter, Field::Words) => desk.sent = true,
            (Key::Enter, Field::Seed) => (desk.field, desk.sent) = (None, true),
            (Key::Backspace, Field::Words) if ctrl => {
                let kept = desk.words.trim_end().rfind(' ').map_or(0, |i| i + 1);
                desk.words.truncate(kept);
            }
            (Key::Backspace, Field::Words) => drop(desk.words.pop()),
            (Key::Backspace, Field::Seed) => drop(desk.digits.pop()),
            (Key::Space, Field::Words) => talk::type_into(&mut desk.words, " ", FITS),
            (_, Field::Words) if !ctrl => {
                if let Some(text) = &e.text {
                    talk::type_into(&mut desk.words, text, FITS);
                }
            }
            (_, Field::Seed) => {
                let typed = e.text.iter().flat_map(|t| t.chars());
                for c in typed.filter(char::is_ascii_digit) {
                    if desk.digits.len() == 6 {
                        desk.digits.clear();
                    }
                    desk.digits.push(c);
                }
            }
            _ => {}
        }
    }
    keys.reset_all();
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub fn sound(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    windows: Query<&Window>,
    (time, real): (Res<Time>, Option<Res<Time<Real>>>),
    selection: Res<ResidentSelection>,
    folk: Option<Res<folk::Folk>>,
    speaker: Option<Res<soundscape::Sound>>,
    mut editor: ResMut<Editor>,
    mut desk: ResMut<Desk>,
    mut voices: ResMut<Voices>,
    mut booth: ResMut<Booth>,
) {
    let bus = speaker.as_deref().map(soundscape::Sound::speech);
    let who = selection.0;
    let tone = folk.as_deref().and_then(|f| Tone::of(f, &voices, who));
    let (true, Some(folk), Some(tone)) = (editor.voicing(), folk.as_deref(), tone) else {
        desk.hover = None;
        if booth.speaking() {
            booth.hush(bus);
        }
        return;
    };
    let window = windows.single().ok();
    let layout = Layout::new(window);
    let point = window
        .and_then(Window::cursor_position)
        .map(|at| at - ORIGIN - Vec2::Y * panel::TOP);
    desk.hover = point.and_then(|at| layout.hit(at));
    let mut action = [
        (KeyCode::KeyR, Random),
        (KeyCode::Delete, Reset),
        (KeyCode::Enter, Speak),
    ]
    .into_iter()
    .find(|(key, _)| keys.just_pressed(*key))
    .map(|(_, target)| target);
    if mouse.is_some_and(|m| m.just_pressed(MouseButton::Left)) {
        action = desk.hover;
        desk.field = match action {
            Some(Words) => Some(Field::Words),
            Some(Seed) => Some(Field::Seed),
            _ => None,
        };
        if action == Some(Seed) {
            desk.digits.clear();
        }
    }
    let real = real.map_or((time.elapsed(), time.delta_secs()), |r| {
        (r.elapsed(), r.delta_secs())
    });
    let id = direct::actor(who);
    let give = |n: u32| Some(n % SEEDS).filter(|n| *n != tone.born);
    let mut next = voices.given(&id);
    match action {
        Some(Less) => next = give(tone.seed + SEEDS - 1),
        Some(More) => next = give(tone.seed + 1),
        Some(Random) => {
            desk.draws += 1;
            let n = hash_str(&format!("voice {} {}", real.0.as_nanos(), desk.draws));
            next = give((n % u64::from(SEEDS)) as u32);
        }
        Some(Reset) => next = None,
        Some(Before) => editor.step(-1),
        Some(After) => editor.step(1),
        _ => {}
    }
    if desk.field == Some(Field::Seed)
        && let Ok(n) = desk.digits.parse()
    {
        next = give(n);
    }
    let mut again = std::mem::take(&mut desk.sent);
    if next != voices.given(&id) {
        voices.put(&id, next);
        // Digits are heard once they are all there.
        again |= desk.field != Some(Field::Seed);
    }
    if let Some(Target::Engine(i)) = action {
        booth.engine = Engine::ALL[i];
        again = true;
    }
    again |= matches!(action, Some(Before | After | Speak));
    if action == Some(Stop) {
        booth.hush(bus);
    } else if again && let Some(tone) = Tone::of(folk, &voices, who) {
        booth.say(&desk.words, editor.cue(), &tone);
    }
    booth.goes(bus, real.1);
}

#[derive(Component, Clone, Copy)]
pub enum Element {
    Root,
    Box(Target),
    Label(Target),
    Mood,
    Text,
    Name(usize),
    Track(usize),
    Bar(usize),
}

pub fn spawn_sound(mut commands: Commands) {
    let root = commands
        .spawn((
            Element::Root,
            Node {
                display: Display::None,
                ..place(ORIGIN.x, ORIGIN.y + panel::TOP, WIDTH + 2. * X, 10.)
            },
            ZIndex(9),
        ))
        .id();
    let mut block = |kind, color| {
        commands.spawn((
            ChildOf(root),
            kind,
            place(0., 0., 0., 0.),
            BackgroundColor(color),
            BorderRadius::all(Val::Px(5.)),
        ));
    };
    for (target, _) in TARGETS {
        block(Element::Box(target), LINE);
    }
    for i in 0..TRAITS {
        block(Element::Track(i), LINE);
        block(Element::Bar(i), JADE);
    }
    let mut text = |kind, size: f32, justify, s: &str| {
        commands.spawn((
            ChildOf(root),
            kind,
            Text::new(s),
            TextFont {
                font_size: size,
                ..default()
            },
            TextLayout::new_with_justify(justify),
            TextColor(LIGHT),
            place(0., 0., 0., 0.),
            ZIndex(1),
        ));
    };
    for (target, label) in TARGETS {
        text(
            Element::Label(target),
            size(target),
            JustifyText::Center,
            label,
        );
    }
    for i in 0..TRAITS {
        text(Element::Name(i), 12., JustifyText::Left, "");
    }
    text(Element::Mood, 13., JustifyText::Center, "");
    text(Element::Text, 13., JustifyText::Left, "");
}

fn size(target: Target) -> f32 {
    match target {
        Seed => 19.,
        Less | More | Before | After => 16.,
        Speak | Stop => 14.,
        _ => 12.,
    }
}

/// All that the page shows.
#[derive(Clone, PartialEq)]
pub struct Shown {
    open: bool,
    tone: Option<Tone>,
    engine: Engine,
    words: String,
    digits: Option<String>,
    field: Option<Field>,
    hover: Option<Target>,
    cue: Option<Cue>,
    speaking: bool,
    mute: bool,
    layout: Layout,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub fn draw_sound(
    editor: Res<Editor>,
    desk: Res<Desk>,
    booth: Res<Booth>,
    voices: Res<Voices>,
    selection: Res<ResidentSelection>,
    folk: Option<Res<folk::Folk>>,
    windows: Query<&Window>,
    mut elements: Query<(
        &Element,
        &mut Node,
        Option<&mut Text>,
        Option<&mut TextColor>,
        Option<&mut BackgroundColor>,
    )>,
    mut last: Local<Option<Shown>>,
) {
    let state = Shown {
        open: editor.voicing(),
        tone: folk.and_then(|f| Tone::of(&f, &voices, selection.0)),
        engine: booth.engine,
        words: desk.words.clone(),
        digits: (desk.field == Some(Field::Seed)).then(|| desk.digits.clone()),
        field: desk.field,
        hover: desk.hover,
        cue: editor.cue(),
        speaking: booth.speaking(),
        mute: booth.mute(),
        layout: Layout::new(windows.single().ok()),
    };
    if last.as_ref() == Some(&state) {
        return;
    }
    let layout = state.layout;
    let set = |node: &mut Node, r: Rect| {
        node.left = Val::Px(r.min.x);
        node.top = Val::Px(r.min.y);
        node.width = Val::Px(r.width());
        node.height = Val::Px(r.height());
    };
    let changed = state.tone.is_some_and(|t| t.seed != t.born);
    for (&kind, mut node, text, fg, bg) in &mut elements {
        if let Element::Root = kind {
            node.display = if state.open {
                Display::Flex
            } else {
                Display::None
            };
            node.height = Val::Px(layout.height());
            continue;
        }
        let Some(tone) = state.tone.filter(|_| state.open) else {
            continue;
        };
        let (mut words, mut ink, mut fill) = (None, LIGHT, LINE);
        match kind {
            Element::Root => {}
            Element::Box(target) => {
                set(&mut node, layout.rect(target));
                fill = match target {
                    Target::Engine(i) if Engine::ALL[i] == state.engine => GOLD,
                    Seed | Words => WELL,
                    Speak if state.hover == Some(Speak) => LIGHT,
                    Speak => JADE,
                    _ if state.hover == Some(target) => HOVER,
                    _ => LINE,
                };
            }
            Element::Label(target) => {
                let (r, h) = (layout.rect(target), 1.2 * size(target));
                let top = r.min.y + 0.5 * (r.height() - h);
                set(&mut node, Rect::new(r.min.x, top, r.max.x, top + h));
                match target {
                    Seed => {
                        words = Some(match &state.digits {
                            Some(digits) => format!("{digits}_"),
                            None => format!("{:06}", tone.seed),
                        });
                        ink = if changed { GOLD } else { LIGHT };
                    }
                    Speak => ink = INK,
                    Reset if !changed => ink = MUTED,
                    Stop if !state.speaking => ink = MUTED,
                    Target::Engine(i) if Engine::ALL[i] == state.engine => ink = INK,
                    _ => {}
                }
            }
            Element::Mood => {
                let (a, b) = (layout.rect(Before), layout.rect(After));
                set(
                    &mut node,
                    Rect::new(a.max.x, a.min.y + 4., b.min.x, a.max.y),
                );
                words = Some(match state.cue {
                    _ if state.mute => "No sound device".to_owned(),
                    Some(cue) => format!("Feeling: {cue:?}"),
                    None => "Feeling: Neutral".to_owned(),
                });
            }
            Element::Text => {
                let r = layout.rect(Words);
                set(&mut node, Rect::from_corners(r.min + 7., r.max - 7.));
                let typing = state.field == Some(Field::Words);
                words = Some(if typing {
                    format!("{}_", state.words)
                } else if state.words.is_empty() {
                    "Click here and type".to_owned()
                } else {
                    state.words.clone()
                });
                ink = if typing { GOLD } else { LIGHT };
            }
            Element::Name(i) | Element::Track(i) | Element::Bar(i) => {
                node.display = if layout.traits {
                    Display::Flex
                } else {
                    Display::None
                };
                let (name, share) = tone.traits(state.engine)[i];
                let y = 40. + i as f32 * TRAIT;
                match kind {
                    Element::Name(_) => {
                        set(&mut node, Rect::new(X, y, X + 116., y + 15.));
                        ink = MUTED;
                        words = Some(if i == 0 {
                            format!("{name}  {:.0} Hz", tone.hertz(state.engine))
                        } else {
                            name.to_owned()
                        });
                    }
                    Element::Track(_) => {
                        set(&mut node, Rect::new(X + 120., y + 6., X + WIDTH, y + 10.));
                    }
                    _ => {
                        let end = X + 120. + (WIDTH - 120.) * share;
                        set(&mut node, Rect::new(X + 120., y + 6., end, y + 10.));
                        fill = JADE;
                    }
                }
            }
        }
        if let (Some(mut text), Some(words)) = (text, words) {
            text.0 = words;
        }
        if let Some(mut fg) = fg {
            fg.0 = ink;
        }
        // Text has a background as well, which stays clear.
        if let Some(mut bg) =
            bg.filter(|_| matches!(kind, Element::Box(_) | Element::Track(_) | Element::Bar(_)))
        {
            bg.0 = fill;
        }
    }
    *last = Some(state);
}

/// Shows the page: a voice somebody was born with, one that is typed and
/// speaks, and a small window. Screenshots go under the build directory.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub fn capture_voice(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut selection: ResMut<ResidentSelection>,
    mut editor: ResMut<Editor>,
    mut desk: ResMut<Desk>,
    mut voices: ResMut<Voices>,
    mut booth: ResMut<Booth>,
    mut windows: Query<&mut Window>,
    mut exit: EventWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    use chronicles_mind::dialogue::perform::Cue;
    *frame += 1;
    let face = |cue| {
        1 + talk::FACES
            .iter()
            .position(|c| *c == cue)
            .unwrap_or_default()
    };
    let name = match *frame {
        90 => {
            selection.0 = 1;
            return keys.press(KeyCode::F2);
        }
        91 => return keys.release(KeyCode::F2),
        95 => {
            editor.section = PAGE;
            return;
        }
        140 => "1-born",
        141 => {
            voices.put(&direct::actor(1), Some(482_913));
            booth.engine = Engine::chosen();
            editor.wear(face(Cue::Smile));
            desk.words = "Wah, benarkah? Aku senang sekali mendengarnya!".into();
            desk.sent = true;
            return;
        }
        n if (150..=220).contains(&n) && n % 10 == 0 => {
            ["2a", "2b", "2c", "2d", "2e", "2f", "2g", "2h"][(n as usize - 150) / 10]
        }
        400 => {
            desk.field = Some(Field::Words);
            if let Ok(mut window) = windows.single_mut() {
                window.resolution.set(960., 540.);
            }
            return;
        }
        440 => "5-small-window",
        460 => {
            exit.write(AppExit::Success);
            return;
        }
        _ => return,
    };
    let _ = std::fs::create_dir_all("target/voice-panel");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("target/voice-panel/{name}.png")));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{direct_app, keys};
    use bevy::input::{ButtonState, mouse::AccumulatedMouseScroll};

    fn studio() -> App {
        let mut app = direct_app();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseScroll>()
            .add_systems(Startup, (spawn, spawn_sound));
        let folk = folk::Folk::new(&app.world().resource::<SimulationSession>().0);
        app.insert_resource(folk);
        let mut window = Window::default();
        window.resolution.set(1280., 720.);
        app.world_mut().spawn(window);
        keys(&mut app, &[KeyCode::F2], 16);
        keys(&mut app, &[KeyCode::PageUp], 16);
        assert!(app.world().resource::<Editor>().voicing());
        app
    }

    fn click(app: &mut App, target: Target) {
        let world = app.world_mut();
        let mut windows = world.query::<&mut Window>();
        let mut window = windows.single_mut(world).unwrap();
        let layout = Layout::new(Some(&window));
        let at = ORIGIN + Vec2::Y * panel::TOP + layout.rect(target).center();
        window.set_cursor_position(Some(at));
        world
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        keys(app, &[], 16);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
    }

    fn press(app: &mut App, logical_key: Key, text: Option<&str>) {
        app.world_mut().send_event(KeyboardInput {
            key_code: KeyCode::KeyE,
            logical_key,
            state: ButtonState::Pressed,
            text: text.map(Into::into),
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        keys(app, &[KeyCode::KeyE], 16);
    }

    fn write(app: &mut App, line: &str) {
        for c in line.chars() {
            let s = c.to_string();
            let key = if c == ' ' {
                Key::Space
            } else {
                Key::Character(s.as_str().into())
            };
            press(app, key, Some(&s));
        }
    }

    fn tone(app: &App) -> Tone {
        let w = app.world();
        Tone::of(
            w.resource(),
            w.resource(),
            w.resource::<ResidentSelection>().0,
        )
        .unwrap()
    }

    #[test]
    fn what_is_typed_is_said_and_no_letter_does_anything_else() {
        let mut app = studio();
        click(&mut app, Words);
        for _ in 0..60 {
            press(&mut app, Key::Backspace, None);
        }
        write(&mut app, "Halo, apa kabar?");
        assert_eq!(app.world().resource::<Desk>().words, "Halo, apa kabar?");
        // E is the key for the next face.
        assert_eq!(app.world().resource::<Editor>().cue(), None);
        assert!(!app.world().resource::<Booth>().speaking());
        press(&mut app, Key::Enter, None);
        assert!(app.world().resource::<Booth>().speaking());
        click(&mut app, Stop);
        assert!(!app.world().resource::<Booth>().speaking());
        click(&mut app, Speak);
        assert!(app.world().resource::<Booth>().speaking());
        // Leaving the studio ends it.
        keys(&mut app, &[KeyCode::F2], 16);
        assert!(!app.world().resource::<Booth>().speaking());
    }

    #[test]
    fn a_voice_is_drawn_typed_stepped_and_given_back() {
        let mut app = studio();
        let born = tone(&app);
        assert_eq!(born.seed, born.born);
        click(&mut app, Random);
        let drawn = tone(&app);
        assert_ne!(drawn.seed, born.seed);
        for engine in Engine::ALL {
            assert_ne!(drawn.traits(engine), born.traits(engine));
        }
        assert!(
            app.world().resource::<Booth>().speaking(),
            "a new voice is heard at once"
        );
        click(&mut app, Seed);
        write(&mut app, "123456");
        press(&mut app, Key::Enter, None);
        let typed = tone(&app);
        assert_eq!(typed.seed, 123_456);
        click(&mut app, More);
        assert_eq!(tone(&app).seed, 123_457);
        click(&mut app, Less);
        assert_eq!(tone(&app), typed);
        // A man stays a man and a woman a woman, whatever the seed.
        let low = |t: &Tone| t.hertz(Engine::Tube) < 175.;
        assert_eq!(low(&typed), low(&born));
        click(&mut app, Reset);
        assert_eq!(tone(&app), born);
        assert!(app.world().resource::<Voices>().is_empty());
    }

    #[test]
    fn everything_stands_apart_on_the_page_in_any_window() {
        for h in [540., 720., 1080.] {
            let mut window = Window::default();
            window.resolution.set(1280., h);
            let layout = Layout::new(Some(&window));
            for (i, (a, _)) in TARGETS.iter().enumerate() {
                let r = layout.rect(*a);
                assert!(r.min.x >= X && r.max.x <= X + WIDTH && r.max.y <= layout.height());
                for (b, _) in &TARGETS[i + 1..] {
                    assert!(r.intersect(layout.rect(*b)).is_empty(), "{a:?} {b:?}");
                }
            }
            assert!(
                ORIGIN.y + panel::TOP + layout.height() + panel::FOOT <= h,
                "{h}"
            );
        }
    }
}
