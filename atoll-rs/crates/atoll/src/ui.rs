//! Drawing the island.
//!
//! Two shapes: the small pill that sits at the top of the screen and the open
//! panel with all the pages. Everything is drawn by the app itself, there is
//! no toolkit in between.

use atoll_core::features::FeatureId;
use atoll_core::models::Page;

use crate::app::{Action, App, HitArea};
use crate::draw::{Canvas, FontWeight, Rgba, Rect};

/// The height of the closed pill.
pub const COMPACT_HEIGHT: f32 = 58.0;
/// The width of the open panel.
pub const PANEL_WIDTH: f32 = 430.0;
/// The height of the open panel.
pub const PANEL_HEIGHT: f32 = 540.0;
/// The margin around the panel.
pub const MARGIN: f32 = 12.0;

/// The colours of the island.
pub struct Theme {
    pub background: Rgba,
    pub surface: Rgba,
    pub text: Rgba,
    pub dim: Rgba,
    pub accent: Rgba,
    pub glow: Rgba,
}

impl Theme {
    /// The theme for the current settings.
    pub fn of(app: &App) -> Theme {
        // The user can pick the colour of the island.
        let island = Rgba::from_hex(&app.settings.island_color);
        if app.settings.dark_theme {
            Theme {
                background: island.with_alpha(240),
                surface: Rgba::rgba(38, 38, 46, 220),
                text: Rgba::rgb(245, 245, 248),
                dim: Rgba::rgb(150, 150, 162),
                accent: Rgba::rgb(120, 170, 255),
                glow: Rgba::rgba(120, 170, 255, 70),
            }
        } else {
            Theme {
                background: Rgba::rgba(250, 250, 252, 244),
                surface: Rgba::rgba(232, 232, 238, 230),
                text: Rgba::rgb(24, 24, 28),
                dim: Rgba::rgb(110, 110, 122),
                accent: Rgba::rgb(40, 110, 220),
                glow: Rgba::rgba(40, 110, 220, 60),
            }
        }
    }
}

/// Draw the whole island.
pub fn draw(app: &mut App, canvas: &mut Canvas, width: u32, height: u32) {
    app.state.hits.clear();
    let theme = Theme::of(app);
    if app.state.expanded {
        draw_panel(app, canvas, &theme, width, height);
    } else {
        draw_pill(app, canvas, &theme, width, height);
    }
}

/// The closed island: a pill with the time, the weather and what is playing.
fn draw_pill(app: &mut App, canvas: &mut Canvas, theme: &Theme, width: u32, _height: u32) {
    let time = app.time();
    let clock = time.clock();

    let weather_text = if app.state.weather.is_empty() {
        String::new()
    } else {
        format!("{}°", app.state.weather.temperature.round() as i32)
    };
    let media_text = if app.features.is_enabled(FeatureId::Media) {
        app.state.media.title.clone()
    } else {
        String::new()
    };
    let lyric_text = if app.features.is_enabled(FeatureId::Lyrics) {
        app.state.lyrics.clone().unwrap_or_default()
    } else {
        String::new()
    };

    // How wide does the pill have to be?
    let mut pill_width: f32 = 150.0;
    pill_width += canvas.measure(&clock, 26.0, FontWeight::Bold);
    if !weather_text.is_empty() {
        pill_width += canvas.measure(&weather_text, 16.0, FontWeight::Regular) + 14.0;
    }
    if !media_text.is_empty() {
        pill_width += 60.0;
    }
    pill_width = pill_width.max(190.0).min((width as f32) - MARGIN * 2.0);

    let pill = Rect::new(
        (width as f32 - pill_width) / 2.0,
        MARGIN,
        pill_width,
        COMPACT_HEIGHT,
    );

    canvas.shadow(pill, 28.0, 12.0, Rgba::rgba(0, 0, 0, 90));

    // The glow along the lower edge.
    if app.settings.reactive {
        let glow = Rect::new(pill.x + 8.0, pill.bottom() - 10.0, pill.w - 16.0, 8.0);
        canvas.fill_round_rect(glow, 4.0, theme.glow);
    }

    canvas.fill_round_rect(pill, 28.0, theme.background);

    // The character on the left.
    let mut x = pill.x + 14.0;
    if app.features.is_enabled(FeatureId::Characters) {
        let character_size = 40.0;
        let character = Rect::new(pill.x + 10.0, pill.y + 9.0, character_size, character_size);
        draw_character(app, canvas, theme, character);
        x = character.right() + 12.0;
    }

    // The clock.
    let clock_width = canvas.text_at(&clock, x, pill.y + 16.0, 26.0, theme.text, FontWeight::Bold);
    x += clock_width;

    // The weather.
    if !weather_text.is_empty() {
        x += 12.0;
        canvas.text_at(&weather_text, x, pill.y + 21.0, 16.0, theme.dim, FontWeight::Regular);
    }

    // What is playing, or the words of the song.
    let mut right = pill.right() - 14.0;
    if !media_text.is_empty() {
        let text = if !lyric_text.is_empty() {
            lyric_text
        } else {
            media_text
        };
        let shown = clip(&text, 34);
        let width = canvas.measure(&shown, 14.0, FontWeight::Regular);
        canvas.text_at(&shown, right - width, pill.y + 21.0, 14.0, theme.dim, FontWeight::Regular);
        right -= width + 14.0;
        // Three little bars that move while the music plays.
        draw_equalizer(app, canvas, theme, right - 22.0, pill.y + 18.0);
    }

    // The whole pill is a button.
    app.state.hits.push(HitArea {
        rect: pill,
        action: Action::ToggleExpand,
        page: None,
    });
}

