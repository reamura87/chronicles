//! Finite material sources. The region supplies the catalog, while the world
//! owns depletion and the balances of the individual gatherers.
pub mod craft;
pub mod load;
pub mod minerals;
pub mod stall;
pub mod warehouse;
use crate::{GroundPoint, WorldState};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord,Serialize,Deserialize)]
pub enum Source { Tree, Boulder }

#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeId {
    pub seed:u64,
    pub x:i32,
    pub z:i32,
    pub source:Source,
}

impl NodeId {
    pub fn position(self)->GroundPoint { GroundPoint{x:self.x,z:self.z} }
    pub fn in_reach(self,p:GroundPoint)->bool {
        p.distance_squared(self.position())<=16*16
    }
}

#[derive(Default,Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Materials {pub wood:u32,pub stone:u32}

impl Materials {
    pub fn is_empty(&self)->bool {*self==Self::default()}
}

impl Source {
    pub fn yield_amount(self)->Materials {
        match self {
            Self::Tree=>Materials{wood:3,stone:0},
            Self::Boulder=>Materials{wood:0,stone:2},
        }
    }
}

#[derive(Debug,Default,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarvestLedger {
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    stores:BTreeMap<u64,warehouse::Stock>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    deposits:Vec<minerals::Extraction>,
    #[serde(default)]
    pub technique: craft::Technique,
    #[serde(default)]
    products: BTreeMap<CharacterId, craft::Goods>,
    removed:BTreeSet<NodeId>,
    // Completed tree harvests whose resource sites have since recovered.
    #[serde(default)]
    renewed:u64,
    pub(crate) carried:BTreeMap<CharacterId,Materials>,
    /// Clay and fibre in people's bags.
    #[serde(default,skip_serializing_if="BTreeMap::is_empty")]
    loose:BTreeMap<CharacterId,load::Load>,
    /// Patches that were picked, and when there is something again.
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    picked:Vec<(load::Patch,u64)>,
    /// Wood and stone that went into buildings.
    #[serde(default,skip_serializing_if="Materials::is_empty")]
    built:Materials,
    /// Spent fuel cannot be reclaimed from a construction site.
    #[serde(default)]
    firewood:u64,
    /// Wood and stone that no counted tree or boulder gave: in the goods that
    /// traders brought, and what was picked up loose from the ground.
    #[serde(default,skip_serializing_if="Materials::is_empty")]
    brought:Materials,
    /// Raw inputs of finished goods and materials accepted by a town depot.
    #[serde(default,skip_serializing_if="Materials::is_empty")]
    shipped:Materials,
}

impl HarvestLedger {
    pub fn removed(&self)->&BTreeSet<NodeId> {&self.removed}
    pub fn carried(&self,owner:&CharacterId)->Materials {
        self.carried.get(owner).copied().unwrap_or_default()
    }
    pub(crate) fn release(&mut self,owner:&CharacterId) {
        self.carried.remove(owner);
        self.products.remove(owner);
        self.loose.remove(owner);
        self.release_minerals(owner);
    }

