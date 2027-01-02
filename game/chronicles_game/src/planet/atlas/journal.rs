//! Cartography belongs to a particular traveller. The full atlas, city
//! catalogue, camera position and terrain streaming never grant knowledge.
pub(crate) mod caravan;
mod route;
pub(crate) mod trade;

use super::{chart, palette, pin_style, spot, zone_name};
use crate::{
    SimulationSession,
    biome::Zone,
    build, creation, direct, market, planet, roster, talk,
    terrain::{self, SIDE},
    viewpoint,
};
use bevy::prelude::*;
use chronicles_core::GroundPoint;
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// Keep one observation per half terrain tile. Re-entering a place costs
// a lookup, never another record. A teleport leaves the intervening area blank.
const STEP: i32 = SIDE / 2;
type Point = [i32; 2];

fn metres(p: GroundPoint) -> IVec2 {
    IVec2::new(planet::wrap(p.x.div_euclid(10)), p.z.div_euclid(10))
}

fn centre(p: IVec2) -> Point {
    let snap = |v: i32| (v + STEP / 2).div_euclid(STEP) * STEP;
    [planet::wrap(snap(p.x)), snap(p.y)]
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Notes {
    // Sorted by latitude, then longitude. None is a sighting at sea.
    // The observer keeps the regional biome, never a generated image.
    visited: BTreeMap<i32, BTreeMap<i32, Option<Zone>>>,
    // Who gave directions. Keep reports separate even after seeing a place.
    told: BTreeMap<CharacterId, BTreeSet<Point>>,
    // Purchased sheets stay with their owner, even after a change of player.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    bought: BTreeMap<CharacterId, trade::Sheet>,
}

impl Notes {
    fn seen(&self, [x, z]: Point) -> bool {
        self.visited.get(&z).is_some_and(|row| row.contains_key(&x))
    }

    fn record(&mut self, [x, z]: Point, zone: Option<Zone>) {
        self.visited.entry(z).or_default().insert(x, zone);
    }

    fn reports(&self) -> impl Iterator<Item = (&CharacterId, Point, Option<trade::Kind>)> {
        let directions = self
            .told
            .iter()
            .flat_map(|(source, places)| places.iter().map(move |&p| (source, p, None)));
        let sheets = self.bought.iter().flat_map(|(source, sheet)| {
            sheet.places.iter().flat_map(move |(&kind, places)| {
                places.iter().map(move |&p| (source, p, Some(kind)))
            })
        });
        sheets.chain(directions).filter(|(_, p, _)| !self.seen(*p))
    }

    fn routes(&self) -> impl Iterator<Item = (&CharacterId, Point)> {
        self.bought
            .iter()
            .flat_map(|(source, sheet)| sheet.towns.iter().map(move |&p| (source, p)))
    }

    fn count(&self) -> usize {
        self.visited.values().map(BTreeMap::len).sum()
    }
}

#[derive(Resource, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Journal {
    seed: u64,
    notes: BTreeMap<CharacterId, Notes>,
    // NPC surface travel is evidence for their own directions, never the player's fog.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    journeys: BTreeMap<CharacterId, BTreeSet<Point>>,
}

impl Journal {
    pub(crate) fn is_empty(&self) -> bool {
        self.notes.is_empty() && self.journeys.is_empty()
    }

    pub(crate) fn valid(&self, roster: &roster::Roster) -> bool {
        let resident = |id: &CharacterId| roster.entries.iter().any(|e| &e.id == id);
        let valid = |&[x, z]: &Point| {
            (-planet::WIDTH / 2..planet::WIDTH / 2).contains(&x)
                && z.unsigned_abs() <= (planet::POLE / 10) as u32
                && x % STEP == 0
                && z % STEP == 0
        };
        self.seed == roster.world_seed
            && self
                .journeys
                .iter()
                .all(|(id, stops)| resident(id) && stops.iter().all(valid))
            && self.notes.iter().all(|(id, n)| {
                resident(id)
                    && n.visited
                        .iter()
                        .all(|(&z, row)| !row.is_empty() && row.keys().all(|&x| valid(&[x, z])))
                    && n.bought.iter().all(|(source, sheet)| {
                        source != id && resident(source) && sheet.valid(self.seed, valid)
                    })
                    && n.told.iter().all(|(source, places)| {
                        source != id && resident(source) && places.iter().all(valid)
                    })
            })
    }

