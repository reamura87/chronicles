//! Optional rehearsals in debug 001 (staged offer) and 002 (live group dialogue).
use super::*;
mod trio;
use chronicles_motion::{
    math::{smooth, swell},
    person::Reach,
};
pub(super) use trio::{Attention, Exchange, Trio, sync};

pub(crate) fn enabled(args: impl IntoIterator<Item = impl AsRef<str>>) -> bool {
    let (mut village, mut preview) = (false, false);
    for arg in args {
        match arg.as_ref() {
            "--debug-001" | "--debug-002" => village = true,
            "--cinematic-talk" => preview = true,
            _ => {}
        }
    }
    village && preview
}

pub(super) fn stage(engine: &mut SimulationEngine, c: &direct::Control, player: usize) -> usize {
    crate::settle_debug_village(engine);
    let _ = engine.relocate_debug(&direct::actor(player), GroundPoint { x: 0, z: 60 }, &c.area);
    let npc = if player == 1 { 0 } else { 1 };
    preview::place(
        engine,
        c,
        player,
        npc,
        &[(-9, -5), (10, 4), (4, -10), (0, 12)],
    );
    npc
}

fn rehearsal(app: &mut App, directory: &str) {
    app.insert_resource(save::Slot {
        directory: directory.into(),
        ..default()
    });
    app.init_resource::<Talk>()
        .add_systems(Startup, setup)
        .add_systems(Update, subtitles.after(super::converse));
    app.world_mut().resource_mut::<Talk>().cinematic = true;
}

pub(crate) fn install_group(app: &mut App) {
    rehearsal(app, "saves/rehearsal-002");
    app.world_mut().resource_mut::<Talk>().trio = Some(default());
}

pub(crate) fn install(
    app: &mut App,
    engine: &mut SimulationEngine,
    c: &direct::Control,
    player: usize,
) {
    let npc = stage(engine, c, player);
    rehearsal(app, "saves/rehearsal");
    let cargo = Job::new(engine, c, player, npc).map(|job| job.cargo);
    build::chores::rehearsal(app, cargo);
    println!("Cinematic · Enter untuk bicara · F2 untuk adegan pekerjaan · Esc untuk keluar");
}

