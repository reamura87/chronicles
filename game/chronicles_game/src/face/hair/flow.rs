//! Hair of somebody's own design. Its locks grow along the parting and flow
//! over the head on curves of their own, as long, as layered and as wild as
//! a dozen measures say, so that no two heads need to share a cut.
use super::*;

/// Shorn higher than this, nothing is left long on top either.
const BUZZ: f32 = 0.95;

/// The measures of a design, from 0 to 1 but where it is said.
#[derive(Clone, Copy)]
pub(super) struct Design {
    /// Where the hair is parted, from -1 to 1.
    pub part: f32,
    pub fringe: f32,
    pub sweep: f32,
    /// How far the hair before the ears and that at the back hang below the
    /// eyes, in millimetres.
    pub sides: f32,
    pub back: f32,
    pub layers: f32,
    pub wave: f32,
    /// Ends that turn in are below 0, and those that turn out above.
    pub flick: f32,
    pub stand: f32,
    pub clump: f32,
    pub loose: f32,
    pub tie: usize,
    /// How high the sides are shorn, how tight it curls, and how far what
    /// grows in front is combed back.
    pub shorn: f32,
    pub curl: f32,
    pub slick: f32,
}

/// The way of a lock over the head: from its root past `bow` to where it
/// leaves the head, all of them directions from the middle of the head.
#[derive(Clone, Copy, Default)]
pub(super) struct Path {
    pub root: Vec3,
    pub bow: Vec3,
    pub leave: Vec3,
    /// How long that way is, as an angle.
    pub over: f32,
    /// How far it hangs from there on, in millimetres.
    pub hang: f32,
    /// How far the tip turns out, in millimetres.
    pub flick: f32,
    /// How far it goes on to the side while it hangs.
    pub drift: f32,
    /// Combed up with the rest when only half of it is tied.
    pub high: bool,
    /// How near the skin it keeps, 1 for a lock along the hairline.
    pub close: f32,
    /// It grows among the others and not at the parting.
    pub among: bool,
    /// How dark it lies under the others.
    pub shade: f32,
    /// Combed back: it comes out of the skin or from under others slowly.
    pub hairline: bool,
}

fn dir(a: f32, bend: f32) -> Vec3 {
    let (r, h) = bend.sin_cos();
    Vec3::new(a.sin() * r, h, a.cos() * r)
}

impl Path {
    fn new(root: Vec3, [end, arc]: [f32; 2], hang: f32) -> Self {
        let leave = dir(end, arc);
        // It comes down at last, whichever way it set out.
        let bow = (root + leave).normalize_or(leave) + dir(end, 0.45 * arc);
        let mut path = Self {
            root,
            bow: bow.normalize_or(Vec3::Y),
            leave,
            hang,
            shade: 1.,
            ..default()
        };
        path.measure();
        path
    }

    fn measure(&mut self) {
        const PARTS: usize = 6;
        self.over = (0..PARTS)
            .map(|i| {
                let at = |i: usize| self.over(i as f32 / PARTS as f32);
                at(i).angle_between(at(i + 1))
            })
            .sum::<f32>()
            .max(0.05);
    }

    fn over(&self, t: f32) -> Vec3 {
        let a = self.root.lerp(self.bow, t);
        a.lerp(self.bow.lerp(self.leave, t), t)
            .normalize_or(Vec3::Y)
    }

    /// All of its length, as an angle.
    pub fn long(&self) -> f32 {
        self.over + self.hang / 118.
    }
}

/// How far down the hair on the head goes, without the unevenness of its edge.
fn hairline(a: f32) -> f32 {
    1.21 + 0.49 * ramp((a.abs() - 0.40) / 0.98) + 0.62 * ramp((a.abs() - 1.15) / 1.05)
}

impl Design {
    pub fn new(p: Profile) -> Self {
        let own = p.design();
        let [shorn, curl, slick] = p.trim();
        let v = |i: usize| f32::from(own[i - profile::PARTING]) / 100.;
        let value = |i: usize| 2. * v(i) - 1.;
        let long = 1. + p.value(profile::LENGTH) * 0.32;
        Self {
            part: value(profile::PARTING),
            fringe: v(profile::FRINGE),
            sweep: v(profile::SWEEP),
            sides: (-14. + 384. * v(profile::SIDES).powf(1.15)) * long,
            back: profile::hangs(own[profile::BACK - profile::PARTING]) * long,
            layers: v(profile::LAYERS),
            wave: v(profile::WAVE),
            flick: value(profile::FLICK),
            stand: v(profile::STAND),
            clump: v(profile::CLUMP),
            loose: v(profile::LOOSE),
            tie: profile::choice(own[profile::TIE - profile::PARTING], profile::TIES.len()),
            shorn,
            curl,
            slick,
        }
    }

