//! How a conversation looks. As the world stops, the camera swoops from the
//! isometric view to a shot over the player's shoulder, the background
//! falls out of focus, colour drains a little, dark bars close in and the
//! edges glow with the listener's mood. A quiet panel at the bottom holds
//! the talk; F1 opens a debug panel with what the mind made of each line.
//! Nothing here enters the simulation or a save.
use super::*;
use crate::daylight::SKY_RADIUS;
use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::dof::{DepthOfField, DepthOfFieldMode};
use bevy::pbr::CascadeShadowConfig;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::ColorGrading;
use bevy::window::PrimaryWindow;
use bevy::winit::{UpdateMode, WinitSettings};
use chronicles_mind::dialogue::perform::Cue;
use chronicles_mind::soul::Emotion;
use chronicles_mind::wits;
use water_view::mirror::MainCamera;
mod coverage;
mod trio;

/// What the player does with somebody that has pictures of its own: which
/// deed, since when, and whether they are the one who began.
pub(super) fn staged(
    together: &Together,
    player: usize,
) -> Option<(chronicles_motion::together::Deed, f32, bool)> {
    let (p, part) = together.pair(player)?;
    let c = &p.common;
    let t = if p.begun() { c.age } else { 0. };
    (coverage::shows(c.deed) && !c.resisted).then_some((c.deed, t, part == 0))
}

const INK: Color = Color::srgba(0.082, 0.132, 0.152, 0.93);
const SLATE_ELEVATED: Color = Color::srgba(0.114, 0.178, 0.204, 0.95);
const SLATE_RECESSED: Color = Color::srgba(0.056, 0.092, 0.108, 0.94);
const SLATE_HAIRLINE: Color = Color::srgba(0.38, 0.52, 0.56, 0.36);
const GOLD: Color = Color::srgb(0.98, 0.65, 0.54);
pub(super) const PAPER: Color = Color::srgb(0.93, 0.96, 0.97);
const DIM: Color = Color::srgb(0.58, 0.69, 0.72);
const CORAL_ACCENT: Color = Color::srgb(1.00, 0.58, 0.49);
pub(super) const ACCENT: Color = NEUTRAL_ACCENT;
const NEUTRAL_ACCENT: Color = Color::srgb(0.45, 0.76, 0.84);
/// The listener's face is framed with this vertical field of view.
const FOV: f32 = 0.62;
/// How far past the listener the settled shot shows the world, in metres.
const FOG_REACH: f32 = 56.;
/// Bevy's own far plane.
const FAR: f32 = 1000.;
/// From this depth the shot counts as settled.
const SETTLED: f32 = 0.99;

type Speakers<'w, 's> = Query<
    'w,
    's,
    (
        &'static ResidentVisual,
        &'static Transform,
        &'static figure::Pose,
    ),
    Without<Camera3d>,
>;
type Lens<'a> = (
    Entity,
    &'a Transform,
    Option<&'a mut ColorGrading>,
    Option<&'a mut DepthOfField>,
);
type Piece<'a> = (
    &'a Bit,
    &'a mut Node,
    Option<&'a mut Visibility>,
    Option<&'a mut BackgroundColor>,
    Option<&'a mut BorderColor>,
    Option<&'a mut ImageNode>,
    Option<&'a mut BoxShadow>,
    Option<&'a Interaction>,
);
/// Rows of a reply that are seen at a time, and the height of one. The rest of
/// the picture belongs to whoever speaks, down to their hands.
const ROWS: f32 = 3.;
const ROW: f32 = 18. * 1.2;
/// Each chip lasts this long, fading over its last second.
const CHIP: f32 = 4.5;

/// Shown under the reply to a player who writes that they do not want to live
/// any more: the line of the Ministry of Health, and a list for other countries.
pub(super) const HELP: &str = "Kalau kamu sendiri sedang merasa begini, jangan ditanggung sendirian. \
    Hubungi 119 ext 8 (gratis, 24 jam) atau healing119.id. Di luar Indonesia: findahelpline.com";
/// Words over somebody's head: the size of the letters, the longest line in
/// letters, and the room around them in pixels.
const CAPTION: f32 = 13.;
const LINE: usize = 34;
const CAPTION_ROOM: Vec2 = Vec2::new(9., 5.);
/// Metres from the player within which they are easy to read, and from which
/// they cannot be read.
const READS: [f32; 2] = [5., 9.];
/// The status line has the top of the screen, down to here.
const TOP: f32 = 28.;

/// The camera shot of a conversation, worked out before the view syncs so
/// the reflections and the rain see the same camera.
#[derive(Resource, Default)]
pub(crate) struct Cut {
    director: coverage::Director,
    group: trio::Camera,
    /// The isometric camera and its view height as the conversation opened.
    from: Option<(Transform, f32)>,
    /// The camera this frame and its vertical field of view.
    pub shot: Option<(Transform, f32)>,
    /// In the group rehearsal the camera can be inside a speaker's reach.
    pub near: Option<f32>,
    /// Distance from the camera to the listener's face.
    focus: f32,
    /// How far the shot is from the isometric camera, for the fog.
    distance: f32,
    iso: f32,
    /// The far plane: nothing past the fog's end is drawn.
    pub far: f32,
    /// Which side of the player the camera has taken, 1 for the right.
    side: Option<f32>,
    /// Exponentially smoothed focal point across multi-party speaker turns.
    group_focus: Option<Vec3>,
    /// How much it is about hands that meet, `[0, 1]`.
    hands: f32,
    /// How much of the sun is behind the listener, `[0, 1]`.
    shade: f32,
    graded: bool,
    /// How the sun's shadows were drawn before the shot settled.
    shadows: Option<(f32, CascadeShadowConfig)>,
}

/// A button of the categorized action panel: one of them, or the circular toggle button.
#[derive(Component)]
pub(super) struct Reach(pub Option<usize>);

/// A hostile action button (`Slap` / `Punch`) in the Enemy category.
#[derive(Component)]
pub(super) struct HostileButton(pub HostileAction);

/// Clickable left-side curved participant relation arc slot.
#[derive(Component)]
pub(super) struct ParticipantPick(pub usize);

/// The button in the action panel that switches which participant receives physical actions.
#[derive(Component)]
pub(super) struct TargetSwitch;

/// The button in the Enemy section that draws the knife (`Ctrl+Y Tusuk`).
#[derive(Component)]
pub(super) struct KillButton;

/// The button that ends what goes on until somebody has had enough of it.
#[derive(Component)]
pub(super) struct Release;

const MAX_ARC_SLOTS: usize = 6;
const MAX_NAME_CHARS: usize = 9;
const FRIENDLY_ACCENT: Color = Color::srgb(0.45, 0.88, 0.62);
const ROMANTIC_ACCENT: Color = Color::srgb(1.00, 0.48, 0.64);
const ENEMY_ACCENT: Color = Color::srgb(0.98, 0.38, 0.42);

/// Zero-allocation two-layer tactile shadow: crisp drop shadow plus luminous edge glow.
fn glow_shadow(drop_y: f32, drop_blur: f32, glow_blur: f32) -> BoxShadow {
    BoxShadow(vec![
        ShadowStyle {
            color: Color::NONE,
            x_offset: Val::Px(0.),
            y_offset: Val::Px(drop_y),
            spread_radius: Val::Px(0.),
            blur_radius: Val::Px(drop_blur),
        },
        ShadowStyle {
            color: Color::NONE,
            x_offset: Val::Px(0.),
            y_offset: Val::Px(0.),
            spread_radius: Val::Px(0.),
            blur_radius: Val::Px(glow_blur),
        },
    ])
}

/// Update both shadow layers in-place with zero heap allocations.
fn tint_shadow(shadow: &mut BoxShadow, drop_alpha: f32, glow: Color) {
    if let Some(drop) = shadow.0.first_mut() {
        drop.color = Color::srgba(0.01, 0.02, 0.025, drop_alpha);
    }
    if let Some(ambient) = shadow.0.get_mut(1) {
        ambient.color = glow;
    }
}

/// Returns `(left, bottom, width, height)` for participant card `slot` out of `count` (`1..=6`),
/// arranged along a smooth curved arc on the left of the dialogue panel with guaranteed >= 6px
/// vertical clearance and zero overlap with adjacent cards or the main panel.
fn slot_rect(
    slot: usize,
    count: usize,
    panel_left: f32,
    panel_bottom: f32,
) -> (f32, f32, f32, f32) {
    if count <= 3 {
        let card_w = 212.0_f32.min((panel_left - 24.).max(160.));
        let card_h = 56.0;
        let pitch = 64.0;
        const INSETS: [f32; 3] = [14., 28., 46.];
        let inset = INSETS[slot.min(2)];
        let left = (panel_left - card_w - inset).max(10.);
        let bottom = panel_bottom + 76. + slot as f32 * pitch;
        (left, bottom, card_w, card_h)
    } else {
        let card_w = 204.0_f32.min((panel_left - 24.).max(156.));
        let card_h = 46.0;
        let pitch = 52.0;
        const INSETS: [f32; 3] = [14., 26., 42.];
        let is_top = slot < 3;
        let idx = if is_top { slot } else { slot - 3 };
        let inset = INSETS[idx.min(2)];
        let left = (panel_left - card_w - inset).max(10.);
        let bottom_count = count.saturating_sub(3).min(3);
        let base_bottom =
            (panel_bottom + 70. - bottom_count.saturating_sub(1) as f32 * pitch).max(8.);
        let bottom = if is_top {
            base_bottom + (bottom_count + idx) as f32 * pitch
        } else {
            base_bottom + (bottom_count - 1 - idx) as f32 * pitch
        };
        (left, bottom, card_w, card_h)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RelationTier {
    Married,
    Romantic,
    Kin,
    Friendly,
    Neutral,
    Hostile,
}

impl RelationTier {
    fn accent(self) -> Color {
        match self {
            Self::Married => CORAL_ACCENT,
            Self::Romantic => ROMANTIC_ACCENT,
            Self::Kin => Color::srgb(0.96, 0.76, 0.44),
            Self::Friendly => FRIENDLY_ACCENT,
            Self::Neutral => NEUTRAL_ACCENT,
            Self::Hostile => ENEMY_ACCENT,
        }
    }

    fn panel_bg(self) -> Color {
        match self {
            Self::Married => Color::srgba(0.102, 0.132, 0.148, 0.93),
            Self::Romantic => Color::srgba(0.106, 0.124, 0.146, 0.93),
            Self::Kin => Color::srgba(0.098, 0.136, 0.142, 0.93),
            Self::Friendly => Color::srgba(0.075, 0.142, 0.146, 0.93),
            Self::Neutral => INK,
            Self::Hostile => Color::srgba(0.115, 0.116, 0.134, 0.94),
        }
    }

    fn arc_bg(self) -> Color {
        match self {
            Self::Married => Color::srgba(0.138, 0.172, 0.194, 0.94),
            Self::Romantic => Color::srgba(0.142, 0.164, 0.192, 0.94),
            Self::Kin => Color::srgba(0.132, 0.176, 0.186, 0.94),
            Self::Friendly => Color::srgba(0.104, 0.186, 0.188, 0.94),
            Self::Neutral => SLATE_ELEVATED,
            Self::Hostile => Color::srgba(0.152, 0.148, 0.166, 0.95),
        }
    }

    fn bar_fill(self) -> Color {
        self.accent()
    }
}

#[derive(Clone, Debug, PartialEq)]
struct RelationSummary {
    who: usize,
    name: String,
    tier: RelationTier,
    label: String,
    fill: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArcLayoutMode {
    TopOnly(usize),
    TopAndBottom(usize),
    CrowdBar,
}

fn arc_layout_mode(count: usize) -> ArcLayoutMode {
    if count > MAX_ARC_SLOTS {
        ArcLayoutMode::CrowdBar
    } else if count > 3 {
        ArcLayoutMode::TopAndBottom(count)
    } else {
        ArcLayoutMode::TopOnly(count)
    }
}

fn truncate_name(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= MAX_NAME_CHARS {
        name.to_uppercase()
    } else {
        let mut s: String = chars.into_iter().take(MAX_NAME_CHARS - 1).collect();
        s.push('…');
        s.to_uppercase()
    }
}

fn classify_bond(
    name: &str,
    who: usize,
    female: bool,
    is_spouse: bool,
    bond: Option<&chronicles_mind::bond::Bond>,
) -> RelationSummary {
    use chronicles_mind::bond::Romance;
    let short_name = truncate_name(name);
    let Some(b) = bond else {
        return RelationSummary {
            who,
            name: short_name,
            tier: if is_spouse {
                RelationTier::Married
            } else {
                RelationTier::Neutral
            },
            label: if is_spouse { "Menikah" } else { "Kenalan" }.to_owned(),
            fill: if is_spouse { 0.85 } else { 0.35 },
        };
    };
    let (tier, label, score) = if is_spouse
        || b.romance == Romance::Married
        || b.kin == Some(chronicles_mind::bond::Kin::Spouse)
    {
        (
            RelationTier::Married,
            "Menikah".to_owned(),
            (0.48 + 0.52 * b.affection.max(b.attraction).clamp(0., 1.) - 0.35 * b.resentment)
                .clamp(0.10, 1.0),
        )
    } else if matches!(b.romance, Romance::Spurned | Romance::Estranged)
        || b.resentment >= 0.45
        || b.affection <= -0.30
    {
        (
            RelationTier::Hostile,
            if b.resentment >= 0.70 || b.affection <= -0.60 {
                "Musuh".to_owned()
            } else {
                "Benci".to_owned()
            },
            (1.0 - b.resentment.max(-b.affection)).clamp(0.10, 0.75),
        )
    } else if b.fear >= 0.50 && b.affection < 0.25 {
        (
            RelationTier::Hostile,
            "Takut".to_owned(),
            (0.65 - 0.5 * b.fear).clamp(0.12, 0.65),
        )
    } else if matches!(
        b.romance,
        Romance::Courting | Romance::Betrothed | Romance::Interested
    ) || (b.attraction >= 0.45 && b.affection >= 0.10)
    {
        let lbl = match b.romance {
            Romance::Betrothed => "Tunangan",
            Romance::Courting => "Kekasih",
            _ => "Saling suka",
        };
        (
            RelationTier::Romantic,
            lbl.to_owned(),
            0.40 + 0.60 * b.attraction.max(b.affection).clamp(0., 1.),
        )
    } else if let Some(kin) = b.kin {
        (
            RelationTier::Kin,
            kin.name(female).get(Lang::Id).to_owned(),
            0.45 + 0.55 * b.affection.max(0.2).clamp(0., 1.),
        )
    } else if b.affection >= 0.25 || b.friendship != chronicles_mind::bond::Friendship::None {
        (
            RelationTier::Friendly,
            if b.affection >= 0.60 || b.friendship == chronicles_mind::bond::Friendship::Close {
                "Sahabat".to_owned()
            } else {
                "Teman".to_owned()
            },
            0.35 + 0.65 * b.affection.clamp(0., 1.),
        )
    } else {
        (
            RelationTier::Neutral,
            if b.familiarity >= 0.35 {
                "Cukup kenal".to_owned()
            } else {
                "Kenalan".to_owned()
            },
            (0.30 + 0.35 * b.affection + 0.25 * b.familiarity).clamp(0.08, 0.75),
        )
    };
    RelationSummary {
        who,
        name: short_name,
        tier,
        label,
        fill: score.clamp(0.05, 1.0),
    }
}

fn relation_summary(folk: Option<&folk::Folk>, me: usize, other: usize) -> RelationSummary {
    let raw_name = roster::name(other);
    let Some(folk) = folk else {
        return classify_bond(&raw_name, other, false, false, None);
    };
    let me_id = folk.mind(me);
    let other_id = folk.mind(other);
    let other_p = folk.society.get(other_id);
    let female = other_p.is_some_and(|p| p.sex == chronicles_mind::soul::Sex::Female);
    let is_spouse = other_p.is_some_and(|p| p.spouse.as_ref() == Some(me_id))
        || folk
            .society
            .get(me_id)
            .is_some_and(|p| p.spouse.as_ref() == Some(other_id));
    let bond = other_p.and_then(|p| p.bonds.get(me_id));
    classify_bond(&raw_name, other, female, is_spouse, bond)
}

#[derive(Resource)]
struct UiArt {
    arc_top: Handle<Image>,
    arc_bot: Handle<Image>,
    icon_rings: Handle<Image>,
    icon_heart: Handle<Image>,
    icon_star: Handle<Image>,
    icon_hostile: Handle<Image>,
    icon_neutral: Handle<Image>,
    icon_action: Handle<Image>,
}

fn rgba_image(width: u32, height: u32, pixel: impl Fn(f32, f32) -> [f32; 4]) -> Image {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let v = (y as f32 + 0.5) / height as f32;
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let [r, g, b, a] = pixel(u, v);
            for ch in [r, g, b, a] {
                data.push((ch.clamp(0., 1.) * 255.).round() as u8);
            }
        }
    }
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Anti-aliased curved ribbon texture hugging the top-left (or bottom-left)
/// corner of the rounded dialogue capsule.
fn arc_ribbon(flip_y: bool) -> Image {
    rgba_image(180, 96, |u, raw_v| {
        let v = if flip_y { 1. - raw_v } else { raw_v };
        // Quarter-ellipse arc centred near bottom-right corner `(180, 96)`.
        let px = u * 180. - 180.;
        let py = v * 96. - 96.;
        let d = ((px / 172.).powi(2) + (py / 88.).powi(2)).sqrt();
        let outer = 1.00;
        let inner = 0.62;
        let body = ((outer - d) / 0.025).clamp(0., 1.) * ((d - inner) / 0.025).clamp(0., 1.);
        let rim = (1. - ((d - outer + 0.02).abs() / 0.028)).clamp(0., 1.)
            + 0.45 * (1. - ((d - inner - 0.015).abs() / 0.025)).clamp(0., 1.);
        let shade = 0.80 + 0.25 * rim.clamp(0., 1.);
        [shade, shade, shade, body]
    })
}

fn rings_icon() -> Image {
    rgba_image(24, 24, |u, v| {
        let (x, y) = (u * 24., v * 24.);
        let r1 = ((x - 9.2).hypot(y - 12.5) - 5.2).abs();
        let r2 = ((x - 14.8).hypot(y - 12.5) - 5.2).abs();
        let a = (1.45 - r1.min(r2)).clamp(0., 1.);
        let gem = (2.1 - (x - 12.0).hypot(y - 6.8)).clamp(0., 1.);
        let alpha = a.max(gem);
        [1.0, 0.84 + 0.14 * gem, 0.46 + 0.40 * gem, alpha]
    })
}

fn heart_icon() -> Image {
    rgba_image(24, 24, |u, v| {
        let x = (u - 0.5) * 2.5;
        let y = (0.48 - v) * 2.5;
        let d = (x * x + y * y - 0.52).powi(3) - x * x * y * y * y;
        let a = ((-d) * 14.0).clamp(0., 1.);
        [1.0, 0.68, 0.78, a]
    })
}

fn star_icon() -> Image {
    rgba_image(24, 24, |u, v| {
        let x = (u - 0.5).abs() * 2.2;
        let y = (v - 0.5).abs() * 2.2;
        let d = x.powf(0.55) + y.powf(0.55);
        let a = ((0.96 - d) * 6.5).clamp(0., 1.);
        [0.42, 0.90, 0.58, a]
    })
}

fn hostile_icon() -> Image {
    rgba_image(24, 24, |u, v| {
        let (x, y) = (u * 24., v * 24.);
        let diamond = (x - 12.).abs() + (y - 12.).abs();
        let rim = (1.2 - (diamond - 8.5).abs()).clamp(0., 1.);
        let bar = ((1.3 - (x - 12.).abs()).clamp(0., 1.)) * (6.8..=13.8).contains(&y) as u8 as f32;
        let dot = (1.6 - (x - 12.).hypot(y - 16.5)).clamp(0., 1.);
        [0.98, 0.36, 0.36, rim.max(bar).max(dot)]
    })
}

fn neutral_icon() -> Image {
    rgba_image(24, 24, |u, v| {
        let d = (u * 24. - 12.).hypot(v * 24. - 12.);
        let ring = (1.2 - (d - 6.0).abs()).clamp(0., 1.);
        let core = (2.2 - d).clamp(0., 1.);
        [0.94, 0.80, 0.54, ring.max(core * 0.75)]
    })
}

fn action_icon() -> Image {
    rgba_image(24, 24, |u, v| {
        let (x, y) = (u * 24., v * 24.);
        let mut a = 0.0_f32;
        for dy in [7.0, 12.0, 17.0] {
            let dot = (1.65 - (x - 7.0).hypot(y - dy)).clamp(0., 1.);
            let line_y = (1.05 - (y - dy).abs()).clamp(0., 1.);
            let line_x = (10.2..=18.0).contains(&x) as u8 as f32;
            a = a.max(dot).max(line_y * line_x);
        }
        [1.0, 0.96, 0.88, a]
    })
}

/// Every piece of the overlay, so one query can drive them all.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Bit {
    Veil,
    Vignette,
    Flash,
    Ripple,
    Top,
    Bottom,
    Panel,
    Speaker,
    MoodPill,
    MoodTag,
    Chip(usize),
    ChipText(usize),
    Earlier,
    /// The rows of the reply that are seen, and the mark beside them that
    /// tells where they are when there are more.
    Page,
    Slide,
    Said,
    Gesture,
    Reply,
    /// The rest of the word being spoken, not seen.
    Coming,
    /// Where a player who does not want to live any more finds help.
    Help,
    Rule,
    EntryBox,
    Entry,
    Typed,
    Caret,
    Keys,
    VoiceNote,
    Debug,
    DebugText,
    Prompt,
    PromptPill,
    PromptKey,
    PromptKeyText,
    PromptText,
    Touches,
    TouchButton(usize),
    TouchText(usize),
    HostileBtn(usize),
    HostileText(usize),
    ActionCatHeader(usize),
    TouchTargetButton,
    TouchTargetText,
    ActionCircle,
    ActionCircleIcon,
    ActionCircleHint,
    RelSlot(usize),
    RelArc(usize),
    RelBadge(usize),
    RelBarTrack(usize),
    RelBarFill(usize),
    RelBarTip(usize),
    RelName(usize),
    RelIcon(usize),
    RelTagPill(usize),
    RelTag(usize),
    CrowdBar,
    CrowdText,
    ReachButton,
    ReachText,
    KillButton,
    KillText,
    Release,
    ReleasePill,
    ReleaseText,
    ReleaseNote,
    Caption(usize),
    CaptionText(usize),
    /// The sight closing in on whoever is about to faint, and then the dark.
    Closing,
    Dark,
    DarkText,
}

pub(crate) struct Scene;

impl Plugin for Scene {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cut>()
            .init_resource::<Leaf>()
            .add_systems(
                Startup,
                (
                    spawn,
                    aim::spawn,
                    hire::spawn,
                    maps::spawn,
                    barter::spawn,
                    duel::board::spawn,
                    cards::spawn,
                    guard::campaign::spawn,
                    guard::campaign::board::spawn,
                    tie::spawn,
                    lineage::spawn,
                    gift::spawn,
                ),
            )
            .add_systems(
                Update,
                (
                    frame
                        .after(direct::follow)
                        .before(viewpoint::isolate)
                        .after(super::converse),
                    grade.after(viewpoint::lighting).after(daylight::illuminate),
                    (
                        show,
                        turn,
                        inspect,
                        throttle,
                        aim::show,
                        hire::show,
                        maps::show,
                        barter::show,
                        tie::show,
                        lineage::show,
                        super::quick::show,
                    )
                        .after(super::converse),
                    gift::follow.after(figure::animate),
                    (
                        duel::board::show,
                        cards::show,
                        cell::show,
                        guard::campaign::show,
                        guard::campaign::board::show,
                        guard::campaign::fort::show,
                    )
                        .after(super::converse),
                    guard::campaign::banner::show.after(figure::blood::bleed),
                    duel::steel::carry.after(figure::blood::bleed),
                ),
            );
    }
}

