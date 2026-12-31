//! The interface looks like what people wrote on in the age that is played:
//! chalk on a slab of slate, ink on papyrus, or a book on a wooden board.
//!
//! Nodes only say what they are for ([`Tone`], [`Ink`], [`Shows`],
//! [`Drawn`]). The
//! colours and pictures are put on here and changed when the age changes. All
//! pictures are made by code, on a thread of their own, once per age.
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use chronicles_mind::era::Age;
use inventory::ItemKind;
use paint::Piece;
pub use paint::Sign;

use super::*;

mod paint;

#[cfg(not(test))]
fn kept<R>(f: impl FnOnce(&AtomicU8) -> R) -> R {
    static AGE: AtomicU8 = AtomicU8::new(0);
    f(&AGE)
}

/// Every test has an age of its own.
#[cfg(test)]
fn kept<R>(f: impl FnOnce(&AtomicU8) -> R) -> R {
    thread_local! {
        static AGE: AtomicU8 = const { AtomicU8::new(0) };
    }
    AGE.with(f)
}

/// The age the interface is dressed for.
pub fn age() -> Age {
    Age::ALL[usize::from(kept(|a| a.load(Ordering::Relaxed))) % Age::ALL.len()]
}

/// What a node is for.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(BackgroundColor, Spring)]
pub enum Tone {
    /// Dims the world behind a sheet.
    Veil,
    /// A large sheet; `fold` is where an open book folds, in hundredths.
    Sheet {
        fold: u8,
    },
    /// A plain one behind much text, cut to its size.
    Board,
    /// A small sheet that grows with its text.
    Note,
    Button,
    /// The key that has to be pressed.
    Cap,
    /// A button that is switched on.
    Active,
    /// The one that gets things done.
    Start,
    Slot,
    /// The slot that is picked out.
    Chosen,
    /// Something to type in, without and with the cursor.
    Field,
    Focus,
    Track,
    Fill,
    /// Wear over the writing. Goes in last.
    Grain,
}

/// What a text is for.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(TextColor)]
pub enum Ink {
    Main,
    Faint,
    Accent,
    Good,
    Bad,
}

/// A picture of something that can be carried, pale if there is none of it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shows {
    pub item: ItemKind,
    pub pale: bool,
}

/// A small drawing instead of a word.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn(pub Sign, pub Ink);

/// Lets a node move. Buttons give way under the mouse, sheets are laid out
/// when they appear, and anything can be given a knock.
#[derive(Component, Clone, Copy, Debug)]
pub struct Spring {
    size: Vec2,
    speed: Vec2,
    seen: bool,
}

impl Default for Spring {
    fn default() -> Self {
        Self {
            size: Vec2::ONE,
            speed: Vec2::ZERO,
            seen: false,
        }
    }
}

impl Spring {
    /// It jumps, because something about it changed.
    pub fn knock(&mut self) {
        self.speed += Vec2::splat(4.5);
    }

    fn still(&self, want: Vec2) -> bool {
        self.size.abs_diff_eq(want, 0.001) && self.speed.abs_diff_eq(Vec2::ZERO, 0.01)
    }

    fn step(&mut self, want: Vec2, hard: f32, damp: f32, dt: f32) {
        // Short steps, so that a slow frame does not throw it off.
        let n = (dt / 0.004).ceil().max(1.);
        for _ in 0..n as usize {
            let dt = dt / n;
            self.speed += ((want - self.size) * hard - self.speed * damp) * dt;
            self.size += self.speed * dt;
        }
        if self.still(want) {
            (self.size, self.speed) = (want, Vec2::ZERO);
        }
    }
}

const fn c(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::srgba(r, g, b, a)
}

