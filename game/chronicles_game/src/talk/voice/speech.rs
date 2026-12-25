//! Plans what is said: which sounds, how long each lasts, and the melody they
//! are carried on. A word is planned once the next one has arrived, because
//! its ending depends on whether the sentence goes on. What has been planned
//! never changes again, so a reply can be spoken while it is being written.
use super::{Cue, Speaker, prosody::vowel, spell};
use chronicles_time::DeterministicRng;
use std::collections::VecDeque;

/// What a mood does to a voice for as long as it lasts. The person stays the
/// same: all of it is added to, or multiplied with, what `Speaker` says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Manner {
    /// Semitones above the resting pitch.
    pub pitch: f32,
    /// How far the melody swings, 1 for a calm voice.
    pub range: f32,
    /// Decibels of effort: louder, and brighter with it.
    pub effort: f32,
    /// Slackness of the folds, in units of the glottal shape Rd.
    pub slack: f32,
    /// Breath that escapes with the voice.
    pub air: f32,
    /// Longer than usual if above 1.
    pub tempo: f32,
    pub pause: f32,
    pub tremor: f32,
    /// Lips drawn wide, or hanging when below zero.
    pub smile: f32,
    /// How much the ends of phrases are drawn out.
    pub linger: f32,
    /// How far the articulators reach: 1 is ordinary care.
    pub care: f32,
    /// Pulses of laughter in the vowels.
    pub laugh: f32,
    /// The folds do not beat at all.
    pub whisper: bool,
}

impl Default for Manner {
    fn default() -> Self {
        Self {
            pitch: 0.,
            range: 1.,
            effort: 0.,
            slack: 0.,
            air: 1.,
            tempo: 1.,
            pause: 1.,
            tremor: 0.,
            smile: 0.,
            linger: 0.,
            care: 1.,
            laugh: 0.,
            whisper: false,
        }
    }
}

impl Manner {
    pub(super) fn of(cue: Cue, strength: f32) -> Self {
        use Cue::*;
        // pitch, range, effort, slack, air, tempo, pause, tremor, smile, linger, care, laugh
        let v: [f32; 12] = match cue {
            Smile | Grateful | Proud => [
                1.8, 0.40, 1.5, -0.05, 0.10, -0.04, -0.10, 0., 1., 0.15, 0.05, 0.,
            ],
            Smirk => [0.3, 0.30, 0., 0.05, 0.10, 0.05, 0., 0., 0.7, 0.25, 0., 0.],
            Love => [
                0.6, 0.20, -2., 0.35, 0.80, 0.10, 0.15, 0., 0.6, 0.35, 0., 0.,
            ],
            Laugh => [3., 0.60, 2., 0.05, 0.40, -0.05, 0., 0., 1., 0.1, 0., 1.],
            Surprised => [
                3.6, 0.75, 3., -0.15, 0.20, -0.06, 0., 0., 0.2, 0.2, 0.05, 0.,
            ],
            Afraid => [
                3.2, 0.10, 0., 0.10, 0.90, -0.14, 0.1, 0.8, -0.2, -0.1, -0.05, 0.,
            ],
            Worried => [
                1.3, 0.05, -1., 0.15, 0.50, -0.03, 0.2, 0.35, -0.2, 0.1, 0., 0.,
            ],
            Pleading => [
                2.2, 0.35, 0., 0.15, 0.50, 0.08, 0.2, 0.4, -0.3, 0.45, 0., 0.,
            ],
            Cry => [
                2.4, 0.10, -1., 0.30, 1.10, 0.14, 0.4, 1., -0.6, 0.5, -0.1, 0.,
            ],
            Angry => [
                2.2, 0.50, 6., -0.45, -0.30, -0.06, -0.3, 0.05, -0.3, -0.3, 0.15, 0.,
            ],
            Annoyed | Disgust | Jealous => [
                0.4, 0.35, 3., -0.30, -0.20, -0.02, -0.1, 0., -0.3, 0., 0.05, 0.,
            ],
            Determined => [
                -0.3, 0.15, 3.5, -0.30, -0.20, 0.03, -0.1, 0., 0., -0.1, 0.12, 0.,
            ],
            Sad | Ashamed => [
                -1.6, -0.35, -4., 0.45, 0.80, 0.16, 0.45, 0.15, -0.7, 0.35, -0.10, 0.,
            ],
            Shy => [
                0.8, -0.20, -4., 0.45, 0.80, 0.05, 0.3, 0.1, 0.3, 0.3, -0.1, 0.,
            ],
            Tired => [
                -1.9, -0.40, -4., 0.50, 0.60, 0.24, 0.5, 0., -0.4, 0.3, -0.20, 0.,
            ],
            Curious => [1.2, 0.45, 0.5, 0., 0.05, 0., 0., 0., 0.2, 0.1, 0., 0.],
            Doubt | Confused => [0.3, 0.10, -1., 0.10, 0.10, 0.12, 0.3, 0., -0.1, 0.5, 0., 0.],
            Think => [-0.8, -0.30, -2., 0.10, 0.10, 0.14, 0.3, 0., 0., 0.6, 0., 0.],
            Cold => [
                -1.0, -0.45, -0.5, -0.10, -0.10, 0.05, 0.1, 0., -0.1, -0.1, 0.05, 0.,
            ],
            Relieved => [-0.4, 0.10, -2., 0.35, 0.70, 0.08, 0.2, 0., 0.5, 0.3, 0., 0.],
            Pain => [
                1.6, 0., 1., -0.35, 0.50, 0.08, 0.4, 0.6, -0.5, 0.2, -0.1, 0.,
            ],
            _ => [0.; 12],
        };
        let v = v.map(|x| x * strength.clamp(0., 1.));
        Self {
            pitch: v[0],
            range: 1. + v[1],
            effort: v[2],
            slack: v[3],
            air: 1. + v[4],
            tempo: 1. + v[5],
            pause: 1. + v[6],
            tremor: v[7],
            smile: v[8],
            linger: v[9],
            care: 1. + v[10],
            laugh: v[11],
            whisper: false,
        }
    }

