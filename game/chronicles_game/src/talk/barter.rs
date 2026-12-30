//! Conversation-only caravan counter. The quote belongs to one speaker and
//! one customer. Rebuild the sheet only on opening, a tab change or a trade.
use super::maps::Action;
use super::*;
use chronicles_core::harvest::stall::Ware;
use chronicles_sim::caravan::commerce::{Quote, Refusal, Side};
use planet::atlas::journal::caravan::depot_name;
use std::sync::Arc;

pub(super) struct Board {
    customer: CharacterId,
    trader: CharacterId,
    side: Side,
    title: String,
    purse: String,
    feedback: String,
    rows: Vec<(Quote, String)>,
}
pub(super) type Sheet = Arc<Board>;

fn label(w: Ware, lang: Lang) -> &'static str {
    match w {
        Ware::Food => lang.pick("Meal", "Makanan"),
        Ware::Wood => lang.pick("Wood", "Kayu"),
        Ware::Stone => lang.pick("Stone", "Batu"),
        Ware::Clay => lang.pick("Clay", "Tanah liat"),
        Ware::Fibre => lang.pick("Fibre", "Serat"),
        Ware::Axe => lang.pick("Axe", "Kapak"),
        Ware::Pick => lang.pick("Pickaxe", "Beliung"),
        Ware::Sword => lang.pick("Sword", "Pedang"),
    }
}

fn sheet(
    f: &folk::Folk,
    sim: &SimulationEngine,
    [me, other]: [usize; 2],
    side: Side,
    feedback: String,
) -> Option<Sheet> {
    let (customer, trader) = (direct::actor(me), direct::actor(other));
    let [from, to] = f.commerce.route(&trader)?;
    let lang = f.society.lang;
    let name = |p| depot_name(roster::world_seed(), p, lang);
    let title = format!("{}  →  {}", name(from), name(to));
    let balance = |id| sim.world().resources.balance(id).unwrap_or(0);
    let purse = format!(
        "{} {}     ·     {} {}",
        lang.pick("Your coins", "Koinmu"),
        balance(&customer),
        lang.pick("Merchant", "Pedagang"),
        balance(&trader)
    );
    let target = f.commerce.depot(to)?;
    let today = chronicles_sim::caravan::commerce::day(sim);
    let rows = Ware::ALL
        .into_iter()
        .filter_map(|ware| {
            let q = f.commerce.quote(sim, &customer, &trader, side, ware)?;
            let verb = if side == Side::Buy {
                lang.pick("Buy", "Beli")
            } else {
                lang.pick("Sell", "Jual")
            };
            let item = label(ware, lang);
            let local = target.price(ware, today);
            let destination = lang.pick("there", "di tujuan");
            let shortage = if target.available(ware, today) == 0 {
                lang.pick(" (sold out)", " (habis)")
            } else if target.scarce(ware) {
                lang.pick(" (scarce)", " (langka)")
            } else {
                ""
            };
            Some((
                q,
                format!(
                    "{verb} {item}  ×{}   ·   {}   |   {destination} {local}{shortage}",
                    q.quantity, q.price
                ),
            ))
        })
        .collect();
    Some(Arc::new(Board {
        customer,
        trader,
        side,
        title,
        purse,
        feedback,
        rows,
    }))
}

