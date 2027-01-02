//! Detached survey camera. Only the renderer follows this eye. The player's
//! rig, floating origin, travel log and simulation coordinates stay independent.
use super::*;
use bevy::input::InputSystem;
use bevy::ui::UiSystem;
use bevy::window::PrimaryWindow;

pub(crate) struct DebugFlight;

impl Plugin for DebugFlight {
    fn build(&self, app: &mut App) {
        app.init_resource::<ParkedKeys>()
            .add_systems(
                PreUpdate,
                (
                    input,
                    planet::atlas::survey::show.run_if(resource_exists::<Assets<Image>>),
                )
                    .chain()
                    .after(InputSystem)
                    .after(UiSystem::Focus)
                    .before(biome::cycle),
            )
            .add_systems(Update, readout)
            .add_systems(Last, restore_keys);
    }
}

// These are camera controls in metres per second, independent of game speed.
const CRUISE: f32 = 2. * terrain::SIDE as f32;
const BOOST: f32 = 8.;

pub(super) struct Flight {
    eye: Vec3,
    floor: f32,
    yaw: f32,
    pitch: f32,
    steps: f32,
    speed: f32,
    rapid: bool,
    // Keep the local mesh coordinates small even a continent away. This
    // snapshot belongs to rendering only and is never written to a save.
    remote: Option<Box<direct::Control>>,
    map_wheel: f32,
    exact_click: bool,
}

impl Flight {
    fn start(target: Vec3, facing: Vec3) -> Self {
        let forward = facing.with_y(0.).try_normalize().unwrap_or(Vec3::NEG_Z);
        let eye = target + (Vec3::Y - forward) * CRUISE;
        Self {
            eye,
            floor: target.y,
            yaw: (-forward.x).atan2(-forward.z),
            pitch: std::f32::consts::FRAC_PI_4,
            steps: 0.,
            speed: CRUISE,
            rapid: false,
            remote: None,
            map_wheel: 0.,
            exact_click: false,
        }
    }

    pub(super) fn ground(&self) -> Vec3 {
        self.eye.with_y(self.floor)
    }

    pub(super) fn transform(&self) -> Transform {
        Transform::from_translation(self.eye)
            .with_rotation(Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch))
    }

    pub(super) fn lens(&self, projection: &mut Projection, far: f32) {
        let aspect_ratio = match projection {
            Projection::Perspective(p) => p.aspect_ratio,
            _ => 1.,
        };
        *projection = Projection::Perspective(PerspectiveProjection {
            fov: 65_f32.to_radians(),
            near: 0.1,
            far,
            aspect_ratio,
        });
    }

    fn steer(&mut self, keys: &ButtonInput<KeyCode>, mouse: Vec2, wheel: f32, dt: f32) {
        use KeyCode::*;
        let axis = |a, b| (i32::from(keys.pressed(a)) - i32::from(keys.pressed(b))) as f32;
        self.yaw += axis(ArrowLeft, ArrowRight) * 1.8 * dt - mouse.x * 0.0026;
        self.pitch = (self.pitch + axis(ArrowDown, ArrowUp) * dt + mouse.y * 0.0021)
            .clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
        self.steps = (self.steps + wheel).clamp(-4., 2.);
        let boost = if keys.any_pressed([ShiftLeft, ShiftRight]) {
            BOOST
        } else {
            1.
        };
        self.speed = CRUISE * self.steps.exp2() * boost;
        // Remain steerable even when looking straight down at the streets.
        let travel = Vec3::new(axis(KeyD, KeyA), axis(KeyE, KeyQ), axis(KeyS, KeyW));
        self.rapid = self.speed >= CRUISE * 4. && travel.xz() != Vec2::ZERO;
        self.eye += Quat::from_rotation_y(self.yaw) * travel.normalize_or_zero() * self.speed * dt;
    }

    fn above_ground(&mut self, c: &direct::Control) {
        let c = self.remote.as_deref().unwrap_or(c);
        let pole = (planet::POLE / 10) as f32;
        let origin = c.origin.y as f32;
        self.eye.z = self.eye.z.clamp(-pole - origin, pole - origin);
        self.floor = c.floor(self.eye.x, self.eye.z, true);
        self.eye.y = self
            .eye
            .y
            .clamp(self.floor + 0.5, self.floor + daylight::SKY_RADIUS);
    }

    fn jump(&mut self, c: &direct::Control, at: IVec2) {
        let at = IVec2::new(
            planet::wrap(at.x),
            at.y.clamp(-planet::POLE / 10, planet::POLE / 10),
        );
        let origin = if at.abs().max_element() < 512 {
            IVec2::ZERO
        } else {
            // Align the grid with the 128 m mountain rings. Keep remote
            // terrain beyond the fixed decorations around the player.
            at.div_euclid(IVec2::splat(512)) * 512 - IVec2::new(32_768, 0)
        };
        self.remote = (origin != c.origin).then(|| {
            let mut land = Box::new(landscape::snapshot(c));
            land.origin = origin;
            land.fast = 0;
            land
        });
        let local = (at - origin).as_vec2();
        let land = self.remote.as_deref().unwrap_or(c);
        self.floor = land.floor(local.x, local.y, true);
        self.eye = Vec3::new(local.x, self.floor + 3. * CRUISE, local.y);
        self.pitch = std::f32::consts::FRAC_PI_2;
        self.yaw = 0.;
        self.rapid = false;
    }
}

