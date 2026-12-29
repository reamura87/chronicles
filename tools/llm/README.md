# Local language model for NPC dialogue

NPCs can speak through a small language model that runs on the player's own
machine. Nothing goes to the cloud, and no model ships in this repository. The
NPC mind (`crates/chronicles_mind`) decides everything that happens; the model
only puts it into words. The model
is a part of the game. On a computer that cannot run it, NPCs use the mind's
own replies.

## Install (Windows)

```powershell
powershell -ExecutionPolicy Bypass -File tools\llm\setup.ps1
```

Everything goes into this folder (about 2.6 GB). Nothing goes into the user
profile, AppData or the system temp folder:

| Path | Contents |
|---|---|
| `bin/<backend>/` | llama.cpp build b13559 (`llama-server` and its libraries) |
| `models/` | `Qwen3-4B-Instruct-2507-Q4_K_M.gguf` (2.5 GB) |
| `downloads/` | The original zip, kept so a repair does not download it again |
| `logs/llama-server.log` | The server's log from its last run |
| `cache/` | The graphics driver's compiled shaders (`__GL_SHADER_DISK_CACHE_PATH`) |

Every file is checked against a pinned SHA-256 before it is used. Running the
script again resumes an interrupted download or repairs a broken install.

`-Backend vulkan` (the default) works on recent NVIDIA, AMD and Intel GPUs with
no extra runtime. `-Backend cuda` is for NVIDIA only and adds the CUDA 12.4
runtime. `-Backend cpu` needs no GPU but is very slow.

None of these folders is committed (see `.gitignore`).

## How it starts

The game starts `llama-server` from this folder with the world, whatever other
servers run on the computer. If another window of the game has the same model
loaded, both use it. If the server fails, the next line starts it again. Other
servers (Ollama, LM Studio, KoboldCpp) are only looked for when this folder is
empty or a setting below names them. The server runs:

- on `127.0.0.1` only, with `--offline`, so it never reaches the network;
- on the dedicated graphics card when there is one, not the integrated one,
  picked from `llama-server --list-devices`;
- with no console window, logging to `logs/llama-server.log`;
- with flash attention and an 8-bit key/value cache (`--flash-attn on
  --cache-type-k q8_0 --cache-type-v q8_0`). On an RTX 3050 this saves about
  0.6 GB of graphics memory at no cost in speed. A build that refuses these
  options is started again without them;
- as long as the game does. Windows ends it even if the game crashes.

Answers are streamed. The schema puts the gesture and the reply first, so the
game shows the reply while the model is still writing the rest of the
answer. The game starts the server once the world has loaded, and has it read
a resident's dossier when the player walks up or opens a conversation. A
later line reuses that prompt cache, so its first words come in about a second
on that card.

Measure the pace on your machine (starts the server, then asks four lines):

```powershell
cargo run -p chronicles_voice --example pace
```

Try it from a terminal:

```powershell
cargo run -p chronicles_voice --bin talk
```

Settings (environment variables):

| Variable | Meaning |
|---|---|
| `CHRONICLES_LLM_LAUNCH=0` | Never start the server from this folder |
| `CHRONICLES_LLM_HOME` | Another install folder |
| `CHRONICLES_LLM_GGUF` | Another model file in `models/`, or a full path |
| `CHRONICLES_LLM_DEVICE` | Device to run on, such as `Vulkan1` |
| `CHRONICLES_LLM_GPU_LAYERS` | Layers on the GPU; `0` runs on the CPU |
| `CHRONICLES_LLM_URL` | Use a server at this address instead |

## Linux and macOS

Download a llama.cpp release for your system from
<https://github.com/ggml-org/llama.cpp/releases> and put `llama-server` and its
libraries in `bin/vulkan/` (or `bin/cpu/`, or `bin/metal/`). Then download the
model into `models/`:

```sh
curl -L -o tools/llm/models/Qwen3-4B-Instruct-2507-Q4_K_M.gguf \
  https://huggingface.co/unsloth/Qwen3-4B-Instruct-2507-GGUF/resolve/a06e946bb6b655725eafa393f4a9745d460374c9/Qwen3-4B-Instruct-2507-Q4_K_M.gguf
sha256sum tools/llm/models/Qwen3-4B-Instruct-2507-Q4_K_M.gguf
# 3605803b982cb64aead44f6c1b2ae36e3acdb41d8e46c8a94c6533bc4c67e597
```

## Licences

| Component | Licence | Source |
|---|---|---|
| llama.cpp | MIT | <https://github.com/ggml-org/llama.cpp> |
| Qwen3-4B-Instruct-2507 | Apache-2.0 | <https://huggingface.co/Qwen/Qwen3-4B-Instruct-2507> |
| GGUF quantisation | Apache-2.0 (same as the model) | <https://huggingface.co/unsloth/Qwen3-4B-Instruct-2507-GGUF> |

Both licences are compatible with the game's GPL-3.0-or-later. The model and
the server are downloaded by the player, not distributed with the game.
