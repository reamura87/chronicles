//! A fixed header and footer surround a window of reusable slider rows.
//! Clicks, wheel input and rendering all use logical window coordinates.
use super::*;

/// The pages of the face come first and again after the voice, so that every
/// page keeps its number. [`ORDER`] is how their tabs stand.
pub(super) const SECTIONS: [(&str, &[usize]); 12] = [
    (
        "Eyes",
        &[
            profile::EYE_SHAPE,
            10,
            13,
            profile::EYE_WIDTH,
            profile::EYE_TILT,
            profile::LID_PEAK,
            profile::LID_CURVE,
            profile::LID_HOOD,
            profile::LOWER_LID,
            profile::INNER_CORNER,
            2,
            3,
            profile::EYE_DEPTH,
            profile::FOLD,
            profile::UNDER_EYE,
            profile::IRIS,
            profile::IRIS_SIZE,
            profile::LASHES,
            profile::LASH_LENGTH,
            profile::LID_PAINT,
        ],
    ),
    (
        "Body",
        &[
            moves::FIELD,
            profile::MUSCLE,
            9,
            profile::HIPS,
            profile::CHEST,
            profile::BREAST,
            profile::NECK,
            profile::SHOULDERS,
            profile::WAIST,
            profile::LEGS,
            profile::ARMS,
            profile::NECK_WIDTH,
        ],
    ),
    (
        "Hair",
        &[
            profile::MADE,
            6,
            7,
            profile::TONE,
            profile::STREAKS,
            profile::ENDS,
            profile::PARTING,
            profile::FRINGE,
            profile::SWEEP,
            profile::SIDES,
            profile::BACK,
            profile::LAYERS,
            profile::WAVE,
            profile::FLICK,
            profile::STAND,
            profile::VOLUME,
            profile::CLUMP,
            profile::LOOSE,
            profile::TIE,
            profile::SHORN,
            profile::CURL,
            profile::SLICK,
            profile::LENGTH,
            profile::BEARD,
            profile::BEARD_LENGTH,
        ],
    ),
    ("Life", &life::FIELDS),
    // Drawn and read in `sound`.
    ("Voice", &[]),
    (
        "Nose",
        &[
            profile::NOSE_SHAPE,
            profile::TIP_TILT,
            profile::NOSE_HUMP,
            0,
            1,
            profile::NOSE_LENGTH,
            profile::NOSE_SIZE,
            profile::BRIDGE,
            profile::NOSE_ROOT,
            profile::TIP_WIDTH,
            profile::TIP_REACH,
            profile::TIP_LINE,
            profile::NOSTRIL_WIDTH,
            profile::NOSTRIL_HEIGHT,
            profile::NOSE_BEND,
        ],
    ),
    (
        "Mouth",
        &[
            profile::LIP_SHAPE,
            profile::UPPER_LIP,
            profile::LOWER_LIP,
            profile::MOUTH_WIDTH,
            profile::MOUTH_HEIGHT,
            profile::MOUTH_REACH,
            profile::CUPID_BOW,
            profile::PHILTRUM,
            profile::LIP_VOLUME,
            profile::LIP_COLOUR,
            profile::GLOSS,
            14,
            15,
        ],
    ),
    (
        "Jaw",
        &[
            profile::CHEEK_HEIGHT,
            profile::CHEEK_WIDTH,
            profile::CHEEK_FULL,
            11,
            profile::JAW_HEIGHT,
            profile::JAW_CORNER,
            profile::JAW_LINE,
            profile::JAW_REACH,
            profile::CHIN_WIDTH,
            profile::CHIN_LENGTH,
            profile::CHIN_REACH,
            profile::CHIN_CLEFT,
        ],
    ),
    (
        "Brow",
        &[
            4,
            profile::HAIRLINE,
            profile::FOREHEAD_WIDTH,
            profile::BROW_RIDGE,
            profile::TEMPLES,
            profile::BROW,
            profile::BROW_WEIGHT,
            profile::BROW_HEIGHT,
            profile::BROW_CURVE,
            profile::BROW_SHADE,
            12,
            5,
            profile::EAR_SIZE,
            profile::EAR_TURN,
        ],
    ),
    // Drawn and read in `wheel`.
    ("Colour", &[]),
    (
        "Skin",
        &[
            8,
            profile::TEXTURE,
            profile::FRECKLES,
            profile::MOLES,
            profile::FLUSH,
            profile::SHINE,
            profile::WRINKLES,
            profile::SMILE_FOLD,
            profile::SCAR,
            profile::PAINT,
            profile::PAINT_DYE,
        ],
    ),
    (
        "Dress",
        &[
            profile::OUTFIT,
            profile::HEADWEAR,
            profile::OVER,
            profile::CLOAK,
            profile::SLEEVES,
            profile::SKIRT,
            profile::PATTERN,
            profile::DYE_LOT,
            profile::BELT,
            profile::JEWEL,
        ],
    ),
];
pub(super) const DRESS: usize = 11;
/// Two rows of tabs: the face above, and all the rest under it.
pub(super) const ORDER: [usize; SECTIONS.len()] =
    [0, 8, 5, 6, 7, 10, 2, wheel::PAGE, 1, DRESS, 3, 4];
