//! Asking to be healed while talking to somebody. Whoever does it for a
//! trade does it at once and is paid; anybody else knows where to find them.
//! The rules are in [`chronicles_mind::mend`].
use super::*;
use chronicles_core::ResourceAction;
use chronicles_mind::mend::{Care, Plea, plea};

/// Whereabouts somebody is, as it is said by whoever stands with the player.
fn whereabouts(engine: &SimulationEngine, from: usize, to: usize, lang: Lang) -> Option<String> {
    let at = |i: usize| {
        let p = engine.world().spatial_state(&direct::actor(i))?.position();
        Some(Vec2::new(p.x as f32, p.z as f32) * 0.1)
    };
    let way = at(to)? - at(from)?;
    // Two steps to a metre and a half, and nobody counts them one by one.
    let steps = ((way.length() / 0.75 / 10.).round() * 10.) as i32;
    if steps < 20 {
        let near = lang.pick("right around here", "di dekat sini saja");
        return Some(near.to_owned());
    }
    let id = cave::guide::bearing(way);
    Some(match lang {
        Lang::Id => format!("kira-kira {steps} langkah ke {id}"),
        Lang::En => {
            let en = match id {
                "utara" => "north",
                "timur laut" => "northeast",
                "timur" => "east",
                "tenggara" => "southeast",
                "selatan" => "south",
                "barat daya" => "southwest",
                "barat" => "west",
                _ => "northwest",
            };
            format!("about {steps} paces {en}")
        }
    })
}

/// Who heals here, if they can still do it.
fn healer(folk: &folk::Folk, engine: &SimulationEngine) -> Option<usize> {
    let alive = |i: &usize| {
        let life = engine.world().character_life(&direct::actor(*i));
        life.is_ok_and(|l| l.is_alive())
    };
    let all: Vec<_> = (0..roster::len()).filter(alive).collect();
    let minds: Vec<_> = all.iter().map(|&i| folk.mind(i).clone()).collect();
    let id = folk.society.healer(&minds)?;
    minds.iter().position(|m| *m == id).map(|k| all[k])
}

/// What the player would pay `npc` for it now, if they heal and there is
/// anything to heal.
pub(super) fn fee(
    folk: &folk::Folk,
    engine: &SimulationEngine,
    [me, npc]: [usize; 2],
) -> Option<u64> {
    let fee = folk.society.fee(folk.mind(me))?;
    (healer(folk, engine) == Some(npc)).then_some(fee)
}

pub(super) fn answer(
    folk: &mut folk::Folk,
    session: &mut SimulationSession,
    [me, npc]: [usize; 2],
    line: &str,
) -> Option<Spoken> {
    let wants = plea(line)?;
    let engine = &mut session.0;
    let lang = folk.society.lang;
    let able = healer(folk, engine).filter(|&i| i != me);
    let care = match able {
        None => Care::Nobody,
        Some(i) if i != npc => {
            let place = whereabouts(engine, me, i, lang)?;
            Care::Elsewhere(roster::name(i).to_owned(), place)
        }
        // "Where is the healer?", to the healer.
        Some(_) => {
            let who = folk.mind(me).clone();
            match folk.society.fee(&who) {
                None if wants == Plea::Where => return None,
                None => Care::Well,
                Some(amount) => {
                    let pays = ResourceAction::Pay {
                        from: direct::actor(me),
                        to: direct::actor(npc),
                        amount,
                    };
                    if needs::tries(engine, pays) {
                        folk.society.treat(&who);
                        folk.mirror(engine, me);
                        Care::Done(amount)
                    } else {
                        Care::Short(amount)
                    }
                }
            }
        }
    };
    let (reply, gesture) = care.line(lang);
    Some(Spoken {
        reading: None,
        reply,
        gesture,
        body: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronicles_mind::body::{Cause, Site};
    use chronicles_mind::society::Witnesses;

    #[test]
    fn a_healer_is_paid_and_others_show_the_way() {
        let (_, mut engine, .., mut folk) = roster::build_procedural_world(11, 12);
        let one = healer(&folk, &engine).expect("a town has a healer");
        let other = (1..roster::len()).find(|&i| i != one).unwrap();
        let me = folk.mind(0).clone();
        let coins = |s: &SimulationSession| {
            s.0.world().resources.balance(&direct::actor(0)).unwrap_or(0)
        };
        folk.society
            .hurt(&me, Site::Chest, 0.7, Cause::Blade, None, Witnesses::Nobody);
        let amount = 50;
        needs::tries(&mut engine, ResourceAction::Earn { character: direct::actor(0), amount });
        let mut s = SimulationSession(engine);
        let had = coins(&s);
        let line = "Tolong obati lukaku";
        let said = answer(&mut folk, &mut s, [0, other], line).unwrap();
        assert!(said.reply.contains(&roster::name(one).to_string()), "{}", said.reply);
        assert_eq!(coins(&s), had);
        let weak = folk.society.get(&me).unwrap().body.vigour;
        let fee = fee(&folk, &s.0, [0, one]).unwrap();
        answer(&mut folk, &mut s, [0, one], line).unwrap();
        assert_eq!(coins(&s), had - fee);
        assert!(folk.society.get(&me).unwrap().body.vigour > weak);
        assert_eq!(answer(&mut folk, &mut s, [0, one], "Apa kabarmu?"), None);
    }
}
