//! Per-resident continuity. Camera cuts never start or end a performance.
use super::*;
use style::unit;

#[derive(Default)]
pub(in crate::talk) struct Attention {
    eyes: Option<Vec3>,
    head: Option<Vec3>,
    elapsed: f32,
    blink: Option<f32>,
    turn: Option<Exchange>,
    cue: Option<Cue>,
    last: Expression,
    from: Expression,
    lean: f32,
    blend: f32,
}

impl Attention {
    pub fn from_pose(d: &figure::Direction) -> Self {
        Self {
            eyes: d.eye_target.or(d.look),
            head: d.look,
            last: d.mood,
            lean: d.bearing.toward,
            ..default()
        }
    }

    pub fn direct(
        &mut self,
        trio: &Trio,
        d: &mut figure::Direction,
        [i, me]: [usize; 2],
        who: Persona,
        stands: &[Option<stage::Stand>],
        dt: f32,
    ) {
        let (Some(turn), Some(act)) = (trio.turn, trio.act) else {
            *self = Self::from_pose(d);
            return;
        };
        let observer = i == turn.other;
        let speaker = i == turn.speaker;
        let side = if observer { turn.addressed } else { turn.other };
        let (Some(here), Some(look), Some(across)) =
            (stands[i], stands[turn.gaze(i)], stands[side])
        else {
            return;
        };
        let dt = dt.clamp(0., 0.1);
        self.elapsed += dt;
        let lag = if speaker {
            0.
        } else {
            0.05 + 0.11 * (1. - who.quick) + if observer { 0.12 } else { 0. }
        };
        let changed = self.turn != Some(turn);
        if changed || self.cue != Some(act.cue) {
            self.from = self.last;
            self.blend = 0.;
            self.cue = Some(act.cue);
        }
        if changed {
            self.turn = Some(turn);
            // Blink through a large refixation. A change of role alone need
            // not close the eyes, nor interrupt an existing blink.
            let ray = |p: Vec3| (p - here.eyes).normalize_or_zero();
            if self.blink.is_none_or(|age| age > 1.1)
                && self.eyes.is_some_and(|p| ray(p).dot(ray(look.eyes)) < 0.76)
            {
                self.blink = Some(-lag);
            }
        }
        if let Some(age) = &mut self.blink {
            d.blink = d.blink.max(0.78 * figure::closure(*age));
            *age += dt;
        }

        let quiet = smooth(trio.quiet / 0.45);
        let glance = if observer {
            smooth((trio.age - 0.94) / 0.26)
                * swell(trio.progress, 0.59, 0.10, 0.79, 0.18)
                * (1. - quiet)
        } else {
            0.
        };
        let returning = if side == me {
            smooth((trio.quiet - 0.58) / 0.45)
        } else {
            0.
        };
        let target = look.eyes.lerp(across.eyes, (0.90 * glance).max(returning));

        // Alternate fixations between the speaker's eyes and the moving
        // lips. Only the pupils make these small, individually timed shifts.
        let phase = self.elapsed * (0.83 + 0.37 * who.quick) + unit(who.seed, 884, 0);
        let beat = phase.floor() as u64;
        let right = (target - here.eyes).cross(Vec3::Y).normalize_or_zero();
        let across_face = 0.027 * (2. * unit(who.seed, 885, beat) - 1.);
        let mouth = if !speaker && unit(who.seed, 886, beat) < 0.36 {
            0.068 * swell(phase.fract(), 0.13, 0.10, 0.40, 0.12) * (1. - quiet)
        } else {
            0.
        };
        let fixation = target + right * across_face - Vec3::Y * mouth;
        let eyes = self.eyes.get_or_insert(fixation);
        let head = self.head.get_or_insert(target);
        // Integrate from the last rendered intention, including a partial
        // glance if somebody interrupts. Keep the head behind the eyes.
        let step = |delay: f32| (trio.age - lag - delay).clamp(0., dt);
        *eyes = eyes.lerp(fixation, 1. - (-33. * step(0.)).exp());
        *head = head.lerp(target, 1. - (-(6.5 + 2.0 * who.quick) * step(0.075)).exp());
        d.eye_target = Some(*eyes);
        d.look = Some(*head);

        trio.express(d, [i, me], who, lag, glance);
        // Cross-fade from the actual previous pose even if a second change
        // interrupts the first. Keep consonant closures and vowels on time.
        let goal = d.mood;
        let mut face = self.from.pass(
            goal,
            smooth(self.blend / 0.24),
            smooth(self.blend / 0.33),
            smooth(self.blend / 0.38),
        );
        if d.articulating || d.voiced {
            face.open = goal.open;
            face.round = goal.round;
            face.press = goal.press;
            face.pout = goal.pout;
            face.stretch = goal.stretch;
        }
        self.last = face;
        d.mood = face;
        self.lean += (d.bearing.toward - self.lean) * (1. - (-7. * dt).exp());
        d.bearing.toward = self.lean;
        self.blend += dt;
    }
}
