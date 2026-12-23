//! A local roster editor. Never mutate a character's simulation identity.
use super::*;
use chronicles_mind::dialogue::perform::Cue;
use profile::{COUNT, Values};
use std::collections::BTreeMap;
mod generator;
mod life;
mod panel;
#[cfg(test)]
mod tests;
pub(super) use generator::capture_generator;
pub use generator::{Generator, draw_generator, generate, spawn_generator};
pub use panel::{draw, spawn};

/// Render a repeatable comparison of face controls on the same resident.
#[allow(clippy::too_many_arguments)]
pub(super) fn capture_portrait(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut selection: ResMut<ResidentSelection>,
    mut editor: ResMut<Editor>,
    mut edits: ResMut<Edits>,
    mut wheels: ResMut<bevy::input::mouse::AccumulatedMouseScroll>,
    mut motion: ResMut<bevy::input::mouse::AccumulatedMouseMotion>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    mut windows: Query<&mut Window>,
    cast: Res<figure::Cast>,
    mut exit: EventWriter<AppExit>,
) {
    use KeyCode::*;
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    use profile::*;
    *frame += 1;
    let name = match *frame {
        90 => {
            selection.0 = 1;
            keys.press(F2);
            return;
        }
        91 => {
            keys.release(F2);
            return;
        }
        96 | 117 | 133 | 154 => {
            let id = direct::actor(1);
            let mut v = cast.profiles[&id].sliders;
            let (eye, colour, eyebrow, opening, fold, lash, gloss, bridge) = match *frame {
                96 => (2, 1, 2, 55, 65, 68, 82, 30),
                117 => (3, 9, 0, 60, 78, 50, 60, 40),
                133 => (0, 7, 1, 40, 20, 84, 40, 84),
                _ => (1, 2, 3, 58, 63, 64, 100, 10),
            };
            // Fixed framing, complexion and dark hair for the comparison.
            v[6] = slot(3, CUTS.len());
            v[7] = 4;
            v[8] = 12;
            v[TEXTURE] = slot(1, SKINS.len());
            v[1] = 39;
            v[3] = 46;
            v[EYE_SHAPE] = slot(eye * 2, EYES.len());
            v[IRIS] = slot(colour, IRIS_STOPS);
            v[BROW] = slot(eyebrow, BROWS.len());
            v[13] = opening;
            v[FOLD] = fold;
            v[LASHES] = lash;
            v[LASH_LENGTH] = 65;
            v[BROW_WEIGHT] = 47;
            v[IRIS_SIZE] = 59;
            v[GLOSS] = gloss;
            v[BRIDGE] = bridge;
            v[LIP_VOLUME] = 66;
            v[UNDER_EYE] = match *frame {
                117 => 0,
                133 => 90,
                _ => 35,
            };
            editor.row = 1;
            if *frame == 154 {
                editor.first = 17;
                editor.row = 21;
            }
            edits.0.insert(id, v);
            return;
        }
        111 => "chestnut",
        126 => "round",
        141 => "sharp",
        144 => {
            keys.press(KeyB);
            return;
        }
        149 => "blink",
        151 => {
            keys.release(KeyB);
            return;
        }
        165 => "gloss",
        170 => {
            keys.press(ControlLeft);
            return;
        }
        175 => "detail",
        178 => {
            keys.press(KeyD);
            return;
        }
        188 => {
            keys.release(KeyD);
            return;
        }
        192 => "angle",
        196 => {
            keys.release(ControlLeft);
            keys.press(KeyH);
            return;
        }
        197 => {
            keys.release(KeyH);
            return;
        }
        203 => "silhouette",
        206 => {
            editor.section(1);
            editor.row = 3;
            let id = direct::actor(1);
            let mut v = cast.profiles[&id].sliders;
            v[BREAST] = 62;
            edits.0.insert(id, v);
            return;
        }
        212 => "body",
        214 => {
            editor.section(0);
            keys.press(KeyCode::KeyC);
            keys.press(ControlLeft);
            return;
        }
        215 => {
            keys.release(KeyCode::KeyC);
            let mut w = windows.single_mut().unwrap();
            let pos = w.resolution.size() * Vec2::new(0.509, 0.285);
            w.set_cursor_position(Some(pos));
            wheels.unit = bevy::input::mouse::MouseScrollUnit::Line;
            wheels.delta.y = 20.;
            return;
        }
        222 => "zoom",
        224 => {
            wheels.delta.y = -20.;
            return;
        }
        225 => {
            keys.release(ControlLeft);
            buttons.press(MouseButton::Middle);
            motion.delta = Vec2::new(-85., 25.);
            return;
        }
        226 => {
            buttons.release(MouseButton::Middle);
            return;
        }
        231 => "orbit",
        232 => {
            keys.press(KeyCode::KeyC);
            keys.press(ControlLeft);
            return;
        }
        233 => {
            keys.release(KeyCode::KeyC);
            let mut w = windows.single_mut().unwrap();
            let pos = w.resolution.size() * Vec2::new(0.64, 0.54);
            w.set_cursor_position(Some(pos));
            wheels.delta.y = 5.;
            return;
        }
        239 => "pores",
        242 => {
            let id = direct::actor(1);
            keys.press(KeyC);
            let mut v = cast.profiles[&id].sliders;
            v[EYE_SHAPE] = slot(5, EYES.len());
            v[EYE_DEPTH] = 65;
            v[IRIS] = slot(7, IRIS_STOPS);
            v[IRIS_SIZE] = 53;
            v[13] = 44;
            v[FOLD] = 53;
            v[BRIDGE] = 38;
            v[BROW] = slot(2, BROWS.len());
            v[BROW_HEIGHT] = 60;
            v[LASHES] = 61;
            v[LASH_LENGTH] = 56;
            v[PHILTRUM] = 56;
            v[GLOSS] = 78;
            v[LIP_VOLUME] = 54;
            v[14] = 61;
            v[7] = 18;
            v[6] = slot(3, CUTS.len());
            edits.0.insert(id, v);
            return;
        }
        243 => {
            keys.release(KeyC);
            wheels.delta.y = -4.2;
            return;
        }
        251 => "jade",
        252 => {
            buttons.press(MouseButton::Middle);
            motion.delta = Vec2::new(67., 14.);
            return;
        }
        253 => {
            buttons.release(MouseButton::Middle);
            return;
        }
        259 => "three-quarter",
        260 => {
            keys.press(KeyC);
            return;
        }
        261 => {
            keys.release(KeyC);
            let mut w = windows.single_mut().unwrap();
            let pos = w.resolution.size() * Vec2::new(0.56, 0.54);
            w.set_cursor_position(Some(pos));
            wheels.delta.y = 4.7;
            return;
        }
        267 => "canthus",
        269 => {
            keys.press(KeyC);
            keys.release(ControlLeft);
            return;
        }
        270 => {
            keys.release(KeyC);
            let mut w = windows.single_mut().unwrap();
            let pos = w.resolution.size() * Vec2::new(0.5, 0.806);
            w.set_cursor_position(Some(pos));
            wheels.delta.y = 8.;
            return;
        }
        276 => "lips",
        278 | 288 | 298 => {
            if *frame == 278 {
                keys.press(KeyC);
            } else {
                keys.release(KeyC);
            }
            let id = direct::actor(1);
            let mut v = cast.profiles[&id].sliders;
            v[EYE_SHAPE] = slot(
                match *frame {
                    278 => 1,
                    288 => 3,
                    _ => 7,
                },
                EYES.len(),
            );
            if *frame == 298 {
                v[15] = 39;
                v[14] = 70;
                editor.first = 16;
                editor.row = 20;
            }
            edits.0.insert(id, v);
            return;
        }
        285 => "hooded",
        295 => "feline",
        305 => "speaking",
        308 => {
            keys.press(KeyC);
            keys.press(ControlLeft);
            return;
        }
        309..=398 => {
            let i = (*frame - 309) as usize / 10;
            match (*frame - 309) % 10 {
                0 => {
                    keys.release(KeyC);
                    let id = direct::actor(1);
                    let mut v = cast.profiles[&id].sliders;
                    v[EYE_SHAPE] = slot(i, EYES.len());
                    v[14] = 50;
                    v[15] = 0;
                    v[13] = 50;
                    edits.0.insert(id, v);
                    return;
                }
                6 => [
                    "eye-sharp",
                    "eye-hooded",
                    "eye-lifted",
                    "eye-cat",
                    "eye-almond",
                    "eye-doe",
                    "eye-round",
                    "eye-oval",
                    "eye-down",
                ][i],
                _ => return,
            }
        }
        399 => {
            keys.press(KeyB);
            return;
        }
        405 => "eye-blink",
        408 | 418 | 428 => {
            keys.release(KeyB);
            let id = direct::actor(1);
            let mut v = cast.profiles[&id].sliders;
            v[EYE_SHAPE] = slot(4, EYES.len());
            v[INNER_CORNER] = ((*frame - 408) * 5) as u8;
            edits.0.insert(id, v);
            return;
        }
        414 => "corner-0",
        424 => "corner-50",
        434 => "corner-100",
        437 => {
            keys.release(ControlLeft);
            editor.first = 0;
            editor.row = 5;
            return;
        }
        444 => "corner-studio",
        447 => {
            keys.press(Insert);
            keys.press(ControlLeft);
            return;
        }
        448 => {
            keys.release(Insert);
            return;
        }
        454 => "film-noon",
        456..=465 | 473..=482 => {
            if *frame % 2 == 0 {
                keys.press(BracketRight);
            } else {
                keys.release(BracketRight);
            }
            return;
        }
        471 => "film-evening",
        489 => "film-night",
        492 => {
            keys.release(BracketRight);
            keys.press(Insert);
            editor.expression = 1 + talk::FACES.iter().position(|cue| *cue == Cue::Cry).unwrap();
            return;
        }
        493 => {
            keys.release(Insert);
            return;
        }
        523 => "film-cry",
        526 => {
            editor.expression = 0;
            keys.release(ControlLeft);
            keys.press(KeyC);
            return;
        }
        527 => {
            keys.release(KeyC);
            let mut w = windows.single_mut().unwrap();
            let pos = w.resolution.size() * Vec2::new(0.5, 0.806);
            w.set_cursor_position(Some(pos));
            wheels.delta.y = 8.;
            return;
        }
        552 => "lips-neutral",
        554 | 564 => {
            let id = direct::actor(1);
            let mut values = cast.profiles[&id].sliders;
            values[14] = if *frame == 554 { 92 } else { 58 };
            values[15] = if *frame == 554 { 0 } else { 45 };
            edits.0.insert(id, values);
            return;
        }
        561 => "lips-smile",
        571 => "lips-open",
        574..=723 => {
            // Hold expression and framing fixed for the style lineup, then
            // compare each independent slider at its two stops on Natural.
            let sample = ((*frame - 574) / 10) as usize;
            match (*frame - 574) % 10 {
                0 => {
                    let id = direct::actor(1);
                    let mut v = cast.profiles[&id].sliders;
                    v[14] = 50;
                    v[15] = 0;
                    v[LIP_VOLUME] = 50;
                    v[LIP_SHAPE..=CUPID_BOW].fill(50);
                    if sample < LIP_SHAPES.len() {
                        v[LIP_SHAPE] = slot(sample, LIP_SHAPES.len());
                    } else {
                        let i = sample - LIP_SHAPES.len();
                        v[UPPER_LIP + i / 2] = (i % 2 * 100) as u8;
                    }
                    editor.row = editor
                        .fields()
                        .iter()
                        .position(|&field| field == LIP_SHAPE)
                        .unwrap();
                    editor.first = editor.row;
                    edits.0.insert(id, v);
                    return;
                }
                6 => [
                    "lip-slim",
                    "lip-rounded",
                    "lip-heart",
                    "lip-natural",
                    "lip-full",
                    "lip-m",
                    "lip-upturned",
                    "lip-upper-0",
                    "lip-upper-100",
                    "lip-lower-0",
                    "lip-lower-100",
                    "lip-width-0",
                    "lip-width-100",
                    "lip-bow-0",
                    "lip-bow-100",
                ][sample],
                _ => return,
            }
        }
        724..=793 => {
            let sample = ((*frame - 724) / 10) as usize;
            match (*frame - 724) % 10 {
                0 => {
                    let id = direct::actor(1);
                    let mut v = cast.profiles[&id].sliders;
                    v[CUPID_BOW] = 50;
                    v[LIP_COLOUR] = [0, 17, 33, 50, 67, 83, 100][sample];
                    editor.row = editor
                        .fields()
                        .iter()
                        .position(|&f| f == LIP_COLOUR)
                        .unwrap();
                    edits.0.insert(id, v);
                    return;
                }
                6 => [
                    "tint-0", "tint-17", "tint-33", "tint-50", "tint-67", "tint-83", "tint-100",
                ][sample],
                _ => return,
            }
        }
        794 => {
            let id = direct::actor(1);
            let mut v = cast.profiles[&id].sliders;
            v[LIP_COLOUR] = 60;
            edits.0.insert(id, v);
            editor.expression = 1 + talk::FACES
                .iter()
                .position(|cue| *cue == Cue::Smile)
                .unwrap();
            return;
        }
        800 => "tint-onset",
        815 => "tint-smile",
        827 => {
            exit.write(AppExit::Success);
            return;
        }
        _ => return,
    };
    let _ = std::fs::create_dir_all("target/portrait-preview");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("target/portrait-preview/{name}.png")));
}
#[derive(Resource, Default, Clone, PartialEq, Eq)]
pub struct Edits(pub BTreeMap<CharacterId, Values>);

