//! Work for the player.
//!
//! Whoever has a trade can use a pair of hands: traders have loads to carry,
//! craftsmen metal to beat, cooks and healers things to gather, and those who
//! rule want the bandits gone. What it pays is what the same trade earns in a
//! day in [`crate::work::JOBS`].
//!
//! Bandits are outlaws. Whoever is sent after them has a mandate: to kill one
//! of them is no murder, nobody holds it against them, and the town is
//! grateful. The mandate covers nobody else.
use crate::Society;
use crate::deed::Deed;
use crate::era::Era;
use crate::lang::{Lang, tokenize};
use crate::person::Person;
use crate::rand::roll;
use crate::society::Witnesses;
use crate::soul::Rank;
use crate::work::{Trade, job};
use chronicles_core::harvest::stall::Ware;
use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Loads to carry, pieces to finish, bandits to find.
const LOADS: u32 = 3;
const PIECES: u32 = 2;
const BAND: u32 = 3;
/// Days without outlaws after the last of them is gone.
pub const QUIET: i64 = 2;
/// Nobody gives work to somebody they resent or fear this much.
const SOUR: f32 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Calling {
    Porter,
    Gatherer,
    Smith,
    Hunter,
}

impl Calling {
    pub const ALL: [Self; 4] = [Self::Porter, Self::Gatherer, Self::Smith, Self::Hunter];

    /// A day's pay for it.
    pub fn wage(self, era: Era) -> i64 {
        let trades: &[&str] = match self {
            Self::Porter => &["labourer", "gatherer", "herder"],
            Self::Gatherer => &["gatherer", "farmer", "labourer"],
            Self::Smith => &["smith", "knapper", "carpenter"],
            Self::Hunter => &["soldier", "hunter"],
        };
        trades
            .iter()
            .filter_map(|key| job(key))
            .find(|j| (j.since..=j.until).contains(&era))
            .map_or(0, |j| j.wage)
    }

    pub fn name(self, era: Era, lang: Lang) -> &'static str {
        match self {
            Self::Porter => lang.pick("porter", "tukang angkut"),
            Self::Gatherer => lang.pick("gatherer", "pengumpul bahan"),
            Self::Smith if era <= Era::Neolithic => lang.pick("toolmaker", "pembuat perkakas batu"),
            Self::Smith => lang.pick("blacksmith", "pandai besi"),
            Self::Hunter => lang.pick("bandit hunter", "pembasmi bandit"),
        }
    }

    /// How much somebody of this trade has to do with it.
    fn suits(self, p: &Person) -> f32 {
        let trade = p.job.as_deref().and_then(job).map(|j| j.trade);
        let rules = p.rank >= Rank::Noble;
        match (self, trade) {
            (Self::Hunter, _) if rules => 1.0,
            (Self::Hunter, Some(Trade::Rule | Trade::Arms)) => 0.8,
            (_, _) if rules => 0.0,
            (Self::Porter, Some(Trade::Commerce)) => 1.0,
            (Self::Porter, Some(Trade::Labour | Trade::Learning)) => 0.6,
            (Self::Gatherer, Some(Trade::Care | Trade::Faith)) => 0.9,
            (Self::Gatherer, Some(Trade::Food)) => 0.8,
            (Self::Smith, Some(Trade::Craft)) => {
                if matches!(p.job.as_deref(), Some("smith" | "knapper")) {
                    1.0
                } else {
                    0.6
                }
            }
            _ => 0.0,
        }
    }
}

/// What was agreed on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contract {
    pub id: u32,
    pub calling: Calling,
    pub employer: CharacterId,
    pub worker: CharacterId,
    pub day: i64,
    pub goal: u32,
    pub done: u32,
    /// Coins for all of it.
    pub pay: i64,
    /// What a gatherer is to bring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ware: Option<Ware>,
}

impl Contract {
    pub fn finished(&self) -> bool {
        self.done >= self.goal
    }
}

