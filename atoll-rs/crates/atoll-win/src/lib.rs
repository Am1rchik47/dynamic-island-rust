//! The Windows part of Atoll: the layered island window, the tray icon, the
//! global shortcuts, the clipboard, the media session and the local bridge
//! the AI agents talk to.

pub mod error;
pub mod hotkey;
pub mod http;
pub mod http_client;
pub mod screenshot;
pub mod smtc;
pub mod stats;
pub mod system;
pub mod tray;
pub mod window;

pub use error::{Error, Result};