/// Whether a page shapes the face.
pub(super) fn facial(section: usize) -> bool {
    matches!(section, 0 | 5..=8 | 10)
}
const FIELDS: [&str; profile::DYES] = [
    "Nose height",
    "Nose depth",
    "Eye height",
    "Eye spacing",
    "Forehead",
    "Head length",
    "Ready cut",
    "Colour",
    "Skin tone",
    "Stature",
    "Eye size",
    "Jaw width",
    "Brow angle",
    "Eye opening",
    "Smile / frown",
    "Mouth opening",
    "Hip width",
    "Chest build",
    "Muscle tone",
    "Neck length",
    "Skin type",
    "Shoulder width",
    "Waist",
    "Leg build",
    "Arm build",
    "Hair volume",
    "Hair length",
    "Neck width",
    "Eye shape",
    "Iris colour",
    "Iris size",
    "Lash density",
    "Lash length",
    "Lid crease",
    "Brow shape",
    "Brow thickness",
    "Brow height",
    "Bridge width",
    "Lip gloss",
    "Lip fullness",
    "Under-eye bags",
    "Breast size",
    "Eye depth",
    "Philtrum",
    "Inner corner",
    "Lip shape",
    "Upper thickness",
    "Lower thickness",
    "Mouth width",
    "Cupid's bow",
    "Lip colour",
    "Outfit",
    "Hair",
    "Parting",
    "Fringe",
    "Fringe sweep",
    "Side length",
    "Back length",
    "Layers",
    "Waves",
    "Ends in / out",
    "Standing up",
    "Lock width",
    "Loose hairs",
    "Tied",
    "Ash / copper",
    "Eye width",
    "Outer corner",
    "Upper lid peak",
    "Upper lid hood",
    "Lid arch",
    "Lower lid",
    "Tip tilt",
    "Tip width",
    "Tip length",
    "Nostril width",
    "Nostril height",
    "Nose hump",
    "Nose root",
    "Cheekbone height",
    "Cheekbone width",
    "Cheek fullness",
    "Jaw corner height",
    "Jaw corner width",
    "Chin width",
    "Chin length",
    "Chin forward",
    "Chin cleft",
    "Hairline height",
    "Forehead width",
    "Brow bone",
    "Temples",
    "Ear size",
    "Ears out",
    "Shorn sides",
    "Curls",
    "Combed back",
];