/// The open island: a panel with the pages.
fn draw_panel(app: &mut App, canvas: &mut Canvas, theme: &Theme, width: u32, height: u32) {
    let panel = Rect::new(
        (width as f32 - PANEL_WIDTH) / 2.0,
        MARGIN,
        PANEL_WIDTH.min(width as f32 - MARGIN * 2.0),
        PANEL_HEIGHT.min(height as f32 - MARGIN * 2.0),
    );

    canvas.shadow(panel, 30.0, 16.0, Rgba::rgba(0, 0, 0, 110));
    canvas.fill_round_rect(panel, 30.0, theme.background);

    // The header: two arrows to move between the pages, the dots of the pages
    // and the character.
    let header = Rect::new(panel.x, panel.y, panel.w, 52.0);
    let pages = app.visible_pages();
    let dot_y = header.center().1;

    let previous = Rect::new(header.x + 12.0, dot_y - 11.0, 22.0, 22.0);
    let next = Rect::new(header.x + 38.0, dot_y - 11.0, 22.0, 22.0);
    canvas.text_at("‹", previous.x + 7.0, dot_y - 9.0, 16.0, theme.dim, FontWeight::Regular);
    canvas.text_at("›", next.x + 7.0, dot_y - 9.0, 16.0, theme.dim, FontWeight::Regular);
    app.state.hits.push(HitArea {
        rect: previous,
        action: Action::PrevPage,
        page: None,
    });
    app.state.hits.push(HitArea {
        rect: next,
        action: Action::NextPage,
        page: None,
    });

    let mut dot_x = header.x + 72.0;
    for page in &pages {
        let active = *page == app.state.page;
        let color = if active {
            theme.text
        } else {
            theme.dim.with_alpha(120)
        };
        if active {
            canvas.fill_circle(dot_x, dot_y, 5.0, color);
        } else {
            canvas.fill_circle(dot_x, dot_y, 3.5, color);
        }
        app.state.hits.push(HitArea {
            rect: Rect::new(dot_x - 12.0, dot_y - 12.0, 24.0, 24.0),
            action: Action::SetPage(*page),
            page: None,
        });
        dot_x += 18.0;
    }

    // The character on the right of the header.
    if app.features.is_enabled(FeatureId::Characters) {
        let character = Rect::new(header.right() - 46.0, header.y + 6.0, 40.0, 40.0);
        draw_character(app, canvas, theme, character);
    }

    // A message the island wants to show, whatever page is open.
    if let Some((text, _)) = app.state.message.as_ref() {
        let width = canvas.measure(&clip(text, 40), 12.0, FontWeight::Regular);
        let bubble = Rect::new(header.right() - 60.0 - width, dot_y - 11.0, width + 16.0, 22.0);
        canvas.fill_round_rect(bubble, 11.0, theme.accent.with_alpha(60));
        canvas.text_at(
            &clip(text, 40),
            bubble.x + 8.0,
            bubble.y + 5.0,
            12.0,
            theme.accent,
            FontWeight::Regular,
        );
    }

    // The body, with the name of the page above it.
    let title = app.loc.t(app.state.page.title_key());
    let body = Rect::new(
        panel.x + 16.0,
        header.bottom() + 12.0,
        panel.w - 32.0,
        panel.bottom() - header.bottom() - 28.0,
    );
    canvas.text_at(
        &title,
        body.x,
        header.bottom() - 16.0,
        17.0,
        theme.text,
        FontWeight::Bold,
    );
    let body = Rect::new(body.x, body.y + 22.0, body.w, body.h - 22.0);

    // The command bar takes the body over while it is open.
    if app.state.command_bar.is_some() {
        draw_command_bar(app, canvas, theme, body);
        return;
    }

    match app.state.page {
        Page::Home => draw_home(app, canvas, theme, body),
        Page::Music => draw_music(app, canvas, theme, body),
        Page::Weather => draw_weather(app, canvas, theme, body),
        Page::Timers => draw_timers(app, canvas, theme, body),
        Page::Clipboard => draw_clipboard(app, canvas, theme, body),
        Page::Notes => draw_notes(app, canvas, theme, body),
        Page::Calendar => draw_calendar(app, canvas, theme, body),
        Page::System => draw_system(app, canvas, theme, body),
        Page::Settings => draw_settings(app, canvas, theme, body),
        Page::Agents => draw_agents(app, canvas, theme, body),
    }
}

/// The command bar: what the user typed and the commands that match it.
fn draw_command_bar(app: &mut App, canvas: &mut Canvas, theme: &Theme, body: Rect) {
    let commands = app.matching_commands();
    let query = app
        .state
        .command_bar
        .as_ref()
        .map(|bar| bar.query.clone())
        .unwrap_or_default();

    // The field.
    let field = Rect::new(body.x, body.y, body.w, 38.0);
    canvas.fill_round_rect(field, 12.0, theme.surface);
    let shown = if query.is_empty() {
        app.loc.t("command.title")
    } else {
        query.clone()
    };
    let color = if query.is_empty() { theme.dim } else { theme.text };
    canvas.text_at(&shown, field.x + 12.0, field.y + 10.0, 14.0, color, FontWeight::Regular);

    // A small mark where the next letter goes.
    if !query.is_empty() {
        let width = canvas.measure(&query, 14.0, FontWeight::Regular);
        let caret = Rect::new(field.x + 13.0 + width, field.y + 10.0, 1.5, 17.0);
        canvas.fill_rect(caret, theme.accent);
    }

    // The commands.
    let mut y = field.bottom() + 10.0;
    let row_height = 38.0;
    let selected = app
        .state
        .command_bar
        .as_ref()
        .map(|bar| bar.selected.min(commands.len().saturating_sub(1)))
        .unwrap_or(0);

    if commands.is_empty() {
        canvas.text_at(
            &app.loc.t("command.nothing"),
            body.x + 6.0,
            y + 8.0,
            13.0,
            theme.dim,
            FontWeight::Regular,
        );
        return;
    }

    for (index, command) in commands.iter().enumerate() {
        if y + row_height > body.bottom() {
            break;
        }
        let row = Rect::new(body.x, y, body.w, row_height);
        if index == selected {
            canvas.fill_round_rect(row, 10.0, theme.accent.with_alpha(40));
            canvas.fill_round_rect(
                Rect::new(row.x, row.y + 8.0, 3.0, row.h - 16.0),
                1.5,
                theme.accent,
            );
        }
        let name_color = if index == selected { theme.text } else { theme.text.with_alpha(200) };
        canvas.text_at(
            &clip(&command.title, 34),
            row.x + 14.0,
            row.y + 5.0,
            13.5,
            name_color,
            FontWeight::Bold,
        );
        canvas.text_at(
            &clip(&command.hint, 46),
            row.x + 14.0,
            row.y + 21.0,
            10.5,
            theme.dim,
            FontWeight::Regular,
        );
        app.state.hits.push(HitArea {
            rect: row,
            action: Action::RunCommandAt(index),
            page: None,
        });
        y += row_height;
    }
}