impl View {
    /// Only visual systems use this origin. Navigation, saves, NPCs and
    /// discovery always use the original gameplay resource.
    pub(crate) fn render_land<'a>(
        view: Option<&'a Self>,
        player: &'a direct::Control,
    ) -> &'a direct::Control {
        view.and_then(|v| v.flight.as_ref())
            .and_then(|f| f.remote.as_deref())
            .unwrap_or(player)
    }

    pub(crate) fn map_input(&self) -> (f32, bool) {
        self.flight
            .as_ref()
            .map_or((0., false), |f| (f.map_wheel, f.exact_click))
    }

    pub(crate) fn jump(&mut self, c: &direct::Control, at: IVec2) {
        if let Some(flight) = &mut self.flight {
            flight.jump(c, at);
            self.chart = false;
        }
    }

    pub(crate) fn surveying(&self) -> bool {
        self.chart || self.flight.is_some()
    }

    pub(crate) fn rapid_flight(&self) -> bool {
        self.flight.as_ref().is_some_and(|f| f.rapid) && !self.chart
    }

    pub(crate) fn flight_eye(&self) -> Option<Vec3> {
        self.flight.as_ref().map(|f| f.eye)
    }
}

/// Park held keys until the end of the frame. Resetting them every frame
/// would make a continuous flight depend on the keyboard repeat rate.
#[derive(Default, Resource)]
struct ParkedKeys(Option<ButtonInput<KeyCode>>);