/// Of those that came after the beards.
const FINER: [&str; COUNT - profile::BEARD_COUNT] = [
    "Nose shape",
    "Nose length",
    "Nose bend",
    "Nose size",
    "Tip definition",
    "Jaw forward",
    "Jaw line",
    "Mouth forward",
    "Mouth height",
    "Brow curve",
    "Smile folds",
    "Freckles",
    "Moles",
    "Flushed cheeks",
    "Oily shine",
    "Wrinkles",
    "Scar",
    "Cloth dye",
    "On the head",
    "Sleeves",
    "Skirt length",
    "Worn over it",
    "Pattern",
    "Belt",
    "Jewellery",
    "Long cloak",
    "Brow shade",
    "Streaks",
    "Hair ends",
    "Eye paint",
    "Face paint",
    "Paint colour",
];

pub(super) const ORIGIN: Vec2 = Vec2::new(16., 32.);
pub(super) const X: f32 = 20.;
pub(super) const WIDTH: f32 = 268.;
pub(super) const STEP: f32 = 47.;
const MAX: usize = 10;
const W: f32 = 320.;
pub(super) const TOP: f32 = 162.;
const TAB: f32 = 47.;
const TABS: usize = ORDER.len() / 2;
/// Where a page has its tab.
fn tab_at(section: usize) -> Vec2 {
    let i = ORDER.iter().position(|&s| s == section).unwrap_or(0);
    Vec2::new(X + (i % TABS) as f32 * TAB, 72. + (i / TABS) as f32 * 37.)
}
pub(super) const FOOT: f32 = 132.;

pub(super) struct Layout {
    pub rows: usize,
}
impl Layout {
    pub fn new(window: Option<&Window>) -> Self {
        let h = window.map_or(720., Window::height);
        Self {
            rows: (((h - ORIGIN.y - 14. - TOP - FOOT) / STEP).floor() as usize).clamp(1, MAX),
        }
    }
    pub fn contains(&self, pt: Vec2) -> bool {
        pt.min_element() >= 0. && pt.x < W && pt.y < TOP + FOOT + self.rows as f32 * STEP
    }
    pub fn tab(&self, pt: Vec2) -> Option<usize> {
        (0..SECTIONS.len()).find(|&i| {
            let at = pt - tab_at(i);
            (0. ..TAB).contains(&at.x) && (0. ..36.).contains(&at.y)
        })
    }
    pub fn hit(&self, pt: Vec2) -> Option<usize> {
        if !(X - 5. ..X + WIDTH + 5.).contains(&pt.x) || pt.y < TOP {
            return None;
        }
        let i = ((pt.y - TOP) / STEP) as usize;
        (i < self.rows).then_some(i)
    }
}

#[derive(Component, Clone, Copy)]
pub enum Element {
    Root,
    Title,
    Tab(usize),
    TabName(usize),
    Name(usize),
    Value(usize),
    Track(usize),
    Bar(usize),
    Knob(usize),
    IrisSwatch(usize),
    LipSwatch(u8),
    Scroll,
    Footer,
    Line,
    Hint,
}

pub(super) fn place(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(x),
        top: Val::Px(y),
        width: Val::Px(w),
        height: Val::Px(h),
        ..default()
    }
}

pub(super) const GOLD: Color = Color::srgb(0.98, 0.77, 0.47);
pub(super) const INK: Color = Color::srgb(0.052, 0.080, 0.094);
pub(super) const MUTED: Color = Color::srgb(0.65, 0.73, 0.74);
pub(super) const LINE: Color = Color::srgb(0.17, 0.24, 0.26);
pub(super) const LIGHT: Color = Color::srgb(0.92, 0.94, 0.92);
pub(super) const JADE: Color = Color::srgb(0.42, 0.75, 0.67);

