//! Explicit orders, spoken to the current interlocutor only. Generated dialogue
//! and other NPCs' words can never initiate a recruitment or a change of role.
use super::*;
use chronicles_sim::company::{Order, Role};
use std::collections::BTreeSet;

pub(super) const ORDERS: [Order; 14] = [
    Order::Join,
    Order::Assign(Role::Companion),
    Order::Assign(Role::Builder),
    Order::Assign(Role::Soldier),
    Order::Leave,
    Order::Assign(Role::Woodcutter),
    Order::Assign(Role::Miner),
    Order::Assign(Role::CaveMiner),
    Order::Assign(Role::Forager),
    Order::Assign(Role::Farmer),
    Order::Assign(Role::Herder),
    Order::Assign(Role::Settler),
    Order::Assign(Role::Patrol),
    Order::Assign(Role::Guard),
];

pub(super) fn label(order: Order, lang: Lang) -> &'static str {
    match order {
        Order::Join => lang.pick("Recruit", "Rekrut"),
        Order::Assign(Role::Companion) => lang.pick("Follow", "Ikuti aku"),
        Order::Assign(Role::Builder) => lang.pick("Build together", "Bantu membangun"),
        Order::Assign(Role::Soldier) => lang.pick("Serve as soldier", "Jadi prajurit"),
        Order::Assign(Role::Woodcutter) => lang.pick("Fell trees", "Tebang pohon"),
        Order::Assign(Role::Miner) => lang.pick("Mine stone", "Tambang batu"),
        Order::Assign(Role::CaveMiner) => lang.pick("Mine cave ore", "Tambang mineral"),
        Order::Assign(Role::Forager) => lang.pick("Gather food", "Kumpulkan makanan"),
        Order::Assign(Role::Farmer) => lang.pick("Farm crops", "Bertani"),
        Order::Assign(Role::Herder) => lang.pick("Raise livestock", "Beternak"),
        Order::Assign(Role::Settler) => lang.pick("Build a village", "Bangun desa"),
        Order::Assign(Role::Patrol) => lang.pick("Patrol here", "Patroli desa"),
        Order::Assign(Role::Guard) => lang.pick("Guard here", "Jaga desa"),
        Order::Leave => lang.pick("Dismiss", "Lepas pengikut"),
    }
}

pub(super) fn phrase(order: Order, lang: Lang) -> &'static str {
    match order {
        Order::Join => lang.pick("Will you join my group?", "Mau bergabung denganku?"),
        Order::Assign(Role::Companion) => lang.pick("Travel with me.", "Ikut berjalan denganku."),
        Order::Assign(Role::Builder) => {
            lang.pick("Help me build a village.", "Bantu aku membangun desa.")
        }
        Order::Assign(Role::Soldier) => lang.pick("Fight by my side.", "Bertempurlah di sisiku."),
        Order::Assign(Role::Woodcutter) => lang.pick("Chop wood here.", "Tebang pohon di sini."),
        Order::Assign(Role::Miner) => lang.pick("Mine stone here.", "Tambang batu di sini."),
        Order::Assign(Role::CaveMiner) => {
            lang.pick("Mine ore in this cave.", "Tambang mineral di goa ini.")
        }
        Order::Assign(Role::Forager) => lang.pick("Find us food.", "Carikan kita makanan."),
        Order::Assign(Role::Farmer) => lang.pick("Tend a field here.", "Bertani di sini."),
        Order::Assign(Role::Herder) => lang.pick("Tend our livestock.", "Rawat ternak kita."),
        Order::Assign(Role::Settler) => lang.pick("Build a village here.", "Bangun desa di sini."),
        Order::Assign(Role::Patrol) => {
            lang.pick("Patrol the village.", "Berpatrolilah di sekitar desa.")
        }
        Order::Assign(Role::Guard) => lang.pick("Guard this post.", "Jaga pos ini."),
        Order::Leave => lang.pick(
            "You can leave my group.",
            "Kau boleh meninggalkan kelompokku.",
        ),
    }
}

