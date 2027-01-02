use bevy::render::view::RenderLayers;
mod gathering;
mod cave;
mod first_night;
mod inventory;
mod gear;
mod timber;
mod item_art;
mod skin;
mod hud;
mod hydro;
mod highlands;
mod water_view;

#[derive(Resource)]
struct WaterSurvey;
mod terrain;
mod realm;
mod country;
mod geology;
mod relief;
mod breeze;
mod portrait;
mod cloth;
mod daylight;
mod weather;
mod climate;
mod planet;
mod silhouette;
mod skiff;
mod ecology;
mod fauna;
mod soundscape;
mod biome;
mod landscape;
mod ground_art;
mod hamlet;
mod build;
mod creation;
mod anew;
mod roster;
mod life;
mod settings;
mod vegetation;
mod foliage;
mod overlay;
mod studio;
mod surface;
mod profile;
mod gameplay_bench;
mod mesh_updates;
mod figure;
mod viewpoint;
mod cinema;
mod travel;
mod direct;
mod identity;
mod save;
mod market;
mod needs;
mod sprint;
mod cold;
mod ride;
mod folk;
mod followers;
mod talk;
mod vision;

use vision::{PreviewVision, scene_units};
use chronicles_sim::perception::GroundPoint;
use bevy::prelude::*;
use chronicles_core::{Character, WalkingRoute};
use chronicles_ids::CharacterId;
use chronicles_sim::{SimulationCommand, SimulationEngine};
use chronicles_time::GameDate;

const TICK_SECONDS: f32 = 0.5;
const DAY: u32 = 7200;

struct ResidentPreview {
    id: &'static str,
    name: &'static str,
    birth_year: i64,
    position: GroundPoint,
    waypoints: &'static [GroundPoint],
}

const RESIDENTS: [ResidentPreview; 3] = [
    ResidentPreview {
        id: "chr_preview_001",
        name: "Arthur",
        birth_year: 1998,
        position: GroundPoint { x: 0, z: 0 },
        waypoints: &[GroundPoint { x: -35, z: 0 }, GroundPoint { x: 5, z: 0 }],
    },
    ResidentPreview {
        id: "chr_preview_002",
        name: "Selena",
        birth_year: 2001,
        position: GroundPoint { x: 20, z: 8 },
        waypoints: &[GroundPoint { x: 40, z: 8 }, GroundPoint { x: 15, z: 8 }],
    },
    ResidentPreview {
        id: "chr_preview_003",
        name: "Luna",
        birth_year: 1996,
        position: GroundPoint { x: -20, z: 8 },
        waypoints: &[
            GroundPoint { x: -20, z: 16 },
            GroundPoint { x: 5, z: 16 },
            GroundPoint { x: -40, z: 16 },
        ],
    },
];

#[derive(Resource)]
struct SimulationSession(SimulationEngine);

#[derive(Resource, Default)]
struct TickAccumulator(f32);

#[derive(Resource, Default)]
struct SimulationSpeed(u8);

#[derive(Resource, Default)]
struct ResidentSelection(usize);

#[derive(Resource)]
struct CameraRig {
    target: Vec3,
    distance: f32,
}

#[derive(Component)]
struct SimulationHud;

#[derive(Component)]
struct ResidentVisual(CharacterId);

fn preview_engine(market_day: bool) -> SimulationEngine {
    preview_engine_at_hour(market_day, 0)
}

fn preview_engine_at_hour(market_day: bool, start_hour: u32) -> SimulationEngine {
    let start_date = GameDate::new(2026, 1, 1).expect("valid start date");
    let period = if market_day { needs::MARKET_DAY_TICKS } else { 4 };
    let mut simulation = SimulationEngine::new(start_date, terrain::land().0, period);
    // Advance clock before spawning residents so walking routes stay valid and needs do not drain.
    if start_hour > 0 {
        let advance_ticks = (u64::from(period) * u64::from(start_hour % 24)) / 24;
        for _ in 0..advance_ticks {
            let _ = simulation.advance();
        }
    }

    for resident in RESIDENTS {
        simulation
            .execute(SimulationCommand::AddCharacter(Character {
                id: CharacterId::from(resident.id),
                name: resident.name.to_owned(),
                birth_date: GameDate::new(resident.birth_year, 1, 1)
                    .expect("valid birth date"),
                home_village: None,
            }))
            .expect("preview resident should be valid");
        simulation.execute(SimulationCommand::PlaceCharacter {
            character: CharacterId::from(resident.id),
            position: resident.position,
        }).expect("resident has a unique starting point");
        simulation.execute(SimulationCommand::SetWalkingRoute {
            character: CharacterId::from(resident.id),
            route: Some(WalkingRoute {
                waypoints: resident.waypoints.to_vec(),
                units_per_tick: 3,
                repeat: true,
            }),
        }).expect("preview path uses valid axis-aligned legs");
    }

    needs::start(&mut simulation, market_day);
    simulation
}

fn place_debug_002_pair(simulation: &mut SimulationEngine, control: &direct::Control) {
    // Stand Luna (2) and Selena (1) face-to-face right in front of Arthur (0, 0),
    // spaced 1.6m apart with clear space behind them for the group arc & camera.
    for (idx, pos) in [
        (1, GroundPoint { x: -8, z: -14 }),
        (2, GroundPoint { x: 8, z: -14 }),
    ] {
        if control.area.open(pos) {
            let _ = simulation.relocate_debug(&direct::actor(idx), pos, &control.area);
        }
        let _ = simulation.execute(SimulationCommand::SetWalkingRoute {
            character: direct::actor(idx),
            route: None,
        });
    }
    settle_debug_village(simulation);
}

/// The regular village starts with an urgent trip to the well. Dialogue
/// rehearsals start after everyone has had a chance to eat, drink and rest.
fn settle_debug_village(simulation: &mut SimulationEngine) {
    use chronicles_core::BiologicalNeedKind::{Food, Sleep, Water};
    for idx in 0..3 {
        let character = direct::actor(idx);
        for kind in [Food, Water, Sleep] {
            let _ = simulation.execute(SimulationCommand::SetBiologicalNeedLevel {
                character: character.clone(),
                kind,
                level: 95,
            });
        }
    }
}

