//! Map offers live in the current conversation and expire on another topic.
//! No language model can issue a payment.
use super::*;
use planet::atlas::journal::{
    Journal,
    trade::{Offer, Refusal},
};

#[allow(clippy::too_many_arguments)]
pub(super) fn answer(
    line: &str,
    who: [usize; 2],
    folk: &folk::Folk,
    prior: Option<Offer>,
    pending: &mut Option<Offer>,
    journal: Option<&mut Journal>,
    residents: Option<&roster::Roster>,
    session: Option<&mut SimulationSession>,
    control: Option<&direct::Control>,
    village: Option<&build::Village>,
) -> Option<Spoken> {
    let lang = folk.society.lang;
    let matches = |options: &[&str]| {
        let line = line.trim_matches(|c: char| !c.is_alphanumeric());
        options.iter().any(|ask| line.eq_ignore_ascii_case(ask))
    };
    let maps = journal?;
    let roster = residents?;
    let reply = if matches(&[
        "tunjukkan peta",
        "tunjukkan petamu",
        "peta sekitar",
        "minta petunjuk",
        "show me your map",
        "show me the map",
        "local map",
    ]) {
        if maps.directions(roster, who)? {
            lang.pick("I've marked my usual stops and places I've visited. Ask to buy a map for more.",
                "Kutandai tempat yang biasa kudatangi dan yang pernah kulalui. Kalau ingin lebih lengkap, coba tanya “Beli peta”.")
        } else {
            lang.pick("You already have my directions. Ask to buy a map for more.",
                "Petunjukku sudah ada di petamu. Coba tanya “Beli peta”.")
        }.to_owned()
    } else if matches(&[
        "beli peta",
        "jual peta",
        "harga peta",
        "peta dagang",
        "rute dagang",
        "buy map",
        "buy a map",
        "map price",
        "trade routes",
    ]) {
        let quote = match maps.quote(
            roster,
            who,
            folk,
            &session?.0,
            control?,
            village.and_then(|v| v.town.as_deref()),
        ) {
            Ok(offer) => {
                let reply = offer.describe(lang);
                *pending = Some(offer);
                reply
            }
            Err(reason) => refusal(lang, reason).to_owned(),
        };
        if let Some(report) = planet::atlas::journal::caravan::report(roster, folk, who[1], lang) {
            format!("{report} {quote}")
        } else {
            quote
        }
    } else if ["setuju beli peta", "confirm map purchase"]
        .iter()
        .any(|s| line.trim().eq_ignore_ascii_case(s))
    {
        if let Some(offer) = prior {
            match maps.buy(roster, who, &mut session?.0, offer) {
                Ok(price) => match lang {
                    Lang::Id => format!(
                        "Kuterima {price} koin. Sudah kusalin ke peta perjalananmu. Buka dengan / setelah kita selesai bicara."
                    ),
                    Lang::En => format!(
                        "I received {price} coins. I've copied the marks to your map. Press / after our talk."
                    ),
                },
                Err(reason) => refusal(lang, reason).to_owned(),
            }
        } else {
            lang.pick("Ask me to 'Buy map' first.", "Tanyakan “Beli peta” dulu.")
                .to_owned()
        }
    } else {
        return None;
    };
    Some(Spoken {
        reading: None,
        reply,
        gesture: lang.pick("points", "menunjuk").to_owned(),
        body: Vec::new(),
    })
}

fn refusal(lang: Lang, reason: Refusal) -> &'static str {
    match reason {
        Refusal::Known => lang.pick(
            "Your map already covers those places. Keep your coins.",
            "Tempat itu sudah ada di petamu. Simpan saja uangmu.",
        ),
        Refusal::Insufficient => lang.pick(
            "You don't have enough coins for this map.",
            "Koinmu belum cukup untuk membeli peta ini.",
        ),
        Refusal::Unavailable => lang.pick(
            "I can't sell you a map here. You can ask for directions.",
            "Aku belum bisa menjual peta di sini. Kau boleh minta petunjuk.",
        ),
    }
}

// Separate buttons prevent a second click on the old quote from accepting
// a new one. All requests go through the same path as typed speech.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Company(chronicles_sim::company::Order),
    Directions,
    Quote,
    Cancel,
    Confirm,
    Trade,
    Switch,
    CloseTrade,
    Deal(usize),
}

