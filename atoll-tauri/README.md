# Atoll

A Dynamic Island for Windows: a small pill at the top of the screen that shows
the clock, the weather and what is playing, and opens into a panel with the
pages of the island.

The island is a Tauri 2 window; the picture inside it is Dioxus compiled to
wasm. This is the only Atoll: the old binary that drew itself with `tiny-skia`
is gone, and its pages live here.

```
ui/                  the island in Dioxus (compiled to wasm)
src-tauri/           the window, the bridge and the modules of the island
  src/island.rs      the engine: state, timers, pages, the command bar
  src/modules/       the running modules (clipboard, notes, calendar, agents…)
  assets/            the files the agent integrations install
native/atoll-core/   data, settings, translations, feature switches
native/atoll-win/    Windows: SMTC, HTTP, stats, screenshots, tray, hotkeys
dist/                the built frontend that Tauri embeds
build.ps1            builds the three of them in the right order
```

## How it fits together

Tauri owns the window, the position and the bridge. Dioxus owns the pixels.
They talk over `invoke`, which the page reaches through
`window.__TAURI__.core.invoke` — no npm, no bundler, no JavaScript in the
project except the few lines in `ui/index.html` that start the wasm.

The state of the island does **not** live in the Tauri state. It lives on a
thread of its own (`atoll-island`), because the media session is a COM object
and COM objects belong to the thread that made them. The commands send one
message over a channel and receive a `Snapshot` back:

```
webview ──invoke island_state──▶ Engine thread ──▶ Snapshot (JSON)
webview ──invoke island_act────▶ Engine thread ──▶ act, then Snapshot
```

The engine also builds the command bar and puts the action of every entry into
the snapshot, so the page runs it by handing the same JSON back: the frontend
never has to know what a command means. Translations travel with the snapshot
as a map of labels, which saves a second round trip per redraw.

## Pages

All ten pages of the old island are here, on the data the engine collects:

| page | what it shows |
| --- | --- |
| home | the weather, what plays, the grid into everything else |
| music | title, artist, source, progress, lyrics, play/pause, next, previous |
| weather | temperature, feels like, humidity, pressure, wind, UV, the next hours |
| timers | timer, pomodoro and stopwatch, the minutes, the ring |
| clipboard | the history, copy an item back, forget it |
| notes | write, list and delete |
| calendar | reminders written in plain words, list and delete |
| system | CPU, RAM, battery |
| settings | theme, glass, character, language, FPS, the city, the modules |
| agents | the bridge, a permission that waits, the OpenCode and Claude Code hooks |

## Build

```powershell
cargo install wasm-bindgen-cli --version 0.2.105 --locked   # once
.\build.ps1
"$env:LOCALAPPDATA\atoll-build\atoll-tauri\release\atoll-tauri.exe"
```

`wasm-bindgen` has to be exactly the version pinned in `ui/Cargo.toml`; the two
refuse to work together otherwise.

`build.ps1` puts `target/` into `%LOCALAPPDATA%\atoll-build`, not into the
project. The reason is `windres`: it is handed the generated resource file and
the icon through `OUT_DIR`, and it cannot open the non-ASCII project path
(`Проект по умолчанию`). Rust's own linker, which `.cargo/config.toml` selects,
does not mind such paths at all.

## What is not here yet

The old island could also draw a frosted-glass background, run a global hotkey,
live in the tray and mirror Windows notifications. The feature switches for
those exist and the native code for the hotkey and the tray is in
`native/atoll-win`, but the Tauri shell does not wire them up yet.

## Differences from the old island

- the panel is a real layout, so long lists scroll instead of being cut to fit;
- the command bar is a text field, so there is no hit-testing any more;
- the pages are plain functions over one snapshot, not a redraw of the whole
  island thirty times a second: the panel is repainted when the engine answers.
