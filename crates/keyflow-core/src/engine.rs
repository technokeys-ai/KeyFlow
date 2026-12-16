use crate::db::Database;
use crate::integrity::verify_file_hashes;
use crate::models::{
    AddDownloadRequest, DownloadCategory, DownloadProgressUpdate, DownloadStatus, DownloadTask,
    SegmentState, SegmentStatus,
};
use chrono::Utc;
use futures_util::StreamExt;
use parking_lot::Mutex;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_DISPOSITION, CONTENT_RANGE, ETAG, LAST_MODIFIED, RANGE, USER_AGENT};
use reqwest::{Client, StatusCode};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::sync::{broadcast, watch, Semaphore};
use url::Url;
use uuid::Uuid;

const RAM_BUFFER_BYTES: usize = 256 * 1024; // 256 KB per-worker write buffer
const DEFAULT_MIN_SPLIT_BYTES: u64 = 256 * 1024; // Minimum remaining bytes to allow work-stealing split
const MAX_RETRIES: u32 = 6;
const USER_AGENT_VALUE: &str = "KeyFlow/0.1 (Windows NT 10.0; Win64; x64; TechnoKeys)";

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Database error: {0}")]
    Db(#[from] crate::db::DbError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid URL: {0}")]
    InvalidUrl(String),
    #[error("Download not found: {0}")]
    NotFound(String),
    #[error("Server returned HTTP {0}")]
    HttpStatus(u16),
    #[error("{0}")]
    Other(String),
}

pub type EngineResult<T> = Result<T, EngineError>;

#[derive(Debug, Clone)]
pub enum EngineEvent {
    TaskAdded(DownloadTask),
    TaskUpdated(DownloadTask),
    Progress(DownloadProgressUpdate),
    TaskCompleted(DownloadTask),
    TaskFailed { id: String, error: String },
    TaskRemoved(String),
}

struct ActiveControl {
    cancel_tx: watch::Sender<bool>,
    live_speed_bps: Arc<AtomicU64>,
    live_downloaded: Arc<AtomicU64>,
    segments: Arc<Mutex<Vec<SegmentState>>>,
}

#[derive(Debug)]
struct ProbeInfo {
    final_url: String,
    filename: String,
    total_bytes: Option<u64>,
    supports_range: bool,
    etag: Option<String>,
    last_modified: Option<String>,
    mime_type: Option<String>,
}

/// Simple shared token-bucket rate limiter for per-task or global speed caps.
struct RateLimiter {
    limit_bps: Arc<AtomicU64>,
    state: Mutex<(Instant, f64)>,
}

impl RateLimiter {
    fn new(limit_bps: Arc<AtomicU64>) -> Self {
        Self {
            limit_bps,
            state: Mutex::new((Instant::now(), 0.0)),
        }
    }

    async fn consume(&self, bytes: usize) {
        let limit = self.limit_bps.load(Ordering::Relaxed);
        if limit == 0 {
            return;
        }
        let sleep_dur = {
            let mut st = self.state.lock();
            let now = Instant::now();
            let elapsed = now.duration_since(st.0).as_secs_f64();
            st.0 = now;
            let cap = (limit as f64).max(64.0 * 1024.0);
            st.1 = (st.1 + elapsed * (limit as f64)).min(cap);
            st.1 -= bytes as f64;
            if st.1 < 0.0 {
                let wait_secs = (-st.1) / (limit as f64);
                Some(Duration::from_secs_f64(wait_secs.min(1.0)))
            } else {
                None
            }
        };
        if let Some(d) = sleep_dur {
            tokio::time::sleep(d).await;
        }
    }
}

pub struct DownloadEngine {
    db: Arc<Database>,
    client: Client,
    active: Arc<Mutex<HashMap<String, ActiveControl>>>,
    events_tx: broadcast::Sender<EngineEvent>,
    global_speed_limit_bps: Arc<AtomicU64>,
    global_limiter: Arc<RateLimiter>,
    concurrency_sem: Arc<Semaphore>,
    min_split_bytes: u64,
}

impl DownloadEngine {
    pub fn new(db: Arc<Database>) -> EngineResult<Self> {
        let settings = db.load_settings()?;
        let _ = db.recover_interrupted_downloads();

        let client = Client::builder()
            .user_agent(USER_AGENT_VALUE)
            .connect_timeout(Duration::from_secs(20))
            .pool_max_idle_per_host(32)
            .tcp_nodelay(true)
            .build()?;

        let (events_tx, _) = broadcast::channel(512);
        let global_limit = Arc::new(AtomicU64::new(settings.global_speed_limit_bps));
        let global_limiter = Arc::new(RateLimiter::new(global_limit.clone()));

        Ok(Self {
            db,
            client,
            active: Arc::new(Mutex::new(HashMap::new())),
            events_tx,
            global_speed_limit_bps: global_limit,
            global_limiter,
            concurrency_sem: Arc::new(Semaphore::new(settings.max_concurrent_downloads.max(1) as usize)),
            min_split_bytes: DEFAULT_MIN_SPLIT_BYTES,
        })
    }

    pub fn with_min_split_bytes(mut self, bytes: u64) -> Self {
        self.min_split_bytes = bytes;
        self
    }

    pub fn subscribe(&self) -> broadcast::Receiver<EngineEvent> {
        self.events_tx.subscribe()
    }

    pub fn db(&self) -> &Arc<Database> {
        &self.db
    }

    pub fn set_global_speed_limit(&self, bps: u64) {
        self.global_speed_limit_bps.store(bps, Ordering::Relaxed);
    }

    pub fn total_app_download_speed_bps(&self) -> (u64, usize) {
        let guard = self.active.lock();
        let total = guard
            .values()
            .map(|c| c.live_speed_bps.load(Ordering::Relaxed))
            .sum();
        (total, guard.len())
    }

