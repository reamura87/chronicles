//! Talk with simulated people from a terminal. A development harness for
//! the NPC mind, not game UI.
//!
//! ```text
//! cargo run -p chronicles_voice --bin talk -- --era medieval --lang id
//! ```
//!
//! Options: `--era`, `--culture`, `--lang en|id`, `--rank`, `--name`, `--seed`,
//! `--people`, `--offline` (no language model), `--debug` (show the mind's reading).
//!
//! The voice runs on a local model server. With none running, it starts the
//! llama.cpp server that `tools/llm/setup.ps1` installs in the project; see
//! `chronicles_voice` for the `CHRONICLES_LLM_*` settings.
//! Type `/help` while talking for commands.
use chronicles_ids::CharacterId;
use chronicles_mind::culture::{CultureKey, culture};
use chronicles_mind::deed::DEEDS;
use chronicles_mind::dialogue::{Conversation, Spoken};
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_mind::nature::{Conditions, Hazard};
use chronicles_mind::person::Person;
use chronicles_mind::soul::{Rank, Sex};
use chronicles_mind::work::job;
use chronicles_mind::{Event, Society, Witnesses};
use chronicles_voice::Voice;
use std::io::{BufRead, Write};

struct Options {
    era: Era,
    culture: CultureKey,
    lang: Lang,
    rank: Rank,
    name: String,
    seed: u64,
    people: usize,
    offline: bool,
    debug: bool,
}

fn key<T: std::fmt::Debug>(x: &T) -> String {
    format!("{x:?}").to_lowercase()
}

fn find<T: std::fmt::Debug + Copy>(all: &[T], text: &str) -> Option<T> {
    let text = text.to_lowercase().replace(['-', '_', ' '], "");
    all.iter()
        .copied()
        .find(|x| key(x) == text)
        .or_else(|| all.iter().copied().find(|x| key(x).starts_with(&text)))
}

const CULTURES: [CultureKey; 6] = [
    CultureKey::BlueWave,
    CultureKey::JungleRoots,
    CultureKey::FirePeak,
    CultureKey::RiverCurrent,
    CultureKey::WindPlains,
    CultureKey::NorthernMist,
];
const RANKS: [Rank; 7] = [
    Rank::Unfree,
    Rank::Commoner,
    Rank::Skilled,
    Rank::Notable,
    Rank::Elite,
    Rank::Noble,
    Rank::Sovereign,
];

fn options() -> Result<Options, String> {
    let mut o = Options {
        era: Era::Medieval,
        culture: CultureKey::RiverCurrent,
        lang: Lang::Id,
        rank: Rank::Commoner,
        name: "Wira".into(),
        seed: 42,
        people: 120,
        offline: false,
        debug: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--era" => o.era = find(&Era::ALL, &value()?).ok_or("unknown era; try paleolithic, neolithic, bronze, iron, axial, classical, medieval, renaissance, industrial, modern")?,
            "--culture" => o.culture = find(&CULTURES, &value()?).ok_or("unknown culture; try bluewave, jungleroots, firepeak, rivercurrent, windplains, northernmist")?,
            "--rank" => o.rank = find(&RANKS, &value()?).ok_or("unknown rank; try unfree, commoner, skilled, notable, elite, noble, sovereign")?,
            "--lang" => o.lang = if value()?.starts_with('e') { Lang::En } else { Lang::Id },
            "--name" => o.name = value()?,
            "--seed" => o.seed = value()?.parse().map_err(|_| "seed must be a number")?,
            "--people" => o.people = value()?.parse::<usize>().map_err(|_| "people must be a number")?.clamp(20, 2000),
            "--offline" => o.offline = true,
            "--debug" => o.debug = true,
            "--help" | "-h" => return Err(HELP.into()),
            other => return Err(format!("unknown option {other}\n{HELP}")),
        }
    }
    Ok(o)
}

const HELP: &str = "talk [--era medieval] [--culture rivercurrent] [--lang id|en] [--rank commoner] [--name Wira] [--seed 42] [--people 120] [--offline] [--debug]";

fn describe(s: &Society, p: &Person, lang: Lang) -> String {
    let work = p
        .job
        .as_deref()
        .and_then(job)
        .map_or_else(String::new, |j| format!(", {}", j.name.get(lang)));
    let office = s
        .realm
        .office_of(&p.id)
        .map_or_else(String::new, |o| format!(", {}", o.title(s.era).get(lang)));
    format!(
        "{} ({} {}, {}{work}{office})",
        p.name,
        p.age(s.date),
        lang.pick("years", "tahun"),
        p.rank.title(s.era).get(lang)
    )
}