/// The work that was given out, and who stands outside of the law.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub open: Option<Contract>,
    #[serde(default)]
    pub outlaws: BTreeSet<CharacterId>,
    /// Contracts so far, and how many were paid.
    #[serde(default)]
    pub given: u32,
    #[serde(default)]
    pub paid: u32,
    /// How often a threat of the worker's has worked: it is learned.
    #[serde(default, skip_serializing_if = "is_none")]
    pub nerve: u32,
    /// Where the outlaws come from.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pasts: BTreeMap<CharacterId, crate::outlaw::Past>,
    /// Until this day no new ones come.
    #[serde(default, skip_serializing_if = "no_day")]
    pub quiet: i64,
    /// What there is no place for here: no stalls to carry to, no forge.
    #[serde(skip)]
    pub lacks: BTreeSet<Calling>,
}

/// Not worth writing down.
fn is_none(n: &u32) -> bool {
    *n == 0
}

fn no_day(n: &i64) -> bool {
    *n == 0
}

impl Board {
    pub fn is_empty(&self) -> bool {
        self.open.is_none()
            && self.outlaws.is_empty()
            && self.given == 0
            && self.paid == 0
            && self.nerve == 0
            && self.pasts.is_empty()
            && self.quiet == 0
    }

    /// Whether there is a place for this kind of work here.
    pub fn place(&mut self, calling: Calling, there: bool) {
        if there {
            self.lacks.remove(&calling);
        } else {
            self.lacks.insert(calling);
        }
    }
}

/// What somebody says when they are asked for work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// They have this to do.
    Offers(Vec<Calling>),
    /// They have nothing, but somebody else does.
    Refers(CharacterId, Calling),
    /// They want nothing to do with them.
    Wary,
    /// First finish what was begun.
    Busy(Contract),
    Nothing,
    Hired(Contract),
    /// Not done yet.
    Early(Contract),
    Paid(Contract),
    Released,
}

/// What somebody wrote about work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Ask(Option<Calling>),
    Report,
    Quit,
}

/// What a line has to do with work, if anything. A question about the other
/// one's work is no wish for one.
pub fn wish(text: &str) -> Option<Wish> {
    let words = tokenize(text);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let pair = |a: &[&str], b: &[&str]| {
        words
            .windows(2)
            .any(|w| a.contains(&w[0].as_str()) && b.contains(&w[1].as_str()))
    };
    let work = has(&[
        "kerja",
        "kerjaan",
        "pekerjaan",
        "bekerja",
        "lowongan",
        "job",
        "jobs",
        "work",
        "tugas",
        "kontrak",
    ]);
    let wages = has(&[
        "upah",
        "upahku",
        "gaji",
        "gajiku",
        "bayaran",
        "bayaranku",
        "pay",
        "wage",
        "wages",
    ]);
    let quits = has(&[
        "berhenti", "batal", "batalkan", "mundur", "quit", "cancel", "resign",
    ]);
    if quits && work {
        return Some(Wish::Quit);
    }
    let ended = has(&[
        "selesai", "beres", "rampung", "tuntas", "done", "finished", "complete",
    ]) && !has(&["belum", "kapan", "not", "when"]);
    let claims = has(&[
        "minta",
        "mana",
        "bayar",
        "my",
        "upahku",
        "gajiku",
        "bayaranku",
        "ambil",
    ]);
    if ended && (work || wages || has(&["semua", "semuanya", "barang", "bandit", "it"]))
        || wages && claims && !work
    {
        return Some(Wish::Report);
    }
    let calling = if has(&["bandit", "perampok", "begal", "bandits", "outlaws"]) {
        Some(Calling::Hunter)
    } else if has(&["tempa", "menempa", "smith", "blacksmith", "forge"])
        || pair(&["pandai", "tukang"], &["besi", "tempa"])
    {
        Some(Calling::Smith)
    } else if has(&["angkut", "mengangkut", "kuli", "porter", "haul", "carry"]) {
        Some(Calling::Porter)
    } else if has(&[
        "mengumpulkan",
        "pengumpul",
        "gathering",
        "gather",
        "gatherer",
        "meramu",
    ]) {
        Some(Calling::Gatherer)
    } else {
        None
    };
    let me = has(&["aku", "saya", "gue", "gua", "ku", "i", "me", "i'm"]);
    let wants = has(&[
        "minta", "butuh", "cari", "mencari", "beri", "berikan", "kasih", "lowongan", "ada", "need",
        "looking", "give", "any", "hire", "tawarkan",
    ]) || me
        && has(&[
            "mau", "ingin", "pengen", "boleh", "bisa", "want", "can", "may", "could",
        ]);
    let named = calling.is_some() && (me && wants || has(&["jadi", "become", "as"]) && wants);
    (work && wants || named).then_some(Wish::Ask(calling))
}

