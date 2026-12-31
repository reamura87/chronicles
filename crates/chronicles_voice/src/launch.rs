//! Starts the llama.cpp server installed in the project's `tools/llm`
//! folder (see `setup.ps1`) as a part of the game, starts it again if it
//! fails, and stops it with the voice. Everything it touches stays in that folder: the
//! server binary, the model, the server's log, and the graphics driver's
//! shader cache, which drivers would otherwise keep in the user's profile.
use super::{Api, Endpoint, Settings, VoiceError, agent, get, list_models};
use std::fs::File;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// llama-server's own default port, then a few after it.
const PORTS: std::ops::Range<u16> = 9931..9941;

/// A llama.cpp install and the model it will serve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    /// The `tools/llm` folder.
    pub home: PathBuf,
    pub server: PathBuf,
    pub model: PathBuf,
}

impl Install {
    /// The name the server answers to: the model file's name.
    pub fn alias(&self) -> String {
        self.model
            .file_stem()
            .map_or_else(|| "local".to_owned(), |s| s.to_string_lossy().into_owned())
    }

    fn logs(&self) -> PathBuf {
        self.home.join("logs")
    }

    /// A command for the server binary, its caches kept in `home/cache`.
    fn command(&self) -> Command {
        let cache = self.home.join("cache");
        let _ = std::fs::create_dir_all(&cache);
        let mut command = Command::new(&self.server);
        command
            .current_dir(&self.home)
            .stdin(Stdio::null())
            // NVIDIA (Windows and Linux), Mesa, and CUDA's compiled kernels.
            .env("__GL_SHADER_DISK_CACHE_PATH", &cache)
            .env("MESA_SHADER_CACHE_DIR", cache.join("mesa"))
            .env("CUDA_CACHE_PATH", cache.join("cuda"));
        quiet(&mut command);
        command
    }
}

fn server_name() -> &'static str {
    if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    }
}

/// The server binary under `home/bin`: a GPU build before the CPU one.
fn find_server(home: &Path) -> Option<PathBuf> {
    let bin = home.join("bin");
    let direct = bin.join(server_name());
    if direct.is_file() {
        return Some(direct);
    }
    let mut builds: Vec<PathBuf> = std::fs::read_dir(&bin)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path().join(server_name()))
        .filter(|p| p.is_file())
        .collect();
    let rank = |p: &PathBuf| {
        let dir = p
            .parent()
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match dir.as_str() {
            "cuda" => 0,
            "vulkan" => 1,
            "cpu" => 3,
            _ => 2,
        }
    };
    builds.sort_by_key(|p| (rank(p), p.clone()));
    builds.into_iter().next()
}

/// The model under `home/models`: the configured file, the default one, or the first by name.
fn find_model(home: &Path, wanted: Option<&str>) -> Option<PathBuf> {
    let dir = home.join("models");
    if let Some(name) = wanted {
        let path = Path::new(name);
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            dir.join(path)
        };
        return path.is_file().then_some(path);
    }
    let mut models: Vec<PathBuf> = std::fs::read_dir(&dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("gguf"))
        })
        .collect();
    models.sort();
    let default = models.iter().position(|p| {
        p.file_name()
            .is_some_and(|n| n.to_string_lossy() == super::DEFAULT_GGUF)
    });
    match default {
        Some(i) => Some(models.swap_remove(i)),
        None => models.into_iter().next(),
    }
}

fn install_at(home: &Path, settings: &Settings) -> Option<Install> {
    let server = find_server(home)?;
    let model = find_model(home, settings.gguf.as_deref())?;
    Some(Install {
        home: home.to_path_buf(),
        server,
        model,
    })
}

