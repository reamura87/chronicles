//! Ground-level handoff after first aid. The carrier owns the route and
//! the existing two-body rig moves the patient. No travel time is skipped.
use super::*;

/// Unposted followers can interrupt following the leader to give aid.
/// Their normal movement system already waits for an active rescue.
pub(super) fn companion(folk: &folk::Folk, i: usize) -> bool {
    use chronicles_sim::company::Role;
    !folk.alert
        && !folk.duty.contains(&i)
        && matches!(folk.follower(i), Some(Role::Companion | Role::Soldier))
        && !folk.on_road(i)
        && !folk.seeking(i)
        && roster::with_active(|r| folk.company.post(&r.entries[i].id).is_none())
}

/// Check the short line of contact only at transitions. Two people on
/// opposite sides of a thin wall may be within reach on the map.
pub(super) fn in_reach(area: &chronicles_core::WalkArea, a: GroundPoint, b: GroundPoint) -> bool {
    let distance = hail::metres(a, b);
    distance <= REACH
        && (1..=(distance * 10.).ceil() as u32).all(|step| area.open(a.road_step(b, step)))
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Lift,
    Walk(GroundPoint),
    Lower,
    Treat(f32),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Transport {
    pub healer: usize,
    phase: Phase,
}

impl Help {
    pub(super) fn kneels(&self, i: usize) -> bool {
        match self.transport {
            Some(t) => t.healer == i && matches!(t.phase, Phase::Treat(_)),
            None => self.by == i,
        }
    }

    pub(super) fn cancel(
        &self,
        folk: &mut folk::Folk,
        engine: &mut SimulationEngine,
        control: &direct::Control,
        together: &mut Together,
    ) {
        if self.transport.is_some() && together.with(self.by, self.of) {
            together.part(self.by);
        }
        if self.by < folk.minds_slice().len()
            && matches!(folk.errand(self.by), folk::Errand::Seek { to, .. } if *to == self.goal)
        {
            folk.release(engine, &control.area, self.by);
        }
        // Together::tend releases any reserved healer and standing helper
        // as soon as this assignment and the set-down animation end.
    }
}

impl Ailing {
    pub(crate) fn message(&self, i: usize) -> &'static str {
        let now = self.condition(i);
        let trip = self
            .help
            .iter()
            .find(|h| h.of == i)
            .and_then(|h| h.transport);
        match trip.map(|t| t.phase) {
            Some(Phase::Treat(_)) => "Tabib sedang membidai kakimu",
            Some(_) => "Kamu sedang dibawa ke tabib",
            None if now.fall.critical() => "Kondisimu kritis setelah jatuh. Kamu perlu pertolongan",
            None if now.fracture > 0. => "Kamu pingsan. Tulang kakimu patah",
            None => "Kamu pingsan",
        }
    }
}

pub(super) struct Dispatch<'a> {
    pub folk: &'a mut folk::Folk,
    pub engine: &'a mut SimulationEngine,
    pub control: &'a direct::Control,
    pub together: &'a mut Together,
    pub chats: &'a chat::Chats,
    pub talk: &'a mut Talk,
    pub me: usize,
}

