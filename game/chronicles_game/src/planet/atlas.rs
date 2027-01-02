//! The atlas is a view of the same geographic samples used under the player.
//! It runs once per seed on demand. The marker is a separate UI element.
use super::{
    POLE, WIDTH,
    continents::{Globe, Province},
    latitude_in, longitude, parallel_of,
    plates::{City, Plates},
    wrap,
};
use crate::{
    biome::Zone,
    creation, realm,
    terrain::{self, Region, smooth},
};
use bevy::{
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use chronicles_mind::standing::Standing;

pub(crate) mod journal;
pub(crate) mod survey;

fn palette(zone: Zone) -> Vec3 {
    use Zone::*;
    Vec3::from_array(match zone {
        Polar => [229., 237., 227.],
        Tundra => [161., 162., 133.],
        Taiga => [53., 99., 92.],
        Alpine => [143., 130., 108.],
        Temperate | Cherry | WestEurope => [79., 126., 74.],
        Plains => [153., 171., 100.],
        Grassland => [175., 175., 103.],
        Mediterranean => [152., 151., 82.],
        Tropical => [57., 128., 68.],
        Rainforest => [28., 96., 64.],
        Badlands => [186., 109., 68.],
        Desert => [230., 191., 122.],
        Savanna => [197., 168., 83.],
        Wetland => [85., 146., 119.],
    })
}

/// The small map uses the same sampling, projection and relief as the atlas.
/// A draft does not settle cities or change the region under the player.
pub(crate) struct Preview {
    pub image: Image,
    pub climate: crate::biome::Climate,
}

pub(crate) fn preview(seed: u64, width: usize) -> Preview {
    let globe = Globe::bare(Region(seed));
    let plates = Plates::draft(globe.region, globe.coast);
    let sample = |x, z| globe.province_on(plates.as_ref(), x, z);
    Preview {
        image: chart(width, relief(globe.region, width, sample)),
        climate: sample(0, 0).climate(),
    }
}

fn raster(region: Region, width: usize) -> Image {
    let globe = Globe::new(region);
    let mut rgba = relief(region, width, |x, z| globe.province(x, z));
    mark(&globe, &mut rgba, width);
    chart(width, rgba)
}

fn relief(region: Region, width: usize, sample: impl Fn(i32, i32) -> Province + Sync) -> Vec<u8> {
    let height = width / 2;
    // Global cell centres avoid counting the wrapping meridian twice.
    let rows: Vec<usize> = (0..height).collect();
    let pixels = crate::landscape::parallel(&rows, |&j| {
        let lat = 90. - (j as f32 + 0.5) * 180. / height as f32;
        let v = parallel_of(region, lat);
        (0..width)
            .map(|i| {
                let x =
                    ((2 * i + 1) as i64 * i64::from(WIDTH) / (2 * width) as i64) as i32 - WIDTH / 2;
                sample(x, v)
            })
            .collect::<Vec<_>>()
    });
    let mut rgba = Vec::with_capacity(width * height * 4);
    for j in 0..height {
        for i in 0..width {
            let p = pixels[j][i];
            let x0 = pixels[j][(i + width - 1) % width].bed;
            let x1 = pixels[j][(i + 1) % width].bed;
            let z0 = pixels[j.saturating_sub(1)][i].bed;
            let z1 = pixels[(j + 1).min(height - 1)][i].bed;
            let h = p.bed;
            let grain = region.hash(i as i32, j as i32, 7210) - 0.5;
            let color = if h < 0. {
                let shelf =
                    Vec3::new(96., 185., 173.).lerp(Vec3::new(26., 103., 125.), smooth(-h / 580.));
                let ocean = shelf.lerp(Vec3::new(8., 38., 68.), smooth(-h / 3890.));
                let coast = [x0, x1, z0, z1].into_iter().any(|v| v >= 0.);
                ocean.lerp(Vec3::new(156., 208., 184.), if coast { 0.34 } else { 0. }) + grain * 4.
            } else {
                let cliff = smooth((h - 960.) / 1860.);
                let rock = Vec3::new(157., 138., 111.);
                let snow = if p.mass == Province::NOWHERE {
                    smooth((h - 2720.) / 840.)
                } else {
                    1. - smooth((p.climate().temp + 6.) / 5.)
                };
                let base = palette(p.climate().zone())
                    .lerp(rock, cliff * 0.92)
                    .lerp(Vec3::new(246., 242., 223.), snow);
                let gradient = (x1.max(0.) - x0.max(0.)) * 0.78 + (z1.max(0.) - z0.max(0.)) * 0.62;
                let relief = 1. + 0.34 * (gradient / 690.).tanh() + 0.083 * grain;
                let beach = 1. - smooth(h / 90.);
                base.lerp(Vec3::new(218., 203., 147.), beach * 0.6) * relief
            };
            rgba.extend([color.x as u8, color.y as u8, color.z as u8, 255]);
        }
    }
    rgba
}

fn chart(width: usize, rgba: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: width as u32,
            height: (width / 2) as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    )
}

