//! Personality in three layers, after Dan McAdams' "new big five":
//!
//! 1. **Traits.** The six HEXACO factors in `soul::Traits`, each split into
//!    the four facets of Lee and Ashton's HEXACO-PI-R. Two equally anxious
//!    people differ: one fears physical danger, the other worries about
//!    tomorrow.
//! 2. **Characteristic adaptations.** How a person copes with trouble
//!    (after Carver's COPE), how they hold on to the people they love
//!    (Bartholomew's four attachment styles), who they believe steers
//!    their fortune (locus of control: themselves, the powerful, or heaven),
//!    and the dreads and composure that experience has taught them.
//! 3. **Narrative identity.** The few moments a person would tell to
//!    explain who they are.
//!
//! Facets and adaptations are drawn once, keyed by the person, so they never
//! change on reload. Experience changes dreads, composure and the story.
use crate::culture::{FaithForm, culture, faith};
use crate::lang::{Bi, Lang};
use crate::nature::Hazard;
use crate::person::Person;
use crate::rand::{around, clamp01, hash_str};
use crate::rules::PersonalityRules;
use crate::soul::Traits;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Facet {
    // Honesty-Humility
    Sincerity,
    Fairness,
    GreedAvoidance,
    Modesty,
    // Emotionality
    Fearfulness,
    Anxiety,
    Dependence,
    Sentimentality,
    // Extraversion
    SocialSelfEsteem,
    SocialBoldness,
    Sociability,
    Liveliness,
    // Agreeableness
    Forgiveness,
    Gentleness,
    Flexibility,
    Patience,
    // Conscientiousness
    Organization,
    Diligence,
    Perfectionism,
    Prudence,
    // Openness
    AestheticAppreciation,
    Inquisitiveness,
    Creativity,
    Unconventionality,
}

impl Facet {
    pub const ALL: [Facet; 24] = [
        Facet::Sincerity,
        Facet::Fairness,
        Facet::GreedAvoidance,
        Facet::Modesty,
        Facet::Fearfulness,
        Facet::Anxiety,
        Facet::Dependence,
        Facet::Sentimentality,
        Facet::SocialSelfEsteem,
        Facet::SocialBoldness,
        Facet::Sociability,
        Facet::Liveliness,
        Facet::Forgiveness,
        Facet::Gentleness,
        Facet::Flexibility,
        Facet::Patience,
        Facet::Organization,
        Facet::Diligence,
        Facet::Perfectionism,
        Facet::Prudence,
        Facet::AestheticAppreciation,
        Facet::Inquisitiveness,
        Facet::Creativity,
        Facet::Unconventionality,
    ];

    /// The factor this facet belongs to.
    pub fn factor(self, t: &Traits) -> f32 {
        match self as usize / 4 {
            0 => t.honesty,
            1 => t.emotionality,
            2 => t.extraversion,
            3 => t.agreeableness,
            4 => t.conscientiousness,
            _ => t.openness,
        }
    }