impl Ink {
    fn color(self, age: Age) -> Color {
        match (age, self) {
            (Age::Stone, Self::Main) => c(0.95, 0.94, 0.89, 1.),
            (Age::Stone, Self::Faint) => c(0.77, 0.76, 0.71, 1.),
            (Age::Stone, Self::Accent) => c(0.93, 0.62, 0.36, 1.),
            (Age::Stone, Self::Good) => c(0.70, 0.86, 0.56, 1.),
            (Age::Stone, Self::Bad) => c(1.0, 0.58, 0.47, 1.),
            (Age::Classical, Self::Main) => c(0.19, 0.11, 0.06, 1.),
            (Age::Classical, Self::Faint) => c(0.35, 0.23, 0.13, 1.),
            (Age::Classical, Self::Accent) => c(0.55, 0.13, 0.07, 1.),
            (Age::Classical, Self::Good) => c(0.17, 0.33, 0.09, 1.),
            (Age::Classical, Self::Bad) => c(0.62, 0.07, 0.03, 1.),
            (Age::Medieval, Self::Main) => c(0.12, 0.08, 0.06, 1.),
            (Age::Medieval, Self::Faint) => c(0.33, 0.24, 0.17, 1.),
            (Age::Medieval, Self::Accent) => c(0.58, 0.07, 0.07, 1.),
            (Age::Medieval, Self::Good) => c(0.12, 0.35, 0.16, 1.),
            (Age::Medieval, Self::Bad) => c(0.72, 0.08, 0.06, 1.),
        }
    }
}

/// The ground on which every ink of an age can be read.
pub fn ground() -> Color {
    Tone::Cap.look(age()).0
}

impl Tone {
    /// Ground and rim, and the piece that goes over them.
    fn look(self, age: Age) -> (Color, Color, Option<Piece>) {
        let none = Color::NONE;
        let ink = match age {
            Age::Stone => c(0.91, 0.90, 0.85, 0.55),
            _ => c(0.27, 0.16, 0.09, 0.70),
        };
        let of = |stone, papyrus, book| match age {
            Age::Stone => stone,
            Age::Classical => papyrus,
            Age::Medieval => book,
        };
        // Seen until the picture is there.
        let plain = of(
            c(0.17, 0.175, 0.185, 0.96),
            c(0.82, 0.71, 0.50, 0.97),
            c(0.89, 0.83, 0.70, 0.97),
        );
        match self {
            Self::Veil => (c(0.02, 0.02, 0.02, 0.50), none, None),
            Self::Sheet { fold } => (plain, none, Some(Piece::Sheet { fold })),
            Self::Board => (plain, none, Some(Piece::Board)),
            Self::Note => (plain, none, Some(Piece::Note)),
            Self::Button => (
                of(
                    c(0.10, 0.10, 0.11, 0.62),
                    c(0.76, 0.61, 0.37, 0.80),
                    c(0.79, 0.67, 0.47, 1.),
                ),
                none,
                Some(Piece::Button),
            ),
            Self::Cap => (
                of(
                    c(0.10, 0.10, 0.11, 0.92),
                    c(0.86, 0.73, 0.50, 1.),
                    c(0.89, 0.81, 0.64, 1.),
                ),
                ink,
                Some(Piece::Button),
            ),
            Self::Active => (
                of(
                    c(0.47, 0.25, 0.13, 0.95),
                    c(0.82, 0.47, 0.28, 0.92),
                    c(0.86, 0.60, 0.27, 1.),
                ),
                none,
                Some(Piece::Button),
            ),
            Self::Start => (
                of(
                    c(0.27, 0.35, 0.20, 0.95),
                    c(0.62, 0.65, 0.35, 0.95),
                    c(0.60, 0.70, 0.46, 1.),
                ),
                none,
                Some(Piece::Button),
            ),
            Self::Slot => (none, none, Some(Piece::Slot)),
            Self::Chosen => (
                of(
                    c(0.62, 0.32, 0.15, 0.62),
                    c(0.80, 0.42, 0.20, 0.50),
                    c(0.88, 0.62, 0.24, 0.60),
                ),
                none,
                Some(Piece::Slot),
            ),
            Self::Field | Self::Focus => (
                of(
                    c(0.07, 0.07, 0.075, 0.72),
                    c(0.95, 0.87, 0.68, 0.75),
                    c(0.98, 0.95, 0.86, 0.90),
                ),
                if self == Self::Focus {
                    Ink::Accent.color(age)
                } else {
                    ink
                },
                None,
            ),
            Self::Track => (
                of(
                    c(0.07, 0.07, 0.075, 0.85),
                    c(0.62, 0.47, 0.27, 0.60),
                    c(0.55, 0.42, 0.28, 0.55),
                ),
                ink,
                None,
            ),
            Self::Fill => (
                of(
                    c(0.86, 0.83, 0.74, 1.),
                    c(0.60, 0.19, 0.10, 1.),
                    c(0.62, 0.11, 0.10, 1.),
                ),
                none,
                None,
            ),
            Self::Grain => (none, none, Some(Piece::Grain)),
        }
    }
}

