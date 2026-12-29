//! One clock for the camera and the three performers. The active input session
//! can change before its owner has spoken, including during a queued reply.
use super::*;
mod attention;
pub(in crate::talk) use attention::Attention;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::talk) struct Exchange {
    pub speaker: usize,
    pub addressed: usize,
    pub other: usize,
    pub line: usize,
}

impl Exchange {
    fn gaze(self, i: usize) -> usize {
        if i == self.speaker {
            self.addressed
        } else {
            self.speaker
        }
    }
}

#[derive(Default)]
pub(in crate::talk) struct Trio {
    pub turn: Option<Exchange>,
    pub age: f32,
    pub quiet: f32,
    act: Option<Act>,
    cue_age: f32,
    pub progress: f32,
}

pub(in crate::talk) fn sync(talk: &mut Talk, me: usize, dt: f32) {
    let Some(trio) = &mut talk.trio else { return };
    let (Some(s), [other]) = (talk.session.as_ref(), talk.companions.as_slice()) else {
        *trio = default();
        return;
    };
    if s.leaving {
        return;
    }
    trio.age += dt;
    trio.cue_age += dt;
    // Only the current session advances narration. An empty entry is the
    // routing marker for a chime-in and must never earn the player a cut.
    let Some(line) = s.log.last().filter(|e| !e.text.is_empty() && !e.done()) else {
        trio.quiet += dt;
        return;
    };
    let (speaker, addressed, other) = if !line.npc {
        (me, s.partner, other.partner)
    } else if talk.banter_target == Some(other.partner) {
        (s.partner, other.partner, me)
    } else {
        (s.partner, me, other.partner)
    };
    let turn = Exchange {
        speaker,
        addressed,
        other,
        line: s.log.len(),
    };
    if trio.turn != Some(turn) {
        trio.turn = Some(turn);
        trio.age = 0.;
        trio.act = None;
        debug!("Trio: {speaker} -> {addressed}, listener {other}");
    }
    let act = if line.npc {
        s.worn()
    } else {
        Act::plain(player_cue(s), 0.85, 0)
    };
    if trio.act.is_none_or(|before| !before.same(&act)) {
        trio.cue_age = 0.;
    }
    trio.act = Some(act);
    trio.progress = (line.shown / line.letters().max(1.)).clamp(0., 1.);
    trio.quiet = 0.;
}

/// Reuse the reading of the submitted line. The speaker's intent and the
/// recipient's judgement can differ, especially for an intimate admission.
fn player_cue(s: &Session) -> Cue {
    use chronicles_mind::act::Act as Intent;
    let Some(Turn::Reply(turn)) = s.waiting.as_ref().map(|w| &w.turn) else {
        return Cue::Calm;
    };
    let line = &turn.analysis;
    if line.question {
        Cue::Curious
    } else if line.has(Intent::Apologize) {
        Cue::Ashamed
    } else if line.has(Intent::Warn) {
        Cue::Worried
    } else if !line.negated && (line.has(Intent::Threaten) || line.has(Intent::Insult)) {
        Cue::Angry
    } else if !line.negated
        && (line.tender > 0. || line.has(Intent::Flirt) || line.has(Intent::Confess))
    {
        Cue::Love
    } else if !line.negated
        && (line.has(Intent::Compliment) || line.has(Intent::Thank) || line.has(Intent::Greet))
    {
        Cue::Smile
    } else {
        Cue::Calm
    }
}