fn parse(line: &str) -> Option<Order> {
    let trim = |c: char| !c.is_alphanumeric();
    let text = line.trim_matches(trim);
    let same = |s: &str| text.eq_ignore_ascii_case(s.trim_matches(trim));
    ORDERS
        .into_iter()
        .find(|&order| {
            [Lang::Id, Lang::En]
                .into_iter()
                .any(|lang| same(label(order, lang)) || same(phrase(order, lang)))
        })
        .or_else(|| {
            if same("ayo ikut aku")
                || same("ikut aku")
                || same("ikut denganku")
                || same("follow me")
            {
                Some(Order::Assign(Role::Companion))
            } else if same("join me") || same("jadilah pengikutku") || same("aku ingin merekrutmu")
            {
                Some(Order::Join)
            } else if same("bantu bangun desa") {
                Some(Order::Assign(Role::Builder))
            } else if same("tambang di goa")
                || same("tambang di gua")
                || same("tambang bijih")
                || same("mine ore")
            {
                Some(Order::Assign(Role::CaveMiner))
            } else if same("menambang") || same("tambang") {
                Some(Order::Assign(Role::Miner))
            } else if same("bercocok tanam")
                || same("tanam pangan")
                || same("jadi petani")
                || same("farm")
            {
                Some(Order::Assign(Role::Farmer))
            } else if same("jadi peternak")
                || same("rawat ternak")
                || same("beternak di sini")
                || same("tend livestock")
            {
                Some(Order::Assign(Role::Herder))
            } else if same("cari makanan") || same("mengumpulkan makanan") {
                Some(Order::Assign(Role::Forager))
            } else if same("menebang pohon") || same("tebang kayu") {
                Some(Order::Assign(Role::Woodcutter))
            } else if same("patroli") || same("berpatroli") {
                Some(Order::Assign(Role::Patrol))
            } else if same("jaga di sini") || same("menjaga desa") {
                Some(Order::Assign(Role::Guard))
            } else if same("jadilah prajuritku") || same("jadi prajuritku") {
                Some(Order::Assign(Role::Soldier))
            } else {
                None
            }
        })
}

pub(super) fn visible(order: Order, folk: &folk::Folk, npc: usize) -> bool {
    if !roster::is_procedural() || !folk.lives(npc) || folk.minor(npc) {
        return false;
    }
    match (order, folk.follower(npc)) {
        (Order::Join, None) => {
            !folk.bound(npc) && !folk.on_road(npc) && folk.society.serves(folk.mind(npc)).is_none()
        }
        (Order::Assign(role), Some(old)) => role != old,
        (Order::Leave, Some(_)) => true,
        _ => false,
    }
}