// Keep the existing on-disk map of arrays. Serde's built-in array
// implementations stop at 32 elements, so serialize the values as slices.
impl serde::Serialize for Edits {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.0.iter().map(|(id, values)| (id, values.as_slice())))
    }
}

impl<'de> serde::Deserialize<'de> for Edits {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let saved = BTreeMap::<CharacterId, Vec<u8>>::deserialize(deserializer)?;
        let mut edits = Self::default();
        for (id, source) in saved {
            if !matches!(
                source.len(),
                profile::LEGACY_COUNT
                    | profile::BODY_COUNT
                    | profile::FACE_COUNT
                    | profile::CONTOUR_COUNT
                    | profile::ORBIT_COUNT
                    | profile::CORNER_COUNT
                    | profile::LIP_FORM_COUNT
                    | COUNT
            ) || source.iter().any(|&v| v > 100)
            {
                return Err(D::Error::custom("invalid appearance"));
            }
            let mut values = [50; COUNT];
            values[..source.len()].copy_from_slice(&source);
            if source.len() == profile::LEGACY_COUNT {
                values[6] = profile::slot(profile::choice(source[6], 5), profile::CUTS.len());
            }
            if source.len() < profile::ORBIT_COUNT {
                // Old saves may have an intermediate value between detents.
                let shape = values[profile::EYE_SHAPE];
                let previous = profile::choice(shape, 5) * 2;
                if profile::choice(shape, profile::EYES.len()) != previous {
                    values[profile::EYE_SHAPE] = profile::slot(previous, profile::EYES.len());
                }
            }
            edits.0.insert(id, values);
        }
        Ok(edits)
    }
}

