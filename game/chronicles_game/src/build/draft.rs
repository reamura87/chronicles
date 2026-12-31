//! Drawing a house where it is to stand. The pointer goes over the plot
//! itself: rooms are drawn out as rectangles, walls along their edges, doors
//! and windows are set into them, and furniture is put down cell by cell.
//! What the hand is about to do is already part of the drawing that is seen.
use super::*;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::window::PrimaryWindow;
use chronicles_build::{MAX_GRID, WallAxis};
use kit::Kit;
use surface::{Drawing, Materials, Surface};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    Room(RoomKind),
    Wall,
    Door,
    Window,
    Arch,
    Thing(FixtureKind),
    Erase,
    Move,
}

impl Tool {
    pub const HANDS: [Self; 6] = [
        Self::Wall,
        Self::Door,
        Self::Window,
        Self::Arch,
        Self::Erase,
        Self::Move,
    ];

    pub fn every() -> impl Iterator<Item = Self> {
        RoomKind::ALL
            .into_iter()
            .map(Self::Room)
            .chain(Self::HANDS)
            .chain(FixtureKind::INTERIOR.into_iter().map(Self::Thing))
            .chain(FixtureKind::EXTERIOR.into_iter().map(Self::Thing))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Room(r) => r.label_id(),
            Self::Wall => "Dinding",
            Self::Door => "Pintu",
            Self::Window => "Jendela",
            Self::Arch => "Lengkung",
            Self::Thing(k) => k.label_id(),
            Self::Erase => "Hapus",
            Self::Move => "Geser tapak",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Room(_) => "Seret di tanah untuk menggambar ruang",
            Self::Wall => "Seret sepanjang tepi kotak",
            Self::Door | Self::Window | Self::Arch => "Klik pada dinding",
            Self::Thing(_) => "Klik untuk menaruh, R untuk memutar",
            Self::Erase => "Klik atau seret yang mau dihapus",
            Self::Move => "Seret seluruh tapak ke tempat lain",
        }
    }
}

/// The other buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Handle {
    Undo,
    Redo,
    Roof,
    Turn,
    New,
    Tidy,
    Idea,
    Clear,
    Stake,
    Close,
    Less,
    More,
}

impl Handle {
    #[cfg(test)]
    pub const ALL: [Self; 12] = [
        Self::Undo,
        Self::Redo,
        Self::Roof,
        Self::Turn,
        Self::New,
        Self::Tidy,
        Self::Idea,
        Self::Clear,
        Self::Stake,
        Self::Close,
        Self::Less,
        Self::More,
    ];
}

/// Where the pointer is on the plot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spot {
    pub cell: (i8, i8),
    pub edge: WallEdge,
    /// How far the edge is, in metres.
    pub off: f32,
}

impl Spot {
    /// The place at `p` metres from the corner of the plot, if it is on it.
    pub fn at(p: Vec2) -> Option<Self> {
        let side = f32::from(MAX_GRID);
        if !(-0.4..side + 0.4).contains(&p.x) || !(-0.4..side + 0.4).contains(&p.y) {
            return None;
        }
        let q = p.clamp(Vec2::ZERO, Vec2::splat(side - 0.001));
        let (x, z) = (q.x.floor() as i8, q.y.floor() as i8);
        let f = q.fract();
        let (off, edge) = [
            (f.x, WallEdge::west(x, z)),
            (1. - f.x, WallEdge::east(x, z)),
            (f.y, WallEdge::north(x, z)),
            (1. - f.y, WallEdge::south(x, z)),
        ]
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some(Self {
            cell: (x, z),
            edge,
            off,
        })
    }
}

fn between(a: i8, b: i8) -> std::ops::RangeInclusive<i8> {
    a.min(b)..=a.max(b)
}

/// All edges from the first one on along its line to where the hand is now.
fn along(from: WallEdge, to: Spot) -> Vec<WallEdge> {
    match from.axis {
        WallAxis::Horizontal => between(from.x, to.cell.0)
            .map(|x| WallEdge { x, ..from })
            .collect(),
        WallAxis::Vertical => between(from.z, to.cell.1)
            .map(|z| WallEdge { z, ..from })
            .collect(),
    }
}

