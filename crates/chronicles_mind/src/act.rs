//! Social acts: the closed catalogue of what one person can do to another
//! with words. Dialogue maps free text onto these; nothing else changes state.
use crate::lang::Bi;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Act {
    Greet,
    Farewell,
    SmallTalk,
    Compliment,
    Thank,
    Joke,
    Tease,
    Confide,
    Ask,
    Tell,
    Gossip,
    Boast,
    Complain,
    Warn,
    Request,
    Command,
    Persuade,
    Offer,
    Bargain,
    Invite,
    Promise,
    Threaten,
    Apologize,
    Forgive,
    Comfort,
    Insult,
    Mock,
    Flirt,
    Confess,
    Accept,
    Refuse,
    Deflect,
    Challenge,
    Claim,
    Deceive,
    Admit,
    Entreat,
}

impl Act {
    pub const ALL: [Act; 37] = [
        Act::Greet,
        Act::Farewell,
        Act::SmallTalk,
        Act::Compliment,
        Act::Thank,
        Act::Joke,
        Act::Tease,
        Act::Confide,
        Act::Ask,
        Act::Tell,
        Act::Gossip,
        Act::Boast,
        Act::Complain,
        Act::Warn,
        Act::Request,
        Act::Command,
        Act::Persuade,
        Act::Offer,
        Act::Bargain,
        Act::Invite,
        Act::Promise,
        Act::Threaten,
        Act::Apologize,
        Act::Forgive,
        Act::Comfort,
        Act::Insult,
        Act::Mock,
        Act::Flirt,
        Act::Confess,
        Act::Accept,
        Act::Refuse,
        Act::Deflect,
        Act::Challenge,
        Act::Claim,
        Act::Deceive,
        Act::Admit,
        Act::Entreat,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Act::Greet => "greet",
            Act::Farewell => "farewell",
            Act::SmallTalk => "small_talk",
            Act::Compliment => "compliment",
            Act::Thank => "thank",
            Act::Joke => "joke",
            Act::Tease => "tease",
            Act::Confide => "confide",
            Act::Ask => "ask",
            Act::Tell => "tell",
            Act::Gossip => "gossip",
            Act::Boast => "boast",
            Act::Complain => "complain",
            Act::Warn => "warn",
            Act::Request => "request",
            Act::Command => "command",
            Act::Persuade => "persuade",
            Act::Offer => "offer",
            Act::Bargain => "bargain",
            Act::Invite => "invite",
            Act::Promise => "promise",
            Act::Threaten => "threaten",
            Act::Apologize => "apologize",
            Act::Forgive => "forgive",
            Act::Comfort => "comfort",
            Act::Insult => "insult",
            Act::Mock => "mock",
            Act::Flirt => "flirt",
            Act::Confess => "confess",
            Act::Accept => "accept",
            Act::Refuse => "refuse",
            Act::Deflect => "deflect",
            Act::Challenge => "challenge",
            Act::Claim => "claim",
            Act::Deceive => "deceive",
            Act::Admit => "admit",
            Act::Entreat => "entreat",
        }
    }

    pub fn from_key(key: &str) -> Option<Act> {
        Act::ALL.iter().copied().find(|a| a.key() == key)
    }

    pub fn name(self) -> Bi {
        match self {
            Act::Greet => Bi::new("greeting", "salam"),
            Act::Farewell => Bi::new("farewell", "pamit"),
            Act::SmallTalk => Bi::new("small talk", "basa-basi"),
            Act::Compliment => Bi::new("compliment", "pujian"),
            Act::Thank => Bi::new("thanks", "terima kasih"),
            Act::Joke => Bi::new("joke", "candaan"),
            Act::Tease => Bi::new("teasing", "godaan"),
            Act::Confide => Bi::new("confiding", "curhat"),
            Act::Ask => Bi::new("question", "pertanyaan"),
            Act::Tell => Bi::new("telling", "cerita"),
            Act::Gossip => Bi::new("gossip", "gunjingan"),
            Act::Boast => Bi::new("boasting", "sesumbar"),
            Act::Complain => Bi::new("complaint", "keluhan"),
            Act::Warn => Bi::new("warning", "peringatan"),
            Act::Request => Bi::new("request", "permintaan"),
            Act::Command => Bi::new("order", "perintah"),
            Act::Persuade => Bi::new("persuasion", "bujukan"),
            Act::Offer => Bi::new("offer", "tawaran"),
            Act::Bargain => Bi::new("haggling", "tawar-menawar"),
            Act::Invite => Bi::new("invitation", "ajakan"),
            Act::Promise => Bi::new("promise", "janji"),
            Act::Threaten => Bi::new("threat", "ancaman"),
            Act::Apologize => Bi::new("apology", "permintaan maaf"),
            Act::Forgive => Bi::new("forgiveness", "pemaafan"),
            Act::Comfort => Bi::new("comfort", "penghiburan"),
            Act::Insult => Bi::new("insult", "hinaan"),
            Act::Mock => Bi::new("mockery", "ejekan"),
            Act::Flirt => Bi::new("flirting", "rayuan"),
            Act::Confess => Bi::new("confession of love", "pernyataan cinta"),
            Act::Accept => Bi::new("agreement", "persetujuan"),
            Act::Refuse => Bi::new("refusal", "penolakan"),
            Act::Deflect => Bi::new("evasion", "elakan"),
            Act::Challenge => Bi::new("challenge", "tantangan"),
            Act::Claim => Bi::new("claim", "klaim"),
            Act::Deceive => Bi::new("lie", "dusta"),
            Act::Admit => Bi::new("admission", "pengakuan"),
            Act::Entreat => Bi::new("plea", "permohonan"),
        }
    }

    /// Acts that are hostile in themselves.
    pub fn hostile(self) -> bool {
        matches!(
            self,
            Act::Threaten | Act::Insult | Act::Mock | Act::Challenge
        )
    }

    /// Acts meant to please; these are the ones people try to spam.
    pub fn ingratiating(self) -> bool {
        matches!(
            self,
            Act::Compliment
                | Act::Flirt
                | Act::Thank
                | Act::Greet
                | Act::SmallTalk
                | Act::Joke
                | Act::Comfort
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip() {
        for act in Act::ALL {
            assert_eq!(Act::from_key(act.key()), Some(act));
        }
    }
}
