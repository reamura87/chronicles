//! What people call out to somebody who passes: a greeting as they know them,
//! or a word about what they see. Short, without any voice behind it, and
//! never the start of a talk by itself.
use crate::childhood::Stage;
use crate::rand::{hash_str, roll};
use crate::society::Society;
use crate::tie::Tie;
use chronicles_ids::CharacterId;

/// What strikes them about whoever passes, the weightiest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sight {
    Wounded,
    /// A sword in the hand.
    Armed,
    /// Work in the fields.
    Tilling,
    /// Arms full of something.
    Laden,
    Rain,
    Night,
    /// Nothing but them.
    Plain,
}

/// How they mean it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manner {
    Warm,
    Plain,
    Worried,
    Wary,
    Cold,
    Playful,
}

type Lines = &'static [(&'static str, &'static str)];

/// What `who` says to `other`, or nothing if they would rather look away.
/// `draw` picks among the ways to say it.
pub fn remark(
    society: &Society,
    who: &CharacterId,
    other: &CharacterId,
    sight: Sight,
    draw: u64,
) -> Option<(Manner, String)> {
    use Manner::*;
    let (p, o) = (society.get(who)?, society.get(other)?);
    let bond = p.bonds.get(other);
    let tie = Tie::of(bond);
    let known = bond.is_some_and(|b| b.contact_days > 0 || b.familiarity > 0.35);
    let near = bond.map_or(0., |b| b.closeness());
    let chance = roll(society.seed, &[0x5EE, draw, hash_str(&who.0)]);
    let feared = bond.is_some_and(|b| b.fear > 0.4);
    if feared || tie <= Tie::Cold {
        // Those who are afraid keep quiet, mostly.
        let lines: Lines = if feared {
            &[("Please... I want no trouble.", "Tolong... aku tak mau ada masalah.")]
        } else {
            &[
                ("You again.", "Kau lagi."),
                ("Keep walking.", "Jalan saja terus."),
                ("I have nothing to say to you.", "Tak ada yang mau kubicarakan denganmu."),
            ]
        };
        return (chance < 0.5).then(|| (if feared { Wary } else { Cold }, say(society, lines, draw, "")));
    }
    let bold = 0.35 + 0.4 * p.traits.extraversion + 0.4 * near;
    if chance > bold && sight != Sight::Wounded {
        return None;
    }
    let young = Stage::of(p.age(society.date)) < Stage::Grown;
    let to_child = Stage::of(o.age(society.date)) < Stage::Grown;
    let own = |list: &[CharacterId], id: &CharacterId| list.contains(id);
    let family = own(&p.children, other) || own(&o.children, who);
    let (manner, lines): (Manner, Lines) = match sight {
        Sight::Wounded if young => (
            Worried,
            &[
                ("You are bleeding! Does it hurt?", "Kau berdarah! Sakit tidak?"),
                ("Shall I fetch somebody?", "Mau kupanggilkan orang?"),
            ],
        ),
        Sight::Wounded => (
            Worried,
            &[
                ("You are bleeding, {a}! See the healer.", "Kau berdarah, {a}! Pergilah ke tabib."),
                ("By the hearth, who did that to you?", "Astaga, siapa yang melukaimu?"),
                ("Sit down before you fall down.", "Duduklah dulu sebelum kau jatuh."),
            ],
        ),
        Sight::Armed if young => (
            Wary,
            &[("Is that a real sword?", "Itu pedang sungguhan?"), ("Mother says to stay away from swords.", "Kata ibu, jauhi pedang.")],
        ),
        Sight::Armed => (
            Wary,
            &[
                ("Put that away, there are children here.", "Sarungkan itu, di sini ada anak-anak."),
                ("Easy with that blade, {a}.", "Hati-hati dengan pedang itu, {a}."),
                ("Is there trouble?", "Ada masalah?"),
            ],
        ),
        Sight::Tilling if young => (
            Playful,
            &[
                ("Can I water it too?", "Aku boleh ikut menyiram?"),
                ("Is there a worm? Show me!", "Ada cacing? Mana, mana?"),
            ],
        ),
        Sight::Tilling => (
            Warm,
            &[
                ("Good soil, that. Do not drown it.", "Tanahnya bagus. Jangan kebanyakan air."),
                ("Pull the weeds before they pull you.", "Cabuti gulmanya sebelum menjalar."),
                ("That will be a fine harvest, {a}.", "Panennya pasti bagus nanti, {a}."),
                ("Early at work again, {a}?", "Sudah di ladang lagi, {a}?"),
            ],
        ),
        Sight::Laden if young => (Playful, &[("You are strong!", "Kau kuat sekali!"), ("What is that for?", "Itu untuk apa?")]),
        Sight::Laden => (
            Plain,
            &[
                ("That looks heavy. Mind your back.", "Berat, ya? Jaga punggungmu."),
                ("Make way, make way!", "Awas, beri jalan!"),
            ],
        ),
        Sight::Rain if young => (Playful, &[("Look, a puddle!", "Lihat, genangan air!")]),
        Sight::Rain => (
            Plain,
            &[
                ("Get under a roof, {a}, you are soaked.", "Berteduhlah, {a}, kau basah kuyup."),
                ("The fields are glad of it, at least.", "Setidaknya ladang senang dengan hujan ini."),
            ],
        ),
        Sight::Night if young => (Plain, &[("I am not tired at all.", "Aku belum mengantuk, kok.")]),
        Sight::Night => (
            Plain,
            &[
                ("Out so late, {a}?", "Malam-malam begini masih di luar, {a}?"),
                ("Good night. Watch your step.", "Selamat malam. Hati-hati di jalan."),
            ],
        ),
        Sight::Plain if family && young => (Warm, &[("There you are! Watch me run!", "Itu dia! Lihat aku lari!"), ("Will you play with me later?", "Nanti main denganku, ya?")]),
        Sight::Plain if family => (Warm, &[("There you are, my dear. Have you eaten?", "Di situ rupanya kau, Nak. Sudah makan?")]),
        Sight::Plain if young => (
            Playful,
            &[
                ("Catch me if you can!", "Kejar aku kalau bisa!"),
                ("What are you doing?", "Kau sedang apa?"),
                ("I found a stone with a hole in it.", "Aku menemukan batu berlubang."),
                ("I can count to a hundred. Almost.", "Aku bisa berhitung sampai seratus. Hampir."),
            ],
        ),
        Sight::Plain if to_child => (
            Warm,
            &[
                ("Do not wander too far, little one.", "Jangan main terlalu jauh, ya."),
                ("You have grown again!", "Kau tambah tinggi saja!"),
            ],
        ),
        Sight::Plain if near > 0.35 => (
            Warm,
            &[
                ("{a}! Good to see you.", "{a}! Senang melihatmu."),
                ("Come by later, {a}, will you?", "Nanti mampir, ya, {a}!"),
                ("There is my friend.", "Nah, ini dia sahabatku."),
            ],
        ),
        Sight::Plain if known => (
            Plain,
            &[
                ("Hello, {a}.", "Halo, {a}."),
                ("Off somewhere, {a}?", "Mau ke mana, {a}?"),
                ("A fine day for it.", "Hari yang bagus, ya."),
            ],
        ),
        Sight::Plain => (Plain, &[("Good day, stranger.", "Permisi, orang baru?"), ("Hello there.", "Halo.")]),
    };
    let name = if known { o.name.split(' ').next().unwrap_or("") } else { "" };
    Some((manner, say(society, lines, draw, name)))
}

