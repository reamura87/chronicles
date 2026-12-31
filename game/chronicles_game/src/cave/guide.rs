use super::*;
#[derive(Default)]
pub(crate) struct Guide {
    on: bool,
    goal: Option<Cave>,
    trail: Option<Trail>,
    panel: Option<Entity>,
    label: Option<Entity>,
    ore_row: Option<Entity>,
    expanded: bool,
    mineral: Option<Mineral>,
    last: Option<(u64, IVec2, u8, u16, i32)>,
}
// A distance field gives directions around walls and loops. Construct it
// only on entering a new level. At each metre, read the next few cells.
struct Trail {
    seed: u64,
    cave: Cave,
    steps: Vec<u16>,
    exit: IVec2,
}

impl Trail {
    const SIZE: i32 = 161;
    const OFFSETS: [IVec2; 4] = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];
    fn index(p: IVec2) -> usize {
        ((p.y + 80) * Self::SIZE + p.x + 80) as usize
    }
    fn new(v: Cave) -> Self {
        let exit = match v.level {
            0 => Vec2::ZERO,
            1 => network::FIRST,
            _ => network::SECOND,
        }
        .as_ivec2();
        let mut steps = vec![u16::MAX; (Self::SIZE * Self::SIZE) as usize];
        let mut queue = std::collections::VecDeque::from([exit]);
        steps[Self::index(exit)] = 0;
        while let Some(p) = queue.pop_front() {
            let distance = steps[Self::index(p)] + 1;
            for delta in Self::OFFSETS {
                let next = p + delta;
                if next.abs().max_element() >= 80 {
                    continue;
                }
                let cell = &mut steps[Self::index(next)];
                if *cell != u16::MAX {
                    continue;
                }
                let uv = v.uv_hand(next.as_vec2());
                if v.owns(uv) && v.width(uv) > 2.35 {
                    *cell = distance;
                    queue.push_back(next);
                } else {
                    *cell = u16::MAX - 1;
                }
            }
        }
        Self {
            seed: land().0,
            cave: v,
            steps,
            exit,
        }
    }
    fn guide(&self, at: GroundPoint) -> (GroundPoint, u16) {
        let p = self.cave.uv_hand(self.cave.position(at));
        let center = p.round().as_ivec2();
        let mut cell = center;
        let mut score = f32::INFINITY;
        for i in -2..=2 {
            for j in -2..=2 {
                let q = center + IVec2::new(i, j);
                if q.abs().max_element() >= 80 {
                    continue;
                }
                let value = f32::from(self.steps[Self::index(q)]) + p.distance(q.as_vec2()) * 1.25;
                if value < score {
                    score = value;
                    cell = q;
                }
            }
        }
        let distance = self.steps[Self::index(cell)];
        if distance >= u16::MAX - 1 {
            return (
                self.cave.waypoint(self.exit.as_vec2()),
                p.distance(self.exit.as_vec2()) as u16,
            );
        }
        for _ in 0..distance.min(5) {
            cell = Self::OFFSETS
                .into_iter()
                .map(|d| cell + d)
                .min_by_key(|q| self.steps[Self::index(*q)])
                .unwrap();
        }
        if distance <= 2 {
            cell += match self.cave.level {
                0 => IVec2::NEG_X,
                1 => IVec2::NEG_Y,
                _ => IVec2::Y,
            } * 3;
        }
        (self.cave.waypoint(cell.as_vec2()), distance)
    }
}

