//! One day of life for everyone: needs, a schedule of activities, meetings
//! and gossip, work and spending, reflection on grievances, courtship,
//! births and deaths, and the politics of the realm. All work is bounded
//! per person so a day costs roughly linear time in the population.
use crate::bond::{Bond, Romance, push};
use crate::conscience::{Response, Situation, Stage, deliberate};
use crate::culture::faith;
use crate::deed::Deed;
use crate::family::{attraction, may_court};
use crate::memory::{Episode, Source};
use crate::person::Activity;
use crate::personality::Facet;
use crate::politics::{Faction, OfficeKind, Scheme, SchemeKind};
use crate::rand::{clamp01, hash_str, index, roll};
use crate::society::{DayReport, Event, Society, Witnesses, pair_mut};
use crate::soul::{Disposition, Emotion, Need, Rank, Sex};
use crate::work::{FOOD_PRICE, MarketDay, Place, food_yield, job, spend_at};
use chronicles_ids::CharacterId;

const SLOTS: u64 = 3;
const COURTING: u8 = 1;
const PLOTTING: u8 = 2;

/// Indices in the current society for a single day's physical work and meals.
/// Both lists are sorted. Neither a wage nor a second serving is due for these.
#[derive(Default)]
pub struct VillageDay {
    pub fed: std::collections::BTreeSet<usize>,
    pub working: std::collections::BTreeSet<usize>,
}

impl Society {
    /// Advance the community by one day.
    pub fn tick_day(&mut self) -> DayReport {
        self.tick_market(None)
    }

    pub fn tick_market(&mut self, market: Option<&mut MarketDay>) -> DayReport {
        self.tick_village(market, &VillageDay::default())
    }

    pub fn tick_village(&mut self, mut market: Option<&mut MarketDay>, village: &VillageDay) -> DayReport {
        self.date.next_day();
        self.day += 1;
        self.forgets();
        let mut report = DayReport {
            day: self.day,
            events: Vec::new(),
        };
        self.daily_needs();
        self.daily_bondage();
        let health = self.body_marks();
        let ailing: Vec<usize> = (0..self.people.len())
            .filter(|&i| self.people[i].alive() && self.people[i].body.need_of_care() > 0.2)
            .collect();
        let mut worked = vec![0u8; self.people.len()];
        let flags = self.daily_flags();
        self.nature.log = crate::nature::DayLog {
            exposed: vec![0; self.people.len()],
            prepared: vec![0; self.households.len()],
            rescuers: Vec::new(),
        };
        for slot in 0..SLOTS {
            let places = self.schedule(slot, &mut worked, &flags, &ailing);
            self.meet(slot, &places, &mut report);
        }
        let (raw, out) = self.weathered();
        self.nature_day(&mut report);
        self.body_day(raw, &out, &mut report);
        if let Some(m) = market.as_ref() {
            // A cultivated bed already yielded the household's grain or flax.
            for &i in m.away.iter().chain(&m.field_hands) {
                if let Some(slots) = worked.get_mut(i) {
                    *slots = 0;
                }
            }
        }
        for &i in &village.working {
            if let Some(slots) = worked.get_mut(i) {
                *slots = 0;
            }
        }
        self.economy(&worked, &mut report, market.as_deref_mut(), village);
        for &i in &village.fed {
            if let Some(p) = self.people.get_mut(i).filter(|p| p.alive() && !p.is_player) {
                p.needs.set(Need::Hunger, 1.);
                p.needs.set(Need::Comfort, self.households[p.household as usize].comfort);
                if let Some(m) = market.as_deref_mut() {
                    m.rations[i] = Some(1.);
                } else {
                    p.body.nutrition.ration(1., &self.rules.body, self.day);
                }
            }
        }
        if let Some(m) = market {
            m.worked = worked;
            for &(i, portion) in &m.road_meals {
                if let Some(slot) = m.rations.get_mut(i) {
                    slot.get_or_insert(portion);
                }
            }
            for (p, portion) in self.people.iter_mut().zip(&m.rations) {
                if let Some(fed) = portion
                    && p.alive()
                    && !p.is_player
                    && self.player.as_ref() != Some(&p.id)
                {
                    p.body.nutrition.ration(*fed, &self.rules.body, self.day);
                }
            }
        }
        self.body_events(&health, &mut report);
        self.reflect(&mut report);
        self.echoes();
        // Whoever was told something terrible has been to see by now.
        for i in 0..self.people.len() {
            if !self.people[i].memory.tidings.is_empty() {
                let who = self.people[i].id.clone();
                self.look_into(&who);
            }
        }
        self.romance(&mut report);
        self.births(&mut report);
        self.mortality(&mut report);
        self.intrigue(&mut report);
        crate::favour::lapse(self);
        self.war_day();
        self.foreign_day();
        if self.day % 30 == 0 {
            self.govern(&mut report);
        }
        // Weekly upkeep, spread over the week so no single day pays for everyone.
        let player = self.player.clone();
        let budget = self.rules.memory_budget;
        let bond_budget = self.rules.bond_budget;
        let turn = self.day.rem_euclid(7) as usize;
        for p in self
            .people
            .iter_mut()
            .skip(turn)
            .step_by(7)
            .filter(|p| p.alive())
        {
            for _ in 0..7 {
                p.memory.fade(player.as_ref(), budget);
            }
            if p.bonds.len() > bond_budget {
                prune_bonds(p, bond_budget);
            }
        }
        report
    }

    /// Words go on working after they were said. In a quiet hour one of them
    /// comes back, moves the heart a little further the way it did then, and
    /// has a little less power after that.
    fn echoes(&mut self) {
        let rules = self.rules.words.clone();
        let (seed, day) = (self.seed, self.day);
        for i in 0..self.people.len() {
            let p = &self.people[i];
            if !p.alive() || p.is_player || p.memory.said.is_empty() {
                continue;
            }
            let of = |f: Facet, broad: f32| {
                if p.psyche.formed {
                    p.psyche.facet(f)
                } else {
                    broad
                }
            };
            let anxious = of(Facet::Anxiety, p.traits.emotionality);
            let tender = of(Facet::Sentimentality, p.traits.emotionality);
            let forgives = of(Facet::Forgiveness, p.traits.agreeableness);
            let key = hash_str(&p.id.0);
            let speakers: Vec<(CharacterId, String)> = p
                .memory
                .said
                .iter()
                .filter(|(_, said)| said.iter().any(|s| s.live >= rules.echo_from))
                .map(|(by, _)| (by.clone(), self.name_of(by)))
                .collect();
            let p = &mut self.people[i];
            for (by, name) in speakers {
                let said = p.memory.said.get_mut(&by).expect("listed above");
                let Some(s) = said
                    .iter_mut()
                    .filter(|s| s.live >= rules.echo_from)
                    .max_by(|a, b| a.live.total_cmp(&b.live))
                else {
                    continue;
                };
                let kind = s.felt >= 0.0;
                let dwells = if kind {
                    0.35 + 0.6 * tender
                } else {
                    0.40 + 0.5 * anxious - 0.25 * forgives
                };
                if roll(seed, &[0xEC40, key, hash_str(&by.0), day as u64]) >= dwells {
                    continue;
                }
                let (live, felt, words) = (s.live, s.felt, s.quote());
                s.live *= rules.echo_keep;
                let moved = rules.echo * live * felt.signum();
                let b = p.bond(&by);
                push(&mut b.affection, moved, -1.0, 1.0);
                if kind {
                    p.affect.feel(Emotion::Joy, 0.05 * live);
                } else {
                    push(&mut b.resentment, -0.5 * moved, 0.0, 1.0);
                    p.affect.feel(Emotion::Sadness, 0.08 * live);
                }
                if words.is_empty() {
                    continue;
                }
                let (en, id) = if kind {
                    (
                        format!("{name} said \"{words}\". It still makes me smile."),
                        format!("{name} bilang, \"{words}\". Aku masih tersenyum mengingatnya."),
                    )
                } else {
                    (
                        format!("{name} said \"{words}\". I keep hearing it."),
                        format!("Kata-kata {name} masih terngiang: \"{words}\"."),
                    )
                };
                p.think(day, en, id);
            }
        }
    }

