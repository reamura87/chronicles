//! Neutral-light inspection of all eleven rigs without waiting for a region
//! to spawn. Each row is scaled for inspection, not for relative size.
use super::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::render::{camera::ScalingMode, mesh::MeshTag};

const TITLE: &str = "The Chronicles | Fauna    Tab - inspect    Arrows - turn    Esc - all    Space - walk    W - wind    S - calls    E - expression";

const OVERVIEW_HEIGHT: f32 = 7.65;

fn overview() -> Transform {
    Transform::from_xyz(0., 7.15, 23.).looking_at(Vec3::Y * 0.69, Vec3::Y)
}

pub(crate) fn run(capture: bool) {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: format!("{TITLE} / Calm"),
                    resolution: (1800_f32, 1200_f32).into(),
                    visible: !capture,
                    ..default()
                }),
                ..default()
            })
            .set(bevy::render::RenderPlugin {
                synchronous_pipeline_compilation: true,
                ..default()
            }),
    )
    .insert_resource(ClearColor(Color::srgb(0.8, 0.79, 0.74)))
    .insert_resource(AmbientLight {
        brightness: 460.,
        ..default()
    })
    .add_systems(Startup, setup);
    pose::install(&mut app);
    if capture {
        app.add_systems(Last, take);
    } else {
        soundscape::gallery_audio(&mut app);
        app.add_systems(Update, animate);
    }
    app.run();
}

fn take(mut commands: Commands, mut frame: Local<u32>, mut exit: EventWriter<AppExit>) {
    *frame += 1;
    if *frame == 12 {
        commands.spawn(Screenshot::primary_window()).observe(
            |shot: Trigger<ScreenshotCaptured>, mut exit: EventWriter<AppExit>| {
                save_to_disk(std::env::temp_dir().join("chronicles-fauna.png"))(shot);
                exit.write(AppExit::Success);
            },
        );
    }
    if *frame == 100 {
        exit.write(AppExit::error());
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut coats: ResMut<Assets<pose::Coat>>,
) {
    use Species::*;
    let mat = coats.add(pose::material(&mut images));
    let mut models = Vec::new();
    let samples = [
        (Deer, 0.88),
        (Tiger, 0.85),
        (Lion, 0.85),
        (Bear, 1.13),
        (Dog, 1.6),
        (Cat, 3.75),
        (Goat, 1.38),
        (Banteng, 0.84),
        (Chicken, 2.0),
        (Bird, 5.55),
        (Boar, 1.45),
    ];
    for (index, (species, scale)) in samples.into_iter().enumerate() {
        let raw = mesh::build_species(species, 0);
        let rig = raw.rig;
        let row = (index / 4) as f32;
        let x = (index % 4) as f32 - if index < 8 { 1.5 } else { 1. };
        let base = Transform::from_xyz(x * 2.78, 0., (row - 1.) * 7.6)
            .with_scale(Vec3::splat(scale))
            .with_rotation(Quat::from_rotation_y(if x > 0. {
                -0.84
            } else if index == 5 || index == 1 {
                0.77
            } else {
                1.04
            }));
        let mut add = |m: Handle<Mesh>, tf: Transform| {
            commands
                .spawn((
                    Mesh3d(m),
                    MeshMaterial3d(mat.clone()),
                    base * tf,
                    MeshTag::default(),
                ))
                .id()
        };
        let body = add(meshes.add(raw.body), Transform::IDENTITY);
        let head = add(
            meshes.add(raw.head),
            Transform::from_translation(rig.head_pivot),
        );
        let tail = add(
            meshes.add(raw.tail),
            Transform::from_translation(rig.tail_pivot),
        );
        let jaw = raw.jaw.map(|jaw| {
            add(
                meshes.add(jaw),
                Transform::from_translation(rig.head_pivot + Vec3::new(0., 0.095, 0.20))
                    .with_rotation(Quat::from_rotation_x(0.34)),
            )
        });
        let legs = raw.legs.map(|m| meshes.add(m));
        let feet = rig
            .leg_slots()
            .zip(&rig.leg_pivots)
            .map(|(slot, &pivot)| add(legs[slot].clone(), Transform::from_translation(pivot)))
            .collect();
        let wings = raw.wings.zip(rig.wing_pivots).map(|(wings, pivots)| {
            let mut add_wing = |wing: Mesh, i: usize| {
                let side = if i == 0 { -1. } else { 1. };
                add(
                    meshes.add(wing),
                    Transform::from_translation(pivots[i])
                        .with_rotation(motion::wing(species, side, 0., 0.)),
                )
            };
            let [left, right] = wings;
            [add_wing(left, 0), add_wing(right, 1)]
        });
        models.push(Model {
            species,
            rig,
            base,
            body,
            head,
            tail,
            jaw,
            feet,
            wings,
            gait: default(),
            flow: default(),
            display: default(),
            vocal: default(),
            pant: 0.,
            phase: index as f32 * 1.71,
        });
    }
    commands.insert_resource(Gallery {
        models,
        walking: true,
        wind: true,
        focus: None,
        orbit: 0.,
        mood: pose::Mood::Calm,
        calls: true,
        next: 0.55,
        index: 0,
    });
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(80., 80.))),
        MeshMaterial3d(materials.add(Color::srgb(0.37, 0.388, 0.36))),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 10200.,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(3., 7., 4.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: OVERVIEW_HEIGHT,
            },
            ..OrthographicProjection::default_3d()
        }),
        overview(),
    ));
}

