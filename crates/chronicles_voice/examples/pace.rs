//! Measure how fast the voice answers a real conversation: prompt size,
//! cached prompt, reading time, time to the first word of the reply, and
//! the whole answer.
//!
//! ```text
//! cargo run -p chronicles_voice --example pace
//! ```
use chronicles_mind::Society;
use chronicles_mind::culture::CultureKey;
use chronicles_mind::dialogue::Conversation;
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_mind::soul::{Rank, Sex};
use chronicles_voice::{Client, Voice};
use std::io::{BufRead, BufReader, Read};
use std::time::{Duration, Instant};

const LINES: [&str; 4] = [
    "Selamat pagi. Bagaimana kabarmu hari ini?",
    "Hujannya deras sekali ya. Apa sawahmu aman?",
    "Boleh aku bantu memperbaiki atap rumahmu besok?",
    "Terima kasih sudah mau bicara. Sampai jumpa.",
];

fn main() {
    let mut s = Society::generate(7, Era::Medieval, CultureKey::RiverCurrent, 40, Lang::Id);
    let player = s.add_player("Aru", Sex::Male, 27, Rank::Commoner, None);
    for _ in 0..10 {
        s.tick_day();
    }
    let partner = s
        .people
        .iter()
        .find(|p| !s.is_player(&p.id) && p.alive() && p.age(s.date) >= 18)
        .map(|p| p.id.clone())
        .expect("an adult");
    if let Some(place) = s.get(&partner).map(|p| p.place) {
        s.set_place(&player, place);
    }
    let mut voice = Voice::from_env().expect("a voice");
    let started = Instant::now();
    let mut conv = Conversation::begin(&mut s, &partner, 0.0).expect("a conversation");
    // The first line also waits for the model to load.
    let first = conv.prepare(&s, "Halo.");
    let spoken = voice.speak(Conversation::system(), &conv.dossier, &first.moment);
    println!(
        "loaded and first line in {:.1} s",
        started.elapsed().as_secs_f32()
    );
    conv.commit(&mut s, first, spoken.ok());
    let mut client = Client::new(voice.endpoint.clone(), voice.settings.clone());
    client.warm_up();
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(120)))
            .http_status_as_error(false)
            .build(),
    );
    for line in LINES {
        // As the game does while the answer is still being spoken. It reads
        // ahead for the next line as well.
        let t0 = Instant::now();
        let choices = client.suggest(
            Conversation::system(),
            &conv.dossier,
            &conv.options(&s),
            &|| true,
        );
        println!(
            "to choose from in {:.2} s: {choices:?}",
            t0.elapsed().as_secs_f32()
        );
        let prepared = conv.prepare(&s, line);
        let (url, mut body) =
            client.request(Conversation::system(), &conv.dossier, &prepared.moment);
        body["stream"] = serde_json::json!(true);
        body["timings_per_token"] = serde_json::json!(false);
        let t0 = Instant::now();
        let response = agent
            .post(&url)
            .header("Content-Type", "application/json")
            .send(chronicles_voice::encode(&body))
            .expect("a response");
        let mut reader = BufReader::new(response.into_body().into_reader());
        let mut text = String::new();
        let mut first_token = None;
        let mut reply_at = None;
        let mut timings = serde_json::Value::Null;
        let mut raw = String::new();
        while reader.read_line(&mut raw).unwrap_or(0) > 0 {
            let Some(data) = raw.trim().strip_prefix("data:") else {
                raw.clear();
                continue;
            };
            if data.trim() == "[DONE]" {
                break;
            }
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                if let Some(piece) = v["choices"][0]["delta"]["content"].as_str() {
                    first_token.get_or_insert_with(|| t0.elapsed());
                    text.push_str(piece);
                    if reply_at.is_none() && !chronicles_voice::partial(&text).reply.is_empty() {
                        reply_at = Some(t0.elapsed());
                    }
                }
                if !v["timings"].is_null() {
                    timings = v["timings"].clone();
                }
            }
            raw.clear();
        }
        let mut rest = String::new();
        let _ = reader.read_to_string(&mut rest);
        let total = t0.elapsed();
        println!(
            "\n> {line}\n  prompt {} tokens ({} cached) in {:.0} ms | {} tokens out at {:.1}/s | first token {:.2} s | reply starts {:.2} s | done {:.2} s",
            timings["prompt_n"],
            timings["cache_n"],
            timings["prompt_ms"].as_f64().unwrap_or(0.0),
            timings["predicted_n"],
            timings["predicted_per_second"].as_f64().unwrap_or(0.0),
            first_token.unwrap_or_default().as_secs_f32(),
            reply_at.unwrap_or_default().as_secs_f32(),
            total.as_secs_f32(),
        );
        println!("  {}", text.trim());
        let spoken = chronicles_voice::parse_answer(&text)
            .ok()
            .map(|t| t.into_spoken());
        conv.commit(&mut s, prepared, spoken);
    }
    println!(
        "\nsystem {} chars, dossier {} chars",
        Conversation::system().len(),
        conv.dossier.len()
    );
}
