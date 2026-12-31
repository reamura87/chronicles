//! The expression generator: every face of the selected resident beside the
//! seed it is drawn from. Another seed gives that face another form, which
//! the resident then holds in the world, in conversations and in the save.
//!
//! It stands next to the face sliders while they are open, and the resident
//! wears the face chosen in it. Whoever wears one is seen from head to foot,
//! because the same seed also decides what the body does. A button brings the
//! face alone into view, and another lets the body begin again.
use super::panel::{GOLD, INK, JADE, LIGHT, LINE, MUTED, ORIGIN, place};
use super::*;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use chronicles_mind::rand::hash_str;
use talk::{FACES, Given, SEEDS, Seeds, natural};

const W: f32 = 320.;
const X: f32 = 16.;
const TOP: f32 = 84.;
/// The faces stand in two columns: the plain face, then each expression.
const CELLS: usize = FACES.len() + 1;
const ROWS: usize = CELLS.div_ceil(2);
/// The tallest and the shortest a row of the table may be.
const PITCH: (f32, f32) = (24., 15.);
/// Everything but the table and the mix.
const REST: f32 = 236.;
/// What a seed makes of an expression, left out where the window is too short.
const MIX: f32 = 93.;
/// Two kinds of it and two habits. What the body does stands under them.
const PARTS: usize = 4;
/// How many changes can be taken back.
const PAST: usize = 200;

/// What can be clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The face alone, or the whole body.
    Near,
    Whole,
    /// The movement from its beginning.
    Replay,
    /// The plain face, then each expression.
    Face(usize),
    Less,
    Seed,
    More,
    Random,
    Back,
    Reset,
    RandomAll,
    ResetAll,
}

use Target::*;

const BUTTONS: [(Target, &str); 11] = [
    (Near, "Face"),
    (Whole, "Body"),
    (Replay, "Replay"),
    (Less, "-"),
    (Seed, ""),
    (More, "+"),
    (Random, "Random"),
    (Back, "Back"),
    (Reset, "Reset"),
    (RandomAll, "Random all"),
    (ResetAll, "Reset all"),
];

fn targets() -> impl Iterator<Item = Target> {
    (0..CELLS).map(Face).chain(BUTTONS.map(|b| b.0))
}

/// Where everything is, in logical pixels from the panel's corner. Drawing
/// and clicking both ask it, so they cannot disagree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    left: f32,
    pitch: f32,
    mix: bool,
}

impl Layout {
    pub fn new(window: Option<&Window>) -> Self {
        let (w, h) = window.map_or((1280., 720.), |w| (w.width(), w.height()));
        let room = h - ORIGIN.y - 14. - REST;
        let mix = room >= ROWS as f32 * PITCH.1 + MIX;
        let table = room - if mix { MIX } else { 0. };
        Self {
            left: (w - W - ORIGIN.x).max(0.),
            pitch: (table / ROWS as f32).clamp(PITCH.1, PITCH.0),
            mix,
        }
    }

    pub fn origin(&self) -> Vec2 {
        Vec2::new(self.left, ORIGIN.y)
    }

    /// The line under the table.
    fn under(&self) -> f32 {
        TOP + ROWS as f32 * self.pitch + 8.
    }

    /// The last row of buttons.
    fn last(&self) -> f32 {
        self.under() + 72. + if self.mix { MIX } else { 0. }
    }

    pub fn height(&self) -> f32 {
        self.last() + 72.
    }

    pub fn contains(&self, at: Vec2) -> bool {
        Rect::new(0., 0., W, self.height()).contains(at)
    }

    pub fn rect(&self, target: Target) -> Rect {
        let row = self.under() + 30.;
        let last = self.last();
        let (x, y, w, h) = match target {
            Near => (0., 55., 92., 22.),
            Whole => (98., 55., 92., 22.),
            Replay => (196., 55., 92., 22.),
            Face(i) => (
                (i / ROWS) as f32 * 146.,
                TOP + (i % ROWS) as f32 * self.pitch,
                142.,
                self.pitch - 2.,
            ),
            Less => (0., row, 32., 32.),
            Seed => (38., row, 120., 32.),
            More => (164., row, 32., 32.),
            Random => (204., row, 84., 32.),
            Back => (0., last, 45., 26.),
            Reset => (52., last, 52., 26.),
            RandomAll => (111., last, 88., 26.),
            ResetAll => (206., last, 82., 26.),
        };
        Rect::new(X + x, y, X + x + w, y + h)
    }

    pub fn hit(&self, at: Vec2) -> Option<Target> {
        targets().find(|t| self.rect(*t).contains(at))
    }
}

/// A seed being typed, digit by digit, for one face of one resident.
struct Typing {
    at: (usize, usize),
    text: String,
    before: Given,
}

/// What a change replaced: whose seeds, and the face shown then.
struct Past {
    who: usize,
    face: usize,
    given: Given,
}

#[derive(Resource, Default)]
pub struct Generator {
    typing: Option<Typing>,
    past: Vec<Past>,
    /// The face on show, and the real seconds it has been.
    shown: Option<(usize, Cue, u32)>,
    age: f32,
    /// How often one has been begun.
    begun: u32,
    hover: Option<Target>,
    wheel: f32,
    draws: u64,
}

