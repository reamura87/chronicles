//! Coverage for the optional dialogue rehearsal. A cut is intentional.
//! Within one composition the camera follows breathing and footwork softly.
use super::*;
use chronicles_motion::together::Deed;
use cinematic::Beat;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Angle {
    #[default]
    Shared,
    Question,
    Player,
    Resident,
    Contact,
    Indicate,
    Cargo,
    Answer,
    /// Hands that promise, or put on a ring.
    Hands,
}

/// What two do, seen as a film would show it: first both of them, then
/// whoever it means the most to, then what the hands do. `gives` is whether
/// the player is the one who began.
fn staged(deed: Deed, t: f32, gives: bool) -> Option<Angle> {
    let taker = if gives {
        Angle::Resident
    } else {
        Angle::Player
    };
    let giver = if gives {
        Angle::Player
    } else {
        Angle::Resident
    };
    Some(match deed {
        Deed::HighFive | Deed::Dance => Angle::Shared,
        Deed::Pinky if (0.8..2.5).contains(&t) => Angle::Hands,
        Deed::Flower if (1.1..3.4).contains(&t) => taker,
        Deed::Ring if (1.5..3.3).contains(&t) => taker,
        Deed::Ring if (3.3..5.2).contains(&t) => Angle::Hands,
        Deed::Avow | Deed::Vows if (1.3..2.7).contains(&t) => giver,
        Deed::Avow | Deed::Vows if (2.7..4.2).contains(&t) => taker,
        Deed::Foreheads => Angle::Contact,
        Deed::Pinky | Deed::Flower | Deed::Ring | Deed::Avow | Deed::Vows => Angle::Shared,
        _ => return None,
    })
}

/// Whether this camera has a way of its own to show it.
pub(super) fn shows(deed: Deed) -> bool {
    staged(deed, 0., true).is_some()
}

fn angle(s: &Session) -> Angle {
    if let Some(job) = &s.job {
        return match job.beat {
            Beat::Ask => Angle::Question,
            Beat::Smile => Angle::Resident,
            Beat::Offer if job.elapsed < 0.43 => Angle::Resident,
            Beat::Offer => Angle::Contact,
            Beat::Load if job.reveal.is_none() => Angle::Indicate,
            Beat::Load if job.reveal.is_some_and(|t| t < 1.20) => Angle::Cargo,
            Beat::Load | Beat::Listen => Angle::Answer,
        };
    }
    if s.speaking > 0. {
        Angle::Player
    } else if s.speaking_line().is_some()
        || s.thinking().is_some()
        || s.narration.current().is_some()
    {
        Angle::Resident
    } else {
        Angle::Shared
    }
}

#[derive(Default)]
pub(super) struct Director {
    pub game_fov: Option<f32>,
    /// The player bows, and one wants to see both of them.
    pub bows: bool,
    last: Option<Angle>,
    seconds: f32,
    reaction: Option<usize>,
    camera: [Vec3; 3],
}

impl Director {
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        s: &Session,
        [me, npc]: [&Subject; 2],
        side: f32,
        aspect: f32,
        dt: f32,
        c: &direct::Control,
        deed: Option<(Deed, f32, bool)>,
    ) -> Option<([Vec3; 3], f32)> {
        let gives = deed.is_none_or(|d| d.2);
        let deed = deed.and_then(|(deed, t, gives)| Some((deed, staged(deed, t, gives)?)));
        let mut shot =
            deed.map_or_else(|| if self.bows { Angle::Shared } else { angle(s) }, |d| d.1);
        // On a longer answer keep the voice going over a single shot of
        // the listener, just after a pause in the resident's delivery.
        if s.job.is_none() && deed.is_none() && shot == Angle::Resident {
            let turn = s.log.len();
            if self.last == Some(Angle::Answer)
                && self.reaction == Some(turn)
                && self.seconds < 1.18
            {
                shot = Angle::Answer;
            } else if self.last == Some(Angle::Resident)
                && self.seconds > 1.55
                && self.reaction != Some(turn)
                && s.speaking_line().is_some_and(reaction_point)
            {
                self.reaction = Some(turn);
                shot = Angle::Answer;
            }
        }
        if let Some(last) = self.last
            && (s.leaving || (s.job.is_none() && self.seconds < 0.82))
        {
            shot = last;
        }
        let changed = self.last != Some(shot);
        let elapsed = if changed { 0. } else { self.seconds + dt };
        let cargo = s.job.as_ref().map(|job| job.cargo);
        let hands = match deed {
            // The left hand of whoever is asked.
            Some((Deed::Ring, _)) => {
                if gives {
                    npc.palms[1]
                } else {
                    me.palms[1]
                }
            }
            _ => me.palms[0].lerp(npc.palms[0], 0.5),
        };
        let cargo = if shot == Angle::Hands {
            Some(hands)
        } else {
            cargo
        };
        let (mut frame, fov) = compose(shot, [me, npc], side, aspect, elapsed, cargo);
        frame[0].y = frame[0].y.max(c.floor(frame[0].x, frame[0].z, true) + 0.32);
        if hidden(c, frame[0], frame[2]) {
            // Stay on the chosen side of the line. If a tree or landmark
            // blocks the angle, yield to the ordinary shoulder shot.
            self.last = None;
            return None;
        }
        if changed {
            self.camera = frame;
        } else {
            for (i, (from, to)) in self.camera.iter_mut().zip(frame).enumerate() {
                let speed = if i == 0 { 6. } else { 11. };
                *from = from.lerp(to, 1. - (-speed * dt).exp());
            }
        }
        self.last = Some(shot);
        self.seconds = elapsed;
        Some((self.camera, fov))
    }
}

