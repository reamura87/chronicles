//! A page to listen to, written by `--voice-lab`. Every engine says the same
//! sentences with the same voices, through the code the game itself runs.
use super::{
    BLOCK, Channel, Cry, Cue, Engine, Entry, Playback, RATE, Speaker, speech::Manner, spoken,
    stream,
};
use chronicles_mind::dialogue::perform::Mark;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

const SENTENCES: [&str; 8] = [
    "Selamat pagi, bagaimana kabarmu hari ini?",
    "Aku tidak tahu... mungkin kita harus kembali.",
    "Tunggu! Jangan pergi ke sana!",
    "Aku senang akhirnya bisa bertemu denganmu lagi.",
    "Angin malam ini terasa sangat dingin.",
    "Kamu benar-benar yakin ingin melakukan itu?",
    "Maafkan aku. Aku tidak bermaksud menyakitimu.",
    "Besok pagi kita akan berangkat menuju kota.",
];

/// Name, the feeling every engine can show, and a state of the body that
/// only the newer ones know.
fn moods() -> [(&'static str, Cue, Option<Manner>); 13] {
    [
        ("tenang", Cue::Calm, None),
        ("bahagia", Cue::Smile, None),
        ("sedih", Cue::Sad, None),
        ("marah", Cue::Angry, None),
        ("takut", Cue::Afraid, None),
        ("gugup", Cue::Worried, None),
        ("lelah", Cue::Tired, None),
        ("menahan tangis", Cue::Cry, None),
        ("sambil tertawa", Cue::Laugh, None),
        ("mengantuk", Cue::Tired, Some(Manner::drowsy())),
        ("berbisik", Cue::Calm, Some(Manner::whispering())),
        ("berteriak", Cue::Angry, Some(Manner::shouting())),
        ("terengah", Cue::Calm, Some(Manner::breathless())),
    ]
}

pub(super) fn entry(text: &str, cue: Cue) -> Entry {
    let mut e = Entry::said(text.into());
    e.npc = true;
    e.shown = 0.;
    if cue != Cue::Calm {
        let mark = Mark {
            cue,
            strength: 1.,
            pause: 0.,
            voiced: false,
        };
        e.marks.push((0, mark));
    }
    e
}

pub(super) struct Take {
    pub sound: Vec<f32>,
    /// Name, start and end of each sound as planned.
    pub sounds: Vec<(char, f32, f32)>,
    /// Every ten milliseconds: the four formants asked for.
    pub formants: Vec<[f32; 4]>,
}

pub(super) fn take(
    engine: Engine,
    speaker: &Speaker,
    e: &Entry,
    manner: Option<Manner>,
    rate: f32,
) -> Take {
    if engine == Engine::Tube {
        return Take {
            sound: spoken(e, speaker).1,
            sounds: Vec::new(),
            formants: Vec::new(),
        };
    }
    let mut line = stream::Line::new(speaker, engine, rate, (0, 0.), 34.);
    line.log = Some(Box::default());
    let mut script = stream::Script::of(e, false);
    script.manner = manner;
    line.feed(&script);
    let (_, sound) = stream::whole(&mut line);
    let (sounds, poses) = *line.log.take().unwrap();
    Take {
        sound,
        sounds: sounds.iter().map(|s| (s.c, s.start, s.end)).collect(),
        formants: poses.iter().step_by(10).map(|p| p.formants).collect(),
    }
}

/// Milliseconds from handing over the words until the first block is ready,
/// the middle and the worst of many, through the queue the game plays from.
fn answer_time(engine: Engine, speaker: &Speaker) -> (f32, f32) {
    let bus = Channel::default();
    let mut voice = Playback {
        engine,
        ..Default::default()
    };
    let mut times: Vec<f32> = (0..60)
        .map(|i| {
            let mut e = entry(SENTENCES[i % 8], Cue::Calm);
            let start = Instant::now();
            voice.drive(&bus, i, &mut e, speaker, 34., 0.);
            while bus.pending.is_empty() && start.elapsed().as_secs() < 2 {
                std::hint::spin_loop();
            }
            let took = start.elapsed().as_secs_f32() * 1e3;
            voice.stop(&bus);
            took
        })
        .collect();
    times.sort_by(f32::total_cmp);
    (times[30], times[58])
}

/// Seconds of work for one second of speech, and the longest single block in
/// milliseconds.
fn cost(engine: Engine, speaker: &Speaker, rate: f32) -> (f32, f32) {
    let (mut work, mut said) = (0., 0.);
    let mut worst = 0_f32;
    for text in SENTENCES {
        let e = entry(text, Cue::Calm);
        if engine == Engine::Tube {
            let start = Instant::now();
            let n = spoken(&e, speaker).1.len();
            work += start.elapsed().as_secs_f32();
            said += n as f32 / RATE as f32;
            continue;
        }
        let mut line = stream::Line::new(speaker, engine, rate, (0, 0.), 34.);
        line.feed(&stream::Script::of(&e, false));
        let mut pcm = vec![0.; (rate / 100.) as usize];
        loop {
            let start = Instant::now();
            let more = line.render(&mut pcm).is_some();
            let took = start.elapsed().as_secs_f32();
            work += took;
            worst = worst.max(took * 1e3);
            if !more {
                break;
            }
            said += 0.01;
        }
    }
    (work / said, worst)
}

fn base64(data: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for c in data.chunks(3) {
        let n = u32::from_be_bytes([
            0,
            c[0],
            c.get(1).copied().unwrap_or(0),
            c.get(2).copied().unwrap_or(0),
        ]);
        for i in 0..4 {
            out.push(if i > c.len() {
                '='
            } else {
                SET[(n >> (18 - 6 * i)) as usize & 63] as char
            });
        }
    }
    out
}

/// Writes the page and all it plays into `dir`.
pub(crate) fn write(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir.join("suara"))?;
    let people = [
        ("Perempuan 1", "npc-1", false),
        ("Perempuan 2", "npc-2", false),
        ("Laki-laki 1", "npc-1", true),
        ("Laki-laki 2", "npc-2", true),
    ];
    let mut index = String::from("const LAB={");
    write!(
        index,
        "sentences:{SENTENCES:?},moods:{:?},",
        moods().map(|m| m.0)
    )
    .unwrap();
    write!(index, "engines:{:?},", Engine::MADE.map(Engine::name)).unwrap();
    write!(index, "bodily:{:?},", moods().map(|m| m.2.is_some())).unwrap();
    let speakers = people.map(|(name, id, low)| (name, Speaker::new(42, id, low)));
    let names = speakers.map(|(n, s)| format!("{n} · seed {:016X} · {:.0} Hz", s.seed, s.base));
    write!(index, "people:{names:?},cost:[").unwrap();
    // Measured alone, before the threads below take the processor.
    let woman = speakers[0].1;
    for engine in Engine::MADE {
        let (middle, worst) = answer_time(engine, &woman);
        let rates: &[f32] = if engine == Engine::Tube {
            &[24e3]
        } else {
            &[24e3, 32e3, 48e3]
        };
        for &rate in rates {
            let (share, block) = cost(engine, &woman, rate);
            let name = engine.name();
            println!(
                "{name:14} {:.0} kHz  RTF {share:.4}  blok terlama {block:.2} ms  jawaban pertama {middle:.2} ms (terburuk {worst:.2})",
                rate / 1e3
            );
            write!(
                index,
                "[{name:?},{rate},{share:.5},{block:.3},{middle:.3},{worst:.3}],"
            )
            .unwrap();
        }
    }
    index += "]};";
    std::fs::write(dir.join("indeks.js"), index)?;
    std::fs::write(dir.join("index.html"), include_str!("lab.html"))?;
    let jobs: Vec<_> = (0..people.len())
        .flat_map(|p| (0..13).map(move |m| (p, m)))
        // The second pair of voices only speaks calmly.
        .filter(|&(p, m)| p % 2 == 0 || m == 0)
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let crew = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1));
    std::thread::scope(|scope| {
        let crew: Vec<_> = (0..crew)
            .map(|_| {
                scope.spawn(|| -> std::io::Result<()> {
                    while let Some(&(p, m)) =
                        jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        for n in 0..SENTENCES.len() {
                            clip(dir, p, &speakers[p].1, m, n)?;
                        }
                    }
                    Ok(())
                })
            })
            .collect();
        crew.into_iter()
            .try_for_each(|t| t.join().expect("voice lab thread"))
    })?;
    println!("Halaman pembanding: {}", dir.join("index.html").display());
    Ok(())
}

