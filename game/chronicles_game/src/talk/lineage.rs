//! Who somebody comes from, as a picture: their grandparents and parents at
//! the top, then themselves with whoever they are with and their brothers and
//! sisters, then their children; what they do for a living, and the road of
//! their life below. `F6` opens and closes it in a conversation.
//!
//! Before somebody who rules, a small card stands at the side as well: the
//! form of address they expect, and how many slips they still put up with.
//! `F4` bows.
//!
//! All of it is what the mind knows (`chronicles_mind::lore` and
//! `chronicles_mind::courtesy`); a stranger does not learn the names.
use super::*;
use crate::skin::{Drawn, Ink, Sign, Tone};
use chronicles_mind::lore::{Chapter, Level, Marital, Relative};
use chronicles_mind::personality::Theme;
use chronicles_mind::soul::Sex;
use hire::{row, square, write};

/// How well somebody has to know the player before they give away names.
const KNOWN: f32 = 0.12;
/// Seconds a bow takes.
pub(super) const BOWS: f32 = 2.9;
const SIDE: f32 = 40.;
/// Most in a row, and most stops on the road.
const WIDE: usize = 5;
const STOPS: usize = 9;

/// What the player clicks on to open it, and to bow.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Tree,
    Bow,
}

#[derive(Component, Clone, Copy)]
pub(super) enum Bit {
    Tree,
    /// The small button that opens it.
    Opens,
    Court,
    Form,
    Slip(usize),
}

/// A stop on the road of a life, which says what it was when one points at
/// it.
#[derive(Component)]
pub(super) struct Stop(String);

#[derive(Component)]
pub(super) struct Says(String);

fn label(k: &str, size: f32, ink: Ink) -> impl Bundle {
    (
        Text::new(k.to_owned()),
        TextFont {
            font_size: size,
            ..default()
        },
        ink,
    )
}

fn face(sex: Sex) -> Sign {
    if sex == Sex::Female {
        Sign::Woman
    } else {
        Sign::Man
    }
}

pub(super) fn sign(chapter: Chapter) -> Sign {
    match chapter {
        Chapter::Birth => Sign::Sun,
        Chapter::Work => Sign::Hammer,
        Chapter::Wedding => Sign::Rings,
        Chapter::Child => Sign::Flower,
        Chapter::Death => Sign::Cross,
        Chapter::Arms => Sign::Sword,
        Chapter::Moment(Theme::Love) => Sign::Heart,
        Chapter::Moment(Theme::Loss) => Sign::Rain,
        Chapter::Moment(Theme::Joy) => Sign::Hand,
        Chapter::Moment(_) => Sign::Eye,
    }
}

pub(super) fn bond(marital: Marital) -> Sign {
    match marital {
        Marital::Single => Sign::Talk,
        Marital::Courting => Sign::Heart,
        Marital::Betrothed => Sign::Ring,
        Marital::Married => Sign::Rings,
        Marital::Widowed => Sign::Cross,
    }
}

