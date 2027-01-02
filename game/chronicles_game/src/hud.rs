//! What the player sees while playing, told in pictures.
//!
//! Work shows as a wheel that hangs in the air above the tree or the rock it
//! is done on. Smaller wheels in the corner say how hungry, thirsty and tired
//! the player is, things that are gained fly up, and on the first night a
//! picture says what to look for next and where.
use bevy::asset::weak_handle;
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};
use chronicles_core::BiologicalNeedKind;
use chronicles_mind::era::Age;
use inventory::ItemKind;
use skin::{Drawn, Ink, Shows, Sign, Tone};

use super::*;

/// How many slices a wheel is cut into, however many blows it takes.
const SLICES: f32 = 12.;
const WHEEL: f32 = 104.;
/// Metres at which the wheel over a thing is gone.
const AWAY: f32 = 9.;
const SMALL: f32 = 62.;
/// Seconds a finished wheel stays to be seen.
const LINGERS: f32 = 0.55;

const SHADER: Handle<Shader> = weak_handle!("5d0f3f5e-62b1-4c5e-9a39-4d6c0a8f7b21");

/// What the shader reads. The derive leaves checks behind that nothing calls.
mod look {
    #![allow(dead_code)]
    use super::*;

    #[derive(Clone, Copy, Default, PartialEq, ShaderType)]
    pub struct Look {
        pub first: Vec4,
        pub last: Vec4,
        pub empty: Vec4,
        pub disc: Vec4,
        pub ink: Vec4,
        /// How full, how many slices, how much it glows, how rough it is drawn.
        pub state: Vec4,
    }
}
use look::Look;

#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct Wheel {
    #[uniform(0)]
    look: Look,
}

impl UiMaterial for Wheel {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

impl Look {
    fn new(age: Age, fill: f32, glow: f32, low: bool) -> Self {
        let v = |r: f32, g: f32, b: f32, a: f32| Color::srgba(r, g, b, a).to_linear().to_vec4();
        let (mut first, mut last, empty, disc, ink, rough) = match age {
            Age::Stone => (
                v(0.86, 0.36, 0.16, 1.),
                v(0.98, 0.80, 0.40, 1.),
                v(0.55, 0.54, 0.50, 0.42),
                v(0.15, 0.155, 0.165, 0.86),
                v(0.93, 0.92, 0.86, 0.95),
                1.,
            ),
            Age::Classical => (
                v(0.68, 0.20, 0.10, 1.),
                v(0.90, 0.60, 0.18, 1.),
                v(0.55, 0.40, 0.22, 0.45),
                v(0.89, 0.78, 0.56, 0.93),
                v(0.27, 0.16, 0.09, 0.95),
                0.25,
            ),
            Age::Medieval => (
                v(0.60, 0.09, 0.08, 1.),
                v(0.88, 0.66, 0.24, 1.),
                v(0.42, 0.32, 0.22, 0.45),
                v(0.92, 0.86, 0.72, 0.94),
                v(0.25, 0.15, 0.09, 1.),
                0.,
            ),
        };
        if low {
            first = v(0.85, 0.10, 0.07, 1.);
            last = first;
        }
        Self {
            first,
            last,
            empty,
            disc,
            ink,
            state: Vec4::new(fill, SLICES, glow, rough),
        }
    }
}

/// The picture in the middle of a wheel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    Item(ItemKind),
    Sign(Sign),
}

/// What has to be pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Click,
    Key(&'static str),
    /// It goes on by itself.
    Nothing,
}

/// What the player could do or is doing right here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    /// Above the thing, where the wheel hangs.
    pub at: Vec3,
    pub face: Face,
    /// From nothing to one.
    pub done: f32,
    pub press: Press,
    /// The tool in the picture is missing.
    pub lacks: bool,
    /// It can also be dragged along.
    pub drags: bool,
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut().resource_mut::<Assets<Shader>>().insert(
            SHADER.id(),
            Shader::from_wgsl(include_str!("hud/wheel.wgsl"), "chronicles_wheel.wgsl"),
        );
        app.add_plugins(UiMaterialPlugin::<Wheel>::default())
            .add_systems(Startup, spawn)
            .add_systems(
                PostUpdate,
                (follow, feel, seek, gains, tell, greet)
                    .before(bevy::ui::UiSystem::Prepare)
                    .run_if(resource_exists::<direct::Control>),
            );
    }
}

#[derive(Component)]
struct WorkWheel;
#[derive(Component)]
struct WorkFace;
#[derive(Component)]
struct WorkCross;
#[derive(Component)]
struct WorkMouse;
#[derive(Component)]
struct WorkKey;
#[derive(Component)]
struct WorkLetter;
#[derive(Component)]
struct WorkDrag;

