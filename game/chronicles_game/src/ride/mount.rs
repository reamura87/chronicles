//! Getting on and off, and how somebody sits up there. The way up is a row of
//! moments, each with a place for the hips, the feet and the hands; between
//! them the body goes smoothly, and ends in the seat as it moves just then.
use super::*;

/// One moment, seen from what is mounted.
#[derive(Clone, Copy, Debug)]
pub(super) struct Key {
    pub t: f32,
    pub hip: Vec3,
    pub yaw: f32,
    /// By the side of the bones: the right one first, which is at -x.
    pub feet: [Vec3; 2],
    pub fists: [Vec3; 2],
}

impl Key {
    fn mirrored(self) -> Self {
        let m = |v: Vec3| v.with_x(-v.x);
        Self {
            hip: m(self.hip),
            yaw: -self.yaw,
            feet: [m(self.feet[1]), m(self.feet[0])],
            fists: [m(self.fists[1]), m(self.fists[0])],
            ..self
        }
    }
}

/// Somebody who gets on, off, or from one seat to another.
#[derive(Clone, Debug)]
pub(crate) struct Going {
    /// The one that is mounted or left.
    pub about: Perch,
    pub from: Option<Perch>,
    pub to: Option<Perch>,
    keys: Vec<Key>,
    pub t: f32,
    pub long: f32,
    /// Where they stand on the ground, before or afterwards.
    pub stand: Option<DVec2>,
    /// Where they were when they set off, in the scene.
    began: Option<(Vec3, f32)>,
}

impl Going {
    pub fn fresh(&self) -> bool {
        self.t == 0.
    }
}

pub(super) fn which(p: Perch) -> usize {
    match p {
        Perch::Saddle(i) | Perch::Box(i) | Perch::Inside(i) => i,
    }
}

/// What a seat is seen from.
fn frame(s: &Stable, p: Perch) -> Transform {
    match p {
        Perch::Saddle(i) => s.beasts[i].place(),
        _ => s.carts[which(p)].body,
    }
}

/// The hips are this far above what is sat on.
const SITS: f32 = 0.088;

struct Seated {
    key: Key,
    turn: Quat,
    open: f32,
    lean: f32,
    reins: bool,
}

fn seated(s: &Stable, p: Perch) -> Seated {
    match p {
        Perch::Saddle(i) => {
            let b = &s.beasts[i];
            let h = &b.horse;
            let back = h.back();
            let bare = b.gear.is_none();
            let (gait, going) = (h.gait(), h.going());
            let on = |x: f32, a: f32, b: f32| smooth((x - a) / (b - a));
            let trot = (1. - (gait - 1.).abs()).max(0.) * going;
            let canter = on(gait, 1.2, 2.) * going;
            let gallop = on(gait, 2.1, 3.) * going;
            // They rise to every other beat of the trot, and stand in the
            // stirrups at a gallop.
            let post = (TAU * h.phase()).sin().max(0.) * trot;
            let up = if bare {
                0.
            } else {
                0.060 * post + 0.022 * canter + 0.075 * gallop
            };
            let saddle = rig::SEAT - Vec3::Y * if bare { 0.030 } else { 0. };
            let hip = back.point(saddle) + Vec3::new(0., SITS + up, 0.030 * post - 0.05 * gallop);
            // The hips take up what the back does, so that the head is still.
            let turn = Quat::IDENTITY.slerp(back.turn, 0.30)
                * Quat::from_rotation_x(0.05 * post + 0.16 * gallop);
            let foot = if bare {
                Vec3::new(0.315, 0.90, 0.10)
            } else {
                tack::STIRRUP
            };
            let hang = |x: f32| back.point(Vec3::new(foot.x * x, foot.y, foot.z - 0.05 * gallop));
            let neck = (TAU * h.phase()).cos() * 0.035 * (canter + 0.4 * (1. - trot) * going);
            let hand = |x: f32| {
                let at = if bare {
                    Vec3::new(0.055, 1.70, 0.43)
                } else {
                    Vec3::new(0.075, 1.80, 0.34)
                };
                back.point(Vec3::new(
                    at.x * x,
                    at.y - 0.02 * gallop,
                    at.z + neck + 0.10 * gallop,
                ))
            };
            Seated {
                key: Key {
                    t: 1.,
                    hip,
                    yaw: 0.,
                    feet: [hang(-1.), hang(1.)],
                    fists: [hand(-1.), hand(1.)],
                },
                turn,
                open: 0.55,
                lean: 0.06 + 0.10 * trot + 0.12 * canter + 0.36 * gallop,
                reins: true,
            }
        }
        _ => {
            let c = &s.carts[which(p)];
            let places = c.kind.places();
            let drives = matches!(p, Perch::Box(_));
            let [seat, rest] = if drives { places.driver } else { places.inside };
            let hip = seat + Vec3::Y * SITS;
            let foot = |x: f32| rest + Vec3::new(0.115 * x, 0.02, 0.04 + 0.03 * x);
            let pull = if drives {
                0.02 * c.team.speed.min(4.)
            } else {
                0.
            };
            let hand = |x: f32| hip + Vec3::new(0.085 * x, 0.17, 0.37 + pull);
            Seated {
                key: Key {
                    t: 1.,
                    hip,
                    yaw: 0.,
                    feet: [foot(-1.), foot(1.)],
                    fists: [hand(-1.), hand(1.)],
                },
                turn: Quat::from_rotation_x(-0.04),
                open: 0.16,
                lean: if drives { 0.13 } else { 0.02 },
                reins: drives,
            }
        }
    }
}

