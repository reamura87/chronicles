//! The inner person: temperament, values, needs, feelings and standing.
use crate::era::Era;
use crate::lang::{Bi, Lang};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Sex {
    Female,
    Male,
}

/// Temperament on the six HEXACO axes, each in `[0, 1]`. Formed by
/// upbringing, culture and chance; never inherited from parents.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Traits {
    /// Sincerity, fairness and modesty versus guile and greed.
    pub honesty: f32,
    /// Anxiety, sentimentality and need for support.
    pub emotionality: f32,
    pub extraversion: f32,
    /// Patience and readiness to forgive versus a short temper.
    pub agreeableness: f32,
    pub conscientiousness: f32,
    pub openness: f32,
}

/// What a person wants from life, each in `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Values {
    pub security: f32,
    pub tradition: f32,
    pub benevolence: f32,
    pub achievement: f32,
    pub power: f32,
    pub pleasure: f32,
    pub freedom: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Need {
    Hunger,
    Rest,
    Safety,
    Belonging,
    Esteem,
    Intimacy,
    Purpose,
    Faith,
    Comfort,
}

impl Need {
    pub const ALL: [Need; 9] = [
        Need::Hunger,
        Need::Rest,
        Need::Safety,
        Need::Belonging,
        Need::Esteem,
        Need::Intimacy,
        Need::Purpose,
        Need::Faith,
        Need::Comfort,
    ];

    pub fn name(self) -> Bi {
        match self {
            Need::Hunger => Bi::new("food", "makanan"),
            Need::Rest => Bi::new("rest", "istirahat"),
            Need::Safety => Bi::new("safety", "rasa aman"),
            Need::Belonging => Bi::new("company", "kebersamaan"),
            Need::Esteem => Bi::new("respect", "dihargai"),
            Need::Intimacy => Bi::new("love", "cinta"),
            Need::Purpose => Bi::new("purpose", "makna hidup"),
            Need::Faith => Bi::new("faith", "ibadah"),
            Need::Comfort => Bi::new("comfort", "kenyamanan"),
        }
    }
}

/// Satisfaction of each need in `[0, 1]`; 1 is fully met.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Needs(pub [f32; 9]);

impl Default for Needs {
    fn default() -> Self {
        Self([0.8; 9])
    }
}

impl Needs {
    pub fn get(&self, need: Need) -> f32 {
        self.0[need as usize]
    }

    pub fn set(&mut self, need: Need, level: f32) {
        self.0[need as usize] = level.clamp(0.0, 1.0);
    }

    pub fn add(&mut self, need: Need, delta: f32) {
        self.set(need, self.get(need) + delta);
    }

    /// Pressure of an unmet need: grows with the square of the shortfall.
    pub fn urgency(&self, need: Need, weight: f32) -> f32 {
        let short = 1.0 - self.get(need);
        weight * short * short
    }

