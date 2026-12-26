//! Grievances and moral deliberation. A wrong is never answered at once:
//! the person is first shaken, then questions what really happened and
//! whether it was deserved, broods, weighs every option against fear,
//! faith, custom and conscience, and only then commits to a response.
//! Physical revenge needs time, certainty, intensity and a conscience that
//! does not veto it, and is never aimed at a child.
use crate::deed::Deed;
use crate::era::{Era, Justice};
use crate::lang::Lang;
use crate::person::Person;
use crate::rand::{clamp01, roll};
use crate::rules::SoulRules;
use crate::soul::{Disposition, Emotion};
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Stage {
    Shock,
    Questioning,
    Brooding,
    Weighing,
    Committed,
    Resolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Response {
    Forgive,
    LetGo,
    Confront,
    Justice,
    Shun,
    Gossip,
    Sabotage,
    Conspire,
    Duel,
    Ambush,
    Flee,
}

impl Response {
    pub fn physical(self) -> bool {
        matches!(self, Response::Duel | Response::Ambush)
    }

    pub fn describe(self, lang: Lang) -> &'static str {
        match self {
            Response::Forgive => lang.pick("has chosen to forgive", "memilih memaafkan"),
            Response::LetGo => lang.pick(
                "has decided to swallow it and move on",
                "memutuskan menelan semuanya dan melanjutkan hidup",
            ),
            Response::Confront => lang.pick(
                "means to confront them face to face",
                "berniat menghadapinya langsung",
            ),
            Response::Justice => lang.pick(
                "means to bring it before the authorities",
                "berniat membawanya ke penguasa",
            ),
            Response::Shun => lang.pick("has cut them off", "memutus hubungan"),
            Response::Gossip => lang.pick(
                "is quietly turning people against them",
                "diam-diam membuat orang membenci mereka",
            ),
            Response::Sabotage => lang.pick(
                "is planning to ruin what they own",
                "berencana merusak milik mereka",
            ),
            Response::Conspire => lang.pick(
                "is gathering others against them",
                "mengumpulkan orang untuk melawan mereka",
            ),
            Response::Duel => lang.pick(
                "intends to challenge them openly",
                "berniat menantang mereka secara terbuka",
            ),
            Response::Ambush => lang.pick(
                "has resolved to make them pay in blood",
                "bertekad membuat mereka membayar dengan darah",
            ),
            Response::Flee => lang.pick("wants to get away from them", "ingin menjauh dari mereka"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grievance {
    pub against: CharacterId,
    /// Whose harm this is, when it was done to someone I love.
    pub victim: Option<CharacterId>,
    pub deed: Deed,
    pub stories: Vec<u64>,
    /// Damage felt, including through loved ones, `[0, 1]`.
    pub harm: f32,
    /// Moral weight by my own faith and custom, `[0, 1]`.
    pub wrong: f32,
    pub certainty: f32,
    /// Believed intent, 0 accident to 1 malice.
    pub intent: f32,
    /// How much it seems deserved or excusable, `[0, 1]`.
    pub excuse: f32,
    pub intensity: f32,
    pub stage: Stage,
    pub opened: i64,
    pub updated: i64,
    pub apologies: u8,
    pub amends: f32,
    pub response: Option<Response>,
    #[serde(default)]
    pub acted: bool,
}

impl Grievance {
    pub fn open(&self) -> bool {
        self.stage != Stage::Resolved
    }

    /// Raw pull toward answering the wrong.
    pub fn weight(&self) -> f32 {
        self.intensity * self.certainty * (1.0 - self.excuse * 0.7)
    }
}

/// What a person sets out to do about a grievance. The society resolves the
/// social ones itself; physical ones are handed to the game to play out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Intent {
    pub who: CharacterId,
    pub against: CharacterId,
    pub response: Response,
    pub day: i64,
}

/// Facts about the wider world a person weighs while deliberating.
pub struct Situation<'a> {
    pub day: i64,
    pub era: Era,
    pub rules: &'a SoulRules,
    pub seed: u64,
    pub offender_name: &'a str,
    pub victim_name: Option<&'a str>,
    pub offender_status: f32,
    pub offender_is_authority: bool,
    pub offender_is_child: bool,
    pub offender_alive: bool,
    /// Trust that the authorities would judge fairly, `[0, 1]`.
    pub justice_trust: f32,
    pub has_authority: bool,
    /// Evidence the victim's side wronged the offender first, `[0, 1]`.
    pub provoked: f32,
    /// Whether I only know this from what others said.
    pub hearsay_only: bool,
    pub self_is_adult: bool,
}

/// Open a grievance or feed an existing one with a new wrong.
#[allow(clippy::too_many_arguments)]
pub fn wronged(
    person: &mut Person,
    against: &CharacterId,
    victim: Option<CharacterId>,
    deed: Deed,
    story: u64,
    harm: f32,
    wrong: f32,
    certainty: f32,
    day: i64,
) {
    if &person.id == against || harm * wrong <= 0.0 {
        return;
    }
    let shock = harm * wrong;
    person.affect.feel(
        Emotion::Anger,
        shock * (1.2 - person.traits.agreeableness * 0.5),
    );
    if deed.spec().physical {
        person
            .affect
            .feel(Emotion::Fear, shock * person.traits.emotionality);
    }
    if deed == Deed::Murder && victim.is_some() {
        person.affect.feel(Emotion::Grief, harm);
    }
    if let Some(g) = person
        .grievances
        .iter_mut()
        .find(|g| &g.against == against && g.open())
    {
        if g.stories.contains(&story) {
            g.certainty = g.certainty.max(certainty);
            return;
        }
        g.stories.push(story);
        g.harm = clamp01(g.harm.max(harm) + harm * 0.3);
        g.wrong = g.wrong.max(wrong);
        g.certainty = g.certainty.max(certainty);
        g.intensity = clamp01(g.intensity + shock * 0.6);
        g.intent = clamp01(g.intent + 0.15);
        if deed.spec().harm > g.deed.spec().harm {
            g.deed = deed;
        }
        if g.stage >= Stage::Weighing {
            // A fresh wrong reopens the question instead of acting on reflex.
            g.stage = Stage::Brooding;
            g.response = None;
        }
        g.updated = day;
        return;
    }
    let prior = person.bonds.get(against).map_or(0.0, |b| b.resentment);
    person.grievances.push(Grievance {
        against: against.clone(),
        victim,
        deed,
        stories: vec![story],
        harm,
        wrong,
        certainty,
        intent: 0.5,
        excuse: 0.0,
        intensity: clamp01(shock * 0.8 + prior * 0.2),
        stage: Stage::Shock,
        opened: day,
        updated: day,
        apologies: 0,
        amends: 0.0,
        response: None,
        acted: false,
    });
}

/// An apology or amends offered for a grievance. Repeated apologies with
/// nothing behind them are worth less each time.
pub fn apology(g: &mut Grievance, sincerity: f32, amends: f32, forgiveness: f32) -> f32 {
    g.apologies = g.apologies.saturating_add(1);
    let worth = sincerity * 0.7f32.powi(g.apologies as i32 - 1);
    g.amends = clamp01(g.amends + amends);
    let relief = (worth * 0.35 + amends * 0.5) * (0.6 + forgiveness * 0.8);
    g.intensity = clamp01(g.intensity - relief);
    if g.intensity <= 0.12 || g.weight() <= 0.10 {
        g.stage = Stage::Resolved;
        g.response = Some(Response::Forgive);
    } else if g.stage == Stage::Committed && g.intensity < 0.3 {
        g.stage = Stage::Weighing;
        g.response = None;
    }
    relief
}

/// Apply a psychological or reparative shift directly to a grievance.
/// Returns `true` when this shift resolves the grievance.
pub fn manipulate_grievance(
    g: &mut Grievance,
    intensity_delta: f32,
    certainty_delta: f32,
    excuse_delta: f32,
) -> bool {
    if g.stage == Stage::Resolved {
        return false;
    }
    g.intensity = clamp01(g.intensity + intensity_delta);
    g.certainty = clamp01(g.certainty + certainty_delta);
    g.excuse = clamp01(g.excuse + excuse_delta);
    if g.intensity <= 0.12 || g.certainty <= 0.18 || g.weight() <= 0.10 {
        g.stage = Stage::Resolved;
        g.response = Some(Response::LetGo);
        true
    } else {
        if g.stage == Stage::Committed && g.intensity < 0.35 {
            g.stage = Stage::Weighing;
            g.response = None;
        }
        false
    }
}

fn names<'a>(sit: &'a Situation) -> (&'a str, &'a str) {
    (sit.offender_name, sit.victim_name.unwrap_or(""))
}

/// Advance one grievance by a day of reflection. Returns an intent once a
/// response is chosen.
pub fn deliberate(person: &mut Person, index: usize, sit: &Situation) -> Option<Intent> {
    let rules = sit.rules;
    let t = person.traits;
    let faith = crate::culture::faith(person.faith).tenets;
    let culture = crate::culture::culture(person.culture);
    let seed_key = crate::rand::hash_str(&person.id.0) ^ index as u64;
    let (who, victim) = names(sit);
    let days = sit.day - person.grievances[index].opened;
    let stage = person.grievances[index].stage;

    if !sit.offender_alive && stage < Stage::Resolved {
        let g = &mut person.grievances[index];
        g.stage = Stage::Resolved;
        g.response = Some(Response::LetGo);
        let (en, id) = (
            format!("{who} is dead. Whatever is owed, the grave keeps it now."),
            format!("{who} sudah mati. Apa pun utangnya, kuburlah yang menyimpannya sekarang."),
        );
        person.think(sit.day, en, id);
        return None;
    }

    match stage {
        Stage::Shock => {
            person.grievances[index].stage = Stage::Questioning;
            let deed = person.grievances[index].deed.spec().verb;
            let (en, id) = match sit.victim_name {
                Some(v) => (
                    format!("I cannot believe {who} {} {v}.", deed.en),
                    format!("Aku tak percaya {who} {} {v}.", deed.id),
                ),
                None => (
                    format!("{who} {} me. My hands are still shaking.", deed.en),
                    format!("{who} {} aku. Tanganku masih gemetar.", deed.id),
                ),
            };
            person.think(sit.day, en, id);
            None
        }
        Stage::Questioning => {
            let affection = person
                .bonds
                .get(&person.grievances[index].against)
                .map_or(0.0, |b| b.affection);
            let resentment = person
                .bonds
                .get(&person.grievances[index].against)
                .map_or(0.0, |b| b.resentment);
            let g = &mut person.grievances[index];
            // Hostile attribution: short tempers assume malice, warmth gives benefit of the doubt.
            g.intent = clamp01(
                0.35 + (1.0 - t.agreeableness) * 0.35 + t.emotionality * 0.1 + resentment * 0.3
                    - affection.max(0.0) * 0.35
                    + g.wrong * 0.2,
            );
            g.excuse = clamp01(sit.provoked * (0.4 + t.honesty * 0.4 + t.openness * 0.2));
            if sit.hearsay_only {
                g.certainty *= 0.97;
            }
            let question_days = 1 + (t.conscientiousness * 2.0 + t.openness) as i64;
            let (doubt_en, doubt_id) = if sit.hearsay_only && g.certainty < rules.certainty_to_act {
                (
                    format!(
                        "I only heard that {who} did it. Is it even true? I need to know before I do anything."
                    ),
                    format!(
                        "Aku cuma dengar kabar {who} pelakunya. Benarkah? Aku harus tahu dulu sebelum berbuat apa-apa."
                    ),
                )
            } else if g.excuse > 0.3 {
                match sit.victim_name {
                    Some(_) => (
                        format!(
                            "Did {victim} bring this on themself? They had wronged {who} before. Still..."
                        ),
                        format!(
                            "Apakah {victim} yang memulai? Dulu {victim} pernah menyakiti {who}. Tapi tetap saja..."
                        ),
                    ),
                    None => (
                        format!("Maybe I wronged {who} first. Does that make what they did right?"),
                        format!(
                            "Mungkin aku yang lebih dulu menyakiti {who}. Apakah itu membenarkan perbuatannya?"
                        ),
                    ),
                }
            } else if g.intent < 0.45 {
                (
                    format!("Perhaps {who} did not mean it to go so far. Or am I fooling myself?"),
                    format!(
                        "Mungkin {who} tidak bermaksud sejauh itu. Atau aku cuma membohongi diri sendiri?"
                    ),
                )
            } else {
                (
                    format!(
                        "{who} knew exactly what they were doing. What kind of person does that?"
                    ),
                    format!(
                        "{who} tahu betul apa yang dia lakukan. Orang macam apa yang tega begitu?"
                    ),
                )
            };
            if days >= question_days
                && (!sit.hearsay_only || g.certainty >= rules.certainty_to_act * 0.8)
            {
                g.stage = Stage::Brooding;
            }
            if sit.hearsay_only && days > 20 && g.certainty < rules.certainty_to_act * 0.8 {
                g.stage = Stage::Resolved;
                g.response = Some(Response::LetGo);
            }
            person.think(sit.day, doubt_en, doubt_id);
            None
        }
        Stage::Brooding => {
            let vengeful = person.has(Disposition::Vengeful) as u8 as f32;
            let g = &mut person.grievances[index];
            let fuel = (vengeful * 0.4
                + t.emotionality * 0.25
                + culture.honor * 0.25
                + faith.retribution * 0.2
                + g.intent * 0.2)
                * 0.05;
            let cool = (t.agreeableness * 0.3
                + faith.forgiveness * 0.35
                + g.excuse * 0.3
                + g.amends * 0.5)
                * 0.04
                + rules.grievance_fade;
            g.intensity = clamp01(g.intensity + fuel - cool);
            g.updated = sit.day;
            if g.intensity < rules.grievance_floor {
                g.stage = Stage::Resolved;
                g.response = Some(Response::LetGo);
                let (en, id) = (
                    format!("The anger at {who} has burned out. I am tired of carrying it."),
                    format!("Amarahku pada {who} sudah padam. Aku lelah memikulnya."),
                );
                person.think(sit.day, en, id);
                return None;
            }
            if days >= rules.min_deliberation_days {
                g.stage = Stage::Weighing;
            }
            let (en, id) = if g.intensity > 0.6 {
                (
                    format!("I keep seeing it again. {who} has not paid for it."),
                    format!("Kejadian itu terus terbayang. {who} belum menanggung akibatnya."),
                )
            } else {
                (
                    format!("What should I do about {who}? Should I let it go?"),
                    format!("Apa yang harus kulakukan terhadap {who}? Haruskah kurelakan?"),
                )
            };
            person.think(sit.day, en, id);
            None
        }
        Stage::Weighing => weigh(person, index, sit, seed_key),
        Stage::Committed | Stage::Resolved => None,
    }
}

fn weigh(person: &mut Person, index: usize, sit: &Situation, seed_key: u64) -> Option<Intent> {
    let rules = sit.rules;
    let t = person.traits;
    let v = person.values;
    let faith = crate::culture::faith(person.faith).tenets;
    let culture = crate::culture::culture(person.culture);
    let (who, _) = names(sit);
    let bond = person
        .bonds
        .get(&person.grievances[index].against)
        .cloned()
        .unwrap_or_default();
    let g = person.grievances[index].clone();
    let w = g.weight();
    let fear = clamp01(
        bond.fear
            + (sit.offender_status - person.rank.status()).max(0.0) * 0.8
            + t.emotionality * 0.2,
    );
    let piety = person.piety;
    let cunning = person.has(Disposition::Cunning) as u8 as f32;
    let justice_open = sit.has_authority && !sit.offender_is_authority;
    let justice_reach = match sit.era.justice() {
        Justice::ElderCircle | Justice::ChiefJudgment => 0.6,
        Justice::TempleLaw | Justice::RoyalCourt => 0.7,
        Justice::Magistrate => 0.8,
        Justice::PoliceAndCourts => 0.95,
    };
    let mut options: Vec<(Response, f32)> = vec![
        (
            Response::Forgive,
            t.agreeableness * 0.35
                + faith.forgiveness * piety.max(0.3) * 0.45
                + bond.affection.max(0.0) * 0.3
                + g.amends * 0.6
                + g.excuse * 0.3
                - w * 0.5,
        ),
        (
            Response::LetGo,
            fear * 0.45 + (1.0 - w) * 0.3 + v.security * 0.15,
        ),
        (
            Response::Confront,
            culture.honor * 0.25 + (1.0 - t.emotionality) * 0.2 + g.certainty * 0.2 + w * 0.3
                - fear * 0.35,
        ),
        (
            Response::Shun,
            w * 0.35 + (1.0 - t.extraversion) * 0.2 + bond.familiarity * 0.1,
        ),
        (
            Response::Gossip,
            (person.has(Disposition::Gossip) as u8 as f32) * 0.3
                + (1.0 - t.honesty) * 0.25
                + w * 0.3
                - fear * 0.1,
        ),
        (
            Response::Flee,
            fear * 0.6 + g.harm * 0.2 - culture.honor * 0.2,
        ),
    ];
    if justice_open {
        options.push((
            Response::Justice,
            justice_reach * sit.justice_trust * 0.6
                + t.conscientiousness * 0.2
                + v.tradition * 0.15
                + g.certainty * 0.25,
        ));
    }
    let adult_target = !sit.offender_is_child && sit.self_is_adult;
    if adult_target {
        options.push((
            Response::Sabotage,
            (1.0 - t.honesty) * 0.35 + w * 0.35 + cunning * 0.2
                - fear * 0.2
                - person.conscience() * 0.3,
        ));
        options.push((
            Response::Conspire,
            v.power * 0.25 + cunning * 0.25 + w * 0.3 + sit.offender_status * 0.35
                - fear * 0.1
                - person.conscience() * 0.2,
        ));
        if sit.era.duels_recognised() {
            options.push((
                Response::Duel,
                culture.honor * 0.45 + (1.0 - t.emotionality) * 0.3 + w * 0.35 - fear * 0.4,
            ));
        }
        let gate = g.intensity >= rules.physical_revenge_intensity
            && g.certainty >= rules.certainty_to_act
            && g.harm * g.wrong >= 0.35;
        let urge = culture.violence_legitimacy * 0.35
            + (1.0 - t.agreeableness) * 0.3
            + faith.retribution * 0.3
            + w * 0.4
            - fear * 0.5;
        if gate {
            if person.conscience() > 0.6 {
                let (en, id) = (
                    format!(
                        "Part of me wants {who} dead. But I am not a killer, and I will not become one."
                    ),
                    format!(
                        "Sebagian diriku ingin {who} mati. Tapi aku bukan pembunuh, dan aku tak mau menjadi pembunuh."
                    ),
                );
                person.think(sit.day, en, id);
            } else {
                options.push((Response::Ambush, urge));
            }
        }
    } else if sit.offender_is_child {
        let (en, id) = (
            format!("{who} is only a child. I will speak to the family, nothing more."),
            format!("{who} masih anak-anak. Aku akan bicara dengan keluarganya, tak lebih."),
        );
        person.think(sit.day, en, id);
    }
    let mut best = (Response::LetGo, f32::MIN);
    for (k, (response, score)) in options.into_iter().enumerate() {
        let noisy = score + (roll(sit.seed, &[seed_key, sit.day as u64, k as u64]) - 0.5) * 0.1;
        if noisy > best.1 {
            best = (response, noisy);
        }
    }
    let choice = best.0;
    let g = &mut person.grievances[index];
    g.response = Some(choice);
    g.stage = match choice {
        Response::Forgive | Response::LetGo => Stage::Resolved,
        _ => Stage::Committed,
    };
    let (en, id) = match choice {
        Response::Forgive => (
            format!("I have decided to forgive {who}. Hate would only poison me."),
            format!("Aku memutuskan memaafkan {who}. Kebencian hanya meracuniku."),
        ),
        Response::LetGo => (
            format!("{who} is too strong for me to cross. I will keep my head down."),
            format!("{who} terlalu kuat untuk kulawan. Lebih baik aku diam."),
        ),
        Response::Confront => (
            format!("Next time I see {who}, I will make them answer for it."),
            format!("Lain kali bertemu {who}, akan kutuntut pertanggungjawabannya."),
        ),
        Response::Justice => (
            format!("I will take {who} before the authorities. Let the law decide."),
            format!("Akan kubawa {who} ke penguasa. Biar hukum yang memutuskan."),
        ),
        Response::Shun => (
            format!("{who} is nothing to me now."),
            format!("{who} bukan siapa-siapa lagi bagiku."),
        ),
        Response::Gossip => (
            format!("Everyone should know what {who} really is."),
            format!("Semua orang harus tahu {who} itu orang macam apa."),
        ),
        Response::Sabotage => (
            format!("{who} will lose what they care about, the way I did."),
            format!("{who} akan kehilangan yang dia sayangi, seperti aku."),
        ),
        Response::Conspire => (
            format!("I cannot face {who} alone. Others have reasons to hate them too."),
            format!(
                "Aku tak bisa melawan {who} sendirian. Banyak orang lain juga punya alasan membencinya."
            ),
        ),
        Response::Duel => (
            format!("Honour demands that I challenge {who} openly."),
            format!("Kehormatan menuntutku menantang {who} secara terbuka."),
        ),
        Response::Ambush => (
            format!("I have thought about it long enough. {who} will pay."),
            format!("Sudah cukup lama aku menimbang. {who} harus membayar."),
        ),
        Response::Flee => (
            format!("I need to get away from {who} before it happens again."),
            format!("Aku harus menjauh dari {who} sebelum terulang lagi."),
        ),
    };
    person.think(sit.day, en, id);
    if choice == Response::Forgive {
        person.affect.calm(Emotion::Anger, 0.4);
        if let Some(b) = person.bonds.get_mut(&g_against(person, index)) {
            b.resentment *= 0.5;
        }
    }
    Some(Intent {
        who: person.id.clone(),
        against: person.grievances[index].against.clone(),
        response: choice,
        day: sit.day,
    })
}

fn g_against(person: &Person, index: usize) -> CharacterId {
    person.grievances[index].against.clone()
}