fn main() {
    if let Some(path)=std::env::args().skip_while(|a|a!="--export-atlas").nth(1) {
        planet::atlas::export(path);
        return;
    }
    if std::env::args().any(|a|a=="--profile-portrait") {
        figure::portrait_cost();
        return;
    }
    if std::env::args().any(|a|a=="--profile-watershed") {
        hydro::world::profile();
        return;
    }
    if std::env::args().any(|a|a=="--profile-build") {
        build::profile();
        return;
    }
    if std::env::args().any(|a|a=="--profile-crowd") {
        let t0 = std::time::Instant::now();
        let (r, mut eng, ctrl, v, mut f) =
            roster::build_procedural_world(0x1234_5678, roster::DEFAULT_PROCEDURAL_NPCS);
        let gen_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let (mut adv_ns, mut folk_ns, mut life_ns, mut needs_ns) = (0_u128, 0_u128, 0_u128, 0_u128);
        let t1 = std::time::Instant::now();
        for _ in 0..100 {
            let ta = std::time::Instant::now();
            let _ = needs::advance(&mut eng, Some(&ctrl.area));
            adv_ns += ta.elapsed().as_nanos();
            let tf = std::time::Instant::now();
            f.tick_with_village(&mut eng, &ctrl, 0, Some(&v));
            folk_ns += tf.elapsed().as_nanos();
            let tl = std::time::Instant::now();
            planet::atlas::journal::caravan::advance(&mut eng, &r, &mut f, &ctrl, 0);
            life::tick_lives(&mut eng, &r, &f, &ctrl, Some(&v), 0);
            life_ns += tl.elapsed().as_nanos();
            let tn = std::time::Instant::now();
            let kept = f.kept();
            needs::plan(&mut eng, 0, true, &kept);
            eng.drain_events();
            needs_ns += tn.elapsed().as_nanos();
        }
        let tick_us = t1.elapsed().as_micros() as f64 / 100.0;
        println!(
            "=== Chronicles Crowd Profile ===\n{} NPCs | {} houses | gen {:.2} ms | avg tick {:.1} us (adv {:.1}, folk {:.1}, life {:.1}, needs {:.1})",
            r.entries.len(),
            v.ledger.len(),
            gen_ms,
            tick_us,
            adv_ns as f64 / 100_000.0,
            folk_ns as f64 / 100_000.0,
            life_ns as f64 / 100_000.0,
            needs_ns as f64 / 100_000.0,
        );
        return;
    }
    if std::env::args().any(|a|a=="--voice-lab") {
        // A page to compare the voices on, in the folder named after the flag.
        let dir=std::env::args().skip_while(|a|a!="--voice-lab").nth(1).unwrap_or_else(||"target/voice-page".into());
        if let Err(e)=talk::voice::lab::write(std::path::Path::new(&dir)) {eprintln!("Laboratorium suara gagal: {e}");}
        return;
    }
    if let Some(list)=std::env::args().skip_while(|a|a!="--voice-say").nth(1) {
        // Lines spoken into sound files by the voices in tools/voice.
        if let Err(e)=talk::voice::lab::say(std::path::Path::new(&list)) {eprintln!("Suara gagal: {e}");}
        return;
    }
    if std::env::args().any(|a|a=="--climate-report") {
        climate::report();
        return;
    }
    if let Some(mode) = std::env::args().find(|a| matches!(a.as_str(), "--fauna-preview" | "--capture-fauna")) {
        fauna::gallery::run(mode == "--capture-fauna");
        return;
    }
    if std::env::args().any(|a|a=="--flora-preview") {
        App::new().add_plugins(DefaultPlugins)
            .insert_resource(ClearColor(Color::srgb(0.71,0.84,0.86)))
            .insert_resource(AmbientLight{brightness:560.,..default()})
            .add_systems(Startup,vegetation::gallery).run();
        return;
    }
    if std::env::args().any(|arg|arg=="--profile-region") {
        vegetation::profile();
        return;
    }
    let patrol = std::env::args().any(|arg| arg == "--patrol");
    let legacy = std::env::args().any(|arg| arg == "--market-preview");
    let debug_001 = terrain::is_debug_001();
    // Every procedural world has a town; only the first night is alone.
    let shown = build::town::wanted();
    let fresh = anew::wanted();
    let city = !patrol && !legacy && !debug_001 && !terrain::solo();
    if city {
        let (rank, belt) = realm::asked();
        // Few enough to get to know them all.
        let rank = rank.or((talk::unwed() || talk::guarded()).then_some(chronicles_mind::standing::Standing::Village));
        let given = std::env::args().any(|a| a.starts_with("--seed"));
        terrain::set_seed(if given {
            realm::begin(terrain::land().0, rank, belt)
        } else {
            build::town::new_seed(rank, belt)
        });
    }
    let (resident_count, start_era) = {
        let mut args = std::env::args().skip(1);
        let mut count = roster::DEFAULT_PROCEDURAL_NPCS;
        let mut era = if talk::unwed() || talk::guarded() || fresh.is_some() {
            chronicles_mind::era::Era::Medieval
        } else {
            chronicles_mind::era::Era::Paleolithic
        };
        while let Some(arg) = args.next() {
            if arg == "--residents"
                && let Some(raw) = args.next()
                && let Ok(n) = raw.parse::<usize>()
            {
                count = n.clamp(4, 24);
            } else if arg == "--era"
                && let Some(raw) = args.next()
                && let Some(parsed) = creation::parse_era_arg(&raw)
            {
                era = parsed;
            }
        }
        (count, era)
    };
    let open_creation = !patrol
        && !legacy
        && !debug_001 && !terrain::solo() && !shown && fresh.is_none()
        && !talk::films()
        && !std::env::args().any(|a| {
            a == "--skip-creation" || a.starts_with("--capture") || a.starts_with("--profile")
        });
    let mut simulation = preview_engine_at_hour(
        !patrol,
        if terrain::is_debug_002() {
            12
        } else if terrain::is_debug_003() {
            8
        } else {
            0
        },
    );
    let mut app = App::new();
    let benchmark=(terrain::solo() || city) && std::env::args().any(|a|a=="--profile-gameplay")
        && !std::env::args().any(|a|a.starts_with("--capture"));
    let wardrobe = studio::Wardrobe::found();
    if !patrol && !legacy && !debug_001 {
        // Whoever was designed last goes into the woods or the town.
        let last = wardrobe.last().filter(|_| fresh.is_some()).cloned();
        let (active_roster, proc_sim, mut proc_ctrl, mut proc_village, mut proc_folk) =
            roster::build_procedural_world_with_options(roster::WorldOptions {
                seed: terrain::land().0,
                era: start_era,
                culture: None,
                resident_count: if terrain::solo() { 1 } else { resident_count },
                player_name: last.as_ref().map(|d| d.name.clone()),
                player_male: last.as_ref().map(|d| d.male),
                city,
            });
        println!(
            "Procedural World | Seed {} | {:?} | {:?} | {} warga | {} rumah | F4: Dunia Baru | Gunakan --debug-001 untuk Arthur/Selena/Luna",
            active_roster.world_seed,
            active_roster.era,
            active_roster.culture,
            active_roster.entries.len(),
            proc_village.ledger.len(),
        );
        if talk::unwed() {
            talk::unwed_all(&mut proc_folk);
            println!("Debug 007 | Semua lajang | Enter bicara, 0 di menu Tab = langkah hubungan berikutnya | F3 di luar obrolan: panggil seseorang, F3 di dalam obrolan: ia siap melangkah");
        }
        if talk::guarded() {
            println!("Debug 008 | Kau calon prajurit kota | Musuh datang ke gerbang setelah 14 detik | Enter bicara, di sana F6 silsilah, F4 membungkuk pada bangsawan");
        }
        if std::env::args().any(|arg| arg == "--build-preview") {
            build::seed_preview(&mut proc_village);
            build::rebuild_walk_area(&mut proc_ctrl, &proc_village);
        }
        let quartz = std::env::args().any(|arg| arg == "--crystal-004");
        let preview_deposit = quartz || std::env::args().any(|arg| arg == "--ore-004");
        let highland = terrain::solo() && std::env::args().any(|arg| arg == "--highlands-004");
        let preview_cave = terrain::solo()
            && std::env::args().any(|arg| arg == "--cave-004" || arg == "--mouth-004");
        if terrain::solo() {
            let mut timber = timber::Timber::default();
            timber.night = proc_ctrl.arrival.take();
            timber.preview_pick = (preview_cave || highland) && preview_deposit;
            app.insert_resource(timber);
            app.add_systems(Update, (first_night::stream,first_night::draw).chain().after(planet::rebase));
            if std::env::args().any(|a|a=="--capture-004") {
                app.add_systems(Last,first_night::capture);
                if highland && (highlands::preview().fire || highlands::preview().coat) {
                    app.add_systems(PreUpdate, first_night::warm_preview.after(bevy::input::InputSystem));
                }
                if highland && highlands::preview().snow && highlands::preview().walk {
                    app.add_systems(PreUpdate, highlands::snow::walk_preview.after(bevy::input::InputSystem));
                }
            }
            println!("Debug 004 | Malam pertama | --seed {} | E ambil, J inventori, 5/6/7 buat kapak", active_roster.world_seed);
        }
        simulation = proc_sim;
        if highland && !preview_cave && !preview_deposit
            && let Some(p) = highlands::massif::Summit::preview() {
            let pos=GroundPoint{x:p.x*10,z:p.y*10};
            simulation.relocate_debug(&direct::actor(0),pos,&planet::bounds()).expect("highland preview");
            proc_ctrl.origin=planet::origin(pos);
            let s=proc_ctrl.surface(p).site;
            let mode=highlands::preview();
            if mode.cold {
                // Preview half a game hour at this site's actual temperature.
                let id=proc_folk.mind(0).clone();
                let (air,loss)=cold::sample(&proc_ctrl,&weather::Front::new(&proc_ctrl.water),pos,false,0.);
                proc_folk.society.chill(&id,air,loss,if mode.faint {0.85} else {0.5});
                if let Some(person)=proc_folk.society.get(&id) {
                    proc_ctrl.wind.cold=person.body.cold;
                    proc_ctrl.wind.hypothermia=proc_ctrl.wind.cold.hypothermia(&proc_folk.society.rules.nature);
                }
            }
            if mode.hut && let Some(peak) = highlands::massif::Summit::at(p)
                && let Some((_,flow)) = highlands::activity::overlook(peak) {
                build::lava_preview(&mut proc_village,flow);
            }
            if highlands::filming() && s.summit.ice <= 0.5 && !mode.trail && !mode.thaw && !mode.lava && !mode.ash && (mode.aerial || (!mode.snow && !mode.scree && !mode.foothill)) {
                app.insert_resource(highlands::Aerial);
            }
            println!("Highlands 004 | {p:?} | {:.1} m | {:?} | ice {:.2} melt {:.2} ash {:.2} lava {:.2}",s.bed,highlands::massif::Summit::at(p).map(|s|s.form),s.summit.ice,s.summit.melt,s.summit.ash,s.summit.lava);
            if mode.snow || mode.scree || mode.foothill {
                let local=proc_ctrl.local(pos);
                let ground=proc_ctrl.own_ground(local.x,local.y);
                let depth=highlands::snow::underfoot(&proc_ctrl,p);
                let habitat=highlands::habitat(&proc_ctrl,p,s);
                println!("Player 004 | ground {ground:.2} m | snow {:.0}% | powder {:.1} cm | air {:.1} C | scree {:.2} grass {:.2} forest {:.2}",s.snow()*100.,depth*100.,hydro::world::climate_at(p.x,p.y,s,proc_ctrl.water.clock).temp,habitat.scree,habitat.grass,habitat.forest);
            }
        } else if (preview_cave || highland)
            && let Some(v) = highland.then(cave::Cave::highland).flatten().or_else(|| cave::nearby(GroundPoint{x:0,z:0})) {
            let outside = highland && !preview_cave && !preview_deposit;
            let (v,pos)=if outside {
                (v,v.point(-1.5,0.))
            } else if std::env::args().any(|arg|arg=="--deep-004") {
                (v.layer(2),v.waypoint(Vec2::new(-9.,4.)))
            } else if std::env::args().any(|arg|arg=="--middle-004") {
                (v.layer(1),v.waypoint(Vec2::new(4.,0.)))
            } else {
                (v,v.point(if std::env::args().any(|arg|arg=="--mouth-004"){2.}else{20.},0.))
            };
            let pos = if preview_deposit { v.preview_deposit(quartz).unwrap_or(pos) } else { pos };
            simulation.relocate_debug(&direct::actor(0),pos,&planet::bounds()).expect("cave preview");
            proc_ctrl.cave=(!outside).then_some(v);
            proc_ctrl.origin=planet::origin(pos);
            if highland {
                println!("Highlands 004 | {:?} | {:.1} m | {:?}",v.mouth,planet::site(v.mouth.x,v.mouth.y).bed,v.axis);
            }
        }
        if benchmark {gameplay_bench::install(&mut app);}
        if city {
            if shown {
                println!("Debug 005 | Kota {:?} | --seed {} | ; zaman berikutnya | ' dunia lain", active_roster.era, active_roster.world_seed);
            }
            if talk::films() {
                if let Some(p)=talk::film_place() {
                    simulation.relocate_debug(&direct::actor(0),p,&planet::bounds()).expect("a place to film");
                    proc_ctrl.origin=planet::origin(p);
                }
                app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    std::time::Duration::from_secs_f64(1./talk::REEL)));
                app.add_plugins(talk::Trailer);
            }
        }
        let mut initial_weather = weather::Weather::default();
        initial_weather.start_clear(simulation.tick() + 360);
        if highland && highlands::preview().snow && std::env::args().any(|arg|arg=="--snowfall-004") {
            initial_weather.preview_snow();
        }
        if let Some(d) = last {
            println!("Debug 009/010 | {} memulai tanpa kenalan dan tanpa harta", d.name);
            app.insert_resource(studio::Edits([(direct::actor(0), d.look)].into()));
        } else if highland && highlands::preview().cold {
            // Control the starting insulation in the cold fixtures. A random
            // winter parka could otherwise warm the subject from frame one.
            let id = active_roster.entries[0].id.clone();
            let broad = proc_folk.society.get(proc_folk.mind(0)).map(|p| p.sex == chronicles_mind::soul::Sex::Male);
            let mut p = profile::Profile::founder_with_sex(active_roster.world_seed, &id, broad);
            p.era = active_roster.era;
            p.sliders[profile::OUTFIT] = profile::set_slot(if p.broad { 0 } else { 2 });
            app.insert_resource(studio::Edits([(id, p.sliders)].into()));
        }
        app.insert_resource(active_roster)
            .insert_resource(save::Slot {
                directory: if let Some(start) = fresh { start.directory() } else if talk::guarded() { "saves/debug-008" } else if talk::unwed() { "saves/debug-007" } else if shown { "saves/debug-005" } else if terrain::solo() { "saves/debug-004" } else { "saves" }.into(),
                autosave: !benchmark && fresh.is_none() && !shown && !talk::films() && !std::env::args().any(|arg|arg=="--cave-004" || arg=="--mouth-004" || arg=="--highlands-004" || arg=="--ui-pictures" || arg.starts_with("--capture")),
                dirty: false,
                message: String::new(),
            })
            .insert_resource(initial_weather)
            .insert_resource(proc_village)
            .insert_resource(proc_folk)
            .insert_resource(creation::Creation::startup(
                open_creation,
                terrain::land().0,
                start_era,
                resident_count,
            ).with(wardrobe.last(), open_creation.then(|| save::newest(std::path::Path::new("saves"))).flatten()))
            .insert_resource(market::Player {
                index: 0,
                trip: travel::Trip::Hold,
                feedback: String::new(), closed: false,
            })
            .insert_resource(proc_ctrl);
    } else if !patrol && !legacy {
        let mut few = roster::Roster::classic();
        if std::env::args().any(|a| a == "--era") {few.era = start_era;}
        few.activate();
        app.insert_resource(few);
        let pure_debug_002 = terrain::is_debug_002();
        let pure_debug_003 = terrain::is_debug_003();
        simulation.rescale_day(DAY).expect("valid world clock");
        if pure_debug_002 {
            println!("Debug 002 (Midday 3-Person Talk: Arthur + Luna & Selena) | 12:00 | Dekati Luna/Selena lalu tekan Enter untuk gabung");
        } else if pure_debug_003 {
            println!("Debug 003 (Woodcutting & Axe Combat) | 08:00 | Klik Kiri: Tebang/Bersihkan/Belah | G: Tarik Log | E: Simpan Papan | Y: Tebas NPC dengan Kapak");
        } else {
            println!("Debug 001 (Arthur/Selena/Luna) | World seed {} | one hour per day at 1x",terrain::land().0);
        }
        let mut player=direct::initialize(&mut simulation);
        let mut control=direct::Control::default();
        if std::env::args().any(|arg|arg=="--harvest-preview") {
            // Reproduce the west grove through normal collision-checked steps.
            for (x,z,seconds) in [(0,-1,0.55),(-1,0,6.55),(0,1,1.25)] {
                control.direction=GroundPoint{x,z};
                control.walk(player.index,&mut simulation,seconds);
            }
            control.direction=GroundPoint{x:0,z:0};
            control.trail=None;
            control.fraction=0.;
            simulation.drain_events();
            app.insert_resource(save::Slot{directory:"saves/grove".into(),..default()});
        }
        if std::env::args().any(|arg|arg=="--profile-crossing") {
            control.direction=GroundPoint{x:1,z:0};
            control.walk(player.index,&mut simulation,6.);
            control.direction=GroundPoint{x:0,z:0};
            control.trail=None;
            simulation.drain_events();
            app.add_systems(Last,vegetation::frame_cost);
            app.insert_resource(save::Slot{directory:"saves/crossing".into(),..default()});
        }
        let plea=std::env::args().any(|arg|arg=="--plea-preview"||arg=="--capture-plea");
        let faces=std::env::args().any(|arg|arg=="--expression-preview"||arg=="--capture-expressions");
        if plea||faces||std::env::args().any(|arg|arg=="--talk-preview"||arg=="--capture-talk") {
            app.add_plugins(talk::Preview{capture:std::env::args().any(|arg|arg=="--capture-talk"||arg=="--capture-plea"||arg=="--capture-expressions"),plea,faces});
            app.insert_resource(save::Slot{directory:"saves/talk-preview".into(),..default()});
        }
        if std::env::args().any(|arg|matches!(arg.as_str(),"--capture-hair"|"--capture-sculpt"|"--capture-body"|"--capture-studio"|"--capture-portrait"|"--capture-tongue")) {
            app.insert_resource(save::Slot{directory:"saves/hair-preview".into(),..default()});
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f64(1./30.)));
            if std::env::args().any(|arg|arg=="--capture-tongue"){
                app.add_plugins(talk::TonguePreview::default());
            }else if std::env::args().any(|arg|arg=="--capture-portrait"){
                app.add_systems(PreUpdate,studio::capture_portrait.after(bevy::input::InputSystem));
            }else if std::env::args().any(|arg|arg=="--capture-studio"){
                app.add_systems(PreUpdate,studio::capture_studio.after(bevy::input::InputSystem));
            }else if std::env::args().any(|arg|arg=="--capture-sculpt"){
                app.add_systems(PreUpdate,studio::capture_sculpt.after(bevy::input::InputSystem));
            }else {
                app.add_systems(PreUpdate,studio::capture_hair.after(bevy::input::InputSystem));
            }
        }
        if let Some(what)=std::env::args().find(|arg|matches!(arg.as_str(),"--capture-generator"|"--capture-eyes"|"--capture-lids"|"--capture-skin")) {
            app.insert_resource(save::Slot{directory:"saves/hair-preview".into(),..default()});
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f64(1./30.)));
            if what!="--capture-generator" {
                app.add_systems(PreUpdate,studio::capture_eyes.after(bevy::input::InputSystem));
            } else {
                app.add_systems(PreUpdate,studio::capture_generator.after(bevy::input::InputSystem));
            }
        }
        if std::env::args().any(|arg|arg=="--capture-knife") {
            app.insert_resource(save::Slot{directory:"saves/hair-preview".into(),..default()});
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f64(1./talk::REEL)));
            app.add_plugins(talk::Scenes);
        }
        if talk::films() {
            app.insert_resource(save::Slot{directory:"saves/trailer".into(),..default()});
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f64(1./talk::REEL)));
            app.add_plugins(talk::Trailer);
            if let Some(p)=talk::film_place() {
                simulation.relocate_debug(&direct::actor(player.index),p,&planet::bounds()).expect("a place to film");
                control.origin=planet::origin(p);
            }
        }
        if std::env::args().any(|arg|arg=="--capture-voice") {
            app.insert_resource(save::Slot{directory:"saves/hair-preview".into(),..default()});
            app.add_systems(PreUpdate,studio::capture_voice.after(bevy::input::InputSystem).before(studio::listen));
        }
        if std::env::args().any(|arg|arg=="--desert") {
            control.water.desert=true;
            app.insert_resource(save::Slot{directory:"saves/desert".into(),..default()});
        }
        if std::env::args().any(|arg|arg=="--water-preview") {
            control.direction=GroundPoint{x:1,z:0};
            control.walk(0,&mut simulation,7.);
            control.direction=GroundPoint{x:0,z:0};
            control.trail=None;
            control.aim=Some((0,-2));
            control.irrigation_preview();
            app.insert_resource(WaterSurvey);
            app.insert_resource(save::Slot{directory:"saves/water".into(),..default()});
        }
        let at_sea=std::env::args().any(|arg|arg=="--ocean-preview");
        let river=std::env::args().any(|arg|arg=="--river-preview");
        if river || at_sea || std::env::args().any(|arg|arg=="--expedition-preview") {
            let p=if river {hydro::world::preview()}else if at_sea {planet::ocean_preview()} else {planet::expedition()};
            simulation.relocate_debug(&direct::actor(player.index),p,&planet::bounds()).expect("expedition start");
            control.origin=planet::origin(p);
            let path=if river {"saves/river-preview"}else if at_sea {"saves/ocean-preview"}else{"saves/expedition-preview"};
            app.insert_resource(save::Slot{directory:path.into(),..default()});
        }
        let pure_debug_001 = std::env::args().any(|arg| arg == "--debug-001");
        let has_preview_slot = std::env::args().any(|arg| {
            matches!(
                arg.as_str(),
                "--grove-preview"
                    | "--crossing-preview"
                    | "--talk-preview"
                    | "--hair-preview"
                    | "--desert-preview"
                    | "--water-preview"
                    | "--ocean-preview"
                    | "--river-preview"
                    | "--expedition-preview"
                    | "--build-preview"
            )
        });
        if pure_debug_003 && !has_preview_slot {
            if let Some((_tree, spot)) = timber::debug_003_spawn(&control) {
                let _ = simulation.relocate_debug(&direct::actor(player.index), spot, &control.area);
            }
            let mut initial_weather = weather::Weather::default();
            initial_weather.start_clear(simulation.tick() + 360);
            app.insert_resource(initial_weather);
            app.insert_resource(timber::Timber::with_debug_axe());
            app.insert_resource(save::Slot {
                directory: "saves/debug-003".into(),
                autosave: true,
                dirty: false,
                message: String::new(),
            });
            player.feedback = "Debug 003: Kapak siap! Klik Kiri: Tebang/Bersihkan/Belah | G: Tarik Log | E: Simpan Papan | Y: Tebas NPC dengan Kapak".into();
            app.insert_resource(folk::Folk::new_debug_001(&simulation));
        } else if pure_debug_002 && !has_preview_slot {
            place_debug_002_pair(&mut simulation, &control);
            let mut initial_weather = weather::Weather::default();
            initial_weather.start_clear(simulation.tick() + 360);
            app.insert_resource(initial_weather);
            app.insert_resource(save::Slot {
                directory: "saves/debug-002".into(),
                autosave: true,
                dirty: false,
                message: String::new(),
            });
            let mut folk_res = folk::Folk::new_debug_002(&simulation);
            let mut chats = talk::init_debug_002_chat(&mut folk_res, &mut simulation);
            let _ = &mut chats;
            app.insert_resource(chats);
            app.insert_resource(folk_res);
            if talk::cinematic::enabled(std::env::args()) {
                talk::cinematic::install_group(&mut app);
                player.feedback = "Sinematik · Enter untuk bergabung dengan Selena dan Luna".into();
            }
        } else if pure_debug_001 && !has_preview_slot {
            let mut initial_weather = weather::Weather::default();
            initial_weather.start_clear(simulation.tick() + 360);
            app.insert_resource(initial_weather);
            app.insert_resource(save::Slot {
                directory: "saves/debug-001".into(),
                autosave: true,
                dirty: false,
                message: String::new(),
            });
            app.insert_resource(folk::Folk::new_debug_001(&simulation));
            if talk::cinematic::enabled(std::env::args()) {
                talk::cinematic::install(&mut app, &mut simulation, &control, player.index);
                player.feedback = "Sinematik · Enter untuk bicara · F2 untuk bertanya tentang pekerjaan".into();
            }
        } else {
            app.insert_resource(folk::Folk::new(&simulation));
        }
        if std::env::args().any(|arg| arg == "--build-preview") {
            let mut v = build::Village::default();
            build::seed_preview(&mut v);
            build::rebuild_walk_area(&mut control, &v);
            app.insert_resource(v);
            app.insert_resource(save::Slot {
                directory: "saves/build-preview".into(),
                ..default()
            });
        }
        app.insert_resource(player).insert_resource(control);
    }
    if !legacy && !patrol {
        app.add_plugins(viewpoint::flight::DebugFlight);
        app.add_systems(Startup,skiff::setup).add_systems(Update,skiff::follow.after(direct::follow));
        app.add_systems(Update,(cave::display,cave::guide).after(planet::rebase));
        app.add_systems(PreUpdate,biome::cycle.after(bevy::input::InputSystem))
            .init_resource::<landscape::Chunks>()
            .add_systems(Update,(landscape::stream.after(viewpoint::sync),landscape::cull_chunks.after(landscape::stream),landscape::sort_plants.after(landscape::stream),
                vegetation::stream.after(landscape::stream),
                vegetation::fall::animate.after(vegetation::stream),
                vegetation::windfall::animate.after(vegetation::stream),
                landscape::cursor,water_view::draw.after(landscape::stream).after(weather::update)).after(direct::follow));
    }

    // Deterministic capture for software rendering, independent of wall-clock FPS.
    if std::env::args().any(|arg|arg=="--capture-water" || arg=="--capture-004") {
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1./24.)));
    }
    if talk::films() {
        app.add_plugins(DefaultPlugins.set(talk::film_window()));
    } else if std::env::args().any(|a|a=="--capture-004") {
        // The fixed-frame snapshot must not race the first compilation of
        // the skin, foliage and HDR pipelines on a cold driver cache.
        app.add_plugins(DefaultPlugins.set(bevy::render::RenderPlugin {
            synchronous_pipeline_compilation:true, ..default()
        }));
    } else {
        app.add_plugins(DefaultPlugins);
    }
    if !legacy && !patrol {
        vegetation::install_shadow_culling(&mut app);
        mesh_updates::install(&mut app);
        // A growing vertex slab copies all of its resident meshes. Many small
        // terrain uploads used to trigger copies of hundreds of MiB mid-turn.
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render.insert_resource(bevy::render::mesh::allocator::MeshAllocatorSettings {
                min_slab_size: 8 * 1024 * 1024,
                max_slab_size: 64 * 1024 * 1024,
                growth_factor: 8.,
                ..default()
            });
        }
        app.add_plugins((highlands::display::Volcanism,figure::vapour::Condensation));
        app.add_plugins((water_view::mirror::Reflections,daylight::Cycle,weather::Atmosphere,soundscape::Nature,fauna::FaunaPlugin,ride::Riding,silhouette::PlayerOutline,talk::Scene,cinema::Theatre));
        // Pictures of single things keep their own light and their own pace.
        if !std::env::args().any(|a| a.starts_with("--capture") && !a.starts_with("--capture-trailer")) {
            talk::cinematic::everywhere(&mut app);
        }
    }
    app.add_systems(PostUpdate,figure::announce.after(bevy::asset::AssetEvents));
    app.add_plugins(MaterialPlugin::<breeze::Foliage>::default())
        // The depth-only pass uses the coarse atlas mask. Write character
        // depth with the procedural strand edges in the colour pass instead.
        .add_plugins(MaterialPlugin::<portrait::Portrait>{prepass_enabled:false,..default()})
        .add_systems(Startup,portrait::setup)
        .add_plugins(MaterialPlugin::<cloth::Cloth>{prepass_enabled:false,..default()})
        .add_systems(Startup,cloth::setup)
        .add_plugins(figure::blood::liquid::Runny)
        .add_plugins(MaterialPlugin::<water_view::light::Water>::default())
        .add_systems(Startup,water_view::light::setup)
        .add_systems(Startup,breeze::setup)
        .insert_resource(ClearColor(Color::srgb(0.54, 0.61, 0.64)))
        .insert_resource(bevy::pbr::DirectionalLightShadowMap { size: 1536 })
        .insert_resource(AmbientLight { color: Color::srgb(0.76,0.865,1.0), brightness: 245.0, ..default() })
        .insert_resource(SimulationSession(simulation))
        .init_resource::<TickAccumulator>()
        .init_resource::<SimulationSpeed>()
        .init_resource::<ResidentSelection>()
        .insert_resource(CameraRig {
            target: Vec3::new(0.0, 0.0, 0.0),
            distance: if terrain::solo(){9.} else if legacy || patrol || std::env::args().any(|arg|arg=="--water-preview") {13.} else {19.},
        })
        .insert_resource(wardrobe)
        .init_resource::<PreviewVision>()
        .add_systems(Startup, (setup_scene, studio::spawn, studio::spawn_generator, studio::spawn_sound, studio::spawn_wheel, studio::spawn_wardrobe, vision::spawn_screen, needs::sync_site_props))
        .add_plugins(PreviewControls)
        .add_plugins(bevy::core_pipeline::experimental::taa::TemporalAntiAliasPlugin)
        .add_plugins(settings::SettingsPlugin)
        .add_plugins((skin::SkinPlugin, hud::HudPlugin))
        .add_plugins((inventory::InventoryPlugin,gear::GearPlugin))
        .add_plugins((creation::CreationPlugin, anew::AnewPlugin))
        .add_systems(Last, save::leave.run_if(on_event::<AppExit>))
        .init_resource::<planet::atlas::journal::Journal>()
        .add_systems(Update, (
            (
                planet::atlas::show,
                planet::atlas::journal::observe,
                planet::atlas::journal::show,
            ).chain().after(planet::rebase).after(save::handle),
            // The old previews have no land around them, and so no woods.
            landscape::woods::show.run_if(resource_exists::<landscape::Chunks>),
        ))
        .add_plugins(overlay::Overlay)
        .run();
}

