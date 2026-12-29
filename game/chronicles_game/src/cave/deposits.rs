//! Outcrops follow the actual passage edges. Trace once per level and seed,
//! then reuse for rendering, picking, exhaustion and validating saved sites.
use super::*;
use biome::Zone;

pub(super) fn mineral(zone: Zone, depth: f32, roll: f32) -> Mineral {
    use Mineral::*;
    use Zone::*;
    // Relative abundance: iron, copper, coal, quartz, silver and gold.
    let [iron, copper, coal, quartz, silver, gold] = match zone {
        Badlands | Desert | Savanna | Mediterranean => [32., 51., 4., 16., 10., 14.],
        Tropical | Rainforest | Wetland => [39., 31., 34., 10., 7., 12.],
        Polar | Tundra | Alpine => [22., 9., 7., 49., 30., 8.],
        Taiga | Temperate | WestEurope | Cherry => [36., 15., 48., 17., 12., 7.],
        Plains | Grassland => [45., 24., 26., 12., 9., 9.],
    };
    let deep = smooth((depth - 13.) / 44.);
    let weights = [
        (Iron, iron * (1. - 0.55 * deep)),
        (Copper, copper * (1. - 0.37 * deep)),
        (Coal, coal * (1. - 0.96 * deep)),
        (Quartz, quartz * (1. + 0.25 * deep)),
        (Silver, silver * (0.15 + 1.35 * deep)),
        (Gold, gold * 2.1 * smooth((depth - 24.) / 35.)),
    ];
    let mut left = roll * weights.iter().map(|(_, w)| w).sum::<f32>();
    for (m, w) in weights {
        left -= w;
        if left < 0. {
            return m;
        }
    }
    Iron
}

pub(super) const MAX: usize = 32;
type Seams = [Option<(NodeId, Mineral)>; MAX];
type Entry = Option<(u64, Cave, Seams)>;
thread_local! {
    static LEVELS:std::cell::RefCell<[Entry;network::FLOORS as usize]>=const{std::cell::RefCell::new([None;network::FLOORS as usize])};
}
impl Cave {
    /// Frame a seam beside the miner in the forward-facing cave camera.
    /// Prefer the more open side and keep the deposit within pick reach.
    pub(crate) fn preview_deposit(self, quartz: bool) -> Option<GroundPoint> {
        let forward = if self.level == 1 { -1. } else { 1. };
        self.seams()
            .filter(|(_, kind)| (*kind == Mineral::Quartz) == quartz)
            .find_map(|(node, _)| {
                let p = self.position(node.position());
                [(0.4, 1.5), (1.1, 1.), (1.4, 0.)]
                    .into_iter()
                    .find_map(|(back, side)| {
                        [-side, side]
                            .into_iter()
                            .map(|s| self.point(p.x - forward * back, p.y + s))
                            .filter(|&q| self.fits(q) && node.in_reach(q))
                            .max_by(|&a, &b| {
                                self.width(self.position(a))
                                    .total_cmp(&self.width(self.position(b)))
                            })
                    })
            })
    }

    pub fn seams(self) -> impl Iterator<Item = (NodeId, Mineral)> {
        LEVELS
            .with_borrow_mut(|levels| {
                let slot = &mut levels[self.level as usize];
                let seed = land().0;
                if slot
                    .as_ref()
                    .is_none_or(|(s, c, _)| (*s, *c) != (seed, self))
                {
                    *slot = Some((seed, self, self.outcrops()));
                }
                slot.as_ref().unwrap().2
            })
            .into_iter()
            .flatten()
    }

    fn outcrops(self) -> Seams {
        let zone = planet::baseline(|| planet::site(self.mouth.x, self.mouth.y).zone());
        let mut veins: Seams = [None; MAX];
        let mut count = 0;
        let mut trace = |center: Vec2, side: Vec2| {
            if count == MAX {
                return;
            }
            // NodeId is two-dimensional, so reserve a different sub-metre
            // lane on the longitudinal axis for each overlapping floor.
            let lane = 0.3 * f32::from(self.level);
            let mut last = None;
            for i in 0..49 {
                let q = center + side * (i as f32 * 0.5);
                let q = Vec2::new((q.x - lane).round() + lane, (q.y * 10.).round() * 0.1);
                let uv = self.uv_hand(q);
                if !self.owns(uv) || self.width(uv) < 2.35 {
                    break;
                }
                last = Some(q);
            }
            let Some(q) = last else { return };
            let uv = self.uv_hand(q);
            if self.width(uv) > 3.65 || (self.level == 0 && q.x < 17.) {
                return;
            }
            let p = self.waypoint(q);
            if veins
                .iter()
                .flatten()
                .any(|(n, _)| n.position().distance_squared(p) < 64 * 64)
            {
                return;
            }
            let id = NodeId {
                x: p.x,
                z: p.z,
                seed: land().0,
                source: Source::Boulder,
            };
            let kind = mineral(zone, self.depth(uv), land().hash(id.x, id.z, 6290));
            veins[count] = Some((id, kind));
            count += 1;
        };
        if self.level == 0 {
            for (x, sign) in [(18., 1.), (26., -1.), (37., 1.), (51., -1.)] {
                trace(Vec2::new(x, 0.), Vec2::Y * sign);
            }
        }
        let paths = self.traces();
        for pass in 0..3 {
            for (i, &(a, b)) in paths.iter().enumerate() {
                let roll = land().hash(self.mouth.x, self.mouth.y, 6410 + i as u64);
                let side = if (roll > 0.5) ^ (pass == 1) { 1. } else { -1. };
                let along = [0.32, 0.74, 0.04][pass] + roll * 0.2;
                trace(a.lerp(b, along), (b - a).normalize_or_zero().perp() * side);
            }
        }
        veins
    }
}
