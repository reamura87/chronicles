//! The designs that are kept: the last one somebody was given, and a row of
//! places for others, each shown as a small drawn face. They are written to
//! `characters.json` beside the saved worlds, so that a design outlives the
//! world it was made in.
//!
//! Nothing has to be saved by hand. While the studio is open a change is
//! written as soon as the hand rests, and leaving by any key keeps all of it.
//! One button takes back what was changed since the studio was opened.
use super::*;
use crate::skin::{Ink, Tone};
use profile::Dye;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const PLACES: usize = 6;
/// Seconds without a change until it is written.
const REST: f32 = 0.8;
/// Seconds a word stays to be read.
const READ: f32 = 3.2;
const FACE: Vec2 = Vec2::new(46., 56.);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Design {
    pub name: String,
    pub male: bool,
    #[serde(serialize_with = "write_look", deserialize_with = "read_look")]
    pub look: Values,
    /// The seed of a voice that was chosen for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<u32>,
}

fn write_look<S: serde::Serializer>(look: &Values, s: S) -> Result<S::Ok, S::Error> {
    look.as_slice().serialize(s)
}

fn read_look<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Values, D::Error> {
    let source = Vec::<u8>::deserialize(d)?;
    revive(&source).ok_or_else(|| serde::de::Error::custom("invalid appearance"))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Shelf {
    /// What whoever is played looked like last.
    last: Option<Design>,
    kept: Vec<Option<Design>>,
}

/// How everybody was when the studio was opened.
struct Before {
    edits: Edits,
    voices: talk::Voices,
    seeds: talk::Seeds,
}

#[derive(Resource, Default)]
pub struct Wardrobe {
    shelf: Shelf,
    /// Tests, films and measurements have no file.
    file: Option<PathBuf>,
    chosen: Option<usize>,
    before: Option<Before>,
    unwritten: bool,
    calm: f32,
    word: String,
    left: f32,
    drawn: bool,
}

impl Wardrobe {
    pub fn open(file: PathBuf) -> Self {
        let shelf = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice::<Shelf>(&bytes).unwrap_or_else(|err| {
                // It is set aside and not written over.
                warn!("characters: {} is damaged ({err})", file.display());
                let _ = std::fs::rename(&file, file.with_extension("damaged.json"));
                Shelf::default()
            }),
            Err(_) => Shelf::default(),
        };
        let mut w = Self {
            shelf,
            file: Some(file),
            ..default()
        };
        w.shelf.kept.resize(PLACES, None);
        w
    }

    /// The one of this player, unless nothing may be read or written.
    pub fn found() -> Self {
        let watched = cfg!(test)
            || talk::films()
            || std::env::args().any(|a| {
                a.starts_with("--capture") || a.starts_with("--profile") || a == "--ui-pictures"
            });
        if watched {
            return Self::default();
        }
        Self::open(PathBuf::from("saves/characters.json"))
    }

    pub fn last(&self) -> Option<&Design> {
        self.shelf.last.as_ref()
    }

    pub fn wear_last(&mut self, d: Design) {
        if self.shelf.last.as_ref() != Some(&d) {
            self.shelf.last = Some(d);
            self.unwritten = true;
            self.calm = 0.;
        }
    }

    /// Say something for a while, below in the middle.
    pub fn tell(&mut self, word: &str) {
        self.word = word.to_owned();
        self.left = READ;
    }

    pub fn write(&mut self) {
        self.unwritten = false;
        self.drawn = false;
        let Some(file) = &self.file else { return };
        let done = serde_json::to_vec_pretty(&self.shelf)
            .map_err(std::io::Error::other)
            .and_then(|bytes| save::write_slot(file, &bytes));
        if let Err(err) = done {
            warn!("characters: not written ({err})");
            self.tell("Gagal menyimpan ke disk");
        }
    }

    pub fn settle(&mut self) {
        if self.unwritten {
            self.write();
        }
    }

    fn place(&self, i: usize) -> Option<&Design> {
        self.shelf.kept.get(i)?.as_ref()
    }

    /// Something to see in the pictures of the interface.
    pub fn sample(&mut self) {
        self.shelf.kept = (0..PLACES as u8)
            .map(|i| {
                let mut look = profile::neutral();
                look[7] = i * 19;
                look[8] = 12 + i * 16;
                look[profile::LENGTH] = 90 - i * 22 % 80;
                look[profile::BEARD] = 60;
                (i < 4).then(|| Design {
                    name: "Rin".into(),
                    male: i % 2 == 0,
                    look,
                    voice: None,
                })
            })
            .collect();
        self.drawn = false;
    }

    /// Put it where it was asked for, or in the first place that is free.
    fn put(&mut self, at: Option<usize>, d: Design) {
        self.shelf.kept.resize(PLACES, None);
        let free = || self.shelf.kept.iter().position(Option::is_none);
        let Some(i) = at.or(self.chosen).or_else(free) else {
            self.tell("Semua tempat terisi. Pilih satu wajah untuk diganti.");
            return;
        };
        let word = format!("{} tersimpan di tempat {}", d.name, i + 1);
        self.shelf.kept[i] = Some(d);
        self.chosen = Some(i);
        self.write();
        self.tell(&word);
    }
}