pub(super) fn asks_for_work(line: &str, means: Option<hire::Means>) -> bool {
    use chronicles_mind::hire::{Wish, wish};
    match means {
        Some(hire::Means::Work) => true,
        Some(hire::Means::Take(_)) => false,
        None => {
            matches!(wish(line), Some(Wish::Ask(_)))
                || matches!(
                    line.trim_matches(|c: char| !c.is_alphanumeric())
                        .to_lowercase()
                        .as_str(),
                    "kerja"
                        | "pekerjaan"
                        | "ada kerja"
                        | "ada pekerjaan"
                        | "cari kerja"
                        | "ada kerjaan"
                )
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Beat {
    Ask,
    Smile,
    Offer,
    Load,
    Listen,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Job {
    pub beat: Beat,
    pub elapsed: f32,
    /// Time since the voice reached the phrase naming the crates.
    pub reveal: Option<f32>,
    /// Stationary feet marks. A reach should not move its own target.
    step: Vec3,
    pub cargo: Vec3,
    can_step: bool,
}

const DIRECTIONS: &str = "Tolong bantu angkat barang. Petinya ada di sana.";

impl Job {
    pub fn new(
        engine: &SimulationEngine,
        c: &direct::Control,
        me: usize,
        npc: usize,
    ) -> Option<Self> {
        let point = |i| {
            let p = c.local(engine.world().spatial_state(&direct::actor(i))?.position());
            Some(Vec3::new(p.x, c.ground_y(p.x, p.y), p.y))
        };
        let [a, b] = [point(me)?, point(npc)?];
        let axis = (b - a).with_y(0.).try_normalize()?;
        let right = axis.cross(Vec3::Y);
        let mid = a.lerp(b, 0.5);
        // Keep the props outside the actors' corridor, on dry, open land.
        let cargo = [2.8, -2.8, 3.5, -3.5]
            .into_iter()
            .flat_map(|distance| {
                [0.35, -0.6, 1.2].map(|along| mid + right * distance + axis * along)
            })
            .find(|&at| {
                let ground = c.ground_y(at.x, at.z);
                [
                    Vec3::ZERO,
                    Vec3::X * 0.36,
                    -Vec3::X * 0.85,
                    Vec3::Z * 0.45,
                    -Vec3::Z * 0.4,
                ]
                .into_iter()
                .all(|by| {
                    let p = at + by;
                    together::footing(Some(c), p) && (c.ground_y(p.x, p.z) - ground).abs() < 0.20
                }) && !look::hidden(c, mid, at)
            })?;
        let cargo = cargo.with_y(c.ground_y(cargo.x, cargo.z));
        let near = a + axis * 0.43;
        let can_step = (a.y - b.y).abs() < 0.19
            && [near, b.lerp(near, 0.5)]
                .into_iter()
                .all(|at| together::footing(Some(c), at));
        Some(Self {
            beat: Beat::Ask,
            elapsed: 0.,
            reveal: None,
            step: (near - b).with_y(0.),
            cargo,
            can_step,
        })
    }

    pub fn begin(self, s: &mut Session, line: String, folk: &folk::Folk, player: usize) {
        s.log.push(Entry::said(line));
        s.voice_question(folk, player);
        s.speaking = 0.25;
        s.work.clear();
        s.reaching = false;
        s.quiet = 0.;
        s.preview = None;
        s.job = Some(self);
    }

    fn line(s: &mut Session, text: &str, cue: Cue) {
        let mut entry = Entry::said(text.to_owned());
        entry.npc = true;
        entry.shown = 0.;
        entry.marks.push((
            0,
            Mark {
                cue,
                strength: 1.,
                pause: 0.,
                voiced: false,
            },
        ));
        s.log.push(entry);
        s.quiet = 0.;
    }

    pub fn advance(&mut self, s: &mut Session, dt: f32) {
        if s.leaving {
            return;
        }
        self.elapsed += dt;
        let finished = s.log.last().is_none_or(Entry::done) && s.quiet > 0.12;
        if self.beat == Beat::Ask && !finished {
            // Keep the question active until the decoder acknowledges its last sound.
            s.speaking = 0.25;
        }
        if self.beat == Beat::Load {
            if let Some(t) = &mut self.reveal {
                *t += dt;
            } else if self.elapsed >= 1.2
                && s.log.last().is_some_and(|line| {
                    let start = DIRECTIONS.find("Petinya").unwrap_or(DIRECTIONS.len());
                    line.shown >= DIRECTIONS[..start].chars().count() as f32 || line.done()
                })
            {
                self.reveal = Some(0.);
            }
        }
        let next = match self.beat {
            Beat::Ask if finished && self.elapsed >= 1.15 => {
                s.speaking = 0.;
                s.asker = None;
                s.preview = Some((Cue::Smile, 0));
                s.preview_started = s.age;
                Beat::Smile
            }
            Beat::Smile if self.elapsed >= 0.85 => {
                Self::line(s, "Kebetulan, ada pekerjaan untukmu.", Cue::Smile);
                Beat::Offer
            }
            Beat::Offer if finished && self.elapsed >= 2.5 => {
                s.preview = None;
                Self::line(s, DIRECTIONS, Cue::Grateful);
                Beat::Load
            }
            Beat::Load if finished && self.reveal.is_some_and(|t| t >= 1.3) => Beat::Listen,
            Beat::Listen if self.elapsed > 1.56 => {
                s.leaving = true;
                return;
            }
            _ => return,
        };
        self.elapsed = 0.;
        self.beat = next;
    }

    fn attention(&self, player: bool, torso: bool) -> f32 {
        // The eyes find the object first. The listener waits until the arm
        // has started to rise. Both keep their feet on their own marks.
        let lag = if player { 0.51 } else { 0. } + if torso { 0.19 } else { 0. };
        let span = if torso { 0.56 } else { 0.32 };
        match self.beat {
            Beat::Load => smooth((self.elapsed - lag) / span),
            Beat::Listen => 1. - smooth((self.elapsed - 0.40 * lag) / span),
            _ => 0.,
        }
    }
}

pub(crate) fn cargo(talk: &Talk) -> Option<Vec3> {
    Some(talk.session.as_ref()?.job?.cargo)
}

impl Session {
    pub(super) fn voice_question(&mut self, folk: &folk::Folk, player: usize) {
        let id = folk.mind(player);
        self.asker = folk.society.get(id).map(|p| {
            voice::Speaker::new(
                folk.society.seed,
                &id.0,
                p.sex == chronicles_mind::soul::Sex::Male,
            )
            .aged(p.age(folk.society.date) as f32)
        });
        if let Some(line) = self.log.last_mut().filter(|e| !e.npc) {
            line.shown = 0.;
        }
    }

    pub(super) fn resident_frame(&self) -> Option<voice::Frame> {
        self.narration.current().filter(|_| self.asker.is_none())
    }
}

/// The NPC takes one short step to reach the near shoulder. The player's
/// eyes follow the pointing hand before their stance turns to the load.
pub(super) fn direct(
    s: &Session,
    d: &mut figure::Direction,
    player: bool,
    me: stage::Stand,
    npc: stage::Stand,
    shoulder: Vec3,
) {
    let Some(job) = s.job.as_ref() else { return };
    if d.down.is_some() || d.cough.is_some() || d.fights {
        return;
    }
    let t = job.elapsed;
    let other = if player { npc } else { me };
    let here = if player { me } else { npc };
    let anchor = job.cargo + Vec3::Y * 0.68;
    let watch = job.attention(player, false);
    let turn = job.attention(player, true);
    let close = if job.can_step && job.beat == Beat::Offer {
        swell(t, 0., 0.54, 1.92, 0.56)
    } else {
        0.
    };
    d.awake = true;
    d.yields = true;
    d.aside = if player { Vec3::ZERO } else { job.step * close };
    d.look = Some(other.eyes.lerp(anchor, watch));
    let toward = (other.at - here.at).with_y(0.).normalize_or(Vec3::Z);
    let point = (anchor - here.at).with_y(0.).normalize_or(toward);
    d.toward = Some(here.at + toward.lerp(point, if player { 0.65 * turn } else { 0.92 * turn }));
    d.act = None;
    d.neural = None;
    if matches!(job.beat, Beat::Load | Beat::Listen) {
        let shift = match (job.beat, player) {
            (Beat::Load, true) => 0.53,
            (Beat::Listen, true) => 0.18,
            _ => 0.03,
        };
        d.blink = d.blink.max(0.82 * figure::closure(t - shift));
    }
    if player {
        if job.beat == Beat::Ask
            && let Some(line) = s.log.last()
        {
            let progress = line.shown / line.letters().max(1.);
            let lift = swell(progress, 0., 0.24, 0.78, 0.22);
            d.mood.brow += 0.33 * lift;
            d.mood.head.z -= 0.17 * lift;
            d.bearing.toward += 0.24 * lift;
            if progress < 0.90 && t < 2.25 {
                d.reach = Some(Reach::Ask { progress });
            }
        }
        if job.beat == Beat::Offer && job.can_step {
            let tap = swell(t, 1.03, 0.15, 1.24, 0.20) + swell(t, 1.48, 0.14, 1.69, 0.27);
            d.mood.head.z += 0.12 * tap;
            d.mood.squint += 0.09 * tap;
            d.bearing.toward -= 0.18 * tap;
            d.bearing.droop += 0.14 * tap;
            d.mood.smile += 0.26 * swell(t, 1.06, 0.55, 2.14, 0.36);
        }
        if job.beat == Beat::Listen {
            let nod = swell(t, 0.46, 0.26, 0.75, 0.38);
            d.mood.head.x += 0.43 * nod - 0.08 * swell(t, 1., 0.15, 1.2, 0.24);
            d.mood.smile += 0.48 * smooth((t - 0.33) / 0.52);
            d.bearing.toward += 0.28 * nod;
        }
    } else {
        if job.beat == Beat::Smile {
            let rise = smooth(t / 0.49);
            d.mood.smile = d.mood.smile.max(0.94 * rise);
            d.mood.dimple += 0.27 * rise;
            d.mood.squint += 0.16 * rise;
            d.mood.brow += 0.20 * swell(t, 0., 0.25, 0.30, 0.46);
            d.mood.head.z += 0.12 * rise;
        }
        if job.beat == Beat::Offer {
            d.mood.smile = d.mood.smile.max(0.63);
            d.mood.head.z += 0.12 * (1. - smooth(t / 0.5));
            if job.can_step {
                let glance = swell(t, 0.40, 0.21, 0.77, 0.33);
                d.look = Some(other.eyes.lerp(shoulder, glance * 0.72));
            }
        }
        if job.beat == Beat::Offer
            && job.can_step
            && (0.57..1.88).contains(&t)
            && (npc.at - me.at).xz().length() < 0.83
        {
            d.reach = Some(Reach::Pat {
                shoulder,
                seconds: t - 0.57,
            });
            d.bearing.droop -= 0.12;
        }
        if job.beat == Beat::Load && t > 0.46 && job.reveal.is_none_or(|after| after < 0.35) {
            d.reach = Some(Reach::Point(anchor));
        }
    }
}

#[derive(Component)]
struct Subtitle;
/// The black above and below.
#[derive(Component)]
struct Bar;
/// How much of the height of the window each of them takes.
const BAR: f32 = 6.5;
#[derive(Component)]
struct Words;
#[derive(Component)]
struct SpeakerName;
#[derive(Component)]
struct DialogueText;

fn setup(mut commands: Commands) {
    commands
        .spawn((
            Subtitle,
            Visibility::Hidden,
            GlobalZIndex(42),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                height: Val::Percent(100.),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::FlexEnd,
                padding: UiRect::bottom(Val::Vh(9.)),
                ..default()
            },
        ))
        .with_children(|root| {
            for top in [true, false] {
                root.spawn((
                    Bar,
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.),
                        height: Val::Vh(0.),
                        top: if top { Val::Px(0.) } else { Val::Auto },
                        bottom: if top { Val::Auto } else { Val::Px(0.) },
                        ..default()
                    },
                    BackgroundColor(Color::BLACK),
                ));
            }
            root.spawn((
                Words,
                Node {
                    padding: UiRect::axes(Val::Px(22.), Val::Px(9.)),
                    max_width: Val::Percent(86.),
                    align_items: AlignItems::Center,
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(3.),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.018, 0.023, 0.027, 0.74)),
                BorderRadius::all(Val::Px(6.)),
            ))
            .with_children(|column| {
                column.spawn((
                    SpeakerName,
                    Text::default(),
                    TextColor(Color::srgb(1., 0.81, 0.52)),
                    TextFont::from_font_size(20.),
                ));
                column.spawn((
                    DialogueText,
                    Text::default(),
                    TextColor(Color::WHITE),
                    TextLayout::new_with_justify(JustifyText::Center),
                    TextFont::from_font_size(28.),
                ));
            });
        });
}