    pub fn list_downloads(&self) -> EngineResult<Vec<DownloadTask>> {
        let mut tasks = self.db.list_downloads()?;
        let active_guard = self.active.lock();
        for task in &mut tasks {
            if let Some(ctrl) = active_guard.get(&task.id) {
                task.speed_bps = ctrl.live_speed_bps.load(Ordering::Relaxed);
                task.downloaded_bytes = ctrl.live_downloaded.load(Ordering::Relaxed);
                task.segments = ctrl.segments.lock().clone();
                if let Some(total) = task.total_bytes {
                    if task.speed_bps > 0 && total > task.downloaded_bytes {
                        task.eta_seconds = Some((total - task.downloaded_bytes) / task.speed_bps);
                    }
                }
            }
        }
        Ok(tasks)
    }

    pub async fn add_download(
        self: &Arc<Self>,
        req: AddDownloadRequest,
    ) -> EngineResult<DownloadTask> {
        let parsed = Url::parse(req.url.trim())
            .map_err(|e| EngineError::InvalidUrl(format!("{}: {}", req.url, e)))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(EngineError::InvalidUrl(format!(
                "Unsupported scheme '{}'; expected http or https",
                parsed.scheme()
            )));
        }

        let settings = self.db.load_settings()?;
        let save_dir = req
            .save_dir
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| settings.default_save_dir.clone());
        std::fs::create_dir_all(&save_dir)?;

        let connections = req
            .connections
            .unwrap_or(settings.default_connections)
            .clamp(1, 32);

        let initial_filename = req
            .filename
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| infer_filename_from_url(&parsed));
        let safe_name = sanitize_filename(&initial_filename);
        let overwrite = req.conflict_policy.as_deref() == Some("overwrite");
        let file_path = if overwrite {
            let p = Path::new(&save_dir).join(&safe_name);
            let _ = std::fs::remove_file(&p);
            p
        } else {
            unique_file_path(Path::new(&save_dir), &safe_name)
        };
        let final_filename = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&safe_name)
            .to_string();

        let start_now = req.start_immediately.unwrap_or(true);
        let default_queue = if start_now {
            "Main Queue".to_string()
        } else {
            "Download Later".to_string()
        };
        let queue_name = req.queue_name.unwrap_or(default_queue);

        let mut task_headers_map = req.headers.unwrap_or_default();
        if let Some(proxy) = req.proxy_url.filter(|s| !s.trim().is_empty()) {
            task_headers_map.insert("X-KeyFlow-Proxy".into(), proxy.trim().to_string());
        }

        let now = Utc::now();
        let task = DownloadTask {
            id: Uuid::new_v4().to_string(),
            url: parsed.to_string(),
            final_url: None,
            filename: final_filename.clone(),
            save_dir,
            file_path: file_path.to_string_lossy().to_string(),
            category: DownloadCategory::infer_from_filename(&final_filename),
            status: if start_now {
                DownloadStatus::Queued
            } else {
                DownloadStatus::Paused
            },
            total_bytes: None,
            downloaded_bytes: 0,
            speed_bps: 0,
            eta_seconds: None,
            connections,
            supports_range: false,
            etag: None,
            last_modified: None,
            mime_type: None,
            headers: task_headers_map,
            speed_limit_bps: req.speed_limit_bps,
            expected_hash: req.expected_hash,
            computed_sha256: None,
            computed_md5: None,
            hash_verified: None,
            error_message: None,
            queue_name,
            queue_position: 0,
            scheduled_at: req.scheduled_at,
            created_at: now,
            updated_at: now,
            completed_at: None,
            file_missing: false,
            segments: Vec::new(),
        };

        self.db.upsert_download(&task)?;
        let _ = self.events_tx.send(EngineEvent::TaskAdded(task.clone()));

        if start_now {
            self.start_download(&task.id).await?;
        }

        Ok(self.db.get_download(&task.id)?.unwrap_or(task))
    }

    pub async fn start_download(self: &Arc<Self>, id: &str) -> EngineResult<()> {
        let task = self
            .db
            .get_download(id)?
            .ok_or_else(|| EngineError::NotFound(id.to_string()))?;

        if task.status == DownloadStatus::Completed {
            return Ok(());
        }

        {
            let guard = self.active.lock();
            if guard.contains_key(id) {
                return Ok(());
            }
        }

        let (cancel_tx, cancel_rx) = watch::channel(false);
        let live_speed_bps = Arc::new(AtomicU64::new(0));
        let live_downloaded = Arc::new(AtomicU64::new(task.downloaded_bytes));
        let segments_arc = Arc::new(Mutex::new(task.segments.clone()));

        {
            let mut guard = self.active.lock();
            guard.insert(
                id.to_string(),
                ActiveControl {
                    cancel_tx,
                    live_speed_bps: live_speed_bps.clone(),
                    live_downloaded: live_downloaded.clone(),
                    segments: segments_arc.clone(),
                },
            );
        }

        let engine = Arc::clone(self);
        let task_id = id.to_string();
        tokio::spawn(async move {
            let _permit = engine.concurrency_sem.clone().acquire_owned().await;
            let result = engine
                .run_download_task(
                    &task_id,
                    cancel_rx,
                    live_speed_bps,
                    live_downloaded,
                    segments_arc,
                )
                .await;

            engine.active.lock().remove(&task_id);

            if let Err(err) = result {
                tracing::error!(download_id = %task_id, error = %err, "Download failed");
                if let Ok(Some(mut failed_task)) = engine.db.get_download(&task_id) {
                    if failed_task.status != DownloadStatus::Paused {
                        failed_task.status = DownloadStatus::Failed;
                        failed_task.error_message = Some(err.to_string());
                        failed_task.updated_at = Utc::now();
                        let _ = engine.db.upsert_download(&failed_task);
                        let _ = engine.events_tx.send(EngineEvent::TaskFailed {
                            id: task_id.clone(),
                            error: err.to_string(),
                        });
                    }
                }
            }
        });

        Ok(())
    }

    pub async fn pause_download(&self, id: &str) -> EngineResult<()> {
        if let Some(ctrl) = self.active.lock().get(id) {
            let _ = ctrl.cancel_tx.send(true);
        } else if let Ok(Some(mut task)) = self.db.get_download(id) {
            if matches!(task.status, DownloadStatus::Queued | DownloadStatus::Probing | DownloadStatus::Downloading) {
                task.status = DownloadStatus::Paused;
                task.updated_at = Utc::now();
                self.db.upsert_download(&task)?;
                let _ = self.events_tx.send(EngineEvent::TaskUpdated(task));
            }
        }
        Ok(())
    }

    pub async fn pause_all(&self) -> EngineResult<()> {
        let ids: Vec<String> = self.active.lock().keys().cloned().collect();
        for id in ids {
            self.pause_download(&id).await?;
        }
        Ok(())
    }

    pub async fn refresh_download_url(
        self: &Arc<Self>,
        id: &str,
        new_url: &str,
        auto_resume: bool,
    ) -> EngineResult<DownloadTask> {
        let parsed = Url::parse(new_url.trim())
            .map_err(|e| EngineError::InvalidUrl(format!("{}: {}", new_url, e)))?;
        self.pause_download(id).await?;
        tokio::time::sleep(Duration::from_millis(80)).await;
        self.db.update_download_url(id, parsed.as_str())?;
        let task = self
            .db
            .get_download(id)?
            .ok_or_else(|| EngineError::NotFound(id.to_string()))?;
        let _ = self.events_tx.send(EngineEvent::TaskUpdated(task.clone()));
        if auto_resume {
            self.start_download(id).await?;
        }
        Ok(self.db.get_download(id)?.unwrap_or(task))
    }

    pub async fn remove_download(&self, id: &str, delete_file: bool) -> EngineResult<()> {
        self.pause_download(id).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        if let Ok(Some(task)) = self.db.get_download(id) {
            if delete_file {
                let _ = std::fs::remove_file(&task.file_path);
            }
        }
        self.db.delete_download(id)?;
        let _ = self.events_tx.send(EngineEvent::TaskRemoved(id.to_string()));
        Ok(())
    }

    pub async fn verify_download_hash(
        &self,
        id: &str,
        expected_hash: Option<String>,
    ) -> EngineResult<DownloadTask> {
        let task = self
            .db
            .get_download(id)?
            .ok_or_else(|| EngineError::NotFound(id.to_string()))?;
        let exp = expected_hash.or(task.expected_hash.clone());
        let report = verify_file_hashes(&task.file_path, exp.as_deref()).await?;
        self.db.update_download_hashes(
            id,
            &report.sha256,
            &report.md5,
            report.expected.as_deref(),
            report.matched,
        )?;
        let updated = self
            .db
            .get_download(id)?
            .ok_or_else(|| EngineError::NotFound(id.to_string()))?;
        let _ = self.events_tx.send(EngineEvent::TaskUpdated(updated.clone()));
        Ok(updated)
    }

    async fn run_download_task(
        self: &Arc<Self>,
        id: &str,
        cancel_rx: watch::Receiver<bool>,
        live_speed_bps: Arc<AtomicU64>,
        live_downloaded: Arc<AtomicU64>,
        segments_arc: Arc<Mutex<Vec<SegmentState>>>,
    ) -> EngineResult<()> {
        let mut task = self
            .db
            .get_download(id)?
            .ok_or_else(|| EngineError::NotFound(id.to_string()))?;

        if *cancel_rx.borrow() {
            return Ok(());
        }

        // 1. Probe URL if we don't yet know total size / range support or if resuming without segments
        if task.total_bytes.is_none() || task.segments.is_empty() {
            task.status = DownloadStatus::Probing;
            task.error_message = None;
            task.updated_at = Utc::now();
            self.db.upsert_download(&task)?;
            let _ = self.events_tx.send(EngineEvent::TaskUpdated(task.clone()));

            let probe = self.probe_url(&task.url, &task.headers).await?;
            task.final_url = Some(probe.final_url);
            task.total_bytes = probe.total_bytes;
            task.supports_range = probe.supports_range;
            task.etag = probe.etag;
            task.last_modified = probe.last_modified;
            task.mime_type = probe.mime_type;

            // Update filename if server gave a better Content-Disposition name and file wasn't created yet
            if !Path::new(&task.file_path).exists() && !probe.filename.is_empty() {
                let safe = sanitize_filename(&probe.filename);
                let new_path = unique_file_path(Path::new(&task.save_dir), &safe);
                task.filename = new_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&safe)
                    .to_string();
                task.file_path = new_path.to_string_lossy().to_string();
                task.category = DownloadCategory::infer_from_filename(&task.filename);
            }

            // Initialize segments
            let initial_segments = match (task.total_bytes, task.supports_range) {
                (Some(total), true) if total > 0 => {
                    let count = compute_initial_segment_count(total, task.connections, self.min_split_bytes);
                    build_initial_segments(&task.id, total, count)
                }
                (Some(total), false) if total > 0 => vec![SegmentState {
                    id: 0,
                    download_id: task.id.clone(),
                    index: 0,
                    start_byte: 0,
                    end_byte: total - 1,
                    downloaded_bytes: 0,
                    status: SegmentStatus::Pending,
                    speed_bps: 0,
                }],
                _ => vec![SegmentState {
                    id: 0,
                    download_id: task.id.clone(),
                    index: 0,
                    start_byte: 0,
                    end_byte: u64::MAX - 1,
                    downloaded_bytes: 0,
                    status: SegmentStatus::Pending,
                    speed_bps: 0,
                }],
            };

            task.segments = initial_segments.clone();
            *segments_arc.lock() = initial_segments;
            self.db.upsert_download(&task)?;
            self.db.save_segments(&task.id, &task.segments)?;
        } else {
            // Reset any previously active/error segments back to pending for clean resume
            let mut segs = segments_arc.lock();
            for seg in segs.iter_mut() {
                if seg.status != SegmentStatus::Completed {
                    seg.status = SegmentStatus::Pending;
                    seg.speed_bps = 0;
                }
            }
            self.db.save_segments(&task.id, &segs)?;
        }

        // 2. Open and pre-allocate file on disk
        if let Some(parent) = Path::new(&task.file_path).parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&task.file_path)?;
        if let Some(total) = task.total_bytes {
            if file.metadata()?.len() != total {
                file.set_len(total)?;
            }
        }
        let shared_file = Arc::new(file);

        task.status = DownloadStatus::Downloading;
        task.updated_at = Utc::now();
        self.db.upsert_download(&task)?;
        let _ = self.events_tx.send(EngineEvent::TaskUpdated(task.clone()));

        let effective_url = task.final_url.clone().unwrap_or_else(|| task.url.clone());
        let task_headers = build_header_map(&task.headers);
        let task_limiter = task
            .speed_limit_bps
            .filter(|&l| l > 0)
            .map(|l| Arc::new(RateLimiter::new(Arc::new(AtomicU64::new(l)))));

        let worker_count = if task.supports_range && task.total_bytes.is_some() {
            task.connections.clamp(1, 32) as usize
        } else {
            1
        };

        // 3. Progress & SQLite WAL checkpoint reporter task (updates UI at ~5Hz, SQLite every ~750ms)
        let (reporter_stop_tx, mut reporter_stop_rx) = watch::channel(false);
        let rep_db = Arc::clone(&self.db);
        let rep_events = self.events_tx.clone();
        let rep_segments = Arc::clone(&segments_arc);
        let rep_speed = Arc::clone(&live_speed_bps);
        let rep_downloaded = Arc::clone(&live_downloaded);
        let rep_id = task.id.clone();
        let rep_total = task.total_bytes;

        let reporter_handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(200));
            let mut last_bytes = rep_downloaded.load(Ordering::Relaxed);
            let mut last_tick = Instant::now();
            let mut smoothed_speed: f64 = 0.0;
            let mut tick_count: u32 = 0;

            loop {
                tokio::select! {
                    _ = interval.tick() => {
                        let now = Instant::now();
                        let dt = now.duration_since(last_tick).as_secs_f64().max(0.05);
                        let segs_snapshot = rep_segments.lock().clone();
                        let current_bytes: u64 = segs_snapshot.iter().map(|s| s.downloaded_bytes).sum();
                        rep_downloaded.store(current_bytes, Ordering::Relaxed);

                        let delta = current_bytes.saturating_sub(last_bytes);
                        let instant_bps = (delta as f64) / dt;
                        smoothed_speed = if smoothed_speed == 0.0 {
                            instant_bps
                        } else {
                            smoothed_speed * 0.65 + instant_bps * 0.35
                        };
                        let speed_bps = smoothed_speed.round() as u64;
                        rep_speed.store(speed_bps, Ordering::Relaxed);

                        last_bytes = current_bytes;
                        last_tick = now;

                        let eta = rep_total.and_then(|t| {
                            if speed_bps > 0 && t > current_bytes {
                                Some((t - current_bytes) / speed_bps)
                            } else {
                                None
                            }
                        });

                        let _ = rep_events.send(EngineEvent::Progress(DownloadProgressUpdate {
                            id: rep_id.clone(),
                            status: DownloadStatus::Downloading,
                            downloaded_bytes: current_bytes,
                            total_bytes: rep_total,
                            speed_bps,
                            eta_seconds: eta,
                            segments: segs_snapshot.clone(),
                            error_message: None,
                        }));

                        tick_count += 1;
                        if tick_count % 4 == 0 {
                            let _ = rep_db.update_download_progress(
                                &rep_id,
                                DownloadStatus::Downloading,
                                current_bytes,
                                &segs_snapshot,
                                None,
                            );
                        }
                    }
                    _ = reporter_stop_rx.changed() => {
                        break;
                    }
                }
            }
        });

        // Build per-download proxied client if X-KeyFlow-Proxy was specified
        let effective_client = if let Some(proxy_url) = task.headers.get("X-KeyFlow-Proxy") {
            let proxy = reqwest::Proxy::all(proxy_url)
                .map_err(|e| EngineError::Other(format!("Invalid proxy URL: {}", e)))?;
            Client::builder()
                .user_agent(USER_AGENT_VALUE)
                .proxy(proxy)
                .connect_timeout(Duration::from_secs(20))
                .tcp_nodelay(true)
                .build()?
        } else {
            self.client.clone()
        };

        // 4. Spawn Work-Stealing Worker Pool
        let mut handles = Vec::with_capacity(worker_count);
        for _worker_idx in 0..worker_count {
            let client = effective_client.clone();
            let url = effective_url.clone();
            let headers = task_headers.clone();
            let file_ref = Arc::clone(&shared_file);
            let segs_ref = Arc::clone(&segments_arc);
            let worker_cancel = cancel_rx.clone();
            let supports_range = task.supports_range && task.total_bytes.is_some();
            let global_limiter = Arc::clone(&self.global_limiter);
            let local_limiter = task_limiter.clone();
            let min_split = self.min_split_bytes;

            handles.push(tokio::spawn(async move {
                worker_loop(
                    client,
                    url,
                    headers,
                    file_ref,
                    segs_ref,
                    worker_cancel,
                    supports_range,
                    global_limiter,
                    local_limiter,
                    min_split,
                )
                .await
            }));
        }

        let mut first_error: Option<EngineError> = None;
        for h in handles {
            match h.await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    if first_error.is_none() {
                        first_error = Some(e);
                    }
                }
                Err(join_err) => {
                    if first_error.is_none() {
                        first_error = Some(EngineError::Other(format!("Worker panicked: {}", join_err)));
                    }
                }
            }
        }

        let _ = reporter_stop_tx.send(true);
        let _ = reporter_handle.await;

        let final_segments = segments_arc.lock().clone();
        let total_downloaded: u64 = final_segments.iter().map(|s| s.downloaded_bytes).sum();
        live_downloaded.store(total_downloaded, Ordering::Relaxed);
        live_speed_bps.store(0, Ordering::Relaxed);

        if *cancel_rx.borrow() {
            // Clean pause: persist exact byte offsets to SQLite WAL
            let mut paused_segs = final_segments;
            for s in &mut paused_segs {
                if s.status == SegmentStatus::Active {
                    s.status = SegmentStatus::Pending;
                }
                s.speed_bps = 0;
            }
            self.db.update_download_progress(
                &task.id,
                DownloadStatus::Paused,
                total_downloaded,
                &paused_segs,
                None,
            )?;
            if let Ok(Some(updated)) = self.db.get_download(&task.id) {
                let _ = self.events_tx.send(EngineEvent::TaskUpdated(updated));
            }
            return Ok(());
        }

        if let Some(err) = first_error {
            self.db.update_download_progress(
                &task.id,
                DownloadStatus::Failed,
                total_downloaded,
                &final_segments,
                Some(&err.to_string()),
            )?;
            return Err(err);
        }

        // Flush OS file buffers
        shared_file.sync_data()?;

        // Auto-verify integrity if expected_hash was provided
        if task.expected_hash.is_some() {
            self.db.update_download_progress(
                &task.id,
                DownloadStatus::Verifying,
                total_downloaded,
                &final_segments,
                None,
            )?;
            if let Ok(Some(verifying_task)) = self.db.get_download(&task.id) {
                let _ = self.events_tx.send(EngineEvent::TaskUpdated(verifying_task));
            }
            if let Ok(report) = verify_file_hashes(&task.file_path, task.expected_hash.as_deref()).await {
                let _ = self.db.update_download_hashes(
                    &task.id,
                    &report.sha256,
                    &report.md5,
                    report.expected.as_deref(),
                    report.matched,
                );
            }
        }

        self.db.update_download_progress(
            &task.id,
            DownloadStatus::Completed,
            total_downloaded,
            &final_segments,
            None,
        )?;

        if let Ok(Some(done_task)) = self.db.get_download(&task.id) {
            let _ = self.events_tx.send(EngineEvent::TaskCompleted(done_task));
        }

        Ok(())
    }

    async fn probe_url(
        &self,
        url: &str,
        custom_headers: &HashMap<String, String>,
    ) -> EngineResult<ProbeInfo> {
        let headers = build_header_map(custom_headers);

        // Try HEAD first
        let head_resp = self.client.head(url).headers(headers.clone()).send().await;
        if let Ok(resp) = head_resp {
            if resp.status().is_success() {
                let final_url = resp.url().to_string();
                let total_bytes = resp
                    .headers()
                    .get(reqwest::header::CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok());
                let accept_ranges = resp
                    .headers()
                    .get(reqwest::header::ACCEPT_RANGES)
                    .and_then(|v| v.to_str().ok())
                    .map(|v| v.eq_ignore_ascii_case("bytes"))
                    .unwrap_or(false);
                let filename = extract_filename_from_headers(resp.headers())
                    .unwrap_or_else(|| infer_filename_from_url(resp.url()));
                let etag = header_str(resp.headers(), ETAG);
                let last_modified = header_str(resp.headers(), LAST_MODIFIED);
                let mime_type = header_str(resp.headers(), reqwest::header::CONTENT_TYPE);

                if total_bytes.is_some() {
                    return Ok(ProbeInfo {
                        final_url,
                        filename,
                        total_bytes,
                        supports_range: accept_ranges,
                        etag,
                        last_modified,
                        mime_type,
                    });
                }
            }
        }

        // Fallback: GET with Range: bytes=0-0
        let mut range_headers = headers;
        range_headers.insert(RANGE, HeaderValue::from_static("bytes=0-0"));
        let resp = self.client.get(url).headers(range_headers).send().await?;
        let status = resp.status();
        if !status.is_success() && status != StatusCode::PARTIAL_CONTENT {
            return Err(EngineError::HttpStatus(status.as_u16()));
        }

        let final_url = resp.url().to_string();
        let supports_range = status == StatusCode::PARTIAL_CONTENT;
        let total_bytes = if supports_range {
            parse_total_from_content_range(resp.headers())
        } else {
            resp.headers()
                .get(reqwest::header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
        };
        let filename = extract_filename_from_headers(resp.headers())
            .unwrap_or_else(|| infer_filename_from_url(resp.url()));
        let etag = header_str(resp.headers(), ETAG);
        let last_modified = header_str(resp.headers(), LAST_MODIFIED);
        let mime_type = header_str(resp.headers(), reqwest::header::CONTENT_TYPE);

        Ok(ProbeInfo {
            final_url,
            filename,
            total_bytes,
            supports_range,
            etag,
            last_modified,
            mime_type,
        })
    }
}

