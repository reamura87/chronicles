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
    pub era: chronicles_mind::era::Era,
    pub sliders: [u8;COUNT],
    /// What life has made of this body: how fat it is, or how thin, from -100
    /// to 100, and how many years it has lived. Neither is inborn or edited.
    pub weight: i8,
    pub years: u8,
}

/// The body the sliders shape: of thirty years, neither fat nor thin.
pub const PLAIN:(i8,u8)=(0,30);

// Keep the original 16 slots stable for saved residents.
pub const LEGACY_COUNT:usize=16;
pub const HIPS:usize=16;
pub const CHEST:usize=17;
pub const MUSCLE:usize=18;
pub const NECK:usize=19;
pub const TEXTURE:usize=20;
pub const SHOULDERS:usize=21;
pub const WAIST:usize=22;
pub const LEGS:usize=23;
pub const ARMS:usize=24;
pub const VOLUME:usize=25;
pub const LENGTH:usize=26;
pub const NECK_WIDTH:usize=27;
pub const BODY_COUNT:usize=28;
pub const EYE_SHAPE:usize=28;
pub const IRIS:usize=29;
pub const IRIS_SIZE:usize=30;
pub const LASHES:usize=31;
pub const LASH_LENGTH:usize=32;
pub const FOLD:usize=33;
pub const BROW:usize=34;
pub const BROW_WEIGHT:usize=35;
pub const BROW_HEIGHT:usize=36;
pub const BRIDGE:usize=37;
pub const GLOSS:usize=38;
pub const LIP_VOLUME:usize=39;
pub const FACE_COUNT:usize=40;
pub const UNDER_EYE:usize=40;
pub const BREAST:usize=41;
pub const CONTOUR_COUNT:usize=42;
pub const EYE_DEPTH:usize=42;
pub const PHILTRUM:usize=43;
pub const ORBIT_COUNT:usize=44;
pub const INNER_CORNER:usize=44;
pub const CORNER_COUNT:usize=45;
pub const LIP_SHAPE:usize=45;
pub const UPPER_LIP:usize=46;
pub const LOWER_LIP:usize=47;
pub const MOUTH_WIDTH:usize=48;
pub const CUPID_BOW:usize=49;
pub const LIP_FORM_COUNT:usize=50;
pub const LIP_COLOUR:usize=50;
pub const TINT_COUNT:usize=51;
pub const OUTFIT:usize=51;
pub const COUNT:usize=52;
pub type Values=[u8;COUNT];

// The central detents preserve the original inherited look.
// Even detents retain the original five shapes, including Almond at 50.
pub const EYES:[&str;9]=["Sharp","Hooded","Lifted","Cat eye","Almond","Doe","Round","Soft oval","Downturned"];
pub const BROWS:[&str;5]=["Straight","Angled","Soft arch","High arch","Tapered"];
pub const LIP_SHAPES:[&str;7]=["Slim","Rounded","Heart","Natural","Full","M-shaped","Upturned"];
// Hers, then his. In the middle is what they were born to like.
pub const OUTFITS:[[&str;5];2]=[["Dress","Pleats","Own choice","Tiers","Short top"],["Shirt","Vest","Own choice","Tunic","Open vest"]];
pub const IRIS_PALETTE:[(&str,u32);12]=[
    ("Espresso",0x744439),("Chestnut",0x9c5042),("Copper",0xb9683c),("Amber",0xd3933c),
    ("Hazel",0x9a833e),("Moss",0x689355),("Jade",0x488d78),("Lagoon",0x369baf),
    ("Steel blue",0x6591af),("Sapphire",0x456cac),("Silver",0x9aa7ac),("Violet",0x9974be),
];
pub const IRIS_STOPS:usize=IRIS_PALETTE.len()+1;
pub const INHERITED:usize=IRIS_STOPS/2;

/// By the number of the style. Those after the first nine came later.
pub const CUTS:[&str;17]=["Swept crop","Short bob","Shoulder","Long layers","Coiled bun",
    "High ponytail","Waves","Pixie","Twin tails",
    "Spikes","Curtain bob","Long straight","Side braids","Low ponytail","Long waves",
    "Tousled crop","Shoulder braid"];