#[derive(Resource, Default)]
pub struct Editor {
    pub open: bool,
    pub full: bool,
    pub hide_hair: bool,
    inspect: bool,
    pub gust: bool,
    anatomy: Option<CharacterId>,
    expression: usize,
    section: usize,
    first: usize,
    wheel: f32,
    row: usize,
    drag: Option<usize>,
}
fn adult(session: &SimulationSession, folk: Option<&folk::Folk>, index: usize) -> bool {
    let Some(resident) = RESIDENTS.get(index) else {
        return false;
    };
    session
        .0
        .world()
        .characters
        .get(&CharacterId::from(resident.id))
        .and_then(|p| p.age_at(session.0.date()))
        .is_some_and(|age| age >= 18)
        && folk.is_none_or(|v| {
            v.society
                .get(v.mind(index))
                .is_some_and(|p| p.age(v.society.date) >= 18)
        })
}

impl Editor {
    pub(super) fn eye_detail(&self) -> bool {
        self.open && self.section == 0 && !self.full && self.inspect
    }
    /// Both panels own wheel input within their bounds, including the gaps between rows.
    pub(super) fn canvas_position(&self, window: &Window) -> Option<Vec2> {
        let pos = window.cursor_position()?;
        if !self.open || self.drag.is_some() {
            return None;
        }
        if !self.eye_detail() {
            if panel::Layout::new(Some(window)).contains(pos - panel::ORIGIN) {
                return None;
            }
            if self.section == 0 {
                let right = generator::Layout::new(Some(window));
                if right.contains(pos - right.origin()) {
                    return None;
                }
            }
        }
        Some(pos)
    }
    pub(super) fn hair_panel(&self) -> bool {
        self.open && self.section == 2
    }
    /// Somebody is looked at as they live, and not as they look.
    pub(super) fn living(&self) -> bool {
        self.open && self.section == 3
    }
    fn fields(&self) -> &'static [usize] {
        panel::SECTIONS[self.section].1
    }
    fn section(&mut self, n: usize) {
        self.section = n;
        self.first = 0;
        self.row = 0;
        self.drag = None;
        self.wheel = 0.;
        self.full = n == 1 || n == 3;
        if n == 2 {
            self.hide_hair = false;
        }
    }
    fn scroll(&mut self, steps: i32, rows: usize) {
        self.first = (self.first as i32 + steps)
            .clamp(0, self.fields().len().saturating_sub(rows) as i32)
            as usize;
        self.row = self.row.clamp(self.first, self.first + rows - 1);
    }
    pub(super) fn study(&self, index: usize) -> Option<CharacterId> {
        self.anatomy
            .as_ref()
            .filter(|id| self.open && **id == direct::actor(index))
            .cloned()
    }

    /// The face everyone shows while the studio is open: none, then each of
    /// the talk's faces.
    pub(super) fn cue(&self) -> Option<Cue> {
        self.expression
            .checked_sub(1)
            .and_then(|i| talk::FACES.get(i).copied())
    }
}