    /// How a marked high and a marked low score show in a person.
    pub fn poles(self) -> (Bi, Bi) {
        use Facet::*;
        let b = Bi::new;
        match self {
            Sincerity => (
                b(
                    "never flatters to get something",
                    "tak pernah menjilat demi pamrih",
                ),
                b(
                    "says what people want to hear",
                    "pandai berkata manis demi pamrih",
                ),
            ),
            Fairness => (
                b(
                    "would not cheat even when it pays",
                    "tak mau curang walau menguntungkan",
                ),
                b(
                    "bends the rules for gain",
                    "suka mengakali aturan demi untung",
                ),
            ),
            GreedAvoidance => (
                b(
                    "cares little for wealth or show",
                    "tak peduli harta dan gengsi",
                ),
                b(
                    "dreams of wealth and fine things",
                    "mendambakan harta dan kemewahan",
                ),
            ),
            Modesty => (
                b(
                    "thinks themself no better than anyone",
                    "merasa tak lebih tinggi dari siapa pun",
                ),
                b(
                    "expects to be treated as someone special",
                    "ingin diperlakukan istimewa",
                ),
            ),
            Fearfulness => (
                b(
                    "is easily frightened by physical danger",
                    "mudah takut pada bahaya",
                ),
                b(
                    "is unafraid of storms, water or injury",
                    "tak gentar pada badai, air, atau luka",
                ),
            ),
            Anxiety => (
                b(
                    "worries over every small thing",
                    "mencemaskan hal-hal kecil",
                ),
                b(
                    "rarely worries about tomorrow",
                    "jarang mencemaskan hari esok",
                ),
            ),
            Dependence => (
                b(
                    "needs others' support in hard times",
                    "butuh sandaran orang lain di masa sulit",
                ),
                b("handles trouble alone", "menghadapi kesulitan seorang diri"),
            ),
            Sentimentality => (
                b(
                    "feels deeply for others and their losses",
                    "mudah tersentuh oleh duka orang lain",
                ),
                b("is hard to move to tears", "jarang terharu"),
            ),
            SocialSelfEsteem => (
                b(
                    "is at ease with who they are",
                    "nyaman dengan dirinya sendiri",
                ),
                b("doubts their own worth", "meragukan harga dirinya"),
            ),
            SocialBoldness => (
                b(
                    "speaks up readily, even to the powerful",
                    "berani bicara, bahkan pada penguasa",
                ),
                b(
                    "keeps quiet before strangers and superiors",
                    "diam di depan orang asing dan atasan",
                ),
            ),
            Sociability => (
                b(
                    "loves company and gatherings",
                    "senang berkumpul dan bercengkerama",
                ),
                b("prefers to be left alone", "lebih suka menyendiri"),
            ),
            Liveliness => (
                b("is full of energy and cheer", "penuh semangat dan riang"),
                b("is quiet and subdued", "pendiam dan murung"),
            ),
            Forgiveness => (
                b("forgives quickly", "cepat memaafkan"),
                b("is slow to forgive", "sulit memaafkan"),
            ),
            Gentleness => (
                b("is mild in judging others", "lunak menilai orang lain"),
                b("is quick to criticise", "cepat mencela"),
            ),
            Flexibility => (
                b(
                    "gives way rather than argue",
                    "lebih memilih mengalah daripada berdebat",
                ),
                b("is stubborn in an argument", "keras kepala bila berdebat"),
            ),
            Patience => (
                b("keeps calm when provoked", "tetap tenang walau dipancing"),
                b("loses their temper easily", "mudah naik darah"),
            ),
            Organization => (
                b("keeps everything in order", "serba teratur"),
                b("is careless about order", "berantakan"),
            ),
            Diligence => (
                b("works hard and steadily", "pekerja keras dan tekun"),
                b("avoids hard work", "enggan bekerja keras"),
            ),
            Perfectionism => (
                b("frets over every detail", "teliti sampai hal terkecil"),
                b("lets small mistakes pass", "membiarkan kesalahan kecil"),
            ),
            Prudence => (
                b("thinks before acting", "berpikir dulu sebelum bertindak"),
                b("acts on impulse", "bertindak menurut dorongan hati"),
            ),
            AestheticAppreciation => (
                b(
                    "is moved by beauty in nature and craft",
                    "terpesona oleh keindahan alam dan karya",
                ),
                b(
                    "sees little point in beauty",
                    "tak ambil pusing soal keindahan",
                ),
            ),
            Inquisitiveness => (
                b(
                    "wants to see and know everything",
                    "ingin melihat dan tahu segalanya",
                ),
                b(
                    "has little curiosity about the world",
                    "tak banyak ingin tahu",
                ),
            ),
            Creativity => (
                b(
                    "always finds a new way to do things",
                    "selalu menemukan cara baru",
                ),
                b(
                    "keeps to the way things are done",
                    "berpegang pada cara lama",
                ),
            ),
            Unconventionality => (
                b(
                    "does not mind being thought odd",
                    "tak peduli dianggap aneh",
                ),
                b(
                    "does what everyone else does",
                    "mengikuti apa kata orang banyak",
                ),
            ),
        }
    }
}

/// Scores of the 24 facets in `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Facets(pub [f32; 24]);

impl Default for Facets {
    fn default() -> Self {
        Self([0.5; 24])
    }
}

impl Facets {
    pub fn get(&self, f: Facet) -> f32 {
        self.0[f as usize]
    }

    /// Facets scatter around their factor and are re-centred on it, so the
    /// factor stays the summary of its four facets.
    pub fn derive(seed: u64, key: u64, t: &Traits, spread: f32) -> Self {
        let mut out = [0.5; 24];
        for group in 0..6 {
            let factor = Facet::ALL[group * 4].factor(t);
            let draws: [f32; 4] = std::array::from_fn(|k| {
                around(seed, &[0xF0, key, (group * 4 + k) as u64], 0.5, spread) - 0.5
            });
            let mean = draws.iter().sum::<f32>() / 4.0;
            for k in 0..4 {
                out[group * 4 + k] = clamp01(factor + draws[k] - mean);
            }
        }
        Self(out)
    }
}