    fn daily_needs(&mut self) {
        let today = self.date;
        let work_age = self.work_age();
        let adult = self.rules.adult_age;
        let mut new_workers = Vec::new();
        for (i, p) in self.people.iter_mut().enumerate() {
            if !p.alive() || p.is_player {
                continue;
            }
            let n = &mut p.needs;
            // A night's sleep, less what the day took.
            n.add(Need::Rest, 0.22);
            n.add(Need::Belonging, -0.1 + p.traits.extraversion * -0.05);
            n.add(Need::Esteem, -0.03);
            n.add(
                Need::Intimacy,
                if p.spouse.is_some() { -0.02 } else { -0.05 },
            );
            n.add(Need::Purpose, -0.05);
            n.add(Need::Faith, -0.06 * p.piety);
            n.add(Need::Safety, 0.08);
            let resilience = 1.0 - p.traits.emotionality;
            p.affect.decay_day(resilience);
            if (today.month, today.day) == (p.birth.month, p.birth.day) {
                let age = p.age(today);
                if age == work_age && p.job.is_none() {
                    new_workers.push(i);
                }
                if age <= adult {
                    // Upbringing: values settle toward the household's as children grow.
                    p.values.tradition = clamp01(p.values.tradition * 0.97 + 0.03 * 0.5);
                }
                p.refresh_dispositions();
            }
        }
        for i in new_workers {
            self.assign_job_pub(i);
        }
    }

    pub(crate) fn assign_job_pub(&mut self, i: usize) {
        // Re-run the generation-time assignment for someone coming of age.
        let key = hash_str(&self.people[i].id.0) ^ self.seed ^ self.day as u64;
        let options: Vec<_> = crate::work::jobs_in(self.era)
            .filter(|j| j.rank <= Rank::Skilled)
            .collect();
        if options.is_empty() {
            return;
        }
        let j = options[index(self.seed, &[0xE0, key], options.len())];
        self.people[i].job = Some(j.key.to_owned());
        self.people[i].rank = self.people[i].rank.max(j.rank);
    }

    /// Facts that hold all day, worked out once rather than per slot.
    fn daily_flags(&self) -> Vec<u8> {
        let mut plotters: Vec<&CharacterId> = Vec::new();
        for s in self.schemes.iter().filter(|s| s.active()) {
            plotters.push(&s.leader);
            plotters.extend(s.members.iter());
        }
        self.people
            .iter()
            .map(|p| {
                let courting = p.alive()
                    && p.spouse.is_none()
                    && p.bonds.values().any(|b| b.romance == Romance::Courting);
                ((courting as u8) * COURTING) | ((plotters.contains(&&p.id) as u8) * PLOTTING)
            })
            .collect()
    }

    /// Choose what everyone does in a slot and where. Returns occupants per place.
    fn schedule(
        &mut self,
        slot: u64,
        worked: &mut [u8],
        flags: &[u8],
        ailing: &[usize],
    ) -> Vec<Vec<usize>> {
        let mut places: Vec<Vec<usize>> = vec![Vec::new(); Place::ALL.len()];
        let rite_day = |every: u32, day: i64| every > 0 && day % every as i64 == 0;
        let offices: Vec<CharacterId> = self
            .realm
            .offices
            .iter()
            .filter_map(|o| o.holder.clone())
            .collect();
        let today = self.date;
        let work_age = self.work_age();
        let sky = self.nature.severity(&self.rules.nature);
        for i in 0..self.people.len() {
            let p = &self.people[i];
            if !p.alive() {
                continue;
            }
            if p.is_player {
                places[p.place as usize].push(i);
                continue;
            }
            let age = p.age(today);
            let w = p.need_weights();
            let n = &p.needs;
            let key = hash_str(&p.id.0);
            let jitter = |k: u64| roll(self.seed, &[0xE1, key, self.day as u64, slot, k]) * 0.15;
            let f = faith(p.faith);
            let mut options: Vec<(Activity, Place, f32)> = Vec::new();
            if age < 6 {
                options.push((Activity::Play, Place::Home, 1.0));
            } else if age < work_age {
                options.push((Activity::Play, Place::Fields, 0.5 + jitter(0)));
                if self.era >= crate::era::Era::AxialAge {
                    options.push((
                        Activity::Study,
                        Place::Workshop,
                        0.45 + p.traits.conscientiousness * 0.3 + jitter(1),
                    ));
                }
                options.push((Activity::Family, Place::Home, 0.4 + jitter(2)));
            } else {
                let job_place = if offices.contains(&p.id) {
                    Some(Place::Court)
                } else {
                    p.job.as_deref().and_then(job).map(|j| j.place)
                };
                if let Some(place) = job_place {
                    let money_short = (1.0
                        - (self.households[p.household as usize].wallet as f32 / 60.0))
                        .clamp(0.0, 1.0);
                    let score = 0.55
                        + p.traits.conscientiousness * 0.3
                        + n.urgency(Need::Purpose, w[Need::Purpose as usize])
                        + money_short * 0.4
                        - n.urgency(Need::Rest, w[Need::Rest as usize])
                        - if slot == 2 { 0.5 } else { 0.0 };
                    options.push((Activity::Work, place, score + jitter(3)));
                }
                let rite = rite_day(f.rite_every, self.day);
                options.push((
                    Activity::Worship,
                    Place::Shrine,
                    n.urgency(Need::Faith, w[Need::Faith as usize])
                        + if rite { p.piety * 0.8 } else { 0.0 }
                        + jitter(4),
                ));
                let social_place = if slot == 2 {
                    Place::Gathering
                } else {
                    Place::Market
                };
                options.push((
                    Activity::Socialize,
                    social_place,
                    n.urgency(Need::Belonging, w[Need::Belonging as usize])
                        + p.traits.extraversion * 0.25
                        + if slot == 2 { 0.2 } else { 0.0 }
                        + jitter(5),
                ));
                if p.spouse.is_some() || !p.children.is_empty() {
                    options.push((
                        Activity::Family,
                        Place::Home,
                        0.3 + p.customs().collectivism * 0.2
                            + if slot == 2 { 0.3 } else { 0.0 }
                            + jitter(6),
                    ));
                }
                if flags[i] & COURTING != 0 {
                    options.push((
                        Activity::Court,
                        Place::Gathering,
                        n.urgency(Need::Intimacy, w[Need::Intimacy as usize]) + 0.35 + jitter(7),
                    ));
                }
                options.push((
                    Activity::Leisure,
                    Place::Home,
                    n.urgency(Need::Rest, w[Need::Rest as usize])
                        + p.values.pleasure * 0.2
                        + jitter(8),
                ));
                if self.households[p.household as usize].food < 2.0 && slot == 0 {
                    options.push((Activity::Shop, Place::Market, 0.8 + jitter(9)));
                }
                if let Some(g) = p
                    .grievances
                    .iter()
                    .filter(|g| g.open())
                    .max_by(|a, b| a.intensity.total_cmp(&b.intensity))
                {
                    options.push((
                        Activity::Brood,
                        Place::Wilds,
                        g.intensity * 0.5 + (1.0 - p.traits.extraversion) * 0.2 + jitter(10),
                    ));
                    if g.response == Some(Response::Justice) && !g.acted {
                        options.push((Activity::Petition, Place::Court, 0.9 + jitter(11)));
                    }
                }
                let grief = p.affect.get(Emotion::Grief);
                if grief > 0.35 {
                    options.push((Activity::Mourn, Place::Shrine, grief * 0.9 + jitter(12)));
                }
                if flags[i] & PLOTTING != 0 && slot == 2 {
                    options.push((
                        Activity::Scheme,
                        Place::Gathering,
                        0.5 + p.values.power * 0.3 + jitter(13),
                    ));
                }
                let hunger = n.urgency(Need::Hunger, 1.0);
                if hunger > 0.35 && self.households[p.household as usize].wallet < FOOD_PRICE {
                    options.push((
                        Activity::Beg,
                        Place::Market,
                        hunger - (1.0 - p.traits.honesty) * 0.1 - p.customs().honor * 0.2
                            + jitter(14),
                    ));
                    let temptation =
                        hunger - p.conscience() * 0.8 - f.tenets.charity * p.piety * 0.2;
                    if temptation > self.rules.theft_desperation - 0.4 {
                        options.push((Activity::Steal, Place::Market, temptation + jitter(15)));
                    }
                }
            }
            // The ill keep to their bed, and those who love them sit with them.
            let p = &self.people[i];
            let need = p.body.need_of_care();
            if need > 0.2 {
                options.push((Activity::Ail, Place::Home, 0.5 + 2.2 * need + jitter(16)));
            } else if age >= work_age
                && let Some((_, want)) = self.ward(i, ailing)
            {
                let kind = 0.6 + 0.5 * p.values.benevolence;
                options.push((
                    Activity::Nurse,
                    Place::Home,
                    0.4 + 1.3 * want * kind + jitter(17),
                ));
            }
            crate::nature::weigh(self, i, &sky, &mut options);
            let (activity, place, _) =
                options
                    .into_iter()
                    .fold((Activity::Leisure, Place::Home, f32::MIN), |best, o| {
                        if o.2 > best.2 { o } else { best }
                    });
            let household = self.people[i].household as usize;
            let log = &mut self.nature.log;
            if sky.acute() > 0.0 && crate::nature::outdoors(place) {
                if let Some(x) = log.exposed.get_mut(i) {
                    *x += 1;
                }
            }
            match activity {
                Activity::Prepare => {
                    if let Some(x) = log.prepared.get_mut(household) {
                        *x += 1;
                    }
                }
                Activity::Rescue => log.rescuers.push(i),
                _ => {}
            }
            let p = &mut self.people[i];
            p.doing = activity;
            p.place = place;
            if activity == Activity::Work {
                worked[i] += 1;
            }
            apply_activity(p, activity);
            places[place as usize].push(i);
        }
        places
    }