pub fn closed(editor: Res<Editor>) -> bool {
    !editor.open
}

#[test]
fn study_requires_a_known_adult_on_the_preview_date() {
    let mut engine = SimulationEngine::new(GameDate::new(2026, 1, 1).unwrap(), terrain::LAND.0, 4);
    for (i, day) in [2, 1].into_iter().enumerate() {
        engine
            .execute(SimulationCommand::AddCharacter(Character {
                id: direct::actor(i),
                name: RESIDENTS[i].name.into(),
                birth_date: GameDate::new(2008, 1, day).unwrap(),
                home_village: None,
            }))
            .unwrap();
    }
    let session = SimulationSession(engine);
    assert!(!adult(&session, None, 0));
    assert!(adult(&session, None, 1));
    assert!(!adult(&session, None, 2));
}

fn choice_count(i: usize) -> Option<usize> {
    match i {
        6 => Some(profile::CUTS.len()),
        profile::TEXTURE => Some(profile::SKINS.len()),
        profile::EYE_SHAPE => Some(profile::EYES.len()),
        profile::LIP_SHAPE => Some(profile::LIP_SHAPES.len()),
        profile::IRIS => Some(profile::IRIS_STOPS),
        profile::BROW => Some(profile::BROWS.len()),
        _ => life::choices(i),
    }
}

