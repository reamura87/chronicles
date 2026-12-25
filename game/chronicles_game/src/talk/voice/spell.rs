//! From Indonesian spelling to sounds. Words arrive as they are written, in
//! the middle of a reply that a language model is still composing, so nothing
//! here looks further than the word itself and its neighbours. Every sound
//! remembers which letters it stands for, and the captions follow it.
use super::prosody::vowel;

/// A sound and the letters it stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Phone {
    pub c: char,
    pub from: f32,
    pub to: f32,
    /// Counted from the first syllable of the word.
    pub syllable: u8,
    /// The same letters as counted in the word as it is said.
    pub first: usize,
    pub last: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Word {
    /// In lower case, as it is said: "yg" is "yang".
    pub text: String,
    pub phones: Vec<Phone>,
    pub syllables: u8,
    /// The syllable that stands out when the word does.
    pub stress: u8,
}

/// Roots in which every e that is not in a prefix is said as in "enak".
const TALING: &str = "\
    adegan agen akses aneh atlet babe balet bebas bebek becak becek beda bejat bekti bela \
    bemo bengkel bengkok bensin benteng beo beres besok beta beton boleh boneka cafe cek \
    cetak cetek cewek copet debat definisi dekorasi demo deni desa desain desember detail \
    dewa dewan dewasa dewi dokumen dokumenter drama ecer edan edi edit efek ejek eka eko \
    ekonomi ekor eksis eksperimen ekspresi elemen elite ella elok ember emosi enak energi \
    enteng era erna eropa es esok etika etis evi feri frekuensi gede gembok gendong gepeng \
    gerai geser goreng hebat heboh hello helm hemat hendra heni heran hesti hewan hewani \
    hotel ide ideal identik identitas intelek internet jeda jejer jelek jelly kafe kakek \
    kaleng karet karier kaset kecap kecoa kedele keju kelas kelereng kemah kere keren \
    keripik kode koleksi komentar kompeten konsekuensi konsep konser konteks koper lebar \
    legenda leher lele leleh lem lemari lembek lemon lena lereng lesu lewat loket mantel \
    materi medali medan media mega meja meler memang menteng menteri merah merek mesra meter \
    metode mewah misteri model moderen modern momen moneter monyet nenek neon novel november \
    objek obyek oke oleh oleng onde ondel oven paket pamer parade peci pelek pelet pena \
    pendek peot pepes permanen permen pesona pesta piket plester poster premi presiden \
    prestasi problem profesi profesor projek proses protes proyek ramen reda rekam rekan \
    rekor rela rem remeh remote reni reog repot resep resepsi restoran reuni roket sate \
    sehat sekretaris sektor selai sembrono semester sen sena sendok senter sentimen sepele \
    september seret serius sesi setan setel sewa sobek sore subjek sukses supel tante teh \
    teknik teknologi teks tele televisi tema tembak tembok tempe tempo tenda tengok tenis \
    teori teras teror tes tetes tewas toge toilet tokek universitas veteran video warteg \
    yeni ";

/// Words whose vowels follow no rule, each e in turn: 0 as in "enam",
/// 1 as in "enak".
const MIXED: &[(&str, &[u8])] = &[
    ("kereta", &[0, 1]),
    ("sepeda", &[0, 1]),
    ("mereka", &[0, 1]),
    ("merdeka", &[0, 1]),
    ("tempel", &[0, 1]),
    ("segel", &[0, 1]),
    ("ember", &[1, 0]),
    ("jendela", &[0, 1]),
    ("lentera", &[0, 1]),
    ("rezeki", &[0, 1]),
    ("rejeki", &[0, 1]),
    ("gede", &[0, 1]),
    ("kedele", &[0, 1]),
    ("telepon", &[0, 0]),
    ("desember", &[1, 0]),
    ("september", &[1, 0]),
    ("november", &[1, 0]),
    ("meter", &[1, 0]),
    ("poster", &[0]),
    ("semester", &[1, 1, 0]),
    ("menteri", &[0, 0]),
    ("negeri", &[0, 0]),
    ("cerewet", &[0, 1, 1]),
    ("serempet", &[0, 1, 1]),
    ("kelereng", &[0, 1, 1]),
    ("setrika", &[0]),
    ("materi", &[1]),
    ("perempuan", &[0, 0]),
    ("kemeja", &[0, 1]),
    ("belenggu", &[0, 0]),
    ("kecewa", &[0, 1]),
    ("peleton", &[0, 1]),
    ("selesai", &[0, 0]),
    ("selera", &[0, 1]),
    ("sederhana", &[0, 0]),
    ("sementara", &[0, 0]),
    ("senter", &[1, 0]),
    ("leher", &[1, 1]),
    ("elemen", &[1, 1, 1]),
];

