//! Translations. The keys are short ASCII names; English is the source language
//! and every other language falls back to it for keys it does not know.
//!
//! Extra catalogs can be dropped into `%APPDATA%\Atoll\lang\<lang>.json` as a
//! flat `{ "key": "text" }` object; they win over the built-in ones.

use std::collections::HashMap;

/// The languages the island ships with.
pub const LANGUAGES: [(&str, &str); 7] = [
    ("en", "English"),
    ("ru", "Русский"),
    ("uk", "Українська"),
    ("es", "Español"),
    ("de", "Deutsch"),
    ("pt", "Português"),
    ("zh", "中文"),
];

/// The built-in catalogs: `(language, key, text)`.
const CATALOG: &[(&str, &str, &str)] = &[
    // ---- general ------------------------------------------------------
    ("en", "app.name", "Atoll"),
    ("en", "common.ok", "OK"),
    ("en", "common.cancel", "Cancel"),
    ("en", "common.save", "Save"),
    ("en", "common.close", "Close"),
    ("en", "common.copy", "Copy"),
    ("en", "common.saved", "Saved"),
    ("en", "common.done", "Done"),
    ("en", "common.error", "Something went wrong"),
    ("en", "common.on", "On"),
    ("en", "common.off", "Off"),
    ("en", "common.enabled", "Enabled"),
    ("en", "common.disabled", "Disabled"),
    ("en", "common.search", "Search"),
    ("en", "common.back", "Back"),

    // ---- pages ---------------------------------------------------------
    ("en", "page.home", "Home"),
    ("en", "page.music", "Music"),
    ("en", "page.weather", "Weather"),
    ("en", "page.timers", "Timer"),
    ("en", "page.clipboard", "Clipboard"),
    ("en", "page.notes", "Notes"),
    ("en", "page.calendar", "Calendar"),
    ("en", "page.system", "System"),
    ("en", "page.settings", "Settings"),
    ("en", "page.agents", "Agents"),

    // ---- features ------------------------------------------------------
    ("en", "feature.media", "Music"),
    ("en", "feature.lyrics", "Lyrics"),
    ("en", "feature.weather", "Weather"),
    ("en", "feature.timers", "Timer"),
    ("en", "feature.notes", "Notes"),
    ("en", "feature.clipboard", "Clipboard history"),
    ("en", "feature.calendar", "Calendar"),
    ("en", "feature.system", "System monitor"),
    ("en", "feature.characters", "Character"),
    ("en", "feature.glass", "Frosted glass"),
    ("en", "feature.hotkeys", "Keyboard shortcuts"),
    ("en", "feature.tray", "Tray icon"),
    ("en", "feature.notifications", "Notifications"),
    ("en", "feature.command-bar", "Command bar"),
    ("en", "feature.text-tools", "Text tools"),
    ("en", "feature.claude-code", "Claude Code"),
    ("en", "feature.opencode", "OpenCode"),
    ("en", "feature.ai-bridge", "AI bridge"),
    ("en", "feature.blocked_by", "Needs “{0}”"),
    ("en", "feature.off_at_build", "Not in this build"),
    ("en", "features.title", "Modules"),
    ("en", "features.hint", "Switch a module off to stop it completely: no threads, no network, no icon."),
    ("en", "features.reload_hint", "Changes are applied right away."),

    // ---- settings ------------------------------------------------------
    ("en", "settings.look", "Look"),
    ("en", "settings.behaviour", "Behaviour"),
    ("en", "settings.modules", "Modules"),
    ("en", "settings.agents", "AI agents"),
    ("en", "settings.dark", "Dark theme"),
    ("en", "settings.glass", "Frosted glass"),
    ("en", "settings.glass_tint", "Glass tint"),
    ("en", "settings.aura", "Glow"),
    ("en", "settings.character", "Character"),
    ("en", "settings.reactive", "Reactive character"),
    ("en", "settings.hand_drawn", "Hand-drawn look"),
    ("en", "settings.docked", "Docked to the top edge"),
    ("en", "settings.expand_on_hover", "Open on hover"),
    ("en", "settings.hide_fullscreen", "Hide in fullscreen games"),
    ("en", "settings.fps", "Frames per second"),
    ("en", "settings.language", "Language"),
    ("en", "settings.city", "City"),
    ("en", "settings.floating", "Float anywhere"),
    ("en", "settings.reset", "Reset to defaults"),
    ("en", "settings.theme", "Theme"),
    ("en", "settings.theme.dark", "Dark"),
    ("en", "settings.theme.light", "Light"),
    ("en", "character.eyes", "Eyes"),
    ("en", "character.claude", "Claude"),
    ("en", "character.opencode", "OpenCode"),

    // ---- the command bar ------------------------------------------------
    ("en", "command.title", "What do you want to do?"),
    ("en", "command.open_page", "Open the page"),
    ("en", "command.theme", "Switch the theme"),
    ("en", "command.theme_hint", "Dark or light"),
    ("en", "command.glass", "Frosted glass"),
    ("en", "command.glass_hint", "Blur what is behind the island"),
    ("en", "command.character", "Another character"),
    ("en", "command.character_hint", "Eyes, Claude or OpenCode"),
    ("en", "command.screenshot", "Take a picture"),
    ("en", "command.screenshot_hint", "Save the screen to the pictures"),
    ("en", "command.clear_clipboard", "Forget the clipboard"),
    ("en", "command.clear_clipboard_hint", "Throw the history away"),
    ("en", "command.nothing", "Nothing found"),

    // ---- AI agents -----------------------------------------------------
    ("en", "agent.connect", "Connect"),
    ("en", "agent.disconnect", "Disconnect"),
    ("en", "agent.connected", "Connected"),
    ("en", "agent.not_connected", "Not connected"),
    ("en", "agent.opencode.installed", "The OpenCode plugin is installed."),
    ("en", "agent.opencode.missing", "The OpenCode plugin is not installed."),
    ("en", "agent.opencode.install", "Install the plugin"),
    ("en", "agent.opencode.remove", "Remove the plugin"),
    ("en", "agent.opencode.hint", "The island shows OpenCode's permission requests and tells you when it is done."),
    ("en", "agent.claude.hint", "The island shows Claude Code's permission requests and tells you when it is done."),
    ("en", "agent.permission.allow", "Allow"),
    ("en", "agent.permission.always", "Always"),
    ("en", "agent.permission.deny", "Deny"),
    ("en", "agent.permission.title", "OpenCode wants to run"),
    ("en", "agent.done", "OpenCode is done"),
    ("en", "agent.waiting", "{0} more waiting"),

    // ---- weather / media ------------------------------------------------
    ("en", "weather.now", "Now"),
    ("en", "weather.humidity", "Humidity"),
    ("en", "weather.pressure", "Pressure"),
    ("en", "weather.wind", "Wind"),
    ("en", "weather.uv", "UV"),
    ("en", "weather.no_city", "Type a city in Settings"),
    ("en", "media.nothing", "Nothing is playing"),
    ("en", "media.no_lyrics", "No lyrics found"),

    // ---- timers ---------------------------------------------------------
    ("en", "timer.timer", "Timer"),
    ("en", "timer.pomodoro", "Pomodoro"),
    ("en", "timer.stopwatch", "Stopwatch"),
    ("en", "timer.start", "Start"),
    ("en", "timer.pause", "Pause"),
    ("en", "timer.reset", "Reset"),
    ("en", "timer.finish", "Time's up"),

    // ---- notes / clipboard ----------------------------------------------
    ("en", "notes.empty", "No notes yet"),
    ("en", "notes.placeholder", "Write a note…"),
    ("en", "clipboard.empty", "The clipboard is empty"),
    ("en", "clipboard.history", "Last copied items"),

    // ---- system -----------------------------------------------------------
    ("en", "system.cpu", "CPU"),
    ("en", "system.ram", "RAM"),
    ("en", "system.gpu", "GPU"),
    ("en", "system.battery", "Battery"),

    // ---- tray / menu ------------------------------------------------------
    ("en", "menu.hide", "Hide the island"),
    ("en", "menu.show", "Show the island"),
    ("en", "menu.settings", "Settings"),
    ("en", "menu.exit", "Exit"),
    ("en", "notify.denied", "Windows notifications are off: allow them in Settings, Privacy, Notifications"),

    // ---- Russian -----------------------------------------------------------
    ("ru", "app.name", "Atoll"),
    ("ru", "common.ok", "ОК"),
    ("ru", "common.cancel", "Отмена"),
    ("ru", "common.save", "Сохранить"),
    ("ru", "common.close", "Закрыть"),
    ("ru", "common.copy", "Копировать"),
    ("ru", "common.saved", "Сохранено"),
    ("ru", "common.done", "Готово"),
    ("ru", "common.error", "Что-то пошло не так"),
    ("ru", "common.on", "Вкл"),
    ("ru", "common.off", "Выкл"),
    ("ru", "common.enabled", "Включено"),
    ("ru", "common.disabled", "Выключено"),
    ("ru", "common.search", "Поиск"),
    ("ru", "common.back", "Назад"),
    ("ru", "page.home", "Главная"),
    ("ru", "page.music", "Музыка"),
    ("ru", "page.weather", "Погода"),
    ("ru", "page.timers", "Таймер"),
    ("ru", "page.clipboard", "Буфер"),
    ("ru", "page.notes", "Заметки"),
    ("ru", "page.calendar", "Календарь"),
    ("ru", "page.system", "Система"),
    ("ru", "page.settings", "Настройки"),
    ("ru", "page.agents", "Агенты"),
    ("ru", "feature.media", "Музыка"),
    ("ru", "feature.lyrics", "Текст песни"),
    ("ru", "feature.weather", "Погода"),
    ("ru", "feature.timers", "Таймер"),
    ("ru", "feature.notes", "Заметки"),
    ("ru", "feature.clipboard", "История буфера"),
    ("ru", "feature.calendar", "Календарь"),
    ("ru", "feature.system", "Система"),
    ("ru", "feature.characters", "Персонаж"),
    ("ru", "feature.glass", "Стекло"),
    ("ru", "feature.hotkeys", "Горячие клавиши"),
    ("ru", "feature.tray", "Значок в трее"),
    ("ru", "feature.notifications", "Уведомления"),
    ("ru", "feature.command-bar", "Командная строка"),
    ("ru", "feature.text-tools", "Работа с текстом"),
    ("ru", "feature.claude-code", "Claude Code"),
    ("ru", "feature.opencode", "OpenCode"),
    ("ru", "feature.ai-bridge", "Мост к ИИ"),
    ("ru", "feature.blocked_by", "Нужно включить «{0}»"),
    ("ru", "feature.off_at_build", "Нет в этой сборке"),
    ("ru", "features.title", "Модули"),
    ("ru", "features.hint", "Выключенный модуль останавливается полностью: без потоков, без сети, без значка."),
    ("ru", "features.reload_hint", "Изменения применяются сразу."),
    ("ru", "settings.look", "Вид"),
    ("ru", "settings.behaviour", "Поведение"),
    ("ru", "settings.modules", "Модули"),
    ("ru", "settings.agents", "ИИ-агенты"),
    ("ru", "settings.dark", "Тёмная тема"),
    ("ru", "settings.glass", "Стекло"),
    ("ru", "settings.glass_tint", "Плотность стекла"),
    ("ru", "settings.aura", "Свечение"),
    ("ru", "settings.character", "Персонаж"),
    ("ru", "settings.reactive", "Живой персонаж"),
    ("ru", "settings.hand_drawn", "Нарисованный от руки"),
    ("ru", "settings.docked", "Приклеить к верхнему краю"),
    ("ru", "settings.expand_on_hover", "Открывать при наведении"),
    ("ru", "settings.hide_fullscreen", "Прятать в полноэкранных играх"),
    ("ru", "settings.fps", "Кадров в секунду"),
    ("ru", "settings.language", "Язык"),
    ("ru", "settings.city", "Город"),
    ("ru", "settings.floating", "Свободное перемещение"),
    ("ru", "settings.reset", "Сбросить настройки"),
    ("ru", "settings.theme", "Тема"),
    ("ru", "settings.theme.dark", "Тёмная"),
    ("ru", "settings.theme.light", "Светлая"),
    ("ru", "character.eyes", "Глаза"),
    ("ru", "character.claude", "Claude"),
    ("ru", "character.opencode", "OpenCode"),

    // ---- the command bar ------------------------------------------------
    ("ru", "command.title", "Что сделать?"),
    ("ru", "command.open_page", "Открыть страницу"),
    ("ru", "command.theme", "Сменить тему"),
    ("ru", "command.theme_hint", "Тёмная или светлая"),
    ("ru", "command.glass", "Матовое стекло"),
    ("ru", "command.glass_hint", "Размыть то, что за островом"),
    ("ru", "command.character", "Другой персонаж"),
    ("ru", "command.character_hint", "Глаза, Claude или OpenCode"),
    ("ru", "command.screenshot", "Сделать снимок"),
    ("ru", "command.screenshot_hint", "Сохранить экран в картинки"),
    ("ru", "command.clear_clipboard", "Забыть буфер обмена"),
    ("ru", "command.clear_clipboard_hint", "Выбросить историю"),
    ("ru", "command.nothing", "Ничего не найдено"),
    ("ru", "agent.connect", "Подключить"),
    ("ru", "agent.disconnect", "Отключить"),
    ("ru", "agent.connected", "Подключено"),
    ("ru", "agent.not_connected", "Не подключено"),
    ("ru", "agent.opencode.installed", "Плагин OpenCode установлен."),
    ("ru", "agent.opencode.missing", "Плагин OpenCode не установлен."),
    ("ru", "agent.opencode.install", "Установить плагин"),
    ("ru", "agent.opencode.remove", "Убрать плагин"),
    ("ru", "agent.opencode.hint", "Остров показывает запросы прав от OpenCode и сообщает, когда он закончил."),
    ("ru", "agent.claude.hint", "Остров показывает запросы прав от Claude Code и сообщает, когда он закончил."),
    ("ru", "agent.permission.allow", "Разрешить"),
    ("ru", "agent.permission.always", "Всегда"),
    ("ru", "agent.permission.deny", "Запретить"),
    ("ru", "agent.permission.title", "OpenCode хочет выполнить"),
    ("ru", "agent.done", "OpenCode закончил"),
    ("ru", "agent.waiting", "Ещё {0} в ожидании"),
    ("ru", "weather.now", "Сейчас"),
    ("ru", "weather.humidity", "Влажность"),
    ("ru", "weather.pressure", "Давление"),
    ("ru", "weather.wind", "Ветер"),
    ("ru", "weather.uv", "УФ"),
    ("ru", "weather.no_city", "Впишите город в настройках"),
    ("ru", "media.nothing", "Ничего не играет"),
    ("ru", "media.no_lyrics", "Текст не найден"),
    ("ru", "timer.timer", "Таймер"),
    ("ru", "timer.pomodoro", "Помодоро"),
    ("ru", "timer.stopwatch", "Секундомер"),
    ("ru", "timer.start", "Старт"),
    ("ru", "timer.pause", "Пауза"),
    ("ru", "timer.reset", "Сброс"),
    ("ru", "timer.finish", "Время вышло"),
    ("ru", "notes.empty", "Заметок пока нет"),
    ("ru", "notes.placeholder", "Напишите заметку…"),
    ("ru", "clipboard.empty", "Буфер пуст"),
    ("ru", "clipboard.history", "Последние скопированные"),
    ("ru", "system.cpu", "Процессор"),
    ("ru", "system.ram", "Память"),
    ("ru", "system.gpu", "Видеокарта"),
    ("ru", "system.battery", "Батарея"),
    ("ru", "menu.hide", "Спрятать остров"),
    ("ru", "menu.show", "Показать остров"),
    ("ru", "menu.settings", "Настройки"),
    ("ru", "menu.exit", "Выход"),
    ("ru", "notify.denied", "Уведомления Windows недоступны: разрешите их в Параметры, Конфиденциальность, Уведомления"),
];