impl Generator {
    /// Real seconds since the face on show began.
    pub fn age(&self) -> f32 {
        self.age
    }

    /// Changes whenever the body is to begin its movement anew.
    pub fn begun(&self) -> u32 {
        self.begun
    }

    fn keep(&mut self, who: usize, face: usize, given: Given) {
        if self.past.len() == PAST {
            self.past.remove(0);
        }
        self.past.push(Past { who, face, given });
    }

    /// Leave `who` with these seeds, so that it can be taken back.
    fn change(&mut self, seeds: &mut Seeds, who: usize, face: usize, given: Given) {
        let id = direct::actor(who);
        let before = seeds.given(&id);
        if before != given {
            self.keep(who, face, before);
            seeds.put(&id, given);
        }
    }

    /// The typed seed is whole: from here on it can be taken back in one go.
    fn finish(&mut self, seeds: &Seeds) {
        if let Some(t) = self.typing.take()
            && t.before != seeds.given(&direct::actor(t.at.0))
        {
            self.keep(t.at.0, t.at.1, t.before);
        }
    }

    fn back(&mut self, seeds: &mut Seeds, who: usize) -> Option<usize> {
        let at = self.past.iter().rposition(|p| p.who == who)?;
        let past = self.past.remove(at);
        seeds.put(&direct::actor(who), past.given);
        Some(past.face)
    }
}

const DIGITS: [(KeyCode, KeyCode); 10] = [
    (KeyCode::Digit0, KeyCode::Numpad0),
    (KeyCode::Digit1, KeyCode::Numpad1),
    (KeyCode::Digit2, KeyCode::Numpad2),
    (KeyCode::Digit3, KeyCode::Numpad3),
    (KeyCode::Digit4, KeyCode::Numpad4),
    (KeyCode::Digit5, KeyCode::Numpad5),
    (KeyCode::Digit6, KeyCode::Numpad6),
    (KeyCode::Digit7, KeyCode::Numpad7),
    (KeyCode::Digit8, KeyCode::Numpad8),
    (KeyCode::Digit9, KeyCode::Numpad9),
];

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub fn generate(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    scroll: Option<Res<AccumulatedMouseScroll>>,
    windows: Query<&Window>,
    (time, real): (Res<Time>, Option<Res<Time<Real>>>),
    selection: Res<ResidentSelection>,
    cast: Res<figure::Cast>,
    folk: Option<Res<folk::Folk>>,
    mut editor: ResMut<Editor>,
    mut desk: ResMut<Generator>,
    mut seeds: ResMut<Seeds>,
) {
    if !editor.open || keys.just_pressed(KeyCode::F9) {
        *desk = Generator::default();
    }
    let who = selection.0;
    let id = direct::actor(who);
    let Some(person) = cast.profiles.get(&id).map(|p| p.seed) else {
        return;
    };
    if !editor.open {
        return;
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        let last = (editor.expression + CELLS - 1) % CELLS;
        editor.wear(last);
    }
    let here = (who, editor.expression);
    if !editor.facial() || desk.typing.as_ref().is_some_and(|t| t.at != here) {
        desk.finish(&seeds);
    }
    desk.hover = None;
    let mut again = false;
    if editor.facial() {
        let window = windows.single().ok();
        let layout = Layout::new(window);
        let point = window
            .filter(|_| !editor.eye_detail())
            .and_then(Window::cursor_position)
            .map(|at| at - layout.origin());
        desk.hover = point.and_then(|at| layout.hit(at));
        let clicked = mouse.is_some_and(|m| m.just_pressed(MouseButton::Left));
        let mut action = [
            (KeyCode::KeyR, Random),
            (KeyCode::KeyZ, Back),
            (KeyCode::Delete, Reset),
            (KeyCode::KeyP, Replay),
        ]
        .into_iter()
        .find(|(key, _)| keys.just_pressed(*key))
        .map(|(_, target)| target);
        if clicked {
            action = desk.hover;
        }
        if clicked
            || action.is_some()
            || keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
        {
            desk.finish(&seeds);
        }
        // A turn of the wheel over the panel steps through the seeds.
        let mut turn = 0;
        if let (Some(wheel), true) = (scroll, point.is_some_and(|at| layout.contains(at))) {
            let unit = if wheel.unit == MouseScrollUnit::Line {
                1.
            } else {
                40.
            };
            desk.wheel += wheel.delta.y / unit;
            turn = desk.wheel.trunc() as i32;
            desk.wheel -= turn as f32;
        }
        let step = match action {
            Some(Less) => -1,
            Some(More) => 1,
            _ => turn,
        };
        let face = editor.expression;
        let mut next = seeds.clone();
        if let Some(cue) = editor.cue() {
            let now = seeds.get(&id, person, cue);
            if step != 0 {
                desk.finish(&seeds);
                let seed = (now as i32 + step).rem_euclid(SEEDS as i32);
                next.give(&id, person, cue, seed as u32);
            }
            match action {
                Some(Seed) => {
                    desk.typing = Some(Typing {
                        at: (who, face),
                        text: String::new(),
                        before: seeds.given(&id),
                    });
                }
                Some(Random) => {
                    let me = talk::persona(who, &cast, folk.as_deref(), &seeds);
                    let entropy = draw_from(&mut desk, real.as_deref(), &time);
                    next.give(&id, person, cue, talk::another(me, cue, entropy));
                }
                Some(Reset) => next.give(&id, person, cue, natural(person, cue)),
                _ => {}
            }
        }
        match action {
            Some(Face(i)) => editor.wear(i),
            Some(Near) => editor.frame(false),
            Some(Whole) => editor.frame(true),
            Some(Replay) => again = true,
            Some(Back) => {
                if let Some(face) = desk.back(&mut seeds, who) {
                    editor.wear(face);
                }
                next = seeds.clone();
            }
            Some(RandomAll) => {
                // As if born someone else, so the faces still go together.
                let other = draw_from(&mut desk, real.as_deref(), &time);
                for cue in FACES {
                    next.give(&id, person, cue, natural(other, cue));
                }
            }
            Some(ResetAll) => next.put(&id, Given::new()),
            _ => {}
        }
        desk.change(&mut seeds, who, face, next.given(&id));
        if let Some(cue) = editor.cue() {
            let at = (who, editor.expression);
            write(&keys, &mut desk, &mut seeds, at, (person, cue));
        }
    }
    // A new face, or a new seed for it, is shown from its first moment; one
    // that quiets, such as a laugh, starts over now and then.
    let shown = editor
        .cue()
        .map(|cue| (who, cue, seeds.get(&id, person, cue)));
    desk.age += real.map_or(time.delta_secs(), |r| r.delta_secs());
    let over = shown
        .and_then(|(_, cue, _)| talk::replay(cue))
        .is_some_and(|after| desk.age > after);
    if desk.shown != shown || again {
        desk.begun = desk.begun.wrapping_add(1);
    }
    if desk.shown != shown || over || again {
        desk.shown = shown;
        desk.age = 0.;
    }
}

