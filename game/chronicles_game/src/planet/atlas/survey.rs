//! Complete atlas for the detached camera. No access to the traveller's journal.
use super::*;
use crate::{country, direct, viewpoint};
use bevy::ui::{FocusPolicy, RelativeCursorPosition};
use std::fmt::Write;

const WIDTH_PX: usize = 1024;
const SIZE: Vec2 = Vec2::new(WIDTH_PX as f32, (WIDTH_PX / 2) as f32);

fn world_at(region: Region, uv: Vec2) -> IVec2 {
    let x = ((f64::from(uv.x) - 0.5) * f64::from(WIDTH)).round() as i32;
    let lat = 90. - uv.y.clamp(0., 1.) * 180.;
    IVec2::new(
        wrap(x),
        parallel_of(region, lat).clamp(-POLE / 10, POLE / 10),
    )
}

#[derive(Clone, Copy)]
struct Place {
    uv: Vec2,
    city: Option<(usize, &'static City)>,
}

impl Place {
    fn catalog(globe: Globe) -> Vec<Self> {
        let cities = globe.plates.map_or(&[][..], Plates::cities);
        let mut places = Vec::with_capacity(cities.len() + 1);
        for (i, city) in cities.iter().enumerate() {
            places.push(Self {
                uv: spot(globe.region, city.at).into(),
                city: Some((i, city)),
            });
        }
        // The starting settlement is deliberately absent from Plates::cities.
        places.push(Self {
            uv: spot(globe.region, IVec2::ZERO).into(),
            city: None,
        });
        places.sort_unstable_by(|a, b| a.uv.x.total_cmp(&b.uv.x));
        places
    }

    fn label(self) -> &'static str {
        self.city.map_or("Titik awal", |(_, c)| c.name.as_str())
    }

    fn style(self) -> (i32, [u8; 4]) {
        match self.city {
            None => (4, [58, 249, 231, 255]),
            Some((_, c)) if c.standing == Standing::Capital => (3, [255, 83, 54, 255]),
            Some((_, c)) if c.standing >= Standing::City => (2, [255, 202, 89, 255]),
            _ => (1, [255, 245, 219, 255]),
        }
    }
}

#[derive(Clone, Copy)]
struct Crop {
    start: Vec2,
    span: f32,
}

impl Default for Crop {
    fn default() -> Self {
        Self {
            start: Vec2::ZERO,
            span: 1.,
        }
    }
}

impl Crop {
    fn point(self, cursor: Vec2) -> Vec2 {
        self.start + cursor * self.span
    }

    fn zoom(&mut self, cursor: Vec2, wheel: f32) -> bool {
        let next = (self.span * (-wheel).exp2()).clamp(1. / 32., 1.);
        if next == self.span {
            return false;
        }
        self.start = (self.point(cursor) - cursor * next).clamp(Vec2::ZERO, Vec2::splat(1. - next));
        self.span = next;
        true
    }

    fn pixel(self, uv: Vec2) -> Vec2 {
        (uv - self.start) * SIZE / self.span
    }

    fn pick(self, places: &[Place], uv: Vec2) -> Option<Place> {
        // Reject the other longitudes before doing a distance test. Picking
        // and painting share the same coordinates at every window scale.
        let radius = 5. * self.span / SIZE.x;
        let first = places.partition_point(|p| p.uv.x < uv.x - radius);
        let mut nearest = None;
        let mut best = f32::INFINITY;
        for &p in &places[first..] {
            if p.uv.x > uv.x + radius {
                break;
            }
            let d = self.pixel(p.uv).distance_squared(self.pixel(uv));
            if d <= (p.style().0 as f32 + 1.).powi(2) && d < best {
                best = d;
                nearest = Some(p);
            }
        }
        nearest
    }

    fn destination(
        self,
        region: Region,
        places: &[Place],
        cursor: Vec2,
        exact: bool,
    ) -> (IVec2, Option<Place>) {
        let uv = self.point(cursor);
        let hit = if exact { None } else { self.pick(places, uv) };
        let target = hit.map_or_else(
            || world_at(region, uv),
            |p| p.city.map_or(IVec2::ZERO, |(_, c)| c.at),
        );
        (target, hit)
    }

