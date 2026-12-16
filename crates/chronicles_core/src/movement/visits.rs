//! Opt-in visits to known, available facilities. The caller supplies the
//! attainable satisfaction at each site. No need decays with elapsed time.

use super::{GroundPoint, SpatialState};
use crate::{BiologicalNeedKind, BiologicalNeeds, SiteUse, WorldError, WorldState};
use chronicles_ids::CharacterId;
use chronicles_time::GameDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeedSite {
    pub kind: BiologicalNeedKind,
    pub position: GroundPoint,
    pub target_level: u8,
}

/// Select the least satisfied need with an improving option. Ties use
/// rectilinear travel distance and stable site fields, never input order.
pub fn choose_need_site(
    needs: &BiologicalNeeds,
    origin: GroundPoint,
    sites: &[NeedSite],
) -> Result<Option<NeedSite>, WorldError> {
    if !needs.is_valid() || sites.iter().any(|site| site.target_level > 100) {
        return Err(WorldError::InvalidBiologicalNeedLevel);
    }
    Ok(sites.iter().copied()
        .filter(|site| needs.level(site.kind) < site.target_level)
        .min_by_key(|site| {
            let distance = u64::from(origin.x.abs_diff(site.position.x))
                + u64::from(origin.z.abs_diff(site.position.z));
            (
                needs.level(site.kind),
                distance,
                site.kind,
                site.position.x,
                site.position.z,
                std::cmp::Reverse(site.target_level),
            )
        }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisitPhase {
    Seeking,
    Returning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeedVisit {
    pub site: NeedSite,
    pub origin: GroundPoint,
    pub phase: VisitPhase,
    pub(super) units_per_tick: u32,
}

impl NeedVisit {
    /// Travel X then Z outbound, reversing those legs on the way back.
    pub(super) fn waypoint(self, at: GroundPoint) -> Option<GroundPoint> {
        let corner = GroundPoint { x: self.site.position.x, z: self.origin.z };
        let target = match self.phase {
            VisitPhase::Seeking if at.x != corner.x => corner,
            VisitPhase::Seeking => self.site.position,
            VisitPhase::Returning if at.z != corner.z => corner,
            VisitPhase::Returning => self.origin,
        };
        (at != target).then_some(target)
    }
}

impl SpatialState {
    pub fn need_visit(&self) -> Option<NeedVisit> {
        self.visit
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisitOutcome {
    pub site_use: SiteUse,
    pub character: CharacterId,
    pub site: NeedSite,
    pub previous_level: u8,
    pub level: u8,
    pub date: GameDate,
}

impl WorldState {
    /// Preserve the ordinary route and cursor for the entire detour.
    /// New requests do not redirect a resident already visiting a site.
    pub fn seek_needs(
        &mut self,
        character: &CharacterId,
        sites: &[NeedSite],
        units_per_tick: u32,
    ) -> Result<Option<NeedSite>, WorldError> {
        self.require_walker(character)?;
        if units_per_tick == 0 {
            return Err(WorldError::InvalidWalkingRoute);
        }
        if self.date.is_none() {
            return Err(WorldError::WorldDateNotInitialized);
        }
        let needs = self.biological_needs.get(character)
            .ok_or_else(|| WorldError::CharacterNotFound(character.clone()))?;
        let state = self.spatial.get_mut(character)
            .ok_or_else(|| WorldError::CharacterNotPlaced(character.clone()))?;
        if state.visit.is_some() {
            return Ok(None);
        }
        if sites.iter().any(|site| site.target_level > 100) {
            return Err(WorldError::InvalidBiologicalNeedLevel);
        }
        let usable: Vec<_> = sites.iter()
            .filter(|site| self.resources.available(site))
            .copied()
            .collect();
        let Some(site) = choose_need_site(needs, state.position, &usable)? else {
            return Ok(None);
        };
        state.visit = Some(NeedVisit {
            site,
            origin: state.position,
            phase: VisitPhase::Seeking,
            units_per_tick,
        });
        Ok(Some(site))
    }

    /// Called after all movement has committed. Never reduce satisfaction
    /// if the need was independently addressed while walking.
    pub fn resolve_need_visits(&mut self) -> Vec<VisitOutcome> {
        let Some(date) = self.date else {
            return Vec::new();
        };
        let mut completed = Vec::new();
        for (character, state) in &mut self.spatial {
            let Some(visit) = state.visit else { continue };
            if visit.phase != VisitPhase::Seeking || state.position != visit.site.position {
                continue;
            }
            if !self.character_life.get(character).is_some_and(|life| life.is_alive()) {
                state.stop();
                continue;
            }
            let Some(needs) = self.biological_needs.get_mut(character) else { continue };
            let site = visit.site;
            let previous_level = needs.level(site.kind);
            let level = previous_level.max(site.target_level);
            let site_use = if level <= 100 && level > previous_level {
                let usage = self.resources.serve(site);
                if !matches!(usage, SiteUse::Depleted(_)) {
                    needs.set_level(site.kind, level);
                }
                usage
            } else {
                SiteUse::NoServingNeeded
            };
            state.visit = (state.position != visit.origin).then_some(NeedVisit {
                phase: VisitPhase::Returning,
                ..visit
            });
            completed.push(VisitOutcome {
                site_use,
                character: character.clone(),
                site,
                previous_level,
                level: needs.level(site.kind),
                date,
            });
        }
        completed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Character, WalkingRoute};
    use BiologicalNeedKind::{Food, Sleep, Water};

    fn point(x: i32, z: i32) -> GroundPoint {
        GroundPoint { x, z }
    }

    fn site(kind: BiologicalNeedKind, x: i32, z: i32, target_level: u8) -> NeedSite {
        NeedSite { kind, position: point(x, z), target_level }
    }

    fn fixture() -> (WorldState, CharacterId) {
        let mut world = WorldState {
            date: Some(GameDate::new(2026, 1, 1).unwrap()),
            ..WorldState::default()
        };
        let id = CharacterId::from("visitor");
        world.add_character(Character {
            id: id.clone(),
            name: "Aru".to_owned(),
            birth_date: GameDate::new(2000, 1, 1).unwrap(),
            home_village: None,
        }).unwrap();
        world.place_character(&id, point(0, 0)).unwrap();
        world.set_biological_need_level(&id, Food, 10).unwrap();
        for position in [point(4, 5), point(2, 0), point(5, 0)] {
            world.apply_resource_order(crate::ResourceOrder {
                sequence: world.resources.next_sequence().unwrap(),
                action: crate::ResourceAction::Restock {
                    position,
                    kind: crate::ResourceKind::Food,
                    quantity: 1,
                },
            }).unwrap();
        }
        (world, id)
    }

    #[test]
    fn least_satisfied_available_need_precedes_distance() {
        let origin = point(0, 0);
        let needs = BiologicalNeeds { food: 20, water: 5, sleep: 0 };
        let near = site(Food, 0, 0, 100);
        let far = site(Water, 80, 10, 60);
        let unusable = site(Sleep, 0, 0, 0);
        assert_eq!(choose_need_site(&needs, origin, &[near, far, unusable]), Ok(Some(far)));
        assert_eq!(choose_need_site(&needs, origin, &[near]), Ok(Some(near)));
        assert_eq!(choose_need_site(&needs, origin, &[]), Ok(None));
        assert_eq!(choose_need_site(&BiologicalNeeds::default(), origin, &[near]), Ok(None));
    }

    #[test]
    fn ranking_is_order_independent_including_extreme_coordinates() {
        let needs = BiologicalNeeds { food: 0, water: 0, sleep: 0 };
        let far = site(Food, i32::MAX, i32::MAX, 100);
        let a = site(Sleep, i32::MIN, 0, 80);
        let b = site(Water, 0, i32::MIN, 70);
        let origin = point(i32::MIN, i32::MIN);
        for sites in [[a, b, far], [far, b, a], [b, a, far]] {
            assert_eq!(choose_need_site(&needs, origin, &sites), Ok(Some(b)));
        }
        let stronger = site(Water, 0, i32::MIN, 90);
        assert_eq!(choose_need_site(&needs, origin, &[b, stronger]), Ok(Some(stronger)));
    }

    #[test]
    fn invalid_known_sites_or_speed_cannot_start_a_partial_visit() {
        let (mut world, id) = fixture();
        let valid = site(Food, 1, 1, 90);
        let invalid = site(Water, 2, 1, 101);
        let before = world.spatial.clone();
        assert_eq!(world.seek_needs(&id, &[valid, invalid], 1), Err(WorldError::InvalidBiologicalNeedLevel));
        assert_eq!(world.seek_needs(&id, &[valid], 0), Err(WorldError::InvalidWalkingRoute));
        assert_eq!(world.seek_needs(&id, &[], 1), Ok(None));
        assert_eq!(world.spatial, before);
        assert!(world.resolve_need_visits().is_empty());
    }

    #[test]
    fn detour_retraces_legs_and_resumes_the_saved_cursor() {
        let (mut world, id) = fixture();
        world.set_walking_route(&id, Some(WalkingRoute {
            waypoints: vec![point(1, 0), point(1, 8)],
            units_per_tick: 2,
            repeat: false,
        })).unwrap();
        world.advance_walking();
        world.advance_walking();
        let saved = world.spatial.clone();
        let food = site(Food, 4, 5, 75);
        assert_eq!(world.seek_needs(&id, &[food], 2), Ok(Some(food)));
        assert_eq!(world.seek_needs(&id, &[food], 2), Ok(None));
        for expected in [point(3, 2), point(4, 2), point(4, 4)] {
            world.advance_walking();
            assert_eq!(world.spatial_state(&id).unwrap().position(), expected);
            assert!(world.resolve_need_visits().is_empty());
            assert_eq!(world.biological_needs(&id).unwrap().food, 10);
        }
        let json = serde_json::to_string(&world).unwrap();
        let mut restored: WorldState = serde_json::from_str(&json).unwrap();
        restored.advance_walking();
        let results = restored.resolve_need_visits();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].level, 75);
        assert_eq!(results[0].previous_level, 10);
        assert_eq!(restored.biological_needs(&id).unwrap(), &BiologicalNeeds { food: 75, water: 100, sleep: 100 });
        assert!(restored.resolve_need_visits().is_empty());
        let json = serde_json::to_string(&restored).unwrap();
        let mut returning: WorldState = serde_json::from_str(&json).unwrap();
        for expected in [point(4, 3), point(4, 2), point(2, 2), point(1, 2)] {
            returning.advance_walking();
            assert_eq!(returning.spatial_state(&id).unwrap().position(), expected);
            assert!(returning.resolve_need_visits().is_empty());
        }
        assert_eq!(returning.spatial, saved);
        assert_eq!(returning.advance_walking()[0].1.to, point(1, 4));
    }

    #[test]
    fn arrival_never_reduces_an_independently_improved_level() {
        let (mut world, id) = fixture();
        world.seek_needs(&id, &[site(Food, 2, 0, 70)], 2).unwrap();
        world.set_biological_need_level(&id, Food, 90).unwrap();
        world.advance_walking();
        let outcome = world.resolve_need_visits().pop().unwrap();
        assert_eq!(outcome.previous_level, 90);
        assert_eq!(outcome.level, 90);
        assert_eq!(outcome.site_use, SiteUse::NoServingNeeded);
        assert_eq!(world.resources.stock(point(2, 0)).food, 1);
        assert_eq!(world.biological_needs(&id).unwrap().food, 90);
    }

    #[test]
    fn death_or_explicit_cancellation_stops_service() {
        for death in [false, true] {
            let (mut world, id) = fixture();
            world.seek_needs(&id, &[site(Food, 5, 0, 100)], 2).unwrap();
            world.advance_walking();
            if death {
                world.kill_character(&id).unwrap();
                assert!(world.seek_needs(&id, &[], 2).is_err());
            } else {
                assert_eq!(world.set_walking_route(&id, None), Ok(true));
            }
            assert!(world.advance_walking().is_empty());
            assert!(world.resolve_need_visits().is_empty());
            assert_eq!(world.biological_needs(&id).unwrap().food, 10);
            assert!(world.spatial_state(&id).unwrap().need_visit().is_none());
        }
    }

    #[test]
    fn spatial_saves_without_visit_data_keep_their_route() {
        let legacy = r#"{"position":{"x":1,"z":2},"route":{"waypoints":[{"x":3,"z":2}],"units_per_tick":1,"repeat":false},"cursor":0}"#;
        let state: SpatialState = serde_json::from_str(legacy).unwrap();
        assert_eq!(state.need_visit(), None);
        assert_eq!(state.next_position(), point(2, 2));
    }
}
