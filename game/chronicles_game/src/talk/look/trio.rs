//! Keep the same screen geography as the group changes its input focus.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shot {
    Pair,
    Speaking { actor: usize, to: usize },
}

#[derive(Default)]
pub(super) struct Camera {
    shot: Option<Shot>,
    reaction: Option<cinematic::Exchange>,
    held: f32,
    frame: [Vec3; 3],
    fov: f32,
}

impl Camera {
    /// The pair is filmed just ahead of Arthur. His raised fingertips can
    /// otherwise fill a corner of a tall frame as he finishes a question.
    pub(super) fn near(&self) -> f32 {
        if self.shot == Some(Shot::Pair) {
            (self.frame[0].distance(self.frame[1]) * 0.5).clamp(0.035, 0.52)
        } else {
            0.035
        }
    }

    fn choose(&mut self, trio: &cinematic::Trio, player: usize, leaving: bool) -> Shot {
        if let Some(last) = self.shot
            && (leaving || self.held < 0.74)
        {
            return last;
        }
        let Some(turn) = trio.turn else {
            return Shot::Pair;
        };
        // Hold through a breath. On longer lines let us see the listener
        // take in the last phrase while the sound continues uninterrupted.
        let reply = turn.speaker == player;
        let hold = if reply { 0.92 } else { 1.65 };
        // A streamed line can become longer after the cut. Never return to
        // the same close-up just because the fraction read fell again.
        if self.reaction == Some(turn)
            || trio.quiet > 1.05
            || (trio.age - trio.quiet > hold && trio.progress > 0.66)
        {
            self.reaction = Some(turn);
            return Shot::Pair;
        }
        self.reaction = None;
        Shot::Speaking {
            actor: turn.speaker,
            to: turn.addressed,
        }
    }

    pub fn frame(
        &mut self,
        trio: &cinematic::Trio,
        cast: [(usize, Subject); 3],
        aspect: f32,
        dt: f32,
        leaving: bool,
        c: &direct::Control,
    ) -> Option<([Vec3; 3], f32)> {
        let shot = self.choose(trio, cast[0].0, leaving);
        let cut = self.shot != Some(shot);
        let held = if cut { 0. } else { self.held + dt };
        let (mut frame, fov) = compose(shot, cast, aspect, held)?;
        frame[0].y = frame[0].y.max(c.floor(frame[0].x, frame[0].z, true) + 0.32);
        if hidden(c, frame[0], frame[2]) {
            *self = default();
            return None;
        }
        if cut {
            self.frame = frame;
            self.fov = fov;
        } else {
            for (from, to) in self.frame.iter_mut().zip(frame) {
                *from = from.lerp(to, 1. - (-8. * dt).exp());
            }
            self.fov += (fov - self.fov) * (1. - (-5. * dt).exp());
        }
        self.shot = Some(shot);
        self.held = held;
        Some((self.frame, self.fov))
    }
}