/// Every town as a dot, the greater the larger, and the equator.
fn mark(globe: &Globe, rgba: &mut [u8], width: usize) {
    let Some(plates) = globe.plates else { return };
    let height = width / 2;
    let mut dot = |x: usize, y: usize, c: [u8; 3]| {
        if y < height {
            let k = (y * width + x % width) * 4;
            rgba[k..k + 3].copy_from_slice(&c);
        }
    };
    for x in (0..width).filter(|x| x % 12 < 5) {
        dot(x, height / 2, [176, 74, 58]);
    }
    for c in plates.cities() {
        let (x, y) = spot(globe.region, c.at);
        let (x, y) = ((x * width as f32) as usize, (y * height as f32) as usize);
        let n = (width / 1024).max(1) * (1 + usize::from(c.standing > Standing::Town));
        for i in 0..n + 1 {
            for j in 0..n + 1 {
                let inside = i < n && j < n;
                let great = c.standing == Standing::Capital;
                dot(
                    x + i,
                    y + j,
                    match (inside, great) {
                        (true, true) => [214, 40, 30],
                        (true, false) => [250, 240, 214],
                        _ => [44, 34, 30],
                    },
                );
            }
        }
    }
}

/// Where a place is on the map, from nought to one.
pub(crate) fn spot(region: Region, p: IVec2) -> (f32, f32) {
    (
        0.5 + wrap(p.x) as f32 / WIDTH as f32,
        0.5 - latitude_in(region, p.y) / 180.,
    )
}

pub(crate) fn pin_style(size: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: Val::Px(size),
        height: Val::Px(size),
        margin: UiRect::all(Val::Px(-0.5 * size)),
        border: UiRect::all(Val::Px(2.)),
        ..default()
    }
}

fn zone_name(zone: Zone) -> &'static str {
    use Zone::*;
    match zone {
        Polar => "Kutub",
        Tundra => "Tundra",
        Taiga => "Taiga",
        Alpine => "Alpin",
        Plains => "Dataran",
        WestEurope => "Eropa Barat",
        Cherry => "Hutan sakura",
        Temperate => "Hutan iklim sedang",
        Grassland => "Padang rumput",
        Mediterranean => "Mediterania",
        Tropical => "Tropis",
        Rainforest => "Hutan hujan",
        Badlands => "Lahan tandus",
        Desert => "Gurun",
        Savanna => "Sabana",
        Wetland => "Lahan basah",
    }
}

pub(crate) fn starting_climate(c: crate::biome::Climate) -> String {
    format!(
        "Titik awal   |   {}   |   Rerata {:.1} C",
        zone_name(c.zone()),
        c.temp
    )
}

// Offline diagnostic also works on a machine without a GPU.
pub(crate) fn export(path: String) {
    // Export runs before main() resolves a new realm.
    let (rank, belt) = realm::asked();
    let region = Region(realm::begin(terrain::land().0, rank, belt));
    raster(region, 2048)
        .try_into_dynamic()
        .expect("RGBA atlas")
        .save(path)
        .expect("write atlas");
    survey(region);
}

