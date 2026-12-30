//! What people wear and carry as things that can be taken: clothes, armour,
//! helmets, cloaks and swords.
//!
//! A piece looks on whoever puts it on as it did on whoever had it, for it is
//! nothing but the settings of [`profile`] it stands for. Most people never
//! have a [`Rack`]: what they wear is worked out from their looks, and written
//! down only once somebody takes something off them. Whatever is taken from
//! the dead, a plain linen shirt stays.
use super::*;
use chronicles_mind::era::{Age, Era};
use chronicles_mind::society::Society;
use chronicles_motion::act::Act;
use chronicles_motion::ail::Place;
use profile::{Dye, Hat, Profile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod panel;
pub(crate) use panel::{Gear, GearPlugin, picture};

/// What a sword does at best to whoever has nothing on: the measure of all.
const PLAIN: f32 = 30.;
/// The weight in kilograms anybody carries without feeling it, and the one
/// at which they are at their slowest.
const EASY: f32 = 14.;
const HEAVY: f32 = 60.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(crate) enum Slot {
    Head,
    Over,
    Body,
    Cloak,
    Weapon,
}

impl Slot {
    #[cfg(test)]
    pub const ALL: [Self; 5] = [
        Self::Head,
        Self::Over,
        Self::Body,
        Self::Cloak,
        Self::Weapon,
    ];
}

/// The makes of a sword. Every age has its own of each.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub(crate) enum Arm {
    #[default]
    Common,
    /// Longer and heavier.
    Great,
    /// Bent forward, for the cut.
    Bent,
    /// Short, for the thrust.
    Short,
}

impl Arm {
    pub const ALL: [Self; 4] = [Self::Common, Self::Great, Self::Bent, Self::Short];

