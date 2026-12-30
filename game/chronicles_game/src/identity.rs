//! The preview roster resolves stable IDs to local indices. Inspections and
//! unconfirmed requests are UI state and never become campaign history.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Transition {
    #[default]
    Start,
    Voluntary,
    Descendant,
    NoLivingDescendant,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct History {
    pub last: Transition,
    pub disabled: bool,
}

impl History {
    pub fn valid(self, index: usize) -> bool {
        match self.last {
            Transition::Start => index == 0 && !self.disabled,
            Transition::Voluntary => self.disabled,
            Transition::Descendant | Transition::NoLivingDescendant => true,
        }
    }
}

pub(super) fn alive(engine: &SimulationEngine, id: &CharacterId) -> bool {
    engine.world().character_life(id).is_ok_and(|life| life.is_alive())
}

fn classify(engine: &SimulationEngine, from: &CharacterId, to: &CharacterId)
    -> Result<Transition, &'static str>
{
    if from == to { return Err("Already playing this character"); }
    if !alive(engine, to) { return Err("Choose a living resident"); }
    if engine.world().character_life(from).map_err(|_| "Unknown player")?.is_alive() {
        return Ok(Transition::Voluntary);
    }
    // Traverse through deceased children to reach living grandchildren.
    let mut seen = std::collections::BTreeSet::from([from.clone()]);
    let mut pending = vec![from.clone()];
    let mut has_heir = false;
    while let Some(id) = pending.pop() {
        if let Some(children) = engine.world().parentage.get(&id) {
            for child in children.keys() {
                if !seen.insert(child.clone()) { continue; }
                if child == to { return Ok(Transition::Descendant); }
                has_heir |= alive(engine, child);
                pending.push(child.clone());
            }
        }
    }
    if has_heir { Err("Choose a living descendant") }
    else { Ok(Transition::NoLivingDescendant) }
}

fn confirm(engine: &mut SimulationEngine, player: &mut market::Player,
    control: &mut direct::Control, target: usize, expected: Transition,
) -> Result<(), String> {
    let next = direct::actor(target);
    let kind = classify(engine, &direct::actor(player.index), &next)?;
    if expected != kind { return Err("Situation changed. Press P again".into()); }
    let pos = engine.world().spatial_state(&next).ok_or("Not placed")?.position();
    // Whoever sits at a table or leans on a wall stands where nobody can
    // walk; they get up and take the nearest free ground.
    let near = |k: i32| {
        let far = 2.0 + 1.6 * f64::from(k);
        let (s, c) = (f64::from(k) * 2.4).sin_cos();
        GroundPoint { x: pos.x + (far * c) as i32, z: pos.z + (far * s) as i32 }
    };
    // The area is the home land; beyond it people stand where they stand.
    let free = if !control.area.bounds.contains(pos) || control.area.open(pos) { Some(pos) }
        else { (0..48).map(near).find(|p| control.area.open(*p)) };
    let Some(free) = free else {
        return Err("Path blocked. Try again later".into());
    };
    // The incoming actor is alive and placed, so clearing its route has
    // no remaining route validation. Release the old patrol first.
    if kind == Transition::Voluntary {
        travel::release(engine, player)?;
    }
    engine.execute(SimulationCommand::SetWalkingRoute { character: next.clone(), route: None })
        .map_err(|e| e.to_string())?;
    if free != pos {
        engine.relocate_debug(&next, free, &planet::bounds()).map_err(|e| e.to_string())?;
    }
    player.index = target;
    player.trip = travel::Trip::Hold;
    control.history.last = kind;
    control.history.disabled |= kind == Transition::Voluntary;
    control.direction = GroundPoint { x: 0, z: 0 };
    control.fraction = 0.0;
    Ok(())
}

pub(super) fn request(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    selection: Res<ResidentSelection>,
    mut session: ResMut<SimulationSession>,
    mut control: ResMut<direct::Control>,
    mut player: ResMut<market::Player>,
) {
    let engine = &mut session.0;
    if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::Tab)
        || engine.is_paused() || [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD,
            KeyCode::KeyE, KeyCode::KeyC].iter().any(|k| keys.pressed(*k))
    {
        if control.pending.take().is_some() { player.feedback.clear(); }
        return;
    }
    // Pressed again it goes on to the next one, children too. The studio,
    // where somebody can be picked as well, is for grown people only.
    let target = match control.pending {
        Some((last, _)) if keys.just_pressed(KeyCode::KeyP) => {
            let count = roster::len().max(1);
            let from = direct::actor(player.index);
            let mut next = (1..count).map(|k| (last + k) % count);
            next.find(|&i| classify(engine, &from, &direct::actor(i)).is_ok()).unwrap_or(last)
        }
        Some((last, _)) => last,
        None => selection.0,
    };
    if keys.just_pressed(KeyCode::KeyP) {
        control.pending = None;
        match classify(engine, &direct::actor(player.index), &direct::actor(target)) {
            Ok(kind) => {
                control.pending = Some((target, kind));
                let warning = if kind == Transition::Voluntary {
                    "Switch disables achievements"
                } else { "Continue after death" };
                player.feedback = format!("{warning}\nEnter: {}   P: next   Esc: cancel", roster::name(target));
            }
            Err(msg) => {
                info!("identity: {}: {msg}", roster::name(target));
                player.feedback = msg.into();
            }
        }
    } else if keys.just_pressed(KeyCode::Enter) {
        let Some((index, kind)) = control.pending.take().filter(|(i, _)| *i == target) else { return };
            // It said yes to this, not hello to whoever stands near.
            keys.clear_just_pressed(KeyCode::Enter);
            player.feedback = confirm(engine, &mut player, &mut control, index, kind)
                .map(|()| format!("Now playing {}", roster::name(index)))
                .unwrap_or_else(|e| e);
            info!("identity: {}", player.feedback);
    }
}
