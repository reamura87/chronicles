//! Photographs of the eyes alone, in the light and in the dark, afraid and
//! angry, of the skin round them, and of all skin in light from several sides.
use super::*;

/// How many frames each of them has to settle in.
const EACH: u32 = 66;
/// How long the pipelines may take on a cold cache.
const WARM: u32 = 600;
/// What is shown.
#[derive(Clone, Copy)]
struct Shot {
    name: &'static str,
    who: usize,
    hour: usize,
    cue: Option<Cue>,
    /// For how many frames the camera goes round, about three degrees each:
    /// to the other side below zero.
    turn: i32,
}

const fn shot(name: &'static str, who: usize, hour: usize, cue: Option<Cue>, turn: i32) -> Shot {
    Shot {
        name,
        who,
        hour,
        cue,
        turn,
    }
}

const EYES: [Shot; 7] = [
    shot("noon", 1, 12, None, 0),
    shot("night", 1, 23, None, 0),
    shot("afraid", 1, 12, Some(Cue::Afraid), 0),
    shot("angry", 1, 12, Some(Cue::Angry), 0),
    shot("side", 1, 12, None, 12),
    shot("one", 0, 12, None, 0),
    shot("two", 2, 12, None, 0),
];
/// Lids, folds and corners, without hair in the way.
const LIDS: [Shot; 7] = [
    shot("noon", 1, 12, None, 0),
    shot("evening", 1, 17, None, 8),
    shot("side", 1, 12, None, 14),
    shot("smile", 1, 12, Some(Cue::Smile), 0),
    shot("sad", 1, 12, Some(Cue::Sad), 0),
    shot("man", 0, 12, None, 0),
    shot("third", 2, 13, None, 6),
];
/// The skin in light from before, from the side and from behind, without hair
/// in the way.
const SKIN: [Shot; 7] = [
    shot("noon", 1, 12, None, 0),
    shot("evening", 1, 17, None, 8),
    shot("behind", 1, 15, None, -44),
    shot("low-behind", 1, 16, None, -34),
    shot("man", 0, 12, None, 0),
    shot("man-evening", 0, 17, None, 8),
    shot("man-behind", 0, 15, None, -44),
];

pub(in super::super) fn capture_eyes(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut selection: ResMut<ResidentSelection>,
    mut editor: ResMut<Editor>,
    mut exit: EventWriter<AppExit>,
) {
    use KeyCode::*;
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let asked = |what: &str| std::env::args().any(|arg| arg == what);
    let skin = asked("--capture-skin");
    let (shots, folder) = if skin {
        (SKIN, "skin")
    } else if asked("--capture-lids") {
        (LIDS, "lids")
    } else {
        (EYES, "eyes")
    };
    *frame += 1;
    if *frame < WARM {
        // The pipelines are made meanwhile.
        match *frame {
            2 => {
                selection.0 = 1;
                keys.press(F2);
                if !skin {
                    keys.press(ControlLeft);
                }
            }
            3 => keys.release(F2),
            _ => {}
        }
        return;
    }
    let (i, k) = ((*frame - WARM) / EACH, (*frame - WARM) % EACH);
    let Some(&Shot {
        name,
        who,
        hour,
        cue,
        turn: round,
    }) = shots.get(i as usize)
    else {
        // The last picture has to be written yet.
        if k == 12 {
            exit.write(AppExit::Success);
        }
        return;
    };
    // An expression would have the whole body show it.
    (editor.full, editor.close) = (false, true);
    editor.hide_hair = folder != "eyes";
    let turn = |keys: &mut ButtonInput<KeyCode>, on: bool, key| {
        if on {
            keys.press(key);
        } else {
            keys.release(key);
        }
    };
    match k {
        0 => {
            selection.0 = who;
            editor.section(0);
            editor.expression =
                cue.map_or(0, |c| 1 + talk::FACES.iter().position(|&f| f == c).unwrap());
            keys.press(KeyC);
            keys.press(Insert);
        }
        1 => {
            keys.release(KeyC);
            keys.release(Insert);
        }
        // Every bracket is an hour.
        2..=25 if (k as usize - 2) / 2 < hour - 12 => {
            turn(&mut keys, k % 2 == 0, BracketRight);
        }
        _ => {}
    }
    match k {
        2 if round != 0 => keys.press(if round > 0 { KeyD } else { KeyA }),
        _ if k == 2 + round.unsigned_abs() => {
            keys.release(KeyD);
            keys.release(KeyA);
        }
        64 => {
            let _ = std::fs::create_dir_all(format!("target/{folder}-preview"));
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/{folder}-preview/{name}.png")));
        }
        _ => {}
    }
}
