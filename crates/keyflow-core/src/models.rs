use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStatus {
    Queued,
    Probing,
    Downloading,
    Paused,
    Verifying,
    Completed,
    Failed,
}

impl DownloadStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Probing => "probing",
            Self::Downloading => "downloading",
            Self::Paused => "paused",
            Self::Verifying => "verifying",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "queued" => Self::Queued,
            "probing" => Self::Probing,
            "downloading" => Self::Downloading,
            "paused" => Self::Paused,
            "verifying" => Self::Verifying,
            "completed" => Self::Completed,
            "failed" => Self::Failed,
            _ => Self::Queued,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SegmentStatus {
    Pending,
    Active,
    Completed,
    Error,
}

impl SegmentStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::Completed => "completed",
            Self::Error => "error",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "pending" => Self::Pending,
            "active" => Self::Active,
            "completed" => Self::Completed,
            "error" => Self::Error,
            _ => Self::Pending,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadCategory {
    Video,
    Audio,
    Apps,
    Archives,
    Documents,
    Other,
}

impl DownloadCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Apps => "apps",
            Self::Archives => "archives",
            Self::Documents => "documents",
            Self::Other => "other",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "video" => Self::Video,
            "audio" => Self::Audio,
            "apps" => Self::Apps,
            "archives" => Self::Archives,
            "documents" => Self::Documents,
            _ => Self::Other,
        }
    }

    pub fn infer_from_filename(filename: &str) -> Self {
        let ext = Path::new(filename)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        match ext.as_str() {
            "mp4" | "mkv" | "webm" | "avi" | "mov" | "flv" | "wmv" | "m4v" | "ts" => Self::Video,
            "mp3" | "flac" | "wav" | "aac" | "m4a" | "ogg" | "opus" | "wma" => Self::Audio,
            "exe" | "msi" | "msix" | "appx" | "dmg" | "pkg" | "deb" | "rpm" | "appimage" | "apk"
            | "iso" => Self::Apps,
            "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" | "zst" | "tgz" => Self::Archives,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "epub"
            | "csv" | "json" | "xml" => Self::Documents,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentState {
    pub id: i64,
    pub download_id: String,
    pub index: u32,
    pub start_byte: u64,
    pub end_byte: u64,
    pub downloaded_bytes: u64,
    pub status: SegmentStatus,
    pub speed_bps: u64,
}

impl SegmentState {
    pub fn total_bytes(&self) -> u64 {
        if self.end_byte >= self.start_byte {
            self.end_byte - self.start_byte + 1
        } else {
            0
        }
    }

    pub fn remaining_bytes(&self) -> u64 {
        self.total_bytes().saturating_sub(self.downloaded_bytes)
    }

    pub fn current_offset(&self) -> u64 {
        self.start_byte.saturating_add(self.downloaded_bytes)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTask {
    pub id: String,
    pub url: String,
    pub final_url: Option<String>,
    pub filename: String,
    pub save_dir: String,
    pub file_path: String,
    pub category: DownloadCategory,
    pub status: DownloadStatus,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub connections: u32,
    pub supports_range: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub mime_type: Option<String>,
    pub headers: HashMap<String, String>,
    pub speed_limit_bps: Option<u64>,
    pub expected_hash: Option<String>,
    pub computed_sha256: Option<String>,
    pub computed_md5: Option<String>,
    pub hash_verified: Option<bool>,
    pub error_message: Option<String>,
    pub queue_name: String,
    pub queue_position: i64,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub file_missing: bool,
    pub segments: Vec<SegmentState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddDownloadRequest {
    pub url: String,
    pub filename: Option<String>,
    pub save_dir: Option<String>,
    pub connections: Option<u32>,
    pub headers: Option<HashMap<String, String>>,
    pub speed_limit_bps: Option<u64>,
    pub expected_hash: Option<String>,
    pub queue_name: Option<String>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub start_immediately: Option<bool>,
    #[serde(default)]
    pub conflict_policy: Option<String>, // "auto_number" | "overwrite"
    #[serde(default)]
    pub proxy_url: Option<String>, // e.g. "socks5://127.0.0.1:1080" or "http://user:pass@host:port"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueConfig {
    pub name: String,
    pub max_concurrent: u32,
    pub schedule_enabled: bool,
    pub start_time: Option<String>,
    pub stop_time: Option<String>,
    pub auto_shutdown: bool,
    #[serde(default = "default_completion_action")]
    pub completion_action: String,
    #[serde(default)]
    pub custom_command: Option<String>,
}

fn default_completion_action() -> String {
    "none".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub default_save_dir: String,
    pub default_connections: u32,
    pub max_concurrent_downloads: u32,
    pub global_speed_limit_bps: u64,
    pub theme: String,
    pub language: String,
    pub clipboard_sniffer_enabled: bool,
    pub widget_enabled: bool,
    pub widget_mode: String,
    pub widget_opacity: f64,
    pub widget_size: String,
    pub widget_show_ping: bool,
    #[serde(default = "default_true")]
    pub widget_always_on_top: bool,
    pub auto_verify_clipboard_hash: bool,
    pub minimize_to_tray: bool,
    #[serde(default)]
    pub auto_gaming_mode: bool,
    #[serde(default = "default_gaming_cap")]
    pub gaming_mode_speed_limit_bps: u64,
    #[serde(default)]
    pub auto_extract_archives: bool,
    #[serde(default = "default_true")]
    pub smart_category_folders: bool,
}

fn default_true() -> bool {
    true
}

fn default_gaming_cap() -> u64 {
    2 * 1024 * 1024 // 2 MB/s while gaming or on a call
}

impl Default for AppSettings {
    fn default() -> Self {
        let default_save_dir = dirs::download_dir()
            .unwrap_or_else(|| std::env::temp_dir())
            .join("KeyFlow")
            .to_string_lossy()
            .to_string();

        Self {
            default_save_dir,
            default_connections: 16,
            max_concurrent_downloads: 4,
            global_speed_limit_bps: 0,
            theme: "obsidian".to_string(),
            language: "en".to_string(),
            clipboard_sniffer_enabled: true,
            widget_enabled: true,
            widget_mode: "system".to_string(),
            widget_opacity: 0.92,
            widget_size: "normal".to_string(),
            widget_show_ping: true,
            widget_always_on_top: true,
            auto_verify_clipboard_hash: true,
            minimize_to_tray: true,
            auto_gaming_mode: false,
            gaming_mode_speed_limit_bps: 2 * 1024 * 1024,
            auto_extract_archives: false,
            smart_category_folders: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSpeedSnapshot {
    pub timestamp_ms: i64,
    pub system_download_bps: u64,
    pub system_upload_bps: u64,
    pub app_download_bps: u64,
    pub app_upload_bps: u64,
    pub ping_ms: Option<u32>,
    pub active_downloads: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedTestResult {
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub server_name: String,
    pub recommended_cap_bps: u64,
    pub tested_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressUpdate {
    pub id: String,
    pub status: DownloadStatus,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub segments: Vec<SegmentState>,
    pub error_message: Option<String>,
}
