//! The pages of the panel.
//!
//! Every page is a plain function, not a component: the island has one
//! component and the pages only turn a [`Snapshot`] into a picture, so no
//! hooks and no props machinery are needed here.

use dioxus::prelude::*;
use serde_json::Value;

use crate::api::{Action, Snapshot};

/// What a page can do to the island.
///
/// Both are `Copy`, so every button can take its own copy into its closure.
#[derive(Clone, Copy)]
pub struct Deck {
    /// Do something and redraw from the answer.
    pub act: fn(Action),
    /// Do something the engine described itself, like a command bar entry.
    pub run: fn(Value),
}

/// The icon of a page in the home grid.
fn icon(id: &str) -> &'static str {
    match id {
        "music" => "♫",
        "weather" => "☀",
        "timers" => "⏱",
        "clipboard" => "📋",
        "notes" => "📝",
        "calendar" => "🗓",
        "system" => "📊",
        "settings" => "⚙",
        "agents" => "🤖",
        _ => "•",
    }
}

/// The home page: what is going on, and the way into everything else.
pub fn home(data: &Snapshot, deck: Deck) -> Element {
    let act = deck.act;
    let placeholders = data.label("media.nothing");
    rsx! {
        div { class: "body",
            if !data.weather.empty {
                div { class: "note",
                    "{data.weather.city}  ·  {data.weather.temperature}  ·  {data.weather.wind}"
                }
            }
            if !data.media.empty {
                div { class: "row-title", "{data.media.title}" }
                div { class: "row-hint", "{data.media.artist}" }
            } else {
                div { class: "note", "{placeholders}" }
            }
            div { class: "cards", style: "margin-top: 6px;",
                for page in data.pages.iter().filter(|page| page.id != "home") {
                    button {
                        key: "{page.id}",
                        class: "card",
                        onclick: {
                            let id = page.id.clone();
                            move |_| act(Action::SetPage { page: id.clone() })
                        },
                        span { style: "font-size: 19px;", "{icon(&page.id)}" }
                        span { "{page.title}" }
                    }
                }
            }
        }
    }
}

/// The music page.
pub fn music(data: &Snapshot, deck: Deck) -> Element {
    let act = deck.act;
    let media = &data.media;
    if media.empty {
        return rsx! {
            div { class: "body", div { class: "page-title", "{data.label(\"page.music\")}" }
                div { class: "note", "{data.label(\"media.nothing\")}" }
            }
        };
    }
    let share = format!("{:.1}%", media.progress * 100.0);
    let play_icon = if media.playing { "⏸" } else { "▶" };
    rsx! {
        div { class: "body",
            div { class: "track",
                div { class: "title", "{media.title}" }
                div { class: "artist", "{media.artist}" }
                if !media.source.is_empty() {
                    div { class: "source", "{media.source}" }
                }
            }
            div { class: "progress", style: "margin-top: 10px;",
                div { class: "fill", style: "width: {share};" }
            }
            div { class: "times",
                span { "{media.position}" }
                span { "{media.duration}" }
            }
            if let Some(line) = media.lyrics.clone() {
                div { class: "lyrics", "„{line}”" }
            }
            div { class: "player",
                button { onclick: move |_| act(Action::MediaPrevious), "⏮" }
                button { class: "play", onclick: move |_| act(Action::MediaPlayPause), "{play_icon}" }
                button { onclick: move |_| act(Action::MediaNext), "⏭" }
            }
        }
    }
}

/// The weather page.
pub fn weather(data: &Snapshot, _deck: Deck) -> Element {
    let weather = &data.weather;
    if weather.empty {
        return rsx! {
            div { class: "body",
                div { class: "page-title", "{data.label(\"page.weather\")}" }
                div { class: "note", "{data.label(\"weather.no_city\")}" }
            }
        };
    }
    let rows = [
        (data.label("weather.humidity"), weather.humidity.clone()),
        (data.label("weather.pressure"), weather.pressure.clone()),
        (data.label("weather.wind"), weather.wind.clone()),
        (data.label("weather.uv"), weather.uv.clone()),
    ];
    rsx! {
        div { class: "body",
            div { class: "weather-big", "{weather.temperature}" }
            div { class: "weather-city", "{weather.city}" }
            div { style: "margin-top: 8px;",
                for (name, value) in rows {
                    div { class: "line",
                        span { class: "key", "{name}" }
                        span { class: "value", "{value}" }
                    }
                }
            }
            if !weather.hourly.is_empty() {
                div { class: "hourly",
                    for hour in weather.hourly.iter() {
                        div { key: "{hour.label}", class: "hour",
                            span { "{hour.label}" }
                            b { "{hour.temperature}" }
                        }
                    }
                }
            }
        }
    }
}