impl Society {
    /// Coins that somebody can pay with: those of their household, or the
    /// treasury for whoever speaks for the town.
    fn purse(&self, who: &CharacterId, calling: Calling) -> i64 {
        if calling == Calling::Hunter {
            return self.realm.treasury;
        }
        self.get(who)
            .and_then(|p| self.households.get(p.household as usize))
            .map_or(0, |h| h.wallet)
    }

    /// Takes coins out of a household for the pocket of one of its people.
    pub fn allowance(&mut self, who: &CharacterId, want: i64) -> i64 {
        let Some(home) = self.get(who).map(|p| p.household as usize) else {
            return 0;
        };
        let Some(h) = self.households.get_mut(home) else {
            return 0;
        };
        let given = want.min(h.wallet).max(0);
        h.wallet -= given;
        given
    }

    /// What the whole of it pays.
    pub fn pay_for(&self, calling: Calling) -> i64 {
        let day = calling.wage(self.era);
        if calling == Calling::Hunter {
            day * i64::from(BAND)
        } else {
            day
        }
    }

    /// Whoever `present` has the most to do with it and can pay for it.
    pub fn employer(
        &self,
        calling: Calling,
        worker: &CharacterId,
        present: &[CharacterId],
    ) -> Option<CharacterId> {
        if self.board.lacks.contains(&calling) {
            return None;
        }
        let pay = self.pay_for(calling);
        present
            .iter()
            .filter(|id| *id != worker && !self.board.outlaws.contains(*id))
            .filter_map(|id| self.get(id))
            .filter(|p| p.alive() && !self.shuns(p, worker) && self.purse(&p.id, calling) >= pay)
            .map(|p| (calling.suits(p), p))
            // Somebody has to be asked even where nobody has the trade.
            .max_by(|(a, p), (b, q)| {
                let rank = |s: f32, p: &Person| s + 0.01 * p.rank.status();
                rank(*a, p)
                    .total_cmp(&rank(*b, q))
                    .then_with(|| q.id.cmp(&p.id))
            })
            .map(|(_, p)| p.id.clone())
    }

    fn shuns(&self, p: &Person, worker: &CharacterId) -> bool {
        p.bonds
            .get(worker)
            .is_some_and(|b| b.resentment >= SOUR || b.fear >= SOUR)
            || p.memory
                .episodes
                .iter()
                .any(|e| e.deed == Deed::Murder && &e.actor == worker)
    }

    /// The answer to somebody who asks for work.
    pub fn ask_work(
        &self,
        npc: &CharacterId,
        worker: &CharacterId,
        wish: Option<Calling>,
        present: &[CharacterId],
    ) -> Reply {
        let Some(p) = self.get(npc) else {
            return Reply::Nothing;
        };
        let shunned = self.outcast() && self.is_player(worker);
        if shunned || self.shuns(p, worker) || self.board.outlaws.contains(npc) {
            return Reply::Wary;
        }
        if let Some(open) = &self.board.open {
            return match (&open.employer == npc, open.finished()) {
                (true, true) => Reply::Paid(open.clone()),
                (true, false) => Reply::Early(open.clone()),
                _ => Reply::Busy(open.clone()),
            };
        }
        let best = |c: Calling| self.employer(c, worker, present);
        let mine: Vec<Calling> = Calling::ALL
            .into_iter()
            .filter(|&c| {
                !self.board.lacks.contains(&c)
                    && self.purse(npc, c) >= self.pay_for(c)
                    && (c.suits(p) > 0.0 || best(c).as_ref() == Some(npc))
            })
            .collect();
        match wish {
            Some(c) if mine.contains(&c) => Reply::Offers(vec![c]),
            Some(c) => match best(c) {
                Some(other) => Reply::Refers(other, c),
                None => Reply::Nothing,
            },
            None if !mine.is_empty() => Reply::Offers(mine),
            None => Calling::ALL
                .into_iter()
                .find_map(|c| best(c).map(|other| Reply::Refers(other, c)))
                .unwrap_or(Reply::Nothing),
        }
    }