    pub fn name(self, age: Age) -> &'static str {
        let all = match age {
            Age::Stone => [
                "Pedang Gigi Batu",
                "Pedang Batu Besar",
                "Sabit Batu",
                "Belati Batu",
            ],
            Age::Classical => ["Gladius", "Spatha", "Kopis", "Pugio"],
            Age::Medieval => [
                "Pedang Ksatria",
                "Pedang Panjang",
                "Falchion",
                "Pedang Pendek",
            ],
        };
        all[self as usize]
    }

    /// What it does with its edge and with its point.
    fn harm(self) -> [f32; 2] {
        match self {
            Self::Common => [30., 30.],
            Self::Great => [42., 34.],
            Self::Bent => [38., 19.],
            Self::Short => [20., 37.],
        }
    }

    /// Metres it reaches further than a plain one.
    pub fn reach(self) -> f32 {
        [0., 0.12, 0., -0.16][self as usize]
    }

    /// How quickly it is brought round.
    pub fn quick(self) -> f32 {
        [1., 0.92, 0.98, 1.10][self as usize]
    }

    fn weight(self) -> f32 {
        [1.2, 2.1, 1.5, 0.7][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum Kind {
    /// A ready set of clothes of an age, for a man or not.
    Set(u8, Era, bool),
    /// By their place in [`profile::HATS`], `OVERS` and `CLOAKS`.
    Hat(u8),
    Over(u8),
    Cloak(u8),
    Sword(Arm),
}

/// One thing. What it looks like is kept as the settings it changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Piece {
    pub kind: Kind,
    /// 0 to 100: how whole it is.
    pub whole: f32,
    pub look: Vec<(u16, u8)>,
}

/// Protection from the edge and from the point, and kilograms.
type Guard = ([f32; 2], f32);

fn over_guard(k: u8) -> Guard {
    match profile::OVERS[usize::from(k)] {
        "Mail shirt" => ([34., 19.], 9.),
        "Mail hauberk" => ([42., 25.], 14.),
        "Gambeson" => ([16., 14.], 4.),
        "Brigandine" => ([40., 38.], 10.),
        "Scale armour" => ([38., 27.], 13.),
        "Lamellar" => ([40., 33.], 12.),
        "Studded leather" => ([18., 13.], 5.),
        "Linen cuirass" => ([22., 20.], 4.),
        "Hide armour" => ([16., 12.], 5.),
        "Bone armour" => ([23., 16.], 6.),
        "Banded cuirass" => ([46., 38.], 12.),
        "Breastplate" => ([44., 41.], 9.),
        "Plate harness" => ([62., 56.], 18.),
        "Jerkin" => ([10., 8.], 3.),
        "Fur collar" => ([4., 3.], 2.),
        _ => ([2., 1.], 1.),
    }
}

/// How much of it the thighs have.
fn reaches_down(k: u8) -> f32 {
    match profile::OVERS[usize::from(k)] {
        "Mail hauberk" => 0.8,
        "Plate harness" | "Gambeson" => 0.5,
        "Mail shirt" | "Scale armour" | "Lamellar" => 0.3,
        _ => 0.,
    }
}

fn hat_guard(k: u8) -> Guard {
    match profile::HATS[usize::from(k)].0 {
        Hat::Helmet => ([32., 26.], 2.6),
        Hat::Kettle => ([26., 20.], 2.),
        Hat::Mail => ([18., 11.], 1.6),
        Hat::Fur | Hat::Antlers => ([5., 4.], 0.8),
        _ => ([1., 0.], 0.2),
    }
}

impl Piece {
    pub fn slot(&self) -> Slot {
        match self.kind {
            Kind::Set(..) => Slot::Body,
            Kind::Hat(_) => Slot::Head,
            Kind::Over(_) => Slot::Over,
            Kind::Cloak(_) => Slot::Cloak,
            Kind::Sword(_) => Slot::Weapon,
        }
    }

    pub fn sword(arm: Arm, whole: f32) -> Self {
        Self {
            kind: Kind::Sword(arm),
            whole,
            look: Vec::new(),
        }
    }

    fn hat(hat: Hat, whole: f32) -> Self {
        let k = profile::HATS.iter().position(|h| h.0 == hat).unwrap_or(0);
        Self {
            kind: Kind::Hat(k as u8),
            whole,
            look: vec![(profile::HEADWEAR as u16, profile::hat_slot(hat))],
        }
    }

    fn over(name: &str, whole: f32) -> Self {
        let k = profile::OVERS.iter().position(|o| *o == name).unwrap_or(0);
        Self {
            kind: Kind::Over(k as u8),
            whole,
            look: vec![(profile::OVER as u16, profile::slot(k, profile::OVERS.len()))],
        }
    }

    fn cloak(k: usize) -> Self {
        Self {
            kind: Kind::Cloak(k as u8),
            whole: 90.,
            look: vec![(
                profile::CLOAK as u16,
                profile::slot(k, profile::CLOAKS.len()),
            )],
        }
    }

    pub fn name(&self) -> &'static str {
        match self.kind {
            Kind::Set(k, era, male) => profile::set_names(era, male)[usize::from(k)],
            Kind::Hat(k) => profile::HATS_ID[usize::from(k)],
            Kind::Over(k) => profile::OVERS_ID[usize::from(k)],
            Kind::Cloak(k) => match profile::CLOAKS[usize::from(k)] {
                "Fur cloak" => "Jubah Bulu",
                "Royal cloak" => "Jubah Raja",
                _ => "Jubah",
            },
            Kind::Sword(arm) => arm.name(skin::age()),
        }
    }

    /// From the edge and from the point, as whole as it is.
    pub fn guard(&self) -> [f32; 2] {
        let (g, _) = self.make();
        g.map(|g| g * (0.4 + 0.6 * self.whole / 100.))
    }

    pub fn weight(&self) -> f32 {
        match self.kind {
            Kind::Sword(arm) => arm.weight(),
            _ => self.make().1,
        }
    }

    fn make(&self) -> Guard {
        match self.kind {
            Kind::Hat(k) => hat_guard(k),
            Kind::Over(k) => over_guard(k),
            Kind::Cloak(k) if profile::CLOAKS[usize::from(k)] == "Fur cloak" => ([5., 3.], 3.),
            Kind::Cloak(_) => ([3., 2.], 2.),
            Kind::Set(k, era, true) => match profile::set_names(era, true)[usize::from(k)] {
                "Gambeson" => ([14., 12.], 4.),
                "Zirah Dada" | "Lorika" => ([40., 37.], 9.),
                "Jaket Kulit" | "Rompi Pemburu" => ([9., 7.], 3.),
                _ => ([4., 2.], 1.5),
            },
            Kind::Set(..) => ([4., 2.], 1.5),
            Kind::Sword(_) => ([0.; 2], 0.),
        }
    }

    /// Coins a trader gives for it. What a sword does, or what armour keeps
    /// off, is measured by a plain sword and paid as one.
    pub fn worth(&self) -> u64 {
        let good = match self.kind {
            Kind::Sword(_) => self.harm().into_iter().fold(0., f32::max),
            _ => self.guard().iter().sum(),
        };
        let sword = chronicles_core::harvest::stall::Ware::Sword.price() as f32;
        ((good / PLAIN * sword).round() as u64).max(1)
    }

    /// Edge and point, as sharp as it still is.
    pub fn harm(&self) -> [f32; 2] {
        let Kind::Sword(arm) = self.kind else {
            return [0.; 2];
        };
        arm.harm().map(|h| h * (0.5 + 0.5 * self.whole / 100.))
    }
}

