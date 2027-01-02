//! Selection is local to the editor. The blueprint owns each flight,
//! support and rail, including changes made after staking a plan.
use super::*;
use draft::Spot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FloorAction {
    Down,
    Up,
    Add,
    Remove,
    Reset,
}

impl Planner {
    pub(super) fn lift(&self) -> f32 {
        self.draft.rise() * f32::from(self.level)
    }

    pub(super) fn change_floor(
        &mut self,
        action: FloorAction,
        village: &Village,
        control: &direct::Control,
    ) {
        use FloorAction::*;
        let count = self.draft.floors;
        let at = self.level;
        match action {
            Down => self.level = at.saturating_sub(1),
            Up => self.level = (at + 1).min(count - 1),
            Reset => {
                let mut next = self.draft.clone();
                if next.reset_fittings(at).is_err() {
                    self.status = "Pilih lantai atas dahulu".into();
                    self.ui_dirty = true;
                    return;
                }
                if next != self.draft {
                    self.remember();
                    self.draft = next;
                }
            }
            Add | Remove => {
                if action == Remove && (count == 1 || at + 1 != count) {
                    self.status = "Pilih lantai teratas untuk menghapusnya".into();
                    self.ui_dirty = true;
                    return;
                }
                let mut next = self.draft.clone();
                let result = if action == Add {
                    next.add_storey()
                } else {
                    next.remove_top()
                };
                if let Err(why) = result {
                    self.status = why.to_string();
                    self.ui_dirty = true;
                    return;
                }
                self.remember();
                self.level = next.floors - 1;
                self.draft = next;
            }
        }
        self.roofless = true;
        self.hover = None;
        self.from = None;
        self.took = None;
        self.judge(village, control);
        self.touch();
    }