fn survey(region: Region) {
    let g = Globe::new(region);
    let mut counts = [0; 16];
    let mut islands = 0;
    let mut highest = 0_f32;
    let mut coast = 0;
    for j in -90..90 {
        let mut prev = None;
        for i in -180..180 {
            let p = g.province((i * WIDTH as i64 / 360) as i32, j * (POLE / 10 / 90));
            let land = p.bed >= 0.;
            if prev.is_some_and(|old| old != land) {
                coast += 1;
            }
            prev = Some(land);
            if !land {
                continue;
            }
            if p.islands > 0.45 {
                islands += 1;
            }
            highest = highest.max(p.bed);
            counts[crate::biome::REGIONS
                .iter()
                .position(|&z| z == p.climate().zone())
                .unwrap()] += 1;
        }
    }
    println!(
        "seed={} surveyed={} land={} archipelago={} coastline_crossings={} peak_m={highest:.0}",
        region.0,
        360 * 180,
        counts.iter().sum::<usize>(),
        islands,
        coast
    );
    for (z, n) in crate::biome::REGIONS.into_iter().zip(counts) {
        println!("{} {n}", z.name());
    }
}

#[derive(Component)]
pub(crate) struct Frame;
#[derive(Component)]
pub(crate) struct Pin;
#[derive(Component)]
pub(crate) struct Caption;
#[derive(Default)]
pub(crate) struct Panel {
    open: Option<u64>,
    image: Option<(u64, Handle<Image>)>,
    worker: Option<(u64, Task<Image>)>,
    here: Option<u64>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    mut commands: Commands,
    mut state: Local<Panel>,
    mut images: ResMut<Assets<Image>>,
    root: Query<Entity, With<Frame>>,
    mut pin: Query<&mut Node, With<Pin>>,
    mut caption: Query<&mut Text, With<Caption>>,
    creation: Res<creation::Creation>,
) {
    // The editor follows the draft seed. The debug survey always uses
    // the live seed and the ordinary journal only shows known places.
    if !creation.open || !creation.atlas_open {
        if state.open.take().is_some() {
            if let Ok(id) = root.single() {
                commands.entity(id).try_despawn();
            }
            state.here = None;
        }
        return;
    }
    let seed = creation.world();
    if state.open.is_some_and(|old| old != seed) {
        if let Ok(id) = root.single() {
            commands.entity(id).try_despawn();
        }
        state.here = None;
        state.open = None;
        return;
    }
    state.open = Some(seed);
    if !state.image.as_ref().is_some_and(|(s, _)| *s == seed) {
        if root.is_empty() {
            commands
                .spawn((
                    Frame,
                    GlobalZIndex(1500),
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.),
                        height: Val::Percent(100.),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.016, 0.038, 0.052, 0.90)),
                ))
                .with_child((
                    Text::new("Memetakan benua dan kota...     [Esc]  Kembali"),
                    TextFont {
                        font_size: 16.,
                        ..default()
                    },
                ));
        }
        if let Some((key, task)) = state.worker.as_mut() {
            let Some(img) = block_on(poll_once(task)) else {
                return;
            };
            let current = *key == seed;
            state.worker = None;
            if current {
                state.image = Some((seed, images.add(img)));
                if let Ok(id) = root.single() {
                    commands.entity(id).try_despawn();
                }
            }
        } else {
            state.worker = Some((
                seed,
                AsyncComputeTaskPool::get().spawn(async move { raster(Region(seed), 1024) }),
            ));
        }
        return;
    }
    if root.is_empty() {
        let handle = state.image.as_ref().unwrap().1.clone();
        commands
            .spawn((
                Frame,
                GlobalZIndex(1500),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.),
                    height: Val::Percent(100.),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.010, 0.025, 0.037, 0.985)),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new(format!(
                        "ATLAS DUNIA   |   Seed {}   |   40.075 km",
                        realm::plain(seed)
                    )),
                    TextFont {
                        font_size: 18.,
                        ..default()
                    },
                    TextColor(Color::srgb(0.95, 0.85, 0.62)),
                ));
                panel
                    .spawn((
                        ImageNode::new(handle),
                        Node {
                            width: Val::Vw(88.),
                            max_width: Val::Vh(138.),
                            aspect_ratio: Some(2.),
                            ..default()
                        },
                    ))
                    .with_children(|map| {
                        // The seats of the emperors, by name.
                        let region = Region(seed);
                        let all = Globe::new(region).plates.map_or(&[][..], |p| p.cities());
                        // Reserve space for labels in projection coordinates.
                        // Cities that lose the label still have their painted dot.
                        let mut names: Vec<Rect> = Vec::new();
                        for c in all.iter().filter(|c| c.standing == Standing::Capital) {
                            let (x, y) = spot(region, c.at);
                            let width = 0.008 * c.name.chars().count() as f32;
                            let left = if x + width + 0.006 > 1. {
                                x - width - 0.006
                            } else {
                                x + 0.006
                            };
                            let area = Rect::new(left, y - 0.019, left + width, y + 0.019);
                            if names.iter().any(|n| !n.intersect(area).is_empty()) {
                                continue;
                            }
                            names.push(area);
                            map.spawn((
                                Text::new(c.name.clone()),
                                TextFont {
                                    font_size: 11.,
                                    ..default()
                                },
                                TextColor(Color::srgb(1., 0.96, 0.86)),
                                TextShadow {
                                    offset: Vec2::splat(1.),
                                    color: Color::srgba(0., 0., 0., 0.85),
                                },
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Percent(100. * left),
                                    top: Val::Percent(100. * y - 1.2),
                                    ..default()
                                },
                            ));
                        }
                        map.spawn((
                            Pin,
                            pin_style(13.),
                            BorderRadius::MAX,
                            BorderColor(Color::WHITE),
                            BackgroundColor(Color::srgb(0.93, 0.22, 0.09)),
                        ));
                    });
                panel.spawn((
                    Caption,
                    Text::default(),
                    TextFont {
                        font_size: 16.,
                        ..default()
                    },
                ));
                panel.spawn((
                    Text::new("Utara di atas   |   Klik peta, tekan / atau Esc untuk kembali"),
                    TextFont {
                        font_size: 14.,
                        ..default()
                    },
                    TextColor(Color::srgb(0.72, 0.82, 0.84)),
                ));
            });
        return;
    }
    if state.here.is_some() {
        return;
    }
    state.here = Some(seed);
    let p = IVec2::ZERO;
    if let Ok(mut style) = pin.single_mut() {
        let (x, y) = spot(Region(seed), p);
        style.left = Val::Percent(100. * x);
        style.top = Val::Percent(100. * y);
    }
    if let Ok(mut caption) = caption.single_mut() {
        let g = Globe::new(Region(seed));
        let s = g.sample(p.x, p.y);
        let geo = g.region.geo();
        let title = format!(
            "Sungai di {}   |   Pegunungan di {}   |   Pesisir di {}\n{}",
            geo.river_side_id(),
            geo.mountain_dir_id(),
            geo.coast_dir_id(),
            starting_climate(s.climate()),
        );
        let arch = if s.islands > 0.45 {
            "   |   Kepulauan"
        } else {
            ""
        };
        // The nearest place, and how far one would have to walk.
        let near = g.plates.and_then(|plates| {
            let away = |c: &City| {
                let d = IVec2::new(wrap(c.at.x - p.x), c.at.y - p.y).as_vec2();
                d.length()
            };
            let c = plates
                .cities()
                .iter()
                .min_by(|a, b| away(a).total_cmp(&away(b)))?;
            let count = plates
                .cities()
                .iter()
                .filter(|o| o.continent == c.continent)
                .count();
            Some(format!(
                "\nTerdekat: {} ({}), {:.0} km   |   {count} kota di benua ini",
                c.name,
                c.standing.name().get(chronicles_mind::lang::Lang::Id),
                away(c) / 1000.
            ))
        });
        caption.0 = format!(
            "{title}{arch}   |   lat {:.4}    lon {:.4}{near}",
            latitude_in(Region(seed), p.y),
            longitude(p.x),
            near = near.unwrap_or_default()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::realm::{Belt, begin};

    #[test]
    fn drafts_match_the_atlas_and_the_playable_climate_in_every_belt() {
        let old = terrain::land();
        for belt in Belt::ALL {
            let seed = begin(4217, Some(Standing::Village), Some(belt));
            let draft = preview(seed, 64);
            assert_eq!(terrain::land().0, old.0);
            let region = Region(seed);
            let g = Globe::new(region);
            let layer = relief(region, 64, |x, z| g.province(x, z));
            assert_eq!(draft.image.width(), 64);
            assert_eq!(draft.image.height(), 32);
            assert_eq!(draft.image.data.as_ref().unwrap(), &layer);
            let (x, y) = spot(region, IVec2::ZERO);
            assert_eq!(x, 0.5);
            assert!((90. - y * 180. - belt.sky().0).abs() < 0.001);
            terrain::elsewhere(Some(seed));
            let start = crate::planet::site(0, 0);
            terrain::elsewhere(Some(old.0));
            assert!(!start.ocean);
            assert_eq!(start.region, draft.climate.zone());
            assert_eq!(start.climate.temp, draft.climate.temp);
            assert_eq!(start.climate.moisture, draft.climate.moisture);
        }
        terrain::elsewhere(None);
    }

    #[test]
    fn projection_round_trips_the_world_and_seed_changes_the_coast() {
        let a = Region(begin(4217, None, Some(Belt::Boreal)));
        let b = Region(begin(19775, None, Some(Belt::Boreal)));
        for lat in [-89., -35., 0., 60., 89.] {
            for x in [-WIDTH / 2, -WIDTH / 4, 0, WIDTH / 4, WIDTH / 2 - 50] {
                let p = IVec2::new(x, parallel_of(a, lat));
                let (u, v) = spot(a, p);
                assert!(((u - 0.5) * WIDTH as f32 - x as f32).abs() < 4.);
                assert!((90. - v * 180. - lat).abs() < 0.001);
                assert_eq!(spot(a, p + IVec2::X * WIDTH), (u, v));
            }
        }
        let water = |seed| {
            let img = preview(seed, 96).image;
            img.data
                .unwrap()
                .chunks_exact(4)
                .map(|p| p[2] > p[1] && p[2] > p[0])
                .collect::<Vec<_>>()
        };
        let first = water(a.0);
        assert!(first.contains(&false) && first.contains(&true));
        assert_ne!(first, water(b.0));
    }
}

#[cfg(test)]
#[test]
#[ignore = "draws the maps of a few new worlds"]
fn draw() {
    use crate::realm::{Belt, begin};
    for k in 0..8_u64 {
        let belt = Belt::ALL[(k as usize * 2 + 1) % 5];
        let seed = begin(5000 + k * 7717, None, Some(belt));
        let t = std::time::Instant::now();
        let g = Globe::new(Region(seed));
        let made = t.elapsed();
        let cities = g.plates.unwrap().cities();
        let all = t.elapsed();
        let img = raster(Region(seed), 1024);
        let rgba = img.data.as_ref().unwrap();
        let mut out = b"P6 1024 512 255\n".to_vec();
        out.extend(rgba.chunks(4).flat_map(|c| [c[0], c[1], c[2]]));
        std::fs::write(format!("../../../tmp/dunia-{k}.ppm"), out).unwrap();
        let mut per = std::collections::BTreeMap::new();
        for c in cities {
            *per.entry(c.continent).or_insert(0) += 1;
        }
        let mut land = 0;
        for j in 0..90 {
            for i in 0..180 {
                let p = g.province(
                    (i - 90) * (WIDTH / 180),
                    parallel_of(Region(seed), 89. - 2. * j as f32),
                );
                land += i32::from(p.bed > 0.);
            }
        }
        println!(
            "D {k} {belt:?} {made:?} {all:?} {:?} land {} % cities {per:?} {:?}",
            t.elapsed(),
            land / 162,
            cities
                .iter()
                .step_by(97)
                .map(|c| (c.name.as_str(), c.culture))
                .collect::<Vec<_>>()
        );
    }
}
