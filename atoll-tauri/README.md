# Atoll, the Dioxus + Tauri prototype

The same island, drawn by a webview instead of `tiny-skia`.

```
ui/        the island in Dioxus (compiled to wasm)
src-tauri/ the window, the position and the bridge, in Tauri 2
dist/      the built frontend that Tauri embeds
build.ps1  builds the three of them in the right order
```

## Why two halves

Tauri has no opinion about the look: it owns the window, the tray and the
hotkeys. Dioxus owns the pixels. They talk over `invoke`, which the page reaches
through `window.__TAURI__.core.invoke` — no npm, no bundler, no JavaScript in
the project except the eight lines in `ui/index.html` that start the wasm.

## Build

```powershell
cargo install wasm-bindgen-cli --version 0.2.105 --locked   # once
.\build.ps1
"$env:LOCALAPPDATA\atoll-build\atoll-tauri\release\atoll-tauri.exe"
```

`wasm-bindgen` has to be exactly the version pinned in `ui/Cargo.toml`; the two
refuse to work together otherwise.

`build.ps1` puts `target/` into `%LOCALAPPDATA%\atoll-build`, not into the
project, and that is not tidiness: the project path has non-ASCII characters in
it, and the MinGW linker of this toolchain cannot open such paths — it fails
with `cannot find ...rlib` for files that are right there. Any ASCII target
directory fixes it.

## What works today

- the closed pill: clock, weather place, the equaliser and what is playing;
- the open panel: six pages, the dots, the light and dark theme;
- the command bar: type a page or a command, Enter runs it;
- the window: transparent, frameless, always on top, centred at the top of the
  screen, and it grows from 470x82 to 454x564 when it opens;
- the bridge: the settings page shows the versions it got back from Rust.

## What is not here yet

The prototype deliberately keeps the old `atoll-rs` binary untouched, so the
two can be compared side by side. Still to port: media (SMTC), weather, timers,
notes, clipboard, the screenshot, the tray, the global hotkeys and the agent
bridge. Each of those is native code that already exists in `atoll-win`; the
work is to wrap it in Tauri commands.
