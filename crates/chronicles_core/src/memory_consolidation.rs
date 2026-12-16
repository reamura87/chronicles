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
