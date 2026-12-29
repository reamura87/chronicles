//! Validation only. Resource IDs in existing saves include distant tree
//! sites seeded under the earlier geography, including windborne saplings.
//! Replaying their original sampler must not populate the active world.
use super::*;
use std::cell::Cell;
thread_local! {
    static VALIDATING: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn active() -> bool {
    VALIDATING.get()
}

pub(super) fn tree(id: NodeId) -> bool {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            VALIDATING.set(self.0);
        }
    }
    let _restore = Reset(VALIDATING.replace(true));
    super::natural(id)
}

pub(super) fn site(x: i32, z: i32) -> Site {
    let x = wrap(x);
    let radius = x.abs().max(z.abs());
    let lat = latitude(z);
    let n = |cycles, key| field(x, z, cycles, key);
    let continents =
        0.58 * n(8, 9000) + 0.26 * n(19, 9001) + 0.11 * n(63, 9002) + 0.05 * n(230, 9003);
    let coast = continents - 0.52 + 0.014 * (n(1700, 9004) - 0.5);
    let relief = (1. - (2. * n(120, 9005) - 1.).abs()).powi(4);
    let foothills = smooth(coast / 0.06);
    let ridges = relief * smooth((n(31, 9008) - 0.38) * 3.);
    let rise = coast * 4300. + foothills * (3700. * ridges + 220. * n(2400, 9009));
    let detail = (n(28100, 9010) - 0.5) * 78.
        + (n(226000, 9011) - 0.5) * 8.
        + (n(2500000, 9012) - 0.5) * 0.74;
    let mut bed = WATER + rise + detail * (0.21 + 0.79 * foothills);
    // The historical watershed remains an island, grading into open ocean.
    let collar = smooth((radius as f32 - 128.) / 210.);
    let shelf = smooth((radius as f32 - 2400.) / 18000.);
    if radius < 20400 {
        let near = if radius < 338 {
            terrain::base(x.clamp(-HALF, HALF), z.clamp(-HALF, HALF))
        } else {
            0.
        };
        let island = near.lerp(-12. + detail * 0.12, collar);
        bed = island.lerp(bed, shelf);
    }
    let ocean = bed < WATER;
    let temp = 29. - 0.0061 * bed.max(0.) - lat.abs().powf(1.23) * 0.25 + 6. * (n(38, 9013) - 0.5);
    let moisture = (0.37 + 0.48 * (n(46, 9014) - 0.5) + 0.32 * climate::convergence(lat, 0.)
        - 0.32 * climate::horse(lat)
        + 0.18 * (1. - foothills)
        + 0.13 * (n(412, 9015) - 0.5))
        .clamp(0., 1.);
    let climate = biome::Climate {
        temp,
        moisture,
        elevation: (bed.max(0.) / 220.).min(15.9),
    };
    Site {
        summit: Default::default(),
        bed,
        water: (WATER - bed).max(0.),
        region: if climate.temp < -10. {
            biome::Zone::Polar
        } else if bed > 3100. {
            biome::Zone::Alpine
        } else {
            climate.classify(true)
        },
        climate,
        ocean,
    }
}

// Anchors are keyed by global metre coordinates. Their small render-space
// coordinates never serve as identity or random seeds.
