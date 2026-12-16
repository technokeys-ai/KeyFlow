use crate::models::SpeedTestResult;
use chrono::Utc;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const BROWSER_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

const DOWNLOAD_ENDPOINTS: &[(&str, &str)] = &[
    (
        "Cloudflare Global Edge",
        "https://speed.cloudflare.com/__down?bytes=25000000",
    ),
    ("OVH Europe Edge", "https://proof.ovh.net/files/10Mb.dat"),
    (
        "Hetzner Ashburn Edge",
        "https://ash-speed.hetzner.com/100MB.bin",
    ),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedTestProgress {
    pub phase: String, // "ping" | "download" | "upload" | "complete"
    pub progress_pct: f64,
    pub live_mbps: f64,
    pub download_mbps: Option<f64>,
    pub upload_mbps: Option<f64>,
    pub ping_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub server_name: String,
}

/// Real, ad-free multi-stream Speed Test with live telemetry and automatic fallback endpoints.
pub async fn run_speed_test<F>(mut on_progress: F) -> Result<SpeedTestResult, String>
where
    F: FnMut(SpeedTestProgress) + Send,
{
    let client = Client::builder()
        .user_agent(BROWSER_UA)
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(18))
        .tcp_nodelay(true)
        .build()
        .map_err(|e| e.to_string())?;

    // 1. Ping & Jitter phase (6 lightweight probes)
    let mut rtts: Vec<f64> = Vec::with_capacity(6);
    for i in 0..6 {
        let t0 = Instant::now();
        let resp = client
            .get("https://speed.cloudflare.com/__down?bytes=0")
            .header("Cache-Control", "no-store")
            .send()
            .await;
        if let Ok(r) = resp {
            let _ = r.bytes().await;
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if i > 0 {
                rtts.push(ms);
            }
            on_progress(SpeedTestProgress {
                phase: "ping".into(),
                progress_pct: ((i + 1) as f64 / 6.0) * 18.0,
                live_mbps: 0.0,
                download_mbps: None,
                upload_mbps: None,
                ping_ms: rtts.last().copied().or(Some(ms)),
                jitter_ms: None,
                server_name: "Cloudflare Global Edge".into(),
            });
        }
    }

    let ping_ms = if rtts.is_empty() {
        0.0
    } else {
        rtts.iter().sum::<f64>() / rtts.len() as f64
    };
    let jitter_ms = if rtts.len() >= 2 {
        let diffs: f64 = rtts.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        diffs / (rtts.len() - 1) as f64
    } else {
        0.0
    };

    // 2. Pick a working high-speed download endpoint (verify HTTP 200 and real payload)
    let mut active_server = DOWNLOAD_ENDPOINTS[0].0.to_string();
    let mut active_url = DOWNLOAD_ENDPOINTS[0].1.to_string();
    for (name, url) in DOWNLOAD_ENDPOINTS {
        if let Ok(resp) = client
            .get(*url)
            .header("Range", "bytes=0-65535")
            .header("Cache-Control", "no-store")
            .send()
            .await
        {
            if resp.status().is_success() || resp.status().as_u16() == 206 {
                active_server = (*name).to_string();
                active_url = (*url).to_string();
                break;
            }
        }
    }

    // 3. Multi-Stream Parallel Download Phase (4 concurrent streams for 6.5 seconds)
    let total_dl_bytes = Arc::new(AtomicU64::new(0));
    let dl_duration = Duration::from_millis(6500);
    let dl_start = Instant::now();

    let mut dl_handles = Vec::new();
    for _ in 0..4 {
        let c = client.clone();
        let u = active_url.clone();
        let counter = Arc::clone(&total_dl_bytes);
        let deadline = dl_start + dl_duration;
        dl_handles.push(tokio::spawn(async move {
            while Instant::now() < deadline {
                let Ok(resp) = c
                    .get(&u)
                    .header("Cache-Control", "no-store")
                    .send()
                    .await
                else {
                    break;
                };
                if !resp.status().is_success() {
                    break;
                }
                let mut stream = resp.bytes_stream();
                while let Some(Ok(chunk)) = stream.next().await {
                    counter.fetch_add(chunk.len() as u64, Ordering::Relaxed);
                    if Instant::now() >= deadline {
                        break;
                    }
                }
            }
        }));
    }

    // Live UI telemetry loop during download test (10Hz)
    let mut ticker = tokio::time::interval(Duration::from_millis(120));
    while dl_start.elapsed() < dl_duration {
        ticker.tick().await;
        let bytes = total_dl_bytes.load(Ordering::Relaxed);
        let elapsed = dl_start.elapsed().as_secs_f64().max(0.1);
        let mbps = (bytes as f64 * 8.0) / (elapsed * 1_000_000.0);
        let pct = 18.0 + ((elapsed / dl_duration.as_secs_f64()).min(1.0) * 47.0);
        on_progress(SpeedTestProgress {
            phase: "download".into(),
            progress_pct: pct,
            live_mbps: mbps,
            download_mbps: Some(mbps),
            upload_mbps: None,
            ping_ms: Some(ping_ms),
            jitter_ms: Some(jitter_ms),
            server_name: active_server.clone(),
        });
    }

    for h in dl_handles {
        h.abort();
    }

    let final_dl_bytes = total_dl_bytes.load(Ordering::Relaxed);
    let dl_elapsed = dl_start.elapsed().as_secs_f64().max(0.1);
    let download_mbps = (final_dl_bytes as f64 * 8.0) / (dl_elapsed * 1_000_000.0);

    // 4. Multi-Chunk Upload Phase (4 seconds of 1.5 MB chunks across 2 streams)
    let total_ul_bytes = Arc::new(AtomicU64::new(0));
    let ul_duration = Duration::from_millis(4500);
    let ul_start = Instant::now();
    let chunk_payload = Arc::new(vec![0x5Au8; 1_500_000]);

    let mut ul_handles = Vec::new();
    for _ in 0..2 {
        let c = client.clone();
        let counter = Arc::clone(&total_ul_bytes);
        let payload = Arc::clone(&chunk_payload);
        let deadline = ul_start + ul_duration;
        ul_handles.push(tokio::spawn(async move {
            while Instant::now() < deadline {
                let len = payload.len() as u64;
                let res = c
                    .post("https://speed.cloudflare.com/__up")
                    .body((*payload).clone())
                    .send()
                    .await;
                if let Ok(resp) = res {
                    if resp.status().is_success() {
                        counter.fetch_add(len, Ordering::Relaxed);
                        continue;
                    }
                }
                break;
            }
        }));
    }

    while ul_start.elapsed() < ul_duration {
        ticker.tick().await;
        let bytes = total_ul_bytes.load(Ordering::Relaxed);
        let elapsed = ul_start.elapsed().as_secs_f64().max(0.1);
        let ul_mbps = (bytes as f64 * 8.0) / (elapsed * 1_000_000.0);
        let pct = 65.0 + ((elapsed / ul_duration.as_secs_f64()).min(1.0) * 33.0);
        on_progress(SpeedTestProgress {
            phase: "upload".into(),
            progress_pct: pct,
            live_mbps: ul_mbps,
            download_mbps: Some(download_mbps),
            upload_mbps: Some(ul_mbps),
            ping_ms: Some(ping_ms),
            jitter_ms: Some(jitter_ms),
            server_name: active_server.clone(),
        });
    }

    for h in ul_handles {
        h.abort();
    }

    let final_ul_bytes = total_ul_bytes.load(Ordering::Relaxed);
    let ul_elapsed = ul_start.elapsed().as_secs_f64().max(0.1);
    let upload_mbps = (final_ul_bytes as f64 * 8.0) / (ul_elapsed * 1_000_000.0);

    let recommended_cap_bps = ((download_mbps * 1_000_000.0 / 8.0) * 0.85).round() as u64;

    on_progress(SpeedTestProgress {
        phase: "complete".into(),
        progress_pct: 100.0,
        live_mbps: download_mbps,
        download_mbps: Some(download_mbps),
        upload_mbps: Some(upload_mbps),
        ping_ms: Some(ping_ms),
        jitter_ms: Some(jitter_ms),
        server_name: active_server.clone(),
    });

    Ok(SpeedTestResult {
        download_mbps: (download_mbps * 100.0).round() / 100.0,
        upload_mbps: (upload_mbps * 100.0).round() / 100.0,
        ping_ms: (ping_ms * 10.0).round() / 10.0,
        jitter_ms: (jitter_ms * 10.0).round() / 10.0,
        server_name: active_server,
        recommended_cap_bps,
        tested_at: Utc::now(),
    })
}