impl Action {
    pub(super) fn on_counter(self) -> bool {
        matches!(self, Self::Switch | Self::CloseTrade | Self::Deal(_))
    }

    pub(super) fn applies(self, s: &Session) -> bool {
        if self.on_counter() || s.barter.is_some() {
            return self.on_counter() && s.barter.is_some();
        }
        s.map_offer.is_some() == matches!(self, Self::Cancel | Self::Confirm)
    }

    pub(super) fn phrase(self, lang: Lang) -> Option<&'static str> {
        match self {
            Self::Company(order) => Some(recruit::phrase(order, lang)),
            Self::Directions => Some(lang.pick("Show me your map", "Tunjukkan peta")),
            Self::Quote => Some(lang.pick("Buy map", "Beli peta")),
            Self::Confirm => Some(lang.pick("Confirm map purchase", "Setuju beli peta")),
            Self::Trade => Some(lang.pick("Trade", "Berdagang")),
            Self::Switch | Self::CloseTrade | Self::Deal(_) | Self::Cancel => None,
        }
    }
}

pub(super) fn ready(s: &Session) -> bool {
    s.waiting.is_none()
        && s.input.is_empty()
        && !s.leaving
        && !s.reaching
        && !s.ended
        && s.job.is_none()
        && s.work.is_empty()
        && s.log.last().is_none_or(Entry::done)
}

#[derive(Component)]
pub(super) struct Label(Action);

pub(super) fn spawn(mut commands: Commands) {
    use chronicles_sim::company::{Order,Role};
    use skin::{Ink, Tone};
    if bare() {
        return;
    }
    for action in [
        Action::Directions,
        Action::Quote,
        Action::Cancel,
        Action::Confirm,
        Action::Trade,
    ].into_iter().chain(recruit::ORDERS.map(Action::Company)) {
        // The work button occupies the first row of this column.
        let top = match action {
            Action::Company(Order::Join | Order::Assign(Role::Companion | Role::Woodcutter)) => 14.,
            Action::Company(Order::Assign(Role::Miner)) => 54.,
            Action::Company(Order::Assign(Role::CaveMiner | Role::Farmer)) => 214.,
            Action::Company(Order::Assign(Role::Herder)) => 254.,
            Action::Company(Order::Assign(Role::Forager)) => 94.,
            Action::Company(Order::Assign(Role::Settler | Role::Patrol)) => 134.,
            Action::Company(Order::Assign(Role::Guard) | Order::Leave) => 174.,
            Action::Directions | Action::Cancel | Action::Company(Order::Assign(Role::Builder)) => 54.,
            Action::Trade => 134.,
            _ => 94.,
        };
        commands
            .spawn((
                action,
                Button,
                Visibility::Hidden,
                GlobalZIndex(27),
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Percent(4.),
                    top: Val::Percent(30.),
                    margin: UiRect {
                        top: Val::Px(top),
                        right: match action {
                            Action::Company(Order::Assign(Role::Farmer | Role::Herder)) => Val::Px(180.),
                            Action::Company(Order::Assign(role)) if role.works() || role == Role::Guard => Val::Px(340.),
                            Action::Company(_) => Val::Px(180.),
                            _ => Val::ZERO,
                        },
                        ..default()
                    },
                    padding: UiRect::axes(Val::Px(12.), Val::Px(7.)),
                    ..default()
                },
                Tone::Button,
                BorderRadius::all(Val::Px(6.)),
            ))
            .with_child((
                Label(action),
                hire::write(
                    14.,
                    if matches!(action, Action::Confirm) {
                        Ink::Accent
                    } else {
                        Ink::Main
                    },
                ),
            ));
    }
}