    pub(super) fn whispering() -> Self {
        Self {
            whisper: true,
            effort: -4.,
            tempo: 1.08,
            care: 1.12,
            ..Self::default()
        }
    }

    pub(super) fn shouting() -> Self {
        Self {
            pitch: 7.,
            range: 1.35,
            effort: 10.,
            slack: -0.45,
            air: 0.7,
            tempo: 1.08,
            linger: 0.2,
            care: 1.25,
            ..Self::default()
        }
    }

    /// Nearly asleep.
    pub(super) fn drowsy() -> Self {
        Self::of(Cue::Tired, 1.)
    }

    pub(super) fn breathless() -> Self {
        Self {
            pitch: 1.2,
            range: 0.85,
            effort: -1.,
            slack: 0.55,
            air: 2.4,
            tempo: 0.92,
            pause: 1.1,
            care: 0.92,
            ..Self::default()
        }
    }
}

/// One planned sound, in seconds from the start of the line.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sound {
    /// A space is silence.
    pub c: char,
    pub start: f32,
    pub end: f32,
    /// Where a stop lets go.
    pub release: f32,
    pub from: f32,
    pub to: f32,
    /// How much the syllable stands out, from 0 to about 1.5.
    pub weight: f32,
    /// Decibels.
    pub level: f32,
    /// Closeness to the end of the sentence, 1 in the last syllable.
    pub close: f32,
    pub manner: Manner,
    /// A silence the script asks for: before which letter, and how long.
    pub hold: Option<(usize, f32)>,
    /// How deep a breath is drawn in this silence.
    pub inhale: f32,
    /// Nothing but silence follows, or came before.
    pub last: bool,
    pub first: bool,
}

/// The pitch a syllable strives for: semitones about the resting pitch, from
/// its beginning to its end, and how briskly.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tone {
    pub end: f32,
    pub begin_at: f32,
    pub end_at: f32,
    pub start: f32,
    pub rate: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Break {
    /// Only a space or a hyphen.
    #[default]
    None,
    Comma,
    Full,
    Question,
    Shout,
    Trail,
}