/// Which picture. A sheet belongs to the node it was cut for.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Item(u8, ItemKind),
    Note(u8),
    Button(u8),
    Slot(u8),
    Grain(u8),
    Sign(u8, Sign),
    Sheet(u8, Entity),
}

struct Order {
    key: Key,
    age: Age,
    what: What,
}

enum What {
    Item(ItemKind),
    Piece(Piece, usize, usize),
}

type Made = (Key, usize, usize, Vec<u8>);

/// Every picture that was made, and those that are being made.
#[derive(Resource, Default)]
struct Wardrobe {
    dressed: Option<Age>,
    have: HashMap<Key, Handle<Image>>,
    asked: HashSet<Key>,
    /// How big each sheet was cut.
    cut: HashMap<Key, UVec2>,
    painter: Option<(Sender<Order>, Mutex<Receiver<Made>>)>,
}

impl Wardrobe {
    fn order(&mut self, key: Key, age: Age, what: What) {
        if !self.asked.insert(key) {
            return;
        }
        if self.painter.is_none() {
            let (ask, asked) = channel::<Order>();
            let (give, made) = channel();
            let thread = std::thread::Builder::new().name("painter".into());
            // Without a painter the plain colours stay.
            let _ = thread.spawn(move || {
                for o in asked {
                    let (w, h, bytes) = match o.what {
                        What::Item(item) => {
                            (item_art::SIDE, item_art::SIDE, item_art::paint(item, o.age))
                        }
                        What::Piece(p, w, h) => (w, h, paint::piece(o.age, p, w, h)),
                    };
                    if give.send((o.key, w, h, bytes)).is_err() {
                        return;
                    }
                }
            });
            self.painter = Some((ask, Mutex::new(made)));
        }
        if let Some((ask, _)) = &self.painter {
            let _ = ask.send(Order { key, age, what });
        }
    }
}

pub struct SkinPlugin;

impl Plugin for SkinPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Wardrobe>().add_systems(
            PostUpdate,
            (choose, hang, wear, spring)
                .chain()
                .before(bevy::ui::UiSystem::Prepare),
        );
        if std::env::args().any(|a| a == "--ui-pictures") {
            app.add_systems(Update, capture);
        }
    }
}

/// While a world is being made, its age is the one that counts.
fn choose(creation: Option<Res<creation::Creation>>) {
    let age = match creation {
        Some(c) if c.open => c.era.age(),
        _ if terrain::solo() => Age::Stone,
        _ => roster::era().age(),
    };
    kept(|a| a.store(age as u8, Ordering::Relaxed));
}

/// Takes what the painter has finished.
fn hang(images: Option<ResMut<Assets<Image>>>, mut wardrobe: ResMut<Wardrobe>) {
    let Some(mut images) = images else {
        return;
    };
    let made: Vec<Made> = match &wardrobe.painter {
        // One or two a frame, so that no frame has to carry them all.
        Some((_, made)) => made
            .lock()
            .map_or_else(|_| Vec::new(), |made| made.try_iter().take(2).collect()),
        None => return,
    };
    for (key, w, h, bytes) in made {
        let size = Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        };
        let image = Image::new(
            size,
            TextureDimension::D2,
            bytes,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        let handle = images.add(image);
        wardrobe.have.insert(key, handle);
    }
}

fn sliced(rim: f32) -> NodeImageMode {
    NodeImageMode::Sliced(TextureSlicer {
        border: BorderRect::all(rim),
        center_scale_mode: SliceScaleMode::Stretch,
        sides_scale_mode: SliceScaleMode::Stretch,
        max_corner_scale: 1.,
    })
}

/// Everything about one node that is told by what it is for.
type Clothes<'a> = (
    Entity,
    Ref<'a, Tone>,
    &'a mut BackgroundColor,
    Option<&'a mut BorderColor>,
    Option<&'a ComputedNode>,
    Option<&'a mut ImageNode>,
);