    pub fn nearest(&self,at:GroundPoint,sites:&BTreeSet<NodeId>)->Option<NodeId> {
        sites.iter().filter(|id|!self.removed.contains(id))
            .min_by_key(|id|at.distance_squared(id.position())).copied()
    }
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct HarvestReceipt {
    pub actor:CharacterId,
    pub node:NodeId,
    pub gained:Materials,
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum HarvestError {Paused,Unknown,Unavailable,Depleted,TooFar,Overflow}

impl WorldState {
    pub fn burn_firewood(&mut self, actor: &CharacterId) -> bool {
        if !self.character_life(actor).is_ok_and(|life| life.is_alive()) {
            return false;
        }
        let Some(bag) = self.harvest.carried.get_mut(actor) else { return false; };
        let Some(wood) = bag.wood.checked_sub(1) else { return false; };
        let Some(spent) = self.harvest.firewood.checked_add(1) else { return false; };
        bag.wood = wood;
        self.harvest.firewood = spent;
        true
    }

    pub fn renew_tree(&mut self, node:NodeId)->bool {
        if node.source!=Source::Tree || !self.harvest.removed.contains(&node) {return false;}
        let Some(count)=self.harvest.renewed.checked_add(1) else {return false;};
        self.harvest.renewed=count;
        self.harvest.removed.remove(&node)
    }

    pub fn harvest_valid(&self)->bool {
        if !self.minerals_valid() {return false;}
        let Some(wood)=self.harvest.renewed.checked_mul(u64::from(Source::Tree.yield_amount().wood))
            else {return false;};
        let brought=self.harvest.brought;
        let Some(wood)=wood.checked_add(u64::from(brought.wood)) else {return false;};
        let mut available=(wood,u64::from(brought.stone));
        for id in &self.harvest.removed {
            let gain=id.source.yield_amount();
            let Some(total)=available.0.checked_add(u64::from(gain.wood)) else {return false;};
            available.0=total;
            available.1+=u64::from(gain.stone);
        }
        let Some(unburned)=available.0.checked_sub(self.harvest.firewood) else {return false;};
        available.0=unburned;
        let shipped = self.harvest.shipped;
        if u64::from(shipped.wood) > available.0 || u64::from(shipped.stone) > available.1 {
            return false;
        }
        available.0 -= u64::from(shipped.wood);
        available.1 -= u64::from(shipped.stone);
        let built=self.harvest.built;
        if u64::from(built.wood)>available.0 || u64::from(built.stone)>available.1 {return false;}
        available.0-=u64::from(built.wood);
        available.1-=u64::from(built.stone);
        for (&id, stock) in &self.harvest.stores {
            if stock.produce.limited(stock.food) != stock.produce {return false;}
            let m = stock.materials;
            if id == 0 || u64::from(m.wood)>available.0 || u64::from(m.stone)>available.1 {return false;}
            available.0-=u64::from(m.wood);
            available.1-=u64::from(m.stone);
        }
        if self.harvest.loose.iter().any(|(id,l)|!self.characters.contains_key(id) || l.wood+l.stone>0) {return false;}
        for (id, goods) in &self.harvest.products {
            let (wood, stone) = goods.inputs();
            if !self.characters.contains_key(id) || wood > available.0 || stone > available.1 {
                return false;
            }
            available.0 -= wood;
            available.1 -= stone;
        }
        for (id,bag) in &self.harvest.carried {
            if !self.characters.contains_key(id) || u64::from(bag.wood)>available.0
                || u64::from(bag.stone)>available.1 {return false;}
            available.0-=u64::from(bag.wood);
            available.1-=u64::from(bag.stone);
        }
        true
    }

    pub fn gather(&mut self,actor:&CharacterId,node:NodeId,sites:&BTreeSet<NodeId>)
        ->Result<HarvestReceipt,HarvestError> {
        if !sites.contains(&node) {return Err(HarvestError::Unknown);}
        if self.harvest.removed.contains(&node) {return Err(HarvestError::Depleted);}
        if !self.character_life(actor).is_ok_and(|life|life.is_alive()) {
            return Err(HarvestError::Unavailable);
        }
        let at=self.spatial_state(actor).ok_or(HarvestError::Unavailable)?.position();
        if !node.in_reach(at) {return Err(HarvestError::TooFar);}
        let gained=node.source.yield_amount();
        let old=self.harvest.carried(actor);
        let total=Materials{
            wood:old.wood.checked_add(gained.wood).ok_or(HarvestError::Overflow)?,
            stone:old.stone.checked_add(gained.stone).ok_or(HarvestError::Overflow)?,
        };
        // Nothing below can reject the transaction.
        self.harvest.removed.insert(node);
        self.harvest.carried.insert(actor.clone(),total);
        Ok(HarvestReceipt{actor:actor.clone(),node,gained})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Character;
    use chronicles_time::GameDate;

    #[test]
    fn a_bandage_is_made_of_fibre_and_used_once() {
        use craft::{CraftError, Recipe, Technique};
        let (mut world, id, _) = fixture();
        world.harvest.technique = Technique::Handwork;
        assert!(!world.use_bandage(&id));
        assert_eq!(world.craft(&id, Recipe::Bandage), Err(CraftError::Fibre));
        let mut load = world.harvest.load(&id);
        load.fibre = Recipe::STRIPS + 1;
        world.harvest.keep(&id, load);
        world.craft(&id, Recipe::Bandage).unwrap();
        assert_eq!(world.harvest.load(&id).fibre, 1);
        assert_eq!(world.craft(&id, Recipe::Bandage), Err(CraftError::Fibre));
        assert!(world.use_bandage(&id));
        assert!(!world.use_bandage(&id));
        assert_eq!(world.harvest.goods(&id), Goods::default());
        let old = r#"{"handles":1,"axes":0,"frames":0}"#;
        assert_eq!(serde_json::from_str::<Goods>(old).unwrap().bandages, 0);
    }

    #[test]
    fn a_sword_takes_a_handle_and_flint_or_ore() {
        use craft::{CraftError, Recipe};
        let (mut world, id, tree) = fixture();
        world.harvest.brought = Materials { wood: 2, stone: 3 };
        world.harvest.carried.insert(id.clone(), Materials { wood: 2, stone: 3 });
        assert_eq!(world.craft(&id, Recipe::FlintSword), Err(CraftError::Handle));
        world.craft(&id, Recipe::Handle).unwrap();
        world.craft(&id, Recipe::FlintSword).unwrap();
        world.craft(&id, Recipe::Handle).unwrap();
        assert_eq!(world.craft(&id, Recipe::IronSword), Err(CraftError::Iron));
        assert_eq!(world.harvest.goods(&id).handles, 1);
        let iron = minerals::Mineral::Iron;
        for x in 1..=2 {
            let node = NodeId { source: Source::Boulder, x, ..tree };
            world.mine_deposit(&id, node, |_| Some(iron)).unwrap();
        }
        world.craft(&id, Recipe::IronSword).unwrap();
        assert_eq!(world.harvest.goods(&id).swords, 2);
        assert_eq!(world.harvest.mineral_count(&id, iron), 0);
        assert_eq!(world.harvest.carried(&id).stone, 0);
        assert!(world.harvest_valid());
    }

    #[test]
    fn mineral_depletion_outlives_the_owner_and_rejects_invalid_claims() {
        let (mut world,id,mut node)=fixture();
        let iron=minerals::Mineral::Iron;
        assert_eq!(world.mine_deposit(&id,node,|_|Some(iron)),Err(HarvestError::Unknown));
        node.source=Source::Boulder;
        assert_eq!(world.mine_deposit(&id,node,|_|None),Err(HarvestError::Unknown));
        assert_eq!(world.mine_deposit(&id,NodeId{x:18,..node},|_|Some(iron)),Err(HarvestError::TooFar));
        assert_eq!(world.mine_deposit(&id,node,|_|Some(iron)),Ok(iron));
        assert_eq!(world.mine_deposit(&id,node,|_|Some(iron)),Err(HarvestError::Depleted));
        assert_eq!(world.harvest.mineral_count(&id,iron),1);
        world.remove_character(&id).unwrap();
        assert_eq!(world.harvest.mineral_count(&id,iron),0);
        assert!(world.harvest.exhausted(node));
        assert!(world.harvest_valid());
    }

    fn fixture()->(WorldState,CharacterId,NodeId) {
        let mut world=WorldState::default();
        let id=CharacterId::from("woodworker");
        let node=NodeId{seed:71,x:12,z:0,source:Source::Tree};
        world.add_character(Character{id:id.clone(),name:"Aru".into(),
            birth_date:GameDate::new(1998,1,1).unwrap(),home_village:None}).unwrap();
        world.place_character(&id,GroundPoint{x:0,z:0}).unwrap();
        (world,id,node)
    }

    #[test]
    fn campfire_fuel_is_conserved_and_cannot_be_reclaimed_as_lumber() {
        let (mut world,id,node)=fixture();
        assert!(!world.burn_firewood(&id));
        world.gather(&id,node,&BTreeSet::from([node])).unwrap();
        let initial=world.harvest.carried(&id).wood;
        assert!(world.burn_firewood(&id) && world.harvest_valid());
        assert!(world.hand_back(&id,load::Load { wood: 1, ..Default::default() }).is_empty());
        assert_eq!(world.harvest.carried(&id).wood,initial-1);
        world.harvest.carried.get_mut(&id).unwrap().wood=initial;
        assert!(!world.harvest_valid());
    }

    #[test]
    fn no_double_credit_or_reset_when_a_gatherer_leaves() {
        let (mut world,id,node)=fixture();
        let sites=BTreeSet::from([node]);
        let receipt=world.gather(&id,node,&sites).unwrap();
        assert_eq!(receipt.gained.wood,3);
        assert_eq!(world.gather(&id,node,&sites),Err(HarvestError::Depleted));
        assert_eq!(world.harvest.carried(&id),receipt.gained);
        world.remove_character(&id).unwrap();
        assert_eq!(world.harvest.carried(&id),Materials::default());
        assert!(world.harvest.removed().contains(&node));
    }

    #[test]
    fn foreign_seed_distance_and_overflow_do_not_consume_nodes() {
        let (mut world,id,node)=fixture();
        let far=NodeId{x:17,..node};
        let sites=BTreeSet::from([node,far]);
        assert_eq!(world.gather(&id,NodeId{seed:99,..node},&sites),Err(HarvestError::Unknown));
        assert_eq!(world.gather(&id,far,&sites),Err(HarvestError::TooFar));
        world.harvest.carried.insert(id.clone(),Materials{wood:u32::MAX,stone:0});
        assert_eq!(world.gather(&id,node,&sites),Err(HarvestError::Overflow));
        assert!(world.harvest.removed().is_empty());
        assert!(!world.harvest_valid());
    }

    use super::craft::{CraftError, Goods, Recipe, Technique};

    #[test]
    fn one_tree_and_boulder_make_an_axe_and_frame() {
        let (mut world, id, tree) = fixture();
        let rock = NodeId { source: Source::Boulder, ..tree };
        let sites = BTreeSet::from([tree, rock]);
        world.gather(&id, tree, &sites).unwrap();
        world.gather(&id, rock, &sites).unwrap();
        assert_eq!(world.craft(&id, Recipe::WallFrame), Err(CraftError::Axe));
        world.craft(&id, Recipe::Handle).unwrap();
        world.craft(&id, Recipe::StoneAxe).unwrap();
        world.craft(&id, Recipe::WallFrame).unwrap();
        assert_eq!(world.harvest.goods(&id), Goods { axes: 1, frames: 1, ..Goods::default() });
        assert_eq!(world.harvest.carried(&id), Materials::default());
        assert_eq!(world.craft(&id, Recipe::WallFrame), Err(CraftError::Wood));
        assert!(world.harvest_valid());
        world.harvest.products.get_mut(&id).unwrap().frames += 1;
        assert!(!world.harvest_valid());
        world.remove_character(&id).unwrap();
        assert_eq!(world.harvest.goods(&id), Goods::default());
    }

    #[test]
    fn a_pick_costs_a_handle_and_a_stone() {
        let (mut world, id, tree) = fixture();
        let rock = NodeId { source: Source::Boulder, ..tree };
        let sites = BTreeSet::from([tree, rock]);
        world.gather(&id, tree, &sites).unwrap();
        world.gather(&id, rock, &sites).unwrap();
        assert_eq!(world.craft(&id, Recipe::Pick), Err(CraftError::Handle));
        world.craft(&id, Recipe::Handle).unwrap();
        world.craft(&id, Recipe::Pick).unwrap();
        assert_eq!(world.harvest.goods(&id).picks, 1);
        assert_eq!(world.harvest.carried(&id), Materials { wood: 2, stone: 1 });
        assert!(world.harvest_valid());
        world.harvest.products.get_mut(&id).unwrap().picks += 4;
        assert!(!world.harvest_valid());
    }

    #[test]
    fn failed_assembly_preserves_the_handle_and_wood() {
        let (mut world, id, tree) = fixture();
        world.gather(&id, tree, &BTreeSet::from([tree])).unwrap();
        assert_eq!(world.craft(&id, Recipe::StoneAxe), Err(CraftError::Handle));
        world.craft(&id, Recipe::Handle).unwrap();
        world.harvest.technique = Technique::Handwork;
        assert_eq!(world.craft(&id, Recipe::StoneAxe), Err(CraftError::Technique));
        world.harvest.technique = Technique::StoneTools;
        assert_eq!(world.craft(&id, Recipe::StoneAxe), Err(CraftError::Stone));
        assert_eq!(world.harvest.goods(&id).handles, 1);
        assert_eq!(world.harvest.carried(&id).wood, 2);
        assert!(world.harvest_valid());
    }
}