pub(super) struct Token {
    pub word: String,
    pub from: usize,
    pub to: usize,
    pub after: Break,
    /// Where the next word begins.
    pub next: usize,
}

pub(super) struct Speech {
    pub speaker: Speaker,
    pub chars: Vec<char>,
    marks: Vec<(usize, Cue, f32, f32)>,
    /// More words may still arrive.
    pub live: bool,
    /// Overrides the script's moods, for the laboratory.
    pub manner: Option<Manner>,
    pub at: usize,
    /// Seconds planned.
    pub planned: f32,
    pub sounds: VecDeque<Sound>,
    pub tones: VecDeque<Tone>,
    speed: f32,
    /// Seconds of voice since the last breath.
    spent: f32,
    /// Phrases and syllables since the sentence began.
    phrases: f32,
    syllables: f32,
    /// When the sentence began.
    opened: f32,
    /// The sentence asks with a word such as "apa".
    asks: bool,
    before: String,
    /// The words before this one have not been set down yet.
    fresh: bool,
    /// Milliseconds of a mark already waited for when the line was taken up.
    held: f32,
}

/// Lean on the next word, said quickly and low.
const LIGHT: &str = " di ke dan yang dari untuk dengan pada atau tapi tetapi karena kalau supaya agar \
    biar seperti saat sambil sudah akan bisa itu ini ya kok sih lah pun si para sang oleh bahwa jika \
    maka jadi telah masih kau ku deh dong nih tuh kan ";
/// Begin a phrase of their own.
pub(super) const OPEN: &str = " dan yang untuk dengan tapi tetapi atau karena kalau supaya agar biar seperti saat \
    sambil sebelum setelah sesudah ketika jika maka lalu kemudian bahwa sampai sehingga meski walau \
    menuju di ke dari ";
/// Belong to the phrase before them.
const TRAIL: &str =
    " ini itu lagi juga saja sekali pun ya kok sih lah deh dong nih tuh kan dulu nanti ";
const STRONG: &str = " sangat sekali jangan tidak bukan akhirnya benar paling terlalu sungguh harus \
    belum selalu semua hanya cuma pernah tunggu senang banget amat tolong awas cepat berhenti ";
const ASK: &str =
    " apa siapa kenapa mengapa kapan mana dimana kemana bagaimana gimana berapa ngapain ";

pub(super) fn listed(list: &str, word: &str) -> bool {
    list.split_ascii_whitespace().any(|w| w == word)
}

/// Milliseconds a sound takes in quick, relaxed speech, and the part of it
/// that no haste can remove.
fn length(c: char) -> (f32, f32) {
    match c {
        'a' => (94., 45.),
        'e' | 'ɛ' | 'o' | 'ɔ' => (88., 42.),
        'i' | 'u' => (70., 36.),
        'ɪ' | 'ʊ' => (68., 36.),
        'ə' => (50., 28.),
        'p' => (78., 54.),
        't' => (70., 48.),
        'k' => (76., 54.),
        'c' => (102., 76.),
        'b' => (62., 40.),
        'd' => (52., 34.),
        'g' => (54., 36.),
        'j' => (76., 56.),
        's' => (92., 62.),
        'ʃ' => (100., 70.),
        'f' => (86., 58.),
        'z' => (76., 54.),
        'x' => (80., 54.),
        'h' => (58., 34.),
        'm' => (68., 44.),
        'n' => (54., 32.),
        'ɲ' => (76., 50.),
        'ŋ' => (68., 46.),
        'l' => (56., 36.),
        'r' => (52., 40.),
        'w' => (58., 38.),
        'y' => (56., 36.),
        'ʔ' => (56., 36.),
        _ => (50., 30.),
    }
}

/// From where a stop lets go to where the next sound begins.
fn lag(c: char) -> f32 {
    match c {
        'p' => 0.012,
        't' => 0.016,
        'k' => 0.028,
        'c' => 0.052,
        'b' => 0.006,
        'd' => 0.008,
        'g' => 0.013,
        'j' => 0.026,
        _ => 0.,
    }
}

