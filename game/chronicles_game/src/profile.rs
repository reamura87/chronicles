//! Appearance v2. Separate keyed draws keep a new cosmetic field from
//! reshuffling everyone. The preview world has one fixed seed.
use super::*;
use chronicles_core::{KinshipKind, WorldState};

mod hair;
pub use hair::*;
mod sculpt;
pub use sculpt::*;
mod beard;
pub use beard::*;
mod nose;
pub use nose::*;
mod dress;
pub use dress::*;
mod paint;
pub use paint::*;
pub mod dna;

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
    /// Of the people who rule: 1 for a noble, 2 for the one with the crown.
    pub noble: u8,
    /// Of those in arms: 1 to 3 for the garrison, by how high they stand; the
    /// same and 4 more for whoever has come against the town.
    pub arms: u8,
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
pub type Values=[u8;COUNT];

/// What differs from one to the next from birth, and how far it may go to
/// either side of the middle.
const OWN_MEASURES:[(usize,f32);36]=[
    (EYE_WIDTH,14.),(EYE_DEPTH,24.),(FOLD,30.),(IRIS_SIZE,14.),(INNER_CORNER,16.),(UNDER_EYE,30.),(LASHES,40.),(LASH_LENGTH,36.),
    (BROW_WEIGHT,42.),(BROW_HEIGHT,34.),
    (BRIDGE,44.),(TIP_TILT,44.),(TIP_WIDTH,46.),(TIP_REACH,28.),(NOSTRIL_WIDTH,46.),(NOSTRIL_HEIGHT,36.),(NOSE_HUMP,46.),(NOSE_ROOT,40.),
    (LIP_VOLUME,36.),(UPPER_LIP,40.),(LOWER_LIP,40.),(MOUTH_WIDTH,38.),(CUPID_BOW,42.),(PHILTRUM,40.),
    (CHEEK_HEIGHT,40.),(CHEEK_WIDTH,36.),(CHEEK_FULL,42.),(JAW_HEIGHT,36.),(JAW_CORNER,42.),
    (CHIN_WIDTH,40.),(CHIN_LENGTH,24.),(CHIN_REACH,20.),(CHIN_CLEFT,36.),(BROW_RIDGE,40.),(TEMPLES,36.),(EAR_SIZE,36.),
];

// The central detents preserve the original inherited look.
// Even detents retain the original five shapes, including Almond at 50.
pub const EYES:[&str;9]=["Sharp","Hooded","Lifted","Cat eye","Almond","Doe","Round","Soft oval","Downturned"];
pub const BROWS:[&str;5]=["Straight","Angled","Soft arch","High arch","Tapered"];
pub const LIP_SHAPES:[&str;7]=["Slim","Rounded","Heart","Natural","Full","M-shaped","Upturned"];
pub const IRIS_PALETTE:[(&str,u32);12]=[
    ("Espresso",0x533429),("Chestnut",0x744632),("Copper",0x8f5733),("Amber",0xa87a3a),
    ("Hazel",0x857642),("Moss",0x628056),("Jade",0x4a7b6b),("Lagoon",0x3f8798),
    ("Steel blue",0x6591af),("Sapphire",0x456cac),("Silver",0x9aa7ac),("Violet",0x9974be),
];
pub const IRIS_STOPS:usize=IRIS_PALETTE.len()+1;
pub const INHERITED:usize=IRIS_STOPS/2;

/// By the number of the style. Those after the first nine came later.
pub const CUTS:[&str;33]=["Swept crop","Short bob","Shoulder","Long layers","Coiled bun",
    "High ponytail","Waves","Pixie","Twin tails",
    "Spikes","Curtain bob","Long straight","Side braids","Low ponytail","Long waves",
    "Tousled crop","Shoulder braid",
    "Buzz cut","Undercut","Mohawk","Topknot","Tight curls","Halo of curls",
    "Curly bob","Slicked back","Wolf cut","Shorn sides, tail","Blunt bob","Long curls",
    "Side sweep","Half up","Warrior braids","Shaggy mane"];
