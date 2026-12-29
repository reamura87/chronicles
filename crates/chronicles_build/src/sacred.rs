//! Houses people do not live in: what a temple and a church hold, and where
//! it stands.
use crate::blueprint::{Blueprint, Facing, RoomKind, WallAxis, WallEdge, WallKind};
use chronicles_core::{GroundPoint, WalkRect};
use chronicles_mind::era::Era;
use serde::{Deserialize, Serialize};

/// What a building is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Purpose {
    #[default]
    Home,
    Hall,
    /// Columns on every side and an image of a god inside.
    Temple,
    /// A nave under a high roof, and a steeple.
    Church,
    Tower,
    /// Where those who rule live: a palace, or the keep of a castle.
    Keep,
}

impl Purpose {
    /// One room up to the roof, with nothing to live on.
    pub fn sacred(self) -> bool {
        matches!(self, Self::Temple | Self::Church)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HolyKind {
    /// The image of the god, larger than life.
    Idol,
    /// A table for what is given to it.
    Offering,
    Brazier,
    Altar,
    Pew,
    Font,
    /// Many small lights on a stand.
    Candles,
    /// The seat of whoever rules, on two steps.
    Throne,
}

impl HolyKind {
    /// Half of what it takes, across and along, in metres.
    pub fn half(self) -> [f32; 2] {
        match self {
            Self::Idol => [0.60, 0.60],
            Self::Offering => [0.55, 0.30],
            Self::Brazier => [0.24, 0.24],
            Self::Altar => [0.85, 0.40],
            Self::Pew => [0.72, 0.24],
            Self::Font => [0.32, 0.32],
            Self::Candles => [0.22, 0.22],
            Self::Throne => [0.62, 0.52],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Holy {
    pub kind: HolyKind,
    /// Its middle, in metres from the corner of the plot.
    pub at: [f32; 2],
    /// Where its front looks: to the door, but for the benches.
    pub facing: Facing,
}

/// The one room of a sacred house, seen from its far end to its door.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nave {
    /// Towards the door.
    pub front: Facing,
    /// The middle of the wall at its far end.
    pub far: [f32; 2],
    pub long: f32,
    pub wide: f32,
}

impl Nave {
    /// `s` metres from the far end and `w` metres off the middle.
    pub fn at(&self, s: f32, w: f32) -> [f32; 2] {
        let (dx, dz) = self.front.step();
        let (dx, dz) = (f32::from(dx), f32::from(dz));
        [self.far[0] + dx * s + dz * w, self.far[1] + dz * s - dx * w]
    }
}

impl Blueprint {
    pub fn nave(&self) -> Option<Nave> {
        if !self.purpose.sacred() && self.purpose != Purpose::Keep {
            return None;
        }
        let e = *self.exterior_entries().first()?;
        let front = match e.edge.axis {
            WallAxis::Horizontal if e.outside.1 > e.inside.1 => Facing::South,
            WallAxis::Horizontal => Facing::North,
            WallAxis::Vertical if e.outside.0 > e.inside.0 => Facing::East,
            WallAxis::Vertical => Facing::West,
        };
        let inside = || self.cells.iter().filter(|c| c.1.is_indoor()).map(|c| c.0);
        let low = |f: fn(&(i8, i8)) -> i8| inside().map(f).min().map(f32::from);
        let high = |f: fn(&(i8, i8)) -> i8| inside().map(f).max().map(|v| f32::from(v) + 1.);
        let (x0, x1) = (low(|c| c.0)?, high(|c| c.0)?);
        let (z0, z1) = (low(|c| c.1)?, high(|c| c.1)?);
        let (mx, mz) = ((x0 + x1) * 0.5, (z0 + z1) * 0.5);
        let (far, long, wide) = match front {
            Facing::South => ([mx, z0], z1 - z0, x1 - x0),
            Facing::North => ([mx, z1], z1 - z0, x1 - x0),
            Facing::East => ([x0, mz], x1 - x0, z1 - z0),
            Facing::West => ([x1, mz], x1 - x0, z1 - z0),
        };
        Some(Nave {
            front,
            far,
            long,
            wide,
        })
    }

    /// How far the middle of a corner tower stands outside of both its walls,
    /// and how wide the tower is, in metres.
    pub const TURRET: [f32; 2] = [0.30, 0.95];

    /// The corners of a castle, and which way each points.
    pub fn turrets(&self) -> Vec<([f32; 2], [f32; 2])> {
        let castle = self.purpose == Purpose::Keep && self.era == Era::Medieval;
        let Some((x0, z0, x1, z1)) = self.indoor_cell_bounds().filter(|_| castle) else {
            return Vec::new();
        };
        let (x, z) = (
            [f32::from(x0), f32::from(x1) + 1.],
            [f32::from(z0), f32::from(z1) + 1.],
        );
        [(0, 0), (1, 0), (1, 1), (0, 1)]
            .map(|(i, j)| ([x[i], z[j]], [[-1., 1.][i], [-1., 1.][j]]))
            .into()
    }

    /// A place against a wall of the hall with room before it, for a throne.
    fn throne(&self) -> Option<Holy> {
        let taken: Vec<_> = self.fixtures.iter().filter_map(|f| self.taken(f)).collect();
        let flight = self.flight();
        let free = |c: (i8, i8)| {
            let o = self.cell_center(c.0, c.1);
            let hits = |r: &WalkRect| {
                r.min.x < o.x + 5 && r.max.x > o.x - 5 && r.min.z < o.z + 5 && r.max.z > o.z - 5
            };
            self.cells.get(&c) == Some(&RoomKind::Hall)
                && !taken.iter().any(hits)
                && !flight.is_some_and(|f| f.cells().contains(&c))
        };
        let behind = |c: (i8, i8), f: Facing| match f {
            Facing::South => WallEdge::north(c.0, c.1),
            Facing::North => WallEdge::south(c.0, c.1),
            Facing::East => WallEdge::west(c.0, c.1),
            Facing::West => WallEdge::east(c.0, c.1),
        };
        let front = self.nave()?.front;
        let ways = [
            front,
            front.turn(),
            front.turn().turn().turn(),
            front.turn().turn(),
        ];
        ways.into_iter().find_map(|f| {
            let (dx, dz) = f.step();
            let at = |c: (i8, i8), s: i8, w: i8| (c.0 + dx * s + dz * w, c.1 + dz * s - dx * w);
            let fits = |c: &(i8, i8)| {
                let wall = self.walls.get(&behind(*c, f));
                let room = (0..3).all(|s| free(at(*c, s, 0)));
                let sides = [-1, 1].into_iter().all(|w| free(at(*c, 0, w)));
                wall == Some(&WallKind::Solid) && room && sides
            };
            let c = *self.cells.keys().find(|c| fits(c))?;
            Some(Holy {
                kind: HolyKind::Throne,
                at: [f32::from(c.0) + 0.5, f32::from(c.1) + 0.5],
                facing: f,
            })
        })
    }

    /// Everything a temple or a church holds, and the throne of a palace.
    pub fn holy(&self) -> Vec<Holy> {
        if self.purpose == Purpose::Keep {
            return self.throne().into_iter().collect();
        }
        let Some(n) = self.nave() else {
            return Vec::new();
        };
        let back = n.front.turn().turn();
        let mut out = Vec::new();
        let mut put = |kind, s, w, facing| {
            out.push(Holy {
                kind,
                at: n.at(s, w),
                facing,
            });
        };
        let side = n.wide * 0.5;
        if self.purpose == crate::Purpose::Temple {
            put(HolyKind::Idol, 0.95, 0., n.front);
            put(HolyKind::Offering, 2.35, 0., n.front);
            for w in [-1., 1.] {
                put(HolyKind::Brazier, 1.7, w * (side - 0.60), n.front);
            }
            return out;
        }
        put(HolyKind::Altar, 0.95, 0., n.front);
        for w in [-1., 1.] {
            put(HolyKind::Candles, 0.75, w * (side - 0.55), n.front);
        }
        put(HolyKind::Font, n.long - 1.2, side - 0.70, n.front);
        let mut s = 3.1;
        while s < n.long - 2.2 {
            for w in [-1., 1.] {
                put(HolyKind::Pew, s, w * (side - 0.25 - 0.72), back);
            }
            s += 1.25;
        }
        out
    }

    /// The same as what is in the way.
    pub(crate) fn holy_boxes(&self) -> Vec<WalkRect> {
        let dm = |v: f32| (v * 10.).round() as i32;
        let rect = |h: Holy| {
            let [a, b] = h.kind.half();
            let (a, b) = match h.facing {
                Facing::North | Facing::South => (a, b),
                _ => (b, a),
            };
            let o = self.origin;
            // As far off as a body is thick.
            let (w, d) = (dm(a) + 1, dm(b) + 1);
            let (x, z) = (o.x + dm(h.at[0]), o.z + dm(h.at[1]));
            WalkRect {
                min: GroundPoint { x: x - w, z: z - d },
                max: GroundPoint { x: x + w, z: z + d },
            }
        };
        let towers = self.turrets().into_iter().map(|([x, z], [i, j])| {
            let [off, r] = Self::TURRET;
            let (far, o) = (off + r, self.origin);
            // Only what of them stands outside.
            let span = |v: f32, way: f32| {
                let (a, b) = (dm(v), dm(v + way * far));
                (a.min(b), a.max(b))
            };
            let ((x0, x1), (z0, z1)) = (span(x, i), span(z, j));
            WalkRect {
                min: GroundPoint {
                    x: o.x + x0,
                    z: o.z + z0,
                },
                max: GroundPoint {
                    x: o.x + x1,
                    z: o.z + z1,
                },
            }
        });
        self.holy().into_iter().map(rect).chain(towers).collect()
    }
}
