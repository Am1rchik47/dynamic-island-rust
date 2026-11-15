//! The one thread that talks to the internet.
//!
//! The island asks for the weather and for lyrics; both answers arrive a
//! moment later on the main thread. Nothing blocks the drawing.

use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};

use atoll_core::features::FeatureSet;
use atoll_core::models::Weather;

/// A request for the worker.
#[derive(Debug, Clone)]
pub enum Job {
    /// The weather for a city.
    Weather(String),
    /// The lyrics of a song.
    Lyrics { title: String, artist: String },
}

/// What the worker brought back.
#[derive(Debug, Clone)]
pub enum Outcome {
    Weather(Weather),
    Lyrics { key: String, line: Option<String> },
}

/// The worker.
pub struct Net {
    jobs: Sender<Job>,
    answers: Receiver<Outcome>,
}

impl Net {
    /// Start the worker thread.
    pub fn spawn() -> Net {
        let (jobs, job_rx) = channel::<Job>();
        let (answer_tx, answers) = channel::<Outcome>();
        std::thread::Builder::new()
            .name("atoll-net".into())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    match job {
                        Job::Weather(city) => {
                            if let Some(weather) = fetch_weather(&city) {
                                let _ = answer_tx.send(Outcome::Weather(weather));
                            }
                        }
                        Job::Lyrics { title, artist } => {
                            let key = lyrics_key(&title, &artist);
                            let line = fetch_lyrics(&title, &artist);
                            let _ = answer_tx.send(Outcome::Lyrics { key, line });
                        }
                    }
                }
            })
            .expect("the worker thread starts");
        Net { jobs, answers }
    }

    /// Ask for something.
    pub fn request(&self, job: Job) {
        let _ = self.jobs.send(job);
    }

    /// Take an answer, if there is one.
    pub fn poll(&self) -> Option<Outcome> {
        match self.answers.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => None,
        }
    }
}

/// Create the module when the weather or the lyrics are switched on.
pub fn build(features: &FeatureSet) -> Option<Net> {
    let wanted = features.is_enabled(atoll_core::features::FeatureId::Weather)
        || features.is_enabled(atoll_core::features::FeatureId::Lyrics);
    wanted.then(Net::spawn)
}

/// The key a lyric answer belongs to.
pub fn lyrics_key(title: &str, artist: &str) -> String {
    format!("{}|{}", title.to_lowercase(), artist.to_lowercase())
}

/// Ask open-meteo for the weather of a city.
fn fetch_weather(city: &str) -> Option<Weather> {
    let city = city.trim();
    if city.is_empty() {
        return None;
    }
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=en&format=json",
        encode(city)
    );
    let text = http_get(&url)?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let place = json.get("results")?.get(0)?;
    let lat = place.get("latitude")?.as_f64()?;
    let lon = place.get("longitude")?.as_f64()?;
    let name = place
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(city)
        .to_string();

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,surface_pressure,wind_speed_10m,wind_direction_10m,weather_code\
         &hourly=temperature_2m,weather_code&forecast_days=2&timezone=auto",
    );
    let text = http_get(&url)?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let current = json.get("current")?;
    let mut weather = Weather {
        city: name,
        temperature: number(current, "temperature_2m"),
        feels_like: number(current, "apparent_temperature"),
        humidity: number(current, "relative_humidity_2m") as u32,
        pressure: number(current, "surface_pressure") as u32,
        wind: number(current, "wind_speed_10m"),
        wind_direction: number(current, "wind_direction_10m") as u32,
        uv: 0.0,
        code: number(current, "weather_code") as u32,
        hourly: Vec::new(),
    };

    // The hours of today, for the forecast line.
    if let Some(hourly) = json.get("hourly") {
        let times = hourly.get("time").and_then(|v| v.as_array());
        let temps = hourly.get("temperature_2m").and_then(|v| v.as_array());
        let codes = hourly.get("weather_code").and_then(|v| v.as_array());
        if let (Some(times), Some(temps)) = (times, temps) {
            for (index, time) in times.iter().take(24).enumerate() {
                let Some(time) = time.as_str() else { continue };
                if !time.ends_with('T') && !time.contains('T') {
                    continue;
                }
                weather.hourly.push(atoll_core::models::HourlyWeather {
                    time: time.to_string(),
                    temperature: temps
                        .get(index)
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0),
                    code: codes
                        .and_then(|c| c.get(index))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0) as u32,
                });
            }
        }
    }
    Some(weather)
}

/// Ask lrclib for the lyrics of a song.
fn fetch_lyrics(title: &str, artist: &str) -> Option<String> {
    if title.is_empty() {
        return None;
    }
    let url = format!(
        "https://lrclib.net/api/get?artist_name={}&track_name={}",
        encode(artist),
        encode(title)
    );
    let text = http_get(&url)?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let synced = json
        .get("syncedLyrics")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !synced.is_empty() {
        // Keep the timed lines; the island shows the plain text of the line
        // that is playing right now.
        let plain = synced
            .lines()
            .filter_map(|line| line.split_once(']') )
            .map(|(_, words)| words.trim().to_string())
            .filter(|words| !words.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if !plain.is_empty() {
            return Some(plain);
        }
    }
    let plain = json
        .get("plainLyrics")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if plain.is_empty() {
        None
    } else {
        Some(plain)
    }
}

/// Read a number out of a JSON object.
fn number(value: &serde_json::Value, key: &str) -> f64 {
    value.get(key).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

/// Percent-encode a value for a query string.
fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// A plain HTTP GET that returns the body as text.
///
/// The request goes through the HTTP stack of Windows, so the certificates
/// come from the Windows store and no extra library is needed.
pub fn http_get(url: &str) -> Option<String> {
    atoll_win::http_client::get(url)
}
