use chronicles_ids::{CharacterId, EventId, MemoryConsolidationId};
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};

/// A source retained by an observer-authored consolidation record.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MemoryConsolidationSource {
    /// A directly referenced event for which this observer has an event memory.
    Event(EventId),
    /// An earlier consolidation belonging to the same observer.
    Consolidation(MemoryConsolidationId),
}

/// An explicit, durable grouping of an observer's existing memories.
///
/// The summary is supplied by the caller. This type does not generate,
/// interpret, rank, compress, or discard memories. Every source remains
/// addressable after this record is added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryConsolidation {
    pub id: MemoryConsolidationId,
    pub observer: CharacterId,
    pub sources: Vec<MemoryConsolidationSource>,
    pub summary: String,
    pub created_on: GameDate,
}

impl MemoryConsolidation {
    /// Returns the number of direct source references in this record.
    pub fn source_count(&self) -> usize {
        self.sources.len()
    }

    /// Returns the number of event memories referenced directly by this record.
    pub fn direct_event_count(&self) -> usize {
        self.sources
            .iter()
            .filter(|source| matches!(source, MemoryConsolidationSource::Event(_)))
            .count()
    }

    /// Returns the number of earlier consolidations referenced by this record.
    pub fn prior_consolidation_count(&self) -> usize {
        self.sources
            .iter()
            .filter(|source| matches!(source, MemoryConsolidationSource::Consolidation(_)))
            .count()
    }

    /// Iterates direct event references in the caller-provided order.
    pub fn event_sources(&self) -> impl Iterator<Item = &EventId> {
        self.sources.iter().filter_map(|source| match source {
            MemoryConsolidationSource::Event(id) => Some(id),
            MemoryConsolidationSource::Consolidation(_) => None,
        })
    }

    /// Iterates prior consolidation references in the caller-provided order.
    pub fn consolidation_sources(
        &self,
    ) -> impl Iterator<Item = &MemoryConsolidationId> {
        self.sources.iter().filter_map(|source| match source {
            MemoryConsolidationSource::Event(_) => None,
            MemoryConsolidationSource::Consolidation(id) => Some(id),
        })
    }
}