    fn enter(&mut self, seed: u64) {
        if self.seed != seed {
            self.notes.clear();
            self.journeys.clear();
            self.seed = seed;
        }
    }

    fn for_actor(&mut self, seed: u64, id: &CharacterId) -> &mut Notes {
        self.enter(seed);
        if !self.notes.contains_key(id) {
            self.notes.insert(id.clone(), Notes::default());
        }
        self.notes.get_mut(id).unwrap()
    }

    /// A resident can describe their own routes, even without a voice server.
    pub(crate) fn directions(
        &mut self,
        roster: &roster::Roster,
        [me, other]: [usize; 2],
    ) -> Option<bool> {
        if me == other {
            return None;
        }
        let listener = &roster.entries.get(me)?.id;
        let source = roster.entries.get(other)?;
        self.enter(roster.world_seed);
        let notes = self.notes.entry(listener.clone()).or_default();
        let places = notes.told.entry(source.id.clone()).or_default();
        let before = places.len();
        for p in [source.work_spot, source.hangout_spot]
            .iter()
            .chain(&source.routine_spots)
            .chain(&source.waypoints)
        {
            places.insert(centre(metres(*p)));
        }
        if let Some(stops) = self.journeys.get(&source.id) {
            places.extend(stops);
        }
        Some(places.len() != before)
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn observe(
    mut maps: ResMut<Journal>,
    mut last_tick: Local<Option<(u64, u64)>>,
    folk: Option<Res<crate::folk::Folk>>,
    creation: Res<creation::Creation>,
    session: Res<SimulationSession>,
    roster: Res<roster::Roster>,
    player: Res<market::Player>,
    control: Option<Res<direct::Control>>,
    ailing: Option<Res<talk::ailing::Ailing>>,
) {
    if creation.open || creation.sculpting() || control.is_none() {
        return;
    }
    let stamp = (roster.world_seed, session.0.tick());
    if *last_tick != Some(stamp) || maps.seed != roster.world_seed {
        // A background journey need not redraw the open player's chart.
        let log = maps.bypass_change_detection();
        log.enter(roster.world_seed);
        let world = session.0.world();
        for (i, npc) in roster.entries.iter().enumerate() {
            // The merchant keeps a compact road log instead of thousands
            // of grid samples. Asking for free directions cannot copy it.
            if i == player.index
                || ailing.as_ref().is_some_and(|a| a.lies(i))
                || folk.as_ref().is_some_and(|f| f.travelling(&npc.id))
            {
                continue;
            }
            let Some(at) = world.spatial_state(&npc.id) else {
                continue;
            };
            let key = centre(metres(at.position()));
            if log.journeys.get(&npc.id).is_some_and(|s| s.contains(&key))
                || !world
                    .character_life(&npc.id)
                    .is_ok_and(|life| life.is_alive())
            {
                continue;
            }
            if let Some(stops) = log.journeys.get_mut(&npc.id) {
                stops.insert(key);
            } else {
                log.journeys.insert(npc.id.clone(), BTreeSet::from([key]));
            }
        }
        *last_tick = Some(stamp);
    }
    if control.is_some_and(|c| c.cave.is_some()) || ailing.is_some_and(|a| a.lies(player.index)) {
        return;
    }
    let Some(person) = roster.entries.get(player.index) else {
        return;
    };
    let world = session.0.world();
    let Some(at) = world.spatial_state(&person.id) else {
        return;
    };
    let key = centre(metres(at.position()));
    if maps.seed == roster.world_seed && maps.notes.get(&person.id).is_some_and(|n| n.seen(key)) {
        return;
    }
    if world
        .character_life(&person.id)
        .is_ok_and(|life| life.is_alive())
    {
        let p = metres(at.position());
        let site = planet::site(p.x, p.y);
        let zone = (!site.ocean).then(|| site.climate.zone());
        maps.for_actor(roster.world_seed, &person.id)
            .record(key, zone);
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Scale {
    #[default]
    Local,
    Region,
    Route(Point),
    World,
}

impl Scale {
    fn next(self, notes: &Notes) -> Self {
        match self {
            Self::Local => Self::Region,
            Self::Region => notes
                .routes()
                .next()
                .map_or(Self::World, |(_, p)| Self::Route(p)),
            Self::Route(to) => {
                let mut routes = notes.routes();
                routes.find(|&(_, p)| p == to);
                routes.next().map_or(Self::World, |(_, p)| Self::Route(p))
            }
            Self::World => Self::Local,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Local => "SEKITAR   |   128 m",
            Self::Region => "WILAYAH   |   512 m",
            Self::Route(_) => "RUTE DAGANG   |   Dari permukiman asal",
            Self::World => "DUNIA   |   40.075 km",
        }
    }

    fn project(self, origin: IVec2, p: IVec2) -> (f32, f32) {
        if self == Self::World {
            return spot(terrain::land(), p);
        }
        if let Self::Route(to) = self {
            return route::project(to, p);
        }
        let width = if self == Self::Local { 128. } else { 512. };
        (
            0.5 + planet::wrap(p.x - origin.x) as f32 / width,
            0.5 + (p.y - origin.y) as f32 * 2. / width,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Known {
    Unknown,
    Report,
    Purchased,
    Seen(Option<Zone>),
}

// Stamp only recorded places. Hidden terrain cannot affect colours or labels.
fn coverage(notes: &Notes, scale: Scale, origin: IVec2, width: usize) -> Vec<Known> {
    let height = width / 2;
    let mut mask = vec![Known::Unknown; width * height];
    let radius = match scale {
        Scale::Local => SIDE * width as i32 / 128,
        Scale::Region => SIDE * width as i32 / 512,
        Scale::World | Scale::Route(_) => 0,
    };
    let mut stamp = |point: Point, kind: Known| {
        let radius = if matches!(kind, Known::Report | Known::Purchased) {
            0
        } else {
            radius
        };
        let (u, v) = scale.project(origin, IVec2::from_array(point));
        let x = (u * width as f32).floor() as i32;
        let z = (v * height as f32).floor() as i32;
        let z = if scale == Scale::World {
            z.min(height as i32 - 1)
        } else {
            z
        };
        for j in (z - radius).max(0)..=(z + radius).min(height as i32 - 1) {
            for i in (x - radius).max(0)..=(x + radius).min(width as i32 - 1) {
                if (i - x).pow(2) + (j - z).pow(2) <= radius * radius {
                    let cell = &mut mask[j as usize * width + i as usize];
                    if *cell != Known::Purchased {
                        *cell = kind;
                    }
                }
            }
        }
    };
    let reach = match scale {
        Scale::Local => 32 + SIDE,
        Scale::Region => 128 + SIDE,
        Scale::World | Scale::Route(_) => planet::POLE,
    };
    for (&z, row) in notes.visited.range(origin.y - reach..=origin.y + reach) {
        for (&x, &zone) in row {
            stamp([x, z], Known::Seen(zone));
        }
    }
    if !matches!(scale, Scale::Route(_)) {
        for (_, point, kind) in notes.reports() {
            stamp(
                point,
                if kind.is_some() {
                    Known::Purchased
                } else {
                    Known::Report
                },
            );
        }
    }
    if scale == Scale::World {
        for (_, town) in notes.routes() {
            if !notes.seen(centre(IVec2::from_array(town))) {
                stamp(town, Known::Purchased);
            }
        }
    }
    mask
}

fn land_colour(p: IVec2, zone: Zone) -> Vec3 {
    let region = terrain::land();
    let field = p.as_vec2();
    let home = planet::home(p.x, p.y);
    if home
        && (region.river_edge_dist(field.x, field.y) <= 0.
            || region.lake_distance(field.x, field.y) <= 0.
            || region.coast(field.x, field.y) < 0.)
    {
        return Vec3::new(43., 129., 161.);
    }
    let ground = palette(zone);
    if home {
        let h = region.height(field.x, field.y);
        let slope = region.height(field.x - 1., field.y - 1.) - h;
        ground.lerp(Vec3::new(197., 173., 117.), (1. - h).clamp(0., 1.) * 0.5)
            * (1. + slope.clamp(-0.35, 0.35))
    } else {
        ground
    }
}

fn marker_display((x, y): (f32, f32)) -> Display {
    if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) {
        Display::Flex
    } else {
        Display::None
    }
}

fn nearest_report(notes: &Notes, p: IVec2) -> Option<(&CharacterId, Vec2, Option<trade::Kind>)> {
    notes
        .reports()
        .map(|(source, [x, z], kind)| {
            (
                source,
                IVec2::new(planet::wrap(x - p.x), z - p.y).as_vec2(),
                kind,
            )
        })
        .min_by(|(_, a, _), (_, b, _)| a.length_squared().total_cmp(&b.length_squared()))
}

type Town = chronicles_build::town::Town;

// Rasterise the original town plan once when the map changes. Only ink
// underneath an observed location can reach the image.
fn streets(town: &Town, origin: IVec2, step: i32) -> Vec<Option<Vec3>> {
    use chronicles_build::town::Way;
    let mut plan = vec![None; 128 * 64];
    let corner = origin - IVec2::new(64, 32) * step;
    for (&(x, z), way) in &town.ways {
        let dx = (x - corner.x).div_euclid(step);
        let dz = (z - corner.y).div_euclid(step);
        if (0..128).contains(&dx) && (0..64).contains(&dz) {
            plan[(dz * 128 + dx) as usize] = Some(match way {
                Way::Square => Vec3::new(215., 190., 139.),
                Way::Main => Vec3::new(208., 174., 114.),
                Way::Lane => Vec3::new(181., 155., 105.),
                Way::Yard => Vec3::new(149., 140., 87.),
            });
        }
    }
    for house in &town.houses {
        let at = metres(house.origin) - corner;
        for &(x, z) in house.cells.keys() {
            let dx = (at.x + i32::from(x)).div_euclid(step);
            let dz = (at.y + i32::from(z)).div_euclid(step);
            if (0..128).contains(&dx) && (0..64).contains(&dz) {
                plan[(dz * 128 + dx) as usize] =
                    Some(if house.cells.contains_key(&(x.saturating_sub(1), z)) {
                        Vec3::new(137., 72., 42.)
                    } else {
                        Vec3::new(201., 118., 72.)
                    });
            }
        }
    }
    plan
}

fn render(notes: &Notes, scale: Scale, origin: IVec2, town: Option<&Town>) -> Image {
    let global = matches!(scale, Scale::World | Scale::Route(_));
    let width = if global { 1024 } else { 512 };
    let mask = coverage(notes, scale, origin, width);
    let step = if scale == Scale::Local { 1 } else { 4 };
    let mut local = town
        .filter(|t| !global && origin.abs().max_element() <= t.reach + 256)
        .map_or_else(
            || {
                if global {
                    Vec::new()
                } else {
                    vec![None; 128 * 64]
                }
            },
            |t| streets(t, origin, step),
        );
    let mut rgba = Vec::with_capacity(mask.len() * 4);
    let mut marks = Vec::new();
    for (index, kind) in mask.into_iter().enumerate() {
        let (i, j) = ((index % width) as i32, (index / width) as i32);
        let fog = || {
            let pitch = width as i32 / 8;
            let grid = if i % pitch == 0 || j % pitch == 0 {
                9.
            } else {
                0.
            };
            let fleck = (i.wrapping_mul(113).wrapping_add(j * 71) ^ (i * j)) & 7;
            Vec3::new(21., 39., 47.) + grid + fleck as f32 * 0.45
        };
        let colour = match kind {
            Known::Unknown => fog(),
            Known::Report | Known::Purchased => {
                marks.push((i, j, kind == Known::Purchased));
                fog()
            }
            Known::Seen(None) => Vec3::new(43., 129., 161.),
            Known::Seen(Some(zone)) if global => palette(zone),
            Known::Seen(Some(zone)) => {
                let cell = (j / 4 * 128 + i / 4) as usize;
                *local[cell].get_or_insert_with(|| {
                    let p = origin + IVec2::new(i / 4 - 64, j / 4 - 32) * step;
                    land_colour(IVec2::new(planet::wrap(p.x), p.y), zone)
                })
            }
        };
        rgba.extend([colour.x as u8, colour.y as u8, colour.z as u8, 255]);
    }
    if let Scale::Route(to) = scale {
        let recorded = notes
            .bought
            .values()
            .flat_map(|s| &s.tracks)
            .find(|p| metres(p.market).to_array() == to);
        route::ink(&mut rgba, width, to, recorded);
    }
    // Keep a report visible even if the edge of a nearby visit overlaps it.
    for (x, y, bought) in marks {
        for j in (y - 5).max(0)..=(y + 5).min(width as i32 / 2 - 1) {
            for i in (x - 5).max(0)..=(x + 5).min(width as i32 - 1) {
                let d = (x - i).abs() + (y - j).abs();
                if d <= 5 {
                    let k = (j as usize * width + i as usize) * 4;
                    rgba[k..k + 3].copy_from_slice(if d == 5 {
                        &[83, 48, 25]
                    } else if bought {
                        &[93, 234, 212]
                    } else {
                        &[255, 195, 76]
                    });
                }
            }
        }
    }
    chart(width, rgba)
}

#[derive(Component)]
pub(crate) struct Page;
#[derive(Component)]
pub(crate) struct Zoom;
#[derive(Component)]
pub(crate) struct Marker;
#[derive(Default)]
pub(crate) struct View {
    owner: Option<(u64, usize)>,
    origin: IVec2,
    scale: Scale,
    position: Option<IVec2>,
}

fn draw(
    commands: &mut Commands,
    image: Handle<Image>,
    scale: Scale,
    at: (f32, f32),
    label: String,
) {
    let mut pin = pin_style(13.);
    pin.display = marker_display(at);
    pin.left = Val::Percent(100. * at.0);
    pin.top = Val::Percent(100. * at.1);
    commands.spawn((
        Page, GlobalZIndex(1500),
        bevy::ui::FocusPolicy::Block,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.), height: Val::Percent(100.),
            align_items: AlignItems::Center, justify_content: JustifyContent::Center,
            flex_direction: FlexDirection::Column, row_gap: Val::Px(10.),
            ..default()
        },
        BackgroundColor(Color::srgb(0.025, 0.055, 0.075)),
    )).with_children(|panel| {
        panel.spawn((
            Text::new(format!("PETA PERJALANAN    /    {}", scale.title())),
            TextFont::from_font_size(18.), TextColor(Color::srgb(0.94, 0.84, 0.63)),
        ));
        panel.spawn((
            Zoom, Button, ImageNode::new(image),
            Node { width: Val::Vw(88.), max_width: Val::Vh(137.), aspect_ratio: Some(2.), ..default() },
        )).with_child((
            Marker, pin, BorderRadius::MAX, BorderColor(Color::WHITE),
            BackgroundColor(Color::srgb(0.93, 0.22, 0.09)),
        ));
        panel.spawn((super::Caption, Text::new(label), TextFont::from_font_size(15.)));
        panel.spawn((
            Text::new(if matches!(scale, Scale::Route(_)) {
                "Utara di atas    |    Emas = darat    |    Biru = lintasan air    |    Merah = Anda    |    Belah ketupat = tujuan"
            } else {
                "Utara di atas    |    Gelap = belum diketahui    |    Emas = petunjuk    |    Toska = peta yang dibeli    |    Merah = Anda"
            }),
            TextFont::from_font_size(14.), TextColor(Color::srgb(0.92, 0.78, 0.53)),
        ));
        panel.spawn((
            Text::new("Klik untuk ganti skala    |    Tanya warga \"Tunjukkan peta\" atau \"Beli peta\"    |    Tutup dengan M, / atau Esc"),
            TextFont::from_font_size(13.), TextColor(Color::srgb(0.71, 0.84, 0.86)),
        ));
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    mut commands: Commands,
    camera: Res<viewpoint::View>,
    mut view: Local<View>,
    mut images: ResMut<Assets<Image>>,
    maps: Res<Journal>,
    creation: Res<creation::Creation>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    roster: Res<roster::Roster>,
    village: Option<Res<build::Village>>,
    talk: Option<Res<talk::Talk>>,
    root: Query<Entity, With<Page>>,
    clicks: Query<&Interaction, (With<Zoom>, Changed<Interaction>)>,
    mut marker: Query<&mut Node, With<Marker>>,
) {
    static CAPTURE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let capture = *CAPTURE.get_or_init(|| {
        terrain::solo()
            && std::env::args().any(|s| s == "--atlas-004")
            && std::env::args().any(|s| s == "--capture-004")
    });
    let open = view.owner.is_some();
    let chart = camera.chart && camera.flight_eye().is_none();
    if !open && !chart && !capture {
        return;
    }
    let owner = (roster.world_seed, player.index);
    let close = creation.open
        || creation.sculpting()
        || talk.is_some_and(|t| t.session.is_some())
        || open && ((!chart && !capture) || view.owner != Some(owner));
    let here = roster.entries.get(player.index).and_then(|person| {
        let pos = session.0.world().spatial_state(&person.id)?.position();
        Some((metres(pos), maps.notes.get(&person.id)))
    });
    if close || here.is_none() {
        if let Ok(id) = root.single() {
            commands.entity(id).try_despawn();
        }
        *view = View::default();
        return;
    }
    let (p, known) = here.unwrap();
    let blank = Notes::default();
    let notes = known.filter(|_| maps.seed == owner.0).unwrap_or(&blank);
    // Loading an older save in place can revoke a page even with the same owner.
    if maps.is_changed()
        && let Scale::Route(to) = view.scale
        && !notes.routes().any(|(_, p)| p == to)
    {
        view.scale = Scale::Local;
    }
    let zoom = clicks.iter().any(|i| *i == Interaction::Pressed);
    if zoom {
        view.scale = view.scale.next(notes);
    }
    let origin = IVec2::from_array(centre(p));
    let (x, y) = view.scale.project(origin, p);
    if open && !zoom && !maps.is_changed() && (origin == view.origin || view.scale == Scale::World)
    {
        if view.position != Some(p)
            && let Ok(mut pin) = marker.single_mut()
        {
            pin.display = marker_display((x, y));
            pin.left = Val::Percent(100. * x);
            pin.top = Val::Percent(100. * y);
            view.position = Some(p);
        }
        return;
    }
    if let Ok(id) = root.single() {
        commands.entity(id).try_despawn();
    }
    let town = village.as_deref().and_then(|v| v.town.as_deref());
    let handle = images.add(render(notes, view.scale, origin, town));
    let place = if notes.seen(centre(p)) {
        let here = planet::site(p.x, p.y);
        if here.ocean {
            "Samudra"
        } else {
            zone_name(here.climate.zone())
        }
    } else {
        "Belum dipetakan"
    };
    let mut label = format!(
        "{}   |   {}   |   {} lokasi tercatat",
        roster.entries[player.index].name,
        place,
        notes.count(),
    );
    if let Scale::Route(to) = view.scale {
        label = route::caption(notes, &roster, to, p);
    } else if let Some((source, offset, kind)) = nearest_report(notes, p)
        && let Some(who) = roster.entries.iter().find(|e| &e.id == source)
    {
        use std::fmt::Write;
        let _ = write!(
            label,
            "   |   {} dari {}   ~{:.0} m ke {}",
            kind.map_or("Petunjuk", |k| k.label(chronicles_mind::lang::Lang::Id)),
            who.name,
            offset.length(),
            terrain::Geo::compass_id(offset)
        );
    } else if !notes.told.is_empty() || notes.bought.values().any(|s| !s.places.is_empty()) {
        label.push_str("   |   Semua petunjuk sudah dikunjungi");
    }
    if !matches!(view.scale, Scale::Route(_)) && notes.routes().next().is_some() {
        use std::fmt::Write;
        let _ = write!(label, "   |   {} rute dagang", notes.routes().count());
    }
    draw(&mut commands, handle, view.scale, (x, y), label);
    view.owner = Some(owner);
    view.origin = origin;
    view.position = Some(p);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{direct_app, frame};

    #[test]
    fn map_button_shortcuts_and_flight_keep_the_chart_with_the_player() {
        use crate::tests::{keys, where_is};
        use KeyCode::*;
        let mut app = direct_app();
        app.add_plugins(viewpoint::flight::DebugFlight)
            .init_resource::<Journal>()
            .init_resource::<Assets<Image>>()
            .insert_resource(creation::Creation::startup(
                false,
                terrain::land().0,
                chronicles_mind::era::Era::Medieval,
                4,
            ))
            .add_systems(Update, (observe, show).chain().after(planet::rebase));
        let open = |app: &mut App| {
            let world = app.world_mut();
            world
                .query_filtered::<Entity, With<Page>>()
                .single(world)
                .is_ok()
        };
        let actor = app.world().resource::<roster::Roster>().entries[0]
            .id
            .clone();
        let origin = where_is(&app, 0);
        keys(&mut app, &[KeyM], 16);
        assert!(open(&mut app));
        let world = app.world_mut();
        *world
            .query_filtered::<&mut Interaction, With<Zoom>>()
            .single_mut(world)
            .unwrap() = Interaction::Pressed;
        keys(&mut app, &[KeyD], 500);
        let world = app.world_mut();
        assert!(
            world
                .query::<&Text>()
                .iter(world)
                .any(|text| text.0.contains("WILAYAH"))
        );
        assert_eq!(where_is(&app, 0), origin);
        keys(&mut app, &[Slash], 16);
        assert!(!open(&mut app));
        app.world_mut()
            .spawn((crate::overlay::MapToggle, Interaction::Pressed));
        frame(&mut app, 16);
        assert!(open(&mut app));
        keys(&mut app, &[Escape], 16);
        assert!(!open(&mut app));
        keys(&mut app, &[ControlRight, F10], 16);
        keys(&mut app, &[KeyW, ShiftLeft], 100);
        let eye = app
            .world()
            .resource::<viewpoint::View>()
            .flight_eye()
            .unwrap();
        keys(&mut app, &[Slash], 16);
        assert!(!open(&mut app));
        assert!(app.world().resource::<viewpoint::View>().chart);
        keys(&mut app, &[Escape], 16);
        assert!(!open(&mut app));
        assert_eq!(
            app.world().resource::<viewpoint::View>().flight_eye(),
            Some(eye)
        );
        assert_eq!(app.world().resource::<Journal>().notes[&actor].count(), 1);
        assert_eq!(where_is(&app, 0), origin);
        keys(&mut app, &[ControlLeft, F10], 16);
        assert!(
            app.world()
                .resource::<viewpoint::View>()
                .flight_eye()
                .is_none()
        );
    }

    #[test]
    fn rumours_have_a_source_and_visits_take_precedence_without_revealing_the_route() {
        let mut r = roster::Roster::classic();
        r.entries[1].work_spot = GroundPoint { x: 480, z: 0 };
        let mut maps = Journal::default();
        assert_eq!(maps.directions(&r, [0, 1]), Some(true));
        assert_eq!(maps.directions(&r, [0, 1]), Some(false));
        assert_eq!(maps.directions(&r, [0, 0]), None);
        assert_eq!(maps.directions(&r, [0, 99]), None);
        assert_eq!(maps.notes.len(), 1);
        assert!(maps.valid(&r));
        let me = &r.entries[0].id;
        let mut notes = maps.notes.remove(me).unwrap();
        assert!(notes.told[&r.entries[1].id].contains(&[48, 0]));
        let row = 32 * 128 + 64;
        let seen = Known::Seen(Some(Zone::Taiga));
        notes.record([0, 0], Some(Zone::Taiga));
        // A known strip through the village may overlap a reported landmark.
        // Keep the gold pin until the traveller steps into that exact cell.
        notes.told.get_mut(&r.entries[1].id).unwrap().insert([8, 0]);
        let local = render(&notes, Scale::Local, IVec2::ZERO, None);
        let offset = (128 * 512 + 256 + 8 * 4) * 4;
        assert_eq!(&local.data.unwrap()[offset..offset + 3], &[255, 195, 76]);
        let before = coverage(&notes, Scale::Local, IVec2::ZERO, 128);
        assert_eq!(before[row + 8], Known::Report);
        assert_eq!(before[row], seen);
        assert_eq!(before[row + 48], Known::Report);
        notes.record([8, 0], Some(Zone::Taiga));
        notes.record([48, 0], Some(Zone::Taiga));
        let after = coverage(&notes, Scale::Local, IVec2::ZERO, 128);
        assert_eq!(after[row + 48], seen);
        assert_eq!(after[row + 8], seen);
        assert_eq!(after[row + 28], Known::Unknown);
        assert!(
            after.iter().filter(|&&v| v == seen).count()
                > before.iter().filter(|&&v| v == seen).count()
        );
        assert!(
            coverage(&notes, Scale::Local, IVec2::new(0, -512), 128)
                .iter()
                .all(|&k| k == Known::Unknown)
        );
    }

    #[test]
    fn switching_travellers_and_loading_an_older_save_cannot_leak_map_knowledge() {
        let mut app = direct_app();
        app.init_resource::<Journal>()
            .insert_resource(creation::Creation::startup(
                true,
                terrain::land().0,
                chronicles_mind::era::Era::Medieval,
                4,
            ))
            .add_systems(Update, observe);
        frame(&mut app, 16);
        assert!(app.world().resource::<Journal>().is_empty());
        let old = crate::save::encode(app.world()).unwrap();
        let roster = app.world().resource::<roster::Roster>().clone();
        let me = &roster.entries[0].id;
        let other = &roster.entries[1].id;
        let mut c = app.world_mut().resource_mut::<creation::Creation>();
        c.open = false;
        c.has_started = true;
        frame(&mut app, 16);
        let log = app.world().resource::<Journal>();
        let latest = centre(metres(
            app.world()
                .resource::<SimulationSession>()
                .0
                .world()
                .spatial_state(other)
                .unwrap()
                .position(),
        ));
        assert!(log.journeys[other].contains(&latest));
        assert!(!log.journeys.contains_key(me));
        assert!(log.notes[me].told.is_empty());
        app.world_mut()
            .resource_mut::<Journal>()
            .directions(&roster, [0, 1]);
        let data = crate::save::encode(app.world()).unwrap();
        app.world_mut().resource_mut::<market::Player>().index = 1;
        frame(&mut app, 16);
        let maps = app.world().resource::<Journal>();
        assert_eq!(maps.notes[me].count(), 1);
        assert_eq!(maps.notes[other].count(), 1);
        assert!(maps.notes[other].told.is_empty());
        crate::save::restore(app.world_mut(), &data).unwrap();
        let saved = app.world().resource::<Journal>();
        assert_eq!(saved.notes.len(), 1);
        assert!(saved.notes[me].told[other].contains(&latest));
        assert!(saved.journeys[other].contains(&latest));
        assert_eq!(saved.notes[me].count(), 1);
        crate::save::restore(app.world_mut(), &old).unwrap();
        assert!(app.world().resource::<Journal>().is_empty());
    }

    #[test]
    fn invalid_observers_and_impossible_sites_are_rejected() {
        let r = roster::Roster::classic();
        let mut journal = Journal::default();
        let me = &r.entries[0].id;
        journal
            .for_actor(r.world_seed, me)
            .record([planet::WIDTH, 0], None);
        assert!(!journal.valid(&r));
        journal.for_actor(r.world_seed + 1, me).record([0, 0], None);
        assert!(!journal.valid(&r));
        journal
            .for_actor(r.world_seed, &CharacterId::from("absent"))
            .record([0, 0], None);
        assert!(!journal.valid(&r));
    }

    #[test]
    fn bought_marks_remain_identifiable_until_the_observer_visits_in_person() {
        let mut notes = Notes::default();
        let source = CharacterId::from("local guide");
        notes
            .bought
            .entry(source.clone())
            .or_default()
            .places
            .insert(trade::Kind::River, BTreeSet::from([[40, 0]]));
        notes.told.insert(source.clone(), BTreeSet::from([[40, 0]]));
        let cell = 32 * 128 + 64 + 40;
        let view = |notes: &Notes| coverage(notes, Scale::Local, IVec2::ZERO, 128);
        assert_eq!(view(&notes)[cell], Known::Purchased);
        assert_eq!(
            nearest_report(&notes, IVec2::ZERO),
            Some((&source, Vec2::new(40., 0.), Some(trade::Kind::River)))
        );
        notes.record([40, 0], Some(Zone::Plains));
        assert_eq!(view(&notes)[cell], Known::Seen(Some(Zone::Plains)));
        assert!(nearest_report(&notes, IVec2::ZERO).is_none());
    }

    #[test]
    fn chart_wraps_and_the_world_scale_only_draws_known_pixels() {
        let mut notes = Notes::default();
        notes.record([-planet::WIDTH / 2, 0], None);
        let west = IVec2::new(planet::WIDTH / 2 - STEP, 0);
        let area = coverage(&notes, Scale::Local, west, 128);
        assert_eq!(area[32 * 128 + 64 + STEP as usize], Known::Seen(None));
        let globe = coverage(&notes, Scale::World, west, 1024);
        assert_eq!(globe.iter().filter(|&&k| k != Known::Unknown).count(), 1);
        assert_eq!(
            centre(IVec2::new(planet::WIDTH / 2 - 1, 0)),
            [-planet::WIDTH / 2, 0]
        );
    }
}
