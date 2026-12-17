//! Deterministic visual samples on a horizontal plane. The scene provider
//! supplies coordinates, opaque segments and an explicit policy per observer.

use std::collections::{BTreeMap, BTreeSet};

use chronicles_core::{
    BeliefEntity, Observation, ObservationChannel, ObservationSource, WorldError, WorldState,
};
use chronicles_ids::{CharacterId, ObservationId};
use chronicles_time::GameDate;
use thiserror::Error;

pub use chronicles_core::GroundPoint;

/// Closed opaque segment. Touching an endpoint also interrupts sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SightBarrier {
    pub start: GroundPoint,
    pub end: GroundPoint,
}

impl SightBarrier {
    fn blocks(self, a: GroundPoint, b: GroundPoint) -> bool {
        fn overlaps(a: i32, b: i32, c: i32, d: i32) -> bool {
            a.min(b) <= c.max(d) && c.min(d) <= a.max(b)
        }

        let c = self.start;
        let d = self.end;
        overlaps(a.x, b.x, c.x, d.x)
            && overlaps(a.z, b.z, c.z, d.z)
            && a.side(b, c).signum() * a.side(b, d).signum() <= 0
            && c.side(d, a).signum() * c.side(d, b).signum() <= 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisualPolicy {
    /// Inclusive radius in the same units as GroundPoint.
    pub radius: u32,
    /// Maximum number of subjects attended to in this sample.
    pub attention: usize,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VisualScene {
    pub positions: BTreeMap<CharacterId, GroundPoint>,
    pub barriers: Vec<SightBarrier>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SightStatus {
    Seen,
    OutsideRange,
    Occluded,
    OutsideAttention,
    Inactive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SightResult {
    pub subject: CharacterId,
    pub distance_squared: i128,
    pub status: SightStatus,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PerceptionError {
    #[error("observer has no position in the supplied scene")]
    MissingPosition,
    #[error("a deceased observer cannot acquire new observations")]
    InactiveObserver,
    #[error("visual sample requires a non-empty identifier")]
    EmptySample,
    #[error(transparent)]
    World(#[from] WorldError),
}

impl VisualScene {
    pub fn from_world(world: &WorldState, barriers: Vec<SightBarrier>) -> Self {
        Self {
            positions: world.positions().map(|(id, point)| (id.clone(), point)).collect(),
            barriers,
        }
    }

    /// A read-only inspection. Return all candidates for diagnostics, but
    /// spend attention only on unobstructed, living subjects in range.
    pub fn inspect(
        &self,
        world: &WorldState,
        observer: &CharacterId,
        policy: VisualPolicy,
    ) -> Result<Vec<SightResult>, PerceptionError> {
        if !world.character_life(observer)?.is_alive() {
            return Err(PerceptionError::InactiveObserver);
        }
        let origin = *self.positions.get(observer).ok_or(PerceptionError::MissingPosition)?;
        let limit = i128::from(policy.radius).pow(2);
        let mut results = Vec::new();
        for (subject, &point) in &self.positions {
            if subject == observer {
                continue;
            }
            let distance_squared = origin.distance_squared(point);
            let status = if !world.character_life(subject)?.is_alive() {
                SightStatus::Inactive
            } else if distance_squared > limit {
                SightStatus::OutsideRange
            } else if self.barriers.iter().any(|wall| wall.blocks(origin, point)) {
                SightStatus::Occluded
            } else {
                SightStatus::Seen
            };
            results.push(SightResult {
                subject: subject.clone(),
                distance_squared,
                status,
            });
        }
        results.sort_by(|a, b| {
            a.distance_squared.cmp(&b.distance_squared).then_with(|| a.subject.cmp(&b.subject))
        });
        for result in results.iter_mut().filter(|item| item.status == SightStatus::Seen).skip(policy.attention) {
            result.status = SightStatus::OutsideAttention;
        }
        Ok(results)
    }

    /// Prepare only novel records. Check every existing key before the engine
    /// writes anything so that a collision cannot leave a partial sample.
    pub(crate) fn prepare(
        &self,
        world: &WorldState,
        observer: &CharacterId,
        policy: VisualPolicy,
        sample: &str,
        date: GameDate,
    ) -> Result<Vec<Observation>, PerceptionError> {
        if sample.trim().is_empty() {
            return Err(PerceptionError::EmptySample);
        }
        let subjects = self.inspect(world, observer, policy)?
            .into_iter()
            .filter(|result| result.status == SightStatus::Seen)
            .map(|result| result.subject);
        Self::prepare_subjects(world, observer, subjects, sample, date)
    }

    fn prepare_subjects(
        world: &WorldState,
        observer: &CharacterId,
        subjects: impl Iterator<Item = CharacterId>,
        sample: &str,
        date: GameDate,
    ) -> Result<Vec<Observation>, PerceptionError> {
        let mut pending = Vec::new();
        for subject in subjects {
            // Length-prefix the sample to allow separators in both IDs.
            let id = ObservationId(format!("visual:{}:{}:{}", sample.len(), sample, subject.0));
            let observation = Observation {
                id,
                observer: observer.clone(),
                subject: Some(BeliefEntity::Character(subject)),
                description: "A person was in view.".to_owned(),
                channel: ObservationChannel::Visual,
                source: ObservationSource::Direct,
                observed_at: date,
            };
            match world.observation(observer, &observation.id)? {
                Some(existing) if existing == &observation => continue,
                Some(_) => return Err(WorldError::ObservationAlreadyExists(observation.id).into()),
                None => pending.push(observation),
            }
        }
        Ok(pending)
    }
}

/// Runtime continuity for directed sight contacts. A new session starts
/// with an empty set. Only the resulting observations are historical data.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Contacts(BTreeSet<(CharacterId, CharacterId)>);

impl Contacts {
    pub(crate) fn valid_for(&self, world: &WorldState) -> bool {
        self.0.iter().all(|(a, b)| a != b && world.characters.contains_key(a) && world.characters.contains_key(b))
    }
    pub fn forget(&mut self, character: &CharacterId) {
        self.0.retain(|(a, b)| a != character && b != character);
    }

    /// Inspect the same immutable snapshot for every observer. A failed
    /// preflight leaves both the old contacts and observation ledger intact.
    pub fn prepare(
        &self,
        world: &WorldState,
        scene: &VisualScene,
        policy: VisualPolicy,
        tick: u64,
        date: GameDate,
    ) -> Result<(Self, Vec<Observation>), PerceptionError> {
        let mut next = Self::default();
        let mut pending = Vec::new();
        let sample = format!("encounter-{}-{}-{}-{tick}", date.year, date.month, date.day);
        for observer in scene.positions.keys() {
            if !world.character_life(observer)?.is_alive() {
                continue;
            }
            let entering = scene.inspect(world, observer, policy)?.into_iter()
                .filter(|item| item.status == SightStatus::Seen)
                .filter_map(|item| {
                    let pair = (observer.clone(), item.subject);
                    let fresh = !self.0.contains(&pair);
                    next.0.insert(pair.clone());
                    fresh.then_some(pair.1)
                });
            pending.extend(VisualScene::prepare_subjects(world, observer, entering, &sample, date)?);
        }
        Ok((next, pending))
    }
}