    /// How far down from the top of the head, as an angle, it is long at `a`
    /// round the head. What is under it is shorn.
    pub fn line(&self, a: f32) -> f32 {
        if self.shorn <= 0. {
            return PI;
        }
        let side = 1.62 - 0.94 * self.shorn;
        // In front it ends at the hairline, and a crest runs down the nape.
        if self.shorn > BUZZ {
            return side;
        }
        let front = ramp((0.86 - a.abs()) / 0.22);
        let crest = ramp((a.abs() - 2.78) / 0.18) * f32::from(self.shorn > 0.7);
        side + (PI - side) * front.max(crest)
    }

    /// Nothing that is loose hangs over what is shorn: how far below the eyes
    /// a lock ends that was to end at `low`.
    fn shear(&self, a: f32, low: f32) -> f32 {
        if self.shorn <= 0. || self.tie > 1 {
            return low;
        }
        let line = self.line(a);
        if line >= PI {
            low
        } else {
            low.min(-(22. + 114. * line.cos()))
        }
    }

    pub fn way(&self) -> Way {
        match self.tie {
            0 => Way::Loose,
            1 => Way::Half,
            2 | 3 => Way::Tail,
            4 => Way::Twin,
            5 => Way::Coil,
            _ => Way::Braid,
        }
    }

    /// Whether the front falls to both sides and leaves the forehead free.
    pub fn open(&self) -> bool {
        self.fringe < 0.25
    }

    /// Whether there is nothing of it that hangs.
    pub fn cropped(&self) -> bool {
        self.back < 105.
    }

    /// A place on the parting: `along` 1 at the hairline, 0 on top of the
    /// head and below that behind it.
    fn parting(&self, along: f32) -> Vec3 {
        let tilt = self.part * (0.36 + 0.16 * along);
        let (s, c) = tilt.sin_cos();
        Vec3::new(s, c * along.cos(), c * along.sin())
    }

    /// Where hair that is combed back grows at `a` round the head: a little
    /// under the hairline, where the skin still covers it.
    fn edge(&self, comb: &Comb, a: f32) -> Vec3 {
        dir(
            a,
            (hairline(a) - comb.receded).min(self.line(a)) + 0.02 + 0.006 * (a * 23.).sin(),
        )
    }

    /// How far below the eyes the hair at `a` round the head ends.
    fn hem(&self, a: f32) -> f32 {
        blend(self.sides, self.back, ramp((a.abs() - 1.30) / 0.85))
    }

    /// Where a lock that is to end `low` millimetres under the eyes leaves
    /// the head, and how far it hangs from there.
    fn leaves(&self, a: f32, low: f32) -> (f32, f32) {
        // Short hair follows the head down to the nape.
        let nape = ramp((a.abs() - 1.45) / 0.75) * (1. - 0.75 * ramp((low - 60.) / 90.));
        let level = 0.5 * PI + 0.62 * nape;
        let down = 22. + 114. * level.cos();
        if -low >= down {
            (((-low - 22.) / 114.).clamp(-1., 1.).acos(), 0.)
        } else {
            (level, down + low)
        }
    }

    /// All the locks of it. They are the same however it is worn.
    pub fn plan(&self, comb: &Comb) -> Vec<(Lock, bool)> {
        let mut plan = Vec::with_capacity(230);
        // Half as wide as they are, so many millimetres.
        let wide = 7.0 + 6.0 * self.clump;
        // Choppy hair is as uneven as it is layered.
        let rough = 0.25 + 0.75 * self.layers.max(self.stand);
        let puff = 5. * self.stand + 2.5 * self.wave;
        for side in [-1., 1.] {
            let s = (side > 0.) as u64;
            self.lengths(comb, &mut plan, (side, s), [wide, rough, puff]);
            self.front(comb, &mut plan, (side, s), [wide, rough, puff]);
        }
        self.strays(comb, &mut plan);
        if self.shorn > BUZZ {
            // No more than a nap of short hairs is left.
            for (lock, _) in &mut plan {
                lock.width *= 0.10;
                lock.lift = 2.6;
            }
        }
        plan
    }