pub(super) fn stop(c: char) -> bool {
    matches!(c, 'p' | 't' | 'k' | 'c' | 'b' | 'd' | 'g' | 'j')
}

fn voiceless(c: char) -> bool {
    matches!(c, 'p' | 't' | 'k' | 'c' | 's' | 'ʃ' | 'f' | 'x' | 'h' | 'ʔ')
}

impl Speech {
    pub(super) fn new(speaker: Speaker, at: usize, held: f32, pace: f32) -> Self {
        Self {
            speaker,
            chars: Vec::new(),
            marks: Vec::new(),
            live: false,
            manner: None,
            at,
            planned: 0.,
            sounds: VecDeque::with_capacity(64),
            tones: VecDeque::with_capacity(32),
            speed: (34. / pace.max(1.)).clamp(0.80, 1.28) * speaker.duration * 1.06,
            spent: 0.,
            phrases: 0.,
            syllables: 0.,
            opened: 0.,
            asks: false,
            before: String::new(),
            fresh: true,
            held,
        }
    }

    /// Takes in what has been written since. Only the end may have grown.
    pub(super) fn feed(&mut self, text: &str, marks: impl Iterator<Item = (usize, Cue, f32, f32)>) {
        let known = self.chars.len();
        self.chars.extend(text.chars().skip(known));
        self.marks.clear();
        self.marks.extend(marks);
    }

    /// Everything has been planned and nothing more will come.
    pub(super) fn complete(&self) -> bool {
        !self.live && self.at >= self.chars.len()
    }

    fn inside(&self, i: usize) -> bool {
        let Some(&c) = self.chars.get(i) else {
            return false;
        };
        let digit = |j: Option<usize>| {
            j.and_then(|j| self.chars.get(j))
                .is_some_and(char::is_ascii_digit)
        };
        c.is_alphanumeric()
            || matches!(c, '.' | ',' | ':') && digit(i.checked_sub(1)) && digit(Some(i + 1))
    }

    /// The word at or after `at`, if enough has arrived to know it whole.
    pub(super) fn token(&self, at: usize) -> Option<Token> {
        let n = self.chars.len();
        let from = (at..n).find(|&i| self.inside(i))?;
        // Figures and letters part ways: "Rp5" and "jam7".
        let digit = self.chars[from].is_ascii_digit();
        let same = |i: usize| {
            self.inside(i)
                && !(self.chars[i].is_alphabetic() && digit)
                && !(self.chars[i].is_ascii_digit() && !digit)
        };
        let to = (from..n).find(|&i| !same(i)).unwrap_or(n);
        if to == n && self.live {
            return None;
        }
        let next = (to..n).find(|&i| self.inside(i));
        if next.is_none() && self.live {
            // A mark at the very end may still be followed by another.
            let last = self.chars[n - 1];
            if !matches!(last, '.' | '!' | '?' | ',') || n - to < 2 {
                return None;
            }
        }
        let next = next.unwrap_or(n);
        let between = &self.chars[to..next];
        let has = |c: char| between.contains(&c);
        let dots = between.iter().filter(|&&c| c == '.').count();
        let after = if has('?') {
            Break::Question
        } else if has('!') {
            Break::Shout
        } else if has('…') || dots >= 2 {
            Break::Trail
        } else if dots == 1 || has('\n') {
            Break::Full
        } else if has(',') || has(';') || has(':') || has('—') || has('–') || has('(') || has(')')
        {
            Break::Comma
        } else if next == n && !self.live {
            Break::Full
        } else {
            Break::None
        };
        Some(Token {
            word: self.chars[from..to].iter().collect(),
            from,
            to,
            after,
            next,
        })
    }

    /// How the sentence will end, if that has been written already. Nothing
    /// waits for it.
    fn heading(&self, from: usize) -> Break {
        let ahead = self.chars.get(from..).unwrap_or_default();
        for (i, c) in ahead.iter().enumerate().take(160) {
            match c {
                '?' => return Break::Question,
                '!' => return Break::Shout,
                '…' | '\n' => return Break::Trail,
                '.' if !self.inside(from + i) => return Break::Full,
                _ => {}
            }
        }
        Break::None
    }