/// A square texture from a radial profile, white with alpha.
fn radial(size: u32, alpha: impl Fn(f32) -> f32) -> Image {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32 * 2. - 1.;
            let v = (y as f32 + 0.5) / size as f32 * 2. - 1.;
            let a = alpha(u.hypot(v)).clamp(0., 1.);
            data.extend_from_slice(&[255, 255, 255, (a * 255.).round() as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

pub(super) fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn alpha(c: Color, a: f32) -> Color {
    c.with_alpha(c.alpha() * a)
}

pub(super) fn font(size: f32) -> TextFont {
    TextFont {
        font_size: size,
        ..default()
    }
}

fn absolute() -> Node {
    Node {
        position_type: PositionType::Absolute,
        ..default()
    }
}

fn full() -> Node {
    Node {
        width: Val::Percent(100.),
        height: Val::Percent(100.),
        left: Val::Px(0.),
        top: Val::Px(0.),
        ..absolute()
    }
}

fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let art = UiArt {
        arc_top: images.add(arc_ribbon(false)),
        arc_bot: images.add(arc_ribbon(true)),
        icon_rings: images.add(rings_icon()),
        icon_heart: images.add(heart_icon()),
        icon_star: images.add(star_icon()),
        icon_hostile: images.add(hostile_icon()),
        icon_neutral: images.add(neutral_icon()),
        icon_action: images.add(action_icon()),
    };
    let vignette = images.add(radial(256, |r| ease((r - 0.5) / 0.75).powf(1.4)));
    let ring = images.add(radial(256, |r| {
        let edge = 1. - ((r - 0.9) / 0.085).abs();
        let glow = 1. - ((r - 0.86) / 0.3).abs();
        edge.max(0.).powi(2) * 0.9 + glow.max(0.) * 0.25
    }));
    // Under everything that is written on the screen.
    let closing = ImageNode::new(vignette.clone()).with_color(Color::NONE);
    commands.spawn((
        Bit::Closing,
        closing,
        full(),
        ZIndex(21),
        Visibility::Hidden,
    ));
    let middle = Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..full()
    };
    commands
        .spawn((
            Bit::Dark,
            middle,
            BackgroundColor(Color::NONE),
            ZIndex(22),
            Visibility::Hidden,
        ))
        .with_children(|dark| {
            dark.spawn((
                Bit::DarkText,
                Text::new("Kamu pingsan"),
                font(20.),
                TextColor(Color::NONE),
            ));
        });
    commands
        .spawn((Bit::Veil, full(), ZIndex(25), Visibility::Hidden))
        .with_children(|root| {
            root.spawn((
                Bit::Vignette,
                ImageNode::new(vignette).with_color(Color::NONE),
                full(),
            ));
            root.spawn((Bit::Flash, full(), BackgroundColor(Color::NONE)));
            root.spawn((
                Bit::Ripple,
                ImageNode::new(ring).with_color(Color::NONE),
                absolute(),
            ));
            for top in [true, false] {
                let place = if top {
                    Node {
                        top: Val::Px(0.),
                        ..absolute()
                    }
                } else {
                    Node {
                        bottom: Val::Px(0.),
                        ..absolute()
                    }
                };
                root.spawn((
                    if top { Bit::Top } else { Bit::Bottom },
                    Node {
                        width: Val::Percent(100.),
                        height: Val::Px(0.),
                        left: Val::Px(0.),
                        ..place
                    },
                    BackgroundColor(Color::NONE),
                ));
            }
            // Left-side curved fan of tactile slate participant cards (0..3 top-left, 3..6 bottom-left).
            // Pure Flexbox layout inside each card guarantees zero text/bar overlap.
            for slot in 0..MAX_ARC_SLOTS {
                let is_top = slot < 3;
                let arc_img = if is_top {
                    art.arc_top.clone()
                } else {
                    art.arc_bot.clone()
                };
                let radius = if is_top {
                    BorderRadius {
                        top_left: Val::Px(22.),
                        bottom_left: Val::Px(10.),
                        top_right: Val::Px(12.),
                        bottom_right: Val::Px(22.),
                    }
                } else {
                    BorderRadius {
                        top_left: Val::Px(10.),
                        bottom_left: Val::Px(22.),
                        top_right: Val::Px(22.),
                        bottom_right: Val::Px(12.),
                    }
                };
                root.spawn((
                    Bit::RelSlot(slot),
                    ParticipantPick(slot),
                    Button,
                    Node {
                        width: Val::Px(212.),
                        height: Val::Px(56.),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.),
                        padding: UiRect::axes(Val::Px(10.), Val::Px(8.)),
                        border: UiRect::all(Val::Px(1.5)),
                        overflow: Overflow::clip(),
                        display: Display::None,
                        ..absolute()
                    },
                    BackgroundColor(Color::NONE),
                    BorderColor(Color::NONE),
                    radius,
                    glow_shadow(6., 14., 12.),
                    ZIndex(26),
                ))
                .with_children(|card| {
                    // Subtle procedural ribbon sheen behind content (never obscures text).
                    card.spawn((
                        Bit::RelArc(slot),
                        ImageNode::new(arc_img).with_color(Color::NONE),
                        Node {
                            width: Val::Percent(100.),
                            height: Val::Percent(100.),
                            left: Val::Px(0.),
                            top: Val::Px(0.),
                            ..absolute()
                        },
                    ));
                    // Left circular glowing status badge.
                    card.spawn((
                        Bit::RelBadge(slot),
                        Node {
                            width: Val::Px(32.),
                            height: Val::Px(32.),
                            flex_shrink: 0.,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.5)),
                            ..default()
                        },
                        BackgroundColor(SLATE_RECESSED),
                        BorderColor(Color::NONE),
                        BorderRadius::all(Val::Px(16.)),
                        glow_shadow(2., 6., 8.),
                    ))
                    .with_children(|badge| {
                        badge.spawn((
                            Bit::RelIcon(slot),
                            ImageNode::new(art.icon_neutral.clone()).with_color(Color::NONE),
                            Node {
                                width: Val::Px(18.),
                                height: Val::Px(18.),
                                ..default()
                            },
                        ));
                    });
                    // Right flex column: name + status pill above stepper progress bar.
                    card.spawn(Node {
                        flex_grow: 1.,
                        flex_shrink: 1.,
                        min_width: Val::Px(0.),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.),
                        ..default()
                    })
                    .with_children(|col| {
                        col.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(6.),
                            ..default()
                        })
                        .with_children(|top| {
                            top.spawn((
                                Bit::RelName(slot),
                                Text::new(""),
                                font(12.5),
                                TextColor(Color::NONE),
                                TextLayout::new_with_no_wrap(),
                                Node {
                                    flex_shrink: 1.,
                                    min_width: Val::Px(0.),
                                    overflow: Overflow::clip_x(),
                                    ..default()
                                },
                            ));
                            top.spawn((
                                Bit::RelTagPill(slot),
                                Node {
                                    flex_shrink: 0.,
                                    padding: UiRect::axes(Val::Px(6.), Val::Px(1.5)),
                                    border: UiRect::all(Val::Px(1.)),
                                    ..default()
                                },
                                BackgroundColor(SLATE_RECESSED),
                                BorderColor(Color::NONE),
                                BorderRadius::all(Val::Px(7.)),
                            ))
                            .with_children(|pill| {
                                pill.spawn((
                                    Bit::RelTag(slot),
                                    Text::new(""),
                                    font(9.5),
                                    TextColor(Color::NONE),
                                    TextLayout::new_with_no_wrap(),
                                ));
                            });
                        });
                        // Reference-style STEPPER/STEPS relation progress bar with glowing tip tick.
                        col.spawn((
                            Bit::RelBarTrack(slot),
                            Node {
                                width: Val::Percent(100.),
                                height: Val::Px(6.),
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(1.)),
                                ..default()
                            },
                            BackgroundColor(SLATE_RECESSED),
                            BorderColor(Color::NONE),
                            BorderRadius::all(Val::Px(3.)),
                        ))
                        .with_children(|track| {
                            track
                                .spawn((
                                    Bit::RelBarFill(slot),
                                    Node {
                                        width: Val::Percent(50.),
                                        height: Val::Percent(100.),
                                        justify_content: JustifyContent::FlexEnd,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BorderRadius::all(Val::Px(3.)),
                                    glow_shadow(0., 0., 8.),
                                ))
                                .with_children(|fill| {
                                    fill.spawn((
                                        Bit::RelBarTip(slot),
                                        Node {
                                            width: Val::Px(2.5),
                                            height: Val::Px(10.),
                                            ..default()
                                        },
                                        BackgroundColor(Color::NONE),
                                        BorderRadius::all(Val::Px(1.5)),
                                    ));
                                });
                        });
                    });
                });
            }
            // Unified compact participant bar when more than 6 NPCs join.
            root.spawn((
                Bit::CrowdBar,
                TargetSwitch,
                Button,
                Node {
                    left: Val::Px(16.),
                    width: Val::Percent(21.),
                    padding: UiRect::axes(Val::Px(12.), Val::Px(8.)),
                    border: UiRect::all(Val::Px(1.)),
                    display: Display::None,
                    ..absolute()
                },
                BackgroundColor(Color::NONE),
                BorderColor(Color::NONE),
                BorderRadius::all(Val::Px(12.)),
                glow_shadow(6., 14., 10.),
                ZIndex(26),
            ))
            .with_children(|bar| {
                bar.spawn((
                    Bit::CrowdText,
                    Text::new(""),
                    font(11.),
                    TextColor(Color::NONE),
                ));
            });
            // Matte slate-teal glass dialogue card tinted with luminous active-tier accent.
            root.spawn((
                Bit::Panel,
                Node {
                    left: Val::Percent(24.),
                    width: Val::Percent(52.),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(14.),
                    padding: UiRect::axes(Val::Px(20.), Val::Px(16.)),
                    border: UiRect::all(Val::Px(1.5)),
                    ..absolute()
                },
                BackgroundColor(Color::NONE),
                BorderColor(Color::NONE),
                BorderRadius::all(Val::Px(18.)),
                glow_shadow(10., 22., 16.),
                ZIndex(26),
            ))
            .with_children(|capsule| {
                capsule
                    .spawn(Node {
                        flex_grow: 1.,
                        flex_shrink: 1.,
                        min_width: Val::Px(0.),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.),
                        ..default()
                    })
                    .with_children(|panel| {
                        panel
                            .spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(8.),
                                ..default()
                            })
                            .with_children(|row| {
                                row.spawn((
                                    Bit::Speaker,
                                    Text::new(""),
                                    font(16.),
                                    TextColor(Color::NONE),
                                ));
                                row.spawn((
                                    Bit::MoodPill,
                                    Node {
                                        padding: UiRect::axes(Val::Px(8.), Val::Px(2.)),
                                        border: UiRect::all(Val::Px(1.)),
                                        ..default()
                                    },
                                    BackgroundColor(SLATE_RECESSED),
                                    BorderColor(SLATE_HAIRLINE),
                                    BorderRadius::all(Val::Px(10.)),
                                ))
                                .with_children(|pill| {
                                    pill.spawn((
                                        Bit::MoodTag,
                                        Text::new(""),
                                        font(11.),
                                        TextColor(Color::NONE),
                                        TextLayout::new_with_no_wrap(),
                                    ));
                                });
                                row.spawn(Node {
                                    flex_grow: 1.,
                                    ..default()
                                });
                                for k in 0..4 {
                                    row.spawn((
                                        Bit::Chip(k),
                                        Node {
                                            padding: UiRect::axes(Val::Px(8.), Val::Px(2.5)),
                                            border: UiRect::all(Val::Px(1.)),
                                            display: Display::None,
                                            ..default()
                                        },
                                        BackgroundColor(Color::NONE),
                                        BorderColor(Color::NONE),
                                        BorderRadius::all(Val::Px(10.)),
                                        glow_shadow(2., 6., 8.),
                                    ))
                                    .with_children(|chip| {
                                        chip.spawn((
                                            Bit::ChipText(k),
                                            Text::new(""),
                                            TextLayout::new_with_no_wrap(),
                                            font(10.5),
                                            TextColor(Color::NONE),
                                        ));
                                    });
                                }
                            });
                        panel.spawn((
                            Bit::Earlier,
                            Text::new(""),
                            font(12.),
                            TextColor(Color::NONE),
                        ));
                        panel
                            .spawn((
                                Bit::Page,
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    max_height: Val::Px(ROWS * ROW),
                                    padding: UiRect::right(Val::Px(12.)),
                                    overflow: Overflow::clip_y(),
                                    ..default()
                                },
                            ))
                            .with_children(|page| {
                                page.spawn((
                                    Bit::Said,
                                    Text::new(""),
                                    font(18.),
                                    TextColor(Color::NONE),
                                    Node {
                                        flex_shrink: 0.,
                                        ..default()
                                    },
                                ))
                                .with_children(|said| {
                                    for (bit, size) in
                                        [(Bit::Gesture, 15.), (Bit::Reply, 18.), (Bit::Coming, 18.)]
                                    {
                                        said.spawn((
                                            bit,
                                            TextSpan::new(""),
                                            font(size),
                                            TextColor(Color::NONE),
                                        ));
                                    }
                                });
                                page.spawn((
                                    Bit::Slide,
                                    Node {
                                        right: Val::Px(0.),
                                        width: Val::Px(2.),
                                        display: Display::None,
                                        ..absolute()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BorderRadius::all(Val::Px(1.)),
                                ));
                            });
                        panel.spawn((
                            Bit::Help,
                            Text::new(HELP),
                            font(13.),
                            TextColor(Color::NONE),
                            Node {
                                margin: UiRect::top(Val::Px(4.)),
                                display: Display::None,
                                ..default()
                            },
                        ));
                        panel.spawn((
                            Bit::Rule,
                            Node {
                                height: Val::Px(1.),
                                width: Val::Percent(100.),
                                margin: UiRect::vertical(Val::Px(2.)),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                        ));
                        super::quick::rows(panel);
                        // Reference-style recessed input well with glowing active border.
                        panel
                            .spawn((
                                Bit::EntryBox,
                                Node {
                                    width: Val::Percent(100.),
                                    padding: UiRect::axes(Val::Px(11.), Val::Px(7.)),
                                    border: UiRect::all(Val::Px(1.)),
                                    ..default()
                                },
                                BackgroundColor(SLATE_RECESSED),
                                BorderColor(SLATE_HAIRLINE),
                                BorderRadius::all(Val::Px(10.)),
                                glow_shadow(2., 6., 9.),
                            ))
                            .with_children(|entry_box| {
                                entry_box
                                    .spawn((
                                        Bit::Entry,
                                        Text::new("> "),
                                        font(14.5),
                                        TextColor(Color::NONE),
                                    ))
                                    .with_children(|entry| {
                                        entry.spawn((
                                            Bit::Typed,
                                            TextSpan::new(""),
                                            font(14.5),
                                            TextColor(Color::NONE),
                                        ));
                                        entry.spawn((
                                            Bit::Caret,
                                            TextSpan::new("_"),
                                            font(14.5),
                                            TextColor(Color::NONE),
                                        ));
                                    });
                            });
                        panel
                            .spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(14.),
                                ..default()
                            })
                            .with_children(|foot| {
                                foot.spawn((
                                    Bit::Keys,
                                    Text::new(""),
                                    font(11.),
                                    TextColor(Color::NONE),
                                ));
                                foot.spawn((
                                    Bit::ReachButton,
                                    Reach(None),
                                    Button,
                                    Node::default(),
                                ))
                                .with_children(|b| {
                                    b.spawn((
                                        Bit::ReachText,
                                        Text::new(""),
                                        font(11.),
                                        TextColor(Color::NONE),
                                    ));
                                });
                                foot.spawn(Node {
                                    flex_grow: 1.,
                                    ..default()
                                });
                                foot.spawn((
                                    Bit::VoiceNote,
                                    Text::new(""),
                                    font(11.),
                                    TextColor(Color::NONE),
                                ));
                            });
                    });
                // Right-edge circular action toggle button inside the dialogue capsule.
                capsule
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(4.),
                        flex_shrink: 0.,
                        ..default()
                    })
                    .with_children(|col| {
                        col.spawn((
                            Bit::ActionCircle,
                            Reach(None),
                            Button,
                            Node {
                                width: Val::Px(44.),
                                height: Val::Px(44.),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(1.5)),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderColor(Color::NONE),
                            BorderRadius::all(Val::Px(22.)),
                            glow_shadow(4., 10., 12.),
                        ))
                        .with_children(|btn| {
                            btn.spawn((
                                Bit::ActionCircleIcon,
                                ImageNode::new(art.icon_action.clone()).with_color(Color::NONE),
                                Node {
                                    width: Val::Px(20.),
                                    height: Val::Px(20.),
                                    ..default()
                                },
                            ));
                        });
                        col.spawn((
                            Bit::ActionCircleHint,
                            Text::new("Tab"),
                            font(10.),
                            TextColor(Color::NONE),
                        ));
                    });
            });
            // Floating categorized action menu on the right side of the dialogue card.
            root.spawn((
                Bit::Touches,
                Node {
                    right: Val::Px(20.),
                    width: Val::Px(224.),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(12.)),
                    row_gap: Val::Px(5.),
                    border: UiRect::all(Val::Px(1.5)),
                    display: Display::None,
                    ..absolute()
                },
                BackgroundColor(Color::NONE),
                BorderColor(Color::NONE),
                BorderRadius::all(Val::Px(16.)),
                glow_shadow(10., 20., 14.),
                ZIndex(28),
            ))
            .with_children(|menu| {
                menu.spawn((
                    Bit::TouchTargetButton,
                    TargetSwitch,
                    Button,
                    Node {
                        padding: UiRect::axes(Val::Px(10.), Val::Px(5.5)),
                        margin: UiRect::bottom(Val::Px(4.)),
                        border: UiRect::all(Val::Px(1.)),
                        display: Display::None,
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    BorderColor(Color::NONE),
                    BorderRadius::all(Val::Px(9.)),
                    glow_shadow(2., 6., 9.),
                ))
                .with_children(|b| {
                    b.spawn((
                        Bit::TouchTargetText,
                        Text::new(""),
                        font(12.),
                        TextColor(Color::NONE),
                    ));
                });
                // Friendly actions (Mint-Emerald).
                menu.spawn((
                    Bit::ActionCatHeader(0),
                    Text::new("Ramah"),
                    font(10.5),
                    TextColor(Color::NONE),
                    Node {
                        margin: UiRect::top(Val::Px(2.)),
                        ..default()
                    },
                ));
                for n in [2_usize, 0, 1] {
                    menu.spawn((
                        Bit::TouchButton(n),
                        Reach(Some(n)),
                        Button,
                        Node {
                            padding: UiRect::axes(Val::Px(10.), Val::Px(5.5)),
                            border: UiRect::all(Val::Px(1.)),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        BorderColor(Color::NONE),
                        BorderRadius::all(Val::Px(9.)),
                        glow_shadow(2., 6., 9.),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Bit::TouchText(n),
                            Text::new(""),
                            font(12.),
                            TextColor(Color::NONE),
                        ));
                    });
                }
                // Romantic actions (Rose-Pink).
                menu.spawn((
                    Bit::ActionCatHeader(1),
                    Text::new("Romantis"),
                    font(10.5),
                    TextColor(Color::NONE),
                    Node {
                        margin: UiRect::top(Val::Px(6.)),
                        ..default()
                    },
                ));
                for n in [4_usize, 3, 7, 8, 9, 6, 5] {
                    menu.spawn((
                        Bit::TouchButton(n),
                        Reach(Some(n)),
                        Button,
                        Node {
                            padding: UiRect::axes(Val::Px(10.), Val::Px(5.5)),
                            border: UiRect::all(Val::Px(1.)),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        BorderColor(Color::NONE),
                        BorderRadius::all(Val::Px(9.)),
                        glow_shadow(2., 6., 9.),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Bit::TouchText(n),
                            Text::new(""),
                            font(12.),
                            TextColor(Color::NONE),
                        ));
                    });
                }
                // Enemy actions (Coral-Crimson).
                menu.spawn((
                    Bit::ActionCatHeader(2),
                    Text::new("Musuh"),
                    font(10.5),
                    TextColor(Color::NONE),
                    Node {
                        margin: UiRect::top(Val::Px(6.)),
                        ..default()
                    },
                ));
                for (h_idx, action) in [
                    HostileAction::Slap,
                    HostileAction::Punch,
                    HostileAction::Part,
                ]
                .into_iter()
                .enumerate()
                {
                    menu.spawn((
                        Bit::HostileBtn(h_idx),
                        HostileButton(action),
                        Button,
                        Node {
                            padding: UiRect::axes(Val::Px(10.), Val::Px(5.5)),
                            border: UiRect::all(Val::Px(1.)),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        BorderColor(Color::NONE),
                        BorderRadius::all(Val::Px(9.)),
                        glow_shadow(2., 6., 9.),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Bit::HostileText(h_idx),
                            Text::new(""),
                            font(12.),
                            TextColor(Color::NONE),
                        ));
                    });
                }
                menu.spawn((
                    Bit::KillButton,
                    KillButton,
                    Button,
                    Node {
                        padding: UiRect::axes(Val::Px(10.), Val::Px(5.5)),
                        border: UiRect::all(Val::Px(1.)),
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    BorderColor(Color::NONE),
                    BorderRadius::all(Val::Px(9.)),
                    glow_shadow(2., 6., 9.),
                ))
                .with_children(|b| {
                    b.spawn((
                        Bit::KillText,
                        Text::new(""),
                        font(12.),
                        TextColor(Color::NONE),
                    ));
                });
            });
            root.spawn((
                Bit::Debug,
                Node {
                    top: Val::Percent(8.),
                    right: Val::Px(12.),
                    width: Val::Px(500.),
                    padding: UiRect::all(Val::Px(12.)),
                    border: UiRect::all(Val::Px(1.)),
                    display: Display::None,
                    ..absolute()
                },
                BackgroundColor(SLATE_RECESSED),
                BorderColor(SLATE_HAIRLINE),
                BorderRadius::all(Val::Px(12.)),
                glow_shadow(6., 14., 10.),
            ))
            .with_children(|debug| {
                debug.spawn((
                    Bit::DebugText,
                    Text::new(""),
                    font(11.),
                    TextColor(FRIENDLY_ACCENT.mix(&PAPER, 0.45)),
                ));
            });
        });
    commands.insert_resource(art);
    commands
        .spawn((
            Bit::Prompt,
            Node {
                width: Val::Px(260.),
                justify_content: JustifyContent::Center,
                ..absolute()
            },
            ZIndex(24),
            Visibility::Hidden,
        ))
        .with_children(|prompt| {
            prompt
                .spawn((
                    Bit::PromptPill,
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.),
                        padding: UiRect::axes(Val::Px(11.), Val::Px(6.)),
                        ..default()
                    },
                    BorderRadius::all(Val::Px(7.)),
                    skin::Tone::Cap,
                ))
                .with_children(|pill| {
                    pill.spawn((
                        Bit::PromptKey,
                        Node {
                            column_gap: Val::Px(6.),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                    ))
                    .with_children(|key| {
                        key.spawn((
                            hud::Near,
                            skin::Drawn(skin::Sign::Talk, skin::Ink::Main),
                            Node {
                                width: Val::Px(26.),
                                height: Val::Px(26.),
                                ..default()
                            },
                        ));
                        key.spawn((
                            Bit::PromptKeyText,
                            Text::new("Enter"),
                            font(10.5),
                            skin::Ink::Accent,
                        ));
                    });
                    pill.spawn((Bit::PromptText, Text::new(""), font(12.5), skin::Ink::Main));
                });
        });
    for k in 0..2 {
        let place = Node {
            padding: UiRect::axes(Val::Px(CAPTION_ROOM.x), Val::Px(CAPTION_ROOM.y)),
            ..absolute()
        };
        commands
            .spawn((
                Bit::Caption(k),
                place,
                BackgroundColor(Color::NONE),
                BorderRadius::all(Val::Px(9.)),
                ZIndex(23),
                Visibility::Hidden,
            ))
            .with_children(|c| {
                c.spawn((
                    Bit::CaptionText(k),
                    Text::new(""),
                    font(CAPTION),
                    TextColor(Color::NONE),
                    TextLayout::new_with_linebreak(LineBreak::NoWrap),
                ));
            });
    }
    commands
        .spawn((
            Bit::Release,
            Node {
                width: Val::Percent(100.),
                bottom: Val::Percent(6.),
                justify_content: JustifyContent::Center,
                ..absolute()
            },
            ZIndex(24),
            Visibility::Hidden,
        ))
        .with_children(|line| {
            line.spawn((
                Bit::ReleasePill,
                Release,
                Button,
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.),
                    padding: UiRect::axes(Val::Px(13.), Val::Px(7.)),
                    border: UiRect::all(Val::Px(1.)),
                    ..default()
                },
                BackgroundColor(INK),
                BorderColor(GOLD.with_alpha(0.5)),
                BorderRadius::all(Val::Px(12.)),
                glow_shadow(6., 14., 10.),
            ))
            .with_children(|pill| {
                pill.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(7.), Val::Px(2.)),
                        ..default()
                    },
                    BackgroundColor(GOLD),
                    BorderRadius::all(Val::Px(6.)),
                ))
                .with_children(|key| {
                    key.spawn((
                        Text::new("X"),
                        font(10.5),
                        TextColor(Color::srgb(0.06, 0.09, 0.11)),
                    ));
                });
                pill.spawn((
                    Bit::ReleaseText,
                    Text::new(""),
                    font(12.5),
                    TextColor(PAPER),
                ));
                pill.spawn((Bit::ReleaseNote, Text::new(""), font(11.), TextColor(DIM)));
            });
        });
}

