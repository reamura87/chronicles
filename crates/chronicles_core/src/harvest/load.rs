//! What a house is made of: a load of wood, stone, clay and fibre. Wood and
//! stone come from trees and boulders; clay and fibre are picked up where the
//! land has them, and are there again some time later.
use super::Materials;
use crate::{GroundPoint, WorldState};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Load {
    pub wood: u32,
    pub stone: u32,
    pub clay: u32,
    pub fibre: u32,
}

impl Load {
    /// In the order they are always shown in.
    pub fn each(self) -> [u32; 4] {
        [self.wood, self.stone, self.clay, self.fibre]
    }

    pub fn of([wood, stone, clay, fibre]: [u32; 4]) -> Self {
        Self {
            wood,
            stone,
            clay,
            fibre,
        }
    }

    fn with(self, other: Self, f: impl Fn(u32, u32) -> u32) -> Self {
        let (a, b) = (self.each(), other.each());
        Self::of(std::array::from_fn(|k| f(a[k], b[k])))
    }

    pub fn total(self) -> u64 {
        self.each().iter().map(|&n| u64::from(n)).sum()
    }

    pub fn is_empty(self) -> bool {
        self.total() == 0
    }

    pub fn least(self, other: Self) -> Self {
        self.with(other, u32::min)
    }

    pub fn plus(self, other: Self) -> Self {
        self.with(other, u32::saturating_add)
    }

    /// What is left of it, and nothing where there was less.
    pub fn less(self, other: Self) -> Self {
        self.with(other, u32::saturating_sub)
    }

    /// How much of `whole` this is, from nothing to one.
    pub fn share_of(self, whole: Self) -> f32 {
        if whole.is_empty() {
            return 1.;
        }
        self.least(whole).total() as f32 / whole.total() as f32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Loose {
    Clay,
    Fibre,
    /// A fallen branch.
    Branch,
    Stone,
    /// Eaten on the spot, or packed as a serving by a forager.
    Fruit,
}

impl Loose {
    pub fn yields(self) -> Load {
        match self {
            Self::Clay => Load {
                clay: 3,
                ..Load::default()
            },
            Self::Fibre => Load {
                fibre: 3,
                ..Load::default()
            },
            Self::Branch => Load {
                wood: 1,
                ..Load::default()
            },
            Self::Stone => Load {
                stone: 1,
                ..Load::default()
            },
            Self::Fruit => Load::default(),
        }
    }
}

/// A place where something can be picked up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    pub x: i32,
    pub z: i32,
    pub kind: Loose,
}

impl Patch {
    pub fn position(self) -> GroundPoint {
        GroundPoint {
            x: self.x,
            z: self.z,
        }
    }

    pub fn in_reach(self, p: GroundPoint) -> bool {
        p.distance_squared(self.position()) <= 14 * 14
    }
}

impl super::HarvestLedger {
    /// Everything somebody could build with.
    pub fn load(&self, owner: &CharacterId) -> Load {
        let bag = self.carried(owner);
        Load {
            wood: bag.wood,
            stone: bag.stone,
            ..self.loose.get(owner).copied().unwrap_or_default()
        }
    }

    pub fn is_picked(&self, patch: Patch, now: u64) -> bool {
        self.picked.iter().any(|&(p, back)| p == patch && back > now)
    }

    pub fn picked(&self, now: u64) -> usize {
        self.picked.iter().filter(|p| p.1 > now).count()
    }

    pub(crate) fn keep(&mut self, owner: &CharacterId, load: Load) {
        let bag = Materials {
            wood: load.wood,
            stone: load.stone,
        };
        if bag != self.carried(owner) {
            self.carried.insert(owner.clone(), bag);
        }
        let loose = Load {
            wood: 0,
            stone: 0,
            ..load
        };
        if loose.is_empty() {
            self.loose.remove(owner);
        } else {
            self.loose.insert(owner.clone(), loose);
        }
    }
}

impl WorldState {
    /// A packed fruit uses the same depletion and regrowth as a bite on site.
    pub fn pack_fruit(&mut self, actor: &CharacterId, patch: Patch, now: u64, back: u64) -> bool {
        if patch.kind != Loose::Fruit || back <= now || self.resources.carried(actor).food == u32::MAX {
            return false;
        }
        self.pick(actor, patch, now, back).is_some() && self.resources.reap(actor, 1)
    }

    /// Take what a patch has. It is there again at tick `back`.
    pub fn pick(&mut self, actor: &CharacterId, patch: Patch, now: u64, back: u64) -> Option<Load> {
        let alive = self.character_life(actor).is_ok_and(|l| l.is_alive());
        let near = self
            .spatial_state(actor)
            .is_some_and(|s| patch.in_reach(s.position()));
        if !alive || !near || self.harvest.is_picked(patch, now) {
            return None;
        }
        let gain = patch.kind.yields();
        let held = self.harvest.load(actor);
        // Loose wood and stone come from no tree or boulder that is counted.
        let brought = &mut self.harvest.brought;
        brought.wood = brought.wood.checked_add(gain.wood)?;
        brought.stone = brought.stone.checked_add(gain.stone)?;
        self.harvest.picked.retain(|&(p, b)| b > now && p != patch);
        self.harvest.picked.push((patch, back));
        self.harvest.keep(actor, held.plus(gain));
        Some(gain)
    }