/// What somebody has on, and what they carry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Rack {
    pub worn: BTreeMap<Slot, Piece>,
    #[serde(default)]
    pub bag: Vec<Piece>,
    /// Everything they have on is in `worn`: where nothing is, there is
    /// nothing. For the player it only lies over what they chose.
    #[serde(default)]
    pub all: bool,
}

impl Rack {
    pub fn weight(&self) -> f32 {
        let all = self.worn.values().chain(&self.bag);
        all.map(Piece::weight).sum()
    }

    /// How much slower they are for it, 1 at best.
    pub fn pace(&self) -> f32 {
        1. - 0.28 * ((self.weight() - EASY) / (HEAVY - EASY)).clamp(0., 1.)
    }

    /// Dresses a body in it.
    fn dresses(&self, p: &mut Profile) {
        if self.all {
            (p.noble, p.arms) = (0, 0);
            let s = &mut p.sliders;
            s[profile::HEADWEAR] = profile::hat_slot(Hat::Bare);
            s[profile::OVER] = profile::slot(0, profile::OVERS.len());
            s[profile::CLOAK] = profile::slot(0, profile::CLOAKS.len());
            if !self.worn.contains_key(&Slot::Body) {
                // The linen everybody wears under it.
                s[profile::OUTFIT] = profile::set_slot(0);
                for at in [
                    profile::SLEEVES,
                    profile::SKIRT,
                    profile::BELT,
                    profile::JEWEL,
                ] {
                    s[at] = 50;
                }
                s[profile::PATTERN] = profile::slot(0, profile::PATTERNS.len());
                let dye = Dye::Clothes.at();
                s[dye..dye + 3].copy_from_slice(&LINEN);
            }
        }
        for (at, v) in self.worn.values().flat_map(|w| &w.look) {
            if let Some(s) = p.sliders.get_mut(usize::from(*at)) {
                *s = *v;
            }
        }
    }
}

/// The dye of undyed linen.
const LINEN: [u8; 3] = [12, 16, 74];

/// Everything that belongs to somebody in particular.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Store {
    racks: BTreeMap<CharacterId, Rack>,
    /// Goes up when somebody has something else on.
    #[serde(skip)]
    pub turn: u32,
    /// The turn the warmth of everybody was last worked out for.
    #[serde(skip)]
    pub warm: u32,
    /// Whom somebody has last been seen taking from.
    #[serde(skip)]
    pub robbed: Option<usize>,
}

impl Store {
    pub fn rack(&self, id: &CharacterId) -> Option<&Rack> {
        self.racks.get(id)
    }

    /// What somebody carries and has not put on.
    pub fn bag(&self, id: &CharacterId) -> &[Piece] {
        self.racks.get(id).map_or(&[], |r| &r.bag)
    }

    /// Puts it over how they would look without it.
    pub fn dresses(&self, id: &CharacterId, p: &mut Profile) {
        if let Some(rack) = self.racks.get(id) {
            rack.dresses(p);
        }
    }

