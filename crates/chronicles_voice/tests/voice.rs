//! The voice against a small in-process HTTP server that plays Ollama or an
//! OpenAI-compatible server. No model or network is needed.
use chronicles_mind::Society;
use chronicles_mind::culture::CultureKey;
use chronicles_mind::dialogue::Conversation;
use chronicles_mind::era::Era;
use chronicles_mind::lang::Lang;
use chronicles_mind::soul::{Rank, Sex};
use chronicles_voice::{
    Api, Client, DEFAULT_MODEL, Endpoint, Settings, Voice, VoiceError, discover,
};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// A canned reply for requests whose path starts with `path`, used once.
struct Route {
    method: &'static str,
    path: &'static str,
    status: u16,
    body: String,
}

fn route(method: &'static str, path: &'static str, status: u16, body: Value) -> Route {
    Route {
        method,
        path,
        status,
        body: body.to_string(),
    }
}

type Log = Arc<Mutex<Vec<(String, String, Value)>>>;

/// Serve the routes in order of arrival; unknown requests get 404.
fn serve(routes: Vec<Route>) -> (String, Log) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let log: Log = Arc::default();
    let seen = log.clone();
    std::thread::spawn(move || {
        let mut routes = routes;
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            if reader.read_line(&mut request_line).is_err() {
                continue;
            }
            let mut length = 0usize;
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                    break;
                }
                if let Some((name, value)) = header.split_once(':') {
                    if name.eq_ignore_ascii_case("content-length") {
                        length = value.trim().parse().unwrap_or(0);
                    }
                }
            }
            let mut body = vec![0; length];
            let _ = reader.read_exact(&mut body);
            let mut parts = request_line.split_whitespace();
            let method = parts.next().unwrap_or("").to_owned();
            let path = parts.next().unwrap_or("").to_owned();
            let json: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            seen.lock()
                .unwrap()
                .push((method.clone(), path.clone(), json));
            let (status, reply) = match routes
                .iter()
                .position(|r| r.method == method && path.starts_with(r.path))
            {
                Some(i) => {
                    let r = routes.remove(i);
                    (r.status, r.body)
                }
                None => (404, json!({"error": "not found"}).to_string()),
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
        }
    });
    (base, log)
}

fn answer() -> String {
    json!({
        "acts": ["ask", "made_up"],
        "register": 0.1, "sincerity": 0.8, "hostility": 0.0, "argument": 0.0,
        "sarcasm": false, "denies": false,
        "reply": "Anak-anak belum makan, kisanak. Tenun bisa menunggu sampai sore.",
        "gesture": "(mengaduk periuk)"
    })
    .to_string()
}

fn ollama_chat(content: &str) -> Value {
    json!({"model": DEFAULT_MODEL, "message": {"role": "assistant", "content": content}, "done": true, "done_reason": "stop"})
}

fn tags() -> Value {
    json!({"models": [{"name": "nomic-embed-text:latest"}, {"name": DEFAULT_MODEL}]})
}

fn settings(base: &str) -> Settings {
    Settings {
        url: Some(base.to_owned()),
        ..Settings::default()
    }
}

#[test]
fn ollama_is_found_and_asked_for_structured_json() {
    let (base, log) = serve(vec![
        route("GET", "/api/tags", 200, tags()),
        route("POST", "/api/chat", 200, ollama_chat(&answer())),
    ]);
    let endpoint = discover(&settings(&base)).expect("a server");
    assert_eq!(endpoint.api, Api::Ollama);
    assert_eq!(endpoint.model, DEFAULT_MODEL);
    let mut client = Client::new(endpoint, Settings::default());
    let spoken = client
        .ask("SYSTEM", "DOSSIER", "MOMENT")
        .expect("an answer");
    assert!(spoken.reply.starts_with("Anak-anak belum makan"));
    assert_eq!(spoken.gesture, "mengaduk periuk");
    let reading = spoken.reading.expect("a reading");
    assert_eq!(reading.acts.len(), 1, "unknown act keys are dropped");

    let log = log.lock().unwrap();
    let (_, path, body) = log.last().unwrap();
    assert_eq!(path, "/api/chat");
    assert_eq!(body["model"], DEFAULT_MODEL);
    assert_eq!(body["stream"], true);
    assert_eq!(body["think"], false);
    assert_eq!(body["format"]["type"], "object");
    assert!(
        body["format"]["properties"]["acts"]["items"]["enum"]
            .as_array()
            .unwrap()
            .len()
            > 30
    );
    let system = body["messages"][0]["content"].as_str().unwrap();
    assert!(system.starts_with("SYSTEM") && system.contains("DOSSIER"));
    assert!(
        body["messages"][1]["content"]
            .as_str()
            .unwrap()
            .starts_with("MOMENT")
    );
}