/// Core Work-Stealing Worker Loop:
/// Claims a pending segment or dynamically splits the largest remaining active segment in half.
#[allow(clippy::too_many_arguments)]
async fn worker_loop(
    client: Client,
    url: String,
    headers: HeaderMap,
    file: Arc<File>,
    segments: Arc<Mutex<Vec<SegmentState>>>,
    cancel_rx: watch::Receiver<bool>,
    supports_range: bool,
    global_limiter: Arc<RateLimiter>,
    local_limiter: Option<Arc<RateLimiter>>,
    min_split_bytes: u64,
) -> EngineResult<()> {
    loop {
        if *cancel_rx.borrow() {
            return Ok(());
        }

        let seg_idx = match claim_or_steal_segment(&segments, supports_range, min_split_bytes) {
            Some(idx) => idx,
            None => return Ok(()),
        };

        let mut attempt = 0u32;
        loop {
            if *cancel_rx.borrow() {
                return Ok(());
            }

            let res = download_segment(
                &client,
                &url,
                &headers,
                &file,
                &segments,
                seg_idx,
                &cancel_rx,
                supports_range,
                &global_limiter,
                local_limiter.as_deref(),
            )
            .await;

            match res {
                Ok(()) => break,
                Err(err) => {
                    attempt += 1;
                    let retryable = is_retryable_error(&err);
                    if !retryable || attempt > MAX_RETRIES || *cancel_rx.borrow() {
                        let mut guard = segments.lock();
                        if let Some(s) = guard.get_mut(seg_idx) {
                            s.status = SegmentStatus::Error;
                            s.speed_bps = 0;
                        }
                        return Err(err);
                    }
                    let backoff_ms = (250u64 * (1u64 << attempt.min(5))).min(10_000);
                    tracing::warn!(
                        segment = seg_idx,
                        attempt,
                        backoff_ms,
                        error = %err,
                        "Retrying segment with exponential backoff"
                    );
                    tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
                }
            }
        }
    }
}