/// The language of the interface.
#[derive(Debug, Clone)]
pub struct Loc {
    lang: String,
    table: HashMap<&'static str, String>,
    extra: HashMap<String, String>,
}

impl Loc {
    /// Build a catalog for a language. Unknown languages fall back to English.
    pub fn new(lang: &str) -> Loc {
        let lang = normalize(lang);
        let mut table = HashMap::new();
        for (l, key, text) in CATALOG {
            if *l == lang {
                table.insert(*key, (*text).to_string());
            }
        }
        let mut loc = Loc {
            lang,
            table,
            extra: HashMap::new(),
        };
        loc.load_user_catalog();
        loc
    }

    /// The language in use.
    pub fn lang(&self) -> &str {
        &self.lang
    }

    /// The interface language the user picked, or the one Windows reports.
    pub fn pick(picked: &str) -> String {
        if !picked.is_empty() {
            return picked.to_string();
        }
        windows_language()
    }

    /// A translated string. `{0}`, `{1}` … are replaced by the arguments.
    pub fn t(&self, key: &str) -> String {
        let raw = self
            .extra
            .get(key)
            .cloned()
            .or_else(|| self.table.get(key).cloned())
            .unwrap_or_else(|| key.to_string());
        raw
    }

    /// A translated string with arguments.
    pub fn tf(&self, key: &str, args: &[&str]) -> String {
        let mut out = self.t(key);
        for (i, arg) in args.iter().enumerate() {
            out = out.replace(&format!("{{{i}}}"), arg);
        }
        out
    }

