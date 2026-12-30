use super::*;
use chronicles_core::ResourceAction;

fn stands(act: Act, age: f32) -> Fencer {
    Fencer {
        act,
        age,
        ..Fencer::draws(1.)
    }
}

#[test]
fn a_blade_raised_in_time_throws_the_other_one_back() {
    let at = |act, age| meets(act, 1.6, 1., Some(&stands(Act::Parry, age)), 1.);
    assert_eq!(at(Act::Slash, 0.02), Meets::Body, "too late");
    assert_eq!(at(Act::Slash, 0.2), Meets::Ward);
    assert_eq!(at(Act::Slash, 1.2), Meets::Blade, "held up all the time");
    assert_eq!(at(Act::Thrust, 0.2), Meets::Ward);
    assert_eq!(at(Act::Thrust, 1.2), Meets::Body, "a point goes past it");
    let ward = stands(Act::Parry, 0.2);
    let behind = meets(Act::Slash, 1.6, 1., Some(&ward), -1.);
    assert_eq!(behind, Meets::Body, "nobody wards off what they do not see");
    assert_eq!(meets(Act::Slash, 2.6, 1., None, 1.), Meets::Air);
    assert_eq!(meets(Act::Slash, 1.6, -1., None, 1.), Meets::Air);
    let hit = sword::times(Act::Slash).unwrap()[0];
    let both = meets(Act::Slash, 1.6, 1., Some(&stands(Act::Slash, hit)), 1.);
    assert_eq!(both, Meets::Cut);
}

#[test]
fn cuts_follow_each_other_from_side_to_side() {
    let mut f = stands(Act::Guard, 1.);
    f.cuts();
    assert_eq!(f.act, Act::Slash);
    f.cuts();
    assert_eq!(f.act, Act::Slash, "the first one is not over");
    let mut seen = vec![f.act];
    let mut landed = 0;
    for _ in 0..200 {
        f.goes(1. / 60.);
        landed += usize::from(f.arrives());
        if seen.last() != Some(&f.act) {
            seen.push(f.act);
        }
    }
    assert_eq!(seen, [Act::Slash, Act::Backslash, Act::Guard]);
    assert_eq!(landed, 2, "each arrives once");
}

#[test]
fn who_is_thrown_back_stands_open_for_an_answer() {
    let mut f = stands(Act::Rebound, 0.);
    let mut o = stands(Act::Deflect, 0.);
    o.wants(Act::Thrust);
    f.held = true;
    f.wants(Act::Parry);
    for _ in 0..120 {
        f.goes(1. / 60.);
        o.goes(1. / 60.);
        if o.arrives() {
            break;
        }
    }
    let what = meets(Act::Thrust, 1.6, 1., Some(&f), 1.);
    assert!(matches!(what, Meets::Ward | Meets::Body), "{what:?}");
    // At the best one has just got the blade up again.
    assert!(f.act == Act::Parry && f.age < 0.12 || f.act == Act::Rebound);
}

#[test]
fn the_sword_comes_out_and_goes_back() {
    let mut f = Fencer::draws(1.);
    assert!(!f.drawn());
    f.wants(Act::Slash);
    for _ in 0..60 {
        f.goes(1. / 60.);
    }
    assert!(f.drawn());
    assert_eq!(f.act, Act::Slash, "what was asked for is not forgotten");
    f.begin(Act::Sheathe);
    for _ in 0..70 {
        f.goes(1. / 60.);
    }
    assert!(f.over && !f.drawn());
}

/// Two fight it out by the rules alone, one of them only standing there.
#[test]
fn bandits_attack_by_themselves_and_ward_off_some_of_it() {
    let (mut struck, mut wards) = (0, 0);
    for i in 1..9 {
        let mut f = stands(Act::Guard, 0.);
        let mut me = stands(Act::Guard, 0.);
        me.foe = Some(i);
        for k in 0..1800_u64 {
            me.goes(1. / 60.);
            f.goes(1. / 60.);
            if k % 110 == 0 {
                me.cuts();
            }
            fences(&mut f, Some(&me), (i, 1.6, true, 0.5), k / 30);
            struck += usize::from(f.arrives());
            wards +=
                usize::from(me.arrives() && meets(me.act, 1.6, 1., Some(&f), 1.) == Meets::Ward);
        }
    }
    // Half a minute each, eight of them, 17 cuts against every one.
    assert!((40..140).contains(&struck), "{struck}");
    assert!((20..100).contains(&wards), "{wards} of 136");
}

#[test]
fn a_sword_of_ones_own_is_drawn_and_put_away_with_a_key() {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    world.insert_resource(Duel::default());
    world.insert_resource(ButtonInput::<KeyCode>::default());
    world.insert_resource(Talk::default());
    world.insert_resource(Blade::default());
    world.insert_resource(direct::Control::default());
    world.insert_resource(market::Player {
        index: 0,
        trip: travel::Trip::Hold,
        feedback: String::new(),
        closed: false,
    });
    let engine = crate::preview_engine(false);
    world.insert_resource(folk::Folk::new(&engine));
    world.insert_resource(SimulationSession(engine));
    let press = |world: &mut World| {
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(KeyCode::Digit1);
        world.run_system_once(read).unwrap();
        world.resource::<Duel>().out
    };
    assert!(!press(&mut world), "with nothing at the hip");
    let id = direct::actor(0);
    let engine = &mut world.resource_mut::<SimulationSession>().0;
    let supply = ResourceAction::Supply {
        character: id,
        ware: Ware::Sword,
        quantity: 1,
    };
    assert!(needs::tries(engine, supply));
    assert!(press(&mut world) && world.resource::<Duel>().fencer(0).is_some());
    assert!(!press(&mut world));
}