// Exercise exactly the same system order in the window and in regression tests.
struct PreviewControls;

fn legacy_controls(mode: Option<Res<direct::Control>>) -> bool { mode.is_none() }

impl Plugin for PreviewControls {
    fn build(&self, app: &mut App) {
        if std::env::args().any(|arg|arg=="--passes") {
            app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
            gameplay_bench::stages::install(app);
        }
        app.add_plugins((talk::Conversations, build::VillageBuild));
        app.add_systems(PreUpdate,studio::listen.after(bevy::input::InputSystem).before(bevy::ui::UiSystem::Focus));
        app.init_resource::<roster::Roster>()
            .init_resource::<timber::Timber>()
            .init_resource::<Assets<bevy::render::mesh::skinning::SkinnedMeshInverseBindposes>>()
            .init_resource::<studio::Edits>().init_resource::<studio::Editor>().init_resource::<studio::Wardrobe>().init_resource::<studio::Generator>().init_resource::<studio::Desk>().init_resource::<studio::Mixer>().init_resource::<viewpoint::View>().init_resource::<figure::Cast>().init_resource::<figure::Hairdos>().init_resource::<figure::blood::Spilt>().init_resource::<Assets<portrait::Portrait>>().init_resource::<Assets<cloth::Cloth>>().init_resource::<Assets<figure::blood::liquid::Blood>>();
        let reset = std::env::args().any(|a| a == "--reset");
        if reset && !app.world().contains_resource::<gameplay_bench::ReadOnly>() {
            app.add_systems(Startup, save::reset_world_save);
        } else if !std::env::args().any(|a| a == "--fresh") {
            app.add_systems(Startup, save::autoload_world);
        }
        app.init_resource::<market::Player>().init_resource::<save::Slot>().add_systems(
            Update,
            (
                roster::sync_active,
                needs::sync_site_props
                    .run_if(resource_exists::<Assets<Mesh>>)
                    .run_if(resource_exists::<Assets<StandardMaterial>>),
                save::handle,
                (studio::input,studio::generate,studio::sound,studio::mix,studio::press,studio::keep,gathering::cancel_on_overlay).chain().run_if(resource_exists::<direct::Control>),
                (
                    toggle_pause,
                    change_speed,
                    select_resident,
                    (needs::trigger, travel::point, market::input, control_camera)
                        .chain().run_if(legacy_controls),
                    (identity::request, direct::input, roster::handle_add_npc).chain().run_if(resource_exists::<direct::Control>),
                    vision::update_vision,
                    advance_simulation,
                    planet::rebase.run_if(resource_exists::<direct::Control>),
                ).chain().run_if(save::ordinary_frame).run_if(studio::closed).run_if(build::closed).run_if(settings::closed).run_if(creation::closed).run_if(inventory::closed),
                sync_camera.run_if(legacy_controls),
                vision::sync_screen,
                travel::marker.run_if(legacy_controls),
                (figure::populate,figure::grow).chain().run_if(resource_exists::<Assets<Mesh>>),
                (render_residents,direct::interpolate.run_if(resource_exists::<direct::Control>)).chain(),
                viewpoint::look.run_if(resource_exists::<direct::Control>),
                (figure::animate,direct::follow.run_if(resource_exists::<direct::Control>)).chain(),
                (timber::step,timber::quarry::show).chain()
                    .after(planet::rebase)
                    .after(figure::animate)
                    .run_if(resource_exists::<direct::Control>)
                    .run_if(resource_exists::<Assets<Mesh>>)
                    .run_if(resource_exists::<Assets<StandardMaterial>>)
                    .run_if(resource_exists::<Assets<breeze::Foliage>>)
                    .run_if(resource_exists::<Assets<Image>>),
                (figure::joints,figure::drape,figure::blood::bleed,figure::pupils,figure::weep,figure::blink,figure::fasten).chain().run_if(resource_exists::<Assets<Mesh>>),
                (viewpoint::isolate,viewpoint::sync,viewpoint::lighting,viewpoint::shade).chain().run_if(resource_exists::<direct::Control>),
                figure::move_hair.after(weather::update).run_if(resource_exists::<Assets<Mesh>>),
                needs::update_supply_display,
                direct::refresh.run_if(resource_exists::<direct::Control>),
                refresh_hud.run_if(legacy_controls),
                (viewpoint::hint,studio::draw,studio::draw_generator,studio::draw_sound,studio::draw_wheel,studio::draw_wardrobe).chain().run_if(resource_exists::<direct::Control>),
            )
                .chain(),
        );
    }
}

fn setup_scene(
    control:Option<Res<direct::Control>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d {
            // The film pass reads how far off everything is, people too.
            depth_texture_usages:(bevy::render::render_resource::TextureUsages::RENDER_ATTACHMENT
                | bevy::render::render_resource::TextureUsages::TEXTURE_BINDING).into(),
            ..default()
        },
        Camera { hdr:true, ..default() },
        // Single-sample HDR avoids multisampling all the depth and grass passes.
        Msaa::Off,
        settings::PlayerCamera,
        bevy::render::view::ColorGrading::default(),
        bevy::core_pipeline::prepass::DepthPrepass,
        bevy::render::experimental::occlusion_culling::OcclusionCulling,
        DistanceFog {
            color:Color::srgba(0.36,0.476,0.56,0.53),
            directional_light_color:Color::srgba(1.,0.845,0.60,0.11),
            directional_light_exponent:12.,
            falloff:FogFalloff::Linear {start:23.,end:96.},
        },
        RenderLayers::default(),
        Transform::from_xyz(7.0, 7.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn((
        travel::Destination,
        Mesh3d(meshes.add(Torus::new(0.38, 0.47))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.84, 0.16),
            unlit: true,
            ..default()
        })),
        Visibility::Hidden,
    ));

    commands.spawn((
        RenderLayers::layer(0).with(1).with(landscape::SHADE),
        daylight::KeyLight,
        bevy::pbr::VolumetricLight,
        DirectionalLight {
            color: Color::srgb(1.,0.889,0.723),
            illuminance: 8_100.0,
            shadows_enabled: true,
            ..default()
        },
        bevy::pbr::CascadeShadowConfigBuilder {
            num_cascades: 3,
            maximum_distance: 72.0,
            ..default()
        }.build(),
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.8, -0.5, 0.0)),
    ));

    // A camera-relative bounce light is enabled only while inspecting.
    commands.spawn((
        viewpoint::PortraitFill,
        RenderLayers::layer(1),
        DirectionalLight { color: Color::srgb(1.,0.90,0.85),illuminance:0.,shadows_enabled:false,..default() },
        Transform::default(),
    ));

    commands.spawn((
        viewpoint::Backdrop,
        RenderLayers::layer(1),
        Mesh3d(meshes.add(viewpoint::Backdrop::mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {unlit:true,fog_enabled:false,..default()})),
        bevy::pbr::NotShadowCaster,
        Visibility::Hidden,
    ));

    // Soft cool edge light separates the hair and shoulders from the sky.
    commands.spawn((
        RenderLayers::layer(0).with(1),
        daylight::RimLight,
        DirectionalLight {
            color: Color::srgb(0.74,0.83,1.0),
            illuminance: 1340.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(4.,3.,-5.).looking_at(Vec3::ZERO,Vec3::Y),
    ));

    if control.is_none() {
    commands.spawn((
        RenderLayers::layer(0),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(24.0, 24.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.20, 0.34, 0.19))),
    ));

    }

    commands
        .spawn((
            studio::HudBox,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(if terrain::solo() { 36.0 } else { 16.0 }),
                left: Val::Px(16.0),
                padding: UiRect::axes(Val::Px(24.0), Val::Px(20.0)),
                ..default()
            },
            skin::Tone::Board,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("THE CHRONICLES  |  SIMULATION PREVIEW"),
                TextFont {
                    font_size: if terrain::solo() { 13.0 } else { 15.0 },
                    ..default()
                },
                skin::Ink::Main,
                SimulationHud,
            ));
        });
}

fn toggle_pause(keyboard: Res<ButtonInput<KeyCode>>, mut session: ResMut<SimulationSession>) {
    if keyboard.just_pressed(KeyCode::Space) {
        let command = if session.0.is_paused() {
            SimulationCommand::Resume
        } else {
            SimulationCommand::Pause
        };
        let _ = session.0.execute(command);
    }
}

fn change_speed(keyboard: Res<ButtonInput<KeyCode>>, mut speed: ResMut<SimulationSpeed>) {
    if keyboard.just_pressed(KeyCode::Digit1) {
        speed.0 = 1;
    } else if keyboard.just_pressed(KeyCode::Digit2) {
        speed.0 = 2;
    } else if keyboard.just_pressed(KeyCode::Digit4) {
        speed.0 = 4;
    }
}

fn select_resident(keyboard: Res<ButtonInput<KeyCode>>, mut selection: ResMut<ResidentSelection>) {
    let count = roster::len().max(1);
    if selection.0 >= count {
        selection.0 = 0;
    }
    if keyboard.just_pressed(KeyCode::Tab) {
        selection.0 = (selection.0 + 1) % count;
    }
}

fn control_camera(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut rig: ResMut<CameraRig>,
) {
    let mut movement = Vec3::ZERO;
    if keyboard.pressed(KeyCode::ArrowLeft) || keyboard.pressed(KeyCode::KeyA) {
        movement.x -= 1.0;
    }
    if keyboard.pressed(KeyCode::ArrowRight) || keyboard.pressed(KeyCode::KeyD) {
        movement.x += 1.0;
    }
    if keyboard.pressed(KeyCode::ArrowUp) || keyboard.pressed(KeyCode::KeyW) {
        movement.z -= 1.0;
    }
    if keyboard.pressed(KeyCode::ArrowDown) || keyboard.pressed(KeyCode::KeyS) {
        movement.z += 1.0;
    }

    rig.target += movement.normalize_or_zero() * time.delta_secs() * 7.0;
    if keyboard.pressed(KeyCode::KeyQ) {
        rig.distance = (rig.distance - time.delta_secs() * 8.0).clamp(5.0, 28.0);
    }
    if keyboard.pressed(KeyCode::KeyE) {
        rig.distance = (rig.distance + time.delta_secs() * 8.0).clamp(5.0, 28.0);
    }

}

