pub mod addons;
pub mod beta;
#[cfg(target_os = "macos")]
pub mod macsys;
pub mod commands;
pub mod core;
pub mod db;
pub mod crew;
pub mod privacy;
pub mod discord;
pub mod discord_art;
pub mod engine;
pub mod error;
pub mod extras;
pub mod host;
pub mod http;
pub mod hue;
pub mod images;
pub mod integrations;
pub mod library;
#[cfg(desktop)]
pub mod lights;
pub mod migrate;
pub mod updates;
pub mod player;
pub mod relay;
pub mod stream_cache;
pub mod downloads;
pub mod rt;
pub mod settings;
pub mod state;
pub mod streams;
#[cfg(feature = "tauri-app")]
pub mod tauri_host;
#[cfg(desktop)]
pub mod tobii;
pub mod torrent;
#[cfg(feature = "trial")]
pub mod trial;
pub mod dispatch;

#[cfg(feature = "tauri-app")]
mod app;
#[cfg(feature = "tauri-app")]
pub use app::run;
