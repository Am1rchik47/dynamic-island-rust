# Atoll — the Rust edition

A Dynamic Island-style island for Windows, rewritten in Rust.

The original is a WPF application (C#, .NET 10). This is a native port: no
runtime to install, one small binary, and every part of the island can be
switched off on its own.

```
crates/atoll-core   the parts that do not need Windows: settings, the feature
                    registry, the translations, the data the island shows
crates/atoll-win    the Windows layer: the layered window, the tray icon, the
                    shortcuts, the clipboard, the media session, the local bridge
crates/atoll        the app itself: the drawing, the pages, the modules
assets              the OpenCode plugin and the Claude Code hook
```

---

## Build and run

```bash
cargo build --release
cargo run --release
```

The binary lands in `target/release/atoll.exe`.

> On Windows the GNU toolchain works out of the box (`rustup default
> stable-x86_64-pc-windows-gnu`) and needs no Visual Studio. With the MSVC
> toolchain, install the Visual C++ build tools.

### What the app does when it starts

- puts a small pill at the top of the screen with the time and the weather;
- connects to the Windows media controls so the pill can show what is playing;
- starts the local bridge that Claude Code and OpenCode talk to;
- puts an icon into the notification area.

---

## Modules: switching parts of the island off

Every part of the island is a **module**. A module can be switched off in two
ways, and both must be open for it to run.

### At run time — `features.toml`

The file lives in `%APPDATA%\Atoll\features.toml` and is created on the first
start. The settings page shows the same switches and writes this file.

```toml
# Atoll feature switches.
#
# `false` stops the module completely: no threads, no timers, no network,
# no icon in the settings page.

media = true
weather = true
lyrics = false
opencode = { enabled = true, reason = "I only use Claude Code" }
```

A module that needs another one follows it: `lyrics` needs `media`, and both
AI modules need the `ai-bridge`. When a dependency is off, the module that
needs it is off too, and the settings page says why.

Switching a module off at run time stops it right away — no restart needed.

### At build time — cargo features

A module that is not compiled into the binary cannot run at all: no code, no
threads, no network, no way to switch it back on.

```bash
# a small build: music and the weather only
cargo build --release --no-default-features --features media,weather

# everything except the modules that talk to the network
cargo build --release --no-default-features --features media,timers,notes,clipboard,system
```

`atoll --features` prints what is in the current build.

### The list

| Module | What it does |
|---|---|
| `media` | now playing from every app that uses the Windows media controls |
| `lyrics` | the words of the song, from lrclib.net |
| `weather` | the forecast, from open-meteo.com |
| `timers` | timer, pomodoro and stopwatch |
| `notes` | quick notes |
| `clipboard` | the last 30 copied items, in memory only |
| `calendar` | reminders written in plain words |
| `system` | processor, memory and battery |
| `characters` | the little character in the pill |
| `glass` | frosted glass behind the island |
| `hotkeys` | the global keyboard shortcuts |
| `tray` | the icon in the notification area |
| `notifications` | mirroring Windows notifications |
| `command-bar` | the command bar |
| `text-tools` | case, keyboard layout, transliteration |
| `claude-code` | the Claude Code bridge |
| `opencode` | the OpenCode bridge |
| `ai-bridge` | the local HTTP endpoint the two bridges share |

---

## OpenCode on the island

The island can show OpenCode's permission requests with **Allow / Always /
Deny** buttons and tell you when a session goes idle.

### Setting it up

1. Open **Settings → Agents**.
2. Press **Install the plugin**.

The island then:

- writes its plugin to OpenCode's plugin folder
  (`~/.config/opencode/plugins/atoll/index.ts`);
- adds that folder to the `plugins` list in `opencode.json`;
- keeps a copy of the old `opencode.json` next to it
  (`opencode.json.before-atoll`).

**Remove the plugin** takes both away again and leaves the rest of the file
alone.

The plugin lives in `assets/opencode-plugin.ts` and is built into the binary,
so the install always matches the version of the app.

### How it works

The plugin listens to OpenCode's events:

| Event | What the island does |
|---|---|
| `permission.asked` | shows the request and waits for an answer |
| `session.idle` | shows that the agent is done |
| `session.execution.failed` | shows that the agent stopped with an error |

When the user answers, the plugin calls `ctx.permission.reply()` with
`once`, `always` or `reject` — exactly the three choices OpenCode knows.

If the island is not running, the plugin gets no answer and says nothing.
OpenCode asks in the terminal as usual.

### The secret

The bridge listens on `127.0.0.1:47812` and only answers calls that carry a
secret from `%LOCALAPPDATA%\Atoll\bridge.token`. The secret is only readable
by the current Windows user, the server refuses requests that carry an
`Origin` or a `Referer` header (so a web page cannot reach it), and the body
has to be small JSON. The comparison of the secret takes the same time whether
it matches or not.

---

## Claude Code on the island

The same idea, the way Claude Code expects it: the island adds a hook script
to `~/.claude/settings.json` for the events `PermissionRequest`, `Notification`
and `Stop`. **Disconnect** removes only the island's own entries and leaves the
rest of the file alone.

---

## Where the files live

| What | Where |
|---|---|
| settings | `%APPDATA%\Atoll\settings.json` |
| module switches | `%APPDATA%\Atoll\features.toml` |
| notes | `%APPDATA%\Atoll\notes.json` |
| the bridge secret | `%LOCALAPPDATA%\Atoll\bridge.token` |
| the log | `%LOCALAPPDATA%\Atoll\log.txt` |

Nothing is collected and there is no telemetry. The network is only used for
the weather, the lyrics and — only when you press the button — the AI agents
on your own machine.

---

## Shortcuts

| Keys | Action |
|---|---|
| `Ctrl`+`Alt`+`I` | show or hide the island |
| `Ctrl`+`Alt`+`T` | dark ↔ light |
| `Alt`+`Space` | the command bar |

---

## License

MIT, like the original.
