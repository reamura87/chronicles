use super::*;
use crate::build::chores::Chores;
use chronicles_mind::era::Era;
use chronicles_mind::hire::Calling;

struct Place {
    r: roster::Roster,
    eng: SimulationEngine,
    c: direct::Control,
    v: Village,
    f: folk::Folk,
    chores: Chores,
    bazaar: Bazaar,
}

fn place(era: Era) -> Place {
    let options = roster::WorldOptions {
        seed: profile::SEED,
        era,
        culture: None,
        resident_count: 24,
        player_name: None,
        player_male: None,
        city: true,
    };
    let (r, eng, c, v, f) = roster::build_procedural_world_with_options(options);
    let (chores, bazaar) = default();
    Place {
        r,
        eng,
        c,
        v,
        f,
        chores,
        bazaar,
    }
}

impl Place {
    /// Tenths of a second, as the game does them.
    fn goes(&mut self, ticks: u32) {
        for _ in 0..ticks {
            let _ = needs::advance(&mut self.eng, Some(&self.c.area));
            self.f
                .tick_with_village(&mut self.eng, &self.c, 0, Some(&self.v));
            life::tick_lives(&mut self.eng, &self.r, &self.f, &self.c, Some(&self.v), 0);
            needs::plan(&mut self.eng, 0, true, &self.f.kept());
            self.eng.drain_events();
            for _ in 0..3 {
                let town = self.v.town.as_deref();
                let area = &self.c.area;
                self.chores
                    .step(&mut self.eng, &mut self.f, &self.r, town, area, 0, 1. / 30.);
            }
            self.bazaar
                .step(&mut self.eng, &mut self.f, &mut self.chores, 0);
        }
    }

    /// Lets time pass until `hour` with nobody doing anything about it.
    fn skips_to(&mut self, hour: i32) {
        while life::hour(&self.eng) != hour {
            let _ = needs::advance(&mut self.eng, Some(&self.c.area));
            self.eng.drain_events();
        }
    }

    fn at(&self, i: usize) -> GroundPoint {
        let state = self.eng.world().spatial_state(&direct::actor(i));
        state.unwrap().position()
    }

    fn keepers(&self) -> usize {
        let all = 0..self.chores.stalls();
        all.filter(|&k| self.chores.keeper(k).is_some()).count()
    }

    /// The player walks up to where they are wanted and presses the key.
    fn works(&mut self, calling: Calling) {
        let me = self.f.mind(0).clone();
        let boss = self.f.mind(1).clone();
        self.f.society.hire(&boss, &me, calling).unwrap();
        for _ in 0..1200 {
            let open = self.f.society.board.open.as_ref().unwrap();
            if open.finished() {
                break;
            }
            let at = self.at(0);
            if let Some(p) = self.chores.prompt(0, at, &self.c) {
                if p.near {
                    assert!(self.chores.handy(0, at), "{calling:?}");
                    self.chores.press = true;
                } else if !self.chores.handy(0, at) {
                    let id = direct::actor(0);
                    let _ = self.eng.relocate_debug(&id, p.to, &self.c.area);
                }
            }
            self.goes(1);
        }
        let open = self.f.society.board.open.as_ref().unwrap();
        assert!(
            open.finished(),
            "{calling:?}: {open:?} alive {} {:?} {:?} {}",
            identity::alive(&self.eng, &direct::actor(0)),
            self.at(0),
            self.chores.prompt(0, self.at(0), &self.c).map(|p| (p.to, p.near, p.bears)),
            self.chores.trace(0)
        );
        self.f.society.pay_out(&boss).unwrap();
    }
}

fn a_day(era: Era) {
    let mut p = place(era);
    p.skips_to(10);
    p.goes(900);
    println!(
        "{era:?}: {} keepers, {} trades",
        p.keepers(),
        p.bazaar.trades
    );
    assert!(p.keepers() >= 3, "{era:?}: {}", p.keepers());
    assert!(p.bazaar.trades >= 2, "{era:?}: {}", p.bazaar.trades);
    p.works(Calling::Porter);
    p.works(Calling::Smith);
    // The player buys something, and sells it again.
    let stall = (0..p.chores.stalls()).find(|&k| p.chores.keeper(k).is_some());
    let stall = stall.unwrap();
    let keeper = p.chores.keeper(stall).unwrap();
    let to = p.at(keeper);
    p.eng
        .relocate_debug(&direct::actor(0), to, &p.c.area)
        .unwrap();
    let purse = |p: &Place| p.eng.world().resources.balance(&direct::actor(0));
    let had = purse(&p);
    let id = direct::actor(keeper);
    let ware = RAW.into_iter().find(|w| p.eng.world().wares(&id, *w) > 0);
    let ware = ware.unwrap();
    assert!(deal(&mut p.eng, 0, keeper, ware, ware.price()));
    assert!(purse(&p) < had);
    assert!(deal(&mut p.eng, keeper, 0, ware, ware.price()));
    assert_eq!(purse(&p), had);
    // Night: nobody trades, and everybody is home.
    p.skips_to(18);
    p.goes(60);
    assert_eq!(p.keepers(), 0, "{era:?}");
    p.skips_to(19);
    p.goes(1100);
    let out: Vec<_> = (1..p.r.entries.len())
        .filter(|&i| {
            let home = p.r.entries[i].home;
            p.at(i).distance_squared(home) > 60 * 60
        })
        .map(|i| (i, p.at(i), p.r.entries[i].home))
        .collect();
    assert!(out.is_empty(), "{era:?}: not home: {out:?}");
}

#[test]
fn a_market_day_in_the_stone_age() {
    a_day(Era::Paleolithic);
}

#[test]
fn a_market_day_in_a_classical_town() {
    a_day(Era::Classical);
}

#[test]
fn a_market_day_in_a_medieval_town() {
    a_day(Era::Medieval);
}

/// What was taken from a bandit is sold at a stall, one piece after another,
/// and the best of it comes first.
#[test]
fn loot_is_sold_at_a_stall_for_what_it_is_worth() {
    let mut p = place(Era::Medieval);
    let id = direct::actor(0);
    let bandit = direct::actor(3);
    let origin = profile::Origin { lineage: 0, region: 0 };
    let mut look = profile::Profile::from_origin(profile::SEED, &bandit, origin);
    look.era = Era::Medieval;
    look.born_dressed();
    p.f.gear.outfits(&bandit, look);
    let slots: Vec<_> = p.f.gear.rack(&bandit).unwrap().worn.keys().copied().collect();
    for slot in slots {
        p.f.gear.takes(&bandit, slot, &id);
    }
    let count = p.f.gear.bag(&id).len();
    assert!(count >= 2);
    p.bazaar.list(&p.eng, (&p.chores, &p.f), 0, 0);
    let mut last = u64::MAX;
    for left in (0..count).rev() {
        let offer = p.bazaar.offers[BUYS];
        let Good::Piece(k) = offer.good else {
            panic!("{offer:?}");
        };
        assert!(offer.price <= last && offer.price > 0);
        last = offer.price;
        let had = p.eng.world().resources.balance(&id).unwrap_or(0);
        assert_eq!(sell(&mut p.eng, &mut p.f, 0, k, offer.price + 1), "Harga berubah. Periksa tawaran terbaru.");
        assert_eq!(sell(&mut p.eng, &mut p.f, 0, k, offer.price), "");
        let has = p.eng.world().resources.balance(&id).unwrap();
        assert_eq!(has, had + offer.price);
        assert_eq!(p.f.gear.bag(&id).len(), left);
        p.bazaar.list(&p.eng, (&p.chores, &p.f), 0, 0);
    }
}