/// Everyday speech that turned an a into the e of "enam".
const PEPET: &str = " bener seneng temen kesel sebel pegel lemes gemes seger cepet deket inget males \
    anget cakep mantep item asem pinter sumber apel kabel panel sambel wortel artikel seken malem \
    dalem macem pait asep sirep geter laper ngeper keker ";

fn listed(list: &str, word: &str) -> bool {
    list.split_ascii_whitespace().any(|w| w == word)
}

const PREFIXES: &[&str] = &[
    "memper", "keber", "keter", "diper", "seper", "menge", "meng", "peng", "meny", "peny", "mem",
    "pem", "men", "pen", "ber", "ter", "per", "me", "pe", "ke", "se", "di", "be", "te",
];
const SUFFIXES: &[&str] = &[
    "kannya", "annya", "kanku", "kanmu", "inya", "nya", "kan", "lah", "kah", "pun", "ku", "mu",
    "an", "i",
];

/// The way each e of `word` is said, in turn.
fn e_sounds(word: &str) -> Vec<u8> {
    let count = word.matches('e').count();
    let known = |root: &str| -> Option<Vec<u8>> {
        if let Some((_, v)) = MIXED.iter().find(|(w, _)| *w == root) {
            return Some(v.to_vec());
        }
        let n = root.matches('e').count();
        if listed(PEPET, root) {
            return Some(vec![0; n]);
        }
        listed(TALING, root).then(|| {
            // "-er" at the end of a borrowed word is weak: "koper", "meter".
            let mut v = vec![1; n];
            if n > 1 && root.ends_with("er") {
                v[n - 1] = 0;
            }
            v
        })
    };
    if count == 0 {
        return Vec::new();
    }
    if let Some(v) = known(word) {
        return v;
    }
    let mut stems = vec![word];
    for s in SUFFIXES {
        if let Some(stem) = word.strip_suffix(s).filter(|w| w.len() > 2) {
            stems.push(stem);
        }
    }
    // The prefix is always weak, and it may have swallowed the first letter
    // of the root: "menyewa" from "sewa".
    for stem in &stems {
        if let Some(v) = known(stem) {
            let mut all = v;
            all.resize(count, 0);
            return all;
        }
        for p in PREFIXES {
            let Some(root) = stem.strip_prefix(p).filter(|r| r.len() > 1) else {
                continue;
            };
            let lost = match *p {
                "meng" | "peng" => "k",
                "meny" | "peny" => "s",
                "mem" | "pem" => "p",
                "men" | "pen" => "t",
                _ => "",
            };
            let found = known(root)
                .or_else(|| (!lost.is_empty()).then(|| known(&format!("{lost}{root}")))?);
            if let Some(v) = found {
                let mut all = vec![0; p.matches('e').count()];
                all.extend(v);
                all.resize(count, 0);
                return all;
            }
        }
    }
    // Otherwise only the last syllable of the root says it openly: "sore",
    // "karet", "kaleng", but "sumber".
    let letters: Vec<char> = word.chars().collect();
    let mut out = Vec::with_capacity(count);
    for (i, _) in letters.iter().enumerate().filter(|(_, c)| **c == 'e') {
        let rest: String = letters[i + 1..].iter().collect();
        let earlier = letters[..i].iter().any(|&c| vowel(c));
        let open = rest.is_empty() && letters.len() > 2;
        let shut = earlier && matches!(rest.as_str(), "k" | "t" | "ng" | "h" | "p" | "s" | "n");
        out.push(u8::from(open || shut));
    }
    // "e" repeated in a short word is the same both times: "lebek".
    if count == 2 && out == [0, 1] && letters.len() <= 6 && !letters.ends_with(&['e']) {
        out[0] = 1;
    }
    out
}

