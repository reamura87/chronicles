//! What the player might say next, for whoever would rather choose than type.
//! A voice writes three lines to what was just said ([`Conversation::options`]).
//! Without one, or when it is too slow, the mind has some of its own.
use super::{Conversation, Speaker, lexicon::TOPIC_CUES, lexicon::Topic};
use crate::{Society, lang::Lang, lang::tokenize, rand::hash_str, rand::index};
use std::fmt::Write;

/// So many are shown.
pub const OPTIONS: usize = 3;

type Lines = &'static [(&'static str, &'static str)];

const HELLO: [Lines; OPTIONS] = [
    &[
        ("Hello, how are you?", "Halo, apa kabarmu?"),
        ("Good to see you.", "Senang bertemu denganmu."),
        ("Greetings. How is your day?", "Salam. Bagaimana harimu?"),
    ],
    &[
        ("What are you doing here?", "Sedang apa kau di sini?"),
        ("Any news around here?", "Ada kabar apa di sekitar sini?"),
        ("What do you do for a living?", "Apa pekerjaanmu sehari-hari?"),
    ],
    &[
        ("I need your help.", "Aku butuh bantuanmu."),
        ("I'm only passing by.", "Aku hanya lewat."),
        ("May I ask you something?", "Boleh aku bertanya sesuatu?"),
    ],
];

const ASKED: [Lines; OPTIONS] = [
    &[
        ("Yes, of course.", "Ya, tentu saja."),
        ("Yes, I think so.", "Ya, kurasa begitu."),
        ("You're right.", "Benar katamu."),
    ],
    &[
        ("Why do you ask?", "Kenapa kau bertanya begitu?"),
        ("What do you think yourself?", "Menurutmu sendiri bagaimana?"),
        ("What do you mean by that?", "Apa maksudmu dengan itu?"),
    ],
    &[
        ("No, I'm sorry.", "Tidak, maaf."),
        ("I'd rather not say.", "Aku lebih suka tidak menjawabnya."),
        ("No, not at all.", "Tidak, sama sekali tidak."),
    ],
];

const TOLD: [Lines; OPTIONS] = [
    &[
        ("I understand.", "Aku mengerti."),
        ("Thank you for telling me.", "Terima kasih sudah bercerita."),
        ("That makes sense.", "Masuk akal juga."),
    ],
    &[
        ("Tell me more about it.", "Ceritakan lebih banyak tentang itu."),
        ("Why is that?", "Kenapa bisa begitu?"),
        ("What happened then?", "Lalu apa yang terjadi?"),
    ],
    &[
        ("I don't quite agree.", "Aku kurang setuju denganmu."),
        ("I have to go. See you.", "Aku harus pergi. Sampai nanti."),
        ("Let's talk about something else.", "Mari bicarakan hal lain."),
    ],
];

const UNWILLING: [Lines; OPTIONS] = [
    &[
        ("I'm sorry to bother you.", "Maaf sudah mengganggumu."),
        ("I didn't mean to upset you.", "Aku tidak bermaksud membuatmu kesal."),
    ],
    &[
        ("Just one more thing.", "Satu hal lagi saja."),
        ("Did I say something wrong?", "Apa aku salah bicara?"),
    ],
    &[
        ("All right, goodbye.", "Baiklah, sampai jumpa."),
        ("I'll leave you alone then.", "Kalau begitu, kutinggalkan kau."),
    ],
];

/// A question that goes on with what they have spoken about.
fn about(topic: Topic) -> (&'static str, &'static str) {
    match topic {
        Topic::Family => ("How is your family?", "Bagaimana keadaan keluargamu?"),
        Topic::Ancestors => ("Who were they?", "Siapa mereka dahulu?"),
        Topic::Work => ("Is the work hard?", "Apakah pekerjaannya berat?"),
        Topic::Faith => ("Do you truly believe that?", "Kau sungguh percaya itu?"),
        Topic::Politics => ("Who decides that here?", "Siapa yang memutuskan itu di sini?"),
        Topic::Money => ("How much would it be?", "Berapa harganya?"),
        Topic::Love => ("How do you feel about it?", "Bagaimana perasaanmu soal itu?"),
        Topic::Health => ("Are you feeling better?", "Apa kau sudah lebih baik?"),
        Topic::Food => ("What do you like to eat?", "Kau suka makan apa?"),
        Topic::Feelings => ("Since when have you felt so?", "Sejak kapan kau merasa begitu?"),
        Topic::Past => ("What happened back then?", "Apa yang terjadi waktu itu?"),
        Topic::Weather => ("Will the weather hold?", "Apa cuacanya akan bertahan?"),
    }
}

impl Conversation {
    /// What a voice is asked for the player's next lines. It begins like the
    /// next moment does ([`Conversation::ahead`]), which is then read already.
    pub fn options(&self, society: &Society) -> String {
        let mut s = self.ahead(society);
        let name = society.get(&self.npc).map_or("them", |p| p.name.as_str());
        let language = self.lang.pick("English", "Indonesian");
        let first = if self.lines.is_empty() {
            "They open the conversation."
        } else {
            "They answer the last words above."
        };
        let _ = write!(
            s,
            "\nNow it is the Player's turn. Do not speak as {name}. Write three different \
             lines the Player could say next to {name}, in {language}, each of 3 to 10 words, \
             spoken by the Player (\"I\" is the Player). {first} \
             The first is friendly or agrees. The second asks a question about it. \
             The third disagrees, refuses or takes leave. \
             No names in front, no stage directions, no promises of what the Player owns.\n\
             Answer with one JSON object only: {{\"options\":[\"...\",\"...\",\"...\"]}}"
        );
        s
    }

    /// The mind's own lines for the player, without a voice.
    pub fn own_options(&self, society: &Society) -> Vec<String> {
        let heard = self.lines.iter().rev().find(|l| l.speaker == Speaker::Npc);
        let said = |line: &str| {
            self.lines
                .iter()
                .any(|l| l.speaker == Speaker::Player && l.text == line)
        };
        let pools = match heard {
            None => &HELLO,
            Some(_) if self.reluctant => &UNWILLING,
            Some(l) if l.text.contains('?') => &ASKED,
            Some(_) => &TOLD,
        };
        let seed = society.seed ^ hash_str(&self.npc.0);
        let word = |(en, id): (&'static str, &'static str)| match self.lang {
            Lang::En => en,
            Lang::Id => id,
        };
        let mut lines: Vec<String> = pools
            .iter()
            .enumerate()
            .map(|(k, pool)| {
                let from = index(seed, &[0x0971, self.lines.len() as u64, k as u64], pool.len());
                // Not what they have said before, as long as there is another.
                (0..pool.len())
                    .map(|n| word(pool[(from + n) % pool.len()]))
                    .find(|l| !said(l))
                    .unwrap_or(word(pool[from]))
                    .to_owned()
            })
            .collect();
        if let Some(l) = heard.filter(|l| !self.reluctant && !l.text.contains('?')) {
            let words = tokenize(&l.text);
            let topic = TOPIC_CUES
                .iter()
                .find(|(_, cues)| words.iter().any(|w| cues.contains(&w.as_str())));
            if let Some(line) = topic.map(|(t, _)| word(about(*t))).filter(|l| !said(l)) {
                line.clone_into(&mut lines[1]);
            }
        }
        lines
    }
}