pub(super) fn spawn(mut commands: Commands) {
    if bare() {
        return;
    }
    commands.spawn((
        Bit::Tree,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(1.),
            top: Val::Percent(11.),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(7.),
            padding: UiRect::axes(Val::Px(20.), Val::Px(18.)),
            ..default()
        },
        BorderRadius::all(Val::Px(8.)),
        Tone::Note,
        GlobalZIndex(28),
        Visibility::Hidden,
    ));
    commands
        .spawn((
            Bit::Opens,
            Press::Tree,
            Button,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(1.),
                top: Val::Px(18.),
                padding: UiRect::axes(Val::Px(12.), Val::Px(5.)),
                ..row(8.)
            },
            BorderRadius::all(Val::Px(6.)),
            Tone::Button,
            GlobalZIndex(26),
            Visibility::Hidden,
        ))
        .with_children(|b| {
            b.spawn((Drawn(Sign::Man, Ink::Main), square(22.)));
            b.spawn((Drawn(Sign::Woman, Ink::Main), square(22.)));
            b.spawn(label("F6", 13., Ink::Faint));
        });
    commands
        .spawn((
            Bit::Court,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Percent(2.5),
                top: Val::Px(18.),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.),
                padding: UiRect::axes(Val::Px(18.), Val::Px(12.)),
                ..default()
            },
            BorderRadius::all(Val::Px(8.)),
            Tone::Note,
            GlobalZIndex(26),
            Visibility::Hidden,
        ))
        .with_children(|card| {
            card.spawn(row(8.)).with_children(|r| {
                r.spawn((Drawn(Sign::Crown, Ink::Accent), square(28.)));
                r.spawn((Bit::Form, write(17., Ink::Main)));
            });
            card.spawn(row(4.)).with_children(|r| {
                for k in 0..5 {
                    r.spawn((Bit::Slip(k), Drawn(Sign::Promise, Ink::Main), square(20.)));
                }
            });
            card.spawn((
                Press::Bow,
                Button,
                Node {
                    padding: UiRect::axes(Val::Px(10.), Val::Px(4.)),
                    ..row(8.)
                },
                BorderRadius::all(Val::Px(6.)),
                Tone::Button,
            ))
            .with_children(|b| {
                b.spawn((Drawn(Sign::Bow, Ink::Main), square(26.)));
                b.spawn(label("F4", 13., Ink::Faint));
            });
        });
}

/// One of them: a round picture, the name, and the years they had.
fn medal(row: &mut ChildSpawnerCommands, r: &Relative, known: bool, today: i64, own: bool) {
    let gone = r.died.is_some();
    let ink = match (own, gone) {
        (true, _) => Ink::Accent,
        (_, true) => Ink::Faint,
        _ => Ink::Main,
    };
    let edge = if own {
        Color::srgb(0.86, 0.62, 0.22)
    } else {
        Color::srgba(0.55, 0.45, 0.30, if gone { 0.35 } else { 0.8 })
    };
    row.spawn(Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        width: Val::Px(62.),
        ..default()
    })
    .with_children(|m| {
        m.spawn((
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(if own { 2.5 } else { 1.5 })),
                ..square(SIDE + 6.)
            },
            BorderRadius::all(Val::Px(0.5 * SIDE + 3.)),
            BorderColor(edge),
        ))
        .with_child((Drawn(face(r.sex), ink), square(SIDE - 6.)));
        let name = if known { r.name.as_str() } else { "?" };
        m.spawn(label(name, 12., ink));
        let years = match r.died {
            // From the year they were born to the one they died in.
            Some(y) => format!("{}-{y}", r.born),
            None => format!("{}", (today - r.born).max(0)),
        };
        m.spawn(label(&years, 10., Ink::Faint));
    });
}