/// The ordinary game is played like this as well: whoever speaks has the
/// picture to themselves, and what is said stands below it. The staged offer
/// of work belongs to the rehearsal alone.
pub(crate) fn everywhere(app: &mut App) {
    app.init_resource::<Talk>();
    let mut talk = app.world_mut().resource_mut::<Talk>();
    if talk.cinematic {
        return;
    }
    talk.cinematic = true;
    talk.trio = Some(default());
    app.add_systems(Startup, setup)
        .add_systems(Update, subtitles.after(super::converse));
}

pub(super) fn subtitled(talk: &Talk) -> bool {
    talk.cinematic
        // One wants to see both of them when somebody bows.
        && talk.bow.is_none()
        // Help stays where it can be read.
        && talk.session.as_ref().filter(|s| !s.grave).is_some_and(|s| {
            s.job.is_some()
                || (!s.reaching
                    && !talk.debug
                    && if talk.companions.is_empty() {
                        s.input.is_empty()
                            && (s.speaking > 0. || s.working() || s.speaking_line().is_some())
                    } else {
                        talk.trio.as_ref().is_some_and(|trio| {
                            talk.floor == GroupFloor::NpcBanter
                                || s.working()
                                || s.speaking_line().is_some()
                                || !talk.queue.is_empty()
                                || (!s.ended && s.work.is_empty() && trio.quiet < 1.30)
                        })
                    })
        })
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn subtitles(
    talk: Res<Talk>,
    (player, blade): (Res<market::Player>, Res<blade::Blade>),
    mut cached: Local<Option<(usize, String)>>,
    mut panel: Single<&mut Visibility, With<Subtitle>>,
    mut caption_box: Single<&mut Visibility, (With<Words>, Without<Subtitle>)>,
    mut bars: Query<&mut Node, With<Bar>>,
    mut names: Query<&mut Text, With<SpeakerName>>,
    mut lines: Query<&mut Text, (With<DialogueText>, Without<SpeakerName>)>,
) {
    let tall = BAR * smooth(talk.film);
    for mut bar in &mut bars {
        if bar.height != Val::Vh(tall) {
            bar.height = Val::Vh(tall);
        }
    }
    let Some(s) = talk.session.as_ref().filter(|_| talk.film > 0.) else {
        panel.set_if_neq(Visibility::Hidden);
        return;
    };
    panel.set_if_neq(if s.leaving {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    });
    if cached.as_ref().is_none_or(|(i, _)| *i != player.index) {
        *cached = Some((player.index, roster::name(player.index)));
    }
    let me = cached.as_ref().unwrap().1.as_str();
    let (name, words) = if !s.input.is_empty() {
        // During a quick hand-off the input stays in the caption area.
        // If the player pauses to compose, the full controls come back.
        let start = s
            .input
            .char_indices()
            .rev()
            .nth(85)
            .map_or(0, |(byte, _)| byte);
        ("Enter untuk mengirim", &s.input[start..])
    } else if let Some(line) = s.log.last().filter(|e| {
        !matches!(s.job.map(|j| j.beat), Some(Beat::Smile | Beat::Listen))
            && talk
                .trio
                .as_ref()
                .is_none_or(|trio| !e.done() || trio.quiet < 0.36)
    }) {
        (if line.npc { s.name.as_str() } else { me }, caption(line))
    } else {
        ("", "")
    };
    let words = if blade.menu.is_some() || !subtitled(&talk) {
        ""
    } else if words.is_empty() || s.asker.is_none() && s.thinking().is_some_and(|t| t > 0.7) {
        s.thinking().filter(|t| *t > 0.7).map_or("", look::dots)
    } else {
        words
    };
    caption_box.set_if_neq(if words.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    });
    for mut text in &mut names {
        if text.0 != name {
            text.0.clear();
            text.0.push_str(name);
        }
    }
    for mut text in &mut lines {
        if text.0 != words {
            text.0.clear();
            text.0.push_str(words);
        }
    }
}

