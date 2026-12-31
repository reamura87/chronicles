//! Multi-party conversation foundation: turn routing, selective chime-ins
//! (*sahut-menyahut*), individual departures, and bystander reactions to
//! physical touch.
//!
//! Designed to work uniformly for any 2+ NPCs chatting in procedural worlds
//! or debug fixtures (`--debug-002`), in both Indonesian and English.
use super::analyze::Analysis;
use super::reply::address;
use super::touch::Touch;
use super::Stance;
use crate::act::Act;
use crate::bond::{Kin, Romance};
use crate::lang::Lang;
use crate::memory::extract_topic;
use crate::person::Person;
use crate::society::Society;
use crate::soul::Emotion;
use chronicles_ids::CharacterId;

/// Result of routing a player line to a group of participants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addressed {
    /// Index into `participants` that answers first.
    pub primary: usize,
    /// Optional second participant that may chime in after the primary replies.
    pub second: Option<usize>,
    /// True when the line is open to the group rather than directed at one person.
    pub open_to_all: bool,
}

/// Why a participant leaves an ongoing group conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepartureReason {
    RemindedOfErrand,
    AskedToLeave,
    Offended,
}

/// How a bystander reacts to an affectionate/intimate touch between the player
/// and another participant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchWitnessReaction {
    Teasing,
    JealousHurt,
}

fn has_any(lower: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| lower.contains(p))
}

fn mentions_person(tokens: &[String], lower_text: &str, name: &str) -> bool {
    name.split_whitespace().any(|part| {
        let p = part
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        p.len() >= 3
            && (tokens.iter().any(|t| t.eq_ignore_ascii_case(&p))
                || lower_text
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| w == p))
    })
}

fn is_open_greeting(lower: &str, analysis: &Analysis) -> bool {
    has_any(
        lower,
        &[
            "apa kabar",
            "bagaimana kabar",
            "kabar kalian",
            "halo",
            "hai",
            "selamat pagi",
            "selamat siang",
            "selamat sore",
            "selamat malam",
            "hello",
            "hi ",
            "hey",
            "how are you",
            "good morning",
            "good afternoon",
            "good evening",
        ],
    ) || analysis
        .acts
        .iter()
        .any(|(a, _)| matches!(a, Act::Greet))
}

fn is_plural_address(lower: &str) -> bool {
    has_any(
        lower,
        &[
            "kalian",
            "semua",
            "berdua",
            "you two",
            "both of you",
            "everyone",
            "you guys",
        ],
    )
}

fn is_closed_ack(lower: &str, analysis: &Analysis) -> bool {
    if analysis.question || lower.contains('?') || is_plural_address(lower) {
        return false;
    }
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if words.len() > 4 {
        return false;
    }
    let acks = [
        "iya",
        "ya",
        "oke",
        "ok",
        "baik",
        "terima",
        "kasih",
        "makasih",
        "oh",
        "begitu",
        "gitu",
        "sip",
        "siap",
        "hmm",
        "hm",
        "yes",
        "yeah",
        "okay",
        "thanks",
        "thank",
        "you",
        "alright",
        "sure",
        "fine",
        "i",
        "see",
    ];
    !words.is_empty() && words.iter().all(|w| acks.contains(w))
}

fn is_weather_topic(lower: &str) -> bool {
    has_any(
        lower,
        &[
            "hujan",
            "banjir",
            "badai",
            "cuaca",
            "angin",
            "mendung",
            "kemarau",
            "panas",
            "rain",
            "flood",
            "storm",
            "weather",
            "wind",
            "drought",
        ],
    )
}

fn should_chime_in_for_line(lower: &str, text: &str, analysis: &Analysis) -> bool {
    if is_closed_ack(lower, analysis) {
        return false;
    }
    is_open_greeting(lower, analysis)
        || is_plural_address(lower)
        || is_weather_topic(lower)
        || analysis.question
        || text.contains('?')
        || extract_topic(text, &analysis.tokens).is_some()
        || analysis
            .acts
            .iter()
            .any(|(a, _)| matches!(a, Act::Greet | Act::SmallTalk | Act::Tell | Act::Ask))
}

