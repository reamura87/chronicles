use super::*;
use crate::town::lay_out;
use chronicles_mind::culture::CultureKey;

const STONE: f32 = 90.;

#[test]
fn stacks_preserve_sparse_cell_lookup_and_neighbour_order() {
    let mut bp = tall(Era::Medieval, 2);
    let room = *bp.cells.values().next().unwrap();
    bp.cells.clear();
    for cell in [(-2, -2), (-1, -2), (-2, -1), (0, -1), (1, 0)] {
        bp.cells.insert(cell, room);
    }
    let r = Ruin::new(&bp);
    let old: BTreeMap<_, _> = r
        .parts
        .iter()
        .enumerate()
        .map(|(i, p)| ((p.cell.0, p.cell.1, p.band), i))
        .collect();
    for x in -4..=4 {
        for z in -4..=4 {
            for band in 0..=r.bands + 1 {
                assert_eq!(r.index.get((x, z, band)), old.get(&(x, z, band)).copied());
            }
        }
    }
    for (i, p) in r.parts.iter().enumerate() {
        let expected: Vec<_> = old
            .iter()
            .filter_map(|(&(x, z, band), &j)| {
                (i != j
                    && x.abs_diff(p.cell.0) <= 1
                    && z.abs_diff(p.cell.1) <= 1
                    && band.abs_diff(p.band) <= 1)
                    .then_some(j)
            })
            .collect();
        assert_eq!(r.beside(i), expected);
    }
    let mut other = r.clone();
    other.parts[0].whole = 0.;
    assert!(Arc::ptr_eq(&other.index, &r.index));
    assert!(r.parts[0].stands());
}

fn houses(era: Era) -> Vec<Blueprint> {
    lay_out(11, era, CultureKey::RiverCurrent, &|_, _| Some(1.)).houses
}

fn tall(era: Era, floors: u8) -> Blueprint {
    let all = houses(era);
    let fits = |h: &&Blueprint| h.floors == floors && !h.purpose.sacred();
    all.iter().find(fits).expect("one that high").clone()
}

/// In at the middle of one side, at a height.
fn shot(r: &mut Ruin, y: f32, speed: f32) -> Blow {
    let xs: Vec<f32> = r.parts.iter().map(|p| p.heart.x).collect();
    let mid = (xs.iter().copied().fold(f32::MAX, f32::min)
        + xs.iter().copied().fold(f32::MIN, f32::max))
        * 0.5;
    r.strike(Vec3::new(mid, y, -1.), Vec3::Z * speed, STONE)
}

#[test]
fn lava_burns_only_contacted_cells_and_damage_round_trips() {
    let bp = tall(Era::Medieval, 1);
    let mut house = crate::BuildingRecord::new(bp);
    house.progress = 1.;
    let mut r = Ruin::new(&house.blueprint);
    let mut falls = Vec::new();
    let hit = r.parts[0].cell;
    r.lava(2., |cell| f32::from(cell == hit), &mut falls);
    assert!(r.burning());
    assert!(
        r.parts
            .iter()
            .filter(|p| p.cell != hit || p.band != 0)
            .all(|p| p.heat == 0. && p.whole == 1.)
    );
    house.remember_fire(&r);
    assert!(house.valid());
    let again: crate::BuildingRecord =
        serde_json::from_str(&serde_json::to_string(&house).unwrap()).unwrap();
    assert_eq!(again.ruin().unwrap().parts, r.parts);
    r.lava(120., |_| 1., &mut falls);
    assert!(!falls.is_empty() && r.share() < 1.);
    house.remember_fire(&r);
    assert!(house.walk_obstacles().len() < house.blueprint.walk_obstacles().len());
}

#[test]
fn every_house_of_a_town_stands_by_itself() {
    for era in [Era::Paleolithic, Era::Classical, Era::Medieval] {
        for h in houses(era) {
            let mut r = Ruin::new(&h);
            assert!(r.parts.iter().all(|p| p.reach < 12), "{} {era:?}", h.name);
            let mut falls = Vec::new();
            r.settle(&mut falls);
            assert!(falls.is_empty(), "{} {era:?}: {} fell", h.name, falls.len());
            assert!(!r.touched());
        }
    }
}

#[test]
fn what_is_over_the_hole_falls_and_what_is_under_it_stays() {
    for (era, floors) in [(Era::Medieval, 3), (Era::Medieval, 2), (Era::Classical, 2)] {
        let mut r = Ruin::new(&tall(era, floors));
        let y = r.floor + r.half_rise * 2.5;
        let blow = shot(&mut r, y, 46.);
        assert!(blow.falls.len() > 3, "{era:?}: {}", blow.falls.len());
        let direct = blow.falls.iter().filter(|f| f.after == 0);
        let mut over = 0;
        for f in direct {
            let p = r.parts[f.part];
            let up = r.part(p.cell.0, p.cell.1, r.bands).unwrap();
            over += usize::from(!up.stands());
        }
        assert!(over > 0, "{era:?}: the roof over the hole hangs in the air");
        let low = r
            .parts
            .iter()
            .filter(|p| p.band < 2 && p.sort == Sort::Wall);
        assert!(low.clone().all(Part::stands), "{era:?}: walls below fell");
        // What fell can be told from what stands.
        let gone = r.parts.iter().filter(|p| !p.stands()).count();
        assert_eq!(gone, blow.falls.len());
    }
}