    /// People who share a place meet. Each meets a few others, bounded by temperament.
    fn meet(&mut self, slot: u64, places: &[Vec<usize>], report: &mut DayReport) {
        for (pi, occupants) in places.iter().enumerate() {
            if occupants.len() < 2 {
                continue;
            }
            for (k, &a) in occupants.iter().enumerate() {
                if self.people[a].is_player {
                    continue;
                }
                let meetings = 1 + (self.people[a].traits.extraversion * 2.0) as usize;
                for m in 0..meetings.min(occupants.len() - 1) {
                    let pick = index(
                        self.seed,
                        &[0xE2, self.day as u64, slot, pi as u64, k as u64, m as u64],
                        occupants.len() - 1,
                    );
                    let b = occupants[if pick >= k { pick + 1 } else { pick }];
                    if self.people[b].is_player {
                        continue;
                    }
                    self.encounter(a, b, report);
                }
            }
            // Thieves take from the well-off where they stand.
            for &a in occupants {
                if self.people[a].doing == Activity::Steal {
                    self.steal(a, occupants, report);
                }
            }
        }
    }

    fn encounter(&mut self, a: usize, b: usize, report: &mut DayReport) {
        let day = self.day;
        let rules = &self.rules;
        let compat = {
            let (x, y) = (&self.people[a], &self.people[b]);
            1.0 - ((x.values.tradition - y.values.tradition).abs()
                + (x.values.benevolence - y.values.benevolence).abs()
                + (x.traits.extraversion - y.traits.extraversion).abs())
                / 3.0
        };
        {
            let (pa, pb) = pair_mut(&mut self.people, a, b);
            let ba = pa.bond(&pb.id);
            ba.contact(day, rules);
            push(&mut ba.affection, (compat - 0.45) * 0.02, -1.0, 1.0);
            let bb = pb.bond(&pa.id);
            bb.contact(day, rules);
            push(&mut bb.affection, (compat - 0.45) * 0.02, -1.0, 1.0);
            pa.needs.add(Need::Belonging, 0.08);
            pb.needs.add(Need::Belonging, 0.08);
        }
        self.gossip(a, b);
        self.confide(a, b);
        self.flirt(a, b, report);
        self.recruit(a, b, report);
    }

    /// `a` tells `b` what somebody said to them, if it will not leave them
    /// alone: what the two say aloud when the player is there to hear it.
    fn confide(&mut self, a: usize, b: usize) {
        use crate::dialogue::among;
        let seed = self.seed ^ ((a as u64) << 32 | b as u64);
        let open = 0.25 + 0.5 * self.people[a].traits.extraversion;
        if roll(seed, &[0xE4, self.day as u64]) > open {
            return;
        }
        let (a, b) = (self.people[a].id.clone(), self.people[b].id.clone());
        if let Some(saying) = among::burden(self, &a, &b) {
            among::settles(self, &a, &b, &saying);
        }
    }

