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
    Stair(StairShape, bool),
    Post,
    Guard,
    Wall,
    Door,
    Window,
    Arch,
    Thing(FixtureKind),
    Erase,
    Move,
}

impl Tool {
    pub const HANDS: [Self; 8] = [
        Self::Wall,
        Self::Door,
        Self::Window,
        Self::Arch,
        Self::Post,
        Self::Guard,
        Self::Erase,
        Self::Move,
    ];

    pub fn every() -> impl Iterator<Item = Self> {
        RoomKind::ALL
            .into_iter()
            .map(Self::Room)
            .chain(Self::HANDS)
            .chain(
                [StairShape::Straight, StairShape::L, StairShape::U]
                    .map(|kind| Self::Stair(kind, false)),
            )
            .chain(FixtureKind::INTERIOR.into_iter().map(Self::Thing))
            .chain(FixtureKind::EXTERIOR.into_iter().map(Self::Thing))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Room(r) => r.label_id(),
            Self::Stair(StairShape::L, false) => "Tangga L kanan",
            Self::Stair(StairShape::L, true) => "Tangga L kiri",
            Self::Stair(StairShape::U, false) => "Tangga U kanan",
            Self::Stair(StairShape::U, true) => "Tangga U kiri",
            Self::Stair(..) => "Tangga lurus",
            Self::Post => "Tiang penopang",
            Self::Guard => "Pagar balkon dan tangga",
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
            Self::Stair(..) => "Klik kaki tangga · R putar · M cermin · J bentuk",
            Self::Room(RoomKind::Porch) => "Seret beranda atau balkon · tiang otomatis",
            Self::Room(_) => "Seret untuk menggambar ruang",
            Self::Post => {
                "Klik sudut lantai atas · pasang pengganti sebelum melepas · Ctrl+P otomatis"
            }
            Self::Guard => "Klik atau seret tepi balkon atau lubang tangga · Ctrl+P otomatis",
            Self::Wall => "Seret sepanjang tepi kotak",
            Self::Door | Self::Window | Self::Arch => "Klik pada dinding",
            Self::Thing(_) => "Klik untuk menaruh, R untuk memutar",
            Self::Erase => "Klik atau seret yang mau dihapus",
            Self::Move => "Seret tapak · R / Shift+R putar · F ikuti jalan",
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
    pub corner: (i8, i8),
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
            corner: (q.x.round() as i8, q.y.round() as i8),
            edge,
            off,
        })
    }
}

fn between(a: i8, b: i8) -> std::ops::RangeInclusive<i8> {
    a.min(b)..=a.max(b)
}

