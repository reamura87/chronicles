//! An optional voice for `chronicles_mind` conversations, run by a language
//! model on the player's own machine.
//!
//! The mind decides what happens; the voice only reads the player's line
//! more finely and writes what the person says back. No cloud service is
//! involved: the voice talks over plain HTTP to a local model server, either
//! [Ollama](https://ollama.com) or any server with the OpenAI-compatible chat
//! API (llama.cpp's `llama-server`, LM Studio, KoboldCpp, Jan, vLLM). The
//! player chooses and installs the model; no weights ship with the game. The
//! default, Qwen3-4B-Instruct-2507, is released under Apache-2.0.
//!
//! Requests run on one background thread, so a game loop can [`Voice::ask`]
//! and later [`Voice::try_take`] without blocking a frame. Answers are read
//! as the model writes them: the gesture and the reply come first, and
//! [`Voice::heard`] shows what has arrived while the reading of the line is
//! still being written. If no server answers, callers commit the line
//! without a voice and the mind's own replies are used.
//!
//! When no server is running, the voice starts the llama.cpp server that
//! `tools/llm/setup.ps1` installs inside the project folder, and stops it
//! again when the voice is dropped (see [`launch`]).
//!
//! Requests keep the stable part first (instructions, then the person's
//! dossier) and the moment last, so local servers can reuse their prompt
//! cache across the turns of one conversation. [`Voice::prime`] reads the
//! stable part before the first line is even typed.
use chronicles_mind::act::Act;
use chronicles_mind::dialogue::{Reading, Spoken};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub mod launch;
pub use launch::Install;

/// The Ollama model used when none is configured: small enough for a 6 GB
/// graphics card, good in English and Indonesian, Apache-2.0 licensed.
pub const DEFAULT_MODEL: &str = "qwen3:4b-instruct-2507-q4_K_M";

/// The same model as a file for llama.cpp, as `tools/llm/setup.ps1` installs it.
pub const DEFAULT_GGUF: &str = "Qwen3-4B-Instruct-2507-Q4_K_M.gguf";

/// How long Ollama keeps the model loaded between lines.
const KEEP_ALIVE: &str = "30m";

/// The protocol a local server speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Api {
    /// Ollama's native `/api/chat`.
    Ollama,
    /// The OpenAI-compatible `/v1/chat/completions`.
    OpenAi,
}

impl Api {
    fn parse(text: &str) -> Option<Api> {
        match text.trim().to_lowercase().as_str() {
            "ollama" => Some(Api::Ollama),
            "openai" | "llamacpp" | "llama.cpp" | "lmstudio" | "koboldcpp" => Some(Api::OpenAi),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Api::Ollama => "Ollama",
            Api::OpenAi => "OpenAI-compatible server",
        }
    }
}

/// Where local servers listen by default, tried in this order.
pub const LOCAL_SERVERS: &[(&str, Api)] = &[
    ("http://127.0.0.1:11434", Api::Ollama),
    // llama.cpp llama-server: its own default, then the older one
    ("http://127.0.0.1:9931", Api::OpenAi),
    ("http://127.0.0.1:8080", Api::OpenAi),
    // LM Studio
    ("http://127.0.0.1:1234", Api::OpenAi),
    // KoboldCpp
    ("http://127.0.0.1:5001", Api::OpenAi),
];

/// How the voice reaches its model. Read from the environment by default:
///
/// | Variable | Meaning |
/// |---|---|
/// | `CHRONICLES_LLM_URL` | Server address; unset uses the game's own model, or without it [`LOCAL_SERVERS`] |
/// | `CHRONICLES_LLM_API` | `ollama` or `openai`; unset detects it |
/// | `CHRONICLES_LLM_MODEL` | Model name; unset uses [`DEFAULT_MODEL`] on Ollama, or the model the server serves |
/// | `CHRONICLES_LLM_TIMEOUT_SECS` | Longest wait for one reply |
/// | `CHRONICLES_LLM_TEMPERATURE` | Sampling temperature |
/// | `CHRONICLES_LLM_CONTEXT` | Context window requested from Ollama, in tokens |
/// | `CHRONICLES_LLM_MAX_TOKENS` | Longest answer, in tokens |
/// | `CHRONICLES_LLM_LAUNCH` | `0` never starts the bundled llama.cpp server |
/// | `CHRONICLES_LLM_HOME` | The llama.cpp install; unset finds `tools/llm` |
/// | `CHRONICLES_LLM_GGUF` | Model file in `tools/llm/models`, or a full path |
/// | `CHRONICLES_LLM_DEVICE` | Device for llama.cpp, such as `Vulkan1`; unset picks the graphics card |
/// | `CHRONICLES_LLM_GPU_LAYERS` | Layers on the graphics card; `0` runs on the processor |
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub url: Option<String>,
    pub api: Option<Api>,
    pub model: Option<String>,
    pub timeout: Duration,
    pub temperature: f32,
    pub context: u32,
    pub max_tokens: u32,
    /// Start the bundled llama.cpp server when none is running.
    pub launch: bool,
    pub home: Option<PathBuf>,
    pub gguf: Option<String>,
    pub device: Option<String>,
    pub gpu_layers: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            url: None,
            api: None,
            model: None,
            // The first answer also loads the model from disk.
            timeout: Duration::from_secs(120),
            temperature: 0.62,
            context: 4096,
            // An answer with three moments of the body takes about 450. One cut
            // off is no JSON and would be thrown away.
            max_tokens: 512,
            launch: true,
            home: None,
            gguf: None,
            device: None,
            gpu_layers: 99,
        }
    }
}

impl Settings {
    pub fn from_env() -> Self {
        let var = |name: &str| {
            std::env::var(name)
                .ok()
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        let mut s = Self {
            url: var("CHRONICLES_LLM_URL"),
            api: var("CHRONICLES_LLM_API").and_then(|v| Api::parse(&v)),
            model: var("CHRONICLES_LLM_MODEL"),
            ..Self::default()
        };
        if let Some(secs) = var("CHRONICLES_LLM_TIMEOUT_SECS").and_then(|v| v.parse::<u64>().ok()) {
            s.timeout = Duration::from_secs(secs.clamp(5, 900));
        }
        if let Some(t) = var("CHRONICLES_LLM_TEMPERATURE").and_then(|v| v.parse::<f32>().ok()) {
            if t.is_finite() {
                s.temperature = t.clamp(0.0, 2.0);
            }
        }
        if let Some(n) = var("CHRONICLES_LLM_CONTEXT").and_then(|v| v.parse::<u32>().ok()) {
            s.context = n.clamp(2048, 131_072);
        }
        if let Some(n) = var("CHRONICLES_LLM_MAX_TOKENS").and_then(|v| v.parse::<u32>().ok()) {
            s.max_tokens = n.clamp(64, 4096);
        }
        if let Some(v) = var("CHRONICLES_LLM_LAUNCH") {
            s.launch = !matches!(v.to_lowercase().as_str(), "0" | "false" | "no" | "off");
        }
        s.home = var("CHRONICLES_LLM_HOME").map(PathBuf::from);
        s.gguf = var("CHRONICLES_LLM_GGUF");
        s.device = var("CHRONICLES_LLM_DEVICE");
        if let Some(n) = var("CHRONICLES_LLM_GPU_LAYERS").and_then(|v| v.parse::<u32>().ok()) {
            s.gpu_layers = n.min(999);
        }
        s
    }
}

/// A local server and the model it will use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub base: String,
    pub api: Api,
    pub model: String,
}

impl std::fmt::Display for Endpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} via {} at {}", self.model, self.api.name(), self.base)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceError {
    /// No local model server answered at these addresses.
    NoServer(String),
    /// The server runs but does not have the model.
    NoModel {
        model: String,
        installed: Vec<String>,
    },
    /// The answer was cut off.
    CutOff,
    Timeout,
    /// The model's answer could not be understood.
    BadAnswer(String),
    /// The request failed for another reason.
    Failed(String),
    /// The background worker has stopped.
    Closed,
    /// The caller no longer wanted the answer.
    Cancelled,
}

impl VoiceError {
    /// Troubles that may pass by the next line.
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            VoiceError::CutOff
                | VoiceError::Timeout
                | VoiceError::BadAnswer(_)
                | VoiceError::Cancelled
        )
    }
}