    fn paint(self, places: &[Place], eye: Vec2, image: &mut Image) {
        let pixels = image
            .data
            .as_mut()
            .expect("survey markers are generated on the CPU");
        pixels.fill(0);
        let mut dot = |uv: Vec2, r: i32, ink: [u8; 4], ring: bool| {
            let at = self.pixel(uv).floor().as_ivec2();
            let (w, h) = (SIZE.x as i32, SIZE.y as i32);
            if at.x < -r || at.y < -r || at.x >= w + r || at.y >= h + r {
                return;
            }
            for y in (at.y - r - 1).max(0)..=(at.y + r + 1).min(h - 1) {
                for x in (at.x - r - 1).max(0)..=(at.x + r + 1).min(w - 1) {
                    let d = (at.x - x).pow(2) + (at.y - y).pow(2);
                    if d > (r + 1).pow(2) || ring && d < (r - 2).pow(2) {
                        continue;
                    }
                    let offset = (y as usize * WIDTH_PX + x as usize) * 4;
                    let color = if d > r * r { [32, 24, 18, 248] } else { ink };
                    pixels[offset..offset + 4].copy_from_slice(&color);
                }
            }
        };
        for place in places {
            let (r, ink) = place.style();
            dot(place.uv, r, ink, false);
        }
        dot(eye, 8, [255, 255, 255, 255], true);
    }
}

#[derive(Component)]
pub(crate) struct Panel;
#[derive(Component)]
pub(crate) struct Status;
#[derive(Component)]
pub(crate) struct Map;

struct Sheet {
    terrain: Handle<Image>,
    marks: Handle<Image>,
    places: Vec<Place>,
}

#[derive(Default)]
pub(crate) struct Survey {
    seed: Option<u64>,
    sheet: Option<Sheet>,
    loading: Option<Task<(Image, Vec<Place>)>>,
    destination: Option<Task<Option<IVec2>>>,
    crop: Crop,
    last: Option<Vec2>,
}