    pub(super) fn mood(&self, at: usize) -> Manner {
        self.manner.unwrap_or_else(|| {
            self.marks
                .iter()
                .rfind(|m| m.0 <= at && !m.1.passing())
                .map_or(Manner::default(), |m| Manner::of(m.1, m.2))
        })
    }

    /// The feeling at a letter, how strong, and where in the line it began.
    pub(super) fn cue(&self, at: usize) -> (Cue, f32, usize) {
        self.marks
            .iter()
            .rfind(|m| m.0 <= at && !m.1.passing())
            .map_or((Cue::Calm, 0., 0), |m| (m.1, m.2, m.0))
    }

    /// Holds on for a moment where the last word ended.
    pub(super) fn wait(&mut self, seconds: f32) {
        self.finish();
        let at = self.sounds.back().map_or(self.at as f32, |s| s.to);
        match self.sounds.back_mut() {
            Some(s) if s.c == ' ' && s.hold.is_none() => {
                s.end += seconds;
                self.planned += seconds;
            }
            _ => self.silence(seconds, at, at, 0., None),
        }
    }

    pub(super) fn silence(
        &mut self,
        seconds: f32,
        from: f32,
        to: f32,
        inhale: f32,
        hold: Option<(usize, f32)>,
    ) {
        if seconds <= 0. {
            return;
        }
        let start = self.planned;
        self.planned += seconds;
        self.sounds.push_back(Sound {
            c: ' ',
            start,
            end: self.planned,
            release: start,
            from,
            to,
            weight: 0.,
            level: 0.,
            close: 0.,
            manner: self.mood(from as usize),
            hold,
            inhale,
            last: false,
            first: false,
        });
        self.fresh = true;
    }

    /// Plans the next word and the silence after it. False if it has to wait
    /// for more of the text, or there is no more.
    pub(super) fn plan(&mut self, hurry: bool) -> bool {
        let Some(token) = self.token(self.at) else {
            // Signs without a word.
            if !self.live && self.at < self.chars.len() {
                let n = self.chars.len();
                self.holds(self.at, n + 1);
                self.silence(0.02, self.at as f32, n as f32, 0., None);
                self.at = n;
                return true;
            }
            return false;
        };
        let next = (token.next < self.chars.len()).then(|| self.token(token.next));
        // The next word shows how this one ends. Without it, wait a little.
        if matches!(next, Some(None)) && self.live && token.after == Break::None && !hurry {
            return false;
        }
        let next = next
            .flatten()
            .map(|t| t.word.to_lowercase())
            .unwrap_or_default();
        self.holds(self.at, token.from + 1);
        let words = spell::word(&token.word, token.from, &self.before, &next);
        let count = words.len();
        for (i, w) in words.iter().enumerate() {
            let last = i + 1 == count;
            let after = if last { token.after } else { Break::None };
            let next = if last {
                next.as_str()
            } else {
                words[i + 1].text.as_str()
            };
            self.word(w, after, next, token.from);
        }
        if let Some(w) = words.last() {
            self.before.clone_from(&w.text);
        }
        // Marks right behind the word belong to the silence after it.
        let gap = token.after;
        let m = self.mood(token.from);
        let more = token.next < self.chars.len() || self.live;
        let marked = self.pause_between(token.from + 1, token.next + 1);
        let mut rest = match gap {
            Break::None => 0.,
            Break::Comma => 0.21,
            Break::Full | Break::Shout | Break::Question => 0.46,
            Break::Trail => 0.62,
        } * m.pause
            * self.speaker.pause;
        if !more {
            rest = rest.min(0.24);
        }
        rest = (rest - marked).max(if gap == Break::None { 0. } else { 0.03 });
        // Breath is drawn where the sentence allows it, before it runs out.
        let need = self.spent * m.air.sqrt();
        let phrase = gap == Break::None && more && listed(OPEN, &next) && need > 4.2;
        let mut inhale = 0.;
        if more && (need > 1.6 && rest > 0.3 || need > 3.2 && rest > 0.1 || phrase) {
            inhale = (0.45 + 0.13 * need).min(1.) * (0.6 + 0.4 * m.air).min(1.5);
            rest = rest.max(0.30 + 0.10 * inhale);
            self.spent = 0.;
        } else if rest > 0.15 {
            self.spent = (self.spent - 2. * rest).max(0.);
        }
        let to = if gap == Break::None {
            token.next
        } else {
            token.next.min(self.chars.len())
        };
        if marked > 0. && gap == Break::None && self.held_ahead(token.to, token.next + 1) {
            // The voice closes before a silence the script asks for.
            self.finish();
        }
        if rest > 0. {
            self.finish();
            self.silence(rest, token.to as f32, to as f32, inhale, None);
        }
        if !matches!(gap, Break::None | Break::Comma) {
            (self.phrases, self.syllables, self.asks) = (0., 0., false);
            self.opened = self.planned;
        } else if gap == Break::Comma {
            // After a comma the voice starts afresh, but not quite as high.
            self.phrases *= 0.4;
            self.syllables = 0.;
            self.opened += 0.6 * (self.planned - self.opened);
        }
        self.at = token.to.max(self.at + 1);
        // Signs that were already given their silence are not met again.
        if gap != Break::None {
            self.holds(token.to, token.next + 1);
            self.at = token.next;
        }
        true
    }