impl std::fmt::Display for VoiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VoiceError::NoServer(tried) => write!(
                f,
                "no local model server answered (tried {tried}) and the game's own model is missing from tools/llm; run setup.ps1"
            ),
            VoiceError::NoModel { model, installed } => {
                write!(f, "the model {model} is not installed")?;
                if !installed.is_empty() {
                    write!(f, " (installed: {})", installed.join(", "))?;
                }
                write!(f, "; run `ollama pull {model}` or set CHRONICLES_LLM_MODEL")
            }
            VoiceError::CutOff => write!(f, "the answer was cut off"),
            VoiceError::Timeout => write!(f, "the model took too long to answer"),
            VoiceError::BadAnswer(why) => write!(f, "could not read the model's answer: {why}"),
            VoiceError::Failed(why) => write!(f, "request failed: {why}"),
            VoiceError::Closed => write!(f, "the voice has stopped"),
            VoiceError::Cancelled => write!(f, "the answer was no longer wanted"),
        }
    }
}

impl std::error::Error for VoiceError {}

/// The voice's answer for one line: its reading of the player's words, then
/// the reply. Flat, so that small models fill it reliably.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoiceTurn {
    /// Speech-act keys the listener hears in the line.
    pub acts: Vec<String>,
    /// -1 crude to 1 courtly.
    pub register: Option<f32>,
    pub sincerity: Option<f32>,
    pub hostility: Option<f32>,
    /// Strength of reasons given, 0 to 1.
    pub argument: Option<f32>,
    pub sarcasm: bool,
    pub denies: bool,
    /// What the person says aloud.
    pub reply: String,
    /// A brief third-person stage direction, or empty.
    pub gesture: String,
    /// Word-anchored expressive body beats driving the neural motion model.
    pub body: Vec<chronicles_mind::dialogue::BodyBeat>,
}

impl VoiceTurn {
    /// Did the model give a reading, not only a reply?
    pub fn has_reading(&self) -> bool {
        !self.acts.is_empty() || self.register.is_some() || self.sincerity.is_some()
    }

    /// Validate into what the mind accepts.
    pub fn into_spoken(self) -> Spoken {
        let reading = self.has_reading().then(|| {
            Reading::from_voice(
                &self.acts,
                self.register.unwrap_or(0.0),
                self.sincerity.unwrap_or(0.5),
                self.hostility.unwrap_or(0.0),
                self.argument.unwrap_or(0.0),
                self.sarcasm,
                self.denies,
            )
        });
        Spoken {
            reading,
            reply: self.reply.trim().to_owned(),
            gesture: tidy_gesture(&self.gesture),
            body: self
                .body
                .into_iter()
                .take(3)
                .map(chronicles_mind::dialogue::BodyBeat::clamped)
                .collect(),
        }
    }
}

fn tidy_gesture(text: &str) -> String {
    text.trim()
        .trim_matches(|c| c == '(' || c == ')' || c == '*' || c == '[' || c == ']')
        .trim()
        .to_owned()
}

/// What has arrived of an answer the model is still writing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Partial {
    pub gesture: String,
    /// The reply so far, tidied as the finished reply will be.
    pub reply: String,
    /// The reply is complete; the reading of the line may still be coming.
    pub said: bool,
}

/// The gesture and the reply out of an answer that may still be arriving.
pub fn partial(text: &str) -> Partial {
    let text = strip_reasoning(text);
    let gesture = string_field(&text, "gesture").map(|(g, _)| tidy_gesture(&g));
    let (reply, said) = string_field(&text, "reply").unwrap_or_default();
    Partial {
        gesture: gesture.unwrap_or_default(),
        reply: if said {
            clean_reply(&reply)
        } else {
            open_reply(&reply)
        },
        said,
    }
}

/// A reply still arriving. Held back while its first words could yet turn
/// out to be a "Name:" prefix, which the finished reply drops.
fn open_reply(text: &str) -> String {
    let t = text.trim_start();
    let name_like = |head: &str| {
        (1..=2).contains(&head.split_whitespace().count())
            && head.len() <= 24
            && head.chars().next().is_some_and(char::is_uppercase)
            && head
                .chars()
                .all(|c| c.is_alphabetic() || c == ' ' || c == '\'')
    };
    let t = match t.split_once(':') {
        Some((head, rest)) if name_like(head) => rest,
        Some(_) => t,
        None if name_like(t) || t.is_empty() => return String::new(),
        None => t,
    };
    t.trim_start()
        .trim_start_matches(['"', '\u{201C}', '\''])
        .to_owned()
}

/// A JSON string from `chars[at..]`, just after its opening quote: the text,
/// whether it closed, and where it ended.
fn read_string(chars: &[char], mut at: usize) -> (String, bool, usize) {
    let mut out = String::new();
    while let Some(&c) = chars.get(at) {
        match c {
            '"' => return (out, true, at + 1),
            '\\' => {
                let Some(&e) = chars.get(at + 1) else {
                    return (out, false, chars.len());
                };
                if e == 'u' {
                    let Some(hex) = chars.get(at + 2..at + 6) else {
                        return (out, false, chars.len());
                    };
                    let hex: String = hex.iter().collect();
                    if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        out.push(c);
                    }
                    at += 6;
                    continue;
                }
                match e {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' | 'b' | 'f' => {}
                    other => out.push(other),
                }
                at += 2;
            }
            c => {
                out.push(c);
                at += 1;
            }
        }
    }
    (out, false, at)
}

/// The string value of `key` in JSON that may be cut off: the text so far
/// and whether it is complete.
fn string_field(text: &str, key: &str) -> Option<(String, bool)> {
    let chars: Vec<char> = text.chars().collect();
    let skip = |mut at: usize| {
        while chars.get(at).is_some_and(|c| c.is_whitespace()) {
            at += 1;
        }
        at
    };
    let mut at = 0;
    while at < chars.len() {
        if chars[at] != '"' {
            at += 1;
            continue;
        }
        let (word, closed, after) = read_string(&chars, at + 1);
        if !closed {
            return None;
        }
        let colon = skip(after);
        if chars.get(colon) != Some(&':') {
            // A string value, not a key.
            at = after;
            continue;
        }
        let value = skip(colon + 1);
        let quoted = chars.get(value) == Some(&'"');
        if word == key {
            return quoted.then(|| {
                let (text, closed, _) = read_string(&chars, value + 1);
                (text, closed)
            });
        }
        at = if quoted {
            let (_, closed, after) = read_string(&chars, value + 1);
            if !closed {
                return None;
            }
            after
        } else {
            value
        };
    }
    None
}

/// The keys of an answer, in the order the model writes them. The gesture
/// and the reply come first so they can be shown while the reading of the
/// line is still being written.
pub const ANSWER_KEYS: [&str; 10] = [
    "reply",
    "gesture",
    "body",
    "acts",
    "register",
    "sincerity",
    "hostility",
    "argument",
    "sarcasm",
    "denies",
];

