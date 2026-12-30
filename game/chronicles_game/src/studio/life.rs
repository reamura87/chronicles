//! The last page of the studio: what life does to somebody.
//!
//! These rows belong to a resident's mind and not to their looks. What is set
//! here goes on from there by itself: a wound heals or festers, an illness
//! turns, the years pass. The body follows, in the studio and in the world.
use super::*;
use chronicles_mind::Society;
use chronicles_mind::body::{Ailment, Body, Cause, Illness, Site, Wound};

pub(super) const AGE: usize = COUNT;
pub(super) const WEIGHT: usize = COUNT + 1;
pub(super) const HEALTH: usize = COUNT + 2;
pub(super) const WOUND: usize = COUNT + 3;
pub(super) const PAIN: usize = COUNT + 4;
pub(super) const ILLNESS: usize = COUNT + 5;
pub(super) const SEVERITY: usize = COUNT + 6;
pub(super) const FRIGHT: usize = COUNT + 7;
pub(super) const ROWS: usize = 8;
pub(super) const FIELDS: [usize; ROWS] =
    [AGE, WEIGHT, HEALTH, WOUND, PAIN, ILLNESS, SEVERITY, FRIGHT];
pub(super) const NAMES: [&str; ROWS] = [
    "Age", "Weight", "Strength", "Wound", "Pain", "Illness", "How ill", "Fright",
];

/// The years this page goes through. Whoever is younger is left as they are.
const YEARS: [i64; 2] = [18, 100];
const WOUNDS: [&str; 9] = [
    "None",
    "Head",
    "Ribs",
    "Belly",
    "Back",
    "Right arm",
    "Left arm",
    "Right leg",
    "Left leg",
];
const ILLS: [&str; 5] = ["None", "Bad cold", "Lung fever", "Wasting", "Wound fever"];

pub(super) type Values = [u8; ROWS];

pub(super) fn choices(field: usize) -> Option<usize> {
    match field {
        AGE => Some((YEARS[1] - YEARS[0] + 1) as usize),
        WOUND => Some(WOUNDS.len()),
        ILLNESS => Some(ILLS.len()),
        _ => None,
    }
}

fn share(x: f32) -> u8 {
    (100. * x).round().clamp(0., 100.) as u8
}

/// The wound that hurts most.
fn worst(b: &Body) -> Option<&Wound> {
    b.wounds.iter().max_by(|a, b| a.pain().total_cmp(&b.pain()))
}

pub(super) fn read(society: &Society, who: &CharacterId) -> Values {
    let Some(p) = society.get(who) else {
        return [0; ROWS];
    };
    let b = &p.body;
    let pick = |i: usize, field| profile::slot(i, choices(field).expect("a row of choices"));
    let age = i64::from(p.age(society.date)).clamp(YEARS[0], YEARS[1]) - YEARS[0];
    let wound = worst(b);
    let ill = b.illness.as_ref();
    let site = |w: &Wound| 1 + Site::ALL.iter().position(|s| *s == w.site).unwrap_or(0);
    let kind = |i: &Illness| 1 + Ailment::ALL.iter().position(|k| *k == i.kind).unwrap_or(0);
    [
        pick(age as usize, AGE),
        share(0.5 + 0.5 * b.weight),
        share(b.vigour),
        pick(wound.map_or(0, site), WOUND),
        share(wound.map_or(0., Wound::pain)),
        pick(ill.map_or(0, kind), ILLNESS),
        share(ill.map_or(0., |i| i.level)),
        share(b.shock),
    ]
}

