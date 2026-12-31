//! How one speaks to those who rule.
//!
//! Whoever stands above the speaker is owed a form of address, and does not
//! want to be called "kau". It need not be in every sentence: once said, it
//! holds for a while. The first slip is corrected, the next one turns them
//! cold, and after the last one they turn away; how many there are depends on
//! how proud they are. A bow, humble words and leaving with a word are seen,
//! and an apology takes a slip back. Relatives, sweethearts and close friends
//! owe each other nothing of the kind.
use crate::Society;
use crate::act::Act;
use crate::bond::{Friendship, Romance};
use crate::dialogue::judge::status;
use crate::dialogue::lexicon;
use crate::era::Era;
use crate::lang::{Bi, Lang, tokenize};
use crate::person::Person;
use crate::soul::{Disposition, Rank, Sex};
use serde::{Deserialize, Serialize};

/// Lines for which a form of address holds once it was said.
const HOLDS: usize = 5;

/// What was wrong with a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Slip {
    /// No form of address at all.
    Bare,
    /// One for somebody lower: "pak", "bro".
    Low,
    /// That of a man for a woman, or the other way round.
    Wrong,
    /// "Kau", "kamu", "hey".
    Familiar,
    /// An order.
    Order,
}

/// How the player has carried themselves in this conversation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manners {
    /// The line in which they last used the right form, counted from 1.
    pub titled: usize,
    pub slips: u8,
    pub bowed: bool,
}

/// What one line did to that.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Courtesy {
    pub slip: Option<Slip>,
    /// How many slips there have been with this one, and how many they bear.
    pub count: u8,
    pub bears: u8,
    /// The right form was used.
    pub titled: bool,
    pub bows: bool,
    /// The speaker made themselves small, or took their leave properly.
    pub humble: bool,
    /// An apology for a slip.
    pub amends: bool,
}

impl Courtesy {
    /// They have had enough of it.
    pub fn ends(&self) -> bool {
        self.slip.is_some() && self.count >= self.bears
    }

    /// What it leaves of patience, from 0 to 1.
    pub fn left(slips: u8, bears: u8) -> f32 {
        1. - f32::from(slips.min(bears)) / f32::from(bears.max(1))
    }

    pub fn after(&self, m: Manners, turn: usize) -> Manners {
        Manners {
            titled: if self.titled { turn + 1 } else { m.titled },
            slips: if self.amends && self.slip.is_none() {
                m.slips.saturating_sub(1)
            } else {
                self.count.max(m.slips)
            },
            bowed: m.bowed || self.bows,
        }
    }
}

const LORDLY: &[&str] = &[
    "tuanku",
    "paduka",
    "baginda",
    "yang mulia",
    "gusti",
    "sire",
    "your majesty",
    "your grace",
    "your highness",
    "your excellency",
    "my liege",
];
const HIS: &[&str] = &["my lord", "milord", "lord", "dominus", "tuan besar"];
const HERS: &[&str] = &["my lady", "milady", "lady", "domina", "tuan putri"];
const LOW: &[&str] = &[
    "pak", "bapak", "bu", "ibu", "mas", "mbak", "bang", "kak", "om", "tante", "bro", "bos", "sir",
    "madam", "mister", "mate", "friend", "kawan", "teman", "tuan", "nyonya",
];
const FAMILIAR: &[&str] = &[
    "kau", "kamu", "lu", "elu", "loe", "engkau", "hey", "hei", "hoi", "oi", "woi", "yo", "dude",
];
const HUMBLE: &[&str] = &[
    "hamba",
    "patik",
    "mohon",
    "izin",
    "izinkan",
    "ampun",
    "humbly",
    "your servant",
    "by your leave",
    "with your leave",
    "if it please",
];
const BOWS: &[&str] = &[
    "membungkuk",
    "berlutut",
    "bersujud",
    "menunduk hormat",
    "bow",
    "bows",
    "kneel",
    "kneels",
    "curtsy",
];

/// Words ending in "-mu" that are not "your ...".
const NOT_YOURS: &[&str] = &[
    "kamu", "tamu", "jamu", "ilmu", "semu", "temu", "bertemu", "bumbu",
];

impl Society {
    /// Whether `player` owes `npc` a form of address, and how many slips they
    /// bear.
    pub fn courtly(&self, npc: &Person, player: &Person) -> Option<u8> {
        let gap = status(self, npc) - status(self, player);
        if npc.rank < Rank::Noble || gap < 0.2 || self.era >= Era::Modern {
            return None;
        }
        if let Some(b) = npc.bonds.get(&player.id) {
            let near = b.kin.is_some()
                || matches!(
                    b.romance,
                    Romance::Courting | Romance::Betrothed | Romance::Married
                )
                || matches!(b.friendship, Friendship::Friend | Friendship::Close)
                || b.affection > 0.45;
            if near {
                return None;
            }
        }
        Some(if npc.has(Disposition::Proud) {
            2
        } else if npc.has(Disposition::Humble) {
            5
        } else {
            3
        })
    }