// Bound the visible text of an ordinary reply to the phrase being delivered.
fn caption(line: &Entry) -> &str {
    let mut first = 0;
    let mut count = 0;
    for (i, (byte, c)) in line.text.char_indices().enumerate() {
        count += 1;
        if byte + c.len_utf8() < line.text.len()
            && ((count >= 72 && c.is_whitespace()) || (count >= 24 && matches!(c, '.' | '!' | '?')))
        {
            let end = byte + c.len_utf8();
            if line.shown < (i + 1) as f32 {
                return line.text[first..end].trim();
            }
            first = end;
            count = 0;
        }
    }
    line.text[first..].trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_start_and_other_scenarios_do_not_opt_in() {
        assert!(!enabled(["--debug-001"]));
        assert!(!enabled(["--cinematic-talk"]));
        assert!(!enabled(["--debug-004", "--cinematic-talk"]));
        assert!(enabled(["--cinematic-talk", "--debug-001"]));
        assert!(!enabled(["--debug-002"]));
        assert!(enabled(["--debug-002", "--cinematic-talk"]));
        assert!(asks_for_work("Ada pekerjaan untukku?", None));
        assert!(asks_for_work("pekerjaan", None));
        assert!(!asks_for_work("Aku berhenti kerja.", None));
        assert!(!asks_for_work("Selamat sore.", None));
    }

    #[test]
    fn captions_switch_on_spoken_characters_even_with_multibyte_text() {
        let mut reply = Entry::said("Bawa buah ini ke kafe André. Aku menunggu di sini.".into());
        reply.npc = true;
        reply.shown = 0.;
        assert_eq!(caption(&reply), "Bawa buah ini ke kafe André.");
        reply.shown = "Bawa buah ini ke kafe André.".chars().count() as f32;
        assert_eq!(caption(&reply), "Aku menunggu di sini.");
    }

    #[test]
    fn listener_follows_the_point_and_then_returns() {
        let mut job = Job {
            beat: Beat::Load,
            elapsed: 0.32,
            reveal: None,
            step: Vec3::ZERO,
            cargo: Vec3::Z,
            can_step: true,
        };
        assert!(job.attention(false, false) > job.attention(false, true));
        assert_eq!(job.attention(true, false), 0.);
        job.elapsed = 0.68;
        assert!(job.attention(true, false) > job.attention(true, true));
        job.elapsed = 1.4;
        assert_eq!(job.attention(true, true), 1.);
        job.beat = Beat::Listen;
        assert_eq!(job.attention(true, true), 0.);
        assert_eq!(job.attention(false, false), 0.);
    }
}