/// The names of the letters, for "KTP" and the like.
fn letter(c: char) -> &'static str {
    match c {
        'a' => "a",
        'b' => "bé",
        'c' => "cé",
        'd' => "dé",
        'e' => "é",
        'f' => "éf",
        'g' => "gé",
        'h' => "ha",
        'i' => "i",
        'j' => "jé",
        'k' => "ka",
        'l' => "él",
        'm' => "ém",
        'n' => "én",
        'o' => "o",
        'p' => "pé",
        'q' => "ki",
        'r' => "ér",
        's' => "és",
        't' => "té",
        'u' => "u",
        'v' => "fé",
        'w' => "wé",
        'x' => "éks",
        'y' => "yé",
        'z' => "zét",
        _ => "",
    }
}

const SHORT: &[(&str, &str)] = &[
    ("yg", "yang"),
    ("dgn", "dengan"),
    ("utk", "untuk"),
    ("tdk", "tidak"),
    ("gak", "enggak"),
    ("ga", "enggak"),
    ("gk", "enggak"),
    ("krn", "karena"),
    ("sdh", "sudah"),
    ("blm", "belum"),
    ("bgt", "banget"),
    ("jgn", "jangan"),
    ("dll", "dan lain-lain"),
    ("dsb", "dan sebagainya"),
    ("dst", "dan seterusnya"),
    ("dr", "dokter"),
    ("jl", "jalan"),
    ("km", "kilométer"),
    ("kg", "kilogram"),
    ("cm", "séntiméter"),
    ("rp", "rupiah"),
    ("hmm", "hemm"),
    ("hm", "hemm"),
];

fn below_thousand(n: u64, out: &mut Vec<&'static str>) {
    const ONES: [&str; 10] = [
        "nol", "satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan",
    ];
    let (h, t, o) = (n / 100, n / 10 % 10, n % 10);
    match h {
        0 => {}
        1 => out.push("seratus"),
        _ => out.extend([ONES[h as usize], "ratus"]),
    }
    match (t, o) {
        (0, 0) => {}
        (0, _) => out.push(ONES[o as usize]),
        (1, 0) => out.push("sepuluh"),
        (1, 1) => out.push("sebelas"),
        (1, _) => out.extend([ONES[o as usize], "belas"]),
        _ => {
            out.extend([ONES[t as usize], "puluh"]);
            if o > 0 {
                out.push(ONES[o as usize]);
            }
        }
    }
}

pub(super) fn number(n: u64) -> Vec<&'static str> {
    if n == 0 {
        return vec!["nol"];
    }
    let mut out = Vec::new();
    for (size, name) in [
        (1_000_000_000_000, "triliun"),
        (1_000_000_000, "miliar"),
        (1_000_000, "juta"),
        (1_000, "ribu"),
    ] {
        let part = n / size % 1000;
        if part == 1 && size == 1000 {
            out.push("seribu");
        } else if part > 0 {
            below_thousand(part, &mut out);
            out.push(name);
        }
    }
    below_thousand(n % 1000, &mut out);
    out
}

/// "10.000" and "3,5" and "07.30", as people say them.
fn figures(text: &str) -> Vec<&'static str> {
    const DIGITS: [&str; 10] = [
        "nol", "satu", "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan",
    ];
    let spell = |t: &str| {
        t.bytes()
            .filter(u8::is_ascii_digit)
            .map(|b| DIGITS[(b - b'0') as usize])
            .collect::<Vec<_>>()
    };
    let whole = |t: &str| match t.parse::<u64>() {
        Ok(n) if n < 1_000_000_000_000_000 => number(n),
        _ => spell(t),
    };
    let (main, rest) = text.split_once(',').unwrap_or((text, ""));
    let groups: Vec<&str> = main.split(['.', ':']).collect();
    let mut out = if groups.len() > 1 && groups[1..].iter().all(|g| g.len() == 3) {
        whole(&groups.concat())
    } else {
        // An hour and its minutes.
        groups.iter().flat_map(|g| whole(g)).collect()
    };
    if !rest.is_empty() {
        out.push("koma");
        out.extend(spell(rest));
    }
    out
}

