//! Finds a place in the streets for everything that has none yet, one thing
//! in a picture.
use super::*;
use chronicles_build::town::Way;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Search {
    /// How many have been looked for.
    Next(usize),
    #[default]
    Fresh,
    Done,
}

#[derive(Clone, Copy)]
enum Thing {
    Horse(Coat),
    Cart(Carriage, [Coat; 2]),
}

/// All that there is to be had. Each age has its own.
fn wanted(era: Era) -> &'static [Thing] {
    use Coat::*;
    const TOWN: [Thing; 9] = [
        Thing::Cart(Carriage::Royal, [White, White]),
        Thing::Cart(Carriage::Covered, [Bay, Chestnut]),
        Thing::Cart(Carriage::Wagon, [Black, Bay]),
        Thing::Horse(Black),
        Thing::Horse(White),
        Thing::Horse(Bay),
        Thing::Horse(Chestnut),
        Thing::Horse(Dapple),
        Thing::Horse(Bay),
    ];
    // People have drawn and hunted them for long before they rode them.
    const WILD: [Thing; 5] = [
        Thing::Horse(Bay),
        Thing::Horse(Black),
        Thing::Horse(White),
        Thing::Horse(Chestnut),
        Thing::Horse(Dapple),
    ];
    if era >= Era::BronzeAge { &TOWN } else { &WILD }
}

pub(super) fn find(
    mut stable: ResMut<Stable>,
    control: Res<direct::Control>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    village: Option<Res<build::Village>>,
) {
    let s = &mut *stable;
    if s.search == Search::Done
        || terrain::solo()
        || !roster::is_procedural()
        || control.pending.is_some()
    {
        return;
    }
    // Only a town whose walls are known has streets to stand in.
    let Some(town) = village
        .as_deref()
        .filter(|v| !v.area_dirty)
        .and_then(|v| v.town.clone())
    else {
        return;
    };
    let Some(p) = session
        .0
        .world()
        .spatial_state(&direct::actor(player.index))
        .map(|s| s.position())
    else {
        return;
    };
    if p.x.abs().max(p.z.abs()) > terrain::LIMIT {
        return;
    }
    let k = match s.search {
        Search::Next(k) => k,
        _ => 0,
    };
    let era = roster::era();
    let Some(&thing) = wanted(era).get(k) else {
        s.search = Search::Done;
        return;
    };
    s.search = Search::Next(k + 1);
    let here = DVec2::new(f64::from(p.x), f64::from(p.z)) * 0.1;
    let seed = town.seed ^ (k as u64 + 1).wrapping_mul(0x9E37_79B9);
    let land = Land::around(&control, here, 90.);
    let open = |p: DVec2| {
        // Not up to the walls: somebody has to get by.
        land.open(p)
            && land
                .control
                .water
                .depth(p.x.floor() as i32, p.y.floor() as i32)
                < 0.02
    };
    let taken: Vec<(DVec2, f64)> = s
        .beasts
        .iter()
        .map(|b| (b.mover.at, 2.6))
        .chain(s.carts.iter().map(|c| (c.team.at, 5.)))
        .collect();
    let wild = era < Era::BronzeAge;
    let road = |p: DVec2, strict: bool| {
        let way = town.ways.get(&(p.x.floor() as i32, p.y.floor() as i32));
        match way {
            _ if !strict => true,
            Some(w) => !wild && (*w != Way::Yard || matches!(thing, Thing::Cart(..))),
            None => wild,
        }
    };
    let (from, to): (f64, f64) = match thing {
        _ if wild => (16., 84.),
        Thing::Horse(_) => (4.5, 70.),
        Thing::Cart(..) => (8., 84.),
    };
    // In the streets if there is room, or else on the nearest open ground.
    for (strict, to) in [(true, to.min(50.)), (false, 88.)] {
        let mut far: f64 = from;
        while far < to {
            let n = (far * 2.4) as i32;
            let turn = f64::from(unit(seed, far as u64)) * std::f64::consts::TAU;
            for i in 0..n {
                let a = turn + f64::from(i) / f64::from(n) * std::f64::consts::TAU;
                let at = here + DVec2::new(a.sin(), a.cos()) * far;
                if !road(at, strict) || taken.iter().any(|(p, r)| p.distance(at) < *r) || !open(at)
                {
                    continue;
                }
                for j in 0..8 {
                    let yaw = TAU * (j as f32 / 8. + unit(seed, 3) * 0.02);
                    match thing {
                        Thing::Horse(coat) => {
                            let m = Mover {
                                at,
                                yaw,
                                ..default()
                            };
                            let room = [0.9, -0.9].iter().all(|x| open(beside(at, yaw, *x, 0.)));
                            if room && m.fits(&open) {
                                let gear = (!wild).then_some(Gear::Saddle);
                                s.beasts.push(Beast::new(seed, coat, gear, at, yaw));
                                s.moved = true;
                                return;
                            }
                        }
                        Thing::Cart(kind, coats) => {
                            let axles = kind.axles();
                            let fits = |x: f32, y: f32| {
                                let t = Team::standing(beside(at, yaw, x, y), yaw);
                                t.fits(&axles, &open) && t.body(&axles).all(|p| road(p, strict))
                            };
                            // Room to set off, and for others to get past.
                            if !fits(0., 0.) || !fits(0., 2.5) || !(fits(0.8, 0.) || fits(-0.8, 0.))
                            {
                                continue;
                            }
                            let clear = taken.iter().all(|(p, r)| {
                                [-1.5, 1., 3.]
                                    .iter()
                                    .all(|y| beside(at, yaw, 0., *y).distance(*p) > *r)
                            });
                            if !clear {
                                continue;
                            }
                            let gear = if kind == Carriage::Royal {
                                Gear::State
                            } else {
                                Gear::Harness
                            };
                            let first = s.beasts.len();
                            let cart = Cart::new(kind, at, yaw, [first, first + 1]);
                            for (k, coat) in coats.into_iter().enumerate() {
                                let m = cart.team.horse(&axles, k);
                                let mut b = Beast::new(
                                    seed ^ (k as u64 + 7),
                                    coat,
                                    Some(gear),
                                    m.at,
                                    m.yaw,
                                );
                                b.cart = Some((s.carts.len(), k));
                                s.beasts.push(b);
                            }
                            s.carts.push(cart);
                            s.moved = true;
                            return;
                        }
                    }
                }
            }
            far += 1.5;
        }
    }
    info!("horses: no room for number {k}");
}