fn restore_keys(mut parked: ResMut<ParkedKeys>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    if let Some(held) = parked.0.take() {
        *keys = held;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn input(
    mut view: ResMut<View>,
    mut parked: ResMut<ParkedKeys>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: Option<ResMut<ButtonInput<MouseButton>>>,
    mut motion: Option<ResMut<AccumulatedMouseMotion>>,
    mut scroll: Option<ResMut<AccumulatedMouseScroll>>,
    time: Res<Time>,
    real: Option<Res<Time<Real>>>,
    rig: Res<CameraRig>,
    control: Res<direct::Control>,
    camera: Query<&Transform, water_view::mirror::MainCamera>,
    window: Query<&Window, With<PrimaryWindow>>,
    page: Query<(), With<planet::atlas::journal::Page>>,
    buttons: Query<&Interaction, (With<overlay::MapToggle>, Changed<Interaction>)>,
    (talk, editor, planner, settings, creation, inventory, blade): (
        Option<Res<talk::Talk>>,
        Option<Res<studio::Editor>>,
        Option<Res<build::Planner>>,
        Option<Res<settings::Settings>>,
        Option<Res<creation::Creation>>,
        Option<Res<inventory::Inventory>>,
        Option<Res<talk::blade::Blade>>,
    ),
) {
    use KeyCode::*;
    let reading = view.chart || !page.is_empty();
    let toggle = keys.just_pressed(F10) && keys.any_pressed([ControlLeft, ControlRight]);
    let map = keys.just_pressed(KeyM)
        || keys.just_pressed(Slash)
        || buttons.iter().any(|i| *i == Interaction::Pressed);
    if !reading && view.flight.is_none() && !toggle && !map {
        return;
    }
    if talk.is_some_and(|t| t.session.is_some())
        || editor.is_some_and(|e| e.open)
        || planner.is_some_and(|p| p.open)
        || settings.is_some_and(|s| s.open)
        || creation.is_some_and(|c| c.open || c.sculpting())
        || inventory.is_some_and(|i| i.busy())
        || blade.is_some_and(|b| b.menu.is_some())
    {
        view.chart = false;
        view.flight = None;
        return;
    }
    let escape = keys.just_pressed(Escape);
    view.chart = if reading { !map && !escape } else { map };
    let wheel = scroll.as_ref().map_or(0., |s| match s.unit {
        MouseScrollUnit::Line => s.delta.y,
        MouseScrollUnit::Pixel => s.delta.y / 40.,
    });
    if let Some(flight) = &mut view.flight {
        flight.map_wheel = wheel;
        flight.exact_click = mouse
            .as_ref()
            .is_some_and(|m| m.just_pressed(MouseButton::Right));
        if let Some(land) = &mut flight.remote {
            land.water.clock = control.water.clock;
            land.water.history = control.water.history;
            land.water.lag = control.water.lag;
        }
    }
    if !reading && !view.chart {
        let focused = window.single().ok().is_none_or(|w| w.focused);
        let entering = view.flight.is_none();
        if !focused || control.cave.is_some() || (!entering && (toggle || escape)) {
            view.flight = None;
        } else if toggle || !entering {
            if entering {
                let forward = camera.single().map_or(Vec3::NEG_Z, |t| *t.forward());
                view.survey = 0;
                view.flight = Some(Flight::start(rig.target, forward));
            }
            if let Some(flight) = &mut view.flight {
                let delta = motion
                    .as_ref()
                    .filter(|_| !entering)
                    .map_or(Vec2::ZERO, |m| m.delta);
                let dt = real
                    .as_deref()
                    .map_or_else(|| time.delta_secs(), Time::delta_secs);
                flight.steer(&keys, delta, wheel, dt.min(0.1));
                flight.above_ground(&control);
                parked.0 = Some(std::mem::take(&mut *keys));
            }
        } else {
            return;
        }
    }
    // UI focus has seen the click. No use, attack, player movement or zoom
    // may leak through the map or the frame that returns to gameplay.
    keys.reset_all();
    if let Some(m) = mouse.as_mut() {
        m.reset_all();
    }
    if let Some(m) = motion.as_mut() {
        m.delta = Vec2::ZERO;
    }
    if let Some(s) = scroll.as_mut() {
        s.delta = Vec2::ZERO;
    }
}

#[derive(Component)]
struct FlightText;

fn readout(
    mut commands: Commands,
    view: Res<View>,
    control: Res<direct::Control>,
    mut label: Query<(Entity, &mut Text), With<FlightText>>,
    mut last: Local<Option<(IVec2, i32, i32)>>,
) {
    use std::fmt::Write;
    let Some(f) = &view.flight else {
        if let Ok((entity, _)) = label.single_mut() {
            commands.entity(entity).try_despawn();
        }
        return;
    };
    let land = View::render_land(Some(&view), &control);
    let at = land.global(f.eye.x.round() as i32, f.eye.z.round() as i32);
    let high = (f.eye.y - f.floor).round() as i32;
    let speed = f.speed.round() as i32;
    let data = (at, high, speed);
    let print = |text: &mut String| {
        text.clear();
        let _ = write!(
            text,
            "TERBANG DEBUG    {speed} m/s    Tinggi {high} m    X {}    Z {}\nWASD bergerak   E naik   Q turun   Mouse melihat   Roda kecepatan   Shift cepat   M peta   Esc kembali",
            at.x, at.y
        );
    };
    if let Ok((_, mut text)) = label.single_mut() {
        if *last != Some(data) {
            print(&mut text.0);
        }
    } else {
        let mut text = String::with_capacity(224);
        print(&mut text);
        commands.spawn((
            FlightText,
            Text::new(text),
            TextFont::from_font_size(14.),
            TextColor(Color::WHITE),
            BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.85)),
            GlobalZIndex(1200),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(12.),
                bottom: Val::Px(12.),
                padding: UiRect::all(Val::Px(8.)),
                ..default()
            },
        ));
    }
    *last = Some(data);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{direct_app, frame, keys, where_is};
    use KeyCode::*;

    fn app() -> App {
        let mut app = direct_app();
        app.add_plugins(DebugFlight)
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<AccumulatedMouseScroll>();
        app
    }

    #[test]
    fn flying_moves_the_lens_and_streaming_but_not_the_actor_or_zoom() {
        let mut app = app();
        frame(&mut app, 16);
        let origin = where_is(&app, 0);
        let distance = app.world().resource::<CameraRig>().distance;
        let lens = |app: &mut App| {
            let world = app.world_mut();
            *world
                .query_filtered::<&Transform, water_view::mirror::MainCamera>()
                .single(world)
                .unwrap()
        };
        let before = lens(&mut app);
        keys(&mut app, &[ControlLeft, F10], 16);
        let start = lens(&mut app);
        assert!(start.translation.y > before.translation.y);
        app.world_mut()
            .resource_mut::<AccumulatedMouseScroll>()
            .delta
            .y = 2.;
        app.world_mut()
            .resource_mut::<AccumulatedMouseMotion>()
            .delta
            .x = 20.;
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        for key in [KeyW, ShiftRight] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
        }
        frame(&mut app, 100);
        let a = lens(&mut app);
        assert_ne!(start.rotation, a.rotation);
        assert!(
            !app.world()
                .resource::<ButtonInput<MouseButton>>()
                .pressed(MouseButton::Left)
        );
        assert!(app.world().resource::<View>().rapid_flight());
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        frame(&mut app, 100);
        let b = lens(&mut app);
        assert!((a.translation.xz().distance(b.translation.xz()) - 102.4).abs() < 0.01);
        let rig = app.world().resource::<CameraRig>();
        let view = app.world().resource::<View>();
        assert_eq!(rig.distance, distance);
        assert_eq!(
            terrain::focus(rig, Some(view)),
            terrain::chunk(b.translation.x, b.translation.z)
        );
        assert_ne!(terrain::focus(rig, Some(view)), terrain::focus(rig, None));
        keys(&mut app, &[Escape], 500);
        assert_eq!(where_is(&app, 0), origin);
        assert!(app.world().resource::<View>().flight_eye().is_none());
        assert_eq!(lens(&mut app), before);
        keys(&mut app, &[KeyD], 500);
        assert_ne!(where_is(&app, 0), origin);
    }

    #[test]
    fn remote_jumps_keep_the_actor_and_gameplay_origin_at_home() {
        let mut app = app();
        let actor = where_is(&app, 0);
        let origin = app.world().resource::<direct::Control>().origin;
        keys(&mut app, &[ControlLeft, F10], 16);
        for target in [
            IVec2::new(planet::WIDTH / 2 - 14, -6_580_135),
            IVec2::new(-16_573_127, 4_145_623),
            IVec2::ZERO,
        ] {
            keys(&mut app, &[KeyM], 16);
            app.world_mut().resource_scope(|w, mut view: Mut<View>| {
                assert!(view.chart);
                view.jump(w.resource::<direct::Control>(), target);
                assert!(!view.chart);
            });
            frame(&mut app, 16);
            let control = app.world().resource::<direct::Control>();
            let view = app.world().resource::<View>();
            let eye = view.flight_eye().unwrap();
            let land = View::render_land(Some(view), control);
            assert_eq!(land.global(eye.x as i32, eye.z as i32), target);
            assert_eq!(eye.y, land.floor(eye.x, eye.z, true) + 3. * CRUISE);
            assert_eq!(control.origin, origin);
            assert_eq!(where_is(&app, 0), actor);
            keys(&mut app, &[KeyD], 16);
            let moved = app.world().resource::<View>().flight_eye().unwrap();
            assert!((moved.x - eye.x - CRUISE * 0.016).abs() < 0.005);
        }
        keys(&mut app, &[Escape], 16);
        assert!(app.world().resource::<View>().flight_eye().is_none());
        assert_eq!(where_is(&app, 0), actor);
    }

    #[test]
    fn vertical_controls_diagonals_and_top_down_flight_are_time_based() {
        let mut f = Flight::start(Vec3::ZERO, Vec3::NEG_Y);
        let start = f.eye;
        let mut held = ButtonInput::default();
        held.press(KeyW);
        held.press(KeyD);
        f.steer(&held, Vec2::Y * 1e4, 0., 0.5);
        assert!((f.eye.distance(start) - CRUISE * 0.5).abs() < 1e-4);
        assert!(f.transform().forward().y < -0.999);
        held.reset_all();
        held.press(KeyE);
        f.steer(&held, Vec2::ZERO, 0., 1.);
        assert_eq!(f.eye.y, start.y + CRUISE);
        held.reset_all();
        held.press(KeyQ);
        f.steer(&held, Vec2::ZERO, 0., 1.);
        assert_eq!(f.eye.y, start.y);
        assert!(!f.rapid);
    }

    #[test]
    fn scenery_and_the_build_planner_keep_their_own_shortcuts() {
        let mut app = app();
        keys(&mut app, &[F10], 16);
        assert_eq!(app.world().resource::<View>().survey, 1);
        app.world_mut().resource_mut::<build::Planner>().open = true;
        keys(&mut app, &[KeyM], 16);
        assert!(!app.world().resource::<View>().chart);
        keys(&mut app, &[ControlRight, F10], 16);
        assert!(app.world().resource::<View>().flight_eye().is_none());
    }

    #[test]
    fn rapid_crossings_restore_full_detail_at_the_stop_and_back_home() {
        bevy::tasks::AsyncComputeTaskPool::get_or_init(default);
        let mut app = App::new();
        app.add_plugins(DebugFlight)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time>()
            .init_resource::<View>()
            .init_resource::<direct::Control>()
            .init_resource::<landscape::Chunks>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<breeze::Foliage>>()
            .insert_resource(CameraRig {
                target: Vec3::ZERO,
                distance: 19.,
            })
            .add_systems(Update, landscape::stream);
        let grid = |app: &App, count: usize, focus| {
            let chunks = app.world().resource::<landscape::Chunks>();
            assert_eq!(chunks.live.len(), count);
            assert!(chunks.live.contains_key(&focus));
        };
        keys(&mut app, &[ControlLeft, F10], 16);
        for _ in 0..6 {
            keys(&mut app, &[KeyW, ShiftLeft], 100);
            let view = app.world().resource::<View>();
            let focus = terrain::focus(app.world().resource::<CameraRig>(), Some(view));
            grid(&app, 9, daylight::peaks::anchor(focus));
        }
        keys(&mut app, &[], 16);
        let view = app.world().resource::<View>();
        let stop = terrain::focus(app.world().resource::<CameraRig>(), Some(view));
        assert_ne!(stop, (0, 0));
        grid(&app, 25, stop);
        keys(&mut app, &[Escape], 16);
        grid(&app, 25, (0, 0));
    }
}