/// Find the install: `CHRONICLES_LLM_HOME`, then `tools/llm` beside the
/// program or in a folder above it, then above the working directory, then
/// in the workspace this crate was built from.
pub fn find_install(settings: &Settings) -> Option<Install> {
    if let Some(home) = &settings.home {
        return install_at(home, settings);
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        roots.extend(exe.ancestors().skip(1).map(Path::to_path_buf));
    }
    if let Ok(dir) = std::env::current_dir() {
        roots.extend(dir.ancestors().map(Path::to_path_buf));
    }
    roots.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    roots
        .iter()
        .find_map(|root| install_at(&root.join("tools").join("llm"), settings))
}

/// A local port nothing listens on.
fn free_port() -> Option<u16> {
    PORTS
        .clone()
        .find(|&p| TcpListener::bind(("127.0.0.1", p)).is_ok())
}

/// Integrated graphics share system memory and are slow; prefer a card of its own.
fn discrete(name: &str) -> bool {
    let n = name.to_lowercase();
    [
        "nvidia",
        "geforce",
        "quadro",
        "rtx",
        "radeon rx",
        "radeon pro",
        "arc(tm) a",
        "arc a",
        "arc b",
    ]
    .iter()
    .any(|k| n.contains(k))
}

/// Pick the device to run on from `llama-server --list-devices`.
pub fn pick_device(listing: &str) -> Option<String> {
    let mut best: Option<(u64, String)> = None;
    for line in listing.lines() {
        let line = line.trim();
        let Some((id, rest)) = line.split_once(':') else {
            continue;
        };
        if id.is_empty()
            || id.contains(' ')
            || !id.chars().last().is_some_and(|c| c.is_ascii_digit())
        {
            continue;
        }
        if !discrete(rest) {
            continue;
        }
        let memory = rest
            .split('(')
            .nth(1)
            .and_then(|m| m.split_whitespace().next())
            .and_then(|m| m.parse::<u64>().ok())
            .unwrap_or(0);
        if best.as_ref().is_none_or(|(m, _)| memory > *m) {
            best = Some((memory, id.to_owned()));
        }
    }
    best.map(|(_, id)| id)
}

fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window pops up behind the game.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Ties a child to this process: Windows ends it as soon as the game is gone,
/// also when that crashed and nobody was left to stop it. A model server left
/// behind would go on holding some 3 GB of memory.
///
/// The three calls are declared here and not taken from `windows-sys`: more
/// of its features would have the whole of Bevy built anew.
#[cfg(windows)]
fn tie(child: &Child) -> bool {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::sync::OnceLock;

    /// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`.
    #[repr(C)]
    #[derive(Default)]
    struct Limits {
        process_time: i64,
        job_time: i64,
        flags: u32,
        least_working_set: usize,
        most_working_set: usize,
        active: u32,
        affinity: usize,
        priority: u32,
        scheduling: u32,
        io: [u64; 6],
        process_memory: usize,
        job_memory: usize,
        peak_process_memory: usize,
        peak_job_memory: usize,
    }
    const EXTENDED_LIMITS: i32 = 9;
    const KILL_ON_JOB_CLOSE: u32 = 0x2000;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(
            job: *mut c_void,
            class: i32,
            limits: *const c_void,
            size: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
    }

    // The handle stays open as long as the game runs. Closing it is what ends
    // the children, and Windows does that itself when a process ends.
    static JOB: OnceLock<usize> = OnceLock::new();
    let job = *JOB.get_or_init(|| {
        let limits = Limits {
            flags: KILL_ON_JOB_CLOSE,
            ..Limits::default()
        };
        // SAFETY: no name and no attributes are asked for; the limits are laid
        // out as Windows has them, and are of the size that is told.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let size = size_of::<Limits>() as u32;
            let limits = (&raw const limits).cast();
            if job.is_null() || SetInformationJobObject(job, EXTENDED_LIMITS, limits, size) == 0 {
                return 0;
            }
            job as usize
        }
    });
    // SAFETY: both handles are open: the child is borrowed, the job is kept.
    job != 0 && unsafe { AssignProcessToJobObject(job as _, child.as_raw_handle()) } != 0
}

#[cfg(not(windows))]
fn tie(_: &Child) -> bool {
    false
}