/// Atomically claims the next `Pending` segment, or steals half of the largest remaining `Active` segment.
fn claim_or_steal_segment(
    segments: &Arc<Mutex<Vec<SegmentState>>>,
    supports_range: bool,
    min_split_bytes: u64,
) -> Option<usize> {
    let mut guard = segments.lock();

    // 1. Prefer any Pending segment first
    if let Some((idx, seg)) = guard
        .iter_mut()
        .enumerate()
        .find(|(_, s)| s.status == SegmentStatus::Pending)
    {
        seg.status = SegmentStatus::Active;
        return Some(idx);
    }

    if !supports_range {
        return None;
    }

    // 2. Work-stealing: find the Active segment with the largest remaining bytes >= 2 * min_split_bytes
    let mut best_idx: Option<usize> = None;
    let mut best_remaining: u64 = 0;
    for (idx, seg) in guard.iter().enumerate() {
        if seg.status == SegmentStatus::Active {
            let rem = seg.remaining_bytes();
            if rem >= min_split_bytes.saturating_mul(2) && rem > best_remaining {
                best_remaining = rem;
                best_idx = Some(idx);
            }
        }
    }

    if let Some(victim_idx) = best_idx {
        let download_id = guard[victim_idx].download_id.clone();
        let current_offset = guard[victim_idx].current_offset();
        let old_end = guard[victim_idx].end_byte;
        let half = (old_end - current_offset) / 2;
        let new_victim_end = current_offset + half;
        let stolen_start = new_victim_end + 1;

        if stolen_start <= old_end {
            guard[victim_idx].end_byte = new_victim_end;
            let new_index = guard.len() as u32;
            guard.push(SegmentState {
                id: 0,
                download_id,
                index: new_index,
                start_byte: stolen_start,
                end_byte: old_end,
                downloaded_bytes: 0,
                status: SegmentStatus::Active,
                speed_bps: 0,
            });
            return Some(guard.len() - 1);
        }
    }

    None
}

