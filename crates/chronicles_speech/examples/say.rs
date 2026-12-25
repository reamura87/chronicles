//! Speaks lines from standard input into WAV files, for listening tests.
//!
//! `cargo run -p chronicles_speech --example say -- <model folder>`, then one
//! JSON object per line: `{"text": "Halo.", "out": "a.wav", "mix": {"F1": 1}}`,
//! with `pace`, `seed`, `times` (when each step ends) and `guided` (how many
//! steps, from the first on, are guided) if wanted.

use chronicles_speech::{Engine, RATE, VOICES, Voice};
use std::io::BufRead;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args().nth(1).ok_or("which model folder?")?;
    let mut engine = Engine::load(folder.as_ref(), 4)?;
    for line in std::io::stdin().lock().lines() {
        let job: serde_json::Value = serde_json::from_str(&line?)?;
        let share = |name: &str| job["mix"][name].as_f64().unwrap_or(0.0) as f32;
        let mix = VOICES.iter().map(|name| share(name));
        let voice = Voice::mix(engine.voices().iter().zip(mix));
        let start = Instant::now();
        let mut speech = engine.begin(
            job["text"].as_str().ok_or("no text")?,
            &voice,
            job["pace"].as_f64().unwrap_or(1.05) as f32,
            job["seed"].as_u64().unwrap_or(1),
        );
        let even = vec![0.2, 0.4, 0.6, 0.8, 1.0];
        let times = job["times"].as_array().map_or(even, |times| {
            times.iter().filter_map(serde_json::Value::as_f64).collect()
        });
        let guided = job["guided"].as_u64().map_or(usize::MAX, |n| n as usize);
        for (n, time) in times.into_iter().enumerate() {
            engine.refine(&mut speech, time as f32, n < guided);
        }
        let mut sound = Vec::new();
        engine.speak(&mut speech, 3, &mut sound);
        let first = start.elapsed().as_secs_f32();
        engine.speak(&mut speech, usize::MAX, &mut sound);
        let whole = start.elapsed().as_secs_f32();
        println!(
            "{}",
            serde_json::json!({
                "out": job["out"], "seconds": speech.seconds(), "first": first, "whole": whole,
                "text": speech.text().iter().collect::<String>(),
                "heard": speech.heard(),
            })
        );
        let data: Vec<u8> = sound
            .iter()
            .flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())
            .collect();
        let size = data.len() as u32;
        let mut file = b"RIFF".to_vec();
        file.extend((size + 36).to_le_bytes());
        file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        file.extend(RATE.to_le_bytes());
        file.extend((RATE * 2).to_le_bytes());
        file.extend(b"\x02\0\x10\0data");
        file.extend(size.to_le_bytes());
        file.extend(data);
        std::fs::write(job["out"].as_str().ok_or("no out")?, file)?;
    }
    Ok(())
}