    /// The sides and the back: whole lengths below, and over them layers.
    fn lengths(
        &self,
        comb: &Comb,
        plan: &mut Vec<(Lock, bool)>,
        (side, s): (f32, u64),
        [wide, rough, puff]: [f32; 3],
    ) {
        const UNDER: u64 = 23;
        const OVER: u64 = 38;
        for i in 0..UNDER + OVER {
            let r = |j| comb.noise(80000 + s * 9000 + i * 29 + j);
            let under = i < UNDER;
            let f = if under {
                (i as f32 + 0.2 + 0.6 * r(0)) / UNDER as f32
            } else {
                // Spread evenly, and not in the order they are drawn in.
                ((i - UNDER) as f32 * 0.618_034 + 0.08 * r(0)).fract()
            };
            let a = 0.86 + (PI - 0.84) * f;
            let end = a + 0.10 * rough * (r(1) - 0.5);
            // Combed back, nothing falls before the ears.
            let end = if self.slick > 0.5 {
                end.max(1.78 + 0.25 * r(14))
            } else {
                end
            };
            let hem = self.hem(end);
            // On the way from the top of the head to the hem.
            let short = if under {
                0.10 * rough * r(2)
            } else {
                let step = (0.12 + 0.68 * r(2)) * self.layers;
                step.max(0.55 * self.stand * r(3))
            };
            let low = self.shear(end, hem - short * (hem + 118.) + 9. * (r(4) - 0.5));
            let (arc, hang) = self.leaves(end, low);
            // Those in front grow beside the parting, the others round the
            // crown. What stands up grows everywhere.
            let along = blend(0.72, -0.52, ramp((a - 0.7) / 1.9)) + 0.34 * (r(5) - 0.5);
            let top = self.parting(along) + Vec3::X * (side * 0.03);
            let down = if under {
                0.30 * r(6)
            } else {
                let spread = 0.10 + 0.62 * self.stand;
                spread * r(6)
            };
            let root = top.normalize().lerp(dir(end, arc), down).normalize();
            let curl = self.flick * (0.4 + 0.6 * r(7));
            let layer = f32::from(!under);
            let mut path = Path::new(root, [side * end, arc], hang);
            if side * end * root.x < 0. && a > 2.6 {
                // Round the back it may cross the middle.
                path = Path::new(root, [side * end.min(PI - 0.02), arc], hang);
            }
            path.flick = if curl > 0. {
                (9. + 27. * layer) * curl
            } else {
                9. * curl
            } + 16. * self.stand * r(8);
            path.among = down > 0.08;
            path.high = !under && along > -0.40 && a < 2.7 || under && i < 5;
            if self.slick > 0.5 && a < 1.72 {
                // Combed back, the temples go the same way as the front.
                path.root = self.edge(comb, side * a);
                let level = 0.55 * hairline(a) + 0.45 * arc - 0.14 - 0.12 * r(15);
                // The first of them still go up with the front.
                let high = blend(0.80, level, ramp((a - 0.84) / 0.50));
                path.bow = dir(side * (0.5 * (a + end) + 0.1), high);
                path.hairline = true;
                path.among = false;
                path.measure();
            }
            // Nor is it seen to begin on top of what is combed over it.
            path.hairline |= self.slick > 0.5;
            path.shade = if under { 0.80 } else { 0.90 + 0.22 * r(9) };
            plan.push((
                Lock {
                    start: side * a,
                    end: side * end,
                    tip: -low,
                    lift: 5.2 + 3.6 * layer + 3.4 * r(10) + puff * layer * r(11),
                    width: if under {
                        wide * 1.25
                    } else {
                        wide * (0.62 + 0.62 * r(12))
                    },
                    phase: TAU * r(13),
                    path: Some(path),
                    ..default()
                },
                false,
            ));
        }
    }

