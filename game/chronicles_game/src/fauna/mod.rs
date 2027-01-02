//! Habitat-aware fauna with cached indexed geometry, shared PBR maps,
//! articulated pivots and a persistent, simulation-owned casualty ledger.

use super::*;
use bevy::render::{mesh::MeshTag, view::RenderLayers};
use std::collections::BTreeMap;
use std::f32::consts::TAU;

mod coat;
mod encounters;
pub(crate) mod gallery;
pub mod mesh;
mod motion;
mod pose;
use chronicles_ids::AnimalId;
use chronicles_sim::company::{Domestic, Pasture};
pub use chronicles_sim::wildlife::Species;
use mesh::Appearance;
use motion::PANT_DURATION;
use soundscape::fauna_audio::Vocal;
use std::time::Duration;

const PET_DURATION: f32 = 3.65;
const PET_RANGE_BASE: f32 = 2.2;
const PET_RANGE_CALM: f32 = 2.65;

pub struct FaunaPlugin;

impl Plugin for FaunaPlugin {
    fn build(&self, app: &mut App) {
        pose::install(app);
        app.init_resource::<Flock>().init_resource::<Petting>();

        app.add_systems(Startup, spawn_prompt).add_systems(
            Update,
            (sync_world_seed, encounters::interact, animate_and_ai)
                .chain()
                .after(viewpoint::sync)
                .after(direct::follow)
                .after(figure::animate),
        );
    }
}

/// Active player petting interaction read by `talk::stage::play` so the
/// character crouches/leans to stroke the animal smoothly.
#[derive(Resource, Default, Clone, Debug)]
pub(crate) struct Petting {
    pub target_pos: Vec3,
    pub animal: Option<Entity>,
    pub age: f32,
    pub turn: u32,
    pub active: bool,
}

#[derive(Component)]
struct PetPrompt;

/// Deterministic lightweight PRNG per animal / world spawn.
#[derive(Clone, Copy, Debug)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next_u64(&mut self) -> u64 {
        let mut z = self.0;
        self.0 = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / 16_777_216.0
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Idle,
    Walk,
    Graze,
    Flee,
}

#[derive(Clone, Copy)]
struct Yard {
    building: u64,
    center: Vec2,
    adult_scale: f32,
    stock: Domestic,
    ready: Option<u64>,
}

impl Yard {
    fn size(self, sim: &SimulationEngine) -> f32 {
        if self.stock.adult() { return self.adult_scale; }
        // Interpolate only the current paid day, including after a reload.
        let fraction = self.ready.map_or(0., |end| {
            1. - (end.saturating_sub(sim.tick()) as f32 / sim.ticks_per_day() as f32).min(1.)
        });
        let growth = (f32::from(self.stock.age) + fraction) / f32::from(self.stock.maturity);
        let start = if self.stock.species == Species::Chicken { 0.33 } else { 0.5 };
        self.adult_scale * (start + (1. - start) * growth)
    }

    fn inside(self, pos: Vec2) -> bool {
        let d = (pos - self.center).abs();
        d.max_element() <= Pasture::HALF as f32 * 0.1 - 0.6 && (d.x > 0.9 || d.y > 0.55)
    }
}

#[derive(Component)]
pub(crate) struct Animal {
    yard: Option<Yard>,
    id: AnimalId,
    pub species: Species,
    jaw: Option<Entity>,
    pant: f32,
    pants_next: bool,
    air: f32,
    ash: f32,
    burn: f32,
    evade: Option<Vec2>,
    chase: Option<Vec2>,
    threat: Option<Vec2>,
    feeding: Option<AnimalId>,
    blood: Entity,
    settled: Option<f32>,
    pub variant: u8,
    home: Vec2,
    wild_goat: bool,
    roam_radius: f32,
    pos: Vec2,
    target: Vec2,
    yaw: f32,
    pitch: f32,
    state: State,
    timer: f32,
    phase: f32,
    vocal: Vocal,
    voice_timer: f32,
    voice_rng: Rng,
    affection: f32,
    pet_hold: f32,
    rng: Rng,
    lod: u8,
    body: Entity,
    gait: pose::Gait,
    flow: pose::CoatMotion,
    display: pose::Display,
    head: Entity,
    tail: Entity,
    legs: Vec<Entity>,
    wings: Option<[Entity; 2]>,
    rig: mesh::RigLayout,
    scale: f32,
}

#[derive(Resource, Default)]
pub(crate) struct Flock {
    spawned: bool,
    dirty: bool,
    pastures: (usize, u64),
    present_stock: Vec<AnimalId>,
    world_seed: u64,
    region: IVec2,
    zone: Option<biome::Zone>,
    material: Handle<pose::Coat>,
    blood: Handle<Mesh>,
    stain: Handle<StandardMaterial>,
    cache: BTreeMap<(Species, u8), SharedMeshes>,
}

impl Flock {
    pub(crate) fn mark_dirty(&mut self) {
        self.dirty = true;
    }
}

struct SharedMeshes {
    body: Handle<Mesh>,
    head: Handle<Mesh>,
    jaw: Option<Handle<Mesh>>,
    legs: [Handle<Mesh>; 2],
    tail: Handle<Mesh>,
    wings: Option<[Handle<Mesh>; 2]>,
    rig: mesh::RigLayout,
}

/// Spawn plan: `(species, min_r, max_r, count, roam_r, base_scale)`.
const HABITATS: [(Species, f32, f32, usize, f32, f32); Species::ALL.len()] = [
    (Species::Chicken, 5.5, 20.0, 4, 8.5, 1.05),
    (Species::Dog, 7.0, 26.0, 3, 14.0, 1.05),
    (Species::Cat, 5.5, 20.0, 2, 8.5, 1.0),
    (Species::Goat, 14.0, 36.0, 3, 15.0, 1.05),
    (Species::Boar, 25.0, 52.0, 3, 18.0, 1.08),
    (Species::Deer, 20.0, 48.0, 4, 20.0, 1.05),
    (Species::Bird, 7.0, 36.0, 5, 15.0, 1.0),
    (Species::Banteng, 25.0, 52.0, 2, 18.0, 1.0),
    (Species::Bear, 42.0, 70.0, 1, 22.0, 1.0),
    (Species::Tiger, 42.0, 70.0, 1, 22.0, 1.06),
    (Species::Lion, 42.0, 70.0, 1, 22.0, 1.12),
];

fn habitat(species: Species, zone: biome::Zone, village: bool) -> bool {
    use biome::Zone::*;
    if zone.bare() || (species.domestic() && !village) {
        return false;
    }
    match species {
        Species::Banteng => matches!(zone, Tropical | Savanna | Rainforest),
        Species::Bear => matches!(zone, Taiga | Temperate | WestEurope),
        Species::Lion => matches!(zone, Savanna | Grassland),
        Species::Tiger => matches!(zone, Tropical | Rainforest | Wetland | Taiga),
        Species::Boar => !matches!(zone, Alpine | Tundra),
        Species::Deer => !matches!(zone, Alpine),
        Species::Bird => zone != Tundra,
        Species::Goat => !matches!(zone, Rainforest | Wetland | Tundra),
        _ => !matches!(zone, Tundra | Alpine),
    }
}

fn local_zone(c: &direct::Control, p: Vec2) -> biome::Zone {
    if let Some(zone) = c.zone() {
        return zone;
    }
    let g = p.floor().as_ivec2();
    if planet::home(g.x, g.y) {
        c.water.ecology.zone(None, p.x, p.y)
    } else {
        c.surface(g).site.zone()
    }
}

fn upland_range(species: Species, h: highlands::Patch) -> bool {
    use Species::*;
    match species {
        Bird => true,
        Goat => h.grass > 0.12 && h.forest < 0.48 && h.rock < 0.81,
        Deer => h.grass > 0.26,
        Bear => h.forest > 0.23,
        Boar | Banteng | Tiger => h.forest > 0.42,
        Lion => false,
        Chicken | Dog | Cat => true,
    }
}

fn suitable(c: &direct::Control, p: Vec2, species: Species, village: bool) -> bool {
    let wild_goat = species == Species::Goat && !village;
    if !habitat(species, local_zone(c, p), village || wild_goat) {
        return false;
    }
    let g = p.floor().as_ivec2();
    if planet::home(g.x, g.y) || c.zone().is_some() {
        return !wild_goat;
    }
    let site = c.surface(g).site;
    if site.summit.lava > 0.1 || site.summit.ash > 0.34 {
        return false;
    }
    if site.summit.ice > 0.15 || site.summit.basalt > 0.7 {
        return species == Species::Bird;
    }
    if site.bed <= highlands::FOOT {
        return !wild_goat;
    }
    let h = highlands::habitat(c, g, site);
    if h.weight < 0.5 {
        return !wild_goat;
    }
    upland_range(species, h)
}

const REGION: f32 = 6. * terrain::SIDE as f32;
fn player_position(session: &SimulationSession, player: &market::Player) -> Option<GroundPoint> {
    roster::with_active(|roster| {
        let id = &roster.entries.get(player.index)?.id;
        session.0.world().spatial_state(id).map(|s| s.position())
    })
}
fn region(session: &SimulationSession, player: &market::Player) -> IVec2 {
    player_position(session, player).map_or(IVec2::ZERO, |p| {
        (Vec2::new(scene_units(p.x), scene_units(p.z)) / REGION)
            .round()
            .as_ivec2()
    })
}