/// Route a player utterance across `participants`.
///
/// - If exactly one participant is named, only that person answers (`second: None`, `open_to_all: false`).
/// - If nobody (or multiple participants / plural address) is named, `active` answers first and a
///   second participant may chime in only when the line is an open greeting or shared/substantive topic.
pub fn route_turn(
    society: &Society,
    participants: &[CharacterId],
    active: usize,
    text: &str,
    analysis: &Analysis,
) -> Addressed {
    if participants.is_empty() {
        return Addressed {
            primary: 0,
            second: None,
            open_to_all: false,
        };
    }
    let lower = text.to_lowercase();
    let named: Vec<usize> = participants
        .iter()
        .enumerate()
        .filter_map(|(i, id)| {
            let p = society.get(id)?;
            mentions_person(&analysis.tokens, &lower, &p.name).then_some(i)
        })
        .collect();

    if named.len() == 1 {
        return Addressed {
            primary: named[0],
            second: None,
            open_to_all: false,
        };
    }

    let primary = active.min(participants.len() - 1);
    let second = if should_chime_in_for_line(&lower, text, analysis) {
        participants
            .iter()
            .enumerate()
            .find(|(i, _)| *i != primary)
            .map(|(i, _)| i)
    } else {
        None
    };
    Addressed {
        primary,
        second,
        open_to_all: true,
    }
}

/// Decide right after the primary speaker finishes whether `other` should chime in.
pub fn should_chime_in(
    society: &Society,
    other: &CharacterId,
    player_text: &str,
    first_reply: &str,
    analysis: &Analysis,
    open_to_all: bool,
) -> bool {
    let lower_player = player_text.to_lowercase();
    let lower_first = first_reply.to_lowercase();
    if !open_to_all {
        return society
            .get(other)
            .is_some_and(|p| mentions_person(&[], &lower_first, &p.name));
    }
    if is_open_greeting(&lower_player, analysis)
        || is_plural_address(&lower_player)
        || is_weather_topic(&lower_player)
        || analysis.question
        || player_text.contains('?')
        || extract_topic(player_text, &analysis.tokens).is_some()
    {
        return true;
    }
    society.get(other).is_some_and(|p| {
        society
            .player
            .as_ref()
            .is_some_and(|player| p.memory.matching_topic(player, &analysis.tokens).is_some())
    })
}

/// Detect whether the player reminded a participant of errands, asked them to
/// leave, or offended them into walking away.
pub fn detect_departure(
    text: &str,
    analysis: &Analysis,
    directed_alone: bool,
    stance: Stance,
    ended: bool,
) -> Option<DepartureReason> {
    let lower = text.to_lowercase();
    let explicit_errand = has_any(
        &lower,
        &[
            "ada urusan",
            "punya urusan",
            "ada perlu",
            "ada kerjaan",
            "ada janji",
            "ingat urusan",
            "harus pergi",
            "had errands",
            "have business",
            "something to do",
            "need to go",
        ],
    );
    let reminder_opener = has_any(
        &lower,
        &["bukankah", "bukannya", "supposed to", "don't you have"],
    );
    let errand_word = has_any(
        &lower,
        &[
            "urusan", "perlu", "kerjaan", "janji", "errand", "business", "duty", "busy",
        ],
    );
    let _ = directed_alone;
    if explicit_errand || (reminder_opener && errand_word) {
        return Some(DepartureReason::RemindedOfErrand);
    }
    let ask_leave = has_any(
        &lower,
        &[
            "tinggalkan kami",
            "pergi dulu",
            "boleh pergi",
            "biarkan kami berdua",
            "leave us",
            "give us a moment",
        ],
    );
    if ask_leave {
        return Some(DepartureReason::AskedToLeave);
    }
    let _ = analysis;
    if ended || stance == Stance::Leaving {
        return Some(DepartureReason::Offended);
    }
    None
}