    /// Everything that falls from the parting towards the face.
    fn front(
        &self,
        comb: &Comb,
        plan: &mut Vec<(Lock, bool)>,
        (side, s): (f32, u64),
        [wide, rough, puff]: [f32; 3],
    ) {
        let border = self.part * 0.55;
        // The broader side of the parting gets the more of it.
        let share = 0.5 - 0.5 * side * self.part;
        let count = (12. + 18. * share).round() as u64;
        let total = 24;
        for i in 0..total {
            let r = |j| comb.noise(110_000 + s * 9000 + i * 31 + j);
            let bang = i < count.min(total);
            // What is left over thickens the hair beside the face.
            let f = if bang {
                (i as f32 + 0.15 + 0.7 * r(0)) / count.min(total) as f32
            } else {
                0.8 + 0.2 * r(0)
            };
            let open = self.open() || !bang;
            let temple = side * (1.08 + 0.08 * r(1));
            let end = if open {
                side * (1.12 + 0.34 * f + 0.06 * r(1))
            } else {
                // Swept away from the parting, the hair near it as well.
                let g = f + self.sweep * 0.12 * share * (1. - f);
                blend(border, temple, g) + 0.20 * rough * (r(1) - 0.5)
            };
            let beside = ramp((end.abs() - 0.52) / 0.42);
            // Over the forehead, down to the brows or over the eyes.
            let brow = 50.
                - 72. * self.fringe
                - 12. * self.sweep * f
                - 10. * rough * (r(2) - 0.35)
                - 9. * gauss(end / 0.16, 0.) * rough;
            let face = self.sides.max(-6.) * (1. - 0.42 * self.layers * r(3))
                - 26. * (1. - f) * f32::from(open)
                + 10.;
            // Never into the eyes themselves, whoever wears it.
            let low = blend(-brow.max(-14.), face, if open { 1. } else { beside });
            // Combed back it goes over the head to behind the ears.
            let back = self.slick > 0.5;
            let (end, low) = if back {
                let low = 0.8 * self.back - 30. * r(3);
                // Tied up, it ends under the knot.
                let low = if self.tie > 0 { low.min(-30.) } else { low };
                (side * (2.96 - 1.10 * f), low)
            } else {
                (end, self.shear(end, low))
            };
            let (arc, hang) = self.leaves(end, low);
            let along = if open {
                1.18 - 0.55 * f - 0.10 * r(4)
            } else {
                1.04 - 0.62 * r(4) * (0.35 + 0.65 * f) - 0.12 * f
            };
            let root = (self.parting(along) + Vec3::X * (side * 0.02)).normalize();
            let root = if back {
                self.edge(comb, side * (0.03 + 0.98 * f))
            } else {
                root
            };
            let mut path = Path::new(root, [end, arc], hang);
            if back {
                // Close over the top, side by side.
                path.bow = dir(side * (0.6 + 1.2 * f), 0.16 + 0.62 * f);
                path.hairline = true;
                path.measure();
            } else if open && bang {
                // The first of it follows the hairline, so that no scalp
                // shows between the hair and the forehead.
                let near = (1. - 1.5 * f).max(0.);
                let a = blend(border, end, 0.52);
                let edge = dir(a, hairline(a) - comb.receded + 0.03);
                path.bow = path.bow.lerp(edge * 1.45, near).normalize();
                path.close = near;
                path.measure();
            } else if !open {
                // It crosses the forehead before it comes down.
                let slant = self.sweep * (0.30 + 0.50 * share);
                let through = dir(end - side * slant * (1. - 0.5 * f), 0.80 * arc);
                path.bow = path.bow.lerp(through, 0.62).normalize();
                path.drift = side * slant * 0.42 * (1. - 0.6 * beside);
            }
            path.flick = if open { 7. } else { 3. } * self.flick + 9. * self.stand * r(5);
            path.shade = 0.95 + 0.12 * r(6);
            path.high = false;
            plan.push((
                Lock {
                    start: border,
                    end,
                    tip: -low,
                    lift: 7.6 + 3.4 * r(7) + 2.2 * (1. - f) + puff * 0.6 * r(8),
                    width: wide * (0.46 + 0.50 * r(9)) * if open { 1.1 } else { 1. },
                    phase: TAU * r(10),
                    fringe: true,
                    path: Some(path),
                    ..default()
                },
                false,
            ));
        }
        // Thin strands before the ears, longer than what is round them.
        let few = if self.shorn > 0. || self.slick > 0.5 || self.open() {
            0
        } else {
            5
        };
        for i in 0..few {
            let r = |j| comb.noise(130_000 + s * 9000 + i * 23 + j);
            let end = side * (0.86 + 0.34 * r(0));
            let low = (self.sides + 34.).max(26.) * (0.72 + 0.45 * r(1));
            let (arc, hang) = self.leaves(end, low);
            let root = self.parting(0.98 - 0.5 * r(2)) + Vec3::X * (side * 0.05);
            let mut path = Path::new(root.normalize(), [end, arc], hang);
            path.flick = 6. * self.flick + 5. * (r(3) - 0.5);
            path.shade = 1.04;
            plan.push((
                Lock {
                    start: border,
                    end,
                    tip: -low,
                    lift: 10. + 3. * r(4),
                    width: 1.6 + 2.6 * r(5),
                    phase: TAU * r(6),
                    fringe: true,
                    path: Some(path),
                    ..default()
                },
                false,
            ));
        }
    }

