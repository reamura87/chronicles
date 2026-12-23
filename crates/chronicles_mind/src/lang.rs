//! Bilingual support: English and Indonesian. Tokenizing, light
//! morphology, language detection and paired strings.
use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum Lang {
    #[default]
    En,
    Id,
}

impl Lang {
    pub fn pick<'a>(self, en: &'a str, id: &'a str) -> &'a str {
        match self {
            Lang::En => en,
            Lang::Id => id,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Id => "Bahasa Indonesia",
        }
    }
}

/// A short string written in both languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bi {
    pub en: &'static str,
    pub id: &'static str,
}

impl Bi {
    pub const fn new(en: &'static str, id: &'static str) -> Self {
        Self { en, id }
    }

    pub fn get(self, lang: Lang) -> &'static str {
        lang.pick(self.en, self.id)
    }
}

/// Lowercase words with punctuation removed. Apostrophes inside words are kept
/// ("don't"), hyphenated Indonesian reduplication is split ("teman-teman").
pub fn tokenize(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    for ch in text.chars().flat_map(char::to_lowercase) {
        if ch.is_alphanumeric() || (ch == '\'' && !word.is_empty()) {
            word.push(ch);
        } else if !word.is_empty() {
            words.push(std::mem::take(&mut word).trim_end_matches('\'').to_owned());
        }
    }
    if !word.is_empty() {
        words.push(word.trim_end_matches('\'').to_owned());
    }
    words
}

/// Strip common Indonesian clitics and particles so "rumahmu", "rumahnya"
/// and "rumah" meet in the lexicon. English words pass through unchanged.
pub fn stem_id(word: &str) -> &str {
    for suffix in ["nya", "lah", "kah", "pun", "ku", "mu"] {
        if word.len() >= suffix.len() + 3 {
            if let Some(stem) = word.strip_suffix(suffix) {
                return stem;
            }
        }
    }
    word
}

const EN_MARKERS: &[&str] = &[
    "the", "you", "is", "are", "i", "my", "your", "what", "and", "to", "of", "do", "have",
    "please", "it", "how", "me", "we", "this", "that", "was", "will", "not", "can", "with", "for",
    "a", "an", "be", "hello",
];
const ID_MARKERS: &[&str] = &[
    "yang",
    "dan",
    "aku",
    "saya",
    "kamu",
    "anda",
    "apa",
    "ini",
    "itu",
    "tidak",
    "ada",
    "di",
    "ke",
    "dari",
    "dengan",
    "untuk",
    "mau",
    "sudah",
    "belum",
    "bisa",
    "tolong",
    "terima",
    "kasih",
    "gue",
    "lu",
    "kau",
    "engkau",
    "hamba",
    "bapak",
    "ibu",
    "kenapa",
    "bagaimana",
    "siapa",
    "sini",
    "mana",
    "juga",
    "akan",
    "jangan",
    "halo",
    "permisi",
    "pak",
    "bu",
    "saja",
    "aja",
    "baik",
    "punya",
    "nggak",
    "gak",
    "dong",
    "sih",
    "kok",
    "lagi",
    "sedang",
    "hari",
    "kami",
    "kita",
    "mereka",
    "dia",
    "beliau",
    "tuan",
    "paduka",
    "maaf",
    "selamat",
    "pagi",
    "malam",
];

/// More words that say nothing by themselves, in both languages.
const PLAIN: &[&str] = &[
    "tentang",
    "soal",
    "mengenai",
    "untuk",
    "dengan",
    "dari",
    "pada",
    "kepada",
    "karena",
    "sebab",
    "kalau",
    "jika",
    "ketika",
    "saat",
    "waktu",
    "sudah",
    "belum",
    "akan",
    "sedang",
    "masih",
    "juga",
    "lagi",
    "sangat",
    "sekali",
    "banget",
    "bisa",
    "boleh",
    "harus",
    "mau",
    "ingin",
    "ada",
    "adalah",
    "itu",
    "dia",
    "mereka",
    "kami",
    "kita",
    "kau",
    "engkau",
    "seperti",
    "tidak",
    "bukan",
    "jangan",
    "saja",
    "hanya",
    "tapi",
    "tetapi",
    "atau",
    "bagi",
    "oleh",
    "sini",
    "situ",
    "sana",
    "bagaimana",
    "kenapa",
    "mengapa",
    "siapa",
    "mana",
    "kapan",
    "about",
    "from",
    "when",
    "because",
    "there",
    "they",
    "them",
    "their",
    "would",
    "could",
    "should",
    "just",
    "very",
    "really",
    "some",
    "any",
    "been",
    "were",
    "which",
    "who",
    "where",
    "why",
    "did",
    "does",
    "don't",
    "but",
    "then",
    "than",
    "here",
    "she",
    "him",
    "her",
    "his",
    "our",
    "has",
    "had",
    "want",
    "going",
];

/// Whether a word only holds a sentence together and says nothing by itself.
pub fn is_function_word(word: &str) -> bool {
    let stem = stem_id(word);
    EN_MARKERS.contains(&word)
        || PLAIN.contains(&word)
        || ID_MARKERS.contains(&stem)
        || PLAIN.contains(&stem)
}

/// Decide between English and Indonesian from function words. Ties keep `fallback`.
pub fn detect(tokens: &[String], fallback: Lang) -> Lang {
    let en = tokens
        .iter()
        .filter(|t| EN_MARKERS.contains(&t.as_str()))
        .count();
    let id = tokens
        .iter()
        .filter(|t| ID_MARKERS.contains(&stem_id(t)))
        .count();
    match en.cmp(&id) {
        std::cmp::Ordering::Greater => Lang::En,
        std::cmp::Ordering::Less => Lang::Id,
        std::cmp::Ordering::Equal => fallback,
    }
}

/// Word-bigram shingles used for repetition detection.
pub fn shingles(tokens: &[String]) -> std::collections::BTreeSet<String> {
    let mut set: std::collections::BTreeSet<String> = tokens.iter().cloned().collect();
    for pair in tokens.windows(2) {
        set.insert(format!("{} {}", pair[0], pair[1]));
    }
    set
}

/// Jaccard similarity of two shingle sets in `[0, 1]`.
pub fn similarity(
    a: &std::collections::BTreeSet<String>,
    b: &std::collections::BTreeSet<String>,
) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let shared = a.intersection(b).count() as f32;
    shared / a.union(b).count() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_both_languages_and_detects_them() {
        let en = tokenize("Hello, my lord! How's your family?");
        assert_eq!(en, ["hello", "my", "lord", "how's", "your", "family"]);
        assert_eq!(detect(&en, Lang::Id), Lang::En);
        let id = tokenize("Permisi Pak, apakah keluargamu baik-baik saja?");
        assert_eq!(detect(&id, Lang::En), Lang::Id);
        assert_eq!(stem_id("keluargamu"), "keluarga");
        assert_eq!(stem_id("rumahnya"), "rumah");
        assert_eq!(stem_id("aku"), "aku");
    }

    #[test]
    fn similarity_spots_repeated_lines() {
        let a = shingles(&tokenize("You look beautiful today"));
        let b = shingles(&tokenize("you look beautiful today!"));
        let c = shingles(&tokenize("Where is the market?"));
        assert!(similarity(&a, &b) > 0.95);
        assert!(similarity(&a, &c) < 0.2);
    }
}
