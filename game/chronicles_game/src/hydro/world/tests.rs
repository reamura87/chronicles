use super::*;

#[test]
fn tributaries_drop_and_share_an_outlet_across_the_date_line() {
    for base in [example(), IVec2::new(planet::WIDTH / 2 - SPAN, 3500000)] {
        let grid = nodes(base);
        let next = nodes(IVec2::new(planet::wrap(base.x + SPAN), base.y));
        let mid = N / 2;
        for i in mid - 2..=mid + 2 {
            let n = grid[i];
            let b = grid[n.next];
            assert!(b.head < n.head || i == n.next);
            let other = next[i - 1];
            assert_eq!(n.head, other.head);
            assert_eq!(n.area, other.area);
            assert_eq!(planet::wrap(b.pos.x), planet::wrap(next[other.next].pos.x));
        }
    }
}

#[test]
fn distant_storm_overtops_banks_and_drought_leaves_incision() {
    let p = example();
    let mut water = hydro::Water::default();
    let initial = water.epoch().at(p.x, p.y);
    assert!(initial.discharge > 0. && initial.channel);
    for _ in 0..120 {
        water.clock += 1;
        water.history.step(Pattern::Monsoon, false);
    }
    let wet = water.epoch();
    let s = wet.at(p.x, p.y);
    assert!(s.wear > initial.wear && s.site.bed < initial.site.bed);
    assert!(s.site.water > initial.site.water && s.discharge > initial.discharge);
    assert!((-12..=12).any(|j| (-12..=12).any(|i| wet.at(p.x + i, p.y + j).flood)));
    let loaded: hydro::Water =
        serde_json::from_slice(&serde_json::to_vec(&water).unwrap()).unwrap();
    assert!(loaded.valid());
    assert_eq!(loaded.epoch().at(p.x, p.y).site.water, s.site.water);
    for _ in 0..100 {
        water.clock += 1;
        water.history.step(Pattern::Drought, false);
    }
    let dry = water.epoch().at(p.x, p.y);
    assert_eq!(dry.site.water, 0.);
    assert_eq!(dry.site.bed, s.site.bed);
    assert_eq!(dry.flow, Vec2::ZERO);
    assert!(dry.soil < s.soil);
}

#[test]
fn erosion_and_rain_survive_leaving_a_distant_region() {
    let mut c = direct::Control::default();
    let q = example();
    let p = GroundPoint {
        x: q.x * 10,
        z: q.y * 10,
    };
    c.window.update(p, c.water.epoch());
    let start = c.surface(q);
    c.window.update(GroundPoint { x: 0, z: 0 }, c.water.epoch());
    c.water.mode = Pattern::Monsoon;
    for _ in 0..40 {
        c.water.simulate(&mut c.earth, &mut c.motion, &c.removed);
    }
    c.window.update(p, c.water.epoch());
    let after = c.surface(q);
    assert!(after.wear > start.wear && after.site.water > start.site.water);
    assert!(c.water.valid());
}

#[test]
fn moving_window_recovers_the_same_world_after_eviction() {
    let p = example();
    let mut c = direct::Control::default();
    let sample = c.water.epoch().at(p.x, p.y);
    for dx in [0, 16, 32, 2000000, -4000000, 0] {
        let at = GroundPoint {
            x: (p.x + dx) * 10,
            z: p.y * 10,
        };
        c.window.update(at, c.water.epoch());
        assert_eq!(c.window.cells.len(), (SIDE * SIDE) as usize);
        let cached = c.surface(p);
        assert_eq!(cached.site.water, sample.site.water);
        assert_eq!(cached.site.bed, sample.site.bed);
        assert_eq!(cached.flow, sample.flow);
    }
}

#[test]
fn dry_manual_weather_and_clock_history_are_bounded() {
    assert!(
        !History {
            wet: 10,
            dry: 22,
            storage: 0
        }
        .valid(31)
    );
    assert!(
        !History {
            storage: 122,
            ..default()
        }
        .valid(100)
    );
    let p = example();
    let s = planet::site(p.x, p.y);
    assert_eq!(sky(p.x, p.y, s, 0, Pattern::Drought), Kind::Clear);
    assert!(matches!(
        sky(p.x, p.y, s, 0, Pattern::Monsoon),
        Kind::Rain | Kind::Storm
    ));
}