    fn held_ahead(&self, from: usize, to: usize) -> bool {
        self.marks
            .iter()
            .any(|m| m.0 >= from && m.0 < to && m.3 > 0.)
    }

    pub(super) fn pause_between(&self, from: usize, to: usize) -> f32 {
        self.marks
            .iter()
            .filter(|m| m.0 >= from && m.0 < to)
            .map(|m| m.3)
            .sum()
    }

    /// The last sound dies away instead of leading into another.
    fn finish(&mut self) {
        if let Some(s) = self.sounds.back_mut().filter(|s| s.c != ' ') {
            s.last = true;
        }
    }

    /// Sets down the silences the script asks for before letters in a range.
    pub(super) fn holds(&mut self, from: usize, to: usize) {
        let mut taken = Vec::new();
        self.marks.sort_by_key(|m| m.0);
        for m in &mut self.marks {
            if m.0 >= from && m.0 < to && m.3 > 0. {
                taken.push((m.0, m.3));
            }
        }
        let done = self.sounds.iter().filter_map(|s| s.hold).map(|h| h.0).max();
        for (i, seconds) in taken {
            if done.is_some_and(|d| d >= i) || self.at > i {
                continue;
            }
            let left = seconds - std::mem::take(&mut self.held);
            self.finish();
            let breath = if left > 0.35 && self.spent > 1.2 {
                self.spent = 0.;
                0.7
            } else {
                0.
            };
            self.silence(left, i as f32, i as f32, breath, Some((i, seconds)));
        }
    }