#[derive(Component)]
struct Needs;
/// Food, water and sleep, and the wind of somebody who runs.
#[derive(Component)]
struct Need(usize);

#[derive(Component)]
struct Goal;
#[derive(Component)]
struct GoalNeed(usize);
#[derive(Component)]
struct GoalCount(usize);
#[derive(Component)]
struct GoalMakes;
#[derive(Component)]
struct GoalWanted;
#[derive(Component)]
struct GoalArrow;
#[derive(Component)]
struct GoalFar;
#[derive(Component)]
struct GoalWay;
/// The key that makes it, once everything is there.
#[derive(Component)]
struct GoalKey;
#[derive(Component)]
struct GoalLetter;

#[derive(Component)]
struct Gains;
/// Something gained on its way up.
#[derive(Component)]
struct Gain(f32);

#[derive(Component)]
struct Word;
#[derive(Component)]
struct WordText;

fn square(side: f32) -> Node {
    Node {
        width: Val::Px(side),
        height: Val::Px(side),
        ..default()
    }
}

fn middle() -> Node {
    Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

fn line(gap: f32) -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: Val::Px(gap),
        ..default()
    }
}

fn write(size: f32, ink: Ink) -> impl Bundle {
    (
        Text::new(""),
        TextFont {
            font_size: size,
            ..default()
        },
        ink,
    )
}

fn shows(item: ItemKind) -> Shows {
    Shows { item, pale: false }
}

fn spawn(mut commands: Commands, mut wheels: ResMut<Assets<Wheel>>) {
    commands
        .spawn((
            WorkWheel,
            Node {
                position_type: PositionType::Absolute,
                ..square(WHEEL)
            }
            .centred(),
            MaterialNode(wheels.add(Wheel::default())),
            Visibility::Hidden,
            GlobalZIndex(21),
            Name::new("WorkWheel"),
        ))
        .with_children(|wheel| {
            wheel.spawn((WorkFace, square(46.)));
            wheel.spawn((
                WorkCross,
                Drawn(Sign::Cross, Ink::Bad),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(WHEEL * 0.5 - 23.),
                    top: Val::Px(WHEEL * 0.5 - 23.),
                    ..square(46.)
                },
                Visibility::Hidden,
            ));
            // What to press hangs from its rim.
            wheel
                .spawn((
                    WorkKey,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(WHEEL * 0.5 - 14.),
                        top: Val::Px(WHEEL - 16.),
                        ..square(28.)
                    }
                    .centred(),
                    BorderRadius::all(Val::Px(7.)),
                    Tone::Cap,
                ))
                .with_children(|key| {
                    key.spawn((WorkMouse, Drawn(Sign::Mouse, Ink::Main), square(24.)));
                    key.spawn((WorkLetter, write(15., Ink::Main)));
                });
            wheel
                .spawn((
                    WorkDrag,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(WHEEL - 6.),
                        top: Val::Px(WHEEL * 0.5 - 16.),
                        padding: UiRect::axes(Val::Px(8.), Val::Px(3.)),
                        ..line(3.)
                    },
                    BorderRadius::all(Val::Px(7.)),
                    Tone::Cap,
                ))
                .with_children(|key| {
                    key.spawn((Drawn(Sign::Hand, Ink::Main), square(24.)));
                    key.spawn((Text::new("G"), Ink::Main));
                });
        });
    // Films go without it, unless it is what they are to show.
    if talk::films() && std::env::var_os("CHRONICLES_FILM_WHEELS").is_none() {
        return;
    }
    commands
        .spawn((
            Needs,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(14.),
                bottom: Val::Px(14.),
                ..line(6.)
            },
            GlobalZIndex(20),
        ))
        .with_children(|row| {
            for k in 0..4 {
                let mut need = row.spawn((
                    Need(k),
                    square(SMALL).centred(),
                    MaterialNode(wheels.add(Wheel::default())),
                ));
                need.with_children(|n| {
                    match k {
                        0 => n.spawn((shows(ItemKind::Meal), square(29.))),
                        1 => n.spawn((Drawn(Sign::Water, Ink::Main), square(27.))),
                        2 => n.spawn((Drawn(Sign::Sleep, Ink::Main), square(27.))),
                        _ => n.spawn((Drawn(Sign::Run, Ink::Main), square(29.))),
                    };
                });
            }
        });
    if terrain::solo() {
        spawn_goal(&mut commands);
    }
    commands.spawn((
        Gains,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.),
            height: Val::Percent(100.),
            ..default()
        },
        GlobalZIndex(23),
    ));
    commands
        .spawn((
            Word,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.),
                bottom: Val::Px(34.),
                ..middle()
            },
            Visibility::Hidden,
            GlobalZIndex(22),
        ))
        .with_children(|w| {
            w.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(26.), Val::Px(16.)),
                    ..default()
                },
                Tone::Note,
            ))
            .with_child((WordText, write(14., Ink::Main)));
        });
}

