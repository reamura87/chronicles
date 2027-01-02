//! Village layer of the ordinary blueprint editor. A sketch lives only
//! while editing. Changes are applied as one transaction on Enter.
use super::*;
use chronicles_build::district::{Cell, District, Land, Proposal, Sketch};
use chronicles_core::farm::spot;
// The survey window and its routing cache stay the same size as lots grow.
pub(super) const SIDE: i32 = 40;
pub(super) const OFFSET: i32 = (SIDE - chronicles_build::MAX_GRID as i32) / 2;
#[path = "survey_grid.rs"]
mod grid;
#[path = "survey_route.rs"]
mod route;
#[cfg(test)]
#[path = "survey_tests.rs"]
mod tests;
#[path = "survey_view.rs"]
mod view;
pub(super) use grid::TURN;
pub(super) use view::show;

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Brush {
    #[default]
    House,
    Store,
    Road,
    Contour,
    Field,
    Pen,
    Wall,
    Gate,
    Dig,
    Fill,
    Clear,
}
impl Brush {
    pub(super) const ALL: [Self; 11] = [
        Self::House,
        Self::Store,
        Self::Road,
        Self::Contour,
        Self::Field,
        Self::Pen,
        Self::Wall,
        Self::Gate,
        Self::Dig,
        Self::Fill,
        Self::Clear,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::House => "Rumah",
            Self::Store => "Gudang",
            Self::Road => "Jalan lurus",
            Self::Contour => "Jalan kontur",
            Self::Field => "Ladang",
            Self::Pen => "Kandang",
            Self::Wall => "Tembok",
            Self::Gate => "Gerbang",
            Self::Dig => "Gali",
            Self::Fill => "Timbun",
            Self::Clear => "Hapus",
        }
    }
    pub(super) fn hint(self) -> &'static str {
        match self {
            Self::House | Self::Store => {
                "Sambung bidang untuk bentuk L atau U. Gambar jalan dulu agar dinding mengikuti tikungan."
            }
            Self::Road => "Seret ruas jalan. Tekan C untuk mengikuti kontur.",
            Self::Contour => {
                "Seret untuk mengikuti lereng. Shift + klik memberi titik belok. Tekan C untuk jalan lurus."
            }
            Self::Field => "Perintahkan Bertani di dekat ladang. Alirkan air ke tepi bedeng.",
            Self::Pen => "Klik pusat lahan 5 × 5 m dekat gudang, lalu perintahkan Beternak.",
            Self::Wall => "Seret dinding. Pasang gerbang untuk membuka jalan masuk.",
            Self::Gate => {
                "Klik untuk memasang atau mengubah gerbang. Kuning terbuka, merah tertutup."
            }
            Self::Dig => "Seret parit. Ulangi untuk memperdalam 25 cm per sapuan.",
            Self::Fill => "Timbun 25 cm dengan tanah galian. Air mengikuti lereng.",
            Self::Clear => "Seret untuk menghapus zona atau jalan. Tanah yang sudah diubah tetap.",
        }
    }
    fn land(self, at: Cell) -> Land {
        match self {
            Self::House => Land::House,
            Self::Store => Land::Store,
            Self::Road | Self::Contour => Land::Road,
            Self::Field => Land::Field,
            Self::Pen => Land::Pen(at),
            Self::Wall => Land::Wall,
            Self::Gate => Land::Gate,
            _ => Land::Clear,
        }
    }
}