/// The sounds of one written word without affixes torn off, before syllables.
/// The e of "enak" may be marked é.
fn sounds(word: &str) -> Vec<(char, usize, usize)> {
    let w: Vec<char> = word.chars().collect();
    let plain: String = w.iter().map(|&c| if c == 'é' { 'e' } else { c }).collect();
    let e = if word.contains('é') {
        w.iter()
            .filter(|c| matches!(c, 'e' | 'é'))
            .map(|&c| u8::from(c == 'é'))
            .collect()
    } else {
        e_sounds(&plain)
    };
    let mut seen = 0;
    let mut out: Vec<(char, usize, usize)> = Vec::with_capacity(w.len() + 2);
    let at = |i: usize| w.get(i).copied().unwrap_or(' ');
    let v = |c: char| vowel(c) || c == 'é';
    let mut i = 0;
    while i < w.len() {
        let (c, n) = (w[i], at(i + 1));
        let mut span = 1;
        let sound = match (c, n) {
            ('n', 'g') => {
                span = 2;
                'ŋ'
            }
            ('n', 'y') => {
                span = 2;
                'ɲ'
            }
            ('s', 'y') => {
                span = 2;
                'ʃ'
            }
            ('k', 'h') => {
                span = 2;
                'x'
            }
            ('n', 'c' | 'j') => 'ɲ',
            ('n', 'k') => 'ŋ',
            ('e' | 'é', _) => {
                seen += 1;
                if e.get(seen - 1) == Some(&1) {
                    'e'
                } else {
                    'ə'
                }
            }
            ('x', _) => {
                out.push(('k', i, i + 1));
                's'
            }
            ('q', _) => 'k',
            ('v', _) => 'f',
            // The end of a word is not voiced and hardly let go.
            ('b', ' ') => 'p',
            ('d', ' ') => 't',
            ('g', ' ') => 'k',
            // "tidak" and "tidaknya", but not "takdir" or "masakan".
            ('k', ' ') => 'ʔ',
            ('k', 'n' | 'l' | 'm') if i > 1 && v(w[i - 1]) => 'ʔ',
            ('y', ' ') => 'i',
            _ if c.is_ascii_alphabetic() => c,
            _ => {
                i += 1;
                continue;
            }
        };
        // Doubled consonants are said once.
        if n == c && !v(c) {
            span = 2;
        }
        if v(c) && i > 0 && v(w[i - 1]) {
            let before = w[i - 1];
            let closing = v(at(i + 2)) && !v(n) || n == ' ';
            match (before, c) {
                // "saat", "maaf", "keadaan".
                ('a', 'a') | ('o', 'o') | ('e', 'a' | 'e' | 'i' | 'o' | 'u') => {
                    out.push(('ʔ', i, i));
                }
                // One gliding syllable in "pantai" and "bagaimana", two in
                // "baik", "laut" and "mau".
                ('a' | 'o', 'i') if closing && i > 1 => {
                    out.push(('y', i, i + 1));
                    i += 1;
                    continue;
                }
                ('a', 'u')
                    if closing && i > 1 && !matches!(plain.as_str(), "mau" | "bau" | "tau") =>
                {
                    out.push(('w', i, i + 1));
                    i += 1;
                    continue;
                }
                _ => {}
            }
        }
        out.push((sound, i, i + span));
        i += span;
    }
    out
}