    /// The form they want to hear.
    pub fn form_of(&self, npc: &Person) -> Bi {
        let female = npc.sex == Sex::Female;
        if self.era <= Era::Neolithic {
            return Bi::new("Elder", "Tetua");
        }
        if npc.rank == Rank::Sovereign {
            return match self.seat {
                Some(s) if s >= crate::standing::Standing::City => {
                    Bi::new("Your Majesty", "Yang Mulia")
                }
                Some(s) if s >= crate::standing::Standing::LargeTown => {
                    Bi::new("Your Grace", "Yang Mulia")
                }
                None => Bi::new("Your Majesty", "Yang Mulia"),
                _ if female => Bi::new("my lady", "Tuan Putri"),
                _ => Bi::new("my lord", "Tuanku"),
            };
        }
        match (self.era <= Era::Classical, female) {
            (true, true) => Bi::new("Domina", "Domina"),
            (true, false) => Bi::new("Dominus", "Dominus"),
            (_, true) => Bi::new("my lady", "Tuan Putri"),
            (_, false) => Bi::new("my lord", "Tuanku"),
        }
    }

    /// Weighs one line. `bows` is a bow without a word. `None` if nothing is
    /// owed.
    #[allow(clippy::too_many_arguments)] // all that a line says of its speaker
    pub fn weigh_manners(
        &self,
        npc: &Person,
        player: &Person,
        text: &str,
        bows: bool,
        acts: &[Act],
        manners: Manners,
        turn: usize,
    ) -> Option<Courtesy> {
        let bears = self.courtly(npc, player)?;
        // Nobody insists on form in a storm, or with a fever.
        let state = self.condition(&npc.id);
        let danger = self.nature.severity(&self.rules.nature).acute();
        if danger >= self.rules.nature.shelter_danger || npc.body.ill() > 0.2 || state.pain > 0.3 {
            return None;
        }
        let words = tokenize(text);
        let line = format!(" {} ", words.join(" "));
        let has = |list: &[&str]| list.iter().any(|w| lexicon::has(&line, w));
        let bows = bows || has(BOWS);
        let female = npc.sex == Sex::Female;
        let own = self.title_of(npc);
        let title = [own.en, own.id, self.form_of(npc).en, self.form_of(npc).id]
            .iter()
            .any(|t| lexicon::has(&line, &t.to_lowercase()));
        let elder = self.era <= Era::Classical && has(&["tetua", "elder", "chief", "kepala"]);
        let (mine, other) = if female { (HERS, HIS) } else { (HIS, HERS) };
        let titled = title || elder || has(LORDLY) || has(mine);
        let holds = manners.titled > 0 && turn + 1 - manners.titled.min(turn + 1) < HOLDS;
        let amends = acts.contains(&Act::Apologize) || has(&["ampun", "maaf", "maafkan"]);
        let yours = words
            .iter()
            .any(|w| w.len() > 4 && w.ends_with("mu") && !NOT_YOURS.contains(&w.as_str()));
        let slip = if words.is_empty() {
            None
        } else if !titled && has(other) {
            Some(Slip::Wrong)
        } else if has(FAMILIAR) || yours && !titled {
            Some(Slip::Familiar)
        } else if acts.contains(&Act::Command) && !titled && !has(HUMBLE) {
            Some(Slip::Order)
        } else if titled || holds || amends {
            None
        } else if has(LOW) {
            Some(Slip::Low)
        } else {
            Some(Slip::Bare)
        };
        // Whoever bows has shown what they think of them.
        let slip = slip.filter(|s| !(bows && *s == Slip::Bare));
        Some(Courtesy {
            slip,
            count: manners.slips + u8::from(slip.is_some()),
            bears,
            titled,
            bows,
            humble: has(HUMBLE),
            amends,
        })
    }

    /// What they say to a slip.
    pub fn corrects(&self, npc: &Person, c: &Courtesy, lang: Lang) -> Option<String> {
        let slip = c.slip?;
        let form = self.form_of(npc).get(lang);
        let title = self.title_of(npc).get(lang);
        let name = npc.name.split(' ').next_back().unwrap_or(&npc.name);
        let en = lang == Lang::En;
        if c.ends() {
            return Some(
                if en {
                    "Enough. I have no more time for somebody without manners."
                } else {
                    "Cukup. Aku tak punya waktu untuk orang yang tak tahu tata krama."
                }
                .to_owned(),
            );
        }
        if c.count >= 2 {
            return Some(if en {
                format!("I will not say it again: it is \"{form}\" when you speak to me.")
            } else {
                format!("Tak akan kuulangi lagi: panggil aku \"{form}\" bila bicara denganku.")
            });
        }
        Some(match (slip, en) {
            (Slip::Bare, true) => {
                format!("You stand before {title} {name}. One says \"{form}\" here.")
            }
            (Slip::Bare, false) => {
                format!("Kau berdiri di hadapan {title} {name}. Orang memanggilku \"{form}\".")
            }
            (Slip::Low, true) => {
                format!("Do I look like your neighbour? \"{form}\", if you please.")
            }
            (Slip::Low, false) => {
                format!("Apa aku terlihat seperti tetanggamu? Panggil aku \"{form}\".")
            }
            (Slip::Wrong, true) => format!("Look again. It is \"{form}\"."),
            (Slip::Wrong, false) => format!("Lihat baik-baik siapa di depanmu. \"{form}\"."),
            (Slip::Familiar, true) => {
                format!("We have not herded goats together, you and I. \"{form}\".")
            }
            (Slip::Familiar, false) => {
                format!("Kau? Kita tidak pernah menggembala kambing bersama. \"{form}\".")
            }
            (Slip::Order, true) => format!("You give me orders? Ask, and say \"{form}\"."),
            (Slip::Order, false) => {
                format!("Kau memerintahku? Mintalah dengan sopan, dan sebut \"{form}\".")
            }
        })
    }