/// The JSON schema local servers use to constrain the answer, as text, so
/// the keys keep [`ANSWER_KEYS`] order: llama.cpp writes them in the order
/// the schema lists them, and `serde_json` would sort them.
pub fn schema_text() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| {
        let acts: Vec<&str> = Act::ALL.iter().map(|a| a.key()).collect();
        let acts = serde_json::to_string(&acts).unwrap_or_else(|_| "[]".into());
        let beat = r#"{"type":"object","properties":{"w":{"type":"integer"},"tone":{"type":"string","maxLength":20},"energy":{"type":"number"},"open":{"type":"number"},"reach":{"type":"number"},"lean":{"type":"number"},"tension":{"type":"number"},"height":{"type":"number"},"asym":{"type":"number"}},"required":["w","tone","energy","open","reach","lean","tension","height","asym"],"additionalProperties":false}"#;
        let kinds = [
            r#"{"type":"string","maxLength":220}"#.to_owned(),
            r#"{"type":"string","maxLength":36}"#.to_owned(),
            format!(r#"{{"type":"array","items":{beat},"maxItems":1}}"#),
            format!(r#"{{"type":"array","items":{{"type":"string","enum":{acts}}},"maxItems":2}}"#),
            r#"{"type":"number"}"#.to_owned(),
            r#"{"type":"number"}"#.to_owned(),
            r#"{"type":"number"}"#.to_owned(),
            r#"{"type":"number"}"#.to_owned(),
            r#"{"type":"boolean"}"#.to_owned(),
            r#"{"type":"boolean"}"#.to_owned(),
        ];
        let properties: Vec<String> = ANSWER_KEYS
            .iter()
            .zip(kinds)
            .map(|(key, kind)| format!(r#""{key}":{kind}"#))
            .collect();
        let required: Vec<String> = ANSWER_KEYS.iter().map(|k| format!(r#""{k}""#)).collect();
        format!(
            r#"{{"type":"object","properties":{{{}}},"required":[{}],"additionalProperties":false}}"#,
            properties.join(","),
            required.join(",")
        )
    })
}

/// The schema as a value. Its keys are sorted when written out again; send
/// [`schema_text`] where their order matters.
pub fn schema() -> Value {
    serde_json::from_str(schema_text()).unwrap_or(Value::Null)
}

/// The same answer as a grammar for llama.cpp, without any blanks between
/// the parts and with the numbers of a beat in a row. A schema lets a model
/// spread its answer over thirty lines, which took a third of the writing.
pub fn grammar() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| {
        let acts: Vec<String> = Act::ALL
            .iter()
            .map(|a| format!(r#""\"{}\"""#, a.key()))
            .collect();
        format!(
            r#"root ::= "{{\"reply\":\"" char{{1,220}} "\",\"gesture\":\"" char{{0,36}} "\",\"body\":[" beat? "],\"acts\":[" (act ("," act)?)? "],\"register\":" part ",\"sincerity\":" share ",\"hostility\":" share ",\"argument\":" share ",\"sarcasm\":" bool ",\"denies\":" bool "}}"
beat ::= "[" [0-9] [0-9]? ",\"" char{{0,20}} "\"," share "," part "," share "," part "," share "," part "," part "]"
share ::= "0" ("." [0-9])? | "1"
part ::= "-"? share
bool ::= "true" | "false"
char ::= [^"\\\x00-\x1F\x7F] | "\\" ["\\/]
act ::= {}
"#,
            acts.join(" | ")
        )
    })
}

/// Three lines the player might say, as [`chronicles_mind::dialogue::options`]
/// asks for them.
const OPTIONS_GRAMMAR: &str = r#"root ::= "{\"options\":[\"" char{4,80} "\",\"" char{4,80} "\",\"" char{4,80} "\"]}"
char ::= [^"\\\x00-\x1F\x7F\[\]()*]
"#;

fn options_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"options": {
            "type": "array", "items": {"type": "string"}, "minItems": 3, "maxItems": 3
        }},
        "required": ["options"],
        "additionalProperties": false
    })
}

/// The lines in a model's answer to that, without what does not belong there.
pub fn parse_options(content: &str) -> Vec<String> {
    let text = strip_reasoning(content);
    let value: Option<Value> = json_object(text.trim()).and_then(|o| serde_json::from_str(o).ok());
    let mut lines: Vec<String> = Vec::new();
    let found = value.as_ref().and_then(|v| v["options"].as_array());
    for line in found.into_iter().flatten().filter_map(Value::as_str) {
        let mut open = 0;
        let bare: String = line
            .chars()
            .filter(|c| {
                match c {
                    '[' | '(' => open += 1,
                    ']' | ')' => {
                        open -= 1;
                        return false;
                    }
                    '*' => return false,
                    _ => {}
                }
                open <= 0
            })
            .collect();
        let line = clean_reply(&bare);
        let fits = (2..=120).contains(&line.chars().count());
        if fits && line.chars().any(char::is_alphabetic) && !lines.contains(&line) {
            lines.push(line);
        }
    }
    lines.truncate(chronicles_mind::dialogue::options::OPTIONS);
    lines
}

/// Stands in a request body for the schema until [`encode`] writes it out.
const SCHEMA_SLOT: &str = "@voice-turn-schema@";

/// The request body as text, with the schema in its own key order.
pub fn encode(body: &Value) -> String {
    body.to_string()
        .replace(&format!("\"{SCHEMA_SLOT}\""), schema_text())
}

/// Three short lines are at most this long.
const OPTIONS_TOKENS: u32 = 140;

const ANSWER_FORMAT: &str = "Answer with one JSON object only, with the keys reply, gesture, body, acts, \
register, sincerity, hostility, argument, sarcasm and denies, in that order.";

/// Read a model's answer. Tolerates reasoning blocks, code fences, text
/// around the JSON and a plain-text reply.
pub fn parse_answer(content: &str) -> Result<VoiceTurn, VoiceError> {
    let text = strip_reasoning(content);
    let text = text.trim();
    if let Some(object) = json_object(text) {
        let value: Value = serde_json::from_str(object)
            .map_err(|e| VoiceError::BadAnswer(format!("invalid JSON: {e}")))?;
        let turn = turn_from_value(&value);
        if turn.reply.trim().is_empty() {
            return Err(VoiceError::BadAnswer("the reply is empty".into()));
        }
        return Ok(turn);
    }
    // Some models answer in plain words; take them as the reply.
    let plain = clean_reply(text);
    if plain.is_empty() || plain.contains('{') {
        return Err(VoiceError::BadAnswer("no reply found".into()));
    }
    Ok(VoiceTurn {
        reply: plain,
        ..VoiceTurn::default()
    })
}

fn strip_reasoning(text: &str) -> String {
    let mut out = text.to_owned();
    while let Some(start) = out.find("<think>") {
        match out[start..].find("</think>") {
            Some(end) => out.replace_range(start..start + end + "</think>".len(), ""),
            None => out.truncate(start),
        }
    }
    // A reasoning block whose opening tag the server swallowed.
    if let Some(end) = out.find("</think>") {
        out.replace_range(..end + "</think>".len(), "");
    }
    out
}

/// The first balanced `{...}` in the text, ignoring braces inside strings.
fn json_object(text: &str) -> Option<&str> {
    let start = text.find('{')?;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (i, c) in text[start..].char_indices() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[start..start + i + 1]);
                }
            }
            _ => {}
        }
    }
    None
}

/// A beat written as a bare row of its values, as [`grammar`] asks for it.
fn beat_in_a_row(item: &Value) -> Option<Value> {
    const NAMES: [&str; 9] = [
        "w", "tone", "energy", "open", "reach", "lean", "tension", "height", "asym",
    ];
    let row = item.as_array().filter(|r| r.len() == NAMES.len())?;
    let named = NAMES.iter().map(|n| (*n).to_owned());
    Some(Value::Object(named.zip(row.iter().cloned()).collect()))
}

fn turn_from_value(v: &Value) -> VoiceTurn {
    // Some models nest the reading as the cloud schema did.
    let reading = v.get("reading").filter(|r| r.is_object()).unwrap_or(v);
    let number = |key: &str| {
        reading.get(key).and_then(|x| match x {
            Value::Number(n) => n.as_f64().map(|f| f as f32),
            Value::String(s) => s.trim().parse::<f32>().ok(),
            _ => None,
        })
    };
    let flag = |key: &str| {
        reading.get(key).is_some_and(|x| match x {
            Value::Bool(b) => *b,
            Value::String(s) => s.trim().eq_ignore_ascii_case("true"),
            _ => false,
        })
    };
    let text = |key: &str| {
        v.get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_default()
    };
    let acts = match reading.get("acts") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(|s| s.trim().to_lowercase())
            .collect(),
        Some(Value::String(s)) => s.split(',').map(|x| x.trim().to_lowercase()).collect(),
        _ => Vec::new(),
    };
    let reply = ["reply", "response", "say", "text"]
        .iter()
        .map(|k| text(k))
        .find(|r| !r.trim().is_empty())
        .unwrap_or_default();
    let body = v
        .get("body")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let named = beat_in_a_row(item);
                    let obj = named.as_ref().unwrap_or(item).as_object()?;
                    let f = |k: &str| {
                        obj.get(k)
                            .and_then(|x| x.as_f64().map(|n| n as f32).or_else(|| x.as_str()?.trim().parse().ok()))
                            .unwrap_or(0.0)
                    };
                    let w = obj
                        .get("w")
                        .and_then(|x| x.as_u64().or_else(|| x.as_f64().map(|n| n.max(0.0) as u64)))
                        .unwrap_or(0) as u16;
                    let tone = obj
                        .get("tone")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    Some(
                        chronicles_mind::dialogue::BodyBeat {
                            w,
                            tone,
                            energy: f("energy"),
                            open: f("open"),
                            reach: f("reach"),
                            lean: f("lean"),
                            tension: f("tension"),
                            height: f("height"),
                            asym: f("asym"),
                        }
                        .clamped(),
                    )
                })
                .take(3)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    VoiceTurn {
        acts,
        register: number("register"),
        sincerity: number("sincerity"),
        hostility: number("hostility"),
        argument: number("argument"),
        sarcasm: flag("sarcasm"),
        denies: flag("denies"),
        reply: clean_reply(&reply),
        gesture: text("gesture"),
        body,
    }
}

/// Tidy a reply: no wrapping quotes, no "Name:" prefix copied from the transcript.
fn clean_reply(text: &str) -> String {
    let mut t = text.trim();
    if let Some((head, rest)) = t.split_once(':') {
        let words = head.split_whitespace().count();
        let looks_like_name = (1..=2).contains(&words)
            && head.len() <= 24
            && head.chars().next().is_some_and(char::is_uppercase)
            && head
                .chars()
                .all(|c| c.is_alphabetic() || c == ' ' || c == '\'')
            && !rest.trim().is_empty();
        if looks_like_name {
            t = rest.trim();
        }
    }
    let quotes: &[char] = &['"', '“', '”', '\''];
    if t.len() > 2 && t.starts_with(quotes) && t.ends_with(quotes) {
        t = t.trim_matches(quotes);
    }
    trim_verbose(t.trim())
}