impl Trio {
    /// Desired expression and hand movement. Each performer carries their
    /// own timing and gaze through changes of role.
    fn express(
        &self,
        d: &mut figure::Direction,
        [i, me]: [usize; 2],
        who: Persona,
        lag: f32,
        glance: f32,
    ) {
        let (Some(turn), Some(act)) = (self.turn, self.act) else {
            return;
        };
        let peripheral = i == turn.other;
        let talking = i == turn.speaker;
        let t = self.age - lag;
        let weight = 1. - smooth(self.quiet / 0.55);
        if talking {
            if act.cue == Cue::Curious {
                d.mood.brow += 0.26 * swell(self.progress, 0.36, 0.39, 0.93, 0.07) * weight;
            }
            if i == me {
                let emphasis = swell(self.progress, 0., 0.28, 0.85, 0.15) * weight;
                match act.cue {
                    Cue::Curious if self.quiet == 0. => {
                        d.reach = Some(Reach::Ask {
                            progress: self.progress.max((self.age / 2.25).min(1.)),
                        });
                    }
                    Cue::Smile | Cue::Love => {
                        d.mood.smile += 0.41 * emphasis;
                        d.mood.dimple += 0.23 * emphasis;
                        d.mood.squint += 0.14 * emphasis;
                        d.bearing.toward += 0.21 * emphasis;
                    }
                    Cue::Ashamed | Cue::Worried => {
                        d.mood.inner += 0.32 * emphasis;
                        d.mood.head.x += 0.15 * emphasis;
                    }
                    Cue::Angry => {
                        d.mood.knit += 0.56 * emphasis;
                        d.mood.flare += 0.32 * emphasis;
                    }
                    _ => {}
                }
            }
            return;
        }
        let listen = swell(t, 0.09, 0.44, 1.3, 0.76) * weight;
        let sign = if who.seed & 1 == 0 { 1. } else { -1. };
        if peripheral {
            d.mood.head.z -= sign * 0.15 * listen;
            d.mood.arch.x += 0.14 * glance;
        } else {
            d.bearing.toward += 0.17 * listen;
            d.mood.head.z += sign * 0.11 * listen;
            if act.cue == Cue::Curious {
                d.mood.inner += 0.25 * listen;
                d.mood.brow += 0.22 * listen;
            }
        }
        performance::Listener::react_at(
            self.cue_age - lag,
            d,
            who,
            act,
            if peripheral { 0.70 } else { 0.12 },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use figure::Direction;

    const DT: f32 = 1. / 60.;
    const TURN: Exchange = Exchange {
        speaker: 0,
        addressed: 1,
        other: 2,
        line: 1,
    };

    fn stands() -> [Option<stage::Stand>; 3] {
        [
            Vec3::ZERO,
            Vec3::new(-0.56, 0., -1.8),
            Vec3::new(0.56, 0., -1.8),
        ]
        .map(|at| {
            let mut stand = stage::Stand::default();
            stand.at = at;
            stand.eyes = at + Vec3::Y * 1.55;
            Some(stand)
        })
    }

    fn frame(
        attention: &mut Attention,
        i: usize,
        turn: Exchange,
        cue: Cue,
        frame: u32,
        mut d: Direction,
    ) -> Direction {
        let age = frame as f32 * DT;
        let trio = Trio {
            turn: Some(turn),
            act: Some(Act::plain(cue, 1., 0)),
            age,
            cue_age: age,
            progress: age / 2.25,
            ..default()
        };
        let who = Persona {
            seed: 2,
            quick: 0.5,
            seeds: default(),
        };
        attention.direct(&trio, &mut d, [i, 0], who, &stands(), DT);
        d
    }

    #[test]
    fn group_listener_eyes_lead_head_without_moving_the_body_or_speaking() {
        let eyes = |i: usize| stands()[i].unwrap().eyes;
        let start = Direction {
            look: Some(eyes(2)),
            ..default()
        };
        let mut attention = Attention::from_pose(&start);
        for n in 0..=51 {
            let d = frame(&mut attention, 1, TURN, Cue::Curious, n, default());
            assert_eq!(d.toward, None);
            assert!(!d.articulating && !d.voiced && d.speech == 0.);
            if n <= 6 {
                assert_eq!(d.eye_target, start.look);
                assert_eq!(d.look, start.look);
            } else if n == 12 {
                assert!(d.eye_target.unwrap().distance(eyes(0)) < 0.15);
                assert!(d.look.unwrap().distance(eyes(0)) > 1.);
                assert!(d.blink > 0.5);
            } else if n == 51 {
                assert!(d.look.unwrap().distance(eyes(0)) < 0.02);
                assert!(d.bearing.toward > 0.1 && d.mood.brow > 0.);
            }
        }
    }

    #[test]
    fn group_reactions_follow_the_tone_and_the_addressee() {
        let pose = |i, cue| {
            let mut attention = Attention::default();
            for n in 0..45 {
                frame(&mut attention, i, TURN, cue, n, default());
            }
            frame(&mut attention, i, TURN, cue, 45, default())
        };
        assert!(pose(1, Cue::Smile).mood.smile > pose(2, Cue::Smile).mood.smile);
        assert!(pose(1, Cue::Sad).mood.knit > 0.);
        assert!(pose(1, Cue::Curious).bearing.toward > pose(2, Cue::Curious).bearing.toward);
    }

    #[test]
    fn interrupted_glance_and_expression_continue_from_the_previous_frame() {
        let mut attention = Attention::default();
        let mut previous = Direction::default();
        for n in 0..=99 {
            previous = frame(&mut attention, 2, TURN, Cue::Smile, n, default());
        }
        let eyes = |i: usize| stands()[i].unwrap().eyes;
        let glance = previous.eye_target.unwrap();
        assert!(glance.distance(eyes(1)) < glance.distance(eyes(0)));
        assert_ne!(glance, eyes(1));
        let reply = Exchange {
            speaker: 2,
            addressed: 0,
            other: 1,
            line: 2,
        };
        let speaking = Direction {
            articulating: true,
            mood: Expression {
                round: 0.6,
                knit: 0.7,
                ..default()
            },
            ..default()
        };
        for n in 0..=5 {
            let d = frame(&mut attention, 2, reply, Cue::Angry, n, speaking);
            if n == 0 {
                assert_eq!(d.look, previous.look);
                assert_eq!(d.eye_target, previous.eye_target);
                assert_eq!(d.mood.head, previous.mood.head);
                assert_eq!(d.mood.smile, previous.mood.smile);
                assert_eq!(d.mood.knit, previous.mood.knit);
            }
            assert_eq!(d.mood.round, 0.6);
            previous = d;
        }
        let interrupted = frame(&mut attention, 2, TURN, Cue::Curious, 0, default());
        assert_eq!(interrupted.eye_target, previous.eye_target);
        assert_eq!(interrupted.look, previous.look);
        assert_eq!(interrupted.mood, previous.mood);
    }

    #[test]
    fn group_gesture_already_in_progress_continues_across_role_changes() {
        use chronicles_motion::{act::Act::HandToChin, person::Doing};
        let mut attention = Attention::default();
        let busy = Direction {
            act: Some(Doing {
                act: HandToChin,
                own: 2,
                seed: 2,
                strength: 1.,
                age: 0.3,
                turn: 1,
            }),
            ..default()
        };
        let other = Exchange {
            addressed: 2,
            other: 1,
            ..TURN
        };
        for turn in [TURN, other, TURN] {
            let d = frame(&mut attention, 1, turn, Cue::Curious, 0, busy);
            assert_eq!(d.act, busy.act);
        }
    }
}