/// What a resident looks and sounds like now.
fn design(index: usize, cast: &figure::Cast, voices: &talk::Voices) -> Option<Design> {
    let id = direct::actor(index);
    let p = cast.profiles.get(&id)?;
    Some(Design {
        name: roster::name(index),
        male: p.broad,
        look: p.sliders,
        voice: voices.given(&id),
    })
}

/// Notes what was there when the studio opened, writes what was changed, and
/// says so when it closes.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub fn keep(
    time: Res<Time>,
    editor: Res<Editor>,
    edits: Res<Edits>,
    (voices, seeds): (Res<talk::Voices>, Res<talk::Seeds>),
    cast: Res<figure::Cast>,
    player: Res<market::Player>,
    creation: Option<Res<creation::Creation>>,
    mut slot: ResMut<save::Slot>,
    mut wardrobe: ResMut<Wardrobe>,
) {
    let w = &mut *wardrobe;
    if editor.open && w.before.is_none() {
        w.before = Some(Before {
            edits: edits.clone(),
            voices: voices.clone(),
            seeds: seeds.clone(),
        });
        w.chosen = None;
        w.drawn = false;
    }
    // Before the first world this is nobody's life yet.
    let made = creation.as_ref().is_some_and(|c| c.sculpting());
    if let Some(before) = w.before.take() {
        let me = direct::actor(player.index);
        let own = edits.0.get(&me) != before.edits.0.get(&me)
            || voices.given(&me) != before.voices.given(&me);
        // The cast follows the sliders one frame later.
        if own
            && let Some(mut d) = design(player.index, &cast, &voices)
            && let Some(look) = edits.0.get(&me)
        {
            d.look = *look;
            if let Some((name, male)) = creation.as_ref().filter(|_| made).map(|c| c.person()) {
                (d.name, d.male) = (name, male);
            }
            w.wear_last(d);
        }
        if !editor.open {
            let changed =
                own || *edits != before.edits || *voices != before.voices || *seeds != before.seeds;
            w.drawn = false;
            w.settle();
            if changed {
                w.tell("Tersimpan");
            }
            slot.dirty |= !made;
        } else {
            w.before = Some(before);
        }
    }
    if w.unwritten {
        w.calm += time.delta_secs();
        if w.calm > REST {
            w.write();
        }
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Keep,
    Undo,
    Place(usize),
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub fn press(
    clicks: Query<(&Interaction, &Target), Changed<Interaction>>,
    editor: Res<Editor>,
    selection: Res<ResidentSelection>,
    mut creation: Option<ResMut<creation::Creation>>,
    cast: Res<figure::Cast>,
    mut edits: ResMut<Edits>,
    mut voices: ResMut<talk::Voices>,
    mut wardrobe: ResMut<Wardrobe>,
) {
    for (_, &target) in clicks.iter().filter(|c| *c.0 == Interaction::Pressed) {
        let w = &mut *wardrobe;
        let id = direct::actor(selection.0);
        let making = creation.as_deref_mut().filter(|c| c.open);
        if !editor.open && making.is_none() {
            return;
        }
        match target {
            Target::Undo => {
                let Some(before) = w.before.as_ref().filter(|_| editor.open) else {
                    continue;
                };
                match before.edits.0.get(&id) {
                    Some(look) => edits.0.insert(id.clone(), *look),
                    None => edits.0.remove(&id),
                };
                voices.put(&id, before.voices.given(&id));
                w.chosen = None;
                w.drawn = false;
                w.tell("Dikembalikan seperti saat studio dibuka");
            }
            Target::Place(i) if w.place(i).is_some() => {
                let d = w.place(i).expect("just looked").clone();
                if let Some(c) = making {
                    c.adopt(&d);
                } else {
                    edits.0.insert(id.clone(), d.look);
                    if d.voice.is_some() {
                        voices.put(&id, d.voice);
                    }
                }
                w.chosen = Some(i);
                w.drawn = false;
            }
            Target::Place(_) | Target::Keep => {
                let at = match target {
                    Target::Place(i) => Some(i),
                    _ => None,
                };
                let now = match making {
                    Some(c) => Some(c.design()),
                    None => design(selection.0, &cast, &voices),
                };
                if let Some(d) = now {
                    w.put(at, d);
                }
            }
        }
    }
}

#[derive(Component)]
pub struct Bar;

#[derive(Component)]
pub struct Word;

/// The box a place is drawn in.
#[derive(Component)]
pub struct Portrait(usize);

pub fn spawn_wardrobe(mut commands: Commands) {
    let across = Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(6.),
        bottom: Val::Px(14.),
        ..default()
    };
    commands
        .spawn((across, ZIndex(58), Pick))
        .with_children(|root| {
            root.spawn((
                Word,
                Visibility::Hidden,
                Tone::Note,
                Node {
                    padding: UiRect::axes(Val::Px(22.), Val::Px(9.)),
                    ..default()
                },
            ))
            .with_children(|b| {
                b.spawn((Text::new(""), TextFont::from_font_size(13.5), Ink::Main));
            });
            root.spawn((
                Bar,
                Tone::Note,
                Node {
                    display: Display::None,
                    padding: UiRect::axes(Val::Px(10.), Val::Px(7.)),
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(5.),
                    ..default()
                },
            ))
            .with_children(|bar| {
                for i in 0..PLACES {
                    bar.spawn((
                        Button,
                        Target::Place(i),
                        Portrait(i),
                        Tone::Slot,
                        BorderRadius::all(Val::Px(6.)),
                        Node {
                            width: Val::Px(FACE.x),
                            height: Val::Px(FACE.y),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                    ));
                }
                for (target, label, tone, w) in [
                    (Target::Keep, "Simpan", Tone::Start, 78.),
                    (Target::Undo, "Kembalikan", Tone::Button, 92.),
                ] {
                    bar.spawn((
                        Button,
                        target,
                        tone,
                        BorderRadius::all(Val::Px(6.)),
                        Node {
                            width: Val::Px(w),
                            height: Val::Px(34.),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                    ))
                    .with_children(|b| {
                        b.spawn((Text::new(label), TextFont::from_font_size(12.5), Ink::Main));
                    });
                }
            });
        });
}

/// The row across the screen that holds the bar.
#[derive(Component)]
pub struct Pick;

#[allow(clippy::type_complexity, clippy::too_many_arguments)] // Bevy system parameters
pub fn draw_wardrobe(
    mut commands: Commands,
    time: Res<Time>,
    editor: Res<Editor>,
    creation: Option<Res<creation::Creation>>,
    mut wardrobe: ResMut<Wardrobe>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<Pick>>,
        Query<&mut Node, With<Bar>>,
        Query<(&Target, &mut Node)>,
    )>,
    mut word: Query<(&mut Visibility, &Children), With<Word>>,
    mut texts: Query<&mut Text>,
    mut places: Query<(Entity, &Portrait, &mut Tone)>,
    mut was: Local<Option<(bool, bool)>>,
) {
    if wardrobe.left > 0. {
        wardrobe.left -= time.delta_secs();
    }
    if let Ok((mut seen, inside)) = word.single_mut() {
        let on = wardrobe.left > 0.;
        seen.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        for &c in inside {
            if on
                && let Ok(mut t) = texts.get_mut(c)
                && t.0 != wardrobe.word
            {
                t.0.clone_from(&wardrobe.word);
            }
        }
    }
    let making = creation.is_some_and(|c| c.open);
    let shown = making || editor.open && !editor.eye_detail();
    if *was != Some((shown, making)) {
        *was = Some((shown, making));
        for mut n in &mut nodes.p0() {
            // Over the buttons that begin a world.
            n.bottom = Val::Px(if making { 62. } else { 10. });
            // The two sheets beside the character are not equally wide.
            n.padding.left = Val::Px(if making { 48. } else { 0. });
        }
        for mut n in &mut nodes.p1() {
            n.display = if shown { Display::Flex } else { Display::None };
        }
        for (target, mut n) in &mut nodes.p2() {
            if *target == Target::Undo {
                n.display = if making { Display::None } else { Display::Flex };
            }
        }
    }
    if !shown || wardrobe.drawn {
        return;
    }
    wardrobe.drawn = true;
    for (entity, &Portrait(i), mut tone) in &mut places {
        let lit = wardrobe.chosen == Some(i);
        tone.set_if_neq(if lit { Tone::Chosen } else { Tone::Slot });
        commands.entity(entity).despawn_related::<Children>();
        let kept = wardrobe.place(i).cloned();
        commands.entity(entity).with_children(|b| match kept {
            Some(d) => face(b, &d),
            None => {
                b.spawn((
                    Text::new("+"),
                    TextFont::from_font_size(20.),
                    Ink::Faint,
                    panel::place(FACE.x * 0.5 - 6., FACE.y * 0.5 - 13., 20., 26.),
                ));
            }
        });
    }
}

/// A head in a few plain shapes, in the colours of the design.
fn face(b: &mut ChildSpawnerCommands, d: &Design) {
    let p = profile::Profile {
        broad: d.male,
        iris: 0,
        style: profile::style(&d.look),
        cloth: 0,
        seed: 0,
        origin: profile::Origin {
            lineage: 0,
            region: 0,
        },
        era: chronicles_mind::era::Era::Medieval,
        sliders: d.look,
        weight: profile::PLAIN.0,
        years: profile::PLAIN.1,
        noble: 0,
        arms: 0,
    };
    let of = |dye| {
        let c = figure::colour(p, dye).max(Vec3::ZERO);
        Color::linear_rgb(c.x, c.y, c.z)
    };
    let (skin, hair) = (of(Dye::Skin), of(Dye::Hair));
    let (cx, w) = (FACE.x * 0.5, if d.male { 21. } else { 19. });
    let part = |b: &mut ChildSpawnerCommands, r: [f32; 4], round: BorderRadius, c: Color| {
        b.spawn((
            panel::place(cx + r[0] - r[2] * 0.5, r[1], r[2], r[3]),
            round,
            BackgroundColor(c),
        ));
    };
    let px = |v: f32| BorderRadius::all(Val::Px(v));
    // Hair that falls behind the neck, as long as it is.
    let long = 12. + 0.30 * f32::from(d.look[profile::LENGTH]);
    let bald = p.style != profile::OWN && profile::CUTS[p.style as usize] == "Bald";
    if !bald {
        part(b, [0., 7., w + 7., long + 8.], px(12.), hair);
    }
    part(b, [0., 44., w + 15., 20.], px(9.), of(Dye::Clothes));
    part(b, [0., 34., w * 0.44, 13.], px(3.), skin.darker(0.05));
    let jaw = if d.male { 8. } else { 10. };
    let chin = BorderRadius::new(Val::Px(10.), Val::Px(10.), Val::Px(jaw), Val::Px(jaw));
    part(b, [0., 11., w, 28.], chin, skin);
    let beard = profile::choice(d.look[profile::BEARD], profile::BEARDS.len());
    if d.male && beard > 0 {
        let low = BorderRadius::new(Val::Px(4.), Val::Px(4.), Val::Px(jaw), Val::Px(jaw));
        part(b, [0., 31., w, 9.], low, hair);
    }
    for side in [-1., 1.] {
        part(
            b,
            [side * 4.8, 23., 4.8, 3.],
            px(1.5),
            Color::srgb(0.93, 0.92, 0.88),
        );
        part(b, [side * 4.8, 23., 2.6, 3.], px(1.3), of(Dye::Eyes));
        part(
            b,
            [side * 4.8, 19.6, 5.4, if d.male { 1.6 } else { 1. }],
            px(1.),
            hair,
        );
    }
    part(b, [0., 33., 7., 2.2], px(1.1), of(Dye::Lips));
    if !bald {
        let cap = BorderRadius::new(Val::Px(11.), Val::Px(11.), Val::Px(3.), Val::Px(3.));
        part(b, [0., 7., w + 3., 9.], cap, hair);
    }
    b.spawn((
        panel::place(FACE.x - 16., 1., 15., 15.),
        skin::Drawn(
            if d.male {
                skin::Sign::Man
            } else {
                skin::Sign::Woman
            },
            Ink::Main,
        ),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{direct_app, keys};

    fn draft(name: &str, at: usize, v: u8) -> Design {
        let mut look = profile::neutral();
        look[at] = v;
        Design {
            name: name.into(),
            male: false,
            look,
            voice: Some(7),
        }
    }

    #[test]
    fn designs_come_back_from_the_file_and_a_damaged_one_is_set_aside() {
        let dir = PathBuf::from("target/test-wardrobe");
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("characters.json");
        let mut w = Wardrobe::open(file.clone());
        w.wear_last(draft("Sari", profile::TIP_TILT, 81));
        w.put(None, draft("Ayu", 9, 60));
        w.put(Some(4), draft("Mira", 9, 70));
        let again = Wardrobe::open(file.clone());
        assert_eq!(again.shelf, w.shelf);
        assert_eq!(again.last().unwrap().name, "Sari");
        assert_eq!(again.place(0).unwrap().name, "Ayu");
        // It stays in the place that was chosen until another one is.
        w.put(None, draft("Dewi", 9, 71));
        assert_eq!(w.place(4).unwrap().name, "Dewi");
        std::fs::write(&file, b"{").unwrap();
        assert_eq!(Wardrobe::open(file.clone()).last(), None);
        assert!(dir.join("characters.damaged.json").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_full_shelf_asks_which_one_to_give_up() {
        let mut w = Wardrobe::default();
        for i in 0..PLACES {
            w.chosen = None;
            w.put(None, draft("A", 9, i as u8));
        }
        w.chosen = None;
        let full = w.shelf.clone();
        w.put(None, draft("B", 9, 99));
        assert_eq!(w.shelf, full);
        assert!(w.word.contains("terisi"));
    }

    #[test]
    fn escape_keeps_what_was_made_and_one_button_takes_it_back() {
        let mut app = direct_app();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        for _ in 0..2 {
            keys(&mut app, &[], 0);
        }
        let me = direct::actor(0);
        keys(&mut app, &[KeyCode::F2], 16);
        keys(&mut app, &[], 16);
        keys(&mut app, &[KeyCode::ArrowDown], 16);
        keys(&mut app, &[KeyCode::ArrowRight], 16);
        let made = app.world().resource::<Edits>().0[&me];
        keys(&mut app, &[KeyCode::Escape], 16);
        assert!(!app.world().resource::<Editor>().open);
        assert!(app.world().resource::<Edits>().0[&me] == made);
        let w = app.world().resource::<Wardrobe>();
        assert!(w.last().unwrap().look == made);
        assert_eq!(w.word, "Tersimpan");
        assert!(app.world().resource::<save::Slot>().dirty);
        // Once more, and this time it is taken back.
        keys(&mut app, &[KeyCode::F2], 16);
        keys(&mut app, &[], 16);
        keys(&mut app, &[KeyCode::ArrowRight], 16);
        assert!(app.world().resource::<Edits>().0[&me] != made);
        app.world_mut()
            .spawn((Button, Interaction::Pressed, Target::Undo));
        keys(&mut app, &[], 16);
        assert!(app.world().resource::<Edits>().0[&me] == made);
        // A place that is free takes what is there, a full one is worn.
        app.world_mut()
            .spawn((Button, Interaction::Pressed, Target::Place(2)));
        keys(&mut app, &[], 16);
        assert!(app.world().resource::<Wardrobe>().place(2).unwrap().look == made);
        keys(&mut app, &[KeyCode::ArrowRight], 16);
        app.world_mut()
            .spawn((Button, Interaction::Pressed, Target::Place(2)));
        keys(&mut app, &[], 16);
        assert!(app.world().resource::<Edits>().0[&me] == made);
    }
}