/// Into the saddle from the left: the left foot into the stirrup, up, and the
/// right leg over the croup.
fn astride() -> Vec<Key> {
    let v = Vec3::new;
    let k = |t, hip, yaw: f32, right, left, hands: [Vec3; 2]| Key {
        t,
        hip,
        yaw: yaw.to_radians(),
        feet: [right, left],
        fists: hands,
    };
    let hold = [v(0.13, 1.66, -0.20), v(0.08, 1.70, 0.36)];
    let stirrup = tack::STIRRUP + v(0.02, 0., 0.);
    vec![
        k(
            0.,
            v(0.74, 0.95, -0.04),
            -90.,
            v(0.64, 0.03, -0.14),
            v(0.64, 0.03, 0.08),
            [v(0.42, 1.25, -0.24), v(0.40, 1.30, 0.20)],
        ),
        k(
            0.16,
            v(0.70, 0.96, -0.04),
            -90.,
            v(0.62, 0.03, -0.14),
            v(0.50, 0.42, 0.10),
            hold,
        ),
        k(
            0.30,
            v(0.66, 0.99, -0.04),
            -88.,
            v(0.62, 0.04, -0.14),
            stirrup,
            hold,
        ),
        k(
            0.50,
            v(0.46, 1.52, -0.06),
            -82.,
            v(0.55, 0.70, -0.22),
            stirrup,
            hold,
        ),
        k(
            0.64,
            v(0.34, 1.80, -0.10),
            -55.,
            v(0.42, 1.25, -0.62),
            stirrup,
            hold,
        ),
        k(
            0.76,
            v(0.18, 1.88, -0.08),
            -26.,
            v(0.02, 1.76, -0.78),
            stirrup,
            [v(0.02, 1.74, 0.32), v(0.08, 1.70, 0.36)],
        ),
        k(
            0.88,
            v(0.03, 1.78, -0.02),
            -8.,
            v(-0.42, 1.30, -0.34),
            stirrup,
            [v(-0.07, 1.76, 0.36), v(0.08, 1.74, 0.36)],
        ),
    ]
}

/// A way for the hips through these places, with a foot under them at each.
fn climb(points: &[(f32, Vec3, f32, f32)]) -> Vec<Key> {
    let n = points.len();
    points
        .iter()
        .enumerate()
        .map(|(i, &(t, hip, yaw, under))| {
            let across = Vec3::new(yaw.cos(), 0., -yaw.sin()) * 0.11;
            let on = Vec3::new(yaw.sin(), 0., yaw.cos());
            // One foot goes first, then the other.
            let lead = if i % 2 == 1 { 0.20 } else { 0. };
            let foot = |x: f32, up: f32, by: f32| {
                let p = hip + across * x + on * (0.09 + by);
                p.with_y(under + 0.03 + up)
            };
            let hands = |x: f32| {
                hip + across * 2.4 * x + on * 0.34 + Vec3::Y * if i + 1 < n { 0.42 } else { 0.25 }
            };
            Key {
                t,
                hip,
                yaw,
                feet: [foot(-1., 0., -0.5 * lead), foot(1., lead, lead)],
                fists: [hands(-1.), hands(1.)],
            }
        })
        .collect()
}