/// What is made next, out of what, and where the next piece of it lies.
fn spawn_goal(commands: &mut Commands) {
    commands
        .spawn((
            Goal,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(14.),
                top: Val::Px(14.),
                padding: UiRect::axes(Val::Px(24.), Val::Px(20.)),
                ..line(6.)
            },
            Tone::Board,
            GlobalZIndex(20),
        ))
        .with_children(|goal| {
            for k in 0..3 {
                goal.spawn((
                    GoalNeed(k),
                    Node {
                        flex_direction: FlexDirection::Column,
                        ..middle()
                    },
                ))
                .with_children(|n| {
                    n.spawn((GoalNeed(k), shows(ItemKind::Stone), square(44.)));
                    n.spawn((GoalCount(k), write(12., Ink::Main)));
                });
            }
            goal.spawn((Drawn(Sign::Arrow, Ink::Accent), square(24.)));
            goal.spawn((GoalMakes, shows(ItemKind::Axe), square(56.)));
            goal.spawn((
                GoalKey,
                Node {
                    margin: UiRect::left(Val::Px(8.)),
                    ..square(28.)
                }
                .centred(),
                BorderRadius::all(Val::Px(7.)),
                Tone::Cap,
            ))
            .with_child((GoalLetter, write(15., Ink::Main)));
            goal.spawn((
                GoalWay,
                Node {
                    margin: UiRect::left(Val::Px(16.)),
                    ..line(3.)
                },
            ))
            .with_children(|way| {
                way.spawn((GoalArrow, Drawn(Sign::Arrow, Ink::Good), square(32.)));
                way.spawn((GoalWanted, shows(ItemKind::Branch), square(34.)));
                way.spawn((GoalFar, write(13., Ink::Faint)));
            });
        });
}

trait Centred {
    fn centred(self) -> Self;
}
impl Centred for Node {
    fn centred(self) -> Self {
        Self {
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..self
        }
    }
}

/// Something else has the screen.
#[derive(bevy::ecs::system::SystemParam)]
struct Busy<'w> {
    talk: Option<Res<'w, talk::Talk>>,
    editor: Option<Res<'w, studio::Editor>>,
    planner: Option<Res<'w, build::Planner>>,
    settings: Option<Res<'w, settings::Settings>>,
    creation: Option<Res<'w, creation::Creation>>,
    inventory: Option<Res<'w, inventory::Inventory>>,
    panel: Option<Res<'w, overlay::Panel>>,
}

impl Busy<'_> {
    fn is(&self) -> bool {
        self.talk.as_ref().is_some_and(|t| t.session.is_some())
            || self.editor.as_ref().is_some_and(|e| e.open)
            || self.planner.as_ref().is_some_and(|p| p.open)
            || self.settings.as_ref().is_some_and(|s| s.open)
            || self.creation.as_ref().is_some_and(|c| c.open)
            || self.inventory.as_ref().is_some_and(|i| i.busy())
    }

    /// The panel says the same in words.
    fn reads(&self) -> bool {
        self.is() || self.panel.as_ref().is_some_and(|p| p.shown)
    }
}

/// The wheel over the work, between one frame and the next.
#[derive(Default)]
struct Hang {
    aim: Option<Aim>,
    fill: f32,
    glow: f32,
    size: f32,
    /// Seconds it stays although the thing is gone.
    stays: f32,
    /// Seconds in which the last blow still counts.
    worked: f32,
    /// This one is finished and does not finish again.
    closed: bool,
    look: Look,
    /// Metres between the player and the thing.
    far: f32,
    /// The player walks off, and the thing is still there.
    strays: bool,
    /// Which side of the character it keeps to, and where it is on screen.
    side: f32,
    at: Option<Vec2>,
}

/// How large the wheel is from `far` metres away.
fn shrinks(far: f32) -> f32 {
    1. - 0.78 * terrain::smooth((far - 1.9) / (AWAY - 1.9))
}

/// Keep a wheel of this half width clear of the character, who takes up
/// `body` pixels from the middle to each side.
fn beside(spot: f32, character: f32, body: f32, half: f32, side: f32) -> f32 {
    let clear = character + side * (body + half + 8.);
    if side > 0. {
        spot.max(clear)
    } else {
        spot.min(clear)
    }
}

