//! World Creation & Character Creation overlay (`F4`, shown automatically on
//! fresh procedural launches unless `--debug-001` or `--skip-creation` is set).
//!
//! Lets the player:
//! 1. Generate a world map from any numeric or text seed (with live deterministic
//!    biome/height/culture preview).
//! 2. Pick the starting civilization **Era** (defaults to **Paleolitikum** with
//!    authentic prehistoric huts and hide/fur clothing) plus Culture & NPC count.
//! 3. Create their character (name, sex, skin tone, hair style/color, iris color,
//!    stature, build, and era-specific outfit) with live 3D preview right in the
//!    middle of the screen.
//!
//! Performance discipline:
//! - UI text & active styles update only when `ui_dirty` or resource changes.
//! - Zero external assets or textures; shares Bevy's built-in font & UI batcher.
//! - World rebuild runs strictly once when `Mulai Dunia` is pressed.

use super::*;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use chronicles_mind::culture::{CULTURES, CultureKey, culture as culture_info};
use chronicles_mind::era::{Age, Era};
use chronicles_mind::lang::Lang;
use chronicles_mind::standing::Standing;
use realm::Belt;
use skin::{Ink, Tone};

pub struct CreationPlugin;

impl Plugin for CreationPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<KeyboardInput>()
            .init_resource::<Creation>()
            .add_systems(Startup, spawn_ui)
            .add_systems(
                Update,
                (
                    handle_input,
                    sync_live_preview,
                    apply_new_world,
                    sync_land,
                    sync_ui,
                )
                    .chain(),
            );
    }
}

/// Run condition mirroring `studio::closed`, `build::closed`, and `settings::closed`.
pub(super) fn closed(creation: Option<Res<Creation>>) -> bool {
    !creation.is_some_and(|c| c.open)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum InputFocus {
    #[default]
    None,
    Seed,
    Name,
}

#[derive(Resource, Clone, Debug)]
pub struct Creation {
    pub open: bool,
    pub has_started: bool,
    pub seed: u64,
    pub seed_text: String,
    pub era: Era,
    pub culture: Option<CultureKey>,
    /// How great the town is to be and under which sky; else the seed tells.
    pub standing: Option<Standing>,
    pub belt: Option<Belt>,
    pub resident_count: usize,
    pub player_name: String,
    pub player_male: bool,
    pub skin_idx: usize,
    pub hair_style: usize,
    pub hair_color_idx: usize,
    pub iris_idx: usize,
    pub stature_idx: usize,
    pub build_idx: usize,
    pub outfit_idx: usize,
    pub hat_idx: usize,
    pub over_idx: usize,
    pub cloak_idx: usize,
    /// Everything about how they look, once more was chosen than the rows give.
    look: Option<profile::Values>,
    /// Their face is being shaped in the studio, and this screen waits.
    sculpting: bool,
    focus: InputFocus,
    preview_dirty: bool,
    map_dirty: bool,
    launch_requested: bool,
    ui_dirty: bool,
    name_counter: u64,
    /// Somebody was designed here who has not begun a world yet.
    drafted: bool,
    /// What the world's own character was before this screen dressed them.
    before: Option<Before>,
    /// The world that was played last, to go on with.
    found: Option<save::Found>,
    resuming: bool,
}

#[derive(Clone, Debug)]
struct Before {
    look: Option<profile::Values>,
    era: Era,
    male: bool,
    name: String,
}

impl Default for Creation {
    fn default() -> Self {
        let seed = terrain::land().0;
        Self {
            open: false,
            has_started: false,
            seed,
            seed_text: seed.to_string(),
            era: Era::Paleolithic,
            culture: None,
            standing: None,
            belt: None,
            resident_count: roster::DEFAULT_PROCEDURAL_NPCS,
            player_name: "Arthur".to_owned(),
            player_male: true,
            skin_idx: 2,
            hair_style: 0,
            hair_color_idx: 0,
            iris_idx: 0,
            stature_idx: 2,
            build_idx: 2,
            outfit_idx: 0,
            // As their clothes and their rank have it.
            hat_idx: profile::HATS.len() / 2,
            over_idx: profile::OVERS.len() / 2,
            cloak_idx: profile::CLOAKS.len() / 2,
            look: None,
            sculpting: false,
            focus: InputFocus::None,
            preview_dirty: false,
            map_dirty: true,
            launch_requested: false,
            ui_dirty: true,
            name_counter: 1,
            drafted: false,
            before: None,
            found: None,
            resuming: false,
        }
    }
}

impl Creation {
    pub fn startup(open: bool, seed: u64, era: Era, resident_count: usize) -> Self {
        Self {
            open,
            has_started: !open,
            // Whoever stands there is the one that is written about.
            preview_dirty: open,
            seed,
            seed_text: realm::plain(seed).to_string(),
            standing: realm::read(seed).map(|r| r.standing).filter(|_| realm::asked().0.is_some()),
            belt: realm::read(seed).map(|r| r.belt).filter(|_| realm::asked().1.is_some()),
            era,
            resident_count: resident_count.clamp(4, 24),
            ui_dirty: true,
            ..Self::default()
        }
    }

    /// Begin with the design that was made last, and offer the last world.
    pub fn with(mut self, last: Option<&studio::Design>, found: Option<save::Found>) -> Self {
        if let Some(d) = last {
            self.adopt(d);
            self.drafted = false;
        }
        self.found = found.filter(|_| self.open);
        self
    }

    /// Whoever is made here looks like this now.
    pub(super) fn adopt(&mut self, d: &studio::Design) {
        self.player_name.clone_from(&d.name);
        self.player_male = d.male;
        self.look = Some(d.look);
        // The rows show what comes nearest to it.
        if profile::style(&d.look) != profile::OWN {
            self.hair_style = usize::from(profile::style(&d.look));
        }
        let near = |of: &[(&str, u8)], v: u8| {
            (0..of.len()).min_by_key(|&i| of[i].1.abs_diff(v)).unwrap_or(0)
        };
        self.stature_idx = near(&STATURES, d.look[9]);
        self.build_idx = near(&BUILDS, d.look[profile::MUSCLE]);
        self.outfit_idx = profile::chosen_set(d.look[profile::OUTFIT]).unwrap_or(0);
        self.hat_idx = profile::choice(d.look[profile::HEADWEAR], profile::HATS.len());
        self.over_idx = profile::choice(d.look[profile::OVER], profile::OVERS.len());
        self.cloak_idx = profile::choice(d.look[profile::CLOAK], profile::CLOAKS.len());
        (self.drafted, self.preview_dirty, self.ui_dirty) = (true, true, true);
    }

    pub(super) fn design(&self) -> studio::Design {
        studio::Design {
            name: self.person().0,
            male: self.player_male,
            look: self.build_sliders(),
            voice: None,
        }
    }

    pub(super) fn person(&self) -> (String, bool) {
        let name = self.player_name.trim();
        (if name.is_empty() { "Tanpa Nama" } else { name }.to_owned(), self.player_male)
    }

    /// The studio is open for whoever is being made here.
    pub(super) fn sculpting(&self) -> bool {
        self.sculpting
    }

    /// A world was begun, and nothing of this screen stands before it.
    pub(super) fn playing(&self) -> bool {
        self.has_started && !self.open && !self.sculpting
    }

    /// Leave for another world at once.
    pub fn go(&mut self, seed: u64, era: Era) {
        self.seed_text = seed.to_string();
        self.era = era;
        self.culture = None;
        (self.standing, self.belt) = (None, None);
        self.launch_requested = true;
    }

    /// A colour from the wheel.
    pub(super) fn dye(&mut self, dye: profile::Dye, mix: [u8; 3]) {
        let mut look = self.build_sliders();
        look[dye.at()..dye.at() + 3].copy_from_slice(&mix);
        self.look = Some(look);
        (self.drafted, self.preview_dirty) = (true, true);
    }

    /// What a row was turned to goes into the look that is there.
    fn turned(&mut self, field: Field) {
        let rows = self.rows();
        let Some(look) = &mut self.look else { return };
        let at = match field {
            Field::HairStyle => {
                look[profile::MADE] = 50;
                6
            }
            Field::Stature => 9,
            Field::Build => profile::MUSCLE,
            Field::Outfit => profile::OUTFIT,
            Field::Hat => profile::HEADWEAR,
            Field::Over => profile::OVER,
            Field::Cloak => profile::CLOAK,
        };
        look[at] = rows[at];
    }

    pub fn build_sliders(&self) -> profile::Values {
        self.look.unwrap_or_else(|| self.rows())
    }

    fn rows(&self) -> profile::Values {
        let mut s = profile::neutral();
        s[6] = profile::cut_slot(self.hair_style % profile::CUTS.len());
        s[7] = HAIR_COLORS[self.hair_color_idx % HAIR_COLORS.len()];
        s[8] = SKIN_TONES[self.skin_idx % SKIN_TONES.len()];
        s[9] = STATURES[self.stature_idx % STATURES.len()].1;
        s[profile::MUSCLE] = BUILDS[self.build_idx % BUILDS.len()].1;
        s[profile::IRIS] = profile::slot(
            (self.iris_idx % profile::IRIS_PALETTE.len()) + usize::from(self.iris_idx % profile::IRIS_PALETTE.len() >= profile::INHERITED),
            profile::IRIS_STOPS,
        );
        s[profile::OUTFIT] = profile::set_slot(self.outfit_idx);
        s[profile::HEADWEAR] = profile::slot(self.hat_idx, profile::HATS.len());
        s[profile::OVER] = profile::slot(self.over_idx, profile::OVERS.len());
        s[profile::CLOAK] = profile::slot(self.cloak_idx, profile::CLOAKS.len());
        s[15] = 0;
        s
    }

    /// The seed with everything that was chosen written into it.
    fn world(&self) -> u64 {
        realm::begin(parse_seed_text(&self.seed_text), self.standing, self.belt)
    }

    fn realm(&self) -> realm::Realm {
        realm::read(self.world()).expect("a new world has a realm")
    }

    fn effective_culture(&self) -> CultureKey {
        let seed = self.world();
        self.culture
            .unwrap_or_else(|| CULTURES[(mix64(seed, 2, 13) as usize) % CULTURES.len()].key)
    }
}

const SKIN_TONES: [u8; 6] = [
    10,
    26,
    46,
    64,
    80,
    95,
];

const HAIR_COLORS: [u8; 6] = [
    5,
    20,
    38,
    58,
    76,
    94,
];

const STATURES: [(&str, u8); 5] = [
    ("Pendek", 22),
    ("Agak Pendek", 36),
    ("Sedang", 50),
    ("Agak Tinggi", 66),
    ("Tinggi", 82),
];

const BUILDS: [(&str, u8); 5] = [
    ("Ramping", 22),
    ("Proporsional", 38),
    ("Atletis", 55),
    ("Berisi", 70),
    ("Kekar", 86),
];

const MALE_NAMES: [&str; 12] = [
    "Arthur", "Ethan", "Lucas", "Oliver", "Henry", "Julian", "Sebastian", "Leon", "Adrian",
    "Nathan", "Erik", "Theodore",
];
const FEMALE_NAMES: [&str; 12] = [
    "Emma", "Charlotte", "Isabella", "Sophie", "Clara", "Amelia", "Eleanor", "Freya", "Alice",
    "Victoria", "Olivia", "Natalie",
];

const NPC_COUNTS: [usize; 4] = [8, 12, 16, 20];

fn mix64(seed: u64, a: u64, salt: u64) -> u64 {
    let mut v = seed
        ^ a.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ salt.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v = (v ^ (v >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    v ^ (v >> 31)
}

/// Deterministically parse numeric seed or FNV-1a hash arbitrary seed text.
pub(super) fn parse_seed_text(raw: &str) -> u64 {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return terrain::land().0;
    }
    let parsed = if let Some(hex) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        trimmed.parse::<u64>().ok()
    };
    let s = parsed.unwrap_or_else(|| {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        for b in trimmed.bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        mix64(h, trimmed.len() as u64, 0x5EED) & 0x7FFF_FFFF_FFFF
    });
    if s == 0 { 0x5EED_CAFE_1234 } else { s }
}

pub(super) fn parse_era_arg(raw: &str) -> Option<Era> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "paleolithic" | "paleolitikum" | "purba" => Some(Era::Paleolithic),
        "neolithic" | "neolitikum" => Some(Era::Neolithic),
        "bronze" | "bronzeage" | "perunggu" => Some(Era::BronzeAge),
        "iron" | "ironage" | "besi" => Some(Era::IronAge),
        "axial" | "axialage" | "aksial" => Some(Era::AxialAge),
        "classical" | "klasik" => Some(Era::Classical),
        "medieval" | "pertengahan" => Some(Era::Medieval),
        "renaissance" | "renaisans" => Some(Era::Renaissance),
        "industrial" | "industri" => Some(Era::Industrial),
        "modern" => Some(Era::Modern),
        _ => None,
    }
}