/// Up to a seat of a carriage from the side at `x`, 1 for the left.
fn aboard(c: &Cart, p: Perch, x: f32) -> Vec<Key> {
    let v = Vec3::new;
    let places = c.kind.places();
    let out = c.axles.track + 0.72;
    let turned = -FRAC_PI_2 * x;
    if c.kind == Carriage::Royal && matches!(p, Perch::Inside(_)) {
        let z = -1.62;
        return climb(&[
            (0., v(out * x, 0.95, z), turned, 0.),
            (0.22, v((out - 0.16) * x, 1.08, z), turned, 0.05),
            (0.42, v(0.66 * x, 1.58, z), turned, 0.70),
            (0.62, v(0.26 * x, 1.62, z), turned * 0.7, 0.93),
            (0.80, v(0.22, 1.56, z - 0.14), 0., 0.93),
        ]);
    }
    let [seat, rest] = places.driver;
    let z = rest.z - 0.16;
    climb(&[
        (0., v(out * x, 0.95, z), turned, 0.),
        (0.20, v((out - 0.14) * x, 1.10, z), turned, 0.10),
        (
            0.42,
            v((out - 0.42) * x, 1.62, z),
            turned,
            c.axles.wheels[0] + 0.25,
        ),
        (0.62, v(0.52 * x, rest.y + 0.93, z), turned * 0.6, rest.y),
        (0.80, v(seat.x, rest.y + 0.88, z - 0.10), 0., rest.y),
    ])
}

/// How far into the way on or off a stand is.
fn stand_of(keys: &[Key]) -> Vec3 {
    keys[0].hip.with_y(0.)
}

/// The way on for a perch from the nearer side.
fn on(s: &Stable, p: Perch, x: f32) -> Vec<Key> {
    match p {
        Perch::Saddle(_) if x > 0. => astride(),
        Perch::Saddle(_) => astride().into_iter().map(Key::mirrored).collect(),
        _ => aboard(&s.carts[which(p)], p, x),
    }
}

/// Which places one could get on at from here.
pub(super) fn nearest(s: &Stable, at: Vec3) -> Option<Perch> {
    let mut best: Option<(f32, Perch)> = None;
    let mut see = |p: Perch, reach: f32| {
        let f = frame(s, p);
        for x in [1., -1.] {
            let stand = f * stand_of(&on(s, p, x));
            let far = stand.xz().distance(at.xz());
            if far < reach && best.is_none_or(|b| far < b.0) {
                best = Some((far, p));
            }
        }
    };
    for (i, b) in s.beasts.iter().enumerate() {
        if b.cart.is_none() && b.horse.world(Vec3::ZERO).distance(at) < 4. {
            see(Perch::Saddle(i), 0.95);
        }
    }
    for (i, c) in s.carts.iter().enumerate() {
        if c.frame.translation.distance(at) < 7. {
            see(Perch::Box(i), 1.15);
            if c.kind == Carriage::Royal {
                see(Perch::Inside(i), 0.95);
            }
        }
    }
    best.map(|b| b.1)
}

pub(super) fn up(s: &Stable, to: Perch, at: Vec3, facing: f32) -> Going {
    let f = frame(s, to);
    let near = |x: f32| (f * stand_of(&on(s, to, x))).distance(at);
    let x = if near(1.) <= near(-1.) { 1. } else { -1. };
    Going {
        about: to,
        from: None,
        to: Some(to),
        keys: on(s, to, x),
        t: 0.,
        long: if matches!(to, Perch::Saddle(_)) {
            1.9
        } else {
            2.3
        },
        stand: None,
        began: Some((at, facing)),
    }
}

pub(super) fn down(s: &Stable, from: Perch, land: &Land) -> Option<Going> {
    let (at, yaw, scale) = match from {
        Perch::Saddle(i) => {
            let b = &s.beasts[i];
            (b.mover.at, b.mover.yaw, b.horse.size)
        }
        _ => {
            let t = s.carts[which(from)].team;
            (t.at, t.yaw, 1.)
        }
    };
    [1., -1.].into_iter().find_map(|x| {
        let keys = on(s, from, x);
        let p = stand_of(&keys) * scale;
        let stand = beside(at, yaw, p.x, p.z);
        land.open(stand).then_some(Going {
            about: from,
            from: Some(from),
            to: None,
            keys,
            t: 0.,
            long: if matches!(from, Perch::Saddle(_)) {
                1.6
            } else {
                2.0
            },
            stand: Some(stand),
            began: None,
        })
    })
}