fn say(society: &Society, lines: Lines, draw: u64, name: &str) -> String {
    // Without a name for them the lines that need one are left out.
    let fits: Vec<_> = lines.iter().filter(|l| !name.is_empty() || !l.0.contains("{a}")).collect();
    let all = if fits.is_empty() { lines.iter().collect() } else { fits };
    let (en, id) = all[(draw % all.len() as u64) as usize];
    let text = society.lang.pick(en, id).replace("{a}", name);
    text.replace(" ,", ",").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::CultureKey;
    use crate::era::Era;
    use crate::lang::Lang;

    #[test]
    fn everybody_has_something_to_say_that_fits() {
        for lang in [Lang::Id, Lang::En] {
            let mut s = Society::generate(4, Era::Medieval, CultureKey::NorthernMist, 14, lang);
            s.people[1].birth.year = s.date.year - 7;
            let ids: Vec<_> = s.people.iter().map(|p| p.id.clone()).collect();
            let sights = [
                Sight::Wounded,
                Sight::Armed,
                Sight::Tilling,
                Sight::Laden,
                Sight::Rain,
                Sight::Night,
                Sight::Plain,
            ];
            let mut said = std::collections::BTreeSet::new();
            for (k, who) in ids.iter().enumerate().skip(1) {
                for sight in sights {
                    for draw in 0..12 {
                        let Some((_, text)) = remark(&s, who, &ids[0], sight, draw + k as u64) else {
                            continue;
                        };
                        assert!(!text.is_empty() && !text.contains('{') && text.len() < 70, "{text}");
                        said.insert(text);
                    }
                }
            }
            assert!(said.len() > 20, "{}", said.len());
        }
    }

    #[test]
    fn whoever_is_disliked_is_not_greeted_warmly() {
        let mut s = Society::generate(4, Era::Medieval, CultureKey::NorthernMist, 8, Lang::Id);
        let (a, b) = (s.people[1].id.clone(), s.people[0].id.clone());
        let bond = s.get_mut(&a).unwrap().bond(&b);
        // Generated residents can be spouses, which takes priority over enmity.
        *bond = Default::default();
        (bond.affection, bond.resentment) = (-0.9, 0.9);
        for draw in 0..30 {
            if let Some((manner, _)) = remark(&s, &a, &b, Sight::Plain, draw) {
                assert!(matches!(manner, Manner::Cold | Manner::Wary));
            }
        }
    }
}