fn reaction_point(line: &Entry) -> bool {
    let at = line.shown as usize;
    at >= 22
        && line.letters() - line.shown >= 13.
        && line
            .text
            .chars()
            .take(at)
            .skip(at.saturating_sub(3))
            .any(|c| matches!(c, '.' | '!' | '?' | ','))
}

fn compose(
    shot: Angle,
    [me, npc]: [&Subject; 2],
    side: f32,
    aspect: f32,
    seconds: f32,
    cargo: Option<Vec3>,
) -> ([Vec3; 3], f32) {
    let (forward, right, gap) = between(me, npc);
    let sideward = right * side;
    let face = |s: &Subject| s.at + Vec3::Y * 1.55 * s.scale + s.head[1] * 0.9;
    let (a, b) = (face(me), face(npc));
    let mid = a.lerp(b, 0.5);
    let push = ease((seconds / 1.8).clamp(0., 1.));
    let narrow = (1.55 / aspect.max(0.5)).max(1.);
    let extra = ((narrow - 1.) * 0.28).min(0.36);
    match shot {
        Angle::Question => {
            // Keep the lifted palm in the lower third before moving in.
            let out = (sideward * (0.66 - 0.13 * push) + forward * 0.81).normalize();
            let eye = a + out * (1.63 - 0.22 * push) + Vec3::Y * 0.04;
            let aim =
                a - Vec3::Y * (0.15 - 0.05 * push) - (-out).cross(Vec3::Y) * (0.12 * side / narrow);
            ([eye, aim, a], 0.56 + extra)
        }
        Angle::Resident | Angle::Player | Angle::Answer => {
            let (target, sign) = if shot == Angle::Resident {
                (b, 1.)
            } else {
                (a, -1.)
            };
            // Reverse the viewing direction, never the side of the line.
            let out = (sideward * (0.63 - 0.10 * push) - forward * sign * 0.83).normalize();
            let distance = if shot == Angle::Resident {
                1.36 - 0.28 * ease(seconds / 1.1)
            } else {
                1.50 - 0.14 * push
            };
            let eye = target + out * distance + Vec3::Y * 0.034;
            let across = (-out).cross(Vec3::Y);
            let aim = target + across * (sign * side * 0.105 / narrow)
                - Vec3::Y
                    * if shot == Angle::Resident {
                        0.006
                    } else {
                        0.036
                    };
            ([eye, aim, target], 0.49 + extra)
        }
        Angle::Cargo => {
            let target = cargo.unwrap_or(mid) + Vec3::Y * 0.47;
            let to = (target - mid).with_y(0.).normalize_or(sideward);
            let eye =
                target - to * 2.1 + forward * (0.78 - 0.32 * push) + Vec3::Y * (0.87 - 0.09 * push);
            ([eye, target, target], 0.70 + extra)
        }
        Angle::Hands => {
            let target = cargo.unwrap_or(mid);
            let eye = target + sideward * (0.74 - 0.10 * push) - forward * 0.20 + Vec3::Y * 0.24;
            ([eye, target, target], 0.50 + extra)
        }
        Angle::Indicate => {
            // Look past the extended arm from just inside the listener's
            // shoulder. A wider reverse here would put their back over the hand.
            let load = cargo.unwrap_or(mid) + Vec3::Y * 0.68;
            let aim = b.lerp(load, 0.25);
            let eye = b - forward * (0.71 * gap).clamp(0.68, 1.20)
                + sideward * (0.52 - 0.09 * push)
                + Vec3::Y * 0.06;
            ([eye, aim, b], 0.84 + extra)
        }
        Angle::Shared | Angle::Contact => {
            let shared = shot == Angle::Shared;
            let aim = mid - Vec3::Y * if shared { 0.30 } else { 0.065 };
            let width = if shared { 2.35 } else { 1.89 };
            let distance = (width + 0.46 * (gap - 0.9).max(0.) - 0.095 * push) * narrow;
            let eye = aim + sideward * distance - forward * 0.32 + Vec3::Y * 0.12;
            (
                [eye, aim, if shared { mid } else { b }],
                if shared { 0.67 } else { 0.62 },
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listener_cut_preserves_the_beginning_and_end_of_the_reply() {
        let mut reply = Entry::said("Kita perlu lewat gerbang, lalu belok ke arah pasar.".into());
        reply.shown = 8.;
        assert!(!reaction_point(&reply));
        reply.shown = "Kita perlu lewat gerbang,".chars().count() as f32;
        assert!(reaction_point(&reply));
        reply.shown = reply.letters();
        assert!(!reaction_point(&reply));
    }

    #[test]
    fn reverse_closeups_hold_the_axis_and_put_the_eyes_in_frame() {
        let person = |x| Subject {
            at: Vec3::X * x,
            eyes: Vec3::X * x + Vec3::Y * 1.616,
            head: [Vec3::ZERO; 3],
            scale: 1.,
            hand: 0,
            palms: [Vec3::X * x + Vec3::Y; 2],
        };
        let people = [person(0.), person(1.1)];
        for side in [-1., 1.] {
            for angle in [
                Angle::Resident,
                Angle::Question,
                Angle::Player,
                Angle::Contact,
                Angle::Answer,
            ] {
                for aspect in [16. / 9., 9. / 16.] {
                    let ([eye, aim, focus], fov) =
                        compose(angle, [&people[0], &people[1]], side, aspect, 1., None);
                    assert!(eye.z * side > 0.);
                    let view = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
                    let p = view.rotation.inverse() * (focus - eye);
                    let half = -p.z * (0.5 * fov).tan();
                    assert!(p.y.abs() < half * 0.8 && p.x.abs() < half * aspect);
                }
            }
        }
    }
}