    /// Load `lang/<lang>.json` from the config folder, if it exists.
    fn load_user_catalog(&mut self) {
        let path = crate::paths::config_dir()
            .join("lang")
            .join(format!("{}.json", self.lang));
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&text) else {
            return;
        };
        for (k, v) in map {
            self.extra.insert(k, v);
        }
    }
}

/// `ru-RU` becomes `ru`, an empty string becomes `en`.
fn normalize(lang: &str) -> String {
    let lower = lang.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return "en".to_string();
    }
    let code = lower.split(['-', '_']).next().unwrap_or("en");
    if LANGUAGES.iter().any(|(l, _)| *l == code) {
        code.to_string()
    } else {
        "en".to_string()
    }
}

/// The language Windows reports, read from the registry-free environment.
fn windows_language() -> String {
    // Windows exposes the user language through the registry; the app reads it
    // in the platform crate and passes it here. The environment fallback keeps
    // the core usable on its own.
    std::env::var("ATOLL_LANG").unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_falls_back_to_the_key() {
        let loc = Loc::new("en");
        assert_eq!(loc.t("page.home"), "Home");
        assert_eq!(loc.t("no.such.key"), "no.such.key");
    }

    #[test]
    fn russian_is_translated() {
        let loc = Loc::new("ru");
        assert_eq!(loc.t("page.home"), "Главная");
    }

    #[test]
    fn arguments_are_replaced() {
        let loc = Loc::new("en");
        assert_eq!(loc.tf("agent.waiting", &["3"]), "3 more waiting");
    }

    #[test]
    fn unknown_languages_fall_back_to_english() {
        let loc = Loc::new("xx");
        assert_eq!(loc.lang(), "en");
    }
}