    /// `a` tells `b` the most newsworthy story `b` has not heard.
    fn gossip(&mut self, a: usize, b: usize) {
        let pa = &self.people[a];
        let pb = &self.people[b];
        let chatty =
            pa.traits.extraversion * 0.5 + pa.has(Disposition::Gossip) as u8 as f32 * 0.4 + 0.1;
        if roll(self.seed, &[0xE3, self.day as u64, a as u64, b as u64])
            > chatty * self.rules.gossip_rate * 2.0
        {
            return;
        }
        let campaign: Vec<&CharacterId> = pa
            .grievances
            .iter()
            .filter(|g| g.response == Some(Response::Gossip))
            .map(|g| &g.against)
            .collect();
        let best = pa
            .memory
            .episodes
            .iter()
            .filter(|e| !pb.memory.knows(e.story) && e.actor != pb.id)
            .filter(|e| {
                e.deed.is_harm()
                    || e.deed.spec().benefit >= 0.6
                    || Some(&e.actor) == self.player.as_ref()
            })
            .max_by(|x, y| {
                let score = |e: &Episode| {
                    e.salience * e.certainty
                        + campaign.contains(&&e.actor) as u8 as f32
                        + (Some(&e.actor) == self.player.as_ref()) as u8 as f32 * 0.3
                };
                score(x).total_cmp(&score(y))
            })
            .cloned();
        let Some(story) = best else { return };
        let trust = pb.bonds.get(&pa.id).map_or(0.4, Bond::trust);
        let loyalty = pb
            .bonds
            .get(&story.actor)
            .map_or(0.0, |b| b.affection.max(0.0) * 0.5);
        // Liars embellish what they pass on.
        let embellish = (1.0 - pa.traits.honesty) * 0.15;
        let certainty = clamp01(
            (story.certainty + embellish) * trust * self.rules.hearsay_discount * (1.0 - loyalty)
                + if story.source.firsthand() { 0.15 } else { 0.0 },
        );
        let teller = pa.id.clone();
        let listener = pb.id.clone();
        if let Some(r) = self.rumours.iter_mut().find(|r| r.story == story.story) {
            r.reach += 1;
        }
        let heard = Episode {
            source: Source::Told(teller),
            certainty,
            salience: story.salience * 0.8,
            feeling: 0.0,
            permanent: false,
            ..story
        };
        self.inform(&listener, heard);
    }

    fn flirt(&mut self, a: usize, b: usize, report: &mut DayReport) {
        let today = self.date;
        if !may_court(&self.people[a], &self.people[b], today, &self.rules) {
            return;
        }
        let pull = attraction(self.seed, &self.people[a], &self.people[b], today);
        let back = attraction(self.seed, &self.people[b], &self.people[a], today);
        let rules = self.rules.clone();
        let (pa, pb) = pair_mut(&mut self.people, a, b);
        let idb = pb.id.clone();
        let ida = pa.id.clone();
        let ba = pa.bond(&idb);
        ba.attraction = pull;
        if ba.romance == Romance::Spurned {
            return;
        }
        if pull >= rules.courtship_attraction && ba.romance == Romance::None {
            ba.romance = Romance::Interested;
        }
        if ba.romance == Romance::Interested && pull >= rules.courtship_attraction {
            let bb = pb.bond(&ida);
            bb.attraction = back;
            if back >= rules.courtship_attraction * 0.9 {
                bb.romance = Romance::Courting;
                pa.bond(&idb).romance = Romance::Courting;
                pa.affect.feel(Emotion::Love, pull * 0.4);
                pb.affect.feel(Emotion::Love, back * 0.4);
                report.events.push(Event::Courting { a: ida, b: idb });
            } else if pa.traits.extraversion > 0.5 {
                // A declared interest that is not returned is respected.
                pa.bond(&idb).romance = Romance::Spurned;
                pa.affect.feel(Emotion::Sadness, pull * 0.3);
                report.events.push(Event::Spurned {
                    suitor: ida,
                    by: idb,
                });
            }
        } else if ba.romance == Romance::Courting {
            push(&mut ba.affection, 0.03 * pull, -1.0, 1.0);
            let bb = pb.bond(&ida);
            push(&mut bb.affection, 0.03 * back, -1.0, 1.0);
            pa.needs.add(Need::Intimacy, 0.2);
            pb.needs.add(Need::Intimacy, 0.2);
        }
    }

    fn steal(&mut self, thief: usize, occupants: &[usize], report: &mut DayReport) {
        let mine = self.people[thief].household;
        let Some(&victim) = occupants
            .iter()
            .filter(|&&v| self.people[v].household != mine && !self.people[v].is_player)
            .max_by_key(|&&v| self.households[self.people[v].household as usize].wallet)
        else {
            return;
        };
        let vh = self.people[victim].household as usize;
        let amount = (self.households[vh].wallet / 10).clamp(0, 20);
        if amount == 0 {
            return;
        }
        self.households[vh].wallet -= amount;
        self.households[mine as usize].wallet += amount;
        let thief_id = self.people[thief].id.clone();
        let victim_id = self.people[victim].id.clone();
        // Some bystanders notice.
        let watchers: Vec<CharacterId> = occupants
            .iter()
            .filter(|&&o| o != thief && o != victim)
            .filter(|&&o| roll(self.seed, &[0xE4, self.day as u64, o as u64]) < 0.25)
            .map(|&o| self.people[o].id.clone())
            .collect();
        let caught = !watchers.is_empty();
        let mut seen = watchers;
        if caught {
            seen.push(victim_id.clone());
        }
        let story = self.deed(
            &thief_id,
            Deed::Theft,
            Some(&victim_id),
            Witnesses::These(seen),
            "at the market",
        );
        let _ = story;
        let day = self.day;
        let p = &mut self.people[thief];
        p.affect.feel(Emotion::Guilt, p.conscience());
        p.think(
            day,
            "I took what was not mine. My children had to eat.".into(),
            "Aku mengambil yang bukan milikku. Anak-anakku harus makan.".into(),
        );
        report.events.push(Event::Theft {
            thief: thief_id,
            victim: victim_id,
            amount,
        });
    }