pub(super) fn answer(
    line: &str,
    [me, npc]: [usize; 2],
    f: &mut folk::Folk,
    sim: &mut SimulationEngine,
    c: &direct::Control,
    busy: bool,
) -> Option<Spoken> {
    let mut order = parse(line)?;
    if !roster::is_procedural()
        || me == npc
        || npc >= f.minds_slice().len()
        || me >= f.minds_slice().len()
    {
        return None;
    }
    let lang = f.society.lang;
    let current = f.follower(npc);
    // With a town guard, “jadi prajurit” is the player's own enlistment request.
    if current.is_none()
        && order == Order::Assign(Role::Soldier)
        && chronicles_mind::army::wish(line).is_some()
    {
        return None;
    }
    if current.is_none() && order == Order::Assign(Role::Companion) {
        order = Order::Join;
    }
    let person = f.society.get(f.mind(npc))?;
    let wary = person
        .bonds
        .get(f.mind(me))
        .is_some_and(|bond| bond.regard() < 0.);
    let [leader, id] = [me, npc].map(direct::actor);
    let denied = if order == Order::Join && current.is_some() {
        Some(lang.pick("I'm already with you.", "Aku sudah ikut denganmu."))
    } else if order == Order::Leave && current.is_none() {
        Some(lang.pick("I'm not in your group.", "Aku belum ikut kelompokmu."))
    } else if order == Order::Leave {
        None
    } else if f.minor(npc) || f.minor(me) {
        Some(lang.pick(
            "We're too young for this.",
            "Kita belum cukup umur untuk itu.",
        ))
    } else if busy
        || !person.alive()
        || person.bondage.is_some()
        || f.condition(npc).faint
        || f.on_road(npc)
        || f.resettled(npc)
        || f.works(npc) == folk::Works::Laden
        || f.duty.contains(&npc)
        || f.society.outlaw(f.mind(npc))
        || f.society.serves(f.mind(npc)).is_some()
        || sim
            .world()
            .spatial_state(&id)
            .is_some_and(|s| s.need_visit().is_some())
    {
        Some(lang.pick(
            "I cannot come with you right now.",
            "Aku belum bisa ikut sekarang.",
        ))
    } else if order == Order::Assign(Role::CaveMiner)
        && (c.cave.is_some()
            || sim
                .world()
                .spatial_state(&leader)
                .and_then(|s| followers::entrance(s.position()))
                .is_none())
    {
        Some(lang.pick(
            "Take me to the cave mouth first.",
            "Ajak aku ke depan mulut goa dulu.",
        ))
    } else if matches!(order, Order::Assign(Role::Farmer | Role::Herder)) && c.cave.is_some() {
        Some(lang.pick("We need open ground.", "Kita perlu lahan di permukaan."))
    } else if order == Order::Assign(Role::Settler) && c.cave.is_some() {
        Some(lang.pick(
            "Let's build above ground.",
            "Kita bangun desa di permukaan dulu.",
        ))
    } else if current.is_none() && wary {
        Some(lang.pick(
            "After what happened between us? I don't trust you.",
            "Setelah apa yang terjadi? Aku belum percaya padamu.",
        ))
    } else if current.is_none() && order != Order::Join {
        Some(lang.pick("Invite me to your group first.", "Ajak aku bergabung dulu."))
    } else {
        None
    };
    let reach = (REACH * 10.).round() as u32;
    let accepted = denied.is_none() && f.company.order(sim, &leader, &id, order, reach);
    let reply = if accepted {
        f.escort.clear(npc);
        match order {
            Order::Leave => {
                f.release(sim, &c.area, npc);
                if f.company.is_empty() {
                    f.escort = default();
                }
                lang.pick(
                    "Safe travels. I'll go my own way.",
                    "Hati-hati di jalan. Aku pamit dulu.",
                )
            }
            _ => {
                f.take(sim, npc);
                match order {
                    Order::Join => lang.pick(
                        "I'll come along. I can help build or stand guard.",
                        "Aku ikut. Kalau perlu, aku bisa bantu membangun atau jadi prajurit.",
                    ),
                    Order::Assign(Role::Builder) => lang.pick(
                        "Show me a site with supplies. I'll help build it.",
                        "Ajak aku ke tapak dan sediakan bahannya. Kita bangun bersama.",
                    ),
                    Order::Assign(Role::Soldier) => lang.pick(
                        "I'll keep watch and fight beside you.",
                        "Aku akan menjagamu dan bertempur di sisimu.",
                    ),
                    Order::Assign(Role::Woodcutter) => lang.pick(
                        "I'll take the wood to our store, a building site or you.",
                        "Kayunya kubawa ke gudang, ke tapak, atau langsung kepadamu."),
                    Order::Assign(Role::CaveMiner) => lang.pick(
                        "I'll mine the veins and take the ore to our store or bring it to you.",
                        "Aku akan masuk goa dan membawa bijihnya ke gudang atau kepadamu."),
                    Order::Assign(Role::Miner) => lang.pick(
                        "I'll take the stone to our store, a building site or you.",
                        "Batunya kubawa ke gudang, ke tapak, atau langsung kepadamu."),
                    Order::Assign(Role::Forager) => lang.pick(
                        "I'll pick ripe fruit here and bring it to our store or to you.",
                        "Aku petik buah matang dan membawanya ke gudang atau kepadamu."),
                    Order::Assign(Role::Farmer) => lang.pick(
                        "I'll tend the field and bring the harvest to our store or to you.",
                        "Aku akan mengolah ladang dan mengantar panen ke gudang atau kepadamu."),
                    Order::Assign(Role::Herder) => lang.pick(
                        "I'll build a pen by our store, gather feed and raise young when we have enough.",
                        "Aku akan membangun kandang di dekat gudang dan mencari pakan. Kalau cukup, ternak akan kubiakkan."),
                    Order::Assign(Role::Settler) => lang.pick(
                        "I'll build here. If there are no plans I'll stake a cottage with a store.",
                        "Aku membangun di sini. Kalau belum ada denah, kupatok rumah dengan gudang."),
                    Order::Assign(Role::Patrol) => lang.pick(
                        "I'll patrol around this point and drive off raiders.",
                        "Aku akan berpatroli di sekitar sini dan menghalau penyerang."),
                    Order::Assign(Role::Guard) => lang.pick(
                        "I'll hold this post and return after each fight.",
                        "Aku jaga pos ini dan kembali kemari setelah bertempur."),
                    _ => lang.pick(
                        "Lead the way. I'll follow.",
                        "Kau jalan duluan. Aku mengikuti.",
                    ),
                }
            }
        }
    } else {
        denied.unwrap_or_else(|| lang.pick("Come closer first.", "Mendekat dulu."))
    };
    Some(Spoken {
        reading: None,
        reply: reply.to_owned(),
        gesture: if accepted {
            lang.pick("nods", "mengangguk")
        } else {
            lang.pick("shakes their head", "menggeleng")
        }
        .to_owned(),
        body: Vec::new(),
    })
}