#[allow(clippy::too_many_arguments)]
async fn download_segment(
    client: &Client,
    url: &str,
    base_headers: &HeaderMap,
    file: &Arc<File>,
    segments: &Arc<Mutex<Vec<SegmentState>>>,
    seg_idx: usize,
    cancel_rx: &watch::Receiver<bool>,
    supports_range: bool,
    global_limiter: &RateLimiter,
    local_limiter: Option<&RateLimiter>,
) -> EngineResult<()> {
    let (req_start, req_end) = {
        let guard = segments.lock();
        let seg = &guard[seg_idx];
        let start = seg.current_offset();
        let end = seg.end_byte;
        if supports_range && start > end {
            return Ok(());
        }
        (start, end)
    };

    let mut req_headers = base_headers.clone();
    if supports_range {
        let range_val = format!("bytes={}-{}", req_start, req_end);
        req_headers.insert(
            RANGE,
            HeaderValue::from_str(&range_val).map_err(|e| EngineError::Other(e.to_string()))?,
        );
    }

    let resp = client.get(url).headers(req_headers).send().await?;
    let status = resp.status();
    if !status.is_success() && status != StatusCode::PARTIAL_CONTENT {
        return Err(EngineError::HttpStatus(status.as_u16()));
    }

    let mut stream = resp.bytes_stream();
    let mut ram_buf: Vec<u8> = Vec::with_capacity(RAM_BUFFER_BYTES);
    let mut write_offset = req_start;
    let mut speed_window_start = Instant::now();
    let mut speed_window_bytes: u64 = 0;

    while let Some(chunk_res) = stream.next().await {
        if *cancel_rx.borrow() {
            flush_ram_buffer(file, write_offset, &mut ram_buf)?;
            return Ok(());
        }

        let chunk = chunk_res?;
        if chunk.is_empty() {
            continue;
        }

        global_limiter.consume(chunk.len()).await;
        if let Some(lim) = local_limiter {
            lim.consume(chunk.len()).await;
        }

        // Respect dynamic work-stealing: check if our `end_byte` was shrunk by a faster worker,
        // and immediately advance `downloaded_bytes` under the same lock so no other worker can
        // steal bytes already buffered in `ram_buf`.
        let (allowed_len, hit_end) = {
            let mut guard = segments.lock();
            let seg = &mut guard[seg_idx];
            if supports_range {
                let current_pos = write_offset + ram_buf.len() as u64;
                if current_pos > seg.end_byte {
                    (0usize, true)
                } else {
                    let max_allowed = (seg.end_byte - current_pos + 1) as usize;
                    let take = chunk.len().min(max_allowed);
                    seg.downloaded_bytes = (current_pos + take as u64).saturating_sub(seg.start_byte);
                    (take, chunk.len() >= max_allowed)
                }
            } else {
                let current_pos = write_offset + ram_buf.len() as u64;
                seg.downloaded_bytes = (current_pos + chunk.len() as u64).saturating_sub(seg.start_byte);
                (chunk.len(), false)
            }
        };

        if allowed_len > 0 {
            ram_buf.extend_from_slice(&chunk[..allowed_len]);
            speed_window_bytes += allowed_len as u64;

            if ram_buf.len() >= RAM_BUFFER_BYTES {
                let flushed = ram_buf.len() as u64;
                flush_ram_buffer(file, write_offset, &mut ram_buf)?;
                write_offset += flushed;

                let elapsed = speed_window_start.elapsed().as_secs_f64();
                if elapsed >= 0.25 {
                    let mut guard = segments.lock();
                    if let Some(seg) = guard.get_mut(seg_idx) {
                        seg.speed_bps = ((speed_window_bytes as f64) / elapsed) as u64;
                    }
                    speed_window_bytes = 0;
                    speed_window_start = Instant::now();
                }
            }
        }

        if hit_end {
            break;
        }
    }

    // Flush any remaining buffered bytes
    if !ram_buf.is_empty() {
        let flushed = ram_buf.len() as u64;
        flush_ram_buffer(file, write_offset, &mut ram_buf)?;
        write_offset += flushed;
    }

    let mut guard = segments.lock();
    if let Some(seg) = guard.get_mut(seg_idx) {
        seg.downloaded_bytes = write_offset.saturating_sub(seg.start_byte);
        seg.speed_bps = 0;
        if !supports_range || seg.current_offset() > seg.end_byte {
            seg.status = SegmentStatus::Completed;
            if !supports_range {
                seg.end_byte = seg.start_byte + seg.downloaded_bytes.saturating_sub(1);
            }
        }
    }

    Ok(())
}