fn format_year_id(year: i64) -> String {
    if year < 0 {
        format!("{} SM", -year)
    } else {
        format!("{} M", year)
    }
}

fn era_summary_id(era: Era) -> &'static str {
    match era {
        Era::Paleolithic => "Desa pondok kulit & alang-alang, perapian batu, pakaian kulit & bulu purba.",
        Era::Neolithic => "Gubuk beratap curam & lumbung awal, awal pertanian dan kain tenun sederhana.",
        Era::BronzeAge => "Rumah bertumpuk batu & perunggu, perkampungan sungai & perdagangan awal.",
        Era::IronAge => "Permukiman kayu & batu berpagar, pandai besi dan pakaian wol tebal.",
        Era::AxialAge => "Balai desa dan rumah berteritisan, tradisi filsafat dan aturan adat awal.",
        Era::Classical => "Rumah plester bertiang dengan atap limasan, tunik panjang & kota teratur.",
        Era::Medieval => "Rumah rangka kayu beratap pelana, pasar desa & pakaian berjubah/rompi.",
        Era::Renaissance => "Arsitektur jendela kaca & ornamen kota, zaman seni dan penjelajahan.",
        Era::Industrial => "Bangunan bata bakar & cerobong asap, pabrik uap dan setelan kerja.",
        Era::Modern => "Rumah beton datar berkaca lebar, gaya hidup dan pakaian kontemporer.",
    }
}

#[derive(Component)]
struct CreationRoot;

#[derive(Resource)]
struct MapTexture(Handle<Image>);

const MAP_SIZE: usize = 128;
const MAP_HALF_M: f32 = 128.0;

#[derive(Clone, Debug)]
pub(super) struct MapStats {
    pub river_side: &'static str,
    pub mountain_dir: &'static str,
    pub coast_dir: &'static str,
    pub center_biome: &'static str,
    pub center_h: f32,
}

/// Pure deterministic 2D topographic World Seed Map renderer (128x128 RGBA8, ~1.5 ms).
/// Reads `Region(seed)` directly without mutating global terrain state.
pub(super) fn render_seed_map(seed: u64) -> (Vec<u8>, MapStats) {
    let region = terrain::Region(seed);
    let classic = region.is_classic();
    let mut heights = vec![0.0_f32; MAP_SIZE * MAP_SIZE];
    let step = (MAP_HALF_M * 2.0) / MAP_SIZE as f32;

    let sample_h = |wx: f32, wz: f32| -> f32 {
        if classic {
            region.height(wx, wz)
        } else {
            region.procedural_height(wx, wz)
        }
    };

    for py in 0..MAP_SIZE {
        let wz = -MAP_HALF_M + (py as f32 + 0.5) * step;
        for px in 0..MAP_SIZE {
            let wx = -MAP_HALF_M + (px as f32 + 0.5) * step;
            heights[py * MAP_SIZE + px] = sample_h(wx, wz);
        }
    }

    let gw = if classic {
        None
    } else {
        Some(crate::geology::GeoWorld::for_seed(seed))
    };
    let g = if classic { None } else { Some(region.geo()) };
    let mut rgba = vec![0_u8; MAP_SIZE * MAP_SIZE * 4];
    for py in 0..MAP_SIZE {
        let wz = -MAP_HALF_M + (py as f32 + 0.5) * step;
        for px in 0..MAP_SIZE {
            let wx = -MAP_HALF_M + (px as f32 + 0.5) * step;
            let idx = py * MAP_SIZE + px;
            let h = heights[idx];
            let river_d = region.river_edge_dist(wx, wz);
            let lake_d = region.lake_distance(wx, wz);
            let coast_d = region.coast(wx, wz);
            let is_ocean = coast_d <= 0.0 || (h < terrain::WATER - 0.05 && coast_d < 10.0);
            let is_fresh = river_d <= 0.35 || lake_d <= 0.25;

            // Directional NW hillshade.
            let hx = heights[py * MAP_SIZE + (px + 1).min(MAP_SIZE - 1)]
                - heights[py * MAP_SIZE + px.saturating_sub(1)];
            let hz = heights[(py + 1).min(MAP_SIZE - 1) * MAP_SIZE + px]
                - heights[py.saturating_sub(1) * MAP_SIZE + px];
            let n = Vec3::new(-hx, 2.6, -hz).normalize_or(Vec3::Y);
            let shade = (0.62 + 0.52 * n.dot(Vec3::new(-0.55, 0.72, -0.42)).max(0.0)).clamp(0.48, 1.24);

            let base_rgb: [f32; 3] = if is_ocean {
                // Oceanographic bathymetry: foreshore -> turquoise shelf -> shelf break -> deep slope.
                let off = (-coast_d).max(0.0);
                if off < 18.0 {
                    let t = (off / 18.0).clamp(0.0, 1.0);
                    [
                        0.22 * (1.0 - t) + 0.11 * t,
                        0.60 * (1.0 - t) + 0.44 * t,
                        0.72 * (1.0 - t) + 0.62 * t,
                    ]
                } else if off < 44.0 {
                    let t = ((off - 18.0) / 26.0).clamp(0.0, 1.0);
                    [
                        0.11 * (1.0 - t) + 0.06 * t,
                        0.44 * (1.0 - t) + 0.26 * t,
                        0.62 * (1.0 - t) + 0.46 * t,
                    ]
                } else {
                    let t = ((off - 44.0) / 40.0).clamp(0.0, 1.0);
                    [
                        0.06 * (1.0 - t) + 0.03 * t,
                        0.26 * (1.0 - t) + 0.13 * t,
                        0.46 * (1.0 - t) + 0.29 * t,
                    ]
                }
            } else if is_fresh {
                if coast_d < 20.0 {
                    [0.14, 0.58, 0.76]
                } else {
                    [0.13, 0.50, 0.72]
                }
            } else if let Some(world) = &gw {
                use crate::geology::Landform;
                let mut col = match world.landform(wx, wz) {
                    Landform::Beach => [0.85, 0.76, 0.53],
                    Landform::Floodplain => [0.27, 0.55, 0.24],
                    Landform::RiverTerrace => [0.39, 0.60, 0.27],
                    Landform::AlluvialPlain => [0.35, 0.57, 0.25],
                    Landform::Piedmont => [0.44, 0.50, 0.28],
                    Landform::HighlandRidge => [0.49, 0.44, 0.32],
                    Landform::MountainPeak => {
                        let snow = ((h - 11.5) / 5.0).clamp(0.0, 1.0);
                        [
                            0.46 + 0.44 * snow,
                            0.44 + 0.46 * snow,
                            0.41 + 0.50 * snow,
                        ]
                    }
                    Landform::Ocean | Landform::Estuary | Landform::RiverChannel | Landform::OxbowLake => {
                        [0.15, 0.50, 0.68]
                    }
                };
                if let Some(geo) = g {
                    if geo.temp_bias > 2.8 && geo.moisture_bias < -0.04 {
                        col = [col[0] * 1.24, col[1] * 1.04, col[2] * 0.72];
                    } else if geo.temp_bias < -2.8 {
                        col = [col[0] * 0.88, col[1] * 0.96, col[2] * 1.12];
                    }
                }
                col
            } else if coast_d < 4.5 && h < terrain::WATER + 1.4 {
                [0.82, 0.72, 0.49]
            } else if h > 11.5 {
                let snow = ((h - 11.5) / 5.0).clamp(0.0, 1.0);
                [
                    0.44 + 0.46 * snow,
                    0.43 + 0.49 * snow,
                    0.41 + 0.53 * snow,
                ]
            } else if h > 5.0 {
                let t = ((h - 5.0) / 6.5).clamp(0.0, 1.0);
                [
                    0.48 * (1.0 - t) + 0.44 * t,
                    0.44 * (1.0 - t) + 0.42 * t,
                    0.29 * (1.0 - t) + 0.39 * t,
                ]
            } else {
                match region.biome(wx, wz, h) {
                    terrain::Biome::Bank => [0.46, 0.52, 0.28],
                    terrain::Biome::Grass => [0.34, 0.56, 0.24],
                    terrain::Biome::Grove => [0.18, 0.39, 0.18],
                    terrain::Biome::Ridge => [0.47, 0.44, 0.34],
                }
            };

            let mut rgb = if is_ocean || is_fresh {
                base_rgb
            } else {
                let contour = ((h / 3.5).fract() - 0.5).abs();
                let line = if contour > 0.465 && h > terrain::WATER + 0.4 { 0.83 } else { 1.0 };
                [
                    (base_rgb[0] * shade * line).clamp(0.0, 1.0),
                    (base_rgb[1] * shade * line).clamp(0.0, 1.0),
                    (base_rgb[2] * shade * line).clamp(0.0, 1.0),
                ]
            };

            if !is_ocean && coast_d < 1.2 {
                rgb = [0.90, 0.84, 0.66];
            }
            if px == 0 || py == 0 || px == MAP_SIZE - 1 || py == MAP_SIZE - 1 {
                rgb = [0.62, 0.50, 0.32];
            }

            let o = idx * 4;
            rgba[o] = (rgb[0] * 255.0) as u8;
            rgba[o + 1] = (rgb[1] * 255.0) as u8;
            rgba[o + 2] = (rgb[2] * 255.0) as u8;
            rgba[o + 3] = 255;
        }
    }

    let plot_px = |rgba: &mut [u8], mx: f32, mz: f32, r: i32, col: [u8; 3]| {
        let cx = ((mx + MAP_HALF_M) / step) as i32;
        let cy = ((mz + MAP_HALF_M) / step) as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                let x = cx + dx;
                let y = cy + dy;
                if (1..MAP_SIZE as i32 - 1).contains(&x) && (1..MAP_SIZE as i32 - 1).contains(&y) {
                    let o = (y as usize * MAP_SIZE + x as usize) * 4;
                    rgba[o] = col[0];
                    rgba[o + 1] = col[1];
                    rgba[o + 2] = col[2];
                    rgba[o + 3] = 255;
                }
            }
        }
    };

    let spots = roster::preview_village_spots(seed);
    for pt in &spots {
        plot_px(&mut rgba, pt.x, pt.y, 2, [42, 22, 12]);
        plot_px(&mut rgba, pt.x, pt.y, 1, [242, 142, 58]);
    }

    let sx = (MAP_SIZE / 2) as i32;
    let sy = (MAP_SIZE / 2) as i32;
    for d in -4..=4_i32 {
        for (x, y) in [(sx + d, sy), (sx, sy + d)] {
            if (1..MAP_SIZE as i32 - 1).contains(&x) && (1..MAP_SIZE as i32 - 1).contains(&y) {
                let o = (y as usize * MAP_SIZE + x as usize) * 4;
                rgba[o] = 255;
                rgba[o + 1] = 248;
                rgba[o + 2] = 212;
                rgba[o + 3] = 255;
            }
        }
    }

    let center_h = sample_h(0.0, 0.0);
    let stats = MapStats {
        river_side: g.as_ref().map_or("Timur", |geo| geo.river_side_id()),
        mountain_dir: g.as_ref().map_or("Utara", |geo| geo.mountain_dir_id()),
        coast_dir: g.as_ref().map_or("Selatan", |geo| geo.coast_dir_id()),
        center_biome: planet::continents::Globe::new(region).sample(0,0).climate().zone().name(),
        center_h,
    };
    (rgba, stats)
}