#[derive(Default)]
pub(super) struct Board {
    pub active: bool,
    pub brush: Brush,
    scale: usize,
    frame: grid::Frame,
    pub(super) last: Option<Cell>,
    via: Option<Cell>,
    route: route::Router,
    pub anchor: Cell,
    pub hover: Option<Cell>,
    pub from: Option<Cell>,
    pub sketch: Sketch,
    past: Vec<Sketch>,
    future: Vec<Sketch>,
    pub preview: Option<Proposal>,
    pub revision: u64,
}
impl Board {
    pub fn snap(&self) -> i32 {
        [1, 2, 5][self.scale]
    }
    pub fn cycle(&mut self) {
        self.scale = (self.scale + 1) % 3;
        self.cancel_stroke();
        self.revision += 1;
    }
    pub fn choose(&mut self, b: Brush) {
        self.brush = b;
        self.cancel_stroke();
    }
    pub(in crate::build) fn no_route(&self) -> bool {
        self.brush == Brush::Contour && self.route.failed()
    }
    fn reserved(&self, district: &District, cell: Cell) -> bool {
        self.sketch
            .paint
            .get(&cell)
            .copied()
            .or_else(|| district.at(cell))
            .is_some_and(|kind| !matches!(kind, Land::Clear | Land::House | Land::Store))
    }
    fn edit(&mut self, district: &District, brush: Brush, from: Cell, to: Cell) {
        let mut next = self.sketch.clone();
        if brush == Brush::Pen {
            next.pen(to);
        } else if brush == Brush::Gate {
            let old = next.paint.get(&to).copied().or_else(|| district.at(to));
            next.put(
                to,
                if old == Some(Land::Gate) {
                    Land::ClosedGate
                } else {
                    Land::Gate
                },
            );
        } else {
            self.stroke(brush, from, to, |cell| match brush {
                Brush::Fill => next.raise(cell, 1),
                Brush::Dig => next.raise(cell, -1),
                Brush::House | Brush::Store if self.reserved(district, cell) => {}
                Brush::House | Brush::Store => next.zone(
                    cell,
                    brush.land(cell),
                    (self.anchor.0 + SIDE / 2, self.anchor.1 + SIDE / 2),
                    self.degrees(),
                ),
                Brush::Contour
                    if next
                        .paint
                        .get(&cell)
                        .copied()
                        .or_else(|| district.at(cell))
                        .is_some_and(Land::gate) => {}
                other => next.put(cell, other.land(cell)),
            });
        }
        if self.sketch == next {
            return;
        }
        self.past.push(std::mem::replace(&mut self.sketch, next));
        if self.past.len() > 60 {
            self.past.remove(0);
        }
        self.future.clear();
    }
    pub fn pointer(
        &mut self,
        mouse: &ButtonInput<MouseButton>,
        over: bool,
        hover: Option<Cell>,
        swung: f32,
        shift: bool,
        (v, c, sim): (&Village, &direct::Control, &SimulationEngine),
    ) -> bool {
        let district = &v.ledger.district;
        self.hover = hover.filter(|_| !over);
        if self.hover.is_some() {
            self.last = self.hover;
        }
        if mouse.just_pressed(MouseButton::Left) {
            if self.brush == Brush::Contour && shift && self.hover.is_some() {
                self.via = if self.via == self.hover {
                    None
                } else {
                    self.hover
                };
                self.revision += 1;
                self.from = None;
            } else {
                self.from = self.hover;
            }
        }
        if self.brush == Brush::Contour {
            self.follow(v, c, sim);
        }
        if mouse.just_released(MouseButton::Left)
            && let Some((from, to)) = self.from.take().zip(self.hover)
        {
            if self.brush == Brush::Contour {
                if self.route.failed() {
                    return false;
                }
                self.via = None;
            }
            self.edit(district, self.brush, from, to);
            return true;
        }
        if mouse.just_released(MouseButton::Right)
            && swung < 6.
            && let Some(at) = self.hover
        {
            self.from = None;
            if self.via.take().is_some() {
                self.revision += 1;
                return false;
            }
            self.edit(district, Brush::Clear, at, at);
            return true;
        }
        false
    }
}

impl Planner {
    pub(super) fn switch_board(&mut self, v: &Village, c: &direct::Control) {
        self.from = None;
        self.hover = None;
        self.pending_llm = None;
        self.start_requested = false;
        self.board.active = !self.board.active;
        self.board.cancel_stroke();
        self.gaze = draft::Gaze::house(&self.draft);
        if self.board.active {
            if self.board.sketch.empty() {
                self.board.anchor = (
                    self.draft.origin.x.div_euclid(10) - OFFSET,
                    self.draft.origin.z.div_euclid(10) - OFFSET,
                );
            }
            self.gaze.village();
            self.gaze.fit_grid(self.board.degrees());
            self.survey(v, c);
        } else {
            self.judge(v, c);
        }
        self.touch();
    }
    pub(super) fn village_key(&mut self, k: Knob, v: &Village, c: &direct::Control) {
        let b = &mut self.board;
        match k {
            Knob::Undo => {
                if let Some(old) = b.past.pop() {
                    b.future.push(std::mem::replace(&mut b.sketch, old));
                }
            }
            Knob::Redo => {
                if let Some(next) = b.future.pop() {
                    b.past.push(std::mem::replace(&mut b.sketch, next));
                }
            }
            Knob::Stake => {
                self.start_requested = true;
                return;
            }
            Knob::Close => {
                self.switch_board(v, c);
                return;
            }
            _ => return,
        }
        b.cancel_stroke();
        self.survey(v, c);
    }
    pub(super) fn survey(&mut self, v: &Village, c: &direct::Control) {
        let board = &mut self.board;
        board.revision += 1;
        board.preview = None;
        let s = &board.sketch;
        let result = if s.empty() {
            Err("Pilih alat lalu gambar pada kisi")
        } else {
            plan_on_land(s, &self.draft, v, c)
        };
        self.good = false;
        self.status = match result {
            Err(reason) => reason.into(),
            Ok((proposal, next)) => {
                let cost = proposal.materials;
                let n = proposal.buildings.len();
                self.good = true;
                let count = s.paint.len() - proposal.unused.len();
                let mut text = format!(
                    "{n} bangunan · {count} m² zona\nSisa tanah {:.2} m³",
                    next.soil() as f32 * 0.25
                );
                if !proposal.unused.is_empty() {
                    use std::fmt::Write;
                    let _ = write!(text, "\n{} m² dibiarkan terbuka", proposal.unused.len());
                }
                if !cost.is_empty() {
                    text.push_str("\nTembok · ");
                    text.push_str(&materials::words(cost));
                }
                board.preview = Some(proposal);
                text
            }
        };
        self.touch();
    }
}