/// One sentence by all engines, as a script the page can load from a disk.
fn clip(dir: &Path, p: usize, speaker: &Speaker, m: usize, n: usize) -> std::io::Result<()> {
    let (_, cue, manner) = moods()[m];
    let e = entry(SENTENCES[n], cue);
    let mut js = format!("CLIP({:?},[", format!("{p}-{m}-{n}"));
    for engine in Engine::MADE {
        if engine == Engine::Tube && manner.is_some() {
            js += "null,";
            continue;
        }
        let t = take(engine, speaker, &e, manner, RATE as f32);
        let pcm: Vec<u8> = t
            .sound
            .iter()
            .flat_map(|x| ((x * 32767.) as i16).to_le_bytes())
            .collect();
        write!(js, "{{pcm:\"{}\",sounds:[", base64(&pcm)).unwrap();
        for (c, a, b) in t.sounds {
            write!(js, "[\"{c}\",{a:.3},{b:.3}],").unwrap();
        }
        js += "],formants:[";
        for f in t.formants {
            write!(js, "[{:.0},{:.0},{:.0},{:.0}],", f[0], f[1], f[2], f[3]).unwrap();
        }
        js += "]},";
    }
    js += "]);";
    std::fs::write(dir.join(format!("suara/{p}-{m}-{n}.js")), js)
}