/// Those from here on are designs of the measures, drawn like anybody's own.
pub const DESIGNED:usize=17;
/// Those that came later lie halfway between the older ones on the slider, so
/// that a saved face keeps its hair.
pub fn cut(value:u8)->usize {
    let stop=choice(value,CUTS.len());
    if stop%2==1 {return DESIGNED+stop/2;}
    let stop=stop/2;
    if stop%2==0 {stop/2} else {9+stop/2}
}
pub fn cut_slot(style:usize)->u8 {
    slot(if style<9 {4*style} else if style<DESIGNED {4*(style-9)+2} else {2*(style-DESIGNED)+1},CUTS.len())
}
/// Whether a cut is too short to be moved out of the way.
pub fn cropped(p:Profile)->bool {
    match p.style {_ if p.designed()=>hangs(p.design()[BACK-PARTING])<105.,style=>matches!(style,0|7|9|15)}
}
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
    pub(super) fn founder(seed: u64, id: &CharacterId) -> Self {
        Self::founder_with_sex(seed, id, None)
    }

    pub(super) fn founder_with_sex(seed: u64, id: &CharacterId, broad_override: Option<bool>) -> Self {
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
        let mut sliders=neutral();
        sliders[..6].copy_from_slice(&[feature(40),feature(41),feature(42),feature(43),feature(44),feature(45)]);
        sliders[15]=0;
        let unit=|seed,k|(draw(seed,id,k)>>40) as f32/16777216.;
        sliders[MADE]=0;
        sliders[DESIGN].copy_from_slice(&born(|k|unit(local,200+k),broad));
        // Many comb it back, men above all.
        if unit(local,250)<if broad {0.42} else {0.10} {sliders[SLICK]=100;}
        sliders[TONE]=(50.+48.*(unit(personal,240)+unit(personal,241)-1.)).round() as u8;
        sliders[7]=(3.+80.*unit(personal,242).powf(1.1)).round() as u8;
        sliders[8]=[16,54,28,43,78][pick(3,5) as usize];
        // Those with dark skin have dark hair.
        let dark=((f32::from(sliders[8])-30.)/40.).clamp(0.,1.);
        sliders[7]=(f32::from(sliders[7])*(1.-0.85*dark)).round() as u8;
        sliders[9]=pick(1,11)*6+20;
        sliders[10]=feature(46);
        sliders[11]=pick(2,5)*16+18;
        // Nose, lips and bones are nobody's template: a shape, and from there
        // every measure its own way, seldom far. Eyes are ordinary ones: how
        // they slant and how narrow they are is for the player to choose.
        sliders[LIP_SHAPE]=slot((draw(personal,id,301)%LIP_SHAPES.len() as u64) as usize,LIP_SHAPES.len());
        sliders[BROW]=slot([0,2,2,4][(draw(personal,id,302)%4) as usize],BROWS.len());
        for (at,far) in OWN_MEASURES {
            let k=310+2*at as u64;
            sliders[at]=(50.+far*(unit(personal,k)+unit(personal,k+1)-1.)).round() as u8;
        }
        // A nose is of a kind, and then a little its own way.
        for at in NOSE {sliders[at]=(50.+0.5*(f32::from(sliders[at])-50.)).round() as u8;}
        lay_nose(&mut sliders,born_nose(unit(personal,303),broad),0.65+0.45*unit(personal,304));
        for (at,far) in [(NOSE_BEND,30.),(TIP_LINE,40.),(JAW_REACH,18.),(JAW_LINE,34.),(MOUTH_REACH,24.),(MOUTH_HEIGHT,26.),(BROW_CURVE,34.)] {
            let k=600+2*at as u64;
            sliders[at]=(50.+far*(unit(personal,k)+unit(personal,k+1)-1.)).round() as u8;
        }
        Self { seed:personal,origin,era:chronicles_mind::era::Era::Medieval,sliders,broad, iris: pick(5,4),
            style:OWN, cloth: (draw(local,id,7)%5) as u8, weight: PLAIN.0, years: PLAIN.1, noble: 0, arms: 0 }
    }

    pub fn value(self,index:usize)->f32 {
        (f32::from(self.sliders[index])-50.)/50.
    }

    pub fn edit(&mut self,values:Values) {
        self.sliders=values;
        self.style=style(&values);
    }

    /// Whether the measures make the hair, and none of the older cuts.
    pub fn designed(self)->bool {usize::from(self.style)>=DESIGNED}
    /// The measures of the hair, whether chosen one by one or as a ready cut.
    pub fn design(self)->Design {
        if self.style==OWN {std::array::from_fn(|i|self.sliders[PARTING+i])} else {like(self.style.into())}
    }
    /// How high it is shorn, how tight it curls and how far it goes back.
    pub fn trim(self)->[f32;3] {
        if self.style==OWN {std::array::from_fn(|i|self.share(SHORN+i))} else {trimmed(self.style.into()).map(|v|f32::from(v)/100.)}
    }

    pub fn neck(self)->f32 {self.value(NECK)*0.033}

    /// The same person with another weight and other years.
    pub fn lived(self,(weight,years):(i8,u8))->Self {Self {weight,years,..self}}

    /// How grey the hair is, 0 to 1. It begins about thirty or in the
    /// forties, for everybody in their own time, and takes half a life.
    pub fn grey(self)->f32 {
        let own=((self.seed>>21)&255) as f32/255.;
        let t=((f32::from(self.years)-27.-15.*own)/38.).clamp(0.,1.);
        t*t*(3.-2.*t)
    }

    /// How deep the years have written in the skin: nothing at thirty-two, 1
    /// about eighty, sooner for some and later for others.
    pub fn marks(self)->f32 {
        let own=0.84+0.32*((self.seed>>33)&255) as f32/255.;
        let t=((f32::from(self.years)-32.)/48.).max(0.);
        let drawn=self.value(WRINKLES);
        (t.powf(0.85)*own*(1.+drawn.min(0.))+0.75*drawn.max(0.)).min(1.15)
    }

    pub fn skin_type(self)->usize {choice(self.sliders[TEXTURE],SKINS.len())}

    pub fn eye_shape(self)->usize {choice(self.sliders[EYE_SHAPE],EYES.len())}
    pub fn lip_shape(self)->usize {choice(self.sliders[LIP_SHAPE],LIP_SHAPES.len())}
    pub fn brow_shape(self)->usize {choice(self.sliders[BROW],BROWS.len())}
    pub fn iris_index(self,stop:usize)->usize {
        match stop.cmp(&INHERITED) {
            std::cmp::Ordering::Less=>stop,
            std::cmp::Ordering::Equal=>[6,2,8,0][self.iris as usize],
            std::cmp::Ordering::Greater=>stop-1,
        }
    }
    pub fn iris_tint(self)->usize {
        // A mixed colour is laid over the greyest of them.
        if self.dyed(Dye::Eyes).is_some() {return 10;}
        self.iris_index(choice(self.sliders[IRIS],IRIS_STOPS))
    }

    pub fn scale(self) -> f32 {
        if self.young() {
            // Boys and girls are of a height for most of the way.
            // A larger head on the same neck would make them taller.
            let tall=1.74/(1.562+(0.178+0.013*self.childs_face())*self.head());
            return tall*(1.+self.value(9)*0.07)*chronicles_mind::childhood::stature(f32::from(self.years));
        }
        (if self.broad {1.03} else {0.975}) + self.value(9)*0.115
    }

    /// Not grown up yet.
    pub fn young(self)->bool {u32::from(self.years)<chronicles_mind::childhood::GROWN}

    /// How much of a child there still is, 1 up to four and 0 at eighteen.
    pub fn childhood(self)->f32 {
        if self.young() {(18.-f32::from(self.years).max(4.))/14.} else {0.}
    }

    /// The same of the face alone, which stays a child's for longer: jaw and
    /// nose begin to grow when the legs have nearly done so.
    pub fn childs_face(self)->f32 {self.childhood().powf(0.55)}

    /// How long the legs are against those of a grown up.
    pub fn legs(self)->f32 {
        if self.young() {chronicles_mind::childhood::legs(f32::from(self.years))} else {1.}
    }

    /// How high what lies at `y` on a grown body is on this one, down from
    /// the shoulders. See `Skeleton::legged`.
    pub fn level(self,y:f32)->f32 {
        use chronicles_motion::rig::ANKLE;
        const HIP:f32=0.910;
        const NECK:f32=1.438;
        let legs=self.legs();
        if y<HIP {return ANKLE+(y-ANKLE)*legs;}
        let hip=ANKLE+(HIP-ANKLE)*legs;
        NECK-(NECK-y)*(NECK-hip)/(NECK-HIP)
    }

    /// How large the head is against the body.
    pub fn head(self)->f32 {
        if self.young() {chronicles_mind::childhood::head(f32::from(self.years))} else {1.}
    }

    /// The same person while they are not grown up: narrow and flat, without
    /// anything that tells a grown body, with the round face and the large
    /// eyes of their age, and dressed from neck to calf.
    pub fn childlike(mut self)->Self {
        if !self.young() {return self;}
        let girl=!self.broad;
        let (t,face)=(self.childhood(),self.childs_face());
        let s=&mut self.sliders;
        let mut to=|at:usize,v:f32,by:f32|s[at]=(f32::from(s[at])+(v-f32::from(s[at]))*by).round().clamp(0.,100.) as u8;
        for (at,v) in [(SHOULDERS,0.),(MUSCLE,0.),(CHEST,8.),(BREAST,0.),(ARMS,6.),(LEGS,14.),(HIPS,22.),(WAIST,52.),(NECK_WIDTH,8.)] {
            // All of it up to eighteen. Only shoulders and limbs fill out.
            let by=if matches!(at,SHOULDERS|ARMS|LEGS|NECK_WIDTH) {0.55+0.45*t} else {1.};
            to(at,v,by);
        }
        for (at,v) in [(10,92.),(13,78.),(IRIS_SIZE,84.),(11,24.),(CHEEK_FULL,92.),(CHEEK_HEIGHT,38.),(JAW_HEIGHT,28.),(JAW_CORNER,14.),(JAW_LINE,10.),
            (CHIN_WIDTH,34.),(CHIN_LENGTH,14.),(CHIN_REACH,34.),(CHIN_CLEFT,0.),(BROW_RIDGE,0.),(BROW_WEIGHT,18.),(BRIDGE,30.),(NOSE_LENGTH,14.),(NOSE_SIZE,18.),
            (NOSE_HUMP,16.),(TIP_TILT,74.),(4,72.),(UNDER_EYE,30.),(FLUSH,72.),(MOUTH_WIDTH,34.),(WRINKLES,0.),(SMILE_FOLD,0.),(EYE_DEPTH,8.),(BROW_HEIGHT,74.),(BROW_CURVE,66.),(FOLD,40.)] {to(at,v,(0.15+0.8*face).min(1.));}
        // Neither paint nor jewels, nor anything of war or of rank.
        for at in [LIP_COLOUR,GLOSS,JEWEL,OVER,CLOAK,SLEEVES,SKIRT,OUTFIT,HEADWEAR,BELT] {s[at]=50;}
        (s[BEARD],s[SCAR],s[TEXTURE])=(0,0,20);
        self.noble=0;
        self.arms=0;
        // The build of a child is neither a man's nor a woman's. This one is
        // the flatter of the two.
        self.broad=true;
        let long=if girl {58+(self.seed>>9)%26} else {6+(self.seed>>9)%22} as u8;
        s_hair(&mut self.sliders,long,girl,self.seed);
        self.style=style(&self.sliders);
        self
    }
}