/// Do with a plan what `tool` does from one place to another. Returns why it
/// cannot be done, if so.
pub(super) fn apply(
    bp: &mut Blueprint,
    tool: Tool,
    from: Spot,
    to: Spot,
    facing: Facing,
) -> Result<(), &'static str> {
    let held = |bp: &Blueprint, e: WallEdge| e.neighbors().iter().any(|c| bp.cells.contains_key(c));
    match tool {
        Tool::Room(kind) => {
            for x in between(from.cell.0, to.cell.0) {
                for z in between(from.cell.1, to.cell.1) {
                    bp.paint_cell(x, z, kind);
                    if !kind.is_indoor() {
                        bp.fixtures
                            .retain(|f| f.cell != (x, z) || f.kind.is_exterior());
                    }
                }
            }
        }
        Tool::Wall => {
            let edges: Vec<_> = along(from.edge, to)
                .into_iter()
                .filter(|&e| held(bp, e))
                .collect();
            if edges.is_empty() {
                return Err("Dinding perlu lantai di sampingnya");
            }
            for e in edges {
                bp.walls.insert(e, WallKind::Solid);
            }
        }
        Tool::Door | Tool::Window | Tool::Arch => {
            if !held(bp, to.edge) {
                return Err("Arahkan ke dinding");
            }
            let kind = match tool {
                Tool::Door => WallKind::Doorway,
                Tool::Window => WallKind::Window,
                _ => WallKind::Arch,
            };
            bp.walls.insert(to.edge, kind);
        }
        Tool::Thing(kind) => {
            let ground = bp.cells.get(&to.cell).map(|r| r.is_indoor());
            let inside = !kind.is_exterior() || kind == FixtureKind::Chimney;
            if inside && ground != Some(true) {
                return Err("Taruh di dalam ruangan");
            }
            if !inside && ground == Some(true) {
                return Err("Taruh di luar atau di beranda");
            }
            bp.fixtures.retain(|f| {
                f.cell != to.cell
                    || (f.kind.is_exterior() != kind.is_exterior())
                    || (f.kind == FixtureKind::Rug) != (kind == FixtureKind::Rug)
            });
            if matches!(kind, FixtureKind::Chimney | FixtureKind::PorchSteps) {
                bp.fixtures.retain(|f| f.kind != kind);
            }
            bp.fixtures.push(Fixture {
                kind,
                cell: to.cell,
                facing,
            });
        }
        Tool::Erase => {
            if from.cell == to.cell {
                // One thing at a time, from the top down.
                if let Some(k) = bp.fixtures.iter().rposition(|f| f.cell == to.cell) {
                    bp.fixtures.remove(k);
                    return Ok(());
                }
                if to.off < 0.22
                    && let Some(&w) = bp.walls.get(&to.edge)
                {
                    let outer = bp.is_exterior_indoor_edge(to.edge);
                    if outer && w != WallKind::Solid {
                        bp.walls.insert(to.edge, WallKind::Solid);
                        return Ok(());
                    } else if !outer {
                        bp.walls.remove(&to.edge);
                        return Ok(());
                    }
                }
            }
            for x in between(from.cell.0, to.cell.0) {
                for z in between(from.cell.1, to.cell.1) {
                    bp.erase_cell(x, z);
                    bp.fixtures.retain(|f| f.cell != (x, z));
                }
            }
        }
        Tool::Move => {
            shift(
                bp,
                i32::from(to.cell.0 - from.cell.0),
                i32::from(to.cell.1 - from.cell.1),
            );
        }
    }
    Ok(())
}

pub(super) fn shift(bp: &mut Blueprint, dx: i32, dz: i32) {
    let keep = |v: i32| v.clamp(-terrain::LIMIT + 80, terrain::LIMIT - 80);
    bp.origin.x = keep(bp.origin.x + 10 * dx);
    bp.origin.z = keep(bp.origin.z + 10 * dz);
}

/// From where the plot is looked at.
#[derive(Clone, Copy, Debug)]
pub(super) struct Gaze {
    yaw: f32,
    pitch: f32,
    far: f32,
    /// The middle of the picture, from the corner of the plot.
    mid: Vec2,
    now: Option<(Vec3, Vec3)>,
}

impl Default for Gaze {
    fn default() -> Self {
        Self {
            yaw: 0.55,
            pitch: 0.86,
            far: 15.5,
            mid: Vec2::new(5., 4.6),
            now: None,
        }
    }
}