#[allow(clippy::type_complexity)] // Bevy system parameters
fn wear(
    images: Option<Res<Assets<Image>>>,
    mut wardrobe: ResMut<Wardrobe>,
    mut commands: Commands,
    mut tones: Query<Clothes>,
    mut texts: Query<(Ref<Ink>, &mut TextColor)>,
    mut shown: Query<
        (
            Entity,
            Option<&Shows>,
            Option<&Drawn>,
            Option<&mut ImageNode>,
        ),
        (Without<Tone>, Or<(With<Shows>, With<Drawn>)>),
    >,
) {
    let age = age();
    let a = age as u8;
    let anew = wardrobe.dressed != Some(age);
    wardrobe.dressed = Some(age);
    for (ink, mut color) in &mut texts {
        // Others may have painted over it.
        if anew || ink.is_changed() || color.is_changed() {
            color.set_if_neq(TextColor(ink.color(age)));
        }
    }
    let paints = images.is_some();
    for (entity, tone, mut ground, rim, node, image) in &mut tones {
        let (under, line, piece) = tone.look(age);
        if anew || tone.is_changed() {
            ground.set_if_neq(BackgroundColor(under));
            if let Some(mut rim) = rim {
                rim.set_if_neq(BorderColor(line));
            }
        }
        let Some(piece) = piece.filter(|_| paints) else {
            if anew || tone.is_changed() {
                commands.entity(entity).remove::<ImageNode>();
            }
            continue;
        };
        let (key, w, h, mode) = match piece {
            Piece::Sheet { .. } | Piece::Board => {
                let Some(size) = node.map(|n| n.size() * n.inverse_scale_factor()) else {
                    continue;
                };
                if size.min_element() < 60. {
                    continue;
                }
                let size = size.min(Vec2::splat(1600.)).as_uvec2();
                let key = Key::Sheet(a, entity);
                // Cut again only if it would have to be stretched a lot.
                if let Some(had) = wardrobe.cut.get(&key)
                    && had.as_ivec2().distance_squared(size.as_ivec2()) > 40 * 40
                    && wardrobe.have.contains_key(&key)
                {
                    wardrobe.asked.remove(&key);
                    wardrobe.have.remove(&key);
                }
                if !wardrobe.asked.contains(&key) {
                    wardrobe.cut.insert(key, size);
                }
                (
                    key,
                    size.x as usize,
                    size.y as usize,
                    NodeImageMode::Stretch,
                )
            }
            Piece::Note => (
                Key::Note(a),
                paint::NOTE.0,
                paint::NOTE.1,
                sliced(paint::NOTE.2),
            ),
            Piece::Button => (
                Key::Button(a),
                paint::BUTTON.0,
                paint::BUTTON.1,
                sliced(paint::BUTTON.2),
            ),
            Piece::Slot => (
                Key::Slot(a),
                paint::SLOT,
                paint::SLOT,
                NodeImageMode::Stretch,
            ),
            // Drawings have a component of their own.
            Piece::Sign(_) => continue,
            Piece::Grain => (
                Key::Grain(a),
                paint::GRAIN,
                paint::GRAIN,
                NodeImageMode::Tiled {
                    tile_x: true,
                    tile_y: true,
                    stretch_value: 1.,
                },
            ),
        };
        wardrobe.order(key, age, What::Piece(piece, w, h));
        let Some(handle) = wardrobe.have.get(&key) else {
            continue;
        };
        // The sheet has its own torn edge, so nothing may show beyond it.
        if matches!(piece, Piece::Sheet { .. } | Piece::Board | Piece::Note) {
            ground.set_if_neq(BackgroundColor(Color::NONE));
        }
        match image {
            Some(mut image) => {
                if image.image != *handle {
                    image.image = handle.clone();
                    image.image_mode = mode;
                }
            }
            None => {
                commands
                    .entity(entity)
                    .insert(ImageNode::new(handle.clone()).with_mode(mode));
            }
        }
    }
    if !paints {
        return;
    }
    for (entity, shows, drawn, image) in &mut shown {
        let (key, what, tint) = match (shows, drawn) {
            (Some(s), _) => {
                let tint = if s.pale {
                    Color::srgba(0.62, 0.62, 0.62, 0.34)
                } else {
                    Color::WHITE
                };
                (Key::Item(a, s.item), What::Item(s.item), tint)
            }
            (None, Some(Drawn(sign, ink))) => {
                let piece = Piece::Sign(*sign);
                (
                    Key::Sign(a, *sign),
                    What::Piece(piece, paint::SIGN, paint::SIGN),
                    ink.color(age),
                )
            }
            _ => continue,
        };
        wardrobe.order(key, age, what);
        let Some(handle) = wardrobe.have.get(&key) else {
            // Still being painted: nothing is better than the thing before it.
            if let Some(mut image) = image
                && image.color != Color::NONE
            {
                image.color = Color::NONE;
            }
            continue;
        };
        match image {
            Some(mut image) => {
                if image.image != *handle {
                    image.image = handle.clone();
                }
                if image.color != tint {
                    image.color = tint;
                }
            }
            None => {
                commands.entity(entity).insert(
                    ImageNode::new(handle.clone())
                        .with_color(tint)
                        .with_mode(NodeImageMode::Stretch),
                );
            }
        }
    }
}

