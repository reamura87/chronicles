//! Optional non-blocking local LLM architectural consultant.
//!
//! Runs on a single lightweight background thread when the player clicks
//! "Konsultasi AI" in Blueprint Mode. Uses whatever local server is already
//! listening (Ollama or llama-server on localhost, zero cloud calls) and
//! immediately falls back to the deterministic `chronicles_build::architect`
//! when no server responds — never blocking the Bevy render loop.

use chronicles_build::AiPlanProposal;
use chronicles_mind::culture::{CultureKey, culture};
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_voice::{Api, LOCAL_SERVERS};
use serde_json::json;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

pub struct PendingConsult {
    rx: Mutex<Receiver<Result<AiPlanProposal, String>>>,
}

impl PendingConsult {
    pub fn spawn(era: Era, culture_key: CultureKey, seed: u64) -> Self {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("build-architect".into())
            .spawn(move || {
                let res = query_local_llm(era, culture_key, seed);
                let _ = tx.send(res);
            });
        Self { rx: Mutex::new(rx) }
    }

    pub fn try_take(&self) -> Option<Result<AiPlanProposal, String>> {
        self.rx.lock().ok()?.try_recv().ok()
    }
}

fn query_local_llm(era: Era, culture_key: CultureKey, seed: u64) -> Result<AiPlanProposal, String> {
    let cult = culture(culture_key);
    let prompt = format!(
        "You are an architectural designer for a historical life-simulation game.\n\
         Era: {} ({}). Culture: {} ({}). Seed: {}.\n\
         Reply ONLY with compact JSON matching:\n\
         {{\"name\":\"short Indonesian house name\",\"preset\":\"cottage|family|scholar|hall\",\
         \"roof\":\"auto|gable|hip|thatch|yurt|flat\",\"rooms\":[\"hall\",\"bedroom\",\"kitchen\",\"study\"],\
         \"note\":\"one short Indonesian architectural rationale\"}}",
        era.name().get(Lang::En),
        era.name().get(Lang::Id),
        cult.name.get(Lang::En),
        cult.material.get(Lang::En),
        seed
    );

    for &(base, api) in LOCAL_SERVERS {
        let Some((host, port)) = parse_local_url(base) else {
            continue;
        };
        let addr: SocketAddr = match format!("{host}:{port}").parse() {
            Ok(a) => a,
            Err(_) => continue,
        };
        let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(250)) else {
            continue;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

        let (path, body) = match api {
            Api::Ollama => (
                "/api/chat",
                json!({
                    "model": chronicles_voice::DEFAULT_MODEL,
                    "stream": false,
                    "format": "json",
                    "messages": [{"role": "user", "content": prompt}],
                    "options": {"temperature": 0.6, "num_predict": 160}
                }),
            ),
            Api::OpenAi => (
                "/v1/chat/completions",
                json!({
                    "messages": [{"role": "user", "content": prompt}],
                    "temperature": 0.6,
                    "max_tokens": 160,
                    "stream": false
                }),
            ),
        };
        let body_str = body.to_string();
        let req = format!(
            "POST {path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body_str}",
            body_str.len()
        );
        if stream.write_all(req.as_bytes()).is_err() {
            continue;
        }
        let mut raw = String::new();
        if stream.read_to_string(&mut raw).is_err() {
            continue;
        }
        let Some((_, resp_body)) = raw.split_once("\r\n\r\n") else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(resp_body.trim()) else {
            continue;
        };
        let content = match api {
            Api::Ollama => val
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(|c| c.as_str()),
            Api::OpenAi => val
                .get("choices")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("message"))
                .and_then(|m| m.get("content"))
                .and_then(|c| c.as_str()),
        };
        if let Some(text) = content
            && let Some(proposal) = extract_proposal(text)
        {
            return Ok(proposal);
        }
    }
    Err("Server LLM lokal tidak aktif; memakai Arsitek AI bawaan.".into())
}

fn parse_local_url(url: &str) -> Option<(&str, u16)> {
    let rest = url.strip_prefix("http://")?;
    let (host, port) = rest.split_once(':')?;
    Some((host, port.parse().ok()?))
}

fn extract_proposal(text: &str) -> Option<AiPlanProposal> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    serde_json::from_str(&text[start..=end]).ok()
}