/// From the box inside, or back.
pub(super) fn across(c: &Cart, from: Perch, to: Perch) -> Going {
    let v = Vec3::new;
    let places = c.kind.places();
    let ([seat, rest], [bench, floor]) = (places.driver, places.inside);
    let into = matches!(to, Perch::Inside(_));
    let keys = if c.kind == Carriage::Royal {
        // Along the outside and in at the door.
        climb(&[
            (0.12, v(0.30, rest.y + 0.90, rest.z - 0.2), 0.8, rest.y),
            (0.30, v(0.80, 1.90, 0.10), 1.9, 1.05),
            (0.50, v(0.98, 1.66, -0.85), 3.0, 0.72),
            (0.66, v(0.86, 1.62, -1.60), 4.4, 0.70),
            (0.80, v(0.34, 1.60, -1.62), 5.6, 0.93),
            (0.90, v(0.24, 1.52, -1.80), TAU, 0.93),
        ])
    } else {
        // Over the seat and back under the cover.
        climb(&[
            (0.16, v(seat.x, rest.y + 0.86, rest.z - 0.24), 0.3, rest.y),
            (0.36, v(-0.10, seat.y + 0.36, seat.z), 0.5, seat.y),
            (0.60, v(-0.10, floor.y + 0.60, -0.48), 0.3, floor.y),
            (
                0.82,
                v(bench.x, floor.y + 0.58, bench.z + 0.34),
                0.,
                floor.y,
            ),
        ])
    };
    let keys = if into {
        keys
    } else {
        keys.into_iter()
            .rev()
            .map(|k| Key {
                t: 1. - k.t,
                yaw: if c.kind == Carriage::Royal {
                    k.yaw - TAU
                } else {
                    k.yaw
                },
                ..k
            })
            .collect()
    };
    Going {
        about: to,
        from: Some(from),
        to: Some(to),
        keys,
        t: 0.,
        long: if c.kind == Carriage::Royal { 3.6 } else { 2.4 },
        stand: None,
        began: None,
    }
}

/// Through all moments without a corner.
fn through(keys: &[Key], t: f32) -> Key {
    let i = keys.partition_point(|k| k.t <= t).clamp(1, keys.len() - 1);
    let (a, b) = (keys[i - 1], keys[i]);
    let (z, c) = (keys[i.saturating_sub(2)], keys[(i + 1).min(keys.len() - 1)]);
    let long = (b.t - a.t).max(1e-4);
    let u = ((t - a.t) / long).clamp(0., 1.);
    let (u2, u3) = (u * u, u * u * u);
    let w = [
        2. * u3 - 3. * u2 + 1.,
        u3 - 2. * u2 + u,
        3. * u2 - 2. * u3,
        u3 - u2,
    ];
    let line = |f: &dyn Fn(&Key) -> Vec3| {
        let slope = |p: &Key, q: &Key| (f(q) - f(p)) / (q.t - p.t).max(1e-4) * long;
        let first = if i == 1 { Vec3::ZERO } else { slope(&z, &b) };
        let last = if i + 1 == keys.len() {
            Vec3::ZERO
        } else {
            slope(&a, &c)
        };
        f(&a) * w[0] + first * w[1] + f(&b) * w[2] + last * w[3]
    };
    Key {
        t,
        hip: line(&|k| k.hip),
        yaw: line(&|k| Vec3::X * k.yaw).x,
        feet: [0, 1].map(|j| line(&|k| k.feet[j])),
        fists: [0, 1].map(|j| line(&|k| k.fists[j])),
    }
}

/// Where somebody is on their way, or in their seat, in the scene.
struct Now {
    root: Vec3,
    facing: f32,
    key: Key,
    turn: Quat,
    much: f32,
    open: f32,
    lean: f32,
    reins: bool,
    /// How far up they are.
    up: f32,
}