    /// The sword of theirs, if it is one that was written down. `None` if
    /// nothing is known of it, `Some(None)` if it was taken.
    pub fn sword(&self, id: &CharacterId) -> Option<Option<Arm>> {
        let rack = self.racks.get(id)?;
        match rack.worn.get(&Slot::Weapon).map(|w| w.kind) {
            Some(Kind::Sword(arm)) => Some(Some(arm)),
            _ if rack.all => Some(None),
            _ => None,
        }
    }

    /// Writes down what somebody has on, so that it can be taken.
    pub fn settle(&mut self, id: &CharacterId, p: Profile, armed: bool) -> &mut Rack {
        self.racks
            .entry(id.clone())
            .or_insert_with(|| wears(p, armed))
    }

    /// Outlaws have what they took from others, and mend none of it.
    pub fn outfits(&mut self, id: &CharacterId, p: Profile) {
        if self.racks.contains_key(id) {
            return;
        }
        let own = |k| chronicles_motion::math::unit(p.seed ^ 0x6EA2, k);
        let worn = |k| (38. + 50. * own(k)).round();
        let mut rack = wears(p, false);
        let (overs, hats): (&[&str], &[Hat]) = match p.era.age() {
            Age::Stone => (
                &["Hide armour", "Bone armour", "Fur collar", "Hide armour"],
                &[Hat::Fur, Hat::Antlers, Hat::Headband],
            ),
            Age::Classical => (
                &[
                    "Linen cuirass",
                    "Scale armour",
                    "Studded leather",
                    "Breastplate",
                    "Banded cuirass",
                ],
                &[Hat::Helmet, Hat::Kettle, Hat::Felt],
            ),
            Age::Medieval => (
                &[
                    "Gambeson",
                    "Mail shirt",
                    "Studded leather",
                    "Brigandine",
                    "Breastplate",
                    "Mail hauberk",
                    "Lamellar",
                ],
                &[Hat::Kettle, Hat::Mail, Hat::Helmet, Hat::Hood],
            ),
        };
        let pick = |n: usize, k| ((own(k) * n as f32) as usize).min(n - 1);
        let mut puts = |piece: Piece| {
            rack.worn.insert(piece.slot(), piece);
        };
        if own(1) < 0.85 {
            puts(Piece::over(overs[pick(overs.len(), 2)], worn(3)));
        }
        if own(4) < 0.65 {
            puts(Piece::hat(hats[pick(hats.len(), 5)], worn(6)));
        }
        puts(Piece::sword(Arm::ALL[pick(4, 7)], worn(8)));
        self.racks.insert(id.clone(), rack);
        self.turn += 1;
    }

    /// Takes one thing off somebody and gives it to somebody else.
    pub fn takes(&mut self, of: &CharacterId, slot: Slot, to: &CharacterId) -> Option<Piece> {
        let piece = self.racks.get_mut(of)?.worn.remove(&slot)?;
        self.turn += 1;
        self.racks
            .entry(to.clone())
            .or_default()
            .bag
            .push(piece.clone());
        Some(piece)
    }

    /// Puts on what is at that place in their bag. What was there before
    /// goes into the bag.
    pub fn wear(&mut self, id: &CharacterId, k: usize) -> Option<Slot> {
        let rack = self.racks.get_mut(id)?;
        if k >= rack.bag.len() {
            return None;
        }
        let piece = rack.bag.remove(k);
        let slot = piece.slot();
        if let Some(old) = rack.worn.insert(slot, piece) {
            rack.bag.insert(k, old);
        }
        self.turn += 1;
        Some(slot)
    }

    pub fn sheds(&mut self, id: &CharacterId, slot: Slot) -> bool {
        let Some(rack) = self.racks.get_mut(id) else {
            return false;
        };
        let Some(piece) = rack.worn.remove(&slot) else {
            return false;
        };
        rack.bag.push(piece);
        self.turn += 1;
        true
    }

    /// Leaves something behind for good.
    pub fn drops(&mut self, id: &CharacterId, k: usize) -> Option<Piece> {
        let bag = &mut self.racks.get_mut(id)?.bag;
        (k < bag.len()).then(|| bag.remove(k))
    }