/// Something that is never the same twice.
fn draw_from(desk: &mut Generator, real: Option<&Time<Real>>, time: &Time) -> u64 {
    desk.draws += 1;
    let since = real.map_or(time.elapsed(), |r| r.elapsed());
    hash_str(&format!("{} {}", since.as_nanos(), desk.draws))
}

/// Digits typed at any time write a new seed, which shows as it is typed.
fn write(
    keys: &ButtonInput<KeyCode>,
    desk: &mut Generator,
    seeds: &mut Seeds,
    at: (usize, usize),
    (person, cue): (u64, Cue),
) {
    let id = direct::actor(at.0);
    let fresh = |seeds: &Seeds, text: String| Typing {
        at,
        text,
        before: seeds.given(&id),
    };
    for (digit, (key, pad)) in DIGITS.into_iter().enumerate() {
        if !keys.any_just_pressed([key, pad]) {
            continue;
        }
        if desk.typing.as_ref().is_none_or(|t| t.text.len() >= 6) {
            desk.finish(seeds);
            desk.typing = Some(fresh(seeds, String::new()));
        }
        if let Some(t) = &mut desk.typing {
            t.text.push_str(&digit.to_string());
        }
    }
    if keys.just_pressed(KeyCode::Backspace) {
        let now = seeds.get(&id, person, cue);
        let t = desk
            .typing
            .get_or_insert_with(|| fresh(seeds, now.to_string()));
        t.text.pop();
    }
    if let Some(t) = &desk.typing {
        match t.text.parse() {
            Ok(seed) => seeds.give(&id, person, cue, seed),
            Err(_) => seeds.put(&id, t.before.clone()),
        }
    }
}

#[derive(Component, Clone, Copy)]
pub enum Element {
    Root,
    Title,
    Line,
    Box(Target),
    Name(Target),
    Number(usize),
    Label,
    Status,
    Kind(usize),
    Track(usize),
    Bar(usize),
    Share(usize),
    /// What the seed has the body do.
    Body,
    Footer,
}

const HOVER: Color = Color::srgb(0.26, 0.36, 0.38);
const WELL: Color = Color::srgb(0.030, 0.050, 0.060);
const DIM: Color = Color::srgb(0.34, 0.42, 0.43);
const BRIGHT: Color = Color::srgb(0.56, 0.87, 0.79);