#[derive(Component, Clone, Copy)]
enum Btn {
    FocusSeed,
    RandomSeed,
    GenerateMap,
    SelectEra(Era),
    /// The same again leaves it to the seed.
    SetStanding(Standing),
    SetBelt(Belt),
    CulturePrev,
    CultureNext,
    SetNpcCount(usize),
    FocusName,
    RandomName,
    SetSex(bool),
    Cycle(Field, i8),
    /// Shape the face in the studio.
    Sculpt,
    StartWorld,
    Resume,
    Cancel,
}

#[derive(Component, Clone, Copy)]
enum Field {
    HairStyle,
    Stature,
    Build,
    Outfit,
    Hat,
    Over,
    Cloak,
}

#[derive(Component, Clone, Copy)]
struct ValueLabel(Field);

#[derive(Component)]
struct ResumeBtn;

#[derive(Component)]
struct ResumeLabel;

#[derive(Component)]
struct SeedTextLabel;

#[derive(Component)]
struct SeedBox;

#[derive(Component)]
struct NameTextLabel;

#[derive(Component)]
struct NameBox;

#[derive(Component)]
struct MapSummaryLabel;

#[derive(Component)]
struct EraDescLabel;

#[derive(Component)]
struct CultureLabel;

#[derive(Component, Clone, Copy)]
struct EraBtn(Era);

#[derive(Component, Clone, Copy)]
struct NpcCountBtn(usize);

/// One of the towns or skies to choose from.
#[derive(Component, Clone, Copy, PartialEq)]
enum LandBtn {
    Standing(Standing),
    Belt(Belt),
}

#[derive(Component)]
struct LandLabel;

/// The outline of a town over the houses of its street, the higher the greater.
fn skyline(parent: &mut ChildSpawnerCommands, s: Standing) {
    let heights: &[f32] = match s {
        Standing::Hamlet => &[7.],
        Standing::Village => &[6., 9.],
        Standing::Town => &[6., 13., 7.],
        Standing::LargeTown => &[7., 14., 8., 11.],
        Standing::City => &[9., 13., 18., 10., 14.],
        Standing::Capital => &[10., 16., 11., 22., 12., 17., 9.],
    };
    for &h in heights {
        parent.spawn((
            Node { width: Val::Px(4.5), height: Val::Px(h), ..default() },
            BorderRadius::top(Val::Px(2.)),
            BackgroundColor(Color::srgb(0.30, 0.19, 0.10)),
        ));
    }
}

#[derive(Component, Clone, Copy)]
struct SexBtn(bool);

#[derive(Component)]
struct CancelBtn;

/// How wide the colour wheel is here.
const WHEEL: f32 = 128.0;
const CARD_BG: Tone = Tone::Sheet { fold: 0 };
const BTN_BG: Tone = Tone::Button;
const BTN_ACTIVE: Tone = Tone::Active;
const BTN_START: Tone = Tone::Start;
const INPUT_BG: Tone = Tone::Field;
const INPUT_FOCUS: Tone = Tone::Focus;
const TEXT_MAIN: Ink = Ink::Main;
const TEXT_MUTED: Ink = Ink::Faint;
const TEXT_GOLD: Ink = Ink::Accent;