impl Dispatch<'_> {
    /// Reserve a living professional once, after first aid. An attending
    /// healer can treat on site. No distant or upstairs care by proximity in XZ.
    pub(super) fn start(&mut self, h: &mut Help, from: GroundPoint) -> bool {
        let Some(patient) = place(self.engine, h.of) else {
            return false;
        };
        let upstairs = self.control.upstairs(h.of);
        if self.control.shared_floor(h.by, h.of).is_none()
            || hail::metres(from, patient) > REACH
            || self.together.busy(h.by)
            || self.together.busy(h.of)
        {
            return false;
        }
        let nearest = (0..self.folk.minds_slice().len())
            .filter_map(|k| {
                if k == self.me
                    || k == h.of
                    || (k != h.by && !self.folk.free(k))
                    || self.control.shared_floor(k, h.of).is_none()
                    || self.together.busy(k)
                    || self.chats.holds(k)
                    || self.talk.session.as_ref().is_some_and(|s| s.partner == k)
                    || !self.folk.society.is_healer(self.folk.mind(k))
                    || !alive(self.engine, k)
                    || self.folk.condition(k).faint
                {
                    return None;
                }
                let at = place(self.engine, k)?;
                let far = hail::metres(at, patient);
                (far <= KNOWS && (!upstairs || reachable(self.control, self.engine, k, h.of)))
                    .then_some((k, at, far))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let Some((healer, at, far)) = nearest else {
            return false;
        };
        let phase = if far <= REACH && reachable(self.control, self.engine, healer, h.of) {
            Phase::Treat(0.)
        } else {
            let goal = hail::beside(&self.control.area, at, from);
            if healer == h.by || !in_reach(&self.control.area, goal, at) {
                return false;
            }
            h.goal = goal;
            self.together.carry_patient(h.by, h.of, self.me);
            Phase::Lift
        };
        if healer != h.by {
            self.folk.take(self.engine, healer);
        }
        h.walked = 0.;
        h.transport = Some(Transport { healer, phase });
        true
    }

    /// No route searches while walking. When interrupted, put the patient
    /// down where the pair really stopped and keep the benefit of first aid.
    pub(super) fn travel(&mut self, h: &mut Help, dt: f32) -> bool {
        let Some(t) = &mut h.transport else {
            return false;
        };
        let k = t.healer;
        if self.me == k
            || self.me == h.by
            || !alive(self.engine, k)
            || !self.folk.along(k)
            || self.control.shared_floor(k, h.of).is_none()
            || self.control.shared_floor(h.by, h.of).is_none()
            || (!matches!(t.phase, Phase::Treat(_)) && self.control.upstairs(h.of))
            || self.folk.condition(k).faint
        {
            return false;
        }
        let Some(at) = place(self.engine, h.by) else {
            return false;
        };
        h.walked += dt;
        if h.walked > COMES {
            return false;
        }
        let paired = self.together.with(h.by, h.of);
        match &mut t.phase {
            Phase::Lift => {
                if !paired {
                    return false;
                }
                if self.together.role(h.by) != Some(together::Role::Bears) {
                    return true;
                }
                let Some(route) = self.control.area.route(at, h.goal, 48) else {
                    return false;
                };
                if route.is_empty() {
                    return false;
                }
                self.folk.lead(self.engine, h.by, &route);
                t.phase = Phase::Walk(at);
            }
            Phase::Walk(last) => {
                if !paired
                    || !self.folk.seeking(h.by)
                    || self.together.role(h.by) != Some(together::Role::Bears)
                {
                    return false;
                }
                if *last != at {
                    *last = at;
                    h.walked = 0.;
                }
                if hail::metres(at, h.goal) < THERE {
                    self.folk.take(self.engine, h.by);
                    self.together.part(h.by);
                    t.phase = Phase::Lower;
                }
            }
            Phase::Lower if !paired => t.phase = Phase::Treat(0.),
            Phase::Lower => {}
            Phase::Treat(seconds) => {
                let Some((doctor, patient)) = place(self.engine, k).zip(place(self.engine, h.of))
                else {
                    return false;
                };
                if hail::metres(doctor, patient) > REACH {
                    return false;
                }
                *seconds += dt;
                if *seconds >= TENDS {
                    if !reachable(self.control, self.engine, k, h.of) {
                        return false;
                    }
                    let who = self.folk.mind(h.of).clone();
                    let healer = self.folk.mind(k).clone();
                    if self.folk.society.splint(&healer, &who) {
                        self.folk.mirror(self.engine, h.of);
                        if self.me == h.of {
                            self.talk.notice =
                                Some(("Kakimu sudah dibidai. Berjalanlah perlahan.".into(), -2.5));
                        }
                    }
                    return false;
                }
            }
        }
        true
    }
}