fn main() {
    let o = match options() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let lang = o.lang;
    let t = |en: &'static str, id: &'static str| lang.pick(en, id);
    let mut s = Society::generate(o.seed, o.era, o.culture, o.people, lang);
    let sex = Sex::Male;
    let player = s.add_player(&o.name, sex, 27, o.rank, None);
    // A sovereign player takes the throne.
    if o.rank == Rank::Sovereign {
        if let Some(office) = s
            .realm
            .offices
            .iter_mut()
            .find(|x| x.kind == chronicles_mind::politics::OfficeKind::Ruler)
        {
            office.holder = Some(player.clone());
        }
    }
    for _ in 0..30 {
        s.tick_day();
    }
    let c = culture(o.culture);
    println!(
        "== {} · {} · {} {} ==",
        s.era.name().get(lang),
        c.name.get(lang),
        t("year", "tahun"),
        s.date.year
    );
    println!(
        "{}",
        t(
            "Type to speak. /help for commands.",
            "Ketik untuk berbicara. /help untuk perintah."
        )
    );

    let mut voice = if o.offline {
        None
    } else {
        match Voice::from_env() {
            Ok(v) => {
                println!(
                    "{}: {}",
                    t("Local AI voice on", "Suara AI lokal aktif"),
                    v.endpoint
                );
                if let Some(install) = &v.launched {
                    println!(
                        "{} {}",
                        t("Started llama-server from", "Menyalakan llama-server dari"),
                        install.home.display()
                    );
                }
                println!(
                    "{}",
                    t(
                        "(The first reply waits while the model loads.)",
                        "(Balasan pertama menunggu model dimuat.)"
                    )
                );
                Some(v)
            }
            Err(e) => {
                println!(
                    "{}: {e}",
                    t(
                        "Local AI voice off, using the mind's own replies",
                        "Suara AI lokal mati, memakai balasan bawaan"
                    )
                );
                println!(
                    "{} powershell -ExecutionPolicy Bypass -File tools\\llm\\setup.ps1",
                    t(
                        "To turn it on, install the local model once:",
                        "Untuk menyalakannya, pasang model lokal sekali saja:"
                    )
                );
                None
            }
        }
    };

    let mut partner = s
        .living()
        .filter(|p| !p.is_player && p.age(s.date) >= 18 && p.rank <= Rank::Skilled)
        .map(|p| p.id.clone())
        .next()
        .expect("someone to talk to");
    let mut conv: Option<Conversation> = None;
    let mut done_today: Vec<(CharacterId, i64)> = Vec::new();
    let stdin = std::io::stdin();
    meet(&s, &partner, lang);
    loop {
        print!("> ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(cmd) = line.strip_prefix('/') {
            let mut parts = cmd.splitn(2, ' ');
            let name = parts.next().unwrap_or("");
            let arg = parts.next().unwrap_or("").trim();
            match name {
                "quit" | "q" | "exit" => break,
                "help" | "h" => println!(
                    "{}",
                    t(
                        "/who  people nearby · /talk <name>  talk to someone · /day [n]  let days pass · /deed <deed> [name]  do something · /deeds  list deeds · /me  how they see you · /weather <clear|rain|storm|cyclone|flood|drought>  change the weather · /quit",
                        "/who  orang sekitar · /talk <nama>  bicara dengan seseorang · /day [n]  lewati hari · /deed <perbuatan> [nama]  lakukan sesuatu · /deeds  daftar perbuatan · /me  pandangan mereka tentangmu · /cuaca <cerah|hujan|badai|siklon|banjir|kemarau>  ubah cuaca · /quit"
                    )
                ),
                "who" => {
                    let place = s.get(&partner).map(|p| p.place);
                    for p in s
                        .living()
                        .filter(|p| !p.is_player && Some(p.place) == place)
                        .take(14)
                    {
                        println!("  {} — {}", describe(&s, p, lang), p.doing.name().get(lang));
                    }
                }
                "talk" => match s.living().find(|p| {
                    !p.is_player && p.name.to_lowercase().starts_with(&arg.to_lowercase())
                }) {
                    Some(p) if !arg.is_empty() => {
                        partner = p.id.clone();
                        conv = None;
                        meet(&s, &partner, lang);
                    }
                    _ => println!(
                        "{}",
                        t("No one by that name.", "Tidak ada orang bernama itu.")
                    ),
                },
                "day" => {
                    let n = arg.parse::<u32>().unwrap_or(1).clamp(1, 365);
                    conv = None;
                    for _ in 0..n {
                        let report = s.tick_day();
                        for e in report.events {
                            if let Some(text) = notable(&s, &e, &player, &partner, lang) {
                                println!("  [{} {}] {text}", t("day", "hari"), s.day);
                            }
                        }
                    }
                    println!(
                        "{} {}-{:02}-{:02}",
                        t("Now", "Sekarang"),
                        s.date.year,
                        s.date.month,
                        s.date.day
                    );
                }
                "cuaca" | "weather" => {
                    let now = match arg.to_lowercase().as_str() {
                        "cerah" | "clear" => Conditions::clear(),
                        "hujan" | "rain" => Conditions::rain(0.5),
                        "badai" | "storm" => Conditions::storm(22.0),
                        "siklon" | "topan" | "cyclone" => Conditions::cyclone(38.0),
                        "banjir" | "flood" => Conditions::flood(0.9),
                        "kemarau" | "kekeringan" | "drought" => Conditions::drought(0.7),
                        _ => {
                            println!(
                                "{}",
                                t(
                                    "/weather clear|rain|storm|cyclone|flood|drought",
                                    "/cuaca cerah|hujan|badai|siklon|banjir|kemarau"
                                )
                            );
                            continue;
                        }
                    };
                    for e in s.weather(now) {
                        if let Some(text) = notable(&s, &e, &player, &partner, lang) {
                            println!("  [{}] {text}", t("weather", "cuaca"));
                        }
                    }
                    let what = chronicles_mind::nature::describe(&s.nature, &s.rules.nature, lang);
                    println!("  ({})", what.get(lang));
                    conv = None;
                    meet(&s, &partner, lang);
                }
                "deeds" => {
                    let names: Vec<String> = DEEDS.iter().map(|d| key(&d.deed)).collect();
                    println!("{}", names.join(", "));
                }
                "deed" => {
                    let mut words = arg.splitn(2, ' ');
                    let what = words.next().unwrap_or("");
                    let target_name = words.next().unwrap_or("").trim();
                    let Some(spec) = DEEDS.iter().find(|d| key(&d.deed) == what.to_lowercase())
                    else {
                        println!(
                            "{}",
                            t(
                                "Unknown deed. /deeds lists them.",
                                "Perbuatan tidak dikenal. /deeds untuk daftarnya."
                            )
                        );
                        continue;
                    };
                    let target = if target_name.is_empty() {
                        Some(partner.clone())
                    } else {
                        s.living()
                            .find(|p| {
                                p.name
                                    .to_lowercase()
                                    .starts_with(&target_name.to_lowercase())
                            })
                            .map(|p| p.id.clone())
                    };
                    if let Some(place) = s.get(&partner).map(|p| p.place) {
                        s.set_place(&player, place);
                    }
                    s.deed(&player, spec.deed, target.as_ref(), Witnesses::Nearby, "");
                    let who = target.as_ref().map(|t| s.name_of(t)).unwrap_or_default();
                    println!("  ({} {} {who})", t("You", "Kamu"), spec.verb.get(lang));
                    conv = None;
                }
                "me" => {
                    if let Some(b) = s.get(&partner).and_then(|p| p.bonds.get(&player)) {
                        println!(
                            "  affection {:+.2} · respect {:+.2} · trust {:.2} · fear {:.2} · resentment {:.2} · familiarity {:.2} · {:?}",
                            b.affection,
                            b.respect,
                            b.trust(),
                            b.fear,
                            b.resentment,
                            b.familiarity,
                            b.romance
                        );
                    }
                    if let Some(p) = s.get(&partner) {
                        for g in p.grievances.iter().filter(|g| g.against == player) {
                            println!(
                                "  grievance {:?}: {:?}, intensity {:.2}, certainty {:.2}, {:?}",
                                g.deed, g.stage, g.intensity, g.certainty, g.response
                            );
                        }
                        for th in p.thoughts.iter().rev().take(3) {
                            println!("  {} \"{}\"", t("thinks", "berpikir"), th.text(lang));
                        }
                    }
                }
                _ => println!(
                    "{}",
                    t("Unknown command. /help", "Perintah tidak dikenal. /help")
                ),
            }
            continue;
        }

        if done_today
            .iter()
            .any(|(id, day)| *id == partner && *day == s.day)
        {
            println!(
                "  {}",
                t(
                    "(They do not want to talk any more today. Try /day or /talk someone else.)",
                    "(Dia tidak mau bicara lagi hari ini. Coba /day atau /talk dengan orang lain.)"
                )
            );
            continue;
        }
        if conv.is_none() {
            if let Some(place) = s.get(&partner).map(|p| p.place) {
                s.set_place(&player, place);
            }
            match Conversation::begin(&mut s, &partner, 0.2) {
                Ok(c) => conv = Some(c),
                Err(e) => {
                    println!("  ({e})");
                    continue;
                }
            }
        }
        let Some(c) = conv.as_mut() else { continue };
        let prepared = c.prepare(&s, line);
        let mut spoken: Option<Spoken> = None;
        if let Some(v) = voice.as_mut() {
            print!("  …");
            let _ = std::io::stdout().flush();
            let result = v.speak(Conversation::system(), &c.dossier, &prepared.moment);
            print!("\r   \r");
            match result {
                Ok(sp) => spoken = Some(sp),
                // Passing troubles: this line gets the mind's reply, the next tries again.
                Err(e) if e.is_transient() => println!("  [{e}]"),
                Err(e) => {
                    println!("  [{e}]");
                    println!(
                        "  {}",
                        t(
                            "AI voice off for this session; the mind's own replies from now on.",
                            "Suara AI dimatikan untuk sesi ini; kini memakai balasan bawaan."
                        )
                    );
                    voice = None;
                }
            }
        }
        let out = c.commit(&mut s, prepared, spoken);
        let name = s.name_of(&partner);
        if out.gesture.is_empty() {
            println!("{name}: {}", out.reply);
        } else {
            println!("{name}: ({}) {}", out.gesture, out.reply);
        }
        if o.debug {
            let j = &out.judgement;
            let acts: Vec<&str> = j.acts.iter().map(|a| a.key()).collect();
            println!(
                "    [{:?} · acts {} · register {:+.2} expected {:.2} · face {:.2} · Δaff {:+.3} Δresp {:+.3} · patience {:.1}{}]",
                out.stance,
                acts.join(","),
                j.register,
                j.expected,
                j.face_threat,
                out.changes.affection,
                out.changes.respect,
                c.patience,
                if j.notes.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", j.notes.join("; "))
                }
            );
            // How the reply is said: its faces and pauses, the voice's own
            // marked with a star.
            println!("    [{}]", out.performance.script());
        }
        if out.ended {
            done_today.push((partner.clone(), s.day));
            conv = None;
            println!(
                "  {}",
                t("(The conversation is over.)", "(Percakapan selesai.)")
            );
        }
    }
}