fn deal(
    f: &mut folk::Folk,
    sim: &mut SimulationEngine,
    who: [usize; 2],
    board: &Board,
    k: usize,
) -> Option<Sheet> {
    let q = board.rows.get(k)?.0;
    let id = &board.trader;
    if direct::actor(who[0]) != board.customer || direct::actor(who[1]) != *id {
        return None;
    }
    let log = f.caravans.get(id)?;
    let lang = f.society.lang;
    let feedback = match f.commerce.exchange(sim, &board.customer, id, log, q) {
        Ok(()) => {
            let verb = if q.side == Side::Buy {
                lang.pick("Bought", "Dibeli")
            } else {
                lang.pick("Sold", "Dijual")
            };
            format!(
                "{verb} 1 {} · {} {}",
                label(q.ware, lang),
                q.price,
                lang.pick("coins", "koin")
            )
        }
        Err(Refusal::PoorBuyer) => lang.pick("Not enough coins.", "Koinmu belum cukup.").into(),
        Err(Refusal::PoorTrader) => lang
            .pick(
                "The merchant needs more coins.",
                "Koin pedagang belum cukup.",
            )
            .into(),
        Err(Refusal::Changed) => lang
            .pick(
                "Stock changed. Check this offer.",
                "Stok berubah. Periksa tawaran baru.",
            )
            .into(),
        Err(Refusal::Unavailable) => lang
            .pick(
                "Trade unavailable here.",
                "Transaksi tidak bisa dilakukan di sini.",
            )
            .into(),
    };
    sheet(f, sim, who, board.side, feedback)
}

pub(super) fn click(
    s: &mut Session,
    action: Action,
    me: usize,
    f: &mut folk::Folk,
    sim: &mut SimulationEngine,
) {
    let who = [me, s.partner];
    let Some(board) = s.barter.as_ref() else {
        return;
    };
    s.barter = match action {
        Action::Deal(k) => deal(f, sim, who, board, k),
        Action::Switch => sheet(
            f,
            sim,
            who,
            if board.side == Side::Buy {
                Side::Sell
            } else {
                Side::Buy
            },
            String::new(),
        ),
        _ => None,
    };
}

pub(super) fn answer(
    s: &mut Session,
    line: &str,
    me: usize,
    f: &mut folk::Folk,
    sim: &mut SimulationEngine,
) -> Option<Spoken> {
    let old = s.barter.take();
    let who = [me, s.partner];
    let lang = f.society.lang;
    let matches = |words: &[&str]| words.iter().any(|w| line.trim().eq_ignore_ascii_case(w));
    let buying = matches(&[
        "berdagang",
        "lihat dagangan",
        "beli barang",
        "trade",
        "show goods",
        "buy goods",
    ]);
    let selling = matches(&["jual barang", "sell goods"]);
    let (next, reply) = if buying || selling {
        let side = if buying { Side::Buy } else { Side::Sell };
        let board = sheet(f, sim, who, side, String::new())?;
        let text = lang.pick(
            "Take a look. Each price is for one item.",
            "Silakan lihat daganganku. Harga yang tertera untuk satu barang.",
        );
        (board, text.to_owned())
    } else {
        let old = old?;
        let (verb, item) = line.split_once(' ')?;
        let side = if ["beli", "buy"].iter().any(|s| verb.eq_ignore_ascii_case(s)) {
            Side::Buy
        } else if ["jual", "sell"]
            .iter()
            .any(|s| verb.eq_ignore_ascii_case(s))
        {
            Side::Sell
        } else {
            return None;
        };
        if side != old.side {
            return None;
        }
        let k = old.rows.iter().position(|(q, _)| {
            [Lang::Id, Lang::En]
                .iter()
                .any(|&l| item.trim().eq_ignore_ascii_case(label(q.ware, l)))
        })?;
        let b = deal(f, sim, who, &old, k)?;
        let reply = b.feedback.clone();
        (b, reply)
    };
    s.barter = Some(next);
    Some(Spoken {
        reply,
        reading: None,
        gesture: lang.pick("points", "menunjuk").into(),
        body: Vec::new(),
    })
}

#[derive(Component)]
pub(super) enum Part {
    Board,
    Title,
    Wallet,
    Unit,
    Message,
    Switch,
    Close,
    Row(usize),
    Label(usize),
}