impl Hang {
    fn turn(&mut self, next: Option<Aim>, working: bool, far: f32, dt: f32) {
        // Out of reach is not out of sight: it grows small on the way.
        if next.is_some() {
            self.strays = false;
        } else if !self.strays {
            self.strays = far > self.far + 1e-3 && !working && self.size > 0.5 && self.stays <= 0.;
        }
        self.strays &= far < AWAY;
        self.far = far;
        let same = |a: &Aim, b: &Aim| a.at.distance_squared(b.at) < 0.25 && a.face == b.face;
        self.worked = if working { 0.35 } else { self.worked - dt };
        let working = self.worked > 0.;
        match (self.aim, next) {
            // It broke, fell or came off: the ring closes before it goes.
            (Some(old), next)
                if self.stays <= 0.
                    && !self.strays
                    && working
                    && !self.closed
                    && old.done > 0.
                    && next.is_none_or(|n| !same(&old, &n)) =>
            {
                self.aim = Some(Aim { done: 1., ..old });
                self.stays = LINGERS;
                self.closed = true;
                self.glow = 1.;
            }
            _ if self.stays > 0. => self.stays -= dt,
            (Some(old), Some(new)) => {
                if !same(&old, &new) {
                    self.fill = new.done;
                    self.size *= 0.6;
                } else if new.done > old.done + 0.2 {
                    self.glow = 1.;
                }
                self.aim = Some(new);
                self.closed = false;
            }
            (None, Some(new)) => {
                self.closed = false;
                self.fill = new.done;
                self.aim = Some(new);
            }
            (Some(_), None) if self.size < 0.03 => self.aim = None,
            _ => (),
        }
        let shown = next.is_some() || self.stays > 0. || self.strays;
        let done = self.aim.map_or(0., |a| a.done);
        self.fill += (done - self.fill) * (1. - (-dt * 14.).exp());
        self.glow = (self.glow - dt * 2.6).max(0.);
        let size = f32::from(u8::from(shown));
        self.size += (size - self.size) * (1. - (-dt * if shown { 13. } else { 20. }).exp());
    }
}

type Part<'w, 's, T, D> = Query<'w, 's, D, (With<T>, Without<WorkWheel>)>;