/// Faces the debug panel and the studio can show: every cue but a nod, a
/// shake of the head and a cough.
pub(crate) const FACES: [Cue; 28] = {
    let mut out = [Cue::Calm; 28];
    let (mut i, mut k) = (0, 0);
    while i < Cue::ALL.len() {
        if !matches!(Cue::ALL[i], Cue::Nod | Cue::Shake | Cue::Cough) {
            out[k] = Cue::ALL[i];
            k += 1;
        }
        i += 1;
    }
    out
};

pub(super) fn face_name(cue: Cue) -> String {
    format!("{} ({})", cue.name().get(Lang::Id), cue.key())
}

/// A face by its name in either language, a word for it, or the stance or
/// feeling it shows.
pub(super) fn face_named(name: &str) -> Option<Cue> {
    let name = name.trim().to_lowercase();
    if name.is_empty() {
        return None;
    }
    let named = |c: &Cue| c.key() == name || c.name().get(Lang::Id) == name;
    let begins = |c: &Cue| c.key().starts_with(&name) || c.name().get(Lang::Id).starts_with(&name);
    FACES
        .iter()
        .copied()
        .find(named)
        .or_else(|| Cue::parse(&name).map(|(c, _)| c).filter(|c| !c.gesture()))
        .or_else(|| FACES.iter().copied().find(begins))
        .or_else(|| {
            mood::STANCES
                .iter()
                .find(|s| mood::label(**s) == name || format!("{s:?}").to_lowercase() == name)
                .map(|s| Cue::of_stance(*s).0)
        })
        .or_else(|| {
            Emotion::ALL
                .iter()
                .find(|e| {
                    e.name().get(Lang::Id) == name
                        || e.name().get(Lang::En) == name
                        || format!("{e:?}").to_lowercase() == name
                })
                .map(|e| Cue::of_emotion(*e))
        })
}