    /// How deep a blow goes, 1 for a plain sword on bare skin. `p` is how
    /// whoever is hit looks.
    pub fn blow(
        &self,
        [by, of]: [&CharacterId; 2],
        looks: Option<Profile>,
        (act, place): (Act, Place),
    ) -> f32 {
        let point = usize::from(act == Act::Thrust);
        let sword = self.racks.get(by).and_then(|r| r.worn.get(&Slot::Weapon));
        let harm = sword.map_or(PLAIN, |s| s.harm()[point]);
        let guard = self.guard(of, looks, place)[point];
        harm / PLAIN * 45. / (45. + guard)
    }

    /// What keeps an edge and a point off one place on somebody.
    pub fn guard(&self, id: &CharacterId, looks: Option<Profile>, place: Place) -> [f32; 2] {
        let known = self.racks.get(id);
        let implied = match known {
            Some(r) if r.all => None,
            _ => looks.map(|p| wears(p, false)),
        };
        let part = |slot| {
            let of = |r: &'_ Rack| r.worn.get(&slot).map(|w| (w.guard(), w.kind));
            known.and_then(of).or_else(|| implied.as_ref().and_then(of))
        };
        let mut sum = [0.; 2];
        for slot in [Slot::Body, Slot::Over, Slot::Head, Slot::Cloak] {
            let Some((guard, kind)) = part(slot) else {
                continue;
            };
            let share = match (slot, place, kind) {
                (Slot::Head, Place::Head, _) => 1.,
                // It also catches what comes down on the shoulders.
                (Slot::Head, Place::Leg(_), _) => 0.,
                (Slot::Head, ..) => 0.3,
                (_, Place::Head, _) => 0.,
                (Slot::Over, Place::Leg(_), Kind::Over(k)) => reaches_down(k),
                (Slot::Body, Place::Leg(_), _) => 0.3,
                (Slot::Body, ..) => 0.7,
                _ => 1.,
            };
            for (s, g) in sum.iter_mut().zip(guard) {
                *s += share * g;
            }
        }
        sum
    }

    /// Blades grow dull and armour is cut, each time a little.
    pub fn wears_out(&mut self, [by, of]: [&CharacterId; 2], much: f32) {
        let mut takes = |id: &CharacterId, slot: Slot, much: f32| {
            let piece = self.racks.get_mut(id).and_then(|r| r.worn.get_mut(&slot));
            if let Some(p) = piece {
                p.whole = (p.whole - much).max(5.);
            }
        };
        takes(by, Slot::Weapon, 0.8 * much);
        takes(of, Slot::Over, 2.5 * much);
        takes(of, Slot::Body, 1.2 * much);
        takes(of, Slot::Head, 0.8 * much);
    }
}

/// What the looks of somebody consist of, piece by piece.
fn wears(p: Profile, armed: bool) -> Rack {
    let mut worn = BTreeMap::new();
    let mut puts = |piece: Piece| {
        worn.insert(piece.slot(), piece);
    };
    let own = |k| chronicles_motion::math::unit(p.seed ^ 0x3EA7, k);
    let whole = |k| (62. + 36. * own(k)).round();
    let set = p.set().unwrap_or(usize::from(p.cloth) % 3);
    let mut look: Vec<(u16, u8)> = [profile::SLEEVES, profile::SKIRT, profile::PATTERN]
        .into_iter()
        .map(|at| (at as u16, p.sliders[at]))
        .collect();
    look.push((profile::OUTFIT as u16, profile::set_slot(set)));
    // The dye they were born to, said outright.
    let lot = p.dye_lot();
    let lots = profile::DYE_LOTS.len();
    let lot = profile::slot(if lot < 3 { lot } else { lot + 1 }, lots);
    look.push((profile::DYE_LOT as u16, lot));
    let dye = Dye::Clothes.at();
    look.extend((dye..dye + 3).map(|at| (at as u16, p.sliders[at])));
    puts(Piece {
        kind: Kind::Set(set as u8, p.era, p.broad),
        whole: whole(1),
        look,
    });
    let stone = p.era <= Era::Neolithic;
    match p.arms & 3 {
        0 => {
            let k = profile::choice(p.sliders[profile::OVER], profile::OVERS.len());
            if k != 0 && k != profile::OVERS.len() / 2 {
                puts(Piece::over(profile::OVERS[k], whole(2)));
            }
            if !matches!(p.headwear(), Hat::Bare | Hat::Rank) {
                puts(Piece::hat(p.headwear(), whole(3)));
            } else if p.noble > 0 && p.headwear() == Hat::Rank {
                let hat = if p.noble > 1 {
                    Hat::Crown
                } else {
                    Hat::Circlet
                };
                puts(Piece::hat(hat, whole(3)));
            }
        }
        // As high as they stand.
        grade => {
            let over = match (stone, p.era == Era::Medieval) {
                (true, _) => ["Hide armour", "Bone armour", "Bone armour"],
                (_, true) => ["Gambeson", "Mail hauberk", "Plate harness"],
                _ => ["Linen cuirass", "Scale armour", "Banded cuirass"],
            };
            puts(Piece::over(over[usize::from(grade) - 1], whole(2)));
            let hat = match (stone, grade) {
                (true, _) => Hat::Fur,
                (_, 1) => Hat::Kettle,
                _ => Hat::Helmet,
            };
            puts(Piece::hat(hat, whole(3)));
        }
    }
    let k = profile::choice(p.sliders[profile::CLOAK], profile::CLOAKS.len());
    match k {
        0 => {}
        2 if p.noble > 0 => puts(Piece::cloak(if p.noble > 1 { 4 } else { 1 })),
        2 => {}
        k => puts(Piece::cloak(k)),
    }
    if armed {
        let arm = match p.arms & 3 {
            3 => Arm::Great,
            _ => Arm::Common,
        };
        puts(Piece::sword(arm, whole(4)));
    }
    Rack {
        worn,
        bag: Vec::new(),
        all: true,
    }
}