/// Numbers the syllables and settles the vowels that depend on them.
fn syllables(phones: &mut [Phone]) -> (u8, u8) {
    let nuclei: Vec<usize> = (0..phones.len()).filter(|&i| vowel(phones[i].c)).collect();
    if nuclei.is_empty() {
        return (1, 0);
    }
    for (s, &i) in nuclei.iter().enumerate() {
        let begin = if s == 0 {
            0
        } else {
            // What lies between two vowels belongs to the second, but of two
            // consonants the first closes the syllable before: "man-di".
            // "pu-tri" and "is-tri" keep the pair.
            let before = nuclei[s - 1];
            let between = i - before - 1;
            let pair = between >= 2
                && matches!(phones[i - 1].c, 'r' | 'l')
                && matches!(
                    phones[i - 2].c,
                    'p' | 'b' | 't' | 'd' | 'k' | 'g' | 'f' | 's'
                );
            match between {
                0 => i,
                1 if matches!(phones[i - 1].c, 'y' | 'w') && phones[i - 1].to > phones[i].from => i,
                _ if pair => i - 2,
                _ => i - 1,
            }
        };
        for p in &mut phones[begin..] {
            p.syllable = s as u8;
        }
    }
    let count = nuclei.len() as u8;
    for (s, &i) in nuclei.iter().enumerate() {
        let closed = phones
            .get(i + 1)
            .is_some_and(|p| p.syllable == s as u8 && !matches!(p.c, 'y' | 'w'));
        let last = s + 1 == nuclei.len();
        let c = &mut phones[i].c;
        *c = match *c {
            'e' if closed => 'ɛ',
            'o' if closed => 'ɔ',
            'i' if closed && last => 'ɪ',
            'u' if closed && last => 'ʊ',
            c => c,
        };
    }
    // An open e or o follows the one after it: "nɛnɛk", "bɔbɔk".
    for s in (1..nuclei.len()).rev() {
        let next = phones[nuclei[s]].c;
        let c = &mut phones[nuclei[s - 1]].c;
        match (*c, next) {
            ('e', 'ɛ') => *c = 'ɛ',
            ('o', 'ɔ') => *c = 'ɔ',
            _ => {}
        }
    }
    // The last syllable but one, unless its vowel is too weak to carry it.
    let mut stress = count.saturating_sub(2);
    if count > 1 && phones[nuclei[stress as usize]].c == 'ə' {
        stress = count - 1;
    }
    (count, stress)
}