/// Gracefully keep spoken replies concise (at most 2 sentences / 38 spoken words)
/// while preserving `[cue]` tags intact and never cutting mid-tag.
fn trim_verbose(text: &str) -> String {
    let mut spoken_words = 0usize;
    let mut sentence_ends: Vec<(usize, usize)> = Vec::new();
    let mut in_tag = false;
    let mut in_word = false;
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if in_tag {
            if b == b']' {
                in_tag = false;
            }
            i += 1;
            continue;
        }
        if b == b'[' {
            in_tag = true;
            in_word = false;
            i += 1;
            continue;
        }
        let ch = text[i..].chars().next().unwrap();
        let clen = ch.len_utf8();
        if ch.is_whitespace() {
            in_word = false;
        } else {
            if !in_word {
                spoken_words += 1;
                in_word = true;
            }
            if matches!(ch, '.' | '!' | '?') {
                // Skip ellipses ("..." or "..") so dramatic pauses aren't treated as sentence breaks.
                let prev_dot = i > 0 && bytes[i - 1] == b'.';
                let next_dot = bytes.get(i + 1) == Some(&b'.');
                let after = text[i + clen..].chars().next();
                let at_end = after.is_none() || after.is_some_and(char::is_whitespace);
                if !(ch == '.' && (prev_dot || next_dot)) && at_end {
                    sentence_ends.push((i + clen, spoken_words));
                }
            }
        }
        i += clen;
    }

    if spoken_words <= 38 && sentence_ends.len() <= 2 {
        return text.to_owned();
    }

    if let Some(&(first_end, first_words)) = sentence_ends.first()
        && first_words >= 22
    {
        return text[..first_end].trim_end().to_owned();
    }
    if let Some(&(second_end, second_words)) = sentence_ends.get(1)
        && second_words <= 40
    {
        return text[..second_end].trim_end().to_owned();
    }
    if let Some(&(first_end, _)) = sentence_ends.first() {
        return text[..first_end].trim_end().to_owned();
    }

    // Single oversized run-on sentence: cut at a clean clause or word boundary <= 35 spoken words.
    let mut words = 0usize;
    let mut in_tag = false;
    let mut in_word = false;
    let mut last_punct = 0usize;
    let mut last_space = 0usize;
    for (idx, ch) in text.char_indices() {
        if in_tag {
            if ch == ']' {
                in_tag = false;
            }
            continue;
        }
        if ch == '[' {
            in_tag = true;
            in_word = false;
            continue;
        }
        if ch.is_whitespace() {
            if in_word {
                last_space = idx;
                in_word = false;
            }
        } else {
            if !in_word {
                words += 1;
                in_word = true;
            }
            if matches!(ch, ',' | ';') {
                last_punct = idx;
            }
            if words >= 36 {
                break;
            }
        }
    }
    let cut = if last_punct > text.len() / 2 {
        last_punct
    } else if last_space > 0 {
        last_space
    } else {
        return text.to_owned();
    };
    format!("{}.", text[..cut].trim_end_matches([',', ';', ' ']))
}

fn agent(timeout: Duration) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_millis(800)))
        .timeout_global(Some(timeout))
        .build();
    ureq::Agent::new_with_config(config)
}

fn transport(error: ureq::Error, url: &str) -> VoiceError {
    use std::io::ErrorKind;
    match error {
        // Windows takes seconds to refuse a closed local port, so a slow
        // connect means nothing is listening.
        ureq::Error::Timeout(ureq::Timeout::Connect | ureq::Timeout::Resolve) => {
            VoiceError::NoServer(url.to_owned())
        }
        ureq::Error::Timeout(_) => VoiceError::Timeout,
        ureq::Error::ConnectionFailed | ureq::Error::HostNotFound => {
            VoiceError::NoServer(url.to_owned())
        }
        ureq::Error::Io(e)
            if matches!(
                e.kind(),
                ErrorKind::ConnectionRefused
                    | ErrorKind::ConnectionReset
                    | ErrorKind::ConnectionAborted
                    | ErrorKind::NotConnected
                    | ErrorKind::AddrNotAvailable
            ) =>
        {
            VoiceError::NoServer(url.to_owned())
        }
        ureq::Error::Io(e) if e.kind() == ErrorKind::TimedOut => VoiceError::Timeout,
        other => VoiceError::Failed(other.to_string()),
    }
}

fn get(agent: &ureq::Agent, url: &str) -> Result<(u16, String), VoiceError> {
    let mut response = agent.get(url).call().map_err(|e| transport(e, url))?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| transport(e, url))?;
    Ok((status, body))
}

fn post(agent: &ureq::Agent, url: &str, body: &Value) -> Result<(u16, String), VoiceError> {
    let mut response = agent
        .post(url)
        .header("Content-Type", "application/json")
        .send(encode(body))
        .map_err(|e| transport(e, url))?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| transport(e, url))?;
    Ok((status, body))
}

/// A broken read of an answer that was arriving.
fn read_error(error: std::io::Error, url: &str) -> VoiceError {
    if error.kind() == std::io::ErrorKind::TimedOut {
        return VoiceError::Timeout;
    }
    match error
        .into_inner()
        .and_then(|inner| inner.downcast::<ureq::Error>().ok())
    {
        Some(e) => transport(*e, url),
        None => VoiceError::Failed("the answer stopped arriving".into()),
    }
}

/// How a streamed request went.
enum Streamed {
    /// The whole answer, and whether it was cut off by the token limit.
    Answer { content: String, cut: bool },
    /// The server refused the request before writing anything.
    Refused { status: u16, text: String },
}

/// The error text a server put in its body, or the body itself.
fn error_message(body: &str) -> String {
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    let message = parsed.as_ref().and_then(|v| {
        v.get("error")
            .and_then(|e| {
                e.as_str()
                    .or_else(|| e.get("message").and_then(Value::as_str))
            })
            .map(str::to_owned)
    });
    let mut m = message.unwrap_or_else(|| body.trim().to_owned());
    if m.len() > 300 {
        let cut = (0..=300)
            .rev()
            .find(|&i| m.is_char_boundary(i))
            .unwrap_or(0);
        m.truncate(cut);
    }
    m
}

fn base_of(url: &str) -> String {
    let mut base = url.trim().trim_end_matches('/').to_owned();
    for suffix in ["/v1", "/api"] {
        if let Some(stripped) = base.strip_suffix(suffix) {
            base = stripped.to_owned();
        }
    }
    if !base.contains("://") {
        base = format!("http://{base}");
    }
    base
}

/// The models a server offers, or why it did not answer as `api`.
fn list_models(agent: &ureq::Agent, base: &str, api: Api) -> Result<Vec<String>, VoiceError> {
    let (url, list, field) = match api {
        Api::Ollama => (format!("{base}/api/tags"), "models", "name"),
        Api::OpenAi => (format!("{base}/v1/models"), "data", "id"),
    };
    let (status, body) = get(agent, &url)?;
    if status != 200 {
        return Err(VoiceError::Failed(format!("HTTP {status} from {url}")));
    }
    let value: Value = serde_json::from_str(&body)
        .map_err(|_| VoiceError::Failed(format!("{url} did not return JSON")))?;
    let items = value
        .get(list)
        .and_then(Value::as_array)
        .ok_or_else(|| VoiceError::Failed(format!("{url} has no model list")))?;
    Ok(items
        .iter()
        .filter_map(|m| {
            m.get(field)
                .or_else(|| m.get("model"))
                .and_then(Value::as_str)
        })
        .map(str::to_owned)
        .collect())
}

fn same_model(installed: &str, wanted: &str) -> bool {
    installed == wanted
        || installed.strip_suffix(":latest") == Some(wanted)
        || wanted.strip_suffix(":latest") == Some(installed)
}

/// Find a local server and settle which model to use.
pub fn discover(settings: &Settings) -> Result<Endpoint, VoiceError> {
    let agent = agent(Duration::from_secs(4));
    let candidates: Vec<(String, Option<Api>)> = match &settings.url {
        Some(url) => vec![(base_of(url), settings.api)],
        None => LOCAL_SERVERS
            .iter()
            .filter(|(_, api)| settings.api.is_none_or(|a| a == *api))
            .map(|(url, api)| ((*url).to_owned(), Some(*api)))
            .collect(),
    };
    let mut tried = Vec::new();
    for (base, api) in candidates {
        let apis = match api {
            Some(a) => vec![a],
            None => vec![Api::Ollama, Api::OpenAi],
        };
        for api in apis {
            match list_models(&agent, &base, api) {
                Ok(installed) => return choose(base, api, installed, settings),
                // Nothing listens here; do not knock twice.
                Err(VoiceError::NoServer(_)) => break,
                Err(_) => {}
            }
        }
        tried.push(base);
    }
    Err(VoiceError::NoServer(tried.join(", ")))
}

