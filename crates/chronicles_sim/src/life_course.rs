use std::collections::BTreeMap;

use chronicles_ids::CharacterId;
use chronicles_time::GameDate;

/// Slow life-course checks run independently from moment-to-moment NPC behaviour.
/// These are scheduling categories, not outcomes or calibrated probabilities.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LifeCourseEventKind {
    MortalityCheck,
    FertilityCheck,
    IllnessCheck,
    RecoveryCheck,
}

/// A deterministic, date-based request to evaluate one character's life-course state.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct ScheduledLifeCourseEvent {
    pub date: GameDate,
    pub character: CharacterId,
    pub kind: LifeCourseEventKind,
}

/// Date-indexed event queue. Same character + kind can have only one pending
/// event; scheduling it again replaces its previous date.
#[derive(Debug, Default)]
pub struct LifeCourseScheduler {
    events: BTreeMap<GameDate, Vec<ScheduledLifeCourseEvent>>,
}

// A date is a structured key, so persist the ordered events as a sequence
// instead of relying on a JSON object key conversion.
impl serde::Serialize for LifeCourseScheduler {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.events.values().flatten())
    }
}

impl LifeCourseScheduler {
    pub fn schedule(&mut self, date: GameDate, character: CharacterId, kind: LifeCourseEventKind) {
        self.cancel(&character, kind);

        let event = ScheduledLifeCourseEvent {
            date,
            character,
            kind,
        };
        let bucket = self.events.entry(date).or_default();
        bucket.push(event);
        bucket.sort_by(|left, right| {
            (&left.character, left.kind).cmp(&(&right.character, right.kind))
        });
    }

    pub fn cancel(&mut self, character: &CharacterId, kind: LifeCourseEventKind) -> bool {
        let mut removed = false;
        self.events.retain(|_, bucket| {
            let old_len = bucket.len();
            bucket.retain(|event| event.character != *character || event.kind != kind);
            removed |= bucket.len() != old_len;
            !bucket.is_empty()
        });
        removed
    }

    /// Removes and returns every event due on or before the supplied date.
    /// Results are ordered by date, then persistent character ID, then kind.
    pub fn drain_due(&mut self, through: GameDate) -> Vec<ScheduledLifeCourseEvent> {
        let due_dates: Vec<_> = self
            .events
            .range(..=through)
            .map(|(date, _)| *date)
            .collect();
        let mut due = Vec::new();
        for date in due_dates {
            if let Some(mut bucket) = self.events.remove(&date) {
                due.append(&mut bucket);
            }
        }
        due
    }

    /// Cancels every pending life-course check for a character.
    pub fn cancel_character(&mut self, character: &CharacterId) -> usize {
        let mut removed = 0;
        self.events.retain(|_, bucket| {
            let old_len = bucket.len();
            bucket.retain(|event| event.character != *character);
            removed += old_len - bucket.len();
            !bucket.is_empty()
        });
        removed
    }

    pub fn pending_count(&self) -> usize {
        self.events.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(day: u8) -> GameDate {
        GameDate::new(10, 1, day).unwrap()
    }

    #[test]
    fn due_events_are_drained_in_stable_order() {
        let mut scheduler = LifeCourseScheduler::default();
        scheduler.schedule(
            date(3),
            CharacterId::from("chr_b"),
            LifeCourseEventKind::MortalityCheck,
        );
        scheduler.schedule(
            date(2),
            CharacterId::from("chr_a"),
            LifeCourseEventKind::IllnessCheck,
        );
        scheduler.schedule(
            date(2),
            CharacterId::from("chr_a"),
            LifeCourseEventKind::FertilityCheck,
        );
        scheduler.schedule(
            date(4),
            CharacterId::from("chr_c"),
            LifeCourseEventKind::RecoveryCheck,
        );

        let due = scheduler.drain_due(date(3));
        assert_eq!(due.len(), 3);
        assert_eq!(due[0].date, date(2));
        assert_eq!(due[0].kind, LifeCourseEventKind::FertilityCheck);
        assert_eq!(due[1].kind, LifeCourseEventKind::IllnessCheck);
        assert_eq!(due[2].character, CharacterId::from("chr_b"));
        assert_eq!(scheduler.pending_count(), 1);
    }

    #[test]
    fn rescheduling_replaces_the_previous_pending_event() {
        let mut scheduler = LifeCourseScheduler::default();
        let id = CharacterId::from("chr_a");
        scheduler.schedule(date(2), id.clone(), LifeCourseEventKind::MortalityCheck);
        scheduler.schedule(date(8), id.clone(), LifeCourseEventKind::MortalityCheck);

        assert_eq!(scheduler.pending_count(), 1);
        assert!(scheduler.drain_due(date(7)).is_empty());
        assert_eq!(scheduler.drain_due(date(8))[0].date, date(8));
    }

    #[test]
    fn cancellation_removes_only_the_requested_event_kind() {
        let mut scheduler = LifeCourseScheduler::default();
        let id = CharacterId::from("chr_a");
        scheduler.schedule(date(2), id.clone(), LifeCourseEventKind::MortalityCheck);
        scheduler.schedule(date(2), id.clone(), LifeCourseEventKind::IllnessCheck);

        assert!(scheduler.cancel(&id, LifeCourseEventKind::MortalityCheck));
        assert!(!scheduler.cancel(&id, LifeCourseEventKind::MortalityCheck));
        let due = scheduler.drain_due(date(2));
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].kind, LifeCourseEventKind::IllnessCheck);
    }

    #[test]
    fn cancel_character_removes_all_of_its_pending_checks() {
        let mut scheduler = LifeCourseScheduler::default();
        let id = CharacterId::from("chr_a");
        scheduler.schedule(date(2), id.clone(), LifeCourseEventKind::MortalityCheck);
        scheduler.schedule(date(3), id.clone(), LifeCourseEventKind::IllnessCheck);
        scheduler.schedule(
            date(3),
            CharacterId::from("chr_b"),
            LifeCourseEventKind::RecoveryCheck,
        );

        assert_eq!(scheduler.cancel_character(&id), 2);
        assert_eq!(scheduler.cancel_character(&id), 0);
        assert_eq!(scheduler.pending_count(), 1);
    }

    #[test]
    fn draining_a_date_does_not_remove_future_events() {
        let mut scheduler = LifeCourseScheduler::default();
        scheduler.schedule(
            date(5),
            CharacterId::from("chr_a"),
            LifeCourseEventKind::RecoveryCheck,
        );

        assert!(scheduler.drain_due(date(4)).is_empty());
        assert_eq!(scheduler.pending_count(), 1);
    }
}