#[test]
fn lines_for_the_player_come_beside_the_answers() {
    let three = json!({"options": ["Ya, tentu.", "Kenapa begitu?", "Aku pamit dulu."]});
    let (base, log) = serve(vec![
        route("GET", "/api/tags", 200, tags()),
        route("POST", "/api/chat", 200, ollama_chat(&three.to_string())),
        route("POST", "/api/chat", 200, ollama_chat(&answer())),
        route("POST", "/api/chat", 200, ollama_chat("no idea")),
    ]);
    let mut voice = Voice::start(discover(&settings(&base)).unwrap(), Settings::default());
    let wait = |voice: &mut Voice, t| {
        let start = std::time::Instant::now();
        loop {
            if let Some(lines) = voice.suggested(t) {
                return lines;
            }
            assert!(start.elapsed().as_secs() < 20);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let t = voice.suggest("SYSTEM", "DOSSIER", "AHEAD three lines");
    assert_eq!(wait(&mut voice, t), ["Ya, tentu.", "Kenapa begitu?", "Aku pamit dulu."]);
    let spoken = voice.speak("SYSTEM", "DOSSIER", "MOMENT").unwrap();
    assert!(spoken.reply.starts_with("Anak-anak"));
    let t = voice.suggest("SYSTEM", "DOSSIER", "AHEAD three lines");
    assert!(wait(&mut voice, t).is_empty(), "the mind has its own then");
    let log = log.lock().unwrap();
    let (_, _, body) = log.iter().find(|(_, p, _)| p == "/api/chat").unwrap();
    assert_eq!(body["messages"][1]["content"], "AHEAD three lines");
    assert_eq!(body["format"]["properties"]["options"]["type"], "array");
}

#[test]
fn a_missing_model_is_named_with_what_is_installed() {
    let (base, _) = serve(vec![route(
        "GET",
        "/api/tags",
        200,
        json!({"models": [{"name": "mistral:latest"}]}),
    )]);
    match discover(&settings(&base)) {
        Err(VoiceError::NoModel { model, installed }) => {
            assert_eq!(model, DEFAULT_MODEL);
            assert_eq!(installed, vec!["mistral:latest"]);
        }
        other => panic!("expected NoModel, got {other:?}"),
    }
    // A model named without its tag still matches.
    let (base, _) = serve(vec![route(
        "GET",
        "/api/tags",
        200,
        json!({"models": [{"name": "mistral:latest"}]}),
    )]);
    let mut s = settings(&base);
    s.model = Some("mistral".into());
    assert_eq!(discover(&s).unwrap().model, "mistral:latest");
}

#[test]
fn an_openai_compatible_server_falls_back_to_looser_json() {
    let (base, log) = serve(vec![
        // Not Ollama: /api/tags is unknown here.
        route(
            "GET",
            "/v1/models",
            200,
            json!({"data": [{"id": "Qwen3-4B-Instruct-2507-Q4_K_M.gguf"}]}),
        ),
        route(
            "POST",
            "/v1/chat/completions",
            400,
            json!({"error": {"message": "response_format json_schema not supported"}}),
        ),
        route(
            "POST",
            "/v1/chat/completions",
            200,
            json!({"choices": [{"message": {"role": "assistant", "content": answer()}, "finish_reason": "stop"}]}),
        ),
    ]);
    let endpoint = discover(&settings(&base)).expect("a server");
    assert_eq!(endpoint.api, Api::OpenAi);
    assert_eq!(endpoint.model, "Qwen3-4B-Instruct-2507-Q4_K_M.gguf");
    let mut client = Client::new(endpoint, Settings::default());
    let spoken = client.ask("s", "d", "m").expect("an answer");
    assert!(spoken.reply.contains("Tenun"));
    let log = log.lock().unwrap();
    let posts: Vec<&Value> = log
        .iter()
        .filter(|(m, _, _)| m == "POST")
        .map(|(_, _, b)| b)
        .collect();
    assert_eq!(posts.len(), 2);
    assert_eq!(posts[0]["response_format"]["type"], "json_schema");
    assert_eq!(posts[0]["chat_template_kwargs"]["enable_thinking"], false);
    assert_eq!(posts[1]["response_format"]["type"], "json_object");
}

/// An answer written piece by piece as server-sent events, keys in the
/// order the schema asks for.
fn events(pieces: &[&str]) -> String {
    let mut out = String::new();
    for piece in pieces {
        let chunk = json!({"choices": [{"delta": {"content": piece}, "finish_reason": null}]});
        out.push_str(&format!("data: {chunk}\n\n"));
    }
    let end = json!({"choices": [{"delta": {}, "finish_reason": "stop"}]});
    out.push_str(&format!("data: {end}\n\ndata: [DONE]\n\n"));
    out
}

const PIECES: [&str; 8] = [
    r#"{"gesture": "mengaduk "#,
    r#"periuk", "reply": "Anak-anak "#,
    "belum makan, ",
    r#"kisanak.", "acts": ["ask"], "#,
    r#""register": 0.1, "sincerity": 0.8, "#,
    r#""hostility": 0, "argument": 0, "#,
    r#""sarcasm": false, "#,
    r#""denies": false}"#,
];

#[test]
fn the_reply_is_heard_before_the_reading_is_written_and_can_be_stopped() {
    let openai = || Endpoint {
        base: String::new(),
        api: Api::OpenAi,
        model: "m".into(),
    };
    let (base, _) = serve(vec![Route {
        method: "POST",
        path: "/v1/chat/completions",
        status: 200,
        body: events(&PIECES),
    }]);
    let mut client = Client::new(Endpoint { base, ..openai() }, Settings::default());
    let mut heard = Vec::new();
    let spoken = client
        .ask_streaming("s", "d", "m", &mut |p| {
            heard.push(p.clone());
            true
        })
        .expect("an answer");
    assert_eq!(spoken.reply, "Anak-anak belum makan, kisanak.");
    assert_eq!(spoken.gesture, "mengaduk periuk");
    assert!(spoken.reading.is_some());
    // The reply was readable before the reading arrived.
    let first = heard.iter().position(|p| !p.reply.is_empty()).unwrap();
    assert!(first < 3, "reply first heard at piece {first}");
    assert!(heard[2].reply.starts_with("Anak-anak belum"));

    // Stopping as soon as the reply begins.
    let (base, _) = serve(vec![Route {
        method: "POST",
        path: "/v1/chat/completions",
        status: 200,
        body: events(&PIECES),
    }]);
    let mut client = Client::new(Endpoint { base, ..openai() }, Settings::default());
    let stopped = client.ask_streaming("s", "d", "m", &mut |p| p.reply.is_empty());
    assert_eq!(stopped, Err(VoiceError::Cancelled));
}

#[test]
fn a_conversation_runs_through_the_local_voice() {
    let (base, log) = serve(vec![
        route("POST", "/api/generate", 200, json!({"done": true})),
        route("POST", "/api/chat", 200, ollama_chat(&answer())),
    ]);
    let endpoint = Endpoint {
        base,
        api: Api::Ollama,
        model: DEFAULT_MODEL.into(),
    };
    let mut voice = Voice::start(endpoint, Settings::default());
    let mut s = Society::generate(5, Era::IronAge, CultureKey::RiverCurrent, 60, Lang::Id);
    s.add_player("Wiratama", Sex::Male, 30, Rank::Commoner, Some("farmer"));
    let npc = s
        .living()
        .find(|p| !p.is_player && p.rank == Rank::Commoner && p.age(s.date) > 20)
        .unwrap()
        .id
        .clone();
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let out = conv.say(
        &mut s,
        "Kenapa kamu tidak menenun hari ini?",
        |system, dossier, moment| voice.speak(system, dossier, moment).ok(),
    );
    assert!(out.voiced);
    assert!(out.reply.contains("Tenun"));
    // An answer came, so the model was up before it.
    assert_eq!(voice.up(), Some(Ok(())));
    let log = log.lock().unwrap();
    let chat = log
        .iter()
        .find(|(_, p, _)| p == "/api/chat")
        .map(|(_, _, b)| b)
        .unwrap();
    let moment = chat["messages"][1]["content"].as_str().unwrap();
    assert!(moment.contains("Kenapa kamu tidak menenun"));
    let system = chat["messages"][0]["content"].as_str().unwrap();
    assert!(system.contains("# Who you are voicing"));
}

#[test]
fn without_a_server_the_mind_still_replies() {
    // Bind and drop a listener to get a port nothing listens on.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let base = format!("http://127.0.0.1:{port}");
    assert!(matches!(
        discover(&settings(&base)),
        Err(VoiceError::NoServer(_))
    ));
    let mut voice = Voice::start(
        Endpoint {
            base,
            api: Api::Ollama,
            model: DEFAULT_MODEL.into(),
        },
        Settings::default(),
    );
    let mut s = Society::generate(5, Era::Medieval, CultureKey::BlueWave, 60, Lang::En);
    s.add_player("Ada", Sex::Female, 30, Rank::Commoner, None);
    let npc = s
        .living()
        .find(|p| !p.is_player && p.age(s.date) > 20)
        .unwrap()
        .id
        .clone();
    let mut conv = Conversation::begin(&mut s, &npc, 0.0).unwrap();
    let mut error = None;
    let out = conv.say(
        &mut s,
        "Good morrow! How fares your family?",
        |system, dossier, moment| match voice.speak(system, dossier, moment) {
            Ok(spoken) => Some(spoken),
            Err(e) => {
                error = Some(e);
                None
            }
        },
    );
    assert!(matches!(error, Some(VoiceError::NoServer(_))), "{error:?}");
    assert!(!out.voiced);
    assert!(!out.reply.is_empty());
}

#[test]
fn a_dossier_is_read_ahead_with_or_without_the_next_moment() {
    let reply = json!({"choices": [{"message": {"content": "{}"}}]});
    let (base, log) = serve(vec![
        route("POST", "/v1/chat/completions", 200, reply.clone()),
        route("POST", "/v1/chat/completions", 200, reply),
    ]);
    let client = Client::new(
        Endpoint {
            base,
            api: Api::OpenAi,
            model: DEFAULT_MODEL.into(),
        },
        Settings::default(),
    );
    client.prime("Rules", "Who they are");
    client.prime_ahead("Rules", "Who they are", "It is evening.");
    let log = log.lock().unwrap();
    let moments: Vec<_> = log
        .iter()
        .map(|(_, _, b)| b["messages"][1]["content"].as_str().unwrap())
        .collect();
    assert_eq!(moments.len(), 2);
    assert!(moments[0].starts_with("...") && moments[1] == "It is evening.");
}

#[test]
fn a_shared_client_can_be_warmed_up_and_learns_what_the_server_takes() {
    let reply = json!({"choices": [{"message": {"content": "{}"}}]});
    let (base, _) = serve(vec![
        route("GET", "/props", 200, json!({"default_generation_settings": {}})),
        route("POST", "/v1/chat/completions", 200, reply),
    ]);
    let client = Client::new(
        Endpoint {
            base,
            api: Api::OpenAi,
            model: DEFAULT_MODEL.into(),
        },
        Settings::default(),
    );
    let asks_by_grammar = |c: &Client| c.request("", "", "").1.get("grammar").is_some();
    assert!(!asks_by_grammar(&client));
    client.warm_up();
    assert!(asks_by_grammar(&client));
}