    /// Single hairs that have worked loose, a few on every strip.
    fn strays(&self, comb: &Comb, plan: &mut Vec<(Lock, bool)>) {
        let count = (30. * self.loose).round() as u64;
        for i in 0..count {
            let r = |j| comb.noise(150_000 + i * 37 + j);
            let a = (i as f32 * 2.399_963 + 0.6 * r(0)) % TAU - PI;
            // The forehead has its fringe.
            let end = a.signum() * a.abs().max(if self.open() { 1.25 } else { 0.62 });
            let hem = if end.abs() < 0.9 {
                self.sides.min(60.)
            } else {
                self.hem(end)
            };
            let low = self.shear(end, hem - (0.10 + 0.72 * r(1)) * (hem + 105.));
            let (arc, hang) = self.leaves(end, low);
            let along = blend(0.8, -0.5, end.abs() / PI) + 0.5 * (r(2) - 0.5);
            let root = self.parting(along).lerp(dir(end, arc), 0.35 * r(3));
            let mut path = Path::new(root.normalize(), [end, arc], hang);
            path.flick = 24. * r(4) - 4. + 12. * self.flick.max(0.);
            path.drift = 0.5 * (r(5) - 0.5);
            path.shade = 1.10;
            plan.push((
                Lock {
                    start: end,
                    end,
                    tip: -low,
                    lift: 10. + 5. * r(6) + 4. * self.stand,
                    width: 9. + 9. * r(7),
                    phase: TAU * r(8),
                    fringe: end.abs() < 1.11,
                    stray: true,
                    path: Some(path),
                    ..default()
                },
                false,
            ));
        }
    }
}