/// All edges from the first one on along its line to where the hand is now.
pub(super) fn along(from: WallEdge, to: Spot) -> impl Iterator<Item = WallEdge> + Clone {
    let (a, b) = match from.axis {
        WallAxis::Horizontal => (from.x, to.cell.0),
        WallAxis::Vertical => (from.z, to.cell.1),
    };
    // Preserve the starting edge even when dragging north or west.
    let step = (b - a).signum();
    (0..=(b - a).abs()).map(move |i| match from.axis {
        WallAxis::Horizontal => WallEdge {
            x: a + i * step,
            ..from
        },
        WallAxis::Vertical => WallEdge {
            z: a + i * step,
            ..from
        },
    })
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
        Tool::Stair(kind, left) => bp
            .place_stair_from(
                0,
                chronicles_build::Flight::manual(to.cell, facing, kind, left),
            )
            .map_err(|_| "Kosongkan kedua ujung dan jalur antartangga")?,
        Tool::Guard | Tool::Post => return Err("Pilih lantai atas dahulu"),
        Tool::Room(kind) => {
            for x in between(from.cell.0, to.cell.0) {
                for z in between(from.cell.1, to.cell.1) {
                    let keep_deck =
                        bp.upper_view() && bp.cells.get(&(x, z)) == Some(&RoomKind::Porch);
                    bp.paint_cell(x, z, kind);
                    if !kind.is_indoor() && !keep_deck {
                        bp.fixtures
                            .retain(|f| f.cell != (x, z) || f.kind.is_exterior());
                    }
                }
            }
        }
        Tool::Wall => {
            let edges: Vec<_> = along(from.edge, to).filter(|&e| held(bp, e)).collect();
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
            let outside_seat = bp.upper_view()
                && ground == Some(false)
                && matches!(
                    kind,
                    FixtureKind::Chair | FixtureKind::Table | FixtureKind::Lamp
                );
            if inside && ground != Some(true) && !outside_seat {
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
            bp.erase_region(from.cell, to.cell);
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
    bp.origin.x = (bp.origin.x + 10 * dx).clamp(-planet::EAST, planet::EAST);
    bp.origin.z = (bp.origin.z + 10 * dz).clamp(-planet::POLE, planet::POLE);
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

impl Gaze {
    /// Frame a large or off-centre site when opening it, without overriding
    /// the player's zoom as they work or switch storeys.
    pub(super) fn house(bp: &Blueprint) -> Self {
        let mut g = Self::default();
        if let Some(rect) = bp.layout_rect(0) {
            let width = (rect.max.x - rect.min.x).max(rect.max.z - rect.min.z);
            if rect.max.x - bp.origin.x > 100 || rect.max.z - bp.origin.z > 100 {
                let (x, z) = bp.pivot();
                let [u, v] = bp.plan_point(x as f32 * 0.1, z as f32 * 0.1);
                g.mid = Vec2::new(u, v);
                g.far *= (width as f32 / 100.).max(1.);
            }
        }
        g
    }

    /// Widen the initial framing when a corner swings towards the camera.
    /// A player who has already zoomed in keeps their working distance.
    pub(super) fn fit_grid(&mut self, degrees: i32) {
        let base = survey::SIDE as f32 * 1.35;
        if self.far >= base {
            let (s, c) = (degrees as f32).to_radians().sin_cos();
            self.far = self.far.max(base * (s.abs() + c.abs()));
        }
    }
    pub(super) fn village(&mut self) {
        self.mid = Vec2::splat(survey::SIDE as f32 / 2.);
        self.pitch = 1.24;
        self.far = survey::SIDE as f32 * 1.35;
        self.yaw = 0.;
    }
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
    session: Res<SimulationSession>,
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
    let board = p.board.active;
    let (o, floor) = if board {
        let (x, z) = p.board.anchor;
        let corner = control.local(GroundPoint {
            x: x * 10,
            z: z * 10,
        });
        (
            corner,
            control.ground_y(corner.x + p.gaze.mid.x, corner.y + p.gaze.mid.y),
        )
    } else {
        let base = p.base(&control);
        p.anchor_height = Some(base);
        (
            control.local(p.draft.origin),
            base + style_for(p.draft.era, p.draft.culture).floor_height + p.lift(),
        )
    };

    // The eye.
    let held = |a, b| f32::from(i8::from(keys.pressed(a)) - i8::from(keys.pressed(b)));
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let turns = mouse
        .as_ref()
        .is_some_and(|m| m.pressed(MouseButton::Right));
    let drags = mouse
        .as_ref()
        .is_some_and(|m| m.pressed(MouseButton::Middle));
    let basis = if board { Vec2::X } else { axis(&p.draft) };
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
    g.mid = (g.mid + inverse_axis(basis).rotate(pan)).clamp(
        Vec2::splat(-6.),
        Vec2::splat(if board {
            survey::SIDE as f32 + 6.
        } else {
            f32::from(MAX_GRID) + 6.
        }),
    );
    if let Some(s) = scroll {
        let notches = match s.unit {
            MouseScrollUnit::Line => s.delta.y,
            MouseScrollUnit::Pixel => s.delta.y / 40.,
        };
        g.far = (g.far * (-0.12 * notches).exp()).clamp(
            4.,
            if board {
                survey::SIDE as f32 * 2.
            } else {
                f32::from(MAX_GRID) * 2.6
            },
        );
    }
    let centre = o + basis.rotate(g.mid);
    let look = Vec3::new(centre.x, floor + 0.6, centre.y);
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
        let mut t = (floor - r.origin.y) / r.direction.y;
        if board && r.direction.y < -0.01 {
            for _ in 0..3 {
                let at = r.origin + *r.direction * t;
                if !at.is_finite()
                    || (at.x - o.x).abs().max((at.z - o.y).abs()) > survey::SIDE as f32 * 2.
                {
                    return None;
                }
                t = (control.ground_y(at.x, at.z) - r.origin.y) / r.direction.y;
            }
        }
        let hit = r.origin + *r.direction * t;
        (t > 0. && t.is_finite()).then_some(Vec2::new(hit.x - o.x, hit.z - o.y))
    });
    if board {
        if let Some(m) = mouse {
            if m.just_pressed(MouseButton::Right) {
                p.swung = 0.;
            }
            let hover = spot.and_then(|uv| p.board.at(uv));
            if p.board.pointer(
                &m,
                over,
                hover,
                p.swung,
                keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
                (&village, &control, &session.0),
            ) {
                p.survey(&village, &control);
            }
        }
        return;
    }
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
        .map(|pos| unshape(&p.draft, inverse_axis(basis).rotate(pos)))
        .filter(|_| !over || p.from.is_some())
        .and_then(Spot::at);
    // A turn changes the arrow even if the cursor is still. Conversely
    // moving within one bay cannot change a stair or fixture preview.
    let by_edge = matches!(
        p.tool,
        Tool::Wall | Tool::Window | Tool::Door | Tool::Arch | Tool::Erase | Tool::Guard
    );
    let same = |a: &Spot, b: &Spot| {
        if p.tool == Tool::Post {
            return a.corner == b.corner;
        }
        a.cell == b.cell && (!by_edge || (a.edge == b.edge && (a.off < 0.22) == (b.off < 0.22)))
    };
    if match (&hover, &p.hover) {
        (Some(a), Some(b)) => !same(a, b),
        (a, b) => a.is_some() != b.is_some(),
    } {
        p.hover = hover;
        // Posts and guards have their own cursor marks. Moving the pointer
        // alone does not require rebuilding the whole working floor.
        p.ghost_dirty |= !matches!(p.tool, Tool::Post | Tool::Guard);
    }

    let Some(mouse) = mouse else { return };
    if mouse.just_pressed(MouseButton::Right) {
        p.swung = 0.;
    }
    if mouse.just_released(MouseButton::Right)
        && p.swung < 6.
        && let Some(at) = hover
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

    pub(super) fn base(&self, control: &direct::Control) -> f32 {
        self.anchor_height
            .unwrap_or_else(|| anchor_ground_y(&self.draft, control))
    }

    /// Something about the plan is new.
    pub(super) fn touch(&mut self) {
        self.anchor_height = None;
        self.ui_dirty = true;
        self.ghost_dirty = true;
    }

    /// Keep the plan as it is now, to come back to.
    pub(super) fn remember(&mut self) {
        if self
            .past
            .last()
            .is_none_or(|(bp, k)| bp != &self.draft || *k != self.level)
        {
            self.past.push((self.draft.clone(), self.level));
        }
        if self.past.len() > 60 {
            self.past.remove(0);
        }
        self.future.clear();
    }

    pub(super) fn undo(&mut self) {
        if let Some((old, k)) = self.past.pop() {
            self.future
                .push((std::mem::replace(&mut self.draft, old), self.level));
            self.level = k;
            self.from = None;
            self.hover = None;
            self.touch();
        }
    }

    pub(super) fn redo(&mut self) {
        if let Some((new, k)) = self.future.pop() {
            self.past
                .push((std::mem::replace(&mut self.draft, new), self.level));
            self.level = k;
            self.from = None;
            self.hover = None;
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
        match Self::on_floor(&mut next, self.level, tool, from, to, self.facing) {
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
        let plot = site_free(&self.draft, control, village, self.editing);
        self.plot_clear = plot.is_ok();
        let why = plot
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
            && !matches!(self.tool,Tool::Move|Tool::Post|Tool::Guard)
            // Nothing vanishes before it is clicked.
            && (self.tool != Tool::Erase || self.from.is_some())
            && Self::on_floor(&mut bp,self.level,self.tool,self.from.unwrap_or(to),to,self.facing).is_err()
        {
            return self.draft.clone();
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
        let basis = if self.board.active {
            Vec2::from_angle((self.board.degrees() as f32).to_radians())
        } else {
            axis(&self.draft)
        };
        let side = if self.board.active {
            survey::SIDE as f32
        } else {
            f32::from(MAX_GRID)
        };
        let tall = if self.roofless {
            3.4
        } else {
            6.5 + self.draft.rise() * f32::from(self.draft.floors - 1 - self.level)
        };
        (0..8)
            .map(|k| {
                let at = |bit: i32, far: f32| if k & bit == 0 { -0.5 } else { far + 0.5 };
                let corner = Vec2::new(at(1, side), at(4, side));
                let offset = if self.board.active {
                    let mid = Vec2::splat(side * 0.5);
                    mid + basis.rotate(corner - mid) - self.gaze.mid
                } else {
                    basis.rotate(corner - self.gaze.mid)
                };
                let p = look + Vec3::new(offset.x, at(2, tall) - 0.6, offset.y);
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

fn grid_marks(k: &mut Kit) {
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

pub(super) fn spawn_marks(
    mut commands: Commands,
    mats: Option<Res<Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(mats) = mats else { return };
    for grid in [true, false] {
        let mut k = Kit::new(1., false, true);
        if grid {
            grid_marks(&mut k);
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
    mut was: Local<Option<(Tool, Facing, Option<Spot>, Option<Spot>)>>,
    mut form: Local<Option<chronicles_build::Frontage>>,
    mut marks: Query<(
        Entity,
        &Marks,
        &mut Mesh3d,
        &mut Transform,
        &mut Visibility,
        &MeshMaterial3d<Drawing>,
    )>,
) {
    let show = if planner.open && !planner.board.active {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    let now = (planner.tool, planner.facing, planner.from, planner.hover);
    let active = planner.open && !planner.board.active;
    let changed = active && form.as_ref() != planner.draft.frontage.as_deref();
    if changed {
        *form = planner.draft.frontage.as_deref().copied();
    }
    let new = active && (was.replace(now) != Some(now) || changed);
    let o = control.local(planner.draft.origin);
    let y = if planner.open && !planner.board.active {
        planner.base(&control)
            + style_for(planner.draft.era, planner.draft.culture).floor_height
            + planner.lift()
    } else {
        0.
    };
    for (e, m, mut shape, mut place, mut vis, _) in &mut marks {
        vis.set_if_neq(show);
        if !planner.open || planner.board.active {
            continue;
        }
        place.set_if_neq(placed(&planner.draft, Vec3::new(o.x, y + 0.02, o.y)));
        if (m.grid && !changed) || !new {
            continue;
        }
        let mut k = Kit::new(1., false, true);
        if m.grid {
            grid_marks(&mut k);
        } else if let Some(to) = planner.hover {
            let from = planner.from.unwrap_or(to);
            let mut bar =
                |a: Vec3, b: Vec3| k.block(a.min(b), a.max(b), Surface::Plaster, Vec3::ONE);
            match planner.tool {
                Tool::Stair(kind, left) => {
                    let f = chronicles_build::Flight::manual(to.cell, planner.facing, kind, left);
                    let point =
                        |(x, z): (i8, i8)| Vec3::new(f32::from(x) + 0.5, 0.08, f32::from(z) + 0.5);
                    let mut prev = point(f.accesses()[0]);
                    for c in f.cells().into_iter().chain([f.accesses()[1]]) {
                        let next = point(c);
                        bar(prev - Vec3::splat(0.045), next + Vec3::splat(0.045));
                        prev = next;
                    }
                    let dir = (prev - point(*f.cells().last().unwrap())).normalize();
                    for side in [-1., 1.] {
                        let tip = prev - dir * 0.35 + Vec3::Y.cross(dir) * 0.24 * side;
                        k.beam(
                            tip,
                            prev,
                            0.075,
                            0.075,
                            Vec3::Y,
                            Surface::Plaster,
                            Vec3::ONE,
                        );
                    }
                }
                Tool::Post => {
                    let (x, z) = to.corner;
                    let p = Vec3::new(f32::from(x), 0.12, f32::from(z));
                    bar(p - Vec3::splat(0.14), p + Vec3::splat(0.14));
                }
                Tool::Wall | Tool::Door | Tool::Window | Tool::Arch | Tool::Guard => {
                    let first = if matches!(planner.tool, Tool::Wall | Tool::Guard) {
                        from.edge
                    } else {
                        to.edge
                    };
                    let to = if matches!(planner.tool, Tool::Wall | Tool::Guard) {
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
        k.fit(&planner.draft);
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
    fn selecting_the_lodge_frames_both_wings_and_previews_each_floor() {
        let mut p = Planner::default();
        let v = Village::default();
        let c = direct::Control::default();
        p.apply_action(BuildAction::Turn(Dial::Preset, false), &v, &c);
        assert_eq!(p.preset, HousePreset::Lodge);
        assert_eq!(p.draft.floors, 2);
        assert!(p.gaze.far > Gaze::default().far);
        assert_eq!(p.gaze.mid, Vec2::new(8., 7.));
        let land = frame::Land::flat();
        for level in 0..2 {
            if level > 0 {
                p.change_floor(FloorAction::Up, &v, &c);
            }
            let preview = mesh::cutaway(&p.draft, &land, p.level);
            assert!(preview.shell.count_vertices() > 3);
            let pos = preview
                .shell
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(pos.iter().flatten().all(|v| v.is_finite()));
            assert!(pos.iter().any(|pnt| pnt[1] > p.lift() + 1.));
        }
        let street = mesh::raise_far(&p.draft, &land);
        assert!(street.roof.count_vertices() > 3);
        let top = street
            .roof
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(top.iter().any(|pnt| pnt[1] > 2. * p.draft.rise()));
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
        assert!(Spot::at(Vec2::new(19.8, 5.)).is_some());
        assert!(Spot::at(Vec2::new(f32::from(MAX_GRID) + 1., 5.)).is_none());
    }
}
