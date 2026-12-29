//! What the two who talk are to each other, as a row of pictures at the top:
//! an acquaintance, a friend, the closest of friends, somebody one is taken
//! with, a sweetheart, a betrothed, a spouse. What they have come to is
//! filled in, and the next step beats like a heart: it is a button, and `0`
//! with the menu open does the same. Between enemies the row stands dark and
//! the first step is to make up.
//!
//! The mind decides what they are and whether they take a step
//! (`chronicles_mind::tie`).
use super::*;
use crate::skin::{Drawn, Ink, Sign, Tone};
use chronicles_ids::CharacterId;
use chronicles_mind::tie::Tie;
use hire::{square, write};

/// `--debug-007`: nobody is married, and anybody may be won.
pub(crate) fn wanted() -> bool {
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| !cfg!(test) && std::env::args().any(|a| a == "--debug-007"))
}

/// Nobody is married or promised, and whoever is grown can fall for whoever
/// plays, whatever sex the two are.
pub(crate) fn unwed_all(folk: &mut folk::Folk) {
    chronicles_mind::tie::unattach(&mut folk.society);
    let sex = folk.society.get(folk.mind(0)).map(|p| p.sex);
    let today = folk.society.date;
    for p in &mut folk.society.people {
        if let Some(sex) = sex
            && p.age(today) >= 18
            && !p.attracted_to.contains(&sex)
        {
            p.attracted_to.push(sex);
        }
    }
}

/// What `me` is to `npc`.
pub(super) fn of(society: &chronicles_mind::Society, npc: &CharacterId, me: &CharacterId) -> Tie {
    Tie::of(society.get(npc).and_then(|p| p.bonds.get(me)))
}

pub(super) fn sign(tie: Tie) -> Sign {
    match tie {
        Tie::Enemy => Sign::Threat,
        Tie::Cold => Sign::Cross,
        Tie::Acquaintance => Sign::Talk,
        Tie::Friend => Sign::Hand,
        Tie::Close => Sign::Promise,
        Tie::Smitten => Sign::Flower,
        Tie::Sweetheart => Sign::Heart,
        Tie::Betrothed => Sign::Ring,
        Tie::Married => Sign::Rings,
    }
}

/// Asks for the next step.
#[derive(Component)]
pub(super) struct Step;

#[derive(Component, Clone, Copy)]
pub(super) enum Bit {
    Row,
    /// One of the steps, its picture, and the line that leads to it.
    Step(usize),
    Picture(usize),
    Way(usize),
    Word,
}

const SIDE: f32 = 34.;

pub(super) fn spawn(mut commands: Commands) {
    if bare() {
        return;
    }
    let place = Node {
        position_type: PositionType::Absolute,
        top: Val::Px(16.),
        width: Val::Percent(100.),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(3.),
        ..default()
    };
    commands
        .spawn((Bit::Row, place, GlobalZIndex(26), Visibility::Hidden))
        .with_children(|all| {
            all.spawn(hire::row(0.)).with_children(|row| {
                for k in 0..Tie::LADDER.len() {
                    if k > 0 {
                        row.spawn((
                            Bit::Way(k),
                            Node {
                                width: Val::Px(16.),
                                height: Val::Px(2.),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                        ));
                    }
                    let mut step = row.spawn((
                        Bit::Step(k),
                        Node {
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.5)),
                            ..square(SIDE + 8.)
                        },
                        BackgroundColor(Color::NONE),
                        BorderColor(Color::NONE),
                        BorderRadius::all(Val::Px(0.5 * SIDE + 4.)),
                    ));
                    step.with_child((
                        Bit::Picture(k),
                        Drawn(sign(Tie::LADDER[k]), Ink::Faint),
                        square(SIDE - 8.),
                    ));
                }
            });
            all.spawn((Bit::Word, write(12., Ink::Main), Tone::Cap));
        });
}