impl Lock {
    /// Loose hair of a design, `t` of the way along.
    pub(super) fn flows(self, path: &Path, comb: &Comb, own: &Design, t: f32) -> (Vec3, Vec3) {
        let s = path.long() * t;
        let over = path.over((s / path.over).min(1.));
        let drop = (s - path.over).max(0.) * 118.;
        let bend = over.y.clamp(-1., 1.).acos();
        let mut angle = over.x.atan2(over.z);
        let drape = drop / path.hang.max(83.);
        // It rises from its root before it lies over the others, all the
        // higher the more of it there is.
        let body =
            (7.0 + 4.5 * comb.volume) * (PI * (s / 1.35).min(1.)).sin() * (1. - 0.6 * path.close);
        // It comes out from under what lies on the scalp: a root that is seen
        // whole looks glued on.
        let mut lift = if path.hairline {
            // Out of the skin at a low angle, all of them alike, so that they
            // make one line there and no step.
            blend(-7. - 8. * path.root.z.max(0.), 4.4, ramp(s * 2.7)) + body * ramp(s * 1.7)
        } else {
            blend(-4.5, 4.4, ramp(s * 6.5)) + body
        } + (self.lift - 4.4) * ramp(s * 1.05);
        let tip = ramp((t - 0.45) / 0.55);
        // Locks wind over and under each other on their way.
        let winds = s * 118. / 26. + self.phase;
        lift += 2.2 * winds.cos() * ramp(s * 1.6);
        lift += path.flick * tip * tip;
        lift += own.stand * (10. + 26. * self.phase.sin().abs()) * tip * bend.sin().max(0.35);
        angle += path.drift * (drop / 60.).min(1.6);
        angle += 0.038 * winds.sin() * ramp(s * 1.1) * bend.sin().max(0.3);
        // Curls push each other away from the head.
        let tight = own.curl * own.curl;
        lift += tight * (9. + 17. * (self.phase * 1.7).sin().abs()) * ramp(s * 1.6);
        if drop > 0. {
            angle += 0.055 * (drop * 0.027 + self.phase).sin() * drape;
            // Loose ends draw in a little under the jaw, unless they are cut
            // to turn out.
            lift += 4. * (PI * drape.min(1.)).sin()
                - 5. * (1. - own.flick).min(1.) * ramp((drape - 0.55) / 0.45);
            if self.end.abs() > 1.23 {
                // Long hair falls behind the shoulders, not through them.
                let back = ramp((drop - 58.) / 159.);
                angle = blend(
                    angle,
                    angle.signum() * (2.51 + (self.end.abs() - 1.85) * 0.49),
                    back,
                );
                lift += 33. * ramp((drop - 146.) / 103.);
            }
        }
        let mut p = comb.dome(angle, bend, lift);
        p.y -= drop * (1. - 0.30 * tight);
        if self.end.abs() <= 1.23 && drop > 0. {
            // Past the cheek, and in again under it.
            p.x += angle.signum() * 5. * (PI * (drop / 150.).min(1.)).sin();
            let chest = ramp((drop - 74.) / 173.);
            let sway = (drop * 0.029 + self.phase).sin();
            p.x += angle.signum() * (4. * sway + 6.5) * chest;
            // Straight down, until it meets the chest and lies on that.
            let level = p.z.min(50.) + 4. * sway;
            let lies = breast(p.y) + 9. + 0.5 * (self.lift + 3. * sway);
            p.z = blend(p.z, 0.5 * (level + lies + (level - lies).hypot(12.)), chest);
        }
        let radial = Vec3::new(angle.sin(), 0., angle.cos());
        if own.wave > 0.02 {
            // They all wave together. No wave is shorter than the rows of the
            // longest can follow.
            let long = own.back.max(own.sides) + 190.;
            let each = (205. - 120. * own.wave).max(long * 0.29);
            let down = 118. * bend + drop;
            let turn = TAU * down / each + 0.45 * self.phase.sin() + self.end.abs() * 2.1;
            let much = own.wave * (3. + 12. * ramp((s * 118. - 60.) / 170.)) * ramp(s * 1.4);
            let aside = Vec3::new(angle.cos(), 0., -angle.sin());
            p += aside * (much * turn.sin());
            p += radial * (much * 0.62 * (0.8 + turn.cos()));
        }
        if own.curl > 0.02 {
            // Each lock winds round its own way, as often as its rows allow.
            let turns = 1.6 + (0.024 * (path.long() * 118.)).min(3.2);
            let turn = TAU * turns * t + self.phase * 3.;
            let much = own.curl * (3.2 + 5.6 * own.curl) * ramp(t * 5.);
            let aside = Vec3::new(angle.cos(), 0., -angle.sin());
            let along = radial * -bend.cos() + Vec3::Y * bend.sin();
            p += aside * (much * turn.sin());
            p += (radial * bend.sin() + Vec3::Y * bend.cos()) * (much * (1. + turn.cos()));
            p += along * (0.35 * much * (2. * turn).sin());
        }
        let out = radial * bend.sin() + Vec3::Y * bend.cos();
        (p, out)
    }

    /// The way back over the head to where the hair is tied: from the
    /// hairline, `k` of it, to the angles of the tie.
    pub(super) fn combed(self, comb: &Comb, [a, bend]: [f32; 2], k: f32) -> (Vec3, Vec3) {
        let up = 1.0 + 0.022 * (self.phase * 5.).sin();
        let line = comb.design.map_or(PI, |d| d.line(self.end));
        let from = dir(self.end, (hairline(self.end) - comb.receded).min(line) * up);
        let to = dir(a, bend);
        let apart = from.angle_between(to).max(1e-3);
        // Along the shortest way over the head. Two opposite places have
        // none, so it always keeps a little to its own side.
        let side = Vec3::X * (0.02 * self.end.signum());
        let at = ((from * ((1. - k) * apart).sin() + to * (k * apart).sin())
            / apart.sin().max(0.05)
            + side * (PI * k).sin())
        .normalize_or(to);
        let bump = (4. + 3. * comb.volume) * (PI * k).sin();
        let lift = blend(
            -7. - 8. * from.z.max(0.),
            6. + 0.35 * self.lift,
            ramp(k * 4.2),
        ) + bump * from.z.max(0.);
        let p = comb.dome(at.x.atan2(at.z), at.y.clamp(-1., 1.).acos(), lift);
        (p, at)
    }
}
