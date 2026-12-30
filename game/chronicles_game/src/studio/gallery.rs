//! Photographs of the ready cuts, of what the finer measures of a face do at
//! both their ends, and of the colour wheel on its two screens.
use super::*;

const WARM: u32 = 300;
const EACH: u32 = 40;
/// Whom a text of genes is shown on.
const WOMAN: usize = 1;
const MAN: usize = 0;

pub(in super::super) struct Shot {
    name: String,
    who: usize,
    section: usize,
    set: Vec<(usize, u8)>,
    turn: i32,
    full: bool,
    /// The screen on which a new world is made.
    world: bool,
    /// The face they make, as a number of the talk's faces.
    face: usize,
    /// How old they are to be.
    years: Option<u8>,
    /// How far the wheel is turned, and over which place: heights of the
    /// picture from its middle.
    near: (f32, Vec2),
}

fn shots() -> Vec<Shot> {
    let shot = |name: String, who, section, set, turn| Shot {
        name,
        who,
        section,
        set,
        turn,
        full: false,
        world: false,
        face: 0,
        years: None,
        near: (0., Vec2::ZERO),
    };
    let mut all = Vec::new();
    for style in profile::DESIGNED..profile::CUTS.len() {
        for who in [1, 0] {
            let set = vec![(profile::MADE, 50), (6, profile::cut_slot(style))];
            all.push(shot(format!("cut-{style}-{who}"), who, 2, set, 12));
        }
    }
    // Light hair, which shows its shape by its shades alone.
    let pale = [
        ("blond", [11, 48, 82]),
        ("flax", [12, 30, 93]),
        ("silver", [11, 5, 68]),
        ("white", [12, 3, 98]),
        ("black", [6, 40, 4]),
    ];
    for (name, mix) in pale {
        for (cut, who) in [(24, 1), (0, 1), (33, 1), (24, 0), (2, 0)] {
            let mut set = vec![
                (profile::MADE, 50),
                (6, profile::cut_slot(cut)),
                (profile::HEADWEAR, 0),
            ];
            set.extend((0..3).map(|i| (profile::Dye::Hair.at() + i, mix[i])));
            all.push(shot(format!("hue-{name}-{who}-{cut}"), who, 2, set, 10));
        }
    }
    // The skin round the eyes of people nobody chose, from three sides.
    for who in [1, 0] {
        for k in 0..5 {
            let seed = 7 + 31 * k + who as u64;
            let own = profile::Profile::founder(seed, &direct::actor(who)).sliders;
            for (turn, x) in [(0, 0.26), (0, -0.26), (7, 0.10), (15, 0.)] {
                let mut set: Vec<_> = own.into_iter().enumerate().collect();
                set.extend([(profile::MADE, 50), (6, profile::cut_slot(24))]);
                set.push((profile::HEADWEAR, 0));
                let side = if x < 0. { "r" } else { "l" };
                let name = format!("lid-{who}-{k}-{turn:02}{side}");
                let mut lid = shot(name, who, 0, set, turn);
                lid.near = (6., Vec2::new(x, 0.));
                all.push(lid);
            }
        }
    }
    for (section, name) in [(0, "eyes"), (5, "nose"), (7, "jaw"), (8, "brow")] {
        for value in [8, 50, 92] {
            let fields = panel::SECTIONS[section].1.iter();
            let set = fields
                .filter(|i| (profile::EYE_WIDTH..=profile::EAR_TURN).contains(i))
                .map(|&i| (i, value))
                .collect();
            all.push(shot(format!("{name}-{value}"), 1, section, set, 9));
        }
    }
    let dye = |d: profile::Dye, mix: [u8; 3]| (0..3).map(move |i| (d.at() + i, mix[i]));
    let mixed: Vec<_> = dye(profile::Dye::Hair, [60, 60, 55])
        .chain(dye(profile::Dye::Eyes, [36, 70, 60]))
        .chain(dye(profile::Dye::Lips, [97, 70, 60]))
        .chain(dye(profile::Dye::Clothes, [50, 50, 50 + 1]))
        .chain(dye(profile::Dye::Skin, [8, 40, 34]))
        .collect();
    all.push(shot("wheel-born".into(), 1, wheel::PAGE, vec![], 0));
    all.push(shot("wheel-mixed".into(), 1, wheel::PAGE, mixed.clone(), 0));
    for who in [0, 1, 2] {
        let mut body = shot(format!("body-{who}"), who, 1, vec![], 9);
        body.full = true;
        all.push(body);
    }
    let mut world = shot("world".into(), 0, 0, mixed, 0);
    world.world = true;
    all.push(world);
    for kind in 0..profile::BEARDS.len() {
        let slot = profile::slot(kind, profile::BEARDS.len());
        let set = vec![(profile::BEARD, slot)];
        all.push(shot(format!("beard-{kind}"), 0, 7, set, 8));
    }
    for who in 0..8 {
        all.push(shot(format!("face-{who}"), who, 7, vec![], 8));
    }
    for who in [0, 2] {
        for years in [20, 40, 55, 70, 85, 100] {
            let set = vec![(profile::BEARD, 0)];
            let mut age = shot(format!("age-{who}-{years}"), who, 7, set, 8);
            age.years = Some(years);
            all.push(age);
        }
    }
    // Somebody read from the text of a ruler designer, and people nobody chose.
    if let Some((woman, looks)) = std::env::var("CHRONICLES_DNA")
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| profile::dna::read(&text))
    {
        let set: Vec<_> = looks.into_iter().enumerate().collect();
        for (name, turn, section, full) in [
            ("front", 0, 7, false),
            ("side", 9, 7, false),
            ("eyes", 0, 0, false),
            ("body", 0, 7, true),
            ("back", 9, 7, true),
        ] {
            let who = if woman { WOMAN } else { MAN };
            let mut dna = shot(format!("dna-{name}"), who, section, set.clone(), turn);
            dna.full = full;
            all.push(dna);
        }
    }
    for who in [1, 0] {
        for k in 0..6 {
            // Somebody nobody chose, on the body of one who is there.
            let seed = 7 + 31 * k + who as u64;
            let own = profile::Profile::founder(seed, &direct::actor(who)).sliders;
            let set: Vec<_> = own.into_iter().enumerate().collect();
            let name = format!("any-{who}-{k}");
            all.push(shot(
                name.clone(),
                who,
                7,
                set.clone(),
                if k % 2 == 0 { 0 } else { 8 },
            ));
            // As far round as a portrait from the side.
            all.push(shot(format!("round-{who}-{k}"), who, 7, set.clone(), 14));
            let mut body = shot(format!("whole-{who}-{k}"), who, 7, set, 0);
            body.full = true;
            all.push(body);
        }
    }
    // Every face there is, on a woman and on a man, from the front and the side.
    for (face, cue) in talk::FACES.iter().enumerate() {
        for who in [1, 0] {
            for (view, turn) in [("front", 0), ("side", 8)] {
                let name = format!("cue-{view}-{who}-{face:02}-{cue:?}");
                let mut wears = shot(name, who, 6, vec![], turn);
                wears.face = face + 1;
                all.push(wears);
            }
        }
    }
    for who in [1, 0] {
        for kind in 0..profile::NOSES.len() {
            let mut looks = profile::neutral();
            looks[profile::NOSE_SHAPE] = profile::slot(kind, profile::NOSES.len());
            profile::pick_nose(&mut looks);
            let set: Vec<_> = profile::NOSE.iter().map(|&i| (i, looks[i])).collect();
            for (view, turn) in [("front", 0), ("side", 14)] {
                all.push(shot(
                    format!("kind-{view}-{who}-{kind}"),
                    who,
                    5,
                    set.clone(),
                    turn,
                ));
            }
        }
        for (name, set) in [
            ("spots", vec![(profile::FRECKLES, 95), (profile::FLUSH, 90)]),
            (
                "clear",
                vec![
                    (profile::FRECKLES, 0),
                    (profile::MOLES, 0),
                    (profile::FLUSH, 15),
                ],
            ),
            (
                "scar",
                vec![
                    (profile::SCAR, 50),
                    (profile::SHINE, 95),
                    (profile::MOLES, 95),
                ],
            ),
            (
                "lined",
                vec![(profile::WRINKLES, 95), (profile::SMILE_FOLD, 90)],
            ),
        ] {
            all.push(shot(format!("mark-{name}-{who}"), who, 10, set, 0));
        }
        for field in [profile::PAINT, profile::LID_PAINT] {
            for k in 0..7 {
                let set = vec![
                    (field, profile::slot(k, 7)),
                    (profile::PAINT_DYE, profile::slot(k % 5, 5)),
                    (profile::HEADWEAR, 0),
                ];
                all.push(shot(format!("daub-{field}-{who}-{k}"), who, 10, set, 3));
            }
        }
        for (name, field) in [
            ("brow", profile::BROW_SHADE),
            ("streaks", profile::STREAKS),
            ("ends", profile::ENDS),
        ] {
            for (hair, dark) in [("dark", 8), ("fair", 78)] {
                for value in [0, 50, 100] {
                    let set = vec![
                        (field, value),
                        (7, dark),
                        (profile::MADE, 50),
                        (6, profile::cut_slot([2, 0][who])),
                        (profile::HEADWEAR, 0),
                    ];
                    let name = format!("tint-{name}-{who}-{hair}-{value:03}");
                    all.push(shot(name, who, 2, set, 6));
                }
            }
        }
        for head in 0..profile::HATS.len() {
            let set = vec![(profile::HEADWEAR, profile::slot(head, profile::HATS.len()))];
            for (view, turn) in [("head", 8), ("nape", 26)] {
                all.push(shot(
                    format!("{view}-{who}-{head:02}"),
                    who,
                    11,
                    set.clone(),
                    turn,
                ));
            }
        }
        for outfit in 0..profile::SETS {
            let set = vec![(profile::OUTFIT, profile::set_slot(outfit))];
            let mut worn = shot(format!("set-{who}-{outfit:02}"), who, 11, set, 8);
            worn.full = true;
            all.push(worn);
        }
        for field in profile::SLEEVES..profile::DRESS_COUNT {
            let count = profile::pieces(field).map_or(0, <[_]>::len);
            for k in 0..count {
                let set = vec![(field, profile::slot(k, count))];
                let turn = if field == profile::CLOAK { 24 } else { 6 };
                let mut worn = shot(format!("piece-{field}-{who}-{k:02}"), who, 11, set, turn);
                worn.full = true;
                all.push(worn);
            }
        }
    }
    // Only those that are asked for, as in `beard,face-1`.
    if let Ok(only) = std::env::var("CHRONICLES_SHOTS") {
        all.retain(|s| only.split(',').any(|name| s.name.starts_with(name)));
    }
    all
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(in super::super) fn capture_sculpt(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut plan: Local<Vec<Shot>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut selection: ResMut<ResidentSelection>,
    mut editor: ResMut<Editor>,
    mut edits: ResMut<Edits>,
    creation: Option<ResMut<creation::Creation>>,
    cast: Res<figure::Cast>,
    folk: Option<ResMut<folk::Folk>>,
    mut view: ResMut<viewpoint::View>,
    mut exit: EventWriter<AppExit>,
) {
    use KeyCode::*;
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    *frame += 1;
    if *frame < WARM {
        match *frame {
            2 => {
                *plan = shots();
                keys.press(F2);
            }
            3 => keys.release(F2),
            _ => {}
        }
        return;
    }
    let (i, k) = ((*frame - WARM) / EACH, (*frame - WARM) % EACH);
    let Some(shot) = plan.get(i as usize) else {
        // The last picture has to be written yet.
        if k == 12 {
            exit.write(AppExit::Success);
        }
        return;
    };
    let id = direct::actor(shot.who);
    match k {
        0 => {
            edits.0.clear();
            selection.0 = shot.who;
            editor.section(shot.section);
            editor.expression = shot.face;
            editor.close = shot.face != 0;
            editor.full = shot.full;
            editor.hide_hair = false;
            if let (Some(years), Some(mut folk)) = (shot.years, folk) {
                let mind = folk.mind(shot.who).clone();
                let count = life::choices(life::AGE).unwrap_or(1);
                let value = profile::slot(usize::from(years) - 18, count);
                life::write(&mut folk.society, &mind, life::AGE, value);
            }
            keys.press(KeyC);
            if let Some(mut creation) = creation
                && shot.world
            {
                editor.open = false;
                creation.open = true;
            }
        }
        1 => {
            keys.release(KeyC);
        }
        2 => {
            // The looks they were born with, and on top what is to be seen.
            if let Some(p) = cast.profiles.get(&id) {
                let mut looks = p.sliders;
                for &(i, value) in &shot.set {
                    looks[i] = value;
                }
                edits.0.insert(id, looks);
            }
        }
        _ => {}
    }
    match k {
        4 if shot.turn != 0 => keys.press(KeyD),
        _ if k == 4 + shot.turn.unsigned_abs() => keys.release(KeyD),
        _ if k == EACH - 8 && shot.near.0 > 0. => view.closer(shot.near.0, shot.near.1),
        _ if k == EACH - 2 => {
            let _ = std::fs::create_dir_all("target/sculpt-preview");
            let path = format!("target/sculpt-preview/{}.png", shot.name);
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
        }
        _ => {}
    }
}