/// One of the two who talk, as the camera sees them.
#[derive(Clone, Copy, Debug)]
struct Subject {
    at: Vec3,
    scale: f32,
    eyes: Vec3,
    /// How far the head is from where it rests: followed slowly, followed
    /// quickly and as it is this very moment.
    head: [Vec3; 3],
    /// The hand they gesture with, 0 the right one.
    hand: usize,
    palms: [Vec3; 2],
}

/// Where the camera stands, what it looks at and the face it keeps sharp:
/// over the player's shoulder on `side`, 1 for the right one.
fn shot(
    me: &Subject,
    them: &Subject,
    (side, hands): (f32, f32),
    age: f32,
    floor: &dyn Fn(Vec3) -> f32,
) -> [Vec3; 3] {
    let (forward, right, _) = between(me, them);
    // The shot goes with the two of them, softly: down with somebody who
    // sinks to the ground, back with a flinch. It is turned after them
    // quicker than it is carried.
    let ([mine, ..], [carried, turned, now]) = (me.head, them.head);
    let face = them.at + Vec3::Y * 1.5 * them.scale + turned * 0.85;
    let mut eye = shoulder(me, them, side) + mine * 0.5 + Vec3::Y * (carried.y * 0.30).min(0.);
    // Somebody down on the ground is looked at from beside the player, not
    // past their back.
    let low = ease(((-carried.y - 0.34) / 0.34).clamp(0., 1.));
    let beside = me.at - forward * 0.40 + right * side * 1.20 + Vec3::Y * 1.12 * me.scale;
    eye = eye.lerp(beside, low);
    // Two faces a hand apart are seen from the side: from behind the player
    // there would be nothing left of the other.
    let mine = me.at + Vec3::Y * 1.5 * me.scale + mine * 0.85;
    let heads = (face - mine).xz().length();
    let hands = ease(hands);
    let close = ease(((0.66 - heads) / 0.22).clamp(0., 1.)) * (1. - hands);
    let middle = mine.lerp(face, 0.5);
    let aside = middle + right * side * 1.40 - forward * 0.24 + Vec3::Y * 0.10;
    eye = eye.lerp(aside, close);
    let face = face.lerp(middle, close);
    // Hands are given lower down, where the panel would cover them: for that
    // it stands back and sees both of them whole.
    let ground = 0.5 * (me.at.y + them.at.y);
    let waist = middle.with_y(ground + 1.21 * 0.5 * (me.scale + them.scale));
    let back = waist + right * side * 2.20 - forward * 0.55 + Vec3::Y * 0.26;
    eye = eye.lerp(back, hands);
    let face = face.lerp(waist, hands);
    let close = close.max(hands);
    // A slow push toward the listener keeps the frozen frame alive.
    eye += (face - eye).normalize_or_zero() * (age * 0.03).min(0.22);
    eye.y = eye.y.max(floor(eye) + 0.45);
    // Their face a little off the middle, away from the player's back, and
    // in the upper third: the hands are to be seen above the panel.
    let sight = face - eye;
    let beside = sight.cross(Vec3::Y).normalize_or_zero() * side;
    let down = (0.090 - 0.045 * close + 0.06 * low) * (1. - hands);
    let look = face - (beside * 0.114 * (1. - close) + Vec3::Y * down) * sight.length();
    // Whoever jumps up quicker than the camera follows stays in the picture.
    let rest = Transform::from_translation(eye).looking_at(look, Vec3::Y);
    let head = them.at + Vec3::Y * 1.56 * them.scale + now;
    let more = keep(rest.rotation.inverse() * (head - eye)) * (1. - close);
    let (yaw, pitch, _) = rest.rotation.to_euler(EulerRot::YXZ);
    let turn = Quat::from_euler(EulerRot::YXZ, yaw - more.x, pitch + more.y, 0.);
    [eye, eye + turn * Vec3::NEG_Z * eye.distance(look), face]
}

/// The way from the player to the other, to the right of it, and how far
/// apart they stand as far as the camera cares.
fn between(me: &Subject, them: &Subject) -> (Vec3, Vec3, f32) {
    let across = (them.at - me.at).with_y(0.);
    let forward = if across.length() > 0.05 {
        across.normalize()
    } else {
        Vec3::Z
    };
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    (forward, right, across.length().clamp(0.6, 2.6))
}

/// Behind one shoulder of the player.
fn shoulder(me: &Subject, them: &Subject, side: f32) -> Vec3 {
    let (forward, right, gap) = between(me, them);
    me.at - forward * (0.85 + 0.10 * gap) + right * side * 0.95 + Vec3::Y * 1.69 * me.scale
}

/// The shoulder that leaves the hand they gesture with in the open, unless
/// something stands in the way there and not on the other side.
fn choose_side(me: &Subject, them: &Subject, hidden: &dyn Fn(Vec3, Vec3) -> bool) -> f32 {
    let side = if them.hand == 0 { -1. } else { 1. };
    let blocked = |side: f32| hidden(shoulder(me, them, side), them.at);
    if blocked(side) && !blocked(-side) {
        -side
    } else {
        side
    }
}

/// Whether a trunk, a boulder or the landmark stands on the line between two
/// places. Stalls, wells and beds are lower than the camera looks.
pub(crate) fn hidden(control: &direct::Control, from: Vec3, to: Vec3) -> bool {
    use chronicles_core::harvest::Source;
    let (from, to) = (from.xz(), to.xz());
    let way = to - from;
    let on = |p: Vec2, r: f32| {
        let t = ((p - from).dot(way) / way.length_squared().max(1e-4)).clamp(0., 1.);
        (from + way * t).distance(p) < r
    };
    let landmark = control.local(chronicles_core::GroundPoint { x: 0, z: -30 });
    on(landmark, 0.95)
        || control
            .sites
            .iter()
            .filter(|id| !control.removed.contains(id))
            .any(|id| {
                let r = if id.source == Source::Tree {
                    0.28
                } else {
                    0.70
                };
                on(control.local(id.position()), r)
            })
}

/// Multi-party wide over-the-shoulder shot framing every NPC in `npcs` clearly
/// above the bottom dialogue panel with smooth focal tracking across speakers.
#[allow(clippy::too_many_arguments)]
fn group_shot(
    me: &Subject,
    npcs: &[Subject],
    active_idx: usize,
    (side, hands): (f32, f32),
    age: f32,
    prev_focus: Option<Vec3>,
    dt: f32,
    aspect: f32,
    floor: &dyn Fn(Vec3) -> f32,
) -> ([Vec3; 3], f32, Vec3) {
    let n = npcs.len().max(1);
    let center_at = npcs.iter().fold(Vec3::ZERO, |acc, s| acc + s.at) / n as f32;
    let center_face = npcs.iter().fold(Vec3::ZERO, |acc, s| {
        acc + s.at + Vec3::Y * 1.48 * s.scale + s.head[1] * 0.65
    }) / n as f32;
    let active = &npcs[active_idx.min(n - 1)];
    let active_face = active.at + Vec3::Y * 1.48 * active.scale + active.head[1] * 0.65;
    let target_face = center_face.lerp(active_face, 0.22);
    let alpha = (1. - (-5.0 * dt.max(0.)).exp()).clamp(0., 1.);
    let face = prev_focus.map_or(target_face, |prev| prev.lerp(target_face, alpha));

    let across = (center_at - me.at).with_y(0.);
    let forward = if across.length() > 0.05 {
        across.normalize()
    } else {
        Vec3::Z
    };
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let (mut min_p, mut max_p) = (f32::INFINITY, f32::NEG_INFINITY);
    for npc in npcs {
        let proj = (npc.at - center_at).dot(right);
        min_p = min_p.min(proj);
        max_p = max_p.max(proj);
    }
    let span = (max_p - min_p).max(0.6);
    let hands = ease(hands);
    let back_dist = 1.55 + 0.42 * span;
    let side_dist = 1.15 + 0.15 * span;
    let mut eye = me.at - forward * back_dist
        + right * side * side_dist
        + Vec3::Y * 1.66 * me.scale
        + me.head[0] * 0.35;
    let wide_hands = center_at.with_y(me.at.y + 1.25 * me.scale)
        + right * side * (2.25 + 0.35 * span)
        - forward * 1.15
        + Vec3::Y * 0.25;
    eye = eye.lerp(wide_hands, hands);
    eye += (face - eye).normalize_or_zero() * (age * 0.025).min(0.16);
    let fov = (FOV + 0.12 + 0.04 * (npcs.len().saturating_sub(2) as f32)).clamp(FOV, 0.84);

    let aim_from = |e: Vec3| {
        let sight = face - e;
        let beside = sight.cross(Vec3::Y).normalize_or_zero() * side;
        let down = 0.075 * (1. - hands);
        face - (beside * 0.055 * (1. - hands) + Vec3::Y * down) * sight.length()
    };

    let tan_v = (fov * 0.5).tan();
    let tan_h = tan_v * aspect.max(0.5);
    let fits = |e: Vec3| {
        let look = aim_from(e);
        let rot = Transform::from_translation(e)
            .looking_at(look, Vec3::Y)
            .rotation;
        let inv = rot.inverse();
        npcs.iter().all(|npc| {
            let head = npc.at + Vec3::Y * 1.56 * npc.scale;
            let local = inv * (head - e);
            let depth = -local.z;
            depth > 0.2
                && (local.x.abs() / (depth * tan_h)) <= 0.72
                && (local.y.abs() / (depth * tan_v)) <= 0.58
        })
    };
    let mut step = 0;
    while !fits(eye) && step < 8 {
        eye -= forward * 0.15;
        step += 1;
    }
    eye.y = eye.y.max(floor(eye) + 0.45);
    let look = aim_from(eye);
    ([eye, look, face], fov, face)
}

/// Choose the shot: over the player's shoulder onto the listener's
/// face, reached by a swoop from the isometric camera that starts as a far
/// telephoto lens matching the orthographic view, so the cut is seamless.
#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn frame(
    talk: Res<Talk>,
    player: Res<market::Player>,
    control: Res<direct::Control>,
    roots: Speakers,
    camera: Query<(&Transform, &Projection), MainCamera>,
    mut ring: Query<&mut Visibility, With<travel::Destination>>,
    (together, time, real): (Res<Together>, Res<Time>, Option<Res<Time<Real>>>),
    sun: Query<&Transform, With<daylight::KeyLight>>,
    windows: Query<&Window>,
    mut cut: ResMut<Cut>,
) {
    let (Some(s), true) = (talk.session.as_ref(), talk.depth > 0.) else {
        cut.from = None;
        cut.director = default();
        cut.group = default();
        cut.shot = None;
        cut.near = None;
        cut.side = None;
        cut.group_focus = None;
        cut.hands = 0.;
        return;
    };
    let at = |i: usize| {
        roots
            .iter()
            .find(|(r, ..)| r.0 == direct::actor(i))
            .map(|(_, t, pose)| Subject {
                at: t.translation,
                scale: t.scale.y,
                eyes: t.transform_point(pose.eye_center()),
                head: [pose.lean(), pose.track(), pose.away()].map(|l| t.rotation * (l * t.scale)),
                hand: pose.handed(),
                palms: [pose.palm(0), pose.palm(1)],
            })
    };
    let (Some(me), Some(them)) = (at(player.index), at(s.partner)) else {
        return;
    };
    // The ring round the player's feet belongs to the view from above.
    if talk.depth > 0.25 {
        for mut seen in &mut ring {
            *seen = Visibility::Hidden;
        }
    }
    if cut.from.is_none() {
        let Ok((t, lens)) = camera.single() else {
            return;
        };
        let height = match lens {
            Projection::Orthographic(o) => o.area.height().max(1.),
            Projection::Perspective(p) => 2. * 20. * (p.fov * 0.5).tan(),
            _ => 10.,
        };
        cut.from = Some((*t, height));
        if talk.cinematic
            && let Projection::Perspective(p) = lens
        {
            cut.director.game_fov = Some(p.fov);
        }
    }
    let Some((from, height)) = cut.from else {
        return;
    };
    // It keeps to one side for as long as they talk.
    let side = *cut
        .side
        .get_or_insert_with(|| choose_side(&me, &them, &|a, b| hidden(&control, a, b)));
    // It goes back for hands as they reach out, and in again after it.
    let dt = real.map_or(time.delta_secs(), |r| r.delta_secs()).min(0.1);
    let meet =
        f32::from(together.hands_meet(player.index)).max(if together.resisted(player.index) {
            0.75
        } else {
            0.
        });
    cut.hands += (meet - cut.hands).clamp(-0.9 * dt, 1.3 * dt);
    // The shot at rest.
    let floor = |p: Vec3| control.floor(p.x, p.z, true);
    let aspect = windows
        .single()
        .map_or(16. / 9., |w| (w.width() / w.height().max(1.)).max(0.5));
    let group = if let (Some(trio), [companion]) = (&talk.trio, talk.companions.as_slice())
        && !s.reaching
        && !together.busy(player.index)
        && !together.busy(s.partner)
        && !together.busy(companion.partner)
        && let Some(other) = at(companion.partner)
    {
        cut.group.frame(
            trio,
            [
                (player.index, me),
                (s.partner, them),
                (companion.partner, other),
            ],
            aspect,
            dt,
            s.leaving,
            &control,
        )
    } else {
        cut.group = default();
        None
    };
    let ([eye, look, face], lens) = if let Some(frame) = group {
        frame
    } else if !talk.companions.is_empty() {
        let npcs: Vec<Subject> = talk.participants().into_iter().filter_map(at).collect();
        if npcs.len() >= 2 {
            let (views, group_fov, smoothed) = group_shot(
                &me,
                &npcs,
                0,
                (side, cut.hands),
                s.age,
                cut.group_focus,
                dt,
                aspect,
                &floor,
            );
            cut.group_focus = Some(smoothed);
            (views, group_fov)
        } else {
            cut.group_focus = None;
            (shot(&me, &them, (side, cut.hands), s.age, &floor), FOV)
        }
    } else {
        cut.group_focus = None;
        (shot(&me, &them, (side, cut.hands), s.age, &floor), FOV)
    };
    // In an upright window there is no room beside a face: it comes to the
    // middle, and nearer.
    let tall = windows.single().map_or(0., |w| 1. - w.width() / w.height());
    let tall = if group.is_some() {
        0.
    } else {
        (tall / 0.4375).clamp(0., 1.) * (1. - ease(cut.hands))
    };
    let look = look.lerp(face.with_y(look.y), 0.85 * tall);
    let lens = lens * (1. - 0.30 * tall);
    let deed = staged(&together, player.index);
    cut.director.bows = talk.bow.is_some();
    let ([eye, look, face], lens) = if talk.cinematic
        && talk.companions.is_empty()
        && (deed.is_some() || !together.busy(player.index))
        && !s.reaching
    {
        cut.director
            .frame(s, [&me, &them], side, aspect, dt, &control, deed)
            .unwrap_or(([eye, look, face], lens))
    } else {
        ([eye, look, face], lens)
    };
    if let Ok(sun) = sun.single() {
        let back = sun.forward().dot((eye - face).normalize_or_zero());
        cut.shade = ease((0.35 + back).clamp(0., 1.));
    }
    let near = eye.distance(look);
    let rest = Transform::from_translation(eye).looking_at(look, Vec3::Y);
    let (yaw1, pitch1, _) = rest.rotation.to_euler(EulerRot::YXZ);
    // The isometric camera, seen as a telephoto lens from far behind.
    let back = *from.forward();
    let depth_of_view = (look - from.translation).dot(back).max(1.);
    let (far, height): (f32, f32) = cut
        .director
        .game_fov
        .map_or((depth_of_view + 55., height), |fov| {
            (depth_of_view, 2. * depth_of_view * (0.5 * fov).tan())
        });
    let start = from.translation + back * depth_of_view;
    let k = ease(talk.depth);
    let (yaw0, pitch0, _) = from.rotation.to_euler(EulerRot::YXZ);
    let turn = (yaw1 - yaw0).sin().atan2((yaw1 - yaw0).cos());
    let rotation = Quat::from_euler(
        EulerRot::YXZ,
        yaw0 + turn * k,
        pitch0 + (pitch1 - pitch0) * k,
        0.,
    );
    let distance = (far.ln() + (near.ln() - far.ln()) * k).exp();
    let view_height =
        ((height).ln() + ((2. * near * (lens * 0.5).tan()).ln() - height.ln()) * k).exp();
    let target = start.lerp(look, k);
    let eye = target - rotation * Vec3::NEG_Z * distance;
    let fov = 2. * (view_height * 0.5 / distance).atan();
    cut.shot = Some((
        Transform::from_translation(eye).with_rotation(rotation),
        fov,
    ));
    cut.focus = eye.distance(face);
    cut.near = talk.trio.as_ref().map(|_| {
        if talk.depth >= SETTLED && group.is_some() {
            cut.group.near()
        } else {
            0.035
        }
    });
    cut.distance = distance;
    cut.iso = depth_of_view;
    // Only the settled shot cuts the world short; the swoop keeps it all.
    cut.far = if talk.depth >= SETTLED {
        distance + FOG_REACH + 4.
    } else {
        FAR
    };
}

/// How far the camera has to turn, to the right and up, for a head it sees at
/// `p` to stay well inside the picture: room for the hair above it, and below
/// it the panel with the words.
fn keep(p: Vec3) -> Vec2 {
    let hold = |a: f32, least: f32, most: f32| {
        let over = a - a.clamp(least, most);
        over * over.abs() / (over.abs() + 0.03)
    };
    let half = FOV * 0.5;
    Vec2::new(
        hold(p.x.atan2(-p.z), -half, half),
        hold(p.y.atan2(-p.z), -0.30 * half, 0.40 * half),
    )
}

