use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const YTDLP_RELEASE_URL: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaFormatOption {
    pub format_id: String,
    pub label: String,
    pub ext: String,
    pub resolution: String,
    pub fps: Option<u32>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub filesize: Option<u64>,
    pub has_video: bool,
    pub has_audio: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSubtitleOption {
    pub lang: String,
    pub label: String,
    pub auto_generated: bool,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaChapter {
    pub title: String,
    pub start_time: f64,
    pub end_time: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInspectResult {
    pub url: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_seconds: Option<u64>,
    pub thumbnail: Option<String>,
    pub extractor: String,
    pub formats: Vec<MediaFormatOption>,
    pub subtitles: Vec<MediaSubtitleOption>,
    pub chapters: Vec<MediaChapter>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaDownloadRequest {
    pub url: String,
    pub title: Option<String>,
    pub save_dir: Option<String>,
    pub mode: String, // "video" | "audio"
    pub format_id: Option<String>,
    #[serde(default)]
    pub quality_label: Option<String>,
    pub container: Option<String>, // "mp4" | "mkv" | "webm" | "mp3" | "m4a" | "flac"
    pub subtitle_lang: Option<String>,
    pub subtitle_url: Option<String>,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub embed_thumbnail: bool,
    #[serde(default)]
    pub save_thumbnail: bool,
    #[serde(default)]
    pub chapters_mode: Option<String>, // "none" | "embed" | "split"
    pub sponsorblock: bool,
    pub trim_start: Option<String>,
    pub trim_end: Option<String>,
    pub queue_name: Option<String>,
    #[serde(default)]
    pub scheduled_at: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub start_immediately: Option<bool>,
    #[serde(default)]
    pub conflict_policy: Option<String>, // "auto_number" | "overwrite" | "resume"
}

#[derive(Debug, Clone)]
pub struct MediaProgressTick {
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub final_path: Option<String>,
}

/// Detects URLs belonging to YouTube, social networks, streaming sites, and HLS/DASH manifests.
pub fn is_media_site_url(raw_url: &str) -> bool {
    let lower = raw_url.trim().to_ascii_lowercase();
    if lower.contains(".m3u8") || lower.contains(".mpd") {
        return true;
    }
    let hosts = [
        "youtube.com/",
        "youtu.be/",
        "m.youtube.com/",
        "music.youtube.com/",
        "tiktok.com/",
        "vm.tiktok.com/",
        "vt.tiktok.com/",
        "instagram.com/",
        "instagr.am/",
        "twitter.com/",
        "x.com/",
        "facebook.com/",
        "fb.watch/",
        "m.facebook.com/",
        "reddit.com/",
        "v.redd.it/",
        "twitch.tv/",
        "clips.twitch.tv/",
        "kick.com/",
        "rumble.com/",
        "vimeo.com/",
        "soundcloud.com/",
        "dailymotion.com/",
        "dai.ly/",
        "bilibili.com/",
        "b23.tv/",
        "vk.com/video",
        "vkvideo.ru/",
        "ok.ru/video",
        "pinterest.com/pin/",
        "pin.it/",
        "threads.net/",
        "linkedin.com/posts/",
        "streamable.com/",
        "loom.com/share/",
        "bandcamp.com/",
        "mixcloud.com/",
        "ted.com/talks/",
        "odysee.com/",
        "bitchute.com/",
    ];
    hosts.iter().any(|h| lower.contains(h))
}

pub fn keyflow_bin_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("KeyFlow")
        .join("bin")
}

/// Ensures `yt-dlp.exe` is present in `%LOCALAPPDATA%\KeyFlow\bin\yt-dlp.exe`.
/// Downloads it automatically from the official GitHub release on first use.
pub async fn ensure_ytdlp_binary() -> Result<PathBuf, String> {
    let bin_dir = keyflow_bin_dir();
    std::fs::create_dir_all(&bin_dir).map_err(|e| format!("Cannot create bin dir: {}", e))?;

    let bin_name = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    let local_bin = bin_dir.join(bin_name);
    if local_bin.exists() && local_bin.metadata().map(|m| m.len() > 100_000).unwrap_or(false) {
        return Ok(local_bin);
    }

    if let Ok(status) = hidden_command(bin_name).arg("--version").status().await {
        if status.success() {
            return Ok(PathBuf::from(bin_name));
        }
    }

    tracing::info!("Downloading managed yt-dlp sidecar to {:?}", local_bin);
    let client = reqwest::Client::builder()
        .user_agent("KeyFlow/0.1 (TechnoKeys)")
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(YTDLP_RELEASE_URL)
        .send()
        .await
        .map_err(|e| format!("Failed to download yt-dlp engine: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Failed to download yt-dlp engine (HTTP {})",
            resp.status().as_u16()
        ));
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Failed reading yt-dlp binary: {}", e))?;

    let tmp_path = bin_dir.join("yt-dlp.tmp");
    std::fs::write(&tmp_path, &bytes).map_err(|e| format!("Failed writing yt-dlp: {}", e))?;
    std::fs::rename(&tmp_path, &local_bin)
        .map_err(|e| format!("Failed finalizing yt-dlp binary: {}", e))?;

    Ok(local_bin)
}

fn hidden_command<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn has_ffmpeg() -> bool {
    let bin_dir = keyflow_bin_dir();
    if (bin_dir.join("ffmpeg.exe").exists() && bin_dir.join("ffprobe.exe").exists())
        || (bin_dir.join("ffmpeg").exists() && bin_dir.join("ffprobe").exists())
    {
        return true;
    }
    let check = |name: &str| {
        let mut cmd = std::process::Command::new(name);
        cmd.arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.status().map(|s| s.success()).unwrap_or(false)
    };
    if cfg!(windows) {
        check("ffmpeg.exe") && check("ffprobe.exe")
    } else {
        check("ffmpeg") && check("ffprobe")
    }
}

fn has_node_runtime() -> bool {
    let cmd_name = if cfg!(windows) { "node.exe" } else { "node" };
    let mut cmd = std::process::Command::new(cmd_name);
    cmd.arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

/// Inspects a YouTube/social URL using `yt-dlp --dump-single-json --no-playlist`.
pub async fn inspect_media_url(url: &str) -> Result<MediaInspectResult, String> {
    let ytdlp = ensure_ytdlp_binary().await?;

    let mut args = vec![
        "--dump-single-json",
        "--no-playlist",
        "--no-warnings",
        "--skip-download",
    ];
    if has_node_runtime() {
        args.push("--js-runtimes");
        args.push("node");
    }
    args.push(url.trim());

    let output = hidden_command(&ytdlp)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| format!("Failed to launch yt-dlp: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Could not inspect media: {}",
            err.lines().last().unwrap_or("unknown error")
        ));
    }

    let json: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Invalid metadata JSON from yt-dlp: {}", e))?;

    // Cache raw info.json so Start Download & Pause->Resume start in <2s via `--load-info-json`
    // (skips webpage fetch, JS challenge solving, and 5s YouTube sleep!)
    let cache_path = cached_info_json_path(url);
    if let Some(parent) = cache_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&cache_path, &output.stdout);

    let title = json
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Video")
        .to_string();
    let uploader = json
        .get("uploader")
        .or_else(|| json.get("channel"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let duration_seconds = json.get("duration").and_then(|v| v.as_f64()).map(|d| d as u64);
    let thumbnail = json
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let extractor = json
        .get("extractor_key")
        .and_then(|v| v.as_str())
        .unwrap_or("Media")
        .to_string();

    let mut best_by_height: std::collections::BTreeMap<u32, MediaFormatOption> =
        std::collections::BTreeMap::new();

    if let Some(arr) = json.get("formats").and_then(|v| v.as_array()) {
        for f in arr {
            let vcodec = f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("none");
            let acodec = f.get("acodec").and_then(|v| v.as_str()).unwrap_or("none");
            let has_video = vcodec != "none" && !vcodec.is_empty();
            let has_audio = acodec != "none" && !acodec.is_empty();
            if !has_video {
                continue;
            }
            let height = f.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            if height < 144 {
                continue;
            }
            let fps = f.get("fps").and_then(|v| v.as_f64()).map(|x| x.round() as u32);
            let ext = f
                .get("ext")
                .and_then(|v| v.as_str())
                .unwrap_or("mp4")
                .to_string();
            let filesize = f
                .get("filesize")
                .or_else(|| f.get("filesize_approx"))
                .and_then(|v| v.as_u64());
            let format_id = f
                .get("format_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if format_id.is_empty() {
                continue;
            }

            let quality_tag = match height {
                h if h >= 2160 => "4K UHD",
                h if h >= 1440 => "2K QHD",
                h if h >= 1080 => "Full HD",
                h if h >= 720 => "HD",
                _ => "SD",
            };
            let fps_str = fps.filter(|&x| x >= 48).map(|x| format!(" {}fps", x)).unwrap_or_default();
            let label = format!("{}p{} ({}) • {}", height, fps_str, quality_tag, ext.to_uppercase());

            let opt = MediaFormatOption {
                format_id,
                label,
                ext: ext.clone(),
                resolution: format!("{}p", height),
                fps,
                vcodec: Some(vcodec.to_string()),
                acodec: if has_audio { Some(acodec.to_string()) } else { None },
                filesize,
                has_video,
                has_audio,
            };

            let replace = match best_by_height.get(&height) {
                None => true,
                Some(existing) => {
                    (ext == "mp4" && existing.ext != "mp4")
                        || (ext == existing.ext && opt.filesize.unwrap_or(0) > existing.filesize.unwrap_or(0))
                }
            };
            if replace {
                best_by_height.insert(height, opt);
            }
        }
    }

    let mut formats: Vec<MediaFormatOption> = best_by_height.into_values().rev().collect();
    formats.insert(
        0,
        MediaFormatOption {
            format_id: "best".into(),
            label: "Best Available Quality (Auto)".into(),
            ext: "mp4".into(),
            resolution: "Auto".into(),
            fps: None,
            vcodec: None,
            acodec: None,
            filesize: None,
            has_video: true,
            has_audio: true,
        },
    );

    let mut manual_subs: Vec<MediaSubtitleOption> = Vec::new();
    let mut auto_subs_list: Vec<MediaSubtitleOption> = Vec::new();
    let mut seen_langs = std::collections::HashSet::new();

    let extract_sub_url = |entries: &serde_json::Value| -> Option<String> {
        let arr = entries.as_array()?;
        for preferred_ext in ["vtt", "srt"] {
            if let Some(url) = arr.iter().find_map(|e| {
                if e.get("ext").and_then(|v| v.as_str()) == Some(preferred_ext) {
                    e.get("url").and_then(|u| u.as_str()).map(|s| s.to_string())
                } else {
                    None
                }
            }) {
                return Some(url);
            }
        }
        arr.first()
            .and_then(|e| e.get("url"))
            .and_then(|u| u.as_str())
            .map(|s| s.to_string())
    };

    if let Some(subs) = json.get("subtitles").and_then(|v| v.as_object()) {
        for (lang, entries) in subs {
            if lang == "live_chat" || !seen_langs.insert(lang.clone()) {
                continue;
            }
            let display = entries
                .as_array()
                .and_then(|arr| arr.first())
                .and_then(|e| e.get("name"))
                .and_then(|n| n.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| lang.to_uppercase());
            manual_subs.push(MediaSubtitleOption {
                lang: lang.clone(),
                label: display,
                auto_generated: false,
                url: extract_sub_url(entries),
            });
        }
    }

    if let Some(auto_subs) = json.get("automatic_captions").and_then(|v| v.as_object()) {
        for (lang, entries) in auto_subs {
            if lang == "live_chat" || !seen_langs.insert(lang.clone()) {
                continue;
            }
            let raw_name = entries
                .as_array()
                .and_then(|arr| arr.first())
                .and_then(|e| e.get("name"))
                .and_then(|n| n.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| lang.to_uppercase());
            let label = if raw_name.to_ascii_lowercase().contains("auto") {
                raw_name
            } else {
                format!("{} (Auto)", raw_name)
            };
            auto_subs_list.push(MediaSubtitleOption {
                lang: lang.clone(),
                label,
                auto_generated: true,
                url: extract_sub_url(entries),
            });
        }
    }

    manual_subs.sort_by(|a, b| a.label.cmp(&b.label));
    auto_subs_list.sort_by(|a, b| a.label.cmp(&b.label));

    let mut subtitles = manual_subs;
    subtitles.extend(auto_subs_list);

    let mut chapters: Vec<MediaChapter> = Vec::new();
    if let Some(ch_arr) = json.get("chapters").and_then(|v| v.as_array()) {
        for ch in ch_arr {
            let title = ch
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Chapter")
                .to_string();
            let start_time = ch.get("start_time").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let end_time = ch.get("end_time").and_then(|v| v.as_f64()).unwrap_or(0.0);
            chapters.push(MediaChapter {
                title,
                start_time,
                end_time,
            });
        }
    }

    Ok(MediaInspectResult {
        url: url.to_string(),
        title,
        uploader,
        duration_seconds,
        thumbnail,
        extractor,
        formats,
        subtitles,
        chapters,
    })
}

/// Runs `yt-dlp` silently (`CREATE_NO_WINDOW`) with `--no-simulate --no-quiet`,
/// optional PID tracking for instant process-tree cancellation, and direct subtitle/thumbnail fetching.
pub async fn execute_media_download<F>(
    req: &MediaDownloadRequest,
    save_dir: &Path,
    pid_slot: Option<std::sync::Arc<std::sync::atomic::AtomicU32>>,
    mut on_progress: F,
) -> Result<String, String>
where
    F: FnMut(MediaProgressTick) + Send,
{
    let ytdlp = ensure_ytdlp_binary().await?;
    std::fs::create_dir_all(save_dir).map_err(|e| e.to_string())?;
    let ffmpeg_available = has_ffmpeg();

    let has_direct_sub_url = req
        .subtitle_url
        .as_deref()
        .filter(|s| s.starts_with("http"))
        .is_some();

    let want_ytdlp_subs = !has_direct_sub_url
        && req
            .subtitle_lang
            .as_deref()
            .filter(|s| !s.is_empty() && *s != "none")
            .is_some();

    let has_fresh_cache = fresh_cached_info_json(&req.url).is_some();

    let first_attempt = run_ytdlp_once(
        &ytdlp,
        req,
        save_dir,
        ffmpeg_available,
        want_ytdlp_subs,
        req.sponsorblock,
        has_fresh_cache,
        pid_slot.as_ref(),
        &mut on_progress,
    )
    .await;

    let final_video_path = match first_attempt {
        Ok(path) => path,
        Err(err) if has_fresh_cache && !err.contains("Postprocessing") && !err.contains("SponsorBlock") => {
            // Cached signed URLs may have expired; delete stale cache and retry live URL cleanly
            let _ = std::fs::remove_file(cached_info_json_path(&req.url));
            tracing::warn!(error = %err, "Cached info.json failed; retrying live URL");
            run_ytdlp_once(
                &ytdlp,
                req,
                save_dir,
                ffmpeg_available,
                want_ytdlp_subs,
                req.sponsorblock,
                false,
                pid_slot.as_ref(),
                &mut on_progress,
            )
            .await?
        }
        Err(err) if want_ytdlp_subs && (err.contains("subtitle") || err.contains("429")) => {
            tracing::warn!("Subtitle download rate-limited (429); retrying without yt-dlp subtitles");
            run_ytdlp_once(
                &ytdlp,
                req,
                save_dir,
                ffmpeg_available,
                false,
                req.sponsorblock,
                false,
                pid_slot.as_ref(),
                &mut on_progress,
            )
            .await?
        }
        Err(err)
            if req.sponsorblock
                && (err.contains("Postprocessing")
                    || err.contains("ffprobe")
                    || err.contains("SponsorBlock")) =>
        {
            tracing::warn!("SponsorBlock postprocessing failed; retrying cleanly without SponsorBlock");
            run_ytdlp_once(
                &ytdlp,
                req,
                save_dir,
                ffmpeg_available,
                want_ytdlp_subs,
                false,
                has_fresh_cache,
                pid_slot.as_ref(),
                &mut on_progress,
            )
            .await?
        }
        Err(err) => return Err(err),
    };

    // Direct, 100%-reliable subtitle download (bypasses yt-dlp HTTP 429 on YouTube timedtext!)
    if let (Some(sub_lang), Some(sub_url)) = (
        req.subtitle_lang.as_deref().filter(|s| !s.is_empty() && *s != "none"),
        req.subtitle_url.as_deref().filter(|s| s.starts_with("http")),
    ) {
        if let Err(e) = download_direct_subtitle(sub_url, &final_video_path, sub_lang).await {
            tracing::warn!(error = %e, "Direct subtitle download failed");
        }
    }

    // Direct, 100%-reliable high-res Thumbnail image save right next to the video
    if req.save_thumbnail {
        if let Some(thumb_url) = req.thumbnail_url.as_deref().filter(|s| s.starts_with("http")) {
            if let Err(e) = download_direct_thumbnail(thumb_url, &final_video_path).await {
                tracing::warn!(error = %e, "Direct thumbnail save failed");
            }
        }
    }

    Ok(final_video_path)
}

async fn download_direct_thumbnail(thumb_url: &str, video_path: &str) -> Result<PathBuf, String> {
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client.get(thumb_url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Thumbnail HTTP {}", resp.status().as_u16()));
    }
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let ext = if content_type.contains("png") {
        "png"
    } else if content_type.contains("webp") {
        "webp"
    } else {
        "jpg"
    };
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    let vid = Path::new(video_path);
    let parent = vid.parent().unwrap_or_else(|| Path::new("."));
    let stem = vid
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video");
    let out_path = parent.join(format!("{}.{}", stem, ext));
    std::fs::write(&out_path, &bytes).map_err(|e| e.to_string())?;
    Ok(out_path)
}

async fn download_direct_subtitle(
    sub_url: &str,
    video_path: &str,
    lang: &str,
) -> Result<PathBuf, String> {
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(sub_url)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Subtitle HTTP {}", resp.status().as_u16()));
    }
    let body = resp.text().await.map_err(|e| e.to_string())?;
    let srt_content = if body.trim_start().starts_with("WEBVTT") {
        vtt_to_srt(&body)
    } else {
        body
    };

    let vid = Path::new(video_path);
    let parent = vid.parent().unwrap_or_else(|| Path::new("."));
    let stem = vid
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video");
    let safe_lang: String = lang
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let out_path = parent.join(format!("{}.{}.srt", stem, safe_lang));
    std::fs::write(&out_path, srt_content.as_bytes()).map_err(|e| e.to_string())?;
    Ok(out_path)
}

/// Converts WebVTT captions into clean standard `.srt` subtitles playable in all media players.
fn vtt_to_srt(vtt: &str) -> String {
    let mut out = String::new();
    let mut index = 1u32;
    let mut lines = vtt.lines().peekable();

    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.contains("-->") {
            let parts: Vec<&str> = trimmed.split("-->").collect();
            if parts.len() == 2 {
                let start = normalize_vtt_ts(parts[0].trim());
                let end = normalize_vtt_ts(parts[1].split_whitespace().next().unwrap_or("").trim());
                let mut cue_lines = Vec::new();
                while let Some(next_line) = lines.peek() {
                    let t = next_line.trim();
                    if t.is_empty() {
                        lines.next();
                        break;
                    }
                    let cleaned = strip_vtt_tags(t);
                    if !cleaned.is_empty() {
                        cue_lines.push(cleaned);
                    }
                    lines.next();
                }
                if !cue_lines.is_empty() {
                    out.push_str(&format!("{}\r\n{} --> {}\r\n{}\r\n\r\n", index, start, end, cue_lines.join("\r\n")));
                    index += 1;
                }
            }
        }
    }
    out
}

fn normalize_vtt_ts(ts: &str) -> String {
    let with_comma = ts.replace('.', ",");
    let colons = with_comma.matches(':').count();
    if colons == 1 {
        format!("00:{}", with_comma)
    } else {
        with_comma
    }
}

fn strip_vtt_tags(input: &str) -> String {
    let mut res = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => res.push(ch),
            _ => {}
        }
    }
    res.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .trim()
        .to_string()
}