fn sync_camera(rig: Res<CameraRig>, mut camera: Query<&mut Transform, water_view::mirror::MainCamera>) {
    if let Ok(mut transform) = camera.single_mut() {
        let offset = Vec3::new(0.54, 0.54, 0.77) * rig.distance;
        transform.translation = rig.target + offset;
        transform.look_at(rig.target, Vec3::Y);
    }
}

#[allow(clippy::too_many_arguments)] // Bevy system parameters
fn advance_simulation(
    mut animals: Query<&mut fauna::Animal>,
    mut motor: Option<ResMut<direct::Control>>,
    mut folk: Option<ResMut<folk::Folk>>,
    mut village: Option<ResMut<build::Village>>,
    mut roster: Option<ResMut<roster::Roster>>,
    edits: Option<Res<studio::Edits>>,
    mut player: ResMut<market::Player>,
    mut vision: ResMut<PreviewVision>,
    time: Res<Time>,
    mut accumulator: ResMut<TickAccumulator>,
    speed: Res<SimulationSpeed>,
    mut session: ResMut<SimulationSession>,
    talk: Option<Res<talk::Talk>>,
    escort: followers::CompanyState,
) {
    // Refresh only on roster, save or outfit changes, even when the next
    // world tick is still several frames away.
    if let (Some(f), Some(r), Some(e)) = (folk.as_deref_mut(), roster.as_ref(), edits.as_ref())
        && (r.is_changed() || e.is_changed() || f.gear.warm != f.gear.turn || f.warmth.clothes.len() != r.entries.len()) {
        f.dress(r,e);
    }
    // A conversation holds the world still.
    if session.0.is_paused() || talk.is_some_and(|t| t.still()) {
        return;
    }

    if let Some(c) = motor.as_deref_mut() {
        c.advance_falls(&mut session.0, folk.as_deref_mut(), time.delta_secs());
    }
    let scale = f32::from(speed.0.max(1));
    let mut remaining = time.delta_secs() * scale;
    // Slice input at world boundaries so each walking interval is charged
    // once. Faster world time never makes the keyboard harder to control.
    while remaining > 0.0 {
        let slice = remaining.min(TICK_SECONDS - accumulator.0);
        if let Some(control) = motor.as_deref_mut() {
            control.walk(player.index, &mut session.0, slice / scale);
        }
        accumulator.0 += slice;
        remaining -= slice;
        if accumulator.0 < TICK_SECONDS { break; }
        accumulator.0 = 0.0;
        if needs::advance(&mut session.0,motor.as_ref().map(|m|&m.area)) {
            if let Some(c)=motor.as_deref_mut() {
                let changed=c.water.simulate(&mut c.earth,&mut c.motion,&c.removed);
                if let (Some(f), Some(r)) = (folk.as_deref_mut(), roster.as_deref()) {
                    f.warmth.settlement(r,village.as_ref().and_then(|v|v.town.as_ref()));
                    f.exposure(&mut session.0, c, r, player.index);
                }
                fauna::expose(&mut session.0, c.water.clock, &mut animals);
                if let Some(s)=session.0.world().spatial_state(&direct::actor(player.index)) {
                    c.advance_water_lod(s.position());
                }
                if ecology::advance(c,&mut session.0) || changed {
                    c.area=direct::area_with_buildings(&c.removed,&c.earth,&c.water,&c.building_obstacles);
                }
            }
            if terrain::solo() {
                vision.sample_tick(&mut session.0);
                session.0.drain_events();
                continue;
            }
            if let (Some(f), Some(c)) = (folk.as_deref_mut(), motor.as_deref_mut()) {
                f.tick_with_village(&mut session.0, c, player.index, village.as_deref());
                if let Some(r) = roster.as_mut() {
                    if !f.company.is_empty() {
                        followers::advance(&mut session.0, r, f, c, village.as_deref_mut(), player.index, &escort);
                    }
                    planet::atlas::journal::caravan::advance(&mut session.0, r, f, c, player.index);
                    if f.migration.refresh {
                        planet::atlas::journal::caravan::migration::refresh(r,f,c,&session.0);
                    }
                    life::tick_lives(&mut session.0, r, f, c, village.as_deref(), player.index);
                }
            }
            needs::pack_spares(&mut session.0);
            travel::arrive(&mut session.0, &mut player);
            let kept = folk.as_deref().map(folk::Folk::kept).unwrap_or_default();
            needs::plan(&mut session.0, player.index, player.trip != travel::Trip::Auto, &kept);
            vision.sample_tick(&mut session.0);
        }
        // Arrival events have been handled. The HUD reads committed balances.
        session.0.drain_events();
    }
}

/// When, from where, to where, and the step that follows from it.
type NextStep = (u64, GroundPoint, Option<GroundPoint>, GroundPoint);

/// Smooth only the presentation. Pausing freezes the accumulator, while
/// sight, observations and HUD positions use completed integer steps.
fn render_residents(
    motor:Option<Res<direct::Control>>,
    folk: Option<Res<folk::Folk>>,
    session: Res<SimulationSession>,
    accumulator: Res<TickAccumulator>,
    mut visuals: Query<(&ResidentVisual, &mut Transform, Option<&figure::Pose>)>,
    // A way through a town is long to find, and stays the same for a tick.
    mut ways: Local<std::collections::BTreeMap<CharacterId, NextStep>>,
) {
    let fraction = (accumulator.0 / TICK_SECONDS).clamp(0.0, 1.0);
    for (resident, mut transform, pose) in &mut visuals {
        let Some(state) = session.0.world().spatial_state(&resident.0) else {
            continue;
        };
        let from = state.position();
        if let Some(c) = motor.as_deref()
            && let Some(previous) = folk.as_ref().filter(|f|f.company.role(&resident.0).is_some())
                .and_then(|f| f.escort.previous(&resident.0, from, session.0.tick()))
        {
            let at = c.local(previous).lerp(c.local(from), fraction);
            transform.translation.x = at.x;
            transform.translation.z = at.y;
            continue;
        }
        if let Some(c) = motor.as_deref()
            && let Some(j) = folk.as_ref().and_then(|f| f.journey(&resident.0).or_else(||f.migration.street(&resident.0)))
            && j.position() == from
        {
            let at = c.local(j.previous_at(session.0.tick())).lerp(c.local(from), fraction);
            transform.translation.x = at.x;
            transform.translation.z = at.y;
            continue;
        }
        // Hidden bodies still follow the committed simulation position for
        // culling. Only visible bodies need a route preview between ticks.
        let key = (session.0.tick(), from, state.destination());
        let to = if key.2.is_none() || pose.is_some_and(|p| p.lod >= 3) {
            from
        } else {
            let slot = ways.get_mut(&resident.0);
            if let Some(w) = slot.as_deref().filter(|w| (w.0, w.1, w.2) == key) {
                w.3
            } else {
                let next = state.next_position_in(motor.as_ref().map(|m| &m.area));
                let value = (key.0, key.1, key.2, next);
                if let Some(slot) = slot {
                    *slot = value;
                } else {
                    ways.insert(resident.0.clone(), value);
                }
                next
            }
        };
        let start = Vec2::new(scene_units(from.x), scene_units(from.z));
        let end = Vec2::new(scene_units(to.x), scene_units(to.z));
        let point = if let Some(c)=motor.as_deref(){c.local(from).lerp(c.local(to),fraction)}
            else {start.lerp(end,fraction)};
        transform.translation.x = point.x;
        transform.translation.z = point.y;
    }
}