fn flush_ram_buffer(file: &File, offset: u64, buf: &mut Vec<u8>) -> std::io::Result<()> {
    if buf.is_empty() {
        return Ok(());
    }
    write_all_at(file, buf, offset)?;
    buf.clear();
    Ok(())
}

#[cfg(windows)]
fn write_all_at(file: &File, mut buf: &[u8], mut offset: u64) -> std::io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        let n = file.seek_write(buf, offset)?;
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WriteZero,
                "failed to write whole buffer",
            ));
        }
        buf = &buf[n..];
        offset += n as u64;
    }
    Ok(())
}

#[cfg(unix)]
fn write_all_at(file: &File, mut buf: &[u8], mut offset: u64) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt;
    while !buf.is_empty() {
        let n = file.write_at(buf, offset)?;
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WriteZero,
                "failed to write whole buffer",
            ));
        }
        buf = &buf[n..];
        offset += n as u64;
    }
    Ok(())
}

fn compute_initial_segment_count(total: u64, requested: u32, min_split_bytes: u64) -> u32 {
    let max_by_size = (total / min_split_bytes.max(1)).max(1) as u32;
    requested.clamp(1, 32).min(max_by_size)
}

fn build_initial_segments(download_id: &str, total: u64, count: u32) -> Vec<SegmentState> {
    let count = count.max(1) as u64;
    let base_len = total / count;
    let remainder = total % count;
    let mut segs = Vec::with_capacity(count as usize);
    let mut cursor = 0u64;

    for i in 0..count {
        let len = base_len + if i < remainder { 1 } else { 0 };
        let end = cursor + len - 1;
        segs.push(SegmentState {
            id: 0,
            download_id: download_id.to_string(),
            index: i as u32,
            start_byte: cursor,
            end_byte: end,
            downloaded_bytes: 0,
            status: SegmentStatus::Pending,
            speed_bps: 0,
        });
        cursor = end + 1;
    }
    segs
}

