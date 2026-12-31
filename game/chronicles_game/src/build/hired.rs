//! Being at work for somebody: the key that lifts, puts down and strikes, the
//! wheel over what is to be done, and the small board that says how far it is
//! and which way.
use super::{chores::Chores, materials::Yard, *};
use crate::skin::{Drawn, Ink, Shows, Sign, Tone};
use crate::talk::hire::{picture, row, square, write};
use chronicles_mind::hire::Calling;
use hud::{Aim, Face, Press};
use inventory::ItemKind;

/// Something else has the keys.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Busy<'w> {
    talk: Option<Res<'w, talk::Talk>>,
    editor: Option<Res<'w, studio::Editor>>,
    planner: Option<Res<'w, Planner>>,
    settings: Option<Res<'w, settings::Settings>>,
    creation: Option<Res<'w, creation::Creation>>,
    inventory: Option<Res<'w, inventory::Inventory>>,
    control: Option<Res<'w, direct::Control>>,
}

impl Busy<'_> {
    /// Somebody who rides has their hands full.
    pub fn is(&self) -> bool {
        self.taken() || self.control.as_ref().is_some_and(|c| c.rides.is_some())
    }

    /// The same for somebody who has the reins.
    pub fn taken(&self) -> bool {
        self.talk.as_ref().is_some_and(|t| t.session.is_some())
            || self.editor.as_ref().is_some_and(|e| e.open)
            || self.planner.as_ref().is_some_and(|p| p.open)
            || self.settings.as_ref().is_some_and(|s| s.open)
            || self.creation.as_ref().is_some_and(|c| c.open)
            || self.inventory.as_ref().is_some_and(|i| i.busy())
            || self.control.as_ref().is_none_or(|c| {
                c.lies || c.aim.is_some() || c.cave.is_some() || c.pending.is_some()
            })
    }
}

/// Whether the player stands where they are wanted with a load.
pub(super) fn handy(chores: &Chores, me: usize, at: Option<GroundPoint>) -> bool {
    at.is_some_and(|at| chores.handy(me, at))
}

/// The key for work goes to work, if there is any here.
pub(crate) fn input(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut chores: ResMut<Chores>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    busy: Busy,
) {
    if !keys.just_pressed(KeyCode::KeyE) || busy.is() || session.0.is_paused() {
        return;
    }
    let state = session
        .0
        .world()
        .spatial_state(&direct::actor(player.index));
    if handy(&chores, player.index, state.map(|s| s.position())) {
        keys.clear_just_pressed(KeyCode::KeyE);
        keys.release(KeyCode::KeyE);
        chores.press = true;
    }
}

/// The hammer on the iron, for everybody near it.
pub(super) fn rings(
    mut chores: ResMut<Chores>,
    control: Res<direct::Control>,
    session: Res<SimulationSession>,
    player: Res<market::Player>,
    sound: Option<Res<soundscape::Sound>>,
    timber: Option<ResMut<timber::Timber>>,
    duel: Option<Res<talk::duel::Duel>>,
) {
    let armed = duel
        .is_some_and(|d| d.stage != talk::duel::Stage::Peace || d.fencer(player.index).is_some());
    let beats = armed || chores.beats(player.index);
    if let Some(mut t) = timber.filter(|t| t.laid_by != beats) {
        t.laid_by = beats;
    }
    if chores.rang.is_empty() {
        return;
    }
    let rang = std::mem::take(&mut chores.rang);
    let (Some(sound), Some(anvil)) = (sound, chores.anvil(&control)) else {
        return;
    };
    let state = session
        .0
        .world()
        .spatial_state(&direct::actor(player.index));
    let Some(here) = state.map(|s| control.local(s.position())) else {
        return;
    };
    let far = here.distance(anvil.xz());
    for i in rang {
        let gain = 0.55 / (1. + (far / 5.).powi(2));
        let pitch = 1.5 + 0.12 * kit::roll(session.0.tick(), i as i32, 5);
        let what = soundscape::timber_audio::TimberSfx::HitRock;
        sound.trigger_timber(what, (i % 4) as u8, gain, 0., pitch);
    }
}

/// Where whoever is hired should go now, and the picture for it.
struct Way {
    to: GroundPoint,
    face: ItemKind,
}

