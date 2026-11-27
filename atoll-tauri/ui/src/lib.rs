//! The island, drawn with Dioxus and shown by Tauri.
//!
//! The window, the modules and the state live on the Tauri side; this crate
//! only asks for a [`Snapshot`] and turns it into a picture. Every page of the
//! old island is here: home, music, weather, timers, the clipboard, notes, the
//! calendar, the system monitor, the settings and the agents.

mod api;
mod pages;

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use serde_json::Value;
use wasm_bindgen::prelude::*;

use api::{Action, Snapshot};

/// How often the island asks the engine what it looks like, in milliseconds.
///
/// The engine keeps its own rhythm for the expensive parts (the media session,
/// the weather, the system numbers), so this is only the pace of the picture.
const POLL_MS: u32 = 200;

/// The island as it was the last time the engine answered.
///
/// The pages are plain functions, not components, so the snapshot lives in a
/// global signal: a button deep inside a page can change it without every
/// function in between taking a handle to it.
static SNAPSHOT: GlobalSignal<Option<Snapshot>> = Signal::global(|| None);

/// The entry point `index.html` calls once the wasm module is ready.
#[wasm_bindgen]
pub fn atoll_start() {
    dioxus::launch(App);
}

/// Send an action to the engine and take the island as it is afterwards.
fn act(action: Action) {
    match serde_json::to_value(&action) {
        Ok(action) => run(action),
        Err(e) => eprintln!("the action does not serialise: {e}"),
    }
}

/// Run an action the engine described itself, like a command bar entry.
fn run(action: Value) {
    spawn(async move {
        match api::act(action).await {
            Ok(snapshot) => *SNAPSHOT.write() = Some(snapshot),
            Err(e) => eprintln!("the engine did not answer: {e}"),
        }
    });
}

/// The handlers a page takes, as plain function pointers.
fn deck() -> pages::Deck {
    pages::Deck { act, run }
}

/// Open or close the island.
fn set_expanded(mut expanded: Signal<bool>, open: bool) {
    expanded.set(open);
    spawn(async move {
        api::resize(open).await;
    });
}