fn is_retryable_error(err: &EngineError) -> bool {
    match err {
        EngineError::Http(e) => e.is_timeout() || e.is_connect() || e.is_body() || e.is_request(),
        EngineError::HttpStatus(code) => matches!(code, 408 | 429 | 500 | 502 | 503 | 504),
        EngineError::Io(_) => true,
        _ => false,
    }
}

fn build_header_map(custom: &HashMap<String, String>) -> HeaderMap {
    let mut map = HeaderMap::new();
    map.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_VALUE));
    for (k, v) in custom {
        if k.eq_ignore_ascii_case("X-KeyFlow-Proxy") {
            continue;
        }
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(k.as_bytes()),
            HeaderValue::from_str(v),
        ) {
            map.insert(name, val);
        }
    }
    map
}

fn header_str(headers: &HeaderMap, name: HeaderName) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

fn parse_total_from_content_range(headers: &HeaderMap) -> Option<u64> {
    let val = headers.get(CONTENT_RANGE)?.to_str().ok()?;
    let slash = val.rfind('/')?;
    val[slash + 1..].trim().parse::<u64>().ok()
}

fn extract_filename_from_headers(headers: &HeaderMap) -> Option<String> {
    let val = headers.get(CONTENT_DISPOSITION)?.to_str().ok()?;
    if let Some(pos) = val.find("filename*=") {
        let rest = &val[pos + 10..];
        let raw = rest.split(';').next().unwrap_or(rest).trim().trim_matches('"');
        if let Some(idx) = raw.rfind("''") {
            return Some(raw[idx + 2..].to_string());
        }
        return Some(raw.to_string());
    }
    if let Some(pos) = val.find("filename=") {
        let rest = &val[pos + 9..];
        let raw = rest.split(';').next().unwrap_or(rest).trim().trim_matches('"');
        if !raw.is_empty() {
            return Some(raw.to_string());
        }
    }
    None
}