/// The hand on the plan: what the mouse and the keys do while it is open.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(super) fn hand(
    time: Option<Res<Time<Real>>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    motion: Option<Res<AccumulatedMouseMotion>>,
    scroll: Option<Res<AccumulatedMouseScroll>>,
    mut planner: ResMut<Planner>,
    village: Res<Village>,
    control: Res<direct::Control>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), water_view::mirror::MainCamera>,
    buttons: Query<&Interaction>,
) {
    let p = &mut *planner;
    if !p.open {
        p.gaze.now = None;
        (p.hover, p.from) = (None, None);
        return;
    }
    let dt = time.map_or(0., |t| t.delta_secs()).min(0.05);
    let base = anchor_ground_y(&p.draft, &control);
    let floor = base + style_for(p.draft.era, p.draft.culture).floor_height;
    let o = control.local(p.draft.origin);

    // The eye.
    let held = |a, b| f32::from(i8::from(keys.pressed(a)) - i8::from(keys.pressed(b)));
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let turns = mouse
        .as_ref()
        .is_some_and(|m| m.pressed(MouseButton::Right));
    let drags = mouse
        .as_ref()
        .is_some_and(|m| m.pressed(MouseButton::Middle));
    let g = &mut p.gaze;
    let moved = motion.map_or(Vec2::ZERO, |m| m.delta);
    if turns {
        g.yaw -= moved.x * 0.005;
        g.pitch = (g.pitch + moved.y * 0.004).clamp(0.22, 1.45);
        p.swung += moved.length();
    }
    let ahead = Vec2::from_angle(-g.yaw).perp() * -1.;
    let right = Vec2::from_angle(-g.yaw);
    let mut pan = Vec2::ZERO;
    if !ctrl {
        pan += (right * held(KeyCode::KeyD, KeyCode::KeyA)
            + ahead * held(KeyCode::KeyW, KeyCode::KeyS))
            * g.far
            * 0.7
            * dt;
    }
    if drags {
        pan += (ahead * moved.y - right * moved.x) * g.far * 0.0016;
    }
    g.mid = (g.mid + pan).clamp(Vec2::splat(-6.), Vec2::splat(16.));
    if let Some(s) = scroll {
        let notches = match s.unit {
            MouseScrollUnit::Line => s.delta.y,
            MouseScrollUnit::Pixel => s.delta.y / 40.,
        };
        g.far = (g.far * (-0.12 * notches).exp()).clamp(4., 26.);
    }
    let look = Vec3::new(o.x + g.mid.x, floor + 0.6, o.y + g.mid.y);
    let way = Quat::from_rotation_y(g.yaw) * Quat::from_rotation_x(-g.pitch) * Vec3::Z;
    let mut eye = look + way * g.far;
    eye.y = eye.y.max(control.floor(eye.x, eye.z, true) + 0.5);
    let ease = 1. - (-14. * dt).exp();
    let (eye, look) = g
        .now
        .filter(|n| n.1.distance(look) < 14.)
        .map_or((eye, look), |n| (n.0.lerp(eye, ease), n.1.lerp(look, ease)));
    g.now = Some((eye, look));

    // The pointer, on the floor of the house.
    let over = buttons.iter().any(|i| *i != Interaction::None);
    let ray = windows.single().ok().and_then(|w| {
        let at = w.cursor_position()?;
        camera
            .iter()
            .find_map(|(c, t)| c.viewport_to_world(t, at).ok())
    });
    let spot = ray.and_then(|r| {
        let t = (floor - r.origin.y) / r.direction.y;
        let hit = r.origin + *r.direction * t;
        (t > 0. && t.is_finite()).then_some(Vec2::new(hit.x - o.x, hit.z - o.y))
    });
    // The plot itself is dragged by where it was taken hold of.
    if p.tool == Tool::Move && p.from.is_some() {
        if let (Some(at), Some(took)) = (spot, p.took) {
            let by = (at - took).round();
            if by != Vec2::ZERO {
                shift(&mut p.draft, by.x as i32, by.y as i32);
                p.touch();
            }
        }
    }
    let hover = spot
        .filter(|_| !over || p.from.is_some())
        .and_then(Spot::at);
    let same = |a: &Spot, b: &Spot| a.cell == b.cell && a.edge == b.edge;
    if match (&hover, &p.hover) {
        (Some(a), Some(b)) => !same(a, b),
        (a, b) => a.is_some() != b.is_some(),
    } {
        p.hover = hover;
        p.ghost_dirty = true;
    }

    let Some(mouse) = mouse else { return };
    if mouse.just_pressed(MouseButton::Right) {
        p.swung = 0.;
    }
    if mouse.just_released(MouseButton::Right)
        && p.swung < 6.
        && let Some(at) = p.hover
    {
        // A click without a turn takes away what is there.
        p.from = None;
        p.does(Tool::Erase, at, at, &village, &control);
    }
    if mouse.just_pressed(MouseButton::Left) && !over {
        p.from = p.hover;
        p.took = spot;
        if p.tool == Tool::Move && p.from.is_some() {
            p.remember();
        }
    }
    if mouse.just_released(MouseButton::Left)
        && let Some(from) = p.from.take()
    {
        p.ghost_dirty = true;
        if p.tool == Tool::Move {
            p.judge(&village, &control);
        } else if let Some(to) = p.hover {
            p.does(p.tool, from, to, &village, &control);
        }
    }
}

