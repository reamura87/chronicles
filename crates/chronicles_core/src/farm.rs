//! Beds that people till, sow, water and reap. A bed is a metre of ground.
//! It grows while it is moist and withers when it is left dry; every harvest
//! takes something out of the soil, which fallow, beans and dung put back.
use crate::harvest::load::Load;
use crate::{GroundPoint, WorldState};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Crop {
    Grain,
    Cabbage,
    Flax,
    /// They feed the soil they stand in.
    Beans,
}

impl Crop {
    pub const ALL: [Self; 4] = [Self::Grain, Self::Cabbage, Self::Flax, Self::Beans];

    /// Hours of moist ground from the seed to the harvest. A game day stands
    /// for some weeks of a real season here.
    pub fn hours(self) -> u32 {
        match self {
            Self::Grain => 48,
            Self::Cabbage => 30,
            Self::Flax => 40,
            Self::Beans => 34,
        }
    }

    /// Meals and bundles of fibre from a bed in good heart.
    fn bears(self) -> (u32, u32) {
        match self {
            Self::Grain => (3, 0),
            Self::Cabbage => (2, 0),
            Self::Flax => (0, 4),
            Self::Beans => (2, 0),
        }
    }

    /// What it does to the soil.
    fn draws(self) -> i32 {
        match self {
            Self::Grain => -22,
            Self::Cabbage => -18,
            Self::Flax => -26,
            Self::Beans => 20,
        }
    }

    /// Below this it does not grow, in degrees.
    pub fn least_warmth(self) -> f32 {
        match self {
            Self::Grain | Self::Cabbage => 4.,
            Self::Flax => 6.,
            Self::Beans => 8.,
        }
    }
}

/// Moist for this many hours after it was watered.
pub const WET: u8 = 14;
/// So many dry hours kill what grows.
const THIRST: u8 = 30;
/// Weeds come so many hours after the hoe.
const WEEDS: u16 = 26;
/// Soil that was never sown.
pub const FRESH: u8 = 70;
/// How far a hand and a hoe reach, in decimetres.
pub const REACH: i32 = 18;
/// Seeds of each kind in every household to begin with.
const STORED: u32 = 12;
/// More than this nobody keeps up.
const MOST: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bed {
    /// In metres.
    pub x: i32,
    pub z: i32,
    /// Whose it is.
    pub owner: CharacterId,
    #[serde(default)]
    pub crop: Option<Crop>,
    /// Hours it has grown.
    #[serde(default)]
    pub grown: u32,
    /// Hours of moisture left, and hours without any.
    #[serde(default)]
    pub moist: u8,
    #[serde(default)]
    pub dry: u8,
    /// Hours since the hoe was here.
    #[serde(default)]
    pub idle: u16,
    /// From 0 to 100.
    pub heart: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    Bare,
    Sown,
    Sprout,
    Half,
    Ripe,
    Withered,
}

/// What a bed asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Task {
    Till,
    Sow,
    Water,
    Weed,
    Reap,
    /// What has died is dug in.
    Clear,
}

impl Bed {
    pub fn place(&self) -> GroundPoint {
        spot((self.x, self.z))
    }

    pub fn stage(&self) -> Stage {
        let Some(crop) = self.crop else {
            return Stage::Bare;
        };
        if self.dry >= THIRST {
            return Stage::Withered;
        }
        match self.grown * 100 / crop.hours() {
            100.. => Stage::Ripe,
            45.. => Stage::Half,
            12.. => Stage::Sprout,
            _ => Stage::Sown,
        }
    }

    pub fn weedy(&self) -> bool {
        self.idle >= WEEDS
    }

    pub fn wants(&self) -> Option<Task> {
        match self.stage() {
            Stage::Bare if self.weedy() => Some(Task::Weed),
            Stage::Bare => Some(Task::Sow),
            Stage::Withered => Some(Task::Clear),
            Stage::Ripe => Some(Task::Reap),
            _ if self.moist < WET / 3 => Some(Task::Water),
            _ if self.weedy() => Some(Task::Weed),
            _ => None,
        }
    }

