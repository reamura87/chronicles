//! Fixed-step movement in the same integer plane used by perception.

mod visits;
mod lanes;
mod navigation;
pub use lanes::{Lanes, Tread};
pub use visits::{NeedSite, NeedVisit, VisitOutcome, VisitPhase, choose_need_site};

use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

use crate::{WorldError, WorldState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundPoint {
    pub x: i32,
    pub z: i32,
}

impl GroundPoint {
    /// End of the same straight step used by follow_road, before collision.
    /// A walker can stop at the first missing section of floor along it.
    pub fn road_step(self, goal: Self, pace: u32) -> Self {
        if self == goal {
            return self;
        }
        let length = (self.distance_squared(goal) - 1).isqrt() + 1;
        let step = |a: i32, b: i32| {
            let delta = i128::from(b) - i128::from(a);
            let amount = (delta.abs() * i128::from(pace).min(length) + length / 2) / length;
            (i128::from(a) + delta.signum() * amount) as i32
        };
        Self {
            x: step(self.x, goal.x),
            z: step(self.z, goal.z),
        }
    }

    pub fn distance_squared(self, other: Self) -> i128 {
        let dx = i128::from(self.x) - i128::from(other.x);
        let dz = i128::from(self.z) - i128::from(other.z);
        dx * dx + dz * dz
    }

    pub fn side(self, end: Self, point: Self) -> i128 {
        let dx = i128::from(end.x) - i128::from(self.x);
        let dz = i128::from(end.z) - i128::from(self.z);
        dx * (i128::from(point.z) - i128::from(self.z))
            - dz * (i128::from(point.x) - i128::from(self.x))
    }
}


/// Axis-aligned legs avoid platform-dependent normalization or rounding.
/// A tick stops at a waypoint even when some distance remains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkingRoute {
    pub waypoints: Vec<GroundPoint>,
    pub units_per_tick: u32,
    pub repeat: bool,
}

impl WalkingRoute {
    fn validate(&self, start: GroundPoint) -> Result<(), WorldError> {
        if self.units_per_tick == 0 || self.waypoints.is_empty() {
            return Err(WorldError::InvalidWalkingRoute);
        }
        let mut previous = start;
        for &next in &self.waypoints {
            validate_leg(previous, next)?;
            previous = next;
        }
        if self.repeat {
            validate_leg(previous, self.waypoints[0])?;
        }
        Ok(())
    }
}