pub(super) fn spawn(mut commands: Commands) {
    use skin::{Ink, Tone};
    if bare() {
        return;
    }
    commands
        .spawn((
            Part::Board,
            Visibility::Hidden,
            GlobalZIndex(29),
            Tone::Board,
            BorderRadius::all(Val::Px(9.)),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(3.),
                top: Val::Percent(13.),
                flex_direction: FlexDirection::Column,
                width: Val::Px(340.),
                row_gap: Val::Px(4.),
                padding: UiRect::all(Val::Px(12.)),
                ..default()
            },
        ))
        .with_children(|panel| {
            panel.spawn((Part::Title, hire::write(15., Ink::Accent)));
            panel.spawn((Part::Wallet, hire::write(14., Ink::Main)));
            panel.spawn((Part::Unit, hire::write(13., Ink::Accent)));
            let button = || {
                (
                    Button,
                    Tone::Button,
                    Visibility::Hidden,
                    BorderRadius::all(Val::Px(4.)),
                    Node {
                        padding: UiRect::axes(Val::Px(8.), Val::Px(5.)),
                        ..default()
                    },
                )
            };
            panel
                .spawn(Node {
                    column_gap: Val::Px(8.),
                    ..default()
                })
                .with_children(|r| {
                    r.spawn((button(), Action::Switch))
                        .with_child((Part::Switch, hire::write(14., Ink::Accent)));
                    r.spawn((button(), Action::CloseTrade))
                        .with_child((Part::Close, hire::write(14., Ink::Main)));
                });
            for k in 0..Ware::ALL.len() {
                panel
                    .spawn((button(), Action::Deal(k), Part::Row(k)))
                    .with_child((Part::Label(k), hire::write(14., Ink::Main)));
            }
            panel.spawn((Part::Message, hire::write(13., Ink::Accent)));
        });
}

// All strings and entities are reused between interactions.
#[allow(clippy::type_complexity)] // Bevy system parameters
pub(super) fn show(
    talk: Res<Talk>,
    f: Res<folk::Folk>,
    blade: Res<blade::Blade>,
    mut prev: Local<Option<Sheet>>,
    mut parts: Query<(
        &Part,
        Option<&mut Node>,
        Option<&mut Text>,
        Option<&mut Visibility>,
    )>,
) {
    let board = talk
        .session
        .as_ref()
        .filter(|s| {
            !s.leaving
                && !s.ended
                && !s.reaching
                && s.work.is_empty()
                && blade.menu.is_none()
                && talk.film < 0.5
        })
        .and_then(|s| s.barter.as_ref());
    if match (&*prev, board) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    } {
        return;
    }
    *prev = board.cloned();
    let lang = f.society.lang;
    for (part, node, text, seen) in &mut parts {
        if matches!(part, Part::Board) {
            if let Some(mut seen) = seen {
                seen.set_if_neq(if board.is_some() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
            continue;
        }
        let Some(b) = board else { continue };
        let value = match part {
            Part::Board => continue,
            Part::Title => b.title.as_str(),
            Part::Wallet => &b.purse,
            Part::Unit => lang.pick(
                "One per click   ·   Unit prices in coins",
                "1 unit per klik   ·   Harga dalam koin",
            ),
            Part::Message if b.feedback.is_empty() && b.rows.is_empty() => {
                lang.pick("No goods to offer.", "Belum ada barang yang bisa dijual.")
            }
            Part::Message => &b.feedback,
            Part::Switch if b.side == Side::Buy => lang.pick("Sell goods", "Jual barang"),
            Part::Switch => lang.pick("Buy goods", "Beli barang"),
            Part::Close => lang.pick("Close", "Tutup"),
            Part::Row(k) => {
                if let Some(mut n) = node {
                    n.display = if *k < b.rows.len() {
                        Display::Flex
                    } else {
                        Display::None
                    };
                }
                continue;
            }
            Part::Label(k) => b.rows.get(*k).map_or("", |(_, s)| s.as_str()),
        };
        if let Some(mut t) = text
            && t.0 != value
        {
            t.0.clear();
            t.0.push_str(value);
        }
    }
}