fn way(
    folk: &folk::Folk,
    engine: &SimulationEngine,
    chores: &Chores,
    control: &direct::Control,
    me: usize,
    at: GroundPoint,
) -> Option<Way> {
    let c = folk.society.board.open.as_ref()?;
    let face = picture(c.calling);
    let place = |i: usize| {
        let state = engine.world().spatial_state(&direct::actor(i));
        state.map(|s| s.position())
    };
    let boss = || {
        let i = (0..roster::len()).find(|&i| folk.mind(i) == &c.employer)?;
        let face = ItemKind::Coin;
        place(i).map(|to| Way { to, face })
    };
    if c.finished() {
        return boss();
    }
    match c.calling {
        Calling::Porter | Calling::Smith => {
            let p = chores.prompt(me, at, control)?;
            Some(Way { to: p.to, face })
        }
        Calling::Gatherer => {
            let ware = c.ware?;
            let has = engine.world().wares(&direct::actor(me), ware);
            (has >= c.goal - c.done).then(boss)?
        }
        Calling::Hunter => prey(folk, engine, me, at)
            .and_then(place)
            .map(|to| Way { to, face }),
    }
}

/// The nearest bandit the player was sent for.
fn prey(folk: &folk::Folk, engine: &SimulationEngine, me: usize, at: GroundPoint) -> Option<usize> {
    let c = folk.society.board.open.as_ref()?;
    if c.calling != Calling::Hunter || c.finished() {
        return None;
    }
    let far = |i: &usize| {
        let state = engine.world().spatial_state(&direct::actor(*i));
        state.map_or(i128::MAX, |s| s.position().distance_squared(at))
    };
    (0..roster::len())
        .filter(|&i| folk.society.lawful(folk.mind(me), folk.mind(i)))
        .filter(|&i| identity::alive(engine, &direct::actor(i)))
        .min_by_key(far)
}

/// The fire of the bandits outside, as long as one of them is about.
#[derive(Component)]
pub(super) struct Fire(GroundPoint);

pub(crate) fn camp_site(folk: &folk::Folk, roster: &roster::Roster) -> Option<GroundPoint> {
    if folk.society.board.outlaws.is_empty() {
        return None;
    }
    roster
        .entries
        .iter()
        .take(folk.minds_slice().len())
        .enumerate()
        .rev()
        .find_map(|(i, r)| folk.society.bandit(folk.mind(i)).then_some(r.hangout_spot))
}

pub(super) fn camp(
    mut commands: Commands,
    folk: Option<Res<folk::Folk>>,
    roster: Option<Res<roster::Roster>>,
    control: Res<direct::Control>,
    mats: Option<Res<surface::Materials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    fires: Query<(Entity, &Fire)>,
) {
    let (Some(folk), Some(roster), Some(mats)) = (folk, roster, mats) else {
        return;
    };
    if folk.society.board.outlaws.is_empty() && fires.is_empty() {
        return;
    }
    let at = camp_site(&folk, &roster);
    for (e, fire) in &fires {
        if Some(fire.0) == at {
            return;
        }
        commands.entity(e).despawn();
    }
    if let Some(at) = at {
        let p = control.local(at);
        let foot = Vec3::new(p.x, control.ground_y(p.x, p.y), p.y);
        commands.spawn((
            Fire(at),
            stand::mesh_pair(meshes.add(town::campfire(roster.world_seed)), &mats),
            Transform::from_translation(foot),
            Name::new("Bandit camp"),
        ));
    }
}

#[derive(Component, Clone, Copy)]
pub(crate) enum Bit {
    Board,
    Trade,
    Count,
    Way,
    Arrow,
    Far,
    Pay,
}

pub(super) fn spawn(mut commands: Commands) {
    if talk::bare() {
        return;
    }
    let shows = |item: ItemKind| Shows { item, pale: false };
    commands
        .spawn((
            Bit::Board,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(14.),
                top: Val::Px(14.),
                padding: UiRect::axes(Val::Px(18.), Val::Px(10.)),
                ..row(10.)
            },
            Tone::Button,
            BorderRadius::all(Val::Px(6.)),
            GlobalZIndex(20),
            Visibility::Hidden,
        ))
        .with_children(|board| {
            board.spawn((Bit::Trade, shows(ItemKind::Plank), square(46.)));
            board.spawn((Bit::Count, write(20., Ink::Main)));
            board.spawn((Bit::Way, row(4.))).with_children(|way| {
                way.spawn((Bit::Arrow, Drawn(Sign::Arrow, Ink::Good), square(30.)));
                way.spawn((Bit::Far, write(14., Ink::Faint)));
            });
            board.spawn((shows(ItemKind::Coin), square(28.)));
            board.spawn((Bit::Pay, write(17., Ink::Accent)));
        });
}

