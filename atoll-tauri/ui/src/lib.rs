//! The island, drawn with Dioxus and shown by Tauri.
//!
//! This is the prototype of the rewrite: the same island, but the picture is
//! made by the webview instead of `tiny-skia`. Everything that needs Windows
//! (the window, the hotkeys later, the tray later) lives in the Tauri side;
//! this crate only knows how to look.

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use serde::Deserialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

/// The helper that `index.html` puts on `window`: it forwards a command to the
/// Tauri side and hands back the promise.
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = atollInvoke, catch)]
    fn atoll_invoke(command: &str) -> Result<js_sys::Promise, JsValue>;
}

/// What the Tauri side knows about itself.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
struct IslandInfo {
    version: String,
    backend: String,
    ui: String,
    host: String,
    arch: String,
}

/// The pages of the island, in the order they are shown.
const PAGES: [&str; 6] = [
    "Главная",
    "Медиа",
    "Погода",
    "Таймеры",
    "Заметки",
    "Настройки",
];

/// What a command does.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cmd {
    /// Go to a page.
    Go(usize),
    /// Switch between the dark and the light theme.
    ToggleTheme,
    /// Put the panel away.
    Collapse,
}

/// Every command of the island.
fn commands() -> Vec<(&'static str, &'static str, Cmd)> {
    let mut all: Vec<(&'static str, &'static str, Cmd)> = PAGES
        .iter()
        .enumerate()
        .map(|(index, name)| (*name, "перейти на страницу", Cmd::Go(index)))
        .collect();
    all.push(("Сменить тему", "тёмная или светлая", Cmd::ToggleTheme));
    all.push(("Свернуть остров", "убрать панель", Cmd::Collapse));
    all
}

/// The commands that match what was typed.
///
/// Only the titles are searched: the hints are the same few phrases for every
/// page, so matching them would answer "С" with all six pages.
fn matching(query: &str) -> Vec<(&'static str, &'static str, Cmd)> {
    let needle = query.trim().to_lowercase();
    commands()
        .into_iter()
        .filter(|(title, _, _)| needle.is_empty() || title.to_lowercase().contains(&needle))
        .collect()
}

/// Ask the Tauri side for something and forget the answer.
fn call(command: &str) {
    if let Ok(promise) = atoll_invoke(command) {
        spawn(async move {
            let _ = JsFuture::from(promise).await;
        });
    }
}

/// Resize the window for the closed or the open island.
fn resize(expanded: bool) {
    call(if expanded {
        "island_expand"
    } else {
        "island_collapse"
    });
}

/// Do what a command says.
fn run(cmd: Cmd, page: &mut Signal<usize>, dark: &mut Signal<bool>, expanded: &mut Signal<bool>) {
    match cmd {
        Cmd::Go(index) => page.set(index),
        Cmd::ToggleTheme => {
            let value = dark();
            dark.set(!value);
        }
        Cmd::Collapse => {
            expanded.set(false);
            resize(false);
        }
    }
}