struct Model {
    species: Species,
    rig: mesh::RigLayout,
    base: Transform,
    body: Entity,
    head: Entity,
    tail: Entity,
    jaw: Option<Entity>,
    feet: Vec<Entity>,
    wings: Option<[Entity; 2]>,
    gait: pose::Gait,
    flow: pose::CoatMotion,
    display: pose::Display,
    vocal: Vocal,
    pant: f32,
    phase: f32,
}

impl Model {
    fn portrait(&self) -> Transform {
        // Put every muzzle in the same light when switching species.
        self.base.with_rotation(Quat::from_rotation_y(0.86))
    }
}

#[derive(Resource)]
struct Gallery {
    models: Vec<Model>,
    walking: bool,
    wind: bool,
    focus: Option<usize>,
    orbit: f32,
    mood: pose::Mood,
    calls: bool,
    next: f32,
    index: usize,
}

impl Gallery {
    fn controls(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        time: &Time,
        windows: &mut Query<&mut Window>,
        camera: &mut (Mut<Transform>, Mut<Projection>),
    ) -> bool {
        if keys.just_pressed(KeyCode::Space) {
            self.walking = !self.walking;
        }
        if keys.just_pressed(KeyCode::KeyW) {
            self.wind = !self.wind;
        }
        if keys.just_pressed(KeyCode::KeyS) {
            self.calls = !self.calls;
            self.next = time.elapsed_secs();
        }
        let previous = self.focus;
        if keys.just_pressed(KeyCode::Tab) {
            let count = self.models.len();
            self.focus = Some(
                if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
                    self.focus.map_or(count - 1, |i| (i + count - 1) % count)
                } else {
                    self.focus.map_or(0, |i| (i + 1) % count)
                },
            );
        }
        if keys.just_pressed(KeyCode::Escape) {
            self.focus = None;
        }
        let focus = self.focus;
        let changed = previous != focus;
        let turn = i8::from(keys.pressed(KeyCode::ArrowRight))
            - i8::from(keys.pressed(KeyCode::ArrowLeft));
        if changed {
            self.next = time.elapsed_secs() + 0.55;
            self.orbit = 0.52;
        }
        if changed || (focus.is_some() && turn != 0) {
            self.orbit += f32::from(turn) * time.delta_secs() * 1.6;
            let (transform, height) = if let Some(i) = focus {
                let m = &self.models[i];
                let h = m.species.pet_height();
                let base = m.portrait();
                let center = base.transform_point(m.rig.head_pivot + Vec3::Z * (0.19 * h));
                let framing = match m.species {
                    Species::Deer | Species::Goat | Species::Banteng => 1.24,
                    _ => 0.93,
                };
                let eye =
                    base.rotation * Quat::from_rotation_y(-self.orbit) * Vec3::new(0., 1.8, 12.);
                (
                    Transform::from_translation(center + eye).looking_at(center, Vec3::Y),
                    h * base.scale.y * framing,
                )
            } else {
                (overview(), OVERVIEW_HEIGHT)
            };
            *camera.0 = transform;
            if let Projection::Orthographic(proj) = &mut *camera.1 {
                proj.scaling_mode = ScalingMode::FixedVertical {
                    viewport_height: height,
                };
            }
        }
        if keys.just_pressed(KeyCode::KeyE) {
            use pose::Mood::*;
            self.mood = match self.mood {
                Calm => Alert,
                Alert => Afraid,
                Afraid => Focused,
                Focused => Content,
                Content => Calm,
            };
        }
        if (changed || keys.just_pressed(KeyCode::KeyE))
            && let Ok(mut window) = windows.single_mut()
        {
            use std::fmt::Write;
            let name = focus.map_or("All", |i| self.models[i].species.label_id());
            window.title.clear();
            let _ = write!(window.title, "{TITLE} / {name} / {:?}", self.mood);
        }
        changed
    }
}