fn draw(commands: &mut Commands, sheet: &Sheet) {
    commands.spawn((
        Panel, GlobalZIndex(1500), FocusPolicy::Block,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.), height: Val::Percent(100.),
            align_items: AlignItems::Center, justify_content: JustifyContent::Center,
            flex_direction: FlexDirection::Column, row_gap: Val::Px(10.),
            ..default()
        },
        BackgroundColor(Color::srgb(0.014, 0.035, 0.048)),
    )).with_children(|panel| {
        panel.spawn((
            Text::new(format!("ATLAS DUNIA    /    TERBANG DEBUG       •       {} permukiman dan titik awal", sheet.places.len() - 1)),
            TextFont::from_font_size(18.), TextColor(Color::srgb(0.95, 0.85, 0.62)),
        ));
        panel.spawn((
            Map, Button, RelativeCursorPosition::default(),
            ImageNode::new(sheet.terrain.clone()),
            Node { width: Val::Vw(90.), max_width: Val::Vh(138.), aspect_ratio: Some(2.), ..default() },
        )).with_child((
            ImageNode::new(sheet.marks.clone()), FocusPolicy::Pass,
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), ..default() },
        ));
        panel.spawn((Status, Text::new(String::with_capacity(192)), TextFont::from_font_size(16.)));
        panel.spawn((
            Text::new("Lingkaran = kamera    |    Toska = awal    |    Merah = ibu kota    |    Emas = kota    |    Krem = permukiman"),
            TextFont::from_font_size(14.), TextColor(Color::srgb(0.93, 0.82, 0.59)),
        ));
        panel.spawn((
            Text::new("Klik kiri untuk teleport    |    Klik kanan untuk titik persis    |    Roda untuk zoom    |    M / Esc untuk kembali"),
            TextFont::from_font_size(14.), TextColor(Color::srgb(0.72, 0.82, 0.84)),
        ));
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    mut commands: Commands,
    mut view: ResMut<viewpoint::View>,
    control: Res<direct::Control>,
    mut state: Local<Survey>,
    mut images: ResMut<Assets<Image>>,
    root: Query<Entity, With<Panel>>,
    mut map: Query<(&RelativeCursorPosition, Ref<Interaction>, &mut ImageNode), With<Map>>,
    mut label: Query<&mut Text, With<Status>>,
) {
    let state = &mut *state;
    let close = |commands: &mut Commands| {
        if let Ok(e) = root.single() {
            commands.entity(e).try_despawn();
        }
    };
    let Some(eye) = view.flight_eye().filter(|_| view.chart) else {
        if !root.is_empty() {
            close(&mut commands);
        }
        state.destination = None;
        return;
    };
    let region = terrain::land();
    let seed = region.0;
    if state.seed != Some(seed) {
        close(&mut commands);
        *state = Survey {
            seed: Some(seed),
            ..default()
        };
    }
    if state.sheet.is_none() {
        let task = state.loading.get_or_insert_with(|| {
            AsyncComputeTaskPool::get_or_init(default).spawn(async move {
                let globe = Globe::new(region);
                let pixels = relief(region, WIDTH_PX, |x, z| globe.province(x, z));
                (chart(WIDTH_PX, pixels), Place::catalog(globe))
            })
        });
        if let Some((image, places)) = block_on(poll_once(task)) {
            state.loading = None;
            state.sheet = Some(Sheet {
                terrain: images.add(image),
                marks: images.add(chart(WIDTH_PX, vec![0; WIDTH_PX * WIDTH_PX * 2])),
                places,
            });
            close(&mut commands);
        } else if root.is_empty() {
            commands
                .spawn((
                    Panel,
                    GlobalZIndex(1500),
                    FocusPolicy::Block,
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.),
                        height: Val::Percent(100.),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.014, 0.035, 0.048, 0.90)),
                ))
                .with_child(Text::new(
                    "Memetakan benua dan kota...     Esc untuk kembali",
                ));
        }
        return;
    }
    let sheet = state.sheet.as_ref().unwrap();
    let land = viewpoint::View::render_land(Some(&view), &control);
    let at = land.global(eye.x.round() as i32, eye.z.round() as i32);
    let pin = Vec2::from(spot(region, at));
    if root.is_empty() {
        state.crop = Crop::default();
        state.last = None;
        if let Some(image) = images.get_mut(&sheet.marks) {
            state.crop.paint(&sheet.places, pin, image);
        }
        draw(&mut commands, sheet);
        return;
    }
    let Ok(mut text) = label.single_mut() else {
        return;
    };
    if let Some(task) = state.destination.as_mut() {
        if let Some(result) = block_on(poll_once(task)) {
            state.destination = None;
            if let Some(target) = result {
                view.jump(&control, target);
                close(&mut commands);
            } else {
                text.0.clear();
                text.0.push_str("Kota tidak tersedia. Pilih tujuan lain.");
            }
        }
        return;
    }
    let Ok((pointer, press, mut image)) = map.single_mut() else {
        return;
    };
    let Some(cursor) = pointer.normalized.filter(|_| pointer.mouse_over()) else {
        if state.last.take().is_some() || text.0.is_empty() {
            text.0.clear();
            text.0
                .push_str("Arahkan kursor ke penanda untuk melihat nama dan jenis permukiman");
        }
        return;
    };
    let (wheel, exact) = view.map_input();
    let click = exact || press.is_changed() && *press == Interaction::Pressed;
    if !click && wheel == 0. && state.last == Some(cursor) {
        return;
    }
    state.last = Some(cursor);
    let crop = &mut state.crop;
    if wheel != 0. && crop.zoom(cursor, wheel) {
        image.rect = Some(Rect::from_corners(
            crop.start * SIZE,
            crop.point(Vec2::ONE) * SIZE,
        ));
        if let Some(marks) = images.get_mut(&sheet.marks) {
            crop.paint(&sheet.places, pin, marks);
        }
    }
    let (target, hit) = crop.destination(region, &sheet.places, cursor, exact);
    text.0.clear();
    if let Some(place) = hit {
        text.0.push_str(place.label());
        if let Some((_, c)) = place.city {
            let _ = write!(
                text.0,
                "  ·  {}",
                c.standing.name().get(chronicles_mind::lang::Lang::Id)
            );
        }
    } else {
        text.0.push_str("Titik peta");
    }
    let _ = write!(
        text.0,
        "     |     {:.3}°  {:.3}°     |     {:.1}×",
        latitude_in(region, target.y),
        longitude(target.x),
        crop.span.recip()
    );
    if !click {
        return;
    }
    if let Some((index, _)) = hit.and_then(|p| p.city) {
        state.destination = Some(
            AsyncComputeTaskPool::get().spawn(async move { country::survey_city(seed, index) }),
        );
        text.0.push_str("     |     Menyiapkan kota...");
    } else {
        view.jump(&control, target);
        close(&mut commands);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_follows_the_cursor_and_clicks_invert_the_world_projection() {
        let region = Region(realm::begin(4217, None, Some(realm::Belt::Boreal)));
        let mut crop = Crop::default();
        for p in [
            IVec2::new(-WIDTH / 2, -POLE / 10),
            IVec2::ZERO,
            IVec2::new(5_314_231, -4_427_215),
            IVec2::new(WIDTH / 2 - 16, POLE / 10),
        ] {
            let cursor = Vec2::from(spot(region, p));
            assert!(crop.zoom(cursor, 10.));
            assert_eq!(crop.span, 1. / 32.);
            assert!(!crop.zoom(cursor, 1.));
            let (point, hit) = crop.destination(region, &[], cursor, false);
            assert!(hit.is_none());
            assert!(wrap(point.x - p.x).abs() <= 4);
            assert!((point.y - p.y).abs() <= 4);
            assert!(crop.zoom(cursor, -10.));
            assert_eq!(crop.start, Vec2::ZERO);
            assert_eq!(crop.span, 1.);
        }
        assert_eq!(
            world_at(region, Vec2::ONE),
            IVec2::new(-WIDTH / 2, POLE / 10)
        );
    }

    #[test]
    fn every_settlement_is_drawn_and_selectable_and_exact_click_skips_snapping() {
        let region = Region(realm::begin(4217, None, Some(realm::Belt::Boreal)));
        let globe = Globe::new(region);
        let cities = globe.plates.unwrap().cities();
        assert!(!cities.is_empty());
        let places = Place::catalog(globe);
        assert_eq!(places.len(), cities.len() + 1);
        let mut image = chart(WIDTH_PX, vec![0; WIDTH_PX * WIDTH_PX * 2]);
        let mut crop = Crop::default();
        let home = Vec2::from(spot(region, IVec2::ZERO));
        crop.paint(&places, home, &mut image);
        let pixels = image.data.unwrap();
        for (i, city) in cities.iter().enumerate() {
            let uv = Vec2::from(spot(region, city.at));
            let px = crop.pixel(uv).floor().as_uvec2();
            assert_ne!(
                pixels[(px.y as usize * WIDTH_PX + px.x as usize) * 4 + 3],
                0
            );
            let (at, place) = crop.destination(region, &places, uv, false);
            assert_eq!(at, city.at);
            assert_eq!(place.unwrap().city.unwrap().0, i);
        }
        crop.zoom(home, 3.);
        let beside = home + Vec2::X / SIZE.x;
        let (at, place) = crop.destination(region, &places, beside, false);
        assert_eq!(at, IVec2::ZERO);
        assert!(place.unwrap().city.is_none());
        let (exact, place) = crop.destination(region, &places, beside, true);
        assert!(place.is_none());
        assert_eq!(exact, world_at(region, crop.point(beside)));
        assert_ne!(exact, at);
    }
}