pub(super) fn show(
    talk: Res<Talk>,
    blade: Res<blade::Blade>,
    folk: Res<folk::Folk>,
    journal: Option<Res<Journal>>,
    mut buttons: Query<(&Action, &mut Visibility)>,
    mut labels: Query<(&Label, &mut Text)>,
    mut previous: Local<Option<(Lang, Option<u64>)>>,
) {
    let session = talk
        .session
        .as_ref()
        .filter(|s| talk.film < 0.5 && blade.menu.is_none() && ready(s));
    for (action, mut visibility) in &mut buttons {
        visibility.set_if_neq(
            if session.is_some_and(|s| {
                action.applies(s)
                    && match action {
                        Action::Company(order) => recruit::visible(*order, &folk, s.partner),
                        _ => journal.is_some(),
                    }
                    && (*action != Action::Trade
                        || roster::with_active(|r| {
                            r.entries
                                .get(s.partner)
                                .is_some_and(|e| folk.commerce.route(&e.id).is_some())
                        }))
            }) {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        );
    }
    let Some(s) = session else { return };
    let lang = folk.society.lang;
    let price = s.map_offer.as_ref().map(Offer::price);
    if *previous == Some((lang, price)) {
        return;
    }
    *previous = Some((lang, price));
    for (Label(action), mut text) in &mut labels {
        let label = match action {
            Action::Company(order) => recruit::label(*order, lang),
            Action::Directions => lang.pick("Ask directions", "Minta petunjuk"),
            Action::Quote => lang.pick("See map offer", "Lihat tawaran peta"),
            Action::Cancel => lang.pick("Cancel", "Batal"),
            Action::Trade => lang.pick("Trade", "Berdagang"),
            Action::Switch | Action::CloseTrade | Action::Deal(_) => continue,
            Action::Confirm => {
                use std::fmt::Write;
                if let Some(price) = price {
                    text.0.clear();
                    let _ = write!(
                        text.0,
                        "{} · {price} {}",
                        lang.pick("Buy", "Beli"),
                        lang.pick("coins", "koin")
                    );
                }
                continue;
            }
        };
        if text.0 != label {
            text.0.clear();
            text.0.push_str(label);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planet::atlas::journal::caravan;
    use crate::talk::tests::{press, type_line};
    use crate::tests::{direct_app, frame, keys};
    use chronicles_mind::{culture::CultureKey, era::Era, standing::Standing};

    #[test]
    fn caravan_encounter_freezes_the_return_and_sells_only_the_completed_trip() {
        let mut app = direct_app();
        // The active roster and terrain are thread-local in tests. Keep this
        // generated world off the workers shared with other dialogue tests.
        app.edit_schedule(Update, |s| {
            s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
        });
        let seed = realm::begin(1068, Some(Standing::City), Some(realm::Belt::Temperate));
        terrain::elsewhere(Some(seed));
        let (r, mut sim, c, village, mut f) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed,
                era: Era::Medieval,
                culture: Some(CultureKey::FirePeak),
                resident_count: 4,
                city: true,
                player_name: None,
                player_male: None,
            });
        let trader = r.entries[2].id.clone();
        let buyer = r.entries[0].id.clone();
        let position =
            |sim: &SimulationEngine| sim.world().spatial_state(&trader).unwrap().position();
        // Let the resident make the entire journey. Only the test player is
        // placed beside the road, once the merchant has left the far gate.
        let mut met = None;
        for _ in 0..sim.ticks_per_day() {
            sim.advance();
            caravan::advance(&mut sim, &r, &mut f, &c, 0);
            sim.drain_events();
            if let Some(log) = f.caravans.get(&trader)
                && let Some(j) = log.current()
                && j.returning()
                && j.previous() != j.position()
                && j.position()
                    .distance_squared(*log.visited()[0].road.last().unwrap())
                    > 100 * 100
            {
                met = Some(position(&sim));
                break;
            }
        }
        let at = met.expect("meet the returning caravan on the road");
        let beside = GroundPoint {
            x: at.x + 10,
            z: at.z,
        };
        assert!(
            sim.relocate_debug(&buyer, beside, &planet::bounds())
                .unwrap()
        );
        let tick = sim.tick();
        app.insert_resource(r)
            .insert_resource(SimulationSession(sim))
            .insert_resource(f)
            .insert_resource(c)
            .insert_resource(village)
            .init_resource::<Journal>()
            .add_systems(Startup, (spawn, barter::spawn))
            .add_systems(Update, (show, barter::show).after(converse));
        frame(&mut app, 16);
        keys(&mut app, &[KeyCode::Enter], 16);
        let talk = app.world().resource::<Talk>();
        assert_eq!(talk.session.as_ref().map(|s| s.partner), Some(2));
        let click = |app: &mut App, action: Action| {
            let world = app.world_mut();
            let mut buttons = world.query::<(&Action, &Visibility, &mut Interaction)>();
            let mut found = false;
            for (a, v, mut i) in buttons.iter_mut(world) {
                *i = if action == *a && *v != Visibility::Hidden {
                    found = true;
                    Interaction::Pressed
                } else {
                    Interaction::None
                };
            }
            assert!(found, "missing button {action:?}");
            world.resource_mut::<Talk>().typed.push(Typed::Click);
            frame(app, 16);
        };
        click(&mut app, Action::Trade);
        for _ in 0..400 {
            frame(&mut app, 50);
            if ready(app.world().resource::<Talk>().session.as_ref().unwrap()) {
                break;
            }
        }
        use chronicles_core::harvest::stall::Ware;
        use chronicles_sim::caravan::commerce::Side;
        let quotes = |app: &App, side| {
            let f = app.world().resource::<folk::Folk>();
            let sim = &app.world().resource::<SimulationSession>().0;
            Ware::ALL
                .into_iter()
                .filter_map(|w| f.commerce.quote(sim, &buyer, &trader, side, w))
                .collect::<Vec<_>>()
        };
        let bags = |app: &App, w| {
            let sim = &app.world().resource::<SimulationSession>().0;
            [sim.world().wares(&buyer, w), sim.world().wares(&trader, w)]
        };
        let available = quotes(&app, Side::Buy);
        let (k, buy) = available
            .iter()
            .enumerate()
            .min_by_key(|(_, q)| q.price)
            .unwrap();
        let [had, held] = bags(&app, buy.ware);
        click(&mut app, Action::Deal(k));
        assert_eq!(bags(&app, buy.ware), [had + 1, held - 1]);
        click(&mut app, Action::Switch);
        let bids = quotes(&app, Side::Sell);
        let (k, sell) = bids
            .iter()
            .enumerate()
            .find(|(_, q)| q.ware == buy.ware)
            .unwrap();
        click(&mut app, Action::Deal(k));
        assert_eq!(bags(&app, buy.ware), [had, held]);
        let difference = buy.price - sell.price;
        click(&mut app, Action::CloseTrade);
        assert!(
            app.world()
                .resource::<Talk>()
                .session
                .as_ref()
                .unwrap()
                .barter
                .is_none()
        );
        type_line(&mut app, "Beli peta");
        for _ in 0..400 {
            frame(&mut app, 50);
            if ready(app.world().resource::<Talk>().session.as_ref().unwrap()) {
                break;
            }
        }
        let session = app.world().resource::<Talk>().session.as_ref().unwrap();
        assert_eq!(session.map_offer.as_ref().map(Offer::price), Some(6));
        type_line(&mut app, "Setuju beli peta");
        let sim = &app.world().resource::<SimulationSession>().0;
        assert_eq!(sim.tick(), tick);
        assert_eq!(position(sim), at);
        assert_eq!(sim.world().resources.balance(&buyer), Some(2 - difference));
        assert_eq!(sim.world().resources.balance(&trader), Some(6 + difference));
        let maps = app.world().resource::<Journal>();
        assert!(!maps.is_empty() && maps.valid(app.world().resource::<roster::Roster>()));
        press(&mut app, Key::Escape, None);
        for _ in 0..40 {
            frame(&mut app, 50);
        }
        assert!(!app.world().resource::<Talk>().still());
        let sim = &app.world().resource::<SimulationSession>().0;
        assert!(sim.tick() > tick);
        let folk = app.world().resource::<folk::Folk>();
        assert_ne!(
            position(sim),
            at,
            "hour={} danger={} alert={} bound={} busy={:?} task={:?} seed={}",
            crate::life::hour(sim),
            folk.danger(),
            folk.alert,
            folk.bound(2),
            folk.works(2),
            folk.errand(2),
            terrain::land().0
        );
        assert!(app.world().resource::<folk::Folk>().travelling(&trader));
    }
}
