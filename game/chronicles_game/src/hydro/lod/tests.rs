use super::*;

fn river() -> GroundPoint {
    let p = super::super::world::example();
    GroundPoint {
        x: p.x * 10,
        z: p.y * 10,
    }
}

#[test]
fn active_litres_balance_after_rain_drought_travel_and_serialisation() {
    let mut c = direct::Control::default();
    let p = river();
    for tick in 1..=72 {
        c.water.clock = tick;
        c.water.mode = if tick < 45 {
            Pattern::Monsoon
        } else {
            Pattern::Drought
        };
        c.water.history.step(c.water.mode, false);
        let at = planet::destination(p, GroundPoint { x: 1, z: 0 }, (tick as i64 / 12) * 160);
        c.advance_water_lod(at);
        let l = &c.water.lod;
        assert!(l.valid(tick), "tick {tick}");
        assert_eq!(l.pages.len(), COUNT);
        let g = IVec2::new(at.x.div_euclid(10), at.z.div_euclid(10));
        let (litres, soil, period) = l.here(g).unwrap();
        assert_eq!(period, 1);
        let shown = c.surface(g);
        assert_eq!(litres, (shown.site.water * 1000.).round() as u32);
        assert_eq!(soil, (shown.soil * 40.).round() as u8);
    }
    assert!(c.water.lod.rain > 0 && c.water.lod.loss > 0);
    assert!(!c.water.lod.reserves.is_empty());
    let mut loaded: super::super::Water =
        serde_json::from_slice(&serde_json::to_vec(&c.water).unwrap()).unwrap();
    assert!(loaded.valid());
    assert_eq!(loaded.lod, c.water.lod);
    let mut scratch = Scratch::default();
    for (l, s) in [
        (&mut loaded.lod, &mut scratch),
        (&mut c.water.lod, &mut c.motion.lod),
    ] {
        l.step(s, Some(tile(p)), Epoch::default(), 73, Pattern::Drought);
    }
    assert_eq!(loaded.lod, c.water.lod);
    loaded.lod.pages[0].cells[8].0 += 1;
    assert!(!loaded.valid());
}

#[test]
fn crossing_a_rate_boundary_transfers_once_on_shared_tick() {
    let base = tile(river());
    let mut cache = Scratch::default();
    let mut l = Ledger::default();
    cache.prepare(base, Epoch::default());
    l.move_to(Some(base), &cache, 0);
    for g in &mut cache.ground {
        g.cells.fill(Bed::default());
    }
    for p in &mut l.pages {
        p.cells.fill(Column::default());
    }
    let k = R as usize * W + R as usize + 2;
    let i = 8 * S + S - 1;
    assert_eq!(interval(k), 1);
    assert_eq!(interval(k + 1), 4);
    assert_eq!(interval(k + 2), 12);
    l.pages[k].cells[i].0 = 800;
    l.regional = 800;
    for tick in 1..=4 {
        l.route(&mut cache, tick);
        assert_eq!(l.total(), 800);
        assert_eq!(l.pages[k + 1].cells[8 * S].0 > 0, tick == 4);
    }
    assert!(l.valid(4));
}

#[test]
fn one_litre_survives_demotion_and_rapid_return() {
    let center = tile(river());
    let mut l = Ledger::default();
    let mut cache = Scratch::default();
    cache.prepare(center, Epoch::default());
    l.move_to(Some(center), &cache, 0);
    let k = COUNT / 2;
    l.pages[k].cells[3].0 += 1;
    l.regional += 1;
    let target = l.pages[k].totals();
    let net = l.total();
    l.move_to(None, &cache, 0);
    assert_eq!(l.reserves[&address(center)].1, target);
    assert!(l.valid(0));
    l.move_to(Some(center), &cache, 1);
    assert_eq!(l.pages[k].totals(), target);
    assert_eq!(l.total(), net);
    assert!(l.valid(1));
    l.move_to(None, &cache, 1);
    l.expire(RECOVERY + 60);
    assert!(l.valid(RECOVERY + 60) && l.reserves.is_empty());
}

#[test]
fn dateline_and_poles_do_not_duplicate_cells_or_original_basin() {
    let mut c = direct::Control::default();
    for (k, p) in [
        GroundPoint {
            x: planet::EAST - 1,
            z: 0,
        },
        GroundPoint {
            x: -planet::EAST,
            z: 0,
        },
        GroundPoint {
            x: 0,
            z: planet::POLE,
        },
        GroundPoint {
            x: 0,
            z: -planet::POLE,
        },
        GroundPoint { x: 1270, z: 0 },
        GroundPoint { x: 0, z: 0 },
    ]
    .into_iter()
    .enumerate()
    {
        c.water.clock = k as u64 + 1;
        c.advance_water_lod(p);
        assert!(c.water.lod.valid(c.water.clock));
        if k == 0 {
            let a = IVec2::new(-planet::WIDTH / 2, 0);
            assert!(c.water.lod.get(a).is_some());
            assert_eq!(
                c.water.lod.get(a),
                c.water.lod.get(a + IVec2::X * planet::WIDTH)
            );
        }
        if k == 4 {
            assert_eq!(c.water.lod.get(IVec2::new(126, 0)), Some(Column::default()));
        }
    }
    assert!(c.water.lod.pages.is_empty());
}

#[test]
fn old_water_without_ledger_upgrades_and_fast_travel_stays_sparse() {
    let mut c = direct::Control::default();
    let mut v = serde_json::to_value(&c.water).unwrap();
    v.as_object_mut().unwrap().remove("lod");
    c.water = serde_json::from_value(v).unwrap();
    assert!(c.water.valid());
    c.fast = 6;
    c.direction = GroundPoint { x: 1, z: 0 };
    for step in 0..500 {
        c.water.clock += 1;
        c.advance_water_lod(planet::destination(river(), c.direction, step * 1000000));
    }
    assert!(c.water.lod.pages.is_empty() && c.water.lod.reserves.is_empty());
    c.direction.x = 0;
    c.advance_water_lod(river());
    assert_eq!(c.water.lod.pages.len(), COUNT);
}