/// The way a person meets trouble first.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum Coping {
    /// Problem-focused: prepare, fix, plan.
    Act,
    /// Turn to family and friends.
    Seek,
    /// Religious coping: pray and trust in the powers.
    Pray,
    /// Accept and bear it.
    #[default]
    Endure,
    /// Look away, distract oneself, hope it passes.
    Avoid,
}

impl Coping {
    pub const ALL: [Coping; 5] = [
        Coping::Act,
        Coping::Seek,
        Coping::Pray,
        Coping::Endure,
        Coping::Avoid,
    ];

    pub fn describe(self) -> Bi {
        match self {
            Coping::Act => Bi::new(
                "meets trouble by doing something about it",
                "menghadapi masalah dengan langsung bertindak",
            ),
            Coping::Seek => Bi::new(
                "turns to family and friends when things go wrong",
                "mencari keluarga dan kawan saat susah",
            ),
            Coping::Pray => Bi::new(
                "turns to prayer when afraid",
                "berpaling pada doa saat takut",
            ),
            Coping::Endure => Bi::new("bears hardship quietly", "menanggung kesulitan dengan diam"),
            Coping::Avoid => Bi::new(
                "pushes worries aside and hopes they pass",
                "menepis kekhawatiran dan berharap semuanya berlalu",
            ),
        }
    }
}

/// How a person holds on to those close to them.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum Attachment {
    #[default]
    Secure,
    /// Preoccupied: fears losing those they love.
    Anxious,
    /// Dismissing: keeps others at a distance.
    Avoidant,
    /// Wants closeness and fears it.
    Fearful,
}

impl Attachment {
    pub fn describe(self) -> Bi {
        match self {
            Attachment::Secure => Bi::new(
                "trusts the people close to them",
                "percaya pada orang-orang terdekatnya",
            ),
            Attachment::Anxious => Bi::new(
                "is always afraid of losing the people they love",
                "selalu cemas kehilangan orang yang dicintai",
            ),
            Attachment::Avoidant => Bi::new(
                "keeps even family at arm's length",
                "menjaga jarak, bahkan dari keluarga",
            ),
            Attachment::Fearful => Bi::new(
                "longs for closeness but fears being hurt",
                "mendambakan kedekatan tapi takut terluka",
            ),
        }
    }
}

/// Who a person believes steers what happens to them. Shares sum to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Control {
    /// Their own effort.
    pub own: f32,
    /// Rulers and the powerful.
    pub powers: f32,
    /// Heaven, the spirits, fate.
    pub fate: f32,
}

impl Default for Control {
    fn default() -> Self {
        Self {
            own: 0.4,
            powers: 0.3,
            fate: 0.3,
        }
    }
}

/// Whom a person holds responsible for a misfortune.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blame {
    Own,
    Powers,
    Fate,
}

impl Control {
    pub fn main(&self) -> Blame {
        if self.own >= self.powers && self.own >= self.fate {
            Blame::Own
        } else if self.powers >= self.fate {
            Blame::Powers
        } else {
            Blame::Fate
        }
    }
}

/// A fear experience taught them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dread {
    pub hazard: Hazard,
    pub strength: f32,
    /// Year of the event it comes from.
    pub year: i64,
}

/// What a remembered moment says about a life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Theme {
    Loss,
    Survival,
    Kindness,
    Love,
    Joy,
}

/// A self-defining moment of the life story.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub day: i64,
    pub year: i64,
    pub theme: Theme,
    pub weight: f32,
    pub en: String,
    pub id: String,
}

impl Moment {
    pub fn text(&self, lang: Lang) -> &str {
        match lang {
            Lang::En => &self.en,
            Lang::Id => &self.id,
        }
    }
}

/// The deeper layers of a person, beyond the six factors.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Psyche {
    /// False until drawn; old saves are completed on load.
    pub formed: bool,
    pub facets: Facets,
    pub coping: Coping,
    /// What they fall back on when their first way fails.
    pub fallback: Coping,
    pub attachment: Attachment,
    pub control: Control,
    pub dreads: Vec<Dread>,
    /// Disasters of each kind lived through.
    pub weathered: [u16; Hazard::COUNT],
    pub moments: Vec<Moment>,
}