fn refresh_hud(
    slot: Res<save::Slot>,
    player: Res<market::Player>,
    vision: Res<PreviewVision>,
    session: Res<SimulationSession>,
    speed: Res<SimulationSpeed>,
    selection: Res<ResidentSelection>,
    mut hud: Query<&mut Text, With<SimulationHud>>,
) {
    let Ok(mut text) = hud.single_mut() else {
        return;
    };
    // overlay::commit_panel flags the change only when the content differs.
    let text = text.bypass_change_detection();

    let notice = &slot.message;
    let date = session.0.date();
    let residents: Vec<_> = session.0.world().characters.values().collect();
    let selected = residents.get(selection.0.min(residents.len().saturating_sub(1)));

    let mut roster = String::new();
    for (index, resident) in residents.iter().enumerate() {
        let marker = if index == selection.0 { ">" } else { " " };
        let age = resident
            .age_at(date)
            .map_or_else(|| "unborn".to_owned(), |age| age.to_string());
        let _ = std::fmt::Write::write_fmt(
            &mut roster,
            format_args!("{marker} {}  |  age {age}\n", resident.name),
        );
    }

    let details = selected.map_or_else(
        || "No resident selected".to_owned(),
        |resident| {
            let life = session.0.world().character_life(&resident.id).ok();
            let needs = session.0.world().biological_needs(&resident.id).ok();
            match (life, needs) {
                (Some(life), Some(needs)) => format!(
                    "SELECTED: {}\nID: {}\nAge: {}  |  Health: {}  |  Alive: {}\nFood: {}   Water: {}   Sleep: {}",
                    resident.name,
                    resident.id.0,
                    resident.age_at(date).map_or_else(|| "—".to_owned(), |age| age.to_string()),
                    life.health,
                    life.is_alive(),
                    needs.food,
                    needs.water,
                    needs.sleep,
                ),
                _ => format!("SELECTED: {}\nNo current life/needs record", resident.name),
            }
        },
    );

    let status = needs::status(&session.0, selection.0);
    let market = market::details(&session.0, selection.0, &player);
    let movement = if market::enabled(&session.0) {
        "Right click: walk   X: stop   L: auto\nG: market    I: water    O: bed    U: drink\n"
    } else { "" };
    let supplies = needs::supply_details(&session.0, selection.0);
    let sight = selected.map_or_else(String::new, |resident| vision.details(&session.0, &resident.id));
    text.0 = format!(
        "THE CHRONICLES  |  SIMULATION PREVIEW\nDate: {:04}-{:02}-{:02}   Tick: {}\nStatus: {}   Speed: {}x\nF5: save  F9: load  {notice}\nRESIDENTS  (Tab: next)\n{}\n{}\n{supplies}{market}{status}\n\n{sight}\n\nCONTROLS\n{movement}Demo H: hunger   J: thirst   K: fatigue\nR: refill supplies\nV: range   F: focus   B: barrier\nSpace: pause/resume   1/2/4: speed\nWASD / Arrows: move camera   Q/E: zoom",
        date.year,
        date.month,
        date.day,
        session.0.tick(),
        if session.0.is_paused() {
            "PAUSED"
        } else {
            "RUNNING"
        },
        speed.0.max(1),
        roster,
        details,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn preview(speed: u8) -> App {
        let mut app = App::new();
        app.init_resource::<market::Player>().insert_resource(SimulationSession(preview_engine(false)))
            .insert_resource(SimulationSpeed(speed))
            .insert_resource(Time::<()>::default())
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<PreviewVision>()
            .init_resource::<TickAccumulator>()
            .add_systems(Update, (vision::update_vision, advance_simulation, render_residents).chain());
        for height in [0.82, 1.75] {
            app.world_mut().spawn((
                ResidentVisual(CharacterId::from(RESIDENTS[0].id)),
                Transform::from_xyz(0.0, height, 0.0),
            ));
        }
        app
    }

    pub(crate) fn frame(app: &mut App, millis: u64) {
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(millis));
        app.update();
    }

    #[test]
    fn presentation_moves_both_markers_without_changing_committed_position() {
        let mut app = preview(1);
        frame(&mut app, 250);
        let session = app.world().resource::<SimulationSession>();
        assert_eq!(session.0.tick(), 0);
        let id = CharacterId::from(RESIDENTS[0].id);
        assert_eq!(session.0.world().spatial_state(&id).unwrap().position(), RESIDENTS[0].position);
        app.world_mut().resource_mut::<SimulationSession>().0.execute(SimulationCommand::Pause).unwrap();
        frame(&mut app, 1000);
        let world = app.world_mut();
        let mut visuals = world.query::<(&ResidentVisual, &Transform)>();
        let mut heights = Vec::new();
        for (_, transform) in visuals.iter(world) {
            assert!((transform.translation.x + 0.15).abs() < 0.0001);
            heights.push(transform.translation.y);
        }
        heights.sort_by(f32::total_cmp);
        assert_eq!(heights, vec![0.82, 1.75]);
        assert_eq!(world.resource::<SimulationSession>().0.tick(), 0);
    }

    #[test]
    fn fast_forward_keeps_encounters_from_intermediate_ticks() {
        let mut normal = preview(1);
        let mut fast = preview(4);
        for _ in 0..48 {
            frame(&mut normal, 500);
        }
        for _ in 0..12 {
            frame(&mut fast, 500);
        }
        let a = &normal.world().resource::<SimulationSession>().0;
        let b = &fast.world().resource::<SimulationSession>().0;
        assert_eq!(a.tick(), 48);
        assert_eq!(a.tick(), b.tick());
        assert_eq!(a.world().spatial, b.world().spatial);
        assert_eq!(a.world().resources, b.world().resources);
        assert_eq!(a.world().observations, b.world().observations);
        let sena = CharacterId::from(RESIDENTS[1].id);
        let luma = CharacterId::from(RESIDENTS[2].id);
        assert!(a.world().observations_of(&sena).unwrap().iter().any(|item| {
            item.subject == Some(chronicles_core::BeliefEntity::Character(luma.clone()))
        }));
    }

    #[test]
    fn preview_residents_meet_three_distinct_needs_and_resume_patrols() {
        use chronicles_core::{BiologicalNeedKind, BiologicalNeeds};
        let mut app = preview(1);
        let expected = [BiologicalNeedKind::Food, BiologicalNeedKind::Water, BiologicalNeedKind::Sleep];
        for (resident, kind) in RESIDENTS.iter().zip(expected) {
            let id = CharacterId::from(resident.id);
            let world = app.world().resource::<SimulationSession>().0.world();
            assert_eq!(world.biological_needs(&id).unwrap().level(kind), 0);
            assert_eq!(world.spatial_state(&id).unwrap().need_visit().unwrap().site.kind, kind);
        }
        for _ in 0..34 {
            frame(&mut app, 500);
        }
        let world = app.world().resource::<SimulationSession>().0.world();
        for resident in &RESIDENTS {
            let id = CharacterId::from(resident.id);
            assert_eq!(world.biological_needs(&id).unwrap(), &BiologicalNeeds::default());
            let state = world.spatial_state(&id).unwrap();
            assert!(state.need_visit().is_none());
            assert!(state.destination().is_some());
        }
    }

    #[test]
    fn selected_resident_can_receive_another_need_while_visiting() {
        let mut app = preview(1);
        app.init_resource::<ResidentSelection>()
            .add_systems(Update, needs::trigger.before(advance_simulation));
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyJ);
        frame(&mut app, 500);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
        let id = CharacterId::from(RESIDENTS[0].id);
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.biological_needs(&id).unwrap().water, 0);
        assert_eq!(needs::activity(world.spatial_state(&id).unwrap()), "Seeking food");
        for _ in 0..29 {
            frame(&mut app, 500);
        }
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.biological_needs(&id).unwrap().food, 100);
        assert_eq!(needs::activity(world.spatial_state(&id).unwrap()), "Seeking water");
    }

    #[test]
    fn demo_spare_is_consumed_once_then_refill_unblocks_a_new_trip() {
        let mut app = preview(1);
        app.init_resource::<ResidentSelection>()
            .add_systems(Update, needs::trigger.before(advance_simulation));
        let aru = CharacterId::from(RESIDENTS[0].id);
        for _ in 0..32 {
            frame(&mut app, 500);
        }
        let engine = &app.world().resource::<SimulationSession>().0;
        assert_eq!(engine.world().resources.carried(&aru).food, 1);
        assert!(needs::supply_details(engine, 0).contains("Local stock   Food 0"));
        let press = |app: &mut App, key| {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
            frame(app, 500);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
        };
        press(&mut app, KeyCode::KeyH);
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.resources.carried(&aru).food, 0);
        assert_eq!(world.biological_needs(&aru).unwrap().food, 100);
        assert!(world.spatial_state(&aru).unwrap().need_visit().is_none());
        press(&mut app, KeyCode::KeyH);
        let engine = &app.world().resource::<SimulationSession>().0;
        assert!(needs::supply_details(engine, 0).contains("Food unavailable"));
        assert_eq!(engine.world().biological_needs(&aru).unwrap().food, 0);
        assert!(engine.world().spatial_state(&aru).unwrap().need_visit().is_none());
        press(&mut app, KeyCode::KeyR);
        let engine = &app.world().resource::<SimulationSession>().0;
        assert!(needs::supply_details(engine, 0).contains("Local stock   Food 2"));
        assert_eq!(needs::activity(engine.world().spatial_state(&aru).unwrap()), "Seeking food");
    }

    /// Runs this game on the thread of its own test. Who lives here, the seed
    /// of the land and the age are kept per thread in tests, and on a thread
    /// of the pool lies what another test left there.
    pub(crate) fn alone(app: &mut App) {
        use bevy::ecs::schedule::ScheduleLabel;
        for label in [First.intern(), PreStartup.intern(), Startup.intern(), PostStartup.intern(),
            PreUpdate.intern(), Update.intern(), PostUpdate.intern(), Last.intern()] {
            app.edit_schedule(label, |s| {
                s.set_executor_kind(bevy::ecs::schedule::ExecutorKind::SingleThreaded);
            });
        }
    }

    fn controls() -> App {
        let mut app = App::new();
        app.insert_resource(SimulationSession(preview_engine(false)))
            .insert_resource(SimulationSpeed(1))
            .insert_resource(Time::<()>::default())
            .insert_resource(CameraRig { target: Vec3::ZERO, distance: 13.0 })
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ResidentSelection>()
            .init_resource::<PreviewVision>()
            .init_resource::<TickAccumulator>()
            .add_plugins(PreviewControls);
        alone(&mut app);
        app.world_mut().spawn((Text::default(), SimulationHud));
        app.world_mut().spawn((Camera3d::default(),RenderLayers::default()));
        app
    }

    pub(crate) fn keys(app: &mut App, input: &[KeyCode], millis: u64) {
        for &key in input {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
        }
        frame(app, millis);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
    }

    fn hud(app: &mut App) -> String {
        let world = app.world_mut();
        world.query_filtered::<&Text, With<SimulationHud>>().single(world).unwrap().0.clone()
    }

    #[test]
    fn pause_preserves_fractional_time_and_speed_changes_take_effect_on_resume() {
        let mut app = controls();
        frame(&mut app, 250);
        let initial = app.world().resource::<SimulationSession>().0.tick();
        keys(&mut app, &[KeyCode::Space, KeyCode::Digit4], 500);
        frame(&mut app, 1000);
        assert!(hud(&mut app).contains("PAUSED   Speed: 4x"));
        assert_eq!(app.world().resource::<SimulationSession>().0.tick(), initial);
        keys(&mut app, &[KeyCode::Space], 125);
        assert_eq!(app.world().resource::<SimulationSession>().0.tick(), initial + 1);
        keys(&mut app, &[KeyCode::Digit2], 125);
        assert_eq!(app.world().resource::<SimulationSession>().0.tick(), initial + 2);
        keys(&mut app, &[KeyCode::Digit1], 250);
        assert!(hud(&mut app).contains("RUNNING   Speed: 1x"));
        assert_eq!(app.world().resource::<SimulationSession>().0.tick(), initial + 2);
    }

    #[test]
    fn tab_wraps_and_updates_hud_without_advancing_a_paused_world() {
        let mut app = controls();
        keys(&mut app, &[KeyCode::Space], 0);
        for resident in RESIDENTS.iter().cycle().take(4) {
            let text = hud(&mut app);
            assert!(text.contains(&format!("SELECTED: {}", resident.name)));
            assert!(text.contains(&format!("ID: {}", resident.id)));
            assert!(text.contains("Local stock"));
            keys(&mut app, &[KeyCode::Tab], 500);
        }
    }

    #[test]
    fn camera_pan_is_normalized_and_zoom_is_bounded_while_paused() {
        let mut app = controls();
        keys(&mut app, &[KeyCode::Space, KeyCode::KeyD, KeyCode::KeyW, KeyCode::KeyQ], 1000);
        let rig = app.world().resource::<CameraRig>();
        assert!((rig.target.length() - 7.0).abs() < 0.001);
        assert!(rig.target.x > 0.0 && rig.target.z < 0.0);
        assert_eq!(rig.distance, 5.0);
        keys(&mut app, &[KeyCode::KeyQ], 500);
        assert_eq!(app.world().resource::<CameraRig>().distance, 5.0);
        keys(&mut app, &[KeyCode::ArrowLeft, KeyCode::ArrowDown], 1000);
        keys(&mut app, &[KeyCode::KeyE], 4000);
        let rig = app.world().resource::<CameraRig>();
        assert!(rig.target.length() < 0.001);
        assert_eq!(rig.distance, 28.0);
        let world = app.world_mut();
        let camera = world.query_filtered::<&Transform, With<Camera3d>>().single(world).unwrap();
        assert!(camera.translation.distance(Vec3::new(0.54, 0.54, 0.77) * 28.0) < 0.001);
    }

    pub(super) fn market_app() -> App {
        let mut app = controls();
        app.insert_resource(SimulationSession(preview_engine(true)));
        app
    }

    #[test]
    fn market_separates_payment_from_eating_and_preserves_personal_cash() {
        let mut app = market_app();
        let aru = CharacterId::from(RESIDENTS[0].id);
        let luma = CharacterId::from(RESIDENTS[2].id);
        keys(&mut app, &[KeyCode::KeyM], 500);
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.resources.balance(&aru), Some(5));
        assert_eq!(world.resources.balance(&luma), Some(3));
        assert_eq!(world.resources.carried(&aru).food, 1);
        assert_eq!(world.biological_needs(&aru).unwrap().food, 0);
        assert!(hud(&mut app).contains("Bought one portion"));
        keys(&mut app, &[KeyCode::KeyC], 0);
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.biological_needs(&aru).unwrap().food, 100);
        assert_eq!(world.resources.carried(&aru).food, 0);
        keys(&mut app, &[KeyCode::KeyM], 0);
        keys(&mut app, &[KeyCode::KeyM], 0);
        assert!(hud(&mut app).contains("insufficient funds"));
        let ledger = &app.world().resource::<SimulationSession>().0.world().resources;
        assert_eq!(ledger.balance(&aru), Some(2));
        assert_eq!(ledger.stall(&luma).unwrap().remaining, 1);
        assert_eq!(ledger.purchases().len(), 2);
    }

    #[test]
    fn inspection_does_not_spend_another_residents_coins_or_stop_the_farmer() {
        let mut app = market_app();
        keys(&mut app, &[KeyCode::Tab, KeyCode::KeyM], 0);
        assert!(hud(&mut app).contains("Press P"));
        for _ in 0..34 {
            frame(&mut app, 500);
        }
        let world = app.world().resource::<SimulationSession>().0.world();
        let sena = CharacterId::from(RESIDENTS[1].id);
        assert!((60..100).contains(&world.biological_needs(&sena).unwrap().food));
        assert_eq!(world.resources.balance(&sena), Some(3));
        assert_eq!(world.resources.carried(&sena).food, 1);
        assert!(world.resources.purchases().is_empty());
        keys(&mut app, &[KeyCode::KeyP], 500);
        let aru = CharacterId::from(RESIDENTS[0].id);
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.resources.carried(&aru).food, 1);
        assert_eq!(world.biological_needs(&aru).unwrap().food, 0);
        frame(&mut app, 500);
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.resources.purchases().len(), 1);
        assert_eq!(world.biological_needs(&aru).unwrap().food, 100);
    }

    #[test]
    fn paused_market_rejects_input_and_only_committed_trades_emit_receipts() {
        let mut app = market_app();
        app.world_mut().resource_mut::<SimulationSession>().0.drain_events();
        keys(&mut app, &[KeyCode::Space, KeyCode::KeyM], 500);
        assert!(hud(&mut app).contains("Resume before acting"));
        keys(&mut app, &[KeyCode::Space, KeyCode::KeyM], 0);
        let mut session = app.world_mut().resource_mut::<SimulationSession>();
        assert_eq!(session.0.world().resources.purchases().len(), 1);
        let receipts = session.0.drain_events().into_iter()
            .filter(|e| matches!(e, chronicles_sim::WorldEvent::ResourceOrderApplied(_))).count();
        assert_eq!(receipts, 1);
    }

    #[test]
    fn market_clock_freezes_when_paused_and_restarts_at_the_same_fraction() {
        let mut app = market_app();
        let aru = CharacterId::from(RESIDENTS[0].id);
        keys(&mut app, &[KeyCode::KeyM], 0);
        keys(&mut app, &[KeyCode::KeyC], 250);
        assert!(hud(&mut app).contains("Day clock 00:00 | Needs: comfortable"));
        keys(&mut app, &[KeyCode::Space], 500);
        frame(&mut app, 5000);
        assert_eq!(app.world().resource::<SimulationSession>().0.tick(), 0);
        keys(&mut app, &[KeyCode::Space], 250);
        let engine = &app.world().resource::<SimulationSession>().0;
        assert_eq!(engine.tick(), 1);
        let levels = engine.world().biological_needs(&aru).unwrap();
        assert_eq!((levels.food, levels.water, levels.sleep), (99, 98, 99));
        assert!(hud(&mut app).contains("Day clock 00:12"));
    }

    #[test]
    fn movement_triggers_water_trip_at_threshold_and_food_stays_under_player_control() {
        let mut app = market_app();
        let aru = CharacterId::from(RESIDENTS[0].id);
        keys(&mut app, &[KeyCode::KeyM], 0);
        keys(&mut app, &[KeyCode::KeyC], 0);
        for _ in 0..37 { frame(&mut app, 500); }
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.biological_needs(&aru).unwrap().water, 26);
        assert!(world.spatial_state(&aru).unwrap().need_visit().is_none());
        frame(&mut app, 500);
        let world = app.world().resource::<SimulationSession>().0.world();
        let visit = world.spatial_state(&aru).unwrap().need_visit().unwrap();
        assert_eq!(visit.site.kind, chronicles_core::BiologicalNeedKind::Water);
        assert!(hud(&mut app).contains("Needs: water"));
        for _ in 38..60 { frame(&mut app, 500); }
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.biological_needs(&aru).unwrap().food, 40);
        assert_eq!(world.resources.purchases().len(), 1);
        assert_eq!(world.resources.balance(&aru), Some(5));
        assert!(hud(&mut app).contains("Needs: food"));
    }

    #[test]
    fn one_market_day_matches_at_all_speeds_without_manual_deficits() {
        let run = |speed: u8| {
            let mut app = market_app();
            app.world_mut().resource_mut::<SimulationSpeed>().0 = speed;
            keys(&mut app, &[KeyCode::KeyM], 0);
            keys(&mut app, &[KeyCode::KeyC], 0);
            for _ in 0..needs::MARKET_DAY_TICKS / u32::from(speed) { frame(&mut app, 500); }
            assert!(hud(&mut app).contains("Day clock 00:00"));
            app.world_mut().remove_resource::<SimulationSession>().unwrap().0
        };
        let normal = run(1);
        assert_eq!(normal.date(), GameDate::new(2026, 1, 2).unwrap());
        assert_eq!(normal.tick(), 120);
        let aru = CharacterId::from(RESIDENTS[0].id);
        assert_eq!(normal.world().biological_needs(&aru).unwrap().food, 0);
        for speed in [2, 4] {
            let fast = run(speed);
            assert_eq!(normal.date(), fast.date());
            assert_eq!(normal.tick(), fast.tick());
            assert_eq!(normal.world().biological_needs, fast.world().biological_needs);
            assert_eq!(normal.world().resources, fast.world().resources);
            assert_eq!(normal.world().spatial, fast.world().spatial);
            assert_eq!(normal.world().observations, fast.world().observations);
        }
    }

    fn slot_directory(app: &mut App, name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("chronicles-{}-{name}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        app.world_mut().resource_mut::<save::Slot>().directory = dir.clone();
        dir
    }

    #[test]
    fn disk_resume_during_water_trip_matches_uninterrupted_day_and_payments() {
        let mut original = market_app();
        let dir = slot_directory(&mut original, "water-trip");
        keys(&mut original, &[KeyCode::KeyM], 0);
        keys(&mut original, &[KeyCode::KeyC], 0);
        for _ in 0..38 { frame(&mut original, 500); }
        let aru = CharacterId::from(RESIDENTS[0].id);
        let world = original.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.spatial_state(&aru).unwrap().need_visit().unwrap().site.kind,
            chronicles_core::BiologicalNeedKind::Water);
        keys(&mut original, &[KeyCode::KeyD, KeyCode::KeyQ, KeyCode::KeyB, KeyCode::Tab], 250);
        keys(&mut original, &[KeyCode::F5], 500);
        assert!(hud(&mut original).contains("Saved at tick 38"));

        let mut resumed = market_app();
        resumed.world_mut().resource_mut::<save::Slot>().directory = dir.clone();
        keys(&mut resumed, &[KeyCode::F9, KeyCode::KeyM], 500);
        assert!(hud(&mut resumed).contains("Loaded at tick 38"));
        assert_eq!(resumed.world().resource::<ResidentSelection>().0, 1);
        assert_eq!(resumed.world().resource::<market::Player>().index, 0);
        assert_eq!(resumed.world().resource::<TickAccumulator>().0, 0.25);
        assert_eq!(save::encode(original.world()).unwrap(), save::encode(resumed.world()).unwrap());

        // Finish the fractional tick, then compare all serialized state at
        // each boundary through midnight, not just the visible HUD.
        for tick in 39..=121 {
            let delta = if tick == 39 { 250 } else { 500 };
            frame(&mut original, delta);
            frame(&mut resumed, delta);
            assert_eq!(save::encode(original.world()).unwrap(), save::encode(resumed.world()).unwrap(),
                "diverged at tick {tick}");
        }
        let engine = &resumed.world().resource::<SimulationSession>().0;
        assert_eq!(engine.date(), GameDate::new(2026, 1, 2).unwrap());
        assert_eq!(engine.world().resources.purchases().iter().filter(|p| p.buyer == aru).count(), 1);
        assert_eq!(engine.world().resources.balance(&aru), Some(5));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn paused_save_replaces_slot_and_preserves_controlled_resident() {
        let mut app = market_app();
        let dir = slot_directory(&mut app, "paused");
        keys(&mut app, &[KeyCode::F5], 0);
        keys(&mut app, &[KeyCode::Digit4, KeyCode::Tab, KeyCode::KeyP], 500);
        keys(&mut app, &[KeyCode::Space], 0);
        keys(&mut app, &[KeyCode::F5], 0);
        assert!(hud(&mut app).contains("Saved at tick 4"));
        keys(&mut app, &[KeyCode::Space, KeyCode::Tab, KeyCode::Digit1], 500);
        keys(&mut app, &[KeyCode::F9], 500);
        frame(&mut app, 500);
        let text = hud(&mut app);
        assert!(text.contains("Loaded at tick 4"));
        assert!(text.contains("PAUSED   Speed: 4x"));
        assert!(text.contains("Playing Selena"));
        assert_eq!(app.world().resource::<SimulationSession>().0.tick(), 4);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_corrupt_and_cross_scenario_slots_leave_the_live_world_intact() {
        let mut app = market_app();
        let dir = slot_directory(&mut app, "invalid");
        let original = save::encode(app.world()).unwrap();
        keys(&mut app, &[KeyCode::F9], 500);
        assert!(hud(&mut app).contains("No save yet"));
        let slot = dir.join("market.json");
        let mut version: serde_json::Value = serde_json::from_slice(&original).unwrap();
        version["format"] = serde_json::json!("future");
        let mut damaged: serde_json::Value = serde_json::from_slice(&original).unwrap();
        damaged["payload"] = serde_json::json!("{}");
        for (bytes, error) in [
            (original[..original.len()/2].to_vec(), "Invalid save"),
            (serde_json::to_vec(&version).unwrap(), "Unsupported version"),
            (serde_json::to_vec(&damaged).unwrap(), "Damaged save"),
            (save::encode(controls().world()).unwrap(), "Wrong scenario"),
        ] {
            std::fs::write(&slot, bytes).unwrap();
            keys(&mut app, &[KeyCode::F9], 500);
            assert!(hud(&mut app).contains(error));
            assert_eq!(save::encode(app.world()).unwrap(), original);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_temporary_write_keeps_previous_patrol_slot() {
        let mut app = controls();
        let dir = slot_directory(&mut app, "patrol");
        keys(&mut app, &[KeyCode::F5], 0);
        let slot = dir.join("patrol.json");
        let scratch = slot.with_extension(format!("{}.tmp", std::process::id()));
        let original = std::fs::read(&slot).unwrap();
        std::fs::write(&scratch, b"other writer").unwrap();
        frame(&mut app, 500);
        keys(&mut app, &[KeyCode::F5], 0);
        assert!(hud(&mut app).contains("Save failed"));
        assert_eq!(std::fs::read(&slot).unwrap(), original);
        keys(&mut app, &[KeyCode::F9], 0);
        assert!(hud(&mut app).contains("Loaded at tick 0"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    pub(crate) fn where_is(app: &App, index: usize) -> GroundPoint {
        app.world().resource::<SimulationSession>().0.world()
            .spatial_state(&CharacterId::from(RESIDENTS[index].id)).unwrap().position()
    }

    #[test]
    fn cancelled_market_trip_holds_position_while_neighbors_continue() {
        let mut app = market_app();
        keys(&mut app, &[KeyCode::KeyG], 500);
        assert_eq!(where_is(&app, 0), GroundPoint { x: -3, z: 0 });
        keys(&mut app, &[KeyCode::KeyM], 500);
        assert!(hud(&mut app).contains("Purchase pending"));
        let here = where_is(&app, 0);
        let other = where_is(&app, 1);
        keys(&mut app, &[KeyCode::KeyX], 500);
        for _ in 0..45 { frame(&mut app, 500); }
        assert_eq!(where_is(&app, 0), here);
        assert_ne!(where_is(&app, 1), other);
        let world = app.world().resource::<SimulationSession>().0.world();
        assert!(world.resources.purchases().is_empty());
        assert_eq!(world.resources.balance(&CharacterId::from(RESIDENTS[0].id)), Some(8));
        keys(&mut app, &[KeyCode::KeyL], 500);
        assert_ne!(where_is(&app, 0), here);
    }

    #[test]
    fn pending_purchase_survives_reload_and_settles_once_at_the_stall() {
        let mut app = market_app();
        let dir = slot_directory(&mut app, "market-route");
        keys(&mut app, &[KeyCode::KeyG], 500);
        for _ in 1..12 { frame(&mut app, 500); }
        assert_eq!(where_is(&app, 0), GroundPoint { x: -32, z: -3 });
        keys(&mut app, &[KeyCode::F5], 0);
        let mut restored = market_app();
        restored.world_mut().resource_mut::<save::Slot>().directory = dir.clone();
        keys(&mut restored, &[KeyCode::F9], 500);
        assert!(hud(&mut restored).contains("Loaded at tick 12"));
        for session in [&mut app, &mut restored] {
            for _ in 0..2 { frame(session, 500); }
            assert!(session.world().resource::<SimulationSession>().0.world().resources.purchases().is_empty());
            frame(session, 500);
            assert_eq!(where_is(session, 0), needs::WEST[0].position);
            assert!(hud(session).contains("Market purchase complete"));
            keys(session, &[KeyCode::Digit4], 500);
            let ledger = &session.world().resource::<SimulationSession>().0.world().resources;
            assert_eq!(ledger.purchases().len(), 1);
            assert_eq!(ledger.balance(&CharacterId::from(RESIDENTS[0].id)), Some(5));
            assert_eq!(ledger.carried(&CharacterId::from(RESIDENTS[0].id)).food, 1);
        }
        assert_eq!(save::encode(app.world()).unwrap(), save::encode(restored.world()).unwrap());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn water_and_rest_require_arrival_and_service_can_be_cancelled() {
        let mut app = market_app();
        let aru = CharacterId::from(RESIDENTS[0].id);
        let source = needs::EAST[1].position;
        keys(&mut app, &[KeyCode::KeyI], 0);
        for _ in 0..14 { frame(&mut app, 500); }
        assert_eq!(where_is(&app, 0), source);
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.resources.stock(source).water, 2);
        keys(&mut app, &[KeyCode::KeyX], 500);
        assert_eq!(app.world().resource::<SimulationSession>().0.world().resources.stock(source).water, 2);
        keys(&mut app, &[KeyCode::KeyI], 500);
        frame(&mut app, 500);
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.biological_needs(&aru).unwrap().water, 100);
        assert_eq!(world.resources.carried(&aru).water, 1);
        assert_eq!(world.resources.stock(source).water, 0);
        frame(&mut app, 500);
        keys(&mut app, &[KeyCode::KeyU], 0);
        assert_eq!(app.world().resource::<SimulationSession>().0.world().resources.carried(&aru).water, 0);
        keys(&mut app, &[KeyCode::KeyO], 0);
        for _ in 0..30 {
            frame(&mut app, 500);
            if app.world().resource::<market::Player>().trip == travel::Trip::Hold { break; }
        }
        assert_eq!(where_is(&app, 0), needs::EAST[2].position);
        assert_eq!(app.world().resource::<SimulationSession>().0.world().biological_needs(&aru).unwrap().sleep, 100);
        assert!(hud(&mut app).contains("Rested"));
    }

    #[test]
    fn transfer_releases_manual_route_and_does_not_assign_the_old_purchase_to_sena() {
        let mut app = market_app();
        keys(&mut app, &[KeyCode::KeyG], 500);
        keys(&mut app, &[KeyCode::Tab, KeyCode::KeyP], 0);
        assert_eq!(app.world().resource::<market::Player>().index, 1);
        assert_eq!(app.world().resource::<market::Player>().trip, travel::Trip::Auto);
        for _ in 0..19 { frame(&mut app, 500); }
        let world = app.world().resource::<SimulationSession>().0.world();
        // Arthur's normal student policy can buy autonomously, but the
        // former pending trip cannot charge Selena or purchase twice.
        assert_eq!(world.resources.purchases().len(), 1);
        assert_eq!(world.resources.purchases()[0].buyer, CharacterId::from(RESIDENTS[0].id));
        assert_eq!(world.resources.balance(&CharacterId::from(RESIDENTS[1].id)), Some(3));
    }

    #[test]
    fn paused_travel_and_inspection_cannot_redirect_the_actor() {
        let mut app = market_app();
        keys(&mut app, &[KeyCode::KeyG], 500);
        let at = where_is(&app, 0);
        keys(&mut app, &[KeyCode::Space, KeyCode::KeyO], 500);
        assert_eq!(where_is(&app, 0), at);
        keys(&mut app, &[KeyCode::Space, KeyCode::Tab, KeyCode::KeyX], 0);
        assert!(matches!(app.world().resource::<market::Player>().trip, travel::Trip::Market { .. }));
        keys(&mut app, &[KeyCode::Digit4], 2000);
        assert_eq!(where_is(&app, 0), needs::WEST[0].position);
        assert_eq!(app.world().resource::<SimulationSession>().0.world().resources.purchases().len(), 1);
    }

    pub(crate) fn direct_app() -> App {
        // A preview can run on its own, before any other test has created
        // the worker pool used by parallel cloth and portrait updates.
        bevy::tasks::ComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let mut app = controls();
        let mut engine = preview_engine(true);
        let player = direct::initialize(&mut engine);
        app.insert_resource(SimulationSession(engine)).insert_resource(player)
            .init_resource::<direct::Control>();
        app
    }

    #[test]
    fn direct_character_stops_on_release_and_inspection_never_switches_actor() {
        let mut app = direct_app();
        keys(&mut app, &[KeyCode::Tab, KeyCode::KeyP, KeyCode::KeyD], 500);
        assert_eq!(where_is(&app, 0), GroundPoint { x: 10, z: 0 });
        assert_eq!(app.world().resource::<market::Player>().index, 0);
        assert_eq!(app.world().resource::<ResidentSelection>().0, 1);
        assert_eq!(app.world().resource::<CameraRig>().target, Vec3::X);
        let neighbor = where_is(&app, 1);
        keys(&mut app, &[KeyCode::KeyG, KeyCode::KeyM, KeyCode::KeyL], 500);
        assert_ne!(neighbor, where_is(&app, 1));
        assert_eq!(where_is(&app, 0), GroundPoint { x: 10, z: 0 });
        assert!(app.world().resource::<SimulationSession>().0.world().resources.purchases().is_empty());
        keys(&mut app, &[KeyCode::Space, KeyCode::KeyS], 1000);
        assert_eq!(where_is(&app, 0), GroundPoint { x: 10, z: 0 });
        assert!(hud(&mut app).contains("Playing Arthur"));
    }

    #[test]
    fn direct_collision_checks_each_cell_and_world_edges_at_high_speed() {
        let mut app = direct_app();
        keys(&mut app, &[KeyCode::KeyW, KeyCode::Digit4], 2000);
        assert_eq!(where_is(&app, 0), GroundPoint { x: 0, z: -20 });
        keys(&mut app, &[KeyCode::KeyW, KeyCode::KeyD], 500);
        assert_eq!(where_is(&app, 0), GroundPoint { x: 0, z: -20 });
        keys(&mut app, &[KeyCode::KeyD], 600);
        keys(&mut app, &[KeyCode::KeyW], 70000);
        let at=where_is(&app,0);
        assert_eq!(at.x,12);
        assert!(at.z < -terrain::LIMIT && at.z >= -1420, "unexpected position {at:?}");
        if at.z > -1419 {
            // The seeded forest outside the basin can stop an ordinary walker.
            let c=app.world().resource::<direct::Control>();
            assert!(c.sites.iter().any(|tree|
                (tree.x-at.x).abs()<=5 && tree.z==at.z-6 && !c.removed.contains(tree)
            ),"no trunk at the stopping point {at:?}");
            keys(&mut app,&[KeyCode::KeyW],500);
            assert_eq!(where_is(&app,0),at);
        }
    }

    /// Who has left the land round the town can walk back in on every side.
    #[test]
    fn the_town_can_be_entered_from_every_side() {
        let mut app = direct_app();
        let me = direct::actor(0);
        let wide = planet::bounds();
        let mut ways = [0; 4];
        for (side, ways) in ways.iter_mut().enumerate() {
            for k in -12..=12 {
                let (out, along) = (terrain::LIMIT + 1, k * 100 + 3);
                let (at, by) = match side {
                    0 => ((-out, along), Vec2::X),
                    1 => ((out, along), Vec2::NEG_X),
                    2 => ((along, -out), Vec2::Y),
                    _ => ((along, out), Vec2::NEG_Y),
                };
                let from = GroundPoint { x: at.0, z: at.1 };
                for by in [by, by + 0.8 * by.perp()] {
                    let on = |p: GroundPoint| p.x.abs().max(p.z.abs()) <= terrain::LIMIT;
                    app.world_mut().resource_scope(|w, mut c: Mut<direct::Control>| {
                        let engine = &mut w.resource_mut::<SimulationSession>().0;
                        engine.relocate_debug(&me, from, &wide).unwrap();
                        c.off = Vec2::ZERO;
                        c.roam(0, engine, by * 3.);
                    });
                    let p = where_is(&app, 0);
                    let c = app.world().resource::<direct::Control>();
                    if on(p) && !c.on_sea(p) {
                        assert!(c.area.open(p), "through something at {p:?}");
                        *ways += 1;
                    }
                }
            }
        }
        // Water and cliffs may be in the way here and there, and a coast
        // takes up a whole side.
        println!("ways in: {ways:?}");
        assert!(ways.iter().filter(|n| **n > 12).count() >= 3, "{ways:?}");
    }

    #[test]
    fn fixed_motor_matches_split_frames_and_diagonal_speed_is_normalized() {
        let mut a = direct_app();
        let mut b = direct_app();
        keys(&mut a, &[KeyCode::KeyD, KeyCode::KeyS], 1000);
        for _ in 0..100 { keys(&mut b, &[KeyCode::KeyD, KeyCode::KeyS], 10); }
        assert_eq!(where_is(&a, 0), GroundPoint { x: 14, z: 14 });
        assert_eq!(where_is(&a, 0), where_is(&b, 0));
        keys(&mut b, &[KeyCode::KeyA, KeyCode::KeyD], 500);
        assert_eq!(where_is(&a, 0), where_is(&b, 0));
    }

    #[test]
    fn direct_interactions_require_location_and_do_not_drive_the_character() {
        let mut app = direct_app();
        keys(&mut app, &[KeyCode::KeyE], 0);
        assert!(hud(&mut app).contains("Move closer"));
        keys(&mut app, &[KeyCode::KeyA], 1600);
        keys(&mut app, &[KeyCode::KeyW], 600);
        assert_eq!(where_is(&app, 0), needs::WEST[0].position);
        keys(&mut app, &[KeyCode::KeyE], 0);
        assert!(hud(&mut app).contains("Bought one portion"));
        keys(&mut app, &[KeyCode::KeyC], 0);
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.resources.balance(&direct::actor(0)), Some(5));
        assert_eq!(world.resources.purchases().len(), 1);
        assert_eq!(world.biological_needs(&direct::actor(0)).unwrap().food, 100);
        keys(&mut app, &[KeyCode::KeyW], 500);
        assert_eq!(where_is(&app, 0).z, -13);
    }

    #[test]
    fn drink_and_rest_apply_at_the_nearby_facility_only() {
        let mut app = direct_app();
        keys(&mut app, &[KeyCode::KeyD], 1500);
        keys(&mut app, &[KeyCode::KeyW], 600);
        keys(&mut app, &[KeyCode::KeyE], 0);
        let world = app.world().resource::<SimulationSession>().0.world();
        assert_eq!(world.biological_needs(&direct::actor(0)).unwrap().water, 100);
        assert_eq!(world.resources.stock(needs::EAST[1].position).water, 1);
        keys(&mut app, &[KeyCode::KeyE], 0);
        assert_eq!(app.world().resource::<SimulationSession>().0.world()
            .resources.stock(needs::EAST[1].position).water, 1);
        keys(&mut app, &[KeyCode::KeyA], 500);
        keys(&mut app, &[KeyCode::KeyS], 1900);
        keys(&mut app, &[KeyCode::KeyD], 1100);
        assert_eq!(where_is(&app, 0), needs::EAST[2].position);
        keys(&mut app, &[KeyCode::KeyE], 0);
        assert_eq!(app.world().resource::<SimulationSession>().0.world()
            .biological_needs(&direct::actor(0)).unwrap().sleep, 100);
    }

    #[test]
    fn direct_save_preserves_fractional_step_and_pending_water_charge() {
        let mut a = direct_app();
        let dir = slot_directory(&mut a, "direct");
        keys(&mut a, &[KeyCode::KeyD], 125);
        keys(&mut a, &[KeyCode::F5], 0);
        assert!(dir.join("player.json").is_file());
        assert!(!dir.join("market.json").exists());
        let mut b = direct_app();
        b.world_mut().resource_mut::<save::Slot>().directory = dir.clone();
        keys(&mut b, &[KeyCode::F9], 500);
        assert!(hud(&mut b).contains("Loaded at tick 0"));
        for app in [&mut a, &mut b] {
            keys(app, &[KeyCode::KeyD], 25);
            assert_eq!(where_is(app, 0).x, 3);
            frame(app, 350);
            assert_eq!(app.world().resource::<SimulationSession>().0.world()
                .biological_needs(&direct::actor(0)).unwrap().water, 98);
        }
        assert_eq!(save::encode(a.world()).unwrap(), save::encode(b.world()).unwrap());
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn confirm_player(app: &mut App) {
        keys(app, &[KeyCode::KeyP], 0);
        keys(app, &[KeyCode::Enter], 0);
    }

    fn death(app: &mut App, index: usize) {
        app.world_mut().resource_mut::<SimulationSession>().0
            .execute(SimulationCommand::KillCharacter(direct::actor(index))).unwrap();
    }

    #[test]
    fn inspection_cancellation_and_reselection_preserve_eligibility() {
        let mut app = direct_app();
        confirm_player(&mut app);
        keys(&mut app, &[KeyCode::Tab], 0);
        keys(&mut app, &[KeyCode::KeyP], 0);
        assert!(hud(&mut app).contains("Switch disables achievements"));
        keys(&mut app, &[KeyCode::Escape], 0);
        keys(&mut app, &[KeyCode::Enter], 0);
        keys(&mut app, &[KeyCode::KeyP], 0);
        keys(&mut app, &[KeyCode::Tab], 0);
        keys(&mut app, &[KeyCode::Enter], 0);
        assert!(hud(&mut app).contains("Playing Arthur"));
        assert!(hud(&mut app).contains("Achievements ON"));
    }

    #[test]
    fn voluntary_switch_moves_only_the_new_player_and_survives_reload() {
        let mut app = direct_app();
        let dir = slot_directory(&mut app, "identity");
        keys(&mut app, &[KeyCode::Tab], 0);
        confirm_player(&mut app);
        assert!(hud(&mut app).contains("Playing Selena"));
        assert!(hud(&mut app).contains("Coins 3"));
        keys(&mut app, &[KeyCode::KeyD], 250);
        assert_eq!(where_is(&app, 1), GroundPoint { x: 25, z: 8 });
        assert_eq!(where_is(&app, 0), RESIDENTS[0].position);
        keys(&mut app, &[KeyCode::Tab], 0);
        keys(&mut app, &[KeyCode::F5], 0);
        let mut other = direct_app();
        other.world_mut().resource_mut::<save::Slot>().directory = dir.clone();
        keys(&mut other, &[KeyCode::F9], 0);
        assert!(hud(&mut other).contains("Playing Selena"));
        assert!(hud(&mut other).contains("Inspect Luna"));
        assert!(hud(&mut other).contains("Achievements OFF"));
        assert_eq!(where_is(&app, 1), where_is(&other, 1));
        keys(&mut other, &[KeyCode::Tab], 0);
        confirm_player(&mut other);
        assert!(hud(&mut other).contains("Playing Arthur"));
        assert!(hud(&mut other).contains("Achievements OFF"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn death_requires_a_living_descendant_when_available() {
        let mut app = direct_app();
        app.world_mut().resource_mut::<SimulationSession>().0.execute(
            SimulationCommand::RecordParentage { parent: direct::actor(0), child: direct::actor(1),
                kind: chronicles_core::KinshipKind::Biological }).unwrap();
        death(&mut app, 0);
        app.world_mut().resource_mut::<ResidentSelection>().0 = 2;
        confirm_player(&mut app);
        assert!(hud(&mut app).contains("Choose a living descendant"));
        app.world_mut().resource_mut::<ResidentSelection>().0 = 1;
        confirm_player(&mut app);
        assert!(hud(&mut app).contains("Playing Selena"));
        assert!(hud(&mut app).contains("Achievements ON"));
        assert_eq!(app.world().resource::<direct::Control>().history.last, identity::Transition::Descendant);
    }

    #[test]
    fn death_without_heir_preserves_prior_eligibility_and_rejects_dead_targets() {
        for switched in [false, true] {
            let mut app = direct_app();
            if switched {
                keys(&mut app, &[KeyCode::Tab], 0);
                confirm_player(&mut app);
            }
            death(&mut app, usize::from(switched));
            keys(&mut app, &[KeyCode::Tab], 0);
            confirm_player(&mut app);
            let h = app.world().resource::<direct::Control>().history;
            assert_eq!(h.last, identity::Transition::NoLivingDescendant);
            assert_eq!(h.disabled, switched);
            app.world_mut().resource_mut::<ResidentSelection>().0 = usize::from(switched);
            confirm_player(&mut app);
            assert!(hud(&mut app).contains("Choose a living resident"));
            assert_eq!(app.world().resource::<direct::Control>().history.disabled, switched);
        }
    }

    #[test]
    fn grandson_through_deceased_child_can_continue_and_reload() {
        let mut app = direct_app();
        let dir = slot_directory(&mut app, "descendant");
        // Luna -> Arthur -> Selena. Start by switching voluntarily to Luna.
        app.world_mut().resource_mut::<ResidentSelection>().0 = 2;
        confirm_player(&mut app);
        for (parent, child) in [(2, 0), (0, 1)] {
            app.world_mut().resource_mut::<SimulationSession>().0.execute(
                SimulationCommand::RecordParentage { parent: direct::actor(parent), child: direct::actor(child),
                    kind: chronicles_core::KinshipKind::Biological }).unwrap();
        }
        death(&mut app, 0);
        death(&mut app, 2);
        app.world_mut().resource_mut::<ResidentSelection>().0 = 1;
        confirm_player(&mut app);
        keys(&mut app, &[KeyCode::F5], 0);
        let mut restored = direct_app();
        restored.world_mut().resource_mut::<save::Slot>().directory = dir.clone();
        keys(&mut restored, &[KeyCode::F9], 0);
        assert!(hud(&mut restored).contains("Playing Selena"));
        let history = restored.world().resource::<direct::Control>().history;
        assert_eq!(history.last, identity::Transition::Descendant);
        assert!(history.disabled);
        let engine = &restored.world().resource::<SimulationSession>().0;
        assert!(!identity::alive(engine, &direct::actor(2)));
        assert_eq!(engine.world().children_of(&direct::actor(0)).unwrap()[0].child, direct::actor(1));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn temporary_views_restore_iso_zoom_without_transferring_control() {
        let mut app=direct_app();
        let iso=|app:&mut App| {
            let world=app.world_mut();
            let (t,p)=world.query_filtered::<(&Transform,&Projection),With<Camera3d>>().single(world).unwrap();
            assert!(matches!(p,Projection::Orthographic(_)));
            *t
        };
        keys(&mut app,&[KeyCode::KeyQ],150);
        let original=iso(&mut app);
        let saved=save::encode(app.world()).unwrap();
        keys(&mut app,&[KeyCode::KeyT,KeyCode::ArrowRight],0);
        assert!(hud(&mut app).contains("Third person"));
        let world=app.world_mut();
        assert!(matches!(world.query_filtered::<&Projection,With<Camera3d>>().single(world).unwrap(),Projection::Perspective(_)));
        keys(&mut app,&[KeyCode::KeyI],0);
        assert!(hud(&mut app).contains("Portrait"));
        keys(&mut app,&[],0);
        assert_eq!(original,iso(&mut app));
        assert_eq!(saved,save::encode(app.world()).unwrap());
    }

    #[test]
    fn preview_builds_articulated_figures_once_and_follows_the_inspected_face() {
        let mut app=direct_app();
        app.init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().init_resource::<Assets<StandardMaterial>>();
        keys(&mut app,&[],0);
        let world=app.world_mut();
        assert_eq!(world.resource::<Assets<Image>>().len(),4+build::signs());
        assert_eq!(world.query::<&figure::Pose>().iter(world).count(),3);
        // Seven meshes per resident (including the welded skin), excluding hidden blueprint ghosts, village site props, and timber props.
        assert_eq!(world.query_filtered::<&Mesh3d,(Without<build::GhostVisual>, Without<needs::VillageSiteProp>, Without<timber::TimberVisual>)>().iter(world).count(),21);
        keys(&mut app,&[KeyCode::Tab,KeyCode::KeyI],0);
        let world=app.world_mut();
        let t=world.query_filtered::<&Transform,With<Camera3d>>().single(world).unwrap();
        assert!((t.translation.x-2.0).abs()<0.001);
        assert_eq!(world.resource::<market::Player>().index,0);
        assert_eq!(world.query_filtered::<&Mesh3d,(Without<build::GhostVisual>, Without<needs::VillageSiteProp>, Without<timber::TimberVisual>)>().iter(world).count(),21);
        let visible=|app:&mut App| {
            let world=app.world_mut();
            world.query_filtered::<&Visibility,With<figure::Pose>>().iter(world)
                .filter(|v| **v!=Visibility::Hidden).count()
        };
        let camera_layers=|app:&mut App| {
            let world=app.world_mut();
            world.query_filtered::<&RenderLayers,With<Camera3d>>().single(world).unwrap().clone()
        };
        assert_eq!(visible(&mut app),1);
        assert_eq!(camera_layers(&mut app),RenderLayers::layer(1));
        keys(&mut app,&[],0);
        assert_eq!(visible(&mut app),3);
        assert_eq!(camera_layers(&mut app),RenderLayers::layer(0));
    }

    #[test]
    fn inspecting_the_stride_is_reversible_and_does_not_advance_a_paused_save() {
        let mut app=direct_app();
        keys(&mut app,&[KeyCode::Space],0);
        let before=save::encode(app.world()).unwrap();
        for frame in 0..=24 {
            keys(&mut app,&[KeyCode::KeyI,KeyCode::ShiftLeft,KeyCode::Period],50);
            assert_eq!(app.world().resource::<viewpoint::View>().study(),Some((frame%24) as f32/24.));
        }
        keys(&mut app,&[KeyCode::KeyI,KeyCode::ShiftLeft,KeyCode::KeyG],100);
        assert!(app.world().resource::<viewpoint::View>().study().unwrap()>0.);
        keys(&mut app,&[],50);
        assert_eq!(app.world().resource::<viewpoint::View>().study(),None);
        assert_eq!(before,save::encode(app.world()).unwrap());
    }

    #[test]
    fn rendered_center_and_camera_share_one_path() {
        for dt in [8,16,33] {
            let mut a=direct_app();
            a.init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().init_resource::<Assets<StandardMaterial>>();
            keys(&mut a,&[],0);
            // A figure gathers pace and then goes evenly, whatever the frames.
            let (mut prev,mut last)=(0.,0.);
            for i in 0..(1800/dt) {
                keys(&mut a,&[KeyCode::KeyD],dt);
                let world=a.world_mut();
                let center=world.query_filtered::<&Transform,With<Camera3d>>().single(world).unwrap().translation-Vec3::splat(19.)-Vec3::Y*0.72;
                let root=world.query::<(&ResidentVisual,&Transform)>().iter(world).find(|(r,_)|r.0==direct::actor(0)).unwrap().1;
                assert!(center.distance(root.translation)<0.0001);
                let by=center.x-prev;
                if i*dt>1200 {assert!((by-0.002*dt as f32).abs()<0.002);}
                else {assert!(i<2 || (-0.001..0.0026*dt as f32+0.002).contains(&by) && by>last-0.004);}
                (prev,last)=(center.x,by);
            }
        }
    }

    #[test]
    fn studio_edits_survive_a_slot_round_trip() {
        let mut a=direct_app();
        a.init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().init_resource::<Assets<StandardMaterial>>();
        let dir=slot_directory(&mut a,"studio");
        keys(&mut a,&[KeyCode::F2],0);
        keys(&mut a,&[KeyCode::ArrowRight],0);
        let edited=a.world().resource::<studio::Edits>().clone();
        assert_eq!(edited.0.len(),1);
        keys(&mut a,&[KeyCode::F5],0);
        keys(&mut a,&[KeyCode::Home],0);
        assert!(a.world().resource::<studio::Edits>().0.is_empty());
        keys(&mut a,&[KeyCode::F9],0);
        assert!(edited==*a.world().resource::<studio::Edits>());
        let _=std::fs::remove_dir_all(dir);
    }

    #[test]
    fn anatomy_is_local_to_one_studio_session() {
        let mut app=direct_app();
        let folk=folk::Folk::new(&app.world().resource::<SimulationSession>().0);
        app.insert_resource(folk);
        app.init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().init_resource::<Assets<StandardMaterial>>();
        keys(&mut app,&[KeyCode::F2],0);
        let saved=save::encode(app.world()).unwrap();
        let count=|app:&mut App|{
            let world=app.world_mut();
            world.query::<&figure::Part>().iter(world).filter(|p|matches!(p,figure::Part::Waist)).count()
        };
        assert_eq!(count(&mut app),3);
        for selected in [0,1,2] {
            keys(&mut app,&[KeyCode::KeyU],0);
            assert_eq!(app.world().resource::<studio::Editor>().study(selected),Some(direct::actor(selected)));
            assert_eq!(count(&mut app),2);
            if selected==0 {assert_eq!(saved,save::encode(app.world()).unwrap());}
            keys(&mut app,&[if selected==2 {KeyCode::F2}else{KeyCode::Tab}],0);
            assert_eq!(count(&mut app),3);
        }
    }

    #[test]
    fn studio_can_isolate_the_face_and_preview_emotions_without_editing_a_save() {
        let mut app=direct_app();
        app.init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().init_resource::<Assets<StandardMaterial>>();
        keys(&mut app,&[KeyCode::Space],0);
        keys(&mut app,&[KeyCode::F2],0);
        let before=save::encode(app.world()).unwrap();
        let hair=|app:&mut App|{
            let world=app.world_mut();
            world.query::<(&figure::Part,&Visibility)>().iter(world)
                .filter(|(part,vis)| matches!(part,figure::Part::Hair|figure::Part::Locks) && **vis==Visibility::Hidden)
                .count()
        };
        keys(&mut app,&[KeyCode::KeyV,KeyCode::KeyE],100);
        assert_eq!(hair(&mut app),6);
        let mood=|app:&mut App|{
            let world=app.world_mut();
            world.query::<&figure::Pose>().iter(world).next().unwrap().direction.mood
        };
        assert_ne!(mood(&mut app),figure::face::Expression::default());
        assert_eq!(before,save::encode(app.world()).unwrap());
        keys(&mut app,&[KeyCode::F2],100);
        assert_eq!(hair(&mut app),0);
        assert_eq!(mood(&mut app),figure::face::Expression::default());
    }

    #[test]
    fn manual_blink_is_reversible_in_the_paused_studio() {
        let mut app=direct_app();
        app.init_resource::<Assets<Image>>().init_resource::<Assets<Mesh>>().init_resource::<Assets<StandardMaterial>>();
        keys(&mut app,&[KeyCode::Space],0);
        keys(&mut app,&[KeyCode::F2],0);
        let before=save::encode(app.world()).unwrap();
        for (input,steps,expected) in [(vec![KeyCode::KeyB],1,12),(vec![],3,0)] {
            for _ in 0..steps {
                keys(&mut app,&input,100);
            }
            let world=app.world_mut();
            let levels=world.query::<&figure::Lids>().iter(world).map(|l|l.0).collect::<Vec<_>>();
            assert_eq!(levels,vec![expected;3]);
            assert_eq!(before,save::encode(world).unwrap());
        }
    }

    #[test]
    fn saved_crossing_restores_the_same_chunk_and_floor() {
        let mut app=direct_app();
        let dir=slot_directory(&mut app,"terrain");
        keys(&mut app,&[KeyCode::KeyD],9500);
        let at=where_is(&app,0);
        assert_eq!(at,GroundPoint{x:190,z:0});
        let sample=|p:GroundPoint|{
            let (x,z)=(scene_units(p.x),scene_units(p.z));
            (terrain::chunk(x,z),terrain::land().height(x,z))
        };
        let before=sample(at);
        assert_eq!(before.0,(1,0));
        keys(&mut app,&[KeyCode::KeyR],0);
        assert!(hud(&mut app).contains("Path paved"));
        keys(&mut app,&[KeyCode::F5],0);
        keys(&mut app,&[KeyCode::KeyR],0);
        assert!(app.world().resource::<direct::Control>().paving.0.is_empty());
        keys(&mut app,&[KeyCode::KeyA],3000);
        assert_ne!(sample(where_is(&app,0)),before);
        keys(&mut app,&[KeyCode::F9],0);
        assert_eq!(where_is(&app,0),at);
        assert_eq!(sample(at),before);
        assert!(app.world().resource::<direct::Control>().paving.0.contains(&(19,0)));
        let _=std::fs::remove_dir_all(dir);
    }

    #[test]
    fn earthworks_roundtrip_and_undo_at_chunk_seam() {
        let mut app=direct_app();
        let dir=slot_directory(&mut app,"earth");
        keys(&mut app,&[KeyCode::KeyD],7000);
        assert_eq!(where_is(&app,0).x,140);
        keys(&mut app,&[KeyCode::F4],0);
        let before=app.world().resource::<direct::Control>().earth.clone();
        keys(&mut app,&[KeyCode::KeyE],0);
        let earth=|app:&App|app.world().resource::<direct::Control>().earth.clone();
        assert_eq!(earth(&app).steps(16,0),-1);
        keys(&mut app,&[KeyCode::F5],0);
        keys(&mut app,&[KeyCode::KeyR],0);
        assert_eq!(earth(&app),before);
        keys(&mut app,&[KeyCode::F9],0);
        assert_eq!(earth(&app).steps(16,0),-1);
        assert_eq!(earth(&app).soil(),1);
        let _=std::fs::remove_dir_all(dir);
    }

    #[test]
    fn full_play_day_has_3600_seconds_and_preserves_calendar_phase() {
        let mut sim=preview_engine(true);
        for _ in 0..30 {sim.advance();}
        sim.rescale_day(DAY).unwrap();
        assert_eq!(daylight::Day::sample(sim.tick(),sim.ticks_per_day(),0.).hour,6.);
        assert_eq!(DAY as f32*TICK_SECONDS,3600.);
        let start=sim.date();
        for _ in sim.tick()..u64::from(DAY)-1 {sim.advance();}
        assert_eq!(sim.date(),start);
        sim.advance();
        assert_ne!(sim.date(),start);
    }

    #[test]
    fn expedition_keeps_decimetres_on_save_and_resets_debug_speed() {
        let mut app=direct_app();
        let dir=slot_directory(&mut app,"expedition");
        for _ in 0..6 {keys(&mut app,&[KeyCode::PageUp],0);}
        keys(&mut app,&[KeyCode::KeyD],500);
        let p=where_is(&app,0);
        assert_eq!(p.x,10_000_000);
        assert_eq!(app.world().resource::<direct::Control>().origin,planet::origin(p));
        keys(&mut app,&[KeyCode::F5],0);
        keys(&mut app,&[KeyCode::Home],0);
        assert_eq!(where_is(&app,0),RESIDENTS[0].position);
        keys(&mut app,&[KeyCode::F9],0);
        assert_eq!(where_is(&app,0),p);
        assert_eq!(app.world().resource::<direct::Control>().fast,0);
        keys(&mut app,&[KeyCode::KeyD],50);
        assert_eq!(where_is(&app,0).x,p.x+1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Mountains are land like any other: whoever walks on gets over them.
    #[test]
    fn one_can_climb_the_mountains_of_a_new_world() {
        let of=|k:usize|realm::begin(70+k as u64*37,None,Some(realm::Belt::ALL[k]));
        for k in 0..5 {
            terrain::elsewhere(Some(of(k)));
            let g=planet::continents::Globe::new(terrain::land());
            // The steepest side of the range behind the first town.
            let in_=|r:i32|IVec2::new((-g.coast[0]*r as f32) as i32,(-g.coast[1]*r as f32) as i32);
            let high=|r:i32|{let p=in_(r);planet::site(p.x,p.y).bed};
            let from=(3000..13_000).step_by(40).max_by(|a,b|(high(a+160)-high(*a)).total_cmp(&(high(b+160)-high(*b)))).unwrap();
            assert!(high(from+160)-high(from)>50.,"{k}: only {} m",high(from+160)-high(from));
            let mut sim=preview_engine(true);
            direct::initialize(&mut sim);
            let mut c=direct::Control::default();
            let start=GroundPoint{x:in_(from).x*10,z:in_(from).y*10};
            let who=direct::actor(0);
            sim.relocate_debug(&who,start,&planet::bounds()).unwrap();
            c.origin=planet::origin(start);
            let mut last=high(from);
            for _ in 0..160 {
                let way=Vec2::new(-g.coast[0],-g.coast[1]);
                c.roam(0,&mut sim,way*10.);
                let p=sim.world().spatial_state(&who).unwrap().position();
                let h=planet::site(p.x.div_euclid(10),p.z.div_euclid(10)).bed;
                assert!((h-last).abs()<3.,"{k}: a cliff of {} m",h-last);
                last=h;
            }
            assert!(last-high(from)>25.,"{k}: got {} m up",last-high(from));
        }
        terrain::elsewhere(None);
    }

    #[test]
    fn cylindrical_world_allows_a_complete_east_and_west_lap() {
        let mut sim=preview_engine(true);
        direct::initialize(&mut sim);
        let mut c=direct::Control::default();
        // Isolate the world from the two service stalls at the origin.
        c.area=terrain::land().area(vec![],&c.removed,&c.earth,Some(&c.water));
        for x in [-1,1] {
            c.direction=GroundPoint{x,z:0};
            let start=GroundPoint{x:x*(planet::EAST-10),z:0};
            sim.relocate_debug(&direct::actor(0),start,&planet::bounds()).unwrap();
            c.walk(0,&mut sim,1.);
            let at=sim.world().spatial_state(&direct::actor(0)).unwrap().position();
            assert_eq!(at.x,-start.x);
            assert_eq!(planet::destination(at,c.direction,i64::from(planet::WIDTH)*10-20),start);
        }
        for z in -128..=128 {
            assert_eq!(planet::site(-planet::WIDTH/2,z).bed,planet::site(planet::WIDTH/2,z).bed);
        }
    }

    #[test]
    fn world_weather_buttons_survive_load_and_pause_freezes_water() {
        let mut app=direct_app();
        let dir=slot_directory(&mut app,"cyclone");
        keys(&mut app,&[KeyCode::F12],0);
        frame(&mut app,0);
        keys(&mut app,&[KeyCode::F12],0);
        let snapshot=|a:&App|a.world().resource::<direct::Control>().water.clone();
        assert_eq!(snapshot(&app).mode,weather::Pattern::Cyclone);
        frame(&mut app,35000);
        let storm=snapshot(&app);
        assert!(storm.forest.toppled().count()>0 && storm.valid());
        keys(&mut app,&[KeyCode::F5],0);
        keys(&mut app,&[KeyCode::F12],0);
        assert_eq!(snapshot(&app).mode,weather::Pattern::Drought);
        keys(&mut app,&[KeyCode::F9],0);
        assert_eq!(snapshot(&app),storm);
        keys(&mut app,&[KeyCode::Space],1000);
        assert_eq!(snapshot(&app),storm);
        let _=std::fs::remove_dir_all(dir);
    }

    #[test]
    fn river_reaches_preview_plot_and_retains_its_balance_after_load() {
        let mut app=direct_app();
        let dir=slot_directory(&mut app,"irrigation");
        app.world_mut().resource_mut::<direct::Control>().irrigation_preview();
        frame(&mut app,12000);
        let snapshot=app.world().resource::<direct::Control>().water.clone();
        assert!(snapshot.field(14,-2).unwrap()>0);
        assert!(snapshot.valid());
        keys(&mut app,&[KeyCode::F5],0);
        frame(&mut app,1500);
        keys(&mut app,&[KeyCode::F9],0);
        assert_eq!(snapshot,app.world().resource::<direct::Control>().water);
        let _=std::fs::remove_dir_all(dir);
    }

    fn harvest_bag(app:&App,index:usize)->chronicles_core::harvest::Materials {
        app.world().resource::<SimulationSession>().0.world().harvest.carried(&direct::actor(index))
    }

    #[test]
    fn walk_to_rock_cancel_then_break_and_reload_on_cleared_cell() {
        use KeyCode::*;
        let mut a=direct_app();
        let dir=slot_directory(&mut a,"rock");
        keys(&mut a,&[KeyD],2800);
        keys(&mut a,&[KeyS],7500);
        let rock=GroundPoint{x:56,z:138};
        assert!(hud(&mut a).contains("Break rock"));
        assert!(!a.world().resource::<direct::Control>().area.open(rock));
        keys(&mut a,&[KeyE],600);
        keys(&mut a,&[],50);
        keys(&mut a,&[KeyE],400);
        assert_eq!(harvest_bag(&a,0).stone,0);
        keys(&mut a,&[KeyE],510);
        assert_eq!(harvest_bag(&a,0).stone,2);
        assert_eq!(harvest_bag(&a,1).stone,0);
        assert!(a.world().resource::<direct::Control>().area.open(rock));
        keys(&mut a,&[KeyE],1500);
        assert_eq!(harvest_bag(&a,0).stone,2);
        let steps=rock.z-where_is(&a,0).z;
        keys(&mut a,&[KeyS],steps as u64*50);
        assert_eq!(where_is(&a,0),rock);
        keys(&mut a,&[F5],0);
        let mut b=direct_app();
        b.world_mut().resource_mut::<save::Slot>().directory=dir.clone();
        keys(&mut b,&[F9],0);
        assert_eq!(where_is(&b,0),rock);
        assert_eq!(harvest_bag(&b,0).stone,2);
        assert!(b.world().resource::<direct::Control>().area.open(rock));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn chop_tree_after_walking_around_well_then_restore_an_earlier_save() {
        use KeyCode::*;
        let mut a=direct_app();
        let dir=slot_directory(&mut a,"tree");
        keys(&mut a,&[KeyW],550);
        keys(&mut a,&[KeyA],6550);
        keys(&mut a,&[KeyS],1250);
        let tree=GroundPoint{x:-127,z:26};
        assert_eq!(where_is(&a,0),GroundPoint{x:-131,z:14});
        assert!(hud(&mut a).contains("Need an axe"));
        // Bare hands get no wood from a tree that stands.
        keys(&mut a,&[KeyE],2400);
        assert_eq!(harvest_bag(&a,0).wood,0);
        assert!(!a.world().resource::<direct::Control>().area.open(tree));
        keys(&mut a,&[F5],0);
        {
            let node=chronicles_core::harvest::NodeId {
                seed:terrain::land().0,x:tree.x,z:tree.z,source:chronicles_core::harvest::Source::Tree};
            let sites=a.world().resource::<direct::Control>().sites.clone();
            let engine=&mut a.world_mut().resource_mut::<SimulationSession>().0;
            engine.gather(&direct::actor(0),node,&sites).unwrap();
            let mut control=a.world_mut().resource_mut::<direct::Control>();
            let control=&mut *control;
            control.removed.insert(node);
            control.area=direct::area_with_buildings(&control.removed,&control.earth,&control.water,&control.building_obstacles);
        }
        keys(&mut a,&[],100);
        assert_eq!(harvest_bag(&a,0).wood,3);
        assert!(a.world().resource::<direct::Control>().area.open(tree));
        keys(&mut a,&[KeyS],3000);
        assert!(hud(&mut a).contains("Break rock"));
        keys(&mut a,&[KeyE],950);
        assert_eq!(harvest_bag(&a,0).stone,2);
        keys(&mut a,&[F9],0);
        assert_eq!(harvest_bag(&a,0).wood,0);
        assert!(!a.world().resource::<direct::Control>().area.open(tree));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn debug_002_startup_initializes_midday_without_panic() {
        roster::Roster::classic().activate();
        let mut sim = preview_engine_at_hour(true, 12);
        sim.rescale_day(DAY).expect("valid world clock");
        let player = direct::initialize(&mut sim);
        assert_eq!(player.index, 0);
        let control = direct::Control::default();
        place_debug_002_pair(&mut sim, &control);
        let mut folk_res = folk::Folk::new_debug_002(&sim);
        let chats = talk::init_debug_002_chat(&mut folk_res, &mut sim);

        let day = daylight::Day::sample(sim.tick(), sim.ticks_per_day(), 0.);
        assert!((day.hour - 12.0).abs() < 0.05, "expected ~12:00, got {}", day.hour);

        assert_eq!(
            sim.world().spatial_state(&direct::actor(0)).unwrap().position(),
            GroundPoint { x: 0, z: 0 }
        );
        assert_eq!(
            sim.world().spatial_state(&direct::actor(1)).unwrap().position(),
            GroundPoint { x: -8, z: -14 }
        );
        assert_eq!(
            sim.world().spatial_state(&direct::actor(2)).unwrap().position(),
            GroundPoint { x: 8, z: -14 }
        );

        // All three needs must be comfortable at startup in debug-002.
        for idx in [1, 2] {
            let n = sim.world().biological_needs(&direct::actor(idx)).unwrap();
            assert!(n.food >= 90, "resident {idx} food too low: {}", n.food);
            assert!(n.water >= 90, "resident {idx} water too low: {}", n.water);
            assert!(n.sleep >= 90, "resident {idx} sleep too low: {}", n.sleep);
        }

        assert!(matches!(chats.side(2), Some((_, 1))), "expected Luna & Selena conversing");
        assert!(folk_res.along(1), "Selena must be held in Errand::Along");
        assert!(folk_res.along(2), "Luna must be held in Errand::Along");

        // Advance 20 ticks of the exact simulation loop while conversing: both stay put.
        for _ in 0..20 {
            if needs::advance(&mut sim, Some(&control.area)) {
                folk_res.tick_with_village(&mut sim, &control, 0, None);
                needs::pack_spares(&mut sim);
                needs::plan(&mut sim, 0, true, &folk_res.kept());
            }
            sim.drain_events();
        }
        for (idx, expected) in [
            (1, GroundPoint { x: -8, z: -14 }),
            (2, GroundPoint { x: 8, z: -14 }),
        ] {
            let st = sim.world().spatial_state(&direct::actor(idx)).unwrap();
            assert_eq!(st.position(), expected, "resident {idx} walked while talking");
            assert!(st.destination().is_none(), "resident {idx} got a destination while talking");
            assert!(st.need_visit().is_none(), "resident {idx} started a need visit while talking");
        }

        // After release, advance 10 more ticks: neither resumes a debug-001 patrol or need trip.
        folk_res.release(&mut sim, &control.area, 1);
        folk_res.release(&mut sim, &control.area, 2);
        for _ in 0..10 {
            if needs::advance(&mut sim, Some(&control.area)) {
                folk_res.tick_with_village(&mut sim, &control, 0, None);
                needs::pack_spares(&mut sim);
                needs::plan(&mut sim, 0, true, &folk_res.kept());
            }
            sim.drain_events();
        }
        for (idx, expected) in [
            (1, GroundPoint { x: -8, z: -14 }),
            (2, GroundPoint { x: 8, z: -14 }),
        ] {
            let st = sim.world().spatial_state(&direct::actor(idx)).unwrap();
            assert_eq!(st.position(), expected, "resident {idx} drifted after release");
            assert!(st.destination().is_none(), "resident {idx} got a destination after release");
            assert!(st.need_visit().is_none(), "resident {idx} started a need visit after release");
        }
    }
}