    /// Hand and seal on it.
    pub fn hire(
        &mut self,
        npc: &CharacterId,
        worker: &CharacterId,
        calling: Calling,
    ) -> Option<Contract> {
        if self.board.open.is_some() || self.get(npc).is_none_or(|p| !p.alive()) {
            return None;
        }
        let id = self.board.given + 1;
        let ware = (calling == Calling::Gatherer).then(|| {
            let draw = roll(self.seed, &[0x6A7, u64::from(id)]);
            [Ware::Wood, Ware::Stone, Ware::Fibre, Ware::Clay][(draw * 4.) as usize % 4]
        });
        let goal = match (calling, ware) {
            (Calling::Porter, _) => LOADS,
            (Calling::Smith, _) => PIECES,
            (Calling::Hunter, _) => BAND,
            // What two trees, boulders or beds give.
            (Calling::Gatherer, Some(Ware::Wood)) => 6,
            (Calling::Gatherer, _) => 4,
        };
        let contract = Contract {
            id,
            calling,
            employer: npc.clone(),
            worker: worker.clone(),
            day: self.day,
            goal,
            done: 0,
            pay: self.pay_for(calling),
            ware,
        };
        self.board.given = id;
        self.board.open = Some(contract.clone());
        Some(contract)
    }

    /// The coins for finished work. They leave the employer's household or
    /// the treasury here; whoever calls this puts them into a pocket.
    pub fn pay_out(&mut self, npc: &CharacterId) -> Option<Contract> {
        let open = self
            .board
            .open
            .take_if(|c| c.finished() && &c.employer == npc)?;
        if open.calling == Calling::Hunter {
            self.realm.treasury -= open.pay;
        } else {
            let home = self.get(npc).map(|p| p.household as usize);
            if let Some(h) = home.and_then(|h| self.households.get_mut(h)) {
                h.wallet -= open.pay;
            }
        }
        self.board.paid += 1;
        let (deed, note) = if open.calling == Calling::Hunter {
            (Deed::Defense, "bandits")
        } else {
            (Deed::Help, "work")
        };
        self.deed(&open.worker, deed, Some(npc), Witnesses::Nobody, note);
        Some(open)
    }

    /// If whoever gave the work is gone, somebody else answers for it. Nobody
    /// is bound to the dead.
    pub fn heir(&mut self, present: &[CharacterId]) {
        let Some(open) = &self.board.open else {
            return;
        };
        if present.contains(&open.employer) {
            return;
        }
        let (calling, worker) = (open.calling, open.worker.clone());
        let next = self.employer(calling, &worker, present);
        self.board.open = self.board.open.take().and_then(|mut c| {
            c.employer = next?;
            Some(c)
        });
    }

    /// Give it up. Bandits stay outlaws, and the next contract is for them.
    pub fn quit_work(&mut self) -> bool {
        self.board.open.take().is_some()
    }

    /// One more load carried, piece made or bundle brought.
    pub fn work_done(&mut self, calling: Calling, count: u32) -> bool {
        match &mut self.board.open {
            Some(c) if c.calling == calling && !c.finished() => {
                c.done = (c.done + count).min(c.goal);
                true
            }
            _ => false,
        }
    }

    /// Whether no law here covers them: a bandit, or one of those who came
    /// against the town.
    pub fn outlaw(&self, who: &CharacterId) -> bool {
        self.bandit(who) || self.foe(who)
    }

    pub fn bandit(&self, who: &CharacterId) -> bool {
        self.board.outlaws.contains(who)
    }

    /// Whether `by` may take up arms against `of`: they were sent.
    pub fn lawful(&self, by: &CharacterId, of: &CharacterId) -> bool {
        self.foe(of)
            || self.bandit(of) && self
                .board
                .open
                .as_ref()
                .is_some_and(|c| c.calling == Calling::Hunter && &c.worker == by)
    }

    /// What robbers ask for who see that much in a purse: half of it, and a
    /// meal at the least. Nothing if there is nothing to be had.
    pub fn toll(purse: u64) -> u64 {
        (purse / 2).max(Ware::MEAL).min(purse)
    }