    fn economy(
        &mut self,
        worked: &[u8],
        report: &mut DayReport,
        mut market: Option<&mut MarketDay>,
        village: &VillageDay,
    ) {
        let tax = self.realm.laws.tax;
        let mut taxes = 0i64;
        for (i, p) in self.people.iter().enumerate() {
            if worked.get(i).copied().unwrap_or(0) == 0 || !p.alive() {
                continue;
            }
            let work = p.job.as_deref().and_then(job);
            let wage = work.map_or(2, |j| j.wage);
            let effort = (0.7 + p.skill * 0.6) * worked[i].min(2) as f32 / 2.0;
            let house = &mut self.households[p.household as usize];
            if work.is_some_and(|j| j.trade == crate::work::Trade::Food) {
                // Producers feed their own first; a share goes to the lord as tribute.
                // Drought, flood and storm take their share of the yield first.
                let yield_days = food_yield(wage, effort, self.nature.harvest());
                let levy = yield_days * tax;
                house.food += yield_days - levy;
                taxes += (levy * FOOD_PRICE as f32 * 0.5).round() as i64;
            } else {
                let earned = (wage as f32 * 2.0 * effort).round() as i64;
                let levy = (earned as f32 * tax).round() as i64;
                taxes += levy;
                house.wallet += earned - levy;
            }
        }
        // The ruling house lives from the treasury.
        if let Some(ruler) = self
            .realm
            .holder(OfficeKind::Ruler)
            .and_then(|r| self.idx(r))
        {
            let stipend = (taxes / 3).max(2);
            self.households[self.people[ruler].household as usize].wallet += stipend;
            taxes -= stipend;
        }
        self.realm.treasury += taxes;
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); self.households.len()];
        for (i, p) in self.people.iter().enumerate() {
            if p.alive() && !p.is_player && !village.fed.contains(&i)
                && !market.as_ref().is_some_and(|m| m.away.contains(&i)) {
                members[p.household as usize].push(i);
            }
        }
        if let Some(m) = market.as_deref_mut() {
            m.rations.clear();
            m.rations.resize(self.people.len(), None);
        }
        let relief = self.realm.laws.relief;
        let ruler = self.realm.holder(OfficeKind::Ruler).cloned();
        for (h, list) in members.iter().enumerate() {
            if list.is_empty() {
                continue;
            }
            let head = list[0];
            let p = &self.people[head];
            let thrift = p.values.security * 0.6 + p.traits.conscientiousness * 0.4;
            let f = faith(p.faith);
            let rite = f.rite_every > 0 && self.day % f.rite_every as i64 == 0;
            let local = market
                .as_deref_mut()
                .map(|m| match m.residents.get(&(h as u32)) {
                    Some(&town) => &mut m.towns[town],
                    None => m,
                });
            let price = local.as_ref().map_or(FOOD_PRICE, |m| m.price.max(1));
            let spent = spend_at(
                &mut self.households[h],
                list.len(),
                thrift,
                p.values.pleasure,
                f.tenets.charity * p.piety,
                rite,
                local,
            );
            if spent.shortfall > 0.0 {
                // Relief from the treasury, if the law provides it.
                let need = (spent.shortfall * list.len() as f32 * price as f32).ceil() as i64;
                let grant = ((self.realm.treasury as f32 * relief * 0.1) as i64).min(need);
                if grant > 0 {
                    self.realm.treasury -= grant;
                    if market.is_some() {
                        // Treasury money can pay a neighbouring market. It
                        // cannot create grain when the local store is empty.
                        self.households[h].wallet += grant;
                    } else {
                        self.households[h].food += grant as f32 / FOOD_PRICE as f32;
                    }
                    if let Some(r) = &ruler {
                        let r = r.clone();
                        let who = self.people[head].id.clone();
                        self.deed(
                            &r,
                            Deed::Charity,
                            Some(&who),
                            Witnesses::Nobody,
                            if market.is_some() {
                                "food allowance"
                            } else {
                                "relief grain"
                            },
                        );
                    }
                } else {
                    self.ask_for_loan(head, need, report);
                }
            }
            for &m in list {
                let fed = 1.0 - spent.shortfall;
                if let Some(market) = market.as_deref_mut() {
                    market.rations[m] = Some(fed);
                }
                let hunger = self.people[m].needs.get(Need::Hunger);
                self.people[m]
                    .needs
                    .set(Need::Hunger, hunger * 0.3 + fed * 0.7);
                let comfort = self.households[h].comfort;
                self.people[m].needs.set(Need::Comfort, comfort);
                if spent.shortfall > 0.3 {
                    self.people[m].affect.feel(Emotion::Fear, 0.1);
                }
            }
        }
    }

    fn ask_for_loan(&mut self, borrower: usize, need: i64, report: &mut DayReport) {
        let bid = self.people[borrower].id.clone();
        let mine = self.people[borrower].household;
        let lender = self.people[borrower]
            .bonds
            .iter()
            .filter(|(_, b)| b.regard() > 0.2)
            .filter_map(|(id, b)| self.idx(id).map(|i| (i, b.closeness() + b.regard())))
            .filter(|(i, _)| {
                self.people[*i].alive()
                    && self.people[*i].household != mine
                    && !self.people[*i].is_player
            })
            .filter(|(i, _)| self.households[self.people[*i].household as usize].wallet > need * 3)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        let Some(l) = lender else { return };
        let generous = self.people[l].values.benevolence * 0.6
            + self.people[l].bonds.get(&bid).map_or(0.0, |b| b.regard()) * 0.4;
        if generous < 0.35 {
            return;
        }
        let lh = self.people[l].household as usize;
        self.households[lh].wallet -= need;
        self.households[mine as usize].wallet += need;
        let lid = self.people[l].id.clone();
        self.deed(&lid, Deed::Loan, Some(&bid), Witnesses::Nobody, "");
        report.events.push(Event::Loan {
            lender: lid,
            borrower: bid,
            amount: need,
        });
    }

    /// Everyone with an open grievance reflects on the heaviest one.
    fn reflect(&mut self, report: &mut DayReport) {
        let adult = self.rules.adult_age;
        for i in 0..self.people.len() {
            if !self.people[i].alive() || self.people[i].is_player {
                continue;
            }
            let Some(gi) = (0..self.people[i].grievances.len())
                .filter(|&g| {
                    self.people[i].grievances[g].open()
                        && self.people[i].grievances[g].stage != Stage::Committed
                })
                .max_by(|&x, &y| {
                    self.people[i].grievances[x]
                        .weight()
                        .total_cmp(&self.people[i].grievances[y].weight())
                })
            else {
                continue;
            };
            let g = self.people[i].grievances[gi].clone();
            let offender = self.idx(&g.against).map(|o| &self.people[o]);
            let offender_name = offender.map_or_else(|| g.against.0.clone(), |o| o.name.clone());
            let victim_name = g.victim.as_ref().map(|v| self.name_of(v));
            let offender_status = offender.map_or(0.3, |o| {
                let office = self.realm.office_of(&o.id).map_or(0.0, OfficeKind::power);
                o.rank.status().max(office)
            });
            let judge = self.realm.justice().cloned();
            let me = &self.people[i];
            let justice_trust = judge
                .as_ref()
                .and_then(|j| me.bonds.get(j))
                .map_or(0.4, |b| clamp01(b.trust() * 0.6 + b.regard() * 0.4))
                * (0.5 + self.realm.legitimacy * 0.5);
            let provoked = {
                let side: Vec<&CharacterId> =
                    std::iter::once(&me.id).chain(g.victim.iter()).collect();
                let count = me
                    .memory
                    .episodes
                    .iter()
                    .filter(|e| {
                        side.contains(&&e.actor)
                            && e.target.as_ref() == Some(&g.against)
                            && e.deed.is_harm()
                            && e.day <= g.opened
                    })
                    .count();
                clamp01(count as f32 * 0.35)
            };
            let hearsay_only = !me
                .memory
                .episodes
                .iter()
                .any(|e| g.stories.contains(&e.story) && e.source.firsthand());
            let sit = Situation {
                day: self.day,
                era: self.era,
                rules: &self.rules,
                seed: self.seed,
                offender_name: &offender_name,
                victim_name: victim_name.as_deref(),
                offender_status,
                offender_is_authority: judge.as_ref() == Some(&g.against)
                    || self.realm.holder(OfficeKind::Ruler) == Some(&g.against),
                offender_is_child: offender.is_some_and(|o| o.age(self.date) < adult),
                offender_alive: offender.is_some_and(|o| o.alive()),
                justice_trust,
                has_authority: judge.is_some(),
                provoked,
                hearsay_only,
                self_is_adult: me.age(self.date) >= adult,
            };
            let rules = self.rules.clone();
            let _ = rules;
            let person = &mut self.people[i];
            let Some(intent) = deliberate(person, gi, &sit) else {
                continue;
            };
            match intent.response {
                Response::Forgive | Response::LetGo => {
                    report.events.push(Event::Resolved {
                        who: intent.who.clone(),
                        against: intent.against.clone(),
                        response: intent.response,
                    });
                }
                Response::Shun => {
                    if let Some(b) = self.people[i].bonds.get_mut(&intent.against) {
                        b.affection = b.affection.min(-0.3);
                    }
                }
                Response::Justice => {
                    if let Some(j) = judge {
                        report.events.push(Event::Petition {
                            who: intent.who.clone(),
                            against: intent.against.clone(),
                            judge: j.clone(),
                        });
                        if !self.is_player(&j) {
                            self.judge(&j, &intent.who, &intent.against, report);
                        }
                    }
                }
                Response::Conspire => {
                    let kind = if self.realm.holder(OfficeKind::Ruler) == Some(&intent.against) {
                        SchemeKind::Overthrow
                    } else {
                        SchemeKind::Discredit
                    };
                    self.found_scheme(kind, &intent.who, &intent.against, report);
                }
                Response::Duel | Response::Ambush | Response::Sabotage => {
                    report.events.push(Event::Intent {
                        index: self.pending.len(),
                        intent: intent.clone(),
                    });
                    self.pending.push(intent);
                }
                Response::Confront | Response::Gossip | Response::Flee => {}
            }
        }
    }

    /// An official hears a complaint and rules on it.
    fn judge(
        &mut self,
        judge: &CharacterId,
        petitioner: &CharacterId,
        accused: &CharacterId,
        report: &mut DayReport,
    ) {
        let Some(ji) = self.idx(judge) else { return };
        let witnesses = self
            .living()
            .filter(|p| {
                p.memory
                    .episodes
                    .iter()
                    .any(|e| &e.actor == accused && e.source.firsthand() && e.deed.is_harm())
            })
            .count();
        let j = &self.people[ji];
        let fondness = j.bonds.get(accused).map_or(0.0, |b| b.regard())
            - j.bonds.get(petitioner).map_or(0.0, |b| b.regard());
        let status_gap = self.get(accused).map_or(0.0, |p| p.rank.status())
            - self.get(petitioner).map_or(0.0, |p| p.rank.status());
        // Honest judges weigh evidence; others weigh friendship and rank.
        let bias = (1.0 - j.traits.honesty) * (fondness * 0.5 + status_gap * 0.5);
        let evidence = clamp01(witnesses as f32 * 0.3);
        let guilty = evidence - bias > 0.25;
        report.events.push(Event::Verdict {
            judge: judge.clone(),
            petitioner: petitioner.clone(),
            accused: accused.clone(),
            guilty,
        });
        if let Some(p) = self.get_mut(petitioner) {
            if let Some(g) = p
                .grievances
                .iter_mut()
                .find(|g| &g.against == accused && g.open())
            {
                g.acted = true;
                if guilty {
                    g.stage = Stage::Resolved;
                } else {
                    g.intensity = clamp01(g.intensity + 0.2);
                    g.stage = Stage::Brooding;
                    g.response = None;
                }
            }
            let b = p.bond(judge);
            push(&mut b.respect, if guilty { 0.3 } else { -0.3 }, -1.0, 1.0);
        }
        if guilty {
            let fine = 15;
            if let (Some(a), Some(pt)) = (self.idx(accused), self.idx(petitioner)) {
                let (ah, ph) = (
                    self.people[a].household as usize,
                    self.people[pt].household as usize,
                );
                let paid = self.households[ah].wallet.clamp(0, fine);
                self.households[ah].wallet -= paid;
                self.households[ph].wallet += paid;
            }
            self.deed(
                judge,
                Deed::FairJudgment,
                Some(petitioner),
                Witnesses::Nobody,
                "",
            );
        }
    }

    fn found_scheme(
        &mut self,
        kind: SchemeKind,
        leader: &CharacterId,
        target: &CharacterId,
        report: &mut DayReport,
    ) {
        if self
            .schemes
            .iter()
            .any(|s| s.active() && &s.leader == leader && &s.target == target)
        {
            return;
        }
        let id = self.schemes.len() as u32;
        self.schemes.push(Scheme {
            id,
            kind,
            leader: leader.clone(),
            target: target.clone(),
            members: Vec::new(),
            progress: 0.0,
            started: self.day,
            exposed: false,
            finished: false,
        });
        report.events.push(Event::SchemeFormed {
            id,
            leader: leader.clone(),
            target: target.clone(),
        });
    }

    /// Scheme members sound out the people they meet. Those who resent the
    /// target may join; those loyal to the target may betray the plot.
    fn recruit(&mut self, a: usize, b: usize, report: &mut DayReport) {
        if !self.schemes.iter().any(|s| s.active()) {
            return;
        }
        let aid = self.people[a].id.clone();
        let bid = self.people[b].id.clone();
        let Some(si) = self
            .schemes
            .iter()
            .position(|s| s.active() && s.involves(&aid) && !s.involves(&bid) && s.target != bid)
        else {
            return;
        };
        let target = self.schemes[si].target.clone();
        let pb = &self.people[b];
        if pb.age(self.date) < self.rules.adult_age {
            return;
        }
        let to_target = pb.bonds.get(&target).map_or(0.0, |x| x.regard());
        let to_recruiter = pb.bonds.get(&aid).map_or(0.0, |x| x.regard());
        let grudge = pb
            .grievances
            .iter()
            .filter(|g| g.against == target && g.open())
            .map(|g| g.intensity)
            .fold(0.0, f32::max);
        let appeal = grudge * 0.6 + to_recruiter * 0.3 - to_target * 0.5 + pb.values.power * 0.2
            - pb.conscience() * 0.2;
        // Members only approach people they trust not to talk.
        if to_recruiter < 0.15 {
            return;
        }
        if appeal > 0.25 {
            self.schemes[si].members.push(bid.clone());
            report.events.push(Event::SchemeJoined {
                id: si as u32,
                who: bid,
            });
        } else if to_target > 0.35 && pb.traits.honesty > 0.5 {
            self.expose(si, &bid, report);
        }
    }

    fn expose(&mut self, si: usize, by: &CharacterId, report: &mut DayReport) {
        let scheme = self.schemes[si].clone();
        self.schemes[si].exposed = true;
        report.events.push(Event::SchemeExposed {
            id: scheme.id,
            by: by.clone(),
        });
        let mut plotters = scheme.members.clone();
        plotters.push(scheme.leader.clone());
        for plotter in plotters {
            let story = self.next_story + 1;
            self.next_story = story;
            let ep = Episode {
                story,
                day: self.day,
                deed: Deed::Betrayal,
                actor: plotter.clone(),
                target: Some(scheme.target.clone()),
                source: Source::Told(by.clone()),
                certainty: 0.85,
                salience: 0.9,
                feeling: 0.0,
                permanent: true,
                note: scheme.kind.name().en.to_owned(),
            };
            let target = scheme.target.clone();
            self.inform(&target, ep);
        }
    }

    fn intrigue(&mut self, report: &mut DayReport) {
        for si in 0..self.schemes.len() {
            if !self.schemes[si].active() {
                continue;
            }
            let members: Vec<CharacterId> = std::iter::once(self.schemes[si].leader.clone())
                .chain(self.schemes[si].members.iter().cloned())
                .collect();
            let mut strength = 0.0;
            let mut leak = None;
            for (k, m) in members.iter().enumerate() {
                let Some(p) = self.get(m) else { continue };
                if !p.alive() {
                    continue;
                }
                strength += 0.004 + p.skill * 0.004 + p.rank.status() * 0.004;
                let loose = p.traits.extraversion * (1.0 - p.traits.conscientiousness);
                if roll(self.seed, &[0xE5, self.day as u64, si as u64, k as u64])
                    < self.rules.scheme_leak * loose
                {
                    leak = Some(m.clone());
                }
            }
            self.schemes[si].progress += strength;
            if let Some(m) = leak {
                self.expose(si, &m, report);
                continue;
            }
            if self.schemes[si].progress >= 1.0 {
                self.schemes[si].finished = true;
                let s = self.schemes[si].clone();
                report.events.push(Event::SchemeSucceeded { id: s.id });
                match s.kind {
                    SchemeKind::Overthrow => {
                        for office in &mut self.realm.offices {
                            if office.kind == OfficeKind::Ruler {
                                office.holder = Some(s.leader.clone());
                                office.since = self.day;
                            }
                        }
                        self.realm.legitimacy *= 0.5;
                        report.events.push(Event::OfficeChanged {
                            office: OfficeKind::Ruler,
                            holder: Some(s.leader.clone()),
                        });
                    }
                    SchemeKind::Discredit => {
                        let ids: Vec<CharacterId> = self.living().map(|p| p.id.clone()).collect();
                        let story = self.plant_story(&s.leader, &s.target);
                        for id in ids.into_iter().take(20) {
                            let ep = Episode {
                                story,
                                day: self.day,
                                deed: Deed::Slander,
                                actor: s.target.clone(),
                                target: None,
                                source: Source::Rumour,
                                certainty: 0.5,
                                salience: 0.5,
                                feeling: 0.0,
                                permanent: false,
                                note: String::new(),
                            };
                            self.inform(&id, ep);
                        }
                    }
                    SchemeKind::Ruin => {
                        if let Some(t) = self.idx(&s.target) {
                            let h = self.people[t].household as usize;
                            self.households[h].wallet /= 2;
                        }
                    }
                    SchemeKind::Revenge => {
                        let intent = crate::conscience::Intent {
                            who: s.leader.clone(),
                            against: s.target.clone(),
                            response: Response::Ambush,
                            day: self.day,
                        };
                        report.events.push(Event::Intent {
                            index: self.pending.len(),
                            intent: intent.clone(),
                        });
                        self.pending.push(intent);
                    }
                }
            }
        }
    }

    fn plant_story(&mut self, origin: &CharacterId, about: &CharacterId) -> u64 {
        self.next_story += 1;
        let story = self.next_story;
        self.rumours.push(crate::politics::Rumour {
            story,
            about: about.clone(),
            victim: None,
            deed: Deed::Slander,
            truth: false,
            origin: origin.clone(),
            day: self.day,
            reach: 0,
        });
        story
    }

    fn romance(&mut self, report: &mut DayReport) {
        let rules = self.rules.clone();
        let mut weddings = Vec::new();
        for i in 0..self.people.len() {
            let p = &self.people[i];
            if !p.alive() || p.is_player || p.spouse.is_some() {
                continue;
            }
            for (other, bond) in &p.bonds {
                if bond.romance != Romance::Courting
                    || bond.affection < rules.proposal_affection
                    || bond.contact_days < 12
                {
                    continue;
                }
                let Some(j) = self.idx(other) else { continue };
                let q = &self.people[j];
                let Some(back) = q.bonds.get(&p.id) else {
                    continue;
                };
                if q.spouse.is_some() || back.affection < rules.proposal_affection * 0.9 || j < i {
                    continue;
                }
                // Families have their say where custom gives them one.
                let c = p.customs();
                let approval = p
                    .parents
                    .iter()
                    .chain(q.parents.iter())
                    .filter_map(|par| self.get(par))
                    .filter(|par| par.alive());
                let (sum, n) = approval.fold((0.0, 0), |(s, n), par| {
                    let child = if p.parents.contains(&par.id) {
                        &q.id
                    } else {
                        &p.id
                    };
                    (
                        s + par.bonds.get(child).map_or(0.0, |b| b.regard()) + 0.2,
                        n + 1,
                    )
                });
                let family = if n == 0 { 0.5 } else { sum / n as f32 };
                let custom_ok = p.sex != q.sex
                    || rules.same_sex_couples
                        && self.era >= crate::era::Era::Modern
                        && c.conservatism < 0.6;
                if custom_ok
                    && family * c.arranged_marriage + (1.0 - c.arranged_marriage) * 0.6 > 0.25
                {
                    weddings.push((i, j));
                    break;
                }
            }
        }
        for (a, b) in weddings {
            if self.people[a].spouse.is_some() || self.people[b].spouse.is_some() {
                continue;
            }
            let c = self.people[a].customs();
            let (stay, moving) = match c.residence {
                crate::culture::Residence::WifesKin if self.people[b].sex == Sex::Female => (b, a),
                crate::culture::Residence::HusbandsKin if self.people[b].sex == Sex::Male => (b, a),
                _ => (a, b),
            };
            let home = if c.residence == crate::culture::Residence::NewHome {
                let name = self.people[stay].name.clone();
                let id = self.households.len() as u32;
                self.households.push(crate::work::Household {
                    id,
                    name,
                    wallet: 20,
                    food: 4.0,
                    comfort: 0.4,
                });
                id
            } else {
                self.people[stay].household
            };
            self.people[stay].household = home;
            self.people[moving].household = home;
            self.wed(stay, moving);
            for x in [a, b] {
                self.people[x].affect.feel(Emotion::Joy, 0.8);
            }
            report.events.push(Event::Married {
                a: self.people[a].id.clone(),
                b: self.people[b].id.clone(),
            });
        }
    }

    fn births(&mut self, report: &mut DayReport) {
        let rules = self.rules.clone();
        let daily = 1.0 - (1.0 - rules.yearly_birth_chance).powf(1.0 / 365.0);
        let mut births = Vec::new();
        for (i, p) in self.people.iter().enumerate() {
            if !p.alive() || p.sex != Sex::Female || p.is_player {
                continue;
            }
            let Some(spouse) = &p.spouse else { continue };
            let Some(j) = self.idx(spouse) else { continue };
            let q = &self.people[j];
            if q.sex != Sex::Male || !q.alive() {
                continue;
            }
            let age = p.age(self.date);
            if age < rules.fertile_from || age > rules.fertile_until {
                continue;
            }
            let desire = (p.wants_children + q.wants_children) / 2.0;
            let fed = p.needs.get(Need::Hunger);
            let crowd = 1.0 / (1.0 + p.children.len() as f32 * 0.35);
            if roll(self.seed, &[0xE6, hash_str(&p.id.0), self.day as u64])
                < daily * desire * 2.0 * fed * crowd
            {
                births.push((i, j));
            }
        }
        for (mother, father) in births {
            let c = self.people[mother].customs();
            let house = match c.inheritance {
                crate::culture::Inheritance::MothersLine => self.people[mother].house,
                _ => self.people[father].house,
            };
            let sex = if roll(self.seed, &[0xE7, self.day as u64, mother as u64]) < 0.5 {
                Sex::Female
            } else {
                Sex::Male
            };
            let household = self.people[mother].household;
            // A child of somebody without a people grows up with the other one's.
            let raised = if self.people[mother].rootless {
                father
            } else {
                mother
            };
            let faith_key = self.people[raised].faith;
            let year = self.date.year;
            let culture_key = self.people[raised].culture;
            let child = self.spawn(
                culture_key,
                house,
                household,
                sex,
                year,
                faith_key,
                vec![mother, father],
                None,
            );
            for parent in [mother, father] {
                self.people[parent].affect.feel(Emotion::Joy, 0.9);
                self.people[parent].affect.feel(Emotion::Love, 0.5);
            }
            report.events.push(Event::Born {
                child: self.people[child].id.clone(),
                mother: self.people[mother].id.clone(),
                father: self.people[father].id.clone(),
            });
        }
    }

    fn mortality(&mut self, report: &mut DayReport) {
        let harsh = match self.era {
            crate::era::Era::Paleolithic | crate::era::Era::Neolithic => 1.6,
            crate::era::Era::Industrial => 1.0,
            crate::era::Era::Modern => 0.6,
            _ => 1.2,
        };
        let mut dead = Vec::new();
        for p in self.people.iter().filter(|p| p.alive() && !self.played(p)) {
            let age = p.age(self.date) as f32;
            let hunger = 1.0 - p.needs.get(Need::Hunger);
            let yearly =
                (0.004 + ((age - 45.0).max(0.0) * 0.0035).powf(1.4) + hunger * hunger * 0.2)
                    * harsh;
            let daily = 1.0 - (1.0 - yearly.min(0.95)).powf(1.0 / 365.0);
            if roll(self.seed, &[0xE8, hash_str(&p.id.0), self.day as u64]) < daily {
                dead.push(p.id.clone());
            }
        }
        for who in dead {
            let events = self.die(&who, None);
            report.events.extend(events);
        }
    }

    /// Monthly: the community weighs its rulers. Discontent breeds plots.
    fn govern(&mut self, report: &mut DayReport) {
        let Some(ruler) = self.realm.holder(OfficeKind::Ruler).cloned() else {
            report.events.extend(self.succeed());
            return;
        };
        let laws = self.realm.laws;
        let mut total = 0.0;
        let mut n = 0;
        let mut plotter: Option<(f32, CharacterId)> = None;
        for p in self
            .people
            .iter()
            .filter(|p| p.alive() && !p.is_player && p.id != ruler)
        {
            if p.age(self.date) < self.rules.adult_age {
                continue;
            }
            let faction = Faction::of(p.rank, p.job.as_deref().and_then(job).map(|j| j.trade));
            let regard = p.bonds.get(&ruler).map_or(0.0, |b| b.regard());
            let grudge = p
                .grievances
                .iter()
                .filter(|g| g.against == ruler && g.open())
                .map(|g| g.intensity)
                .fold(0.0, f32::max);
            let approval = clamp01(
                0.5 + regard * 0.4
                    + (faction.content_with(&laws) - 0.5) * 0.6
                    + (p.needs.get(Need::Hunger) - 0.7) * 0.5
                    - grudge * 0.5,
            );
            total += approval;
            n += 1;
            let ambition = p.values.power * 0.5 + p.rank.status() * 0.3 + (1.0 - approval) * 0.5
                - p.conscience() * 0.3;
            if approval < self.rules.unrest_approval
                && ambition > 0.55
                && plotter.as_ref().is_none_or(|(a, _)| ambition > *a)
            {
                plotter = Some((ambition, p.id.clone()));
            }
        }
        let mean = if n == 0 { 0.5 } else { total / n as f32 };
        self.realm.unrest = clamp01(
            self.realm.unrest * 0.8 + (self.rules.unrest_approval + 0.15 - mean).max(0.0) * 0.8,
        );
        self.realm.legitimacy = clamp01(self.realm.legitimacy * 0.9 + mean * 0.1);
        if self.realm.unrest > 0.4 {
            report.events.push(Event::Unrest {
                level: self.realm.unrest,
            });
        }
        if let Some((_, leader)) = plotter {
            if !self.is_player(&ruler) || self.realm.unrest > 0.25 {
                self.found_scheme(SchemeKind::Overthrow, &leader, &ruler, report);
            }
        }
    }
}