fn spawn_ui(
    mut commands: Commands,
    mut images: Option<ResMut<Assets<Image>>>,
    creation: Res<Creation>,
) {
    if talk::films() {
        return;
    }
    let map_handle = images.as_deref_mut().map(|imgs| {
        let (bytes, _) = render_seed_map(creation.world());
        let img = Image::new(
            Extent3d {
                width: MAP_SIZE as u32,
                height: MAP_SIZE as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            bytes,
            TextureFormat::Rgba8UnormSrgb,
            default(),
        );
        let h = imgs.add(img);
        commands.insert_resource(MapTexture(h.clone()));
        h
    });
    commands
        .spawn((
            CreationRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect {
                    left: Val::Px(14.0),
                    right: Val::Px(14.0),
                    top: Val::Px(38.0),
                    bottom: Val::Px(14.0),
                },
                ..default()
            },
            Visibility::Hidden,
            ZIndex(55),
        ))
        .with_children(|root| {
            // Middle row: Left panel (World & Era) + open 3D viewport + Right panel (Character).
            root.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexStart,
                ..default()
            })
            .with_children(|mid| {
                // LEFT PANEL: WORLD MAP & ERA
                mid.spawn((
                    Node {
                        width: Val::Px(424.0),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::axes(Val::Px(40.0), Val::Px(34.0)),
                        row_gap: Val::Px(6.5),
                        ..default()
                    },
                    BorderRadius::all(Val::Px(8.0)),
                    CARD_BG,
                ))
                .with_children(|left| {
                    left.spawn((
                        Text::new("PEMBUATAN DUNIA & ZAMAN"),
                        TextFont {
                            font_size: 13.5,
                            ..default()
                        },
                        TEXT_GOLD,
                    ));

                    // Seed input row
                    left.spawn((
                        Text::new("Seed Peta Dunia (angka / teks)"),
                        TextFont {
                            font_size: 11.0,
                            ..default()
                        },
                        TEXT_MUTED,
                    ));
                    left.spawn(Node {
                        width: Val::Percent(100.0),
                        column_gap: Val::Px(5.0),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            SeedBox,
                            Button,
                            Btn::FocusSeed,
                            Node {
                                flex_grow: 1.0,
                                height: Val::Px(28.0),
                                padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(1.5)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BorderRadius::all(Val::Px(5.0)),
                            INPUT_BG,
                            BorderColor::default(),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                SeedTextLabel,
                                Text::new(""),
                                TextFont {
                                    font_size: 12.0,
                                    ..default()
                                },
                                TEXT_MAIN,
                            ));
                        });
                        spawn_btn(row, "Acak", Btn::RandomSeed, BTN_BG, 48.0, 28.0, 11.0);
                        spawn_btn(row, "Generate", Btn::GenerateMap, BTN_ACTIVE, 70.0, 28.0, 10.5);
                    });

                    // Live 2D World Seed Map preview + geography legend
                    left.spawn(Node {
                        width: Val::Percent(100.0),
                        column_gap: Val::Px(10.0),
                        align_items: AlignItems::FlexStart,
                        ..default()
                    })
                    .with_children(|map_row| {
                        let mut frame = map_row.spawn((
                            Node {
                                width: Val::Px(156.0),
                                height: Val::Px(156.0),
                                border: UiRect::all(Val::Px(1.5)),
                                overflow: Overflow::clip(),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            BorderRadius::all(Val::Px(5.0)),
                            BackgroundColor(Color::srgb(0.08, 0.14, 0.18)),
                        ));
                        if let Some(h) = map_handle.clone() {
                            frame.with_children(|f| {
                                f.spawn((
                                    ImageNode::new(h),
                                    Node {
                                        width: Val::Px(153.0),
                                        height: Val::Px(153.0),
                                        ..default()
                                    },
                                ));
                            });
                        }
                        map_row.spawn(Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|info| {
                            info.spawn((
                                Text::new("LOKASI AWAL     /   Atlas dunia"),
                                TextFont {
                                    font_size: 10.5,
                                    ..default()
                                },
                                TEXT_GOLD,
                            ));
                            info.spawn((
                                MapSummaryLabel,
                                Text::new(""),
                                TextFont {
                                    font_size: 10.5,
                                    ..default()
                                },
                                TEXT_MAIN,
                            ));
                            info.spawn((
                                Text::new("Arah: Atas=U  Kiri=B\nBawah=S  Kanan=T\n+ Spawn   Titik=Desa\nBiru=Air  Cokelat=Gn"),
                                TextFont {
                                    font_size: 9.8,
                                    ..default()
                                },
                                TEXT_MUTED,
                            ));
                        });
                    });

                    // The ages that are played. The other eras still load and
                    // can be asked for with --era.
                    left.spawn((
                        Text::new("Pilih Zaman Peradaban"),
                        TextFont {
                            font_size: 11.5,
                            ..default()
                        },
                        TEXT_MUTED,
                    ));
                    left.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(6.0),
                        row_gap: Val::Px(5.0),
                        ..default()
                    })
                    .with_children(|grid| {
                        for age in Age::ALL {
                            let era = age.era();
                            grid.spawn((
                                EraBtn(era),
                                Button,
                                Btn::SelectEra(era),
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(34.0),
                                    padding: UiRect::axes(Val::Px(14.0), Val::Px(2.0)),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::SpaceBetween,
                                    ..default()
                                },
                                BorderRadius::all(Val::Px(5.0)),
                                BTN_BG,
                            ))
                            .with_children(|b| {
                                b.spawn((
                                    Text::new(age.name().get(Lang::Id)),
                                    TextFont {
                                        font_size: 14.0,
                                        ..default()
                                    },
                                    TEXT_MAIN,
                                ));
                                b.spawn((
                                    Text::new(format!(
                                        "sekitar {}",
                                        format_year_id(era.anchor_year())
                                    )),
                                    TextFont {
                                        font_size: 11.0,
                                        ..default()
                                    },
                                    TEXT_MUTED,
                                ));
                            });
                        }
                    });

                    left.spawn((
                        EraDescLabel,
                        Text::new(""),
                        TextFont {
                            font_size: 11.0,
                            ..default()
                        },
                        TEXT_GOLD,
                    ));

                    // How great the town is, and the sky over it.
                    left.spawn((
                        LandLabel,
                        Text::new(""),
                        TextFont { font_size: 11.0, ..default() },
                        TEXT_MUTED,
                    ));
                    let cell = |w: f32| Node {
                        width: Val::Px(w),
                        height: Val::Px(30.0),
                        padding: UiRect::bottom(Val::Px(4.0)),
                        column_gap: Val::Px(1.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::FlexEnd,
                        ..default()
                    };
                    let line = Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    };
                    left.spawn(line.clone()).with_children(|row| {
                        for s in Standing::ALL {
                            row.spawn((
                                LandBtn::Standing(s),
                                Button,
                                Btn::SetStanding(s),
                                cell(53.0),
                                BorderRadius::all(Val::Px(4.0)),
                                BTN_BG,
                            ))
                            .with_children(|b| skyline(b, s));
                        }
                    });
                    left.spawn(line).with_children(|row| {
                        for b in Belt::ALL {
                            row.spawn((
                                LandBtn::Belt(b),
                                Button,
                                Btn::SetBelt(b),
                                cell(64.0),
                                BorderRadius::all(Val::Px(4.0)),
                                BTN_BG,
                            ))
                            .with_children(|n| {
                                n.spawn((
                                    Node {
                                        width: Val::Px(22.0),
                                        height: Val::Px(22.0),
                                        ..default()
                                    },
                                    skin::Drawn(match b {
                                        Belt::Boreal => skin::Sign::Snow,
                                        Belt::Temperate => skin::Sign::Cloud,
                                        Belt::Mediterranean => skin::Sign::Water,
                                        Belt::Savanna => skin::Sign::Sun,
                                        Belt::Monsoon => skin::Sign::Rain,
                                    }, Ink::Main),
                                ));
                            });
                        }
                    });

                    // Culture cycle row
                    left.spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Text::new("Budaya"),
                            TextFont {
                                font_size: 11.5,
                                ..default()
                            },
                            TEXT_MUTED,
                        ));
                        row.spawn(Node {
                            column_gap: Val::Px(4.0),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|ctrl| {
                            spawn_btn(ctrl, "<", Btn::CulturePrev, BTN_BG, 24.0, 24.0, 12.0);
                            ctrl.spawn(Node {
                                width: Val::Px(136.0),
                                justify_content: JustifyContent::Center,
                                ..default()
                            })
                            .with_children(|box_| {
                                box_.spawn((
                                    CultureLabel,
                                    Text::new(""),
                                    TextFont {
                                        font_size: 11.0,
                                        ..default()
                                    },
                                    TEXT_MAIN,
                                ));
                            });
                            spawn_btn(ctrl, ">", Btn::CultureNext, BTN_BG, 24.0, 24.0, 12.0);
                        });
                    });

                    // Resident count row
                    left.spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Text::new("Jumlah Warga"),
                            TextFont {
                                font_size: 11.5,
                                ..default()
                            },
                            TEXT_MUTED,
                        ));
                        row.spawn(Node {
                            column_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|grp| {
                            for n in NPC_COUNTS {
                                grp.spawn((
                                    NpcCountBtn(n),
                                    Button,
                                    Btn::SetNpcCount(n),
                                    Node {
                                        width: Val::Px(36.0),
                                        height: Val::Px(24.0),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BorderRadius::all(Val::Px(4.0)),
                                    BTN_BG,
                                ))
                                .with_children(|b| {
                                    b.spawn((
                                        Text::new(n.to_string()),
                                        TextFont {
                                            font_size: 11.0,
                                            ..default()
                                        },
                                        TEXT_MAIN,
                                    ));
                                });
                            }
                        });
                    });

                    left.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            top: Val::Px(0.0),
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        Tone::Grain,
                    ));
                });

                // RIGHT PANEL: CHARACTER CREATION
                mid.spawn((
                    Node {
                        width: Val::Px(374.0),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::axes(Val::Px(40.0), Val::Px(24.0)),
                        row_gap: Val::Px(6.0),
                        ..default()
                    },
                    BorderRadius::all(Val::Px(8.0)),
                    CARD_BG,
                ))
                .with_children(|right| {
                    right.spawn((
                        Text::new("PEMBUATAN KARAKTER"),
                        TextFont {
                            font_size: 14.0,
                            ..default()
                        },
                        TEXT_GOLD,
                    ));

                    // Name input row
                    right.spawn((
                        Text::new("Nama Karakter"),
                        TextFont {
                            font_size: 11.5,
                            ..default()
                        },
                        TEXT_MUTED,
                    ));
                    right.spawn(Node {
                        width: Val::Percent(100.0),
                        column_gap: Val::Px(6.0),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            NameBox,
                            Button,
                            Btn::FocusName,
                            Node {
                                flex_grow: 1.0,
                                height: Val::Px(30.0),
                                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(1.5)),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            BorderRadius::all(Val::Px(5.0)),
                            INPUT_BG,
                            BorderColor::default(),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                NameTextLabel,
                                Text::new(""),
                                TextFont {
                                    font_size: 12.5,
                                    ..default()
                                },
                                TEXT_MAIN,
                            ));
                        });
                        spawn_btn(row, "Acak", Btn::RandomName, BTN_BG, 58.0, 30.0, 11.5);
                    });

                    // Sex toggle row
                    right.spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Text::new("Jenis Kelamin"),
                            TextFont {
                                font_size: 11.5,
                                ..default()
                            },
                            TEXT_MUTED,
                        ));
                        row.spawn(Node {
                            column_gap: Val::Px(6.0),
                            ..default()
                        })
                        .with_children(|grp| {
                            for (is_male, label) in [(true, "Pria"), (false, "Wanita")] {
                                grp.spawn((
                                    SexBtn(is_male),
                                    Button,
                                    Btn::SetSex(is_male),
                                    Node {
                                        width: Val::Px(74.0),
                                        height: Val::Px(26.0),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BorderRadius::all(Val::Px(4.0)),
                                    BTN_BG,
                                ))
                                .with_children(|b| {
                                    b.spawn((
                                        Text::new(label),
                                        TextFont {
                                            font_size: 11.5,
                                            ..default()
                                        },
                                        TEXT_MAIN,
                                    ));
                                });
                            }
                        });
                    });

                    // Appearance selector rows
                    for (label, field) in [
                        ("Gaya Rambut", Field::HairStyle),
                        ("Tinggi Badan", Field::Stature),
                        ("Bentuk Tubuh", Field::Build),
                        ("Pakaian Zaman", Field::Outfit),
                        ("Hiasan Kepala", Field::Hat),
                        ("Lapisan Luar", Field::Over),
                        ("Jubah Panjang", Field::Cloak),
                    ] {
                        spawn_selector_row(right, label, field);
                    }
                    right
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(studio::height(WHEEL)),
                            ..default()
                        })
                        .with_children(|b| {
                            studio::build(b, studio::Host::World, WHEEL, images.as_deref_mut());
                        });
                    spawn_btn(
                        right,
                        "Ukir Wajah Rinci",
                        Btn::Sculpt,
                        BTN_BG,
                        286.0,
                        30.0,
                        12.5,
                    );

                    right.spawn((
                        Text::new("Tips: klik kolom lalu ketik. Tekan Enter atau tombol Mulai Dunia untuk membangun peta."),
                        TextFont {
                            font_size: 10.5,
                            ..default()
                        },
                        TEXT_MUTED,
                    ));

                    right.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            top: Val::Px(0.0),
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        Tone::Grain,
                    ));
                });
            });

            // Bottom center action bar
            root.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|bar| {
                bar.spawn((
                    CancelBtn,
                    Button,
                    Btn::Cancel,
                    Node {
                        width: Val::Px(130.0),
                        height: Val::Px(38.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderRadius::all(Val::Px(7.0)),
                    BTN_BG,
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("Tutup  (Esc)"),
                        TextFont {
                            font_size: 13.0,
                            ..default()
                        },
                        TEXT_MAIN,
                    ));
                });
                bar.spawn((
                    ResumeBtn,
                    Button,
                    Btn::Resume,
                    Node {
                        display: Display::None,
                        height: Val::Px(40.0),
                        padding: UiRect::horizontal(Val::Px(18.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BorderRadius::all(Val::Px(7.0)),
                    BTN_ACTIVE,
                ))
                .with_children(|b| {
                    b.spawn((
                        ResumeLabel,
                        Text::new(""),
                        TextFont {
                            font_size: 14.0,
                            ..default()
                        },
                        TEXT_MAIN,
                    ));
                });
                bar.spawn((
                    Button,
                    Btn::StartWorld,
                    Node {
                        width: Val::Px(220.0),
                        height: Val::Px(40.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderRadius::all(Val::Px(7.0)),
                    BTN_START,
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("Mulai Dunia  (Enter)"),
                        TextFont {
                            font_size: 14.0,
                            ..default()
                        },
                        TEXT_MAIN,
                    ));
                });
            });
        });
}