pub(super) fn defend(
    fray: &mut [BTreeSet<usize>; 2],
    f: &folk::Folk,
    sim: &SimulationEngine,
    me: usize,
    ailing: &ailing::Ailing,
    band: &bandits::Band,
    fighting: bool,
) {
    let [ours, theirs] = fray;
    roster::with_active(|r| {
        if f.company.leader() != r.entries.get(me).map(|e| &e.id) {
            return;
        }
        let position = |i: usize| {
            let e = r.entries.get(i)?;
            let p = sim.world().spatial_state(&e.id)?.position();
            identity::alive(sim, &e.id).then_some(p)
        };
        let Some(here) = position(me) else {
            return;
        };
        let reach = i128::from((duel::LOOKS * 10.) as i32).pow(2);
        for (i, e) in r.entries.iter().enumerate().take(f.minds_slice().len()) {
            let Some(role) = f.company.role(&e.id) else {
                continue;
            };
            if !role.armed() || ailing.busy(i) || f.condition(i).faint || theirs.contains(&i) {
                continue;
            }
            let Some(at) = position(i) else {
                continue;
            };
            let base = f.company.post(&e.id).unwrap_or(here);
            let limit = if role == Role::Patrol {
                reach * 4
            } else {
                reach
            };
            let threatens = |&o: &usize| {
                f.minds_slice().get(o).is_some_and(|m| f.society.outlaw(m))
                    && !ailing.lies(o)
                    && position(o).is_some_and(|p| {
                        p.distance_squared(base) < limit && p.distance_squared(at) < reach
                    })
            };
            if theirs.iter().any(threatens) || fighting && band.roused.iter().any(threatens) {
                ours.insert(i);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::talk::tests::{press, type_line};
    use crate::tests::{direct_app, frame, keys};

    #[test]
    fn recruiting_uses_the_open_conversation_and_the_roles_survive_a_world_save() {
        let mut app = direct_app();
        app.edit_schedule(Update, |s| {
            s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
        });
        let seed = realm::begin(1068, None, None);
        terrain::elsewhere(Some(seed));
        let (r, mut sim, c, v, mut f) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed,
                era: chronicles_mind::era::Era::Medieval,
                culture: None,
                resident_count: 4,
                city: true,
                player_name: None,
                player_male: None,
            });
        r.activate();
        let [me, npc] = [0, 1].map(direct::actor);
        let [a, b] = [0, 1].map(|i| f.mind(i).clone());
        f.society.get_mut(&b).unwrap().bonds.remove(&a);
        let at = sim.world().spatial_state(&me).unwrap().position();
        let next = [(10, 0), (-10, 0), (0, 10), (0, -10)]
            .into_iter()
            .map(|(x, z)| GroundPoint {
                x: at.x + x,
                z: at.z + z,
            })
            .find(|p| c.area.open(*p))
            .unwrap_or(at);
        assert!(sim.relocate_debug(&npc, next, &planet::bounds()).unwrap());
        app.insert_resource(r)
            .insert_resource(SimulationSession(sim))
            .insert_resource(c)
            .insert_resource(v)
            .insert_resource(f)
            .add_systems(Startup, maps::spawn)
            .add_systems(Update, maps::show.after(converse));
        frame(&mut app, 16);
        keys(&mut app, &[KeyCode::Enter], 16);
        assert_eq!(
            app.world()
                .resource::<Talk>()
                .session
                .as_ref()
                .unwrap()
                .partner,
            1
        );
        let ready = |app: &mut App| {
            for _ in 0..400 {
                frame(app, 50);
                if maps::ready(app.world().resource::<Talk>().session.as_ref().unwrap()) {
                    return;
                }
            }
            panic!("no turn to speak");
        };
        ready(&mut app);
        let world = app.world_mut();
        let mut q = world.query::<(&maps::Action, &Visibility, &mut Interaction)>();
        let mut found = false;
        for (button, vis, mut hit) in q.iter_mut(world) {
            if *button == maps::Action::Company(Order::Join) && *vis != Visibility::Hidden {
                *hit = Interaction::Pressed;
                found = true;
            }
        }
        assert!(found);
        world.resource_mut::<Talk>().typed.push(Typed::Click);
        frame(&mut app, 16);
        let role = |app: &App| app.world().resource::<folk::Folk>().company.role(&npc);
        assert_eq!(role(&app), Some(Role::Companion));
        ready(&mut app);
        type_line(&mut app, "Bantu aku membangun desa.");
        assert_eq!(role(&app), Some(Role::Builder));
        ready(&mut app);
        type_line(&mut app, "Jadi prajurit");
        assert_eq!(role(&app), Some(Role::Soldier));
        press(&mut app, Key::Escape, None);
        for _ in 0..80 {
            frame(&mut app, 50);
        }
        let data = save::encode(app.world()).unwrap();
        app.world_mut()
            .resource_mut::<folk::Folk>()
            .company
            .remove(&npc);
        save::restore(app.world_mut(), &data).unwrap();
        assert_eq!(role(&app), Some(Role::Soldier));
        assert_eq!(
            app.world().resource::<folk::Folk>().company.leader(),
            Some(&me)
        );
    }

    #[test]
    fn only_volunteers_in_arms_defend_against_active_hostiles() {
        let (r, mut sim, c, _, mut f) = roster::build_procedural_world(4217, 4);
        r.activate();
        for i in 0..4 {
            let at = GroundPoint {
                x: i as i32 * 5,
                z: 0,
            };
            assert!(
                sim.relocate_debug(&direct::actor(i), at, &planet::bounds())
                    .unwrap()
            );
        }
        let [a, b, d] = [0, 1, 2].map(|i| f.mind(i).clone());
        f.society.get_mut(&b).unwrap().bonds.remove(&a);
        let say = |f: &mut folk::Folk, sim: &mut SimulationEngine, order| {
            answer(phrase(order, Lang::Id), [0, 1], f, sim, &c, false).unwrap()
        };
        assert!(answer("Jadi prajurit", [0, 1], &mut f, &mut sim, &c, false).is_none());
        f.duty.insert(1);
        say(&mut f, &mut sim, Order::Join);
        assert!(f.company.is_empty());
        f.duty.remove(&1);
        answer("Ikut aku", [0, 1], &mut f, &mut sim, &c, false).unwrap();
        assert_eq!(f.follower(1), Some(Role::Companion));
        let mut band = bandits::Band::default();
        band.roused.insert(2);
        let mut sides = [BTreeSet::new(), BTreeSet::new()];
        let down = ailing::Ailing::default();
        say(&mut f, &mut sim, Order::Assign(Role::Soldier));
        say(&mut f, &mut sim, Order::Join);
        assert_eq!(f.follower(1), Some(Role::Soldier));
        defend(&mut sides, &f, &sim, 0, &down, &band, true);
        assert!(sides[0].is_empty());
        f.society.board.outlaws.insert(d);
        defend(&mut sides, &f, &sim, 0, &down, &band, true);
        assert_eq!(sides[0], BTreeSet::from([1]));
        // A siege uses the other side of the fray even before the player
        // draws a weapon. When the foe retreats the volunteer stands down.
        sides = [BTreeSet::new(), BTreeSet::from([2])];
        defend(&mut sides, &f, &sim, 0, &down, &band, false);
        assert!(sides[0].contains(&1));
        sim.relocate_debug(
            &direct::actor(2),
            GroundPoint { x: 350, z: 0 },
            &planet::bounds(),
        )
        .unwrap();
        sides[0].clear();
        defend(&mut sides, &f, &sim, 0, &down, &band, false);
        assert!(sides[0].is_empty());
        sim.relocate_debug(
            &direct::actor(2),
            GroundPoint { x: 10, z: 0 },
            &planet::bounds(),
        )
        .unwrap();
        sides[0].clear();
        say(&mut f, &mut sim, Order::Assign(Role::Guard));
        sim.relocate_debug(
            &direct::actor(0),
            GroundPoint { x: 450, z: 0 },
            &planet::bounds(),
        )
        .unwrap();
        defend(&mut sides, &f, &sim, 0, &down, &band, false);
        assert!(
            sides[0].contains(&1),
            "a guard protects the post with the leader away"
        );
        sim.relocate_debug(
            &direct::actor(0),
            GroundPoint { x: 0, z: 0 },
            &planet::bounds(),
        )
        .unwrap();
        sides[0].clear();
        say(&mut f, &mut sim, Order::Assign(Role::Builder));
        defend(&mut sides, &f, &sim, 0, &down, &band, true);
        assert!(sides[0].is_empty());
        say(&mut f, &mut sim, Order::Leave);
        assert!(f.company.is_empty() && !f.along(1));
        assert!(parse("aku tidak mau jadi prajurit").is_none());
        for order in ORDERS {
            assert_eq!(parse(phrase(order, Lang::En)), Some(order));
        }
    }
}
