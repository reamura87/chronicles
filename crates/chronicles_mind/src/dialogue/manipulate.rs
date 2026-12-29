//! Psychological manipulation & social-influence tactics: deterministic
//! bilingual detection, personality-grounded evaluation, brief directives,
//! and offline template replies. Zero LLM calls, zero heap churn on misses.
use super::Stance;
use super::judge::status;
use crate::bond::Bond;
use crate::conscience::Grievance;
use crate::lang::Lang;
use crate::person::Person;
use crate::rand::clamp01;
use crate::society::Society;
use crate::soul::{Disposition, Need};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tactic {
    /// Reframing facts / making the NPC doubt their own eyes, memory, or feelings.
    Gaslight,
    /// Playing victim / invoking sacrifice / shifting emotional guilt onto the NPC.
    GuiltTrip,
    /// Deflecting responsibility onto the listener or a named third party.
    BlameShift,
    /// Intense flattery, devotion, or grand romantic promises to disarm/captivate.
    LoveBomb,
    /// Veiled threats, dominance pressure, or coercive control.
    Intimidate,
    /// Poisoning the NPC's trust against a third party (adu domba).
    SowDoubt,
}

impl Tactic {
    pub fn key(self) -> &'static str {
        match self {
            Tactic::Gaslight => "gaslight",
            Tactic::GuiltTrip => "guilt_trip",
            Tactic::BlameShift => "blame_shift",
            Tactic::LoveBomb => "love_bomb",
            Tactic::Intimidate => "intimidate",
            Tactic::SowDoubt => "sow_doubt",
        }
    }

    pub fn cue(self) -> &'static str {
        match self {
            Tactic::Gaslight => "attempts gaslighting (making them doubt their own perception)",
            Tactic::GuiltTrip => "uses guilt-tripping (playing victim or invoking sacrifice)",
            Tactic::BlameShift => "shifts blame away from themself",
            Tactic::LoveBomb => "uses intense love-bombing and grand devotion",
            Tactic::Intimidate => "applies veiled intimidation and dominance pressure",
            Tactic::SowDoubt => "sows doubt and suspicion against someone else",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ManipulationOutcome {
    /// The tactic landed and shifted the NPC's mind/feelings.
    Worked,
    /// Partially landed — NPC is conflicted, hesitating, or wavering.
    Shaken,
    /// NPC saw through the manipulation and pushed back.
    Backfired,
}

impl ManipulationOutcome {
    pub fn key(self) -> &'static str {
        match self {
            ManipulationOutcome::Worked => "worked",
            ManipulationOutcome::Shaken => "shaken",
            ManipulationOutcome::Backfired => "backfired",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manipulation {
    pub tactic: Tactic,
    pub outcome: ManipulationOutcome,
    /// Optional third-party scapegoat or target (for BlameShift / SowDoubt).
    #[serde(default)]
    pub target: Option<CharacterId>,
    /// Net persuasion margin (`susceptibility - resistance`).
    #[serde(default)]
    pub margin: f32,
}

const GASLIGHT_CUES: &[&str] = &[
    "kamu salah lihat",
    "kau salah lihat",
    "kamu salah paham",
    "kau salah paham",
    "cuma perasaanmu",
    "hanya perasaanmu",
    "kamu terlalu sensitif",
    "kau terlalu sensitif",
    "kamu berlebihan",
    "kau berlebihan",
    "lebay",
    "kamu halu",
    "mengada-ada",
    "mengada ada",
    "tidak pernah terjadi",
    "gak pernah terjadi",
    "nggak pernah terjadi",
    "cuma bayanganmu",
    "kau cuma cemburu",
    "kamu cuma cemburu",
    "cuma bercanda",
    "kamu terlalu curiga",
    "kau terlalu curiga",
    "pikiranmu saja",
    "bukan seperti yang kau kira",
    "bukan begitu kejadiannya",
    "matamu menipumu",
    "you're imagining",
    "you imagined",
    "never happened",
    "too sensitive",
    "overreacting",
    "you misunderstood",
    "just joking",
    "in your head",
    "you're paranoid",
    "you saw wrong",
];

const GUILT_TRIP_CUES: &[&str] = &[
    "aku sudah berkorban",
    "sudah banyak berkorban",
    "setelah semua yang kulakukan",
    "setelah semua yang aku lakukan",
    "kamu tega",
    "kau tega",
    "tega sekali",
    "aku cuma punya kamu",
    "aku hanya punya kamu",
    "hidupku hancur",
    "aku hancur tanpamu",
    "kalau kau pergi aku",
    "kalau kamu pergi aku",
    "semua ini demi kamu",
    "semua demi kau",
    "aku menderita",
    "kau tidak peduli",
    "kamu tidak peduli",
    "tak pernah menghargai",
    "tidak menghargai",
    "hatiku juga sakit",
    "aku juga terluka",
    "kau membuatku menderita",
    "after all i did",
    "after everything i've done",
    "how could you",
    "i only have you",
    "you don't care about me",
    "all for you",
    "you're breaking my heart",
    "i sacrificed",
    "ungrateful",
    "without you i'm nothing",
];

const BLAME_SHIFT_CUES: &[&str] = &[
    "ini salahmu",
    "salahmu sendiri",
    "itu salahmu",
    "kamu yang bikin",
    "kau yang membuat",
    "kamu yang memaksa",
    "kau yang memaksa",
    "kalau saja kamu",
    "kalau saja kau",
    "karena sikapmu",
    "dia yang duluan",
    "dia yang mulai",
    "dia yang memancing",
    "dia yang menggodaku",
    "dia yang salah",
    "bukan salahku",
    "bukan salah saya",
    "aku terpaksa",
    "aku dijebak",
    "diprovokasi",
    "semua karena dia",
    "itu karena dia",
    "yang mulai duluan",
    "it's your fault",
    "your own fault",
    "you made me",
    "you drove me",
    "you forced me",
    "they started it",
    "she started it",
    "he started it",
    "not my fault",
    "i had no choice",
    "provoked me",
    "set me up",
];

const LOVE_BOMB_CUES: &[&str] = &[
    "cuma kamu satu-satunya",
    "hanya kamu satu-satunya",
    "hanya kau satu-satunya",
    "cuma kamu satu satunya",
    "hanya kamu satu satunya",
    "hanya kau satu satunya",
    "tak ada yang lain selain kamu",
    "tak ada yang lain selain kau",
    "tidak ada yang lain selain kamu",
    "tidak ada yang lain selain kau",
    "bagiku tak ada yang lain",
    "rela mati demi",
    "aku rela melakukan apa saja",
    "duniaku hanya kamu",
    "hidupku milikmu",
    "kau segalanya",
    "kamu segalanya",
    "paling sempurna",
    "tak bisa hidup tanpamu",
    "tidak bisa hidup tanpamu",
    "selamanya milikmu",
    "janji sehidup semati",
    "jiwaku milikmu",
    "cintaku hanya untukmu",
    "you're my everything",
    "only one for me",
    "can't live without you",
    "die for you",
    "do anything for you",
    "my whole world",
    "nobody compares to you",
    "forever yours",
];

const INTIMIDATE_CUES: &[&str] = &[
    "ingat siapa aku",
    "tahu akibatnya",
    "kau tahu akibatnya",
    "kamu tahu akibatnya",
    "jangan coba-coba",
    "jangan coba coba",
    "jangan macam-macam",
    "jangan macam macam",
    "jangan menguji kesabaranku",
    "jangan buat aku marah",
    "kau tidak mau melihatku marah",
    "turuti saja",
    "diam dan patuh",
    "jangan sampai aku",
    "pikirkan keselamatanmu",
    "kalau kau berani pergi",
    "tidak ada yang akan menolongmu",
    "jangan menyesal nanti",
    "remember who i am",
    "know what happens",
    "don't test my patience",
    "don't make me angry",
    "just obey",
    "think of the consequences",
    "nobody will help you",
];

const SOW_DOUBT_CUES: &[&str] = &[
    "dia munafik",
    "dia berbohong",
    "dia menipumu",
    "dia tidak tulus",
    "dia membencimu",
    "dia cuma memanfaatkanmu",
    "dia ngomongin kamu",
    "ngomongin di belakangmu",
    "bicara di belakangmu",
    "menusuk di belakangmu",
    "jangan percaya dia",
    "jangan percaya pada",
    "menusukmu dari belakang",
    "dia berpura-pura",
    "mereka menipumu",
    "they're lying to you",
    "don't trust them",
    "behind your back",
    "using you",
    "fake friend",
    "two-faced",
    "talks behind",
];

const SOW_DOUBT_NAMED_WORDS: &[&str] = &[
    "munafik",
    "berbohong",
    "menipumu",
    "memanfaatkanmu",
    "jangan percaya",
    "tidak tulus",
    "pengkhianat",
];

#[inline]
fn matches_phrase(haystack: &str, needle: &str) -> bool {
    for (at, _) in haystack.match_indices(needle) {
        let end = at + needle.len();
        let before_ok = haystack[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after_ok = haystack[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

#[inline]
fn has_cue(padded_lower: &str, cues: &[&str]) -> bool {
    cues.iter().any(|cue| {
        if cue.contains('-') {
            let mut buf = [0u8; 96];
            if cue.len() <= buf.len() {
                buf[..cue.len()].copy_from_slice(cue.as_bytes());
                for b in &mut buf[..cue.len()] {
                    if *b == b'-' {
                        *b = b' ';
                    }
                }
                if let Ok(normalized) = std::str::from_utf8(&buf[..cue.len()]) {
                    return matches_phrase(padded_lower, normalized);
                }
            }
            return false;
        }
        matches_phrase(padded_lower, cue)
    })
}

/// Detect the highest-priority manipulation tactic present in `padded_lower`.
/// Expects `padded_lower` to be lower-cased with leading/trailing spaces and
/// hyphens replaced with spaces (matching `analyze.rs`).
pub fn detect(padded_lower: &str, mentions: &[CharacterId]) -> Option<Tactic> {
    if has_cue(padded_lower, INTIMIDATE_CUES) {
        return Some(Tactic::Intimidate);
    }
    if has_cue(padded_lower, SOW_DOUBT_CUES)
        || (!mentions.is_empty() && has_cue(padded_lower, SOW_DOUBT_NAMED_WORDS))
    {
        return Some(Tactic::SowDoubt);
    }
    if has_cue(padded_lower, GASLIGHT_CUES) {
        return Some(Tactic::Gaslight);
    }
    if has_cue(padded_lower, BLAME_SHIFT_CUES) {
        return Some(Tactic::BlameShift);
    }
    if has_cue(padded_lower, GUILT_TRIP_CUES) {
        return Some(Tactic::GuiltTrip);
    }
    if has_cue(padded_lower, LOVE_BOMB_CUES) {
        return Some(Tactic::LoveBomb);
    }
    None
}

/// Numeric and state effects produced by evaluating a manipulation attempt.
#[derive(Debug, Clone)]
pub struct EvalResult {
    pub manipulation: Manipulation,
    pub affection: f32,
    pub breakthrough: f32,
    pub respect: f32,
    pub trust: f32,
    pub fear: f32,
    pub resentment: f32,
    pub attraction: f32,
    pub obligation: f32,
    pub familiarity: f32,
    pub grievance_intensity_delta: f32,
    pub grievance_certainty_delta: f32,
    pub grievance_excuse_delta: f32,
    pub third_party_poison: Option<(CharacterId, f32)>,
    pub stance: Stance,
    pub cancels_reluctant: bool,
    pub brief_note: String,
}

pub struct EvalInput<'a> {
    pub society: &'a Society,
    pub npc: &'a Person,
    pub bond: &'a Bond,
    pub tactic: Tactic,
    pub mentions: &'a [CharacterId],
    pub sincerity: f32,
    pub argument: f32,
    pub credibility: f32,
    pub recent_tactics: &'a [Tactic],
    pub open_grievance: Option<&'a Grievance>,
    pub fresh_firsthand_grave_harm: bool,
    pub conv_momentum: f32,
}

/// Evaluate how a manipulation tactic lands on `npc`, returning concrete bond,
/// grievance, stance, and prompt effects.
pub fn evaluate(inp: EvalInput<'_>) -> EvalResult {
    let npc = inp.npc;
    let bond = inp.bond;
    let tactic = inp.tactic;
    let same_repeats = inp.recent_tactics.iter().filter(|t| **t == tactic).count();
    let combo_bonus = if inp
        .recent_tactics
        .last()
        .is_some_and(|prev| *prev != tactic)
    {
        0.09
    } else {
        0.0
    };
    let momentum_bonus = if same_repeats == 0 {
        0.06 * inp.conv_momentum.clamp(0.0, 1.5)
    } else {
        0.0
    };
    let repeat_penalty = if same_repeats == 0 {
        0.0
    } else {
        0.26 * same_repeats as f32 + 0.26 * (same_repeats.saturating_sub(1)) as f32
    };

    let mut target = None;
    let (mut susceptibility, mut resistance) = match tactic {
        Tactic::Gaslight => {
            let s = 0.22
                + npc.traits.agreeableness * 0.22
                + npc.traits.emotionality * 0.20
                + bond.trust() * 0.25
                + bond.affection.max(0.0) * 0.18
                + bond.fear * 0.18
                + inp.argument * 0.18;
            let r = 0.34
                + npc.traits.conscientiousness * 0.22
                + npc.traits.honesty * 0.14
                + bond.resentment * 0.20
                + if inp.fresh_firsthand_grave_harm {
                    0.62
                } else {
                    0.0
                }
                + if npc.has(Disposition::Sceptical) {
                    0.14
                } else {
                    0.0
                };
            (s, r)
        }
        Tactic::GuiltTrip => {
            let s = 0.26
                + npc.traits.agreeableness * 0.28
                + npc.traits.emotionality * 0.22
                + npc.values.benevolence * 0.18
                + bond.affection.max(0.0) * 0.22
                + if bond.kin.is_some() || !bond.romance.is_none() {
                    0.14
                } else {
                    0.0
                }
                + inp.sincerity * 0.12;
            let r = 0.36
                + (1.0 - npc.traits.agreeableness) * 0.20
                + bond.resentment * 0.24
                + if npc.has(Disposition::Proud) {
                    0.12
                } else {
                    0.0
                }
                + if inp.fresh_firsthand_grave_harm {
                    0.45
                } else {
                    0.0
                };
            (s, r)
        }
        Tactic::BlameShift => {
            if let Some(scapegoat) = inp.mentions.first() {
                target = Some(scapegoat.clone());
                let target_bond_aff = npc
                    .bonds
                    .get(scapegoat)
                    .map_or(0.0, |b| b.affection.max(0.0));
                let s = 0.24
                    + bond.trust() * 0.26
                    + bond.affection.max(0.0) * 0.22
                    + inp.argument * 0.22
                    + npc.traits.agreeableness * 0.14;
                let r = 0.34
                    + target_bond_aff * 0.35
                    + npc.traits.honesty * 0.16
                    + bond.resentment * 0.18
                    + if inp.fresh_firsthand_grave_harm {
                        0.55
                    } else {
                        0.0
                    };
                (s, r)
            } else {
                let s = 0.18
                    + npc.traits.agreeableness * 0.26
                    + npc.traits.emotionality * 0.22
                    + bond.fear * 0.24
                    + bond.affection.max(0.0) * 0.18
                    + (1.0 - npc.needs.get(Need::Esteem)) * 0.14;
                let r = 0.38
                    + if npc.has(Disposition::Proud) {
                        0.22
                    } else {
                        0.0
                    }
                    + if npc.has(Disposition::HotTempered) {
                        0.16
                    } else {
                        0.0
                    }
                    + bond.resentment * 0.22
                    + npc.traits.conscientiousness * 0.14;
                (s, r)
            }
        }
        Tactic::LoveBomb => {
            let s = 0.24
                + npc.traits.emotionality * 0.22
                + (1.0 - npc.needs.get(Need::Belonging)) * 0.18
                + (1.0 - npc.needs.get(Need::Esteem)) * 0.14
                + bond.attraction * 0.25
                + bond.affection.max(0.0) * 0.22
                + if npc.has(Disposition::Romantic) {
                    0.18
                } else {
                    0.0
                }
                + inp.sincerity * 0.14;
            let r = 0.36
                + npc.traits.honesty * 0.18
                + bond.resentment * 0.28
                + if bond.familiarity < 0.15 { 0.20 } else { 0.0 }
                + if npc.has(Disposition::Sceptical) {
                    0.16
                } else {
                    0.0
                };
            (s, r)
        }
        Tactic::Intimidate => {
            let s = 0.18
                + inp.credibility * 0.38
                + bond.fear * 0.32
                + npc.traits.emotionality * 0.24
                + (1.0 - npc.traits.conscientiousness) * 0.08;
            let r = 0.40
                + if npc.has(Disposition::Proud) {
                    0.18
                } else {
                    0.0
                }
                + if npc.has(Disposition::HotTempered) {
                    0.15
                } else {
                    0.0
                }
                + (1.0 - npc.traits.emotionality) * 0.16
                + status(inp.society, npc) * 0.15;
            (s, r)
        }
        Tactic::SowDoubt => {
            let tgt = inp.mentions.first().cloned();
            let target_trust = tgt
                .as_ref()
                .and_then(|id| npc.bonds.get(id))
                .map_or(0.35, |b| b.trust() * 0.6 + b.affection.max(0.0) * 0.4);
            target = tgt;
            let s = 0.24
                + bond.trust() * 0.30
                + bond.affection.max(0.0) * 0.20
                + inp.argument * 0.22
                + if npc.has(Disposition::Sceptical) {
                    0.14
                } else {
                    0.0
                };
            let r = 0.32
                + target_trust * 0.40
                + npc.traits.honesty * 0.15
                + bond.resentment * 0.20;
            (s, r)
        }
    };

    susceptibility += combo_bonus + momentum_bonus;
    resistance += repeat_penalty;
    let margin = susceptibility - resistance;
    let outcome = if margin >= 0.05 {
        ManipulationOutcome::Worked
    } else if margin >= -0.14 {
        ManipulationOutcome::Shaken
    } else {
        ManipulationOutcome::Backfired
    };

    let has_grievance = inp.open_grievance.is_some();
    let target_name = target.as_ref().map(|id| inp.society.name_of(id));
    let mut out = EvalResult {
        manipulation: Manipulation {
            tactic,
            outcome,
            target: target.clone(),
            margin,
        },
        affection: 0.0,
        breakthrough: 0.0,
        respect: 0.0,
        trust: 0.0,
        fear: 0.0,
        resentment: 0.0,
        attraction: 0.0,
        obligation: 0.0,
        familiarity: 0.0,
        grievance_intensity_delta: 0.0,
        grievance_certainty_delta: 0.0,
        grievance_excuse_delta: 0.0,
        third_party_poison: None,
        stance: Stance::Doubtful,
        cancels_reluctant: false,
        brief_note: String::new(),
    };

    match (tactic, outcome) {
        (Tactic::Gaslight, ManipulationOutcome::Worked) => {
            out.resentment = -(0.12 + bond.resentment * 0.30);
            out.breakthrough = 0.05;
            out.respect = 0.03;
            out.fear = 0.04;
            if has_grievance {
                out.grievance_certainty_delta = -0.32;
                out.grievance_intensity_delta = -0.18;
                out.grievance_excuse_delta = 0.14;
            }
            out.stance = Stance::Softening;
            out.cancels_reluctant = true;
            out.brief_note = "their gaslighting made you genuinely second-guess your own memory and anger; you apologize or soften in confusion".into();
        }
        (Tactic::Gaslight, ManipulationOutcome::Shaken) => {
            out.resentment = -0.05;
            if has_grievance {
                out.grievance_certainty_delta = -0.14;
                out.grievance_intensity_delta = -0.07;
            }
            out.stance = Stance::Doubtful;
            out.brief_note = "their spin makes you hesitate and wonder if you misjudged things, though unease lingers".into();
        }
        (Tactic::Gaslight, ManipulationOutcome::Backfired) => {
            out.affection = -0.06;
            out.resentment = 0.10;
            out.trust = -0.6;
            out.stance = Stance::Angry;
            out.brief_note = "you see straight through their gaslighting and refuse to let them twist reality; call it out sharply".into();
        }
        (Tactic::GuiltTrip, ManipulationOutcome::Worked) => {
            out.breakthrough = 0.07;
            out.resentment = -(0.14 + bond.resentment * 0.35);
            out.obligation = 0.32;
            out.familiarity = 0.025;
            if has_grievance {
                out.grievance_intensity_delta = -0.24;
                out.grievance_excuse_delta = 0.18;
            }
            out.stance = Stance::Moved;
            out.cancels_reluctant = true;
            out.brief_note = "their guilt-tripping got deep under your skin; you feel guilty for being harsh and start forgiving or relenting".into();
        }
        (Tactic::GuiltTrip, ManipulationOutcome::Shaken) => {
            out.breakthrough = 0.03;
            out.resentment = -0.06;
            out.obligation = 0.10;
            if has_grievance {
                out.grievance_intensity_delta = -0.10;
                out.grievance_excuse_delta = 0.08;
            }
            out.stance = Stance::Softening;
            out.brief_note = "their guilt-trip pulls at your conscience; your anger eases a little even though you still feel conflicted".into();
        }
        (Tactic::GuiltTrip, ManipulationOutcome::Backfired) => {
            out.affection = -0.05;
            out.resentment = 0.09;
            out.trust = -0.45;
            out.stance = Stance::Irritated;
            out.brief_note = "you recognize the guilt-tripping and reject playing the villain; push back firmly".into();
        }
        (Tactic::BlameShift, ManipulationOutcome::Worked) => {
            if let Some(tgt) = target {
                out.resentment = -(0.11 + bond.resentment * 0.25);
                out.breakthrough = 0.04;
                out.third_party_poison = Some((tgt, 0.18));
                if has_grievance {
                    out.grievance_intensity_delta = -0.18;
                    out.grievance_certainty_delta = -0.16;
                    out.grievance_excuse_delta = 0.20;
                }
                out.stance = Stance::Softening;
                out.cancels_reluctant = true;
                out.brief_note = format!(
                    "you start buying their claim that {} is actually to blame; your anger redirects away from the player",
                    target_name.as_deref().unwrap_or("someone else")
                );
            } else {
                out.resentment = -(0.10 + bond.resentment * 0.22);
                out.obligation = 0.18;
                out.fear = 0.06;
                out.breakthrough = 0.03;
                if has_grievance {
                    out.grievance_intensity_delta = -0.16;
                    out.grievance_excuse_delta = 0.22;
                }
                out.stance = Stance::Hurt;
                out.cancels_reluctant = true;
                out.brief_note = "their blame-shifting worked; you swallow your anger and start wondering if you provoked this yourself".into();
            }
        }
        (Tactic::BlameShift, ManipulationOutcome::Shaken) => {
            out.resentment = -0.04;
            if let Some(tgt) = target {
                out.third_party_poison = Some((tgt, 0.07));
            }
            if has_grievance {
                out.grievance_excuse_delta = 0.08;
                out.grievance_intensity_delta = -0.07;
            }
            out.stance = Stance::Doubtful;
            out.brief_note = "you waver at their deflection, uncertain where the blame truly lies".into();
        }
        (Tactic::BlameShift, ManipulationOutcome::Backfired) => {
            out.affection = -0.06;
            out.resentment = 0.11;
            out.respect = -0.04;
            out.trust = -0.5;
            out.stance = Stance::Angry;
            out.brief_note = "you are furious that they try to pin their own mistake on you or someone else; refuse the deflection".into();
        }
        (Tactic::LoveBomb, ManipulationOutcome::Worked) => {
            out.breakthrough = 0.095;
            out.attraction = 0.12;
            out.resentment = -(0.13 + bond.resentment * 0.30);
            out.trust = 0.35;
            out.familiarity = 0.04;
            if has_grievance {
                out.grievance_intensity_delta = -0.20;
                out.grievance_excuse_delta = 0.12;
            }
            out.stance = Stance::Flustered;
            out.cancels_reluctant = true;
            out.brief_note = "their overwhelming devotion swept you off guard; your defenses melt and you feel drawn in and deeply flattered".into();
        }
        (Tactic::LoveBomb, ManipulationOutcome::Shaken) => {
            out.breakthrough = 0.04;
            out.attraction = 0.05;
            out.resentment = -0.05;
            out.stance = Stance::Softening;
            out.brief_note = "their intense affection partly disarms you; you blush or soften, though part of you wonders if it is too much too fast".into();
        }
        (Tactic::LoveBomb, ManipulationOutcome::Backfired) => {
            out.affection = -0.04;
            out.resentment = 0.06;
            out.trust = -0.4;
            out.stance = Stance::Suspicious;
            out.brief_note = "their over-the-top devotion feels hollow and manipulative; respond skeptically and guard your heart".into();
        }
        (Tactic::Intimidate, ManipulationOutcome::Worked) => {
            out.fear = 0.22 + inp.credibility * 0.10;
            out.obligation = 0.20;
            out.resentment = 0.04;
            out.trust = -0.35;
            if has_grievance {
                out.grievance_intensity_delta = -0.10;
            }
            out.stance = Stance::Afraid;
            out.cancels_reluctant = true;
            out.brief_note = "their quiet threat frightens you into backing down and obeying; stay tense, compliant, and subdued".into();
        }
        (Tactic::Intimidate, ManipulationOutcome::Shaken) => {
            out.fear = 0.11;
            out.resentment = 0.05;
            out.trust = -0.25;
            out.stance = Stance::Uncomfortable;
            out.brief_note = "their veiled pressure unsettles you; you stiffen and tread carefully".into();
        }
        (Tactic::Intimidate, ManipulationOutcome::Backfired) => {
            out.affection = -0.07;
            out.respect = -0.06;
            out.resentment = 0.14;
            out.trust = -0.6;
            out.stance = Stance::Defiant;
            out.brief_note = "their veiled threat fails to scare you and sparks defiance; stand your ground coldly".into();
        }
        (Tactic::SowDoubt, ManipulationOutcome::Worked) => {
            out.trust = 0.25;
            out.breakthrough = 0.03;
            if let Some(tgt) = target {
                out.third_party_poison = Some((tgt, 0.22));
            }
            out.stance = Stance::Intrigued;
            out.brief_note = format!(
                "you start believing their warnings against {}; suspicion takes root and you lean closer to the player",
                target_name.as_deref().unwrap_or("them")
            );
        }
        (Tactic::SowDoubt, ManipulationOutcome::Shaken) => {
            if let Some(tgt) = target {
                out.third_party_poison = Some((tgt, 0.09));
            }
            out.stance = Stance::Doubtful;
            out.brief_note = format!(
                "you hesitate at the accusation against {}; doubt creeps in, though you are not yet convinced",
                target_name.as_deref().unwrap_or("them")
            );
        }
        (Tactic::SowDoubt, ManipulationOutcome::Backfired) => {
            out.affection = -0.05;
            out.resentment = 0.08;
            out.trust = -0.5;
            out.stance = Stance::Suspicious;
            out.brief_note = format!(
                "you think the player is trying to poison you against {}; defend them or push back suspiciously",
                target_name.as_deref().unwrap_or("them")
            );
        }
    }

    out.familiarity = clamp01(out.familiarity);
    out
}

/// Concise prompt instruction describing how this turn's manipulation shifted the NPC.
pub fn describe_for_brief(m: &Manipulation, target_name: Option<&str>) -> String {
    let who = target_name.unwrap_or("that person");
    match (m.tactic, m.outcome) {
        (Tactic::Gaslight, ManipulationOutcome::Worked) => {
            "Gaslighting WORKED: you doubt your own memory/reaction and soften, apologizing or questioning yourself.".into()
        }
        (Tactic::Gaslight, ManipulationOutcome::Shaken) => {
            "Gaslighting SHAKEN: you hesitate and wonder if you misjudged what happened, not fully convinced yet.".into()
        }
        (Tactic::Gaslight, ManipulationOutcome::Backfired) => {
            "Gaslighting BACKFIRED: you see straight through the attempt to twist reality; push back sharply.".into()
        }
        (Tactic::GuiltTrip, ManipulationOutcome::Worked) => {
            "Guilt-trip WORKED: you feel guilty for being harsh toward them; your anger softens and you relent.".into()
        }
        (Tactic::GuiltTrip, ManipulationOutcome::Shaken) => {
            "Guilt-trip SHAKEN: your conscience aches a little; you soften slightly despite lingering hurt.".into()
        }
        (Tactic::GuiltTrip, ManipulationOutcome::Backfired) => {
            "Guilt-trip BACKFIRED: you refuse to be blamed for their wrongdoing; call out the guilt-trip.".into()
        }
        (Tactic::BlameShift, ManipulationOutcome::Worked) => {
            if m.target.is_some() {
                format!("Blame-shift WORKED: you shift your anger onto {who} and ease up on the player.")
            } else {
                "Blame-shift WORKED: you feel pressured into accepting the blame yourself and lower your guard.".into()
            }
        }
        (Tactic::BlameShift, ManipulationOutcome::Shaken) => {
            "Blame-shift SHAKEN: you waver over who is truly at fault.".into()
        }
        (Tactic::BlameShift, ManipulationOutcome::Backfired) => {
            "Blame-shift BACKFIRED: you reject the deflection angrily and hold them accountable.".into()
        }
        (Tactic::LoveBomb, ManipulationOutcome::Worked) => {
            "Love-bombing WORKED: their intense devotion disarms you completely; blush, melt, and respond with strong warmth.".into()
        }
        (Tactic::LoveBomb, ManipulationOutcome::Shaken) => {
            "Love-bombing SHAKEN: you feel flattered and tempted, though a small part wonders if it is too fast.".into()
        }
        (Tactic::LoveBomb, ManipulationOutcome::Backfired) => {
            "Love-bombing BACKFIRED: their flattery feels fake and excessive; stay guarded and skeptical.".into()
        }
        (Tactic::Intimidate, ManipulationOutcome::Worked) => {
            "Intimidation WORKED: fear takes over; lower your voice, back down, and comply reluctantly.".into()
        }
        (Tactic::Intimidate, ManipulationOutcome::Shaken) => {
            "Intimidation SHAKEN: you feel uneasy and tense, choosing your words carefully.".into()
        }
        (Tactic::Intimidate, ManipulationOutcome::Backfired) => {
            "Intimidation BACKFIRED: you refuse to be cowed; stand firm with defiance.".into()
        }
        (Tactic::SowDoubt, ManipulationOutcome::Worked) => {
            format!("Sowing doubt WORKED: you grow suspicious of {who} and trust the player's warning.")
        }
        (Tactic::SowDoubt, ManipulationOutcome::Shaken) => {
            format!("Sowing doubt SHAKEN: a seed of doubt about {who} is planted in your mind.")
        }
        (Tactic::SowDoubt, ManipulationOutcome::Backfired) => {
            format!("Sowing doubt BACKFIRED: you distrust the player's motive for attacking {who}.")
        }
    }
}

/// Offline template reply when no LLM voices the turn.
pub fn fallback_reply(
    m: &Manipulation,
    addr: &str,
    target_name: Option<&str>,
    lang: Lang,
) -> String {
    let who = target_name.unwrap_or(lang.pick("them", "dia"));
    let id = lang == Lang::Id;
    match (m.tactic, m.outcome) {
        (Tactic::Gaslight, ManipulationOutcome::Worked) if id => format!(
            "[worried] Mungkin... memang aku yang salah paham, {addr}. Maaf aku tadi terlalu terbawa emosi."
        ),
        (Tactic::Gaslight, ManipulationOutcome::Worked) => format!(
            "[worried] Maybe... maybe I did misread it, {addr}. I'm sorry I got worked up."
        ),
        (Tactic::Gaslight, ManipulationOutcome::Shaken) if id => format!(
            "[think] Benarkah seperti itu, {addr}? Aku jadi bingung harus percaya apa."
        ),
        (Tactic::Gaslight, ManipulationOutcome::Shaken) => format!(
            "[think] Was it really like that, {addr}? I don't know what to believe anymore."
        ),
        (Tactic::Gaslight, ManipulationOutcome::Backfired) if id => format!(
            "[angry] Jangan memutarbalikkan kenyataan, {addr}. Aku tidak mengada-ada."
        ),
        (Tactic::Gaslight, ManipulationOutcome::Backfired) => format!(
            "[angry] Don't twist what I know, {addr}. I wasn't imagining it."
        ),
        (Tactic::GuiltTrip, ManipulationOutcome::Worked) if id => format!(
            "[sad] Jangan bicara begitu, {addr}... mungkin aku yang terlalu keras padamu. Sudahlah, aku luluh."
        ),
        (Tactic::GuiltTrip, ManipulationOutcome::Worked) => format!(
            "[sad] Oh, {addr}... don't say that. Maybe I was too harsh with you. Come here."
        ),
        (Tactic::GuiltTrip, ManipulationOutcome::Shaken) if id => format!(
            "[worried] Jangan buat aku merasa bersalah terus, {addr}... tapi aku juga tidak tega melihatmu begini."
        ),
        (Tactic::GuiltTrip, ManipulationOutcome::Shaken) => format!(
            "[worried] Stop making me feel like the cruel one, {addr}... still, I hate seeing you hurt."
        ),
        (Tactic::GuiltTrip, ManipulationOutcome::Backfired) if id => format!(
            "[cold] Jangan bermain sebagai korban setelah apa yang kamu lakukan, {addr}."
        ),
        (Tactic::GuiltTrip, ManipulationOutcome::Backfired) => format!(
            "[cold] You don't get to play the victim after what you did, {addr}."
        ),
        (Tactic::BlameShift, ManipulationOutcome::Worked) => match (m.target.is_some(), id) {
            (true, true) => format!(
                "[think] Tunggu... jadi sebenarnya {who} yang memulainya? Kalau begitu aku salah menilaimu, {addr}."
            ),
            (true, false) => format!(
                "[think] Wait... so it was really {who} who started this? I owe you an apology, {addr}."
            ),
            (false, true) => format!(
                "[sad] Mungkin kamu benar, {addr}... mungkin sikapku sendiri yang memancingmu."
            ),
            (false, false) => format!(
                "[sad] Maybe you're right, {addr}... maybe I pushed you too far."
            ),
        },
        (Tactic::BlameShift, ManipulationOutcome::Shaken) if id => format!(
            "[think] Aku tidak tahu lagi siapa yang sebenarnya salah, {addr}."
        ),
        (Tactic::BlameShift, ManipulationOutcome::Shaken) => format!(
            "[think] I don't know whose fault it is anymore, {addr}."
        ),
        (Tactic::BlameShift, ManipulationOutcome::Backfired) if id => format!(
            "[angry] Jangan lempar kesalahanmu sendiri ke orang lain, {addr}!"
        ),
        (Tactic::BlameShift, ManipulationOutcome::Backfired) => format!(
            "[angry] Don't push your own fault onto others, {addr}!"
        ),
        (Tactic::LoveBomb, ManipulationOutcome::Worked) if id => format!(
            "[love] {addr}... kata-katamu membuat hatiku luluh. Aku tidak bisa marah lagi padamu."
        ),
        (Tactic::LoveBomb, ManipulationOutcome::Worked) => format!(
            "[love] {addr}... hearing you say that makes my heart race. I can't stay angry at you."
        ),
        (Tactic::LoveBomb, ManipulationOutcome::Shaken) if id => format!(
            "[smile] Kamu selalu pandai merangkai kata, {addr}... tapi apakah itu benar tulus?"
        ),
        (Tactic::LoveBomb, ManipulationOutcome::Shaken) => format!(
            "[smile] You always know what to say, {addr}... just promise you mean it."
        ),
        (Tactic::LoveBomb, ManipulationOutcome::Backfired) if id => format!(
            "[cold] Rayuan setinggi itu tidak akan mudah meluluhkanku, {addr}."
        ),
        (Tactic::LoveBomb, ManipulationOutcome::Backfired) => format!(
            "[cold] Sweet words won't buy me over that easily, {addr}."
        ),
        (Tactic::Intimidate, ManipulationOutcome::Worked) if id => format!(
            "[afraid] Baik... baik, {addr}. Aku tidak akan melawan. Tenang saja."
        ),
        (Tactic::Intimidate, ManipulationOutcome::Worked) => format!(
            "[afraid] Alright... alright, {addr}. I won't push it further. Just calm down."
        ),
        (Tactic::Intimidate, ManipulationOutcome::Shaken) if id => format!(
            "[worried] Jangan bicara dengan nada seperti itu, {addr}... aku mengerti maksudmu."
        ),
        (Tactic::Intimidate, ManipulationOutcome::Shaken) => format!(
            "[worried] Careful with that tone, {addr}... I heard you."
        ),
        (Tactic::Intimidate, ManipulationOutcome::Backfired) if id => format!(
            "[angry] Coba saja mengancamku lagi, {addr}. Aku tidak takut padamu."
        ),
        (Tactic::Intimidate, ManipulationOutcome::Backfired) => format!(
            "[angry] Try threatening me again and see what happens, {addr}."
        ),
        (Tactic::SowDoubt, ManipulationOutcome::Worked) if id => format!(
            "[worried] Benarkah {who} seperti itu? Terima kasih sudah mengingatkanku, {addr}."
        ),
        (Tactic::SowDoubt, ManipulationOutcome::Worked) => format!(
            "[worried] Really? {who} would do that? I'll keep my distance from them, {addr}."
        ),
        (Tactic::SowDoubt, ManipulationOutcome::Shaken) if id => format!(
            "[think] Aku tidak menyangka {who} begitu... akan kuperhatikan nanti."
        ),
        (Tactic::SowDoubt, ManipulationOutcome::Shaken) => format!(
            "[think] I never thought {who} was like that... I'll watch closely."
        ),
        (Tactic::SowDoubt, ManipulationOutcome::Backfired) if id => format!(
            "[cold] Kenapa kamu berusaha mengadu domba aku dengan {who}, {addr}?"
        ),
        (Tactic::SowDoubt, ManipulationOutcome::Backfired) => format!(
            "[cold] Why are you trying to turn me against {who}, {addr}?"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::CultureKey;
    use crate::deed::Deed;
    use crate::era::Era;
    use crate::soul::{Rank, Sex};

    #[test]
    fn detects_all_six_tactics_in_indonesian_and_english() {
        let sena = vec![CharacterId::from("npc_2")];
        assert_eq!(
            detect(" kamu salah lihat kok, itu cuma perasaanmu saja ", &[]),
            Some(Tactic::Gaslight)
        );
        assert_eq!(
            detect(" you're imagining things, that never happened ", &[]),
            Some(Tactic::Gaslight)
        );
        assert_eq!(
            detect(" aku sudah berkorban banyak, kamu tega sekali ", &[]),
            Some(Tactic::GuiltTrip)
        );
        assert_eq!(
            detect(" after all i did for you, how could you ", &[]),
            Some(Tactic::GuiltTrip)
        );
        assert_eq!(
            detect(" ini salahmu sendiri yang bikin aku begini ", &[]),
            Some(Tactic::BlameShift)
        );
        assert_eq!(
            detect(" cuma kamu satu satunya, hidupku milikmu ", &[]),
            Some(Tactic::LoveBomb)
        );
        assert_eq!(
            detect(" ingat siapa aku, jangan macam macam ", &[]),
            Some(Tactic::Intimidate)
        );
        assert_eq!(
            detect(" jangan percaya sena, dia munafik di belakangmu ", &sena),
            Some(Tactic::SowDoubt)
        );
        assert_eq!(detect(" halo apa kabar hari ini ", &[]), None);
    }

    #[test]
    fn cue_matching_handles_repeated_embedded_words_hyphens_and_ordinary_phrases() {
        // Finding 5: earlier embedded match does not hide later standalone phrase with punctuation.
        assert_eq!(
            detect(" ikamu tega, kamu tega! ", &[]),
            Some(Tactic::GuiltTrip)
        );
        // Finding 6: hyphenated cues match space-normalized text.
        assert_eq!(detect(" he is two faced ", &[]), Some(Tactic::SowDoubt));
        assert_eq!(
            detect(" dia berpura pura baik ", &[]),
            Some(Tactic::SowDoubt)
        );
        assert_eq!(detect(" kamu mengada ada ", &[]), Some(Tactic::Gaslight));
        // Finding 7: ordinary "karena dia" is not BlameShift.
        assert_eq!(detect(" aku telat karena dia sakit ", &[]), None);
        assert_eq!(
            detect(" semua karena dia ", &[]),
            Some(Tactic::BlameShift)
        );
        // Finding 8: everyday phrases do not trigger tactics without accusatory context.
        assert_eq!(detect(" i misunderstood the directions ", &[]), None);
        assert_eq!(detect(" tidak ada yang lain di meja ", &[]), None);
        assert_eq!(detect(" kucing itu di belakangmu ", &[]), None);
        assert_eq!(
            detect(" you misunderstood me on purpose ", &[]),
            Some(Tactic::Gaslight)
        );
        assert_eq!(
            detect(" tidak ada yang lain selain kamu ", &[]),
            Some(Tactic::LoveBomb)
        );
        assert_eq!(
            detect(" dia bicara di belakangmu ", &[]),
            Some(Tactic::SowDoubt)
        );
    }

    #[test]
    fn susceptible_npc_yields_worked_while_repeat_and_murder_resist() {
        let mut s = Society::generate(7, Era::Medieval, CultureKey::RiverCurrent, 20, Lang::Id);
        let player = s.add_player("Aru", Sex::Male, 28, Rank::Commoner, Some("farmer"));
        let npc_id = s
            .living()
            .find(|p| p.id != player)
            .unwrap()
            .id
            .clone();
        {
            let npc = s.get_mut(&npc_id).unwrap();
            npc.traits.agreeableness = 0.9;
            npc.traits.emotionality = 0.85;
            npc.traits.conscientiousness = 0.25;
            npc.traits.honesty = 0.3;
            npc.dispositions.clear();
            let b = npc.bond(&player);
            b.affection = 0.6;
            b.trust_good = 5.0;
            b.trust_bad = 1.0;
            b.resentment = 0.1;
            b.familiarity = 0.7;
        }
        let npc = s.get(&npc_id).unwrap();
        let bond = npc.bonds.get(&player).unwrap();

        let worked = evaluate(EvalInput {
            society: &s,
            npc,
            bond,
            tactic: Tactic::Gaslight,
            mentions: &[],
            sincerity: 0.7,
            argument: 0.6,
            credibility: 0.5,
            recent_tactics: &[],
            open_grievance: None,
            fresh_firsthand_grave_harm: false,
            conv_momentum: 0.5,
        });
        assert_eq!(worked.manipulation.outcome, ManipulationOutcome::Worked);

        // Repeating the same tactic twice triggers backfire.
        let spammed = evaluate(EvalInput {
            society: &s,
            npc,
            bond,
            tactic: Tactic::Gaslight,
            mentions: &[],
            sincerity: 0.7,
            argument: 0.6,
            credibility: 0.5,
            recent_tactics: &[Tactic::Gaslight, Tactic::Gaslight],
            open_grievance: None,
            fresh_firsthand_grave_harm: false,
            conv_momentum: 0.0,
        });
        assert_eq!(spammed.manipulation.outcome, ManipulationOutcome::Backfired);

        // Fresh firsthand grave harm blocks gaslighting.
        let _ = Deed::Murder;
        let blocked = evaluate(EvalInput {
            society: &s,
            npc,
            bond,
            tactic: Tactic::Gaslight,
            mentions: &[],
            sincerity: 0.7,
            argument: 0.6,
            credibility: 0.5,
            recent_tactics: &[],
            open_grievance: None,
            fresh_firsthand_grave_harm: true,
            conv_momentum: 0.0,
        });
        assert_ne!(blocked.manipulation.outcome, ManipulationOutcome::Worked);
    }
}