fn meet(s: &Society, partner: &CharacterId, lang: Lang) {
    if let Some(p) = s.get(partner) {
        println!(
            "-- {} {} {} {} {} --",
            describe(s, p, lang),
            lang.pick("is", "sedang"),
            p.doing.name().get(lang).to_lowercase(),
            lang.pick("at the", "di"),
            p.place.name(s.era).get(lang).to_lowercase()
        );
    }
}

fn notable(
    s: &Society,
    e: &Event,
    player: &CharacterId,
    partner: &CharacterId,
    lang: Lang,
) -> Option<String> {
    let me = |id: &CharacterId| id == player || id == partner;
    let n = |id: &CharacterId| s.name_of(id);
    Some(match e {
        Event::Intent { intent, .. } if me(&intent.against) || me(&intent.who) => format!(
            "{} → {}: {}",
            n(&intent.who),
            n(&intent.against),
            intent.response.describe(lang)
        ),
        Event::Petition { who, against, .. } if me(who) || me(against) => format!(
            "{} {} {}",
            n(who),
            lang.pick("brings a complaint against", "mengadukan"),
            n(against)
        ),
        Event::Verdict {
            accused, guilty, ..
        } if me(accused) => format!(
            "{}: {}",
            n(accused),
            if *guilty {
                lang.pick("found guilty", "dinyatakan bersalah")
            } else {
                lang.pick("acquitted", "dibebaskan")
            }
        ),
        Event::Married { a, b } => format!("{} & {} {}", n(a), n(b), lang.pick("marry", "menikah")),
        Event::Born { child, mother, .. } => format!(
            "{} {} {}",
            n(mother),
            lang.pick("gives birth to", "melahirkan"),
            n(child)
        ),
        Event::Died { who, .. } => format!("{} {}", n(who), lang.pick("dies", "meninggal")),
        Event::SchemeFormed { leader, target, .. } if me(target) || me(leader) => format!(
            "{} {} {}",
            n(leader),
            lang.pick("plots against", "berkomplot melawan"),
            n(target)
        ),
        Event::OfficeChanged { office, holder } => format!(
            "{}: {}",
            office.title(s.era).get(lang),
            holder.as_ref().map(n).unwrap_or_default()
        ),
        Event::Resolved {
            who,
            against,
            response,
        } if me(against) => format!("{} → {}: {}", n(who), n(against), response.describe(lang)),
        Event::Disaster {
            hazard,
            severity,
            began,
        } => {
            let what = hazard_name(*hazard, lang);
            if *began {
                format!(
                    "{} {what} ({:.0}%)",
                    lang.pick("Disaster:", "Bencana:"),
                    severity * 100.0
                )
            } else {
                format!("{what} {}", lang.pick("is over", "telah berlalu"))
            }
        }
        _ => return None,
    })
}

fn hazard_name(h: Hazard, lang: Lang) -> &'static str {
    match h {
        Hazard::Storm => lang.pick("storm", "badai"),
        Hazard::Flood => lang.pick("flood", "banjir"),
        Hazard::Drought => lang.pick("drought", "kemarau"),
        Hazard::Lightning => lang.pick("lightning", "petir"),
        Hazard::Cold => lang.pick("cold", "dingin"),
    }
}