    /// How likely it is that `band` gives way to a threat of `by`, 0 to 1:
    /// what one shows of oneself against how many stand there and how hard
    /// they are. It counts how steady they are, how they carry themselves,
    /// how much strength they have left, and how often it has worked before.
    pub fn daunts(&self, by: &CharacterId, band: &[CharacterId]) -> f32 {
        let Some(p) = self.get(by) else { return 0. };
        let used = self.board.nerve as f32;
        let shows = [
            p.stoic(),
            p.traits.extraversion,
            p.body.vigour,
            used / (used + 3.),
        ];
        let shows = shows.iter().sum::<f32>() / shows.len() as f32;
        let hard: Vec<f32> = band
            .iter()
            .filter_map(|id| self.get(id))
            .filter(|p| p.alive())
            // One who is hurt thinks twice.
            .map(|p| p.stoic() * p.body.vigour)
            .collect();
        let n = hard.len() as f32;
        if n == 0. {
            return 1.;
        }
        // Behind others everybody is braver.
        let holds = hard.iter().sum::<f32>() / n * (2. * n / (n + 1.));
        let chance = shows / (shows + holds).max(f32::EPSILON);
        chance.clamp(0., 1.)
    }

    /// `by` threatens `band`; `draw` is a number from 0 to 1. Whether they
    /// give way. Whoever does will be afraid of them from now on.
    pub fn threaten(&mut self, by: &CharacterId, band: &[CharacterId], draw: f32) -> bool {
        let gives = draw < self.daunts(by, band);
        if gives {
            self.board.nerve += 1;
            for id in band {
                if let Some(p) = self.get_mut(id).filter(|p| p.alive()) {
                    let bond = p.bond(by);
                    bond.fear = (bond.fear + 0.5).min(1.);
                }
            }
        }
        gives
    }

    /// An outlaw falls. Nobody has killed a neighbour here.
    pub fn slay(&mut self, by: &CharacterId, of: &CharacterId) {
        if self.foe(of) {
            self.falls(by, of);
            return;
        }
        let counts = self.lawful(by, of);
        self.die(of, None);
        if self.is_player(by) || self.player.is_none() {
            self.earns_praise(2);
        }
        if self.at_large() == 0 {
            self.board.quiet = self.day + QUIET;
        }
        if counts {
            self.work_done(Calling::Hunter, 1);
        }
    }

    /// People from elsewhere who live off others, enough for the contract
    /// with those still at large. Returns the new ones.
    pub fn band(&mut self) -> Vec<CharacterId> {
        let at_large = self.at_large();
        let want = self
            .board
            .open
            .as_ref()
            .filter(|c| c.calling == Calling::Hunter)
            .map_or(0, |c| c.goal - c.done);
        if want <= at_large {
            return Vec::new();
        }
        let out = self.fall_out((want - at_large) as usize);
        self.board.outlaws.extend(out.iter().cloned());
        self.reindex();
        out
    }

    /// How many outlaws there are.
    fn at_large(&self) -> u32 {
        let all = self.board.outlaws.iter();
        all.filter(|id| self.get(id).is_some_and(Person::alive))
            .count() as u32
    }

    /// Nobody has sent for them, and yet they are there: `n` who live in the
    /// open country, some days after the last ones are gone.
    pub fn prowl(&mut self, n: usize) -> Vec<CharacterId> {
        if self.at_large() > 0 || self.day < self.board.quiet {
            return Vec::new();
        }
        let out = self.fall_out(n);
        self.board.outlaws.extend(out.iter().cloned());
        self.reindex();
        out
    }

