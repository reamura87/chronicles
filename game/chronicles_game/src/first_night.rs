//! Debug 004. A reachable starter patch plus streamed planetary foraging.
//! Inventory is separate from the legacy harvest ledger and its conservation rules.
use hud::{Aim, Face, Press};
use inventory::ItemKind;

use super::*;
use chronicles_core::harvest::{NodeId, Source};
use chronicles_motion::act::Act;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};
mod art;
pub(crate) mod forage;
pub(crate) use forage::{stream, wild};
#[cfg(test)]
mod tests;

/// Exercise the actual shortcuts and fuel ledger in capture mode only.
pub(crate) fn warm_preview(
    mut frame: Local<u32>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut timber: ResMut<timber::Timber>,
) {
    *frame += 1;
    let mode = highlands::preview();
    if *frame == 16 && mode.fire {
        let camp = timber.night.as_mut().unwrap();
        let branch = camp.finds.iter_mut().find(|f| !f.taken && f.kind == Branch).unwrap();
        branch.taken = true;
        camp.kit.take(Branch);
        keys.press(KeyCode::ControlLeft);
        keys.press(KeyCode::Digit8);
    }
    if *frame == 20 && mode.coat {
        keys.press(KeyCode::ControlLeft);
        keys.press(KeyCode::Digit9);
    }
    if matches!(*frame, 17 | 21) {
        keys.release(KeyCode::ControlLeft);
        keys.release(KeyCode::Digit8);
        keys.release(KeyCode::Digit9);
    }
}

pub(crate) fn capture(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut exit: EventWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
    *frame += 1;
    // Optional in-memory integration check for the screenshot harness. Never writes a slot.
    if *frame == 35 && std::env::args().any(|a| a == "--check-wood-004") {
        commands.queue(|world: &mut World| {
            let original = save::encode(world).expect("original solo session");
            timber::check_save(world);
            save::restore(world, &original).expect("resume original session");
        });
    }
    if *frame == 55 {
        commands.queue(|world: &mut World| {
            let cold = |w:&World| {
                let f = w.get_resource::<folk::Folk>()?;
                Some(f.society.get(f.mind(0))?.body.cold)
            };
            let before=cold(world);
            let fire=world.resource::<folk::Folk>().warmth.fire;
            let bytes = save::encode(world).expect("encode solo session");
            save::restore(world, &bytes).expect("restore solo session");
            assert_eq!(fire,world.resource::<folk::Folk>().warmth.fire);
            assert_eq!(before,cold(world),"thermal state changed on reload");
            if let Some(saved)=before {
                assert_eq!(world.resource::<direct::Control>().wind.cold,saved);
            }
            println!("Debug 004 save roundtrip OK");
        });
    }
    if *frame == 56 && std::env::args().any(|a| a == "--storm-004" || a == "--rain-004") {
        commands.queue(|world: &mut World| {
            world.resource_mut::<weather::Weather>().preview_storm();
        });
    }
    if *frame == 56 && highlands::preview().snow && std::env::args().any(|a| a == "--snowfall-004")
    {
        commands.queue(|world: &mut World| world.resource_mut::<weather::Weather>().preview_snow());
    }
    if (*frame == 96 || *frame == 216)
        && (highlands::preview().snow || highlands::preview().scree || highlands::preview().foothill)
    {
        commands.queue(|world: &mut World| {
            let c = world.resource::<direct::Control>();
            let pos = world.resource::<SimulationSession>().0.world().spatial_state(&direct::actor(0)).unwrap().position();
            let g = IVec2::new(pos.x.div_euclid(10),pos.z.div_euclid(10));
            let local = c.local(pos);
            let floor = c.own_ground(local.x,local.y);
            let depth = highlands::snow::underfoot(c,g);
            let weather = world.resource::<weather::Weather>();
            println!("After reload | {g:?} | floor {floor:.2} m | powder {:.1} cm | sky {:?} | snowfall {:.2}", depth*100., weather.kind(),weather.snow());
            let f=world.resource::<folk::Folk>();
            let (shiver,air)=f.frost(0);
            println!("Cold | load {:.3} | hypothermia {:.3} | shiver {shiver:.3} | air {air:.3} | weakness {:.3}",c.wind.cold.load,c.wind.hypothermia,f.condition(0).weak);
            println!("Survival | down {} | critical {:.3} | fire {} | coat {} | warming {}",c.lies,c.wind.cold.critical,c.wind.fire,c.wind.thick,c.wind.warming);
            if highlands::preview().snow && depth>0. {
                assert!((floor-c.floor(local.x,local.y,false)).abs()<0.01);
            }
            if highlands::preview().walk {
                let stamped=c.tracks.steps.iter().filter(|p| **p!=Vec4::ZERO).count();
                let contrast=c.tracks.steps[0].zw().length();
                println!("Walking | position {pos:?} | footprints {stamped} | newest {contrast:.2}");
            }
        });
    }
    if *frame == 68 && std::env::args().any(|a| a == "--settings-004") {
        commands.queue(|world: &mut World| world.resource_mut::<settings::Settings>().open = true);
    }
    // Optional fixed-step series after the distant terrain has streamed in.
    // Adjacent frames let us measure isolated flashes separately from wind.
    // Full-rate capture is opt-in. Ordinary stability runs sample 15 frames.
    static FILM: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let film = *FILM.get_or_init(|| {
        highlands::preview().cold && std::env::args().any(|a| a == "--breath-film-004")
    });
    let series = film || std::env::args().any(|a| a == "--stability-004");
    if series && highlands::preview().cold && (64..184).contains(&*frame)
        && (film || *frame % 8 == 0) {
        std::fs::create_dir_all("target").expect("cold preview");
        commands.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/breath-{}.png", *frame)));
    }
    if series && (212..216).contains(&*frame) {
        std::fs::create_dir_all("target").expect("preview");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/canopy-{}.png", *frame)));
    }
    if *frame == (if series { 220 } else { 100 }) {
        std::fs::create_dir_all("target").expect("preview");
        commands.spawn(Screenshot::primary_window()).observe(
            |shot: Trigger<ScreenshotCaptured>, mut done: EventWriter<AppExit>| {
                save_to_disk("target/first-night.png")(shot);
                done.write(AppExit::Success);
            },
        );
    }
    if *frame == 600 {
        exit.write(AppExit::error());
    }
}
pub(crate) use art::{axe, draw, loose};