/// Determine a bystander's reaction when the player performs `touch` on `target`,
/// and apply real emotional/bond consequences on jealousy/betrayal.
pub fn witness_touch(
    society: &mut Society,
    player: &CharacterId,
    target: &CharacterId,
    witness: &CharacterId,
    touch: Touch,
    welcomed: bool,
) -> Option<TouchWitnessReaction> {
    if witness == target || witness == player {
        return None;
    }
    let affectionate = matches!(
        touch,
        Touch::Hug
            | Touch::KissCheek
            | Touch::KissBrow
            | Touch::KissLips
            | Touch::HandInHand
            | Touch::Carry
    );
    if !affectionate {
        return None;
    }
    let (romantic_with_player, regard) = {
        let w = society.get(witness)?;
        let bond = w.bonds.get(player)?;
        let romantic = bond.kin == Some(Kin::Spouse)
            || matches!(
                bond.romance,
                Romance::Married | Romance::Courting | Romance::Betrothed | Romance::Interested
            );
        (romantic, bond.regard())
    };
    if romantic_with_player {
        if let Some(w) = society.get_mut(witness) {
            w.affect.feel(Emotion::Sadness, 0.55);
            w.affect.feel(Emotion::Anger, 0.35);
            let bond = w.bond(player);
            bond.affection = (bond.affection - 0.14).clamp(-1.0, 1.0);
            bond.resentment = (bond.resentment + 0.18).clamp(0.0, 1.0);
            bond.trust_bad += 0.6;
        }
        return Some(TouchWitnessReaction::JealousHurt);
    }
    if welcomed && regard >= -0.1 {
        return Some(TouchWitnessReaction::Teasing);
    }
    None
}

pub fn group_direct_note(npc_name: &str, others: &[String]) -> String {
    let list = if others.is_empty() {
        "the others".to_owned()
    } else {
        others.join(", ")
    };
    format!(
        "Three-person conversation: {list} also standing here. The player addressed {npc_name} directly — answer only as {npc_name}, briefly and naturally."
    )
}

pub fn group_open_note(npc_name: &str, others: &[String]) -> String {
    let list = if others.is_empty() {
        "the others".to_owned()
    } else {
        others.join(", ")
    };
    format!(
        "Three-person conversation with {list}. The player spoke to the group — answer briefly first as {npc_name}, leaving room for the other person to chime in."
    )
}

/// Format up to the last 4 NPC-to-NPC banter lines so speakers remember what
/// they were just talking about when the player joins or asks.
pub fn recent_banter_note(lines: &[(String, String)]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let start = lines.len().saturating_sub(4);
    let mut out = String::from("What the NPCs were just talking about right before the player spoke:\n");
    for (speaker, text) in &lines[start..] {
        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("- {speaker}: \"{text}\"\n"));
    }
    out.push_str("If the player asks what you were discussing, answer directly and honestly from the lines above - NEVER invent a different topic.");
    out
}

pub fn group_chime_in_note(
    npc_name: &str,
    player_name: &str,
    player_text: &str,
    first_speaker: &str,
    first_reply: &str,
) -> String {
    format!(
        "Three-person conversation: {player_name} said \"{player_text}\". {first_speaker} just replied \"{first_reply}\". Now {npc_name} chimes in briefly (1 short sentence, max 12 words) with a DISTINCT reaction, detail, or perspective - NEVER paraphrase or repeat {first_speaker}'s sentence."
    )
}

pub fn group_chime_in_fallback(
    society: &Society,
    npc: &Person,
    player: &Person,
    player_text: &str,
    analysis: &Analysis,
    lang: Lang,
) -> (Stance, String) {
    let lower = player_text.to_lowercase();
    let addr = address(society, npc, player, lang);
    if is_open_greeting(&lower, analysis) {
        return match lang {
            Lang::Id => (Stance::Warm, format!("[smile] Baik juga, {addr}.")),
            Lang::En => (Stance::Warm, format!("[smile] I am well too, {addr}.")),
        };
    }
    if is_weather_topic(&lower) {
        return match lang {
            Lang::Id => (
                Stance::Caring,
                "[worried] Kamu harus hati-hati karena banjir bisa saja terjadi.".to_owned(),
            ),
            Lang::En => (
                Stance::Caring,
                "[worried] Be careful, flooding could happen.".to_owned(),
            ),
        };
    }
    match lang {
        Lang::Id => (
            Stance::Engaged,
            "[nod] Benar juga, aku sependapat dengan itu.".to_owned(),
        ),
        Lang::En => (Stance::Engaged, "[nod] True, I see that too.".to_owned()),
    }
}

