//! Somebody begins anew: a stranger to everybody, with nothing to their name.
//! This is no rebirth: whoever goes on as somebody else after a death has the
//! people, the faith and the family of that one. Here age, looks and
//! temperament stay; what goes is everything they had, everybody they knew,
//! the customs and the faith they were raised in, and all that others
//! remember of them.
use crate::bond::Romance;
use crate::culture::FaithKey;
use crate::memory::{Ledger, Memory, Source};
use crate::rules::SoulRules;
use crate::society::Society;
use crate::soul::{Rank, Sex};
use chronicles_ids::CharacterId;

impl Sex {
    pub fn other(self) -> Self {
        match self {
            Sex::Female => Sex::Male,
            Sex::Male => Sex::Female,
        }
    }
}

impl SoulRules {
    /// Whether two of these sexes can be a couple.
    pub fn pairs(&self, a: Sex, b: Sex) -> bool {
        a != b || self.same_sex_couples
    }
}

impl Society {
    /// `who` is a man or a woman from now on, and is drawn to the other.
    pub fn set_sex(&mut self, who: &CharacterId, sex: Sex) {
        let Some(p) = self.get_mut(who).filter(|p| p.sex != sex) else {
            return;
        };
        p.sex = sex;
        p.attracted_to = vec![sex.other()];
        self.settle_couples();
    }

    /// Bring everybody in line with [`SoulRules::pairs`]. A couple the rules
    /// know nothing of stay the closest of friends.
    pub fn settle_couples(&mut self) {
        if self.rules.same_sex_couples {
            return;
        }
        for i in 0..self.people.len() {
            let sex = self.people[i].sex;
            if self.people[i].attracted_to != [sex.other()] {
                self.people[i].attracted_to = vec![sex.other()];
            }
            let p = &self.people[i];
            let same = |id: &CharacterId| self.get(id).is_some_and(|q| q.sex == sex);
            let friends: Vec<CharacterId> = p
                .bonds
                .iter()
                .filter(|(id, b)| {
                    let love = b.romance.couple() || b.romance == Romance::Interested;
                    (love || b.attraction > 0.0) && same(id)
                })
                .map(|(id, _)| id.clone())
                .chain(p.spouse.clone().filter(same))
                .collect();
            let p = &mut self.people[i];
            for id in friends {
                p.friends_only(&id);
            }
        }
    }