/// The timer page.
pub fn timers(data: &Snapshot, deck: Deck) -> Element {
    let act = deck.act;
    let timer = &data.timer;
    if !timer.present {
        return rsx! {
            div { class: "body",
                div { class: "page-title", "{data.label(\"page.timers\")}" }
                div { class: "note", "{data.label(\"common.off\")}" }
            }
        };
    }
    let share = format!("{:.1}%", timer.progress * 100.0);
    let kinds = [
        ("timer", data.label("timer.timer")),
        ("pomodoro", data.label("timer.pomodoro")),
        ("stopwatch", data.label("timer.stopwatch")),
    ];
    let start = if timer.running {
        data.label("timer.pause")
    } else {
        data.label("timer.start")
    };
    rsx! {
        div { class: "body",
            div { class: "chips",
                for (kind, title) in kinds {
                    button {
                        key: "{kind}",
                        class: if timer.kind == kind { "chip active" } else { "chip" },
                        onclick: move |_| act(Action::TimerKind { name: kind.to_string() }),
                        "{title}"
                    }
                }
            }
            div { class: "timer-face",
                div { class: "ring", style: "--share: {share};" }
                div { class: "timer-big", "{timer.text}" }
            }
            if timer.can_pick_minutes {
                div { class: "chips", style: "justify-content: center;",
                    for minutes in [5u32, 10, 15, 30, 60] {
                        button {
                            key: "{minutes}",
                            class: "chip",
                            onclick: move |_| act(Action::SetMinutes { minutes }),
                            "{minutes} min"
                        }
                    }
                }
            }
            div { class: "row-of-buttons",
                button { class: "btn primary", style: "flex: 1;",
                    onclick: move |_| act(Action::TimerToggle),
                    "{start}"
                }
                button { class: "btn", style: "flex: 1;",
                    onclick: move |_| act(Action::TimerReset),
                    "{data.label(\"timer.reset\")}"
                }
            }
        }
    }
}

/// The clipboard history.
pub fn clipboard(data: &Snapshot, deck: Deck) -> Element {
    let act = deck.act;
    if data.clipboard.is_empty() {
        return rsx! {
            div { class: "body",
                div { class: "page-title", "{data.label(\"page.clipboard\")}" }
                div { class: "note", "{data.label(\"clipboard.empty\")}" }
            }
        };
    }
    rsx! {
        div { class: "body",
            div { style: "display: flex; align-items: center; gap: 10px;",
                div { class: "page-title", style: "flex: 1;", "{data.label(\"page.clipboard\")}" }
                button { class: "btn", style: "height: 26px; font-size: 12px;",
                    onclick: move |_| act(Action::ClearClipboard),
                    "× Clear"
                }
            }
            for (index, item) in data.clipboard.iter().enumerate() {
                div {
                    key: "{index}",
                    class: "item",
                    style: "cursor: pointer;",
                    onclick: move |_| act(Action::CopyClipboard { index }),
                    span { class: "item-main", "{item.text}" }
                    span { class: "item-sub", "{item.ago}" }
                }
            }
        }
    }
}

/// The notes.
pub fn notes(data: &Snapshot, deck: Deck, mut draft: Signal<String>) -> Element {
    let act = deck.act;
    let add = data.label("common.save");
    let empty = data.label("notes.empty");
    rsx! {
        div { class: "body",
            div { class: "field",
                input {
                    placeholder: "+ Note",
                    spellcheck: "false",
                    value: "{draft}",
                    oninput: move |event| draft.set(event.value()),
                    onkeydown: move |event| {
                        if event.key() == Key::Enter && !draft().trim().is_empty() {
                            act(Action::AddNote { text: draft() });
                            draft.set(String::new());
                        }
                    },
                }
                button { class: "btn primary",
                    onclick: move |_| {
                        if !draft().trim().is_empty() {
                            act(Action::AddNote { text: draft() });
                            draft.set(String::new());
                        }
                    },
                    "{add}"
                }
            }
            if data.notes.is_empty() {
                div { class: "note", "{empty}" }
            }
            for (index, text) in data.notes.iter().enumerate() {
                div { key: "{index}", class: "item",
                    span { class: "item-main", "{text}" }
                    button { class: "item-x",
                        onclick: move |_| act(Action::DeleteNote { index }),
                        "×"
                    }
                }
            }
        }
    }
}