    /// Editing an upper plan must never replace the root's location,
    /// material style, or any other floor.
    pub(super) fn on_floor(
        bp: &mut Blueprint,
        level: u8,
        tool: Tool,
        from: Spot,
        to: Spot,
        facing: Facing,
    ) -> Result<(), &'static str> {
        match tool {
            Tool::Move => return draft::apply(bp, tool, from, to, facing),
            Tool::Stair(shape, left) => {
                let start = level.min(bp.floors.saturating_sub(2));
                let flight = chronicles_build::Flight::manual(to.cell, facing, shape, left);
                return bp
                    .place_stair_from(start, flight)
                    .map_err(|_| "Kosongkan kedua ujung dan jalur antartangga");
            }
            Tool::Post | Tool::Guard if level == 0 => {
                return Err("Pilih lantai yang ditopang dengan PageUp");
            }
            Tool::Post => {
                return bp.flip_post(level, to.corner).map_err(|e| match e {
                    chronicles_build::BlueprintError::UnsupportedDeck => {
                        "Pasang tiang pengganti di sudut sebelah dahulu"
                    }
                    _ => "Pilih sudut bagian lantai yang menjorok",
                });
            }
            Tool::Guard => {
                return bp
                    .flip_guards(level, draft::along(from.edge, to))
                    .map_err(|_| "Pilih tepi balkon atau lubang tangga tanpa dinding");
            }
            _ => {}
        }
        let x = from.cell.0.min(to.cell.0)..=from.cell.0.max(to.cell.0);
        let z = from.cell.1.min(to.cell.1)..=from.cell.1.max(to.cell.1);
        let touched = |(i, j)| x.contains(&i) && z.contains(&j);
        if matches!(tool, Tool::Erase | Tool::Room(RoomKind::Porch))
            && level + 1 < bp.floors
            && bp.level_cells(level + 1).keys().any(|&p| touched(p))
        {
            // A single click can erase a chair without taking away its floor.
            if from.cell != to.cell || tool != Tool::Erase {
                return Err("Kecilkan lantai di atas bagian ini dahulu");
            }
        }
        for f in bp.flights_on(level) {
            match tool {
                Tool::Thing(_) if f.reserved(to.cell) => return Err("Sisakan jalur tangga"),
                Tool::Erase | Tool::Room(RoomKind::Porch)
                    if (tool != Tool::Erase || from.cell != to.cell)
                        && f.cells().into_iter().chain(f.accesses()).any(touched) =>
                {
                    return Err("Petak ini diperlukan untuk tangga");
                }
                _ => {}
            }
        }
        let erase_stair = tool == Tool::Erase && bp.flights_on(level).any(|f| f.reserved(to.cell));
        let check_erase = |plan: &Blueprint| {
            if erase_stair && !plan.cells.contains_key(&to.cell) {
                return Err("Petak ini diperlukan untuk tangga");
            }
            Ok(())
        };
        if level > 0 {
            let mut plan = bp.storey(level);
            if matches!(tool, Tool::Door | Tool::Arch)
                && !to
                    .edge
                    .neighbors()
                    .iter()
                    .all(|c| plan.cells.contains_key(c))
            {
                return Err("Pintu harus menerus ke ruangan atau balkon");
            }
            if let Tool::Thing(k) = tool
                && k.is_exterior()
                && (!matches!(
                    k,
                    FixtureKind::Bench | FixtureKind::Planter | FixtureKind::Lantern
                ) || plan.cells.get(&to.cell) != Some(&RoomKind::Porch))
            {
                return Err("Letakkan bangku, pot atau lentera di balkon");
            }
            if matches!(tool, Tool::Room(_))
                && x.clone().any(|i| z.clone().any(|j| !plan.in_canvas(i, j)))
            {
                return Err("Di luar batas denah");
            }
            let size = plan.cells.len();
            draft::apply(&mut plan, tool, from, to, facing)?;
            if tool == Tool::Room(RoomKind::Porch)
                || (tool == Tool::Erase && size != plan.cells.len())
            {
                plan.connect_decks(from.cell, to.cell);
            }
            check_erase(&plan)?;
            if tool == Tool::Erase
                && level + 1 < bp.floors
                && !plan.cells.contains_key(&to.cell)
                && bp.level_cells(level + 1).contains_key(&to.cell)
            {
                return Err("Petak menopang lantai atas");
            }
            if matches!(tool, Tool::Room(_)) {
                bp.project_storey(level, plan)
            } else {
                bp.replace_storey(level, plan)
            }
            .map_err(|_| "Lantai tidak tersedia")
        } else {
            draft::apply(bp, tool, from, to, facing)?;
            check_erase(bp)?;
            if tool == Tool::Erase
                && bp.floors > 1
                && !bp.cells.contains_key(&to.cell)
                && bp.level_cells(1).contains_key(&to.cell)
            {
                return Err("Petak menopang lantai atas");
            }
            Ok(())
        }
    }

    pub(super) fn reset_rooms(&mut self, clear: bool) {
        let k = self.level;
        if k == 0 && clear {
            self.draft.cells.clear();
            self.draft.walls.clear();
            self.draft.fixtures.clear();
            self.draft.design_notes.clear();
            self.draft.frontage = None;
            return;
        }
        let mut plan = self.draft.storey(k);
        if clear {
            plan.cells.clear();
            plan.walls.clear();
            plan.fixtures.clear();
            for f in self.draft.flights_on(k) {
                for (x, z) in f.cells().into_iter().chain(f.accesses()) {
                    plan.paint_cell(x, z, RoomKind::Hall);
                }
            }
        } else {
            adapt_to_era_culture(&mut plan);
            for f in self.draft.flights_on(k) {
                plan.fixtures.retain(|item| !f.reserved(item.cell));
            }
            if k > 0 {
                plan.fixtures.retain(|item| !item.kind.is_exterior());
                for e in plan.exterior_entries() {
                    if !plan.cells.contains_key(&e.outside) {
                        plan.walls.insert(e.edge, WallKind::Solid);
                    }
                }
            }
        }
        if k == 0 {
            self.draft = plan;
        } else {
            let _ = self.draft.replace_storey(k, plan);
        }
    }
}