    /// Everything that ties `who` to anybody is gone, on both sides. They own
    /// nothing, serve nobody and hold no rank. False if there is no such person.
    pub fn begin_anew(&mut self, who: &CharacterId) -> bool {
        let Some(i) = self.idx(who) else {
            return false;
        };
        let name = self.people[i].name.clone();
        let is = |id: &CharacterId| id == who;
        let not = |id: &CharacterId| id != who;
        let played = self.is_player(who);
        for p in self.people.iter_mut().filter(|p| p.id != *who) {
            p.bonds.remove(who);
            if p.spouse.as_ref().is_some_and(is) {
                p.spouse = None;
            }
            p.parents.retain(not);
            p.children.retain(not);
            p.grievances
                .retain(|g| not(&g.against) && !g.victim.as_ref().is_some_and(is));
            p.thoughts
                .retain(|t| !t.en.contains(&name) && !t.id.contains(&name));
            for w in &mut p.body.wounds {
                if w.by.as_ref().is_some_and(is) {
                    w.by = None;
                }
            }
            let m = &mut p.memory;
            m.episodes.retain(|e| {
                not(&e.actor)
                    && !e.target.as_ref().is_some_and(is)
                    && !matches!(&e.source, Source::Told(from) if is(from))
            });
            m.promises.retain(|x| not(&x.by));
            m.said.remove(who);
            for s in m.said.values_mut().flatten() {
                s.told.retain(not);
            }
            m.hearsay.retain(|h| not(&h.from) && not(&h.by));
            m.tidings.retain(|t| not(&t.by) && !t.people.iter().any(is));
            m.topics.retain(|t| not(&t.with));
            for t in &mut m.topics {
                t.shared_with.retain(not);
            }
            if played {
                m.player = Ledger::default();
                m.sayings.clear();
            }
        }
        self.rumours
            .retain(|r| not(&r.about) && not(&r.origin) && !r.victim.as_ref().is_some_and(is));
        self.schemes.retain(|s| not(&s.leader) && not(&s.target));
        for s in &mut self.schemes {
            s.members.retain(not);
        }
        self.pending.retain(|x| not(&x.who) && not(&x.against));
        self.favours.retain(|f| not(&f.asker) && not(&f.player));
        for o in &mut self.realm.offices {
            if o.holder.as_ref().is_some_and(is) {
                o.holder = None;
            }
        }
        let board = &mut self.board;
        if board
            .open
            .as_ref()
            .is_some_and(|c| is(&c.employer) || is(&c.worker))
        {
            board.open = None;
        }
        board.outlaws.remove(who);
        board.pasts.remove(who);
        if played {
            (board.given, board.paid, board.nerve) = (0, 0, 0);
        }
        self.army.men.remove(who);
        self.army.foes.remove(who);
        self.fed.remove(who);

        let household = self.new_household(&name);
        let home = &mut self.households[household as usize];
        (home.wallet, home.food, home.comfort) = (0, 0.0, 0.0);
        let p = &mut self.people[i];
        p.spouse = None;
        p.parents.clear();
        p.children.clear();
        p.bonds.clear();
        p.memory = Memory::default();
        p.grievances.clear();
        p.thoughts.clear();
        p.job = None;
        p.rank = Rank::Commoner;
        p.skill = 0.0;
        // Of no lineage that is told of here, and of no people and no faith.
        p.house = u32::MAX;
        p.household = household;
        p.rootless = true;
        p.faith = FaithKey::Unbelief;
        p.piety = 0.0;
        p.psyche.weathered = Default::default();
        p.psyche.moments.clear();
        p.refresh_dispositions();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogue::Conversation;
    use crate::tie::{Tie, bind};
    use crate::{culture::CultureKey, era::Era, lang::Lang};

    fn village(seed: u64) -> Society {
        Society::generate(seed, Era::Medieval, CultureKey::RiverCurrent, 40, Lang::Id)
    }

    /// Two grown people of these sexes who are no family and unmarried.
    fn two(s: &mut Society, a: Sex, b: Sex) -> [CharacterId; 2] {
        crate::tie::unattach(s);
        let today = s.date;
        let grown: Vec<_> = s.people.iter().filter(|p| p.age(today) >= 18).collect();
        for p in &grown {
            for q in &grown {
                if p.id != q.id && p.sex == a && q.sex == b && p.kin_of(&q.id).is_none() {
                    return [p.id.clone(), q.id.clone()];
                }
            }
        }
        panic!("nobody");
    }

    #[test]
    fn couples_are_a_man_and_a_woman_through_the_years() {
        for seed in 1..6 {
            let mut s = village(seed);
            for _ in 0..400 {
                s.tick_day();
            }
            for p in &s.people {
                assert_eq!(p.attracted_to, [p.sex.other()], "{}", p.name);
                let other = |id: &CharacterId| s.get(id).unwrap().sex != p.sex;
                assert!(p.spouse.as_ref().is_none_or(other), "{}", p.name);
                for (id, b) in &p.bonds {
                    assert!(b.romance.is_none() || other(id), "{} {id:?}", p.name);
                }
            }
        }
    }

    #[test]
    fn two_men_or_two_women_become_friends_and_no_more() {
        for sex in [Sex::Male, Sex::Female] {
            let mut s = village(3);
            let [a, b] = two(&mut s, sex, sex);
            for tie in [Tie::Smitten, Tie::Sweetheart, Tie::Betrothed, Tie::Married] {
                bind(&mut s, &a, &b, tie);
                assert!(s.get(&a).unwrap().spouse.is_none());
                assert!(Tie::of(s.get(&a).unwrap().bonds.get(&b)) < Tie::Smitten);
            }
            bind(&mut s, &a, &b, Tie::Close);
            assert_eq!(Tie::of(s.get(&a).unwrap().bonds.get(&b)), Tie::Close);
            // Whoever builds on the game may have it otherwise.
            s.rules.same_sex_couples = true;
            bind(&mut s, &a, &b, Tie::Married);
            assert_eq!(s.get(&a).unwrap().spouse.as_ref(), Some(&b));
            // Such a world comes back as it was, and under these rules as friends.
            s.after_load();
            assert!(s.get(&a).unwrap().spouse.is_some());
            s.rules.same_sex_couples = false;
            s.after_load();
            assert!(s.get(&a).unwrap().spouse.is_none());
            assert_eq!(Tie::of(s.get(&a).unwrap().bonds.get(&b)), Tie::Close);
        }
    }

    #[test]
    fn old_saves_have_no_such_setting() {
        let rules = SoulRules::default();
        let mut v = serde_json::to_value(&rules).unwrap();
        v.as_object_mut().unwrap().remove("same_sex_couples");
        assert_eq!(serde_json::from_value::<SoulRules>(v).unwrap(), rules);
    }

    #[test]
    fn whoever_begins_anew_is_a_stranger_with_nothing() {
        let mut s = village(9);
        for _ in 0..30 {
            s.tick_day();
        }
        // Somebody with a family.
        let who = s
            .people
            .iter()
            .find(|p| p.spouse.is_some() && !p.children.is_empty() && !p.parents.is_empty())
            .or_else(|| s.people.iter().find(|p| p.spouse.is_some()))
            .unwrap()
            .id
            .clone();
        s.player = Some(who.clone());
        let friend = s.get(&who).unwrap().spouse.clone().unwrap();
        let mut talk = Conversation::begin(&mut s, &friend, 0.0).unwrap();
        let said = talk.prepare(&s, "Aku berjanji akan membangun jembatan batu besok.");
        talk.commit(&mut s, said, None);
        let (age, looks) = {
            let p = s.get(&who).unwrap();
            (p.birth, p.looks)
        };
        assert!(s.begin_anew(&who));
        let raw = serde_json::to_value(&s).unwrap();
        for p in raw["people"].as_array().unwrap() {
            if p["id"] == who.0.as_str() {
                continue;
            }
            assert!(!p.to_string().contains(&format!("\"{}\"", who.0)), "{p}");
        }
        for part in ["rumours", "schemes", "pending", "realm", "army", "board"] {
            assert!(
                !raw[part].to_string().contains(&format!("\"{}\"", who.0)),
                "{part}"
            );
        }
        let p = s.get(&who).unwrap();
        assert!(p.spouse.is_none() && p.parents.is_empty() && p.children.is_empty());
        assert!(p.bonds.is_empty() && p.memory == Memory::default());
        assert_eq!((p.job.as_deref(), p.rank), (None, Rank::Commoner));
        assert_eq!(s.households[p.household as usize].wallet, 0);
        assert_eq!((p.birth, p.looks), (age, looks));
        // No customs and no faith, unlike whoever a life goes on as.
        assert!(p.rootless && p.customs().taboos.is_empty() && p.piety == 0.0);
        assert_eq!(p.faith, FaithKey::Unbelief);
        assert!(!s.get(&friend).unwrap().rootless);
        let mut old = serde_json::to_value(p).unwrap();
        old.as_object_mut().unwrap().remove("rootless");
        assert!(!serde_json::from_value::<crate::person::Person>(old).unwrap().rootless);
        // Everybody is an acquaintance at most, and life goes on.
        assert_eq!(
            Tie::of(s.get(&friend).unwrap().bonds.get(&who)),
            Tie::Acquaintance
        );
        assert_eq!(
            s.get(&friend).unwrap().bonds.get(&who).map(|b| b.romance),
            None
        );
        assert!(s.people.iter().all(|p| p.spouse.as_ref() != Some(&who)));
        for _ in 0..60 {
            s.tick_day();
        }
        let mut talk = Conversation::begin(&mut s, &friend, 0.0).unwrap();
        let said = talk.prepare(&s, "Halo, apa kabar?");
        assert!(!talk.commit(&mut s, said, None).reply.is_empty());
        assert_ne!(
            s.get(&friend).unwrap().bonds[&who].romance,
            Romance::Married
        );
        assert!(!s.begin_anew(&CharacterId::from("nobody")));
    }

    #[test]
    fn whoever_is_made_a_man_or_a_woman_leaves_no_couple_behind() {
        let mut s = village(5);
        let wife = s
            .people
            .iter()
            .find(|p| p.sex == Sex::Female && p.spouse.is_some())
            .unwrap()
            .id
            .clone();
        let husband = s.get(&wife).unwrap().spouse.clone().unwrap();
        s.set_sex(&wife, Sex::Male);
        assert_eq!(s.get(&wife).unwrap().attracted_to, [Sex::Female]);
        for id in [&wife, &husband] {
            assert!(s.get(id).unwrap().spouse.is_none());
        }
    }
}