/// Moves everything that has a [`Spring`] and is not at rest.
#[allow(clippy::type_complexity)] // Bevy system parameters
fn spring(
    time: Res<Time>,
    mut all: Query<(
        &Tone,
        &mut Spring,
        &mut Transform,
        Option<&Interaction>,
        Option<&InheritedVisibility>,
    )>,
) {
    let dt = time.delta_secs().min(0.05);
    let age = age();
    for (tone, mut spring, mut place, touch, seen) in &mut all {
        let seen = seen.is_none_or(|v| v.get());
        let sheet = matches!(tone, Tone::Sheet { .. });
        if seen != spring.seen {
            spring.seen = seen;
            if seen && sheet {
                // Stone is set down, papyrus unrolls, and a book falls open.
                (spring.size, spring.speed) = match age {
                    Age::Stone => (Vec2::splat(1.22), Vec2::ZERO),
                    Age::Classical => (Vec2::new(1., 0.05), Vec2::ZERO),
                    Age::Medieval => (Vec2::new(0.05, 1.), Vec2::ZERO),
                };
            }
        }
        if !seen {
            continue;
        }
        let want = Vec2::splat(match (tone, touch) {
            (Tone::Track | Tone::Field | Tone::Focus, _) => 1.,
            (_, Some(Interaction::Hovered)) => 1.06,
            (_, Some(Interaction::Pressed)) => 0.92,
            _ => 1.,
        });
        if spring.still(want) && place.scale.truncate() == want {
            continue;
        }
        let (hard, damp) = match (sheet, age) {
            (true, Age::Stone) => (420., 24.),
            (true, _) => (190., 25.),
            _ => (520., 27.),
        };
        spring.step(want, hard, damp, dt);
        place.scale = spring.size.max(Vec2::ZERO).extend(1.);
    }
}