    /// What they say to it, and how they hold themselves.
    pub fn work_line(
        &self,
        npc: &CharacterId,
        worker: &CharacterId,
        reply: &Reply,
        lang: Lang,
    ) -> (String, String) {
        let to = match (self.get(npc), self.get(worker)) {
            (Some(n), Some(w)) => crate::dialogue::reply::address(self, n, w, lang),
            _ => String::new(),
        };
        let name = |id: &CharacterId| self.get(id).map_or("?", |p| p.name.as_str());
        let call = |c: Calling| c.name(self.era, lang);
        let en = lang == Lang::En;
        let (line, gesture) = match reply {
            Reply::Offers(list) => {
                let all: Vec<String> = list
                    .iter()
                    .map(|&c| {
                        let coins = if en { "coins" } else { "koin" };
                        format!("{}, {} {coins}", call(c), self.pay_for(c))
                    })
                    .collect();
                let all = all.join("; ");
                if en {
                    (
                        format!("I could use you, {to}: {all}. Choose, and it is yours."),
                        "looks you up and down and nods",
                    )
                } else {
                    (
                        format!("Aku memang butuh orang, {to}: {all}. Pilih saja, lalu mulai."),
                        "menatapmu dari atas ke bawah lalu mengangguk",
                    )
                }
            }
            Reply::Refers(who, c) => {
                let (who, c) = (name(who), call(*c));
                if en {
                    (
                        format!("Not with me, {to}. Ask {who}; they are looking for a {c}."),
                        "points across the square",
                    )
                } else {
                    (
                        format!("Bukan padaku, {to}. Coba tanya {who}, dia sedang mencari {c}."),
                        "menunjuk ke seberang alun-alun",
                    )
                }
            }
            Reply::Wary if en => (
                "Work, for you? After what you did? No.".to_owned(),
                "takes a step back",
            ),
            Reply::Wary => (
                "Pekerjaan, untukmu? Setelah semua yang kamu lakukan? Tidak.".to_owned(),
                "mundur selangkah",
            ),
            Reply::Busy(c) => {
                let (who, c) = (name(&c.employer), call(c.calling));
                if en {
                    (
                        format!("You are still {who}'s {c}. Finish that first, {to}."),
                        "shakes their head",
                    )
                } else {
                    (
                        format!(
                            "Kamu masih bekerja sebagai {c} untuk {who}. Selesaikan dulu, {to}."
                        ),
                        "menggeleng",
                    )
                }
            }
            Reply::Nothing if en => (format!("I have nothing for you today, {to}."), "shrugs"),
            Reply::Nothing => (
                format!("Hari ini tidak ada pekerjaan, {to}."),
                "mengangkat bahu",
            ),
            Reply::Hired(c) => (
                self.briefing(c, en),
                if en {
                    "shakes your hand"
                } else {
                    "menjabat tanganmu"
                },
            ),
            Reply::Early(c) => {
                let (done, goal) = (c.done, c.goal);
                if en {
                    (
                        format!("That is {done} of {goal}, {to}. Come back when it is all done."),
                        "counts on their fingers",
                    )
                } else {
                    (
                        format!("Baru {done} dari {goal}, {to}. Kembalilah kalau sudah semua."),
                        "menghitung dengan jari",
                    )
                }
            }
            Reply::Paid(c) => {
                let pay = c.pay;
                match (c.calling, en) {
                    (Calling::Hunter, true) => (
                        format!(
                            "The roads are safe again. {pay} coins, {to}, and the thanks of the town."
                        ),
                        "bows their head",
                    ),
                    (Calling::Hunter, false) => (
                        format!(
                            "Jalanan aman lagi. Ini {pay} koin, {to}, dan terima kasih dari seluruh kota."
                        ),
                        "menundukkan kepala",
                    ),
                    (_, true) => (
                        format!("Good work, {to}. Here are your {pay} coins."),
                        "counts out the coins",
                    ),
                    (_, false) => (
                        format!("Kerja bagus, {to}. Ini upahmu, {pay} koin."),
                        "menghitung koin ke tanganmu",
                    ),
                }
            }
            Reply::Released if en => (format!("A pity. As you wish, {to}."), "sighs"),
            Reply::Released => (format!("Sayang sekali. Ya sudah, {to}."), "menghela napas"),
        };
        (line, gesture.to_owned())
    }