/// The entry point the page calls once the wasm module is ready.
#[wasm_bindgen]
pub fn atoll_start() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut expanded = use_signal(|| false);
    let mut page = use_signal(|| 0usize);
    let mut query = use_signal(String::new);
    let mut dark = use_signal(|| true);
    let mut clock = use_signal(|| "--:--".to_string());
    let mut date = use_signal(String::new);
    let mut info = use_signal(IslandInfo::default);

    // The clock. Twice a second is plenty: only the minute is shown.
    use_future(move || async move {
        loop {
            let now = js_sys::Date::new_0();
            clock.set(format!("{:02}:{:02}", now.get_hours(), now.get_minutes()));
            let text = now.to_locale_date_string("ru-RU", &JsValue::UNDEFINED);
            date.set(String::from(text));
            TimeoutFuture::new(500).await;
        }
    });

    // One real round trip over the Tauri bridge, so the prototype shows that
    // the two halves can talk.
    use_future(move || async move {
        if let Ok(promise) = atoll_invoke("island_info") {
            if let Ok(value) = JsFuture::from(promise).await {
                if let Ok(parsed) = serde_wasm_bindgen::from_value::<IslandInfo>(value) {
                    info.set(parsed);
                }
            }
        }
    });

    let found = matching(&query());

    rsx! {
        div { class: "island",
            if !expanded() {
                // The closed island: the clock, the weather and what plays.
                div {
                    class: if dark() { "pill dark" } else { "pill light" },
                    onclick: move |_| {
                        expanded.set(true);
                        resize(true);
                    },
                    span { class: "clock", "{clock()}" }
                    span { class: "dot-sep" }
                    span { class: "weather", "—°" }
                    div { class: "bars",
                        i {}
                        i {}
                        i {}
                        i {}
                    }
                    span { class: "playing", "Ничего не играет" }
                }
            } else {
                div {
                    class: if dark() { "panel dark" } else { "panel light" },
                    // The header is where the window is dragged by.
                    div { class: "head", "data-tauri-drag-region": "true",
                        span { class: "brand", "atoll" }
                        div { class: "dots",
                            for (index, name) in PAGES.iter().enumerate() {
                                button {
                                    class: if index == page() { "dot active" } else { "dot" },
                                    title: "{name}",
                                    onclick: move |_| page.set(index),
                                }
                            }
                        }
                        button {
                            class: "ghost",
                            title: "Тема",
                            onclick: move |_| {
                                let value = dark();
                                dark.set(!value);
                            },
                            "◐"
                        }
                        button {
                            class: "ghost",
                            title: "Свернуть",
                            onclick: move |_| {
                                expanded.set(false);
                                resize(false);
                            },
                            "✕"
                        }
                    }

                    div { class: "time-row",
                        span { class: "clock big", "{clock()}" }
                        span { class: "date", "{date()}" }
                    }

                    // The command bar, the reason the webview is worth it: a
                    // text field is one line of RSX instead of a hit-test.
                    input {
                        class: "query",
                        placeholder: "Команда или страница…",
                        spellcheck: "false",
                        value: "{query}",
                        oninput: move |event| query.set(event.value()),
                        onkeydown: move |event| match event.key() {
                            Key::Enter => {
                                if let Some((_, _, cmd)) = matching(&query()).first().copied() {
                                    run(cmd, &mut page, &mut dark, &mut expanded);
                                    query.set(String::new());
                                }
                            }
                            // The drawn island closes the command line with the
                            // same key; a second one puts the panel away.
                            Key::Escape => {
                                if query().is_empty() {
                                    expanded.set(false);
                                    resize(false);
                                } else {
                                    query.set(String::new());
                                }
                            }
                            _ => {}
                        },
                    }

                    if !query().is_empty() {
                        div { class: "results",
                            if found.is_empty() {
                                div { class: "empty", "Ничего не нашлось" }
                            }
                            for (index, (title, hint, cmd)) in found.iter().copied().enumerate() {
                                div {
                                    class: if index == 0 { "row selected" } else { "row" },
                                    onclick: move |_| {
                                        run(cmd, &mut page, &mut dark, &mut expanded);
                                        query.set(String::new());
                                    },
                                    div { class: "row-title", "{title}" }
                                    div { class: "row-hint", "{hint}" }
                                }
                            }
                        }
                    } else if page() == 0 {
                        div { class: "cards",
                            div { class: "card", onclick: move |_| page.set(3), "⏱", span { "Таймеры" } }
                            div { class: "card", onclick: move |_| page.set(4), "📝", span { "Заметки" } }
                            div { class: "card", onclick: move |_| page.set(2), "☀", span { "Погода" } }
                            div { class: "card", onclick: move |_| page.set(5), "⚙", span { "Настройки" } }
                        }
                    } else if page() == 5 {
                        div { class: "page",
                            div { class: "line", span { class: "key", "Оболочка" } span { "{info().backend}" } }
                            div { class: "line", span { class: "key", "Интерфейс" } span { "{info().ui}" } }
                            div { class: "line", span { class: "key", "Версия" } span { "{info().version}" } }
                            div { class: "line", span { class: "key", "Машина" } span { "{info().host} · {info().arch}" } }
                            div { class: "line", span { class: "key", "Движок" } span { "WebView2" } }
                        }
                    } else {
                        div { class: "page",
                            div { class: "page-title", "{PAGES[page()]}" }
                            div { class: "page-note", "Страница ещё не перенесена: прототип показывает оболочку." }
                        }
                    }
                }
            }
        }
    }
}