impl Planner {
    /// For films and tests: use a tool by its name.
    pub(crate) fn by_hand(
        &mut self,
        tool: &str,
        at: &[f32],
        village: &Village,
        control: &direct::Control,
    ) {
        let name = |t: &Tool| {
            format!("{t:?}")
                .replace("Room(", "")
                .replace("Thing(", "")
                .replace(')', "")
        };
        let Some(tool) = Tool::every().find(|t| name(t) == tool) else {
            return;
        };
        self.tool = tool;
        let spot = |k: usize| Some(Vec2::new(*at.get(k)?, *at.get(k + 1)?)).and_then(Spot::at);
        self.hover = spot(0);
        if let (Some(a), Some(b)) = (spot(0), spot(2)) {
            self.does(tool, a, b, village, control);
        }
        self.touch();
    }

    /// Something about the plan is new.
    pub(super) fn touch(&mut self) {
        self.ui_dirty = true;
        self.ghost_dirty = true;
    }

    /// Keep the plan as it is now, to come back to.
    pub(super) fn remember(&mut self) {
        if self.past.last() != Some(&self.draft) {
            self.past.push(self.draft.clone());
        }
        if self.past.len() > 60 {
            self.past.remove(0);
        }
        self.future.clear();
    }

    pub(super) fn undo(&mut self) {
        if let Some(old) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.draft, old));
            self.touch();
        }
    }

    pub(super) fn redo(&mut self) {
        if let Some(new) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.draft, new));
            self.touch();
        }
    }

    pub(super) fn does(
        &mut self,
        tool: Tool,
        from: Spot,
        to: Spot,
        village: &Village,
        control: &direct::Control,
    ) {
        let mut next = self.draft.clone();
        match apply(&mut next, tool, from, to, self.facing) {
            Err(why) => self.status = why.into(),
            Ok(()) if next != self.draft => {
                self.remember();
                self.draft = next;
                self.judge(village, control);
            }
            Ok(()) => (),
        }
        self.touch();
    }

    /// Say whether it can be staked out like this, and if not, why.
    pub(super) fn judge(&mut self, village: &Village, control: &direct::Control) {
        let why = site_free(&self.draft, control, village, self.editing)
            .map_err(String::from)
            .and_then(|()| self.draft.validate().map_err(|e| e.to_string()));
        self.good = why.is_ok();
        self.status = why.err().unwrap_or_else(|| "Siap dipatok".into());
        self.ui_dirty = true;
    }

    /// The plan with what the hand is about to do to it.
    pub(super) fn shown(&self) -> Blueprint {
        let mut bp = self.draft.clone();
        if let Some(to) = self.hover
            && self.tool != Tool::Move
            // Nothing vanishes before it is clicked.
            && (self.tool != Tool::Erase || self.from.is_some())
        {
            let _ = apply(&mut bp, self.tool, self.from.unwrap_or(to), to, self.facing);
        }
        bp
    }

    /// Nothing between the lens and the plot is drawn, or one would look at
    /// the crowns of trees.
    pub(crate) fn past(&self) -> f32 {
        let Some((eye, look)) = self.gaze.now else {
            return 0.;
        };
        let ahead = (look - eye).normalize_or(Vec3::NEG_Y);
        let corner = look - Vec3::new(self.gaze.mid.x, 0.6, self.gaze.mid.y);
        let side = f32::from(MAX_GRID);
        let tall = if self.roofless { 3.4 } else { 6.5 };
        (0..8)
            .map(|k| {
                let at = |bit: i32, far: f32| if k & bit == 0 { -0.5 } else { far + 0.5 };
                let p = corner + Vec3::new(at(1, side), at(2, tall), at(4, side));
                (p - eye).dot(ahead)
            })
            .fold(f32::MAX, f32::min)
            .max(0.05)
    }

    /// The picture of the plot.
    pub(crate) fn shot(&self) -> Option<(Transform, f32)> {
        let (eye, look) = self.gaze.now.filter(|_| self.open)?;
        Some((
            Transform::from_translation(eye).looking_at(look, Vec3::Y),
            44_f32.to_radians(),
        ))
    }
}

