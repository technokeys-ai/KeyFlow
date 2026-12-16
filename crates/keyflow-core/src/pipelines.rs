use crate::models::{AppSettings, DownloadCategory};
use std::path::{Path, PathBuf};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Runs optional Post-Download Pipelines (Smart Category Folder Routing + Auto-Extract Archives)
/// silently with zero console windows. Returns the final file path after any routing.
pub async fn run_post_download_pipelines(
    file_path: &str,
    category: DownloadCategory,
    settings: &AppSettings,
) -> Result<String, String> {
    let mut current_path = PathBuf::from(file_path);
    if !current_path.is_file() {
        return Ok(file_path.to_string());
    }

    // 1. Smart Category Folder Routing (e.g. Downloads/KeyFlow/Video, /Archives, /Apps...)
    if settings.smart_category_folders {
        let sub = match category {
            DownloadCategory::Video => "Video",
            DownloadCategory::Audio => "Audio",
            DownloadCategory::Apps => "Apps",
            DownloadCategory::Archives => "Archives",
            DownloadCategory::Documents => "Documents",
            DownloadCategory::Other => "Other",
        };
        if let Some(parent) = current_path.parent() {
            let parent_name = parent
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            if !parent_name.eq_ignore_ascii_case(sub) {
                let target_dir = parent.join(sub);
                if std::fs::create_dir_all(&target_dir).is_ok() {
                    if let Some(fname) = current_path.file_name() {
                        let target_path = target_dir.join(fname);
                        if std::fs::rename(&current_path, &target_path).is_ok() {
                            current_path = target_path;
                        }
                    }
                }
            }
        }
    }

    // 2. Auto-Extract Archives (.zip, .tar, .gz, .7z, .rar)
    if settings.auto_extract_archives && category == DownloadCategory::Archives {
        let path_clone = current_path.clone();
        let _ = tokio::task::spawn_blocking(move || extract_archive_silently(&path_clone)).await;
    }

    Ok(current_path.to_string_lossy().to_string())
}

fn extract_archive_silently(archive_path: &Path) -> Result<PathBuf, String> {
    let ext = archive_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let stem = archive_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("extracted");
    let parent = archive_path.parent().unwrap_or_else(|| Path::new("."));
    let out_dir = parent.join(stem);
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;

    let run_cmd = |prog: &str, args: &[&str]| -> bool {
        let mut cmd = std::process::Command::new(prog);
        cmd.args(args);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.status().map(|s| s.success()).unwrap_or(false)
    };

    let src = archive_path.to_string_lossy().to_string();
    let dst = out_dir.to_string_lossy().to_string();

    // Windows 11 built-in libarchive `tar.exe` natively extracts .zip, .tar, .gz, .7z, .rar!
    if matches!(ext.as_str(), "zip" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "7z" | "rar") {
        if run_cmd("tar", &["-xf", &src, "-C", &dst]) {
            return Ok(out_dir);
        }
    }

    // Fallback for .zip via PowerShell Expand-Archive
    if ext == "zip" {
        let ps_cmd = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            src.replace('\'', "''"),
            dst.replace('\'', "''")
        );
        if run_cmd(
            "powershell",
            &["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_cmd],
        ) {
            return Ok(out_dir);
        }
    }

    Err(format!("Could not extract archive {}", src))
}