/// The island itself.
#[component]
fn App() -> Element {
    let mut expanded = use_signal(|| false);
    let mut query = use_signal(String::new);
    // One draft per page that has a text field, so the text survives a redraw.
    let note = use_signal(String::new);
    let reminder = use_signal(String::new);
    let city = use_signal(|| None::<String>);

    // The engine is asked for a snapshot a few times a second. The first
    // answer also paints the island, which is why the panel is empty for a
    // single frame at the start.
    //
    // The same answer carries the requests of the shell: a shortcut or the tray
    // menu bumps a counter, and the panel opens when the counter moves.
    use_future(move || async move {
        let mut seen: Option<u32> = None;
        loop {
            match api::state().await {
                Ok(snapshot) => {
                    if seen.is_some_and(|before| before != snapshot.open_request) {
                        set_expanded(expanded, true);
                    }
                    seen = Some(snapshot.open_request);
                    *SNAPSHOT.write() = Some(snapshot);
                }
                Err(e) => eprintln!("the island did not answer: {e}"),
            }
            TimeoutFuture::new(POLL_MS).await;
        }
    });

    let Some(data) = SNAPSHOT.read().clone() else {
        return rsx! { div { class: "island" } };
    };

    let theme = if data.settings.dark { "dark" } else { "light" };
    // With the glass on the island is see-through: the colour of the theme is
    // laid over the blur at the strength the user chose.
    let glass = if data.settings.glass { " glass" } else { "" };
    let tint = format!("--tint: {}%", data.settings.glass_tint);

    // ---- the closed island --------------------------------------------

    if !expanded() {
        let pill = format!("pill {theme}{glass}");
        let bars = if data.media.playing {
            "bars"
        } else {
            "bars still"
        };
        return rsx! {
            div { class: "island",
                div {
                    class: "{pill}",
                    style: "{tint}",
                    onclick: move |_| set_expanded(expanded, true),
                    span { class: "clock", "{data.clock}" }
                    span { class: "dot-sep" }
                    // A Windows notification takes the place of the rest for as
                    // long as it is on show.
                    if let Some(toast) = data.toast.clone() {
                        span { class: "toast",
                            span { class: "toast-app", "{toast.app}" }
                            b { "{toast.title}" }
                        }
                    } else {
                        if !data.weather.empty {
                            span { class: "weather", "{data.weather.temperature}" }
                        }
                        if !data.media.empty {
                            div { class: "{bars}",
                                i {}
                                i {}
                                i {}
                                i {}
                            }
                            span { class: "playing", "{data.media.title}" }
                        }
                    }
                }
            }
        };
    }

    // ---- the open panel -----------------------------------------------

    let needle = query().trim().to_lowercase();
    let found: Vec<api::CommandView> = if needle.is_empty() {
        Vec::new()
    } else {
        data.commands
            .iter()
            .filter(|command| {
                command.title.to_lowercase().contains(&needle)
                    || command.hint.to_lowercase().contains(&needle)
            })
            .cloned()
            .collect()
    };

    let panel = format!("panel {theme}{glass}");
    let title = data.label("command.title");
    let nothing = data.label("command.nothing");
    // Cloned so the Enter handler owns it: the list itself is drawn below.
    let first_action = found.first().map(|command| command.action.clone());
    let page = data.page.as_str();
    let deck = deck();

    rsx! {
        div { class: "island",
            div {
                class: "{panel}",
                style: "{tint}",
                onkeydown: move |event| {
                    if event.key() == Key::Escape {
                        if query().is_empty() {
                            set_expanded(expanded, false);
                        } else {
                            query.set(String::new());
                        }
                    }
                },

                // The header is where the window is dragged by, and the dots
                // are the pages the engine says are available.
                div { class: "head", "data-tauri-drag-region": "true",
                    span { class: "brand", "atoll" }
                    div { class: "dots",
                        for item in data.pages.iter() {
                            button {
                                key: "{item.id}",
                                class: if *item.id == data.page { "dot active" } else { "dot" },
                                title: "{item.title}",
                                onclick: {
                                    let id = item.id.clone();
                                    move |_| {
                                        query.set(String::new());
                                        act(Action::SetPage { page: id.clone() });
                                    }
                                },
                            }
                        }
                    }
                    button {
                        class: "ghost",
                        title: "{data.settings.theme_name}",
                        onclick: move |_| act(Action::ToggleTheme),
                        "◐"
                    }
                    button {
                        class: "ghost",
                        title: "{data.label(\"common.close\")}",
                        onclick: move |_| {
                            query.set(String::new());
                            set_expanded(expanded, false);
                        },
                        "✕"
                    }
                }

                div { class: "time-row",
                    span { class: "clock big", "{data.clock}" }
                    span { class: "date", "{data.date}" }
                }

                if let Some(message) = data.message.clone() {
                    div { class: "message", "{message}" }
                }

                if let Some(toast) = data.toast.clone() {
                    div { class: "toast-card",
                        div { class: "toast-app", "{toast.app}" }
                        div { class: "toast-title", "{toast.title}" }
                        if !toast.body.is_empty() {
                            div { class: "toast-body", "{toast.body}" }
                        }
                    }
                }

                // The command bar: the engine builds the list, the page only
                // filters it and hands the chosen action back untouched.
                input {
                    class: "query",
                    placeholder: "{title}",
                    spellcheck: "false",
                    autofocus: "true",
                    value: "{query}",
                    oninput: move |event| query.set(event.value()),
                    onkeydown: move |event| {
                        if event.key() == Key::Enter {
                            if let Some(action) = first_action.clone() {
                                run(action);
                                query.set(String::new());
                            }
                        } else if event.key() == Key::Escape {
                            if query().is_empty() {
                                set_expanded(expanded, false);
                            } else {
                                query.set(String::new());
                            }
                        }
                    },
                }

                if !needle.is_empty() {
                    div { class: "results",
                        if found.is_empty() {
                            div { class: "note", "{nothing}" }
                        }
                        for (index, command) in found.iter().enumerate() {
                            div {
                                key: "{index}",
                                class: if index == 0 { "row selected" } else { "row" },
                                onclick: {
                                    let action = command.action.clone();
                                    move |_| {
                                        run(action.clone());
                                        query.set(String::new());
                                    }
                                },
                                div { class: "row-title", "{command.title}" }
                                div { class: "row-hint", "{command.hint}" }
                            }
                        }
                    }
                } else {
                    {match page {
                        "music" => pages::music(&data, deck),
                        "weather" => pages::weather(&data, deck),
                        "timers" => pages::timers(&data, deck),
                        "clipboard" => pages::clipboard(&data, deck),
                        "notes" => pages::notes(&data, deck, note),
                        "calendar" => pages::calendar(&data, deck, reminder),
                        "system" => pages::system(&data, deck),
                        "settings" => pages::settings(&data, deck, city),
                        "agents" => pages::agents(&data, deck),
                        _ => pages::home(&data, deck),
                    }}
                }
            }
        }
    }
}