/// Fog, focus, colour and a soft key light for the conversation shot.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
fn grade(
    mut commands: Commands,
    talk: Res<Talk>,
    mut cut: ResMut<Cut>,
    mut fog: Query<&mut DistanceFog, MainCamera>,
    mut cameras: Query<Lens, MainCamera>,
    (mut fill, cinema): (
        Query<(Entity, &mut RenderLayers), With<viewpoint::PortraitFill>>,
        Option<Res<cinema::Cinema>>,
    ),
    mut lights: Query<
        (&mut DirectionalLight, &mut Transform),
        (Without<Camera3d>, Without<daylight::KeyLight>),
    >,
    (mut sun, mut sky, clear): (
        Query<(&mut DirectionalLight, &mut CascadeShadowConfig), With<daylight::KeyLight>>,
        Query<
            &mut Transform,
            (
                With<MeshMaterial3d<daylight::Sky>>,
                Without<daylight::Offshore>,
                Without<daylight::peaks::Mountains>,
                Without<DirectionalLight>,
                Without<Camera3d>,
            ),
        >,
        Res<ClearColor>,
    ),
) {
    let settled = talk.depth >= SETTLED && cut.shot.is_some();
    // The gameplay camera sees layer zero. Keep the studio light on its
    // own layer again as soon as the rehearsal returns the camera.
    if talk.trio.is_some()
        && let Ok((_, mut layers)) = fill.single_mut()
    {
        let portrait = RenderLayers::layer(1);
        layers.set_if_neq(if cut.shot.is_some() {
            portrait.with(0)
        } else {
            portrait
        });
    }
    // The sky dome follows the camera; it shrinks to sit just inside the
    // settled shot's far plane, behind the fog, so the sky still shows.
    if let Ok(mut dome) = sky.single_mut() {
        let scale = if settled {
            (cut.far - 1.) / SKY_RADIUS
        } else {
            1.
        };
        if dome.scale.x != scale {
            dome.scale = Vec3::splat(scale);
        }
    }
    // Once the shot settles, the sun's shadows reach only as far as the shot
    // can see, so the graphics card draws far fewer of them.
    if let Ok((mut sunlight, mut config)) = sun.single_mut() {
        if settled {
            if cut.shadows.is_none() {
                cut.shadows = Some((sunlight.shadow_depth_bias, config.clone()));
                sunlight.shadow_depth_bias = viewpoint::CLOSE;
            }
            // The first map is for the two who talk and for their hair.
            let near = cut.focus + 0.6;
            if config.bounds.len() != 3 || (config.bounds[0] - near).abs() > 0.02 {
                *config = CascadeShadowConfig {
                    bounds: vec![near, near.max(3.) * 2., 36.],
                    overlap_proportion: 0.2,
                    minimum_distance: 0.1,
                };
            }
        } else if let Some((bias, old)) = cut.shadows.take() {
            sunlight.shadow_depth_bias = bias;
            *config = old;
        }
    }
    let Ok((camera, view, grading, focus)) = cameras.single_mut() else {
        return;
    };
    let k = ease(talk.depth);
    if cut.shot.is_none() || k <= 0. {
        // Close to two people the camera of a film keeps only them sharp.
        match (cinema.as_ref().and_then(|c| c.focus), focus) {
            (Some(far), Some(mut f)) => {
                f.focal_distance += (far - f.focal_distance) * 0.12;
                f.aperture_f_stops = 5.6;
            }
            (Some(far), None) => {
                commands.entity(camera).insert(DepthOfField {
                    mode: DepthOfFieldMode::Gaussian,
                    focal_distance: far,
                    aperture_f_stops: 5.6,
                    max_circle_of_confusion_diameter: 20.,
                    ..default()
                });
            }
            (None, Some(_)) => {
                commands.entity(camera).remove::<DepthOfField>();
            }
            (None, None) => {}
        }
        if std::mem::take(&mut cut.graded)
            && let Some(mut grading) = grading
        {
            grading.global.post_saturation = 1.;
            grading.global.exposure = 0.;
            grading.global.temperature = 0.;
        }
        return;
    }
    if let Ok(mut fog) = fog.single_mut() {
        // At the start the fog sits where the isometric view had it. It
        // closes before the far plane and thickens fully, so the world the
        // shot leaves undrawn is hidden.
        let start = cut.distance + (29. - cut.iso) * (1. - k) + 5. * k;
        let near = (start + 72.).min(cut.distance + FOG_REACH).max(start + 8.);
        let end = start + 72. + (near - start - 72.) * k;
        fog.falloff = FogFalloff::Linear { start, end };
        // Past its end the fog becomes the sky's own horizon colour.
        let thin = fog.color.to_linear();
        let horizon = clear.0.to_linear();
        fog.color = Color::LinearRgba(LinearRgba {
            red: thin.red + (horizon.red - thin.red) * k,
            green: thin.green + (horizon.green - thin.green) * k,
            blue: thin.blue + (horizon.blue - thin.blue) * k,
            alpha: thin.alpha + (1. - thin.alpha) * k,
        });
    }
    let stops = 40. + (2.4 - 40.) * k * k;
    match focus {
        Some(mut f) => {
            f.focal_distance = cut.focus;
            f.aperture_f_stops = stops;
        }
        None => {
            commands.entity(camera).insert(DepthOfField {
                mode: DepthOfFieldMode::Gaussian,
                focal_distance: cut.focus,
                aperture_f_stops: stops,
                max_circle_of_confusion_diameter: 28.,
                ..default()
            });
        }
    }
    if let Some(mut grading) = grading {
        grading.global.post_saturation = 1. - 0.10 * k;
        grading.global.exposure = -0.06 * k;
        grading.global.temperature = if talk.cinematic { 0. } else { -0.01 * k };
        cut.graded = true;
    }
    if let Ok((id, _)) = fill.single()
        && let Ok((mut light, mut transform)) = lights.get_mut(id)
    {
        // Whoever has the sun behind them is not left in the dark.
        light.illuminance = (1000. + 2500. * cut.shade) * k;
        if talk.cinematic {
            light.illuminance += (900. + 7000. * cut.shade) * k;
        }
        // In the midday group the reverse is in shade. A softer frontal
        // bounce keeps Arthur's eyes readable against the sunlit road.
        let offset = if talk.trio.is_some() && !talk.companions.is_empty() {
            light.illuminance = (1800. + 3700. * cut.shade) * k;
            0.19
        } else {
            0.42
        };
        transform.rotation =
            view.rotation * Quat::from_rotation_y(offset) * Quat::from_rotation_x(0.12);
    }
}

/// While the voice thinks and writes, draw at 30 frames a second so the
/// graphics card has room for the model, and faces still move like faces.
fn throttle(talk: Res<Talk>, settings: Option<ResMut<WinitSettings>>) {
    let Some(mut settings) = settings else { return };
    let thinking = talk
        .session
        .as_ref()
        .is_some_and(|s| s.thinking().is_some());
    let working = talk.session.as_ref().is_some_and(|s| s.working());
    let (focused, unfocused) = if thinking || working {
        let slow = UpdateMode::reactive_low_power(std::time::Duration::from_millis(33));
        (slow, slow)
    } else {
        let game = WinitSettings::game();
        (game.focused_mode, game.unfocused_mode)
    };
    if (settings.focused_mode, settings.unfocused_mode) != (focused, unfocused) {
        settings.focused_mode = focused;
        settings.unfocused_mode = unfocused;
    }
}

pub(super) fn dots(t: f32) -> &'static str {
    ["", ".", "..", "..."][((t * 2.6) as usize) % 4]
}

fn voice_note(state: &VoiceState) -> &'static str {
    match state {
        VoiceState::Idle => "",
        VoiceState::Starting => "AI lokal dimuat...",
        VoiceState::Ready(_) => "AI lokal",
        VoiceState::Off(_) => "balasan bawaan",
    }
}

/// Whether a change is good news for the player.
fn kind(label: &str, up: bool) -> bool {
    matches!(label, "takut" | "kesal") != up
}

/// Words over somebody's head: where they stand on the screen, and how much
/// of them there is to see.
struct Over {
    at: Vec2,
    size: Vec2,
    text: String,
    fade: f32,
}

/// The text in lines of about the same length. No letter is lost or added, so
/// it can be shown as far as it has been said without a word that jumps from
/// one line to the next.
fn lines(text: &str) -> String {
    let mut out: Vec<char> = text.chars().collect();
    let rows = out.len().div_ceil(LINE).max(1);
    let wide = (out.len().div_ceil(rows) + 3).min(LINE);
    let (mut start, mut space) = (0, None);
    for i in 0..out.len() {
        if out[i] == ' ' {
            space = Some(i);
        }
        if i - start >= wide
            && let Some(at) = space.take()
        {
            out[at] = '\n';
            start = at + 1;
        }
    }
    out.into_iter().collect()
}

/// Puts what two people say over their heads, the newest line first. `head`
/// is where a head is on the screen, `far` how far off in metres, and
/// `prompt` whoever has the prompt over their head already.
fn over(
    captions: &[chat::Caption],
    head: &dyn Fn(usize) -> Option<Vec2>,
    far: &dyn Fn(usize) -> f32,
    prompt: Option<usize>,
    width: f32,
) -> Vec<Over> {
    let mut out: Vec<Over> = Vec::new();
    for c in captions {
        let near = 1. - ease((far(c.who) - READS[0]) / (READS[1] - READS[0]));
        let Some(at) = head(c.who).filter(|_| near > 0.) else {
            continue;
        };
        let text = lines(&c.entry.text);
        let wide = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
        let rows = text.lines().count();
        let size = Vec2::new(
            (wide as f32 * 0.6 * CAPTION).ceil() + 2.,
            rows as f32 * 1.2 * CAPTION,
        ) + 2. * CAPTION_ROOM;
        let up = if prompt == Some(c.who) { 42. } else { 8. };
        let mut at = at - Vec2::new(0.5 * size.x, size.y + up);
        at.x = at.x.clamp(8., (width - size.x - 8.).max(8.));
        let mut fade = c.shows * near;
        if let Some(newer) = out.first() {
            // What was said before makes room.
            if meet((at, size), (newer.at, newer.size)) {
                at.y = newer.at.y - size.y - 5.;
            }
            fade *= 0.6;
        }
        let text = text.chars().take(c.entry.shown as usize).collect();
        out.push(Over {
            at,
            size,
            text,
            fade,
        });
    }
    // Under the top of the screen the older line keeps its place.
    for o in &mut out {
        o.at.y = o.at.y.max(TOP);
    }
    if let [newer, older] = &mut out[..]
        && meet((newer.at, newer.size), (older.at, older.size))
    {
        newer.at.y = older.at.y + older.size.y + 5.;
    }
    out
}

