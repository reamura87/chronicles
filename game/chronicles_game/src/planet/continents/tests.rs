use super::*;
use crate::biome::{self, Zone};

#[test]
fn estuary_faces_open_water_and_inland_route_reaches_continent() {
    for seed in [4217, 8297, 19775, 0x12345678] {
        let g = Globe::new(Region(seed));
        let [u, v] = g.coast;
        let at = |r: f32| g.sample((r * u).round() as i32, (r * v).round() as i32);
        for d in [512., 1200., 3200., 12_000., 64_000., 200_000., 400_000.] {
            assert!(at(d).bed < 0., "{seed} sea at {d}");
            assert!(at(-d).bed > 0., "{seed} inland at {d}");
        }
        let summit = (450..5000)
            .step_by(16)
            .map(|d| at(-(d as f32)).bed)
            .fold(0., f32::max);
        assert!(summit > 220., "{seed} height {summit}");
        let local = g.sample(0, 0).climate().zone();
        let stable = (-4..=4)
            .flat_map(|x| (-4..=4).map(move |z| (x, z)))
            .filter(|&(x, z)| g.sample(x * 32, z * 32).climate().zone() == local)
            .count();
        assert!(
            stable >= 70,
            "{seed} has only {stable} nearby points in {local:?}"
        );
    }
}

#[test]
fn terrestrial_belts_span_kilometres_and_island_chains_exist() {
    let mut counts = [0; 16];
    let (mut land, mut stable, mut archipelago) = (0, 0, 0);
    for seed in [4217, 19775, 911225] {
        let g = Globe::new(Region(seed));
        for i in -90..90 {
            for j in -45..45 {
                let x = i * 221000;
                let z = j * 219000;
                let p = g.sample(x, z);
                assert_eq!(p.bed, g.sample(x + WIDTH, z).bed);
                if p.bed <= 0. {
                    continue;
                }
                land += 1;
                if p.islands > 0.45 {
                    archipelago += 1;
                }
                let zone = p.climate().zone();
                counts[biome::REGIONS.iter().position(|&z| z == zone).unwrap()] += 1;
                if g.sample(x + 10_000, z).climate().zone() == zone {
                    stable += 1;
                }
            }
        }
    }
    assert!(land > 9000 && land < 35000, "land {land}");
    assert!(stable * 100 > land * 75, "stable {stable}/{land}");
    assert!(archipelago > 10, "island samples {archipelago}");
    for zone in [
        Zone::Temperate,
        Zone::Rainforest,
        Zone::Savanna,
        Zone::Desert,
        Zone::Badlands,
        Zone::Taiga,
        Zone::Tundra,
        Zone::Polar,
        Zone::Alpine,
    ] {
        let n = counts[biome::REGIONS.iter().position(|&z| z == zone).unwrap()];
        assert!(n >= 10, "{zone:?} {counts:?}");
    }
}

#[test]
fn every_new_world_has_its_own_continents_full_of_towns() {
    use crate::realm::{Belt, begin};
    let mut shapes = std::collections::BTreeSet::new();
    for k in 0..12_u64 {
        let belt = Belt::ALL[k as usize % 5];
        let region = Region(begin(90 + k * 6151, None, Some(belt)));
        let g = Globe::new(region);
        let plates = g.plates.unwrap();
        assert!(plates.continents() >= 4, "{k}");
        let mut of = vec![0; plates.continents()];
        for c in plates.cities() {
            of[c.continent] += 1;
            assert!(g.province(c.at.x, c.at.y).bed > 0., "{} is at sea", c.name);
        }
        assert!(of.iter().all(|n| *n >= 100), "{k} {belt:?} {of:?}");

        // Land as a map of ones and noughts, and what grows on it.
        let (mut shape, mut land) = (Vec::new(), 0);
        for j in 0..60 {
            let lat = 88.5 - 3. * j as f32;
            let z = super::super::parallel_of(region, lat);
            assert!((latitude_in(region, z) - lat).abs() < 0.01);
            for i in -60..60 {
                let p = g.province(i * (WIDTH / 120), z);
                shape.push(p.bed > 0.);
                if p.bed <= 0. {
                    continue;
                }
                land += 1;
                let zone = p.climate().zone();
                let cold = matches!(zone, Zone::Polar | Zone::Tundra | Zone::Taiga);
                let hot = matches!(
                    zone,
                    Zone::Rainforest | Zone::Tropical | Zone::Savanna | Zone::Desert
                );
                assert!(!cold || lat.abs() > 30., "{zone:?} at {lat} in {k}");
                assert!(!hot || lat.abs() < 52., "{zone:?} at {lat} in {k}");
            }
        }
        assert!((1000..3600).contains(&land), "{k}: {land}");
        for other in &shapes {
            let other: &Vec<bool> = other;
            let same = shape.iter().zip(other).filter(|(a, b)| a == b).count();
            assert!(same * 100 < shape.len() * 85, "{k} looks like another");
        }
        shapes.insert(shape);
        // The start is on the coast of a continent, under the sky asked for.
        let home = g.sample(0, 0);
        assert!((home.temp - belt.sky().1).abs() < 0.1);
        let [u, v] = g.coast;
        let at = |r: f32| g.sample((r * u) as i32, (r * v) as i32).bed;
        assert!(at(12_000.) < 0. && at(-12_000.) > 0., "{k}");
    }
}
