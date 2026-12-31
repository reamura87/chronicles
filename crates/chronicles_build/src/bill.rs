//! What a house takes: wood, stone, clay and fibre, counted from its plan
//! and from how people of its time build.
use crate::blueprint::{Blueprint, FixtureKind, WallKind};
use chronicles_core::harvest::load::Load;
use chronicles_mind::era::Era;

/// For ten metres of wall, ten square metres of ground under a roof.
struct Needs {
    wall: [f32; 4],
    roof: [f32; 4],
    floor: [f32; 4],
}

fn needs(era: Era) -> Needs {
    // Wood, stone, clay, fibre.
    let (wall, roof, floor) = match era {
        // Poles, covers held down with stones.
        Era::Paleolithic => ([2.4, 2.4, 0.0, 3.0], [2.0, 0.0, 0.0, 3.0], [0.0; 4]),
        // Posts and rods daubed with clay, under straw.
        Era::Neolithic | Era::BronzeAge | Era::IronAge => {
            ([3.0, 1.2, 3.6, 1.0], [2.4, 0.0, 0.0, 4.0], [0.0, 0.4, 1.0, 0.0])
        }
        // Dressed stone under fired tiles.
        Era::AxialAge | Era::Classical => {
            ([0.4, 5.6, 0.8, 0.0], [2.6, 0.0, 2.6, 0.0], [0.0, 1.6, 0.4, 0.0])
        }
        // A frame of oak, its panels daubed, on a foot of stone.
        Era::Medieval | Era::Renaissance => {
            ([3.6, 2.2, 2.0, 1.2], [3.0, 0.0, 1.8, 0.4], [0.4, 1.4, 0.0, 0.0])
        }
        Era::Industrial | Era::Modern => {
            ([0.8, 1.4, 5.6, 0.0], [2.4, 0.4, 1.6, 0.0], [1.2, 0.8, 0.0, 0.0])
        }
    };
    Needs { wall, roof, floor }
}

/// Everything that must be brought before `bp` can stand.
pub fn bill(bp: &Blueprint) -> Load {
    let of = needs(bp.era);
    let walls: f32 = bp
        .walls
        .values()
        .map(|w| match w {
            WallKind::Solid => 1.,
            WallKind::Window => 0.8,
            WallKind::Doorway => 0.7,
            WallKind::Arch => 0.5,
        })
        .sum();
    let ground = bp.cells.len() as f32;
    let mut sum: [f32; 4] = std::array::from_fn(|k| {
        (of.wall[k] * walls + (of.roof[k] + of.floor[k]) * ground) / 10.
    });
    for x in &bp.fixtures {
        let part: [f32; 4] = match x.kind {
            FixtureKind::Bed => [0.6, 0., 0., 0.6],
            FixtureKind::Rug => [0., 0., 0., 0.8],
            FixtureKind::Hearth => [0., 1., 0.4, 0.],
            FixtureKind::Chimney => [0., 1.5, 0.5, 0.],
            FixtureKind::PorchSteps => [0., 1., 0., 0.],
            FixtureKind::Planter | FixtureKind::Lamp => [0., 0., 0.4, 0.1],
            _ => [0.5, 0., 0., 0.],
        };
        for k in 0..4 {
            sum[k] += part[k];
        }
    }
    Load::of(sum.map(|n| n.ceil() as u32))
}
