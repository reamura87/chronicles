//! The signs on a builder's plan, drawn with a pen: each is a few lines on a
//! square of 32, turned into a picture when the game starts.
use super::draft::{Handle as Knob, Tool};
use super::*;
use bevy::render::{
    render_asset::RenderAssetUsages,
    render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const SIDE: usize = 64;

#[derive(Clone, Copy)]
enum Pen {
    /// A line, a frame, a ring, a part of a ring, and a filled square.
    L(f32, f32, f32, f32),
    R(f32, f32, f32, f32),
    O(f32, f32, f32),
    A(f32, f32, f32, f32, f32),
    F(f32, f32, f32, f32),
}
use Pen::*;

fn off(p: Vec2, pen: Pen) -> f32 {
    let line = |a: Vec2, b: Vec2| {
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0., 1.);
        p.distance(a + ab * t)
    };
    match pen {
        L(a, b, c, d) => line(Vec2::new(a, b), Vec2::new(c, d)),
        R(a, b, c, d) => {
            let (mid, half) = (Vec2::new(a + c, b + d) * 0.5, Vec2::new(c - a, d - b) * 0.5);
            let q = (p - mid).abs() - half;
            (q.max(Vec2::ZERO).length() + q.max_element().min(0.)).abs()
        }
        F(a, b, c, d) => {
            let (mid, half) = (Vec2::new(a + c, b + d) * 0.5, Vec2::new(c - a, d - b) * 0.5);
            let q = (p - mid).abs() - half;
            q.max(Vec2::ZERO).length() + q.max_element().min(0.) + 0.9
        }
        O(x, y, r) => (p.distance(Vec2::new(x, y)) - r).abs(),
        A(x, y, r, from, to) => {
            let q = p - Vec2::new(x, y);
            let a = q.y.atan2(q.x).to_degrees().rem_euclid(360.);
            if (from..=to).contains(&a) || (from..=to).contains(&(a + 360.)) {
                (q.length() - r).abs()
            } else {
                let end = |a: f32| Vec2::new(x, y) + Vec2::from_angle(a.to_radians()) * r;
                p.distance(end(from)).min(p.distance(end(to)))
            }
        }
    }
}

fn paint(pens: &[Pen]) -> Vec<u8> {
    let scale = 32. / SIDE as f32;
    (0..SIDE * SIDE)
        .flat_map(|k| {
            let p = Vec2::new((k % SIDE) as f32 + 0.5, (k / SIDE) as f32 + 0.5) * scale;
            let d = pens.iter().map(|&s| off(p, s)).fold(99., f32::min);
            let ink = ((1.35 - d) / scale + 0.5).clamp(0., 1.);
            [255, 255, 255, (ink * 255.) as u8]
        })
        .collect()
}