impl Profile {
    /// The small child of somebody like this, who has something of them.
    pub fn infant(self,years:u8,seed:u64)->Self {
        let mut p=Self {seed,years,weight:0,broad:seed%2==0,..self}.childlike();
        // There is not much of it yet, and it is soft.
        let s=&mut p.sliders;
        (s[BACK],s[SIDES],s[FRINGE])=(3+7*years,6+6*years,20+8*years);
        (s[VOLUME],s[TIE])=(6+10*years,slot(0,TIES.len()));
        p.style=style(&p.sliders);
        p
    }
}

/// Loose and short, or long and mostly in braids.
fn s_hair(s:&mut Values,long:u8,girl:bool,seed:u64) {
    s[MADE]=0;
    s[BACK]=long;
    s[SIDES]=if girl {40} else {long.max(14)};
    s[FRINGE]=48;
    s[TRIM].fill(0);
    s[TIE]=slot(if girl {[6,6,4,3,0][((seed>>17)%5) as usize]} else {0},TIES.len());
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
                EYE_DEPTH,PHILTRUM,INNER_CORNER,LIP_SHAPE,UPPER_LIP,LOWER_LIP,MOUTH_WIDTH,CUPID_BOW,WAVE,TONE].into_iter().chain(EYE_WIDTH..=EAR_TURN).chain(FINER) {
                p.sliders[field]=source(100+field as u64).sliders[field];
            }
        }
        p.born_dressed();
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
            p.born_dressed();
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
        assert!((1..16).any(|region|a.sliders[DESIGN]!=person(1,region).sliders[DESIGN]));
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
