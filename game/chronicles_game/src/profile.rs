//! Appearance v1. Separate keyed draws keep a new cosmetic field from
//! reshuffling everyone. The preview world has one fixed seed.
use super::*;
use chronicles_core::{KinshipKind, WorldState};

pub const SEED: u64 = 0xC17A_A001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub broad: bool,
    pub height: u8,
    pub jaw: u8,
    pub complexion: u8,
    pub pigment: u8,
    pub iris: u8,
    pub style: u8,
    pub cloth: u8,
}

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
        let pick = |k, n: u64| (draw(seed,id,k) % n) as u8;
        Self { broad: pick(0,2)==0, height: pick(1,11), jaw: pick(2,5),
            complexion: pick(3,5), pigment: pick(4,5), iris: pick(5,4),
            style: pick(8,3), cloth: pick(7,5) }
    }

    pub fn scale(self) -> f32 {
        (if self.broad { 1.01 } else { 0.94 }) + f32::from(self.height)*0.006
    }
}

// Process ancestors before children, independent of roster or map insertion order.
pub fn generate(world: &WorldState, seed: u64) -> std::collections::BTreeMap<CharacterId, Profile> {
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
            p.complexion = source(11).complexion;
            p.iris = source(12).iris;
            p.pigment = source(13).pigment;
            p.jaw = source(14).jaw;
        }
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
        assert_eq!(profiles[&b].pigment,profiles[&a].pigment);
        assert_eq!(profiles[&b].complexion,profiles[&a].complexion);
        assert_eq!(profiles[&b].iris,profiles[&a].iris);
        assert_eq!(profiles[&b].jaw,profiles[&a].jaw);
        assert_eq!(profiles[&b].cloth,before[&b].cloth);
        let saved=serde_json::to_vec(&engine).unwrap();
        let restored:SimulationEngine=serde_json::from_slice(&saved).unwrap();
        assert_eq!(profiles,generate(restored.world(),SEED));
    }
}