/// What is set on the pages: the looks, and then what life does.
struct Settings {
    looks: Values,
    lived: life::Values,
}

impl Settings {
    fn of(&mut self, field: usize) -> &mut u8 {
        if field < COUNT {
            &mut self.looks[field]
        } else {
            &mut self.lived[field - COUNT]
        }
    }
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    windows: Query<&Window>,
    mut editor: ResMut<Editor>,
    mut selection: ResMut<ResidentSelection>,
    cast: Res<figure::Cast>,
    mut edits: ResMut<Edits>,
    session: Res<SimulationSession>,
    mut folk: Option<ResMut<folk::Folk>>,
    scroll: Option<Res<bevy::input::mouse::AccumulatedMouseScroll>>,
) {
    editor.inspect = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if keys.just_pressed(KeyCode::F2) || (editor.open && keys.just_pressed(KeyCode::Escape)) {
        editor.open = !editor.open;
        editor.drag = None;
        editor.section(0);
        editor.hide_hair = false;
        editor.gust = false;
        editor.expression = 0;
        editor.anatomy = None;
        return;
    }
    if !editor.open {
        return;
    }
    editor.gust = keys.pressed(KeyCode::KeyW);
    if keys.just_pressed(KeyCode::Tab) {
        editor.anatomy = None;
        selection.0 = (selection.0 + 1) % RESIDENTS.len();
        editor.drag = None;
        return;
    }
    if keys.just_pressed(KeyCode::F9)
        || keys.just_pressed(KeyCode::Home)
        || !adult(&session, folk.as_deref(), selection.0)
    {
        editor.anatomy = None;
    } else if keys.just_pressed(KeyCode::KeyU) {
        editor.anatomy = editor.anatomy.is_none().then(|| direct::actor(selection.0));
        editor.section(1);
    }
    if keys.just_pressed(KeyCode::KeyH) {
        editor.full = !editor.full;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        editor.hide_hair = !editor.hide_hair;
    }
    if keys.just_pressed(KeyCode::KeyE) {
        editor.expression = (editor.expression + 1) % (talk::FACES.len() + 1);
    }
    let id = direct::actor(selection.0);
    if keys.just_pressed(KeyCode::Home) {
        match folk.as_deref_mut().filter(|_| editor.living()) {
            Some(folk) => {
                let mind = folk.mind(selection.0).clone();
                let known = session.0.world().characters.get(&id);
                let years = known.and_then(|c| c.age_at(session.0.date()));
                life::reset(&mut folk.society, &mind, years);
            }
            None => {
                edits.0.remove(&id);
            }
        }
        return;
    }
    let Some(p) = cast.profiles.get(&id) else {
        return;
    };
    let lived = folk.as_deref().map_or([0; life::ROWS], |f| {
        life::read(&f.society, f.mind(selection.0))
    });
    let mut values = Settings {
        looks: p.sliders,
        lived,
    };
    let layout = panel::Layout::new(windows.single().ok());
    let page = i32::from(keys.just_pressed(KeyCode::PageDown))
        - i32::from(keys.just_pressed(KeyCode::PageUp));
    if page != 0 {
        let next = (editor.section as i32 + page).rem_euclid(panel::SECTIONS.len() as i32);
        editor.section(next as usize);
    }
    let rows = layout.rows;
    editor.scroll(0, rows);
    let count = editor.fields().len();
    let step = i32::from(keys.just_pressed(KeyCode::ArrowDown))
        - i32::from(keys.just_pressed(KeyCode::ArrowUp));
    if step != 0 {
        editor.row = (editor.row as i32 + step).rem_euclid(count as i32) as usize;
        editor.first = editor
            .first
            .clamp((editor.row + 1).saturating_sub(rows), editor.row);
    }
    let delta = i16::from(keys.just_pressed(KeyCode::ArrowRight))
        - i16::from(keys.just_pressed(KeyCode::ArrowLeft));
    if delta != 0 {
        let i = editor.fields()[editor.row];
        let value = values.of(i);
        *value = if let Some(n) = choice_count(i) {
            let j = (profile::choice(*value, n) as i16 + delta).clamp(0, n as i16 - 1);
            profile::slot(j as usize, n)
        } else {
            (i16::from(*value) + delta * 2).clamp(0, 100) as u8
        };
    }
    if editor.eye_detail() {
        editor.drag = None;
    } else if let Some(buttons) = mouse {
        if !buttons.pressed(MouseButton::Left) {
            editor.drag = None;
        }
        if let Some(pos) = windows.single().ok().and_then(Window::cursor_position) {
            let point = pos - panel::ORIGIN;
            if buttons.just_pressed(MouseButton::Left) {
                if let Some(section) = layout.tab(point) {
                    editor.section(section);
                    return;
                }
                editor.drag = layout
                    .hit(point)
                    .map(|i| editor.first + i)
                    .filter(|&i| i < count);
            }
            if let Some(row) = editor.drag {
                editor.row = row;
                let i = editor.fields()[row];
                let v = (((point.x - panel::X) / panel::WIDTH).clamp(0., 1.) * 100.).round() as u8;
                *values.of(i) =
                    choice_count(i).map_or(v, |n| profile::slot(profile::choice(v, n), n));
            } else if layout.contains(point)
                && let Some(wheel) = scroll
            {
                use bevy::input::mouse::MouseScrollUnit;
                let unit = if wheel.unit == MouseScrollUnit::Line {
                    1.
                } else {
                    panel::STEP
                };
                editor.wheel -= wheel.delta.y / unit;
                let steps = editor.wheel.trunc();
                editor.wheel -= steps;
                editor.scroll(steps as i32, rows);
            }
        }
    }
    if values.looks != p.sliders {
        edits.0.insert(id, values.looks);
    }
    let changed = life::FIELDS
        .into_iter()
        .zip(lived.into_iter().zip(values.lived));
    for (field, (_, now)) in changed.filter(|(_, (was, now))| was != now) {
        if let Some(folk) = folk.as_deref_mut() {
            let mind = folk.mind(selection.0).clone();
            life::write(&mut folk.society, &mind, field, now);
        }
    }
}