pub(crate) fn bearing(v: Vec2) -> &'static str {
    let k = (v.x.atan2(-v.y) * 4. / std::f32::consts::PI).round() as i32;
    [
        "utara",
        "timur laut",
        "timur",
        "tenggara",
        "selatan",
        "barat daya",
        "barat",
        "barat laut",
    ][k.rem_euclid(8) as usize]
}
#[allow(clippy::too_many_arguments)] // Bevy system parameters
pub(crate) fn guide(
    mut commands: Commands,
    mut cache: Local<Guide>,
    keys: Res<ButtonInput<KeyCode>>,
    (c, player): (Res<direct::Control>, Res<market::Player>),
    session: Res<SimulationSession>,
    (editor, creation): (Res<studio::Editor>, Res<creation::Creation>),
    (corner, panel): (Single<Entity, With<overlay::Corner>>, Res<overlay::Panel>),
    taps: Query<&Interaction, (Changed<Interaction>, With<overlay::CaveToggle>)>,
) {
    let Some(state) = session
        .0
        .world()
        .spatial_state(&direct::actor(player.index))
    else {
        return;
    };
    let at = state.position();
    if !editor.open
        && !creation.open
        && (!keys.pressed(KeyCode::KeyI) && keys.just_pressed(KeyCode::Period)
            || taps.iter().any(|i| *i == Interaction::Pressed))
    {
        cache.on = !cache.on;
        cache.goal = None;
        cache.last = None;
    }
    if editor.open || creation.open || (!cache.on && c.cave.is_none()) {
        cache.label = None;
        if let Some(e) = cache.panel.take() {
            commands.entity(e).try_despawn();
        }
        cache.last = None;
        cache.ore_row = None;
        cache.mineral = None;
        return;
    }
    let p = metres(at);
    let id = (
        land().0,
        p,
        c.cave.map_or(0, |v| v.level + 1),
        session.0.world().harvest.mined_sites().count() as u16,
        c.fast as i32,
    );
    // The reach boundary can cross the middle of a one-metre map cell.
    let mineral = c
        .cave
        .and_then(|v| v.nearest(&session.0, at))
        .map(|(_, m)| m);
    let expanded = panel.shown;
    if cache.last == Some(id) && cache.mineral == mineral && cache.expanded == expanded {
        return;
    }
    if cache
        .last
        .is_some_and(|k| k.0 != id.0 || (k.1 - p).abs().max_element() > 1024)
    {
        cache.goal = None;
    }
    cache.last = Some(id);
    cache.expanded = expanded;
    let text = if let Some(v) = c.cave {
        cache.goal = Some(v);
        if cache
            .trail
            .as_ref()
            .is_none_or(|t| t.cave != v || t.seed != id.0)
        {
            cache.trail = Some(Trail::new(v));
        }
        let (next, meters) = cache.trail.as_ref().unwrap().guide(at);
        let action = if v.level == 0 { "Keluar" } else { "Naik" };
        let exit = c.local(next) - c.local(at);
        let mut line = format!("{action}  {meters} m  {}", bearing(exit));
        if expanded {
            line.push_str(&format!(
                "\nTingkat {} / kedalaman {:.0} m",
                v.level + 1,
                v.depth(v.position(at))
            ));
        }
        line
    } else {
        if cache
            .goal
            .is_none_or(|v| (v.mouth - p).abs().max_element() > 1200)
        {
            cache.goal = nearby(at);
        }
        if let Some(v) = cache.goal {
            let delta = c.local(v.point(-1., 0.)) - c.local(at);
            let mut line = format!("Mulut gua  {:.0} m  {}", delta.length(), bearing(delta));
            if c.fast > 0 {
                line.push_str("\nPgDn hingga 1x");
            } else if expanded {
                line.push_str(&format!(
                    "\nMasuk dari {}  [.] tutup",
                    bearing(-v.axis.as_vec2())
                ));
            }
            line
        } else {
            "Gua tidak ditemukan".to_owned()
        }
    };

    // Attach to the actual F6 row. It can grow with UI scale or F6 details.
    let stack = *cache.panel.get_or_insert_with(|| {
        commands
            .spawn((
                ChildOf(*corner),
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Percent(100.),
                    right: Val::Px(0.),
                    margin: UiRect::top(Val::Px(8.)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexEnd,
                    row_gap: Val::Px(5.),
                    ..default()
                },
                bevy::picking::Pickable::IGNORE,
            ))
            .id()
    });
    let row = || {
        (
            ChildOf(stack),
            overlay::pill(),
            skin::Tone::Cap,
            BorderRadius::all(Val::Px(6.)),
            bevy::picking::Pickable::IGNORE,
        )
    };
    if let Some(label) = cache.label {
        commands.entity(label).insert(Text::new(text));
    } else {
        let readout = commands.spawn(row()).id();
        commands.spawn((
            ChildOf(readout),
            overlay::drawn(skin::Sign::Cave),
            bevy::picking::Pickable::IGNORE,
        ));
        cache.label = Some(
            commands
                .spawn((
                    ChildOf(readout),
                    overlay::words(&text),
                    bevy::picking::Pickable::IGNORE,
                ))
                .id(),
        );
    }

    // A nearby mineral gets its own line only while it is in pick range.
    if mineral != cache.mineral {
        cache.mineral = mineral;
        if let Some(old) = cache.ore_row.take() {
            commands.entity(old).try_despawn();
        }
        if let Some(m) = mineral {
            let ore = commands.spawn(row()).id();
            commands.spawn((
                ChildOf(ore),
                skin::Shows {
                    item: inventory::ItemKind::Ore(m),
                    pale: false,
                },
                Node {
                    width: Val::Px(24.),
                    height: Val::Px(24.),
                    ..default()
                },
                bevy::picking::Pickable::IGNORE,
            ));
            commands.spawn((
                ChildOf(ore),
                overlay::words(&format!("{}  Klik kiri", name(m))),
                bevy::picking::Pickable::IGNORE,
            ));
            cache.ore_row = Some(ore);
        }
    }
}