    fn briefing(&self, c: &Contract, en: bool) -> String {
        let (goal, pay) = (c.goal, c.pay);
        let stone = self.era <= Era::Neolithic;
        match (c.calling, en) {
            (Calling::Porter, true) => format!(
                "Agreed. Carry {goal} loads from the stores to the stalls. {pay} coins when it is done."
            ),
            (Calling::Porter, false) => {
                format!("Sepakat. Angkut {goal} muatan dari gudang ke lapak. Upahnya {pay} koin.")
            }
            (Calling::Gatherer, _) => {
                let what = match (c.ware, en) {
                    (Some(Ware::Stone), true) => "stone",
                    (Some(Ware::Stone), false) => "batu",
                    (Some(Ware::Fibre), true) => "fibre",
                    (Some(Ware::Fibre), false) => "serat",
                    (Some(Ware::Clay), true) => "clay",
                    (Some(Ware::Clay), false) => "tanah liat",
                    (_, true) => "wood",
                    (_, false) => "kayu",
                };
                if en {
                    format!("Agreed. Bring me {goal} {what}. {pay} coins for all of it.")
                } else {
                    format!("Sepakat. Bawakan aku {goal} {what}. Upahnya {pay} koin.")
                }
            }
            (Calling::Smith, true) if stone => {
                format!("Agreed. Strike {goal} good blades at the stone. {pay} coins.")
            }
            (Calling::Smith, false) if stone => {
                format!("Sepakat. Buat {goal} mata batu di landasan. Upahnya {pay} koin.")
            }
            (Calling::Smith, true) => {
                format!("Agreed. The anvil is hot: {goal} pieces. {pay} coins.")
            }
            (Calling::Smith, false) => {
                format!("Sepakat. Tempa {goal} barang di landasan. Upahnya {pay} koin.")
            }
            (Calling::Hunter, true) => format!(
                "You have the town's mandate. {goal} bandits camp outside; no one will call it murder. {pay} coins."
            ),
            (Calling::Hunter, false) => format!(
                "Kamu memegang mandat kota. Ada {goal} bandit di luar sana, dan membasmi mereka bukan kejahatan. Upahnya {pay} koin."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::CultureKey;
    use crate::soul::Sex;

    fn town(era: Era) -> (Society, CharacterId, Vec<CharacterId>) {
        let mut s = Society::generate(21, era, CultureKey::RiverCurrent, 40, Lang::Id);
        let me = s.add_player("Aru", Sex::Male, 28, Rank::Commoner, None);
        let all = s
            .living()
            .filter(|p| p.id != me && p.age(s.date) >= 18)
            .map(|p| p.id.clone())
            .collect();
        (s, me, all)
    }

    #[test]
    fn every_age_has_all_four_and_pays_what_the_trade_earns() {
        for era in [Era::Paleolithic, Era::Classical, Era::Medieval] {
            let (s, me, all) = town(era);
            for c in Calling::ALL {
                assert!(c.wage(era) > 0, "{era:?} {c:?}");
                let boss = s.employer(c, &me, &all).expect("somebody pays");
                match s.ask_work(&boss, &me, Some(c), &all) {
                    Reply::Offers(list) => assert_eq!(list, [c]),
                    other => panic!("{era:?} {c:?}: {other:?}"),
                }
            }
        }
        assert_eq!(Calling::Smith.wage(Era::Medieval), 5);
        assert_eq!(Calling::Smith.wage(Era::Paleolithic), 4);
    }

    #[test]
    fn work_is_paid_once_and_only_when_done() {
        let (mut s, me, all) = town(Era::Medieval);
        let boss = s.employer(Calling::Porter, &me, &all).unwrap();
        let home = s.get(&boss).unwrap().household as usize;
        let had = s.households[home].wallet;
        let c = s.hire(&boss, &me, Calling::Porter).unwrap();
        assert!(s.hire(&boss, &me, Calling::Smith).is_none());
        assert!(s.pay_out(&boss).is_none());
        assert!(matches!(
            s.ask_work(&boss, &me, None, &all),
            Reply::Early(_)
        ));
        assert!(!s.work_done(Calling::Smith, 1));
        s.work_done(Calling::Porter, 99);
        assert!(matches!(s.ask_work(&boss, &me, None, &all), Reply::Paid(_)));
        let other = all.iter().find(|a| **a != boss).unwrap();
        assert!(s.pay_out(other).is_none());
        assert_eq!(s.pay_out(&boss).unwrap().pay, c.pay);
        assert_eq!(s.households[home].wallet, had - c.pay);
        assert!(s.pay_out(&boss).is_none());
    }

    #[test]
    fn the_mandate_covers_bandits_and_nobody_else() {
        let (mut s, me, all) = town(Era::Medieval);
        let boss = s.employer(Calling::Hunter, &me, &all).unwrap();
        assert!(s.band().is_empty(), "no bandits without a contract");
        s.hire(&boss, &me, Calling::Hunter).unwrap();
        let band = s.band();
        assert_eq!(band.len(), BAND as usize);
        assert!(s.band().is_empty(), "they are there already");
        assert!(s.lawful(&me, &band[0]));
        assert!(!s.lawful(&me, &all[0]) && !s.lawful(&all[1], &band[0]));
        for b in &band {
            s.slay(&me, b);
            assert!(!s.get(b).unwrap().alive());
        }
        for p in s.living() {
            assert!(
                !p.memory
                    .episodes
                    .iter()
                    .any(|e| e.actor == me && e.deed == Deed::Murder)
            );
        }
        assert!(matches!(s.ask_work(&boss, &me, None, &all), Reply::Paid(_)));
        let chest = s.realm.treasury;
        let pay = s.pay_out(&boss).unwrap().pay;
        assert_eq!(s.realm.treasury, chest - pay);
        // A neighbour is still a neighbour.
        s.deed(
            &me,
            Deed::Murder,
            Some(&all[0]),
            Witnesses::These(vec![all[1].clone()]),
            "",
        );
        assert_eq!(s.ask_work(&all[1], &me, None, &all), Reply::Wary);
    }

    #[test]
    fn those_still_at_large_are_the_next_contract() {
        let (mut s, me, all) = town(Era::Classical);
        let boss = s.employer(Calling::Hunter, &me, &all).unwrap();
        s.hire(&boss, &me, Calling::Hunter).unwrap();
        let band = s.band();
        s.slay(&me, &band[0]);
        assert!(s.quit_work());
        assert!(!s.lawful(&me, &band[1]));
        s.hire(&boss, &me, Calling::Hunter).unwrap();
        assert_eq!(s.band().len(), 1);
    }

    #[test]
    fn a_question_about_your_work_is_no_wish_for_one() {
        use Calling::*;
        for (text, want) in [
            ("Ada pekerjaan untukku?", Some(Wish::Ask(None))),
            ("aku butuh kerja", Some(Wish::Ask(None))),
            ("Do you have any work for me?", Some(Wish::Ask(None))),
            ("aku mau jadi pandai besi", Some(Wish::Ask(Some(Smith)))),
            (
                "boleh aku bekerja jadi tukang angkut?",
                Some(Wish::Ask(Some(Porter))),
            ),
            ("aku ingin membasmi bandit", Some(Wish::Ask(Some(Hunter)))),
            (
                "minta kerja gathering dong",
                Some(Wish::Ask(Some(Gatherer))),
            ),
            ("pekerjaannya sudah selesai", None),
            ("pekerjaan sudah selesai", Some(Wish::Report)),
            ("mana upahku?", Some(Wish::Report)),
            ("aku mau berhenti kerja", Some(Wish::Quit)),
            ("kamu kerja apa?", None),
            ("apa pekerjaanmu?", None),
            ("aku takut bandit", None),
            ("hari ini cerah sekali", None),
        ] {
            assert_eq!(wish(text), want, "{text}");
        }
    }

    #[test]
    fn old_saves_have_an_empty_board() {
        let (s, _, _) = town(Era::Medieval);
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("\"board\""));
        let back: Society = serde_json::from_str(&json).unwrap();
        assert!(back.board.is_empty());
    }

    #[test]
    fn a_threat_works_better_for_the_strong_and_the_practised() {
        let (mut s, me, all) = town(Era::Medieval);
        let band = &all[..3];
        let three = s.daunts(&me, band);
        assert!((0.05..0.95).contains(&three), "{three}");
        assert!(s.daunts(&me, &band[..1]) > three - 0.25);
        // Hurt, nobody makes much of an impression.
        s.get_mut(&me).unwrap().body.vigour = 0.2;
        assert!(s.daunts(&me, band) < three);
        s.get_mut(&me).unwrap().body.vigour = 1.;
        assert!(!s.threaten(&me, band, 0.999));
        assert_eq!(s.board.nerve, 0);
        assert!(s.threaten(&me, band, 0.));
        assert_eq!(s.board.nerve, 1);
        assert!(s.daunts(&me, band) > three);
        for id in band {
            assert!(s.get(id).unwrap().bonds[&me].fear > 0.);
        }
        // A save from before knows nothing of it.
        let old: Board = serde_json::from_str("{\"open\":null}").unwrap();
        assert_eq!(old.nerve, 0);
    }

    #[test]
    fn robbers_leave_something_and_ask_nothing_of_the_poor() {
        assert_eq!(Society::toll(0), 0);
        assert_eq!(Society::toll(2), 2);
        assert_eq!(Society::toll(5), Ware::MEAL);
        assert_eq!(Society::toll(40), 20);
    }
}
