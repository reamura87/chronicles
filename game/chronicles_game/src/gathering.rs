//! Hold-to-gather is transient input. Only a completed transaction changes
//! the simulation, the collision map and the affected render chunk.
use super::*;
use chronicles_core::harvest::{NodeId,Source};
use std::collections::BTreeSet;

pub type Sites=BTreeSet<NodeId>;

impl terrain::Prop {
    pub fn id(self)->NodeId {
        NodeId{seed:terrain::land().0,x:self.x,z:self.z,
            source:if self.rock {Source::Boulder} else {Source::Tree}}
    }
}

pub fn catalog()->Sites {
    let mut sites=Sites::new();
    for i in -terrain::CHUNKS..terrain::CHUNKS {
        for j in -terrain::CHUNKS..terrain::CHUNKS {
            for prop in terrain::land().props(i,j) {
                if prop.x.abs().max(prop.z.abs())<=terrain::LIMIT {sites.insert(prop.id());}
            }
        }
    }
    sites
}

#[cfg(test)]
pub fn chunk(node:NodeId)->(i32,i32) {
    let span=10*terrain::SIDE;
    (node.x.div_euclid(span),node.z.div_euclid(span))
}

#[derive(Default)]
pub struct Action {
    target:Option<(usize,NodeId)>,
    elapsed:f32,
    released_required:bool,
}

impl Action {
    /// What is being taken apart by hand just now.
    pub fn target(&self)->Option<NodeId> {self.target.map(|(_,node)|node)}
    /// How far that has come, from nothing to one.
    pub fn share(&self)->f32 {
        self.target.map_or(0.,|_|(self.elapsed/duration()).min(1.))
    }
    /// It has come off, and the key is still down.
    pub fn done(&self)->bool {self.released_required}
}

fn duration()->f32 {
    0.9
}

pub fn hint(engine:&SimulationEngine,control:&direct::Control,index:usize,at:GroundPoint)->String {
    let ledger=&engine.world().harvest;
    let bag=ledger.carried(&direct::actor(index));
    let mut line=format!("Wood {}   Stone {}",bag.wood,bag.stone);
    if let Some(node)=ledger.nearest(at,&control.sites) {
        let hint=if control.water.ecology.sprouted(node) {
            "Growing sapling".to_owned()
        }else if node.in_reach(at) {
            if node.source==Source::Tree {
                (if ledger.goods(&direct::actor(index)).axes>0 {"Click   Chop tree"} else {"Tree   Need an axe"}).to_owned()
            } else if control.action.target.is_some() {
                format!("Break rock   {}%",(100.*control.action.share()) as u32)
            } else {"Hold E   Break rock".to_owned()}
        } else {
            let kind=if node.source==Source::Tree {"Tree"} else {"Rock"};
            let distance=(at.distance_squared(node.position()) as f32).sqrt()/10.;
            let dz=node.z-at.z;
            let dx=node.x-at.x;
            let ns=if dz>3 {"S"} else if dz< -3 {"W"} else {""};
            let ew=if dx>3 {"D"} else if dx< -3 {"A"} else {""};
            format!("{kind} {distance:.1}m  {ns}{ew}")
        };
        line.push_str(&format!("   | {hint}"));
    }
    let goods = ledger.goods(&direct::actor(index));
    line.push_str(&format!("\n5 Handle {}   6 Axe {}   7 Frame {}\n1 wood   | handle + stone | axe + 2 wood + stone",
        goods.handles, goods.axes, goods.frames));
    line
}

pub fn craft(engine: &mut SimulationEngine, index: usize, key: KeyCode) -> &'static str {
    use chronicles_core::harvest::craft::{CraftError, Recipe};
    let (recipe, success) = match key {
        KeyCode::Digit5 => (Recipe::Handle, "Made handle"),
        KeyCode::Digit6 => (Recipe::StoneAxe, "Made stone axe"),
        KeyCode::Digit7 => (Recipe::WallFrame, "Made wall frame"),
        KeyCode::Digit0 => (Recipe::Pick, "Made pick"),
        KeyCode::Digit3 if skin::age() == chronicles_mind::era::Age::Stone => (Recipe::FlintSword, "Made sword"),
        KeyCode::Digit3 => (Recipe::IronSword, "Made sword"),
        KeyCode::Minus => (Recipe::Bandage, "Made bandage"),
        _ => return "Unknown recipe",
    };
    match engine.craft(&direct::actor(index), recipe) {
        Ok(_) => success,
        Err(CraftError::Wood) => "Need more wood",
        Err(CraftError::Stone) => "Need stone",
        Err(CraftError::Handle) => "Make a handle first",
        Err(CraftError::Fibre) => "Need fibre",
        Err(CraftError::Iron) => "Need iron ore",
        Err(CraftError::Axe) => "Need an axe",
        Err(CraftError::Technique) => "Stone tools not known",
        Err(_) => "Cannot craft now",
    }
}

pub fn interact(control:&mut direct::Control,player:&mut market::Player,
    engine:&mut SimulationEngine,dt:f32)->bool {
    if control.action.released_required {return true;}
    let id=direct::actor(player.index);
    let Some(state)=engine.world().spatial_state(&id) else {return false};
    let at=state.position();
    let Some(node)=engine.world().harvest.nearest(at,&control.sites).filter(|n|n.in_reach(at)) else {
        control.action=default();
        return false;
    };
    if control.water.ecology.sprouted(node) {
        control.action=default();
        player.feedback="Growing sapling".into();
        return true;
    }
    if node.source==Source::Tree {
        // Wood comes from a tree that was felled with an axe, and from nothing else.
        control.action=default();
        player.feedback="Pohon harus ditebang dengan kapak (klik kiri)".into();
        return true;
    }
    if control.direction.x!=0 || control.direction.z!=0 {
        control.action=default();
        player.feedback="Stop moving to gather".into();
        return true;
    }
    let action=&mut control.action;
    if action.target!=Some((player.index,node)) {
        action.target=Some((player.index,node));
        action.elapsed=0.;
        player.feedback.clear();
    }
    action.elapsed+=dt;
    if action.elapsed+0.00001<duration() {return true;}
    *action=Action{released_required:true,..default()};
    match engine.gather(&id,node,&control.sites) {
        Ok(receipt)=>{
            // Trees felled with the axe are not in the ledger and stay down.
            control.removed.extend(engine.world().harvest.removed().iter().copied());
            control.area=direct::area_with_buildings(&control.removed,&control.earth,&control.water,&control.building_obstacles);
            player.feedback=format!("Rock broken   +{} stone",receipt.gained.stone);
        }
        Err(_)=>player.feedback="Cannot gather here".into(),
    }
    true
}

pub fn cancel_on_overlay(editor:Res<studio::Editor>,keys:Res<ButtonInput<KeyCode>>,
    mut control:ResMut<direct::Control>) {
    if editor.open || keys.just_pressed(KeyCode::F5) || keys.just_pressed(KeyCode::F9) {
        control.action=default();
    }
}