fn compose(
    shot: Shot,
    cast: [(usize, Subject); 3],
    aspect: f32,
    held: f32,
) -> Option<([Vec3; 3], f32)> {
    // Use the standing marks for camera axes. A glance or nod must not spin
    // the reverse angle or change the apparent spacing of the whole group.
    let [(me, a), (one, b), (two, c)] = cast.map(|(id, s)| (id, s.at + Vec3::Y * 1.55 * s.scale));
    let mid = (b + c) * 0.5;
    let forward = (mid - a).with_y(0.).try_normalize()?;
    let right = forward.cross(Vec3::Y);
    let push = ease(held / 2.1);
    let Shot::Speaking { actor, to } = shot else {
        // Keep both faces at similar depth even if Arthur is off-centre.
        let across = (c - b).with_y(0.).try_normalize()?;
        let normal = Vec3::Y.cross(across);
        let axis = normal * normal.dot(forward).signum();
        let distance = ((mid - a).dot(axis) - 0.30).clamp(0.94, 1.62) - 0.045 * push;
        let [_, (_, left), (_, right)] = cast;
        let focus = (left.eyes + right.eyes) * 0.5;
        let eye = mid - axis * distance;
        // Project the hair, shoulders and chest onto the plane through
        // both faces. The nearer subject needs extra room when leaning in.
        let depth = (focus - eye).dot(axis);
        let mut half_width = 0_f32;
        let mut top = 0_f32;
        let mut bottom = 0_f32;
        for s in [left, right] {
            let scale = depth / (s.eyes - eye).dot(axis).max(0.4);
            let x = (s.eyes - focus).dot(across).abs();
            let y = s.eyes.y - focus.y;
            half_width = half_width.max((x + 0.41 * s.scale) * scale);
            top = top.max((y + 0.22 * s.scale) * scale);
            bottom = bottom.max((0.38 * s.scale - y) * scale);
        }
        let height = ((top + bottom) / 0.76).max(2. * half_width / aspect);
        let center_y = focus.y + (top - bottom) * 0.5 - height * 0.045;
        let aim = focus.with_y(center_y);
        let eye = aim - axis * depth;
        return Some(([eye, aim, focus], 2. * (height / (2. * depth)).atan()));
    };
    // A reverse stays on the outside of the Arthur-resident axis. For
    // banter, stay on Arthur's side of the line joining the two residents.
    let resident = if actor == me { to } else { actor };
    let face = if resident == one {
        b
    } else if resident == two {
        c
    } else {
        return None;
    };
    let outward = right * (face - mid).dot(right).signum();
    let (target, out) = if actor == me {
        (a, forward + outward * (0.78 - 0.10 * push))
    } else if to == me {
        (face, -forward - outward * 0.14)
    } else {
        (face, -forward - outward * (0.84 + 0.16 * push))
    };
    let subject = |i| cast.iter().find(|(id, _)| *id == i).map(|(_, s)| *s);
    let s = subject(actor)?;
    let eye = target + out.normalize() * (1.42 - 0.10 * push) * s.scale + Vec3::Y * 0.055;
    // Leave space on the side the partner occupies in this reverse.
    let screen_right = (-out).cross(Vec3::Y).normalize();
    let side = (subject(to)?.at - target).dot(screen_right).signum();
    let height = (0.67 - 0.035 * push).max(0.45 / aspect) * s.scale;
    let lead = if to == me { 0.055 } else { 0.085 };
    let room = screen_right * side * (lead * aspect.min(1.9) * height);
    let aim = s.eyes + room - Vec3::Y * (height * 0.11);
    let fov = 2. * (height * 0.5 / eye.distance(aim)).atan();
    Some(([eye, aim, s.eyes], fov))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_frame_leaves_foreground_hands_behind_the_near_plane() {
        let mut camera = Camera {
            shot: Some(Shot::Pair),
            frame: [Vec3::Z, Vec3::ZERO, Vec3::ZERO],
            ..default()
        };
        assert!(camera.near() > 0.38 && camera.near() < 0.7);
        camera.shot = Some(Shot::Speaking { actor: 0, to: 1 });
        assert_eq!(camera.near(), 0.035);
    }

    #[test]
    fn group_reaction_holds_if_a_streaming_line_grows_after_the_cut() {
        let mut trio = cinematic::Trio::default();
        let turn = cinematic::Exchange {
            speaker: 1,
            addressed: 0,
            other: 2,
            line: 1,
        };
        trio.turn = Some(turn);
        trio.age = 2.;
        trio.progress = 0.8;
        let mut camera = Camera::default();
        assert_eq!(camera.choose(&trio, 0, false), Shot::Pair);
        trio.progress = 0.3;
        assert_eq!(camera.choose(&trio, 0, false), Shot::Pair);
        trio.turn = Some(cinematic::Exchange { line: 2, ..turn });
        trio.age = 0.;
        assert_eq!(
            camera.choose(&trio, 0, false),
            Shot::Speaking { actor: 1, to: 0 }
        );
    }

    #[test]
    fn group_shots_allow_for_height_lean_letterbox_and_dialogue() {
        let person = |x, z, scale, offset: Vec3| {
            let at = Vec3::new(x, 0., z);
            Subject {
                at,
                scale,
                eyes: at + Vec3::Y * 1.616 * scale + offset,
                head: [offset; 3],
                hand: 0,
                palms: [Vec3::ZERO; 2],
            }
        };
        let cast = [
            (0, person(0., 0., 1., Vec3::NEG_Z * 0.1)),
            (1, person(-0.58, -1.42, 0.9, Vec3::new(0.04, -0.04, 0.17))),
            (2, person(0.58, -1.51, 1.07, Vec3::new(-0.02, 0.01, 0.04))),
        ];
        for aspect in [16. / 9., 4. / 3., 9. / 16.] {
            for t in [0., 2.1] {
                let project = |shot, point| {
                    let ([eye, aim, _], lens) = compose(shot, cast, aspect, t).unwrap();
                    let view = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
                    let p: Vec3 = view.rotation.inverse() * (point - eye);
                    let h = -2. * p.z * (lens * 0.5).tan();
                    Vec2::new(0.5 + p.x / (h * aspect), 0.5 - p.y / h)
                };
                for (_, s) in &cast[1..] {
                    let p = project(Shot::Pair, s.eyes);
                    assert!((0.12..0.88).contains(&p.x), "{p:?}");
                    assert!(project(Shot::Pair, s.eyes + Vec3::Y * 0.17 * s.scale).y > 0.07);
                    assert!(project(Shot::Pair, s.eyes - Vec3::Y * 0.23 * s.scale).y < 0.82);
                }
                for (actor, to) in [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)] {
                    let s = cast[actor].1;
                    let shot = Shot::Speaking { actor, to };
                    let p = project(shot, s.eyes);
                    assert!(
                        (0.34..0.44).contains(&p.y) && (0.37..0.63).contains(&p.x),
                        "{p:?}"
                    );
                    assert!(project(shot, s.eyes + Vec3::Y * 0.18 * s.scale).y > 0.07);
                    assert!(project(shot, s.eyes - Vec3::Y * 0.19 * s.scale).y < 0.82);
                }
            }
        }
    }

    #[test]
    fn group_frames_keep_the_axis_and_follow_identity_across_focus_swaps() {
        let subject = |x, z| Subject {
            at: Vec3::new(x, 0., z),
            eyes: Vec3::new(x, 1.616, z),
            head: [Vec3::ZERO; 3],
            scale: 1.,
            hand: 0,
            palms: [Vec3::ZERO; 2],
        };
        let cast = [
            (0, subject(0., 0.)),
            (1, subject(-0.56, -1.8)),
            (2, subject(0.56, -1.8)),
        ];
        let swapped = [cast[0], cast[2], cast[1]];
        for aspect in [16. / 9., 9. / 16.] {
            for (actor, to) in [(1, 2), (2, 1), (1, 0), (0, 1), (2, 0), (0, 2)] {
                let shot = Shot::Speaking { actor, to };
                let frame = compose(shot, cast, aspect, 1.).unwrap();
                assert_eq!(frame, compose(shot, swapped, aspect, 1.).unwrap());
                let ([eye, aim, focus], lens) = frame;
                assert_eq!(focus, cast[actor].1.eyes);
                let mut nod = cast;
                nod[actor].1.eyes += Vec3::new(0.08, -0.11, 0.06);
                let ([still, _, moved], _) = compose(shot, nod, aspect, 1.).unwrap();
                assert_eq!(still, eye);
                assert_ne!(moved, focus);
                let view = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
                let p = view.rotation.inverse() * (focus - eye);
                let half = -p.z * (lens * 0.5).tan();
                assert!(p.y.abs() < half * 0.72 && p.x.abs() < half * aspect);
                let line = cast[to].1.at - cast[actor].1.at;
                let reverse = Shot::Speaking {
                    actor: to,
                    to: actor,
                };
                let ([back, ..], _) = compose(reverse, swapped, aspect, 1.).unwrap();
                let side = |at: Vec3| line.cross(at - focus).y;
                assert!(side(eye) * side(back) > 0.);
            }
            let ([eye, aim, ..], lens) = compose(Shot::Pair, cast, aspect, 1.).unwrap();
            let view = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
            for (_, actor) in &cast[1..] {
                let p = view.rotation.inverse() * (actor.at + 1.55 * Vec3::Y - eye);
                assert!(p.x.abs() + 0.12 < -p.z * (lens * 0.5).tan() * aspect);
            }
        }
    }
}