    fn hour(&mut self, warmth: f32, rain: bool) {
        self.idle = self.idle.saturating_add(1);
        if rain {
            self.moist = WET;
        }
        let Some(crop) = self.crop else {
            self.moist = self.moist.saturating_sub(1);
            // Fallow ground rests.
            if self.idle % 6 == 0 {
                self.heart = (self.heart + 1).min(100);
            }
            return;
        };
        if matches!(self.stage(), Stage::Ripe | Stage::Withered) {
            return;
        }
        if self.moist == 0 {
            self.dry = self.dry.saturating_add(1);
            return;
        }
        self.moist -= 1;
        self.dry = self.dry.saturating_sub(2);
        // Weeds take every other hour.
        if warmth >= crop.least_warmth() && !(self.weedy() && self.idle % 2 == 0) {
            self.grown += 1;
        }
    }
}

/// The middle of a metre of ground.
pub fn spot((x, z): (i32, i32)) -> GroundPoint {
    GroundPoint {
        x: x * 10 + 5,
        z: z * 10 + 5,
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FarmLedger {
    #[serde(default)]
    beds: Vec<Bed>,
    #[serde(default)]
    seeds: BTreeMap<CharacterId, BTreeMap<Crop, u32>>,
    /// The hour up to which everything has grown.
    #[serde(default)]
    hour: u64,
    /// Counts every change, for whoever draws it.
    #[serde(skip)]
    pub turn: u64,
}

/// What came of a piece of work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Yield {
    pub task: Task,
    pub crop: Option<Crop>,
    pub meals: u32,
    pub fibre: u32,
    pub seeds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FarmError {
    Paused,
    Unavailable,
    TooFar,
    /// Somebody else works it.
    Theirs,
    NoSeed,
    /// There is nothing to do here.
    Done,
    Full,
}

impl FarmLedger {
    pub fn is_empty(&self) -> bool {
        self.beds.is_empty() && self.seeds.is_empty()
    }

    pub fn beds(&self) -> &[Bed] {
        &self.beds
    }

    pub fn bed(&self, at: (i32, i32)) -> Option<&Bed> {
        let k = self.beds.binary_search_by_key(&at, |b| (b.x, b.z)).ok()?;
        Some(&self.beds[k])
    }

    pub fn seeds(&self, of: &CharacterId, crop: Crop) -> u32 {
        let own = self.seeds.get(of).and_then(|s| s.get(&crop));
        own.copied().unwrap_or(STORED)
    }

    /// Let everything grow up to `hour`. `sky` tells how warm it is and
    /// whether it rains; it is asked once.
    pub fn grow(&mut self, hour: u64, sky: impl FnOnce() -> (f32, bool)) {
        let sky = std::cell::LazyCell::new(sky);
        self.grow_fields(hour, |_| *sky);
    }

    /// Local weather is sampled only once per bed when a new hour begins.
    pub fn grow_fields(&mut self, hour: u64, mut sky: impl FnMut((i32,i32)) -> (f32,bool)) {
        if self.beds.is_empty() || self.hour == 0 || hour < self.hour {
            self.hour = hour;
            return;
        }
        // Whoever sleeps through a week finds the same field as who waited.
        let hours = (hour - self.hour).min(24 * 40);
        if hours == 0 {
            return;
        }
        for bed in &mut self.beds {
            let (warmth, rain) = sky((bed.x,bed.z));
            for _ in 0..hours {
                bed.hour(warmth, rain);
            }
        }
        self.hour = hour;
        self.turn += 1;
    }

    /// The beds of the dead lie open to whoever comes next.
    pub(crate) fn release(&mut self, owner: &CharacterId) {
        self.seeds.remove(owner);
        self.beds.retain(|b| b.owner != *owner);
        self.turn += 1;
    }
}

impl WorldState {
    /// One stroke of work on a bed: whatever it asks for next, or the hoe
    /// where there is none yet. `crop` is what is sown.
    pub fn farm(
        &mut self,
        actor: &CharacterId,
        at: (i32, i32),
        crop: Crop,
    ) -> Result<Yield, FarmError> {
        if !self.character_life(actor).is_ok_and(|l| l.is_alive()) {
            return Err(FarmError::Unavailable);
        }
        let state = self.spatial_state(actor).ok_or(FarmError::Unavailable)?;
        let far = state.position().distance_squared(spot(at));
        if far > i128::from(REACH).pow(2) {
            return Err(FarmError::TooFar);
        }
        let mut out = Yield {
            task: Task::Till,
            crop: None,
            meals: 0,
            fibre: 0,
            seeds: 0,
        };
        let farm = &mut self.farm;
        let k = match farm.beds.binary_search_by_key(&at, |b| (b.x, b.z)) {
            Ok(k) => k,
            Err(_) if farm.beds.len() >= MOST => return Err(FarmError::Full),
            Err(k) => {
                let bed = Bed {
                    x: at.0,
                    z: at.1,
                    owner: actor.clone(),
                    crop: None,
                    grown: 0,
                    moist: 0,
                    dry: 0,
                    idle: 0,
                    heart: FRESH,
                };
                farm.beds.insert(k, bed);
                farm.turn += 1;
                return Ok(out);
            }
        };
        if farm.beds[k].owner != *actor {
            return Err(FarmError::Theirs);
        }
        out.task = farm.beds[k].wants().ok_or(FarmError::Done)?;
        let held = farm.seeds(actor, crop);
        let bed = &mut farm.beds[k];
        out.crop = bed.crop;
        match out.task {
            Task::Till => {}
            Task::Weed => bed.idle = 0,
            Task::Water => {
                bed.moist = WET;
                bed.dry = 0;
            }
            Task::Sow => {
                let left = held.checked_sub(1).ok_or(FarmError::NoSeed)?;
                (bed.crop, bed.grown, bed.dry) = (Some(crop), 0, 0);
                // The seed goes into fresh, damp earth.
                bed.moist = bed.moist.max(WET / 2);
                bed.idle = 0;
                out.crop = Some(crop);
                let bag = farm.seeds.entry(actor.clone()).or_default();
                bag.insert(crop, left);
            }
            Task::Clear => {
                (bed.crop, bed.grown, bed.dry) = (None, 0, 0);
                bed.idle = 0;
                bed.heart = (bed.heart + 4).min(100);
            }
            Task::Reap => {
                let Some(ripe) = bed.crop.take() else {
                    return Err(FarmError::Done);
                };
                // Poor soil bears half, the best bears half as much again.
                let share = |n: u32| (n * (50 + u32::from(bed.heart)) + 60) / 120;
                let (meals, fibre) = ripe.bears();
                (out.meals, out.fibre) = (share(meals), share(fibre));
                out.seeds = 2;
                bed.heart = (i32::from(bed.heart) + ripe.draws()).clamp(5, 100) as u8;
                (bed.grown, bed.dry, bed.idle) = (0, 0, 0);
                let held = farm.seeds(actor, ripe);
                let bag = farm.seeds.entry(actor.clone()).or_default();
                bag.insert(ripe, held.saturating_add(out.seeds));
            }
        }
        farm.turn += 1;
        if out.meals > 0 {
            // A full bag loses what does not fit, and the bed is reaped.
            let _ = self.resources.reap(actor, out.meals);
        }
        if out.fibre > 0 {
            let held = self.harvest.load(actor);
            let gain = Load {
                fibre: out.fibre,
                ..Load::default()
            };
            self.harvest.keep(actor, held.plus(gain));
        }
        Ok(out)
    }

    /// Give up a bed, and let the grass have it.
    pub fn abandon(&mut self, actor: &CharacterId, at: (i32, i32)) -> bool {
        let farm = &mut self.farm;
        let Ok(k) = farm.beds.binary_search_by_key(&at, |b| (b.x, b.z)) else {
            return false;
        };
        let own = farm.beds[k].owner == *actor;
        if own {
            farm.beds.remove(k);
            farm.turn += 1;
        }
        own
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Character;
    use chronicles_time::GameDate;

    fn fixture() -> (WorldState, CharacterId) {
        let mut world = WorldState::default();
        let id = somebody(&mut world, "farmer");
        (world, id)
    }

    fn somebody(world: &mut WorldState, name: &str) -> CharacterId {
        let id = CharacterId::from(name);
        world
            .add_character(Character {
                id: id.clone(),
                name: name.into(),
                birth_date: GameDate::new(1998, 1, 1).unwrap(),
                home_village: None,
            })
            .unwrap();
        world.place_character(&id, GroundPoint { x: 0, z: 0 }).unwrap();
        id
    }

    #[test]
    fn a_bed_is_tilled_sown_watered_and_reaped() {
        let (mut world, id) = fixture();
        let at = (0, 0);
        let mut done = Vec::new();
        let mut hour = 1;
        world.farm.grow(hour, || (15., false));
        let food = |w: &WorldState| w.resources.carried(&id).food;
        assert_eq!(food(&world), 0);
        while food(&world) == 0 {
            while let Ok(y) = world.farm(&id, at, Crop::Grain) {
                done.push(y.task);
                if y.task == Task::Reap {
                    assert!(y.meals >= 2 && y.seeds == 2);
                    break;
                }
            }
            hour += 1;
            world.farm.grow(hour, || (15., false));
            assert!(hour < 100, "{done:?}");
        }
        assert_eq!(done[..2], [Task::Till, Task::Sow]);
        assert!(done.contains(&Task::Water) && done.contains(&Task::Weed));
        assert_eq!(done.last(), Some(&Task::Reap));
        assert_eq!(world.farm.seeds(&id, Crop::Grain), STORED + 1);
        assert!(world.farm.bed(at).unwrap().heart < FRESH);
        // It can all be written down and read again.
        let text = serde_json::to_string(&world.farm).unwrap();
        let mut back: FarmLedger = serde_json::from_str(&text).unwrap();
        back.turn = world.farm.turn;
        assert_eq!(back, world.farm);
    }

    #[test]
    fn what_nobody_waters_withers_and_frost_stops_it() {
        let (mut world, id) = fixture();
        world.farm.grow(1, || (15., false));
        for _ in 0..2 {
            world.farm(&id, (0, 0), Crop::Beans).unwrap();
        }
        let mut cold = world.farm.clone();
        cold.grow(200, || (-5., true));
        assert_eq!(cold.beds()[0].stage(), Stage::Sown);
        world.farm.grow(200, || (15., false));
        assert_eq!(world.farm.beds()[0].stage(), Stage::Withered);
        let y = world.farm(&id, (0, 0), Crop::Beans).unwrap();
        assert_eq!((y.task, y.meals), (Task::Clear, 0));
        assert_eq!(world.farm.beds()[0].stage(), Stage::Bare);
    }

    #[test]
    fn nobody_works_the_bed_of_another_or_one_out_of_reach() {
        let (mut world, id) = fixture();
        let other = somebody(&mut world, "neighbour");
        world.farm(&id, (0, 0), Crop::Grain).unwrap();
        assert_eq!(world.farm(&other, (0, 0), Crop::Grain), Err(FarmError::Theirs));
        assert!(!world.abandon(&other, (0, 0)));
        assert_eq!(world.farm(&id, (5, 0), Crop::Grain), Err(FarmError::TooFar));
        assert!(world.abandon(&id, (0, 0)) && world.farm.beds().is_empty());
    }
}
