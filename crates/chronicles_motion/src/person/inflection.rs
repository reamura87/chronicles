//! Small changes of support beneath a look, nod or accented word.
//! Applied before the normal pose blend, joint limits and foot/hand IK.
use super::*;
use crate::gait::Walker;
use crate::hand::{Contact, OPEN, Touch};
use crate::marks::Spot;

/// Explicit targets from a staged interaction. They use the existing
/// free-space arm IK and the normal hand, elbow and finger limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    Ask { progress: f32 },
    Pat { shoulder: Vec3, seconds: f32 },
    Point(Vec3),
}

impl Reach {
    pub(super) fn pose(self, aim: &mut Aim, way: &Way, hand: usize) -> (u32, Pace) {
        let local = |p| Quat::from_rotation_y(-way.facing) * (p - way.root) / way.scale;
        let side = bone::sign(hand);
        let (at, along, out, kind) = match self {
            Self::Ask { progress } => {
                // Turn the palm up on the stressed word, then draw it back
                // toward the speaker. Keep the wrist in line with the fingers.
                let beat = swell(progress, 0.10, 0.32, 0.54, 0.40);
                let at = Vec3::new(
                    side * (0.205 - 0.055 * beat),
                    1.16 + 0.14 * beat,
                    0.31 + 0.12 * beat,
                );
                let along = Vec3::new(-0.19 * side, 0.22 + 0.13 * beat, 1.).normalize();
                let out = Vec3::new(side * 0.58, -1., 0.)
                    .reject_from_normalized(along)
                    .normalize();
                aim.girdle[hand] = [0.04 * beat, 0.07 * beat];
                aim.digits[hand] = Digits::offer();
                (at, along, out, 2)
            }
            Self::Pat { shoulder, seconds } => {
                // Lift clear of the sleeve, settle, lift again and release.
                // The shoulder is sampled every frame, including its recoil.
                let tap =
                    swell(seconds, 0.32, 0.16, 0.55, 0.19) + swell(seconds, 0.74, 0.17, 1.01, 0.25);
                let at =
                    local(shoulder) + Vec3::new(0.023 * side, 0.056 + 0.082 * (1. - tap), 0.012);
                aim.bend(0.08 + 0.04 * tap);
                aim.girdle[hand] = [0.055, 0.16];
                aim.digits[hand] = Digits::offer();
                (at, Vec3::Z, Vec3::new(0., 1., -0.22).normalize(), 0)
            }
            Self::Point(destination) => {
                let origin = Vec3::new(side * 0.17, 1.39, 0.);
                let ray = (local(destination) - origin).normalize_or(Vec3::Z);
                let out = Vec3::new(side * 0.5, 1., 0.)
                    .reject_from_normalized(ray)
                    .normalize_or(Vec3::Z);
                aim.twist(-0.13 * side);
                aim.girdle[hand] = [0.045, 0.15];
                aim.digits[hand] = Digits::point();
                (origin + ray * 0.57, ray, out, 1)
            }
        };
        aim.look = 1.;
        aim.hands[hand] = Hold::On(
            Contact::new(
                Spot {
                    bone: OPEN,
                    at,
                    out,
                },
                along,
                Touch::Palm,
            )
            .elbow(side * 0.62, -0.75, 0.08, 0.74),
        );
        (kind, Pace::of(0.56).hand(hand, 0., 0.37))
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Inflection {
    ribs: Spring<Vec3>,
    shoulder: Spring<f32>,
}

pub(super) struct Input<'a> {
    pub free: bool,
    pub way: &'a Way<'a>,
    pub ask: &'a Ask,
    pub stress: f32,
    pub hand: usize,
    pub gait: &'a Walker,
}

impl Inflection {
    pub fn step(&mut self, a: &mut Aim, input: Input<'_>) {
        let Input {
            free,
            way,
            ask,
            stress,
            hand,
            gait,
        } = input;
        if !free {
            // A contact pose has its own authored path and withdrawal.
            *self = Self::default();
            return;
        }

        let stride = gait.amount.clamp(0., 1.);
        let facing = ask.look.map_or(0., |point| {
            let to = point - way.root;
            // A target behind the actor belongs to the turn solver. Fade
            // either way before atan2 wraps instead of snapping across.
            let yaw = turn(way.facing, to.x.atan2(to.z));
            yaw * (1. - smooth((yaw.abs() - 1.25) / 1.25)) * smooth(to.x.hypot(to.z) / 0.35)
        });
        let nod = ask.nod.clamp(Vec3::splat(-0.5), Vec3::splat(0.5));
        let stress = stress.clamp(0., 1.);
        let accent = self.shoulder.follow(stress, 2.7, 0.86, way.dt);
        let lead = bone::sign(hand);
        let target = Vec3::new(
            0.18 * nod.x + 0.043 * stress,
            0.23 * facing + 0.28 * nod.y - 0.045 * lead * stress,
            0.26 * nod.z + 0.03 * lead * stress,
        );
        let turn = self.ribs.follow(target, 1.85, 0.94, way.dt) * (1. - 0.58 * stride);
        a.waist += turn * 0.32;
        a.chest += turn * 0.68;
        a.weight = (a.weight - (1. - stride) * (turn.z + 0.14 * turn.y)).clamp(-1., 1.);
        a.girdle[hand][0] += 0.075 * accent;
        a.girdle[hand][1] += 0.052 * accent;
        a.girdle[1 - hand][0] -= 0.018 * accent;

        // A tense walk braces the shoulders. An open stride lets them
        // alternate. The support foot and the arm across from it agree.
        let phase = gait.beat * std::f32::consts::TAU;
        let swing = stride * (1. - 0.7 * ask.mood.tense.clamp(0., 1.));
        let roll = 0.024 * swing * (phase - 0.46).sin();
        a.girdle[0][0] += roll;
        a.girdle[1][0] -= roll;
        a.girdle[0][1] -= 0.045 * swing * phase.cos();
        a.girdle[1][1] += 0.045 * swing * phase.cos();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_reaches_follow_the_shoulder_and_world_target_on_either_side() {
        let way = Way {
            dt: 1. / 30.,
            root: Vec3::new(8., 0.4, -12.),
            facing: 1.2,
            scale: 0.91,
            ground: &|_, _| 0.4,
        };
        let rotation = Quat::from_rotation_y(way.facing);
        for hand in 0..2 {
            let reach = |gesture: Reach| {
                let mut aim = Aim::plainly();
                let other = aim.hands[1 - hand];
                gesture.pose(&mut aim, &way, hand);
                assert_eq!(aim.hands[1 - hand], other);
                let Hold::On(target) = aim.hands[hand] else {
                    panic!("the active hand needs a target");
                };
                assert_eq!(target.spot.bone, OPEN);
                target
            };
            let shoulder = way.root + rotation * Vec3::new(bone::sign(hand) * 0.18, 1.41, 0.48);
            let tap = |seconds, shoulder| {
                let target = reach(Reach::Pat { shoulder, seconds });
                way.root + rotation * target.spot.at * way.scale
            };
            let first = tap(0.52, shoulder);
            let raised = tap(0.74, shoulder);
            let recoil = Vec3::new(0.04, -0.02, 0.);
            let second = tap(0.94, shoulder + recoil);
            assert!(raised.y > first.y + 0.06);
            assert!(second.distance(first + recoil) < 1e-4);
            let cargo = Vec3::new(10., 1.1, -10.);
            let point = reach(Reach::Point(cargo));
            let palm = way.root + rotation * point.spot.at * way.scale;
            assert!((cargo - palm).normalize().dot(rotation * point.along) > 0.999);
        }
    }

    #[test]
    fn attention_follows_a_look_and_yields_to_contact() {
        let ground = |_, _| 0.;
        let mut way = Way {
            dt: 1. / 60.,
            root: Vec3::ZERO,
            facing: 0.,
            scale: 1.,
            ground: &ground,
        };
        let rest = Aim::plainly();
        let gait = Walker::new(&way, &rest.feet, rest.turns);
        let ask = Ask {
            look: Some(Vec3::new(1., 1.6, 1.)),
            ..Ask::default()
        };
        let play = |w: &Way, n| {
            let mut follow = Inflection::default();
            let mut a = rest;
            for i in 0..=n {
                a = rest;
                follow.step(
                    &mut a,
                    Input {
                        free: i != n,
                        way: w,
                        ask: &ask,
                        stress: 1.,
                        hand: 0,
                        gait: &gait,
                    },
                );
                if i == 0 {
                    assert!(a.chest.y < 0.03);
                }
                if i == n - 1 {
                    assert!(a.girdle[0][0] > a.girdle[1][0]);
                    assert!(a.chest.y > 0.10);
                    assert_eq!(a.feet, rest.feet);
                }
            }
            assert_eq!(a.chest, rest.chest);
            assert_eq!(a.girdle, rest.girdle);
        };
        play(&way, 60);
        way.dt = 1. / 24.;
        play(&way, 24);
    }

    #[test]
    fn effort_anticipates_impact_and_releases_in_guard() {
        for act in Act::ALL {
            assert_eq!(act.effort(-0.1), 0.);
            assert_eq!(act.effort(3.), 0.);
            for i in 0..=120 {
                assert!((0. ..=1.).contains(&act.effort(i as f32 / 60.)));
            }
        }
        for act in [Act::Thrust, Act::Slash, Act::Backslash] {
            let [hit, end] = crate::sword::times(act).unwrap();
            assert!(act.effort(hit - 0.06) > 0.9);
            assert_eq!(act.effort(end), 0.);
        }
        assert!(Act::ChopTree.effort(0.50) > 0.95);
        assert_eq!(Act::Pet.effort(0.5), 0.);
    }
}