/// Both the preview and final transaction fit footprints to the *proposed*
/// grade. The same street can be drawn before or after its neighbours.
fn plan_on_land(
    sketch: &Sketch,
    draft: &Blueprint,
    v: &Village,
    c: &direct::Control,
) -> Result<(Proposal, terrain::Earth), &'static str> {
    let earth = c.earth.graded(&sketch.elevation)?;
    let plan = sketch.compose_on(
        &v.ledger.district,
        draft.era,
        draft.culture,
        terrain::land().0,
        |(x, z)| {
            if !on_map((x, z)) {
                return None;
            }
            let p = spot((x, z));
            if c.lanes.at(p) == chronicles_core::Tread::Laid
                || c.paving.0.contains(&(x, z))
                || v.ledger.any_building_at(p).is_some()
            {
                return None;
            }
            let h = if planet::home(x, z) {
                if c.water.blocked(x, z) || !terrain::dry(x, z) {
                    return None;
                }
                if !earth.walkable_grade((x, z)) {
                    return None;
                }
                earth.height(x as f32 + 0.5, z as f32 + 0.5)
            } else {
                let g = IVec2::new(x, z);
                let s = c.surface(g);
                if s.site.ocean
                    || s.site.water > 0.
                    || s.channel
                    || s.flood
                    || s.site.summit.lava > 0.
                    || cave::at(g).is_some_and(|m| m.mouth_clear(p))
                    || country::soon(g).is_some_and(|r| r.blocked(p))
                {
                    return None;
                }
                s.site.bed
            };
            h.is_finite().then_some((h * 1000.).round() as i32)
        },
    )?;
    // Recheck a previously laid street when earthworks are drawn last.
    // The live walk map still describes the old terrain until commit.
    for &(x, z) in sketch.elevation.keys() {
        for cell in [(x, z), (x - 1, z), (x, z - 1), (x - 1, z - 1)] {
            if plan.ground.at(cell).is_some_and(Land::street) && !earth.walkable_grade(cell) {
                return Err("Perubahan tanah memutus jalan. Ratakan atau alihkan jalurnya.");
            }
        }
    }
    Ok((plan, earth))
}

fn on_map((x, z): Cell) -> bool {
    x.unsigned_abs() < (planet::EAST / 10 - 1) as u32
        && z.unsigned_abs() < (planet::POLE / 10 - 1) as u32
}

pub(crate) fn valid(d: &District) -> bool {
    d.cells().all(|(p, _)| on_map(p))
}

pub(crate) fn lanes(
    town: Option<&std::sync::Arc<chronicles_build::town::Town>>,
    d: &District,
) -> std::sync::Arc<chronicles_core::Lanes> {
    let base = town::lanes(town);
    let mut roads = d
        .cells()
        .filter_map(|(at, use_)| use_.street().then_some(at))
        .peekable();
    if roads.peek().is_none() {
        base
    } else {
        std::sync::Arc::new(base.with_streets(roads))
    }
}

pub(crate) fn protected(
    v: &Village,
    sim: &SimulationEngine,
    c: &direct::Control,
    (x, z): Cell,
) -> bool {
    [(x, z), (x - 1, z), (x, z - 1), (x - 1, z - 1)]
        .into_iter()
        .any(|cell| {
            occupied(v, sim, cell)
                || v.ledger
                    .district
                    .at(cell)
                    .is_some_and(|k| k.barrier() || k.street())
                || c.building_obstacles.iter().any(|r| r.contains(spot(cell)))
        })
}

