//! The two runs and the level corner between them use the same cells
//! and riser count as the floor sampler in chronicles_build.
use super::*;
use chronicles_build::{WallAxis, WallEdge};

fn rail(k: &mut Kit, site: &mesh::Site, a: Vec3, b: Vec3) {
    let tone = site.wood(670);
    for j in 0..=if k.fine { 4 } else { 1 } {
        let p = a.lerp(b, if k.fine { j as f32 / 4. } else { j as f32 });
        k.beam(
            p - Vec3::Y * 0.12,
            p + Vec3::Y * 0.88,
            0.054,
            0.054,
            b - a,
            Timber,
            tone,
        );
    }
    let lift = Vec3::Y * 0.88;
    k.beam(a + lift, b + lift, 0.075, 0.07, Vec3::Y, Timber, tone);
}
fn edge(e: WallEdge, y: f32) -> (Vec3, Vec3) {
    let p = Vec3::new(f32::from(e.x), y, f32::from(e.z));
    (
        p,
        p + if e.axis == WallAxis::Horizontal {
            Vec3::X
        } else {
            Vec3::Z
        },
    )
}
pub(super) fn stairs(k: &mut Kit, site: &mesh::Site, f: &Flight, continues: bool) {
    let floor = site.f.floor;
    let rise = site.bp.rise();
    let n = RISERS / 2;
    let h = rise / RISERS as f32;
    let run = 2. / n as f32;
    let wood = site.wood(660);
    for (j, ((x, z), dir)) in f.runs().into_iter().enumerate() {
        let (dx, dz) = dir.step();
        let along = Vec3::new(f32::from(dx), 0., f32::from(dz));
        let right = along.cross(Vec3::Y);
        let start = Vec3::new(
            f32::from(x) + 0.5,
            floor + rise * 0.5 * j as f32,
            f32::from(z) + 0.5,
        ) - along * 0.5;
        for i in 0..n {
            let a = start + along * (run * i as f32) + Vec3::Y * (h * (i + 1) as f32 - 0.022);
            k.beam(
                a - along * 0.01,
                a + along * run,
                0.98,
                0.044,
                Vec3::Y,
                Timber,
                site.wood(i + 640),
            );
            let front = a - Vec3::Y * h * 0.5;
            k.beam(
                front - right * 0.48,
                front + right * 0.48,
                0.03,
                h,
                Vec3::Y,
                Timber,
                wood,
            );
        }
        for side in [-0.46, 0.46] {
            let a = start + right * side;
            let b = a + along * 2. + Vec3::Y * rise * 0.5;
            k.beam(
                a - Vec3::Y * 0.06,
                b - Vec3::Y * 0.06,
                0.08,
                0.22,
                Vec3::Y,
                Timber,
                wood,
            );
            rail(k, site, a, b);
        }
    }
    let cells = f.cells();
    let landing = &cells[2..cells.len() - 2];
    let y = floor + rise * 0.5;
    for &(x, z) in landing {
        let p = Vec3::new(f32::from(x), y - 0.16, f32::from(z));
        k.block(p, p + Vec3::new(1., 0.16, 1.), Timber, wood);
    }
    f.guards(true, true, |e, _| {
        if e.neighbors().iter().any(|c| landing.contains(c)) {
            let (a, b) = edge(e, y);
            rail(k, site, a, b);
        }
    });
    if !continues {
        // Close the underside when no run arrives here from below.
        let [_, exit] = f.accesses();
        f.guards(false, true, |e, _| {
            if e.neighbors().contains(&exit) {
                let (a, b) = edge(e, floor);
                rail(k, site, a, b);
            }
        });
    }
}
pub(super) fn well(k: &mut Kit, site: &mesh::Site, f: &Flight, up: &Blueprint, last: bool) {
    f.guards(true, !last, |e, divider| {
        if divider || up.gap_at(e) {
            return;
        }
        let (a, b) = edge(e, site.f.floor);
        k.beam(
            a - Vec3::Y * 0.085,
            b - Vec3::Y * 0.085,
            0.10,
            0.17,
            Vec3::Y,
            Timber,
            site.wood(690),
        );
        rail(k, site, a, b);
    });
}