fn spawn_btn(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    btn: Btn,
    bg: Tone,
    w: f32,
    h: f32,
    font_size: f32,
) {
    parent
        .spawn((
            Button,
            btn,
            Node {
                width: Val::Px(w),
                height: Val::Px(h),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BorderRadius::all(Val::Px(4.0)),
            bg,
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(label),
                TextFont {
                    font_size,
                    ..default()
                },
                TEXT_MAIN,
            ));
        });
}

fn spawn_selector_row(parent: &mut ChildSpawnerCommands, label: &str, field: Field) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont {
                    font_size: 11.5,
                    ..default()
                },
                TEXT_MUTED,
            ));
            row.spawn(Node {
                column_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|ctrl| {
                spawn_btn(ctrl, "<", Btn::Cycle(field, -1), BTN_BG, 24.0, 24.0, 12.0);
                ctrl.spawn(Node {
                    width: Val::Px(124.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|v| {
                    v.spawn((
                        ValueLabel(field),
                        Text::new(""),
                        TextFont {
                            font_size: 11.0,
                            ..default()
                        },
                        TEXT_MAIN,
                    ));
                });
                spawn_btn(ctrl, ">", Btn::Cycle(field, 1), BTN_BG, 24.0, 24.0, 12.0);
            });
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn handle_input(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut kb: EventReader<KeyboardInput>,
    mut creation: ResMut<Creation>,
    control: Option<Res<direct::Control>>,
    (mut editor, mut selection, edits, player, cast): (
        Option<ResMut<studio::Editor>>,
        Option<ResMut<ResidentSelection>>,
        Option<Res<studio::Edits>>,
        Option<Res<market::Player>>,
        Option<Res<figure::Cast>>,
    ),
    (talk, settings, planner, roster): (
        Option<Res<talk::Talk>>,
        Option<Res<settings::Settings>>,
        Option<Res<build::Planner>>,
        Option<Res<roster::Roster>>,
    ),
    buttons: Query<(&Interaction, &Btn), Changed<Interaction>>,
) {
    if control.is_none() {
        kb.clear();
        return;
    }
    let me = player.map_or(0, |p| p.index);
    if creation.sculpting && editor.as_deref().is_none_or(|e| !e.open) {
        // Back from the studio, with what was made there.
        creation.look = edits.and_then(|e| e.0.get(&direct::actor(me)).copied());
        creation.sculpting = false;
        creation.open = true;
        creation.drafted = true;
        creation.preview_dirty = true;
        creation.ui_dirty = true;
        kb.clear();
        return;
    }
    let blocked = editor.as_deref().is_some_and(|e| e.open)
        || talk.is_some_and(|t| t.session.is_some())
        || settings.is_some_and(|s| s.open)
        || planner.is_some_and(|p| p.open);
    if blocked {
        kb.clear();
        return;
    }

    if terrain::solo() { return; }
    // In the classic village F4 is for earthworks. Its button still opens this.
    let digs = !creation.open && roster.is_some_and(|r| !r.procedural);
    if keys.just_pressed(KeyCode::F4) && !digs && !talk::films() {
        if creation.open && creation.has_started {
            creation.open = false;
            creation.focus = InputFocus::None;
        } else {
            // Whoever is played stands here as they are, unless a design
            // that was made here waits.
            let id = direct::actor(me);
            if let Some(p) = cast.as_deref().and_then(|c| c.profiles.get(&id)) {
                let was = Before {
                    look: edits.as_deref().and_then(|e| e.0.get(&id).copied()),
                    era: roster::era(),
                    male: p.broad,
                    name: roster::name(me),
                };
                if creation.has_started && !creation.drafted {
                    creation.adopt(&studio::Design {
                        name: roster::name(me),
                        male: p.broad,
                        look: p.sliders,
                        voice: None,
                    });
                    creation.era = was.era;
                    creation.drafted = false;
                }
                creation.before = creation.has_started.then_some(was);
            }
            creation.open = true;
            creation.preview_dirty = true;
            creation.map_dirty = true;
        }
        creation.ui_dirty = true;
        kb.clear();
        return;
    }

    if !creation.open {
        kb.clear();
        return;
    }

    if keys.just_pressed(KeyCode::Escape) {
        if creation.focus != InputFocus::None {
            creation.focus = InputFocus::None;
            creation.ui_dirty = true;
        } else if creation.has_started {
            creation.open = false;
            creation.ui_dirty = true;
        }
        keys.clear_just_pressed(KeyCode::Escape);
        kb.clear();
        return;
    }

    // Handle typed characters for Seed / Name boxes.
    for ev in kb.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        match &ev.logical_key {
            Key::Enter => {
                if creation.focus != InputFocus::None {
                    creation.focus = InputFocus::None;
                } else {
                    creation.launch_requested = true;
                }
                creation.ui_dirty = true;
            }
            Key::Backspace => match creation.focus {
                InputFocus::Seed => {
                    creation.seed_text.pop();
                    creation.seed = parse_seed_text(&creation.seed_text);
                    creation.map_dirty = true;
                    creation.ui_dirty = true;
                }
                InputFocus::Name => {
                    creation.drafted = true;
                    creation.player_name.pop();
                    creation.ui_dirty = true;
                }
                InputFocus::None => {}
            },
            Key::Space => {
                if creation.focus == InputFocus::Name && creation.player_name.len() < 18 {
                    creation.player_name.push(' ');
                    creation.ui_dirty = true;
                }
            }
            Key::Character(txt) => match creation.focus {
                InputFocus::Seed => {
                    for ch in txt.chars() {
                        if (ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
                            && creation.seed_text.len() < 20
                        {
                            creation.seed_text.push(ch);
                        }
                    }
                    creation.seed = parse_seed_text(&creation.seed_text);
                    creation.map_dirty = true;
                    creation.ui_dirty = true;
                }
                InputFocus::Name => {
                    creation.drafted = true;
                    for ch in txt.chars() {
                        if ch.is_ascii_alphanumeric() && creation.player_name.len() < 18 {
                            creation.player_name.push(ch);
                        }
                    }
                    creation.ui_dirty = true;
                }
                InputFocus::None => {}
            },
            _ => {}
        }
    }

    if keys.just_pressed(KeyCode::Enter) && creation.focus == InputFocus::None {
        creation.launch_requested = true;
        creation.ui_dirty = true;
    }

    for (interaction, btn) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *btn {
            Btn::FocusSeed => {
                creation.focus = InputFocus::Seed;
            }
            Btn::FocusName => {
                creation.focus = InputFocus::Name;
            }
            Btn::RandomSeed | Btn::GenerateMap => {
                let s = build::town::new_seed(creation.standing, creation.belt);
                creation.seed = s;
                creation.seed_text = realm::plain(s).to_string();
                creation.map_dirty = true;
                creation.focus = InputFocus::None;
            }
            Btn::RandomName => {
                creation.name_counter = creation.name_counter.wrapping_add(1);
                let pool = if creation.player_male { &MALE_NAMES } else { &FEMALE_NAMES };
                let idx = (mix64(creation.seed, creation.name_counter, 43) as usize) % pool.len();
                creation.player_name = pool[idx].to_owned();
                creation.drafted = true;
                creation.focus = InputFocus::None;
            }
            Btn::SelectEra(era) => {
                creation.era = era;
                creation.focus = InputFocus::None;
                creation.preview_dirty = true;
                creation.map_dirty = true;
            }
            Btn::SetStanding(s) => {
                creation.standing = Some(s).filter(|s| creation.standing != Some(*s));
                creation.map_dirty = true;
                creation.focus = InputFocus::None;
            }
            Btn::SetBelt(b) => {
                creation.belt = Some(b).filter(|b| creation.belt != Some(*b));
                creation.map_dirty = true;
                creation.focus = InputFocus::None;
            }
            Btn::CulturePrev => {
                let cur = creation
                    .culture
                    .and_then(|k| CULTURES.iter().position(|c| c.key == k))
                    .map_or(0, |i| i + 1);
                let next = (cur + CULTURES.len()) % (CULTURES.len() + 1);
                creation.culture = if next == 0 { None } else { Some(CULTURES[next - 1].key) };
                creation.map_dirty = true;
                creation.focus = InputFocus::None;
            }
            Btn::CultureNext => {
                let cur = creation
                    .culture
                    .and_then(|k| CULTURES.iter().position(|c| c.key == k))
                    .map_or(0, |i| i + 1);
                let next = (cur + 1) % (CULTURES.len() + 1);
                creation.culture = if next == 0 { None } else { Some(CULTURES[next - 1].key) };
                creation.map_dirty = true;
                creation.focus = InputFocus::None;
            }
            Btn::SetNpcCount(n) => {
                creation.resident_count = n;
                creation.focus = InputFocus::None;
            }
            Btn::SetSex(is_male) => {
                if creation.player_male != is_male {
                    creation.player_male = is_male;
                    let pool = if is_male { &MALE_NAMES } else { &FEMALE_NAMES };
                    if MALE_NAMES.contains(&creation.player_name.as_str())
                        || FEMALE_NAMES.contains(&creation.player_name.as_str())
                    {
                        creation.player_name = pool[0].to_owned();
                    }
                    (creation.drafted, creation.preview_dirty) = (true, true);
                }
                creation.focus = InputFocus::None;
            }
            Btn::Cycle(field, delta) => {
                let step = |idx: usize, len: usize, d: i8| -> usize {
                    ((idx as isize + d as isize).rem_euclid(len as isize)) as usize
                };
                match field {
                    Field::HairStyle => creation.hair_style = step(creation.hair_style, profile::CUTS.len(), delta),
                    Field::Stature => creation.stature_idx = step(creation.stature_idx, STATURES.len(), delta),
                    Field::Build => creation.build_idx = step(creation.build_idx, BUILDS.len(), delta),
                    Field::Outfit => creation.outfit_idx = step(creation.outfit_idx, profile::SETS, delta),
                    Field::Hat => creation.hat_idx = step(creation.hat_idx, profile::HATS.len(), delta),
                    Field::Over => creation.over_idx = step(creation.over_idx, profile::OVERS.len(), delta),
                    Field::Cloak => creation.cloak_idx = step(creation.cloak_idx, profile::CLOAKS.len(), delta),
                }
                creation.turned(field);
                creation.drafted = true;
                creation.focus = InputFocus::None;
                creation.preview_dirty = true;
            }
            Btn::Sculpt => {
                creation.focus = InputFocus::None;
                if let Some(editor) = editor.as_deref_mut() {
                    // What is shown now is what the studio goes on from.
                    creation.look = Some(creation.build_sliders());
                    creation.sculpting = true;
                    creation.open = false;
                    if let Some(selection) = selection.as_deref_mut() {
                        selection.0 = me;
                    }
                    editor.begin();
                }
            }
            Btn::Resume => {
                creation.resuming = creation.found.is_some();
                creation.launch_requested = creation.resuming;
            }
            Btn::StartWorld => {
                creation.focus = InputFocus::None;
                creation.launch_requested = true;
            }
            Btn::Cancel => {
                if creation.has_started {
                    creation.open = false;
                    creation.focus = InputFocus::None;
                }
            }
        }
        creation.ui_dirty = true;
    }
}

/// Immediately mirror character/era/outfit tweaks onto the live 3D character
/// standing in the middle of the viewport.
#[allow(clippy::too_many_arguments)]
fn sync_live_preview(
    mut creation: ResMut<Creation>,
    mut edits: Option<ResMut<studio::Edits>>,
    mut roster_res: Option<ResMut<roster::Roster>>,
    mut folk_res: Option<ResMut<folk::Folk>>,
    mut cast: Option<ResMut<figure::Cast>>,
    player: Option<Res<market::Player>>,
    (mut wardrobe, mut slot): (Option<ResMut<studio::Wardrobe>>, Option<ResMut<save::Slot>>),
) {
    let me = player.map_or(0, |p| p.index);
    if (creation.open || creation.sculpting)
        && let Some(r) = roster_res.as_deref_mut()
        && let Some(e) = r.entries.get_mut(me)
        && e.name != creation.player_name
        && r.procedural
    {
        e.name = creation.person().0;
        r.activate();
    }
    let leaves = creation.before.is_some()
        && !creation.open
        && !creation.sculpting
        && !creation.launch_requested;
    if !leaves && (!creation.open || !creation.preview_dirty) {
        return;
    }
    creation.preview_dirty = false;
    let my_id = direct::actor(me);
    if creation.drafted && let Some(w) = wardrobe.as_deref_mut() {
        w.wear_last(creation.design());
    }

    let (mut era, mut male) = (creation.era, creation.player_male);
    let mut look = Some(creation.build_sliders());
    if leaves && let Some(was) = creation.before.take() {
        // The world goes on as it was. A new look stays, as long as it was
        // made for the man or the woman that they are.
        if !creation.drafted || male != was.male {
            look = was.look;
        } else {
            creation.drafted = false;
            if let Some(w) = wardrobe.as_deref_mut() {
                w.settle();
                w.tell("Tersimpan");
            }
            if let Some(slot) = slot.as_deref_mut() {
                slot.dirty = true;
            }
        }
        (era, male) = (was.era, was.male);
        if let Some(r) = roster_res.as_deref_mut()
            && let Some(e) = r.entries.get_mut(me)
        {
            e.name = was.name;
            r.activate();
        }
    }
    if let Some(edits) = edits.as_deref_mut() {
        match look {
            Some(look) => edits.0.insert(my_id, look),
            None => edits.0.remove(&my_id),
        };
    }
    if let Some(r) = roster_res.as_deref_mut()
        && r.era != era
    {
        r.era = era;
        r.activate();
    }
    if let Some(f) = folk_res.as_deref_mut()
        && me < f.minds_slice().len()
    {
        let mind_id = f.mind(me).clone();
        if let Some(p) = f.society.get_mut(&mind_id) {
            p.sex = if male {
                chronicles_mind::soul::Sex::Male
            } else {
                chronicles_mind::soul::Sex::Female
            };
        }
    }
    if let Some(c) = cast.as_deref_mut() {
        c.invalidate();
    }
}

/// Rebuild the entire world, terrain seed, era-authentic village, residents,
/// and player character once the player clicks `Mulai Dunia`.
fn apply_new_world(world: &mut World) {
    let Some(req) = world.get_resource::<Creation>().filter(|c| c.launch_requested).cloned() else {
        return;
    };
    // A world that is gone on with is built from its seed, and then becomes
    // what it was when it was left.
    let found = req.found.clone().filter(|_| req.resuming);
    if found.is_none() && let Some(mut w) = world.get_resource_mut::<studio::Wardrobe>() {
        w.wear_last(req.design());
        w.settle();
    }
    let final_seed = found.as_ref().map_or_else(|| req.world(), |f| f.seed);
    terrain::set_seed(final_seed);

    let (new_roster, new_sim, new_ctrl, new_village, new_folk) =
        roster::build_procedural_world_with_options(roster::WorldOptions {
            seed: final_seed,
            era: found.as_ref().map_or(req.era, |f| f.era),
            culture: found.as_ref().map(|f| f.culture).or(req.culture),
            resident_count: found.as_ref().map_or(req.resident_count, |f| f.residents),
            player_name: Some(req.player_name.clone()),
            player_male: Some(req.player_male),
            city: true,
        });

    let mut edits = studio::Edits::default();
    if let Some(first) = new_roster.entries.first() {
        edits.0.insert(first.id.clone(), req.build_sliders());
    }

    let mut weather = weather::Weather::default();
    weather.start_clear(new_sim.tick() + 360);

    if let Some(mut v) = world.get_resource_mut::<build::Village>() {
        v.replace_town(new_village.town, new_village.bridges);
        v.replace_ledger(new_village.ledger);
    } else {
        world.insert_resource(new_village);
    }

    // What was felled in the old world stays there.
    timber::replace(world, None);
    new_roster.activate();
    world.insert_resource(new_roster);
    world.insert_resource(new_folk);
    world.insert_resource(SimulationSession(new_sim));
    let spawn_y = new_ctrl.earth.height(0.0, 0.0);
    world.insert_resource(new_ctrl);
    world.insert_resource(weather);
    world.insert_resource(edits);
    world.insert_resource(market::Player {
        index: 0,
        trip: travel::Trip::Hold,
        feedback: String::new(), closed: false,
    });
    world.insert_resource(ResidentSelection(0));
    world.insert_resource(TickAccumulator(0.0));
    world.insert_resource(talk::Seeds::default());
    world.insert_resource(talk::Voices::default());
    world.insert_resource(figure::Hairdos::default());
    world.insert_resource(figure::blood::Spilt::default());
    world.insert_resource(fauna::Petting::default());
    if let Some(mut f) = world.get_resource_mut::<fauna::Flock>() {
        f.mark_dirty();
    }
    talk::reset_transient(world);
    world.insert_resource(CameraRig {
        target: Vec3::new(0.0, spawn_y, 0.0),
        distance: 19.0,
    });
    if let Some(mut cast) = world.get_resource_mut::<figure::Cast>() {
        cast.invalidate();
    }
    let failed = found.as_ref().and_then(|f| save::resume(world, f).err());
    if let Some(why) = failed {
        warn!("save: the last world could not be opened ({why})");
        if let Some(mut w) = world.get_resource_mut::<studio::Wardrobe>() {
            w.tell("Dunia terakhir tidak bisa dibuka");
        }
    }
    let now = found.filter(|_| failed.is_none()).map(|f| f.era);
    if let Some(mut slot) = world.get_resource_mut::<save::Slot>() {
        // A new world can be gone on with from its first moment.
        slot.dirty = now.is_none() && failed.is_none();
    }
    if let Some(mut c) = world.get_resource_mut::<Creation>() {
        (c.drafted, c.before, c.found, c.resuming) = (false, None, None, false);
        c.era = now.unwrap_or(c.era);
        if failed.is_some() {
            c.launch_requested = false;
            c.preview_dirty = true;
            c.ui_dirty = true;
            return;
        }
        c.seed = final_seed;
        c.seed_text = realm::plain(final_seed).to_string();
        c.open = false;
        c.has_started = true;
        c.launch_requested = false;
        c.preview_dirty = false;
        c.focus = InputFocus::None;
        c.ui_dirty = true;
    }
}

/// The town and the sky that are chosen light up.
fn sync_land(
    creation: Res<Creation>,
    mut land_btns: Query<(&LandBtn, &mut Tone)>,
    mut land_lbl: Query<&mut Text, With<LandLabel>>,
) {
    if !creation.open || !creation.is_changed() {
        return;
    }
    let land = creation.realm();
    if let Ok(mut t) = land_lbl.single_mut() {
        t.0 = format!(
            "{} ({})  /  iklim {}",
            land.standing.name().id,
            land.standing.ruler(creation.era, true).id,
            land.belt.name_id().to_lowercase(),
        );
    }
    for (b, mut bg) in &mut land_btns {
        let on = match *b {
            LandBtn::Standing(s) => s == land.standing,
            LandBtn::Belt(b) => b == land.belt,
        };
        bg.set_if_neq(if on { BTN_ACTIVE } else { BTN_BG });
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_ui(
    mut creation: ResMut<Creation>,
    mut images: Option<ResMut<Assets<Image>>>,
    map_tex: Option<Res<MapTexture>>,
    (mut root, mut resume, mut resume_lbl): (Query<&mut Visibility, With<CreationRoot>>, Query<(&mut Node, &Children), With<ResumeBtn>>, Query<&mut Text, (With<ResumeLabel>, Without<SeedTextLabel>, Without<NameTextLabel>, Without<MapSummaryLabel>, Without<EraDescLabel>, Without<CultureLabel>, Without<ValueLabel>)>),
    mut cancel_vis: Query<&mut Visibility, (With<CancelBtn>, Without<CreationRoot>)>,
    mut seed_box: Query<&mut Tone, (With<SeedBox>, Without<NameBox>)>,
    mut name_box: Query<&mut Tone, (With<NameBox>, Without<SeedBox>)>,
    mut seed_lbl: Query<&mut Text, (With<SeedTextLabel>, Without<NameTextLabel>, Without<MapSummaryLabel>, Without<EraDescLabel>, Without<CultureLabel>, Without<ValueLabel>)>,
    mut name_lbl: Query<&mut Text, (With<NameTextLabel>, Without<SeedTextLabel>, Without<MapSummaryLabel>, Without<EraDescLabel>, Without<CultureLabel>, Without<ValueLabel>)>,
    mut map_lbl: Query<&mut Text, (With<MapSummaryLabel>, Without<SeedTextLabel>, Without<NameTextLabel>, Without<EraDescLabel>, Without<CultureLabel>, Without<ValueLabel>)>,
    mut era_desc: Query<&mut Text, (With<EraDescLabel>, Without<SeedTextLabel>, Without<NameTextLabel>, Without<MapSummaryLabel>, Without<CultureLabel>, Without<ValueLabel>)>,
    mut cult_lbl: Query<&mut Text, (With<CultureLabel>, Without<SeedTextLabel>, Without<NameTextLabel>, Without<MapSummaryLabel>, Without<EraDescLabel>, Without<ValueLabel>)>,
    mut val_lbls: Query<(&ValueLabel, &mut Text), (Without<SeedTextLabel>, Without<NameTextLabel>, Without<MapSummaryLabel>, Without<EraDescLabel>, Without<CultureLabel>)>,
    mut era_btns: Query<(&EraBtn, &mut Tone), (Without<NpcCountBtn>, Without<SexBtn>, Without<SeedBox>, Without<NameBox>)>,
    mut count_btns: Query<(&NpcCountBtn, &mut Tone), (Without<EraBtn>, Without<SexBtn>, Without<SeedBox>, Without<NameBox>)>,
    mut sex_btns: Query<(&SexBtn, &mut Tone), (Without<EraBtn>, Without<NpcCountBtn>, Without<SeedBox>, Without<NameBox>)>,
) {
    if !creation.ui_dirty && !creation.is_changed() {
        return;
    }
    creation.ui_dirty = false;

    let vis = if creation.open {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if let Ok(mut rv) = root.single_mut() {
        rv.set_if_neq(vis);
    }
    if let Ok(mut cv) = cancel_vis.single_mut() {
        cv.set_if_neq(if creation.open && creation.has_started {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if !creation.open {
        return;
    }
    for (mut node, inside) in &mut resume {
        node.display = if creation.found.is_some() { Display::Flex } else { Display::None };
        for &c in inside {
            if let (Some(f), Ok(mut t)) = (&creation.found, resume_lbl.get_mut(c)) {
                t.0 = format!("Lanjutkan {}", f.name);
            }
        }
    }

    if let Ok(mut bc) = seed_box.single_mut() {
        bc.set_if_neq(if creation.focus == InputFocus::Seed { INPUT_FOCUS } else { INPUT_BG });
    }
    if let Ok(mut bc) = name_box.single_mut() {
        bc.set_if_neq(if creation.focus == InputFocus::Name { INPUT_FOCUS } else { INPUT_BG });
    }
    if let Ok(mut t) = seed_lbl.single_mut() {
        t.0 = if creation.focus == InputFocus::Seed {
            format!("{}|", creation.seed_text)
        } else {
            creation.seed_text.clone()
        };
    }
    if let Ok(mut t) = name_lbl.single_mut() {
        t.0 = if creation.focus == InputFocus::Name {
            format!("{}|", creation.player_name)
        } else {
            creation.player_name.clone()
        };
    }
    if creation.map_dirty {
        creation.map_dirty = false;
        let preview_seed = creation.world();
        let (bytes, stats) = render_seed_map(preview_seed);
        if let (Some(imgs), Some(tex)) = (images.as_deref_mut(), map_tex.as_deref())
            && let Some(img) = imgs.get_mut(&tex.0)
        {
            img.data = Some(bytes);
        }
        if let Ok(mut t) = map_lbl.single_mut() {
            let eff_c = culture_info(creation.effective_culture()).name.get(Lang::Id);
            t.0 = format!(
                "Seed: #{}\nBioma: {} ({:.1} m)\nSungai: {}\nGunung: {}\nPantai: {}\nBudaya: {eff_c}",
                realm::plain(preview_seed),
                stats.center_biome,
                stats.center_h,
                stats.river_side,
                stats.mountain_dir,
                stats.coast_dir,
            );
        }
    }
    if let Ok(mut t) = era_desc.single_mut() {
        t.0 = era_summary_id(creation.era).to_owned();
    }
    if let Ok(mut t) = cult_lbl.single_mut() {
        t.0 = match creation.culture {
            None => format!("Auto ({})", culture_info(creation.effective_culture()).name.get(Lang::Id)),
            Some(k) => culture_info(k).name.get(Lang::Id).to_owned(),
        };
    }
    for (vl, mut t) in &mut val_lbls {
        t.0 = match vl.0 {
            Field::HairStyle if creation.look.is_some_and(|l| profile::style(&l) == profile::OWN) => "Rancangan sendiri".to_owned(),
            Field::HairStyle => profile::CUTS[creation.hair_style % profile::CUTS.len()].to_owned(),
            Field::Stature => STATURES[creation.stature_idx % STATURES.len()].0.to_owned(),
            Field::Build => BUILDS[creation.build_idx % BUILDS.len()].0.to_owned(),
            Field::Outfit => profile::set_names(creation.era, creation.player_male)[creation.outfit_idx % profile::SETS].to_owned(),
            Field::Hat => profile::HATS_ID[creation.hat_idx % profile::HATS_ID.len()].to_owned(),
            Field::Over => profile::OVERS_ID[creation.over_idx % profile::OVERS_ID.len()].to_owned(),
            Field::Cloak => profile::CLOAKS_ID[creation.cloak_idx % profile::CLOAKS_ID.len()].to_owned(),
        };
    }
    for (eb, mut bg) in &mut era_btns {
        bg.set_if_neq(if eb.0.age() == creation.era.age() { BTN_ACTIVE } else { BTN_BG });
    }
    for (nb, mut bg) in &mut count_btns {
        bg.set_if_neq(if nb.0 == creation.resident_count { BTN_ACTIVE } else { BTN_BG });
    }
    for (sb, mut bg) in &mut sex_btns {
        bg.set_if_neq(if sb.0 == creation.player_male { BTN_ACTIVE } else { BTN_BG });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_age_that_is_chosen_lights_up() {
        let mut app = App::new();
        app.init_resource::<Creation>()
            .add_systems(Startup, spawn_ui)
            .add_systems(Update, sync_ui);
        for (era, age) in [
            (Era::Paleolithic, Age::Stone),
            // An era from an older save lights up the age it belongs to.
            (Era::BronzeAge, Era::BronzeAge.age()),
            (Era::Medieval, Age::Medieval),
        ] {
            {
                let mut c = app.world_mut().resource_mut::<Creation>();
                c.open = true;
                c.era = era;
            }
            app.update();
            let mut buttons = app.world_mut().query::<(&EraBtn, &Tone)>();
            let lit: Vec<_> = buttons
                .iter(app.world())
                .map(|(b, tone)| (b.0.age(), *tone == BTN_ACTIVE))
                .collect();
            assert_eq!(lit.len(), 3);
            assert!(lit.iter().all(|(a, on)| *on == (*a == age)));
        }
    }

    #[test]
    fn colours_from_the_wheel_and_the_rows_go_into_one_look() {
        let mut c = Creation::default();
        let rows = c.build_sliders();
        c.dye(profile::Dye::Hair, [60, 70, 40]);
        let dyed = c.build_sliders();
        let at = profile::Dye::Hair.at();
        assert_eq!(dyed[at..at + 3], [60, 70, 40]);
        assert_eq!(dyed[..at], rows[..at]);
        // What was shaped in the studio stays when a row is turned.
        let mut shaped = dyed;
        shaped[profile::TIP_TILT] = 81;
        c.look = Some(shaped);
        c.hair_style = 20;
        c.turned(Field::HairStyle);
        c.stature_idx = 4;
        c.turned(Field::Stature);
        let last = c.build_sliders();
        assert_eq!(profile::style(&last), 20);
        assert_eq!((last[9], last[profile::TIP_TILT]), (STATURES[4].1, 81));
        assert_eq!(last[at..at + 3], [60, 70, 40]);
    }

    #[test]
    fn seed_text_parser_is_deterministic_for_numbers_and_words() {
        assert_eq!(parse_seed_text("123456"), 123456);
        assert_eq!(parse_seed_text("0xCAFE"), 0xCAFE);
        assert_eq!(parse_seed_text("NusantaraPurba"), parse_seed_text("NusantaraPurba"));
        assert_ne!(parse_seed_text("NusantaraPurba"), parse_seed_text("LembahApi"));
        assert_ne!(parse_seed_text("0"), 0);
    }

    #[test]
    fn default_creation_starts_in_paleolithic_and_builds_prehistoric_village() {
        let c = Creation::default();
        assert_eq!(c.era, Era::Paleolithic);
        assert_eq!(profile::set_names(Era::Paleolithic, true)[0], "Jubah Bulu");
        assert_eq!(profile::set_names(Era::Paleolithic, false)[0], "Kulit Rusa");

        let (r, eng, _ctrl, v, f) = roster::build_procedural_world_with_options(roster::WorldOptions {
            seed: 0x2026_0001,
            era: Era::Paleolithic,
            culture: Some(CultureKey::RiverCurrent),
            resident_count: 10,
            player_name: Some("Bara".into()),
            player_male: Some(true),
            city: false,
        });
        assert_eq!(r.era, Era::Paleolithic);
        assert_eq!(r.entries.len(), 10);
        assert_eq!(r.entries[0].name, "Bara");
        assert!(v.ledger.len() >= 5);
        for rec in v.ledger.buildings.values() {
            assert_eq!(rec.blueprint.era, Era::Paleolithic);
            assert!(
                !rec.blueprint
                    .cells
                    .values()
                    .any(|&k| matches!(k, chronicles_build::RoomKind::Porch | chronicles_build::RoomKind::Study))
            );
            assert!(
                !rec.blueprint.fixtures.iter().any(|fx| matches!(
                    fx.kind,
                    chronicles_build::FixtureKind::Chimney | chronicles_build::FixtureKind::PorchSteps
                ))
            );
        }
        let me_person = f.society.get(f.mind(0)).unwrap();
        assert_eq!(me_person.sex, chronicles_mind::soul::Sex::Male);

        let profiles = profile::build_with_sex_era(
            eng.world(),
            r.world_seed,
            &studio::Edits::default(),
            &std::collections::BTreeMap::from([(r.entries[0].id.clone(), true)]),
            r.era,
        );
        let p0 = profiles[&r.entries[0].id];
        assert_eq!(p0.era, Era::Paleolithic);
        assert!(p0.broad);
        roster::Roster::classic().activate();
    }

    #[test]
    fn paleolithic_outfits_build_valid_meshes_for_both_sexes() {
        let mut c = Creation::default();
        for is_male in [true, false] {
            c.player_male = is_male;
            for outfit_idx in 0..profile::SETS {
                c.outfit_idx = outfit_idx;
                let sliders = c.build_sliders();
                let paleo = profile::Profile {
                    broad: is_male,
                    iris: 0,
                    style: 0,
                    cloth: outfit_idx as u8,
                    seed: 0x1234_5678,
                    origin: profile::Origin {
                        lineage: 0,
                        region: 0,
                    },
                    era: Era::Paleolithic,
                    sliders,
                    weight: profile::PLAIN.0,
                    years: profile::PLAIN.1,
                    noble: 0,
                    arms: 0,
                };
                let medieval = profile::Profile {
                    era: Era::Medieval,
                    ..paleo
                };
                let (p_verts, p_idx, p_finite, pw_verts, pw_finite) = figure::outfit_mesh_stats(paleo);
                let (m_verts, _, _, _, _) = figure::outfit_mesh_stats(medieval);
                assert!(p_verts > 0);
                assert!(p_idx > 0);
                assert!(p_finite);
                assert_ne!(
                    p_verts, m_verts,
                    "Paleolithic outfit {outfit_idx} (male={is_male}) should differ from Medieval"
                );
                assert!(pw_verts > 0);
                assert!(pw_finite);
            }
        }
    }

    #[test]
    fn shrinking_world_resets_transient_talk_and_prevents_folk_oob() {
        let mut world = World::new();
        let (r16, sim16, ctrl16, v16, f16) = roster::build_procedural_world(0xAAAA_1111, 16);
        r16.activate();
        world.insert_resource(r16);
        world.insert_resource(SimulationSession(sim16));
        world.insert_resource(ctrl16);
        world.insert_resource(v16);
        world.insert_resource(f16);
        world.insert_resource(figure::blood::Spilt::default());

        let (before, after) = talk::test_seed_and_reset_stale_chat(&mut world, 8, 9);
        assert_eq!(before, Some(9));
        assert_eq!(after, None);

        // Rebuild down to 8 residents and verify out-of-range errand queries never panic.
        let (r8, sim8, ctrl8, v8, f8) = roster::build_procedural_world(0xBBBB_2222, 8);
        assert_eq!(f8.minds_slice().len(), 8);
        assert!(!f8.along(8));
        r8.activate();
        world.insert_resource(r8);
        world.insert_resource(SimulationSession(sim8));
        world.insert_resource(ctrl8);
        world.insert_resource(v8);
        world.insert_resource(f8);
        talk::reset_transient(&mut world);

        assert!(!world.resource::<folk::Folk>().along(8));
        roster::Roster::classic().activate();
    }

    #[test]
    fn seed_map_preview_varies_across_seeds_and_marks_water_and_land() {
        let (img_a, stats_a) = render_seed_map(0x1234_ABCD_5678);
        let (img_b, stats_b) = render_seed_map(0xFEDC_BA98_4321);
        assert_eq!(img_a.len(), MAP_SIZE * MAP_SIZE * 4);
        assert_eq!(img_b.len(), MAP_SIZE * MAP_SIZE * 4);
        assert!(stats_a.center_h > terrain::WATER);
        assert!(stats_b.center_h > terrain::WATER);

        let diff_px = img_a
            .chunks_exact(4)
            .zip(img_b.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            diff_px > MAP_SIZE * MAP_SIZE / 4,
            "different seeds should yield distinctly different maps (diff_px={diff_px})"
        );
        let has_water = img_a
            .chunks_exact(4)
            .any(|p| p[2] > p[0].saturating_add(25) && p[2] > p[1]);
        let has_land = img_a
            .chunks_exact(4)
            .any(|p| p[1] > p[2].saturating_add(15) && p[1] > 60);
        assert!(has_water, "map preview should render water pixels");
        assert!(has_land, "map preview should render land pixels");
    }

    #[test]
    fn the_world_that_was_played_last_is_gone_on_with() {
        let mut app = crate::tests::direct_app();
        app.insert_resource(Creation {
            seed_text: "5150".into(),
            era: Era::Medieval,
            resident_count: 6,
            launch_requested: true,
            ..Creation::default()
        })
        .insert_resource(build::Village::default());
        let mut look = profile::neutral();
        look[profile::TIP_TILT] = 88;
        app.world_mut().resource_mut::<Creation>().adopt(&studio::Design {
            name: "Sari".into(),
            male: false,
            look,
            voice: None,
        });
        apply_new_world(app.world_mut());
        let w = app.world();
        let me = direct::actor(0);
        assert!(w.resource::<studio::Edits>().0[&me] == look);
        assert!(w.resource::<save::Slot>().dirty);
        let folk = w.resource::<folk::Folk>();
        let p = folk.society.get(folk.mind(0)).unwrap();
        assert_eq!((p.name.as_str(), p.sex), ("Sari", chronicles_mind::soul::Sex::Female));
        let other = |id| folk.society.get(id).is_some_and(|q| q.sex != p.sex);
        assert!(p.spouse.as_ref().is_none_or(other));
        // It is left, and the game begins again somewhere else.
        let left = save::encode(w).unwrap();
        let dir = std::path::PathBuf::from("target/test-resume");
        let _ = std::fs::remove_dir_all(&dir);
        let seed = w.resource::<roster::Roster>().world_seed;
        save::write_slot(&dir.join(format!("world-{seed}.json")), &left).unwrap();
        save::write_slot(&dir.join(format!("world-{seed}.before-reset.json")), b"x").unwrap();
        let found = save::newest(&dir).unwrap();
        assert_eq!((found.seed, found.name.as_str()), (seed, "Sari"));
        *app.world_mut().resource_mut::<Creation>() = Creation {
            seed_text: "77".into(),
            launch_requested: true,
            ..Creation::default()
        };
        apply_new_world(app.world_mut());
        assert!(save::encode(app.world()).unwrap() != left);
        *app.world_mut().resource_mut::<Creation>() = Creation {
            open: true,
            found: Some(found),
            resuming: true,
            launch_requested: true,
            ..Creation::default()
        };
        apply_new_world(app.world_mut());
        assert!(save::encode(app.world()).unwrap() == left);
        let c = app.world().resource::<Creation>();
        assert!(c.playing() && c.era == Era::Medieval);
        std::fs::remove_dir_all(&dir).unwrap();
        terrain::elsewhere(None);
        roster::Roster::classic().activate();
    }

    #[test]
    fn closing_the_screen_gives_the_world_back_and_keeps_a_new_look() {
        use chronicles_mind::soul::Sex;
        let seed = 0x77_1234;
        let (r, sim, ctrl, _, folk) = roster::build_procedural_world(seed, 6);
        r.activate();
        let me = r.entries[0].id.clone();
        let name = r.entries[0].name.clone();
        let mind = folk.mind(0).clone();
        let sex = folk.society.get(&mind).unwrap().sex;
        let male = sex == Sex::Male;
        let was = profile::neutral();
        let mut app = App::new();
        app.insert_resource(Creation {
            has_started: true,
            ..Creation::default()
        })
        .insert_resource(r)
        .insert_resource(folk)
        .insert_resource(SimulationSession(sim))
        .insert_resource(ctrl)
        .insert_resource(studio::Edits([(me.clone(), was)].into()))
        .init_resource::<studio::Wardrobe>()
        .init_resource::<save::Slot>()
        .add_systems(Update, sync_live_preview);
        // On this thread, or another test would find this roster on its own.
        app.edit_schedule(Update, |s| {
            s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
        });
        // The other sex and another age are tried, and the screen is closed.
        let mut look = was;
        look[profile::TIP_TILT] = 90;
        for (other, kept) in [(true, was), (false, look)] {
            let mut c = app.world_mut().resource_mut::<Creation>();
            c.before = Some(Before { look: Some(was), era: Era::Paleolithic, male, name: name.clone() });
            c.adopt(&studio::Design { name: "Rin".into(), male: male != other, look, voice: None });
            c.era = Era::Medieval;
            c.open = true;
            app.update();
            let w = app.world();
            assert_eq!(w.resource::<roster::Roster>().entries[0].name, "Rin");
            assert!(w.resource::<studio::Edits>().0[&me] == look);
            app.world_mut().resource_mut::<Creation>().open = false;
            app.update();
            let w = app.world();
            let r = w.resource::<roster::Roster>();
            assert_eq!((r.era, &r.entries[0].name), (Era::Paleolithic, &name));
            let folk = w.resource::<folk::Folk>();
            assert_eq!(folk.society.get(&mind).unwrap().sex, sex);
            assert!(w.resource::<studio::Edits>().0[&me] == kept);
            // Whatever was made is there the next time.
            assert!(w.resource::<studio::Wardrobe>().last().unwrap().look == look);
        }
        assert!(app.world().resource::<save::Slot>().dirty);
        roster::Roster::classic().activate();
    }

    #[test]
    fn f4_opens_a_new_world_but_digs_in_the_classic_village() {
        for procedural in [false, true] {
            let mut roster = roster::Roster::classic();
            roster.procedural = procedural;
            let mut app = App::new();
            app.add_event::<KeyboardInput>()
                .init_resource::<Creation>()
                .init_resource::<direct::Control>()
                .insert_resource(roster)
                .insert_resource(ButtonInput::<KeyCode>::default())
                .add_systems(Update, handle_input);
            app.world_mut().resource_mut::<Creation>().open = false;
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::F4);
            app.update();
            assert_eq!(app.world().resource::<Creation>().open, procedural);
        }
    }
}