/// The buttons are on the step that comes next, wherever that is.
#[allow(clippy::type_complexity, clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn show(
    mut commands: Commands,
    talk: Res<Talk>,
    folk: Option<Res<folk::Folk>>,
    blade: Res<blade::Blade>,
    (time, real): (Res<Time>, Option<Res<Time<Real>>>),
    mut nodes: Query<(
        Entity,
        &Bit,
        Option<&mut Visibility>,
        Option<&mut BackgroundColor>,
        Option<&mut BorderColor>,
        Option<&mut Drawn>,
        Option<&mut Text>,
        Option<&Interaction>,
        Has<Step>,
    )>,
) {
    let scene = folk
        .as_ref()
        .zip(talk.session.as_ref())
        .filter(|(_, s)| !s.leaving && blade.menu.is_none() && talk.film < 1. && talk.depth > 0.5);
    let clock = real.map_or(time.elapsed_secs(), |r| r.elapsed_secs());
    // Two beats and a rest.
    let beat = {
        let t = (clock * 1.05).fract();
        (-(t - 0.10).powi(2) / 0.0018).exp() + 0.65 * (-(t - 0.28).powi(2) / 0.0022).exp()
    };
    let seen = scene.map(|(folk, s)| {
        let (npc, me) = (&s.conversation.npc, &s.conversation.player);
        let kin = folk
            .society
            .get(npc)
            .and_then(|p| p.bonds.get(me))
            .and_then(|b| b.kin)
            .filter(|k| *k != chronicles_mind::bond::Kin::Spouse);
        let tie = of(&folk.society, npc, me);
        let step = s.step(&folk.society).filter(|_| {
            // Relatives are the closest of friends at most.
            s.waiting.is_none() && !s.ended && (kin.is_none() || tie < Tie::Close)
        });
        (tie, step, s.conversation.offer.is_some())
    });
    let fade = 1. - talk.film;
    let bright = Color::srgb(1., 0.83, 0.55);
    // Every age draws its inks for the ground of its own sheets.
    let light = crate::skin::ground();
    for (e, bit, visible, back, edge, drawn, text, over, button) in &mut nodes {
        let Some((tie, step, asked)) = seen else {
            if let (Bit::Row, Some(mut v)) = (bit, visible) {
                v.set_if_neq(Visibility::Hidden);
            }
            continue;
        };
        let at = Tie::LADDER.iter().position(|t| *t == tie);
        let to = step.map(|t| {
            let to = t.leads_to().unwrap_or(Tie::Acquaintance);
            Tie::LADDER.iter().position(|t| *t == to).unwrap_or(0)
        });
        match bit {
            Bit::Row => {
                if let Some(mut v) = visible {
                    v.set_if_neq(Visibility::Inherited);
                }
            }
            Bit::Step(k) => {
                let next = to == Some(*k);
                if next != button {
                    if next {
                        commands.entity(e).insert((Step, Button));
                    } else {
                        commands.entity(e).remove::<(Step, Button, Interaction)>();
                    }
                }
                let over = over.is_some_and(|i| *i != Interaction::None);
                let reached = at.is_some_and(|at| *k <= at);
                let much = match (next, reached) {
                    (true, _) if over => 1.,
                    (true, _) => 0.66 + 0.30 * beat * if asked { 1.2 } else { 1. },
                    (_, true) if at == Some(*k) => 1.,
                    (_, true) => 0.85,
                    _ => 0.62,
                };
                let base = Color::srgb(0.05, 0.055, 0.07).mix(&light, much);
                if let Some(mut b) = back {
                    b.set_if_neq(BackgroundColor(base.with_alpha(0.82 * fade)));
                }
                if let Some(mut b) = edge {
                    let line = if next || reached { 0.9 } else { 0.22 };
                    b.set_if_neq(BorderColor(bright.with_alpha(line * fade)));
                }
            }
            Bit::Picture(k) => {
                if let Some(mut d) = drawn {
                    let ink = if to == Some(*k) {
                        Ink::Accent
                    } else if at.is_some_and(|at| *k <= at) {
                        Ink::Main
                    } else {
                        Ink::Faint
                    };
                    let shown = if *k == 0 && at.is_none() {
                        sign(tie)
                    } else {
                        sign(Tie::LADDER[*k])
                    };
                    if d.0 != shown || d.1 != ink {
                        *d = Drawn(shown, ink);
                    }
                }
            }
            Bit::Way(k) => {
                let reached = at.is_some_and(|at| *k <= at);
                if let Some(mut b) = back {
                    let line = if reached { 0.9 } else { 0.25 };
                    b.set_if_neq(BackgroundColor(bright.with_alpha(line * fade)));
                }
            }
            Bit::Word => {
                if let Some(mut t) = text {
                    let word = match step {
                        _ if fade < 0.6 => "",
                        Some(s) => TOUCHES.iter().find(|(_, t)| *t == s).map_or("", |t| t.0),
                        None => "",
                    };
                    if t.0 != word {
                        word.clone_into(&mut t.0);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_can_be_asked_for_and_has_a_picture_of_its_own() {
        let mut signs = std::collections::BTreeSet::new();
        for tie in Tie::LADDER {
            assert!(signs.insert(sign(tie)));
            if let Some(step) = tie.next() {
                assert!(TOUCHES.iter().any(|(_, t)| *t == step), "{step:?}");
            }
        }
        assert_eq!(TOUCHES.len(), Touch::ALL.len());
    }
}