    fn word(&mut self, w: &spell::Word, after: Break, next: &str, at: usize) {
        let mut m = self.mood(at);
        let heading = self.heading(at);
        if heading == Break::Shout {
            // A call is pressed out, not only sung higher.
            m.effort += 3.;
            m.slack -= 0.12;
            m.tempo *= 0.97;
        }
        let s = self.speaker;
        let own = DeterministicRng::from_key(s.seed, w.text.as_bytes());
        let mut own = own;
        let mut vary = || own.next_f64() as f32 * 2. - 1.;
        let count = w.syllables as usize;
        let ends = after != Break::None;
        let light = listed(LIGHT, &w.text) && !ends;
        let strong = listed(STRONG, &w.text);
        let asks = listed(ASK, &w.text);
        self.asks |= asks;
        // A phrase of its own ends here if the next word opens one, or
        // enough has been said and nothing trailing follows.
        self.syllables += count as f32;
        let turns = !ends
            && !light
            && (listed(OPEN, next) && self.syllables >= 3.
                || self.syllables >= 7. && !listed(TRAIL, next) && !strong);
        let down = (0.45 * self.phrases + 0.05 * self.syllables).min(2.6);
        let reach = m.range * s.range;
        let weight = if light {
            0.25
        } else if ends {
            1.15
        } else if strong || asks {
            1.35
        } else {
            0.8 + 0.25 * vary()
        };

        // The melody, syllable by syllable: where each begins and ends, and
        // how briskly. Malay has no stress in the word. Words that are not
        // the point of a sentence lie nearly level on a slowly sinking line,
        // and one movement of about three semitones up and five down marks
        // the point, as measured by Roosman (2006) for Betawi Malay.
        let stress = w.stress as usize;
        let mut melody: Vec<(f32, f32, f32)> = Vec::with_capacity(count);
        let lift = 0.4 * vary();
        let place = 0.45 * vary();
        let along = self.planned - self.opened;
        let (raise, sink) = match heading {
            // The whole of a question lies higher, one with a question word
            // only at its start, and a call is thrown out from the top.
            Break::Question if self.asks => (0.8, 0.8),
            Break::Question => (1.2, 0.15),
            Break::Shout => (1.6, 0.5),
            _ => (0., 0.45),
        };
        let level = (0.7 + raise - sink * along - 0.45 * self.phrases).max(-1.2 + 0.5 * raise);
        for i in 0..count {
            let final_ = i + 1 == count;
            let early = i < stress;
            let tone = match after {
                _ if asks && !ends => {
                    if early {
                        (level, level + 1.4, 30.)
                    } else if i == stress {
                        (level + 2.4, level + 3.6 + lift, 36.)
                    } else {
                        (level + 1.4, level + 0.4, 26.)
                    }
                }
                _ if light => (level - 0.3, level - 0.3, 22.),
                Break::None if turns => {
                    // A small rise at the end, for more is to come.
                    if final_ {
                        (level + 0.1, level + 1.4 + lift, 28.)
                    } else {
                        (level + place, level + 0.5 * place, 24.)
                    }
                }
                Break::None if strong => {
                    if i == stress {
                        (level + 1.4, level + 2.5 + lift, 34.)
                    } else if early {
                        (level, level + 0.3, 26.)
                    } else {
                        (level + 0.9, level, 28.)
                    }
                }
                Break::None => {
                    let small = if i == stress { 0.45 } else { 0. };
                    (level + place + small, level + 0.6 * place + small, 22.)
                }
                Break::Comma => {
                    if final_ {
                        (level + 0.4, level + 3.0 + lift, 32.)
                    } else {
                        (level, level - 0.1, 26.)
                    }
                }
                Break::Trail => {
                    if final_ {
                        (level - 1.0, level - 1.8, 20.)
                    } else {
                        (level + 0.3, level - 0.3, 24.)
                    }
                }
                Break::Question if self.asks => {
                    // The question word has asked already. The end only opens.
                    if final_ {
                        (level - 1.2, level + 3.6 + lift, 32.)
                    } else {
                        (level - 0.4, level - 1.0, 26.)
                    }
                }
                Break::Question => {
                    if final_ {
                        (level + 1.2, level + 7.6 + lift, 44.)
                    } else if i == stress {
                        (level - 0.4, level - 0.8, 30.)
                    } else {
                        (level, level - 0.2, 26.)
                    }
                }
                Break::Full | Break::Shout => {
                    let call = after == Break::Shout;
                    let top = level + if call { 5.0 } else { 2.7 } + lift;
                    let floor = if call { -2.6 } else { -4.2 };
                    if final_ && i == stress {
                        (top + 0.6, floor + 0.8, 38.)
                    } else if final_ {
                        (floor + 1.6, floor, 34.)
                    } else if i == stress {
                        (top - 0.9, top, 38.)
                    } else {
                        (level, level + 0.4, 28.)
                    }
                }
            };
            melody.push(tone);
        }

        // How long each sound lasts.
        let haste = self.speed * m.tempo;
        let crowd = 1. - 0.045 * (count as f32 - 2.).clamp(0., 3.);
        let first = self.fresh;
        self.fresh = false;
        let n = w.phones.len();
        let mut begun = usize::MAX;
        for (k, p) in w.phones.iter().enumerate() {
            let i = p.syllable as usize;
            let final_ = i + 1 == count;
            let stressed = i == stress && !light;
            let before = k.checked_sub(1).map(|j| w.phones[j].c);
            let follows = w.phones.get(k + 1).map(|p| p.c);
            let (base, floor) = length(p.c);
            let mut f = crowd * haste;
            let core = vowel(p.c);
            // The rhyme of a last syllable is drawn out, most of all its vowel.
            let nucleus = w.phones[..k]
                .iter()
                .any(|q| q.syllable == p.syllable && vowel(q.c));
            let rhyme = core || nucleus;
            if light {
                f *= 0.80;
            }
            if core {
                if stressed {
                    f *= 1.02 + 0.06 * weight;
                }
                if p.c == 'ə' && !final_ {
                    f *= 0.92;
                }
                if follows.is_some_and(|c| voiceless(c) && c != 'h') {
                    f *= 0.92;
                }
                // The unevenness is the word's own and the speaker's.
                f *= 1. + 0.06 * vary();
            } else {
                if before.is_some_and(|c| !vowel(c)) || follows.is_some_and(|c| !vowel(c)) {
                    f *= 0.86;
                }
                if k == 0 && !light {
                    f *= 1.06;
                }
            }
            if final_ && rhyme {
                let stretch = match after {
                    Break::None if turns => 0.28,
                    Break::None => 0.,
                    Break::Comma => 0.48,
                    Break::Trail => 1.05,
                    Break::Question => 0.72,
                    Break::Shout => 0.45,
                    Break::Full => 0.70,
                };
                let extra = if stretch > 0. { m.linger } else { 0. };
                f *= 1. + (stretch * (1. + extra)).max(0.) * if core { 1. } else { 0.55 };
            } else if ends && i == stress && core {
                f *= 1.12;
            }
            let mut ms = if f < 1. {
                floor + (base - floor) * (f - 0.45).max(0.) / 0.55
            } else {
                floor + (base - floor) * f + floor * (f - 1.) * if core { 1. } else { 0.4 }
            };
            // Gliding from one vowel to the next takes no closing in between.
            if core && before.is_some_and(vowel) {
                ms += 12.;
            }
            let start = self.planned;
            self.planned += ms * 0.001;
            let end = self.planned;
            let final_stop = stop(p.c) && k + 1 == n;
            if begun != i {
                begun = i;
                let (a, b, rate) = melody[i];
                self.tones.push_back(Tone {
                    begin_at: start,
                    end_at: end,
                    start: m.pitch + reach * a,
                    end: m.pitch + reach * b,
                    rate,
                });
            } else if let Some(t) = self.tones.back_mut() {
                t.end_at = end;
            }
            let close = if matches!(after, Break::Full | Break::Shout | Break::Trail) {
                (1. - (count - 1 - i) as f32 * 0.6).max(0.)
            } else {
                0.
            };
            self.sounds.push_back(Sound {
                c: p.c,
                start,
                end,
                release: if final_stop && !ends && next.is_empty() {
                    end
                } else {
                    (end - lag(p.c) * (0.7 + 0.3 * haste)).max(start + 0.025)
                },
                from: p.from,
                to: p.to,
                weight: if stressed { weight } else { 0.3 * weight },
                level: m.effort
                    + if light {
                        -2.4
                    } else if stressed {
                        0.1 + 0.8 * weight
                    } else {
                        -0.5
                    }
                    + if p.c == 'ə' { -1.5 } else { 0. }
                    - 0.45 * down
                    - 2.6 * close,
                close,
                manner: m,
                hold: None,
                inhale: 0.,
                last: false,
                first: first && k == 0,
            });
            if p.c != ' ' && !voiceless(p.c) {
                self.spent += ms * 0.001;
            } else {
                self.spent += ms * 0.0015;
            }
        }
        if turns {
            self.phrases += 1.;
            self.syllables = 0.;
        }
    }
}