pub fn spawn(mut commands: Commands) {
    use Element::*;
    let root = commands
        .spawn((
            Root,
            Node {
                display: Display::None,
                ..place(ORIGIN.x, ORIGIN.y, W, 640.)
            },
            ZIndex(8),
            BackgroundColor(INK),
            BorderRadius::all(Val::Px(14.)),
        ))
        .id();
    let mut block = |kind, x, y, w, h, color| {
        commands.spawn((
            ChildOf(root),
            kind,
            place(x, y, w, h),
            BackgroundColor(color),
            BorderRadius::all(Val::Px(5.)),
        ));
    };
    for i in 0..SECTIONS.len() {
        let at = tab_at(i);
        block(Tab(i), at.x, at.y, TAB - 4., 33., LINE);
    }
    for i in 0..MAX {
        let y = TOP + i as f32 * STEP + 27.;
        block(Track(i), X, y, WIDTH, 4., LINE);
        block(Bar(i), X, y, WIDTH, 4., JADE);
    }
    let pitch = WIDTH / (profile::IRIS_STOPS - 1) as f32;
    for i in 0..profile::IRIS_STOPS {
        block(
            IrisSwatch(i),
            X + pitch * i as f32 - 0.44 * pitch,
            TOP,
            pitch * 0.88,
            10.,
            LINE,
        );
    }
    let pitch = WIDTH / 20.;
    for i in 0..=20 {
        block(
            LipSwatch(i * 5),
            X + pitch * f32::from(i) - pitch * 0.5,
            TOP,
            pitch + 0.5,
            10.,
            LINE,
        );
    }
    for i in 0..MAX {
        let y = TOP + i as f32 * STEP + 27.;
        block(Knob(i), X, y - 3., 10., 10., JADE);
    }
    block(Scroll, W - 16., TOP, 3., 36., MUTED);
    block(Line, X, 0., W - 2. * X, 1., LINE);
    let mut text = |kind, x, y, w, h, size, color, s: &str| {
        commands.spawn((
            ChildOf(root),
            kind,
            Text::new(s),
            TextFont {
                font_size: size,
                ..default()
            },
            TextColor(color),
            place(x, y, w, h),
            ZIndex(1),
        ));
    };
    text(Title, X, 14., 287., 52., 15., LIGHT, "");
    for (i, (label, _)) in SECTIONS.iter().enumerate() {
        let at = tab_at(i);
        text(
            TabName(i),
            at.x + 2.,
            at.y + 8.,
            TAB - 4.,
            20.,
            12.,
            LIGHT,
            label,
        );
    }
    for i in 0..MAX {
        let y = TOP + i as f32 * STEP;
        text(Name(i), X, y, 151., 20., 14., LIGHT, "");
        text(Value(i), X + 154., y, 116., 20., 13., MUTED, "");
    }
    text(Hint, X, 0., 286., 20., 12., GOLD, "");
    text(
        Footer,
        X,
        0.,
        288.,
        90.,
        12.,
        MUTED,
        "Wheel Zoom   MMB Orbit   C Recenter\nTab NPC  H Body  A/D Orbit  Ctrl Eyes\nE Face   B Blink   V Hair   W Wind\nG Walk   U Anatomy 18+   Ins Noon\nHome Reset    F5 Save    Esc Done",
    );
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub fn draw(
    editor: Res<Editor>,
    selection: Res<ResidentSelection>,
    cast: Res<figure::Cast>,
    folk: Option<Res<folk::Folk>>,
    windows: Query<&Window>,
    mut elements: Query<(
        &Element,
        &mut Node,
        Option<&mut Text>,
        Option<&mut TextColor>,
        Option<&mut BackgroundColor>,
    )>,
    mut shown: Local<
        Option<(
            (bool, f32),
            usize,
            usize,
            usize,
            usize,
            usize,
            [usize; 2],
            profile::Profile,
            life::Values,
        )>,
    >,
) {
    use Element::*;
    let Some(&p) = cast.profiles.get(&direct::actor(selection.0)) else {
        return;
    };
    let layout = Layout::new(windows.single().ok());
    let fields = editor.fields();
    let lived = folk.map_or([0; life::ROWS], |f| {
        life::read(&f.society, f.mind(selection.0))
    });
    let rows = layout.rows.min(fields.len());
    let visible = editor.open && !editor.eye_detail();
    let window = windows.single().ok();
    let foot = TOP
        + if editor.section == sound::PAGE {
            sound::Layout::new(window).height()
        } else if editor.section == wheel::PAGE {
            wheel::HEIGHT
        } else {
            rows as f32 * STEP
        };
    let state = (
        (visible, foot),
        selection.0,
        editor.section,
        editor.first,
        editor.row,
        editor.expression,
        [rows, editor.movement],
        p,
        lived,
    );
    if shown.as_ref() == Some(&state) {
        return;
    }
    *shown = Some(state);
    for (&kind, mut node, mut text, fg, bg) in &mut elements {
        if matches!(kind, Root) {
            node.display = if visible {
                Display::Flex
            } else {
                Display::None
            };
            node.height = Val::Px(foot + FOOT);
            continue;
        }
        if !visible {
            continue;
        }
        match kind {
            Title => {
                let cue = editor
                    .cue()
                    .map_or_else(|| "Neutral".to_string(), |c| format!("{c:?}"));
                text.as_mut().unwrap().0 = format!(
                    "CHARACTER STUDIO\n{}  /  {}  /  {}",
                    roster::name(selection.0),
                    if p.broad { "Man" } else { "Woman" },
                    cue
                );
            }
            Tab(i) => bg.unwrap().0 = if i == editor.section { GOLD } else { LINE },
            TabName(i) => fg.unwrap().0 = if i == editor.section { INK } else { LIGHT },
            Line => node.top = Val::Px(foot),
            Hint => {
                node.top = Val::Px(foot + 9.);
                let detail = if editor.hair_panel() {
                    "R Random"
                } else if facial(editor.section) {
                    "T Random"
                } else if rows < fields.len() {
                    "Scroll"
                } else {
                    "Edit"
                };
                text.as_mut().unwrap().0 = if editor.section == wheel::PAGE {
                    "Drag on the wheel      PgUp/Dn Tabs".to_owned()
                } else if fields.is_empty() {
                    "Enter Speak   R Random    PgUp/Dn Tabs".to_owned()
                } else {
                    format!(
                        "{}-{} / {}   {detail}    PgUp/Dn Tabs",
                        editor.first + 1,
                        editor.first + rows,
                        fields.len()
                    )
                };
            }
            Footer => node.top = Val::Px(foot + 34.),
            Scroll => {
                node.display = if rows < fields.len() {
                    Display::Flex
                } else {
                    Display::None
                };
                let unit = (rows as f32 * STEP - 12.) / fields.len().max(1) as f32;
                node.top = Val::Px(TOP + editor.first as f32 * unit);
                node.height = Val::Px(rows as f32 * unit);
            }
            IrisSwatch(_) | LipSwatch(_) => {
                let field = if matches!(kind, IrisSwatch(_)) {
                    profile::IRIS
                } else {
                    profile::LIP_COLOUR
                };
                let row = fields[editor.first..]
                    .iter()
                    .take(rows)
                    .position(|&f| f == field);
                if let Some(slot) = row {
                    node.display = Display::Flex;
                    node.top = Val::Px(TOP + slot as f32 * STEP + 24.);
                    bg.unwrap().0 = match kind {
                        IrisSwatch(i) => {
                            let rgb = profile::IRIS_PALETTE[p.iris_index(i)].1;
                            Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
                        }
                        LipSwatch(value) => {
                            let rgb = figure::lip_colour(p, value);
                            Color::linear_rgb(rgb.x, rgb.y, rgb.z)
                        }
                        _ => unreachable!(),
                    };
                } else {
                    node.display = Display::None;
                }
            }
            Name(i) | Value(i) | Track(i) | Bar(i) | Knob(i) => {
                node.display = if i < rows {
                    Display::Flex
                } else {
                    Display::None
                };
                if i >= rows {
                    continue;
                }
                let index = editor.first + i;
                let Some(&field) = fields.get(index) else {
                    continue;
                };
                let v = match field {
                    moves::FIELD => profile::slot(editor.movement, moves::CHOICES),
                    COUNT.. => lived[field - COUNT],
                    _ => p.sliders[field],
                };
                if matches!(field, profile::IRIS | profile::LIP_COLOUR)
                    && matches!(kind, Track(_) | Bar(_))
                {
                    node.display = Display::None;
                    continue;
                }
                let width = WIDTH * f32::from(v) / 100.;
                let active = editor.row == index;
                match kind {
                    Name(_) => {
                        let name = match field {
                            moves::FIELD => moves::NAME,
                            COUNT.. => life::NAMES[field - COUNT],
                            profile::BREAST if p.broad => "Chest depth",
                            profile::BEARD => "Beard",
                            profile::BEARD_LENGTH => "Beard length",
                            profile::BEARD_COUNT.. => FINER[field - profile::BEARD_COUNT],
                            _ => FIELDS[field],
                        };
                        text.unwrap().0 = name.to_owned();
                        fg.unwrap().0 = if active { GOLD } else { LIGHT };
                    }
                    Value(_) => {
                        let value = match field {
                            profile::MADE => {
                                profile::MAKES[usize::from(p.style != profile::OWN)].to_owned()
                            }
                            6 if p.style == profile::OWN => "None".to_owned(),
                            6 => profile::CUTS[p.style as usize].to_owned(),
                            profile::TIE => {
                                profile::TIES[profile::choice(v, profile::TIES.len())].to_owned()
                            }
                            profile::TEXTURE => profile::SKINS[p.skin_type()].to_owned(),
                            profile::EYE_SHAPE => profile::EYES[p.eye_shape()].to_owned(),
                            profile::LIP_SHAPE => profile::LIP_SHAPES[p.lip_shape()].to_owned(),
                            profile::LIP_COLOUR if v == 50 => "Natural 50".to_owned(),
                            profile::BROW => profile::BROWS[p.brow_shape()].to_owned(),
                            profile::BEARD => profile::BEARDS
                                [profile::choice(v, profile::BEARDS.len())]
                            .to_owned(),
                            profile::NOSE_SHAPE => {
                                profile::NOSES[profile::choice(v, profile::NOSES.len())].to_owned()
                            }
                            profile::SCAR => {
                                profile::SCARS[profile::choice(v, profile::SCARS.len())].to_owned()
                            }
                            profile::DYE_LOT => profile::DYE_LOTS
                                [profile::choice(v, profile::DYE_LOTS.len())]
                            .to_owned(),
                            profile::HEADWEAR => profile::HATS
                                [profile::choice(v, profile::HATS.len())]
                            .1
                            .to_owned(),
                            profile::LID_PAINT | profile::PAINT | profile::PAINT_DYE => {
                                let all = profile::paints(field).unwrap_or(&["-"]);
                                all[profile::choice(v, all.len().max(2)).min(all.len() - 1)]
                                    .to_owned()
                            }
                            profile::SLEEVES..profile::DRESS_COUNT => {
                                let all = profile::pieces(field).unwrap_or(&["-"]);
                                all[profile::choice(v, all.len().max(2)).min(all.len() - 1)]
                                    .to_owned()
                            }
                            profile::IRIS => {
                                let name = profile::IRIS_PALETTE[p.iris_tint()].0;
                                if profile::choice(v, profile::IRIS_STOPS) == profile::INHERITED {
                                    format!("Auto {name}")
                                } else {
                                    name.to_owned()
                                }
                            }
                            profile::OUTFIT => p.set_name().to_owned(),
                            moves::FIELD => moves::label(v).to_owned(),
                            COUNT.. => life::label(field, v),
                            _ => v.to_string(),
                        };
                        text.unwrap().0 = format!("{value:>14}");
                        fg.unwrap().0 = if active { GOLD } else { MUTED };
                    }
                    Bar(_) | Knob(_) => {
                        if matches!(kind, Bar(_)) {
                            node.width = Val::Px(width);
                        } else {
                            node.left = Val::Px(X + width - 5.);
                        }
                        bg.unwrap().0 = if active { GOLD } else { JADE };
                    }
                    _ => {}
                }
            }
            Root => {}
        }
    }
}