    /// Give up to `want` of what somebody carries to a building.
    pub fn hand_over(&mut self, actor: &CharacterId, want: Load) -> Load {
        let held = self.harvest.load(actor);
        let given = held.least(want);
        if !given.is_empty() {
            self.harvest.keep(actor, held.less(given));
            self.harvest.built.wood = self.harvest.built.wood.saturating_add(given.wood);
            self.harvest.built.stone = self.harvest.built.stone.saturating_add(given.stone);
        }
        given
    }

    /// Take material back from a building. No more wood and stone come back
    /// than ever went into one.
    pub fn hand_back(&mut self, actor: &CharacterId, load: Load) -> Load {
        let built = self.harvest.built;
        let back = Load {
            wood: load.wood.min(built.wood),
            stone: load.stone.min(built.stone),
            ..load
        };
        self.harvest.built.wood -= back.wood;
        self.harvest.built.stone -= back.stone;
        let held = self.harvest.load(actor);
        self.harvest.keep(actor, held.plus(back));
        back
    }
}

#[cfg(test)]
mod tests {
    use super::super::{NodeId, Source};
    use super::*;
    use crate::Character;
    use chronicles_time::GameDate;
    use std::collections::BTreeSet;

    #[test]
    fn loose_wood_and_stone_are_accounted_for() {
        let (mut world, id) = fixture();
        for (x, kind) in [(1, Loose::Branch), (2, Loose::Stone), (3, Loose::Fruit)] {
            let patch = Patch { x, z: 0, kind };
            assert_eq!(world.pick(&id, patch, 0, 9), Some(kind.yields()));
            assert!(world.harvest_valid(), "{kind:?}");
            assert_eq!(world.pick(&id, patch, 0, 9), None);
        }
        let bag = world.harvest.load(&id);
        assert_eq!((bag.wood, bag.stone), (1, 1));
    }

    fn fixture() -> (WorldState, CharacterId) {
        let mut world = WorldState::default();
        let id = CharacterId::from("builder");
        world
            .add_character(Character {
                id: id.clone(),
                name: "Aru".into(),
                birth_date: GameDate::new(1998, 1, 1).unwrap(),
                home_village: None,
            })
            .unwrap();
        world.place_character(&id, GroundPoint { x: 0, z: 0 }).unwrap();
        (world, id)
    }

    #[test]
    fn whoever_begins_anew_has_empty_hands_and_the_books_still_agree() {
        let (mut world, id) = fixture();
        for (x, kind) in [(1, Loose::Branch), (2, Loose::Stone), (3, Loose::Clay)] {
            world.pick(&id, Patch { x, z: 0, kind }, 0, 9);
        }
        world.begin_anew(&id).unwrap();
        assert!(world.harvest.load(&id).is_empty());
        assert!(world.harvest_valid());
        assert!(world.character_life(&id).unwrap().is_alive());
        assert!(world.spatial_state(&id).is_some());
        assert!(world.begin_anew(&CharacterId::from("nobody")).is_err());
    }

    #[test]
    fn a_patch_gives_once_until_it_has_grown_again() {
        let (mut world, id) = fixture();
        let near = Patch { x: 8, z: 3, kind: Loose::Clay };
        assert_eq!(world.pick(&id, near, 10, 100).unwrap().clay, 3);
        assert_eq!(world.pick(&id, near, 99, 200), None);
        assert_eq!(world.pick(&id, near, 100, 200).unwrap().clay, 3);
        assert_eq!(world.pick(&id, Patch { x: 40, ..near }, 0, 9), None);
        assert_eq!(world.harvest.load(&id).clay, 6);
        assert!(world.harvest_valid());
    }

    #[test]
    fn nothing_is_made_or_lost_between_the_bag_and_the_house() {
        let (mut world, id) = fixture();
        let tree = NodeId { seed: 1, x: 5, z: 0, source: Source::Tree };
        world.gather(&id, tree, &BTreeSet::from([tree])).unwrap();
        world.pick(&id, Patch { x: 4, z: 4, kind: Loose::Fibre }, 0, 9).unwrap();
        let want = Load { wood: 2, stone: 5, clay: 1, fibre: 9 };
        let given = world.hand_over(&id, want);
        assert_eq!(given, Load { wood: 2, stone: 0, clay: 0, fibre: 3 });
        assert_eq!(world.harvest.load(&id), Load { wood: 1, ..Load::default() });
        assert!(world.harvest_valid());
        // Wood in the house is still wood that was felled once.
        world.harvest.built.wood += 2;
        assert!(!world.harvest_valid());
        world.harvest.built.wood -= 2;
        assert_eq!(world.hand_back(&id, Load { wood: 50, ..given }).wood, 2);
        assert_eq!(world.harvest.load(&id), Load { wood: 3, stone: 0, clay: 0, fibre: 3 });
        assert!(world.harvest_valid());
    }

    #[test]
    fn a_share_counts_only_what_is_wanted() {
        let bill = Load { wood: 6, stone: 2, clay: 0, fibre: 0 };
        assert_eq!(Load { wood: 90, ..Load::default() }.share_of(bill), 0.75);
        assert_eq!(bill.share_of(bill), 1.);
        assert_eq!(Load::default().share_of(Load::default()), 1.);
    }
}
