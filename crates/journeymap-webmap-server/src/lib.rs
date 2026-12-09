//! JourneyMap WebMap HTTP server, asset loader, and Horizon live watcher.

pub mod assets;
pub mod server;
pub mod watcher;

pub use assets::AssetLoader;
pub use server::{ServerConfig, WEBMAP_SERVICE_VERSION, WebMapServer};
pub use watcher::DataDirWatcher;