pub fn departure_note(reason: DepartureReason) -> String {
    match reason {
        DepartureReason::RemindedOfErrand => {
            "The player just reminded you that you have an errand/business to attend to. Thank them warmly in 1 short sentence and excuse yourself to leave the conversation now."
                .to_owned()
        }
        DepartureReason::AskedToLeave => {
            "The player politely asked you to give them space. Agree briefly in 1 short sentence and excuse yourself to leave now."
                .to_owned()
        }
        DepartureReason::Offended => {
            "You have had enough of this exchange. Give a brief parting line and leave now."
                .to_owned()
        }
    }
}

pub fn departure_fallback(player_name: &str, reason: DepartureReason, lang: Lang) -> (Stance, String) {
    match (reason, lang) {
        (DepartureReason::RemindedOfErrand, Lang::Id) => (
            Stance::Agreeable,
            format!("[surprised] Oh iya, terima kasih sudah mengingatkan, {player_name}. Aku pergi dulu ya."),
        ),
        (DepartureReason::RemindedOfErrand, Lang::En) => (
            Stance::Agreeable,
            "[surprised] Oh right, thanks for reminding me. I should go now.".to_owned(),
        ),
        (DepartureReason::AskedToLeave, Lang::Id) => (
            Stance::Polite,
            "[calm] Baik, aku permisi dulu ya.".to_owned(),
        ),
        (DepartureReason::AskedToLeave, Lang::En) => (
            Stance::Polite,
            "[calm] Alright, I will leave you two.".to_owned(),
        ),
        (DepartureReason::Offended, Lang::Id) => (
            Stance::Leaving,
            "[cold] Sudah cukup, aku pergi dulu.".to_owned(),
        ),
        (DepartureReason::Offended, Lang::En) => (
            Stance::Leaving,
            "[cold] That is enough, I am leaving.".to_owned(),
        ),
    }
}

fn time_phrase_id(society: &Society) -> &'static str {
    let h = society.clock_minutes.unwrap_or(12 * 60) / 60;
    match h {
        5..=10 => "pagi-pagi",
        11..=15 => "siang-siang",
        16..=18 => "sore-sore",
        _ => "malam-malam",
    }
}

pub fn witness_touch_note(
    _society: &Society,
    reaction: TouchWitnessReaction,
    player_name: &str,
    target_name: &str,
    touch: Touch,
    welcomed: bool,
) -> String {
    let act = touch.name().en.to_lowercase();
    match reaction {
        TouchWitnessReaction::Teasing => {
            format!(
                "You just saw {player_name} and {target_name} share a warm {act} right in front of you. Tease them playfully in 1 short lighthearted sentence."
            )
        }
        TouchWitnessReaction::JealousHurt => {
            let outcome = if welcomed {
                "and they did not pull away"
            } else {
                "and they pulled back in refusal"
            };
            format!(
                "You are romantically committed to {player_name}, and you just saw them try to {act} {target_name} right in front of you ({outcome}). React with genuine hurt, sadness, and disbelief in 1 short sentence beginning with [sad]."
            )
        }
    }
}