fn compute_unique_media_suffix(save_dir: &Path, title: Option<&str>, container: &str) -> String {
    let Some(raw) = title.filter(|s| !s.trim().is_empty()) else {
        return String::new();
    };
    let clean: String = raw
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            c if c.is_control() => ' ',
            _ => c,
        })
        .collect();
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let check_exists = |suffix: &str| {
        let exts = [container, "mp4", "mkv", "webm", "mp3", "m4a", "flac"];
        exts.iter()
            .any(|ext| save_dir.join(format!("{}{}.{}", trimmed, suffix, ext)).exists())
    };
    if !check_exists("") {
        return String::new();
    }
    for i in 1..1000 {
        let s = format!(" ({})", i);
        if !check_exists(&s) {
            return s;
        }
    }
    String::new()
}

#[allow(clippy::too_many_arguments)]
async fn run_ytdlp_once<F>(
    ytdlp: &Path,
    req: &MediaDownloadRequest,
    save_dir: &Path,
    ffmpeg_available: bool,
    include_subs: bool,
    use_sponsorblock: bool,
    use_cached_info: bool,
    pid_slot: Option<&std::sync::Arc<std::sync::atomic::AtomicU32>>,
    on_progress: &mut F,
) -> Result<String, String>
where
    F: FnMut(MediaProgressTick) + Send,
{
    let container = req.container.as_deref().unwrap_or("mp4");
    let policy = req.conflict_policy.as_deref().unwrap_or("auto_number");
    let overwrite = policy == "overwrite";
    let is_resume = policy == "resume";
    let dup_suffix = if overwrite || is_resume {
        String::new()
    } else {
        compute_unique_media_suffix(save_dir, req.title.as_deref(), container)
    };
    let output_template = format!("%(title).140B{}.%(ext)s", dup_suffix);

    // CRITICAL: `--print` implies `--simulate` and `--quiet` in yt-dlp!
    // Always pass `--no-simulate --no-quiet` so yt-dlp ACTUALLY downloads the file AND emits live progress!
    // `--concurrent-fragments 16` + `--http-chunk-size 10M` bypasses YouTube's 400KB/s single-stream throttle!
    let mut args: Vec<String> = vec![
        "--no-simulate".into(),
        "--no-quiet".into(),
        "--no-playlist".into(),
        "--continue".into(),
        "--concurrent-fragments".into(),
        "16".into(),
        "--http-chunk-size".into(),
        "10M".into(),
        "--buffer-size".into(),
        "64K".into(),
        "--windows-filenames".into(),
        "--replace-in-metadata".into(),
        "title".into(),
        r#"[|<>:"/\\?*]"#.into(),
        "-".into(),
        "--retries".into(),
        "5".into(),
        "--fragment-retries".into(),
        "5".into(),
        "--newline".into(),
        "--progress".into(),
        "--progress-template".into(),
        "KEYFLOW:%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s".into(),
        "--print".into(),
        "after_move:KEYFLOW_FILE:%(filepath)s".into(),
        "-P".into(),
        save_dir.to_string_lossy().to_string(),
        "-o".into(),
        output_template,
    ];
    if overwrite {
        args.push("--force-overwrites".into());
    }

    let bin_dir = keyflow_bin_dir();
    if bin_dir.join("ffmpeg.exe").exists() {
        args.push("--ffmpeg-location".into());
        args.push(bin_dir.to_string_lossy().to_string());
    }
    if has_node_runtime() {
        args.push("--js-runtimes".into());
        args.push("node".into());
    }

    if req.mode == "audio" {
        if ffmpeg_available {
            args.push("-x".into());
            args.push("--audio-format".into());
            args.push(container.to_string());
            args.push("--audio-quality".into());
            args.push("0".into());
        } else {
            args.push("-f".into());
            args.push("bestaudio[ext=m4a]/bestaudio/best".into());
        }
    } else if ffmpeg_available {
        let fmt_spec = match req.format_id.as_deref() {
            Some("best") | None => {
                if container == "mp4" {
                    "bestvideo[ext=mp4]+bestaudio[ext=m4a]/best[ext=mp4]/best".to_string()
                } else {
                    "bestvideo+bestaudio/best".to_string()
                }
            }
            Some(fid) => format!("{}+bestaudio/{}/best", fid, fid),
        };
        args.push("-f".into());
        args.push(fmt_spec);
        args.push("--merge-output-format".into());
        args.push(container.to_string());
    } else {
        let fmt_spec = match req.format_id.as_deref() {
            Some("best") | None => {
                "best[ext=mp4][acodec!=none][vcodec!=none]/best[acodec!=none][vcodec!=none]/best"
                    .to_string()
            }
            Some(fid) => format!(
                "{}[acodec!=none]/best[ext=mp4][acodec!=none][vcodec!=none]/best",
                fid
            ),
        };
        args.push("-f".into());
        args.push(fmt_spec);
    }

    if include_subs {
        if let Some(sub_lang) = req.subtitle_lang.as_deref().filter(|s| !s.is_empty() && *s != "none") {
            args.push("--write-subs".into());
            args.push("--write-auto-subs".into());
            args.push("--sub-langs".into());
            args.push(sub_lang.to_string());
            args.push("--sub-format".into());
            args.push("srt/vtt/best".into());
            args.push("--sleep-subtitles".into());
            args.push("1".into());
            if ffmpeg_available {
                args.push("--convert-subs".into());
                args.push("srt".into());
            }
        }
    }

    if use_sponsorblock && ffmpeg_available {
        args.push("--sponsorblock-remove".into());
        args.push("sponsor,selfpromo,interaction".into());
    }

    if req.embed_thumbnail && ffmpeg_available {
        args.push("--embed-thumbnail".into());
    }

    match req.chapters_mode.as_deref() {
        Some("embed") if ffmpeg_available => {
            args.push("--embed-chapters".into());
            args.push("--embed-metadata".into());
        }
        Some("split") if ffmpeg_available => {
            args.push("--split-chapters".into());
            args.push("-o".into());
            args.push("chapter:%(title).100B - %(section_number)02d %(section_title).80B.%(ext)s".into());
        }
        _ => {}
    }

    if ffmpeg_available {
        if let (Some(start), Some(end)) = (
            req.trim_start.as_deref().filter(|s| !s.trim().is_empty()),
            req.trim_end.as_deref().filter(|s| !s.trim().is_empty()),
        ) {
            args.push("--download-sections".into());
            args.push(format!("*{}-{}", start.trim(), end.trim()));
        }
    }

    if use_cached_info {
        if let Some(cache_path) = fresh_cached_info_json(&req.url) {
            args.push("--load-info-json".into());
            args.push(cache_path.to_string_lossy().to_string());
        } else {
            args.push(req.url.trim().to_string());
        }
    } else {
        // When fetching live from YouTube with a specific DASH format_id, skip redundant HLS manifest fetch
        let lower_url = req.url.to_ascii_lowercase();
        if (lower_url.contains("youtube.com") || lower_url.contains("youtu.be"))
            && req
                .format_id
                .as_deref()
                .map(|f| !f.is_empty() && f != "best" && f.chars().all(|c| c.is_ascii_digit()))
                .unwrap_or(false)
        {
            args.push("--extractor-args".into());
            args.push("youtube:skip=hls".into());
        }
        args.push(req.url.trim().to_string());
    }

    let started_at = std::time::SystemTime::now()
        .checked_sub(std::time::Duration::from_secs(2))
        .unwrap_or_else(std::time::SystemTime::now);

    let mut child = hidden_command(ytdlp)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUNBUFFERED", "1")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn yt-dlp: {}", e))?;

    if let (Some(slot), Some(pid)) = (pid_slot, child.id()) {
        slot.store(pid, std::sync::atomic::Ordering::SeqCst);
    }

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Failed to capture yt-dlp stdout".to_string())?;
    let stderr = child.stderr.take();
    let ffmpeg_bytes = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let ffmpeg_bytes_err = std::sync::Arc::clone(&ffmpeg_bytes);
    let stderr_handle = tokio::spawn(async move {
        let mut lines = Vec::new();
        if let Some(mut err_stream) = stderr {
            let mut buf = [0u8; 2048];
            let mut pending = String::new();
            while let Ok(n) = err_stream.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                pending.push_str(&String::from_utf8_lossy(&buf[..n]));
                while let Some(pos) = pending.find(|c| c == '\n' || c == '\r') {
                    let seg = pending[..pos].trim().to_string();
                    pending.drain(..=pos);
                    if seg.is_empty() {
                        continue;
                    }
                    if let Some(bytes) = parse_ffmpeg_size_bytes(&seg) {
                        ffmpeg_bytes_err.store(bytes, std::sync::atomic::Ordering::Relaxed);
                    }
                    if !seg.starts_with("frame=") && !seg.starts_with("size=") {
                        lines.push(seg);
                    }
                }
            }
            let tail = pending.trim();
            if !tail.is_empty() {
                if let Some(bytes) = parse_ffmpeg_size_bytes(tail) {
                    ffmpeg_bytes_err.store(bytes, std::sync::atomic::Ordering::Relaxed);
                }
                lines.push(tail.to_string());
            }
        }
        lines
    });

    let mut reader = BufReader::new(stdout);
    let mut raw_line: Vec<u8> = Vec::with_capacity(512);
    let mut final_file: Option<String> = None;
    let mut last_stdout_tick = std::time::Instant::now()
        .checked_sub(std::time::Duration::from_secs(5))
        .unwrap_or_else(std::time::Instant::now);
    let mut last_known_total: Option<u64> = None;
    let mut last_fallback_bytes: u64 = 0;
    let mut last_fallback_time = std::time::Instant::now();
    let mut fallback_interval = tokio::time::interval(std::time::Duration::from_millis(600));
    fallback_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        raw_line.clear();
        tokio::select! {
            // CRITICAL: Use raw byte read_until(b'\n') + from_utf8_lossy instead of .lines()!
            // On Windows, yt-dlp stdout can contain non-UTF-8 bytes (e.g. ™ / 0x99 in filenames),
            // which causes BufReader::lines() to return Err(InvalidData) and abort progress reading!
            read_res = reader.read_until(b'\n', &mut raw_line) => {
                match read_res {
                    Ok(0) => break, // True EOF
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&raw_line);
                        let clean_line = line.trim();
                        if let Some(rest) = clean_line.strip_prefix("KEYFLOW:") {
                            let parts: Vec<&str> = rest.split('|').collect();
                            if parts.len() >= 5 {
                                let dl = parts[0].trim().parse::<f64>().unwrap_or(0.0) as u64;
                                let tot = parts[1]
                                    .trim()
                                    .parse::<f64>()
                                    .ok()
                                    .or_else(|| parts[2].trim().parse::<f64>().ok())
                                    .map(|v| v as u64);
                                let spd = parts[3].trim().parse::<f64>().unwrap_or(0.0) as u64;
                                let eta = parts[4].trim().parse::<f64>().ok().map(|v| v as u64);
                                if tot.is_some() {
                                    last_known_total = tot;
                                }
                                last_stdout_tick = std::time::Instant::now();
                                last_fallback_bytes = dl;
                                last_fallback_time = std::time::Instant::now();
                                on_progress(MediaProgressTick {
                                    downloaded_bytes: dl,
                                    total_bytes: tot,
                                    speed_bps: spd,
                                    eta_seconds: eta,
                                    final_path: None,
                                });
                            }
                        } else if let Some(path) = clean_line.strip_prefix("KEYFLOW_FILE:") {
                            let trimmed = path.trim();
                            if !trimmed.is_empty() {
                                final_file = Some(trimmed.to_string());
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            _ = fallback_interval.tick() => {
                // Fallback live progress for ffmpeg-backed downloads (m3u8, Trim Clip, muxing)
                // or whenever yt-dlp hasn't emitted a KEYFLOW: stdout line in the last 1.2s
                if last_stdout_tick.elapsed() >= std::time::Duration::from_millis(1200) {
                    let disk_bytes = scan_active_media_bytes(save_dir, started_at);
                    let ff_bytes = ffmpeg_bytes.load(std::sync::atomic::Ordering::Relaxed);
                    let cur_bytes = disk_bytes.max(ff_bytes);
                    if cur_bytes > 0 {
                        let dt = last_fallback_time.elapsed().as_secs_f64().max(0.1);
                        let delta = cur_bytes.saturating_sub(last_fallback_bytes);
                        let spd = (delta as f64 / dt) as u64;
                        last_fallback_bytes = cur_bytes;
                        last_fallback_time = std::time::Instant::now();
                        let eta = last_known_total.and_then(|tot| {
                            if spd > 0 && tot > cur_bytes {
                                Some((tot - cur_bytes) / spd)
                            } else {
                                None
                            }
                        });
                        on_progress(MediaProgressTick {
                            downloaded_bytes: cur_bytes,
                            total_bytes: last_known_total,
                            speed_bps: spd,
                            eta_seconds: eta,
                            final_path: None,
                        });
                    }
                }
            }
        }
    }

    let status = child.wait().await.map_err(|e| e.to_string())?;
    let err_lines = stderr_handle.await.unwrap_or_default();
    if !status.success() {
        let detail = err_lines
            .iter()
            .rev()
            .find(|l| l.contains("ERROR:"))
            .or_else(|| err_lines.last())
            .cloned()
            .unwrap_or_else(|| "yt-dlp exited with an error".to_string());
        return Err(detail);
    }

    if let Some(resolved) = final_file {
        if Path::new(&resolved).is_file() {
            return Ok(resolved);
        }
    }

    // Fallback: locate the newest media file created in `save_dir` since download started
    // (handles any Windows codepage / Unicode filename mismatch seamlessly)
    if let Ok(entries) = std::fs::read_dir(save_dir) {
        let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "srt" | "vtt" | "part" | "ytdl" | "tmp") {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if meta.len() == 0 {
                    continue;
                }
                if let Ok(modified) = meta.modified() {
                    if modified >= started_at {
                        let replace = match &newest {
                            None => true,
                            Some((prev_t, _)) => modified > *prev_t,
                        };
                        if replace {
                            newest = Some((modified, p));
                        }
                    }
                }
            }
        }
        if let Some((_, found_path)) = newest {
            return Ok(found_path.to_string_lossy().to_string());
        }
    }

    Err("yt-dlp completed without producing an output file".to_string())
}

