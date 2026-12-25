# Voices of the residents

Residents can speak with voices learned from people. The model runs on the
player's own machine, on the processor, inside the game. Nothing goes to the
cloud, there is no server, and the model does not ship in this repository.
Without it, residents speak with the voices the game makes up by rule.

## Install (Windows)

```powershell
powershell -ExecutionPolicy Bypass -File tools\voice\setup.ps1
```

Everything goes into `tools/voice/supertonic-3` (401 MB). Nothing goes into the
user profile, AppData or the system temp folder. Every file is checked against
a pinned SHA-256. Running the script again resumes an interrupted download or
repairs a broken install. The folder is not committed (see `.gitignore`).

On other systems, download the files listed in `setup.ps1` from
<https://huggingface.co/Supertone/supertonic-3> into the same folder, with the
same paths. `CHRONICLES_VOICE_HOME` names another folder.

The game reads the model when it starts, on a thread of its own (about half a
second). To speak without it, set `CHRONICLES_VOICE=tabung` or choose another
engine on the **Voice** page of the character studio.

## What it is

Supertonic 3 by Supertone: text to speech in 31 languages, Indonesian among
them, with ten voices. `crates/chronicles_speech` runs it without ONNX Runtime.
How a resident's voice is mixed from the ten, and how captions and lips follow
it, is described in `docs/FACE.md`.

## How feelings are acted

`acting.bin` (155 kB) holds what anger, sorrow, joy, fear, surprise and ease do
to a voice. A voice of this model is a table of numbers, and so is a feeling: it
is added to the voice of whoever speaks, which costs no work while they do.

It was learned from 491 recordings of six Indonesian actors. The networks of
Supertonic 3 stayed as they are. For every actor a voice of their own was
learned, and beside it what all of them share in a feeling. Only the shared
part, one for women and one for men, is kept. Nobody in the game sounds like
one of the actors, and no recording is part of the game.

- INESCO, Indonesian emotional speech by four theatre actors, CC BY 4.0,
  <https://doi.org/10.17632/hzrznx3xs5.1>
- the Indonesian actor recordings of <https://doi.org/10.17632/d65tc8fwcg.1>,
  CC BY 4.0

Changes: the recordings were turned into numbers of the model and averaged into
the six feelings. `intonation.py` measures and draws the melody, loudness and
pauses of any list of recordings. Without `acting.bin` the residents speak as
they did before it.

`acting.bin` is made from the model and falls under its licence, not the GPL.

## Licence

The game's code is GPL-3.0-or-later. The model is not part of it: it is under
the OpenRAIL-M licence, which comes with it as `supertonic-3/LICENSE`. That
licence allows use in games, also commercial ones, but forbids some uses (its
Attachment A). Among other things:

- say clearly that the speech is made by a machine. The game does so under
  every conversation;
- do not use it to imitate a real person without their consent;
- whoever passes the model on passes these conditions on with it.
