use super::*;

#[derive(Clone, Copy)]
struct Track {
    id: AnimalId,
    species: Species,
    pos: Vec2,
    height: f32,
    yaw: f32,
    airborne: bool,
    fallen: Option<chronicles_sim::wildlife::Casualty>,
}

fn sightline(control: &direct::Control, from: Vec3, to: Vec3) -> bool {
    let g = control.global(from.x.floor() as i32, from.z.floor() as i32);
    if let Some(h) = highlands::activity::Hazard::at(g, control.water.clock)
        && from.distance(to) > highlands::activity::visibility(h.ash(g))
    {
        return false;
    }
    let steps = (from.distance(to) * 2.).ceil() as usize;
    (1..steps).all(|i| {
        let p = from.lerp(to, i as f32 / steps as f32);
        let point = control.point(p);
        control.floor(p.x, p.z, false) < p.y
            && !control.building_obstacles.iter().any(|r| r.contains(point))
            && (!planet::home(point.x / 10, point.z / 10) || control.area.open(point))
    })
}

fn strike(session: &mut SimulationSession, animal: &Animal, predator: Option<AnimalId>) -> bool {
    let at = GroundPoint {
        x: (animal.pos.x * 10.).round() as i32,
        z: (animal.pos.y * 10.).round() as i32,
    };
    session.0.strike_fauna(
        animal.id,
        at,
        ((animal.yaw % TAU) * 1000.).round() as i16,
        predator,
    )
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn interact(
    mut session: ResMut<SimulationSession>,
    control: Option<Res<direct::Control>>,
    player: Res<market::Player>,
    view: Res<viewpoint::View>,
    mut animals: Query<&mut Animal>,
    time: Res<Time>,
    inputs: (
        Option<Res<ButtonInput<KeyCode>>>,
        Option<Res<ButtonInput<MouseButton>>>,
        Query<&Window, With<bevy::window::PrimaryWindow>>,
        Query<&Interaction>,
    ),
    camera: Query<(&Camera, &GlobalTransform), water_view::mirror::MainCamera>,
    (editor, talk, settings, planner, creation, inventory, petting): (
        Option<Res<studio::Editor>>,
        Option<Res<talk::Talk>>,
        Option<Res<settings::Settings>>,
        Option<Res<build::Planner>>,
        Option<Res<creation::Creation>>,
        Option<Res<inventory::Inventory>>,
        Res<Petting>,
    ),
) {
    let Some(control) = control.as_deref() else {
        return;
    };
    if session.0.is_paused()
        || time.delta().is_zero()
        || control.rushing()
        || control.cave.is_some()
        || view.portrait()
        || editor.is_some_and(|v| v.open)
        || talk.is_some_and(|v| v.still())
    {
        return;
    }
    let Some(actor) = player_position(&session, &player) else {
        return;
    };
    let me = control.local(actor);
    let origin = control.origin.as_vec2();
    let (keys, mouse, windows, ui) = inputs;
    let aiming = !petting.active
        && !control.lies
        && control.aim.is_none()
        && control.pending.is_none()
        && !settings.is_some_and(|v| v.open)
        && !planner.is_some_and(|v| v.open)
        && !creation.is_some_and(|v| v.open)
        && !inventory.is_some_and(|v| v.busy())
        && keys.is_some_and(|k| k.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]))
        && mouse.is_some_and(|m| m.just_pressed(MouseButton::Left))
        && ui.iter().all(|i| *i == Interaction::None);
    if aiming
        && let Ok((cam, tf)) = camera.single()
        && let Some(cursor) = windows.single().ok().and_then(Window::cursor_position)
    {
        let start = Vec3::new(me.x, control.floor(me.x, me.y, false) + 1.45, me.y);
        let mut best = None;
        for a in &animals {
            let p = a.pos - origin;
            if a.species.domestic() || session.0.casualty(a.id).is_some() || me.distance(p) > 34. {
                continue;
            }
            let size = a.species.pet_height() * a.scale;
            let at = Vec3::new(
                p.x,
                control.floor(p.x, p.y, false) + size * 0.76 + a.air,
                p.y,
            );
            let Ok(screen) = cam.world_to_viewport(tf, at) else {
                continue;
            };
            let Ok(top) = cam.world_to_viewport(tf, at + tf.up() * size * 0.78) else {
                continue;
            };
            let error = screen.distance(cursor);
            if error <= screen.distance(top).max(7.)
                && best.is_none_or(|(d, _)| error < d)
                && sightline(control, start, at)
                && sightline(control, tf.translation(), at)
            {
                best = Some((error, a));
            }
        }
        if let Some((_, a)) = best {
            strike(&mut session, a, None);
        }
    }

    // A single snapshot prevents the outcome from depending on which prey
    // happened to move first. Only predators scan it, never every pair.
    const CAPACITY: usize = {
        let mut i = 0;
        let mut n = 0;
        while i < HABITATS.len() {
            n += HABITATS[i].3;
            i += 1;
        }
        n
    };
    let mut tracks = [None; CAPACITY];
    for (slot, mut a) in tracks.iter_mut().zip(animals.iter_mut()) {
        a.threat = None;
        a.chase = None;
        *slot = Some(Track {
            id: a.id,
            species: a.species,
            pos: a.pos,
            yaw: a.yaw,
            height: a.species.pet_height() * a.scale,
            airborne: a.air > 0.,
            fallen: session.0.casualty(a.id),
        });
    }
    let tracks = tracks.iter().flatten();
    for mut a in &mut animals {
        if !matches!(
            a.species,
            Species::Lion | Species::Tiger | Species::Cat | Species::Bear
        ) || a.pet_hold > 0.
            || session.0.casualty(a.id).is_some()
        {
            continue;
        }
        if let Some(meal) = tracks
            .clone()
            .find(|p| p.fallen.is_some_and(|c| c.predator == Some(a.id)))
        {
            if a.feeding != Some(meal.id) {
                a.state = State::Graze;
                a.timer = a.rng.range(2.8, 6.);
                a.feeding = Some(meal.id);
            }
            continue;
        }
        let range = a.roam_radius.min(highlands::activity::visibility(a.ash));
        let Some(prey) = tracks
            .clone()
            .filter(|p| {
                !p.airborne
                    && p.fallen.is_none()
                    && a.species.hunts(p.species)
                    && p.pos.distance_squared(a.home) < a.roam_radius.powi(2)
                    && p.pos.distance_squared(a.pos) < range.powi(2)
            })
            .min_by_key(|p| (p.pos.distance_squared(a.pos).to_bits(), p.id))
        else {
            continue;
        };
        let delta = prey.pos - a.pos;
        let reach = a.rig.head_pivot.z * a.scale + prey.height * 0.36;
        if delta.length_squared() <= reach * reach
            && delta.dot(Vec2::new(a.yaw.sin(), a.yaw.cos())) > 0.
            && point_clear(control, a.pos + delta * 0.5)
        {
            let at = GroundPoint {
                x: (prey.pos.x * 10.).round() as i32,
                z: (prey.pos.y * 10.).round() as i32,
            };
            if session.0.strike_fauna(
                prey.id,
                at,
                ((prey.yaw % TAU) * 1000.).round() as i16,
                Some(a.id),
            ) {
                a.state = State::Graze;
                a.timer = a.rng.range(2.8, 6.);
                a.feeding = Some(prey.id);
            }
        } else {
            a.chase = Some(prey.pos);
        }
    }
    for mut a in &mut animals {
        if matches!(
            a.species,
            Species::Deer | Species::Boar | Species::Goat | Species::Bird | Species::Banteng
        ) {
            a.threat = tracks
                .clone()
                .filter(|p| p.fallen.is_none() && p.species.hunts(a.species))
                .min_by_key(|p| (p.pos.distance_squared(a.pos).to_bits(), p.id))
                .map(|p| p.pos);
        }
    }
}