    /// The most pressing need and its urgency under the given weights.
    pub fn most_urgent(&self, weights: &[f32; 9]) -> (Need, f32) {
        Need::ALL
            .iter()
            .map(|&n| (n, self.urgency(n, weights[n as usize])))
            .fold((Need::Hunger, -1.0), |best, next| {
                if next.1 > best.1 { next } else { best }
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Emotion {
    Joy,
    Sadness,
    Anger,
    Fear,
    Shame,
    Guilt,
    Love,
    Disgust,
    Grief,
    Pride,
    Jealousy,
    Gratitude,
}

impl Emotion {
    pub const ALL: [Emotion; 12] = [
        Emotion::Joy,
        Emotion::Sadness,
        Emotion::Anger,
        Emotion::Fear,
        Emotion::Shame,
        Emotion::Guilt,
        Emotion::Love,
        Emotion::Disgust,
        Emotion::Grief,
        Emotion::Pride,
        Emotion::Jealousy,
        Emotion::Gratitude,
    ];

    pub fn name(self) -> Bi {
        match self {
            Emotion::Joy => Bi::new("happy", "senang"),
            Emotion::Sadness => Bi::new("sad", "sedih"),
            Emotion::Anger => Bi::new("angry", "marah"),
            Emotion::Fear => Bi::new("afraid", "takut"),
            Emotion::Shame => Bi::new("ashamed", "malu"),
            Emotion::Guilt => Bi::new("guilty", "merasa bersalah"),
            Emotion::Love => Bi::new("in love", "jatuh cinta"),
            Emotion::Disgust => Bi::new("disgusted", "jijik"),
            Emotion::Grief => Bi::new("grieving", "berduka"),
            Emotion::Pride => Bi::new("proud", "bangga"),
            Emotion::Jealousy => Bi::new("jealous", "cemburu"),
            Emotion::Gratitude => Bi::new("grateful", "bersyukur"),
        }
    }

    /// Share of the feeling that remains after a day.
    fn persistence(self) -> f32 {
        match self {
            Emotion::Grief | Emotion::Love => 0.97,
            Emotion::Guilt | Emotion::Shame | Emotion::Jealousy => 0.88,
            Emotion::Anger | Emotion::Fear => 0.8,
            _ => 0.7,
        }
    }

    fn valence(self) -> f32 {
        match self {
            Emotion::Joy | Emotion::Love | Emotion::Pride | Emotion::Gratitude => 1.0,
            _ => -1.0,
        }
    }
}

/// Current feelings. Emotions are intensities in `[0, 1]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Affect {
    pub emotions: [f32; 12],
    /// Accumulated strain in `[0, 1]`.
    pub stress: f32,
}

impl Default for Affect {
    fn default() -> Self {
        Self {
            emotions: [0.0; 12],
            stress: 0.1,
        }
    }
}

impl Affect {
    pub fn get(&self, emotion: Emotion) -> f32 {
        self.emotions[emotion as usize]
    }

    /// Raise a feeling; repeated stimuli saturate instead of stacking.
    pub fn feel(&mut self, emotion: Emotion, amount: f32) {
        let slot = &mut self.emotions[emotion as usize];
        *slot = (*slot + amount.max(0.0) * (1.0 - *slot)).clamp(0.0, 1.0);
        if emotion.valence() < 0.0 {
            self.stress = (self.stress + amount * 0.25).clamp(0.0, 1.0);
        }
    }

    pub fn calm(&mut self, emotion: Emotion, factor: f32) {
        self.emotions[emotion as usize] *= factor.clamp(0.0, 1.0);
    }

    pub fn decay_day(&mut self, resilience: f32) {
        for e in Emotion::ALL {
            let keep = e.persistence() - resilience * 0.08;
            self.emotions[e as usize] *= keep.clamp(0.3, 0.99);
        }
        self.stress *= 0.9 - resilience * 0.1;
    }

    /// Overall pleasantness in `[-1, 1]`.
    pub fn valence(&self) -> f32 {
        let sum: f32 = Emotion::ALL
            .iter()
            .map(|&e| e.valence() * self.get(e))
            .sum();
        (sum / 2.0 - self.stress * 0.3).clamp(-1.0, 1.0)
    }

    pub fn dominant(&self) -> Option<(Emotion, f32)> {
        Emotion::ALL
            .iter()
            .map(|&e| (e, self.get(e)))
            .filter(|(_, v)| *v > 0.15)
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// Social standing. Titles depend on the era.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rank {
    Unfree,
    Commoner,
    Skilled,
    Notable,
    Elite,
    Noble,
    Sovereign,
}

impl Rank {
    pub fn status(self) -> f32 {
        self as u8 as f32 / 6.0
    }

    pub fn title(self, era: Era) -> Bi {
        use Era::*;
        use Rank::*;
        match (self, era) {
            (Unfree, Paleolithic | Neolithic) => Bi::new("captive", "tawanan"),
            (Unfree, Medieval) => Bi::new("serf", "hamba sahaya"),
            (Unfree, Industrial | Modern) => Bi::new("bonded labourer", "buruh terikat"),
            (Unfree, _) => Bi::new("slave", "budak"),
            (Commoner, Paleolithic) => Bi::new("band member", "anggota kelompok"),
            (Commoner, Industrial) => Bi::new("labourer", "buruh"),
            (Commoner, Modern) => Bi::new("ordinary citizen", "warga biasa"),
            (Commoner, _) => Bi::new("commoner", "rakyat jelata"),
            (Skilled, Paleolithic) => Bi::new("skilled hunter", "pemburu ulung"),
            (Skilled, Modern) => Bi::new("professional", "tenaga ahli"),
            (Skilled, _) => Bi::new("craftsman", "tukang ahli"),
            (Notable, Paleolithic | Neolithic) => Bi::new("respected elder", "tetua terhormat"),
            (Notable, Industrial | Modern) => Bi::new("businessman", "pengusaha"),
            (Notable, _) => Bi::new("merchant", "saudagar"),
            (Elite, Paleolithic | Neolithic) => Bi::new("headman", "kepala kampung"),
            (Elite, Classical) => Bi::new("magistrate", "pejabat kota"),
            (Elite, Industrial | Modern) => Bi::new("official", "pejabat"),
            (Elite, _) => Bi::new("knight", "kesatria"),
            (Noble, Paleolithic | Neolithic) => Bi::new("great elder", "tetua agung"),
            (Noble, Classical) => Bi::new("senator", "bangsawan senat"),
            (Noble, Modern) => Bi::new("member of the elite", "kalangan elit"),
            (Noble, _) => Bi::new("noble", "bangsawan"),
            (Sovereign, Paleolithic) => Bi::new("band leader", "pemimpin kelompok"),
            (Sovereign, Neolithic | IronAge) => Bi::new("chief", "kepala suku"),
            (Sovereign, Classical) => Bi::new("emperor", "kaisar"),
            (Sovereign, Industrial | Modern) => Bi::new("head of state", "kepala negara"),
            (Sovereign, _) => Bi::new("king", "raja"),
        }
    }
}

/// Lasting character tendencies, derived from temperament, values,
/// faith and culture. Used for decisions and to describe a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Disposition {
    Vengeful,
    Forgiving,
    HotTempered,
    Calm,
    Ambitious,
    Content,
    Greedy,
    Generous,
    Proud,
    Humble,
    Pious,
    Sceptical,
    Romantic,
    Shy,
    Talkative,
    Curious,
    Traditional,
    Diligent,
    Lazy,
    Cunning,
    Honest,
    Brave,
    Timid,
    Loyal,
    Gossip,
}

impl Disposition {
    pub fn name(self) -> Bi {
        use Disposition::*;
        match self {
            Vengeful => Bi::new("vengeful", "pendendam"),
            Forgiving => Bi::new("forgiving", "pemaaf"),
            HotTempered => Bi::new("hot-tempered", "pemarah"),
            Calm => Bi::new("calm", "tenang"),
            Ambitious => Bi::new("ambitious", "ambisius"),
            Content => Bi::new("content", "merasa cukup"),
            Greedy => Bi::new("greedy", "serakah"),
            Generous => Bi::new("generous", "murah hati"),
            Proud => Bi::new("proud", "angkuh"),
            Humble => Bi::new("humble", "rendah hati"),
            Pious => Bi::new("devout", "taat beribadah"),
            Sceptical => Bi::new("sceptical", "skeptis"),
            Romantic => Bi::new("romantic", "romantis"),
            Shy => Bi::new("shy", "pemalu"),
            Talkative => Bi::new("talkative", "suka bicara"),
            Curious => Bi::new("curious", "ingin tahu"),
            Traditional => Bi::new("traditional", "kolot"),
            Diligent => Bi::new("hard-working", "rajin"),
            Lazy => Bi::new("lazy", "malas"),
            Cunning => Bi::new("cunning", "licik"),
            Honest => Bi::new("honest", "jujur"),
            Brave => Bi::new("brave", "pemberani"),
            Timid => Bi::new("timid", "penakut"),
            Loyal => Bi::new("loyal", "setia"),
            Gossip => Bi::new("a gossip", "suka bergunjing"),
        }
    }
}

/// Scores behind each disposition, positive when the tendency is present.
pub fn dispositions(
    t: &Traits,
    v: &Values,
    piety: f32,
    honor: f32,
    forgiveness: f32,
) -> Vec<Disposition> {
    use Disposition::*;
    let candidates = [
        (
            Vengeful,
            (1.0 - t.agreeableness) * 0.45
                + honor * 0.3
                + (1.0 - forgiveness) * 0.25
                + t.emotionality * 0.1,
        ),
        (
            Forgiving,
            t.agreeableness * 0.5 + forgiveness * 0.35 + t.honesty * 0.15,
        ),
        (
            HotTempered,
            (1.0 - t.agreeableness) * 0.6 + t.emotionality * 0.4,
        ),
        (Calm, t.agreeableness * 0.5 + (1.0 - t.emotionality) * 0.5),
        (Ambitious, v.power * 0.5 + v.achievement * 0.5),
        (
            Content,
            (1.0 - v.power) * 0.5 + (1.0 - v.achievement) * 0.3 + t.agreeableness * 0.2,
        ),
        (
            Greedy,
            (1.0 - t.honesty) * 0.55 + v.pleasure * 0.25 + v.power * 0.2,
        ),
        (Generous, v.benevolence * 0.6 + t.honesty * 0.4),
        (Proud, (1.0 - t.honesty) * 0.5 + honor * 0.3 + v.power * 0.2),
        (Humble, t.honesty * 0.7 + (1.0 - v.power) * 0.3),
        (Pious, piety),
        (Sceptical, (1.0 - piety) * 0.6 + t.openness * 0.4),
        (
            Romantic,
            t.openness * 0.3 + t.extraversion * 0.3 + v.pleasure * 0.2 + t.emotionality * 0.2,
        ),
        (Shy, 1.0 - t.extraversion),
        (Talkative, t.extraversion),
        (Curious, t.openness),
        (Traditional, v.tradition * 0.7 + (1.0 - t.openness) * 0.3),
        (Diligent, t.conscientiousness),
        (Lazy, 1.0 - t.conscientiousness),
        (
            Cunning,
            (1.0 - t.honesty) * 0.6 + t.openness * 0.2 + t.conscientiousness * 0.2,
        ),
        (Honest, t.honesty),
        (Brave, 1.0 - t.emotionality),
        (Timid, t.emotionality * 0.7 + v.security * 0.3),
        (
            Loyal,
            t.agreeableness * 0.3 + t.conscientiousness * 0.3 + v.tradition * 0.2 + t.honesty * 0.2,
        ),
        (Gossip, t.extraversion * 0.6 + (1.0 - t.honesty) * 0.4),
    ];
    let mut picked: Vec<(Disposition, f32)> =
        candidates.into_iter().filter(|(_, s)| *s >= 0.66).collect();
    picked.sort_by(|a, b| b.1.total_cmp(&a.1));
    picked.truncate(6);
    let mut out: Vec<Disposition> = picked.into_iter().map(|(d, _)| d).collect();
    out.sort();
    out
}

/// Words describing the strength of a feeling, used in briefs and replies.
pub fn intensity_word(value: f32, lang: Lang) -> &'static str {
    match value {
        v if v >= 0.8 => lang.pick("overwhelmingly", "sangat amat"),
        v if v >= 0.6 => lang.pick("deeply", "sangat"),
        v if v >= 0.4 => lang.pick("quite", "cukup"),
        v if v >= 0.2 => lang.pick("a little", "sedikit"),
        _ => lang.pick("barely", "hampir tidak"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feelings_saturate_and_fade() {
        let mut affect = Affect::default();
        for _ in 0..20 {
            affect.feel(Emotion::Anger, 0.5);
        }
        assert!(affect.get(Emotion::Anger) <= 1.0);
        affect.decay_day(0.5);
        assert!(affect.get(Emotion::Anger) < 1.0);
        assert_eq!(affect.dominant().map(|d| d.0), Some(Emotion::Anger));
    }

    #[test]
    fn urgency_grows_quadratically() {
        let mut needs = Needs::default();
        needs.set(Need::Hunger, 0.0);
        needs.set(Need::Rest, 0.5);
        let w = [1.0; 9];
        assert_eq!(needs.most_urgent(&w).0, Need::Hunger);
        assert!((needs.urgency(Need::Rest, 1.0) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn dispositions_follow_temperament() {
        let t = Traits {
            honesty: 0.2,
            emotionality: 0.8,
            extraversion: 0.5,
            agreeableness: 0.1,
            conscientiousness: 0.5,
            openness: 0.5,
        };
        let v = Values {
            security: 0.5,
            tradition: 0.5,
            benevolence: 0.2,
            achievement: 0.6,
            power: 0.8,
            pleasure: 0.5,
            freedom: 0.5,
        };
        let d = dispositions(&t, &v, 0.3, 0.8, 0.3);
        assert!(d.contains(&Disposition::Vengeful) && d.contains(&Disposition::HotTempered));
        assert!(!d.contains(&Disposition::Forgiving));
    }
}