fn animate(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    sound: Res<soundscape::Sound>,
    mut gallery: ResMut<Gallery>,
    mut windows: Query<&mut Window>,
    mut camera: Single<(&mut Transform, &mut Projection), Without<MeshTag>>,
    mut parts: Query<(&mut Transform, &mut MeshTag, &mut Visibility)>,
) {
    let changed = gallery.controls(&keys, &time, &mut windows, &mut camera);
    let focus = gallery.focus;
    let mood = gallery.mood;
    let walking = gallery.walking;
    let windy = gallery.wind;
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    use Species::*;
    const CALLS: [(Species, u8); 18] = [
        (Banteng, 0),
        (Bear, 0),
        (Dog, 2),
        (Lion, 0),
        (Chicken, 0),
        (Bird, 0),
        (Cat, 0),
        (Tiger, 1),
        (Goat, 0),
        (Boar, 0),
        (Deer, 0),
        (Dog, 0),
        (Cat, 1),
        (Lion, 1),
        (Bird, 1),
        (Tiger, 0),
        (Bear, 1),
        (Banteng, 1),
    ];
    if gallery.calls && t >= gallery.next {
        if let Some(i) = focus {
            let species = gallery.models[i].species;
            if let Some(k) = (gallery.index..gallery.index + CALLS.len())
                .map(|k| k % CALLS.len())
                .find(|&k| CALLS[k].0 == species)
            {
                gallery.index = k;
            }
        }
        let (sp, variant) = CALLS[gallery.index];
        gallery.index = (gallery.index + 1) % CALLS.len();
        gallery.next = t + 2.2;
        if let Some(model) = gallery.models.iter_mut().find(|m| m.species == sp) {
            let pan = if focus.is_some() {
                0.
            } else {
                model.base.translation.x * 0.18
            };
            sound.trigger_fauna(sp, variant, 0.85, pan, 1.);
            model.vocal.start(sp, variant, 1.);
            if sp == Dog && variant == 2 {
                model.pant = PANT_DURATION;
            }
        }
    }
    for (i, m) in gallery.models.iter_mut().enumerate() {
        let vocal = m.vocal.advance(dt);
        m.pant = (m.pant - dt).max(0.);
        let visible = focus.is_none_or(|index| index == i);
        if changed {
            let visibility = if visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            for id in [m.body, m.head, m.tail]
                .into_iter()
                .chain(m.jaw)
                .chain(m.feet.iter().copied())
                .chain(m.wings.into_iter().flatten())
            {
                if let Ok((_, _, mut v)) = parts.get_mut(id) {
                    v.set_if_neq(visibility);
                }
            }
        }
        if !visible {
            continue;
        }
        let r = &m.rig;
        m.gait.approach(walking, false, dt);
        let speed = m.species.speeds().0;
        let hz = m.gait.frequency(r, speed, 1.);
        m.phase = (m.phase + dt * (1.9 + (hz - 1.9) * m.gait.weight)) % TAU;
        let phase = m.phase;
        let mut base = if focus.is_some() {
            m.portrait()
        } else {
            m.base
        };
        let bob = m.gait.bob(phase);
        base.translation.y += base.scale.y * r.leg_pivots[0].y * bob;
        let air = if windy {
            crate::breeze::advect(base.translation.xz(), t, Vec2::new(1.6, 0.3))
        } else {
            Vec2::ZERO
        };
        let flow = air - (base.rotation * Vec3::Z).xz() * (speed * m.gait.weight * 0.52);
        let cue = m
            .flow
            .tag(flow, pose::inertia(phase, m.gait.weight, 0.), 0., dt);
        m.display.approach(mood, dt);
        let face = pose::expression(t, 37147 * (i + 1) as u64, mood == pose::Mood::Content);
        let mut set = |part: Entity, local: Transform, tag: MeshTag| {
            if let Ok((mut tf, mut value, _)) = parts.get_mut(part) {
                *tf = base * local;
                value.set_if_neq(tag);
            }
        };
        set(m.body, Transform::IDENTITY, cue.clone());
        let head = Transform::from_translation(r.head_pivot).with_rotation(
            Quat::from_rotation_y((0.86 * t + i as f32).sin() * 0.17)
                * Quat::from_rotation_x(
                    (2. * phase - 0.47).sin() * 0.042 * m.gait.weight + 0.025 * (t * 1.74).sin()
                        - 0.16 * vocal
                        + m.display.pitch,
                )
                * Quat::from_rotation_z(phase.cos() * 0.03 * m.gait.weight),
        );
        set(m.head, head, m.display.face(cue.clone(), face, vocal));
        if let Some(jaw) = m.jaw {
            let open = motion::pant(m.pant).max(0.32 * vocal);
            set(
                jaw,
                head * Transform::from_xyz(0., 0.095, 0.20)
                    .with_rotation(Quat::from_rotation_x(open)),
                pose::jaw_tag(open),
            );
        }
        set(
            m.tail,
            Transform::from_translation(r.tail_pivot).with_rotation(
                Quat::from_rotation_y(phase.sin() * 0.24) * Quat::from_rotation_x(m.display.tail),
            ),
            cue.clone(),
        );
        for (k, &leg) in m.feet.iter().enumerate() {
            set(
                leg,
                Transform::from_translation(r.leg_pivots[k]),
                pose::foot_tag(m.gait.foot(r, phase, k, bob)),
            );
        }
        if let Some((wings, pivots)) = m.wings.zip(r.wing_pivots) {
            for ((wing, pivot), side) in wings.into_iter().zip(pivots).zip([-1., 1.]) {
                set(
                    wing,
                    Transform::from_translation(pivot).with_rotation(motion::wing(
                        m.species,
                        side,
                        0.,
                        0.035 * phase.sin().max(0.).powi(4),
                    )),
                    cue.clone(),
                );
            }
        }
    }
}