/// Pure-terrain ground height matching the exact rendered terrain mesh:
/// near detail chunks use exact 1 m triangle bed height (`control.floor`), while
/// far-LOD chunks (`STEP = 4`) use the exact `4 m` coarse triangle interpolation
/// from `landscape.rs::build_far`. Never includes `building_floors` or ocean surface.
pub(crate) fn fauna_ground_y(
    control: &direct::Control,
    chunks: Option<&landscape::Chunks>,
    focus_chunk: (i32, i32),
    world_x: f32,
    world_z: f32,
) -> f32 {
    let lx = world_x - control.origin.x as f32;
    let lz = world_z - control.origin.y as f32;
    let key = terrain::chunk(lx, lz);
    let is_far = chunks.and_then(|ch| ch.is_far(key)).unwrap_or_else(|| {
        (key.0 - focus_chunk.0)
            .abs()
            .max((key.1 - focus_chunk.1).abs())
            > 2
    });
    if !is_far {
        return control.floor(lx, lz, false);
    }
    let i = (lx.floor() as i32).div_euclid(4) * 4;
    let j = (lz.floor() as i32).div_euclid(4) * 4;
    let u = (lx - i as f32) * 0.25;
    let v = (lz - j as f32) * 0.25;
    let h00 = control.vertex(i, j);
    let h10 = control.vertex(i + 4, j);
    let h01 = control.vertex(i, j + 4);
    let h11 = control.vertex(i + 4, j + 4);
    if u + v <= 1.0 {
        h00 * (1.0 - u - v) + h10 * u + h01 * v
    } else {
        h11 * (u + v - 1.0) + h10 * (1.0 - v) + h01 * (1.0 - u)
    }
}

fn point_clear(control: &direct::Control, p: Vec2) -> bool {
    let dm = GroundPoint {
        x: (p.x * 10.0).round() as i32,
        z: (p.y * 10.0).round() as i32,
    };
    if !planet::home(dm.x.div_euclid(10), dm.z.div_euclid(10)) {
        let g = p.floor().as_ivec2();
        let sample = control.surface(g);
        return !sample.site.ocean
            && !control.roofs.covers(dm)
            && !sample.channel
            && !sample.flood
            && sample.site.water <= 0.
            && !cave::at(g).is_some_and(|v| v.mouth_clear(dm))
            && (control.surface(g + IVec2::X).site.bed - sample.site.bed).abs() < 0.72
            && (control.surface(g + IVec2::Y).site.bed - sample.site.bed).abs() < 0.72;
    }
    if p.length() < 4.5 {
        return false;
    }
    let ix = p.x.floor() as i32;
    let iz = p.y.floor() as i32;
    if control.water.blocked(ix, iz)
        || control.water.blocked(ix + 1, iz)
        || control.water.blocked(ix, iz + 1)
        || control.water.blocked(ix + 1, iz + 1)
    {
        return false;
    }
    if terrain::land().ocean(p.x, p.y) <= 2.5 {
        return false;
    }
    let h = control.earth.height(p.x, p.y);
    if h <= terrain::WATER + 0.12 {
        return false;
    }
    let slope_x =
        (control.earth.height(p.x + 0.8, p.y) - control.earth.height(p.x - 0.8, p.y)).abs();
    let slope_z =
        (control.earth.height(p.x, p.y + 0.8) - control.earth.height(p.x, p.y - 0.8)).abs();
    if slope_x > 0.72 || slope_z > 0.72 {
        return false;
    }
    if control.building_obstacles.iter().any(|r| {
        dm.x >= r.min.x - 4 && dm.x <= r.max.x + 4 && dm.z >= r.min.z - 4 && dm.z <= r.max.z + 4
    }) {
        return false;
    }
    if control
        .building_floors
        .iter()
        .any(|([min_x, min_z, max_x, max_z], _)| {
            p.x >= min_x - 1.2 && p.x <= max_x + 1.2 && p.y >= min_z - 1.2 && p.y <= max_z + 1.2
        })
    {
        return false;
    }
    if !control.area.open(dm) {
        return false;
    }
    true
}

fn find_spawn(
    rng: &mut Rng,
    control: &direct::Control,
    min_r: f32,
    max_r: f32,
    species: Species,
    center: Vec2,
) -> Option<Vec2> {
    let village = center == Vec2::ZERO && !terrain::solo();
    if (species.domestic() && !village && species != Species::Goat)
        || control
            .zone()
            .is_some_and(|z| !habitat(species, z, village))
    {
        return None;
    }
    for _ in 0..48 {
        let ang = rng.range(0.0, TAU);
        let rad = rng.range(min_r, max_r);
        let cand = center + Vec2::new(ang.cos() * rad, ang.sin() * rad);
        if suitable(control, cand, species, village) && point_clear(control, cand) {
            return Some(cand);
        }
    }
    None
}

fn initial_call_delay(species: Species, rng: &mut Rng) -> f32 {
    match species {
        Species::Chicken | Species::Bird => rng.range(4.0, 14.0),
        Species::Dog | Species::Cat => rng.range(7.0, 18.0),
        Species::Goat => rng.range(9.0, 22.0),
        Species::Boar => rng.range(10.0, 24.0),
        Species::Deer | Species::Banteng => rng.range(12.0, 28.0),
        Species::Tiger | Species::Lion | Species::Bear => rng.range(14.0, 32.0),
    }
}

fn spawn_prompt(mut commands: Commands) {
    commands
        .spawn((
            PetPrompt,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                column_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            },
            BorderRadius::all(Val::Px(7.0)),
            skin::Tone::Cap,
            Visibility::Hidden,
            GlobalZIndex(25),
        ))
        .with_children(|cap| {
            cap.spawn((
                skin::Drawn(skin::Sign::Hand, skin::Ink::Main),
                Node {
                    width: Val::Px(28.0),
                    height: Val::Px(28.0),
                    ..default()
                },
            ));
            cap.spawn((
                Text::new("F"),
                TextFont {
                    font_size: 16.0,
                    ..default()
                },
                skin::Ink::Main,
            ));
        });
}