fn choose(
    base: String,
    api: Api,
    installed: Vec<String>,
    settings: &Settings,
) -> Result<Endpoint, VoiceError> {
    let model = match (api, &settings.model) {
        (Api::Ollama, wanted) => {
            let wanted = wanted.as_deref().unwrap_or(DEFAULT_MODEL);
            match installed.iter().find(|m| same_model(m, wanted)) {
                Some(found) => found.clone(),
                None => {
                    return Err(VoiceError::NoModel {
                        model: wanted.to_owned(),
                        installed,
                    });
                }
            }
        }
        // OpenAI-compatible servers usually serve what they were started with.
        (Api::OpenAi, Some(wanted)) => wanted.clone(),
        (Api::OpenAi, None) => installed
            .first()
            .cloned()
            .unwrap_or_else(|| "local".to_owned()),
    };
    Ok(Endpoint { base, api, model })
}

/// Talks to one endpoint. Remembers what the server would not accept.
pub struct Client {
    agent: ureq::Agent,
    endpoint: Endpoint,
    settings: Settings,
    /// Ollama refused the `think` switch, so it is left out.
    no_think: bool,
    /// How an OpenAI-compatible server is asked for JSON: 0 by schema, 1 any object, 2 not at all.
    format: u8,
    /// The server is llama.cpp's own, which takes a [`grammar`]. Learned
    /// while warming up, which only needs a shared client.
    strict: AtomicBool,
}

impl Client {
    pub fn new(endpoint: Endpoint, settings: Settings) -> Client {
        Client {
            agent: agent(settings.timeout),
            endpoint,
            settings,
            no_think: false,
            format: 0,
            strict: AtomicBool::new(false),
        }
    }

    pub fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    /// Load the model before the first line, so the player waits less.
    pub fn warm_up(&self) {
        if self.endpoint.api == Api::OpenAi {
            // Nobody but llama-server tells its properties there.
            let probe = agent(Duration::from_secs(3));
            let answer = get(&probe, &format!("{}/props", self.endpoint.base));
            let strict = answer.is_ok_and(|(status, body)| {
                status == 200 && body.contains("default_generation_settings")
            });
            self.strict.store(strict, Ordering::Relaxed);
        }
        match self.endpoint.api {
            Api::Ollama => {
                let url = format!("{}/api/generate", self.endpoint.base);
                let _ = post(
                    &self.agent,
                    &url,
                    &json!({"model": self.endpoint.model, "keep_alive": KEEP_ALIVE}),
                );
            }
            // Compile the JSON grammar once and prefill the real system prompt
            // into the KV-cache instead of polluting it with filler text.
            Api::OpenAi => {
                let (url, mut body) = self.request(
                    chronicles_mind::dialogue::Conversation::system(),
                    "",
                    "...",
                );
                body["max_tokens"] = json!(1);
                let _ = post(&agent(Duration::from_secs(600)), &url, &body);
            }
        }
    }

    fn messages(system: &str, dossier: &str, moment: &str) -> Value {
        json!([
            {"role": "system", "content": format!("{system}\n\n{dossier}")},
            {"role": "user", "content": format!("{moment}\n{ANSWER_FORMAT}")}
        ])
    }

    /// The request for one line: its URL and body.
    pub fn request(&self, system: &str, dossier: &str, moment: &str) -> (String, Value) {
        let e = &self.endpoint;
        let s = &self.settings;
        let messages = Self::messages(system, dossier, moment);
        match e.api {
            Api::Ollama => {
                let mut body = json!({
                    "model": e.model,
                    "messages": messages,
                    "stream": false,
                    "format": SCHEMA_SLOT,
                    "keep_alive": KEEP_ALIVE,
                    "options": {
                        "temperature": s.temperature,
                        "num_ctx": s.context,
                        "num_predict": s.max_tokens,
                    },
                });
                if !self.no_think {
                    // Conversation wants quick turns; hybrid models skip their reasoning.
                    body["think"] = json!(false);
                }
                (format!("{}/api/chat", e.base), body)
            }
            Api::OpenAi => {
                let mut body = json!({
                    "model": e.model,
                    "messages": messages,
                    "stream": false,
                    "temperature": s.temperature,
                    "max_tokens": s.max_tokens,
                });
                match self.format {
                    0 if self.strict.load(Ordering::Relaxed) => {
                        body["grammar"] = json!(grammar());
                        body["chat_template_kwargs"] = json!({"enable_thinking": false});
                    }
                    0 => {
                        body["response_format"] = json!({
                            "type": "json_schema",
                            "json_schema": {"name": "voice_turn", "strict": true, "schema": SCHEMA_SLOT},
                        });
                        body["chat_template_kwargs"] = json!({"enable_thinking": false});
                    }
                    1 => body["response_format"] = json!({"type": "json_object"}),
                    _ => {}
                }
                (format!("{}/v1/chat/completions", e.base), body)
            }
        }
    }

    /// Read the instructions and a person's dossier into the server's prompt
    /// cache, so the first line of a conversation with them only has the
    /// moment left to read.
    pub fn prime(&self, system: &str, dossier: &str) {
        self.prime_ahead(system, dossier, "");
    }

    /// Like [`Client::prime`], and with it what the next moment is known to
    /// begin with, if anything.
    pub fn prime_ahead(&self, system: &str, dossier: &str, ahead: &str) {
        let (url, mut body) = self.request(system, dossier, "...");
        if !ahead.is_empty() {
            body["messages"][1]["content"] = json!(ahead);
        }
        match self.endpoint.api {
            Api::Ollama => body["options"]["num_predict"] = json!(1),
            Api::OpenAi => body["max_tokens"] = json!(1),
        }
        let _ = post(&self.agent, &url, &body);
    }

    /// Ask for what the player might say next. `wanted` is asked after every
    /// piece of the answer and returns `false` to stop the model.
    pub fn suggest(
        &self,
        system: &str,
        dossier: &str,
        moment: &str,
        wanted: &dyn Fn() -> bool,
    ) -> Result<Vec<String>, VoiceError> {
        let (url, mut body) = self.request(system, dossier, "");
        body["messages"][1]["content"] = json!(moment);
        body["stream"] = json!(true);
        match self.endpoint.api {
            Api::Ollama => {
                body["format"] = options_schema();
                body["options"]["num_predict"] = json!(OPTIONS_TOKENS);
            }
            Api::OpenAi => {
                body["max_tokens"] = json!(OPTIONS_TOKENS);
                if body.get("grammar").is_some() {
                    body["grammar"] = json!(OPTIONS_GRAMMAR);
                } else if self.format == 0 {
                    body["response_format"]["json_schema"] =
                        json!({"name": "options", "strict": true, "schema": options_schema()});
                }
            }
        }
        match self.stream(&url, &body, &mut |_| wanted())? {
            Streamed::Answer { content, .. } => {
                let lines = parse_options(&content);
                if lines.is_empty() {
                    Err(VoiceError::BadAnswer("no lines to choose from".into()))
                } else {
                    Ok(lines)
                }
            }
            Streamed::Refused { status, text } => Err(VoiceError::Failed(format!(
                "HTTP {status}: {}",
                error_message(&text)
            ))),
        }
    }

    /// Ask the model for one line. Blocks until it answers.
    pub fn ask(&mut self, system: &str, dossier: &str, moment: &str) -> Result<Spoken, VoiceError> {
        self.ask_streaming(system, dossier, moment, &mut |_| true)
    }

    /// Ask the model for one line and read the answer as it is written.
    /// `heard` sees the gesture and reply so far after every piece, and
    /// returns `false` to stop the model.
    pub fn ask_streaming(
        &mut self,
        system: &str,
        dossier: &str,
        moment: &str,
        heard: &mut dyn FnMut(&Partial) -> bool,
    ) -> Result<Spoken, VoiceError> {
        for _ in 0..4 {
            let (url, mut body) = self.request(system, dossier, moment);
            body["stream"] = json!(true);
            let (status, text) = match self.stream(&url, &body, heard)? {
                Streamed::Answer { content, cut } => {
                    return match parse_answer(&content) {
                        Ok(turn) => Ok(turn.into_spoken()),
                        Err(_) if cut => Err(VoiceError::CutOff),
                        Err(e) => Err(e),
                    };
                }
                Streamed::Refused { status, text } => (status, text),
            };
            let message = error_message(&text);
            match self.endpoint.api {
                Api::Ollama if status == 404 => {
                    return Err(VoiceError::NoModel {
                        model: self.endpoint.model.clone(),
                        installed: Vec::new(),
                    });
                }
                Api::Ollama if !self.no_think && message.to_lowercase().contains("think") => {
                    self.no_think = true;
                }
                Api::OpenAi if self.strict.load(Ordering::Relaxed) && (400..500).contains(&status) => {
                    self.strict.store(false, Ordering::Relaxed);
                }
                Api::OpenAi if (400..500).contains(&status) && status != 404 && self.format < 2 => {
                    self.format += 1;
                }
                _ => return Err(VoiceError::Failed(format!("HTTP {status}: {message}"))),
            }
        }
        Err(VoiceError::Failed(
            "the server rejected every request form".into(),
        ))
    }