/// The lines of the plot and the mark under the pointer.
#[derive(Component)]
pub(crate) struct Marks {
    grid: bool,
}

pub(super) fn spawn_marks(
    mut commands: Commands,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(mats) = mats else { return };
    for grid in [true, false] {
        let mut k = Kit::new(1., false, true);
        if grid {
            let side = f32::from(MAX_GRID);
            for i in 0..=MAX_GRID {
                let at = f32::from(i);
                let w = if i % 5 == 0 { 0.022 } else { 0.010 };
                for (a, b) in [
                    (Vec3::new(at - w, 0., 0.), Vec3::new(at + w, 0.012, side)),
                    (Vec3::new(0., 0., at - w), Vec3::new(side, 0.012, at + w)),
                ] {
                    k.block(a, b, Surface::Plaster, Vec3::ONE);
                }
            }
        }
        commands.spawn((
            Marks { grid },
            GhostVisual::extra(),
            RenderLayers::layer(0),
            Mesh3d(meshes.add(k.mesh())),
            MeshMaterial3d(mats.plan.clone()),
            Transform::default(),
            Visibility::Hidden,
            bevy::pbr::NotShadowCaster,
        ));
    }
}

#[allow(clippy::type_complexity)] // Bevy system parameters
pub(super) fn mark(
    mut commands: Commands,
    planner: Res<Planner>,
    control: Res<direct::Control>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut was: Local<Option<(Tool, Option<Spot>, Option<Spot>)>>,
    mut marks: Query<(
        Entity,
        &Marks,
        &mut Mesh3d,
        &mut Transform,
        &mut Visibility,
        &MeshMaterial3d<Drawing>,
    )>,
) {
    let show = if planner.open {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    let now = (planner.tool, planner.from, planner.hover);
    let new = planner.open && was.replace(now) != Some(now);
    let o = control.local(planner.draft.origin);
    let y = anchor_ground_y(&planner.draft, &control)
        + style_for(planner.draft.era, planner.draft.culture).floor_height;
    for (e, m, mut shape, mut place, mut vis, _) in &mut marks {
        vis.set_if_neq(show);
        if !planner.open {
            continue;
        }
        place.set_if_neq(Transform::from_xyz(o.x, y + 0.02, o.y));
        if m.grid || !new {
            continue;
        }
        let mut k = Kit::new(1., false, true);
        if let Some(to) = planner.hover {
            let from = planner.from.unwrap_or(to);
            let mut bar =
                |a: Vec3, b: Vec3| k.block(a.min(b), a.max(b), Surface::Plaster, Vec3::ONE);
            match planner.tool {
                Tool::Wall | Tool::Door | Tool::Window | Tool::Arch => {
                    let first = if planner.tool == Tool::Wall {
                        from.edge
                    } else {
                        to.edge
                    };
                    let to = if planner.tool == Tool::Wall {
                        to
                    } else {
                        Spot {
                            cell: (first.x, first.z),
                            ..to
                        }
                    };
                    for e in along(first, to) {
                        let a = Vec3::new(f32::from(e.x), 0., f32::from(e.z));
                        let (u, w) = match e.axis {
                            WallAxis::Horizontal => (Vec3::X, Vec3::Z * 0.09),
                            WallAxis::Vertical => (Vec3::Z, Vec3::X * 0.09),
                        };
                        bar(a - w, a + u + w + Vec3::Y * 0.07);
                    }
                }
                _ => {
                    let single = matches!(planner.tool, Tool::Thing(_));
                    let from = if single { to } else { from };
                    let (x0, x1) = (from.cell.0.min(to.cell.0), from.cell.0.max(to.cell.0) + 1);
                    let (z0, z1) = (from.cell.1.min(to.cell.1), from.cell.1.max(to.cell.1) + 1);
                    let (x0, x1) = (f32::from(x0), f32::from(x1));
                    let (z0, z1) = (f32::from(z0), f32::from(z1));
                    let (w, h) = (0.045, 0.05);
                    bar(Vec3::new(x0, 0., z0 - w), Vec3::new(x1, h, z0 + w));
                    bar(Vec3::new(x0, 0., z1 - w), Vec3::new(x1, h, z1 + w));
                    bar(Vec3::new(x0 - w, 0., z0), Vec3::new(x0 + w, h, z1));
                    bar(Vec3::new(x1 - w, 0., z0), Vec3::new(x1 + w, h, z1));
                }
            }
        }
        commands
            .entity(e)
            .remove::<bevy::render::primitives::Aabb>();
        shape.0 = meshes.add(k.mesh());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(x: f32, z: f32) -> Spot {
        Spot::at(Vec2::new(x, z)).unwrap()
    }

    #[test]
    fn a_house_is_drawn_by_hand_from_nothing() {
        let origin = GroundPoint { x: 0, z: 0 };
        let mut bp = Blueprint::blank(origin, Era::Medieval, CultureKey::RiverCurrent, 1);
        let mut on = |tool, a: Spot, b: Spot| apply(&mut bp, tool, a, b, Facing::East);
        assert!(on(Tool::Door, spot(2.5, 2.05), spot(2.5, 2.05)).is_err());
        on(Tool::Room(RoomKind::Hall), spot(6.5, 5.5), spot(2.5, 2.5)).unwrap();
        on(Tool::Room(RoomKind::Porch), spot(2.5, 6.5), spot(6.5, 6.5)).unwrap();
        // A wall across the room, with a door in it and one to the porch.
        on(Tool::Wall, spot(5.02, 2.5), spot(5.02, 5.5)).unwrap();
        on(Tool::Door, spot(5.03, 3.5), spot(5.03, 3.5)).unwrap();
        on(Tool::Door, spot(3.5, 5.97), spot(3.5, 5.97)).unwrap();
        on(Tool::Window, spot(2.03, 4.5), spot(2.03, 4.5)).unwrap();
        on(
            Tool::Thing(FixtureKind::Bed),
            spot(6.5, 2.5),
            spot(6.5, 2.5),
        )
        .unwrap();
        assert!(
            on(
                Tool::Thing(FixtureKind::Bed),
                spot(2.5, 6.5),
                spot(2.5, 6.5)
            )
            .is_err()
        );
        assert!(
            on(
                Tool::Thing(FixtureKind::Bench),
                spot(3.5, 3.5),
                spot(3.5, 3.5)
            )
            .is_err()
        );
        bp.validate().unwrap();
        assert_eq!(bp.cells.len(), 25);
        assert_eq!(
            bp.walls
                .values()
                .filter(|w| **w == WallKind::Doorway)
                .count(),
            2
        );
        assert_eq!(bp.walls[&WallEdge::west(2, 4)], WallKind::Window);
        // First the bed goes, then a door in the outer wall is closed up.
        let mut rub = |s: Spot| apply(&mut bp, Tool::Erase, s, s, Facing::South).unwrap();
        rub(spot(6.5, 2.5));
        rub(spot(3.5, 5.97));
        assert!(bp.fixtures.is_empty());
        assert_eq!(bp.walls[&WallEdge::south(3, 5)], WallKind::Solid);
        assert!(bp.validate().is_err());
        apply(
            &mut bp,
            Tool::Erase,
            spot(0.5, 0.5),
            spot(9.5, 9.5),
            Facing::South,
        )
        .unwrap();
        assert!(bp.cells.is_empty() && bp.walls.is_empty());
    }

    #[test]
    fn what_was_done_can_be_undone_and_done_again() {
        let mut p = Planner::default();
        let first = p.draft.clone();
        p.remember();
        apply(
            &mut p.draft,
            Tool::Room(RoomKind::Study),
            spot(9.5, 9.5),
            spot(9.5, 9.5),
            Facing::South,
        )
        .unwrap();
        let second = p.draft.clone();
        assert_ne!(first, second);
        p.undo();
        assert_eq!(p.draft, first);
        p.undo();
        p.redo();
        assert_eq!(p.draft, second);
        // What only hangs under the pointer is not in the plan.
        p.tool = Tool::Room(RoomKind::Storage);
        p.hover = Some(spot(9.5, 0.5));
        assert_ne!(p.shown(), p.draft);
        assert_eq!(p.draft, second);
    }

    #[test]
    fn the_pointer_finds_the_nearest_edge() {
        assert_eq!(spot(3.1, 4.5).edge, WallEdge::west(3, 4));
        assert_eq!(spot(3.9, 4.5).edge, WallEdge::west(4, 4));
        assert_eq!(spot(3.5, 4.9).edge, WallEdge::north(3, 5));
        assert!(Spot::at(Vec2::new(-0.2, 5.)).is_some());
        assert!(Spot::at(Vec2::new(11., 5.)).is_none());
    }
}
