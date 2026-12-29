//! Draws the horse to a picture without a graphics card, to judge its build.
//! `look OUT.ppm VIEW...` with a view of `yaw,pitch,x,y,z,width`.
use chronicles_horse::{coat, flesh::*, gait, hair, shape::*};
use glam::Vec3;

const W: usize = 480;
const H: usize = 400;

pub struct Picture {
    pub rgb: Vec<Vec3>,
    pub deep: Vec<f32>,
}

fn draw(at: &[Vec3], normal: &[Vec3], tint: &[Vec3], faces: &[u32], v: &[f32], pic: &mut Picture) {
    let (sy, cy) = v[0].to_radians().sin_cos();
    let (sp, cp) = v[1].to_radians().sin_cos();
    let back = Vec3::new(sy * cp, sp, cy * cp);
    let right = Vec3::new(cy, 0., -sy);
    let up = back.cross(right);
    let mid = Vec3::new(v[2], v[3], v[4]);
    let k = W as f32 / v[5];
    let light = (right * -0.45 + up * 0.75 + back * 0.55).normalize();
    let fill = (right * 0.8 + up * 0.1 + back * 0.4).normalize();
    let p: Vec<Vec3> = at
        .iter()
        .map(|a| {
            let q = *a - mid;
            Vec3::new(
                W as f32 * 0.5 + q.dot(right) * k,
                H as f32 * 0.5 - q.dot(up) * k,
                q.dot(back),
            )
        })
        .collect();
    for f in faces.chunks_exact(3) {
        let [a, b, c] = [f[0], f[1], f[2]].map(|i| p[i as usize]);
        let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        if area >= -1e-6 {
            continue;
        }
        let (x0, x1) = (
            a.x.min(b.x).min(c.x).max(0.) as usize,
            a.x.max(b.x).max(c.x).min(W as f32 - 1.) as isize,
        );
        let (y0, y1) = (
            a.y.min(b.y).min(c.y).max(0.) as usize,
            a.y.max(b.y).max(c.y).min(H as f32 - 1.) as isize,
        );
        for y in y0 as isize..=y1 {
            for x in x0 as isize..=x1 {
                let q = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.);
                let e = |a: Vec3, b: Vec3| {
                    ((b.x - a.x) * (q.y - a.y) - (q.x - a.x) * (b.y - a.y)) / area
                };
                let (u, v, w) = (e(b, c), e(c, a), e(a, b));
                if u < 0. || v < 0. || w < 0. {
                    continue;
                }
                let z = a.z * u + b.z * v + c.z * w;
                let i = y as usize * W + x as usize;
                if z <= pic.deep[i] {
                    continue;
                }
                pic.deep[i] = z;
                let mix =
                    |s: &[Vec3]| s[f[0] as usize] * u + s[f[1] as usize] * v + s[f[2] as usize] * w;
                let n = mix(normal).normalize_or(Vec3::Y);
                let l =
                    n.dot(light).max(0.) * 0.95 + n.dot(fill).max(0.) * 0.22 + 0.16 + 0.10 * n.y;
                let s = n.dot((light + back).normalize()).max(0.).powf(28.) * 0.16;
                pic.rgb[i] = mix(tint) * l + s;
            }
        }
    }
}

fn more(flesh: &Flesh, horse: &mut Shape) {
    use chronicles_horse::tack::*;
    let gear = match std::env::var("TACK").as_deref() {
        Ok("harness") => Gear::Harness,
        Ok("state") => Gear::State,
        _ => Gear::Saddle,
    };
    horse.join(&make(flesh, gear));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let now = std::time::Instant::now();
    let flesh = Flesh::new();
    let coarse = std::env::var("COARSE")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or(1.);
    let body = flesh.skin(coarse);
    eprintln!(
        "{} corners, {} faces, {:?}",
        body.points.len(),
        body.faces.len() / 3,
        now.elapsed()
    );
    let coat = match std::env::var("COAT").as_deref() {
        Ok("black") => coat::Coat::Black,
        Ok("white") => coat::Coat::White,
        Ok("chestnut") => coat::Coat::Chestnut,
        Ok("dapple") => coat::Coat::Dapple,
        _ => coat::Coat::Bay,
    };
    let mut horse = coat.dress(&body, 28);
    horse.join(&hair::grow(&flesh, coat, 1.));
    if std::env::var_os("TACK").is_some() {
        more(&flesh, &mut horse);
    }
    let still = horse.clone();
    // SPEED,FROM,STEP poses it on the move, one moment for every view.
    let moves: Option<Vec<f32>> = std::env::var("GAIT")
        .ok()
        .map(|g| g.split(',').map(|x| x.parse().expect("a number")).collect());
    let mut rides = gait::Horse::new(3, 1.);
    let mut ask = gait::Ask::default();
    let mut t = 0.;
    eprintln!("{} corners in all, {:?}", horse.at.len(), now.elapsed());
    let views: Vec<Vec<f32>> = args[1..]
        .iter()
        .map(|v| v.split(',').map(|x| x.parse().expect("a number")).collect())
        .collect();
    let mut out = format!("P6\n{} {}\n255\n", W * views.len(), H).into_bytes();
    let pics: Vec<Picture> = views
        .iter()
        .enumerate()
        .map(|(i, v)| {
            if let Some(m) = &moves {
                while t < m[1] + m[2] * i as f32 {
                    t += 1. / 60.;
                    ask.speed += (m[0] - ask.speed).clamp(-0.1, 0.1);
                    let f = |i: usize| m.get(i).copied().unwrap_or(0.);
                    (ask.rear, ask.graze, ask.turn, ask.call) = (f(3), f(4), f(5), f(6));
                    rides.step(1. / 60., ask, &|_, _| 0.);
                    ask.at.z += ask.speed / 60.;
                }
                ask.at.z = 0.;
                horse = still.clone();
                for i in 0..horse.at.len() {
                    let (p, n) = (Vec3::from(still.at[i]), Vec3::from(still.normal[i]));
                    let (mut q, mut m) = (Vec3::ZERO, Vec3::ZERO);
                    for (b, w) in still.bones[i].iter().zip(still.shares[i]) {
                        let b = rides.pose.0[*b as usize];
                        q += b.point(p) * w;
                        m += b.turn * n * w;
                    }
                    (horse.at[i], horse.normal[i]) = (q.into(), m.into());
                }
            }
            let mut pic = Picture {
                rgb: vec![Vec3::new(0.62, 0.68, 0.74); W * H],
                deep: vec![f32::MIN; W * H],
            };
            let v3 = |a: &[[f32; 3]]| a.iter().map(|a| Vec3::from(*a)).collect::<Vec<_>>();
            let t: Vec<_> = horse
                .tint
                .iter()
                .map(|t| Vec3::new(t[0], t[1], t[2]) * (0.35 + 0.65 * t[3]))
                .collect();
            draw(
                &v3(&horse.at),
                &v3(&horse.normal),
                &t,
                &horse.faces,
                v,
                &mut pic,
            );
            pic
        })
        .collect();
    for y in 0..H {
        for p in &pics {
            for x in 0..W {
                let c = p.rgb[y * W + x].clamp(Vec3::ZERO, Vec3::ONE).powf(1. / 2.2) * 255.;
                out.extend([c.x as u8, c.y as u8, c.z as u8]);
            }
        }
    }
    std::fs::write(&args[0], out).expect("the picture is written");
}