#[allow(clippy::too_many_arguments)]
fn spawn_flock(
    commands: &mut Commands,
    control: &direct::Control,
    flock: &mut Flock,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    coats: &mut Assets<pose::Coat>,
    images: &mut Assets<Image>,
    session: &SimulationSession,
    region: IVec2,
    adding: bool,
) {
    flock.spawned = true;
    flock.pastures = (session.0.pastures().len(), session.0.herd_revision());
    flock.dirty = false;
    flock.world_seed = terrain::land().0;
    flock.region = region;
    flock.zone = control.zone();
    if flock.material == Handle::default() {
        flock.material = coats.add(pose::material(images));
        flock.blood = meshes.add(figure::blood::splash(flock.world_seed));
        flock.stain = materials.add(StandardMaterial {
            perceptual_roughness: 0.34,
            cull_mode: None,
            ..default()
        });
    }
    let shared_mat = flock.material.clone();
    let center = region.as_vec2() * REGION;
    let mut present = [false; Species::ALL.len() + 1];
    for (species, min_r, max_r, count, roam_r, base_scale) in HABITATS {
        let supported = !matches!(species, Species::Tiger | Species::Lion)
            || Species::ALL
                .iter()
                .any(|&prey| present[prey as usize] && species.hunts(prey));
        if adding && !matches!(species, Species::Chicken | Species::Goat) {
            continue;
        }
        let count = if adding { 0 } else { count };
        let local = (0..count).map(|idx| (idx, species.slot(region.to_array(), idx as u8), None));
        // Stream village herds with the same rigs, voices, predators and
        // casualty records as the wild flock. Keep the usual spawn slots.
        let domestic = session.0.pastures()
            .take(if matches!(species, Species::Chicken | Species::Goat) { usize::MAX } else { 0 })
            .filter_map(|(building, pen)| {
                let pos = Vec2::new(scene_units(pen.at.x), scene_units(pen.at.z));
                ((pos - center).abs().max_element() <= REGION).then_some((building, pen, pos))
            })
            .flat_map(|(building, pen, center)| {
                pen.residents(building).filter(move |a| a.species == species).map(move |stock| {
                    (stock.stall, stock.id, Some(Yard {
                        building, center, adult_scale: 1., stock, ready: pen.ready,
                    }))
                })
            });
        for (idx, id, mut pen) in local.chain(domestic) {
            if adding && flock.present_stock.binary_search(&id).is_ok() { continue; }
            let casualty = session.0.casualty(id);
            let mut rng = Rng::new(flock.world_seed ^ id.0 ^ 0xFA0A_2026);
            let variant = (idx as u8
                + ((flock.world_seed ^ (id.0 >> 16)) as u8 % species.variant_count()))
                % species.variant_count();
            let wild_goat = pen.is_none() && species == Species::Goat && (region != IVec2::ZERO || terrain::solo());
            let variant = match (pen.is_some(), species) {
                (true, Species::Chicken) if pen.is_some_and(|p| p.stock.male) => 0,
                (true, Species::Chicken) => 1 + variant % 2,
                (true, Species::Goat) if pen.is_some_and(|p| p.stock.male) => 2,
                (true, Species::Goat) => 0,
                _ if wild_goat => 1,
                _ => variant,
            };
            let yaw = casualty.map_or(rng.range(0., TAU), |c| f32::from(c.heading_mrad) * 0.001);
            let mut scale = base_scale * rng.range(0.92, 1.10);
            if let Some(yard) = &mut pen {
                yard.adult_scale = scale;
                scale = yard.size(&session.0);
            }
            let pos = if let Some(c) = casualty {
                Vec2::new(scene_units(c.at.x), scene_units(c.at.z))
            } else if let Some(yard) = pen {
                let side = if idx % 2 == 0 { 1. } else { -1. };
                yard.center + Vec2::new(1.25 * side, (idx / 2) as f32 * 1.3 - 1.3)
            } else if supported
                && let Some(pos) = find_spawn(&mut rng, control, min_r, max_r, species, center)
            {
                present[species as usize] = true;
                pos
            } else {
                continue;
            };
            let bundle = flock.cache.entry((species, variant)).or_insert_with(|| {
                let raw = mesh::build_species(species, variant);
                SharedMeshes {
                    body: meshes.add(raw.body),
                    head: meshes.add(raw.head),
                    jaw: raw.jaw.map(|jaw| meshes.add(jaw)),
                    legs: raw.legs.map(|m| meshes.add(m)),
                    tail: meshes.add(raw.tail),
                    wings: raw.wings.map(|[l, r]| [meshes.add(l), meshes.add(r)]),
                    rig: raw.rig,
                }
            });
            let lx = pos.x - control.origin.x as f32;
            let lz = pos.y - control.origin.y as f32;
            let y = fauna_ground_y(control, None, (0, 0), pos.x, pos.y) - 0.015;

            let cast_shadows = bundle.rig.shadow_always;
            let rig = bundle.rig.clone();

            let mut blood = Entity::PLACEHOLDER;
            let mut jaw = None;
            let mut body_ent = Entity::PLACEHOLDER;
            let mut head_ent = Entity::PLACEHOLDER;
            let mut tail_ent = Entity::PLACEHOLDER;
            let mut leg_ents = Vec::with_capacity(rig.leg_pivots.len());
            let mut wing_ents = None;

            let mut root_ec = commands.spawn((
                Transform::from_xyz(lx, y, lz)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::splat(scale)),
                Visibility::Visible,
                Name::new(format!("Fauna {}", species.label_id())),
            ));
            root_ec.with_children(|p| {
                let mut body_ec = p.spawn((
                    RenderLayers::layer(0),
                    Mesh3d(bundle.body.clone()),
                    MeshMaterial3d(shared_mat.clone()),
                    MeshTag::default(),
                ));
                if !cast_shadows {
                    body_ec.insert(bevy::pbr::NotShadowCaster);
                }
                body_ent = body_ec.id();
                let mut h_ec = p.spawn((
                    RenderLayers::layer(0),
                    Mesh3d(bundle.head.clone()),
                    MeshMaterial3d(shared_mat.clone()),
                    MeshTag::default(),
                    Transform::from_translation(rig.head_pivot),
                ));
                if !cast_shadows {
                    h_ec.insert(bevy::pbr::NotShadowCaster);
                }
                head_ent = h_ec.id();
                if let Some(m) = &bundle.jaw {
                    h_ec.with_children(|head| {
                        jaw = Some(
                            head.spawn((
                                Mesh3d(m.clone()),
                                MeshMaterial3d(shared_mat.clone()),
                                MeshTag::default(),
                                Transform::from_xyz(0., 0.095, 0.20),
                                bevy::pbr::NotShadowCaster,
                            ))
                            .id(),
                        );
                    });
                }
                blood = p
                    .spawn((
                        Mesh3d(flock.blood.clone()),
                        MeshMaterial3d(flock.stain.clone()),
                        Visibility::Hidden,
                        bevy::pbr::NotShadowCaster,
                        Stain,
                    ))
                    .id();

                let mut t_ec = p.spawn((
                    RenderLayers::layer(0),
                    Mesh3d(bundle.tail.clone()),
                    MeshMaterial3d(shared_mat.clone()),
                    MeshTag::default(),
                    Transform::from_translation(rig.tail_pivot),
                ));
                if !cast_shadows {
                    t_ec.insert(bevy::pbr::NotShadowCaster);
                }
                tail_ent = t_ec.id();

                for (i, slot) in rig.leg_slots().enumerate() {
                    let leg_mesh = &bundle.legs[slot];
                    let mut l_ec = p.spawn((
                        RenderLayers::layer(0),
                        Mesh3d(leg_mesh.clone()),
                        MeshMaterial3d(shared_mat.clone()),
                        MeshTag::default(),
                        Transform::from_translation(rig.leg_pivots[i]),
                    ));
                    if !cast_shadows {
                        l_ec.insert(bevy::pbr::NotShadowCaster);
                    }
                    leg_ents.push(l_ec.id());
                }

                if let (Some([wl, wr]), Some([pl, pr])) = (&bundle.wings, rig.wing_pivots) {
                    let el = p
                        .spawn((
                            RenderLayers::layer(0),
                            Mesh3d(wl.clone()),
                            MeshMaterial3d(shared_mat.clone()),
                            MeshTag::default(),
                            Transform::from_translation(pl),
                            bevy::pbr::NotShadowCaster,
                        ))
                        .id();
                    let er = p
                        .spawn((
                            RenderLayers::layer(0),
                            Mesh3d(wr.clone()),
                            MeshMaterial3d(shared_mat.clone()),
                            MeshTag::default(),
                            Transform::from_translation(pr),
                            bevy::pbr::NotShadowCaster,
                        ))
                        .id();
                    wing_ents = Some([el, er]);
                }
            });

            let seed = rng.next_u64();
            let mut a_rng = Rng::new(seed);
            let voice_timer = initial_call_delay(species, &mut a_rng);
            root_ec.insert(Animal {
                yard: pen,
                id,
                species,
                variant,
                jaw,
                blood,
                settled: None,
                pant: 0.,
                pants_next: a_rng.unit() < 0.5,
                air: 0.,
                ash: 0.,
                burn: session.0.fauna_burn(id),
                evade: None,
                chase: None,
                threat: None,
                feeding: None,
                home: pen.map_or(pos, |yard| yard.center),
                wild_goat,
                roam_radius: if pen.is_some() { Pasture::HALF as f32 * 0.1 - 0.6 } else { roam_r },
                pos,
                target: pos,
                yaw,
                pitch: 0.0,
                state: State::Idle,
                timer: a_rng.range(1.0, 4.5),
                phase: a_rng.range(0.0, TAU),
                vocal: Vocal::default(),
                voice_timer,
                voice_rng: Rng::new(seed ^ 0xCA11),
                affection: match species {
                    Species::Dog | Species::Cat => 0.45,
                    Species::Chicken | Species::Goat => 0.15,
                    _ => 0.0,
                },
                pet_hold: 0.0,
                rng: a_rng,
                lod: 0,
                body: body_ent,
                gait: default(),
                flow: default(),
                display: default(),
                head: head_ent,
                tail: tail_ent,
                legs: leg_ents,
                wings: wing_ents,
                rig,
                scale,
            });
        }
    }
}

#[derive(Component)]
struct Stain;

#[derive(bevy::ecs::system::SystemParam)]
struct FlockAssets<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    coats: ResMut<'w, Assets<pose::Coat>>,
    images: ResMut<'w, Assets<Image>>,
}

#[allow(clippy::too_many_arguments)]
fn sync_world_seed(
    mut commands: Commands,
    control: Option<Res<direct::Control>>,
    mut flock: ResMut<Flock>,
    mut petting: ResMut<Petting>,
    mut art: FlockAssets,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    mut existing: Query<(Entity, &mut Animal)>,
) {
    let Some(control) = control.as_deref() else {
        return;
    };
    if talk::films() || control.rushing() {
        return;
    }
    let cell = region(&session, &player);
    let resident = flock.spawned && !flock.dirty
        && flock.world_seed == terrain::land().0
        && flock.region == cell
        && flock.zone == control.zone();
    if resident && flock.pastures == (session.0.pastures().len(), session.0.herd_revision()) {
        return;
    }
    flock.present_stock.clear();
    if resident {
        // Refresh only the existing animal's age. Preserve its gait, pose,
        // voice and petting target across births and feeding visits.
        for (entity, mut animal) in &mut existing {
            let Some(mut yard) = animal.yard else { continue; };
            let stock = session.0.pasture(yard.building).and_then(|pen| {
                yard.ready = pen.ready;
                yard.center = Vec2::new(scene_units(pen.at.x), scene_units(pen.at.z));
                pen.residents(yard.building).find(|s| s.id == animal.id)
            });
            if let Some(stock) = stock {
                yard.stock = stock;
                if animal.home != yard.center && session.0.casualty(stock.id).is_none() {
                    let shift = yard.center - animal.home;
                    animal.pos += shift;
                    animal.target += shift;
                    animal.home = yard.center;
                }
                animal.yard = Some(yard);
                flock.present_stock.push(stock.id);
            } else {
                if petting.animal == Some(entity) { *petting = default(); }
                commands.entity(entity).despawn();
            }
        }
        flock.present_stock.sort_unstable();
    } else {
        for (entity, _) in &existing {
            commands.entity(entity).despawn();
        }
        *petting = default();
    }
    spawn_flock(
        &mut commands,
        control,
        &mut flock,
        &mut art.meshes,
        &mut art.materials,
        &mut art.coats,
        &mut art.images,
        &session,
        cell,
        resident,
    );
}

fn turn_towards(cur: f32, target: f32, max_step: f32) -> f32 {
    let mut diff = (target - cur) % TAU;
    if diff > std::f32::consts::PI {
        diff -= TAU;
    } else if diff < -std::f32::consts::PI {
        diff += TAU;
    }
    cur + diff.clamp(-max_step, max_step)
}

#[derive(bevy::ecs::system::SystemParam)]
struct Dynamics<'w, 's> {
    tags: Query<'w, 's, &'static mut MeshTag>,
    weather: Option<Res<'w, weather::Weather>>,
    clock: Local<'s, f32>,
}

