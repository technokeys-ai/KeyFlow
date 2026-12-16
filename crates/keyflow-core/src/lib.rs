pub mod db;
pub mod engine;
pub mod gaming_mode;
pub mod integrity;
pub mod media;
pub mod models;
pub mod net_monitor;
pub mod pipelines;
pub mod speedtest;

pub use db::Database;
pub use engine::{DownloadEngine, EngineEvent};
pub use gaming_mode::{detect_gaming_or_call_activity, GamingModeStatus};
pub use integrity::{verify_file_hashes, HashReport};
pub use media::{
    ensure_ytdlp_binary, execute_media_download, inspect_media_url, is_media_site_url,
    MediaDownloadRequest, MediaInspectResult, MediaProgressTick,
};
pub use models::*;
pub use net_monitor::SystemNetMonitor;
pub use pipelines::run_post_download_pipelines;
pub use speedtest::{run_speed_test, SpeedTestProgress};