/// Sets one row.
pub(super) fn write(society: &mut Society, who: &CharacterId, field: usize, value: u8) {
    let (today, day) = (society.date, society.day);
    let Some(p) = society.get_mut(who) else {
        return;
    };
    let x = f32::from(value.min(100)) / 100.;
    let b = &mut p.body;
    let picked = choices(field).map(|n| profile::choice(value, n));
    match (field, picked) {
        (AGE, Some(i)) => {
            let year = today.year - (YEARS[0] + i as i64);
            // Whoever was born on a leap day keeps the month.
            let days = [p.birth.day, 28];
            let birth = days
                .into_iter()
                .find_map(|d| GameDate::new(year, p.birth.month, d).ok());
            // The birthday of this year may still be to come.
            let late = birth.filter(|b| (b.month, b.day) > (today.month, today.day));
            let birth = late.map_or(birth, |b| GameDate::new(year - 1, b.month, b.day).ok());
            p.birth = birth.unwrap_or(p.birth);
        }
        (WEIGHT, _) => (b.weight, b.build) = (2. * x - 1., 2. * x - 1.),
        (HEALTH, _) => b.vigour = x,
        (WOUND, Some(0)) => b.wounds.clear(),
        (WOUND, Some(i)) => {
            let deep = worst(b).map_or(0.6, |w| w.pain().max(0.2));
            b.wounds = vec![fresh(Site::ALL[i - 1], deep, day)];
        }
        (PAIN, _) if value == 0 => b.wounds.clear(),
        (PAIN, _) => {
            let site = worst(b).map_or(Site::RightArm, |w| w.site);
            b.wounds = vec![fresh(site, x, day)];
        }
        (ILLNESS, Some(0)) => b.illness = None,
        (ILLNESS, Some(i)) => {
            let level = b.illness.as_ref().map_or(0.6, |i| i.level.max(0.2));
            b.illness = Some(ill(Ailment::ALL[i - 1], level, day));
        }
        (SEVERITY, _) if value == 0 => b.illness = None,
        (SEVERITY, _) => {
            let kind = b.illness.as_ref().map_or(Ailment::LungFever, |i| i.kind);
            b.illness = Some(ill(kind, x, day));
        }
        (FRIGHT, _) => b.shock = x,
        _ => {}
    }
}

fn fresh(site: Site, depth: f32, day: i64) -> Wound {
    Wound {
        site,
        cause: Cause::Fall,
        depth,
        open: 1.,
        day,
        by: None,
        bound: false,
    }
}

fn ill(kind: Ailment, level: f32, day: i64) -> Illness {
    Illness {
        kind,
        level,
        peak: level,
        day,
        turned: false,
    }
}

/// Sound and rested, built as they were made, with the years they came with.
pub(super) fn reset(society: &mut Society, who: &CharacterId, years: Option<u64>) {
    let today = society.date;
    if let Some(p) = society.get_mut(who) {
        p.body = Body::of(0.);
        // The minds count the years by a calendar of their own.
        let years = years.and_then(|y| i64::try_from(y).ok());
        p.birth = years.map_or(p.birth, |y| GameDate {
            year: today.year - y,
            ..today
        });
    }
}

pub(super) fn label(field: usize, value: u8) -> String {
    let pick = |names: &[&str]| names[profile::choice(value, names.len())].to_owned();
    match field {
        AGE => {
            let i = profile::choice(value, (YEARS[1] - YEARS[0] + 1) as usize);
            format!("{} years", YEARS[0] + i as i64)
        }
        WEIGHT => {
            let word = match value {
                0..=14 => "Wasted",
                15..=34 => "Thin",
                35..=44 => "Lean",
                45..=55 => "Average",
                56..=68 => "Full",
                69..=84 => "Fat",
                _ => "Very fat",
            };
            format!("{word} {:+}", 2 * i32::from(value) - 100)
        }
        WOUND => pick(&WOUNDS),
        ILLNESS => pick(&ILLS),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_set_here_is_what_the_mind_knows() {
        let engine = preview_engine(true);
        let mut folk = folk::Folk::new(&engine);
        let id = folk.mind(1).clone();
        let was = folk.society.get(&id).unwrap().clone();
        for field in FIELDS {
            let values = match choices(field) {
                Some(n) => (0..n).map(|i| profile::slot(i, n)).collect(),
                None => vec![0, 1, 33, 50, 100],
            };
            for value in values {
                write(&mut folk.society, &id, field, value);
                let read = read(&folk.society, &id)[field - COUNT];
                assert_eq!(read, value, "{}", label(field, value));
            }
        }
        let p = folk.society.get(&id).unwrap();
        assert_eq!(p.age(folk.society.date), 100);
        assert!(p.body.illness.is_some() && p.body.wounds.len() == 1);
        let years = engine.world().characters[&direct::actor(1)].age_at(engine.date());
        reset(&mut folk.society, &id, years);
        let p = folk.society.get(&id).unwrap();
        assert_eq!(p.age(folk.society.date), was.age(folk.society.date));
        assert_eq!(p.body.build, was.body.build);
        assert!(p.body.wounds.is_empty() && p.body.illness.is_none());
        for i in 0..=100u8 {
            assert!(label(WEIGHT, i).len() <= 14 && label(AGE, i).len() <= 14);
        }
    }
}