/// `--ui-pictures` looks at the interface as a player sees it, saves pictures
/// of it in `target` and leaves.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn capture(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut inventory: ResMut<inventory::Inventory>,
    mut settings: ResMut<settings::Settings>,
    mut creation: ResMut<creation::Creation>,
    mut editor: ResMut<studio::Editor>,
    mut wardrobe: ResMut<studio::Wardrobe>,
    mut exit: EventWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    *frame += 1;
    let mut shot = |name: &str| {
        let path = format!("target/ui-{}-{name}.png", age() as u8);
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    };
    match *frame {
        1 => (creation.open, creation.has_started) = (false, true),
        240 => shot("world"),
        245 => inventory.open = true,
        330 => shot("inventory"),
        335 => {
            inventory.open = false;
            settings.open = true;
        }
        400 => shot("settings"),
        405 => {
            settings.open = false;
            wardrobe.sample();
            creation.open = !terrain::solo();
        }
        520 => shot("creation"),
        525 => creation.era = Age::Classical.era(),
        620 => shot("creation"),
        625 => creation.era = Age::Medieval.era(),
        720 => shot("creation"),
        725 => {
            creation.open = false;
            creation.has_started = true;
            editor.begin();
            wardrobe.tell("Tersimpan");
        }
        840 => shot("studio"),
        860 => {
            exit.write(AppExit::Success);
        }
        _ => (),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_age_has_a_ground_of_its_own_that_can_be_read() {
        let lum = |r: f32, g: f32, b: f32| 0.2126 * r + 0.7152 * g + 0.0722 * b;
        for age in Age::ALL {
            let sheet = Piece::Sheet { fold: 0 };
            let art = paint::piece(age, sheet, 420, 360);
            assert_eq!(art.len(), 420 * 360 * 4);
            // The middle, where the writing goes.
            let mut ground: Vec<f32> = (90..270)
                .flat_map(|y| (60..360).map(move |x| (y * 420 + x) * 4))
                .map(|i| {
                    assert_eq!(art[i + 3], 255);
                    let v = |k: usize| (f32::from(art[i + k]) / 255.).powf(2.2);
                    lum(v(0), v(1), v(2))
                })
                .collect();
            ground.sort_by(f32::total_cmp);
            for ink in [Ink::Main, Ink::Faint, Ink::Accent, Ink::Good, Ink::Bad] {
                let l = ink.color(age).to_linear();
                let l = lum(l.red, l.green, l.blue);
                for at in [0.1, 0.5, 0.9] {
                    let g = ground[(ground.len() as f32 * at) as usize];
                    let contrast = (l.max(g) + 0.05) / (l.min(g) + 0.05);
                    let least = if ink == Ink::Main { 7. } else { 3.6 };
                    assert!(contrast > least, "{age:?} {ink:?} {at}: {contrast}");
                }
            }
        }
    }

    #[test]
    fn the_whole_interface_runs_together() {
        let mut engine = preview_engine(false);
        let player = direct::initialize(&mut engine);
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<soundscape::Volume>()
            .insert_resource(SimulationSession(engine))
            .insert_resource(player)
            .insert_resource(timber::Timber::default())
            .add_plugins((
                SkinPlugin,
                inventory::InventoryPlugin,
                settings::SettingsPlugin,
                creation::CreationPlugin,
            ));
        crate::tests::alone(&mut app);
        for _ in 0..3 {
            app.update();
        }
        let mut tones = app.world_mut().query::<&Tone>();
        let sheets = tones
            .iter(app.world())
            .filter(|t| matches!(t, Tone::Sheet { .. }))
            .count();
        assert_eq!(sheets, 4);
    }

    #[test]
    fn every_sign_is_a_drawing_of_its_own() {
        for age in Age::ALL {
            let mut had: Vec<Vec<u8>> = Vec::new();
            for sign in Sign::ALL {
                let art = paint::piece(age, Piece::Sign(sign), paint::SIGN, paint::SIGN);
                let ink = art.chunks(4).filter(|p| p[3] > 120).count();
                let share = ink as f32 / (paint::SIGN * paint::SIGN) as f32;
                assert!((0.04..0.6).contains(&share), "{age:?} {sign:?}: {share}");
                assert!(!had.contains(&art), "{sign:?} looks like another");
                had.push(art);
            }
        }
    }

    #[test]
    fn sheets_open_and_come_to_rest() {
        for from in [Vec2::new(1., 0.05), Vec2::splat(1.22)] {
            let mut s = Spring {
                size: from,
                ..Spring::default()
            };
            let mut most = 0_f32;
            for _ in 0..60 {
                s.step(Vec2::ONE, 190., 25., 1. / 60.);
                most = most.max(s.size.max_element());
            }
            assert_eq!((s.size, s.speed), (Vec2::ONE, Vec2::ZERO));
            assert!(most < 1.23);
            s.knock();
            s.step(Vec2::ONE, 520., 27., 1. / 60.);
            assert!(s.size.x > 1.02);
        }
    }

    #[test]
    fn nodes_are_dressed_and_change_with_the_age() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Time>()
            .init_resource::<creation::Creation>()
            .add_plugins(SkinPlugin);
        crate::tests::alone(&mut app);
        let button = app.world_mut().spawn((Node::default(), Tone::Button)).id();
        let text = app.world_mut().spawn((Text::new("a"), Ink::Main)).id();
        let axe = Shows {
            item: ItemKind::Axe,
            pale: false,
        };
        let axe = app.world_mut().spawn((Node::default(), axe)).id();
        let mut seen = Vec::new();
        for age in Age::ALL {
            {
                let mut c = app.world_mut().resource_mut::<creation::Creation>();
                c.open = true;
                c.era = age.era();
            }
            let key = (Key::Button(age as u8), Key::Item(age as u8, ItemKind::Axe));
            for _ in 0..2000 {
                app.update();
                let have = &app.world().resource::<Wardrobe>().have;
                if have.contains_key(&key.0) && have.contains_key(&key.1) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            app.update();
            let w = app.world();
            let look = (
                w.get::<ImageNode>(button).expect("a rim").image.clone(),
                w.get::<ImageNode>(axe).expect("a picture").image.clone(),
                w.get::<TextColor>(text).unwrap().0,
                w.get::<BackgroundColor>(button).unwrap().0,
            );
            assert!(seen.iter().all(|s: &(_, _, _, _)| s.0 != look.0
                && s.1 != look.1
                && s.2 != look.2
                && s.3 != look.3));
            seen.push(look);
        }
    }
}
