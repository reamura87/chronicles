use super::*;

#[test]
fn riding_can_check_for_dialogue_and_update_control_in_one_system() {
    use bevy::ecs::system::{IntoSystem, System};
    IntoSystem::into_system(go).initialize(&mut World::new());
}

/// One horse and one carriage on an empty field.
fn field() -> (Stable, direct::Control) {
    let mut s = Stable::default();
    s.beasts.push(Beast::new(
        3,
        Coat::Black,
        Some(Gear::Saddle),
        DVec2::new(-4., 0.),
        0.4,
    ));
    for kind in Carriage::ALL {
        let (at, i, n) = (
            DVec2::new(6. + 5. * s.carts.len() as f64, 0.),
            s.carts.len(),
            s.beasts.len(),
        );
        s.carts.push(Cart::new(kind, at, 0.8, [n, n + 1]));
        for k in 0..2 {
            let m = s.carts[i].team.horse(&s.carts[i].axles, k);
            let mut b = Beast::new(9 + k as u64, Coat::White, Some(Gear::Harness), m.at, m.yaw);
            b.cart = Some((i, k));
            s.beasts.push(b);
        }
    }
    (s, direct::Control::default())
}

fn perches() -> Vec<Perch> {
    let carts = (0..3).flat_map(|i| [Perch::Box(i), Perch::Inside(i)]);
    std::iter::once(Perch::Saddle(0)).chain(carts).collect()
}

#[test]
fn a_rider_gets_up_and_down_without_a_leap() {
    let (mut s, control) = field();
    let land = Land::around(&control, DVec2::ZERO, 30.);
    let dt = 1. / 60.;
    carts(&mut s, &land, dt);
    beasts(&mut s, &land, (None, Vec3::ZERO, None), dt, None);
    let world = |r: &Rider, p: Vec3| r.root + Quat::from_rotation_y(r.facing) * p;
    let mut ways: Vec<(Perch, Going)> = Vec::new();
    for p in perches() {
        ways.push((p, mount::up(&s, p, Vec3::new(1., 0., 1.), 2.)));
        let mut off = mount::down(&s, p, &land).expect("an empty field");
        assert!(off.stand.is_some());
        off.t = 0.;
        ways.push((p, off));
        match p {
            Perch::Box(i) => ways.push((p, mount::across(&s.carts[i], p, Perch::Inside(i)))),
            Perch::Inside(i) => ways.push((p, mount::across(&s.carts[i], p, Perch::Box(i)))),
            Perch::Saddle(_) => {}
        }
    }
    for (p, going) in ways {
        let name = format!("{p:?} {:?} {:?}", going.from, going.to);
        let (long, to, from) = (going.long, going.to, going.from);
        s.going = Some(going);
        s.on = from;
        let n = (long / dt) as i32;
        let mut last: Option<[Vec3; 5]> = None;
        for i in 0..=n {
            s.going.as_mut().unwrap().t = i as f32 / n as f32;
            let r = mount::rider(&s, &control, 1., dt).unwrap();
            let q = r.seat;
            let f = q.fists.map(|f| f.unwrap_or_default());
            let all = [q.at, q.feet[0], q.feet[1], f[0], f[1]].map(|p| world(&r, p));
            assert!(all.iter().all(|p| p.is_finite()), "{name} {i}");
            if let Some(last) = last {
                for (k, (a, b)) in last.iter().zip(&all).enumerate().take(3) {
                    assert!(
                        a.distance(*b) / dt < 9.,
                        "{name}: {k} leaps {} at {i} of {n}",
                        a.distance(*b)
                    );
                }
            }
            // No leg is torn off.
            for foot in q.feet {
                assert!(
                    q.much[1] < 0.9 || foot.distance(q.at) < 1.12,
                    "{name}: leg {} at {i} of {n}",
                    foot.distance(q.at)
                );
            }
            last = Some(all);
        }
        // It ends exactly in the seat.
        if to.is_some() {
            s.on = to;
            s.going = None;
            let r = mount::rider(&s, &control, 1., dt).unwrap();
            assert!(
                world(&r, r.seat.at).distance(last.unwrap()[0]) < 0.02,
                "{name}"
            );
        }
    }
}

#[test]
fn a_save_keeps_horses_carriages_and_who_sits_there() {
    let (mut s, _) = field();
    s.on = Some(Perch::Inside(2));
    let text = serde_json::to_string(&Kept::capture(&s).unwrap()).unwrap();
    let kept: Kept = serde_json::from_str(&text).unwrap();
    assert!(kept.sound());
    let t = kept.stable();
    assert_eq!((t.beasts.len(), t.carts.len(), t.on), (7, 3, s.on));
    for (a, b) in s.beasts.iter().zip(&t.beasts) {
        assert_eq!(
            (a.mover.at, a.coat, a.gear, a.cart),
            (b.mover.at, b.coat, b.gear, b.cart)
        );
    }
    let mut bad = Kept::capture(&s).unwrap();
    bad.on = Some((0, 99));
    assert!(!bad.sound());
}

/// The camera comes after the rider: nobody may wait for it to be near.
#[test]
fn whoever_rides_stays_on_the_horse_when_the_world_is_moved_or_loaded() {
    let (mut s, mut control) = field();
    let dt = 1. / 60.;
    let far = DVec2::new(130.7, -2443.4);
    s.beasts[0].mover.at = far;
    s.on = Some(Perch::Saddle(0));
    control.origin = planet::origin(point(far));
    let land = Land::around(&control, far, 30.);
    // The camera is where it was before.
    let eye = Vec3::new(3., 2., 5.);
    let on = s.on;
    beasts(&mut s, &land, (None, eye, on), dt, None);
    let r = mount::rider(&s, &control, 1., dt).unwrap();
    let to = control.local(point(far));
    assert!(r.root.xz().distance(to) < 0.3, "{} from {to}", r.root);
}

#[test]
fn all_systems_can_run_beside_each_other() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<studio::Editor>()
        .add_plugins(Riding);
    // Bevy only finds out here whether one of them asks for a thing twice.
    app.update();
}

#[test]
fn a_horse_found_while_the_world_stands_still_is_on_the_ground_and_in_its_place() {
    let (mut s, control) = field();
    let land = Land::around(&control, DVec2::ZERO, 30.);
    beasts(&mut s, &land, (None, Vec3::new(20., 5., 20.), None), 0., None);
    for b in &s.beasts {
        let (at, p) = (b.place().translation, scene(&control, b.mover.at));
        assert!(at.xz().distance(p) < 1e-3, "{at} instead of {p}");
        assert!((at.y - control.ground_y(p.x, p.y)).abs() < 1e-3, "{at}");
    }
}