    /// Somebody of the people explains it.
    pub(crate) fn tells_manners(&self, lang: Lang) -> String {
        let ruler = self
            .realm
            .holder(crate::politics::OfficeKind::Ruler)
            .and_then(|r| self.get(r));
        let form = ruler.map_or(lang.pick("my lord", "Tuanku"), |r| {
            self.form_of(r).get(lang)
        });
        if lang == Lang::En {
            format!(
                "Bow first. Say \"{form}\", never just a name. Ask, do not order, and do not leave without a word."
            )
        } else {
            format!(
                "Membungkuklah dulu. Sebut \"{form}\", jangan cuma nama, apalagi \"kau\". Memohon, jangan menyuruh, dan pamit sebelum pergi."
            )
        }
    }

    /// The player walks off in the middle of a talk with somebody to whom
    /// they owe more. Returns what is said behind them.
    pub fn snubbed(
        &mut self,
        npc: &chronicles_ids::CharacterId,
        player: &chronicles_ids::CharacterId,
        lang: Lang,
    ) -> Option<&'static str> {
        let (n, p) = (self.get(npc)?, self.get(player)?);
        self.courtly(n, p)?;
        let bond = self.get_mut(npc)?.bond(player);
        crate::bond::push(&mut bond.respect, -0.06, -1., 1.);
        Some(lang.pick("Nobody dismissed you.", "Aku belum mengizinkanmu pergi."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::CultureKey;

    #[test]
    fn a_noble_hears_the_difference() {
        let mut s = Society::generate(77, Era::Medieval, CultureKey::RiverCurrent, 24, Lang::Id);
        s.seat = Some(crate::standing::Standing::Town);
        let ruler = s
            .realm
            .holder(crate::politics::OfficeKind::Ruler)
            .unwrap()
            .clone();
        let me = s
            .people
            .iter()
            .find(|p| {
                p.rank <= Rank::Skilled
                    && p.kin_of(&ruler).is_none()
                    && s.realm.office_of(&p.id).is_none()
            })
            .unwrap()
            .id
            .clone();
        let (npc, player) = (s.get(&ruler).unwrap(), s.get(&me).unwrap());
        let bears = s.courtly(npc, player).unwrap();
        let form = s.form_of(npc).id;
        let weigh = |text: &str, acts: &[Act], m, turn| {
            s.weigh_manners(npc, player, text, false, acts, m, turn)
                .unwrap()
        };
        let none = Manners::default();
        for (text, slip) in [
            ("Selamat pagi.", Some(Slip::Bare)),
            ("Pagi, Pak.", Some(Slip::Low)),
            ("Hei, kau siapa?", Some(Slip::Familiar)),
            ("Bagaimana kabar istrimu?", Some(Slip::Familiar)),
            (&format!("Salam, {form}."), None),
            ("Hamba menghadap, Yang Mulia.", None),
            ("*membungkuk*", None),
        ] {
            assert_eq!(weigh(text, &[], none, 0).slip, slip, "{text}");
        }
        let order = format!("Pergi, {form}!");
        assert_eq!(
            weigh("Pergi!", &[Act::Command], none, 0).slip,
            Some(Slip::Order)
        );
        assert_eq!(weigh(&order, &[Act::Command], none, 0).slip, None);
        // Said once, it holds for a while, and not for ever.
        let said = weigh(&format!("Salam, {form}."), &[], none, 0).after(none, 0);
        assert_eq!(weigh("Panen tahun ini baik.", &[], said, 2).slip, None);
        assert_eq!(
            weigh("Panen tahun ini baik.", &[], said, 9).slip,
            Some(Slip::Bare)
        );
        // They bear so many of them, and an apology takes one back.
        let mut m = none;
        for k in 1..=bears {
            let c = weigh("Hei kau.", &[], m, usize::from(k));
            assert_eq!(c.ends(), k == bears);
            assert!(s.corrects(npc, &c, Lang::Id).is_some_and(|t| t.len() > 20));
            m = c.after(m, usize::from(k));
        }
        let sorry = weigh("Ampun, Tuanku.", &[Act::Apologize], m, 9);
        assert_eq!(sorry.after(m, 9).slips, m.slips - 1);
        // Nobody owes a neighbour any of it.
        assert!(s.courtly(player, npc).is_none());
        assert!(s.courtly(player, player).is_none());
    }
}