/// Whether the dead were under the protection of the town.
pub(crate) fn robbing(society: &Society, dead: &CharacterId) -> bool {
    !society.outlaw(dead) && !society.foe(dead)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(k: usize, era: Era) -> Profile {
        let origin = profile::Origin {
            lineage: 0,
            region: 0,
        };
        let mut p = Profile::from_origin(profile::SEED, &direct::actor(k), origin);
        (p.era, p.broad) = (era, true);
        p.born_dressed();
        p
    }

    #[test]
    fn what_a_bandit_had_on_looks_the_same_on_whoever_takes_it() {
        for era in [Era::Paleolithic, Era::Classical, Era::Medieval] {
            let mut store = Store::default();
            let (me, them) = (direct::actor(0), direct::actor(2));
            store.outfits(&them, body(5, era));
            let before = store.rack(&them).unwrap().clone();
            assert!(before.worn.contains_key(&Slot::Weapon), "{era:?}");
            let mut theirs = body(5, era);
            store.dresses(&them, &mut theirs);
            for slot in Slot::ALL {
                if store.takes(&them, slot, &me).is_none() {
                    assert!(!before.worn.contains_key(&slot));
                }
            }
            while !store.rack(&me).unwrap().bag.is_empty() {
                store.wear(&me, 0).unwrap();
            }
            let mut mine = body(0, era);
            store.dresses(&me, &mut mine);
            let dye = Dye::Clothes.at();
            let mut fields = vec![
                profile::OUTFIT,
                profile::SLEEVES,
                profile::SKIRT,
                profile::PATTERN,
                profile::DYE_LOT,
                dye,
                dye + 1,
                dye + 2,
            ];
            if before.worn.contains_key(&Slot::Over) {
                fields.push(profile::OVER);
            }
            if before.worn.contains_key(&Slot::Head) {
                fields.push(profile::HEADWEAR);
            }
            for at in fields {
                assert_eq!(mine.sliders[at], theirs.sliders[at], "{era:?} {at}");
            }
            // The face stays one's own.
            assert_eq!(mine.sliders[0], body(0, era).sliders[0]);

            // And they lie there in their shirt.
            let mut bare = body(5, era);
            store.dresses(&them, &mut bare);
            assert_eq!(bare.set(), Some(0));
            assert_eq!(bare.headwear(), Hat::Bare);
            assert_eq!(
                bare.dyed(Dye::Clothes),
                Some(LINEN.map(|v| f32::from(v) / 100.))
            );
            assert_eq!(store.sword(&them), Some(None));
            assert!(store.sword(&me).flatten().is_some());

            // Taken off again, one has on what one chose.
            for slot in Slot::ALL {
                store.sheds(&me, slot);
            }
            let mut mine = body(0, era);
            store.dresses(&me, &mut mine);
            assert_eq!(mine.sliders, body(0, era).sliders);
        }
    }

    #[test]
    fn armour_keeps_blows_off_and_every_sword_is_good_for_something() {
        let mut store = Store::default();
        let (me, them) = (direct::actor(0), direct::actor(2));
        let at = |act, place| (act, place);
        let bare = store.blow([&me, &them], None, at(Act::Slash, Place::Chest));
        assert!((bare - 1.).abs() < 1e-6);
        let mut deep = |over: &str, arm: Arm, act: Act, place: Place| {
            let mut rack = Rack {
                all: true,
                ..default()
            };
            rack.worn.insert(Slot::Over, Piece::over(over, 100.));
            store.racks.insert(them.clone(), rack);
            let mut mine = Rack::default();
            mine.worn.insert(Slot::Weapon, Piece::sword(arm, 100.));
            store.racks.insert(me.clone(), mine);
            store.blow([&me, &them], None, at(act, place))
        };
        let chest = Place::Chest;
        let mut best = 2.;
        for over in [
            "Nothing",
            "Jerkin",
            "Gambeson",
            "Mail shirt",
            "Plate harness",
        ] {
            let d = deep(over, Arm::Common, Act::Slash, chest);
            assert!(d < best, "{over}: {d}");
            best = d;
        }
        // Rings hold an edge, and a point goes through them.
        let cut = deep("Mail shirt", Arm::Common, Act::Slash, chest);
        let stab = deep("Mail shirt", Arm::Common, Act::Thrust, chest);
        assert!(stab > 1.2 * cut);
        // A breastplate does nothing for the legs.
        let leg = deep("Breastplate", Arm::Common, Act::Slash, Place::Leg(0));
        assert!((leg - 1.).abs() < 1e-6);
        for arm in Arm::ALL {
            let [cut, stab] = arm.harm();
            for other in Arm::ALL.into_iter().filter(|a| *a != arm) {
                let [c, s] = other.harm();
                let light = arm.weight() < other.weight();
                assert!(cut > c || stab > s || light, "{arm:?} {other:?}");
            }
        }

        // It wears out, and is worth less then.
        let rack = |s: &Store| s.rack(&them).unwrap().worn[&Slot::Over].guard()[0];
        let new = rack(&store);
        for _ in 0..200 {
            store.wears_out([&me, &them], 1.);
        }
        assert!(rack(&store) < 0.6 * new && rack(&store) > 0.);
    }

    #[test]
    fn a_full_bag_is_slow_and_is_kept_in_the_save() {
        let mut store = Store::default();
        let me = direct::actor(0);
        let rack = store.racks.entry(me.clone()).or_default();
        assert_eq!(rack.pace(), 1.);
        rack.bag = vec![Piece::over("Plate harness", 80.); 4];
        assert!((0.7..0.75).contains(&rack.pace()));
        store.wear(&me, 1);
        assert_eq!(store.rack(&me).unwrap().bag.len(), 3);
        store.wear(&me, 0);
        assert_eq!(store.rack(&me).unwrap().bag.len(), 3, "one for the other");
        assert!(store.drops(&me, 9).is_none() && store.drops(&me, 0).is_some());
        let text = serde_json::to_string(&store).unwrap();
        let back: Store = serde_json::from_str(&text).unwrap();
        assert_eq!(back.racks, store.racks);
        let none: Store = serde_json::from_str("{}").unwrap();
        assert!(none.racks.is_empty());
    }

    #[test]
    fn guards_wear_more_the_higher_they_stand() {
        let mut last = 0.;
        for arms in 1..=3 {
            let mut p = body(3, Era::Medieval);
            p.arms = arms;
            let store = Store::default();
            let g = store.guard(&direct::actor(1), Some(p), Place::Chest)[0];
            assert!(g > last, "{arms}: {g}");
            last = g;
            let rack = wears(p, true);
            assert!(rack.worn.contains_key(&Slot::Weapon));
        }
    }
}