#[derive(Component)]
pub struct HudBox;

/// Exercise the real overlay first, then studio edits, then return to the world.
/// This catches render pipeline failures that a headless ECS test cannot see.
pub(super) fn capture_studio(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut selection: ResMut<ResidentSelection>,
    mut exit: EventWriter<AppExit>,
    mut last: Local<Option<KeyCode>>,
) {
    use KeyCode::*;
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    *frame += 1;
    if let Some(key) = last.take() {
        keys.release(key);
    }
    let press = match *frame {
        100 => {
            selection.0 = 1;
            Some(F2)
        }
        122 | 174 => Some(PageDown),
        124 | 128 | 132 | 136 | 140 | 144 | 146 | 148 | 150 | 152 | 154 => Some(ArrowDown),
        126 | 130 | 134 | 138 | 142 | 176 | 178 | 180 | 208 | 230 | 250 => Some(ArrowRight),
        182 => {
            keys.press(KeyD);
            None
        }
        205 => {
            keys.release(KeyD);
            keys.press(KeyA);
            None
        }
        223 => {
            keys.release(KeyA);
            None
        }
        252 => {
            keys.press(KeyA);
            None
        }
        270 => {
            keys.release(KeyA);
            None
        }
        280 => Some(F2),
        330 => {
            exit.write(AppExit::Success);
            None
        }
        _ => None,
    };
    if let Some(key) = press {
        keys.press(key);
        *last = Some(key);
    }
    let name = match *frame {
        92 => "world",
        116 => "face",
        141 => "body",
        165 => "scroll",
        204 => "ponytail",
        226 => "waves",
        245 => "pixie",
        273 => "twins",
        320 => "return",
        _ => return,
    };
    let _ = std::fs::create_dir_all("target/studio-preview");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("target/studio-preview/{name}.png")));
}