fn now(s: &Stable, control: &direct::Control) -> Option<Now> {
    let place = |p: Perch| {
        let f = frame(s, p);
        let seat = seated(s, p);
        (f, seat)
    };
    let Some(g) = &s.going else {
        let (f, q) = place(s.on?);
        let facing = heading(&f);
        return Some(Now {
            root: f.translation,
            facing,
            key: moved(&f, q.key),
            turn: Quat::from_rotation_y(-facing) * f.rotation * q.turn,
            much: 1.,
            open: q.open,
            lean: q.lean,
            reins: q.reins,
            up: 1.,
        });
    };
    let (f, _) = place(g.about);
    // Off is on, the other way round.
    let off = g.to.is_none();
    let t = if off { 1. - g.t } else { g.t };
    let seat = seated(s, if off { g.about } else { g.to? });
    let mut keys = Vec::with_capacity(g.keys.len() + 2);
    if let Some(from) = g.from.filter(|_| !off) {
        keys.push(Key {
            t: 0.,
            yaw: if g.keys.last()?.yaw < -3. {
                0.
            } else {
                seated(s, from).key.yaw
            },
            ..seated(s, from).key
        });
    }
    keys.extend_from_slice(&g.keys);
    let last = g.keys.last()?.yaw;
    keys.push(Key {
        t: 1.,
        yaw: (last / TAU).round() * TAU,
        ..seat.key
    });
    let key = moved(&f, through(&keys, t));
    let ends = smooth((t - 0.72) / 0.28);
    let still = g.from.is_some() && !off;
    let much = if still { 1. } else { smooth(t / 0.17) };
    let facing = heading(&f) + key.yaw;
    // The feet leave the ground only when the seat has them.
    let foot = f * stand_of(&g.keys);
    let foot = foot.with_y(control.ground_y(foot.x, foot.z));
    let (from, turned) = g.began.unwrap_or((foot, facing));
    let root = if still {
        f.translation
    } else {
        let at = from.lerp(foot, smooth(t / 0.17));
        at.lerp(f.translation, smooth((t - 0.2) / 0.6))
    };
    let facing = turned + round(turned, facing) * smooth(t / 0.17);
    let low = still
        && !matches!(g.about, Perch::Saddle(_))
        && s.carts[which(g.about)].kind != Carriage::Royal;
    let lean = if low {
        // Under the canvas they have to stoop.
        0.12 + 0.75 * smooth(t / 0.3)
    } else if still {
        0.12
    } else {
        0.30 * (std::f32::consts::PI * t).sin()
    };
    Some(Now {
        root,
        facing,
        key,
        turn: Quat::from_rotation_y(-facing)
            * Quat::from_rotation_y(heading(&f) + key.yaw)
            * Quat::from_rotation_x(0.10 * (1. - ends)).slerp(seat.turn, ends),
        much,
        open: 0.25 + (seat.open - 0.25) * ends,
        lean: lean + (seat.lean - lean) * ends,
        reins: ends > 0.5 && seat.reins,
        up: if still { 1. } else { smooth(t) },
    })
}

fn heading(f: &Transform) -> f32 {
    let v = f.rotation * Vec3::Z;
    v.x.atan2(v.z)
}

fn moved(f: &Transform, k: Key) -> Key {
    Key {
        hip: *f * k.hip,
        feet: k.feet.map(|p| *f * p),
        fists: k.fists.map(|p| *f * p),
        ..k
    }
}

/// Where the hands are that hold the reins, in the scene.
pub(super) fn fists(s: &Stable) -> Option<[Vec3; 2]> {
    let p = s.on.filter(|_| s.going.is_none())?;
    Some(moved(&frame(s, p), seated(s, p).key).fists)
}

pub(super) fn rider(s: &Stable, control: &direct::Control, size: f32, dt: f32) -> Option<Rider> {
    let n = now(s, control)?;
    let back = Quat::from_rotation_y(-n.facing);
    let own = |p: Vec3| back * (p - n.root) / size;
    let about = s.on.or(s.going.as_ref().map(|g| g.about))?;
    let beast = match about {
        Perch::Saddle(i) => i,
        p => s.carts[which(p)].pair[0],
    };
    let holds = !matches!(s.on, Some(Perch::Inside(_))) || s.going.is_some();
    let holds = holds && n.much > 0.6;
    let fists = n.key.fists.map(|p| holds.then(|| own(p)));
    let hip = own(n.key.hip);
    let (lift, far) = match about {
        Perch::Saddle(_) => (0.62, 3.2),
        Perch::Box(_) => (0.95, 6.0),
        Perch::Inside(_) => (0.9, 5.5),
    };
    let rate = 1. - (-3.5 * dt).exp();
    let had = control.rides.map_or([0.; 2], |r| [r.lift, r.far]);
    Some(Rider {
        root: n.root,
        facing: round(0., n.facing),
        seat: Seat {
            at: hip,
            turn: n.turn,
            feet: n.key.feet.map(own),
            open: n.open,
            fists,
            reins: n.reins,
            lean: n.lean,
            much: [n.much; 2],
        },
        lift: had[0] + (lift * n.up - had[0]) * rate,
        far: had[1] + (far * n.up - had[1]) * rate,
        wind: s.beasts[beast].wind,
    })
}