pub fn witness_touch_fallback(
    society: &Society,
    reaction: TouchWitnessReaction,
    player_name: &str,
    lang: Lang,
) -> (Stance, String) {
    match (reaction, lang) {
        (TouchWitnessReaction::Teasing, Lang::Id) => (
            Stance::Warm,
            format!("[smile] Aduh, {} udah romantis saja!", time_phrase_id(society)),
        ),
        (TouchWitnessReaction::Teasing, Lang::En) => (
            Stance::Warm,
            "[smile] Oh, being romantic in broad daylight already!".to_owned(),
        ),
        (TouchWitnessReaction::JealousHurt, Lang::Id) => (
            Stance::Hurt,
            format!("[sad] {player_name}, berani-beraninya kamu!"),
        ),
        (TouchWitnessReaction::JealousHurt, Lang::En) => (
            Stance::Hurt,
            format!("[sad] {player_name}, how dare you do that in front of me!"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::CultureKey;
    use crate::dialogue::analyze::analyze;
    use crate::era::Era;
    use crate::soul::{Rank, Sex};

    fn trio() -> (Society, CharacterId, CharacterId, CharacterId) {
        let mut s = Society::generate(42, Era::Medieval, CultureKey::RiverCurrent, 12, Lang::Id);
        let aru = s.people[0].id.clone();
        let sena = s.people[1].id.clone();
        let luma = s.people[2].id.clone();
        s.player = Some(aru.clone());
        s.set_clock_minutes(12 * 60);
        {
            let p = s.get_mut(&aru).unwrap();
            p.is_player = true;
            p.name = "Aru".into();
            p.sex = Sex::Male;
            p.rank = Rank::Commoner;
        }
        {
            let p = s.get_mut(&sena).unwrap();
            p.name = "Sena".into();
            p.sex = Sex::Female;
            p.spouse = None;
            p.bonds.clear();
        }
        {
            let p = s.get_mut(&luma).unwrap();
            p.name = "Luma".into();
            p.sex = Sex::Female;
            p.spouse = Some(aru.clone());
            p.bonds.clear();
        }
        {
            let aru_p = s.get_mut(&aru).unwrap();
            aru_p.spouse = Some(luma.clone());
            let bl = aru_p.bond(&luma);
            bl.kin = Some(Kin::Spouse);
            bl.romance = Romance::Married;
            bl.affection = 0.85;
            let bs = aru_p.bond(&sena);
            bs.affection = 0.25;
            bs.familiarity = 0.55;
        }
        {
            let luma_p = s.get_mut(&luma).unwrap();
            let ba = luma_p.bond(&aru);
            ba.kin = Some(Kin::Spouse);
            ba.romance = Romance::Married;
            ba.affection = 0.85;
            let bs = luma_p.bond(&sena);
            bs.affection = 0.65;
            bs.familiarity = 0.80;
        }
        {
            let sena_p = s.get_mut(&sena).unwrap();
            let ba = sena_p.bond(&aru);
            ba.affection = 0.25;
            ba.familiarity = 0.55;
            let bl = sena_p.bond(&luma);
            bl.affection = 0.65;
            bl.familiarity = 0.80;
        }
        (s, aru, sena, luma)
    }

    fn read(text: &str) -> Analysis {
        analyze(text, Era::Medieval, Lang::Id, "", &[])
    }

    #[test]
    fn scenario_1_open_greeting_routes_to_both() {
        let (s, _aru, sena, luma) = trio();
        let who = [luma, sena];
        let a = read("apa kabar");
        let r = route_turn(&s, &who, 0, "apa kabar", &a);
        assert!(r.open_to_all);
        assert_eq!(r.primary, 0);
        assert_eq!(r.second, Some(1));
        assert!(should_chime_in(&s, &who[1], "apa kabar", "Baik, Aru.", &a, r.open_to_all));
    }

    #[test]
    fn scenario_2_named_address_only_answers_from_target() {
        let (s, _aru, sena, luma) = trio();
        let who = [luma, sena];
        let a1 = read("luma apa kabar");
        let r1 = route_turn(&s, &who, 1, "luma apa kabar", &a1);
        assert_eq!(r1.primary, 0);
        assert_eq!(r1.second, None);
        assert!(!r1.open_to_all);
        assert!(!should_chime_in(&s, &who[1], "luma apa kabar", "Baik, Aru.", &a1, false));

        let a2 = read("sena apa kabar");
        let r2 = route_turn(&s, &who, 0, "sena apa kabar", &a2);
        assert_eq!(r2.primary, 1);
        assert_eq!(r2.second, None);
        assert!(!r2.open_to_all);
    }

    #[test]
    fn scenario_3_shared_weather_chimes_in_while_closed_ack_stays_quiet() {
        let (s, _aru, sena, luma) = trio();
        let who = [luma, sena];
        let rain = read("hari ini hujan terus ya?");
        let r = route_turn(&s, &who, 0, "hari ini hujan terus ya?", &rain);
        assert!(r.open_to_all);
        assert_eq!(r.second, Some(1));
        assert!(should_chime_in(
            &s,
            &who[1],
            "hari ini hujan terus ya?",
            "Iya hari ini hujan.",
            &rain,
            true
        ));
        let (_, fb) = group_chime_in_fallback(
            &s,
            s.get(&who[1]).unwrap(),
            s.get(&s.player.clone().unwrap()).unwrap(),
            "hari ini hujan terus ya?",
            &rain,
            Lang::Id,
        );
        assert!(fb.contains("banjir"));

        let ack = read("iya oke");
        let r_ack = route_turn(&s, &who, 0, "iya oke", &ack);
        assert_eq!(r_ack.second, None, "closed ack must not force everyone to answer");
    }

    #[test]
    fn scenario_4_errand_reminder_targets_sena_and_departs() {
        let (s, _aru, sena, luma) = trio();
        let who = [luma, sena];
        let text = "sena bukankah hari ini kamu ada urusan?";
        let a = read(text);
        let r = route_turn(&s, &who, 0, text, &a);
        assert_eq!(r.primary, 1);
        assert_eq!(r.second, None);
        assert_eq!(
            detect_departure(text, &a, !r.open_to_all, Stance::Polite, false),
            Some(DepartureReason::RemindedOfErrand)
        );
        let (_, fb) = departure_fallback("Aru", DepartureReason::RemindedOfErrand, Lang::Id);
        assert!(fb.contains("mengingatkan"));

        let rhetorical = "Bukankah ini indah?";
        let ra = read(rhetorical);
        assert_eq!(
            detect_departure(rhetorical, &ra, true, Stance::Polite, false),
            None
        );
    }

    #[test]
    fn scenario_5_touch_witness_teases_spouse_hug_and_hurts_on_other() {
        let (mut s, aru, sena, luma) = trio();
        // Hugging wife Luma -> Sena teases lightly about midday romance.
        let tease = witness_touch(&mut s, &aru, &luma, &sena, Touch::Hug, true);
        assert_eq!(tease, Some(TouchWitnessReaction::Teasing));
        let (_, tease_fb) = witness_touch_fallback(&s, TouchWitnessReaction::Teasing, "Aru", Lang::Id);
        assert!(tease_fb.contains("siang-siang") && tease_fb.contains("romantis"));

        // Trying to hug Sena (rejected) -> Luma reacts with jealousy, hurt, and sadness.
        let before_aff = s.get(&luma).unwrap().bonds.get(&aru).unwrap().affection;
        let before_res = s.get(&luma).unwrap().bonds.get(&aru).unwrap().resentment;
        let hurt = witness_touch(&mut s, &aru, &sena, &luma, Touch::Hug, false);
        assert_eq!(hurt, Some(TouchWitnessReaction::JealousHurt));
        let luma_p = s.get(&luma).unwrap();
        assert!(luma_p.affect.get(Emotion::Sadness) > 0.3);
        assert!(luma_p.bonds.get(&aru).unwrap().affection < before_aff);
        assert!(luma_p.bonds.get(&aru).unwrap().resentment > before_res);
        let (st, hurt_fb) = witness_touch_fallback(&s, TouchWitnessReaction::JealousHurt, "Aru", Lang::Id);
        assert_eq!(st, Stance::Hurt);
        assert!(hurt_fb.contains("[sad]") && hurt_fb.contains("berani-beraninya"));
    }
}
