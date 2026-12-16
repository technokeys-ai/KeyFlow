use crate::models::{
    AppSettings, DownloadCategory, DownloadStatus, DownloadTask, QueueConfig, SegmentState,
    SegmentStatus, SpeedTestResult,
};
use chrono::{DateTime, Utc};
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type DbResult<T> = Result<T, DbError>;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open<P: AsRef<Path>>(path: P) -> DbResult<Self> {
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> DbResult<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> DbResult<()> {
        let conn = self.conn.lock();
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;

            CREATE TABLE IF NOT EXISTS downloads (
                id TEXT PRIMARY KEY,
                url TEXT NOT NULL,
                final_url TEXT,
                filename TEXT NOT NULL,
                save_dir TEXT NOT NULL,
                file_path TEXT NOT NULL,
                category TEXT NOT NULL,
                status TEXT NOT NULL,
                total_bytes INTEGER,
                downloaded_bytes INTEGER NOT NULL DEFAULT 0,
                connections INTEGER NOT NULL DEFAULT 16,
                supports_range INTEGER NOT NULL DEFAULT 0,
                etag TEXT,
                last_modified TEXT,
                mime_type TEXT,
                headers_json TEXT NOT NULL DEFAULT '{}',
                speed_limit_bps INTEGER,
                expected_hash TEXT,
                computed_sha256 TEXT,
                computed_md5 TEXT,
                hash_verified INTEGER,
                error_message TEXT,
                queue_name TEXT NOT NULL DEFAULT 'Main Queue',
                queue_position INTEGER NOT NULL DEFAULT 0,
                scheduled_at TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                completed_at TEXT
            );

            CREATE TABLE IF NOT EXISTS queues (
                name TEXT PRIMARY KEY,
                max_concurrent INTEGER NOT NULL DEFAULT 2,
                schedule_enabled INTEGER NOT NULL DEFAULT 0,
                start_time TEXT,
                stop_time TEXT,
                auto_shutdown INTEGER NOT NULL DEFAULT 0,
                completion_action TEXT NOT NULL DEFAULT 'none',
                custom_command TEXT
            );

            INSERT OR IGNORE INTO queues (name, max_concurrent, schedule_enabled)
            VALUES ('Main Queue', 4, 0), ('Download Later', 2, 0);

            CREATE TABLE IF NOT EXISTS segments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                download_id TEXT NOT NULL,
                seg_index INTEGER NOT NULL,
                start_byte INTEGER NOT NULL,
                end_byte INTEGER NOT NULL,
                downloaded_bytes INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL,
                FOREIGN KEY(download_id) REFERENCES downloads(id) ON DELETE CASCADE,
                UNIQUE(download_id, seg_index)
            );

            CREATE INDEX IF NOT EXISTS idx_segments_download_id ON segments(download_id);

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS speed_tests (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                download_mbps REAL NOT NULL,
                upload_mbps REAL NOT NULL,
                ping_ms REAL NOT NULL,
                jitter_ms REAL NOT NULL,
                server_name TEXT NOT NULL,
                recommended_cap_bps INTEGER NOT NULL,
                tested_at TEXT NOT NULL
            );
            ",
        )?;
        // Safe migrations for existing databases
        let _ = conn.execute(
            "ALTER TABLE downloads ADD COLUMN queue_position INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute("ALTER TABLE downloads ADD COLUMN scheduled_at TEXT", []);
        let _ = conn.execute(
            "ALTER TABLE queues ADD COLUMN completion_action TEXT NOT NULL DEFAULT 'none'",
            [],
        );
        let _ = conn.execute("ALTER TABLE queues ADD COLUMN custom_command TEXT", []);
        Ok(())
    }

    pub fn journal_mode(&self) -> DbResult<String> {
        let conn = self.conn.lock();
        let mode: String = conn.query_row("PRAGMA journal_mode;", [], |r| r.get(0))?;
        Ok(mode)
    }

    pub fn upsert_download(&self, task: &DownloadTask) -> DbResult<()> {
        let conn = self.conn.lock();
        let headers_json = serde_json::to_string(&task.headers)?;
        conn.execute(
            "
            INSERT INTO downloads (
                id, url, final_url, filename, save_dir, file_path, category, status,
                total_bytes, downloaded_bytes, connections, supports_range, etag,
                last_modified, mime_type, headers_json, speed_limit_bps, expected_hash,
                computed_sha256, computed_md5, hash_verified, error_message, queue_name,
                queue_position, scheduled_at, created_at, updated_at, completed_at
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, ?12, ?13,
                ?14, ?15, ?16, ?17, ?18,
                ?19, ?20, ?21, ?22, ?23,
                ?24, ?25, ?26, ?27, ?28
            )
            ON CONFLICT(id) DO UPDATE SET
                url = excluded.url,
                final_url = excluded.final_url,
                filename = excluded.filename,
                save_dir = excluded.save_dir,
                file_path = excluded.file_path,
                category = excluded.category,
                status = excluded.status,
                total_bytes = excluded.total_bytes,
                downloaded_bytes = excluded.downloaded_bytes,
                connections = excluded.connections,
                supports_range = excluded.supports_range,
                etag = excluded.etag,
                last_modified = excluded.last_modified,
                mime_type = excluded.mime_type,
                headers_json = excluded.headers_json,
                speed_limit_bps = excluded.speed_limit_bps,
                expected_hash = excluded.expected_hash,
                computed_sha256 = excluded.computed_sha256,
                computed_md5 = excluded.computed_md5,
                hash_verified = excluded.hash_verified,
                error_message = excluded.error_message,
                queue_name = excluded.queue_name,
                queue_position = excluded.queue_position,
                scheduled_at = excluded.scheduled_at,
                updated_at = excluded.updated_at,
                completed_at = excluded.completed_at
            ",
            params![
                task.id,
                task.url,
                task.final_url,
                task.filename,
                task.save_dir,
                task.file_path,
                task.category.as_str(),
                task.status.as_str(),
                task.total_bytes.map(|v| v as i64),
                task.downloaded_bytes as i64,
                task.connections as i64,
                if task.supports_range { 1i64 } else { 0i64 },
                task.etag,
                task.last_modified,
                task.mime_type,
                headers_json,
                task.speed_limit_bps.map(|v| v as i64),
                task.expected_hash,
                task.computed_sha256,
                task.computed_md5,
                task.hash_verified.map(|b| if b { 1i64 } else { 0i64 }),
                task.error_message,
                task.queue_name,
                task.queue_position,
                task.scheduled_at.map(|d| d.to_rfc3339()),
                task.created_at.to_rfc3339(),
                task.updated_at.to_rfc3339(),
                task.completed_at.map(|d| d.to_rfc3339()),
            ],
        )?;
        Ok(())
    }

    pub fn save_segments(&self, download_id: &str, segments: &[SegmentState]) -> DbResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM segments WHERE download_id = ?1",
            params![download_id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO segments (download_id, seg_index, start_byte, end_byte, downloaded_bytes, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for seg in segments {
                stmt.execute(params![
                    download_id,
                    seg.index as i64,
                    seg.start_byte as i64,
                    seg.end_byte as i64,
                    seg.downloaded_bytes as i64,
                    seg.status.as_str(),
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_download_progress(
        &self,
        download_id: &str,
        status: DownloadStatus,
        downloaded_bytes: u64,
        segments: &[SegmentState],
        error_message: Option<&str>,
    ) -> DbResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let now = Utc::now().to_rfc3339();
        let completed_at = if status == DownloadStatus::Completed {
            Some(now.clone())
        } else {
            None
        };
        tx.execute(
            "UPDATE downloads
             SET status = ?2,
                 downloaded_bytes = ?3,
                 error_message = ?4,
                 updated_at = ?5,
                 completed_at = COALESCE(?6, completed_at)
             WHERE id = ?1",
            params![
                download_id,
                status.as_str(),
                downloaded_bytes as i64,
                error_message,
                now,
                completed_at,
            ],
        )?;

        tx.execute(
            "DELETE FROM segments WHERE download_id = ?1",
            params![download_id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO segments (download_id, seg_index, start_byte, end_byte, downloaded_bytes, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for seg in segments {
                stmt.execute(params![
                    download_id,
                    seg.index as i64,
                    seg.start_byte as i64,
                    seg.end_byte as i64,
                    seg.downloaded_bytes as i64,
                    seg.status.as_str(),
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_download_url(&self, download_id: &str, new_url: &str) -> DbResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE downloads SET url = ?2, final_url = NULL, error_message = NULL, updated_at = ?3 WHERE id = ?1",
            params![download_id, new_url, Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    pub fn update_download_hashes(
        &self,
        download_id: &str,
        sha256: &str,
        md5: &str,
        expected_hash: Option<&str>,
        verified: Option<bool>,
    ) -> DbResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE downloads
             SET computed_sha256 = ?2,
                 computed_md5 = ?3,
                 expected_hash = COALESCE(?4, expected_hash),
                 hash_verified = ?5,
                 updated_at = ?6
             WHERE id = ?1",
            params![
                download_id,
                sha256,
                md5,
                expected_hash,
                verified.map(|b| if b { 1i64 } else { 0i64 }),
                Utc::now().to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn get_download(&self, id: &str) -> DbResult<Option<DownloadTask>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, url, final_url, filename, save_dir, file_path, category, status,
                    total_bytes, downloaded_bytes, connections, supports_range, etag,
                    last_modified, mime_type, headers_json, speed_limit_bps, expected_hash,
                    computed_sha256, computed_md5, hash_verified, error_message, queue_name,
                    queue_position, scheduled_at, created_at, updated_at, completed_at
             FROM downloads WHERE id = ?1",
        )?;

        let task = stmt
            .query_row(params![id], |row| Self::row_to_task(row))
            .optional()?;

        if let Some(mut t) = task {
            t.segments = Self::load_segments_locked(&conn, &t.id)?;
            Ok(Some(t))
        } else {
            Ok(None)
        }
    }

    pub fn list_downloads(&self) -> DbResult<Vec<DownloadTask>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, url, final_url, filename, save_dir, file_path, category, status,
                    total_bytes, downloaded_bytes, connections, supports_range, etag,
                    last_modified, mime_type, headers_json, speed_limit_bps, expected_hash,
                    computed_sha256, computed_md5, hash_verified, error_message, queue_name,
                    queue_position, scheduled_at, created_at, updated_at, completed_at
             FROM downloads ORDER BY queue_position ASC, created_at DESC",
        )?;

        let mut tasks = Vec::new();
        let rows = stmt.query_map([], |row| Self::row_to_task(row))?;
        for r in rows {
            tasks.push(r?);
        }
        for t in &mut tasks {
            t.segments = Self::load_segments_locked(&conn, &t.id)?;
        }
        Ok(tasks)
    }

    pub fn delete_download(&self, id: &str) -> DbResult<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM downloads WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// On startup, any task left in `Downloading` or `Probing` from an unexpected crash
    /// is safely transitioned to `Paused` so the user can resume cleanly from exact byte offsets.
    pub fn recover_interrupted_downloads(&self) -> DbResult<usize> {
        let conn = self.conn.lock();
        let count = conn.execute(
            "UPDATE downloads SET status = 'paused', updated_at = ?1 WHERE status IN ('downloading', 'probing')",
            params![Utc::now().to_rfc3339()],
        )?;
        conn.execute(
            "UPDATE segments SET status = 'pending' WHERE status = 'active'",
            [],
        )?;
        Ok(count)
    }

    pub fn load_settings(&self) -> DbResult<AppSettings> {
        let conn = self.conn.lock();
        let json_str: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()?;

        match json_str {
            Some(s) => Ok(serde_json::from_str(&s).unwrap_or_default()),
            None => {
                // First run: apply preferences chosen in KeyFlow Setup installer if present!
                let mut defaults = AppSettings::default();
                let mut candidates = Vec::new();
                if let Ok(exe) = std::env::current_exe() {
                    if let Some(dir) = exe.parent() {
                        candidates.push(dir.join("installer_prefs.json"));
                    }
                }
                if let Some(local) = dirs::data_local_dir() {
                    candidates.push(local.join("KeyFlow").join("installer_prefs.json"));
                }
                for path in candidates {
                    if let Ok(raw) = std::fs::read_to_string(&path) {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                            if let Some(lang) = val.get("language").and_then(|v| v.as_str()) {
                                defaults.language = lang.to_string();
                            }
                            if let Some(w) = val.get("widgetEnabled").and_then(|v| v.as_bool()) {
                                defaults.widget_enabled = w;
                            }
                            if let Some(sc) = val.get("smartCategoryFolders").and_then(|v| v.as_bool()) {
                                defaults.smart_category_folders = sc;
                            }
                        }
                        break;
                    }
                }
                Ok(defaults)
            }
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> DbResult<()> {
        let conn = self.conn.lock();
        let json_str = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT INTO settings (key, value_json) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![json_str],
        )?;
        Ok(())
    }

    pub fn save_speed_test(&self, result: &SpeedTestResult) -> DbResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO speed_tests (download_mbps, upload_mbps, ping_ms, jitter_ms, server_name, recommended_cap_bps, tested_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                result.download_mbps,
                result.upload_mbps,
                result.ping_ms,
                result.jitter_ms,
                result.server_name,
                result.recommended_cap_bps as i64,
                result.tested_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn list_queues(&self) -> DbResult<Vec<QueueConfig>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT name, max_concurrent, schedule_enabled, start_time, stop_time, auto_shutdown, completion_action, custom_command
             FROM queues ORDER BY CASE name WHEN 'Main Queue' THEN 0 WHEN 'Download Later' THEN 1 ELSE 2 END, name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(QueueConfig {
                name: r.get(0)?,
                max_concurrent: r.get::<_, i64>(1)? as u32,
                schedule_enabled: r.get::<_, i64>(2)? != 0,
                start_time: r.get(3)?,
                stop_time: r.get(4)?,
                auto_shutdown: r.get::<_, i64>(5)? != 0,
                completion_action: r.get::<_, Option<String>>(6)?.unwrap_or_else(|| "none".into()),
                custom_command: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn upsert_queue(&self, q: &QueueConfig) -> DbResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO queues (name, max_concurrent, schedule_enabled, start_time, stop_time, auto_shutdown, completion_action, custom_command)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(name) DO UPDATE SET
                max_concurrent = excluded.max_concurrent,
                schedule_enabled = excluded.schedule_enabled,
                start_time = excluded.start_time,
                stop_time = excluded.stop_time,
                auto_shutdown = excluded.auto_shutdown,
                completion_action = excluded.completion_action,
                custom_command = excluded.custom_command",
            params![
                q.name,
                q.max_concurrent.clamp(1, 16) as i64,
                if q.schedule_enabled { 1i64 } else { 0i64 },
                q.start_time,
                q.stop_time,
                if q.auto_shutdown { 1i64 } else { 0i64 },
                q.completion_action,
                q.custom_command,
            ],
        )?;
        Ok(())
    }

    pub fn delete_queue(&self, name: &str) -> DbResult<()> {
        if name == "Main Queue" || name == "Download Later" {
            return Ok(());
        }
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE downloads SET queue_name = 'Main Queue' WHERE queue_name = ?1",
            params![name],
        )?;
        conn.execute("DELETE FROM queues WHERE name = ?1", params![name])?;
        Ok(())
    }

    pub fn move_download_in_queue(&self, id: &str, delta: i64) -> DbResult<()> {
        let conn = self.conn.lock();
        let queue_name: Option<String> = conn
            .query_row(
                "SELECT queue_name FROM downloads WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(qname) = queue_name else {
            return Ok(());
        };
        let mut stmt = conn.prepare(
            "SELECT id FROM downloads WHERE queue_name = ?1 ORDER BY queue_position ASC, created_at DESC",
        )?;
        let mut ids: Vec<String> = stmt
            .query_map(params![qname], |r| r.get(0))?
            .filter_map(|r| r.ok())
            .collect();
        if let Some(pos) = ids.iter().position(|x| x == id) {
            let target = (pos as i64 + delta).clamp(0, (ids.len() as i64 - 1).max(0)) as usize;
            if target != pos {
                let item = ids.remove(pos);
                ids.insert(target, item);
                for (idx, item_id) in ids.iter().enumerate() {
                    conn.execute(
                        "UPDATE downloads SET queue_position = ?2 WHERE id = ?1",
                        params![item_id, idx as i64],
                    )?;
                }
            }
        }
        Ok(())
    }

    pub fn list_speed_tests(&self, limit: usize) -> DbResult<Vec<SpeedTestResult>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT download_mbps, upload_mbps, ping_ms, jitter_ms, server_name, recommended_cap_bps, tested_at
             FROM speed_tests ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            let tested_at_str: String = r.get(6)?;
            let tested_at = DateTime::parse_from_rfc3339(&tested_at_str)
                .map(|d| d.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());
            Ok(SpeedTestResult {
                download_mbps: r.get(0)?,
                upload_mbps: r.get(1)?,
                ping_ms: r.get(2)?,
                jitter_ms: r.get(3)?,
                server_name: r.get(4)?,
                recommended_cap_bps: r.get::<_, i64>(5)? as u64,
                tested_at,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    fn load_segments_locked(conn: &Connection, download_id: &str) -> DbResult<Vec<SegmentState>> {
        let mut stmt = conn.prepare(
            "SELECT id, download_id, seg_index, start_byte, end_byte, downloaded_bytes, status
             FROM segments WHERE download_id = ?1 ORDER BY seg_index ASC",
        )?;
        let rows = stmt.query_map(params![download_id], |r| {
            Ok(SegmentState {
                id: r.get(0)?,
                download_id: r.get(1)?,
                index: r.get::<_, i64>(2)? as u32,
                start_byte: r.get::<_, i64>(3)? as u64,
                end_byte: r.get::<_, i64>(4)? as u64,
                downloaded_bytes: r.get::<_, i64>(5)? as u64,
                status: SegmentStatus::from_str_lossy(&r.get::<_, String>(6)?),
                speed_bps: 0,
            })
        })?;
        let mut segs = Vec::new();
        for r in rows {
            segs.push(r?);
        }
        Ok(segs)
    }

    fn row_to_task(row: &rusqlite::Row<'_>) -> rusqlite::Result<DownloadTask> {
        let headers_json: String = row.get(15)?;
        let headers: HashMap<String, String> =
            serde_json::from_str(&headers_json).unwrap_or_default();
        let queue_position: i64 = row.get(23)?;
        let scheduled_str: Option<String> = row.get(24)?;
        let created_str: String = row.get(25)?;
        let updated_str: String = row.get(26)?;
        let completed_str: Option<String> = row.get(27)?;

        let status = DownloadStatus::from_str_lossy(&row.get::<_, String>(7)?);
        let file_path: String = row.get(5)?;
        let file_missing = status == DownloadStatus::Completed && !Path::new(&file_path).exists();

        Ok(DownloadTask {
            id: row.get(0)?,
            url: row.get(1)?,
            final_url: row.get(2)?,
            filename: row.get(3)?,
            save_dir: row.get(4)?,
            file_path,
            category: DownloadCategory::from_str_lossy(&row.get::<_, String>(6)?),
            status,
            total_bytes: row.get::<_, Option<i64>>(8)?.map(|v| v as u64),
            downloaded_bytes: row.get::<_, i64>(9)? as u64,
            speed_bps: 0,
            eta_seconds: None,
            connections: row.get::<_, i64>(10)? as u32,
            supports_range: row.get::<_, i64>(11)? != 0,
            etag: row.get(12)?,
            last_modified: row.get(13)?,
            mime_type: row.get(14)?,
            headers,
            speed_limit_bps: row.get::<_, Option<i64>>(16)?.map(|v| v as u64),
            expected_hash: row.get(17)?,
            computed_sha256: row.get(18)?,
            computed_md5: row.get(19)?,
            hash_verified: row.get::<_, Option<i64>>(20)?.map(|v| v != 0),
            error_message: row.get(21)?,
            queue_name: row.get(22)?,
            queue_position,
            scheduled_at: scheduled_str.and_then(|s| {
                DateTime::parse_from_rfc3339(&s)
                    .ok()
                    .map(|d| d.with_timezone(&Utc))
            }),
            created_at: DateTime::parse_from_rfc3339(&created_str)
                .map(|d| d.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now()),
            updated_at: DateTime::parse_from_rfc3339(&updated_str)
                .map(|d| d.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now()),
            completed_at: completed_str.and_then(|s| {
                DateTime::parse_from_rfc3339(&s)
                    .ok()
                    .map(|d| d.with_timezone(&Utc))
            }),
            file_missing,
            segments: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_wal_mode_and_crash_recovery() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("keyflow_test.db");
        let db = Database::open(&db_path).unwrap();

        let mode = db.journal_mode().unwrap();
        assert_eq!(mode.to_ascii_lowercase(), "wal");

        let now = Utc::now();
        let task = DownloadTask {
            id: "dl-1".into(),
            url: "https://example.com/archive.zip".into(),
            final_url: None,
            filename: "archive.zip".into(),
            save_dir: dir.path().to_string_lossy().to_string(),
            file_path: dir.path().join("archive.zip").to_string_lossy().to_string(),
            category: DownloadCategory::Archives,
            status: DownloadStatus::Downloading,
            total_bytes: Some(1000),
            downloaded_bytes: 250,
            speed_bps: 0,
            eta_seconds: None,
            connections: 8,
            supports_range: true,
            etag: Some("\"abc\"".into()),
            last_modified: None,
            mime_type: Some("application/zip".into()),
            headers: HashMap::new(),
            speed_limit_bps: None,
            expected_hash: None,
            computed_sha256: None,
            computed_md5: None,
            hash_verified: None,
            error_message: None,
            queue_name: "Main Queue".into(),
            queue_position: 0,
            scheduled_at: None,
            created_at: now,
            updated_at: now,
            completed_at: None,
            file_missing: false,
            segments: vec![],
        };
        db.upsert_download(&task).unwrap();
        db.save_segments(
            "dl-1",
            &[
                SegmentState {
                    id: 0,
                    download_id: "dl-1".into(),
                    index: 0,
                    start_byte: 0,
                    end_byte: 499,
                    downloaded_bytes: 250,
                    status: SegmentStatus::Active,
                    speed_bps: 0,
                },
                SegmentState {
                    id: 0,
                    download_id: "dl-1".into(),
                    index: 1,
                    start_byte: 500,
                    end_byte: 999,
                    downloaded_bytes: 0,
                    status: SegmentStatus::Pending,
                    speed_bps: 0,
                },
            ],
        )
        .unwrap();

        let recovered = db.recover_interrupted_downloads().unwrap();
        assert_eq!(recovered, 1);

        let loaded = db.get_download("dl-1").unwrap().unwrap();
        assert_eq!(loaded.status, DownloadStatus::Paused);
        assert_eq!(loaded.segments.len(), 2);
        assert_eq!(loaded.segments[0].downloaded_bytes, 250);
        assert_eq!(loaded.segments[0].status, SegmentStatus::Pending);
    }
}