fn occupied(v: &Village, sim: &SimulationEngine, at: Cell) -> bool {
    let p = spot(at);
    v.ledger.any_building_at(p).is_some()
        || sim.world().farm.bed(at).is_some()
        || sim.pastures().any(|(_, yard)| yard.footprint().contains(p))
}

/// Use the same access gap as the farmer and keeper's site search.
fn work_space(bp: &Blueprint, cell: Cell, kind: Land) -> bool {
    let gap = match kind {
        Land::Field => BESIDE,
        Land::Pen(center) if center == cell => BESIDE + chronicles_sim::company::Pasture::HALF,
        _ => return true,
    };
    beside(bp, spot(cell)).is_none_or(|d| d > gap)
}

pub(super) fn check_access(d: &District, bp: &Blueprint) -> Result<(), &'static str> {
    if d.is_empty() {
        return Ok(());
    }
    let margin = (chronicles_sim::company::Pasture::HALF + BESIDE + 9) / 10;
    let origin = (bp.origin.x.div_euclid(10), bp.origin.z.div_euclid(10));
    let edge = i32::from(chronicles_build::MAX_GRID);
    let reach = if bp.bearing.straight() {
        edge
    } else {
        2 * edge
    };
    if d.near(origin, reach + margin)
        .any(|(cell, kind)| !work_space(bp, cell, kind))
    {
        return Err("Sisakan ruang kerja antara lahan dan bangunan");
    }
    Ok(())
}

pub(crate) fn ground_ok(
    c: &direct::Control,
    v: &Village,
    sim: &SimulationEngine,
    cell: Cell,
    kind: Land,
    old: Option<Land>,
) -> Result<(), &'static str> {
    if !on_map(cell) {
        return Err("Di luar batas dunia");
    }
    let (x, z) = cell;
    let p = spot(cell);
    if occupied(v, sim, cell) {
        return Err("Ada bangunan, bedeng atau ternak di petak itu");
    }
    if kind == Land::Clear {
        return Ok(());
    }
    if planet::home(x, z) {
        if c.water.blocked(x, z) || !terrain::dry(x, z) {
            return Err("Lahan tergenang. Alihkan air dahulu");
        }
        if !c.area.open(p) && !old.is_some_and(Land::solid) {
            return Err("Petak terhalang pohon, batu atau bangunan");
        }
        if (x * x + z * z) < 49 {
            return Err("Jangan tutup pusat desa");
        }
    } else {
        let g = IVec2::new(x, z);
        let land = c.surface(g);
        let edge = |x| chronicles_core::harvest::NodeId {
            seed: terrain::land().0,
            x,
            z: i32::MIN,
            source: chronicles_core::harvest::Source::Tree,
        };
        if land.site.ocean
            || land.site.water > 0.
            || land.channel
            || land.flood
            || land.site.summit.lava > 0.
            || cave::at(g).is_some_and(|m| m.mouth_clear(p))
            || country::soon(g).is_some_and(|r| r.blocked(p))
            || c.sites
                .range(edge(p.x - 10)..edge(p.x + 11))
                .any(|n| !c.removed.contains(n) && n.position().distance_squared(p) <= 100)
        {
            return Err("Petak terhalang atau tergenang");
        }
    }
    if matches!(kind, Land::Field | Land::Pen(_)) {
        if !farm::fits(c, cell) || c.paving.0.contains(&cell) {
            return Err("Lahan tani atau kandang perlu tanah lapang dan landai");
        }
        if v.ledger
            .buildings
            .values()
            .any(|b| !work_space(&b.blueprint, cell, kind))
        {
            return Err("Sisakan ruang kerja antara lahan dan bangunan");
        }
    }
    if let Land::Pen(center) = kind
        && center == cell
    {
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for (a, b) in chronicles_build::district::yard(center) {
            let h = if planet::home(a, b) {
                c.earth.vertex(a, b)
            } else {
                c.surface(IVec2::new(a, b)).site.bed
            };
            lo = lo.min(h);
            hi = hi.max(h);
        }
        if hi - lo >= 0.45 {
            return Err("Ratakan petak kandang dahulu");
        }
    }
    Ok(())
}