/// The first nine keep their places on the slider, so that a saved face keeps
/// its hair, and every other one lies halfway between two of them.
pub fn cut(value:u8)->usize {
    let stop=choice(value,CUTS.len());
    if stop%2==0 {stop/2} else {9+stop/2}
}
pub fn cut_slot(style:usize)->u8 {
    slot(if style<9 {2*style} else {2*(style-9)+1},CUTS.len())
}
/// Whether a cut is too short to be moved out of the way.
pub fn cropped(style:u8)->bool {matches!(style,0|7|9|15)}
// What is worn, the commoner cuts more than once.
const HERS:[u8;12]=[12,11,14,3,10,2,13,16,6,5,4,1];
const HIS:[u8;8]=[9,15,0,7,9,15,0,2];
pub const SKINS:[&str;5]=["Smooth","Soft","Natural","Dry","Rough"];
pub fn choice(value:u8,count:usize)->usize {
    (usize::from(value.min(100))*(count-1)+50)/100
}
pub fn slot(option:usize,count:usize)->u8 {
    ((option*100+(count-1)/2)/(count-1)) as u8
}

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
    fn founder_with_sex(seed: u64, id: &CharacterId, broad_override: Option<bool>) -> Self {
        let origin=Origin {lineage:(draw(seed,id,22)%2) as u32,region:draw(seed,id,23) as u32%3};
        Self::from_origin_sex(seed,id,origin,broad_override)
    }

    #[cfg(test)]
    pub fn from_origin(seed:u64,id:&CharacterId,origin:Origin) -> Self {
        Self::from_origin_sex(seed,id,origin,None)
    }

    pub fn from_origin_sex(seed:u64,id:&CharacterId,origin:Origin,broad_override:Option<bool>) -> Self {
        let personal=draw(seed ^ (u64::from(origin.lineage)<<32),id,29);
        let local=draw(personal ^ u64::from(origin.region),id,35);
        let feature=|k| (24+draw(personal,id,k)%53) as u8;
        let pick = |k, n: u64| (draw(seed,id,k) % n) as u8;
        let broad=broad_override.unwrap_or_else(||pick(0,2)==0);
        let worn:&[u8]=if broad {&HIS} else {&HERS};
        let style=worn[(draw(local,id,8).wrapping_add(u64::from(origin.region))%worn.len() as u64) as usize];
        let mut sliders=[50;COUNT];
        sliders[..6].copy_from_slice(&[feature(40),feature(41),feature(42),feature(43),feature(44),feature(45)]);
        sliders[15]=0;
        sliders[6]=cut_slot(style as usize);
        sliders[7]=pick(4,5)*12+5;
        sliders[8]=[16,54,28,43,78][pick(3,5) as usize];
        sliders[9]=pick(1,11)*6+20;
        sliders[10]=feature(46);
        sliders[11]=pick(2,5)*16+18;
        Self { seed:personal,origin,era:chronicles_mind::era::Era::Medieval,sliders,broad, iris: pick(5,4),
            style, cloth: (draw(local,id,7)%5) as u8, weight: PLAIN.0, years: PLAIN.1 }
    }

    pub fn value(self,index:usize)->f32 {
        (f32::from(self.sliders[index])-50.)/50.
    }

    pub fn edit(&mut self,values:Values) {
        self.sliders=values;
        self.style=cut(values[6]) as u8;
    }

    pub fn neck(self)->f32 {self.value(NECK)*0.033}

    /// The same person with another weight and other years.
    pub fn lived(self,(weight,years):(i8,u8))->Self {Self {weight,years,..self}}

    /// How grey the hair is, 0 to 1. It begins in the thirties or the
    /// forties, for everybody in their own time, and takes half a life.
    pub fn grey(self)->f32 {
        let own=((self.seed>>21)&255) as f32/255.;
        let t=((f32::from(self.years)-30.-15.*own)/40.).clamp(0.,1.);
        t*t*(3.-2.*t)
    }

    pub fn skin_type(self)->usize {choice(self.sliders[TEXTURE],SKINS.len())}

    pub fn eye_shape(self)->usize {choice(self.sliders[EYE_SHAPE],EYES.len())}
    pub fn lip_shape(self)->usize {choice(self.sliders[LIP_SHAPE],LIP_SHAPES.len())}
    pub fn outfit(self)->usize {choice(self.sliders[OUTFIT],OUTFITS[0].len())}
    pub fn brow_shape(self)->usize {choice(self.sliders[BROW],BROWS.len())}
    pub fn iris_index(self,stop:usize)->usize {
        match stop.cmp(&INHERITED) {
            std::cmp::Ordering::Less=>stop,
            std::cmp::Ordering::Equal=>[6,2,8,0][self.iris as usize],
            std::cmp::Ordering::Greater=>stop-1,
        }
    }
    pub fn iris_tint(self)->usize {self.iris_index(choice(self.sliders[IRIS],IRIS_STOPS))}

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
    build_with_sex(world, seed, edits, &std::collections::BTreeMap::new())
}

pub fn build_with_sex(
    world: &WorldState,
    seed: u64,
    edits: &studio::Edits,
    sexes: &std::collections::BTreeMap<CharacterId, bool>,
) -> std::collections::BTreeMap<CharacterId, Profile> {
    build_with_sex_era(world, seed, edits, sexes, chronicles_mind::era::Era::Medieval)
}

pub fn build_with_sex_era(
    world: &WorldState,
    seed: u64,
    edits: &studio::Edits,
    sexes: &std::collections::BTreeMap<CharacterId, bool>,
    era: chronicles_mind::era::Era,
) -> std::collections::BTreeMap<CharacterId, Profile> {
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
        let mut p = Profile::founder_with_sex(seed, id, sexes.get(id).copied());
        p.era = era;
        if let Some(family) = parents.get(id) {
            let source = |k| done[family[(draw(seed,id,k) % family.len() as u64) as usize]];
            p.iris = source(12).iris;
            p.sliders[IRIS]=source(12).sliders[IRIS];
            for field in [0,1,2,3,4,5,7,8,9,10,11,13,HIPS,CHEST,NECK,TEXTURE,SHOULDERS,WAIST,LEGS,ARMS,NECK_WIDTH,
                EYE_SHAPE,IRIS_SIZE,LASHES,LASH_LENGTH,FOLD,BROW,BROW_WEIGHT,BROW_HEIGHT,BRIDGE,LIP_VOLUME,UNDER_EYE,BREAST,
                EYE_DEPTH,PHILTRUM,INNER_CORNER,LIP_SHAPE,UPPER_LIP,LOWER_LIP,MOUTH_WIDTH,CUPID_BOW] {
                p.sliders[field]=source(100+field as u64).sliders[field];
            }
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
        done.entry(id.clone()).or_insert_with(|| {
            let mut p = Profile::founder_with_sex(seed, id, sexes.get(id).copied());
            p.era = era;
            p
        });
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