#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
fn follow(
    time: Res<Time>,
    busy: Busy,
    mut hang: Local<Hang>,
    yard: Option<Res<build::Yard>>,
    control: Res<direct::Control>,
    (timber, gear): (Option<Res<timber::Timber>>, Option<Res<gear::Gear>>),
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    camera: Query<(&Camera, &GlobalTransform), water_view::mirror::MainCamera>,
    mut wheels: ResMut<Assets<Wheel>>,
    mut wheel: Query<
        (
            &mut Node,
            &mut Transform,
            &mut Visibility,
            &MaterialNode<Wheel>,
        ),
        With<WorkWheel>,
    >,
    face: Part<WorkFace, (Entity, Option<&Shows>, Option<&Drawn>)>,
    mut parts: Query<
        (&mut Visibility, Has<WorkCross>, Has<WorkDrag>),
        (
            Or<(With<WorkCross>, With<WorkKey>, With<WorkDrag>)>,
            Without<WorkWheel>,
        ),
    >,
    mut mouse: Query<&mut Node, (With<WorkMouse>, Without<WorkWheel>)>,
    mut letter: Part<WorkLetter, &'static mut Text>,
    mut commands: Commands,
) {
    let Ok((mut node, mut place, mut seen, material)) = wheel.single_mut() else {
        return;
    };
    // A terrain survey can be kilometres from the player. Don't project
    // a pickup prompt from underfoot onto the mountaintop.
    if control.lies
        || control.wind.cold.collapsed
        || highlands::filming() && highlands::preview().aerial
    {
        seen.set_if_neq(Visibility::Hidden);
        return;
    }
    // Beside the dead `E` opens their bag, and nothing else.
    let robs = gear.is_some_and(|g| g.near.is_some());
    let dt = time.delta_secs().min(0.1);
    let id = direct::actor(player.index);
    let at = session.0.world().spatial_state(&id).map(|s| s.position());
    let aim = match (&timber, at) {
        (Some(t), Some(at)) if !busy.is() && !robs && !t.laid_by && control.rides.is_none() => t
            .aim(&session.0, &control, player.index, at)
            .or_else(|| site(&session.0, &control, player.index))
            .or_else(|| yard.as_ref().and_then(|y| y.aim)),
        _ => None,
    };
    let working = timber.as_ref().is_some_and(|t| t.at_work());
    let foot = at.map_or(Vec3::ZERO, |p| {
        let p = control.local(p);
        Vec3::new(p.x, control.floor(p.x, p.y, false), p.y)
    });
    let far = aim
        .or(hang.aim)
        .map_or(0., |a| a.at.xz().distance(foot.xz()));
    hang.turn(aim, working, far, dt);
    let see = |p: Vec3| {
        camera
            .iter()
            .find_map(|(c, t)| c.world_to_viewport(t, p).ok())
    };
    let spot = hang.aim.and_then(|a| see(a.at));
    let (Some(aim), Some(spot)) = (hang.aim, spot.filter(|_| hang.size > 0.03)) else {
        seen.set_if_neq(Visibility::Hidden);
        hang.at = None;
        return;
    };
    seen.set_if_neq(Visibility::Visible);
    let scale = hang.size * (1. + 0.20 * hang.glow) * shrinks(hang.far);
    let mut spot = spot;
    if let (Some(low), Some(high)) = (see(foot), see(foot + Vec3::Y * 1.75)) {
        let off = spot.x - low.x;
        if hang.at.is_none() || off * hang.side < -46. {
            hang.side = if off < 0. { -1. } else { 1. };
        }
        let body = (low.y - high.y).abs() * 0.27;
        spot.x = beside(spot.x, low.x, body, WHEEL * 0.5 * scale, hang.side);
    }
    if let Some(size) = camera.iter().find_map(|(c, _)| c.logical_viewport_size()) {
        let edge = Vec2::splat(WHEEL * 0.6);
        spot = spot.clamp(edge, (size - edge).max(edge));
    }
    // Slow enough not to jump when it changes sides.
    let spot = hang
        .at
        .map_or(spot, |old| old.lerp(spot, 1. - (-dt * 15.).exp()));
    hang.at = Some(spot);
    // It hangs free and sways a little.
    let sway = (time.elapsed_secs() * 1.7).sin() * 2.;
    node.left = Val::Px(spot.x - WHEEL * 0.5);
    node.top = Val::Px((spot.y - WHEEL * 0.5 + sway).max(4.));
    place.scale = Vec3::splat(scale);
    let look = Look::new(skin::age(), hang.fill, hang.glow, false);
    if look != hang.look
        && let Some(m) = wheels.get_mut(&material.0)
    {
        hang.look = look;
        m.look = look;
    }
    for (e, item, sign) in &face {
        match aim.face {
            Face::Item(item_kind) => {
                let want = Shows {
                    item: item_kind,
                    pale: aim.lacks,
                };
                if item != Some(&want) {
                    commands.entity(e).remove::<Drawn>().insert(want);
                }
            }
            Face::Sign(s) => {
                let want = Drawn(s, Ink::Main);
                if sign != Some(&want) {
                    commands.entity(e).remove::<Shows>().insert(want);
                }
            }
        }
    }
    for (mut v, cross, drag) in &mut parts {
        let on = match (cross, drag) {
            (true, _) => aim.lacks,
            (_, true) => aim.drags && !hang.strays,
            _ => !aim.lacks && aim.press != Press::Nothing && !hang.strays,
        };
        v.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let (display, key) = match aim.press {
        Press::Click => (Display::Flex, ""),
        Press::Key(k) => (Display::None, k),
        Press::Nothing => (Display::None, ""),
    };
    for mut n in &mut mouse {
        if n.display != display {
            n.display = display;
        }
    }
    for mut t in &mut letter {
        if t.0 != key {
            t.0 = key.into();
        }
    }
}

/// Water, a bed or the stall, if the player stands beside it.
fn site(engine: &SimulationEngine, c: &direct::Control, player: usize) -> Option<Aim> {
    let site = direct::nearby(player, engine)?;
    let p = c.local(site.position);
    Some(Aim {
        at: Vec3::new(p.x, c.floor(p.x, p.y, false) + 1.5, p.y),
        face: match site.kind {
            BiologicalNeedKind::Food => Face::Item(ItemKind::Meal),
            BiologicalNeedKind::Water => Face::Sign(Sign::Water),
            BiologicalNeedKind::Sleep => Face::Sign(Sign::Sleep),
        },
        done: 0.,
        press: Press::Key("E"),
        lacks: false,
        drags: false,
    })
}

/// Keeps the three small wheels in step with the body.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn feel(
    time: Res<Time>,
    busy: Busy,
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    mut wheels: ResMut<Assets<Wheel>>,
    mut row: Query<&mut Visibility, With<Needs>>,
    control: Res<direct::Control>,
    mut needs: Query<(&Need, &mut Node, &mut Transform, &MaterialNode<Wheel>)>,
    mut had: Local<[(f32, Look); 4]>,
) {
    for mut v in &mut row {
        v.set_if_neq(if busy.reads() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    if busy.reads() {
        return;
    }
    let id = direct::actor(player.index);
    let Ok(levels) = session.0.world().biological_needs(&id) else {
        return;
    };
    let levels = [levels.food, levels.water, levels.sleep].map(|v| f32::from(v) / 100.);
    // Whoever rides is as tired as the horse is.
    let (left, spent) = control
        .rides
        .map_or((control.wind.left, control.wind.spent()), |r| {
            (r.wind.left, r.wind.spent)
        });
    let levels = [levels[0], levels[1], levels[2], left];
    let ease = 1. - (-time.delta_secs() * 5.).exp();
    for (need, mut node, mut place, material) in &mut needs {
        let (fill, look) = &mut had[need.0];
        let want = levels[need.0];
        *fill += (want - *fill) * ease;
        if (want - *fill).abs() < 0.002 {
            *fill = want;
        }
        let runs = need.0 == 3;
        if runs {
            // Only there while there is something to see.
            let display = if want < 1. {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
        }
        let low = if runs { spent } else { want < 0.25 };
        // It beats like a heart when there is little left.
        let beat = if low {
            (time.elapsed_secs() * 4.5).sin().max(0.) * 0.09
        } else {
            0.
        };
        place.set_if_neq(place.with_scale(Vec3::splat(1. + beat)));
        let next = Look::new(skin::age(), *fill, 0., low);
        if *look != next
            && let Some(m) = wheels.get_mut(&material.0)
        {
            *look = next;
            m.look = next;
        }
    }
}

type GoalPart<'w, 's, T, D> = Query<'w, 's, D, (With<T>, Without<Goal>)>;

/// The first night: what comes next, and the way to it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
fn seek(
    busy: Busy,
    timber: Option<Res<timber::Timber>>,
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    camera: Query<&GlobalTransform, water_view::mirror::MainCamera>,
    mut goal: Query<&mut Visibility, With<Goal>>,
    mut boxes: Query<
        (&GoalNeed, &mut Node),
        (
            Without<Shows>,
            Without<Goal>,
            Without<GoalWay>,
            Without<GoalKey>,
        ),
    >,
    mut needs: Query<(&GoalNeed, &mut Shows), (Without<GoalMakes>, Without<GoalWanted>)>,
    mut counts: Query<(&GoalCount, &mut Text, &mut Ink), Without<GoalFar>>,
    mut makes: Query<&mut Shows, (With<GoalMakes>, Without<GoalWanted>)>,
    mut wanted: Query<&mut Shows, With<GoalWanted>>,
    mut way: Query<(&mut Node, Has<GoalKey>), (Or<(With<GoalWay>, With<GoalKey>)>, Without<Goal>)>,
    mut key: Query<&mut Text, (With<GoalLetter>, Without<GoalFar>, Without<GoalCount>)>,
    mut arrow: GoalPart<GoalArrow, &'static mut Transform>,
    mut far: Query<&mut Text, (With<GoalFar>, Without<GoalLetter>)>,
) {
    let Ok(mut seen) = goal.single_mut() else {
        return;
    };
    let night = timber.as_ref().and_then(|t| t.night.as_ref());
    let recipe = night.and_then(|n| inventory::recipes().iter().find(|r| !n.has_made(r.makes)));
    let (Some(t), Some(night), Some(recipe), false) = (&timber, night, recipe, busy.reads()) else {
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    seen.set_if_neq(Visibility::Inherited);
    let flex = |on: bool| if on { Display::Flex } else { Display::None };
    for (k, mut node) in &mut boxes {
        let d = flex(k.0 < recipe.needs.len());
        if node.display != d {
            node.display = d;
        }
    }
    for (k, mut s) in &mut needs {
        if let Some(n) = recipe.needs.get(k.0) {
            s.set_if_neq(shows(n.0));
        }
    }
    for (k, mut text, mut ink) in &mut counts {
        let Some(&(item, need)) = recipe.needs.get(k.0) else {
            continue;
        };
        let have = item.count(&session.0, Some(t), player.index);
        let want = format!("{have}/{need}");
        if text.0 != want {
            text.0 = want;
        }
        ink.set_if_neq(if have >= need { Ink::Good } else { Ink::Main });
    }
    for mut s in &mut makes {
        s.set_if_neq(shows(recipe.makes));
    }
    let here = session
        .0
        .world()
        .spatial_state(&direct::actor(player.index))
        .map(|s| s.position());
    let lacks = |k: ItemKind| {
        recipe
            .needs
            .iter()
            .any(|&(i, n)| i == k && k.count(&session.0, Some(t), player.index) < n)
    };
    let ready = !recipe.needs.iter().any(|n| lacks(n.0));
    let find = here.and_then(|p| night.wanted(p, lacks));
    for mut text in &mut key {
        // Digit7 is written 7.
        let name = format!("{:?}", recipe.key);
        let name = name.trim_start_matches("Digit");
        if text.0 != name {
            text.0 = name.into();
        }
    }
    for (mut node, key) in &mut way {
        let d = flex(if key { ready } else { find.is_some() });
        if node.display != d {
            node.display = d;
        }
    }
    let (Some((item, off)), Ok(camera)) = (find, camera.single()) else {
        return;
    };
    for mut s in &mut wanted {
        s.set_if_neq(shows(item));
    }
    for mut text in &mut far {
        let want = format!("{:.0} m", off.length());
        if text.0 != want {
            text.0 = want;
        }
    }
    // As it lies from where the camera looks: up is ahead.
    let off = Vec3::new(off.x, 0., off.y);
    let ahead = camera.forward().with_y(0.).normalize_or_zero();
    let right = camera.right().with_y(0.).normalize_or_zero();
    let turn = (-off.dot(ahead)).atan2(off.dot(right));
    for mut t in &mut arrow {
        t.set_if_neq(t.with_rotation(Quat::from_rotation_z(turn)));
    }
}

/// Whatever is more than it was flies up as a picture.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn gains(
    time: Res<Time>,
    timber: Option<Res<timber::Timber>>,
    player: Res<market::Player>,
    session: Res<SimulationSession>,
    mut commands: Commands,
    mut had: Local<Option<(usize, [u32; ItemKind::EVERY.len()])>>,
    layer: Query<Entity, With<Gains>>,
    mut flying: Query<(Entity, &mut Gain, &mut Node, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.1);
    for (e, mut gain, mut node, mut place) in &mut flying {
        gain.0 += dt;
        let t = gain.0 / 1.7;
        if t >= 1. {
            commands.entity(e).despawn();
            continue;
        }
        if t < 0. {
            continue;
        }
        node.bottom = Val::Percent(24. + 13. * (1. - (1. - t).powi(3)));
        // It jumps out, stays, and shrinks away.
        let size = (t * 7.).min(1.) * (1. + 0.35 * (1. - t * 6.).max(0.)) * ((1. - t) * 6.).min(1.);
        place.scale = Vec3::splat(size);
    }
    let now = ItemKind::EVERY.map(|k| k.count(&session.0, timber.as_deref(), player.index));
    let before = had.replace((player.index, now));
    let (Some((who, before)), Ok(layer)) = (before, layer.single()) else {
        return;
    };
    if who != player.index || before == now {
        return;
    }
    let more: Vec<_> = (0..now.len())
        .filter(|&k| now[k] > before[k])
        .map(|k| (ItemKind::EVERY[k], now[k] - before[k]))
        .collect();
    // A loaded game changes everything at once and is no gain.
    if more.len() > 3 {
        return;
    }
    for (k, (item, count)) in more.into_iter().enumerate() {
        // What flies is around what is dressed, for that has a spring.
        let gain = commands
            .spawn((
                Gain(-0.12 * k as f32),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.),
                    bottom: Val::Percent(24.),
                    margin: UiRect::left(Val::Px(-56. + 118. * k as f32)),
                    ..default()
                },
                Transform::from_scale(Vec3::ZERO),
            ))
            .with_children(|g| {
                g.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(14.), Val::Px(4.)),
                        ..line(5.)
                    },
                    BorderRadius::all(Val::Px(4.)),
                    Tone::Button,
                ))
                .with_children(|g| {
                    g.spawn((shows(item), square(50.)));
                    g.spawn((
                        Text::new(format!("+{count}")),
                        TextFont {
                            font_size: 20.,
                            ..default()
                        },
                        Ink::Main,
                    ));
                });
            })
            .id();
        commands.entity(layer).add_child(gain);
    }
}