/// Says one run of letters or figures. `from` is where it stands in the line.
pub(super) fn word(written: &str, from: usize, before: &str, after: &str) -> Vec<Word> {
    let lower = written.to_lowercase();
    let length = written.chars().count();
    let digits = written.starts_with(|c: char| c.is_ascii_digit());
    let vowels = lower.chars().any(vowel);
    let capitals = length > 1
        && length < 6
        && written.chars().all(|c| c.is_ascii_uppercase())
        && (!vowels
            || length <= 3
                && !matches!(
                    lower.as_str(),
                    "aku"
                        | "ya"
                        | "ayo"
                        | "itu"
                        | "ini"
                        | "kau"
                        | "apa"
                        | "ada"
                        | "di"
                        | "ke"
                        | "dia"
                        | "oh"
                        | "ah"
                        | "hai"
                        | "mau"
                        | "dan"
                ));
    let near = |w: &str| {
        matches!(
            w,
            "makan" | "goreng" | "tempe" | "masak" | "beli" | "sepotong" | "dan" | "bacem" | "isi"
        )
    };
    let said: Vec<String> = if digits {
        figures(written).into_iter().map(str::to_owned).collect()
    } else if let Some((_, long)) = SHORT.iter().find(|(s, _)| *s == lower) {
        long.split([' ', '-']).map(str::to_owned).collect()
    } else if capitals || !vowels && lower.chars().all(|c| c.is_ascii_alphabetic()) && length > 1 {
        vec![lower.chars().map(letter).collect()]
    } else {
        match lower.as_str() {
            // To know loses its h in speech; bean curd keeps it.
            "tahu" if !near(before) && after != "goreng" && after != "tempe" => vec!["tau".into()],
            // A muster at dawn, not the fruit.
            "apel" if matches!(after, "pagi" | "siang" | "malam" | "bendera") => {
                vec!["apél".into()]
            }
            _ => vec![lower.clone()],
        }
    };
    // Letters that were rewritten share the caption evenly.
    let direct = said.len() == 1 && said[0].chars().count() == length;
    let total: usize = said.iter().map(|w| w.chars().count()).sum();
    let mut gone = 0;
    said.into_iter()
        .map(|text| {
            let place = |i: usize| {
                let i = if direct {
                    i as f32
                } else {
                    (gone + i) as f32 / total.max(1) as f32 * length as f32
                };
                from as f32 + i
            };
            let mut phones: Vec<Phone> = sounds(&text)
                .into_iter()
                .map(|(c, a, b)| Phone {
                    c,
                    from: place(a),
                    to: place(b),
                    syllable: 0,
                    first: a,
                    last: b,
                })
                .collect();
            gone += text.chars().count();
            let (syllables, stress) = syllables(&mut phones);
            let text = text.replace('é', "e");
            Word {
                text,
                phones,
                syllables,
                stress,
            }
        })
        .filter(|w| !w.phones.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(text: &str) -> String {
        word(text, 0, "", "")
            .iter()
            .map(|w| {
                let mut s = String::new();
                let mut last = 0;
                for p in &w.phones {
                    if p.syllable != last {
                        s.push('.');
                        last = p.syllable;
                    }
                    s.push(p.c);
                }
                s
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn everyday_words_are_said_as_indonesians_say_them() {
        for (written, said) in [
            ("selamat", "sə.la.mat"),
            ("bagaimana", "ba.gay.ma.na"),
            ("besok", "be.sɔʔ"),
            ("berangkat", "bə.raŋ.kat"),
            ("menyakitimu", "mə.ɲa.ki.ti.mu"),
            ("Maafkan", "ma.ʔaf.kan"),
            ("senang", "sə.naŋ"),
            ("akhirnya", "a.xir.ɲa"),
            ("enak", "e.naʔ"),
            ("enam", "ə.nam"),
            ("nenek", "nɛ.nɛʔ"),
            ("mereka", "mə.re.ka"),
            ("menyewa", "mə.ɲe.wa"),
            ("perbedaan", "pər.be.da.ʔan"),
            ("pantai", "pan.tay"),
            ("baik", "ba.ɪʔ"),
            ("pulau", "pu.law"),
            ("laut", "la.ʊt"),
            ("janji", "jaɲ.ji"),
            ("istri", "is.tri"),
            ("tunggu", "tuŋ.gu"),
            ("masyarakat", "ma.ʃa.ra.kat"),
            ("sumber", "sum.bər"),
            ("anaknya", "a.naʔ.ɲa"),
            ("tahu", "ta.u"),
            ("kota", "ko.ta"),
        ] {
            assert_eq!(say(written), said, "{written}");
        }
    }

    #[test]
    fn figures_and_short_forms_become_words_that_keep_their_place() {
        let text = |w: &str| {
            word(w, 0, "", "")
                .iter()
                .map(|w| w.text.clone())
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(text("17"), "tujuh belas");
        assert_eq!(text("1945"), "seribu sembilan ratus empat puluh lima");
        assert_eq!(text("10.000"), "sepuluh ribu");
        assert_eq!(text("3,5"), "tiga koma lima");
        assert_eq!(text("yg"), "yang");
        assert_eq!(say("KTP"), "ka.te.pe");
        let words = word("250", 7, "", "");
        assert_eq!(words[0].phones[0].from, 7.);
        assert_eq!(words.last().unwrap().phones.last().unwrap().to, 10.);
    }

    #[test]
    fn the_last_syllable_but_one_stands_out_unless_it_is_weak() {
        assert_eq!(word("pagi", 0, "", "")[0].stress, 0);
        assert_eq!(word("bertemu", 0, "", "")[0].stress, 2);
        assert_eq!(word("sekarang", 0, "", "")[0].stress, 1);
        assert_eq!(word("benar", 0, "", "")[0].stress, 1);
        // The bean curd one eats, and what one knows.
        assert_eq!(word("tahu", 0, "makan", "")[0].phones.len(), 4);
    }
}