fn validate_leg(a: GroundPoint, b: GroundPoint) -> Result<(), WorldError> {
    if (a.x == b.x) == (a.z == b.z) {
        return Err(WorldError::InvalidWalkingRoute);
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpatialState {
    position: GroundPoint,
    route: Option<WalkingRoute>,
    cursor: usize,
    #[serde(default)]
    visit: Option<NeedVisit>,
    /// Corners still ahead on a way round something, up to the waypoint.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    detour: Vec<GroundPoint>,
}

impl SpatialState {
    pub fn position(&self) -> GroundPoint {
        self.position
    }

    /// The committed route, if any, independent of a detour to a need site.
    pub fn route(&self) -> Option<&WalkingRoute> {
        self.route.as_ref()
    }

    /// Final waypoint of the committed route, independent of the current leg.
    pub fn route_end(&self) -> Option<GroundPoint> {
        self.route.as_ref()?.waypoints.last().copied()
    }

    pub fn destination(&self) -> Option<GroundPoint> {
        if let Some(visit) = self.visit {
            return visit.waypoint(self.position);
        }
        self.route.as_ref()?.waypoints.get(self.cursor).copied()
    }

    /// Read-only preview of the next step for smooth presentation.
    pub fn next_position(&self) -> GroundPoint {
        let speed = match (&self.visit, &self.route) {
            (Some(visit), _) => visit.units_per_tick,
            (_, Some(route)) => route.units_per_tick,
            _ => return self.position,
        };
        let Some(target) = self.destination() else {
            return self.position;
        };
        let step = |start: i32, end: i32| {
            let limit = i64::from(speed);
            let delta = i64::from(end) - i64::from(start);
            // The result is bounded by the two i32 endpoints.
            (i64::from(start) + delta.clamp(-limit, limit)) as i32
        };
        GroundPoint {
            x: step(self.position.x, target.x),
            z: step(self.position.z, target.z),
        }
    }

    fn stop(&mut self) {
        self.visit = None;
        self.route = None;
        self.cursor = 0;
        self.detour.clear();
    }

    fn advance(&mut self,area:Option<&WalkArea>) -> Option<WalkingStep> {
        let target = self.destination()?;
        let from = self.position;
        if area.is_some_and(|area| !self.look_ahead(area)) {
            return None;
        }
        let to = self.next_position_in(area);
        if from==to {return None;}
        self.position = to;
        if self.detour.first() == Some(&to) {
            self.detour.remove(0);
        }
        if let Some(visit) = self.visit {
            if visit.phase == VisitPhase::Returning && to == visit.origin {
                self.visit = None;
            }
            return Some(WalkingStep {
                from,
                to,
                finished: self.visit.is_none() && self.route.is_none(),
            });
        }
        if to == target {
            let route = self.route.as_ref()?;
            self.cursor += 1;
            if self.cursor == route.waypoints.len() {
                if route.repeat {
                    self.cursor = 0;
                } else {
                    self.stop();
                }
            }
        }
        Some(WalkingStep { from, to, finished: self.route.is_none() })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalkingStep {
    pub from: GroundPoint,
    pub to: GroundPoint,
    pub finished: bool,
}

/// Inclusive bounds for an actor's centre. Obstacles are expanded by the
/// scenario to include body clearance, independently of rendering assets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalkRect {
    pub min: GroundPoint,
    pub max: GroundPoint,
}

impl WalkRect {
    pub fn contains(self, p: GroundPoint) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.z..=self.max.z).contains(&p.z)
    }
}

#[derive(Debug)]
pub struct WalkArea {
    pub bounds: WalkRect,
    pub obstacles: Vec<WalkRect>,
}

impl WalkArea {
    pub fn open(&self, p: GroundPoint) -> bool {
        self.bounds.contains(p) && !self.obstacles.iter().any(|r| r.contains(p))
    }
}

impl WorldState {
    /// One grid step only. Both adjacent cells must be open to cross a
    /// diagonal so thin walls and corners cannot be skipped.
    pub fn step_controlled(
        &mut self, id: &CharacterId, delta: GroundPoint, area: &WalkArea,
    ) -> Result<Option<WalkingStep>, WorldError> {
        self.step_on_map(id, delta, area, false)
    }

    /// In a cylindrical world the eastern endpoint aliases the western
    /// endpoint. Diagonal steps still check both corners across the seam.
    pub fn step_on_map(
        &mut self, id: &CharacterId, delta: GroundPoint, area: &WalkArea, wrap: bool,
    ) -> Result<Option<WalkingStep>, WorldError> {
        self.require_walker(id)?;
        if delta.x.unsigned_abs() > 1 || delta.z.unsigned_abs() > 1 {
            return Err(WorldError::InvalidWalkingRoute);
        }
        let state = self.spatial.get_mut(id).ok_or_else(|| WorldError::CharacterNotPlaced(id.clone()))?;
        let from = state.position;
        let Some(x) = from.x.checked_add(delta.x) else { return Ok(None) };
        let x = if wrap && area.bounds.max.x > area.bounds.min.x {
            if x >= area.bounds.max.x {area.bounds.min.x}
            else if x < area.bounds.min.x {area.bounds.max.x - 1}
            else {x}
        } else {x};
        let Some(z) = from.z.checked_add(delta.z) else { return Ok(None) };
        let to = GroundPoint { x, z };
        if from == to || !area.open(to)
            || !area.open(GroundPoint { x, z: from.z })
            || !area.open(GroundPoint { x: from.x, z })
        {
            return Ok(None);
        }
        state.stop();
        state.position = to;
        Ok(Some(WalkingStep { from, to, finished: true }))
    }

    /// Move along a surveyed road. In open country this is a single integer
    /// interpolation independent of distance. In town each obstacle is checked
    /// against the swept bounds of this short step (including both corners).
    pub fn follow_road(
        &mut self,
        id: &CharacterId,
        goal: GroundPoint,
        pace: u32,
        area: &WalkArea,
    ) -> Result<Option<WalkingStep>, WorldError> {
        self.require_walker(id)?;
        let state = self
            .spatial
            .get_mut(id)
            .ok_or_else(|| WorldError::CharacterNotPlaced(id.clone()))?;
        let from = state.position;
        if pace == 0 || goal == from || !area.bounds.contains(from) {
            return Ok(None);
        }
        let to = from.road_step(goal, pace);
        if !area.bounds.contains(to)
            || to == from
            || area.obstacles.iter().any(|o| {
                o.min.x <= from.x.max(to.x)
                    && o.max.x >= from.x.min(to.x)
                    && o.min.z <= from.z.max(to.z)
                    && o.max.z >= from.z.min(to.z)
            })
        {
            return Ok(None);
        }
        state.stop();
        state.position = to;
        Ok(Some(WalkingStep {
            from,
            to,
            finished: to == goal,
        }))
    }

    /// Explicit debug transport. Ordinary walking retains the one-step limit.
    pub fn relocate_debug(&mut self,id:&CharacterId,to:GroundPoint,area:&WalkArea)->Result<bool,WorldError>{
        self.require_walker(id)?;
        if !area.open(to) {return Ok(false);}
        let state=self.spatial.get_mut(id).ok_or_else(||WorldError::CharacterNotPlaced(id.clone()))?;
        state.stop();
        state.position=to;
        Ok(true)
    }

    /// Relocates a dead character's body within the walk area bounds (e.g.
    /// when picked up, placed down, or thrown). Living characters are left
    /// untouched and return `Ok(false)`.
    pub fn move_body(
        &mut self,
        id: &CharacterId,
        to: GroundPoint,
        area: &WalkArea,
    ) -> Result<bool, WorldError> {
        if self.character_life(id)?.is_alive() {
            return Ok(false);
        }
        if to.x < area.bounds.min.x
            || to.x > area.bounds.max.x
            || to.z < area.bounds.min.z
            || to.z > area.bounds.max.z
        {
            return Ok(false);
        }
        let state = self
            .spatial
            .get_mut(id)
            .ok_or_else(|| WorldError::CharacterNotPlaced(id.clone()))?;
        state.stop();
        state.position = to;
        Ok(true)
    }

    fn require_walker(&self, character: &CharacterId) -> Result<(), WorldError> {
        if !self.character_life(character)?.is_alive() {
            return Err(WorldError::CharacterAlreadyDead(character.clone()));
        }
        Ok(())
    }

    pub fn spatial_state(&self, character: &CharacterId) -> Option<&SpatialState> {
        self.spatial.get(character)
    }

    pub fn positions(&self) -> impl Iterator<Item = (&CharacterId, GroundPoint)> {
        self.spatial.iter().map(|(id, state)| (id, state.position))
    }

    /// Initial placement never teleports an existing resident.
    pub fn place_character(
        &mut self,
        character: &CharacterId,
        position: GroundPoint,
    ) -> Result<bool, WorldError> {
        self.require_walker(character)?;
        if let Some(state) = self.spatial.get(character) {
            return if state.position == position {
                Ok(false)
            } else {
                Err(WorldError::CharacterAlreadyPlaced(character.clone()))
            };
        }
        self.spatial.insert(character.clone(), SpatialState {
            position,
            route: None,
            cursor: 0,
            visit: None,
            detour: Vec::new(),
        });
        Ok(true)
    }

    /// A replacement starts from the last committed position. Resubmitting
    /// the active route preserves its cursor. None cancels the route.
    pub fn set_walking_route(
        &mut self,
        character: &CharacterId,
        route: Option<WalkingRoute>,
    ) -> Result<bool, WorldError> {
        self.require_walker(character)?;
        let state = self.spatial.get_mut(character)
            .ok_or_else(|| WorldError::CharacterNotPlaced(character.clone()))?;
        if state.visit.is_none() && state.route == route {
            return Ok(false);
        }
        if let Some(plan) = &route {
            plan.validate(state.position)?;
        }
        state.visit = None;
        state.route = route;
        state.cursor = 0;
        Ok(true)
    }

    /// Step each resident once in stable ID order. The caller samples
    /// perception only after this complete pass.
    pub fn advance_walking(&mut self) -> Vec<(CharacterId, WalkingStep)> {
        self.advance_walking_in(None)
    }

    pub fn advance_walking_in(&mut self,area: Option<&WalkArea>) -> Vec<(CharacterId, WalkingStep)> {
        let mut steps = Vec::new();
        for (id, state) in &mut self.spatial {
            if !self.character_life.get(id).is_some_and(|life| life.is_alive()) {
                state.stop();
                continue;
            }
            if let Some(step) = state.advance(area) {
                steps.push((id.clone(), step));
            }
        }
        steps
    }

    pub(crate) fn stop_walking(&mut self, id: &CharacterId) {
        if let Some(state) = self.spatial.get_mut(id) {
            state.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Character;
    use chronicles_time::GameDate;

    fn at(x: i32, z: i32) -> GroundPoint {
        GroundPoint { x, z }
    }

    fn path(waypoints: Vec<GroundPoint>, speed: u32, repeat: bool) -> WalkingRoute {
        WalkingRoute { waypoints, units_per_tick: speed, repeat }
    }

    fn setup() -> (WorldState, CharacterId) {
        let date = GameDate::new(2026, 1, 1).unwrap();
        let mut world = WorldState { date: Some(date), ..WorldState::default() };
        let id = CharacterId::from("walker");
        world.add_character(Character {
            id: id.clone(),
            name: "Aru".to_owned(),
            birth_date: GameDate::new(2000, 1, 1).unwrap(),
            home_village: None,
        }).unwrap();
        (world, id)
    }

    #[test]
    fn placement_and_invalid_replacements_preserve_an_active_route() {
        let (mut world, id) = setup();
        let route = path(vec![at(6, 0), at(6, 2)], 3, false);
        assert_eq!(world.set_walking_route(&id, Some(route.clone())), Err(WorldError::CharacterNotPlaced(id.clone())));
        assert_eq!(world.place_character(&id, at(0, 0)), Ok(true));
        assert_eq!(world.place_character(&id, at(0, 0)), Ok(false));
        assert_eq!(world.place_character(&id, at(1, 0)), Err(WorldError::CharacterAlreadyPlaced(id.clone())));
        world.set_walking_route(&id, Some(route.clone())).unwrap();
        world.advance_walking();
        let before = world.spatial.clone();
        for invalid in [
            path(vec![], 2, false),
            path(vec![at(8, 0)], 0, false),
            path(vec![at(3, 0)], 1, false),
            path(vec![at(4, 1)], 2, false),
            path(vec![at(4, 0)], 1, true),
            path(vec![at(4, 0), at(4, 1), at(8, 1)], 1, true),
        ] {
            assert_eq!(world.set_walking_route(&id, Some(invalid)), Err(WorldError::InvalidWalkingRoute));
        }
        assert_eq!(world.spatial, before);
        world.advance_walking();
        assert_eq!(world.set_walking_route(&id, Some(route)), Ok(false));
        assert_eq!(world.spatial_state(&id).unwrap().destination(), Some(at(6, 2)));
        let step = world.advance_walking();
        assert_eq!(step, vec![(id.clone(), WalkingStep { from: at(6, 0), to: at(6, 2), finished: true })]);
        assert!(world.advance_walking().is_empty());
        assert_eq!(world.spatial_state(&id).unwrap().next_position(), at(6, 2));
    }

    #[test]
    fn old_saves_load_and_mid_route_save_replays_the_same_turns() {
        let legacy: WorldState = serde_json::from_str(r#"{"date":null,"characters":{}}"#).unwrap();
        assert!(legacy.spatial.is_empty());
        let (mut world, id) = setup();
        world.place_character(&id, at(0, 0)).unwrap();
        world.set_walking_route(&id, Some(path(vec![at(1, 0), at(1, -5)], 2, true))).unwrap();
        world.advance_walking();
        world.advance_walking();
        let json = serde_json::to_string(&world).unwrap();
        let mut restored: WorldState = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.spatial_state(&id).unwrap().position(), at(1, -2));
        for _ in 0..20 {
            assert_eq!(world.advance_walking(), restored.advance_walking());
            assert_eq!(world.spatial, restored.spatial);
        }
    }

    #[test]
    fn extreme_steps_stop_at_endpoints_without_integer_overflow() {
        let (mut world, id) = setup();
        let first = at(i32::MIN, 0);
        let last = at(i32::MAX, 0);
        world.place_character(&id, first).unwrap();
        world.set_walking_route(&id, Some(path(vec![last, first], u32::MAX, true))).unwrap();
        assert_eq!(world.advance_walking()[0].1.to, last);
        assert_eq!(world.advance_walking()[0].1.to, first);
        assert_eq!(world.set_walking_route(&id, None), Ok(true));
        assert_eq!(world.set_walking_route(&id, None), Ok(false));
        assert!(world.advance_walking().is_empty());
    }

    #[test]
    fn death_stops_walking_and_removal_releases_the_position() {
        let (mut world, id) = setup();
        world.place_character(&id, at(0, 0)).unwrap();
        let route = path(vec![at(8, 0)], 3, false);
        world.set_walking_route(&id, Some(route.clone())).unwrap();
        world.advance_walking();
        world.kill_character(&id).unwrap();
        assert_eq!(world.spatial_state(&id).unwrap().destination(), None);
        assert_eq!(world.spatial_state(&id).unwrap().position(), at(3, 0));
        assert!(world.advance_walking().is_empty());
        assert_eq!(world.set_walking_route(&id, Some(route)), Err(WorldError::CharacterAlreadyDead(id.clone())));
        world.remove_character(&id).unwrap();
        assert!(world.spatial_state(&id).is_none());
        assert_eq!(world.positions().count(), 0);
    }

    #[test]
    fn manual_steps_cannot_skip_walls_cut_corners_or_move_after_death() {
        let (mut world, id) = setup();
        world.place_character(&id, at(0, 0)).unwrap();
        let area = WalkArea {
            bounds: WalkRect { min: at(-3,-3), max: at(3,3) },
            obstacles: vec![WalkRect { min: at(1,0), max: at(1,0) }],
        };
        assert!(world.step_controlled(&id, at(2,0), &area).is_err());
        assert_eq!(world.step_controlled(&id, at(1,1), &area), Ok(None));
        assert_eq!(world.step_controlled(&id, at(1,0), &area), Ok(None));
        assert_eq!(world.spatial_state(&id).unwrap().position(), at(0,0));
        assert_eq!(world.step_controlled(&id, at(0,1), &area).unwrap().unwrap().to, at(0,1));
        world.kill_character(&id).unwrap();
        assert!(world.step_controlled(&id, at(0,1), &area).is_err());
    }

    #[test]
    fn move_body_relocates_dead_characters_and_ignores_living() {
        let (mut world, id) = setup();
        world.place_character(&id, at(0, 0)).unwrap();
        let area = WalkArea {
            bounds: WalkRect { min: at(-5, -5), max: at(5, 5) },
            obstacles: vec![WalkRect { min: at(2, 2), max: at(2, 2) }],
        };
        assert_eq!(world.move_body(&id, at(3, 1), &area), Ok(false));
        assert_eq!(world.spatial_state(&id).unwrap().position(), at(0, 0));
        world.kill_character(&id).unwrap();
        assert_eq!(world.move_body(&id, at(9, 0), &area), Ok(false));
        assert_eq!(world.spatial_state(&id).unwrap().position(), at(0, 0));
        assert_eq!(world.move_body(&id, at(3, 1), &area), Ok(true));
        assert_eq!(world.spatial_state(&id).unwrap().position(), at(3, 1));
    }
}