impl Psyche {
    /// Draw the deeper layers from temperament, values, faith and culture.
    pub fn form(seed: u64, p: &Person, rules: &PersonalityRules) -> Self {
        let key = hash_str(&p.id.0);
        let facets = Facets::derive(seed, key, &p.traits, rules.facet_spread);
        let f = |x: Facet| facets.get(x);
        let v = &p.values;
        let c = culture(p.culture);
        let secular = faith(p.faith).form == FaithForm::Secular;

        let own = p.traits.conscientiousness * 0.3
            + p.traits.openness * 0.25
            + f(Facet::SocialSelfEsteem) * 0.2
            + v.achievement * 0.25;
        let fate = (p.piety * 0.5 + v.tradition * 0.3 + (1.0 - p.traits.openness) * 0.2)
            * if secular { 0.3 } else { 1.0 };
        let powers =
            (1.0 - p.rank.status()) * 0.5 + (1.0 - p.traits.agreeableness) * 0.2 + v.power * 0.3;
        let total = (own + fate + powers).max(1e-3);
        let control = Control {
            own: own / total,
            powers: powers / total,
            fate: fate / total,
        };

        let scores = [
            f(Facet::Prudence) * 0.35
                + f(Facet::Diligence) * 0.25
                + f(Facet::Organization) * 0.15
                + (1.0 - f(Facet::Fearfulness)) * 0.1
                + control.own * 0.15,
            f(Facet::Dependence) * 0.4
                + f(Facet::Sociability) * 0.25
                + c.collectivism * 0.2
                + f(Facet::Sentimentality) * 0.15,
            p.piety * 0.6 + control.fate * 0.25 + v.tradition * 0.15,
            f(Facet::Patience) * 0.35
                + (1.0 - f(Facet::Anxiety)) * 0.25
                + v.tradition * 0.2
                + f(Facet::Modesty) * 0.2,
            (1.0 - f(Facet::Prudence)) * 0.35
                + f(Facet::Anxiety) * 0.3
                + v.pleasure * 0.2
                + (1.0 - f(Facet::Diligence)) * 0.15,
        ];
        let mut order: Vec<usize> = (0..5).collect();
        order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));

        let clinging = f(Facet::Dependence) * 0.4
            + f(Facet::Anxiety) * 0.35
            + (1.0 - f(Facet::SocialSelfEsteem)) * 0.25;
        let distance = (1.0 - f(Facet::Sociability)) * 0.35
            + (1.0 - f(Facet::Sentimentality)) * 0.3
            + v.freedom * 0.2
            + (1.0 - f(Facet::Dependence)) * 0.15;
        let attachment = match (clinging > 0.55, distance > 0.55) {
            (false, false) => Attachment::Secure,
            (true, false) => Attachment::Anxious,
            (false, true) => Attachment::Avoidant,
            (true, true) => Attachment::Fearful,
        };

        Self {
            formed: true,
            facets,
            coping: Coping::ALL[order[0]],
            fallback: Coping::ALL[order[1]],
            attachment,
            control,
            dreads: Vec::new(),
            weathered: [0; Hazard::COUNT],
            moments: Vec::new(),
        }
    }

    pub fn facet(&self, f: Facet) -> f32 {
        self.facets.get(f)
    }

    pub fn dread(&self, hazard: Hazard) -> f32 {
        self.dreads
            .iter()
            .filter(|d| d.hazard == hazard)
            .map(|d| d.strength)
            .fold(0.0, f32::max)
    }

    pub fn learn_dread(&mut self, hazard: Hazard, amount: f32, year: i64) {
        if amount <= 0.0 {
            return;
        }
        match self.dreads.iter_mut().find(|d| d.hazard == hazard) {
            Some(d) => d.strength = clamp01(d.strength + amount * (1.0 - d.strength)),
            None => self.dreads.push(Dread {
                hazard,
                strength: clamp01(amount),
                year,
            }),
        }
    }

    pub fn fade_dreads(&mut self, by: f32) {
        for d in &mut self.dreads {
            d.strength -= by;
        }
        self.dreads.retain(|d| d.strength > 0.02);
    }

    /// Keep the weightiest moments only.
    pub fn remember(&mut self, moment: Moment, keep: usize) {
        if self
            .moments
            .iter()
            .any(|m| m.year == moment.year && m.en == moment.en)
        {
            return;
        }
        self.moments.push(moment);
        self.moments.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        self.moments.truncate(keep);
    }

    /// Share of fear taken away by age and by disasters of this kind lived through.
    pub fn composure(&self, hazard: Hazard, age: u32, rules: &crate::rules::SoulRules) -> f32 {
        let lived = self.weathered[hazard as usize] as f32 * rules.nature.seasoning;
        let years = (age as f32 / rules.personality.composure_years).min(1.0) * 0.2;
        (lived + years).min(rules.nature.seasoning_cap)
    }

    /// A few lines describing the person, for the voice.
    pub fn sketch(&self, p: &Person, rules: &PersonalityRules, lang: Lang) -> String {
        let mut marked: Vec<(f32, &'static str)> = Facet::ALL
            .iter()
            .filter_map(|&f| {
                let x = self.facet(f);
                let (high, low) = f.poles();
                if x >= rules.marked {
                    Some((x, high.get(lang)))
                } else if x <= 1.0 - rules.marked {
                    Some((1.0 - x, low.get(lang)))
                } else {
                    None
                }
            })
            .collect();
        marked.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut parts: Vec<String> = marked.iter().take(4).map(|m| m.1.to_owned()).collect();
        parts.push(self.coping.describe().get(lang).to_owned());
        parts.push(self.attachment.describe().get(lang).to_owned());
        let powers = divine(p, lang);
        parts.push(match (self.control.main(), lang) {
            (Blame::Own, Lang::En) => "believes people make their own fortune".to_owned(),
            (Blame::Own, Lang::Id) => "percaya nasib ada di tangan sendiri".to_owned(),
            (Blame::Powers, Lang::En) => {
                "thinks the powerful decide how ordinary people fare".to_owned()
            }
            (Blame::Powers, Lang::Id) => {
                "merasa nasib rakyat kecil ditentukan para penguasa".to_owned()
            }
            (Blame::Fate, Lang::En) => format!("believes everything is written by {powers}"),
            (Blame::Fate, Lang::Id) => format!("percaya segalanya sudah digariskan {powers}"),
        });
        for d in self.dreads.iter().filter(|d| d.strength > 0.25) {
            parts.push(match lang {
                Lang::En => format!("has dreaded {} since {}", d.hazard.plural(lang), d.year),
                Lang::Id => format!("takut {} sejak tahun {}", d.hazard.plural(lang), d.year),
            });
        }
        parts.join("; ")
    }
}