pub fn spawn_generator(mut commands: Commands) {
    let root = commands
        .spawn((
            Element::Root,
            Node {
                display: Display::None,
                ..place(0., ORIGIN.y, W, 600.)
            },
            ZIndex(8),
            BackgroundColor(INK),
            BorderRadius::all(Val::Px(14.)),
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
    for target in targets() {
        block(Element::Box(target), INK);
    }
    block(Element::Line, LINE);
    for k in 0..PARTS {
        block(Element::Track(k), LINE);
        block(Element::Bar(k), JADE);
    }
    let mut text = |kind, size: f32, justify, color, s: &str| {
        commands.spawn((
            ChildOf(root),
            kind,
            Text::new(s),
            TextFont {
                font_size: size,
                ..default()
            },
            TextLayout::new_with_justify(justify),
            TextColor(color),
            place(0., 0., 0., 0.),
            ZIndex(1),
        ));
    };
    use JustifyText::{Center, Left, Right};
    text(Element::Title, 15., Left, LIGHT, "");
    for i in 0..CELLS {
        text(Element::Name(Face(i)), 13., Left, LIGHT, &face_name(i));
        text(Element::Number(i), 12., Right, MUTED, "");
    }
    for (target, label) in BUTTONS {
        let size = match target {
            Seed => 22.,
            Less | More => 18.,
            _ => 12.,
        };
        text(Element::Name(target), size, Center, LIGHT, label);
    }
    text(Element::Label, 14., Left, LIGHT, "");
    text(Element::Status, 12., Right, MUTED, "");
    for k in 0..PARTS {
        text(Element::Kind(k), 12., Left, MUTED, "");
        text(Element::Share(k), 12., Right, MUTED, "");
    }
    text(Element::Body, 12., Left, LIGHT, "");
    text(
        Element::Footer,
        12.,
        Left,
        MUTED,
        "E Next  Q Previous  H Body  P Replay\n0-9 Seed  R Random  Z Back  Del Reset",
    );
}

fn face_name(i: usize) -> String {
    match i.checked_sub(1) {
        Some(i) => format!("{:?}", FACES[i]),
        None => "Neutral".into(),
    }
}

fn set(node: &mut Node, r: Rect) {
    node.left = Val::Px(r.min.x);
    node.top = Val::Px(r.min.y);
    node.width = Val::Px(r.width());
    node.height = Val::Px(r.height());
}

/// A line of text of this size, set in the middle of a box.
fn within(r: Rect, size: f32) -> Rect {
    let h = size * 1.2;
    let top = r.min.y + (r.height() - h) / 2.;
    Rect::new(r.min.x, top, r.max.x, top + h)
}

fn line(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, x + w, y + h)
}

/// All that the panel shows.
#[derive(Clone, PartialEq)]
pub struct Shown {
    open: bool,
    who: usize,
    face: usize,
    whole: bool,
    given: Given,
    typed: Option<String>,
    hover: Option<Target>,
    back: bool,
    layout: Layout,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub fn draw_generator(
    editor: Res<Editor>,
    desk: Res<Generator>,
    seeds: Res<Seeds>,
    selection: Res<ResidentSelection>,
    cast: Res<figure::Cast>,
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
    let who = selection.0;
    if !cast.profiles.contains_key(&direct::actor(who)) {
        return;
    }
    let state = Shown {
        open: editor.open && editor.facial() && !editor.eye_detail(),
        who,
        face: editor.expression,
        whole: editor.full,
        given: seeds.given(&direct::actor(who)),
        typed: desk.typing.as_ref().map(|t| t.text.clone()),
        hover: desk.hover,
        back: desk.typing.is_some() || desk.past.iter().any(|p| p.who == who),
        layout: Layout::new(windows.single().ok()),
    };
    if last.as_ref() == Some(&state) {
        return;
    }
    let me = talk::persona(who, &cast, folk.as_deref(), &seeds);
    let cue = editor.cue();
    let born = cue.map(|c| natural(me.seed, c));
    let changed = cue.is_some_and(|c| state.given.contains_key(&c));
    let blend = cue.map(|c| talk::blend(me, c));
    let p = cast.profiles[&direct::actor(who)];
    let layout = state.layout;
    let under = layout.under();
    let able = |target| match target {
        Face(_) | RandomAll | Near | Whole => true,
        Replay | Less | Seed | More | Random => cue.is_some(),
        Back => state.back,
        Reset => changed,
        ResetAll => !state.given.is_empty(),
    };
    for (&kind, mut node, text, fg, bg) in &mut elements {
        if let Element::Root = kind {
            node.display = if state.open {
                Display::Flex
            } else {
                Display::None
            };
            set(&mut node, line(layout.left, ORIGIN.y, W, layout.height()));
            continue;
        }
        if !state.open {
            continue;
        }
        let write = |s: String| {
            if let Some(mut text) = text
                && text.0 != s
            {
                text.0 = s;
            }
        };
        let paint = |ink: Color| {
            if let Some(mut fg) = fg {
                fg.0 = ink;
            }
        };
        let hover = |target| state.hover == Some(target) && able(target);
        match kind {
            Element::Root => {}
            Element::Title => {
                set(&mut node, line(X, 14., W - 2. * X, 40.));
                let count = state.given.len();
                write(format!(
                    "EXPRESSION GENERATOR\n{}  /  {}",
                    roster::name(who),
                    if count == 0 {
                        "all born with".to_owned()
                    } else {
                        format!("{count} changed")
                    }
                ));
            }
            Element::Line => set(&mut node, line(X, under, W - 2. * X, 1.)),
            Element::Box(target) => {
                set(&mut node, layout.rect(target));
                let fill = match target {
                    Face(i) if i == state.face => GOLD,
                    Near if !state.whole => GOLD,
                    Whole if state.whole => GOLD,
                    Face(_) => INK,
                    Seed => WELL,
                    Random if able(target) => JADE,
                    _ => LINE,
                };
                if let Some(mut bg) = bg {
                    bg.0 = match target {
                        Random if hover(target) => BRIGHT,
                        Face(i) if i == state.face => fill,
                        Near if !state.whole => fill,
                        Whole if state.whole => fill,
                        Seed => fill,
                        _ if hover(target) => HOVER,
                        _ => fill,
                    };
                }
            }
            Element::Name(target) => {
                let r = layout.rect(target);
                match target {
                    Face(i) => {
                        set(
                            &mut node,
                            within(Rect::new(r.min.x + 8., r.min.y, r.max.x, r.max.y), 13.),
                        );
                        paint(if i == state.face { INK } else { LIGHT });
                    }
                    Seed => {
                        set(&mut node, within(r, 22.));
                        write(match (&state.typed, cue) {
                            (Some(text), _) => format!("{text}_"),
                            (None, Some(cue)) => {
                                format!("{:06}", seeds.get(&direct::actor(who), me.seed, cue))
                            }
                            (None, None) => "------".into(),
                        });
                        paint(if state.typed.is_some() || changed {
                            GOLD
                        } else if cue.is_some() {
                            LIGHT
                        } else {
                            DIM
                        });
                    }
                    _ => {
                        let size = if matches!(target, Less | More) {
                            18.
                        } else {
                            12.
                        };
                        set(&mut node, within(r, size));
                        paint(match target {
                            _ if !able(target) => DIM,
                            Random => INK,
                            Near if !state.whole => INK,
                            Whole if state.whole => INK,
                            _ => LIGHT,
                        });
                    }
                }
            }
            Element::Number(i) => {
                let r = layout.rect(Face(i));
                set(
                    &mut node,
                    within(Rect::new(r.min.x, r.min.y, r.max.x - 7., r.max.y), 12.),
                );
                if let Some(cue) = i.checked_sub(1).map(|i| FACES[i]) {
                    write(format!(
                        "{:06}",
                        seeds.get(&direct::actor(who), me.seed, cue)
                    ));
                    paint(if i == state.face {
                        INK
                    } else if state.given.contains_key(&cue) {
                        GOLD
                    } else {
                        MUTED
                    });
                }
            }
            Element::Label => {
                set(&mut node, line(X, under + 8., 110., 17.));
                write(face_name(state.face));
            }
            Element::Status => {
                set(
                    &mut node,
                    line(X + 110., under + 9., W - 2. * X - 110., 15.),
                );
                let (words, ink) = match (cue, born) {
                    (None, _) | (_, None) => ("Pick an expression".to_owned(), GOLD),
                    (Some(_), Some(born)) if changed => (format!("born with {born:06}"), MUTED),
                    _ => ("the one born with".to_owned(), MUTED),
                };
                write(words);
                paint(ink);
            }
            Element::Kind(k) | Element::Track(k) | Element::Bar(k) | Element::Share(k) => {
                let Some((name, share)) = blend.filter(|_| layout.mix).map(|b| b[k]) else {
                    node.display = Display::None;
                    continue;
                };
                node.display = Display::Flex;
                let y = under + 72. + k as f32 * 17.;
                let main = k == 0;
                match kind {
                    Element::Kind(_) => {
                        set(&mut node, line(X, y, 112., 15.));
                        write(if k < 2 {
                            name.to_owned()
                        } else {
                            format!("+ {name}")
                        });
                        paint(if main { LIGHT } else { MUTED });
                    }
                    Element::Share(_) => {
                        set(&mut node, line(W - X - 38., y, 38., 15.));
                        write(format!("{:.0}%", share * 100.));
                        paint(if main { LIGHT } else { MUTED });
                    }
                    Element::Track(_) => set(&mut node, line(X + 114., y + 6., 132., 4.)),
                    _ => {
                        set(&mut node, line(X + 114., y + 6., 132. * share, 4.));
                        if let Some(mut bg) = bg {
                            bg.0 = if main { GOLD } else { JADE };
                        }
                    }
                }
            }
            Element::Body => {
                let Some(cue) = cue.filter(|_| layout.mix) else {
                    node.display = Display::None;
                    continue;
                };
                node.display = Display::Flex;
                let y = under + 72. + PARTS as f32 * 17.;
                set(&mut node, line(X, y, W - 2. * X, 15.));
                let habit =
                    talk::habit(me, p.broad, (figure::hairdo(p), figure::stiffness(p)), cue);
                write(format!("Body: {}", habit.unwrap_or("Stands quietly")));
            }
            Element::Footer => set(&mut node, line(X, layout.last() + 34., W - 2. * X, 32.)),
        }
    }
    *last = Some(state);
}

/// Take the generator through its paces in the real window, with a fixed
/// step: the seeds Selena was born with, others drawn and typed, and a small
/// window. Screenshots go under the build directory.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(crate) fn capture_generator(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut selection: ResMut<ResidentSelection>,
    mut editor: ResMut<Editor>,
    mut windows: Query<&mut Window>,
    mut exit: EventWriter<AppExit>,
    mut held: Local<Option<KeyCode>>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    *frame += 1;
    if let Some(key) = held.take() {
        keys.release(key);
    }
    let of = |cue| 1 + FACES.iter().position(|c| *c == cue).unwrap_or_default();
    let key = match *frame {
        2 => Some(KeyCode::KeyN), // without the sounds of nature
        90 => {
            selection.0 = 1;
            Some(KeyCode::F2)
        }
        126 | 158 | 246 | 293 => Some(KeyCode::KeyR),
        190 => Some(KeyCode::Digit4),
        192 => Some(KeyCode::Digit2),
        _ => None,
    };
    if let Some(key) = key {
        keys.press(key);
        *held = Some(key);
    }
    let name = match *frame {
        95 => {
            editor.wear(of(Cue::Smile));
            return;
        }
        216 => {
            editor.wear(of(Cue::Angry));
            return;
        }
        276 => {
            editor.wear(of(Cue::Laugh));
            return;
        }
        312 => {
            if let Ok(mut window) = windows.single_mut() {
                window.resolution.set(960., 540.);
            }
            editor.wear(of(Cue::Sad));
            return;
        }
        350 => {
            exit.write(AppExit::Success);
            return;
        }
        125 => "1-smile-born",
        157 => "2-smile-random",
        189 => "3-smile-random",
        215 => "4-smile-typed",
        245 => "5-angry-born",
        275 => "6-angry-random",
        292 => "7-laugh-born",
        309 => "8-laugh-random",
        340 => "9-small-window",
        _ => return,
    };
    let _ = std::fs::create_dir_all("target/generator-preview");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("target/generator-preview/{name}.png")));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{direct_app, keys};

    fn window(w: f32, h: f32) -> Window {
        let mut window = Window::default();
        window.resolution.set(w, h);
        window
    }

    #[test]
    fn everything_fits_the_window_and_every_button_answers_for_itself() {
        for (w, h) in [
            (1280., 720.),
            (960., 540.),
            (1024., 600.),
            (1366., 768.),
            (1920., 1080.),
            (3440., 1440.),
        ] {
            let layout = Layout::new(Some(&window(w, h)));
            assert!(layout.origin().x + W <= w);
            assert!(layout.origin().y + layout.height() <= h, "{w}x{h}");
            assert_eq!(layout.mix, h >= 600., "{w}x{h}");
            for target in targets() {
                let r = layout.rect(target);
                assert!(r.min.min_element() >= 0. && r.max.x <= W - X + 0.1);
                assert!(r.max.y <= layout.last() + 26.1);
                assert_eq!(layout.hit(r.center()), Some(target));
                for other in targets().filter(|t| *t != target) {
                    assert!(
                        r.intersect(layout.rect(other)).is_empty(),
                        "{target:?} {other:?}"
                    );
                }
            }
            assert_eq!(layout.hit(Vec2::new(-4., 80.)), None);
        }
        assert_eq!(
            targets().count(),
            1 + FACES.len() + BUTTONS.len(),
            "every face has a cell"
        );
    }

    /// The studio opened on Arthur, with a window and a mouse.
    fn studio() -> App {
        let mut app = direct_app();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseScroll>()
            .add_systems(Startup, (spawn, spawn_generator));
        app.world_mut().spawn(window(1280., 720.));
        keys(&mut app, &[KeyCode::F2], 16);
        app
    }

    fn click(app: &mut App, target: Target) {
        let world = app.world_mut();
        let mut windows = world.query::<&mut Window>();
        let mut window = windows.single_mut(world).unwrap();
        let layout = Layout::new(Some(&window));
        let at = layout.origin() + layout.rect(target).center();
        window.set_cursor_position(Some(at));
        world
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        keys(app, &[], 16);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
    }

    fn face_of(cue: Cue) -> Target {
        Face(1 + FACES.iter().position(|c| *c == cue).unwrap())
    }

    fn seed(app: &App, who: usize, cue: Cue) -> u32 {
        let id = direct::actor(who);
        let person = app.world().resource::<figure::Cast>().profiles[&id].seed;
        app.world().resource::<Seeds>().get(&id, person, cue)
    }

    fn born_with(app: &App, who: usize, cue: Cue) -> u32 {
        let id = direct::actor(who);
        natural(
            app.world().resource::<figure::Cast>().profiles[&id].seed,
            cue,
        )
    }

    fn mood(app: &mut App, who: usize) -> figure::face::Expression {
        let world = app.world_mut();
        world
            .query::<(&ResidentVisual, &figure::Pose)>()
            .iter(world)
            .find(|(r, _)| r.0 == direct::actor(who))
            .unwrap()
            .1
            .direction
            .mood
    }

    #[test]
    fn a_seed_is_typed_stepped_drawn_and_taken_back() {
        use KeyCode::*;
        let mut app = studio();
        let speed = app.world().resource::<SimulationSpeed>().0;
        let born = born_with(&app, 0, Cue::Smile);
        // Nothing to change before an expression is chosen.
        keys(&mut app, &[Digit4], 16);
        keys(&mut app, &[KeyR], 16);
        assert!(app.world().resource::<Seeds>().is_empty());

        click(&mut app, face_of(Cue::Smile));
        assert_eq!(app.world().resource::<Editor>().cue(), Some(Cue::Smile));
        assert_eq!(seed(&app, 0, Cue::Smile), born);
        let first = mood(&mut app, 0);
        for (key, want) in [
            (Digit4, 4),
            (Numpad8, 48),
            (Digit2, 482),
            (Backspace, 48),
            (Digit0, 480),
            (Digit0, 4800),
            (Digit0, 48_000),
            (Digit1, 480_001),
            // A seventh digit begins another seed.
            (Digit7, 7),
        ] {
            keys(&mut app, &[key], 16);
            assert_eq!(seed(&app, 0, Cue::Smile), want);
        }
        assert_eq!(app.world().resource::<SimulationSpeed>().0, speed);
        assert_ne!(mood(&mut app, 0), first);
        // Everything typed is taken back seed by seed, not digit by digit.
        keys(&mut app, &[KeyZ], 16);
        assert_eq!(seed(&app, 0, Cue::Smile), 480_001);
        keys(&mut app, &[KeyZ], 16);
        assert_eq!(seed(&app, 0, Cue::Smile), born);
        // Erasing every digit leaves the seed as it was.
        keys(&mut app, &[Digit5], 16);
        keys(&mut app, &[Backspace], 16);
        assert_eq!(seed(&app, 0, Cue::Smile), born);

        keys(&mut app, &[Enter], 16);
        keys(&mut app, &[Digit0], 16);
        click(&mut app, Less);
        assert_eq!(seed(&app, 0, Cue::Smile), SEEDS - 1);
        click(&mut app, More);
        assert_eq!(seed(&app, 0, Cue::Smile), 0);
        app.world_mut()
            .resource_mut::<AccumulatedMouseScroll>()
            .delta
            .y = 3.;
        keys(&mut app, &[], 16);
        app.world_mut()
            .resource_mut::<AccumulatedMouseScroll>()
            .delta
            .y = 0.;
        assert_eq!(seed(&app, 0, Cue::Smile), 3);

        let mut drawn = vec![seed(&app, 0, Cue::Smile)];
        for i in 0..6 {
            if i % 2 == 0 {
                keys(&mut app, &[KeyR], 16);
            } else {
                click(&mut app, Random);
            }
            let next = seed(&app, 0, Cue::Smile);
            assert!(next < SEEDS && !drawn.contains(&next));
            drawn.push(next);
        }
        keys(&mut app, &[KeyZ], 16);
        assert_eq!(seed(&app, 0, Cue::Smile), drawn[5]);
        keys(&mut app, &[Delete], 16);
        assert_eq!(seed(&app, 0, Cue::Smile), born);
        assert!(app.world().resource::<Seeds>().is_empty());
        click(&mut app, Back);
        assert_eq!(seed(&app, 0, Cue::Smile), drawn[5]);
        // Only the smile was ever touched, and no slider.
        for cue in FACES.into_iter().filter(|c| *c != Cue::Smile) {
            assert_eq!(seed(&app, 0, cue), born_with(&app, 0, cue));
        }
        assert!(app.world().resource::<Edits>().0.is_empty());
    }

    /// What somebody's body has begun, and what it is.
    fn act(app: &mut App, who: usize) -> Option<(u32, chronicles_motion::act::Act)> {
        let world = app.world_mut();
        let mut poses = world.query::<(&ResidentVisual, &figure::Pose)>();
        let (_, pose) = poses
            .iter(world)
            .find(|(r, _)| r.0 == direct::actor(who))
            .unwrap();
        pose.direction.act.map(|d| (d.turn, d.act))
    }

    #[test]
    fn an_expression_brings_the_body_and_another_seed_moves_it_at_once() {
        use KeyCode::*;
        let mut app = studio();
        let full = |app: &App| app.world().resource::<viewpoint::View>().full_length();
        assert!(!full(&app));
        click(&mut app, face_of(Cue::Laugh));
        keys(&mut app, &[], 16);
        assert!(full(&app), "a feeling is seen in the whole body");
        let mut turn = act(&mut app, 0).expect("the seed moves the body").0;
        let mut kinds = std::collections::BTreeSet::new();
        for i in 0..12 {
            // A drawn seed, the same one again by its key, and by its button.
            match i % 3 {
                0 => keys(&mut app, &[KeyR], 16),
                1 => keys(&mut app, &[KeyP], 16),
                _ => click(&mut app, Replay),
            }
            keys(&mut app, &[], 16);
            let (now, kind) = act(&mut app, 0).unwrap();
            assert!(now > turn, "it begins anew at once");
            turn = now;
            kinds.insert(format!("{kind:?}"));
        }
        assert!(kinds.len() > 1, "{kinds:?}");
        // The face alone, for every expression, until the body is asked for.
        click(&mut app, Near);
        click(&mut app, face_of(Cue::Shy));
        assert!(!full(&app));
        keys(&mut app, &[PageDown], 16);
        keys(&mut app, &[PageUp], 16);
        assert!(!full(&app));
        click(&mut app, Whole);
        assert!(full(&app));
        click(&mut app, Face(0));
        assert!(!full(&app), "the plain face is shaped from close by");
        click(&mut app, face_of(Cue::Angry));
        assert!(full(&app));
    }

    #[test]
    fn a_seed_belongs_to_one_resident_and_one_face() {
        use KeyCode::*;
        let mut app = studio();
        click(&mut app, face_of(Cue::Angry));
        let before = [0, 1, 2].map(|who| mood(&mut app, who));
        assert!(before[0] != before[1] && before[1] != before[2]);
        keys(&mut app, &[Tab], 0);
        for key in [Digit1, Digit2, Digit3] {
            keys(&mut app, &[key], 0);
        }
        // Everyone shows the chosen face; only Selena's has changed.
        assert_eq!(mood(&mut app, 0), before[0]);
        assert_ne!(mood(&mut app, 1), before[1]);
        assert_eq!(mood(&mut app, 2), before[2]);
        click(&mut app, face_of(Cue::Sad));
        let sad = mood(&mut app, 1);
        keys(&mut app, &[KeyQ], 0);
        keys(&mut app, &[KeyE], 0);
        assert_eq!(app.world().resource::<Editor>().cue(), Some(Cue::Sad));

        // All at once, and back again.
        click(&mut app, RandomAll);
        let changed = |app: &App, who| {
            FACES
                .into_iter()
                .filter(|c| seed(app, who, *c) != born_with(app, who, *c))
                .count()
        };
        assert!(changed(&app, 1) > 24);
        assert_eq!((changed(&app, 0), changed(&app, 2)), (0, 0));
        assert_ne!(mood(&mut app, 1), sad);
        keys(&mut app, &[KeyZ], 0);
        assert_eq!(changed(&app, 1), 1);
        assert_eq!(seed(&app, 1, Cue::Angry), 123);
        click(&mut app, ResetAll);
        assert!(app.world().resource::<Seeds>().is_empty());
        // The same seed gives the same face to anyone.
        for _ in 0..2 {
            keys(&mut app, &[Tab], 0);
            for key in [Digit7, Digit7] {
                keys(&mut app, &[key], 0);
            }
        }
        keys(&mut app, &[], 0);
        assert_eq!(mood(&mut app, 2), mood(&mut app, 0));
        assert_ne!(mood(&mut app, 1), mood(&mut app, 0));
    }

    #[test]
    fn hidden_with_the_other_sections_it_takes_no_keys() {
        use KeyCode::*;
        let mut app = studio();
        click(&mut app, face_of(Cue::Love));
        // It stays on all the pages of the face, and the hair comes next.
        for _ in 0..6 {
            assert!(app.world().resource::<Editor>().facial());
            keys(&mut app, &[PageDown], 16);
        }
        assert!(!app.world().resource::<Editor>().facial());
        for key in [Digit5, KeyR, Delete, KeyZ] {
            keys(&mut app, &[key], 16);
        }
        assert!(app.world().resource::<Seeds>().is_empty());
        let shown = |app: &mut App| {
            let world = app.world_mut();
            world
                .query::<(&Element, &Node)>()
                .iter(world)
                .find(|(e, _)| matches!(e, Element::Root))
                .unwrap()
                .1
                .display
        };
        assert_eq!(shown(&mut app), Display::None);
        // The chosen face stays on while the hair or the body is shaped.
        assert_eq!(app.world().resource::<Editor>().cue(), Some(Cue::Love));
        keys(&mut app, &[PageUp], 16);
        assert_eq!(shown(&mut app), Display::Flex);
        keys(&mut app, &[F2], 16);
        assert_eq!(shown(&mut app), Display::None);
        assert_eq!(mood(&mut app, 0), figure::face::Expression::default());
    }

    #[test]
    fn the_panel_shows_every_seed_and_marks_the_changed_ones() {
        use KeyCode::*;
        let mut app = studio();
        click(&mut app, face_of(Cue::Smile));
        let texts = |app: &mut App| {
            let world = app.world_mut();
            world
                .query::<(&Element, &Text)>()
                .iter(world)
                .map(|(e, t)| (*e, t.0.clone()))
                .collect::<Vec<_>>()
        };
        let find = |all: &[(Element, String)], f: fn(&Element) -> bool| {
            all.iter().find(|(e, _)| f(e)).unwrap().1.clone()
        };
        let all = texts(&mut app);
        for (i, cue) in FACES.into_iter().enumerate() {
            let number = all
                .iter()
                .find(|(e, _)| matches!(e, Element::Number(n) if *n == i + 1))
                .unwrap();
            assert_eq!(number.1, format!("{:06}", seed(&app, 0, cue)));
        }
        let title = |e: &Element| matches!(e, Element::Title);
        let status = |e: &Element| matches!(e, Element::Status);
        let box_ = |e: &Element| matches!(e, Element::Name(Seed));
        assert!(find(&all, title).ends_with("Arthur  /  all born with"));
        keys(&mut app, &[Digit9], 16);
        let all = texts(&mut app);
        assert_eq!(find(&all, box_), "9_");
        keys(&mut app, &[Enter], 16);
        let all = texts(&mut app);
        assert_eq!(find(&all, box_), "000009");
        assert!(find(&all, title).ends_with("Arthur  /  1 changed"));
        let born = born_with(&app, 0, Cue::Smile);
        assert_eq!(find(&all, status), format!("born with {born:06}"));
        // Under it are the two kinds that seed takes, whole, and its habits.
        let shares: f32 = all
            .iter()
            .filter(|(e, _)| matches!(e, Element::Share(0 | 1)))
            .map(|(_, t)| t.trim_end_matches('%').parse::<f32>().unwrap())
            .sum();
        assert!((shares - 100.).abs() <= 1., "{shares}");
        for (e, t) in &all {
            if let Element::Kind(k) = e {
                assert_eq!(t.starts_with("+ "), *k > 1, "{t}");
                assert!(t.len() <= 15, "{t} fits before the bar");
            }
        }
    }
}