/// Exercise the normal studio controls with a fixed step. Save screenshots
/// under the build directory, keeping the art pipeline entirely procedural.
pub(super) fn capture_hair(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut selection: ResMut<ResidentSelection>,
    mut exit: EventWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    *frame += 1;
    if std::env::args().any(|arg| arg == "--capture-body") {
        // Wait for both skinned and rigid pipelines on a cold graphics cache.
        match *frame {
            2 => {
                selection.0 = 1;
                keys.press(KeyCode::F2);
                keys.press(KeyCode::Insert);
            }
            3 => {
                keys.release(KeyCode::F2);
                keys.release(KeyCode::Insert);
                keys.press(KeyCode::KeyH);
            }
            4 => keys.release(KeyCode::KeyH),
            121 => {
                keys.press(KeyCode::KeyD);
                keys.press(KeyCode::Period);
            }
            122 => keys.release(KeyCode::Period),
            140 => keys.release(KeyCode::KeyD),
            147 => keys.press(KeyCode::KeyD),
            189 => keys.release(KeyCode::KeyD),
            200 => {
                keys.press(KeyCode::Tab);
                keys.press(KeyCode::KeyD);
            }
            201 => keys.release(KeyCode::Tab),
            261 => {
                keys.release(KeyCode::KeyD);
                keys.press(KeyCode::Tab);
                keys.press(KeyCode::KeyG);
            }
            262 => keys.release(KeyCode::Tab),
            120 | 144 | 194 | 270 => {
                let name = match *frame {
                    120 => "front",
                    144 => "stride",
                    194 => "back",
                    _ => "broad",
                };
                let _ = std::fs::create_dir_all("target/body-preview");
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(format!("target/body-preview/{name}.png")));
            }
            280 => {
                exit.write(AppExit::Success);
            }
            _ => {}
        }
        return;
    }
    match *frame {
        2 => {
            selection.0 = 1;
            keys.press(KeyCode::F2);
            keys.press(KeyCode::Insert);
        }
        3 => {
            keys.release(KeyCode::F2);
            keys.release(KeyCode::Insert);
        }
        20 | 43 | 70 => {
            let name = match *frame {
                20 => "portrait",
                43 => "wind",
                _ => "side",
            };
            let _ = std::fs::create_dir_all("target/hair-preview");
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/hair-preview/{name}.png")));
        }
        22 => keys.press(KeyCode::KeyW),
        46 => {
            keys.release(KeyCode::KeyW);
            keys.press(KeyCode::KeyA);
        }
        62 => {
            keys.release(KeyCode::KeyA);
        }
        82 => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}