/// The running server, shared between the voice and its worker.
#[derive(Clone, Default)]
pub struct Server {
    child: Arc<Mutex<Option<Child>>>,
    stopped: Arc<AtomicBool>,
    port: Arc<AtomicU16>,
}

impl Server {
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.reap();
    }

    /// End the child process, if any, without stopping the server for good.
    pub(super) fn reap(&self) {
        if let Ok(mut slot) = self.child.lock() {
            if let Some(mut child) = slot.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    #[cfg(test)]
    pub(super) fn port(&self) -> u16 {
        self.port.load(Ordering::SeqCst)
    }

    fn exited(&self) -> Option<String> {
        let mut slot = self.child.lock().ok()?;
        let child = slot.as_mut()?;
        match child.try_wait() {
            Ok(Some(status)) => Some(status.to_string()),
            _ => None,
        }
    }

    /// Choose a device, start the server and wait until the model is loaded.
    /// Runs on the voice's worker thread.
    pub fn run(&self, install: &Install, port: u16, settings: &Settings) -> Result<(), VoiceError> {
        self.port.store(port, Ordering::SeqCst);
        let device = settings.device.clone().or_else(|| {
            let out = install.command().arg("--list-devices").output().ok()?;
            let text = String::from_utf8_lossy(&out.stdout).into_owned()
                + &String::from_utf8_lossy(&out.stderr);
            pick_device(&text)
        });
        // Flash attention is quicker at reading the prompt and lets the
        // context cache be stored in 8 bits: as fast, and 0.6 GB less video
        // memory for the game beside it. A card that cannot run it gets the
        // plain server.
        match self.start(install, port, settings, device.as_deref(), &LEAN) {
            Err(VoiceError::Failed(_)) if !self.stopped.load(Ordering::SeqCst) => {
                self.reap();
                self.start(install, port, settings, device.as_deref(), &[])
            }
            other => other,
        }
    }

    fn start(
        &self,
        install: &Install,
        port: u16,
        settings: &Settings,
        device: Option<&str>,
        extra: &[&str],
    ) -> Result<(), VoiceError> {
        let logs = install.logs();
        std::fs::create_dir_all(&logs)
            .map_err(|e| VoiceError::Failed(format!("cannot create {}: {e}", logs.display())))?;
        let log_path = logs.join("llama-server.log");
        let log = File::create(&log_path)
            .map_err(|e| VoiceError::Failed(format!("cannot write {}: {e}", log_path.display())))?;
        let err_log = log
            .try_clone()
            .map_err(|e| VoiceError::Failed(e.to_string()))?;
        let mut command = install.command();
        command
            .arg("--model")
            .arg(&install.model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["--ctx-size", &settings.context.to_string()])
            .args(["--parallel", "1"])
            .args(["--n-gpu-layers", &settings.gpu_layers.to_string()])
            .args(["--alias", &install.alias()])
            // Never reach the network for models or anything else.
            .arg("--offline")
            .args(extra)
            .stdout(log)
            .stderr(err_log);
        if let Some(device) = device {
            command.args(["--device", device]);
        }
        let child = command.spawn().map_err(|e| {
            VoiceError::Failed(format!("cannot start {}: {e}", install.server.display()))
        })?;
        tie(&child);
        {
            let mut slot = self
                .child
                .lock()
                .map_err(|_| VoiceError::Failed("server handle poisoned".into()))?;
            *slot = Some(child);
        }
        if self.stopped.load(Ordering::SeqCst) {
            self.stop();
            return Err(VoiceError::Closed);
        }
        // Loading a few gigabytes from disk takes a while the first time.
        let probe = agent(Duration::from_secs(5));
        let health = format!("http://127.0.0.1:{port}/health");
        let deadline = Instant::now() + settings.timeout.max(Duration::from_secs(60));
        loop {
            if self.stopped.load(Ordering::SeqCst) {
                return Err(VoiceError::Closed);
            }
            if let Some(status) = self.exited() {
                return Err(VoiceError::Failed(format!(
                    "llama-server stopped ({status}); see {}",
                    log_path.display()
                )));
            }
            if let Ok((200, _)) = get(&probe, &health) {
                return Ok(());
            }
            if Instant::now() > deadline {
                self.stop();
                return Err(VoiceError::Timeout);
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

/// Server options tried first: flash attention, 8-bit KV cache, leaner batch
/// buffer, and KV prefix shifting across NPCs.
pub const LEAN: [&str; 12] = [
    "--flash-attn",
    "on",
    "--cache-type-k",
    "q8_0",
    "--cache-type-v",
    "q8_0",
    "--batch-size",
    "1024",
    "--ubatch-size",
    "512",
    "--cache-reuse",
    "256",
];

/// How the server of `install` is reached at `port`.
pub(super) fn endpoint(install: &Install, port: u16) -> Endpoint {
    Endpoint {
        base: format!("http://127.0.0.1:{port}"),
        api: Api::OpenAi,
        model: install.alias(),
    }
}

/// Whether a model server answers there.
pub(super) fn alive(base: &str) -> bool {
    let probe = agent(Duration::from_secs(3));
    matches!(get(&probe, &format!("{base}/health")), Ok((200, _)))
}

/// The port at which the game's own model is loaded already, by another
/// window of the game.
pub(super) fn shared(install: &Install) -> Option<u16> {
    let probe = agent(Duration::from_secs(2));
    PORTS.clone().find(|&port| {
        // Knocking at a closed port takes Windows two seconds; binding none.
        TcpListener::bind(("127.0.0.1", port)).is_err()
            && list_models(&probe, &format!("http://127.0.0.1:{port}"), Api::OpenAi)
                .is_ok_and(|names| names.contains(&install.alias()))
    })
}

/// Reserve a port for a server about to start.
pub fn port() -> Result<u16, VoiceError> {
    free_port().ok_or_else(|| VoiceError::Failed("no free local port between 9931 and 9940".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_discrete_card_is_chosen() {
        let listing = "Available devices:\n  Vulkan0: Intel(R) UHD Graphics 770 (14189 MiB, 13421 MiB free)\n  Vulkan1: NVIDIA GeForce RTX 3050 6GB Laptop GPU (6001 MiB, 5233 MiB free)\n";
        assert_eq!(pick_device(listing).as_deref(), Some("Vulkan1"));
        assert_eq!(
            pick_device("  Vulkan0: Intel(R) UHD Graphics (8000 MiB, 7000 MiB free)"),
            None
        );
        assert_eq!(
            pick_device("  CUDA0: NVIDIA GeForce RTX 4090 (24000 MiB, 23000 MiB free)").as_deref(),
            Some("CUDA0")
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_server_can_be_tied_to_the_game() {
        let mut command = Command::new("ping");
        command
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null());
        let mut child = quiet(&mut command)
            .spawn()
            .expect("ping comes with Windows");
        let tied = tie(&child);
        let _ = child.kill();
        let _ = child.wait();
        assert!(tied);
    }

    #[test]
    fn an_install_is_found_in_its_folder() {
        // Inside the workspace's target folder, never the system temp.
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("chronicles-llm-{}", std::process::id()));
        let home = root.join("tools").join("llm");
        std::fs::create_dir_all(home.join("bin").join("vulkan")).unwrap();
        std::fs::create_dir_all(home.join("models")).unwrap();
        std::fs::write(home.join("bin").join("vulkan").join(server_name()), b"").unwrap();
        std::fs::write(home.join("models").join("other.gguf"), b"").unwrap();
        std::fs::write(home.join("models").join(super::super::DEFAULT_GGUF), b"").unwrap();
        let settings = Settings {
            home: Some(home.clone()),
            ..Settings::default()
        };
        let install = find_install(&settings).expect("found");
        assert!(install.server.ends_with(server_name()));
        assert_eq!(install.alias(), "Qwen3-4B-Instruct-2507-Q4_K_M");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
