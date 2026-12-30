//! Three lines to choose from, for whoever does not want to type. The voice
//! writes them to what was just said while the answer is still being spoken;
//! without a voice, or when it is too slow, the mind has some of its own.
use super::*;

/// How long the voice is waited for once they have said what they had to say.
const WAITS: f32 = 2.5;
const LINES: usize = chronicles_mind::dialogue::options::OPTIONS;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Choice {
    pub shown: String,
    pub said: String,
}

#[derive(Default)]
pub(super) struct Quick {
    /// Whom they are said to, and after how many lines.
    after: Option<(usize, usize)>,
    asked: Option<Ticket>,
    since: f32,
    lines: Vec<Choice>,
}

/// One of the rows, and the words on it.
#[derive(Component)]
pub(super) struct Row(pub usize);
#[derive(Component)]
pub(super) struct Words(usize);
#[derive(Component)]
pub(super) struct Number;

impl Session {
    /// It is the player's turn, and nothing else wants to be chosen.
    fn turn(&self) -> bool {
        self.waiting.is_none()
            && self.job.is_none()
            && !self.ended
            && !self.leaving
            && !self.reaching
            && self.work.is_empty()
            && self.map_offer.is_none()
            && self.barter.is_none()
            && self.log.last().is_none_or(|e| e.npc)
    }

    /// What can be chosen right now.
    pub(super) fn choices(&self) -> &[Choice] {
        let now = Some((self.partner, self.log.len()));
        if self.turn() && self.input.is_empty() && self.picks.after == now {
            &self.picks.lines
        } else {
            &[]
        }
    }

    /// `floor` is false while others talk. `fee` is what the one they talk
    /// to takes for treating the player's wounds.
    pub(super) fn offer(
        &mut self,
        society: &chronicles_mind::Society,
        speech: &Speech,
        floor: bool,
        fee: impl FnOnce() -> Option<u64>,
        dt: f32,
    ) {
        if !floor || !self.turn() {
            return;
        }
        let now = Some((self.partner, self.log.len()));
        if self.picks.after != now {
            self.picks = Quick {
                after: now,
                asked: speech.suggest(society, &self.conversation),
                ..default()
            };
        }
        if !self.picks.lines.is_empty() || self.log.last().is_some_and(|e| !e.done()) {
            return;
        }
        let q = &mut self.picks;
        q.since += dt;
        let written = q.asked.and_then(|t| speech.suggested(t));
        if written.is_none() && q.asked.is_some() && q.since < WAITS {
            return;
        }
        let mut lines = written.unwrap_or_default();
        for own in self.conversation.own_options(society) {
            if lines.len() < LINES && !lines.contains(&own) {
                lines.push(own);
            }
        }
        q.lines = lines
            .into_iter()
            .map(|l| plain(&l))
            .filter(|l| !l.trim().is_empty())
            .map(|l| Choice {
                shown: l.clone(),
                said: l,
            })
            .collect();
        if let Some(fee) = fee() {
            let said = society.lang.pick("Please treat my wounds.", "Tolong obati lukaku.");
            q.lines.insert(
                0,
                Choice {
                    shown: match society.lang {
                        Lang::Id => format!("{said} ({fee} koin)"),
                        Lang::En => format!("{said} ({fee} coins)"),
                    },
                    said: said.to_owned(),
                },
            );
        }
        q.lines.truncate(LINES);
    }
}

/// The rows, between what is said and what is typed.
pub(super) fn rows(panel: &mut ChildSpawnerCommands) {
    for k in 0..LINES {
        panel
            .spawn((
                Row(k),
                Button,
                Node {
                    width: Val::Percent(100.),
                    padding: UiRect::axes(Val::Px(8.), Val::Px(4.)),
                    column_gap: Val::Px(9.),
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.)),
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(Color::NONE),
                BorderColor(Color::NONE),
                BorderRadius::all(Val::Px(9.)),
            ))
            .with_children(|row| {
                row.spawn((
                    Number,
                    Text::new((k + 1).to_string()),
                    look::font(11.),
                    TextColor(Color::NONE),
                ));
                row.spawn((
                    Words(k),
                    Text::new(""),
                    look::font(14.),
                    TextColor(Color::NONE),
                ));
            });
    }
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub(super) fn show(
    talk: Res<Talk>,
    blade: Res<blade::Blade>,
    mut rows: Query<(
        &Row,
        &Interaction,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut words: Query<(&Words, &mut Text, &mut TextColor), Without<Number>>,
    mut numbers: Query<&mut TextColor, With<Number>>,
) {
    let choices = talk
        .session
        .as_ref()
        .filter(|_| blade.menu.is_none())
        .map_or(&[][..], |s| s.choices());
    let k = look::ease(talk.depth) * (1. - look::ease(talk.film));
    for (row, over, mut node, mut back, mut edge) in &mut rows {
        let display = if row.0 < choices.len() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if display == Display::None {
            continue;
        }
        let lit = if *over == Interaction::None { 0. } else { 1. };
        back.set_if_neq(BackgroundColor(look::ACCENT.with_alpha(k * (0.07 + 0.17 * lit))));
        edge.set_if_neq(BorderColor(look::ACCENT.with_alpha(k * (0.26 + 0.6 * lit))));
    }
    if choices.is_empty() {
        return;
    }
    for (at, mut text, mut color) in &mut words {
        if let Some(choice) = choices.get(at.0) {
            if text.0 != choice.shown {
                text.0.clone_from(&choice.shown);
            }
            color.set_if_neq(TextColor(look::PAPER.with_alpha(k)));
        }
    }
    for mut color in &mut numbers {
        color.set_if_neq(TextColor(look::ACCENT.with_alpha(k)));
    }
}