#[derive(Debug, Copy, Clone, Eq, PartialEq, Serialize, Deserialize)]
enum Kind {
    Branch,
    Stone,
    Fibre,
    Fruit,
}
use Kind::*;

impl Kind {
    fn item(self) -> ItemKind {
        match self {
            Branch => ItemKind::Branch,
            Stone => ItemKind::Stone,
            Fibre => ItemKind::Fibre,
            Fruit => ItemKind::Fruit,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Find {
    point: GroundPoint,
    kind: Kind,
    taken: bool,
}
impl Find {
    fn name(&self) -> &'static str {
        match self.kind {
            Branch => "Dahan bercabang",
            Stone => "Batu keras",
            Fibre => "Serat tumbuhan",
            Fruit => "Buah liar matang",
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct Kit {
    pub branch: u32,
    /// Branches already used for fires still count as harvested on reload.
    #[serde(default)]
    pub firewood: u32,
    pub stone: u32,
    pub fibre: u32,
    pub fruit: u32,
    pub head: bool,
    pub cord: bool,
    pub axe: bool,
    #[serde(default)]
    pub pick: bool,
}
impl Kit {
    fn take(&mut self, k: Kind) {
        *match k {
            Branch => &mut self.branch,
            Stone => &mut self.stone,
            Fibre => &mut self.fibre,
            Fruit => &mut self.fruit,
        } += 1;
    }
    fn recipe(&self, key: KeyCode) -> Result<&'static str, &'static str> {
        use KeyCode::*;
        if key == Digit0 {
            return match () {
                _ if self.pick => Err("Beliung sudah jadi."),
                _ if self.branch == 0 => Err("Cari dahan untuk gagang beliung."),
                _ if self.stone < 2 => Err("Cari dua batu keras, satu untuk memukul."),
                _ if self.fibre < 2 => Err("Perlu dua ikat serat tumbuhan."),
                _ => Ok("Beliung siap. Klik kiri di dekat batu besar."),
            };
        }
        if self.axe {
            return Err("Kapak batu sudah jadi.");
        }
        match key {
            Digit5 if self.head => Err("Mata kapak sudah ada."),
            Digit5 if self.stone < 2 => Err("Cari dua batu keras, satu untuk memukul."),
            Digit5 => Ok("Mata kapak jadi. Batu pemukul disimpan."),
            Digit6 if self.cord => Err("Tali sudah ada."),
            Digit6 if self.fibre < 2 => Err("Perlu dua ikat serat tumbuhan."),
            Digit6 => Ok("Serat dipilin menjadi tali."),
            Digit7 if self.branch == 0 => Err("Cari dahan bercabang untuk gagang."),
            Digit7 if !self.head || !self.cord => Err("Buat mata batu [5] dan tali [6] dahulu."),
            Digit7 => Ok("Kapak batu siap. Klik kiri di dekat pohon."),
            _ => Err("Resep tidak dikenal."),
        }
    }
    fn craft(&mut self, key: KeyCode) -> Result<&'static str, &'static str> {
        let msg = self.recipe(key)?;
        match key {
            KeyCode::Digit5 => {
                self.stone -= 1;
                self.head = true;
            }
            KeyCode::Digit6 => {
                self.fibre -= 2;
                self.cord = true;
            }
            KeyCode::Digit0 => {
                self.branch -= 1;
                self.stone -= 1;
                self.fibre -= 2;
                self.pick = true;
            }
            _ => {
                self.branch -= 1;
                self.head = false;
                self.cord = false;
                self.axe = true;
            }
        }
        Ok(msg)
    }
    fn needed(&self, k: Kind) -> bool {
        match k {
            Fruit => false,
            Branch => self.branch == 0,
            // The pick comes after the axe and starts from scratch.
            _ if self.axe && self.pick => false,
            Stone => (self.axe || !self.head) && self.stone < 2,
            Fibre => (self.axe || !self.cord) && self.fibre < 2,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Saved {
    kit: Kit,
    finds: Vec<Find>,
    #[serde(default)]
    picked: Vec<(i32, i32, Kind)>,
    #[serde(default)]
    pub(crate) wood: timber::Snapshot,
    /// Boulders broken with the pick.
    #[serde(default)]
    pub(crate) mined: BTreeSet<NodeId>,
    equipped: bool,
    planks: u32,
}
impl Saved {
    pub fn capture(t: &timber::Timber) -> Option<Self> {
        let n = t.night.as_ref()?;
        Some(Self {
            kit: n.kit.clone(),
            finds: n.finds[..n.window.starter].to_vec(),
            picked: n
                .window
                .picked
                .iter()
                .map(|(&(x, z), &kind)| (x, z, kind))
                .collect(),
            wood: timber::Snapshot::capture(t),
            mined: n.mined.clone(),
            equipped: t.axe_equipped,
            planks: t.planks,
        })
    }
    pub fn valid(&self) -> bool {
        let mut count = Kit::default();
        let mut seen = BTreeSet::new();
        if self.finds.len() > 48 || self.finds.is_empty() {
            return false;
        }
        for f in &self.finds {
            if f.point.x.unsigned_abs().max(f.point.z.unsigned_abs()) > terrain::LIMIT as u32
                || !seen.insert((f.point.x, f.point.z))
            {
                return false;
            }
            if f.taken {
                count.take(f.kind);
            }
        }
        for &(x, z, kind) in &self.picked {
            if x.unsigned_abs() >= planet::EAST as u32
                || z.unsigned_abs() >= planet::POLE as u32
                || x % 10 != 0
                || z % 10 != 0
                || !seen.insert((x, z))
            {
                return false;
            }
            count.take(kind);
        }
        for node in &self.mined {
            if node.source != Source::Boulder || node.seed != terrain::land().0 {
                return false;
            }
            count.stone += Source::Boulder.yield_amount().stone;
        }
        let k = &self.kit;
        let a = u32::from(k.axe);
        let b = u32::from(k.pick);
        let h = u32::from(k.head) + a;
        let c = u32::from(k.cord) + a;
        self.wood.valid()
            && h <= 1
            && c <= 1
            && count.branch.checked_sub(a + b).and_then(|n| n.checked_sub(k.firewood)) == Some(k.branch)
            && count.stone.checked_sub(h + b) == Some(k.stone)
            && (h == 0 || k.stone > 0)
            && count.fibre.checked_sub(2 * (c + b)) == Some(k.fibre)
            && k.fruit <= count.fruit
    }
    pub fn restore(self, t: &mut timber::Timber) {
        // Wood restoration resets Timber. Keep the current launch's
        // borrowed tool separate from the saved inventory.
        let preview_pick = t.preview_pick;
        self.wood.restore(t);
        t.preview_pick = preview_pick;
        t.axe_equipped = self.equipped;
        t.planks = self.planks;
        t.swing = None;
        t.dragging = None;
        t.night = Some(Camp {
            kit: self.kit,
            window: forage::Window::from_save(self.finds.len(), self.picked),
            finds: self.finds,
            mined: self.mined,
            ..default()
        });
    }
}

enum Work {
    Reach(usize),
    /// It is in the hand and goes into the bag.
    Stow(Kind),
    Make(KeyCode),
    Wake,
}
struct Motion {
    work: Work,
    target: Option<Vec3>,
    age: f32,
    duration: f32,
}
#[derive(Default)]
pub(crate) struct Camp {
    pub kit: Kit,
    finds: Vec<Find>,
    window: forage::Window,
    motion: Option<Motion>,
    turn: u32,
    pub(crate) mined: BTreeSet<NodeId>,
}

fn point(x: i32, z: i32) -> GroundPoint {
    GroundPoint {
        x: x * 10,
        z: z * 10,
    }
}

// A flood fill on whole metres is conservative for this map. Check
// halfway too so an intervening trunk never becomes a shortcut.
fn scatter(c: &direct::Control, start: GroundPoint, land: terrain::Region) -> Vec<Find> {
    let mut seen = BTreeSet::new();
    let mut q = VecDeque::from([(start.x / 10, start.z / 10, 0)]);
    let mut picks: Vec<Find> = Vec::new();
    let mut counts = [0; 4];
    seen.insert((start.x / 10, start.z / 10));
    while let Some((x, z, d)) = q.pop_front() {
        if d == 23 {
            continue;
        }
        for (i, j) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (a, b) = (x + i, z + j);
            if seen.contains(&(a, b)) {
                continue;
            }
            let p = point(a, b);
            if c.water.depth(a, b) > 0.035 || !c.area.open(p) {
                seen.insert((a, b));
                continue;
            }
            if !c.area.open(GroundPoint {
                x: x * 10 + i * 5,
                z: z * 10 + j * 5,
            }) {
                continue;
            }
            seen.insert((a, b));
            q.push_back((a, b, d + 1));
        }
        if d < 2 || land.hash(x, z, 480) < 0.73 {
            continue;
        }
        let p = point(x, z);
        if picks.iter().any(|f| forage::distance(f.point, p) < 400) {
            continue;
        }
        let (u, v) = (x as f32, z as f32);
        let h = c.earth.vertex(x, z);
        let climate = biome::climate(u, v);
        let edge = land.river_edge_dist(u, v);
        let bank = edge < 5. || land.lake_distance(u, v) < 4.;
        let forest = land.biome(u, v, h) == terrain::Biome::Grove;
        let moist = bank || climate.moisture > 0.33;
        let warm = climate.temp > 4. && !climate.zone().bare();
        // River gravels, slope scree, driftwood, reeds and woodland fruit.
        let roll = land.hash(x, z, 481);
        let kind = if roll < if bank || h > 3. { 0.48 } else { 0.10 } {
            Stone
        } else if warm && moist && roll > 0.85 && edge > 1. {
            Fruit
        } else if moist && roll > 0.57 {
            Fibre
        } else if forest || bank || (warm && climate.moisture > 0.22) {
            Branch
        } else {
            continue;
        };
        if counts[kind as usize] >= 8 {
            continue;
        }
        counts[kind as usize] += 1;
        picks.push(Find {
            point: p,
            kind,
            taken: false,
        });
        if counts.iter().all(|&n| n >= 5) {
            break;
        }
    }
    picks
}

pub(crate) fn spawn(c: &mut direct::Control, seed: u64) -> GroundPoint {
    let land = terrain::Region(seed);
    let mut best = None;
    let mut quality = 0;
    // Broaden the search to other valleys if the main channel is unsuitable.
    for i in 0..256 {
        let z = (land.hash(i, 1, 413) * 74. - 23.).round() as i32;
        let x = (land.river(z as f32)
            + (if land.hash(i, 2, 414) < 0.5 { -1. } else { 1. })
                * (5. + land.hash(i, 3, 415) * 10.))
            .round() as i32;
        let (x, z) = if i < 96 {
            (x, z)
        } else {
            (
                (land.hash(i, 1, 421) * 190. - 95.).round() as i32,
                (land.hash(i, 2, 422) * 103. - 17.).round() as i32,
            )
        };
        let p = point(x, z);
        if !c.area.open(p)
            || c.water.depth(x, z) > 0.
            || c.on_sea(p)
            || biome::climate(x as f32, z as f32).temp < 5.
        {
            continue;
        }
        let finds = scatter(c, p, land);
        let mut k = Kit::default();
        for f in &finds {
            k.take(f.kind);
        }
        let score = k.branch.min(2) + k.stone.min(3) + k.fibre.min(3) + k.fruit.min(2);
        // A complete recipe takes priority over spare fruit or extra stones.
        let complete = k.branch >= 1 && k.stone >= 2 && k.fibre >= 2;
        let score = score + if complete { 20 } else { 0 };
        if best.is_none() || score > quality {
            quality = score;
            best = Some((p, finds));
        }
        if quality == 30 {
            break;
        }
    }
    let (p, finds) = best.unwrap_or_else(|| {
        let p = point(0, 0);
        (p, scatter(c, p, land))
    });
    c.arrival = Some(Camp {
        window: forage::Window::from_save(finds.len(), Vec::new()),
        finds,
        // The cold preview starts half an hour into the expedition.
        motion: (!highlands::preview().cold).then_some(Motion {
            work: Work::Wake,
            target: None,
            age: 0.,
            duration: 1.8,
        }),
        ..default()
    });
    p
}

impl Camp {
    /// Keep a metre free for the stone ring and anything still to gather.
    pub(crate) fn clear_for_fire(&self, at: GroundPoint) -> bool {
        self.finds.iter().all(|f| f.taken || forage::distance(at, f.point) >= 10 * 10)
    }

    fn nearest(&self, p: GroundPoint, needed: bool) -> Option<(usize, &Find)> {
        self.finds
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.taken && (!needed || self.kit.needed(f.kind)))
            .min_by_key(|(_, f)| forage::distance(f.point, p))
            .filter(|(_, f)| forage::distance(f.point, p) <= 420 * 420)
    }
    pub fn pose(&self) -> Option<(Act, u32, f32, Option<Vec3>)> {
        let m = self.motion.as_ref()?;
        let t = m.age / m.duration;
        let (act, age) = match m.work {
            Work::Wake => (Act::Stretch, t * 2.7),
            Work::Reach(_) | Work::Stow(_) => (Act::Gather, m.age),
            Work::Make(_) => (Act::Fidget, t * 2.4),
        };
        Some((act, self.turn, age, m.target))
    }
    /// What is being picked up is a stone.
    pub fn lifts_stone(&self) -> bool {
        matches!(
            self.motion.as_ref().map(|m| &m.work),
            Some(Work::Stow(Stone))
        )
    }
    pub fn eat(&mut self, engine: &mut SimulationEngine) -> &'static str {
        use chronicles_core::BiologicalNeedKind::Food;
        if self.kit.fruit == 0 {
            return "Belum ada buah.";
        }
        let id = direct::actor(0);
        let Ok(needs) = engine.world().biological_needs(&id) else {
            return "Belum bisa makan.";
        };
        let level = needs.level(Food);
        if level >= 100 {
            return "Masih kenyang.";
        }
        if engine
            .execute(SimulationCommand::SetBiologicalNeedLevel {
                character: id,
                kind: Food,
                level: level.saturating_add(18).min(100),
            })
            .is_err()
        {
            return "Belum bisa makan.";
        }
        self.kit.fruit -= 1;
        "Memakan buah liar."
    }
    /// Whether it has been made, even if it has gone into something since.
    pub fn has_made(&self, item: ItemKind) -> bool {
        let k = &self.kit;
        match item {
            ItemKind::Head => k.head || k.axe,
            ItemKind::Cord => k.cord || k.axe,
            ItemKind::Axe => k.axe,
            ItemKind::Pick => k.pick,
            _ => false,
        }
    }
    pub fn moves(&self) -> bool {
        self.motion.is_some()
    }
    /// The nearest thing a recipe still lacks, and how many metres away.
    pub fn wanted(
        &self,
        p: GroundPoint,
        lacks: impl Fn(ItemKind) -> bool,
    ) -> Option<(ItemKind, Vec2)> {
        let f = self
            .finds
            .iter()
            .filter(|f| !f.taken && lacks(f.kind.item()))
            .min_by_key(|f| forage::distance(f.point, p))
            // A bare glacier may have no loose items at all. Do not point
            // across a continent to the retained starter supplies.
            .filter(|f| forage::distance(f.point, p) <= 420 * 420)?;
        let (x, z) = forage::delta(f.point, p);
        Some((f.kind.item(), Vec2::new(x as f32, z as f32) / 10.))
    }
    /// What lies at hand, is being picked up or is being made.
    pub fn aim(&self, c: &direct::Control, p: GroundPoint, free: bool) -> Option<Aim> {
        let at = |p: GroundPoint, up: f32| {
            let q = c.local(p);
            Vec3::new(q.x, c.ground_y(q.x, q.y) + up, q.y)
        };
        let aim = |at: Vec3, item: ItemKind, done: f32, press: Press| Aim {
            at,
            face: Face::Item(item),
            done,
            press,
            lacks: false,
            drags: false,
        };
        if let Some(m) = &self.motion {
            return match m.work {
                Work::Reach(i) => {
                    let f = &self.finds[i];
                    let done = m.age / Act::GRABS;
                    Some(aim(at(f.point, 1.), f.kind.item(), done, Press::Nothing))
                }
                Work::Make(key) => {
                    let r = inventory::recipes().iter().find(|r| r.key == key)?;
                    let done = m.age / m.duration;
                    Some(aim(at(p, 2.3), r.makes, done, Press::Nothing))
                }
                _ => None,
            };
        }
        let (_, f) = self
            .nearest(p, false)
            .filter(|(_, f)| free && forage::distance(f.point, p) <= 400)?;
        Some(aim(at(f.point, 1.), f.kind.item(), 0., Press::Key("E")))
    }
    pub fn begin(&mut self, key: KeyCode) -> Result<(), &'static str> {
        if self.motion.is_some() {
            return Err("Selesaikan gerakan dahulu.");
        }
        self.kit.recipe(key)?;
        self.turn += 1;
        self.motion = Some(Motion {
            work: Work::Make(key),
            target: None,
            age: 0.,
            duration: 1.65,
        });
        Ok(())
    }
    pub fn input(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        c: &direct::Control,
        player: &mut market::Player,
        engine: &mut SimulationEngine,
        p: GroundPoint,
        dt: f32,
    ) -> bool {
        let moving = c.direction.x != 0 || c.direction.z != 0;
        if moving {
            self.motion = None;
            player.feedback.clear();
            return false;
        }
        if let Some(m) = &mut self.motion {
            m.age += dt.min(0.1);
            // It is theirs as soon as the hand has closed on it.
            if let Work::Reach(i) = m.work
                && m.age >= Act::GRABS
            {
                let f = &mut self.finds[i];
                if !f.taken && forage::distance(f.point, p) <= 400 {
                    if i >= self.window.starter {
                        self.window.picked.insert((f.point.x, f.point.z), f.kind);
                    }
                    f.taken = true;
                    self.kit.take(f.kind);
                    player.feedback = format!("+1 {}", f.name());
                }
                m.work = Work::Stow(f.kind);
            }
            if m.age >= m.duration {
                match m.work {
                    Work::Make(key) => {
                        player.feedback = self.kit.craft(key).unwrap_or_else(|e| e).into()
                    }
                    Work::Wake | Work::Reach(_) | Work::Stow(_) => (),
                }
                self.motion = None;
            }
            return true;
        }
        if keys.just_pressed(KeyCode::KeyC) {
            player.feedback = self.eat(engine).into();
            return true;
        }
        if let Some(key) = [
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit0,
        ]
        .into_iter()
        .find(|k| keys.just_pressed(*k))
        {
            if let Err(msg) = self.begin(key) {
                player.feedback = msg.into();
            }
            return true;
        }
        if c.cave.is_none()
            && keys.just_pressed(KeyCode::KeyE)
            && let Some((i, f)) = self.nearest(p, false)
            && forage::distance(f.point, p) <= 400
        {
            let at = c.local(f.point);
            let target = Vec3::new(at.x, c.ground_y(at.x, at.y) + 0.13, at.y);
            self.turn += 1;
            self.motion = Some(Motion {
                work: Work::Reach(i),
                target: Some(target),
                age: 0.,
                duration: Act::GATHERED,
            });
            return true;
        }
        false
    }
    pub fn hud(&self, p: GroundPoint, feedback: &str, slot: &str, c: &direct::Control) -> String {
        let k = &self.kit;
        let mut s = format!(
            "MALAM PERTAMA  /  004    Seed {}\nDahan {}    Batu {}    Serat {}    Buah {}\n",
            terrain::land().0,
            k.branch,
            k.stone,
            k.fibre,
            k.fruit
        );
        if k.axe {
            s.push_str("Kapak batu selesai   /   Klik kiri untuk menebang");
            s.push_str(if k.pick {
                "\nBeliung siap   /   Klik kiri di batu atau urat mineral"
            } else {
                "\n[0] Beliung   Dahan + 2 batu + 2 serat"
            });
        } else {
            s.push_str(if k.head {
                "Mata batu siap    "
            } else {
                "[5] Pecah batu  2 batu    "
            });
            s.push_str(if k.cord {
                "Tali siap"
            } else {
                "[6] Pilin  2 serat"
            });
            s.push_str("\n[7] Rakit   Dahan + mata batu + tali");
        }
        s.push_str("\n[J] Inventori    [C] Makan buah    [.] Gua    [/] Atlas    [Home] Kembali");
        if let Some(m) = &self.motion {
            let label = match m.work {
                Work::Reach(_) | Work::Stow(_) => "Mengambil",
                Work::Make(_) => "Merakit",
                Work::Wake => "Terbangun di lembah",
            };
            s.push_str(&format!("\n{label}   {:.0}%", 100. * m.age / m.duration));
        } else if c.cave.is_some() {
            s.push_str("\nGua   /   Dekati mineral dan ayunkan beliung tiga kali.");
        } else if let Some((_, f)) = self
            .nearest(p, false)
            .filter(|(_, f)| forage::distance(f.point, p) <= 400)
        {
            s.push_str(&format!("\n[E] Ambil {}", f.name()));
        } else if let Some((_, f)) = self.nearest(p, true) {
            let (dx, dz) = forage::delta(f.point, p);
            let (a, b) = (
                if dz.abs() < 6 {
                    ""
                } else if dz < 0 {
                    "utara"
                } else {
                    "selatan"
                },
                if dx.abs() < 6 {
                    ""
                } else if dx < 0 {
                    "barat"
                } else {
                    "timur"
                },
            );
            s.push_str(&format!(
                "\n{}   {:.1} m  {a} {b}",
                f.name(),
                (forage::distance(f.point, p) as f32).sqrt() / 10.
            ));
        }
        let g = IVec2::new(p.x.div_euclid(10), p.z.div_euclid(10));
        if c.wind.froze {
            s.push_str("\nMeninggal karena hipotermia");
        }
        if c.wind.cold.air > 0. || c.wind.cold.load > 0. || c.wind.fire {
            s.push_str(if c.wind.fire { "\nDekat api unggun" } else { "\n[Ctrl+8] Api unggun (1 dahan)" });
            s.push_str(if c.wind.thick { "    Pakaian tebal   [Ctrl+9] Jubah" } else { "    [Ctrl+9] Jubah bulu" });
        }
        // Cold persists while the resident warms up, including in caves.
        if c.wind.cold.load > 0. {
            use std::fmt::Write;
            let state = if c.wind.cold.collapsed {
                if c.wind.warming { "Pingsan, mulai menghangat" } else { "Pingsan akibat hipotermia" }
            } else { match (c.wind.hypothermia > 0., c.wind.warming || c.wind.cold.air == 0.) {
                (true, true) => "Hipotermia, mulai menghangat",
                (true, false) => "Hipotermia",
                (false, true) => "Mulai menghangat",
                (false, false) => "Kedinginan",
            }};
            let _ = write!(s, "\n{state}   Paparan dingin {:.0}%", c.wind.cold.load * 100.);
        }
        if c.cave.is_none() && !planet::home(g.x, g.y) {
            use crate::highlands;
            use std::fmt::Write;
            let site = c.surface(g).site;
            if site.bed > highlands::FOOT {
                let air = highlands::wind::Barrier::at(g);
                let climate = crate::hydro::world::climate_at(g.x, g.y, site, c.water.clock);
                let slope = if air.lee > 0.5 {
                    "   Föhn"
                } else if air.lift > 0.5 {
                    "   Lereng hadap angin"
                } else {
                    ""
                };
                let _ = write!(
                    s,
                    "\n{}   {:.0} m   {:.1} °C{slope}   Angin ×{:.1}",
                    highlands::label(g, site).1,
                    site.bed,
                    climate.temp,
                    air.gust()
                );
                let surface = site.summit;
                if surface.powder > 0. {
                    let depth = highlands::snow::underfoot(c, g);
                    if depth > 0. {
                        let _ = write!(s, "   Salju {:.0} cm", depth * 100.);
                    }
                }
                if surface.trail > 0.22 {
                    s.push_str("   Jalur pendakian");
                }
                if surface.ice > 0.01 || surface.melt > 0.01 {
                    let _ = write!(
                        s,
                        "\nTutupan es {:.0}%   Lelehan {:.0}%",
                        100. * surface.ice,
                        100. * surface.melt
                    );
                }
                if let Some(v) = highlands::massif::Summit::at(g)
                    && let Some(event) = highlands::activity::Event::at(v, c.water.clock)
                    && (event.hot > 0. || surface.lava > 0. || surface.ash > 0.01)
                {
                    let state = if event.intensity > 0. {
                        "Meletus"
                    } else if event.hot > 0. {
                        "Lava mendingin"
                    } else {
                        "Pascaletusan"
                    };
                    let _ = write!(
                        s,
                        "\n{state}   Endapan abu {:.0}%   Lava {:.0}%",
                        100. * surface.ash,
                        100. * surface.lava
                    );
                    if let Some(h) = highlands::activity::Hazard::at(g, c.water.clock) {
                        let ash = h.ash(g);
                        if ash > 0.01 || h.heat(g) > 0. {
                            let _ = write!(
                                s,
                                "\nAbu di udara {:.0}%   Napas {:.0}%   Panas lava {:.0}%",
                                100. * ash,
                                100. * c.wind.left,
                                100. * h.heat(g)
                            );
                        }
                    }
                }
            }
        }
        let depth = forage::depth(c, p);
        if depth > 0.04 {
            s.push_str(&format!("\nMengarung air   {:.0} cm", depth * 100.));
        }
        for note in [feedback, slot] {
            if !note.is_empty() {
                s.push('\n');
                s.push_str(note);
            }
        }
        s
    }
}