/// Validate against the proposed heights and road map. Keep the old sparse
/// layers until every plot, wall, actor and material has been checked.
fn commit(
    p: &Planner,
    c: &mut direct::Control,
    v: &mut Village,
    sim: &mut SimulationEngine,
    who: &chronicles_ids::CharacterId,
) -> Result<usize, String> {
    let sketch = &p.board.sketch;
    if sketch.empty() {
        return Err("Gambar rencana desa dahulu".into());
    }
    if !sketch.paint.keys().copied().all(on_map) {
        return Err("Di luar batas dunia".into());
    }
    if !identity::alive(sim, who) {
        return Err("Tidak dapat membangun".into());
    }
    let (plan, ground) = plan_on_land(sketch, &p.draft, v, c)?;
    let need = plan.materials;
    if sim.world().harvest.load(who).least(need) != need {
        return Err(format!("Bawa bahan tembok · {}", materials::words(need)));
    }
    let count = plan.buildings.len();
    for &(x, z) in sketch.elevation.keys() {
        for cell in [(x, z), (x - 1, z), (x, z - 1), (x - 1, z - 1)] {
            if occupied(v, sim, cell)
                || v.ledger.district.at(cell).is_some_and(|k| k.barrier())
                || c.building_obstacles.iter().any(|r| r.contains(spot(cell)))
            {
                return Err("Galian mengenai fondasi, pagar atau bedeng".into());
            }
        }
    }
    let old_earth = std::mem::replace(&mut c.earth, ground);
    let old = std::mem::replace(&mut v.ledger.district, plan.ground);
    let accept = || -> Result<(), String> {
        let d = &v.ledger.district;
        for (&at, &paint) in &sketch.paint {
            let land = d.at(at).unwrap_or(paint);
            if old.at(at) == Some(land) {
                continue;
            }
            if matches!(land, Land::House | Land::Store) {
                continue;
            }
            ground_ok(c, v, sim, at, land, old.at(at))
                .map_err(|why| format!("{} · petak {}, {}", why, at.0, at.1))?;
        }
        for bp in &plan.buildings {
            site_clear(bp, c, v).map_err(|why| {
                format!(
                    "{} · tapak {}, {}",
                    why,
                    bp.origin.x.div_euclid(10),
                    bp.origin.z.div_euclid(10)
                )
            })?;
            if farm::occupied(sim, bp) {
                return Err("Tapak menutupi ladang atau kandang".into());
            }
        }
        let mut obstacles = c.building_obstacles.clone();
        obstacles.extend(d.walls());
        let area = direct::area_with_buildings(&c.removed, &c.earth, &c.water, &obstacles);
        for i in 0..roster::len() {
            if let Some(s) = sim.world().spatial_state(&direct::actor(i)) {
                let at = s.position();
                if (c.area.open(at) && !area.open(at))
                    || d.at((at.x.div_euclid(10), at.z.div_euclid(10)))
                        .is_some_and(Land::solid)
                {
                    return Err("Tembok atau tanah menghalangi warga".into());
                }
            }
        }
        Ok(())
    };
    let result = accept().and_then(|_| {
        v.ledger
            .stake_block(plan.buildings)
            .map_err(|e| e.to_string())
    });
    if let Err(reason) = result {
        c.earth = old_earth;
        v.ledger.district = old;
        return Err(reason);
    }
    if !need.is_empty() {
        let given = sim.hand_over(who, need);
        debug_assert_eq!(given, need);
    }
    for &cell in sketch.paint.keys() {
        let next = v.ledger.district.at(cell);
        let was = old.at(cell);
        if was == next {
            continue;
        }
        if was == Some(Land::Field) || next == Some(Land::Field) {
            c.water.irrigate(cell, next == Some(Land::Field));
        }
        if was.is_some_and(|k| k.street() || k.barrier()) {
            c.paving.0.remove(&cell);
            c.paving.1.remove(&cell);
        }
        if next.is_some_and(|k| k.street() || k.barrier())
            && cell.0.abs().max(cell.1.abs()) < hydro::EXTENT
        {
            c.paving.0.insert(cell);
            if next.is_some_and(|k| k.street() || k.gate()) {
                c.paving.1.insert(cell);
            }
        }
    }
    v.layout_epoch = v.layout_epoch.wrapping_add(1);
    rebuild_walk_area(c, v);
    Ok(count)
}

pub(super) fn stake(
    p: &mut Planner,
    c: &mut direct::Control,
    v: &mut Village,
    sim: &mut SimulationEngine,
    player: &mut market::Player,
) {
    match commit(p, c, v, sim, &direct::actor(player.index)) {
        Err(reason) => {
            p.good = false;
            p.status = reason;
        }
        Ok(n) => {
            p.open = false;
            p.board = Board::default();
            player.feedback = format!("Rencana desa diterapkan · {n} bangunan dipatok");
        }
    }
    p.touch();
}