    /// Send a streamed request and gather the answer piece by piece.
    fn stream(
        &self,
        url: &str,
        body: &Value,
        heard: &mut dyn FnMut(&Partial) -> bool,
    ) -> Result<Streamed, VoiceError> {
        let mut response = self
            .agent
            .post(url)
            .header("Content-Type", "application/json")
            .send(encode(body))
            .map_err(|e| transport(e, url))?;
        let status = response.status().as_u16();
        if status != 200 {
            let text = response
                .body_mut()
                .read_to_string()
                .map_err(|e| transport(e, url))?;
            return Ok(Streamed::Refused { status, text });
        }
        let mut reader = BufReader::new(response.into_body().into_reader());
        let mut content = String::new();
        let mut cut = false;
        let mut line = String::new();
        loop {
            line.clear();
            if reader
                .read_line(&mut line)
                .map_err(|e| read_error(e, url))?
                == 0
            {
                break;
            }
            // Server-sent events for the OpenAI form, one object a line for Ollama.
            let data = line.trim();
            let data = data.strip_prefix("data:").map_or(data, str::trim);
            if data == "[DONE]" {
                break;
            }
            let Ok(value) = serde_json::from_str::<Value>(data) else {
                continue;
            };
            if let Some(error) = value.get("error") {
                let text = error.to_string();
                return Ok(Streamed::Refused {
                    status: 500,
                    text: error_message(&format!(r#"{{"error":{text}}}"#)),
                });
            }
            let (piece, finish) = match self.endpoint.api {
                // A server that ignores `stream` sends the whole message at once.
                Api::OpenAi => (
                    value["choices"][0]["delta"]["content"]
                        .as_str()
                        .or(value["choices"][0]["message"]["content"].as_str()),
                    value["choices"][0]["finish_reason"].as_str(),
                ),
                Api::Ollama => (
                    value["message"]["content"].as_str(),
                    (value["done"] == true)
                        .then(|| value["done_reason"].as_str().unwrap_or("stop")),
                ),
            };
            if let Some(piece) = piece.filter(|p| !p.is_empty()) {
                content.push_str(piece);
                if !heard(&partial(&content)) {
                    // Dropping the connection stops the model.
                    return Err(VoiceError::Cancelled);
                }
            }
            if let Some(finish) = finish {
                cut = finish == "length";
                if self.endpoint.api == Api::Ollama {
                    break;
                }
            }
        }
        Ok(Streamed::Answer { content, cut })
    }
}

/// A request waiting in the voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ticket(u64);

struct Job {
    id: u64,
    system: String,
    dossier: String,
    moment: String,
}

enum Work {
    Line(Job),
    /// What the player might say next. Any line goes before it.
    Options(Job),
    Prime {
        system: String,
        dossier: String,
        ahead: String,
    },
}

enum Note {
    /// The model is loaded and warm, or the reason it never will be.
    Up(Result<(), VoiceError>),
    Heard(u64, Partial),
    Done(u64, Result<Spoken, VoiceError>),
    Options(u64, Vec<String>),
}

/// A voice running on a background thread.
pub struct Voice {
    jobs: Option<Sender<Work>>,
    done: Receiver<Note>,
    ready: BTreeMap<u64, Result<Spoken, VoiceError>>,
    heard: BTreeMap<u64, Partial>,
    /// The last lines written for the player, empty if none came of it.
    options: Option<(u64, Vec<String>)>,
    /// Only the last ones asked for are still wanted.
    asked: Arc<AtomicU64>,
    /// Whether the model came up; `None` while it loads.
    up: Option<Result<(), VoiceError>>,
    /// Lines with a lower id are no longer wanted.
    cancelled: Arc<AtomicU64>,
    /// Player lines queued for the worker so stale primes are skipped immediately.
    pending_lines: Arc<AtomicU64>,
    next: u64,
    worker: Option<JoinHandle<()>>,
    /// The llama.cpp server this voice started, stopped when it is dropped.
    server: Option<launch::Server>,
    pub endpoint: Endpoint,
    pub settings: Settings,
    /// The install it started, if it started one.
    pub launched: Option<Install>,
}

/// The game's own model server, as the worker holds it.
struct Own {
    install: Install,
    server: launch::Server,
    /// Where to start it; `None` as long as another window's is used.
    port: Option<u16>,
}

impl Own {
    /// Starts the model again if it is gone: the graphics driver may have
    /// failed, or the window that it belonged to was closed. True if it is
    /// there again.
    fn revive(&mut self, client: &mut Client) -> bool {
        if launch::alive(&client.endpoint.base) {
            return false;
        }
        let Ok(port) = launch::port() else {
            return false;
        };
        self.server.reap();
        if let Err(e) = self.server.run(&self.install, port, &client.settings) {
            eprintln!("voice: the language model could not be started again: {e}");
            return false;
        }
        self.port = Some(port);
        client.endpoint = launch::endpoint(&self.install, port);
        client.warm_up();
        true
    }
}

impl Voice {
    /// The game's own model, or what [`Settings::from_env`] asks for instead.
    pub fn from_env() -> Result<Voice, VoiceError> {
        Voice::find(Settings::from_env())
    }

    /// The model in `tools/llm` is a part of the game: it is started with it
    /// and ends with it, whatever other servers run on this computer. Those
    /// are only looked for when it is not installed, or when the settings
    /// name another address, interface or model.
    pub fn find(settings: Settings) -> Result<Voice, VoiceError> {
        let named = settings.url.is_some() || settings.api.is_some() || settings.model.is_some();
        if settings.launch
            && !named
            && let Some(install) = launch::find_install(&settings)
        {
            // Another window of the game has it loaded. A second copy would
            // take another 3 GB of the graphics memory.
            return match launch::shared(&install) {
                Some(port) => Ok(Voice::share(install, port, settings)),
                None => Voice::launch(install, settings),
            };
        }
        discover(&settings).map(|endpoint| Voice::start(endpoint, settings))
    }

    /// Speak through the same model that another window of the game started.
    /// Should that window be closed, this voice starts its own.
    fn share(install: Install, port: u16, settings: Settings) -> Voice {
        let server = launch::Server::default();
        let own = Own {
            install: install.clone(),
            server: server.clone(),
            port: None,
        };
        let mut voice = Voice::spawn(launch::endpoint(&install, port), settings, Some(own));
        voice.server = Some(server);
        voice
    }

    /// Start the llama.cpp server of `install` and a voice on it. Returns at
    /// once; the model loads on the worker and the first answer waits for it.
    pub fn launch(install: Install, settings: Settings) -> Result<Voice, VoiceError> {
        let port = launch::port()?;
        let server = launch::Server::default();
        let own = Own {
            install: install.clone(),
            server: server.clone(),
            port: Some(port),
        };
        let mut voice = Voice::spawn(launch::endpoint(&install, port), settings, Some(own));
        voice.server = Some(server);
        voice.launched = Some(install);
        Ok(voice)
    }

    /// Start a worker for this endpoint. It loads the model at once.
    pub fn start(endpoint: Endpoint, settings: Settings) -> Voice {
        Voice::spawn(endpoint, settings, None)
    }

    fn spawn(
        endpoint: Endpoint,
        settings: Settings,
        mut own: Option<Own>,
    ) -> Voice {
        let (jobs, inbox) = mpsc::channel::<Work>();
        let (outbox, done) = mpsc::channel::<Note>();
        let cancelled = Arc::new(AtomicU64::new(0));
        let dropped = cancelled.clone();
        let pending_lines = Arc::new(AtomicU64::new(0));
        let waiting_lines = pending_lines.clone();
        let asked = Arc::new(AtomicU64::new(0));
        let newest = asked.clone();
        let mut client = Client::new(endpoint.clone(), settings.clone());
        let worker = std::thread::Builder::new()
            .name("chronicles-voice".into())
            .spawn(move || {
                if let Some((own, port)) = own.as_ref().and_then(|o| Some((o, o.port?))) {
                    if let Err(e) = own.server.run(&own.install, port, &client.settings) {
                        let _ = outbox.send(Note::Up(Err(e.clone())));
                        // Every line asked of a server that never came up gets the reason.
                        while let Ok(work) = inbox.recv() {
                            if let Work::Line(job) = work {
                                waiting_lines.fetch_sub(1, Ordering::SeqCst);
                                if outbox.send(Note::Done(job.id, Err(e.clone()))).is_err() {
                                    break;
                                }
                            }
                        }
                        return;
                    }
                }
                client.warm_up();
                let _ = outbox.send(Note::Up(Ok(())));
                let mut queued = std::collections::VecDeque::new();
                while let Some(work) = queued.pop_front().or_else(|| inbox.recv().ok()) {
                    queued.extend(inbox.try_iter());
                    let job = match work {
                        // Reading ahead is only worth it while nothing else
                        // waits: a later person or a line supersedes it.
                        Work::Prime { .. }
                            if !queued.is_empty() || waiting_lines.load(Ordering::SeqCst) > 0 =>
                        {
                            continue;
                        }
                        Work::Prime {
                            system,
                            dossier,
                            ahead,
                        } => {
                            client.prime_ahead(&system, &dossier, &ahead);
                            continue;
                        }
                        Work::Options(job) => {
                            let wanted = || {
                                waiting_lines.load(Ordering::SeqCst) == 0
                                    && newest.load(Ordering::SeqCst) == job.id
                            };
                            let lines = if wanted() {
                                client.suggest(&job.system, &job.dossier, &job.moment, &wanted)
                            } else {
                                Err(VoiceError::Cancelled)
                            };
                            let lines = lines.unwrap_or_default();
                            if outbox.send(Note::Options(job.id, lines)).is_err() {
                                break;
                            }
                            continue;
                        }
                        Work::Line(job) => {
                            waiting_lines.fetch_sub(1, Ordering::SeqCst);
                            job
                        }
                    };
                    let wanted = || job.id >= dropped.load(Ordering::SeqCst);
                    let mut last = Partial::default();
                    let mut ask = |client: &mut Client| {
                        if !wanted() {
                            return Err(VoiceError::Cancelled);
                        }
                        client.ask_streaming(&job.system, &job.dossier, &job.moment, &mut |p| {
                            if *p != last {
                                last = p.clone();
                                let _ = outbox.send(Note::Heard(job.id, last.clone()));
                            }
                            wanted()
                        })
                    };
                    let mut result = ask(&mut client);
                    if matches!(result, Err(VoiceError::Failed(_) | VoiceError::NoServer(_)))
                        && let Some(own) = &mut own
                        && own.revive(&mut client)
                    {
                        result = ask(&mut client);
                    }
                    if outbox.send(Note::Done(job.id, result)).is_err() {
                        break;
                    }
                }
            })
            .ok();
        Voice {
            jobs: Some(jobs),
            done,
            ready: BTreeMap::new(),
            heard: BTreeMap::new(),
            options: None,
            asked,
            up: None,
            cancelled,
            pending_lines,
            next: 0,
            worker,
            server: None,
            endpoint,
            settings,
            launched: None,
        }
    }

    /// Queue a line for the voice. Returns at once.
    pub fn ask(&mut self, system: &str, dossier: &str, moment: &str) -> Ticket {
        let id = self.next;
        self.next += 1;
        let job = Job {
            id,
            system: system.to_owned(),
            dossier: dossier.to_owned(),
            moment: moment.to_owned(),
        };
        self.pending_lines.fetch_add(1, Ordering::SeqCst);
        if self
            .jobs
            .as_ref()
            .is_none_or(|tx| tx.send(Work::Line(job)).is_err())
        {
            self.pending_lines.fetch_sub(1, Ordering::SeqCst);
            self.ready.insert(id, Err(VoiceError::Closed));
        }
        Ticket(id)
    }

    /// Have three lines written that the player might say next, once no line
    /// waits for an answer. `moment` is what
    /// [`chronicles_mind::dialogue::Conversation::options`] asks for; reading
    /// it also reads ahead for the next line. Returns at once.
    pub fn suggest(&mut self, system: &str, dossier: &str, moment: &str) -> Ticket {
        let id = self.next;
        self.next += 1;
        self.asked.store(id, Ordering::SeqCst);
        self.options = None;
        let job = Job {
            id,
            system: system.to_owned(),
            dossier: dossier.to_owned(),
            moment: moment.to_owned(),
        };
        let sent = self.jobs.as_ref().map(|tx| tx.send(Work::Options(job)));
        if !matches!(sent, Some(Ok(()))) {
            self.options = Some((id, Vec::new()));
        }
        Ticket(id)
    }

    /// Those lines, once they are written; none if it came to nothing.
    /// Never blocks.
    pub fn suggested(&mut self, ticket: Ticket) -> Option<Vec<String>> {
        self.drain();
        self.options.take_if(|(id, _)| *id == ticket.0).map(|o| o.1)
    }

    /// Read the instructions and a dossier into the model's prompt cache
    /// ahead of a conversation. Returns at once.
    pub fn prime(&mut self, system: &str, dossier: &str) {
        self.prime_ahead(system, dossier, "");
    }

    /// Like [`Voice::prime`], and with it what the next moment is known to
    /// begin with ([`chronicles_mind::dialogue::Conversation::ahead`]).
    pub fn prime_ahead(&mut self, system: &str, dossier: &str, ahead: &str) {
        if let Some(tx) = &self.jobs {
            let _ = tx.send(Work::Prime {
                system: system.to_owned(),
                dossier: dossier.to_owned(),
                ahead: ahead.to_owned(),
            });
        }
    }

    /// Stop writing this answer, or skip it if it has not begun.
    pub fn cancel(&mut self, ticket: Ticket) {
        self.cancelled.fetch_max(ticket.0 + 1, Ordering::SeqCst);
        self.heard.remove(&ticket.0);
    }

    fn note(&mut self, note: Note) {
        match note {
            Note::Up(up) => self.up = Some(up),
            Note::Heard(id, partial) => {
                if !self.ready.contains_key(&id) {
                    self.heard.insert(id, partial);
                }
            }
            Note::Done(id, result) => {
                self.ready.insert(id, result);
            }
            Note::Options(id, lines) => self.options = Some((id, lines)),
        }
    }

    fn drain(&mut self) {
        while let Ok(note) = self.done.try_recv() {
            self.note(note);
        }
    }

    /// Whether the model is loaded and warm: `None` while it loads, then
    /// `Some(Ok(()))`, or the reason it never came up. Lines asked before
    /// then wait for it. Never blocks.
    pub fn up(&mut self) -> Option<Result<(), VoiceError>> {
        self.drain();
        self.up.clone()
    }

    /// What has arrived so far of an answer still being written. Never blocks.
    pub fn heard(&mut self, ticket: Ticket) -> Option<&Partial> {
        self.drain();
        self.heard.get(&ticket.0)
    }

    /// The answer, if it has arrived. Never blocks.
    pub fn try_take(&mut self, ticket: Ticket) -> Option<Result<Spoken, VoiceError>> {
        self.drain();
        let result = self.ready.remove(&ticket.0);
        if result.is_some() {
            self.heard.remove(&ticket.0);
        }
        result
    }

    /// Wait up to `timeout` for the answer.
    pub fn wait(&mut self, ticket: Ticket, timeout: Duration) -> Result<Spoken, VoiceError> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(result) = self.try_take(ticket) {
                return result;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            match self.done.recv_timeout(left) {
                Ok(note) => self.note(note),
                Err(RecvTimeoutError::Timeout) => return Err(VoiceError::Timeout),
                Err(RecvTimeoutError::Disconnected) => {
                    return self.try_take(ticket).unwrap_or(Err(VoiceError::Closed));
                }
            }
        }
    }

    /// Ask and wait. For tools and tests; a game should use `ask` and `try_take`.
    pub fn speak(
        &mut self,
        system: &str,
        dossier: &str,
        moment: &str,
    ) -> Result<Spoken, VoiceError> {
        let ticket = self.ask(system, dossier, moment);
        // Room for the model to load on the first line.
        let timeout = self.settings.timeout * 2 + Duration::from_secs(5);
        self.wait(ticket, timeout)
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        // Closing the queue ends the worker after any request in flight; it is
        // not joined, so quitting never waits on the model.
        self.jobs.take();
        self.worker.take();
        if let Some(server) = self.server.take() {
            server.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the model in `tools/llm`. Runs on the processor, so that it does
    /// not disturb a game that has the graphics card.
    #[test]
    #[ignore = "starts the installed language model"]
    fn the_games_own_model_comes_back_after_a_crash_and_ends_with_the_voice() {
        let settings = Settings {
            gpu_layers: 0,
            context: 2048,
            ..Settings::default()
        };
        let install = launch::find_install(&settings).expect("installed");
        let mut voice = Voice::launch(install, settings).unwrap();
        let server = voice.server.clone().unwrap();
        let answer = |voice: &mut Voice| {
            let ticket = voice.ask("Answer in JSON.", "Selena is a baker.", "Player: Hi!");
            let start = std::time::Instant::now();
            loop {
                if let Some(done) = voice.try_take(ticket) {
                    return done;
                }
                assert!(start.elapsed().as_secs() < 200);
                std::thread::sleep(Duration::from_millis(50));
            }
        };
        assert!(!answer(&mut voice).unwrap().reply.is_empty());
        server.reap();
        assert!(!answer(&mut voice).unwrap().reply.is_empty());
        let base = format!("http://127.0.0.1:{}", server.port());
        assert!(launch::alive(&base));
        drop(voice);
        assert!(!launch::alive(&base));
    }

    #[test]
    fn answers_are_read_leniently() {
        let fenced = "<think>hm</think>\n```json\n{\"acts\":[\"ask\"],\"register\":0.2,\"sincerity\":\"0.8\",\"hostility\":0,\"argument\":0,\"sarcasm\":false,\"denies\":false,\"reply\":\"Saka: \\\"Anak-anak perlu makan {dulu}.\\\"\",\"gesture\":\"*menghela napas*\"}\n```";
        let turn = parse_answer(fenced).unwrap();
        assert_eq!(turn.reply, "Anak-anak perlu makan {dulu}.");
        assert_eq!(turn.sincerity, Some(0.8));
        let spoken = turn.into_spoken();
        assert_eq!(spoken.gesture, "menghela napas");
        assert!(spoken.reading.is_some());

        let plain = parse_answer("Nanti saja, kisanak. Rumah belum beres.").unwrap();
        assert!(!plain.has_reading());
        assert!(plain.into_spoken().reading.is_none());

        let nested = parse_answer(
            r#"{"reading":{"acts":["greet"],"register":0.5},"reply":"Salam.","gesture":""}"#,
        )
        .unwrap();
        assert_eq!(nested.acts, vec!["greet"]);
        assert!(parse_answer("{\"reply\": \"\"}").is_err());
        assert!(parse_answer("").is_err());
    }

    #[test]
    fn lines_to_choose_from_are_cleaned() {
        let lines = parse_options(
            r#"{"options":["[smile] Halo, apa kabar?","Player: Kenapa begitu?","(pergi) Aku pamit.","Lebih"]}"#,
        );
        assert_eq!(lines, ["Halo, apa kabar?", "Kenapa begitu?", "Aku pamit."]);
        assert_eq!(parse_options(r#"{"options":["Ya.","Ya.",""," ... "]}"#), ["Ya."]);
        assert!(parse_options("Ya, tentu.").is_empty());
        assert!(OPTIONS_GRAMMAR.contains(r#""{\"options\":[\"" char{4,80}"#));
        assert!(OPTIONS_GRAMMAR.contains(r#"[^"\\\x00-\x1F"#));
    }

    #[test]
    fn the_schema_asks_for_the_gesture_and_reply_first() {
        let body = json!({"response_format": {"schema": SCHEMA_SLOT}, "x": 1});
        let text = encode(&body);
        let at = |key: &str| text.find(&format!("\"{key}\":{{")).unwrap();
        assert!(at("reply") < at("gesture") && at("gesture") < at("acts"));
        assert!(at("acts") < at("register") && at("sarcasm") < at("denies"));
        let back: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            back["response_format"]["schema"]["required"]
                .as_array()
                .unwrap()
                .len(),
            10
        );
        assert_eq!(schema()["type"], "object");
    }

    #[test]
    fn a_short_answer_from_the_grammar_is_read_like_a_long_one() {
        let row = parse_answer(r#"{"reply":"[smile] Mari.","gesture":"","body":[[1,"warm open palms",0.6,0.4,0.2,-0.1,0.1,0,-0.2]],"acts":["greet"],"register":0.2,"sincerity":0.9,"hostility":0,"argument":0,"sarcasm":false,"denies":false}"#).unwrap();
        assert_eq!(row.body.len(), 1);
        assert_eq!((row.body[0].w, row.body[0].asym), (1, -0.2));
        assert_eq!(row.body[0].tone, "warm open palms");
        // A row that is not whole is left out, and the reply is kept.
        let torn = parse_answer(r#"{"reply":"Mari.","body":[[1,"warm"]]}"#).unwrap();
        assert!(torn.body.is_empty());
        for key in ANSWER_KEYS {
            assert!(grammar().contains(&format!(r#"\"{key}\":"#)), "{key}");
        }
    }

    #[test]
    fn a_reply_is_read_while_it_is_still_being_written() {
        let whole = r#"{"gesture": "*mengangguk*", "reply": "Sena: \"Hujan \u0064eras,\nkisanak.\"", "acts": ["greet"]}"#;
        let mut seen = Vec::new();
        for end in 0..=whole.len() {
            if whole.is_char_boundary(end) {
                seen.push(partial(&whole[..end]));
            }
        }
        let last = seen.last().unwrap();
        assert_eq!(last.gesture, "mengangguk");
        assert_eq!(last.reply, "Hujan deras,\nkisanak.");
        assert!(last.said);
        // The name prefix never shows, and the reply only ever grows.
        let mut before = String::new();
        for p in &seen {
            assert!(!p.reply.contains("Sena"), "{p:?}");
            if !p.said {
                assert!(
                    p.reply.starts_with(&before) || before.is_empty(),
                    "{before:?} then {:?}",
                    p.reply
                );
                before = p.reply.clone();
            }
        }
        assert!(seen.iter().any(|p| !p.said && p.reply.starts_with("Hujan")));
        // A string that only looks like a key is not read as one.
        let tricky = partial(r#"{"gesture": "says \"reply\": no", "reply": "Ya"}"#);
        assert_eq!(tricky.reply, "Ya");
        assert_eq!(partial("").reply, "");
    }

    #[test]
    fn addresses_are_normalised() {
        assert_eq!(base_of("localhost:11434/"), "http://localhost:11434");
        assert_eq!(base_of("http://127.0.0.1:8080/v1"), "http://127.0.0.1:8080");
        assert!(
            same_model("qwen3:4b:latest", "qwen3:4b") || same_model("mistral:latest", "mistral")
        );
    }

    #[test]
    fn verbose_replies_are_trimmed_to_two_concise_sentences_preserving_cue_tags() {
        let defaults = Settings::default();
        assert!(defaults.max_tokens >= 512, "the longest answer has to fit");
        assert!(schema_text().contains(r#""maxLength":220"#));
        assert!(schema_text().contains(r#""body":"#));

        let short = "[smile] Pagi cerah. Kau mau ke sungai?";
        assert_eq!(clean_reply(short), short);

        let verbose = "[smile] Pagi ini udara sangat dingin. [worried] Aku khawatir api kita padam. Selain itu kemarin aku melihat jejak babi hutan dekat bukit sana. Nanti sore kita mungkin harus berburu lagi.";
        assert_eq!(
            clean_reply(verbose),
            "[smile] Pagi ini udara sangat dingin. [worried] Aku khawatir api kita padam."
        );
    }

    #[test]
    fn parse_answer_reads_and_clamps_llm_body_beats_with_backward_compat() {
        let with_body = r#"{
            "reply": "[smile] Lihatlah bukit sana, indah sekali!",
            "gesture": "menunjuk bukit",
            "body": [
                {"w": 0, "tone": "wide warm open", "energy": 1.8, "open": 0.9, "reach": 0.8, "lean": 0.3, "tension": -0.5, "height": 0.4, "asym": 0.2},
                {"w": 3, "tone": "sharp point", "energy": 0.7, "open": 0.2, "reach": 1.0, "lean": 0.5, "tension": 0.6, "height": 0.2, "asym": -0.8}
            ],
            "acts": ["greet"],
            "register": 0.2,
            "sincerity": 0.9,
            "hostility": 0.0,
            "argument": 0.0,
            "sarcasm": false,
            "denies": false
        }"#;
        let parsed = parse_answer(with_body).unwrap();
        assert_eq!(parsed.body.len(), 2);
        assert_eq!(parsed.body[0].w, 0);
        assert_eq!(parsed.body[0].energy, 1.0, "energy clamped to <= 1.0");
        assert_eq!(parsed.body[0].tension, 0.0, "tension clamped to >= 0.0");
        assert_eq!(parsed.body[1].tone, "sharp point");

        let legacy = r#"{"reply": "Baik.", "gesture": "", "acts": ["agree"], "register": 0, "sincerity": 0.8, "hostility": 0, "argument": 0, "sarcasm": false, "denies": false}"#;
        let old_parsed = parse_answer(legacy).unwrap();
        assert!(old_parsed.body.is_empty());
    }
}