/// The reminders.
pub fn calendar(data: &Snapshot, deck: Deck, mut draft: Signal<String>) -> Element {
    let act = deck.act;
    let add = data.label("common.save");
    let empty = data.label("notes.empty");
    rsx! {
        div { class: "body",
            div { class: "field",
                input {
                    placeholder: "+ Reminder",
                    spellcheck: "false",
                    value: "{draft}",
                    oninput: move |event| draft.set(event.value()),
                    onkeydown: move |event| {
                        if event.key() == Key::Enter && !draft().trim().is_empty() {
                            act(Action::AddReminder { text: draft() });
                            draft.set(String::new());
                        }
                    },
                }
                button { class: "btn primary",
                    onclick: move |_| {
                        if !draft().trim().is_empty() {
                            act(Action::AddReminder { text: draft() });
                            draft.set(String::new());
                        }
                    },
                    "{add}"
                }
            }
            if data.reminders.is_empty() {
                div { class: "note", "{empty}" }
            }
            for (index, reminder) in data.reminders.iter().enumerate() {
                div { key: "{index}", class: "item",
                    span { class: "item-main", "{reminder.title}" }
                    span { class: "item-sub", "{reminder.when}" }
                    button { class: "item-x",
                        onclick: move |_| act(Action::DeleteReminder { index }),
                        "×"
                    }
                }
            }
        }
    }
}

/// The system monitor.
pub fn system(data: &Snapshot, _deck: Deck) -> Element {
    let stats = &data.stats;
    let cpu = format!("{:.0}%", stats.cpu);
    let cpu_share = format!("{:.1}%", stats.cpu.clamp(0.0, 100.0));
    let ram = format!("{:.0}%", stats.ram_share * 100.0);
    let ram_share = format!("{:.1}%", stats.ram_share * 100.0);
    rsx! {
        div { class: "body",
            div { class: "line",
                span { class: "key", "{data.label(\"system.cpu\")}" }
                span { class: "value", "{cpu}" }
            }
            div { class: "bar", div { class: "bar-fill", style: "width: {cpu_share};" } }
            div { class: "line",
                span { class: "key", "{data.label(\"system.ram\")}" }
                span { class: "value", "{ram} · {stats.ram_text}" }
            }
            div { class: "bar", div { class: "bar-fill", style: "width: {ram_share};" } }
            if let Some(battery) = stats.battery {
                {
                    let value = format!("{battery:.0}%");
                    let share = format!("{:.1}%", battery.clamp(0.0, 100.0));
                    rsx! {
                        div { class: "line",
                            span { class: "key", "{data.label(\"system.battery\")}" }
                            span { class: "value", "{value}" }
                        }
                        div { class: "bar", div { class: "bar-fill", style: "width: {share};" } }
                    }
                }
            }
        }
    }
}

/// The settings: the look at the top, the modules below.
pub fn settings(data: &Snapshot, deck: Deck, mut city: Signal<Option<String>>) -> Element {
    let act = deck.act;
    let settings = &data.settings;
    let on = data.label("common.on");
    let off = data.label("common.off");
    let flag = |value: bool| if value { on.clone() } else { off.clone() };
    let writing = city().is_some();
    let city_text = city().unwrap_or_default();

    let rows = [
        (
            data.label("settings.theme"),
            settings.theme_name.clone(),
            Action::ToggleTheme,
        ),
        (
            data.label("settings.glass"),
            flag(settings.glass),
            Action::ToggleGlass,
        ),
        (
            data.label("settings.character"),
            settings.character_name.clone(),
            Action::CycleCharacter,
        ),
        (
            data.label("settings.reactive"),
            flag(settings.reactive),
            Action::ToggleReactive,
        ),
        (
            data.label("settings.language"),
            settings.language.clone(),
            Action::CycleLanguage,
        ),
        (
            data.label("settings.fps"),
            settings.fps.clone(),
            Action::CycleFps,
        ),
        (
            data.label("settings.hide_fullscreen"),
            flag(settings.hide_in_fullscreen),
            Action::ToggleHideFullscreen,
        ),
    ];

    rsx! {
        div { class: "body",
            div { class: "section", "{data.label(\"settings.look\")}" }
            for (name, value, action) in rows {
                button {
                    key: "{name}",
                    class: "setting",
                    onclick: move |_| act(action.clone()),
                    span { class: "key", "{name}" }
                    span { class: "value", "{value}" }
                }
            }
            if writing {
                div { class: "field",
                    input {
                        placeholder: "{data.label(\"settings.city\")}",
                        spellcheck: "false",
                        value: "{city_text}",
                        oninput: move |event| city.set(Some(event.value())),
                        onkeydown: move |event| {
                            if event.key() == Key::Enter {
                                if let Some(text) = city() {
                                    act(Action::SetCity { city: text });
                                    city.set(None);
                                }
                            }
                        },
                    }
                    button { class: "btn primary",
                        onclick: move |_| {
                            if let Some(text) = city() {
                                act(Action::SetCity { city: text });
                                city.set(None);
                            }
                        },
                        "{data.label(\"common.save\")}"
                    }
                }
            } else {
                let current = settings.city.clone();
                button { class: "setting",
                    onclick: move |_| city.set(Some(current.clone())),
                    span { class: "key", "{data.label(\"settings.city\")}" }
                    span { class: "value",
                        if settings.city.is_empty() { "—" } else { "{settings.city}" }
                    }
                }
            }

            div { class: "section", "{data.label(\"settings.modules\")}" }
            div { class: "modules",
                for feature in data.features.iter() {
                    button {
                        key: "{feature.id}",
                        class: if feature.on { "module" } else { "module off" },
                        title: feature.blocked.clone().unwrap_or_default(),
                        onclick: {
                            let id = feature.id.clone();
                            move |_| act(Action::ToggleFeature { id: id.clone() })
                        },
                        span { class: if feature.on { "switch on" } else { "switch" } }
                        span { "{feature.title}" }
                    }
                }
            }
        }
    }
}