fn apply_activity(p: &mut crate::person::Person, activity: Activity) {
    let n = &mut p.needs;
    match activity {
        Activity::Work => {
            n.add(Need::Purpose, 0.12);
            n.add(Need::Esteem, 0.03);
            n.add(Need::Rest, -0.08);
        }
        Activity::Worship => {
            n.add(Need::Faith, 0.45);
            n.add(Need::Purpose, 0.04);
            p.affect.calm(Emotion::Anger, 0.85);
        }
        Activity::Socialize => n.add(Need::Belonging, 0.2),
        Activity::Court => {
            n.add(Need::Intimacy, 0.25);
            n.add(Need::Belonging, 0.1);
        }
        Activity::Family => {
            n.add(Need::Belonging, 0.2);
            n.add(Need::Intimacy, 0.05);
        }
        Activity::Leisure | Activity::Play => n.add(Need::Rest, 0.2),
        Activity::Study => n.add(Need::Purpose, 0.1),
        Activity::Mourn => p.affect.calm(Emotion::Grief, 0.95),
        Activity::Beg => n.add(Need::Esteem, -0.15),
        Activity::Shelter => {
            n.add(Need::Safety, 0.15);
            n.add(Need::Rest, 0.05);
        }
        Activity::Prepare => {
            n.add(Need::Safety, 0.1);
            n.add(Need::Purpose, 0.05);
            n.add(Need::Rest, -0.05);
        }
        Activity::Flee => {
            n.add(Need::Safety, 0.25);
            n.add(Need::Comfort, -0.2);
            n.add(Need::Rest, -0.1);
        }
        Activity::Rescue => {
            n.add(Need::Purpose, 0.15);
            n.add(Need::Esteem, 0.05);
            n.add(Need::Rest, -0.15);
        }
        Activity::Repair => {
            n.add(Need::Purpose, 0.1);
            n.add(Need::Rest, -0.1);
        }
        Activity::FetchWater => {
            n.add(Need::Purpose, 0.05);
            n.add(Need::Rest, -0.15);
        }
        Activity::Watch => n.add(Need::Rest, 0.05),
        Activity::Ail => n.add(Need::Rest, 0.12),
        _ => {}
    }
}

/// Forget the least meaningful acquaintances, never kin or the player.
fn prune_bonds(p: &mut crate::person::Person, budget: usize) {
    let excess = p.bonds.len().saturating_sub(budget);
    let mut scored: Vec<(f32, &CharacterId)> = p
        .bonds
        .iter()
        .filter(|(id, b)| b.kin.is_none() && id.0 != "player" && b.romance == Romance::None)
        .map(|(id, b)| (b.familiarity + b.affection.abs() + b.resentment, id))
        .collect();
    let excess = excess.min(scored.len());
    if excess == 0 {
        return;
    }
    // Only the weakest `excess` matter; their order among themselves does not.
    scored.select_nth_unstable_by(excess - 1, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(b.1)));
    let gone: Vec<CharacterId> = scored[..excess]
        .iter()
        .map(|(_, id)| (*id).clone())
        .collect();
    for id in gone {
        p.bonds.remove(&id);
    }
}