pub(super) fn image(pens: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pens,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

pub(super) fn tool(t: Tool) -> Vec<u8> {
    use FixtureKind as K;
    paint(match t {
        Tool::Room(r) => match r {
            RoomKind::Hall => &[
                R(4., 4., 28., 28.),
                R(10., 12., 22., 20.),
                L(12., 8., 20., 8.),
                L(12., 24., 20., 24.),
            ],
            RoomKind::Bedroom => &[
                R(4., 4., 28., 28.),
                R(9., 8., 23., 24.),
                L(9., 13., 23., 13.),
            ],
            RoomKind::Kitchen => &[
                R(4., 4., 28., 28.),
                O(16., 17., 6.),
                L(16., 8., 16., 20.),
                L(12., 11., 12., 14.),
                L(20., 11., 20., 14.),
            ],
            RoomKind::Study => &[
                R(4., 4., 28., 28.),
                L(16., 11., 16., 23.),
                L(16., 11., 9., 9.),
                L(16., 11., 23., 9.),
                L(9., 9., 9., 21.),
                L(23., 9., 23., 21.),
                L(9., 21., 16., 23.),
                L(23., 21., 16., 23.),
            ],
            RoomKind::Storage => &[
                R(4., 4., 28., 28.),
                R(9., 12., 23., 23.),
                L(9., 12., 23., 23.),
                L(23., 12., 9., 23.),
            ],
            RoomKind::Porch => &[
                L(4., 4., 28., 4.),
                L(4., 4., 4., 26.),
                L(28., 4., 28., 26.),
                L(9., 12., 9., 26.),
                L(16., 12., 16., 26.),
                L(23., 12., 23., 26.),
                L(4., 12., 28., 12.),
            ],
        },
        Tool::Wall => &[
            L(3., 13., 29., 13.),
            L(3., 19., 29., 19.),
            L(3., 13., 3., 19.),
            L(29., 13., 29., 19.),
            L(9., 19., 13., 13.),
            L(18., 19., 22., 13.),
        ],
        Tool::Door => &[
            L(2., 25., 7., 25.),
            L(26., 25., 30., 25.),
            L(7., 25., 7., 6.),
            A(7., 25., 19., 270., 360.),
        ],
        Tool::Window => &[
            R(6., 5., 26., 27.),
            L(16., 5., 16., 27.),
            L(6., 16., 26., 16.),
        ],
        Tool::Arch => &[
            A(16., 14., 8., 180., 360.),
            L(8., 14., 8., 28.),
            L(24., 14., 24., 28.),
            L(3., 28., 8., 28.),
            L(24., 28., 29., 28.),
        ],
        Tool::Thing(kind) => match kind {
            K::Bed => &[
                R(8., 4., 24., 28.),
                R(11., 7., 21., 12.),
                L(8., 16., 24., 16.),
            ],
            K::Table => &[
                R(5., 10., 27., 22.),
                L(9., 22., 9., 27.),
                L(23., 22., 23., 27.),
            ],
            K::Chair => &[
                L(10., 4., 10., 28.),
                L(10., 17., 22., 17.),
                L(22., 17., 22., 28.),
                L(10., 5., 12., 5.),
            ],
            K::Hearth => &[
                A(16., 19., 7., 0., 180.),
                L(9., 19., 16., 5.),
                L(23., 19., 16., 5.),
                L(16., 14., 16., 22.),
                L(6., 28., 26., 28.),
            ],
            K::Desk => &[
                L(4., 12., 28., 12.),
                L(7., 12., 7., 27.),
                L(25., 12., 25., 27.),
                R(16., 12., 25., 19.),
                L(9., 12., 14., 5.),
            ],
            K::Shelf => &[
                R(6., 4., 26., 28.),
                L(6., 12., 26., 12.),
                L(6., 20., 26., 20.),
                L(11., 6., 11., 12.),
                L(15., 7., 15., 12.),
                L(20., 14., 20., 20.),
            ],
            K::Rug => &[
                R(5., 9., 27., 23.),
                R(9., 12., 23., 20.),
                L(5., 9., 5., 26.),
                L(27., 9., 27., 26.),
            ],
            K::Lamp => &[
                O(16., 13., 5.),
                L(16., 18., 16., 25.),
                L(11., 27., 21., 27.),
                L(16., 3., 16., 5.),
                L(6., 13., 8., 13.),
                L(24., 13., 26., 13.),
            ],
            K::Chest => &[
                R(5., 14., 27., 26.),
                A(16., 14., 11., 180., 360.),
                R(14., 14., 18., 19.),
            ],
            K::PorchSteps => &[
                L(4., 27., 4., 21.),
                L(4., 21., 12., 21.),
                L(12., 21., 12., 14.),
                L(12., 14., 20., 14.),
                L(20., 14., 20., 7.),
                L(20., 7., 28., 7.),
            ],
            K::Lantern => &[
                R(11., 10., 21., 22.),
                L(9., 10., 23., 10.),
                L(11., 10., 16., 4.),
                L(21., 10., 16., 4.),
                L(16., 14., 16., 18.),
                L(16., 22., 16., 29.),
            ],
            K::Planter => &[
                L(8., 18., 24., 18.),
                L(8., 18., 11., 28.),
                L(24., 18., 21., 28.),
                L(11., 28., 21., 28.),
                L(16., 18., 16., 6.),
                A(12., 9., 5., 0., 120.),
                A(20., 9., 5., 60., 180.),
            ],
            K::Bench => &[
                L(4., 15., 28., 15.),
                L(4., 18., 28., 18.),
                L(8., 18., 8., 26.),
                L(24., 18., 24., 26.),
            ],
            K::Chimney => &[
                R(10., 10., 22., 28.),
                L(8., 10., 24., 10.),
                L(10., 16., 22., 16.),
                L(10., 22., 22., 22.),
                A(17., 5., 3., 90., 270.),
            ],
        },
        Tool::Post => &[
            R(12., 7., 20., 25.),
            R(6., 4., 26., 7.),
            R(7., 25., 25., 28.),
            L(7., 7., 12., 14.),
            L(25., 7., 20., 14.),
        ],
        Tool::Guard => &[
            L(4., 9., 28., 9.),
            L(4., 23., 28., 23.),
            L(5., 4., 5., 28.),
            L(27., 4., 27., 28.),
            L(12., 9., 12., 23.),
            L(20., 9., 20., 23.),
        ],
        Tool::Stair(chronicles_build::storeys::StairShape::L, _) => &[
            R(4., 4., 14., 28.),
            R(14., 4., 28., 14.),
            L(4., 16., 14., 16.),
            L(4., 22., 14., 22.),
            L(21., 4., 21., 14.),
        ],
        Tool::Stair(chronicles_build::storeys::StairShape::U, _) => &[
            R(4., 4., 28., 12.),
            R(4., 12., 13., 28.),
            R(19., 12., 28., 28.),
            L(4., 20., 13., 20.),
            L(19., 20., 28., 20.),
        ],
        Tool::Stair(..) => &[
            L(3., 27., 3., 21.),
            L(3., 21., 11., 21.),
            L(11., 21., 11., 13.),
            L(11., 13., 19., 13.),
            L(19., 13., 19., 5.),
            L(19., 5., 28., 5.),
            L(3., 27., 28., 27.),
            L(28., 27., 28., 5.),
        ],
        Tool::Erase => &[L(6., 6., 26., 26.), L(26., 6., 6., 26.)],
        Tool::Move => &[
            L(16., 3., 16., 29.),
            L(3., 16., 29., 16.),
            L(16., 3., 12., 7.),
            L(16., 3., 20., 7.),
            L(16., 29., 12., 25.),
            L(16., 29., 20., 25.),
            L(3., 16., 7., 12.),
            L(3., 16., 7., 20.),
            L(29., 16., 25., 12.),
            L(29., 16., 25., 20.),
        ],
    })
}

pub(super) fn knob(k: Knob) -> Vec<u8> {
    paint(match k {
        Knob::Undo => &[
            A(16., 18., 9., 180., 400.),
            L(7., 18., 3., 12.),
            L(7., 18., 13., 14.),
        ],
        Knob::Redo => &[
            A(16., 18., 9., 140., 360.),
            L(25., 18., 29., 12.),
            L(25., 18., 19., 14.),
        ],
        Knob::Roof => &[
            L(3., 17., 16., 5.),
            L(29., 17., 16., 5.),
            R(8., 17., 24., 28.),
        ],
        Knob::Turn => &[
            A(16., 16., 10., 300., 570.),
            L(21., 7.4, 14., 5.),
            L(21., 7.4, 18., 14.),
        ],
        Knob::New => &[
            R(6., 6., 26., 26.),
            F(10., 10., 12.5, 12.5),
            F(19.5, 10., 22., 12.5),
            F(14.8, 14.8, 17.2, 17.2),
            F(10., 19.5, 12.5, 22.),
            F(19.5, 19.5, 22., 22.),
        ],
        Knob::Tidy => &[
            L(5., 27., 20., 12.),
            L(23., 4., 23., 12.),
            L(19., 8., 27., 8.),
            L(10., 5., 10., 11.),
            L(7., 8., 13., 8.),
            L(26., 17., 26., 23.),
            L(23., 20., 29., 20.),
        ],
        Knob::Idea => &[
            A(16., 12., 8., 130., 410.),
            L(11., 19., 12., 24.),
            L(21., 19., 20., 24.),
            L(12., 24., 20., 24.),
            L(13., 28., 19., 28.),
        ],
        Knob::Clear => &[
            R(8., 9., 24., 28.),
            L(5., 9., 27., 9.),
            L(12., 5., 20., 5.),
            L(13., 14., 13., 23.),
            L(19., 14., 19., 23.),
        ],
        Knob::Stake => &[
            L(8., 6., 8., 28.),
            L(24., 6., 24., 28.),
            L(8., 12., 24., 12.),
            L(8., 6., 5., 10.),
            L(24., 6., 27., 10.),
            L(12., 20., 15., 24.),
            L(15., 24., 21., 17.),
        ],
        Knob::Close => &[L(8., 8., 24., 24.), L(24., 8., 8., 24.)],
        Knob::Less => &[L(19., 8., 11., 16.), L(11., 16., 19., 24.)],
        Knob::More => &[L(13., 8., 21., 16.), L(21., 16., 13., 24.)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sign_on_the_plan_is_one_of_its_own() {
        let all: Vec<_> = Tool::every().map(tool).chain(Knob::ALL.map(knob)).collect();
        for (k, a) in all.iter().enumerate() {
            let ink = a.chunks(4).filter(|p| p[3] > 128).count();
            assert!((120..2600).contains(&ink), "sign {k} has {ink} dots");
            assert!(all[..k].iter().all(|b| b != a), "sign {k} is there twice");
        }
    }
}