impl Dynamics<'_, '_> {
    fn set(&mut self, part: Entity, value: MeshTag) {
        if let Ok(mut tag) = self.tags.get_mut(part) {
            tag.set_if_neq(value);
        }
    }
    fn signal(&mut self, animal: &Animal, cue: MeshTag) {
        for part in [animal.body, animal.head, animal.tail]
            .into_iter()
            .chain(animal.wings.into_iter().flatten())
        {
            self.set(part, cue.clone());
        }
    }
    fn wind(&self, local: Vec2, control: &direct::Control) -> Vec2 {
        let p = control.global(local.x.floor() as i32, local.y.floor() as i32);
        let home = planet::home(p.x, p.y);
        let mut air = if home {
            breeze::velocity(local, *self.clock)
        } else {
            breeze::advect(
                local,
                *self.clock,
                climate::circulation(planet::latitude(p.y)),
            )
        };
        if let Some(w) = self.weather.as_deref() {
            if !home {
                air *= w.wind_scale();
            }
            air *= 1. + 0.4 * w.cloud() + 0.55 * w.rain();
            if home && w.storm.z > 0. {
                air = air * 0.65 + weather::vortex(w.storm, local) * 0.16;
            }
        }
        air.clamp_length_max(4.)
    }
}

/// This is called once per fixed simulation tick, before animation culling.
/// Ash affects flight, but a bird off the ground does not touch the flow.
pub(super) fn expose(engine: &mut SimulationEngine, tick: u64, animals: &mut Query<&mut Animal>) {
    for mut a in animals.iter_mut() {
        let g = a.pos.floor().as_ivec2();
        let source = highlands::activity::Hazard::at(g, tick);
        if source.is_none() && a.ash == 0. && a.evade.is_none() {
            continue;
        }
        if engine.casualty(a.id).is_some() {
            continue;
        }
        let ash = source.map_or(0., |s| s.ash(g));
        a.ash = sprint::Wind::breathe(a.ash, ash, TICK_SECONDS);
        a.evade = source.and_then(|_| highlands::activity::danger(g, tick));
        let heat = if a.air > 0. {
            0.
        } else {
            source.map_or(0., |s| s.heat(g))
        };
        if heat > 0. {
            let at = GroundPoint {
                x: (a.pos.x * 10.).round() as i32,
                z: (a.pos.y * 10.).round() as i32,
            };
            engine.scorch_fauna(
                a.id,
                at,
                ((a.yaw % TAU) * 1000.).round() as i16,
                Duration::from_secs_f32(heat * TICK_SECONDS),
            );
            a.burn = engine.fauna_burn(a.id);
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn animate_and_ai(
    time: Res<Time>,
    control: Option<Res<direct::Control>>,
    mut session: ResMut<SimulationSession>,
    player: Res<market::Player>,
    view: Res<viewpoint::View>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut petting: ResMut<Petting>,
    (editor, talk, settings, planner, creation, day, sound, chunks, rig, inventory): (
        Option<Res<studio::Editor>>,
        Option<Res<talk::Talk>>,
        Option<Res<settings::Settings>>,
        Option<Res<build::Planner>>,
        Option<Res<creation::Creation>>,
        Option<Res<daylight::Day>>,
        Option<Res<soundscape::Sound>>,
        Option<Res<landscape::Chunks>>,
        Option<Res<CameraRig>>,
        Option<Res<inventory::Inventory>>,
    ),
    camera: Query<
        (&Camera, &GlobalTransform, &Transform, &Projection),
        (water_view::mirror::MainCamera, Without<Animal>),
    >,
    mut frame: Local<u32>,
    mut dynamics: Dynamics,
    mut animals: Query<
        (Entity, &mut Animal, &mut Transform, &mut Visibility),
        (Without<Camera3d>, Without<PetPrompt>),
    >,
    mut parts: Query<&mut Transform, (Without<Animal>, Without<Camera3d>, Without<PetPrompt>)>,
    mut stains: Query<&mut Visibility, (With<Stain>, Without<Animal>, Without<PetPrompt>)>,
    mut prompt: Query<(&mut Node, &mut Visibility), (With<PetPrompt>, Without<Animal>)>,
) {
    let Some(control) = control.as_deref() else {
        return;
    };
    *frame = frame.wrapping_add(1);
    let overlay_open = inventory.is_some_and(|v| v.busy())
        || control.lies
        || control.pending.is_some()
        || view.portrait()
        || editor.as_deref().is_some_and(|e| e.open)
        || settings.as_deref().is_some_and(|s| s.open)
        || planner.as_deref().is_some_and(|p| p.open)
        || creation.as_deref().is_some_and(|c| c.open)
        || talk.as_deref().is_some_and(|t| t.still());

    let hide_all = control.rushing()
        || control.cave.is_some()
        || view.portrait()
        || editor.as_deref().is_some_and(|e| e.open);
    if hide_all {
        petting.active = false;
        for (_, _, _, mut vis) in &mut animals {
            vis.set_if_neq(Visibility::Hidden);
        }
        if let Ok((_, mut pvis)) = prompt.single_mut() {
            pvis.set_if_neq(Visibility::Hidden);
        }
        return;
    }

    let dt = if session.0.is_paused() || talk.as_deref().is_some_and(|t| t.still()) {
        0.0
    } else {
        time.delta_secs().min(0.05)
    };
    *dynamics.clock += dt;
    let cam = camera.single().ok();
    let cam_cull = cam.and_then(|(_, _, tf, proj)| {
        viewpoint::CameraCull::from_camera((tf, proj), &view, editor.as_deref())
    });
    let cam_pos = cam.map_or(Vec3::ZERO, |(_, _, tf, _)| tf.translation)
        + Vec3::new(control.origin.x as f32, 0., control.origin.y as f32);
    let cam_right = cam
        .map_or(Vec3::X, |(_, _, tf, _)| *tf.right())
        .xz()
        .normalize_or(Vec2::X);
    let focus_chunk = rig
        .as_deref()
        .map_or((0, 0), |r| terrain::focus(r, Some(&view)));
    let chunks_ref = chunks.as_deref();

    let player_xz = player_position(&session, &player).map_or(cam_pos.xz(), |p| {
        Vec2::new(scene_units(p.x), scene_units(p.z))
    });
    let max_dist = settings.as_deref().map_or(72.0, |s| {
        s.render_distance.min(s.lod_quality.npc_tiers()[2] + 22.0)
    });
    let is_morning = day
        .as_deref()
        .is_some_and(|d| (5.5..=9.5).contains(&d.hour));
    let allow_sound = !session.0.is_paused() && dt > 0.0;

    // Cancel petting immediately on movement or overlay open.
    let moving_input = keys.as_deref().is_some_and(|k| {
        k.pressed(KeyCode::KeyW)
            || k.pressed(KeyCode::KeyA)
            || k.pressed(KeyCode::KeyS)
            || k.pressed(KeyCode::KeyD)
            || k.pressed(KeyCode::ArrowUp)
            || k.pressed(KeyCode::ArrowDown)
            || k.pressed(KeyCode::ArrowLeft)
            || k.pressed(KeyCode::ArrowRight)
            || k.just_pressed(KeyCode::Enter)
    });
    if petting.active && (overlay_open || moving_input || session.0.is_paused()) {
        petting.active = false;
        petting.animal = None;
    } else if petting.active {
        petting.age += dt;
        if petting.age >= PET_DURATION {
            petting.active = false;
            petting.animal = None;
        }
    }

    let mut nearest_pettable: Option<(Entity, Species, Vec3, f32)> = None;

    for (idx, (entity, mut a, mut tf, mut vis)) in animals.iter_mut().enumerate() {
        if let Some(yard) = a.yard {
            a.scale = yard.size(&session.0);
        }
        let dist_player = a.pos.distance(player_xz);
        let dist_cam = a.pos.distance(cam_pos.xz());
        if let Some(mut casualty) = session.0.casualty(a.id) {
            if !casualty.dead() && dt > 0. {
                casualty = session
                    .0
                    .advance_collapse(a.id, Duration::from_secs_f32(dt))
                    .unwrap();
            }
            if petting.animal == Some(entity) {
                *petting = default();
            }
            let local = a.pos - control.origin.as_vec2();
            if dist_cam > max_dist || cam_cull.is_some_and(|c| c.behind(local, 6.)) {
                vis.set_if_neq(Visibility::Hidden);
                continue;
            }
            vis.set_if_neq(Visibility::Visible);
            let gy = fauna_ground_y(control, chunks_ref, focus_chunk, a.pos.x, a.pos.y);
            if a.settled != Some(gy) {
                let pose = motion::collapse(&a, casualty.progress());
                let bed = |p: Vec2| fauna_ground_y(control, chunks_ref, focus_chunk, p.x, p.y);
                let dx = bed(a.pos + Vec2::X * 0.25) - bed(a.pos - Vec2::X * 0.25);
                let dz = bed(a.pos + Vec2::Y * 0.25) - bed(a.pos - Vec2::Y * 0.25);
                let normal = Vec3::new(-dx, 0.5, -dz).normalize_or(Vec3::Y);
                let ground =
                    Quat::from_rotation_arc(Vec3::Y, normal) * Quat::from_rotation_y(a.yaw);
                tf.translation = Vec3::new(local.x, gy, local.y) + ground * pose.offset;
                tf.rotation = ground * pose.rotation;
                if a.settled.is_none() {
                    // Release the last planted foot and close both lids.
                    let closing = terrain::smooth(casualty.progress() * 1.75);
                    dynamics.signal(&a, pose::coat_tag(Vec2::ZERO, 0., closing));
                    for &leg in &a.legs {
                        dynamics.set(leg, MeshTag::default());
                    }
                    if let Ok(mut head) = parts.get_mut(a.head) {
                        head.rotation = head
                            .rotation
                            .slerp(pose.neck, terrain::smooth(casualty.progress() * 8.));
                    }
                    if let Ok(mut tail) = parts.get_mut(a.tail) {
                        tail.rotation = Quat::from_rotation_y(pose.twitch);
                    }
                    for (i, &leg) in a.legs.iter().enumerate() {
                        if let Ok(mut part) = parts.get_mut(leg) {
                            part.translation = a.rig.leg_pivots[i];
                            part.rotation = pose.leg(i);
                        }
                    }
                    if let Some(wings) = a.wings {
                        for (wing, side) in wings.into_iter().zip([-1., 1.]) {
                            if let Ok(mut w) = parts.get_mut(wing) {
                                w.rotation = motion::wing(a.species, side, 0., pose.twitch);
                            }
                        }
                    }
                    if let Ok(mut stain) = parts.get_mut(a.blood) {
                        stain.translation =
                            pose.rotation.inverse() * ((Vec3::Y * 0.009 - pose.offset) / a.scale);
                        stain.rotation = pose.rotation.inverse();
                        stain.scale = Vec3::new(pose.pool, 0.06, pose.pool * 0.79);
                    }
                    if let Ok(mut blood) = stains.get_mut(a.blood) {
                        blood.set_if_neq(
                            if casualty.burned || a.air > 0. && casualty.progress() < 0.25 {
                                Visibility::Hidden
                            } else {
                                Visibility::Inherited
                            },
                        );
                    }
                    a.settled = casualty.dead().then_some(gy);
                }
            }
            continue;
        }
        if a.evade.is_some() {
            a.pet_hold = 0.;
            if petting.animal == Some(entity) {
                *petting = default();
            }
        }
        let is_being_pet = petting.active && petting.animal == Some(entity);

        if is_being_pet {
            let gy = fauna_ground_y(control, chunks_ref, focus_chunk, a.pos.x, a.pos.y) - 0.015;
            let lx = a.pos.x - control.origin.x as f32;
            let lz = a.pos.y - control.origin.y as f32;
            petting.target_pos = Vec3::new(lx, gy + a.species.pet_height() * a.scale, lz);
            a.pet_hold = 0.25;
        } else if a.pet_hold > 0.0 {
            a.pet_hold = (a.pet_hold - dt).max(0.0);
        }

        // Track closest eligible animal for the floating `[F] Elus` prompt.
        let range = if a.affection > 0.3 {
            PET_RANGE_CALM
        } else {
            PET_RANGE_BASE
        };
        if dt > 0.
            && !overlay_open
            && a.species.domestic()
            && !a.wild_goat
            && a.evade.is_none()
            && !petting.active
            && a.state != State::Flee
            && dist_player <= range
        {
            let gy = fauna_ground_y(control, chunks_ref, focus_chunk, a.pos.x, a.pos.y) - 0.015;
            let lx = a.pos.x - control.origin.x as f32;
            let lz = a.pos.y - control.origin.y as f32;
            let anchor = Vec3::new(lx, gy + a.species.pet_height() * a.scale + 0.36, lz);
            if nearest_pettable.is_none_or(|(_, _, _, best_d)| dist_player < best_d) {
                nearest_pettable = Some((entity, a.species, anchor, dist_player));
            }
        }

        // Local movement is independent of the camera and render settings.
        if dt > 0.0 {
            if a.pet_hold > 0.0 {
                // Calmly pause and turn head/body gently toward the player while petted.
                a.state = State::Idle;
                let to_p = (player_xz - a.pos).normalize_or(Vec2::new(a.yaw.sin(), a.yaw.cos()));
                let want_yaw = to_p.x.atan2(to_p.y);
                a.yaw = turn_towards(a.yaw, want_yaw, 2.2 * dt);
                a.phase = (a.phase + dt * 2.3) % TAU;
            } else {
                let (walk_spd, flee_spd) = a.species.speeds();
                let pace = 1. - 0.55 * a.burn.max(a.ash);
                let (walk_spd, flee_spd) = (walk_spd * pace, flee_spd * pace);
                let closest = a
                    .threat
                    .filter(|p| p.distance_squared(a.pos) < dist_player * dist_player)
                    .unwrap_or(player_xz);
                let to_player = a.pos - closest;
                let base_flee = match a.species {
                    Species::Chicken | Species::Bird => 3.6,
                    Species::Deer => 8.5,
                    Species::Boar | Species::Banteng => 5.6,
                    Species::Goat if a.wild_goat => 8.5,
                    Species::Goat => 3.2,
                    Species::Dog
                    | Species::Cat
                    | Species::Tiger
                    | Species::Lion
                    | Species::Bear => 0.0,
                };
                // Petted animals grow calmer and trust the player!
                let flee_range = base_flee * (1.0 - a.affection * 0.88).max(0.0);
                if flee_range > 0.35 && to_player.length() < flee_range && a.state != State::Flee {
                    let away = to_player.normalize_or(Vec2::new(a.yaw.sin(), a.yaw.cos()));
                    let cand = a.pos + away * 9.0;
                    if point_clear(control, cand) {
                        a.target = cand;
                        a.state = State::Flee;
                        a.timer = a.rng.range(1.6, 3.0);
                        if a.voice_timer > 0.6 {
                            a.voice_timer = 0.05;
                        }
                    }
                }

                if let Some(away) = a.evade {
                    a.chase = None;
                    if a.state != State::Flee || a.timer <= dt {
                        for direction in [away, away.perp(), -away.perp()] {
                            let cand = a.pos + direction * 14.;
                            if point_clear(control, cand) {
                                a.target = cand;
                                a.state = State::Flee;
                                a.timer = 3.;
                                break;
                            }
                        }
                    }
                }
                if let Some(p) = a.chase {
                    a.state = State::Walk;
                    a.target = p;
                    a.timer = dt * 2.;
                }
                a.timer -= dt;
                if a.timer <= 0.0 {
                    let roll = a.rng.unit();
                    match a.state {
                        State::Idle => {
                            if roll < 0.56 {
                                for _ in 0..8 {
                                    let ang = a.rng.range(0.0, TAU);
                                    let max_r = a.roam_radius;
                                    let min_r = if a.yard.is_some() { 0.75 } else { 2.5 };
                                    let rad = a.rng.range(min_r, max_r);
                                    let cand = a.home + Vec2::new(ang.cos() * rad, ang.sin() * rad);
                                    if a.yard.map_or_else(
                                        || point_clear(control, cand) && suitable(control, cand, a.species, !a.wild_goat),
                                        |yard| yard.inside(cand),
                                    )
                                    {
                                        a.target = cand;
                                        a.state = State::Walk;
                                        a.timer = a.rng.range(3.5, 8.5);
                                        break;
                                    }
                                }
                                if a.state == State::Idle {
                                    a.timer = a.rng.range(1.5, 3.5);
                                }
                            } else if roll < 0.86 {
                                a.state = State::Graze;
                                a.timer = a.rng.range(2.8, 6.0);
                            } else {
                                a.timer = a.rng.range(2.0, 4.5);
                            }
                        }
                        State::Walk | State::Flee => {
                            a.state = if roll < 0.5 {
                                State::Idle
                            } else {
                                State::Graze
                            };
                            a.timer = a.rng.range(2.0, 5.2);
                        }
                        State::Graze => {
                            a.state = State::Idle;
                            a.timer = a.rng.range(1.4, 3.8);
                        }
                    }
                }

                let moving = matches!(a.state, State::Walk | State::Flee);
                if moving {
                    let to_t = a.target - a.pos;
                    let rem = to_t.length();
                    if rem < 0.55 && a.chase.is_none() {
                        a.state = State::Idle;
                        a.timer = a.rng.range(1.6, 4.2);
                    } else {
                        let dir = to_t.normalize_or(Vec2::Y);
                        let target_yaw = dir.x.atan2(dir.y);
                        let turn_rate = if a.chase.is_some() || a.state == State::Flee {
                            5.2
                        } else {
                            2.4
                        };
                        a.yaw = turn_towards(a.yaw, target_yaw, turn_rate * dt);
                        let spd = if a.chase.is_some() || a.state == State::Flee {
                            flee_spd
                        } else {
                            walk_spd
                        };
                        let next =
                            a.pos + Vec2::new(a.yaw.sin(), a.yaw.cos()) * (spd * dt).min(rem);
                        if a.yard.map_or_else(|| point_clear(control, next), |yard| yard.inside(next)) {
                            a.pos = next;
                        } else {
                            a.state = State::Idle;
                            a.timer = a.rng.range(0.6, 1.5);
                        }
                    }
                    let speed = if a.chase.is_some() || a.state == State::Flee {
                        flee_spd
                    } else {
                        walk_spd
                    };
                    let frequency = a.gait.frequency(&a.rig, speed, a.scale);
                    a.phase = (a.phase + dt * frequency) % TAU;
                } else {
                    a.phase = (a.phase + dt * 1.9) % TAU;
                }
            }

            if a.species == Species::Bird {
                let height = if a.state == State::Flee { 1.35 } else { 0. };
                a.air += (height - a.air).clamp(-dt * 2.35, dt * 4.1);
            }
            if a.pant > 0. {
                a.pant = (a.pant - dt).max(0.);
            }
            // Spatialized vocalizations use a dedicated RNG, independent of movement.
            a.voice_timer -= dt;
            if allow_sound && a.voice_timer <= 0.0 && a.pet_hold <= 0.0 {
                let hear = a.species.hear_radius();
                if dist_player < hear {
                    let falloff = (1.0 - dist_player / hear).powi(2);
                    let base_gain =
                        match a.species {
                            Species::Chicken if a.variant == 0 && is_morning => 0.90,
                            Species::Chicken | Species::Bird => 0.52,
                            Species::Dog => 0.65,
                            Species::Boar | Species::Banteng => 0.62,
                            Species::Tiger | Species::Lion | Species::Bear => {
                                if dist_player < 18.0 { 0.85 } else { 0.55 }
                            }
                            Species::Deer | Species::Cat => 0.45,
                            Species::Goat => 0.58,
                        };
                    let gain = (base_gain * falloff).clamp(0.0, 1.0);
                    let rel = (a.pos - player_xz).normalize_or(Vec2::ZERO);
                    let pan = rel.dot(cam_right).clamp(-1.0, 1.0);
                    let call_variant = match a.species {
                        Species::Chicken => {
                            if a.variant == 0 {
                                0
                            } else {
                                1
                            }
                        }
                        Species::Dog if a.state == State::Walk => {
                            a.pant = PANT_DURATION;
                            2
                        }
                        Species::Bear | Species::Banteng
                            if a.chase.is_some() || a.state == State::Flee =>
                        {
                            1
                        }
                        Species::Dog
                        | Species::Tiger
                        | Species::Lion
                        | Species::Bird
                        | Species::Banteng
                        | Species::Bear => u8::from(a.voice_rng.unit() > 0.45),
                        Species::Cat => 2 * u8::from(a.voice_rng.unit() > 0.5),
                        _ => 0,
                    };
                    let species = a.species;
                    let pitch = if species == Species::Dog && call_variant == 2 {
                        1.
                    } else {
                        a.voice_rng.range(0.94, 1.06)
                    };
                    a.vocal.start(species, call_variant, pitch);
                    if let Some(snd) = sound.as_deref() {
                        snd.trigger_fauna(a.species, call_variant, gain, pan, pitch);
                    }
                }
                a.voice_timer = match a.species {
                    Species::Chicken if a.variant == 0 && is_morning => {
                        a.voice_rng.range(9.0, 19.0)
                    }
                    Species::Chicken | Species::Bird => a.voice_rng.range(8.0, 22.0),
                    Species::Dog | Species::Cat => a.voice_rng.range(12.0, 28.0),
                    Species::Goat => a.voice_rng.range(14.0, 32.0),
                    Species::Boar | Species::Banteng => a.voice_rng.range(16.0, 36.0),
                    Species::Deer => a.voice_rng.range(18.0, 40.0),
                    Species::Tiger | Species::Lion | Species::Bear => a.voice_rng.range(16.0, 38.0),
                };
            }
        }

        let moving = matches!(a.state, State::Walk | State::Flee);
        let fast = a.chase.is_some() || a.state == State::Flee;
        a.gait.approach(moving, fast, dt);
        let breathing = a.ash * (0.5 + 0.5 * (*dynamics.clock * 8.).sin());
        let vocal = a.vocal.advance(dt).max(breathing);

        // Distance + strict behind-camera culling.
        let behind = cam_cull.is_some_and(|c| c.behind(a.pos - control.origin.as_vec2(), 6.0));
        if behind || dist_cam > max_dist {
            a.lod = 3;
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        vis.set_if_neq(Visibility::Visible);
        let previous = a.lod;
        a.lod = if dist_cam < 18.0 {
            0
        } else if dist_cam < 34.0 {
            1
        } else {
            2
        };

        let stride = 1u32 << a.lod;
        if a.lod == previous
            && !is_being_pet
            && a.air == 0.
            && (frame.wrapping_add(idx as u32) % stride) != 0
        {
            continue;
        }
        // Ground height + smooth terrain slope pitch matching rendered near/far LOD mesh.
        let lx = a.pos.x - control.origin.x as f32;
        let lz = a.pos.y - control.origin.y as f32;
        let fwd = Vec2::new(a.yaw.sin(), a.yaw.cos());
        let half_span = a.rig.head_pivot.z.clamp(0.08, 0.36) * a.scale;
        let center_y = fauna_ground_y(control, chunks_ref, focus_chunk, a.pos.x, a.pos.y);
        let front_y = fauna_ground_y(
            control,
            chunks_ref,
            focus_chunk,
            a.pos.x + fwd.x * half_span,
            a.pos.y + fwd.y * half_span,
        );
        let back_y = fauna_ground_y(
            control,
            chunks_ref,
            focus_chunk,
            a.pos.x - fwd.x * half_span,
            a.pos.y - fwd.y * half_span,
        );
        let base_y = center_y.min(0.5 * (front_y + back_y)) - 0.015;
        let target_pitch = (back_y - front_y).atan2(half_span * 2.0).clamp(-0.35, 0.35);
        a.pitch += (target_pitch - a.pitch) * (dt * 6.0).clamp(0.0, 1.0);

        let lift = a.gait.bob(a.phase);
        let bob = a.rig.leg_pivots[0].y * a.scale * lift;
        tf.translation = Vec3::new(lx, base_y + bob + a.air, lz);
        tf.rotation = Quat::from_rotation_y(a.yaw) * Quat::from_rotation_x(a.pitch);
        tf.scale = Vec3::splat(a.scale);

        let phase = a.phase;
        if let Some(jaw) = a.jaw
            && let Ok(mut part) = parts.get_mut(jaw)
        {
            let open = motion::pant(a.pant).max(0.32 * vocal);
            part.rotation = Quat::from_rotation_x(open);
            dynamics.set(jaw, pose::jaw_tag(open));
        }
        // The leg mesh bends continuously through the elbow, carpus and
        // hock. Its transform remains at the socket until flight or a fall.
        let flying = terrain::smooth(a.air * 2.);
        let tucked = Quat::from_rotation_x(1.1 * flying);
        for (i, &leg) in a.legs.iter().enumerate() {
            let offset = a.gait.foot(&a.rig, phase, i, lift);
            if let Ok(mut lt) = parts.get_mut(leg) {
                lt.rotation = tucked;
                lt.translation = a.rig.leg_pivots[i];
            }
            dynamics.set(leg, pose::foot_tag(offset * (1. - flying)));
        }

        let nearby_threat = a
            .threat
            .filter(|p| p.distance_squared(a.pos) < a.roam_radius.powi(2));
        let mood = if a.pet_hold > 0. {
            pose::Mood::Content
        } else if a.state == State::Flee {
            pose::Mood::Afraid
        } else if a.chase.is_some() {
            pose::Mood::Focused
        } else if (dist_player < 7. && a.state != State::Graze) || nearby_threat.is_some() {
            pose::Mood::Alert
        } else {
            pose::Mood::Calm
        };
        if dt > 0. {
            a.display.approach(mood, dt * stride as f32);
        }

        // Only sample local wind for nearby, visible fur. Blend out
        // before pose decimation. The same tag reaches both halves of the mane.
        if dt > 0. {
            let fade = terrain::smooth((34. - dist_cam) / 16.);
            let mut air = Vec2::ZERO;
            if fade > 0. {
                let speed = a.species.speeds();
                let travel = fwd * a.gait.weight * if fast { speed.1 } else { speed.0 };
                air = (dynamics.wind(Vec2::new(lx, lz), control) - travel * 0.52) * fade;
            }
            let face = if a.lod == 0 {
                pose::expression(*dynamics.clock, a.id.0, a.pet_hold > 0.)
            } else {
                0.
            };
            let flap = if a.air > 0. { (phase * 2.).sin() } else { 0. };
            let bounce = pose::inertia(phase, a.gait.weight, flap) * fade;
            let cue = a.flow.tag(air, bounce, 0., dt * stride as f32);
            let tag = if fade > 0. {
                a.display.face(cue, face, vocal * fade)
            } else {
                cue
            };
            dynamics.signal(&a, tag);
        }

        // Fractional frequencies use a continuous clock. Wrapping them
        // with the stride used to snap the gaze and tail at each footfall.
        let idle = *dynamics.clock * 1.9 + (a.id.0 & 255) as f32 * (TAU / 256.);
        // Head pitch/yaw animation (warm petting lean, pecking, grazing, stalking, idle).
        if let Ok(mut ht) = parts.get_mut(a.head) {
            if let Some(yard) = a.yard {
                ht.scale = Vec3::splat(1. + 0.35 * (1. - a.scale / yard.adult_scale));
            }
            let (hp, hy, hr) = if a.pet_hold > 0.0 {
                match a.species {
                    Species::Chicken => (
                        0.12 + 0.14 * (idle * 2.2).sin(),
                        0.10 * phase.sin(),
                        0.10 * phase.cos(),
                    ),
                    Species::Cat => (-0.12, 0.28 * phase.sin(), 0.29 * phase.cos()),
                    Species::Dog => (
                        -0.18 + 0.08 * (idle * 2.6).sin(),
                        0.16 * phase.sin(),
                        0.16 * (idle * 0.8).cos(),
                    ),
                    _ => (
                        -0.10 + 0.09 * (idle * 1.9).sin(),
                        0.12 * phase.sin(),
                        0.10 * phase.cos(),
                    ),
                }
            } else {
                let (p, y) = match a.state {
                    State::Graze if a.wings.is_some() => (
                        0.85 + 0.38 * (idle * 4.5).sin().max(0.0),
                        0.12 * (idle * 1.4).sin(),
                    ),
                    State::Graze if matches!(a.species, Species::Boar | Species::Bear) => {
                        (0.62 + 0.14 * (idle * 3.0).sin(), 0.15 * (idle * 1.5).sin())
                    }
                    State::Graze
                        if matches!(
                            a.species,
                            Species::Dog | Species::Cat | Species::Tiger | Species::Lion
                        ) =>
                    {
                        (0.39 + 0.18 * (idle * 3.).sin(), 0.18 * phase.sin())
                    }
                    State::Graze => (0.72 + 0.08 * (idle * 2.0).sin(), 0.14 * (idle * 0.9).sin()),
                    State::Flee if a.wings.is_some() => (-0.18, 0.0),
                    State::Walk if a.wings.is_some() => (0.14 * (phase * 2.0).sin(), 0.0),
                    State::Walk if a.chase.is_some() => {
                        (0.14 + 0.04 * phase.sin(), 0.08 * phase.cos())
                    }
                    _ => (0.04 * phase.sin(), 0.22 * (idle * 0.65).sin()),
                };
                (p, y, 0.0)
            };
            let follow = 1. - (-dt * stride as f32 * 16.).exp();
            let nod = a.gait.weight * (phase * 2. - 0.47).sin() * 0.042;
            let tilt = hr + a.gait.weight * phase.cos() * 0.031;
            let gaze = if mood == pose::Mood::Alert || mood == pose::Mood::Focused {
                let at = a.chase.or(nearby_threat).unwrap_or(player_xz) - a.pos;
                let dir = at.normalize_or_zero();
                (dir.x * fwd.y - dir.y * fwd.x)
                    .atan2(dir.dot(fwd))
                    .clamp(-0.58, 0.58)
            } else {
                hy
            };
            let target = Quat::from_rotation_y(gaze)
                * Quat::from_rotation_x(hp + nod - 0.16 * vocal + a.display.pitch)
                * Quat::from_rotation_z(tilt);
            ht.rotation = ht.rotation.slerp(target, follow);
        }

        // Tail animation (ecstatic fast wag when petted on dogs, smooth feline sway on tigers).
        if let Ok(mut tlt) = parts.get_mut(a.tail) {
            let wag = match a.species {
                Species::Dog if a.pet_hold > 0.0 => (idle * 6.5).sin() * 0.72,
                Species::Dog => {
                    let rate = if dist_player < 7.0 { 4.2 } else { 2.2 };
                    (idle * rate).sin() * 0.55
                }
                Species::Cat if a.pet_hold > 0.0 => (idle * 1.8).sin() * 0.45,
                Species::Tiger | Species::Lion | Species::Cat => (idle * 1.2).sin() * 0.38,
                Species::Chicken if a.pet_hold > 0.0 => (idle * 3.0).sin() * 0.24,
                Species::Chicken => (idle * 1.8).sin() * 0.16,
                _ => {
                    (idle * if a.pet_hold > 0.0 { 3.6 } else { 2.4 }).sin()
                        * if a.pet_hold > 0.0 { 0.38 } else { 0.28 }
                }
            };
            let follow = 1. - (-dt * stride as f32 * 19.).exp();
            let tail = a.display.tail;
            let roll = match a.species {
                Species::Dog | Species::Cat => tail,
                Species::Bear => 0.,
                _ => tail * 0.43,
            };
            let target =
                Quat::from_rotation_y(wag * (1. + tail.min(0.))) * Quat::from_rotation_x(roll);
            tlt.rotation = tlt.rotation.slerp(target, follow);
        }

        // Small cycles of settling at rest keep the folded coverts off the ribs.
        if let Some([wl, wr]) = a.wings {
            let flap = if a.air > 0. {
                (phase * 2.).sin() * 0.86
            } else if a.state == State::Flee {
                0.35 + (phase * 4.).sin().abs() * 0.95
            } else if a.pet_hold > 0.0 {
                0.08 + (idle * 2.4).sin().abs() * 0.12
            } else {
                0.035 * phase.sin().max(0.).powi(4)
            };
            if let Ok(mut l_t) = parts.get_mut(wl) {
                l_t.rotation = motion::wing(a.species, -1., a.air, flap);
            }
            if let Ok(mut r_t) = parts.get_mut(wr) {
                r_t.rotation = motion::wing(a.species, 1., a.air, flap);
            }
        }
    }

    // Trigger petting when player presses F next to an eligible animal.
    let f_pressed = keys
        .as_deref()
        .is_some_and(|k| k.just_pressed(KeyCode::KeyF));
    if f_pressed
        && !overlay_open
        && !petting.active
        && let Some((ent, species, _, _)) = nearest_pettable
        && let Ok((_, mut a, _, _)) = animals.get_mut(ent)
    {
        let gy = fauna_ground_y(control, chunks_ref, focus_chunk, a.pos.x, a.pos.y) - 0.015;
        let lx = a.pos.x - control.origin.x as f32;
        let lz = a.pos.y - control.origin.y as f32;
        petting.active = true;
        petting.animal = Some(ent);
        petting.target_pos = Vec3::new(lx, gy + species.pet_height() * a.scale, lz);
        petting.age = 0.0;
        petting.turn = petting.turn.wrapping_add(1);

        a.pet_hold = PET_DURATION;
        // Alternate the response per dog using its seeded first response.
        if species == Species::Dog {
            a.pant = if a.pants_next {
                motion::PANT_DURATION
            } else {
                0.
            };
            a.pants_next = !a.pants_next;
        }
        a.affection = (a.affection + 0.35).min(1.0);
        a.state = State::Idle;
        a.timer = a.rng.range(3.0, 5.5);

        if let Some(snd) = sound.as_deref() {
            let rel = (a.pos - player_xz).normalize_or(Vec2::ZERO);
            let pan = rel.dot(cam_right).clamp(-1.0, 1.0);
            let call_variant = match species {
                Species::Chicken => 1,
                Species::Dog if a.pant > 0. => 2,
                Species::Dog | Species::Cat => 1,
                _ => 0,
            };
            let pitch = if species == Species::Dog && call_variant == 2 {
                1.
            } else {
                a.voice_rng.range(1., 1.06)
            };
            a.vocal.start(species, call_variant, pitch);
            snd.trigger_fauna(species, call_variant, 0.55, pan, pitch);
        }
    }

    // Project lightweight world prompt above nearest pettable animal.
    if let Ok((mut node, mut pvis)) = prompt.single_mut() {
        if let (Some((_, _, anchor, _)), Some((camera, cam_gtf, _, _))) = (nearest_pettable, cam)
            && let Ok(vp) = camera.world_to_viewport(cam_gtf, anchor)
        {
            node.left = Val::Px((vp.x - 32.0).max(8.0));
            node.top = Val::Px((vp.y - 16.0).max(8.0));
            pvis.set_if_neq(Visibility::Visible);
        } else {
            pvis.set_if_neq(Visibility::Hidden);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_procedural_fauna_meshes_are_valid_lean_and_grounded() {
        let mut total_tris = 0usize;
        for sp in Species::ALL {
            for v in 0..sp.variant_count() {
                let raw = mesh::build_species(sp, v);
                let mut sp_tris = 0usize;
                for m in std::iter::once(&raw.body)
                    .chain(std::iter::once(&raw.head))
                    .chain(std::iter::once(&raw.tail))
                    .chain(raw.jaw.iter())
                    .chain(raw.rig.leg_slots().map(|slot| &raw.legs[slot]))
                    .chain(raw.wings.iter().flat_map(|w| w.iter()))
                {
                    let pos = m
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .expect("positions")
                        .as_float3()
                        .unwrap();
                    let nrm = m
                        .attribute(Mesh::ATTRIBUTE_NORMAL)
                        .expect("normals")
                        .as_float3()
                        .unwrap();
                    assert!(!pos.is_empty(), "{sp:?} v{v} empty mesh");
                    assert_eq!(pos.len(), nrm.len());
                    assert!(pos.iter().flatten().all(|x| x.is_finite()));
                    assert!(nrm.iter().flatten().all(|x| x.is_finite()));
                    let indices = m.indices().unwrap();
                    assert!(indices.iter().all(|i| i < pos.len()));
                    assert_eq!(m.attribute(Mesh::ATTRIBUTE_UV_0).unwrap().len(), pos.len());
                    assert_eq!(
                        m.attribute(Mesh::ATTRIBUTE_TANGENT).unwrap().len(),
                        pos.len()
                    );
                    let Some(bevy::render::mesh::VertexAttributeValues::Float32x2(uvs)) =
                        m.attribute(Mesh::ATTRIBUTE_UV_0)
                    else {
                        panic!("expected UV pairs");
                    };
                    assert!(uvs.iter().flatten().all(|u| (0.0..=1.0).contains(u)));
                    let Some(bevy::render::mesh::VertexAttributeValues::Float32x4(tangents)) =
                        m.attribute(Mesh::ATTRIBUTE_TANGENT)
                    else {
                        panic!("expected tangent and handedness");
                    };
                    for (t, n) in tangents.iter().zip(nrm) {
                        let tangent = Vec4::from_array(*t).truncate();
                        assert!(tangent.is_normalized());
                        assert!(tangent.dot(Vec3::from_array(*n)).abs() < 0.002);
                    }
                    sp_tris += indices.len() / 3;
                }
                assert!(
                    (600..=6500).contains(&sp_tris),
                    "{sp:?} v{v} tri budget unexpected: {sp_tris}"
                );
                let leg_pos = raw.legs[0]
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap();
                let min_y = leg_pos
                    .iter()
                    .map(|p| raw.rig.leg_pivots[0].y + p[1])
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    (-0.04..=0.05).contains(&min_y),
                    "{sp:?} v{v} feet not grounded: min_y={min_y}"
                );
                total_tris += sp_tris;
            }
        }
        assert!(total_tris > 10_000);
        assert!(Species::Chicken.pet_height() > 0.0);
        assert!(Species::Chicken.pet_height() < Species::Dog.pet_height());
        assert!(Species::Dog.pet_height() < Species::Deer.pet_height());
    }

    #[test]
    fn limb_instances_share_storage_but_keep_independent_pivots() {
        for species in Species::ALL {
            let raw = mesh::build_species(species, 0);
            let mut slots = raw.rig.leg_slots();
            if raw.wings.is_some() {
                assert!(slots.eq([0, 1]));
            } else {
                assert!(slots.by_ref().eq([0, 0, 1, 1]));
                for pair in raw.rig.leg_pivots.chunks_exact(2) {
                    assert_eq!(pair[0], pair[1] * Vec3::new(-1., 1., 1.));
                }
            }
        }
    }

    #[test]
    fn all_fauna_species_feet_touch_ground_plane() {
        for sp in Species::ALL {
            for v in 0..sp.variant_count() {
                let raw = mesh::build_species(sp, v);
                for (li, slot) in raw.rig.leg_slots().enumerate() {
                    let leg_mesh = &raw.legs[slot];
                    let leg_pos = leg_mesh
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .expect("leg positions")
                        .as_float3()
                        .unwrap();
                    let min_y = leg_pos
                        .iter()
                        .map(|p| raw.rig.leg_pivots[li].y + p[1])
                        .fold(f32::INFINITY, f32::min);
                    assert!(
                        (-0.04..=0.015).contains(&min_y),
                        "{sp:?} v{v} leg {li} not grounded: min_y={min_y}"
                    );
                }
            }
        }
    }

    #[test]
    fn mountain_herds_use_open_forage_and_bears_stay_in_cover() {
        let meadow = highlands::Patch {
            weight: 1.,
            grass: 0.73,
            rock: 0.22,
            ..default()
        };
        assert!(upland_range(Species::Goat, meadow));
        assert!(upland_range(Species::Deer, meadow));
        assert!(!upland_range(Species::Bear, meadow));
        assert!(!upland_range(Species::Lion, meadow));
        let woods = highlands::Patch {
            forest: 0.7,
            ..meadow
        };
        assert!(upland_range(Species::Bear, woods));
        assert!(!upland_range(Species::Goat, woods));
        let cliff = highlands::Patch {
            rock: 1.,
            grass: 0.,
            ..meadow
        };
        assert!(!upland_range(Species::Goat, cliff));
        assert!(upland_range(Species::Bird, cliff));
    }

    #[test]
    fn habitat_and_food_web_reject_unrelated_species() {
        use Species::*;
        use biome::Zone::*;
        for species in Species::ALL {
            assert!(!habitat(species, Polar, true));
            assert!(!habitat(species, Desert, true));
            assert!(!species.hunts(species));
            if species.domestic() {
                assert!(!habitat(species, Plains, false));
            }
        }
        assert!(habitat(Lion, Savanna, false) && !habitat(Tiger, Savanna, false));
        assert!(habitat(Tiger, Rainforest, false) && !habitat(Lion, Rainforest, false));
        assert!(Tiger.hunts(Deer) && Lion.hunts(Boar) && Cat.hunts(Bird));
        assert!(habitat(Banteng, Tropical, false) && !habitat(Banteng, Taiga, false));
        assert!(habitat(Bear, Taiga, false) && !habitat(Bear, Savanna, false));
        assert!(Tiger.hunts(Banteng) && Bear.hunts(Deer));
        assert!(!Bear.hunts(Banteng) && !Lion.hunts(Banteng));
        assert!(!Cat.hunts(Goat) && !Tiger.hunts(Bird));
    }

    #[test]
    fn pbr_swatches_have_mips_and_separate_wet_and_dry_surfaces() {
        let mut images = Assets::default();
        let material = coat::material(&mut images);
        let maps = [
            material.base_color_texture,
            material.normal_map_texture,
            material.metallic_roughness_texture,
        ];
        for handle in maps.iter().flatten() {
            let img = images.get(handle).unwrap();
            assert_eq!(img.texture_descriptor.mip_level_count, 5);
            assert!(img.data.as_ref().unwrap().len() > 512 * 512 * 4);
        }
        let packed = images
            .get(maps[2].as_ref().unwrap())
            .unwrap()
            .data
            .as_ref()
            .unwrap();
        let rough = |x, y| packed[(y * 512usize + x) * 4 + 1];
        assert!(rough(128, 128) > rough(32, 384));
        assert!(matches!(material.alpha_mode, AlphaMode::Mask(_)));
        let pixels = images
            .get(maps[0].as_ref().unwrap())
            .unwrap()
            .data
            .as_ref()
            .unwrap();
        for x in [124, 196] {
            let coverage = (272..496)
                .flat_map(|y| (x..x + 48).map(move |u| pixels[(y * 512usize + u) * 4 + 3]));
            let count = coverage.filter(|alpha| *alpha == 0).count();
            assert!(count > 0 && count < 48 * 224);
        }
        assert_eq!(images.len(), 3);
    }

    #[test]
    fn dog_jaw_moves_with_breath_and_returns_to_rest() {
        assert_eq!(motion::pant(PANT_DURATION), 0.);
        assert_eq!(motion::pant(0.), 0.);
        assert!(motion::pant(PANT_DURATION - 0.36) > motion::pant(PANT_DURATION - 0.54));
    }

    #[test]
    fn active_flock_caches_meshes_and_a_fallen_animal_stays_down() {
        let mut app = App::new();
        let mut engine = preview_engine(true);
        let player = direct::initialize(&mut engine);
        app.insert_resource(SimulationSession(engine))
            .insert_resource(player)
            .insert_resource(Time::<()>::default())
            .init_resource::<direct::Control>()
            .init_resource::<viewpoint::View>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_plugins(FaunaPlugin);
        app.world_mut()
            .resource_mut::<direct::Control>()
            .preview_zone = Some(biome::Zone::Savanna);
        crate::tests::frame(&mut app, 16);
        let world = app.world_mut();
        let mut animals = world.query::<&Animal>();
        let deer = animals
            .iter(world)
            .find(|a| a.species == Species::Deer)
            .unwrap();
        let id = deer.id;
        let stance = motion::collapse(deer, 0.);
        assert!(stance.offset.length() < 1e-5);
        assert_eq!(stance.leg(0), Quat::IDENTITY);
        // The planted fore and hind feet must stay apart as the animal falls.
        for step in 0..=40 {
            let pose = motion::collapse(deer, step as f32 / 40.);
            let foot = |i: usize| {
                let hip = deer.rig.leg_pivots[i];
                pose.offset + pose.rotation * (hip + pose.leg(i) * (-Vec3::Y * hip.y)) * deer.scale
            };
            assert!(foot(0).z > foot(2).z);
            assert!(foot(0).y.min(foot(2).y) > -0.05);
        }
        let at = GroundPoint {
            x: (deer.pos.x * 10.).round() as i32,
            z: (deer.pos.y * 10.).round() as i32,
        };
        assert!(animals.iter(world).all(|a| a.species != Species::Tiger));
        let count = world.resource::<Assets<Mesh>>().len();
        assert!(
            world
                .resource_mut::<SimulationSession>()
                .0
                .strike_fauna(id, at, 0, None)
        );
        for _ in 0..75 {
            crate::tests::frame(&mut app, 50);
        }
        let world = app.world_mut();
        assert!(
            world
                .resource::<SimulationSession>()
                .0
                .casualty(id)
                .unwrap()
                .dead()
        );
        world.resource_mut::<Flock>().mark_dirty();
        crate::tests::frame(&mut app, 16);
        let world = app.world_mut();
        let animal = world
            .query::<&Animal>()
            .iter(world)
            .find(|a| a.id == id)
            .unwrap();
        assert!(animal.settled.is_some());
        assert_eq!(
            world.get::<Visibility>(animal.blood),
            Some(&Visibility::Inherited)
        );
        assert_eq!(world.resource::<Assets<Mesh>>().len(), count);
        assert_eq!(world.resource::<Assets<Image>>().len(), 3);
    }

    #[test]
    fn fauna_ground_y_matches_detail_and_far_lod_and_ignores_buildings() {
        let mut control = direct::Control::default();
        // Inject a fake elevated building floor box at (6..12, 6..12) with fy = 9.0 m.
        control.building_floors.push(([6.0, 6.0, 12.0, 12.0], 9.0));

        // fauna_ground_y must ignore building_floors and return pure terrain bed height.
        let bare_in = control.floor(9.0, 9.0, false);
        let fauna_in = fauna_ground_y(&control, None, (0, 0), 9.0, 9.0);
        assert!(
            (fauna_in - bare_in).abs() < 1e-5,
            "fauna_ground_y ({fauna_in}) must ignore building_floors and match bare terrain ({bare_in})"
        );
        // point_clear must reject positions inside or too close to the building footprint.
        assert!(!point_clear(&control, Vec2::new(9.0, 9.0)));
        assert!(!point_clear(&control, Vec2::new(5.5, 9.0)));

        // Far-LOD coordinate (50.5, 14.5) with focus_chunk (0, 0): chunk is (3, 0), dist = 3 > 2.
        let (wx, wz) = (50.5_f32, 14.5_f32);
        let far_y = fauna_ground_y(&control, None, (0, 0), wx, wz);
        let (i, j) = (
            (wx.floor() as i32).div_euclid(4) * 4,
            (wz.floor() as i32).div_euclid(4) * 4,
        );
        let (u, v) = ((wx - i as f32) * 0.25, (wz - j as f32) * 0.25);
        let h00 = control.vertex(i, j);
        let h10 = control.vertex(i + 4, j);
        let h01 = control.vertex(i, j + 4);
        let h11 = control.vertex(i + 4, j + 4);
        let expected_far = if u + v <= 1.0 {
            h00 * (1.0 - u - v) + h10 * u + h01 * v
        } else {
            h11 * (u + v - 1.0) + h10 * (1.0 - v) + h01 * (1.0 - u)
        };
        assert!(
            (far_y - expected_far).abs() < 1e-5,
            "far-LOD fauna_ground_y ({far_y}) must match build_far triangle ({expected_far})"
        );
    }
}