/// The agents: the bridge, a permission that waits, and the integrations.
pub fn agents(data: &Snapshot, deck: Deck) -> Element {
    let act = deck.act;
    let bridge = data.label("feature.ai-bridge");
    let connected = data.label("agent.connected");
    let not_connected = data.label("agent.not_connected");
    let port = data.agents.port;
    rsx! {
        div { class: "body",
            div { class: "item",
                span { class: if data.agents.running { "agent-dot on" } else { "agent-dot" } }
                span { class: "item-main", "{bridge}" }
                span { class: "item-sub", ":{port}" }
            }

            if let Some(request) = data.agents.pending.clone() {
                div { class: "permission",
                    div { class: "title", "{data.label(\"agent.permission.title\")}" }
                    div { class: "tool", "{request.tool}" }
                    div { class: "details", "{request.details}" }
                    div { class: "buttons",
                        button { class: "btn primary",
                            onclick: move |_| act(Action::AgentAnswer { decision: "allow".into() }),
                            "{data.label(\"agent.permission.allow\")}"
                        }
                        button { class: "btn",
                            onclick: move |_| act(Action::AgentAnswer { decision: "always".into() }),
                            "{data.label(\"agent.permission.always\")}"
                        }
                        button { class: "btn",
                            onclick: move |_| act(Action::AgentAnswer { decision: "deny".into() }),
                            "{data.label(\"agent.permission.deny\")}"
                        }
                    }
                }
            }

            if let Some(plugin) = data.agents.opencode.clone() {
                div { class: "agent-card",
                    h4 { "{data.label(\"feature.opencode\")}" }
                    div { class: "hint", "{data.label(\"agent.opencode.hint\")}" }
                    div { class: "agent-foot",
                        span { class: if plugin.installed { "agent-dot on" } else { "agent-dot" } }
                        span { class: "item-sub",
                            if plugin.installed { "{connected}" } else { "{not_connected}" }
                        }
                        button { class: "btn",
                            onclick: move |_| act(Action::ToggleOpenCode),
                            if plugin.installed {
                                "{data.label(\"agent.disconnect\")}"
                            } else {
                                "{data.label(\"agent.connect\")}"
                            }
                        }
                    }
                }
            }

            if let Some(plugin) = data.agents.claude.clone() {
                div { class: "agent-card",
                    h4 { "{data.label(\"feature.claude-code\")}" }
                    div { class: "hint", "{data.label(\"agent.claude.hint\")}" }
                    div { class: "agent-foot",
                        span { class: if plugin.installed { "agent-dot on" } else { "agent-dot" } }
                        span { class: "item-sub",
                            if plugin.installed { "{connected}" } else { "{not_connected}" }
                        }
                        button { class: "btn",
                            onclick: move |_| act(Action::ToggleClaude),
                            if plugin.installed {
                                "{data.label(\"agent.disconnect\")}"
                            } else {
                                "{data.label(\"agent.connect\")}"
                            }
                        }
                    }
                }
            }
        }
    }
}
