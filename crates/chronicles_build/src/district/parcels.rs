//! Work in the grid the player used for this stroke. The world occupancy
//! mask is only a constraint. Copying its jagged edges into wall geometry
//! would add a corner and a new roof hip at every metre.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Frame {
    pub origin: GroundPoint,
    pub bearing: Bearing,
}

impl Frame {
    pub fn tile(self, i: i32, j: i32) -> Cell {
        let p = self.bearing.world(self.origin, i * 10 + 5, j * 10 + 5);
        (p.x.div_euclid(10), p.z.div_euclid(10))
    }
    fn project(self, (x, z): Cell) -> Cell {
        self.bearing.cell(
            self.origin,
            GroundPoint {
                x: x * 10 + 5,
                z: z * 10 + 5,
            },
        )
    }
}

pub(super) struct Plot {
    pub frame: Frame,
    pub cells: Vec<Cell>,
    pub kind: Land,
}

impl Plot {
    pub fn plain(cells: Vec<Cell>, kind: Land) -> Self {
        let (x, z, _, _) = bounds(&cells);
        Self {
            frame: Frame {
                origin: GroundPoint {
                    x: x * 10,
                    z: z * 10,
                },
                bearing: Bearing::default(),
            },
            cells: cells.into_iter().map(|(i, j)| (i - x, j - z)).collect(),
            kind,
        }
    }
}

impl Frame {
    pub fn fit(
        self,
        cells: &[Cell],
        kind: Land,
        heights: &BTreeMap<Cell, i32>,
        ground: &mut District,
        unused: &mut BTreeSet<Cell>,
        plots: &mut Vec<Plot>,
    ) {
        let local: Vec<_> = cells.iter().map(|&p| self.project(p)).collect();
        let (x, z, w, h) = bounds(&local);
        let mut allowed = BTreeSet::new();
        for (&p, &(i, j)) in cells.iter().zip(&local) {
            let interior = lots(x, w).any(|(a, n)| (a..a + n).contains(&i))
                && lots(z, h).any(|(a, n)| (a..a + n).contains(&j));
            if interior {
                unused.insert(p);
                allowed.insert(p);
            } else {
                ground.0.insert(p, Land::Road);
            }
        }
        let bearing = self.bearing;
        for (i, width) in lots(x, w) {
            for (j, depth) in lots(z, h) {
                if width < 2 || depth < 2 {
                    continue;
                }
                let origin = bearing.world(self.origin, i * 10, j * 10);
                let mut fit = terrace(0, 0, width, depth, |(a, b)| {
                    let mut lo = i32::MAX;
                    let mut hi = i32::MIN;
                    for p in bearing.tiles(origin, a, b) {
                        if !allowed.contains(&p) {
                            return None;
                        }
                        lo = lo.min(heights[&p]);
                        hi = hi.max(heights[&p]);
                    }
                    Some((lo, hi))
                });
                // A rotated raster can leave one isolated tooth on a straight
                // facade. Keep narrow links between wings, but drop dead ends.
                if bearing.degrees() % 90 != 0 {
                    let mut mask = [0u32; MAX_GRID as usize];
                    for &(a, b) in &fit {
                        mask[a as usize] |= 1u32 << b;
                    }
                    fit.retain(|&(a, b)| {
                        [(a - 1, b), (a + 1, b), (a, b - 1), (a, b + 1)]
                            .into_iter()
                            .filter(|&(u, v)| {
                                u >= 0
                                    && v >= 0
                                    && u < width
                                    && v < depth
                                    && mask[u as usize] & (1u32 << v) != 0
                            })
                            .count()
                            >= 2
                    });
                }
                if fit.is_empty() {
                    continue;
                }
                for &(a, b) in &fit {
                    for q in bearing.tiles(origin, a, b) {
                        unused.remove(&q);
                    }
                }
                plots.push(Plot {
                    frame: Frame { origin, bearing },
                    cells: fit,
                    kind,
                });
            }
        }
    }
}
