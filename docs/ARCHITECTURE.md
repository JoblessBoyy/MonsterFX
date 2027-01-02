# Architecture

```
ui/                 Svelte + TypeScript interface. Holds no project logic.
src-tauri/          Windows shell: window, dialogs, file drop, one `rpc` command
crates/mfx-app      Application: projects, history, playback, jobs, presets, Monster AI
crates/mfx-core     Engine: model, commands, rendering, text, sound, beats, export
crates/mfx-dev      Development server and command-line self-test
assets/             Shaders and fonts, compiled into the program
```

## Time

Time is an integer count of ticks, 705,600,000 per second. Every common frame rate, including 23.976 and 29.97, and every common sample rate divides it evenly, so positions never drift.

## Edits

Every change is a `Command`. A list of commands is applied to a copy of the project, validated, and committed as one history step; if one fails, nothing changes. The interface, templates, AI Beat Edit and Monster AI all use this path, which is why everything can be undone. Media files are only read.

## Rendering

`render.rs` builds each frame on the GPU with wgpu (DirectX 12 or Vulkan). Preview and export call the same function; the preview only lowers the resolution. Effects, transitions and overlays are WGSL snippets with declared parameters. The same declaration produces the inspector controls, the validation and the description given to the AI.

Text is shaped with a HarfBuzz port, ordered with the Unicode bidirectional algorithm, and drawn as outlines. Animation works on shaped clusters, so joined Arabic letters move as one unit and never break apart.

## Sound

FFmpeg decodes, the engine mixes at the project rate in 32-bit float. Playback and export use the same mixer. The sound device drives the playback clock, and the picture follows it.

Beat detection computes onset strength from the spectrum, finds tempo candidates by autocorrelation, tracks beats with dynamic programming, and reports a confidence value that the interface shows.

`lyrics.rs` turns lyrics with word times into ordinary tracks. The request (lines, times, style) is stored in the project as `lyrics`, so a new style rebuilds the whole folder in one step. `cargo run -p mfx-core --example looks` renders contact sheets of styles, effects, transitions and overlays for checking by eye.

## Export

Frames go to FFmpeg through a pipe, sound through a file. The finished file is probed for length, streams and frame count before the job reports success. A failed or cancelled export removes its file.

## Projects

`.mfx` files are JSON with a version number and hold references to media, both absolute and relative to the project. Saving writes a temporary file and then replaces the old one, keeping earlier versions. Recovery copies are separate. Settings, presets, recent projects and conversations are in SQLite.

## Monster AI

`providers.rs` holds the registry, `http.rs` the three wire protocols, retries and logging without contents, `tools.rs` the typed tools, and `agent.rs` the loop. Tools run on a draft copy of the project. Applying the draft commits its commands as one history step.

## Interface transport

The interface calls `rpc(cmd, args)` and long-polls `events`. Frames travel as raw bytes. The development server offers the same two calls over HTTP on the loopback address, so the interface can be tested in a browser.
