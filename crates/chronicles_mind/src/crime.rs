//! What the town knows of the player's crimes: the price on their head, and
//! how well they are thought of.
//!
//! Who saw a deed remembers it by themselves ([`crate::deed`]). This is what
//! the place as a whole holds against somebody: a fine that waits to be paid,
//! and a name that takes far longer to mend than to ruin.
use crate::deed::Deed;
use crate::society::Society;
use serde::{Deserialize, Serialize};

/// How well a stranger is thought of, from 0 to 100.
pub const STRANGER: i32 = 50;
/// Below this nobody gives them work, and guards do not talk for long.
pub const FEARED: i32 = 15;
/// So many crimes are kept in the book, the last ones.
const KEPT: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Crime {
    /// Taking from the dead who were no outlaws.
    Theft,
    Assault,
    Murder,
    /// The same against one who keeps the watch.
    Mutiny,
}

impl Crime {
    pub fn fine(self) -> u64 {
        match self {
            Self::Theft => 15,
            Self::Assault => 25,
            Self::Murder => 120,
            Self::Mutiny => 180,
        }
    }

    /// What it costs in the eyes of the town.
    fn shame(self) -> i32 {
        match self {
            Self::Theft => 5,
            Self::Assault => 8,
            Self::Murder => 26,
            Self::Mutiny => 32,
        }
    }

    /// The deed others will tell of.
    pub fn deed(self) -> Deed {
        match self {
            Self::Theft => Deed::Theft,
            Self::Assault => Deed::Assault,
            Self::Murder | Self::Mutiny => Deed::Murder,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    /// Coins on their head.
    pub bounty: u64,
    /// 0 to 100.
    pub repute: i32,
    /// The day of each, and what it was.
    pub book: Vec<(i64, Crime)>,
}

impl Default for Record {
    fn default() -> Self {
        Self {
            bounty: 0,
            repute: STRANGER,
            book: Vec::new(),
        }
    }
}

impl Record {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Hearts, in halves from 0 to 10, for a picture of it.
    pub fn hearts(&self) -> u32 {
        (self.repute.clamp(0, 100) as u32 + 5) / 10
    }

    /// What a trader asks for something worth `price`: up to half as much
    /// again from somebody nobody trusts, a tenth less from a friend.
    pub fn asks(&self, price: u64) -> u64 {
        let below = i64::from(STRANGER - self.repute).clamp(-50, 50);
        let share = if below > 0 { below } else { below / 5 };
        let more = (price as i64 * share + if share > 0 { 99 } else { 0 }) / 100;
        (price as i64 + more).max(1) as u64
    }
}

impl Society {
    /// The town has learned of a crime of the player's.
    pub fn offend(&mut self, crime: Crime) {
        let day = self.day;
        let r = &mut self.record;
        r.bounty += crime.fine();
        r.repute = (r.repute - crime.shame()).max(0);
        r.book.push((day, crime));
        let over = r.book.len().saturating_sub(KEPT);
        r.book.drain(..over);
    }

    /// Something the town is grateful for.
    pub fn earns_praise(&mut self, much: i32) {
        let r = &mut self.record;
        r.repute = (r.repute + much).min(100);
    }

    /// `paid` coins of it are paid, or sat off. What was done stays done.
    pub fn atones(&mut self, paid: u64) {
        let r = &mut self.record;
        r.bounty = r.bounty.saturating_sub(paid);
        if r.bounty == 0 {
            r.repute = (r.repute + 4).min(100);
        }
    }

    /// Time heals a name, slowly, and not while there is a price on it.
    pub(crate) fn forgets(&mut self) {
        let r = &mut self.record;
        if r.bounty == 0 && r.repute < STRANGER {
            r.repute += 1;
        }
    }

    /// Whether nobody wants to have anything to do with the player.
    pub fn outcast(&self) -> bool {
        self.record.repute < FEARED
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::CultureKey;
    use crate::era::Era;
    use crate::lang::Lang;

    #[test]
    fn a_name_is_lost_at_once_and_mended_slowly() {
        let mut s = Society::generate(7, Era::Medieval, CultureKey::RiverCurrent, 20, Lang::Id);
        assert!(s.record.is_empty() && s.record.asks(10) == 10);
        s.offend(Crime::Murder);
        s.offend(Crime::Theft);
        assert_eq!(s.record.bounty, Crime::Murder.fine() + Crime::Theft.fine());
        let low = s.record.repute;
        assert!(low < STRANGER && !s.outcast());
        assert!(s.record.asks(10) > 10);
        // A price on the head is not forgotten.
        s.tick_day();
        assert_eq!(s.record.repute, low);
        s.atones(s.record.bounty);
        assert_eq!(s.record.bounty, 0);
        let paid = s.record.repute;
        s.tick_day();
        assert_eq!(s.record.repute, paid + 1);
        assert_eq!(s.record.book.len(), 2);
        s.offend(Crime::Mutiny);
        assert!(s.outcast());
        s.earns_praise(200);
        assert_eq!((s.record.repute, s.record.hearts()), (100, 10));
        assert_eq!(s.record.asks(10), 9);

        // It is in the save, and older saves have none.
        let text = serde_json::to_string(&s).unwrap();
        let back: Society = serde_json::from_str(&text).unwrap();
        assert_eq!(back.record, s.record);
        let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
        old.as_object_mut().unwrap().remove("record");
        let old: Society = serde_json::from_value(old).unwrap();
        assert!(old.record.is_empty());
    }

    #[test]
    fn outlaws_come_back_after_some_days() {
        let mut s = Society::generate(7, Era::Classical, CultureKey::RiverCurrent, 20, Lang::Id);
        let me = s.people[0].id.clone();
        let first = s.prowl(3);
        assert_eq!(first.len(), 3);
        assert!(s.prowl(3).is_empty(), "they are there already");
        for b in &first {
            assert!(s.bandit(b) && !s.lawful(&me, b));
            s.slay(&me, b);
        }
        assert!(s.record.repute > STRANGER, "the town is glad of it");
        assert!(s.prowl(3).is_empty(), "nobody comes on the same day");
        for _ in 0..crate::hire::QUIET {
            s.tick_day();
        }
        assert_eq!(s.prowl(2).len(), 2);
    }
}