/// Parses `size=   12345KiB` / `size=12.4MiB` / `size=12345kB` from ffmpeg stderr lines.
fn parse_ffmpeg_size_bytes(line: &str) -> Option<u64> {
    let idx = line.find("size=")?;
    let rest = line[idx + 5..].trim_start();
    let token = rest.split_whitespace().next()?;
    let mut num_end = 0;
    for (i, ch) in token.char_indices() {
        if ch.is_ascii_digit() || ch == '.' {
            num_end = i + ch.len_utf8();
        } else {
            break;
        }
    }
    if num_end == 0 {
        return None;
    }
    let val: f64 = token[..num_end].parse().ok()?;
    let unit = token[num_end..].to_ascii_lowercase();
    let mult = match unit.as_str() {
        "gib" | "gb" | "g" => 1024.0 * 1024.0 * 1024.0,
        "mib" | "mb" | "m" => 1024.0 * 1024.0,
        "kib" | "kb" | "k" => 1024.0,
        _ => 1.0,
    };
    Some((val * mult) as u64)
}

/// Scans `save_dir` for active `.part` or newly modified media files to compute real bytes written.
fn scan_active_media_bytes(save_dir: &Path, started_at: std::time::SystemTime) -> u64 {
    let mut total: u64 = 0;
    if let Ok(entries) = std::fs::read_dir(save_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_part = name.ends_with(".part") || name.contains(".part-frag");
            let is_media = matches!(
                p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str(),
                "mp4" | "mkv" | "webm" | "m4a" | "mp3" | "flac" | "ts" | "mov" | "f137" | "f251"
            );
            if !is_part && !is_media {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if modified >= started_at {
                        total = total.saturating_add(meta.len());
                    }
                }
            }
        }
    }
    total
}

fn cached_info_json_path(url: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(url.trim().as_bytes());
    let digest = format!("{:x}", hasher.finalize());
    let short = &digest[..16];
    let base = dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("KeyFlow")
        .join("cache");
    base.join(format!("info_{}.json", short))
}

fn fresh_cached_info_json(url: &str) -> Option<PathBuf> {
    let path = cached_info_json_path(url);
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() < 100 {
        return None;
    }
    let modified = meta.modified().ok()?;
    let age = modified.elapsed().ok()?;
    // YouTube signed CDN URLs remain valid for ~6 hours; reuse cache safely for 30 minutes
    if age < std::time::Duration::from_secs(1800) {
        Some(path)
    } else {
        None
    }
}