/// The home page: the quick actions.
fn draw_home(app: &mut App, canvas: &mut Canvas, theme: &Theme, body: Rect) {
    let mut y = body.y;
    if app.features.is_enabled(FeatureId::Weather) && !app.state.weather.is_empty() {
        let text = format!(
            "{}  {}°  {}",
            app.state.weather.city,
            app.state.weather.temperature.round() as i32,
            app.state.weather.wind.round() as i32
        );
        canvas.text_at(&text, body.x, y, 15.0, theme.dim, FontWeight::Regular);
        y += 26.0;
    }
    if app.features.is_enabled(FeatureId::Media) && !app.state.media.is_empty() {
        let title = clip(&app.state.media.title, 40);
        canvas.text_at(&title, body.x, y, 15.0, theme.text, FontWeight::Regular);
        y += 24.0;
    }
    if app.state.message.is_some() {
        if let Some((text, _)) = app.state.message.as_ref() {
            canvas.text_at(&clip(text, 46), body.x, y, 14.0, theme.accent, FontWeight::Regular);
        }
    }
}

/// The music page.
fn draw_music(app: &mut App, canvas: &mut Canvas, theme: &Theme, body: Rect) {
    let media = &app.state.media;
    if media.is_empty() {
        canvas.text_at(
            &app.loc.t("media.nothing"),
            body.x,
            body.y + 10.0,
            15.0,
            theme.dim,
            FontWeight::Regular,
        );
        return;
    }
    canvas.text_at(
        &clip(&media.title, 34),
        body.x,
        body.y,
        17.0,
        theme.text,
        FontWeight::Bold,
    );
    canvas.text_at(
        &clip(&media.artist, 40),
        body.x,
        body.y + 24.0,
        14.0,
        theme.dim,
        FontWeight::Regular,
    );
    if !media.source.is_empty() {
        canvas.text_at(
            &clip(&media.source, 40),
            body.x,
            body.y + 44.0,
        13.0,
            theme.dim.with_alpha(160),
            FontWeight::Regular,
        );
    }

    // The progress bar.
    let bar = Rect::new(body.x, body.y + 72.0, body.w, 6.0);
    canvas.fill_round_rect(bar, 3.0, theme.surface);
    let share = if media.duration > 0.0 {
        (media.position / media.duration).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if share > 0.0 {
        canvas.fill_round_rect(
            Rect::new(bar.x, bar.y, bar.w * share as f32, bar.h),
            3.0,
            theme.accent,
        );
    }
    let left = atoll_core::models::format_duration(media.position);
    let right = atoll_core::models::format_duration(media.duration);
    canvas.text_at(&left, bar.x, bar.bottom() + 6.0, 12.0, theme.dim, FontWeight::Regular);
    let width = canvas.measure(&right, 12.0, FontWeight::Regular);
    canvas.text_at(
        &right,
        bar.right() - width,
        bar.bottom() + 6.0,
        12.0,
        theme.dim,
        FontWeight::Regular,
    );

    // The words of the song.
    if app.features.is_enabled(FeatureId::Lyrics) {
        if let Some(lyrics) = app.state.lyrics.as_ref() {
            let line = lyrics.lines().next().unwrap_or("");
            canvas.text_at(
                &clip(line, 52),
                body.x,
                bar.bottom() + 30.0,
                14.0,
                theme.text.with_alpha(200),
                FontWeight::Regular,
            );
        }
    }

    // The buttons of the player.
    let size = 32.0;
    let gap = 16.0;
    let start = body.center().0 - (size * 3.0 + gap * 2.0) / 2.0;
    let button_y = body.bottom() - size - 6.0;
    let previous = Rect::new(start, button_y, size, size);
    let play = Rect::new(start + size + gap, button_y, size, size);
    let next = Rect::new(start + (size + gap) * 2.0, button_y, size, size);

    canvas.fill_circle(play.center().0, play.center().1, 18.0, theme.accent.with_alpha(55));
    draw_play_icon(canvas, theme, play, media.playing);
    draw_step_icon(canvas, theme, previous, false);
    draw_step_icon(canvas, theme, next, true);

    app.state.hits.push(HitArea {
        rect: previous,
        action: Action::MediaPrevious,
        page: Some(Page::Music),
    });
    app.state.hits.push(HitArea {
        rect: play,
        action: Action::MediaPlayPause,
        page: Some(Page::Music),
    });
    app.state.hits.push(HitArea {
        rect: next,
        action: Action::MediaNext,
        page: Some(Page::Music),
    });
}

/// The triangle of the play button, or the two bars of the pause button.
fn draw_play_icon(canvas: &mut Canvas, theme: &Theme, rect: Rect, playing: bool) {
    if playing {
        canvas.fill_round_rect(Rect::new(rect.x + 10.0, rect.y + 8.0, 4.0, 16.0), 2.0, theme.text);
        canvas.fill_round_rect(Rect::new(rect.x + 18.0, rect.y + 8.0, 4.0, 16.0), 2.0, theme.text);
    } else {
        canvas.fill_polygon(
            &[
                (rect.x + 10.0, rect.y + 7.0),
                (rect.x + 24.0, rect.y + 16.0),
                (rect.x + 10.0, rect.y + 25.0),
            ],
            theme.text,
        );
    }
}

/// The button that skips a song: a triangle and a bar.
fn draw_step_icon(canvas: &mut Canvas, theme: &Theme, rect: Rect, forward: bool) {
    let color = theme.dim;
    if forward {
        canvas.fill_polygon(
            &[
                (rect.x + 8.0, rect.y + 8.0),
                (rect.x + 20.0, rect.y + 16.0),
                (rect.x + 8.0, rect.y + 24.0),
            ],
            color,
        );
        canvas.fill_round_rect(Rect::new(rect.x + 22.0, rect.y + 8.0, 3.0, 16.0), 1.5, color);
    } else {
        canvas.fill_polygon(
            &[
                (rect.x + 24.0, rect.y + 8.0),
                (rect.x + 12.0, rect.y + 16.0),
                (rect.x + 24.0, rect.y + 24.0),
            ],
            color,
        );
        canvas.fill_round_rect(Rect::new(rect.x + 7.0, rect.y + 8.0, 3.0, 16.0), 1.5, color);
    }
}

/// The weather page.
fn draw_weather(app: &mut App, canvas: &mut Canvas, theme: &Theme, body: Rect) {
    let weather = &app.state.weather;
    if weather.is_empty() {
        canvas.text_at(
            &app.loc.t("weather.no_city"),
            body.x,
            body.y + 10.0,
            15.0,
            theme.dim,
            FontWeight::Regular,
        );
        return;
    }
    let big = format!("{}°", weather.temperature.round() as i32);
    canvas.text_at(&big, body.x, body.y, 44.0, theme.text, FontWeight::Bold);
    canvas.text_at(
        &weather.city,
        body.x,
        body.y + 50.0,
        15.0,
        theme.dim,
        FontWeight::Regular,
    );

    let mut y = body.y + 84.0;
    let rows = [
        (app.loc.t("weather.humidity"), format!("{}%", weather.humidity)),
        (app.loc.t("weather.pressure"), format!("{} hPa", weather.pressure)),
        (app.loc.t("weather.wind"), format!("{} km/h", weather.wind.round() as i32)),
        (app.loc.t("weather.uv"), format!("{:.1}", weather.uv)),
    ];
    for (label, value) in rows {
        canvas.text_at(&label, body.x, y, 14.0, theme.dim, FontWeight::Regular);
        let width = canvas.measure(&value, 14.0, FontWeight::Regular);
        canvas.text_at(
            &value,
            body.right() - width,
            y,
            14.0,
            theme.text,
            FontWeight::Regular,
        );
        y += 24.0;
    }

    // The hours of the day.
    let mut x = body.x;
    let top = body.bottom() - 70.0;
    for hour in weather.hourly.iter().take(10) {
        let label = hour.time.get(11..13).unwrap_or("--").to_string();
        canvas.text_at(&label, x, top, 12.0, theme.dim, FontWeight::Regular);
        let temp = format!("{}°", hour.temperature.round() as i32);
        canvas.text_at(&temp, x, top + 20.0, 13.0, theme.text, FontWeight::Regular);
        x += 40.0;
    }
}

/// The timer page.
fn draw_timers(app: &mut App, canvas: &mut Canvas, theme: &Theme, body: Rect) {
    let Some(timer) = crate::app::timer(&app.modules) else {
        return;
    };
    let timer = timer.clone();

    // The three kinds.
    let kinds = [
        (app.loc.t("timer.timer"), 0u8),
        (app.loc.t("timer.pomodoro"), 1),
        (app.loc.t("timer.stopwatch"), 2),
    ];
    let mut x = body.x;
    for (label, kind) in kinds {
        let active = match (kind, timer.kind) {
            (0, atoll_core::models::TimerKind::Timer) => true,
            (1, atoll_core::models::TimerKind::Pomodoro) => true,
            (2, atoll_core::models::TimerKind::Stopwatch) => true,
            _ => false,
        };
        let width = canvas.measure(&label, 13.0, FontWeight::Regular) + 20.0;
        let rect = Rect::new(x, body.y, width, 28.0);
        canvas.fill_round_rect(
            rect,
            14.0,
            if active {
                theme.accent.with_alpha(60)
            } else {
                theme.surface
            },
        );
        canvas.text_at(
            &label,
            rect.x + 10.0,
            rect.y + 7.0,
            13.0,
            if active { theme.text } else { theme.dim },
            FontWeight::Regular,
        );
        app.state.hits.push(HitArea {
            rect,
            action: Action::TimerKind(kind),
            page: Some(Page::Timers),
        });
        x += width + 8.0;
    }

    // The big time.
    let text = atoll_core::models::format_duration(timer.remaining);
    let width = canvas.measure(&text, 52.0, FontWeight::Bold);
    canvas.text_at(
        &text,
        body.center().0 - width / 2.0,
        body.y + 60.0,
        52.0,
        theme.text,
        FontWeight::Bold,
    );

    // The ring that shows how much is left.
    let ring = Rect::new(
        body.center().0 - 90.0,
        body.y + 40.0,
        180.0,
        180.0,
    );
    let share = timer.progress();
    for step in 0..24 {
        let angle = std::f32::consts::PI * 2.0 * (step as f32 / 24.0);
        let x = ring.center().0 + angle.cos() * 90.0;
        let y = ring.center().1 + angle.sin() * 90.0;
        let color = if share >= (step as f32 / 24.0) as f64 {
            theme.accent
        } else {
            theme.surface
        };
        canvas.fill_circle(x, y, 3.0, color);
    }

    // The buttons.
    let button_y = body.bottom() - 46.0;
    let start = Rect::new(body.center().0 - 110.0, button_y, 100.0, 36.0);
    let reset = Rect::new(body.center().0 + 10.0, button_y, 100.0, 36.0);
    draw_button(canvas, theme, start, &app.loc.t(if timer.running { "timer.pause" } else { "timer.start" }), true);
    draw_button(canvas, theme, reset, &app.loc.t("timer.reset"), false);
    app.state.hits.push(HitArea {
        rect: start,
        action: Action::TimerToggle,
        page: Some(Page::Timers),
    });
    app.state.hits.push(HitArea {
        rect: reset,
        action: Action::TimerReset,
        page: Some(Page::Timers),
    });

    // The lengths the user can pick.
    if timer.kind == atoll_core::models::TimerKind::Timer {
        let mut x = body.x;
        let y = body.bottom() - 92.0;
        for minutes in [5u32, 10, 15, 30, 60] {
            let label = format!("{minutes} min");
            let width = canvas.measure(&label, 12.0, FontWeight::Regular) + 16.0;
            let rect = Rect::new(x, y, width, 24.0);
            canvas.fill_round_rect(rect, 12.0, theme.surface);
            canvas.text_at(
                &label,
                rect.x + 8.0,
                rect.y + 6.0,
                12.0,
                theme.dim,
                FontWeight::Regular,
            );
            app.state.hits.push(HitArea {
                rect,
                action: Action::SetMinutes(minutes),
                page: Some(Page::Timers),
            });
            x += width + 6.0;
        }
    }
}

/// The clipboard page.
fn draw_clipboard(app: &mut App, canvas: &mut Canvas, theme: &Theme, body: Rect) {
    let items = crate::app::clipboard_items(&app.modules).to_vec();

    // A button that forgets everything.
    if !items.is_empty() {
        let button = Rect::new(body.right() - 74.0, body.y - 22.0, 74.0, 22.0);
        draw_button(canvas, theme, button, "Clear", false);
        app.state.hits.push(HitArea {
            rect: button,
            action: Action::ClearClipboard,
            page: Some(Page::Clipboard),
        });
    }

    if items.is_empty() {
        canvas.text_at(
            &app.loc.t("clipboard.empty"),
            body.x,
            body.y + 10.0,
            15.0,
            theme.dim,
            FontWeight::Regular,
        );
        return;
    }
    let mut y = body.y;
    for (index, item) in items.iter().enumerate() {
        if y > body.bottom() - 30.0 {
            break;
        }
        let rect = Rect::new(body.x, y, body.w, 30.0);
        canvas.text_at(
            &clip(&item.text.replace('\n', " "), 52),
            rect.x,
            rect.y + 6.0,
            14.0,
            theme.text,
            FontWeight::Regular,
        );
        app.state.hits.push(HitArea {
            rect,
            action: Action::CopyClipboard(index),
            page: Some(Page::Clipboard),
        });
        y += 34.0;
    }
}

/// The notes page.
fn draw_notes(app: &mut App, canvas: &mut Canvas, theme: &Theme, body: Rect) {
    // The field the user writes in.
    let field = Rect::new(body.x, body.bottom() - 38.0, body.w, 32.0);
    let items = crate::app::notes(&app.modules).to_vec();

    if app.state.input.is_none() {
        let button = Rect::new(field.x, field.y, 110.0, field.h);
        draw_button(canvas, theme, button, "+ Note", true);
        app.state.hits.push(HitArea {
            rect: button,
            action: Action::AddNote,
            page: Some(Page::Notes),
        });
    } else {
        canvas.fill_round_rect(field, 16.0, theme.surface);
        let text = app
            .state
            .input
            .as_ref()
            .map(|input| input.text.clone())
            .unwrap_or_default();
        canvas.text_at(
            &clip(&text, 44),
            field.x + 12.0,
            field.y + 9.0,
            13.0,
            theme.text,
            FontWeight::Regular,
        );
        // A blinking caret.
        let width = canvas.measure(&clip(&text, 44), 13.0, FontWeight::Regular);
        canvas.fill_circle(
            field.x + 16.0 + width,
            field.y + 16.0,
            1.5,
            theme.accent,
        );
        let save = Rect::new(field.right() - 70.0, field.y + 3.0, 64.0, 26.0);
        draw_button(canvas, theme, save, &app.loc.t("common.save"), true);
        app.state.hits.push(HitArea {
            rect: save,
            action: Action::SaveNote,
            page: Some(Page::Notes),
        });
    }

    if items.is_empty() {
        canvas.text_at(
            &app.loc.t("notes.empty"),
            body.x,
            body.y + 10.0,
            15.0,
            theme.dim,
            FontWeight::Regular,
        );
        return;
    }
    let mut y = body.y;
    for (index, item) in items.iter().enumerate() {
        if y > field.y - 20.0 {
            break;
        }
        canvas.text_at(
            &clip(&item.text.replace('\n', " "), 46),
            body.x,
            y,
            14.0,
            theme.text,
            FontWeight::Regular,
        );
        let remove = Rect::new(body.right() - 24.0, y - 4.0, 24.0, 24.0);
        canvas.text_at(
            "×",
            remove.x + 6.0,
            remove.y + 2.0,
            15.0,
            theme.dim.with_alpha(160),
            FontWeight::Regular,
        );
        app.state.hits.push(HitArea {
            rect: remove,
            action: Action::DeleteNote(index),
            page: Some(Page::Notes),
        });
        y += 28.0;
    }
}

/// The calendar page.
fn draw_calendar(app: &mut App, canvas: &mut Canvas, theme: &Theme, body: Rect) {
    let field = Rect::new(body.x, body.bottom() - 38.0, body.w, 32.0);
    let upcoming = app
        .modules
        .calendar
        .as_ref()
        .map(|c| c.upcoming())
        .unwrap_or_default();

    // The field the user writes the reminder in.
    if app
        .state
        .input
        .as_ref()
        .map(|input| input.kind == crate::app::InputKind::Reminder)
        .unwrap_or(false)
    {
        canvas.fill_round_rect(field, 16.0, theme.surface);
        let text = app
            .state
            .input
            .as_ref()
            .map(|input| input.text.clone())
            .unwrap_or_default();
        canvas.text_at(
            &clip(&text, 44),
            field.x + 12.0,
            field.y + 9.0,
            13.0,
            theme.text,
            FontWeight::Regular,
        );
        let save = Rect::new(field.right() - 70.0, field.y + 3.0, 64.0, 26.0);
        draw_button(canvas, theme, save, &app.loc.t("common.save"), true);
        app.state.hits.push(HitArea {
            rect: save,
            action: Action::SaveNote,
            page: Some(Page::Calendar),
        });
    } else {
        let button = Rect::new(field.x, field.y, 140.0, field.h);
        draw_button(canvas, theme, button, "+ Reminder", true);
        app.state.hits.push(HitArea {
            rect: button,
            action: Action::AddReminder,
            page: Some(Page::Calendar),
        });
    }

    if upcoming.is_empty() {
        canvas.text_at(
            &app.loc.t("notes.empty"),
            body.x,
            body.y + 10.0,
            15.0,
            theme.dim,
            FontWeight::Regular,
        );
        return;
    }
    let mut y = body.y;
    for (index, (title, minutes)) in upcoming.iter().enumerate() {
        if y > field.y - 20.0 {
            break;
        }
        let when = if *minutes < 60 {
            format!("in {minutes} min")
        } else {
            format!("in {} h", minutes / 60)
        };
        canvas.text_at(
            &clip(&title, 36),
            body.x,
            y,
            14.0,
            theme.text,
            FontWeight::Regular,
        );
        let width = canvas.measure(&when, 13.0, FontWeight::Regular);
        canvas.text_at(
            &when,
            body.right() - width - 30.0,
            y + 1.0,
            13.0,
            theme.dim,
            FontWeight::Regular,
        );
        let remove = Rect::new(body.right() - 24.0, y - 4.0, 24.0, 24.0);
        canvas.text_at(
            "×",
            remove.x + 6.0,
            remove.y + 2.0,
            15.0,
            theme.dim.with_alpha(160),
            FontWeight::Regular,
        );
        app.state.hits.push(HitArea {
            rect: remove,
            action: Action::DeleteReminder(index),
            page: Some(Page::Calendar),
        });
        y += 28.0;
    }
}

/// The system page.
fn draw_system(app: &mut App, canvas: &mut Canvas, theme: &Theme, body: Rect) {
    let stats = app.state.stats.clone();
    let mut y = body.y;

    // The processor.
    canvas.text_at(
        &app.loc.t("system.cpu"),
        body.x,
        y,
        14.0,
        theme.dim,
        FontWeight::Regular,
    );
    let value = format!("{:.0}%", stats.cpu);
    let width = canvas.measure(&value, 14.0, FontWeight::Regular);
    canvas.text_at(
        &value,
        body.right() - width,
        y,
        14.0,
        theme.text,
        FontWeight::Regular,
    );
    y += 20.0;
    canvas.fill_round_rect(Rect::new(body.x, y, body.w, 8.0), 4.0, theme.surface);
    canvas.fill_round_rect(
        Rect::new(body.x, y, body.w * (stats.cpu / 100.0).clamp(0.0, 1.0), 8.0),
        4.0,
        theme.accent,
    );
    y += 28.0;

    // The memory.
    canvas.text_at(
        &app.loc.t("system.ram"),
        body.x,
        y,
        14.0,
        theme.dim,
        FontWeight::Regular,
    );
    let used = if stats.ram_total > 0 {
        stats.ram_used as f64 / stats.ram_total as f64
    } else {
        0.0
    };
    let value = format!("{:.0}%", used * 100.0);
    let width = canvas.measure(&value, 14.0, FontWeight::Regular);
    canvas.text_at(
        &value,
        body.right() - width,
        y,
        14.0,
        theme.text,
        FontWeight::Regular,
    );
    y += 20.0;
    canvas.fill_round_rect(Rect::new(body.x, y, body.w, 8.0), 4.0, theme.surface);
    canvas.fill_round_rect(
        Rect::new(body.x, y, body.w * used as f32, 8.0),
        4.0,
        theme.accent,
    );
    y += 28.0;

    // The battery.
    if let Some(battery) = stats.battery {
        canvas.text_at(
            &app.loc.t("system.battery"),
            body.x,
            y,
            14.0,
            theme.dim,
            FontWeight::Regular,
        );
        let value = format!("{battery:.0}%");
        let width = canvas.measure(&value, 14.0, FontWeight::Regular);
        canvas.text_at(
            &value,
            body.right() - width,
            y,
            14.0,
            theme.text,
            FontWeight::Regular,
        );
        y += 20.0;
        canvas.fill_round_rect(Rect::new(body.x, y, body.w, 8.0), 4.0, theme.surface);
        canvas.fill_round_rect(
            Rect::new(body.x, y, body.w * (battery / 100.0), 8.0),
            4.0,
            theme.accent,
        );
    }
}

/// The settings page. The look of the island at the top, the modules below.
fn draw_settings(app: &mut App, canvas: &mut Canvas, theme: &Theme, body: Rect) {
    let mut y = body.y;

    // ---- the look ----------------------------------------------------
    let look = app.loc.t("settings.look");
    canvas.text_at(
        &look,
        body.x,
        y,
        12.0,
        theme.dim.with_alpha(170),
        FontWeight::Regular,
    );
    y += 20.0;

    let column = body.w / 2.0 - 6.0;
    let on = app.loc.t("common.on");
    let off = app.loc.t("common.off");
    let flag = |value: bool| if value { on.clone() } else { off.clone() };

    let theme_name = app.loc.t(if app.settings.dark_theme {
        "settings.theme.dark"
    } else {
        "settings.theme.light"
    });
    let character = app.loc.t(&format!("character.{}", app.settings.character));
    let language = atoll_core::i18n::LANGUAGES
        .iter()
        .find(|(code, _)| *code == app.loc.lang())
        .map(|(_, name)| name.to_string())
        .unwrap_or_else(|| app.loc.lang().to_string());
    let fps = if app.settings.fps == 0 {
        "∞".to_string()
    } else {
        app.settings.fps.to_string()
    };

    let row = y;
    for column_index in 0..2 {
        let x = body.x + column_index as f32 * (body.w / 2.0);
        let mut line = row;
        if column_index == 0 {
            let name = app.loc.t("settings.theme");
            draw_setting_row(
                app, canvas, theme, x, line, column, &name, &theme_name, Action::ToggleTheme,
            );
            line += 28.0;
            let name = app.loc.t("settings.glass");
            let value = flag(app.settings.glass);
            draw_setting_row(
                app, canvas, theme, x, line, column, &name, &value, Action::ToggleGlass,
            );
            line += 28.0;
            let name = app.loc.t("settings.character");
            draw_setting_row(
                app, canvas, theme, x, line, column, &name, &character, Action::CycleCharacter,
            );
            line += 28.0;
            let name = app.loc.t("settings.reactive");
            let value = flag(app.settings.reactive);
            draw_setting_row(
                app, canvas, theme, x, line, column, &name, &value, Action::ToggleReactive,
            );
        } else {
            let name = app.loc.t("settings.language");
            draw_setting_row(
                app, canvas, theme, x, line, column, &name, &language, Action::CycleLanguage,
            );
            line += 28.0;
            let name = app.loc.t("settings.fps");
            draw_setting_row(
                app, canvas, theme, x, line, column, &name, &fps, Action::CycleFps,
            );
            line += 28.0;
            let name = app.loc.t("settings.hide_fullscreen");
            let value = flag(app.settings.hide_in_fullscreen);
            draw_setting_row(
                app,
                canvas,
                theme,
                x,
                line,
                column,
                &name,
                &value,
                Action::ToggleHideFullscreen,
            );
            line += 28.0;
            // The city is written, so it gets a field of its own.
            let writing = app
                .state
                .input
                .as_ref()
                .map(|input| input.kind == crate::app::InputKind::City)
                .unwrap_or(false);
            let name = app.loc.t("settings.city");
            if writing {
                let text = app
                    .state
                    .input
                    .as_ref()
                    .map(|input| input.text.clone())
                    .unwrap_or_default();
                let field = Rect::new(x, line, column, 26.0);
                canvas.fill_round_rect(field, 8.0, theme.surface);
                canvas.text_at(
                    &clip(&text, 20),
                    field.x + 8.0,
                    field.y + 6.0,
                    13.0,
                    theme.text,
                    FontWeight::Regular,
                );
                let width = canvas.measure(&clip(&text, 20), 13.0, FontWeight::Regular);
                canvas.fill_circle(field.x + 12.0 + width, field.y + 13.0, 1.5, theme.accent);
                let save = Rect::new(field.right() - 56.0, field.y + 2.0, 52.0, 22.0);
                draw_button(canvas, theme, save, &app.loc.t("common.save"), true);
                app.state.hits.push(HitArea {
                    rect: save,
                    action: Action::SaveCity,
                    page: Some(Page::Settings),
                });
            } else {
                let value = if app.settings.city.is_empty() {
                    "—".to_string()
                } else {
                    app.settings.city.clone()
                };
                draw_setting_row(
                    app, canvas, theme, x, line, column, &name, &value, Action::EditCity,
                );
            }
        }
    }
    y = row + 28.0 * 4.0 + 14.0;

    // ---- the modules --------------------------------------------------
    let modules = app.loc.t("settings.modules");
    canvas.text_at(
        &modules,
        body.x,
        y,
        12.0,
        theme.dim.with_alpha(170),
        FontWeight::Regular,
    );
    let hint = app.loc.t("features.reload_hint");
    let hint_width = canvas.measure(&hint, 11.0, FontWeight::Regular);
    canvas.text_at(
        &hint,
        body.right() - hint_width,
        y,
        11.0,
        theme.dim.with_alpha(140),
        FontWeight::Regular,
    );
    y += 20.0;

    let mut column = 0;
    for id in atoll_core::features::FeatureId::ALL {
        let enabled = app.features.is_enabled(id);
        let blocked = app.features.blocked_by(id);
        let available = compiled_in(id);
        let title = app.loc.t(&format!("feature.{}", id.as_str()));

        let cell = Rect::new(
            body.x + column as f32 * (body.w / 2.0),
            y,
            body.w / 2.0 - 8.0,
            26.0,
        );

        // The little switch.
        let knob = Rect::new(cell.x, cell.y + 4.0, 30.0, 16.0);
        canvas.fill_round_rect(
            knob,
            8.0,
            if enabled {
                theme.accent
            } else {
                theme.surface
            },
        );
        let knob_x = if enabled {
            knob.right() - 8.0
        } else {
            knob.x + 8.0
        };
        canvas.fill_circle(knob_x, knob.center().1, 6.0, theme.background);

        let text_color = if enabled {
            theme.text
        } else {
            theme.dim.with_alpha(140)
        };
        canvas.text_at(
            &clip(&title, 16),
            knob.right() + 8.0,
            cell.y + 2.0,
            12.0,
            text_color,
            FontWeight::Regular,
        );

        if !available {
            canvas.text_at(
                &app.loc.t("feature.off_at_build"),
                knob.right() + 8.0,
                cell.y + 14.0,
                9.0,
                theme.dim.with_alpha(120),
                FontWeight::Regular,
            );
        } else if let Some(blocked) = blocked {
            let text = app.loc.tf(
                "feature.blocked_by",
                &[&app.loc.t(&format!("feature.{}", blocked.as_str()))],
            );
            canvas.text_at(
                &clip(&text, 22),
                knob.right() + 8.0,
                cell.y + 14.0,
                9.0,
                theme.dim.with_alpha(150),
                FontWeight::Regular,
            );
        }

        app.state.hits.push(HitArea {
            rect: Rect::new(cell.x, cell.y, cell.w, 24.0),
            action: Action::ToggleFeature(id),
            page: Some(Page::Settings),
        });

        column += 1;
        if column == 2 {
            column = 0;
            y += 28.0;
        }
    }
}

/// One line of the settings: the name on the left, the value on the right.
fn draw_setting_row(
    app: &mut App,
    canvas: &mut Canvas,
    theme: &Theme,
    x: f32,
    y: f32,
    width: f32,
    name: &str,
    value: &str,
    action: Action,
) {
    canvas.text_at(name, x, y + 4.0, 13.0, theme.dim, FontWeight::Regular);
    let text_width = canvas.measure(value, 13.0, FontWeight::Regular);
    canvas.text_at(
        value,
        x + width - text_width,
        y + 4.0,
        13.0,
        theme.text,
        FontWeight::Regular,
    );
    app.state.hits.push(HitArea {
        rect: Rect::new(x, y, width, 26.0),
        action,
        page: Some(Page::Settings),
    });
}

/// The agents page: OpenCode and Claude Code.
fn draw_agents(app: &mut App, canvas: &mut Canvas, theme: &Theme, body: Rect) {
    let mut y = body.y;

    // Whether the island is listening for the agents.
    if let Some(agents) = app.agents() {
        let text = if agents.is_running() {
            format!("The bridge listens on port {}", crate::modules::agents::BRIDGE_PORT)
        } else {
            "The bridge could not start".to_string()
        };
        canvas.text_at(
            &clip(&text, 56),
            body.x,
            y,
            11.0,
            theme.dim.with_alpha(160),
            FontWeight::Regular,
        );
        y += 20.0;
    }

    // A request that waits for an answer.
    if let Some(request) = app.pending_request().cloned() {
        let card = Rect::new(body.x, y, body.w, 116.0);
        canvas.fill_round_rect(card, 16.0, theme.surface);
        canvas.text_at(
            &app.loc.t("agent.permission.title"),
            card.x + 14.0,
            card.y + 12.0,
            13.0,
            theme.accent,
            FontWeight::Bold,
        );
        canvas.text_at(
            &clip(&request.tool, 36),
            card.x + 14.0,
            card.y + 32.0,
            15.0,
            theme.text,
            FontWeight::Bold,
        );
        canvas.text_at(
            &clip(&request.details.replace('\n', " "), 52),
            card.x + 14.0,
            card.y + 54.0,
            12.0,
            theme.dim,
            FontWeight::Regular,
        );
        let button_y = card.y + 78.0;
        let allow = Rect::new(card.x + 14.0, button_y, 96.0, 30.0);
        let always = Rect::new(card.x + 118.0, button_y, 96.0, 30.0);
        let deny = Rect::new(card.x + 222.0, button_y, 96.0, 30.0);
        draw_button(canvas, theme, allow, &app.loc.t("agent.permission.allow"), true);
        draw_button(canvas, theme, always, &app.loc.t("agent.permission.always"), false);
        draw_button(canvas, theme, deny, &app.loc.t("agent.permission.deny"), false);
        app.state.hits.push(HitArea {
            rect: allow,
            action: Action::Allow,
            page: Some(Page::Agents),
        });
        app.state.hits.push(HitArea {
            rect: always,
            action: Action::Always,
            page: Some(Page::Agents),
        });
        app.state.hits.push(HitArea {
            rect: deny,
            action: Action::Deny,
            page: Some(Page::Agents),
        });
        y = card.bottom() + 14.0;
    }

    // OpenCode.
    if app.features.is_enabled(FeatureId::OpenCode) {
        let (installed, where_) = crate::modules::agents::opencode::status();
        y = draw_agent_card(
            app,
            canvas,
            theme,
            body,
            y,
            &app.loc.t("feature.opencode"),
            &app.loc.t("agent.opencode.hint"),
            installed,
            Action::ToggleOpenCode,
        );
        if installed {
            canvas.text_at(
                &clip(&where_, 56),
                body.x,
                y - 12.0,
                11.0,
                theme.dim.with_alpha(150),
                FontWeight::Regular,
            );
        }
    }

    // Claude Code.
    if app.features.is_enabled(FeatureId::ClaudeCode) {
        draw_agent_card(
            app,
            canvas,
            theme,
            body,
            y,
            &app.loc.t("feature.claude-code"),
            &app.loc.t("agent.claude.hint"),
            crate::modules::agents::claude::is_installed(),
            Action::ToggleClaude,
        );
    }
}

/// One card of the agents page.
fn draw_agent_card(
    app: &mut App,
    canvas: &mut Canvas,
    theme: &Theme,
    body: Rect,
    y: f32,
    title: &str,
    hint: &str,
    connected: bool,
    action: Action,
) -> f32 {
    let card = Rect::new(body.x, y, body.w, 92.0);
    canvas.fill_round_rect(card, 16.0, theme.surface);
    canvas.text_at(
        title,
        card.x + 14.0,
        card.y + 12.0,
        15.0,
        theme.text,
        FontWeight::Bold,
    );
    canvas.text_at(
        &clip(hint, 54),
        card.x + 14.0,
        card.y + 34.0,
        12.0,
        theme.dim,
        FontWeight::Regular,
    );
    let state = if connected {
        app.loc.t("agent.connected")
    } else {
        app.loc.t("agent.not_connected")
    };
    canvas.fill_circle(card.x + 20.0, card.y + 70.0, 5.0, if connected {
        theme.accent
    } else {
        theme.dim.with_alpha(140)
    });
    canvas.text_at(
        &state,
        card.x + 32.0,
        card.y + 64.0,
        12.0,
        theme.dim,
        FontWeight::Regular,
    );
    let button = Rect::new(card.right() - 124.0, card.y + 58.0, 110.0, 28.0);
    let label = if connected {
        app.loc.t("agent.disconnect")
    } else {
        app.loc.t("agent.connect")
    };
    draw_button(canvas, theme, button, &label, false);
    app.state.hits.push(HitArea {
        rect: button,
        action,
        page: Some(Page::Agents),
    });
    card.bottom() + 14.0
}

/// A button with a text in it.
fn draw_button(canvas: &mut Canvas, theme: &Theme, rect: Rect, text: &str, primary: bool) {
    canvas.fill_round_rect(
        rect,
        14.0,
        if primary {
            theme.accent
        } else {
            theme.surface
        },
    );
    let width = canvas.measure(text, 13.0, FontWeight::Regular);
    canvas.text_at(
        text,
        rect.center().0 - width / 2.0,
        rect.center().1 - 8.0,
        13.0,
        if primary {
            theme.background
        } else {
            theme.text
        },
        FontWeight::Regular,
    );
}

/// Three little bars that move while the music plays.
fn draw_equalizer(app: &App, canvas: &mut Canvas, theme: &Theme, x: f32, y: f32) {
    let playing = app.state.media.playing;
    let heights = [8.0, 14.0, 11.0];
    for (index, height) in heights.iter().enumerate() {
        let wobble = if playing {
            let phase = app.state.last_hover.elapsed().as_secs_f32() * 6.0;
            (phase + index as f32 * 1.7).sin().abs() * 0.5 + 0.5
        } else {
            0.2
        };
        let bar_height = height * (0.4 + wobble * 0.6);
        canvas.fill_round_rect(
            Rect::new(x + index as f32 * 7.0, y + (16.0 - bar_height) / 2.0, 4.0, bar_height),
            2.0,
            theme.accent,
        );
    }
}

/// The character that lives in the pill.
fn draw_character(app: &App, canvas: &mut Canvas, theme: &Theme, rect: Rect) {
    let name = app.settings.character.as_str();
    let center = rect.center();
    // The eyes follow the mouse.
    let (look_x, look_y) = app
        .state
        .cursor
        .map(|(x, y)| {
            let dx = ((x - center.0) / rect.w.max(1.0)).clamp(-1.0, 1.0) * 3.0;
            let dy = ((y - center.1) / rect.h.max(1.0)).clamp(-1.0, 1.0) * 2.0;
            (dx, dy)
        })
        .unwrap_or((0.0, 0.0));

    match name {
        "claude" => {
            // An orange star.
            for index in 0..12 {
                let angle = index as f32 / 12.0 * std::f32::consts::TAU;
                let x = center.0 + angle.cos() * 16.0;
                let y = center.1 + angle.sin() * 16.0;
                canvas.fill_circle(x, y, 3.0, Rgba::rgb(240, 150, 60));
            }
            canvas.fill_circle(center.0, center.1, 13.0, Rgba::rgb(240, 150, 60));
        }
        "opencode" => {
            // The pixel mascot.
            canvas.fill_round_rect(
                Rect::new(center.0 - 14.0, center.1 - 14.0, 28.0, 28.0),
                6.0,
                Rgba::rgb(60, 60, 70),
            );
            canvas.fill_circle(center.0 - 5.0 + look_x, center.1 - 3.0 + look_y, 3.0, theme.text);
            canvas.fill_circle(center.0 + 5.0 + look_x, center.1 - 3.0 + look_y, 3.0, theme.text);
            canvas.fill_round_rect(
                Rect::new(center.0 - 7.0, center.1 + 6.0, 14.0, 4.0),
                2.0,
                theme.accent,
            );
        }
        _ => {
            // The eyes.
            let eye = Rgba::rgb(245, 245, 250);
            for side in [-1.0f32, 1.0f32] {
                let x = center.0 + side * 8.0;
                let y = center.1;
                canvas.fill_circle(x, y, 7.0, eye);
                canvas.fill_circle(x + look_x * side, y + look_y, 3.0, theme.background);
            }
        }
    }
}

/// Whether a module was built into this binary.
pub fn compiled_in(id: FeatureId) -> bool {
    match id {
        FeatureId::Media => cfg!(feature = "media"),
        FeatureId::Lyrics => cfg!(feature = "lyrics"),
        FeatureId::Weather => cfg!(feature = "weather"),
        FeatureId::Timers => cfg!(feature = "timers"),
        FeatureId::Notes => cfg!(feature = "notes"),
        FeatureId::Clipboard => cfg!(feature = "clipboard"),
        FeatureId::Calendar => cfg!(feature = "calendar"),
        FeatureId::System => cfg!(feature = "system"),
        FeatureId::Characters => cfg!(feature = "characters"),
        FeatureId::Glass => cfg!(feature = "glass"),
        FeatureId::Hotkeys => cfg!(feature = "hotkeys"),
        FeatureId::Tray => cfg!(feature = "tray"),
        FeatureId::Notifications => cfg!(feature = "notifications"),
        FeatureId::CommandBar => cfg!(feature = "command-bar"),
        FeatureId::TextTools => cfg!(feature = "text-tools"),
        FeatureId::ClaudeCode => cfg!(feature = "claude-code"),
        FeatureId::OpenCode => cfg!(feature = "opencode"),
        FeatureId::AiBridge => cfg!(feature = "ai-bridge"),
    }
}

/// Cut a text to a number of characters.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}