fn infer_filename_from_url(url: &Url) -> String {
    url.path_segments()
        .and_then(|mut s| s.next_back())
        .filter(|s| !s.is_empty())
        .unwrap_or("download.bin")
        .to_string()
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "download.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

fn unique_file_path(dir: &Path, filename: &str) -> PathBuf {
    let candidate = dir.join(filename);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{}", e))
        .unwrap_or_default();

    for i in 1..10_000 {
        let next = dir.join(format!("{} ({}){}", stem, i, ext));
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{}_{}{}", stem, Uuid::new_v4(), ext))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use tempfile::tempdir;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Spins up a real local HTTP/1.1 server supporting HEAD + Range requests,
    /// with a deliberate delay on byte range 0.. to trigger work-stealing from faster workers!
    async fn spawn_test_http_server(payload: Arc<Vec<u8>>, throttle_first_chunk: bool) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let data = Arc::clone(&payload);
                tokio::spawn(async move {
                    let mut req_buf = vec![0u8; 4096];
                    let Ok(n) = socket.read(&mut req_buf).await else {
                        return;
                    };
                    let req_str = String::from_utf8_lossy(&req_buf[..n]);
                    let first_line = req_str.lines().next().unwrap_or("");
                    let is_head = first_line.starts_with("HEAD");

                    let mut range: Option<(usize, usize)> = None;
                    for line in req_str.lines() {
                        if let Some(v) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                            let parts: Vec<&str> = v.trim().split('-').collect();
                            if parts.len() == 2 {
                                if let (Ok(s), Ok(e)) = (parts[0].parse::<usize>(), parts[1].parse::<usize>()) {
                                    range = Some((s, e.min(data.len().saturating_sub(1))));
                                }
                            }
                        }
                    }

                    if is_head {
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nContent-Disposition: attachment; filename=\"keyflow_payload.bin\"\r\nConnection: close\r\n\r\n",
                            data.len()
                        );
                        let _ = socket.write_all(resp.as_bytes()).await;
                        return;
                    }

                    if let Some((start, end)) = range {
                        let slice = &data[start..=end];
                        let header = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {}-{}/{}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                            slice.len(),
                            start,
                            end,
                            data.len()
                        );
                        let _ = socket.write_all(header.as_bytes()).await;

                        // Artificially slow down the very first segment so faster workers steal its tail!
                        if throttle_first_chunk && start == 0 {
                            for chunk in slice.chunks(8192) {
                                if socket.write_all(chunk).await.is_err() {
                                    return;
                                }
                                tokio::time::sleep(Duration::from_millis(8)).await;
                            }
                        } else {
                            let _ = socket.write_all(slice).await;
                        }
                    } else {
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                            data.len()
                        );
                        let _ = socket.write_all(header.as_bytes()).await;
                        let _ = socket.write_all(&data).await;
                    }
                });
            }
        });

        format!("http://127.0.0.1:{}/keyflow_payload.bin", addr.port())
    }

    #[tokio::test]
    async fn test_work_stealing_multi_segment_download_and_sha256() {
        let dir = tempdir().unwrap();
        let db = Arc::new(Database::open(dir.path().join("test.db")).unwrap());
        let engine = Arc::new(DownloadEngine::new(db).unwrap().with_min_split_bytes(32 * 1024));

        // 1 MB deterministic payload
        let payload: Vec<u8> = (0..(1024 * 1024)).map(|i| ((i * 31 + 17) % 251) as u8).collect();
        let expected_sha256 = hex::encode(Sha256::digest(&payload));

        let url = spawn_test_http_server(Arc::new(payload.clone()), true).await;

        let mut events = engine.subscribe();
        let task = engine
            .add_download(AddDownloadRequest {
                url,
                filename: None,
                save_dir: Some(dir.path().to_string_lossy().to_string()),
                connections: Some(4),
                headers: None,
                speed_limit_bps: None,
                expected_hash: Some(expected_sha256.clone()),
                queue_name: None,
                scheduled_at: None,
                start_immediately: Some(true),
                conflict_policy: None,
                proxy_url: None,
            })
            .await
            .unwrap();

        let completed = tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                match events.recv().await {
                    Ok(EngineEvent::TaskCompleted(t)) if t.id == task.id => return t,
                    Ok(EngineEvent::TaskFailed { id, error }) if id == task.id => {
                        panic!("Download failed: {}", error);
                    }
                    _ => {}
                }
            }
        })
        .await
        .expect("timed out waiting for download completion");

        assert_eq!(completed.status, DownloadStatus::Completed);
        assert_eq!(completed.downloaded_bytes, payload.len() as u64);
        assert_eq!(completed.hash_verified, Some(true));
        assert_eq!(completed.computed_sha256.as_deref(), Some(expected_sha256.as_str()));
        // Work-stealing should have created > 4 segments because segment 0 was throttled!
        assert!(
            completed.segments.len() > 4,
            "Expected work-stealing to split slow segment into >4 segments, got {}",
            completed.segments.len()
        );

        let disk_bytes = std::fs::read(&completed.file_path).unwrap();
        assert_eq!(disk_bytes, payload);
    }
}
