//! The atlas is a view of the same geographic samples used under the player.
//! It runs once per seed on demand. The marker is a separate UI element.
use super::{
    POLE, WIDTH,
    continents::{Globe, Province},
    latitude_in, longitude, parallel_of,
    plates::City,
    wrap,
};
use crate::{
    CameraRig,
    biome::Zone,
    creation, direct,
    terrain::{self, Region, smooth},
};
use bevy::{
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use chronicles_mind::standing::Standing;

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

fn raster(region: Region, width: usize) -> Image {
    let height = width / 2;
    let globe = Globe::new(region);
    // Global cell centres avoid counting the wrapping meridian twice.
    let rows: Vec<usize> = (0..height).collect();
    let pixels = crate::landscape::parallel(&rows, |&j| {
        let lat = 90. - (j as f32 + 0.5) * 180. / height as f32;
        let v = parallel_of(region, lat);
        (0..width)
            .map(|i| {
                let x =
                    ((2 * i + 1) as i64 * i64::from(WIDTH) / (2 * width) as i64) as i32 - WIDTH / 2;
                globe.province(x, v)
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
    mark(&globe, &mut rgba, width);
    Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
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
fn spot(region: Region, p: IVec2) -> (f32, f32) {
    (
        0.5 + wrap(p.x) as f32 / WIDTH as f32,
        0.5 - latitude_in(region, p.y) / 180.,
    )
}

// Offline diagnostic also works on a machine without a GPU.
pub(crate) fn export(path: String) {
    let region = terrain::land();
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
    here: Option<(u64, i32, i32)>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: Local<Panel>,
    mut images: ResMut<Assets<Image>>,
    mut root: Query<(Entity, &mut Visibility), With<Frame>>,
    mut pin: Query<&mut Node, With<Pin>>,
    mut caption: Query<&mut Text, With<Caption>>,
    control: Option<Res<direct::Control>>,
    rig: Option<Res<CameraRig>>,
    creation: Res<creation::Creation>,
) {
    static PREVIEW: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let capture = *PREVIEW.get_or_init(|| {
        terrain::solo()
            && std::env::args().any(|a| a == "--capture-004")
            && std::env::args().any(|a| a == "--atlas-004")
    });
    let toggle = keys.just_pressed(KeyCode::Slash) || (capture && state.open.is_none());
    if !toggle && state.open.is_none() {
        return;
    }
    let seed = if creation.open {
        creation::parse_seed_text(&creation.seed_text)
    } else {
        terrain::land().0
    };
    if let Some(active) = state.open {
        if toggle || active != seed || keys.just_pressed(KeyCode::Escape) {
            if let Ok((id, _)) = root.single_mut() {
                commands.entity(id).try_despawn();
            }
            state.open = None;
            state.here = None;
            state.worker = None;
            return;
        }
    } else if toggle {
        state.open = Some(seed);
    }
    if !state.image.as_ref().is_some_and(|(s, _)| *s == seed) {
        if state.worker.is_none() {
            state.worker = Some((
                seed,
                AsyncComputeTaskPool::get().spawn(async move { raster(Region(seed), 1024) }),
            ));
        }
        let Some((s, task)) = state.worker.as_mut() else {
            return;
        };
        if *s != seed {
            state.worker = None;
            return;
        }
        let Some(img) = block_on(poll_once(task)) else {
            return;
        };
        state.image = Some((seed, images.add(img)));
        state.worker = None;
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
                BackgroundColor(Color::srgba(0.016, 0.038, 0.052, 0.95)),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new(format!("ATLAS DUNIA   |   {seed}   |   40.075 km")),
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
                            max_width: Val::Vh(142.),
                            aspect_ratio: Some(2.),
                            ..default()
                        },
                    ))
                    .with_children(|map| {
                        // The seats of the emperors, by name.
                        let region = Region(seed);
                        let all = Globe::new(region).plates.map_or(&[][..], |p| p.cities());
                        for c in all.iter().filter(|c| c.standing == Standing::Capital) {
                            let (x, y) = spot(region, c.at);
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
                                    left: Val::Percent(100. * x + 0.6),
                                    top: Val::Percent(100. * y - 1.2),
                                    ..default()
                                },
                            ));
                        }
                        map.spawn((
                            Pin,
                            Node {
                                position_type: PositionType::Absolute,
                                width: Val::Px(13.),
                                height: Val::Px(13.),
                                left: Val::Percent(50.),
                                top: Val::Percent(50.),
                                margin: UiRect::all(Val::Px(-6.5)),
                                border: UiRect::all(Val::Px(2.)),
                                ..default()
                            },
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
                    Text::new("Utara di atas   |   [.]  Petunjuk gua   |   /  Tutup atlas"),
                    TextFont {
                        font_size: 14.,
                        ..default()
                    },
                    TextColor(Color::srgb(0.72, 0.82, 0.84)),
                ));
            });
        return;
    }
    let p = if creation.open {
        IVec2::ZERO
    } else if let (Some(c), Some(r)) = (control, rig) {
        c.global(r.target.x.round() as i32, r.target.z.round() as i32)
    } else {
        IVec2::ZERO
    };
    let stamp = (seed, p.x.div_euclid(32), p.y.div_euclid(32));
    if state.here == Some(stamp) {
        return;
    }
    state.here = Some(stamp);
    if let Ok(mut style) = pin.single_mut() {
        let (x, y) = spot(Region(seed), p);
        style.left = Val::Percent(100. * x);
        style.top = Val::Percent(100. * y);
    }
    if let Ok(mut caption) = caption.single_mut() {
        let g = Globe::new(Region(seed));
        let s = g.sample(p.x, p.y);
        let title = if creation.open {
            "Titik awal"
        } else {
            "Posisi pemain"
        };
        let biome = if !creation.open && super::site(p.x, p.y).ocean {
            "Samudra"
        } else {
            s.climate().zone().name()
        };
        let arch = if s.islands > 0.45 {
            "Kepulauan   |   "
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
            "{title}    lat {:.4}    lon {:.4}   |   {arch}{biome}{near}",
            latitude_in(Region(seed), p.y),
            longitude(p.x),
            near = near.unwrap_or_default()
        );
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