/// Plays a line by the clock, as the game does, while `pace` letters of it
/// arrive in a second. Tells how long it took from the first letter, and from
/// the first sign that ends a phrase, until a sound was heard, and how often
/// the device found nothing to play.
fn live(
    e: &Entry,
    speaker: &Speaker,
    pace: f32,
    waited: &mut [f32; 3],
) -> (Vec<super::Frame>, Vec<[f32; 2]>) {
    let bus = Channel::default();
    let mut reader = super::Reader::default();
    let volume = std::sync::atomic::AtomicU32::new(1_f32.to_bits());
    let mut voice = Playback {
        engine: Engine::Human,
        ..Default::default()
    };
    let whole: Vec<char> = e.text.chars().collect();
    let sign = whole.iter().position(|c| ",.!?".contains(*c));
    let mut now = Entry {
        text: String::new(),
        ..e.clone()
    };
    let (mut frames, mut sound) = (Vec::new(), Vec::new());
    let start = Instant::now();
    for tick in 0.. {
        let time = tick as f32 * 0.01;
        while start.elapsed().as_secs_f32() < time {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let known = ((time * pace) as usize + 1).min(whole.len());
        now.text = whole[..known].iter().collect();
        voice.live = known < whole.len();
        if now.done() && !voice.live || time > 60. {
            break;
        }
        voice.drive(&bus, 0, &mut now, speaker, 38., 0.01);
        frames.push(voice.current().unwrap_or_default());
        let block = (0..BLOCK).map(|_| reader.pair(&bus, &volume));
        let from = sound.len();
        sound.extend(block);
        let loud = sound[from..]
            .iter()
            .any(|[a, b]| a.abs().max(b.abs()) > 0.01);
        if loud && waited[0] == 0. {
            waited[0] = time;
            waited[1] = time - sign.unwrap_or(whole.len()) as f32 / pace;
        }
    }
    waited[2] = bus.dry.load(std::sync::atomic::Ordering::Relaxed) as f32;
    voice.stop(&bus);
    (frames, sound)
}

/// What is heard of it in the room of the game, as a file.
fn write_wav(job: &serde_json::Value, sound: Vec<[f32; 2]>) -> std::io::Result<()> {
    let mut room = super::Room::default();
    let data: Vec<u8> = sound
        .into_iter()
        .flatten()
        .chain(std::iter::repeat_n(0., super::OUT / 8))
        .flat_map(|x| room.hear(x))
        .flat_map(|x| ((x.clamp(-1., 1.) * 32767.) as i16).to_le_bytes())
        .collect();
    let mut wav = b"RIFF".to_vec();
    wav.extend((data.len() as u32 + 36).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    wav.extend((super::OUT as u32).to_le_bytes());
    wav.extend((super::OUT as u32 * 4).to_le_bytes());
    wav.extend(b"\x04\0\x10\0data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(data);
    std::fs::write(job["out"].as_str().unwrap_or("suara.wav"), wav)
}

/// Says every line of a file with the voices learned from people, one JSON
/// object each: `{"text": "Halo.", "out": "a.wav", "seed": 7, "low": false,
/// "cue": "Smile"}`. Writes what is heard in the game, and prints when.
pub(crate) fn say(list: &Path) -> std::io::Result<()> {
    if !super::human::wait() {
        return Err(std::io::Error::other("tools/voice belum terpasang"));
    }
    for job in std::fs::read_to_string(list)?.lines() {
        let job: serde_json::Value = serde_json::from_str(job)?;
        let name = job["cue"].as_str().unwrap_or("Calm");
        let cue = Cue::ALL.into_iter().find(|c| format!("{c:?}") == name);
        let speaker = Speaker::numbered(
            job["seed"].as_u64().unwrap_or(1) as u32,
            job["low"].as_bool().unwrap_or(false),
        )
        .aged(job["age"].as_f64().unwrap_or(30.) as f32);
        let e = entry(
            job["text"].as_str().unwrap_or_default(),
            cue.unwrap_or(Cue::Calm),
        );
        let mut e = e;
        e.strain = job["strain"].as_f64().unwrap_or(0.) as f32;
        if let (Some(k), Some((_, m))) = (job["strength"].as_f64(), e.marks.first_mut()) {
            m.strength = k as f32;
        }
        let start = Instant::now();
        let mut waited = [0.; 3];
        let cry = Cry::ALL
            .into_iter()
            .find(|c| Some(format!("{c:?}").as_str()) == job["cry"].as_str());
        if let Some(kind) = cry {
            let own = job["own"].as_u64().unwrap_or(1);
            let all = super::cry::cry(kind, &speaker, Engine::Human, own);
            let (sound, frames): (Vec<_>, Vec<_>) = all.into_iter().unzip();
            write_wav(&job, sound.into_iter().flatten().collect())?;
            println!(
                "{}",
                serde_json::json!({
                    "out": job["out"], "seconds": frames.len() as f32 * 0.01,
                    "took": start.elapsed().as_secs_f32(), "hertz": speaker.hertz(Engine::Human),
                })
            );
            continue;
        }
        let (frames, sound) = match job["live"].as_f64() {
            Some(pace) => live(&e, &speaker, pace as f32, &mut waited),
            None => super::human(&e, &speaker),
        };
        let took = start.elapsed().as_secs_f32();
        write_wav(&job, sound)?;
        let mouth: Vec<[f32; 5]> = frames
            .iter()
            .map(|f| [f.shown, f.open, f.round, f.energy, f.pitch])
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "out": job["out"], "seconds": frames.len() as f32 * 0.01, "took": took,
                "waited": waited, "hertz": speaker.hertz(Engine::Human), "mouth": mouth,
            })
        );
    }
    Ok(())
}

const _: () = assert!(BLOCK * 100 == RATE);