/// What Enter does with whoever is near: a talk, or a hand.
#[derive(Component)]
pub struct Near;

fn greet(
    talk: Option<Res<talk::Talk>>,
    ailing: Option<Res<talk::ailing::Ailing>>,
    mut signs: Query<&mut Drawn, With<Near>>,
) {
    let Some(near) = talk.and_then(|t| t.near) else {
        return;
    };
    let hand = ailing.is_some_and(|a| a.lies(near) || a.down(near).is_some());
    let sign = if hand { Sign::Hand } else { Sign::Talk };
    for mut drawn in &mut signs {
        drawn.set_if_neq(Drawn(sign, Ink::Main));
    }
}

/// Short words for what no picture can say.
fn tell(
    time: Res<Time>,
    (busy, keys): (Busy, Res<ButtonInput<KeyCode>>),
    control: Option<Res<direct::Control>>,
    player: Res<market::Player>,
    mut said: Local<(String, f32)>,
    mut word: Query<(&mut Visibility, &mut Transform), With<Word>>,
    mut text: Query<&mut Text, With<WordText>>,
) {
    let Ok((mut seen, mut place)) = word.single_mut() else {
        return;
    };
    let warning = control.as_deref().and_then(|c| c.wind.warning());
    let message = warning.unwrap_or(&player.feedback);
    // A shortcut in the stock readout contains '+' too. Keep the readout
    // visible while inspecting it and let a second inspection show it again.
    let stock = message.starts_with("Gudang");
    let inspecting = stock && keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
        && keys.pressed(KeyCode::KeyE);
    if message != said.0 || inspecting && keys.just_pressed(KeyCode::KeyE) {
        said.0.clear();
        said.0.push_str(message);
        // A gain has its picture, and the wheel shows the blows.
        let plain = stock || warning.is_some()
            || !said.0.is_empty() && !said.0.contains('+') && !said.0.contains('/');
        said.1 = if plain { 3. } else { 0. };
        if plain && let Ok(mut t) = text.single_mut() {
            t.0.clone_from(&said.0);
        }
    }
    said.1 = if warning.is_some() || inspecting {
        1.
    } else {
        (said.1 - time.delta_secs()).max(0.)
    };
    if said.1 <= 0. || busy.is() {
        seen.set_if_neq(Visibility::Hidden);
        return;
    }
    seen.set_if_neq(Visibility::Inherited);
    let came = ((3. - said.1) * 6.).min(1.);
    let goes = (said.1 * 6.).min(1.);
    let size = 1. - (1. - came.min(goes)).powi(2);
    place.set_if_neq(place.with_scale(Vec3::new(size, 1., 1.)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rock(done: f32) -> Aim {
        Aim {
            at: Vec3::X,
            face: Face::Item(ItemKind::Pick),
            done,
            press: Press::Click,
            lacks: false,
            drags: false,
        }
    }

    #[test]
    fn the_wheel_fills_with_the_blows_and_closes_when_the_rock_breaks() {
        let mut h = Hang::default();
        let mut run = |aim: Option<Aim>, working: bool, s: f32| {
            let mut most = 0_f32;
            for _ in 0..(s * 60.) as usize {
                h.turn(aim, working, 1., 1. / 60.);
                most = most.max(h.fill);
            }
            (h.fill, h.size, most)
        };
        let (fill, size, _) = run(Some(rock(0.)), false, 0.6);
        assert!(fill < 0.01 && size > 0.98);
        let (fill, ..) = run(Some(rock(1. / 3.)), true, 0.6);
        assert!((fill - 1. / 3.).abs() < 0.01);
        run(Some(rock(2. / 3.)), true, 0.6);
        // The rock is gone, and there is a tree behind it.
        let tree = Aim {
            at: Vec3::Z * 3.,
            face: Face::Item(ItemKind::Axe),
            ..rock(0.)
        };
        let (fill, _, most) = run(Some(tree), true, 1.2);
        assert!(most > 0.97, "closed only to {most}");
        assert!(fill < 0.01, "the tree starts at {fill}");
        let (_, size, most) = run(None, false, 0.6);
        assert!(size < 0.03 && most < 0.01);
    }

    #[test]
    fn looking_away_does_not_finish_the_work() {
        let mut h = Hang::default();
        for _ in 0..40 {
            h.turn(Some(rock(2. / 3.)), false, 1., 1. / 60.);
        }
        for _ in 0..40 {
            h.turn(None, false, 1., 1. / 60.);
            assert!(h.fill < 0.7);
        }
        assert!(h.aim.is_none());
    }

    #[test]
    fn it_grows_small_when_the_player_walks_off() {
        let mut h = Hang::default();
        for _ in 0..40 {
            h.turn(Some(rock(1. / 3.)), false, 2., 1. / 60.);
        }
        let mut last = shrinks(2.);
        for k in 0..260 {
            let far = 2.6 + k as f32 * 0.03;
            h.turn(None, false, far, 1. / 60.);
            assert!(shrinks(far) <= last && h.fill < 0.4);
            last = shrinks(far);
            assert_eq!(h.strays, far < AWAY);
        }
        assert!(last < 0.3 && h.aim.is_none());
    }

    #[test]
    fn it_never_covers_the_character() {
        for spot in [0., 380., 400., 420., 900.] {
            for side in [-1., 1.] {
                let x = beside(spot, 400., 60., 52., side);
                assert!((x - 400.).abs() - 52. >= 60., "{spot} {side}: {x}");
            }
        }
    }
}