#[test]
fn a_house_shot_at_long_enough_comes_down() {
    let mut r = Ruin::new(&tall(Era::Medieval, 3));
    let mut last = 1.;
    for k in 0..40 {
        let y = r.floor + 0.7 + 0.4 * (k % 4) as f32;
        let x = r.parts[(k * 37) % r.parts.len()].heart.x;
        r.strike(Vec3::new(x, y, -1.), Vec3::new(0., 0., 46.), STONE);
        let now = r.share();
        assert!(now <= last);
        last = now;
    }
    assert!(last < 0.45, "{last} still stands");
}

#[test]
fn a_stone_loses_its_force_in_a_wall() {
    let mut wood = Ruin::new(&tall(Era::Medieval, 2));
    let hall = houses(Era::Medieval);
    let mut church = Ruin::new(hall.iter().find(|h| h.purpose == Purpose::Church).unwrap());
    let y = 1.6;
    let (a, b) = (shot(&mut wood, y, 40.), shot(&mut church, y, 40.));
    let deep = |b: &Blow| b.end.z;
    assert!(deep(&a) > deep(&b), "{} {}", deep(&a), deep(&b));
    let full = 0.5 * STONE * 1600.;
    assert!(a.left < full && b.left < full);
    // Nothing is thrown faster than the stone came.
    assert!(a.falls.iter().all(|f| f.push.length() < 40.));
}

fn burn(r: &mut Ruin, secs: f32, wet: f32) -> (usize, Option<f32>) {
    let (mut fell, mut first) = (0, None);
    for k in 0..(secs * 4.) as usize {
        let n = r.burn(0.25, Vec3::X * 3., wet).len();
        if n > 0 && first.is_none() {
            first = Some(k as f32 * 0.25);
        }
        fell += n;
    }
    (fell, first)
}

#[test]
fn fire_climbs_from_part_to_part_and_the_house_falls_piece_by_piece() {
    let mut r = Ruin::new(&tall(Era::Medieval, 2));
    let at = r.parts.iter().find(|p| p.sort == Sort::Wall).unwrap().heart;
    assert!(r.light(at, 1.2, 3.));
    let burning = |r: &Ruin| r.parts.iter().filter(|p| p.burns()).count();
    let few = burning(&r);
    burn(&mut r, 15., 0.);
    let more = burning(&r);
    assert!(more > few, "{few} then {more}");
    let share = r.parts.iter().filter(|p| p.heat >= 1.).count() * 100 / r.parts.len();
    assert!(share < 90, "all at once: {share} %");
    let (fell, first) = burn(&mut r, 240., 0.);
    println!(
        "timber: {few}, {more}, fell {fell} from {first:?}, {} left",
        r.share()
    );
    assert!(fell > r.parts.len() / 2, "{fell}");
    assert!(r.share() < 0.4, "{}", r.share());
}

#[test]
fn of_a_stone_house_the_walls_are_left() {
    let mut r = Ruin::new(&tall(Era::Classical, 1));
    let at = r.parts.iter().find(|p| p.sort == Sort::Roof).unwrap().heart;
    r.light(at, 2.2, 4.);
    burn(&mut r, 260., 0.);
    let up = |s: Sort| {
        let all = r.parts.iter().filter(|p| p.sort == s);
        all.clone().filter(|p| p.stands()).count() as f32 / all.count() as f32
    };
    println!("stone: walls {}, roof {}", up(Sort::Wall), up(Sort::Roof));
    assert!(up(Sort::Roof) < 0.3 && up(Sort::Wall) > 0.7);
}

#[test]
fn rain_holds_a_fire_back() {
    let done = |wet: f32| {
        let mut r = Ruin::new(&tall(Era::Medieval, 2));
        let at = r.parts[0].heart;
        r.light(at, 1.4, 3.);
        burn(&mut r, 60., wet);
        r.parts.iter().map(|p| p.wood - p.left).sum::<f32>()
    };
    assert!(done(1.) < 0.3 * done(0.));
}

#[test]
fn a_burning_stone_sets_every_kind_of_house_on_fire() {
    for era in [Era::Paleolithic, Era::Classical, Era::Medieval] {
        for h in houses(era) {
            let mut r = Ruin::new(&h);
            let y = r.floor + r.half_rise;
            let blow = shot(&mut r, y, 46.);
            if blow.falls.is_empty() {
                continue;
            }
            r.kindle(blow.at);
            let wood = |p: &Part| p.stands() && p.left > 0. && p.heart.distance(blow.at) < 6.;
            assert!(
                r.burning() || !r.parts.iter().any(wood),
                "{} {era:?} does not burn",
                h.name
            );
        }
    }
}