fn draws(
    panel: &mut ChildSpawnerCommands,
    society: &chronicles_mind::Society,
    npc: &CharacterId,
    known: bool,
) -> Option<()> {
    let (p, tree) = (society.get(npc)?, society.tree(npc)?);
    let (lang, today) = (society.lang, society.date.year);
    let own = Relative {
        id: Some(npc.clone()),
        name: p.name.clone(),
        sex: p.sex,
        born: p.birth.year,
        died: None,
        kin: chronicles_mind::bond::Kin::Sibling,
        job: p.job.clone(),
    };
    let rule = |panel: &mut ChildSpawnerCommands| {
        panel.spawn((
            Node {
                width: Val::Px(2.),
                height: Val::Px(9.),
                ..default()
            },
            BackgroundColor(Color::srgba(0.55, 0.45, 0.30, 0.6)),
        ));
    };
    // The house, and what they are.
    let house = society.houses.get(p.house as usize);
    panel.spawn(row(8.)).with_children(|r| {
        r.spawn((Drawn(Sign::Shield, Ink::Accent), square(24.)));
        let house = house.map_or("", |h| h.name.as_str());
        r.spawn(label(house, 17., Ink::Main));
        r.spawn((Drawn(bond(tree.marital), Ink::Accent), square(20.)));
        let female = p.sex == Sex::Female;
        r.spawn(label(tree.marital.name(female).get(lang), 13., Ink::Faint));
    });
    for old in [&tree.grandparents, &tree.parents] {
        if old.is_empty() {
            continue;
        }
        panel.spawn(row(4.)).with_children(|r| {
            for k in old.iter().take(WIDE) {
                medal(r, k, known, today, false);
            }
        });
        rule(panel);
    }
    panel.spawn(row(4.)).with_children(|r| {
        for k in tree.siblings.iter().take(WIDE - 2) {
            medal(r, k, known, today, false);
        }
        medal(r, &own, true, today, true);
        if let Some(q) = &tree.partner {
            r.spawn((Drawn(bond(tree.marital), Ink::Accent), square(22.)));
            medal(r, q, known, today, false);
        }
    });
    for young in [&tree.children, &tree.grandchildren] {
        if young.is_empty() {
            continue;
        }
        rule(panel);
        panel.spawn(row(4.)).with_children(|r| {
            for k in young.iter().take(WIDE) {
                medal(r, k, known, today, false);
            }
        });
    }
    // Their work: one star, two, three.
    let career = society.career(npc);
    let mut says = String::new();
    if let Some(c) = &career {
        let job = c.job.name.get(lang);
        says = format!(
            "{job}, {}, {} {}",
            c.level.name().get(lang),
            c.years,
            lang.pick("years", "tahun")
        );
    }
    let arms = society.serves(npc);
    if let Some(s) = arms {
        says = format!("{}: {says}", s.grade.name(society.era).get(lang));
    }
    panel.spawn(row(6.)).with_children(|r| {
        let work = if arms.is_some() {
            Sign::Sword
        } else {
            Sign::Hammer
        };
        r.spawn((Drawn(work, Ink::Accent), square(24.)));
        let stars = career.as_ref().map_or(0, |c| match c.level {
            Level::Apprentice => 1,
            Level::Journeyman => 2,
            Level::Master => 3,
        });
        for k in 0..3 {
            let ink = if k < stars { Ink::Accent } else { Ink::Faint };
            r.spawn((Drawn(Sign::Sun, ink), square(16.)));
        }
    });
    // The road: what happened, by the year.
    let pages = society.chronicle(npc);
    let skip = pages.len().saturating_sub(STOPS);
    panel.spawn(row(2.)).with_children(|r| {
        // Birth, and then the last of them.
        let stops = pages
            .iter()
            .enumerate()
            .filter(|(k, _)| *k == 0 || *k > skip);
        for (k, page) in stops {
            if k > 0 {
                r.spawn((
                    Node {
                        width: Val::Px(8.),
                        height: Val::Px(2.),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.55, 0.45, 0.30, 0.6)),
                ));
            }
            let what = if known { page.text(lang) } else { "?" };
            r.spawn((
                Stop(format!("{}: {what}", page.year)),
                Button,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|s| {
                s.spawn((Drawn(sign(page.chapter), Ink::Main), square(24.)));
                s.spawn(label(&page.year.to_string(), 10., Ink::Faint));
            });
        }
    });
    panel.spawn((
        Says(says.clone()),
        Node {
            max_width: Val::Px(430.),
            ..default()
        },
        label(&says, 13., Ink::Main),
        TextLayout::new_with_justify(JustifyText::Center),
    ));
    Some(())
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)] // Bevy system parameters
pub(super) fn show(
    mut commands: Commands,
    talk: Res<Talk>,
    folk: Option<Res<folk::Folk>>,
    mut nodes: Query<(
        Entity,
        &Bit,
        Option<&mut Visibility>,
        Option<&mut Drawn>,
        Option<&mut Text>,
    )>,
    stops: Query<(&Interaction, &Stop)>,
    mut says: Query<(&Says, &mut Text), Without<Bit>>,
    mut drawn: Local<Option<(CharacterId, i64, bool, usize)>>,
) {
    let scene = folk
        .as_ref()
        .zip(talk.session.as_ref())
        .filter(|(_, s)| !s.leaving && talk.film < 1. && talk.depth > 0.5);
    let grace = scene.and_then(|(folk, s)| {
        let society = &folk.society;
        let left = s.conversation.grace(society)?;
        let npc = society.get(&s.conversation.npc)?;
        Some((left, society.form_of(npc).get(society.lang)))
    });
    let tree = scene.filter(|_| talk.tree).map(|(folk, s)| {
        let (npc, me) = (&s.conversation.npc, &s.conversation.player);
        let bond = folk.society.get(npc).and_then(|p| p.bonds.get(me));
        let known = bond.is_some_and(|b| b.familiarity >= KNOWN || b.kin.is_some());
        let alive = folk.society.people.len();
        (folk, npc, (folk.society.day, known, alive))
    });
    for (e, bit, seen, mut sign, text) in &mut nodes {
        match bit {
            Bit::Tree => {
                if let Some(mut v) = seen {
                    v.set_if_neq(if tree.is_some() {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    });
                }
                let Some((folk, npc, (day, known, n))) = tree else {
                    continue;
                };
                let key = (npc.clone(), day, known, n);
                if drawn.as_ref() != Some(&key) {
                    commands.entity(e).despawn_related::<Children>();
                    commands.entity(e).with_children(|panel| {
                        draws(panel, &folk.society, npc, known);
                    });
                    *drawn = Some(key);
                }
            }
            Bit::Opens => {
                if let Some(mut v) = seen {
                    v.set_if_neq(if scene.is_some() {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    });
                }
            }
            Bit::Court => {
                if let Some(mut v) = seen {
                    v.set_if_neq(if grace.is_some() {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    });
                }
            }
            Bit::Form => {
                if let Some(((_, form), mut t)) = grace.zip(text)
                    && t.0 != form
                {
                    form.clone_into(&mut t.0);
                }
            }
            Bit::Slip(k) => {
                if let Some(((left, _), d)) = grace.zip(sign.as_mut()) {
                    let ink = if (*k as f32) < (left * 5.).ceil() {
                        Ink::Accent
                    } else {
                        Ink::Faint
                    };
                    if d.1 != ink {
                        d.1 = ink;
                    }
                }
            }
        }
    }
    if tree.is_some() {
        let over = stops.iter().find(|(i, _)| **i != Interaction::None);
        for (own, mut t) in &mut says {
            let want = over.map_or(&own.0, |(_, s)| &s.0);
            if &t.0 != want {
                want.clone_into(&mut t.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use chronicles_mind::culture::CultureKey;
    use chronicles_mind::era::Era;

    #[test]
    fn everybody_can_be_drawn_with_their_family() {
        for era in [Era::Paleolithic, Era::Classical, Era::Medieval] {
            let s =
                chronicles_mind::Society::generate(5, era, CultureKey::RiverCurrent, 24, Lang::Id);
            let mut world = World::new();
            for p in &s.people {
                for known in [true, false] {
                    let (s, id) = (s.clone(), p.id.clone());
                    world
                        .run_system_once(move |mut commands: Commands| {
                            commands.spawn(Node::default()).with_children(|panel| {
                                assert!(draws(panel, &s, &id, known).is_some());
                            });
                        })
                        .unwrap();
                }
            }
            let faces = world
                .query::<&Drawn>()
                .iter(&world)
                .filter(|d| matches!(d.0, Sign::Man | Sign::Woman))
                .count();
            // Themselves, both parents and two of the grandparents at least.
            assert!(faces >= s.people.len() * 2 * 5, "{era:?} {faces}");
        }
    }
}
