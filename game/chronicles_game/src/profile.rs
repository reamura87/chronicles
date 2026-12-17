//! Appearance v2. Separate keyed draws keep a new cosmetic field from
//! reshuffling everyone. The preview world has one fixed seed.
use super::*;
use chronicles_core::{KinshipKind, WorldState};

pub const SEED: u64 = 0xC17A_A001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub broad: bool,
    pub iris: u8,
    pub style: u8,
    pub cloth: u8,
    pub seed: u64,
    pub origin: Origin,
    pub sliders: [u8;COUNT],
}

pub const COUNT:usize=16;
pub type Values=[u8;COUNT];

/// Fictional ruleset tags, independent of Bevy entities and world iteration.
/// A generator can supply the origin at birth. A later move never rerolls DNA.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Origin { pub lineage:u32, pub region:u32 }

fn draw(seed: u64, id: &CharacterId, key: u64) -> u64 {
    let mut x = id.0.bytes().fold(seed ^ 0xcbf29ce484222325, |a,b|
        (a ^ u64::from(b)).wrapping_mul(0x100000001b3));
    x ^= key.wrapping_mul(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

impl Profile {
    fn founder(seed: u64, id: &CharacterId) -> Self {
        let origin=Origin {lineage:(draw(seed,id,22)%2) as u32,region:draw(seed,id,23) as u32%3};
        Self::from_origin(seed,id,origin)
    }

    pub fn from_origin(seed:u64,id:&CharacterId,origin:Origin) -> Self {
        let personal=draw(seed ^ (u64::from(origin.lineage)<<32),id,29);
        let local=draw(personal ^ u64::from(origin.region),id,35);
        let feature=|k| (24+draw(personal,id,k)%53) as u8;
        let pick = |k, n: u64| (draw(seed,id,k) % n) as u8;
        let style=((draw(local,id,8).wrapping_add(u64::from(origin.region)))%5) as u8;
        let mut sliders=[50;COUNT];
        sliders[..6].copy_from_slice(&[feature(40),feature(41),feature(42),feature(43),feature(44),feature(45)]);
        sliders[15]=0;
        sliders[6]=style*25;
        sliders[7]=pick(4,5)*12+5;
        sliders[8]=[16,54,28,43,78][pick(3,5) as usize];
        sliders[9]=pick(1,11)*6+20;
        sliders[10]=feature(46);
        sliders[11]=pick(2,5)*16+18;
        Self { seed:personal,origin,sliders,broad: pick(0,2)==0, iris: pick(5,4),
            style, cloth: (draw(local,id,7)%5) as u8 }
    }

    pub fn value(self,index:usize)->f32 {
        (f32::from(self.sliders[index])-50.)/50.
    }

    pub fn edit(&mut self,values:Values) {
        self.sliders=values;
        self.style=((u16::from(values[6])+12)/25) as u8;
    }

    pub fn scale(self) -> f32 {
        (if self.broad {1.03} else {0.975}) + self.value(9)*0.115
    }
}

// Process ancestors before children, independent of roster or map insertion order.
#[cfg(test)]
pub fn generate(world:&WorldState,seed:u64)->std::collections::BTreeMap<CharacterId,Profile>{
    build(world,seed,&studio::Edits::default())
}

pub fn build(world: &WorldState, seed: u64, edits:&studio::Edits) -> std::collections::BTreeMap<CharacterId, Profile> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut parents = BTreeMap::<_,Vec<_>>::new();
    for (parent, children) in &world.parentage {
        for (child, kind) in children {
            if *kind == KinshipKind::Biological && world.characters.contains_key(parent) {
                parents.entry(child).or_default().push(parent);
            }
        }
    }
    let mut done = BTreeMap::<CharacterId, Profile>::new();
    let mut pending = BTreeSet::new();
    for id in world.characters.keys() {
        if !parents.contains_key(id) { pending.insert(id); }
    }
    while let Some(id) = pending.pop_first() {
        let mut p = Profile::founder(seed, id);
        if let Some(family) = parents.get(id) {
            let source = |k| done[family[(draw(seed,id,k) % family.len() as u64) as usize]];
            p.iris = source(12).iris;
            for field in [0,1,2,3,4,5,7,8,9,10,11] { p.sliders[field]=source(100+field as u64).sliders[field]; }
        }
        if let Some(&values)=edits.0.get(id) {p.edit(values);}
        done.insert(id.clone(), p);
        if let Some(children) = world.parentage.get(id) {
            for (child, kind) in children {
                if *kind == KinshipKind::Biological && world.characters.contains_key(child)
                    && parents[child].iter().all(|parent| done.contains_key(*parent)) {
                    pending.insert(child);
                }
            }
        }
    }
    // Malformed cyclic legacy graphs must never lock up a rendering frame.
    for id in world.characters.keys() {
        done.entry(id.clone()).or_insert_with(|| Profile::founder(seed,id));
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_change_of_region_keeps_the_same_inherited_face() {
        let id=direct::actor(0);
        let person=|lineage,region| Profile::from_origin(SEED,&id,Origin{lineage,region});
        let a=person(1,0);
        assert_eq!(a,person(1,0));
        assert_ne!(a.seed,person(2,0).seed);
        assert_eq!(&a.sliders[..6],&person(1,1).sliders[..6]);
        assert!((1..16).any(|region|a.style!=person(1,region).style));
    }

    #[test]
    fn seeded_profiles_survive_save_and_inherit_only_from_biological_parents() {
        let mut engine=preview_engine(true);
        let before=generate(engine.world(),SEED);
        assert_ne!(before,generate(engine.world(),SEED+1));
        let [a,b,c]=[0,1,2].map(direct::actor);
        assert!(before[&a].broad);
        assert!(!before[&b].broad);
        engine.execute(SimulationCommand::RecordParentage { parent:a.clone(), child:b.clone(),
            kind:KinshipKind::Biological }).unwrap();
        let profiles=generate(engine.world(),SEED);
        assert_eq!(profiles[&c],before[&c]);
        assert_eq!(profiles[&a],before[&a]);
        assert_eq!(profiles[&b].sliders[7],profiles[&a].sliders[7]);
        assert_eq!(profiles[&b].sliders[8],profiles[&a].sliders[8]);
        assert_eq!(profiles[&b].iris,profiles[&a].iris);
        assert_eq!(profiles[&b].sliders[11],profiles[&a].sliders[11]);
        assert_eq!(profiles[&b].cloth,before[&b].cloth);
        let saved=serde_json::to_vec(&engine).unwrap();
        let restored:SimulationEngine=serde_json::from_slice(&saved).unwrap();
        assert_eq!(profiles,generate(restored.world(),SEED));
    }
}