/// How a person names the powers above, briefly.
pub fn divine(p: &Person, lang: Lang) -> &'static str {
    match faith(p.faith).form {
        FaithForm::AncestorWorship => lang.pick("the ancestors", "para leluhur"),
        FaithForm::Animism => lang.pick("the spirits", "para roh"),
        FaithForm::NatureWorship | FaithForm::Polytheism => lang.pick("the gods", "para dewa"),
        FaithForm::Contemplative => lang.pick("the turning of the world", "putaran karma"),
        FaithForm::Monotheism => lang.pick("God", "Tuhan"),
        FaithForm::Secular => lang.pick("chance", "kebetulan"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facets_stay_around_their_factor() {
        let t = Traits {
            honesty: 0.2,
            emotionality: 0.8,
            extraversion: 0.5,
            agreeableness: 0.5,
            conscientiousness: 0.5,
            openness: 0.5,
        };
        for key in 0..50 {
            let f = Facets::derive(9, key, &t, 0.22);
            let mean = |g: usize| (0..4).map(|k| f.0[g * 4 + k]).sum::<f32>() / 4.0;
            assert!((mean(0) - 0.2).abs() < 0.08, "{}", mean(0));
            assert!((mean(1) - 0.8).abs() < 0.08, "{}", mean(1));
            assert_eq!(f, Facets::derive(9, key, &t, 0.22));
        }
        // Facets of one factor do differ from one another.
        let f = Facets::derive(9, 3, &t, 0.22);
        assert!((0..4).any(|k| (f.0[4 + k] - 0.8).abs() > 0.03));
    }

    #[test]
    fn dreads_grow_and_fade() {
        let mut p = Psyche::default();
        p.learn_dread(Hazard::Flood, 0.5, 1250);
        p.learn_dread(Hazard::Flood, 0.5, 1251);
        assert!((p.dread(Hazard::Flood) - 0.75).abs() < 1e-5);
        assert_eq!(p.dreads[0].year, 1250);
        for _ in 0..200 {
            p.fade_dreads(0.004);
        }
        assert_eq!(p.dread(Hazard::Flood), 0.0);
    }
}