/// Read-only counts for an observer's explicit consolidation graph.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MemoryConsolidationStats {
    pub consolidation_count: usize,
    pub direct_event_references: usize,
    pub prior_consolidation_references: usize,
    pub unique_referenced_events: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Character, EventKnowledgeSource, EventMemory, WorldFactEvent, WorldFactKind, WorldState};
    use chronicles_ids::VillageId;

    fn date(day: u8) -> GameDate {
        GameDate::new(20, 1, day).unwrap()
    }

    fn character(id: &str) -> Character {
        Character {
            id: CharacterId::from(id),
            name: id.to_owned(),
            birth_date: date(1),
            home_village: None,
        }
    }

    fn event(id: &str, participant: &str, day: u8) -> WorldFactEvent {
        WorldFactEvent {
            id: EventId::from(id),
            kind: WorldFactKind::CharacterBorn,
            participants: vec![CharacterId::from(participant)],
            location: None::<VillageId>,
            occurred_on: date(day),
            severity: None,
        }
    }

    fn memory(source: EventKnowledgeSource) -> EventMemory {
        EventMemory {
            source,
            valence: Some(10),
            interpretation: Some("A remembered event".to_owned()),
        }
    }

    fn prepared_world() -> WorldState {
        let mut world = WorldState { date: Some(date(10)), ..WorldState::default() };
        world.add_character(character("chr_observer")).unwrap();
        world.add_character(character("chr_subject")).unwrap();
        for (id, day) in [("evt_first", 2), ("evt_second", 3), ("evt_third", 4)] {
            world.record_world_event(event(id, "chr_subject", day)).unwrap();
            world.record_event_memory(
                &CharacterId::from("chr_observer"),
                &EventId::from(id),
                memory(EventKnowledgeSource::Witnessed),
            ).unwrap();
        }
        world
    }

    fn consolidation(
        id: &str,
        sources: Vec<MemoryConsolidationSource>,
        created_day: u8,
    ) -> MemoryConsolidation {
        MemoryConsolidation {
            id: MemoryConsolidationId::from(id),
            observer: CharacterId::from("chr_observer"),
            sources,
            summary: "A caller-authored account of related events.".to_owned(),
            created_on: date(created_day),
        }
    }

    #[test]
    fn records_explicit_grouping_without_removing_source_memories() {
        let mut world = prepared_world();
        let record = consolidation("memc_001", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
            MemoryConsolidationSource::Event(EventId::from("evt_second")),
        ], 5);

        assert_eq!(world.record_memory_consolidation(record.clone()), Ok(true));
        assert_eq!(world.memory_consolidation(
            &CharacterId::from("chr_observer"),
            &MemoryConsolidationId::from("memc_001"),
        ).unwrap(), Some(&record));
        assert_eq!(world.event_memories_of(&CharacterId::from("chr_observer")).unwrap().len(), 3);
        assert_eq!(world.world_events.len(), 3);
    }

    #[test]
    fn exact_retry_is_idempotent_and_does_not_duplicate_records() {
        let mut world = prepared_world();
        let record = consolidation("memc_retry", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 5);

        assert_eq!(world.record_memory_consolidation(record.clone()), Ok(true));
        assert_eq!(world.record_memory_consolidation(record), Ok(false));
        assert_eq!(world.memory_consolidations_of(&CharacterId::from("chr_observer")).unwrap().len(), 1);
    }

    #[test]
    fn reused_id_with_different_content_is_rejected() {
        let mut world = prepared_world();
        let original = consolidation("memc_collision", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 5);
        world.record_memory_consolidation(original.clone()).unwrap();

        let mut changed = original;
        changed.summary = "Different account".to_owned();
        assert_eq!(
            world.record_memory_consolidation(changed),
            Err(crate::WorldError::MemoryConsolidationAlreadyExists(
                MemoryConsolidationId::from("memc_collision"),
            )),
        );
    }

    #[test]
    fn observer_must_exist() {
        let mut world = prepared_world();
        let mut record = consolidation("memc_missing_observer", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 5);
        record.observer = CharacterId::from("chr_missing");

        assert_eq!(
            world.record_memory_consolidation(record),
            Err(crate::WorldError::MemoryConsolidationObserverNotFound(
                CharacterId::from("chr_missing"),
            )),
        );
    }

    #[test]
    fn empty_id_sources_and_summary_are_rejected() {
        let mut world = prepared_world();
        let empty_id = consolidation("", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 5);
        assert_eq!(
            world.record_memory_consolidation(empty_id),
            Err(crate::WorldError::InvalidMemoryConsolidationId),
        );

        let no_sources = consolidation("memc_empty_sources", vec![], 5);
        assert_eq!(
            world.record_memory_consolidation(no_sources),
            Err(crate::WorldError::MemoryConsolidationHasNoSources),
        );

        let mut no_summary = consolidation("memc_empty_summary", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 5);
        no_summary.summary = "  ".to_owned();
        assert_eq!(
            world.record_memory_consolidation(no_summary),
            Err(crate::WorldError::EmptyMemoryConsolidationSummary),
        );
    }

    #[test]
    fn every_direct_event_source_must_be_remembered_by_the_observer() {
        let mut world = prepared_world();
        let record = consolidation("memc_unremembered", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_missing_memory")),
        ], 5);

        assert_eq!(
            world.record_memory_consolidation(record),
            Err(crate::WorldError::MemoryConsolidationEventMemoryNotFound(
                EventId::from("evt_missing_memory"),
            )),
        );
    }

    #[test]
    fn duplicate_sources_are_rejected() {
        let mut world = prepared_world();
        let event_source = MemoryConsolidationSource::Event(EventId::from("evt_first"));
        let record = consolidation("memc_duplicate_source", vec![
            event_source.clone(),
            event_source,
        ], 5);

        assert_eq!(
            world.record_memory_consolidation(record),
            Err(crate::WorldError::DuplicateMemoryConsolidationSource),
        );
    }

    #[test]
    fn future_consolidation_dates_are_rejected() {
        let mut world = prepared_world();
        let record = consolidation("memc_future", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 11);

        assert_eq!(
            world.record_memory_consolidation(record),
            Err(crate::WorldError::MemoryConsolidationAfterWorldDate),
        );
    }

    #[test]
    fn consolidation_cannot_predate_any_event_source() {
        let mut world = prepared_world();
        let record = consolidation("memc_before_event", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_third")),
        ], 3);

        assert_eq!(
            world.record_memory_consolidation(record),
            Err(crate::WorldError::MemoryConsolidationBeforeSource),
        );
    }

    #[test]
    fn prior_consolidation_must_exist_for_the_same_observer() {
        let mut world = prepared_world();
        let record = consolidation("memc_missing_prior", vec![
            MemoryConsolidationSource::Consolidation(MemoryConsolidationId::from("memc_unknown")),
        ], 5);

        assert_eq!(
            world.record_memory_consolidation(record),
            Err(crate::WorldError::MemoryConsolidationSourceNotFound(
                MemoryConsolidationId::from("memc_unknown"),
            )),
        );
    }

    #[test]
    fn later_consolidations_can_reference_earlier_consolidations() {
        let mut world = prepared_world();
        let first = consolidation("memc_first", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
            MemoryConsolidationSource::Event(EventId::from("evt_second")),
        ], 5);
        world.record_memory_consolidation(first.clone()).unwrap();

        let second = consolidation("memc_second", vec![
            MemoryConsolidationSource::Consolidation(first.id.clone()),
            MemoryConsolidationSource::Event(EventId::from("evt_third")),
        ], 6);
        world.record_memory_consolidation(second.clone()).unwrap();

        assert_eq!(second.source_count(), 2);
        assert_eq!(second.direct_event_count(), 1);
        assert_eq!(second.prior_consolidation_count(), 1);
        assert_eq!(second.event_sources().cloned().collect::<Vec<_>>(), vec![EventId::from("evt_third")]);
        assert_eq!(second.consolidation_sources().cloned().collect::<Vec<_>>(), vec![first.id]);
    }

    #[test]
    fn prior_consolidation_cannot_be_referenced_before_its_creation() {
        let mut world = prepared_world();
        let first = consolidation("memc_old", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 7);
        world.record_memory_consolidation(first.clone()).unwrap();

        let earlier = consolidation("memc_earlier", vec![
            MemoryConsolidationSource::Consolidation(first.id),
        ], 6);
        assert_eq!(
            world.record_memory_consolidation(earlier),
            Err(crate::WorldError::MemoryConsolidationBeforeSource),
        );
    }

    #[test]
    fn consolidation_records_are_isolated_by_observer() {
        let mut world = prepared_world();
        world.add_character(character("chr_other")).unwrap();
        world.record_event_memory(
            &CharacterId::from("chr_other"),
            &EventId::from("evt_first"),
            memory(EventKnowledgeSource::Inferred),
        ).unwrap();

        let mut other_record = consolidation("memc_other", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 5);
        other_record.observer = CharacterId::from("chr_other");
        world.record_memory_consolidation(other_record).unwrap();

        assert!(world.memory_consolidations_of(&CharacterId::from("chr_observer")).unwrap().is_empty());
        assert_eq!(world.memory_consolidations_of(&CharacterId::from("chr_other")).unwrap().len(), 1);
    }

    #[test]
    fn query_order_is_stable_by_consolidation_id() {
        let mut world = prepared_world();
        for id in ["memc_z", "memc_a", "memc_m"] {
            world.record_memory_consolidation(consolidation(id, vec![
                MemoryConsolidationSource::Event(EventId::from("evt_first")),
            ], 5)).unwrap();
        }
        let ids = world.memory_consolidations_of(&CharacterId::from("chr_observer"))
            .unwrap().into_iter().map(|record| record.id).collect::<Vec<_>>();
        assert_eq!(ids, vec![
            MemoryConsolidationId::from("memc_a"),
            MemoryConsolidationId::from("memc_m"),
            MemoryConsolidationId::from("memc_z"),
        ]);
    }

    #[test]
    fn removing_observer_removes_their_consolidations_but_not_shared_facts() {
        let mut world = prepared_world();
        world.record_memory_consolidation(consolidation("memc_remove", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 5)).unwrap();

        world.remove_character(&CharacterId::from("chr_observer")).unwrap();
        assert!(!world.memory_consolidations.contains_key(&CharacterId::from("chr_observer")));
        assert!(world.world_event(&EventId::from("evt_first")).is_some());
        assert!(world.characters.contains_key(&CharacterId::from("chr_subject")));
    }

    #[test]
    fn consolidation_round_trips_through_world_serialization() {
        let mut world = prepared_world();
        let record = consolidation("memc_serde", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 5);
        world.record_memory_consolidation(record.clone()).unwrap();

        let json = serde_json::to_string(&world).unwrap();
        let restored: WorldState = serde_json::from_str(&json).unwrap();
        assert_eq!(
            restored.memory_consolidation(
                &CharacterId::from("chr_observer"),
                &MemoryConsolidationId::from("memc_serde"),
            ).unwrap(),
            Some(&record),
        );
        assert_eq!(restored.event_memories, world.event_memories);
        assert_eq!(restored.world_events, world.world_events);
    }

    #[test]
    fn legacy_world_without_consolidations_remains_loadable() {
        let legacy: WorldState = serde_json::from_str(
            r#"{"date":null,"characters":{}}"#,
        ).unwrap();
        assert!(legacy.memory_consolidations.is_empty());
    }

    #[test]
    fn helper_counts_distinguish_direct_events_from_prior_records() {
        let mut world = prepared_world();
        let first = consolidation("memc_stats_a", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
            MemoryConsolidationSource::Event(EventId::from("evt_second")),
        ], 5);
        world.record_memory_consolidation(first.clone()).unwrap();
        let second = consolidation("memc_stats_b", vec![
            MemoryConsolidationSource::Consolidation(first.id),
            MemoryConsolidationSource::Event(EventId::from("evt_third")),
        ], 6);
        world.record_memory_consolidation(second.clone()).unwrap();

        assert_eq!(second.source_count(), 2);
        assert_eq!(second.direct_event_count(), 1);
        assert_eq!(second.prior_consolidation_count(), 1);
    }

    #[test]
    fn consolidation_source_iterators_preserve_declared_order() {
        let record = consolidation("memc_order", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_third")),
            MemoryConsolidationSource::Consolidation(MemoryConsolidationId::from("memc_prior")),
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 6);

        assert_eq!(
            record.event_sources().cloned().collect::<Vec<_>>(),
            vec![EventId::from("evt_third"), EventId::from("evt_first")],
        );
        assert_eq!(
            record.consolidation_sources().cloned().collect::<Vec<_>>(),
            vec![MemoryConsolidationId::from("memc_prior")],
        );
    }

    #[test]
    fn source_count_helpers_handle_event_only_and_nested_only_records() {
        let events = consolidation("memc_events", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
            MemoryConsolidationSource::Event(EventId::from("evt_second")),
        ], 5);
        assert_eq!(events.source_count(), 2);
        assert_eq!(events.direct_event_count(), 2);
        assert_eq!(events.prior_consolidation_count(), 0);

        let nested = consolidation("memc_nested", vec![
            MemoryConsolidationSource::Consolidation(MemoryConsolidationId::from("memc_prior")),
        ], 5);
        assert_eq!(nested.source_count(), 1);
        assert_eq!(nested.direct_event_count(), 0);
        assert_eq!(nested.prior_consolidation_count(), 1);
    }

    #[test]
    fn summary_whitespace_is_rejected_without_mutating_existing_records() {
        let mut world = prepared_world();
        let valid = consolidation("memc_valid_before_invalid", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 5);
        world.record_memory_consolidation(valid).unwrap();
        let invalid = consolidation("memc_invalid_summary", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_second")),
        ], 5);
        let mut invalid = invalid;
        invalid.summary = "\n \t".to_owned();

        assert_eq!(
            world.record_memory_consolidation(invalid),
            Err(crate::WorldError::EmptyMemoryConsolidationSummary),
        );
        assert_eq!(world.memory_consolidations_of(&CharacterId::from("chr_observer")).unwrap().len(), 1);
    }

    #[test]
    fn failed_source_validation_does_not_partially_insert_record() {
        let mut world = prepared_world();
        let record = consolidation("memc_atomic_failure", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
            MemoryConsolidationSource::Event(EventId::from("evt_unknown")),
        ], 5);

        assert!(world.record_memory_consolidation(record).is_err());
        assert!(world.memory_consolidations_of(&CharacterId::from("chr_observer")).unwrap().is_empty());
    }

    #[test]
    fn serialization_preserves_source_order_and_summary_exactly() {
        let mut world = prepared_world();
        let record = consolidation("memc_exact_serde", vec![
            MemoryConsolidationSource::Event(EventId::from("evt_third")),
            MemoryConsolidationSource::Event(EventId::from("evt_first")),
        ], 6);
        world.record_memory_consolidation(record.clone()).unwrap();

        let encoded = serde_json::to_string(&world).unwrap();
        let decoded: WorldState = serde_json::from_str(&encoded).unwrap();
        assert_eq!(
            decoded.memory_consolidation(&record.observer, &record.id).unwrap(),
            Some(&record),
        );
    }

    #[test]
    fn source_events_may_be_referenced_by_multiple_consolidations() {
        let mut world = prepared_world();
        for id in ["memc_one", "memc_two"] {
            let record = consolidation(id, vec![
                MemoryConsolidationSource::Event(EventId::from("evt_first")),
            ], 5);
            assert_eq!(world.record_memory_consolidation(record), Ok(true));
        }
        assert_eq!(world.memory_consolidations_of(&CharacterId::from("chr_observer")).unwrap().len(), 2);
        assert_eq!(world.event_memories_of(&CharacterId::from("chr_observer")).unwrap().len(), 3);
    }

    #[test]
    fn consolidation_records_can_be_empty_for_other_observers_without_cross_leakage() {
        let mut world = prepared_world();
        world.add_character(character("chr_unrelated")).unwrap();
        assert!(world.memory_consolidations_of(&CharacterId::from("chr_unrelated")).unwrap().is_empty());
        assert!(world.memory_consolidations_of(&CharacterId::from("chr_observer")).unwrap().is_empty());
    }

    #[test]
    fn query_of_unknown_observer_returns_character_not_found() {
        let world = prepared_world();
        assert_eq!(
            world.memory_consolidations_of(&CharacterId::from("chr_missing")),
            Err(crate::WorldError::CharacterNotFound(CharacterId::from("chr_missing"))),
        );
    }

}