/// The wheel over the work, and the board.
#[allow(clippy::too_many_arguments, clippy::type_complexity)] // Bevy system parameters
pub(crate) fn draw(
    mut yard: ResMut<Yard>,
    chores: Res<Chores>,
    (bazaar, duel): (Res<bazaar::Bazaar>, Res<talk::duel::Duel>),
    folk: Option<Res<folk::Folk>>,
    session: Option<Res<SimulationSession>>,
    control: Res<direct::Control>,
    player: Res<market::Player>,
    busy: Busy,
    camera: Query<&GlobalTransform, water_view::mirror::MainCamera>,
    mut bits: Query<(
        &Bit,
        &mut Node,
        &mut Transform,
        Option<&mut Visibility>,
        Option<&mut Shows>,
        Option<&mut Text>,
    )>,
) {
    let (Some(folk), Some(session)) = (folk, session) else {
        return;
    };
    let me = player.index;
    let engine = &session.0;
    let state = engine.world().spatial_state(&direct::actor(me));
    let Some(at) = state.map(|s| s.position()) else {
        return;
    };
    let free = !busy.is();
    let prompt = chores.prompt(me, at, &control).filter(|p| p.near && free);
    if let Some(p) = prompt {
        yard.aim = Some(Aim {
            at: p.at,
            face: match (p.calling, p.bears) {
                (Calling::Smith, _) => Face::Sign(Sign::Hammer),
                (_, true) => Face::Sign(Sign::Arrow),
                _ => Face::Sign(Sign::Hand),
            },
            done: p.done,
            press: Press::Key("E"),
            lacks: false,
            drags: false,
        });
    } else if free
        && yard.aim.is_none()
        && let Some(i) = prey(&folk, engine, me, at)
        && let Some(s) = engine.world().spatial_state(&direct::actor(i))
        && s.position().distance_squared(at) < 140 * 140
        && !duel.fights()
    {
        let p = control.local(s.position());
        let near = s.position().distance_squared(at) < 50 * 50;
        yard.aim = Some(Aim {
            at: Vec3::new(p.x, control.ground_y(p.x, p.y) + 2.2, p.y),
            face: Face::Sign(Sign::Sword),
            done: 0.,
            press: if near { Press::Click } else { Press::Nothing },
            lacks: false,
            drags: false,
        });
    } else if free
        && bazaar.shop.is_none()
        && yard.aim.is_none()
        && let Some((_, keeper)) = chores.stall_at(at)
        && let Some(k) = engine.world().spatial_state(&direct::actor(keeper))
    {
        let p = control.local(k.position());
        yard.aim = Some(Aim {
            at: Vec3::new(p.x, control.ground_y(p.x, p.y) + 2.1, p.y),
            face: Face::Item(ItemKind::Coin),
            done: 0.,
            press: Press::Key("E"),
            lacks: false,
            drags: false,
        });
    }
    let contract = folk.society.board.open.as_ref().filter(|_| free);
    let way = contract.and_then(|_| way(&folk, engine, &chores, &control, me, at));
    for (bit, mut node, mut turn, seen, shows, text) in &mut bits {
        if let Bit::Board = bit {
            if let Some(mut seen) = seen {
                seen.set_if_neq(match contract {
                    Some(_) => Visibility::Inherited,
                    None => Visibility::Hidden,
                });
            }
            continue;
        }
        let Some(c) = contract else { continue };
        let write = |text: Option<Mut<Text>>, words: String| {
            if let Some(mut text) = text
                && text.0 != words
            {
                text.0 = words;
            }
        };
        match bit {
            Bit::Board => {}
            Bit::Trade => {
                let ware = c.ware.filter(|_| !c.finished()).map(bazaar::item);
                let item = ware.or(way.as_ref().map(|w| w.face));
                if let Some(mut shows) = shows {
                    let item = item.unwrap_or(picture(c.calling));
                    shows.set_if_neq(Shows { item, pale: false });
                }
            }
            Bit::Count => {
                let id = direct::actor(me);
                let held = c.ware.map_or(0, |w| engine.world().wares(&id, w));
                let done = (c.done + held).min(c.goal);
                write(text, format!("{done}/{}", c.goal));
            }
            Bit::Pay => write(text, c.pay.to_string()),
            Bit::Way => {
                let display = if way.is_some() {
                    Display::Flex
                } else {
                    Display::None
                };
                if node.display != display {
                    node.display = display;
                }
            }
            Bit::Arrow | Bit::Far => {
                let Some(way) = &way else { continue };
                let off = Vec2::new((way.to.x - at.x) as f32, (way.to.z - at.z) as f32) * 0.1;
                if let Bit::Far = bit {
                    write(text, format!("{:.0} m", off.length()));
                } else if let Ok(camera) = camera.single() {
                    // Up is ahead, as the camera looks.
                    let off = Vec3::new(off.x, 0., off.y);
                    let ahead = camera.forward().with_y(0.).normalize_or_zero();
                    let right = camera.right().with_y(0.).normalize_or_zero();
                    let angle = (-off.dot(ahead)).atan2(off.dot(right));
                    turn.set_if_neq(turn.with_rotation(Quat::from_rotation_z(angle)));
                }
            }
        }
    }
}