/// Whether two boxes on the screen come nearer than a few pixels.
fn meet(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> bool {
    let apart = (a.0 + 0.5 * a.1 - b.0 - 0.5 * b.1).abs();
    let room = 0.5 * (a.1 + b.1) + 4.9;
    apart.x < room.x && apart.y < room.y
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn show(
    talk: Res<Talk>,
    speech: Res<Speech>,
    time: Res<Time>,
    real: Option<Res<Time<Real>>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), MainCamera>,
    roots: Query<(&ResidentVisual, &Transform, &figure::Pose)>,
    (together, player, ailing): (Res<Together>, Res<market::Player>, Res<ailing::Ailing>),
    (chats, editor, leaf, blade): (
        Res<chat::Chats>,
        Res<studio::Editor>,
        Res<Leaf>,
        Res<blade::Blade>,
    ),
    (folk, art): (Option<Res<folk::Folk>>, Res<UiArt>),
    mut nodes: Query<Piece>,
    mut texts: Query<(&Bit, &mut Text, &mut TextColor)>,
    mut spans: Query<(&Bit, &mut TextSpan, &mut TextColor), Without<Text>>,
) {
    let clock = real.map_or(time.elapsed_secs(), |r| r.elapsed_secs());
    let (width, height) = windows
        .single()
        .map_or((1280., 720.), |w| (w.width(), w.height()));
    // The panel makes room for the words of a film.
    let k = ease(talk.depth) * (1. - ease(talk.film));
    let s = talk.session.as_ref();
    let head = |i: usize| {
        let (c, g) = camera.single().ok()?;
        let (_, t, pose) = roots.iter().find(|(r, _, _)| r.0 == direct::actor(i))?;
        let over = if ailing.lies(i) {
            pose.joint(chronicles_motion::bone::CHEST) + Vec3::Y * 0.5
        } else {
            t.translation + Vec3::Y * 2.0 * t.scale.y
        };
        c.world_to_viewport(g, over).ok()
    };
    let dark = if editor.open {
        0.
    } else {
        ailing.dark(player.index)
    };
    let tint = mood::tint(s.and_then(|s| s.mood()));
    let age = s.map_or(9., |s| s.age);
    let ripple_at = s
        .and_then(|s| head(s.partner))
        .unwrap_or(Vec2::new(width * 0.5, height * 0.45));
    // Someone coming over to ask is marked as they come.
    let near_at = talk
        .near
        .or(talk.caller)
        .filter(|i| s.is_none() && !together.with(player.index, *i))
        .and_then(head);
    let offer = together.offer(player.index).filter(|_| s.is_none());
    let summaries: Vec<RelationSummary> = if let Some(sess) = s {
        let mut ids = vec![sess.partner];
        for c in &talk.companions {
            if !ids.contains(&c.partner) {
                ids.push(c.partner);
            }
        }
        ids.into_iter()
            .map(|id| relation_summary(folk.as_deref(), player.index, id))
            .collect()
    } else {
        Vec::new()
    };
    let active_tier = summaries.first().map_or(RelationTier::Neutral, |r| r.tier);
    let layout_mode = arc_layout_mode(summaries.len());
    let panel_bottom = height * 0.085 + (1. - k) * 26.;
    let panel_left = width * 0.24;
    let accent = active_tier.accent();
    let captions = if s.is_none() && !editor.open {
        let at = |i: usize| {
            let (_, t, _) = roots.iter().find(|(r, _, _)| r.0 == direct::actor(i))?;
            Some(t.translation)
        };
        let far = |i: usize| {
            let both = at(i).zip(at(player.index));
            both.map_or(f32::INFINITY, |(a, b)| a.distance(b))
        };
        let prompt = talk.near.or(talk.caller);
        over(&chats.captions(), &head, &far, prompt, width)
    } else {
        Vec::new()
    };
    let input_ready = s.is_some_and(|sess| sess.thinking().is_none() && !sess.ended);
    for (bit, mut node, visibility, background, border, image, shadow, hover) in &mut nodes {
        let over = hover.is_some_and(|i| *i != Interaction::None);
        let show = |v: Option<Mut<Visibility>>, on: bool| {
            if let Some(mut v) = v {
                v.set_if_neq(if on {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        };
        match bit {
            Bit::Closing => {
                show(visibility, dark > 0.);
                if let Some(mut image) = image {
                    image.color = Color::BLACK.with_alpha(ease(1.7 * dark));
                }
            }
            Bit::Dark => {
                show(visibility, dark > 0.);
                if let Some(mut bg) = background {
                    bg.0 = Color::BLACK.with_alpha(ease((dark - 0.3) / 0.7));
                }
            }
            Bit::Veil => show(visibility, k > 0.),
            Bit::Vignette => {
                if let Some(mut image) = image {
                    image.color = tint.with_alpha(0.92 * k);
                }
            }
            Bit::Flash => {
                if let Some(mut bg) = background {
                    bg.0 = Color::srgba(0.86, 0.93, 1., 0.2 * (1. - age / 0.28).max(0.));
                }
            }
            Bit::Ripple => {
                let t = ease(age / 0.9);
                let size = 40. + t * width.max(height) * 1.7;
                node.width = Val::Px(size);
                node.height = Val::Px(size);
                node.left = Val::Px(ripple_at.x - size * 0.5);
                node.top = Val::Px(ripple_at.y - size * 0.5);
                if let Some(mut image) = image {
                    image.color = Color::srgba(0.82, 0.9, 1., 0.55 * (1. - t));
                }
            }
            Bit::Top | Bit::Bottom => {
                node.height = Val::Px(height * 0.065 * k);
                if let Some(mut bg) = background {
                    bg.0 = Color::srgba(0., 0., 0., k);
                }
            }
            Bit::Panel => {
                node.bottom = Val::Px(panel_bottom);
                if let Some(mut bg) = background {
                    bg.0 = alpha(active_tier.panel_bg(), k);
                }
                if let Some(mut b) = border {
                    b.0 = alpha(accent.with_alpha(0.68), k);
                }
                if let Some(mut sh) = shadow {
                    tint_shadow(&mut sh, 0.56 * k, accent.with_alpha(0.20 * k));
                }
            }
            Bit::MoodPill => {
                if let Some(mut bg) = background {
                    bg.0 = alpha(SLATE_RECESSED, k);
                }
                if let Some(mut b) = border {
                    b.0 = alpha(SLATE_HAIRLINE, k);
                }
            }
            Bit::EntryBox => {
                if let Some(mut bg) = background {
                    bg.0 = alpha(SLATE_RECESSED, k);
                }
                if let Some(mut b) = border {
                    b.0 = alpha(
                        if input_ready {
                            accent.with_alpha(0.62)
                        } else {
                            SLATE_HAIRLINE
                        },
                        k,
                    );
                }
                if let Some(mut sh) = shadow {
                    tint_shadow(
                        &mut sh,
                        0.32 * k,
                        if input_ready {
                            accent.with_alpha(0.18 * k)
                        } else {
                            Color::NONE
                        },
                    );
                }
            }
            Bit::Rule => {
                if let Some(mut bg) = background {
                    bg.0 = alpha(SLATE_HAIRLINE.with_alpha(0.26), k);
                }
            }
            Bit::ActionCircle => {
                let open = s.is_some_and(|s| s.reaching);
                if let Some(mut bg) = background {
                    bg.0 = alpha(
                        if open {
                            accent.with_alpha(0.28)
                        } else if over {
                            accent.with_alpha(0.20)
                        } else {
                            SLATE_RECESSED
                        },
                        k,
                    );
                }
                if let Some(mut b) = border {
                    b.0 = alpha(accent.with_alpha(if open || over { 0.95 } else { 0.62 }), k);
                }
                if let Some(mut sh) = shadow {
                    tint_shadow(
                        &mut sh,
                        0.40 * k,
                        accent.with_alpha(if open || over { 0.34 * k } else { 0.14 * k }),
                    );
                }
            }
            Bit::ActionCircleIcon => {
                if let Some(mut image) = image {
                    image.color = accent.with_alpha(k * 0.95);
                }
            }
            Bit::RelSlot(slot) => {
                let show_slot = match layout_mode {
                    ArcLayoutMode::TopOnly(n) | ArcLayoutMode::TopAndBottom(n) => *slot < n,
                    ArcLayoutMode::CrowdBar => false,
                };
                node.display = if show_slot && s.is_some() {
                    Display::Flex
                } else {
                    Display::None
                };
                if show_slot {
                    let (left_px, bottom_px, card_w, card_h) =
                        slot_rect(*slot, summaries.len(), panel_left, panel_bottom);
                    node.left = Val::Px(left_px);
                    node.bottom = Val::Px(bottom_px);
                    node.width = Val::Px(card_w);
                    node.height = Val::Px(card_h);
                    if let Some(sum) = summaries.get(*slot) {
                        let active = sum.who == talk.touch_target || *slot == 0;
                        let card_accent = sum.tier.accent();
                        if let Some(mut bg) = background {
                            let c = if over {
                                sum.tier.arc_bg().mix(&card_accent, 0.12)
                            } else {
                                sum.tier.arc_bg()
                            };
                            bg.0 = alpha(c, k * if active || over { 0.98 } else { 0.88 });
                        }
                        if let Some(mut b) = border {
                            b.0 = card_accent
                                .with_alpha(k * if active || over { 0.82 } else { 0.38 });
                        }
                        if let Some(mut sh) = shadow {
                            tint_shadow(
                                &mut sh,
                                0.50 * k,
                                card_accent
                                    .with_alpha(k * if active || over { 0.26 } else { 0.08 }),
                            );
                        }
                    }
                }
            }
            Bit::RelArc(slot) => {
                if let (Some(sum), Some(mut image)) = (summaries.get(*slot), image) {
                    image.color = sum.tier.accent().with_alpha(k * 0.12);
                }
            }
            Bit::RelBadge(slot) => {
                if let Some(sum) = summaries.get(*slot) {
                    let card_accent = sum.tier.accent();
                    if let Some(mut bg) = background {
                        bg.0 = alpha(SLATE_RECESSED, k);
                    }
                    if let Some(mut b) = border {
                        b.0 = card_accent.with_alpha(k * 0.72);
                    }
                    if let Some(mut sh) = shadow {
                        tint_shadow(&mut sh, 0.30 * k, card_accent.with_alpha(0.24 * k));
                    }
                }
            }
            Bit::RelTagPill(slot) => {
                if let Some(sum) = summaries.get(*slot) {
                    let card_accent = sum.tier.accent();
                    if let Some(mut bg) = background {
                        bg.0 = alpha(SLATE_RECESSED, k);
                    }
                    if let Some(mut b) = border {
                        b.0 = card_accent.with_alpha(k * 0.42);
                    }
                }
            }
            Bit::RelBarTrack(slot) => {
                if let Some(sum) = summaries.get(*slot) {
                    if let Some(mut bg) = background {
                        bg.0 = alpha(SLATE_RECESSED, k);
                    }
                    if let Some(mut b) = border {
                        b.0 = sum.tier.accent().with_alpha(k * 0.32);
                    }
                }
            }
            Bit::RelBarFill(slot) => {
                if let Some(sum) = summaries.get(*slot) {
                    let fill_col = sum.tier.bar_fill();
                    node.width = Val::Percent((sum.fill * 100.).clamp(5., 100.));
                    if let Some(mut bg) = background {
                        bg.0 = fill_col.with_alpha(k * 0.96);
                    }
                    if let Some(mut sh) = shadow {
                        tint_shadow(&mut sh, 0., fill_col.with_alpha(0.45 * k));
                    }
                }
            }
            Bit::RelBarTip(slot) => {
                if let (Some(sum), Some(mut bg)) = (summaries.get(*slot), background) {
                    bg.0 = sum.tier.accent().mix(&PAPER, 0.65).with_alpha(k * 0.95);
                }
            }
            Bit::RelIcon(slot) => {
                if let (Some(sum), Some(mut image)) = (summaries.get(*slot), image) {
                    image.image = match sum.tier {
                        RelationTier::Married => art.icon_rings.clone(),
                        RelationTier::Romantic => art.icon_heart.clone(),
                        RelationTier::Friendly => art.icon_star.clone(),
                        RelationTier::Hostile => art.icon_hostile.clone(),
                        RelationTier::Neutral | RelationTier::Kin => art.icon_neutral.clone(),
                    };
                    image.color = Color::WHITE.with_alpha(k);
                }
            }
            Bit::CrowdBar => {
                node.display = if layout_mode == ArcLayoutMode::CrowdBar && s.is_some() {
                    Display::Flex
                } else {
                    Display::None
                };
                node.bottom = Val::Px(panel_bottom + 8.);
                if let Some(mut bg) = background {
                    bg.0 = alpha(active_tier.panel_bg(), k);
                }
                if let Some(mut b) = border {
                    b.0 = alpha(accent.with_alpha(0.55), k);
                }
                if let Some(mut sh) = shadow {
                    tint_shadow(&mut sh, 0.45 * k, accent.with_alpha(0.16 * k));
                }
            }
            Bit::Chip(i) => {
                let chip = s.and_then(|s| s.chips.get(*i));
                node.display = if chip.is_some() {
                    Display::Flex
                } else {
                    Display::None
                };
                if let Some(chip) = chip {
                    let fade = k * (CHIP - chip.age).clamp(0., 1.) * (chip.age / 0.25).min(1.);
                    let edge = if kind(chip.label, chip.up) {
                        FRIENDLY_ACCENT
                    } else {
                        ENEMY_ACCENT
                    };
                    if let Some(mut bg) = background {
                        bg.0 = alpha(SLATE_RECESSED, fade);
                    }
                    if let Some(mut b) = border {
                        b.0 = alpha(edge.with_alpha(0.75), fade);
                    }
                    if let Some(mut sh) = shadow {
                        tint_shadow(&mut sh, 0.28 * fade, edge.with_alpha(0.24 * fade));
                    }
                }
            }
            Bit::Debug => {
                node.display = if talk.debug && s.is_some() {
                    Display::Flex
                } else {
                    Display::None
                };
                if let Some(mut sh) = shadow {
                    tint_shadow(&mut sh, 0.45 * k, SLATE_HAIRLINE.with_alpha(0.14 * k));
                }
            }
            Bit::Prompt => {
                show(visibility, near_at.is_some() || talk.notice.is_some());
                let at = near_at.unwrap_or(Vec2::new(width * 0.5, height * 0.6));
                node.left = Val::Px(at.x - 130.);
                node.top = Val::Px(at.y - 34.);
            }
            Bit::PromptKey => {
                node.display = if near_at.is_some() && talk.near.is_some() {
                    Display::Flex
                } else {
                    Display::None
                }
            }
            Bit::Help => {
                node.display = if s.is_some_and(|s| s.grave) {
                    Display::Flex
                } else {
                    Display::None
                }
            }
            Bit::Touches => {
                node.display = if s.is_some_and(|s| s.reaching) {
                    Display::Flex
                } else {
                    Display::None
                };
                node.bottom = Val::Px(panel_bottom + 6.);
                if let Some(mut bg) = background {
                    bg.0 = alpha(INK, k);
                }
                if let Some(mut b) = border {
                    b.0 = alpha(accent.with_alpha(0.55), k);
                }
                if let Some(mut sh) = shadow {
                    tint_shadow(&mut sh, 0.56 * k, accent.with_alpha(0.18 * k));
                }
            }
            Bit::TouchButton(n) => {
                let tint_cat = if matches!(n, 0..=2) {
                    FRIENDLY_ACCENT
                } else {
                    ROMANTIC_ACCENT
                };
                if let Some(mut bg) = background {
                    bg.0 = if over {
                        tint_cat.with_alpha(k * 0.22)
                    } else {
                        alpha(SLATE_RECESSED, k)
                    };
                }
                if let Some(mut b) = border {
                    b.0 = tint_cat.with_alpha(k * if over { 0.92 } else { 0.34 });
                }
                if let Some(mut sh) = shadow {
                    tint_shadow(
                        &mut sh,
                        0.28 * k,
                        if over {
                            tint_cat.with_alpha(0.32 * k)
                        } else {
                            Color::NONE
                        },
                    );
                }
            }
            Bit::HostileBtn(_) | Bit::KillButton => {
                let active_kill = *bit == Bit::KillButton && blade.menu.is_some();
                if *bit == Bit::HostileBtn(2) {
                    // There has to be something to end.
                    let bound =
                        matches!(active_tier, RelationTier::Romantic | RelationTier::Married);
                    node.display = if bound { Display::Flex } else { Display::None };
                }
                let hide_kill = *bit == Bit::KillButton
                    && s.is_none_or(|s| s.leaving || ailing.lies(s.partner));
                if *bit == Bit::KillButton {
                    node.display = if hide_kill {
                        Display::None
                    } else {
                        Display::Flex
                    };
                }
                if let Some(mut bg) = background {
                    bg.0 = if active_kill || over {
                        ENEMY_ACCENT.with_alpha(k * 0.26)
                    } else {
                        alpha(SLATE_RECESSED, k)
                    };
                }
                if let Some(mut b) = border {
                    b.0 =
                        ENEMY_ACCENT.with_alpha(k * if active_kill || over { 0.96 } else { 0.40 });
                }
                if let Some(mut sh) = shadow {
                    tint_shadow(
                        &mut sh,
                        0.28 * k,
                        if active_kill || over {
                            ENEMY_ACCENT.with_alpha(0.36 * k)
                        } else {
                            Color::NONE
                        },
                    );
                }
            }
            Bit::TouchTargetButton => {
                node.display = if s.is_some_and(|s| s.reaching) && !talk.companions.is_empty() {
                    Display::Flex
                } else {
                    Display::None
                };
                if let Some(mut bg) = background {
                    bg.0 = if over {
                        GOLD.with_alpha(k * 0.26)
                    } else {
                        alpha(SLATE_RECESSED, k)
                    };
                }
                if let Some(mut b) = border {
                    b.0 = GOLD.with_alpha(k * if over { 0.95 } else { 0.60 });
                }
                if let Some(mut sh) = shadow {
                    tint_shadow(
                        &mut sh,
                        0.25 * k,
                        if over {
                            GOLD.with_alpha(0.28 * k)
                        } else {
                            Color::NONE
                        },
                    );
                }
            }
            Bit::Caption(n) => {
                let words = captions.get(*n);
                show(visibility, words.is_some());
                if let (Some(c), Some(mut bg)) = (words, background) {
                    (node.left, node.top) = (Val::Px(c.at.x), Val::Px(c.at.y));
                    (node.width, node.height) = (Val::Px(c.size.x), Val::Px(c.size.y));
                    bg.0 = INK.with_alpha(0.76 * c.fade);
                }
            }
            Bit::Release => show(visibility, offer.is_some()),
            Bit::ReleasePill => {
                if let Some(mut bg) = background {
                    bg.0 = if over { SLATE_ELEVATED } else { INK };
                }
                if let Some(mut sh) = shadow {
                    tint_shadow(
                        &mut sh,
                        0.52,
                        GOLD.with_alpha(if over { 0.30 } else { 0.16 }),
                    );
                }
            }
            _ => {}
        }
    }
    let Some(s) = s else {
        for (bit, mut text, mut color) in &mut texts {
            if let Bit::CaptionText(n) = bit
                && let Some(c) = captions.get(*n)
            {
                if text.0 != c.text {
                    text.0.clone_from(&c.text);
                }
                color.set_if_neq(TextColor(PAPER.with_alpha(c.fade)));
            }
            if *bit == Bit::DarkText {
                let line = ailing.message(player.index);
                if text.0 != line {
                    text.0.clear();
                    text.0.push_str(line);
                }
                let tone = DIM.with_alpha(ease(3. * dark - 2.));
                color.set_if_neq(TextColor(tone));
            }
            if matches!(bit, Bit::ReleaseText | Bit::ReleaseNote) {
                // Who has somebody in the arms does not begin a talk.
                let line = match (bit, offer) {
                    (Bit::ReleaseText, Some(line)) => line,
                    (_, Some("Lepas tangan")) => "Enter bicara",
                    (_, Some("Letakkan")) => "G Lempar",
                    _ => "",
                };
                if text.0 != line {
                    text.0 = line.to_owned();
                }
            }
            if *bit == Bit::PromptText {
                let line = match (&talk.notice, talk.near, talk.caller) {
                    (Some((note, _)), _, _) => note.clone(),
                    (None, Some(i), _) if ailing.down(i).is_some_and(|d| d.gone) => {
                        format!("Angkat mayat {}", roster::name(i))
                    }
                    (None, Some(i), _) if ailing.lies(i) => {
                        format!("Tolong {}", roster::name(i))
                    }
                    (None, Some(i), Some(c)) if i == c => {
                        format!("{} ingin bicara denganmu", roster::name(i))
                    }
                    (None, Some(i), _) if folk.as_deref().is_some_and(|f| f.follower(i).is_some()) => {
                        let f = folk.as_deref().unwrap();
                        let lang = f.society.lang;
                        use chronicles_sim::company::Role;
                        let prefix = match f.follower(i) {
                            Some(Role::Builder) if f.escort.hammer(i) => lang.pick("Building · ", "Membangun · "),
                            Some(Role::Builder) => lang.pick("Builder · ", "Pembangun · "),
                            Some(Role::Soldier) => lang.pick("Soldier · ", "Prajurit · "),
                            Some(Role::Woodcutter) => lang.pick("Woodcutter · ", "Penebang · "),
                            Some(Role::Miner) => lang.pick("Miner · ", "Penambang · "),
                            Some(Role::CaveMiner) => lang.pick("Cave miner · ", "Penambang goa · "),
                            Some(Role::Farmer) => lang.pick("Farmer · ", "Petani · "),
                            Some(Role::Herder) => lang.pick("Livestock keeper · ", "Peternak · "),
                            Some(Role::Forager) => lang.pick("Forager · ", "Pencari makan · "),
                            Some(Role::Settler) => lang.pick("Village builder · ", "Pembangun desa · "),
                            Some(Role::Patrol) => lang.pick("Patrol · ", "Patroli · "),
                            Some(Role::Guard) => lang.pick("Guard · ", "Penjaga · "),
                            _ => lang.pick("Companion · ", "Pengikut · "),
                        };
                        roster::with_active(|r| {
                            let name = &r.entries[i].name;
                            if text.0.strip_prefix(prefix) != Some(name.as_str()) {
                                text.0 = format!("{prefix}{name}");
                            }
                        });
                        continue;
                    }
                    (None, Some(i), _) if folk.as_deref().is_some_and(|f| f.on_road(i)) => {
                        roster::with_active(|r| {
                            let name = &r.entries[i].name;
                            let prefix = if folk.as_deref().is_some_and(|f| f.migration.walking_id(&r.entries[i].id)) {
                                "Pindah kota · "
                            } else {
                                folk.as_deref().and_then(|f| f.provisions.get(&r.entries[i].id))
                                    .map_or("Karavan · ", |search| search.label())
                            };
                            if text.0.strip_prefix(prefix) != Some(name.as_str()) {
                                text.0 = format!("{prefix}{name}");
                            }
                        });
                        continue;
                    }
                    (None, Some(i), _) => {
                        if let Some((_, other)) = chats.side(i) {
                            format!("{} & {}", roster::name(i), roster::name(other))
                        } else {
                            roster::name(i).to_string()
                        }
                    }
                    (None, None, Some(c)) => format!("{} menghampirimu", roster::name(c)),
                    _ => String::new(),
                };
                if text.0 != line {
                    text.0 = line;
                }
            }
        }
        return;
    };
    let last = s.log.last();
    let reply = last.filter(|e| e.npc);
    let earlier = match last {
        Some(e) if e.npc => s
            .log
            .iter()
            .rev()
            .nth(1)
            .filter(|p| !p.npc && !p.text.is_empty())
            .map(|e| format!("Kamu:  {}", e.text)),
        Some(e) if !e.npc && !e.text.is_empty() => Some(format!("Kamu:  {}", e.text)),
        None => Some(s.intro.clone()),
        _ => None,
    }
    .unwrap_or_default();
    // Two rows of what the player said are enough to know which line it was.
    let room = 2 * ((width * 0.56 - 110.) / (12. * 0.6)).max(20.) as usize;
    let earlier = if earlier.chars().count() > room {
        let kept: String = earlier.chars().take(room - 3).collect();
        format!("{}...", kept.trim_end())
    } else {
        earlier
    };
    let thinking = s.thinking();
    let others = if talk.companions.is_empty() {
        String::new()
    } else {
        talk.companions
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let placeholder = if let Some(bt) = talk.banter_target {
        let _ = bt;
        "Ketik kapan saja untuk menyela, lalu Enter".to_owned()
    } else if thinking.is_some() {
        format!("{} sedang menjawab", s.name)
    } else if s.ended {
        "Percakapan selesai. Enter atau Esc untuk pergi.".to_owned()
    } else if s.conversation.reluctant {
        "Dia ingin pergi - bicara hati-hati agar tidak memaksa, atau Esc lepas".to_owned()
    } else if !talk.companions.is_empty()
        && talk.floor == super::GroupFloor::AwaitingPlayer
        && talk.question_pending
    {
        "Giliranmu bicara - ketik jawabanmu, lalu Enter".to_owned()
    } else {
        format!("Ketik sesuatu untuk {}, lalu Enter", s.name)
    };
    let mood_word = if let Some(bt) = talk.banter_target {
        format!("berbicara pada {}  |  bersama {others}", roster::name(bt))
    } else {
        let base = if s.conversation.reluctant && !s.ended && thinking.is_none() {
            "ingin pamit".to_owned()
        } else if !talk.companions.is_empty()
            && talk.floor == super::GroupFloor::AwaitingPlayer
            && thinking.is_none()
            && !s.ended
            && talk.question_pending
        {
            "menunggu jawabanmu".to_owned()
        } else {
            match s.mood() {
                _ if s.pondering() => "berpikir".to_owned(),
                Some(stance) => mood::label(stance).to_owned(),
                None => "mendengarkan".to_owned(),
            }
        };
        if others.is_empty() {
            base
        } else {
            format!("{base}  |  bersama {others}")
        }
    };
    let keys = if blade.menu.is_some() {
        "1-7 pilih sasaran    Enter tusuk    Esc batal"
    } else if reply.is_some_and(|e| !e.done()) {
        "Enter lewati    Esc selesai    F1 debug"
    } else if reply.is_some() && leaf.more() {
        "Enter kirim    Esc selesai    F1 debug    Scroll baca ulang"
    } else {
        "Enter kirim    Esc selesai    F1 debug"
    };
    // Whoever listens is told that no person speaks.
    let notice = if voice::learned() {
        "    Suara dibuat AI"
    } else {
        ""
    };
    for (bit, mut text, mut color) in &mut texts {
        let (line, tone) = match bit {
            Bit::Speaker => (s.name.to_uppercase(), accent),
            Bit::MoodTag => (mood_word.clone(), DIM),
            Bit::Earlier => (earlier.clone(), DIM.with_alpha(0.85)),
            Bit::Said => (String::new(), PAPER),
            Bit::Help => (HELP.to_owned(), GOLD),
            Bit::Entry => ("> ".to_owned(), accent),
            Bit::ActionCircleHint => ("Tab".to_owned(), accent.with_alpha(0.9)),
            Bit::Keys => (format!("{keys}{notice}"), DIM.with_alpha(0.8)),
            Bit::VoiceNote => (voice_note(&speech.state()).to_owned(), DIM.with_alpha(0.8)),
            Bit::RelName(slot) => match summaries.get(*slot) {
                Some(sum) => (sum.name.clone(), PAPER),
                None => (String::new(), Color::NONE),
            },
            Bit::RelTag(slot) => match summaries.get(*slot) {
                Some(sum) => (sum.label.clone(), sum.tier.accent()),
                None => (String::new(), Color::NONE),
            },
            Bit::CrowdText => (
                summaries
                    .iter()
                    .map(|sum| format!("{} ({})", sum.name, sum.label))
                    .collect::<Vec<_>>()
                    .join("  ·  "),
                PAPER,
            ),
            Bit::ActionCatHeader(0) => ("RAMAH".to_owned(), FRIENDLY_ACCENT),
            Bit::ActionCatHeader(1) => ("ROMANTIS".to_owned(), ROMANTIC_ACCENT),
            Bit::ActionCatHeader(_) => ("MUSUH".to_owned(), ENEMY_ACCENT),
            Bit::ChipText(i) => match s.chips.get(*i) {
                Some(chip) => {
                    let fade = (CHIP - chip.age).clamp(0., 1.) * (chip.age / 0.25).min(1.);
                    let tone = if kind(chip.label, chip.up) {
                        FRIENDLY_ACCENT.mix(&PAPER, 0.35)
                    } else {
                        ENEMY_ACCENT.mix(&PAPER, 0.35)
                    };
                    (
                        format!("{} {}", if chip.up { "+" } else { "-" }, chip.label),
                        tone.with_alpha(fade),
                    )
                }
                None => (String::new(), Color::NONE),
            },
            Bit::PromptText => (String::new(), PAPER),
            Bit::TouchTargetText if !talk.companions.is_empty() => (
                format!("Sasaran: {}  (<-/->)", roster::name(talk.touch_target)),
                accent,
            ),
            Bit::TouchTargetText => (String::new(), Color::NONE),
            Bit::TouchText(n) => {
                let c = if matches!(n, 0..=2) {
                    FRIENDLY_ACCENT
                } else {
                    ROMANTIC_ACCENT
                };
                let word = TOUCHES[*n].0;
                let line = if *n < KEYED {
                    format!("{}  {word}", n + 1)
                } else {
                    format!("    {word}")
                };
                (line, c.mix(&PAPER, 0.45))
            }
            Bit::HostileText(0) => ("8  Tampar".to_owned(), ENEMY_ACCENT.mix(&PAPER, 0.35)),
            Bit::HostileText(1) => ("9  Pukul".to_owned(), ENEMY_ACCENT.mix(&PAPER, 0.35)),
            Bit::HostileText(_) => ("    Putus".to_owned(), ENEMY_ACCENT.mix(&PAPER, 0.35)),
            Bit::ReachText if s.waiting.is_none() && !s.ended => {
                let tone = if s.reaching {
                    accent
                } else {
                    DIM.with_alpha(0.8)
                };
                ("Tab aksi".to_owned(), tone)
            }
            Bit::ReachText => (String::new(), DIM),
            Bit::KillText if !s.leaving && !ailing.lies(s.partner) => {
                let tone = if blade.menu.is_some() {
                    Color::srgb(1.0, 0.42, 0.38)
                } else {
                    ENEMY_ACCENT.mix(&PAPER, 0.25)
                };
                ("Ctrl+Y  Tusuk".to_owned(), tone)
            }
            Bit::KillText => (String::new(), DIM),
            _ => continue,
        };
        if text.0 != line {
            text.0 = line;
        }
        color.set_if_neq(TextColor(alpha(tone, k)));
    }
    let caret_on = thinking.is_none() && !s.ended && (clock * 1.8).fract() < 0.6;
    for (bit, mut span, mut color) in &mut spans {
        let (line, tone) = match bit {
            Bit::Gesture => match (reply, thinking) {
                (Some(e), None) if !e.gesture.is_empty() => (format!("({}) ", e.gesture), DIM),
                _ => (String::new(), DIM),
            },
            Bit::Reply => match (reply, thinking) {
                (_, Some(t)) => (dots(t).to_owned(), DIM),
                (Some(e), None) => (e.spoken(), PAPER),
                (None, None) => (String::new(), PAPER),
            },
            Bit::Coming => match (reply, thinking) {
                (Some(e), None) => (e.coming(), Color::NONE),
                _ => (String::new(), Color::NONE),
            },
            Bit::Typed if s.input.is_empty() => (placeholder.clone(), DIM.with_alpha(0.7)),
            Bit::Typed => (s.input.clone(), PAPER),
            Bit::Caret => ("_".to_owned(), if caret_on { accent } else { Color::NONE }),
            _ => continue,
        };
        if span.0 != line {
            span.0 = line;
        }
        color.set_if_neq(TextColor(alpha(tone, k)));
    }
}

/// Where a long reply stands in its few rows. The newest are seen, as with
/// subtitles; the wheel or the arrow keys turn back to the others.
#[derive(Resource, Default)]
struct Leaf {
    /// How many lines the talk had when this one began, and how far the
    /// player has turned since they began to talk.
    of: usize,
    turned: f32,
    /// How much of it is above what is seen, in pixels, and how much the
    /// player wants to be, once they have turned back.
    up: f32,
    held: Option<f32>,
    /// The height of all of it.
    tall: f32,
}

impl Leaf {
    fn turn(&mut self, of: usize, turned: f32, tall: f32, dt: f32) {
        if of != self.of {
            // The height is still that of the line before.
            *self = Self {
                of,
                turned,
                ..default()
            };
            return;
        }
        self.tall = tall;
        let most = if self.more() { tall - ROWS * ROW } else { 0. };
        let by = (turned - self.turned) * ROW;
        self.turned = turned;
        if by != 0. {
            let to = (self.held.unwrap_or(most) - by).clamp(0., most);
            self.held = (to < most - 1.).then_some(to);
        }
        let aim = self.held.unwrap_or(most).min(most);
        self.up = aim + (self.up - aim) * (-13. * dt).exp();
        if (self.up - aim).abs() < 0.4 {
            self.up = aim;
        }
    }

    /// Whether there is more of it than can be seen.
    fn more(&self) -> bool {
        self.tall > ROWS * ROW + 2.
    }
}

/// Moves a long reply up row by row, from the heights of the frame before.
fn turn(
    talk: Res<Talk>,
    time: Res<Time>,
    real: Option<Res<Time<Real>>>,
    mut leaf: ResMut<Leaf>,
    mut parts: Query<(&Bit, &mut Node, &ComputedNode, Option<&mut BackgroundColor>)>,
) {
    let Some(s) = &talk.session else { return };
    let said = parts.iter().find(|p| *p.0 == Bit::Said);
    let tall = said.map_or(0., |p| p.2.size().y * p.2.inverse_scale_factor());
    let dt = real.map_or(time.delta_secs(), |r| r.delta_secs());
    leaf.turn(s.log.len(), s.turned, tall, dt);
    for (bit, mut node, _, background) in &mut parts {
        match bit {
            Bit::Said => {
                // Not as a margin: the layout takes one below zero wrongly.
                let up = Val::Px(-leaf.up);
                if node.top != up {
                    node.top = up;
                }
            }
            Bit::Slide => {
                let seen = ROWS * ROW;
                let share = seen / leaf.tall.max(seen);
                node.display = if leaf.more() {
                    Display::Flex
                } else {
                    Display::None
                };
                node.top = Val::Px(leaf.up * share);
                node.height = Val::Px(seen * share);
                if let Some(mut bg) = background {
                    bg.0 = GOLD.with_alpha(0.4 * ease(talk.depth));
                }
            }
            _ => {}
        }
    }
}

/// The debug panel: what the mind made of the last line, the listener's
/// feelings and regard for the player, the live face and the voice.
fn inspect(
    talk: Res<Talk>,
    speech: Res<Speech>,
    folk: Res<folk::Folk>,
    player: Res<market::Player>,
    (together, chats, ailing): (Res<Together>, Res<chat::Chats>, Res<ailing::Ailing>),
    poses: Query<(&ResidentVisual, &figure::Pose)>,
    mut texts: Query<(&Bit, &mut Text)>,
) {
    let (Some(s), true) = (talk.session.as_ref(), talk.debug) else {
        return;
    };
    let society = &folk.society;
    let npc = folk.mind(s.partner);
    let me = folk.mind(player.index);
    let mut out = vec!["CONVERSATION DEBUG   F1 hides".to_owned()];
    out.push(match speech.state() {
        VoiceState::Idle => "LLM      not started".to_owned(),
        VoiceState::Starting => "LLM      loading the local model".to_owned(),
        VoiceState::Ready(at) => format!("LLM      ready  {at}"),
        VoiceState::Off(why) => format!("LLM      off   {}", plain(&why)),
    });
    out.push(format!(
        "voice    seed {:016X}   base {:.0} Hz",
        s.speaker.seed, s.speaker.base
    ));
    if let Some(frame) = s.narration.current() {
        out.push(frame.debug());
    } else if s.narration.fallback() {
        out.push("audio    no playback detected   text timing".to_owned());
    }
    if let Some(p) = society.get(npc) {
        out.push(format!(
            "listener {}  age {}  {}  at {}",
            p.name,
            p.age(society.date),
            p.doing.name().get(Lang::En),
            p.place.name(society.era).get(Lang::En)
        ));
        let feeling = p.affect.dominant().map_or_else(
            || "calm".to_owned(),
            |(e, v)| format!("{} {:.2}", e.name().get(Lang::En), v),
        );
        out.push(format!(
            "feeling  {feeling}   valence {:+.2}   stress {:.2}",
            p.affect.valence(),
            p.affect.stress
        ));
        if let Some(b) = p.bonds.get(me) {
            out.push(format!(
                "regard   affection {:+.2}  respect {:+.2}  trust {:.2}  fear {:.2}  resentment {:.2}  familiarity {:.2}",
                b.affection,
                b.respect,
                b.trust(),
                b.fear,
                b.resentment,
                b.familiarity
            ));
        }
    }
    if let Some((_, pose)) = poses.iter().find(|(r, _)| r.0 == direct::actor(s.partner)) {
        let f = pose.face;
        out.push(format!(
            "face     smile {:+.2} open {:.2} brow {:+.2} inner {:+.2} lids {:+.2} squint {:.2} skew {:+.2} gaze {:+.1},{:+.1}",
            f.smile, f.open, f.brow, f.inner, f.lids, f.squint, f.skew, f.gaze.x, f.gaze.y
        ));
    }
    out.extend(together.describe());
    out.extend(chats.describe());
    out.extend(ailing.describe());
    let wit = match wits::Wit::of(s.quick) {
        wits::Wit::Slow => "slow",
        wits::Wit::Ordinary => "ordinary",
        wits::Wit::Sharp => "sharp",
    };
    let arrived = |t: Option<f32>| t.map_or_else(|| "-".to_owned(), |t| format!("{t:.2} s"));
    out.push(format!(
        "mind     quickness {:.2} ({wit})   thinks {:.1} s   text pace {:.0} letters/s{}",
        s.quick,
        s.pause,
        s.pace,
        s.timing()
            .map_or_else(String::new, |(heard, whole)| format!(
                "   first words {}   whole {}",
                arrived(heard),
                arrived(whole)
            ))
    ));
    out.push(format!(
        "scene    depth {:.2}   patience {:.1}{}",
        talk.depth,
        s.patience(),
        s.thinking()
            .map_or_else(String::new, |t| format!("   thinking {t:.1} s"))
    ));
    let act = s.act;
    out.push(match s.preview {
        Some((cue, showing)) => format!("face     preview {} #{showing}", face_name(cue)),
        None => format!(
            "face     {} {:.2}{}   showing #{}   openness {:.2}",
            face_name(act.cue),
            act.strength,
            act.tint.map_or_else(String::new, |(cue, k)| format!(
                " over {} {k:.2}",
                cue.key()
            )),
            act.variant,
            s.show
        ),
    });
    if !s.info.is_empty() {
        out.push("-- last line --".to_owned());
        out.extend(s.info.iter().cloned());
    }
    if s.show_moment && !s.moment.is_empty() {
        out.push("-- brief for the voice --".to_owned());
        out.push(plain(&s.moment).chars().take(900).collect());
    }
    out.push("/e [name] [n] or off face   /suara voice on or off   /prompt voice brief".to_owned());
    let line = out.join("\n");
    for (bit, mut text) in &mut texts {
        if *bit == Bit::DebugText && text.0 != line {
            text.0.clone_from(&line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_over_heads_make_room_for_each_other() {
        let long =
            "Kemarin sungai hampir meluap sampai ke ladang, untung semua orang mau membantu.";
        let broken = lines(long);
        assert_eq!(broken.replace('\n', " "), long);
        let rows: Vec<usize> = broken.lines().map(|l| l.chars().count()).collect();
        assert_eq!(rows.len(), 3, "{broken}");
        assert!(rows.iter().all(|n| (16..=LINE).contains(n)), "{broken}");
        assert_eq!(lines("Halo."), "Halo.");

        let mut told = [
            Entry::said(long.into()),
            Entry::said("Syukurlah kalau begitu.".into()),
        ];
        told[1].shown = 9.;
        let captions = [(1, &told[1]), (0, &told[0])].map(|(who, entry)| chat::Caption {
            who,
            entry,
            shows: 1.,
        });
        let head = |i: usize| Some(Vec2::new(600. + 70. * i as f32, 300.));
        let seen = over(&captions, &head, &|_| 2., None, 1280.);
        let [new, old] = &seen[..] else { panic!() };
        assert_eq!(new.text, "Syukurlah");
        assert_eq!(new.fade, 1.);
        assert!(old.fade < 0.7);
        assert!(
            old.at.y + old.size.y < new.at.y,
            "the older line stands above"
        );
        assert!(new.at.y + new.size.y < 300.);
        // Heads at the top of the screen push both down.
        let head = |i: usize| Some(Vec2::new(600. + 70. * i as f32, 20.));
        let seen = over(&captions, &head, &|_| 2., None, 1280.);
        assert_eq!(seen[1].at.y, TOP);
        assert!(seen[0].at.y > TOP + seen[1].size.y);
        // From afar nobody can read it.
        assert!(over(&captions, &head, &|_| 9.5, None, 1280.).is_empty());
        let half = over(&captions, &head, &|_| 7., None, 1280.);
        assert!((0.3..0.7).contains(&half[0].fade));
    }

    #[test]
    fn a_long_reply_moves_up_row_by_row_and_can_be_read_again() {
        let mut leaf = Leaf::default();
        let after = |leaf: &mut Leaf, turned: f32, rows: f32| {
            for _ in 0..60 {
                leaf.turn(2, turned, rows * ROW, 1. / 60.);
            }
            (leaf.up / ROW * 100.).round() / 100.
        };
        assert_eq!(after(&mut leaf, 0., 3.), 0.);
        assert!(!leaf.more());
        assert_eq!(after(&mut leaf, 0., 5.), 2., "the newest rows are seen");
        assert!(leaf.more());
        // Turned back it stays where they read, also while more is said.
        assert_eq!(after(&mut leaf, 1., 5.), 1.);
        assert_eq!(after(&mut leaf, 1., 7.), 1.);
        assert_eq!(after(&mut leaf, 9., 7.), 0.);
        // Down at the end again it goes along.
        assert_eq!(after(&mut leaf, 2., 7.), 4.);
        assert_eq!(after(&mut leaf, 2., 8.), 5.);
        // The next line begins at its top.
        leaf.turn(3, 2., 8. * ROW, 1. / 60.);
        assert_eq!((leaf.up, leaf.more()), (0., false));
    }

    /// The render systems do not run in the other tests; at least check
    /// that Bevy accepts their queries side by side.
    #[test]
    fn the_shot_systems_ask_for_disjoint_data() {
        let mut world = World::new();
        let mut systems: Vec<Box<dyn System<In = (), Out = ()>>> = vec![
            Box::new(IntoSystem::into_system(frame)),
            Box::new(IntoSystem::into_system(grade)),
            Box::new(IntoSystem::into_system(throttle)),
            Box::new(IntoSystem::into_system(show)),
            Box::new(IntoSystem::into_system(turn)),
            Box::new(IntoSystem::into_system(inspect)),
        ];
        for system in &mut systems {
            system.initialize(&mut world);
        }
    }

    /// Two who stand `gap` apart, with the head of the other `head` away from
    /// where it rests.
    fn pair(gap: f32, head: Vec3, hand: usize) -> [Subject; 2] {
        [(Vec3::ZERO, Vec3::ZERO, 0), (Vec3::X * gap, head, hand)].map(|(at, head, hand)| Subject {
            at,
            eyes: at + head + Vec3::Y * 1.616,
            scale: 1.,
            head: [head; 3],
            hand,
            palms: [Vec3::ZERO; 2],
        })
    }

    /// Where the camera sees a place: how far right and up in the picture,
    /// from -1 to 1, 16 by 9.
    fn seen([eye, look, _]: [Vec3; 3], p: Vec3) -> Vec2 {
        let view = Transform::from_translation(eye).looking_at(look, Vec3::Y);
        let p = view.rotation.inverse() * (p - eye);
        assert!(p.z < 0., "behind the camera");
        Vec2::new(p.x / -p.z / (16. / 9.), p.y / -p.z) / (FOV * 0.5).tan()
    }

    #[test]
    fn the_shot_leaves_the_hand_they_gesture_with_in_the_open() {
        for hand in [0, 1] {
            let [me, them] = pair(1.5, Vec3::ZERO, hand);
            let side = choose_side(&me, &them, &|_, _| false);
            let view = shot(&me, &them, (side, 0.), 0., &|_| 0.);
            // They face the player, so their right hand is toward -Z.
            let at = |k: usize| {
                seen(
                    view,
                    them.at + Vec3::new(-0.2, 1.1, if k == 0 { -0.3 } else { 0.3 }),
                )
            };
            let back = seen(view, Vec3::Y * 1.4);
            assert!((at(hand) - back).length() > (at(1 - hand) - back).length() + 0.1);
            let face = seen(view, them.at + Vec3::Y * 1.56);
            assert!(
                face.x.abs() < 0.35 && (0.0..0.6).contains(&face.y),
                "{face}"
            );
        }
    }

    #[test]
    fn a_tree_in_the_way_sends_the_camera_to_the_other_shoulder() {
        let [me, them] = pair(1.5, Vec3::ZERO, 0);
        let free = choose_side(&me, &them, &|_, _| false);
        let tree = shoulder(&me, &them, free).lerp(them.at, 0.4).xz();
        let near = |a: Vec3, b: Vec3| {
            (0..=20).any(|i| a.lerp(b, i as f32 / 20.).xz().distance(tree) < 0.25)
        };
        assert_eq!(choose_side(&me, &them, &near), -free);
        assert_eq!(
            choose_side(&me, &them, &|_, _| true),
            free,
            "no better place"
        );
        // The same with a real wood round them.
        let control = direct::Control::default();
        let trunk = control
            .sites
            .iter()
            .find(|id| id.source == chronicles_core::harvest::Source::Tree)
            .unwrap();
        let p = control.local(trunk.position());
        let by = |x: f32| Vec3::new(p.x + x, 1.6, p.y);
        assert!(hidden(&control, by(-1.), by(1.)));
        assert!(!hidden(&control, by(-0.9), by(-0.5)));
    }

    #[test]
    fn a_head_stays_in_the_picture_wherever_it_goes() {
        // Standing, squatting, leaning in, and springing up while the camera
        // still looks at the ground.
        for (gap, slow, now) in [
            (1.5, Vec3::ZERO, Vec3::ZERO),
            (1.5, Vec3::new(-0.1, -0.75, 0.), Vec3::new(-0.1, -0.75, 0.)),
            (
                1.1,
                Vec3::new(-0.45, -0.12, 0.),
                Vec3::new(-0.45, -0.12, 0.),
            ),
            (1.5, Vec3::new(0., -0.75, 0.), Vec3::ZERO),
            (2.4, Vec3::ZERO, Vec3::new(0.2, -0.75, 0.4)),
        ] {
            for hand in [0, 1] {
                let [me, mut them] = pair(gap, slow, hand);
                them.head[2] = now;
                let side = choose_side(&me, &them, &|_, _| false);
                let view = shot(&me, &them, (side, 0.), 0., &|_| 0.);
                let head = seen(view, them.at + Vec3::Y * 1.56 + now);
                assert!(head.x.abs() < 0.75, "{gap} {slow} {now}: {head}");
                assert!(
                    (-0.55..0.80).contains(&head.y),
                    "{gap} {slow} {now}: {head}"
                );
                assert!(view[0].y >= 0.45);
            }
        }
        // Nothing is turned while the head is where it should be.
        assert_eq!(keep(Vec3::new(0., 0.05, -1.)), Vec2::ZERO);
        assert!(keep(Vec3::new(0., 0.5, -1.)).y > 0.2);
    }

    #[test]
    fn two_faces_close_together_are_seen_from_the_side() {
        let [me, them] = pair(0.75, Vec3::new(-0.42, -0.1, 0.), 0);
        let view = shot(&me, &them, (-1., 0.), 0., &|_| 0.);
        let sight = (view[1] - view[0]).normalize();
        assert!(sight.dot(Vec3::X).abs() < 0.45, "{sight}");
        let [mine, theirs] = [Vec3::Y * 1.56, them.at + Vec3::Y * 1.56 + them.head[2]];
        let [a, b] = [mine, theirs].map(|p| seen(view, p));
        assert!(
            a.x * b.x < 0.02 && a.x.abs().max(b.x.abs()) < 0.7,
            "{a} {b}"
        );
    }

    #[test]
    fn hands_that_meet_are_seen_above_the_words() {
        for gap in [0.70, 0.95] {
            for (side, bow) in [(1., 0.), (-1., 0.), (1., 0.35)] {
                let [me, them] = pair(gap, Vec3::new(-0.6 * bow, -bow, 0.), 0);
                let view = shot(&me, &them, (side, 1.), 0., &|_| 0.);
                let hands = seen(view, Vec3::new(0.5 * gap, 1.0, 0.));
                // The panel takes the lowest quarter and a little more.
                assert!(
                    (-0.42..0.).contains(&hands.y) && hands.x.abs() < 0.2,
                    "{gap}: {hands}"
                );
                for (who, bow) in [(&me, 0.), (&them, bow)] {
                    let crown = seen(view, who.at + Vec3::new(-0.6 * bow, 1.76 - bow, 0.));
                    assert!(crown.y < 0.90 && crown.x.abs() < 0.6, "{gap}: {crown}");
                }
            }
        }
    }

    #[test]
    fn debug_faces_are_found_by_name_in_either_language() {
        assert_eq!(face_named("marah"), Some(Cue::Angry));
        assert_eq!(face_named("angry"), Some(Cue::Angry));
        assert_eq!(face_named("sedih"), Some(Cue::Sad));
        assert_eq!(face_named("tertawa"), Some(Cue::Laugh));
        assert_eq!(face_named("cemburu"), Some(Cue::Jealous));
        assert_eq!(face_named("hangat"), Some(Cue::Smile), "a stance");
        assert_eq!(face_named("grief"), Some(Cue::Cry), "a feeling");
        assert_eq!(face_named("berduka"), Some(Cue::Cry));
        assert_eq!(face_named("zzz"), None);
        assert!(FACES.iter().all(|c| !c.gesture()));
        let mut seen = FACES.to_vec();
        seen.dedup();
        assert_eq!(seen.len(), FACES.len());
    }

    #[test]
    fn overlay_textures_fade_from_clear_centre_to_dark_rim() {
        let image = radial(16, |r| ease((r - 0.5) / 0.75));
        let data = image.data.unwrap();
        let alpha = |x: usize, y: usize| data[(y * 16 + x) * 4 + 3];
        assert_eq!(alpha(8, 8), 0);
        assert!(alpha(0, 0) > 200);
    }

    #[test]
    fn group_shot_frames_all_npcs_inside_viewport() {
        let me = Subject {
            at: Vec3::ZERO,
            eyes: Vec3::Y * 1.616,
            scale: 1.,
            head: [Vec3::ZERO; 3],
            hand: 0,
            palms: [Vec3::ZERO; 2],
        };
        let npcs = [
            Subject {
                at: Vec3::new(-0.55, 0., -1.85),
                eyes: Vec3::new(-0.55, 1.616, -1.85),
                scale: 1.,
                head: [Vec3::ZERO; 3],
                hand: 0,
                palms: [Vec3::ZERO; 2],
            },
            Subject {
                at: Vec3::new(0.55, 0., -1.85),
                eyes: Vec3::new(0.55, 1.616, -1.85),
                scale: 1.,
                head: [Vec3::ZERO; 3],
                hand: 1,
                palms: [Vec3::ZERO; 2],
            },
        ];
        let ([eye, look, _], fov, _) =
            group_shot(&me, &npcs, 0, (1., 0.), 0., None, 0.016, 16. / 9., &|_| 0.);
        let rot = Transform::from_translation(eye)
            .looking_at(look, Vec3::Y)
            .rotation;
        let inv = rot.inverse();
        let tan_v = (fov * 0.5).tan();
        let tan_h = tan_v * (16. / 9.);
        for (idx, npc) in npcs.iter().enumerate() {
            let head = npc.at + Vec3::Y * 1.56 * npc.scale;
            let local = inv * (head - eye);
            let depth = -local.z;
            let ndc_x = local.x / (depth * tan_h);
            let ndc_y = local.y / (depth * tan_v);
            assert!(depth > 0.5, "npc {idx} behind camera");
            assert!(
                ndc_x.abs() < 0.78,
                "npc {idx} horizontally clipped: {ndc_x}"
            );
            assert!(
                ndc_y > -0.35 && ndc_y < 0.82,
                "npc {idx} vertically misplaced: {ndc_y}"
            );
        }
    }

    #[test]
    fn relation_classification_and_responsive_arc_layout() {
        use chronicles_mind::bond::{Bond, Romance};
        let married = classify_bond(
            "Luna",
            0,
            true,
            true,
            Some(&Bond {
                romance: Romance::Married,
                affection: 0.9,
                ..Default::default()
            }),
        );
        assert_eq!(married.tier, RelationTier::Married);
        assert_eq!(married.label, "Menikah");
        assert!(married.fill > 0.9);
        let hurt_married = classify_bond(
            "Luna",
            0,
            true,
            true,
            Some(&Bond {
                romance: Romance::Married,
                affection: 0.9,
                resentment: 0.65,
                ..Default::default()
            }),
        );
        assert!(
            hurt_married.fill < married.fill - 0.15,
            "married relation bar must drop visibly when resentment rises"
        );

        let romantic = classify_bond(
            "Selena",
            1,
            true,
            false,
            Some(&Bond {
                romance: Romance::Courting,
                attraction: 0.7,
                affection: 0.5,
                ..Default::default()
            }),
        );
        assert_eq!(romantic.tier, RelationTier::Romantic);
        assert_eq!(romantic.label, "Kekasih");

        let friendly = classify_bond(
            "VeryLongParticipantName",
            2,
            false,
            false,
            Some(&Bond {
                affection: 0.45,
                ..Default::default()
            }),
        );
        assert_eq!(friendly.tier, RelationTier::Friendly);
        assert!(friendly.name.chars().count() <= MAX_NAME_CHARS);

        let hostile = classify_bond(
            "Raka",
            3,
            false,
            false,
            Some(&Bond {
                resentment: 0.8,
                affection: -0.7,
                ..Default::default()
            }),
        );
        assert_eq!(hostile.tier, RelationTier::Hostile);
        assert_eq!(hostile.label, "Musuh");

        let neutral = classify_bond("Budi", 4, false, false, None);
        assert_eq!(neutral.tier, RelationTier::Neutral);

        assert_eq!(arc_layout_mode(1), ArcLayoutMode::TopOnly(1));
        assert_eq!(arc_layout_mode(3), ArcLayoutMode::TopOnly(3));
        assert_eq!(arc_layout_mode(4), ArcLayoutMode::TopAndBottom(4));
        assert_eq!(arc_layout_mode(6), ArcLayoutMode::TopAndBottom(6));
        assert_eq!(arc_layout_mode(7), ArcLayoutMode::CrowdBar);
    }

    #[test]
    fn procedural_ui_textures_have_expected_dimensions_and_alpha() {
        for img in [arc_ribbon(false), arc_ribbon(true)] {
            let data = img.data.unwrap();
            assert_eq!(data.len(), 180 * 96 * 4);
            assert!(data.iter().skip(3).step_by(4).any(|&a| a > 200));
            assert!(data.iter().skip(3).step_by(4).any(|&a| a == 0));
        }
        for img in [
            rings_icon(),
            heart_icon(),
            star_icon(),
            hostile_icon(),
            neutral_icon(),
            action_icon(),
        ] {
            let data = img.data.unwrap();
            assert_eq!(data.len(), 24 * 24 * 4);
            assert!(data.iter().skip(3).step_by(4).any(|&a| a > 180));
        }
    }

    #[test]
    fn participant_cards_never_overlap_each_other_or_panel() {
        for (panel_left, panel_bottom) in [
            (1024. * 0.24, 720. * 0.085),
            (1280. * 0.24, 720. * 0.085),
            (1920. * 0.24, 1080. * 0.085),
            (260., 0.),
        ] {
            for count in 1..=MAX_ARC_SLOTS {
                let rects: Vec<(f32, f32, f32, f32)> = (0..count)
                    .map(|slot| slot_rect(slot, count, panel_left, panel_bottom))
                    .collect();
                for (i, &(l1, b1, w1, h1)) in rects.iter().enumerate() {
                    assert!(
                        l1 >= 8.,
                        "card {i}/{count} clipped left at ({panel_left},{panel_bottom}): {l1}"
                    );
                    assert!(
                        b1 >= 8.,
                        "card {i}/{count} clipped bottom at ({panel_left},{panel_bottom}): {b1}"
                    );
                    assert!(
                        l1 + w1 <= panel_left - 8.,
                        "card {i}/{count} overlaps panel at ({panel_left},{panel_bottom}): {} > {}",
                        l1 + w1,
                        panel_left - 8.
                    );
                    for &(l2, b2, w2, h2) in rects.iter().skip(i + 1) {
                        let gap_x = (l1 - (l2 + w2)).max(l2 - (l1 + w1));
                        let gap_y = (b1 - (b2 + h2)).max(b2 - (b1 + h1));
                        assert!(
                            gap_y >= 6. || gap_x >= 6.,
                            "cards overlap for count={count} at ({panel_left},{panel_bottom}): ({l1},{b1},{w1},{h1}) vs ({l2},{b2},{w2},{h2})"
                        );
                    }
                }
            }
        }
    }
}
