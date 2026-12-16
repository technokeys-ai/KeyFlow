use md5::Md5;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use tokio::fs::File;
use tokio::io::AsyncReadExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HashReport {
    pub sha256: String,
    pub md5: String,
    pub expected: Option<String>,
    pub matched: Option<bool>,
}

/// Computes both SHA-256 and MD5 in a single streaming pass without blocking the UI thread.
pub async fn verify_file_hashes<P: AsRef<Path>>(
    path: P,
    expected_hash: Option<&str>,
) -> std::io::Result<HashReport> {
    let mut file = File::open(path).await?;
    let mut sha = Sha256::new();
    let mut md5 = Md5::new();
    let mut buf = vec![0u8; 256 * 1024];

    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        sha.update(&buf[..n]);
        md5.update(&buf[..n]);
    }

    let sha256_hex = hex::encode(sha.finalize());
    let md5_hex = hex::encode(md5.finalize());

    let cleaned_expected = expected_hash
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let matched = cleaned_expected.as_ref().map(|exp| {
        let clean = exp
            .strip_prefix("sha256:")
            .or_else(|| exp.strip_prefix("md5:"))
            .unwrap_or(exp);
        clean == sha256_hex || clean == md5_hex
    });

    Ok(HashReport {
        sha256: sha256_hex,
        md5: md5_hex,
        expected: cleaned_expected,
        matched,
    })
}

/// Detects whether a clipboard string looks like a SHA-256 (64 hex chars) or MD5 (32 hex chars) hash.
pub fn looks_like_checksum(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let candidate = trimmed
        .strip_prefix("sha256:")
        .or_else(|| trimmed.strip_prefix("SHA256:"))
        .or_else(|| trimmed.strip_prefix("md5:"))
        .or_else(|| trimmed.strip_prefix("MD5:"))
        .unwrap_or(trimmed)
        .trim();

    if (candidate.len() == 64 || candidate.len() == 32)
        && candidate.chars().all(|c| c.is_ascii_hexdigit())
    {
        Some(candidate.to_ascii_lowercase())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;
    use std::io::Write;

    #[tokio::test]
    async fn test_verify_file_hashes() {
        let mut tmp = NamedTempFile::new().unwrap();
        tmp.write_all(b"KeyFlow by TechnoKeys").unwrap();
        tmp.flush().unwrap();

        let report = verify_file_hashes(tmp.path(), None).await.unwrap();
        assert_eq!(report.sha256.len(), 64);
        assert_eq!(report.md5.len(), 32);
        assert_eq!(report.matched, None);

        let report2 = verify_file_hashes(tmp.path(), Some(&report.sha256))
            .await
            .unwrap();
        assert_eq!(report2.matched, Some(true));

        let report3 = verify_file_hashes(tmp.path(), Some("00000000000000000000000000000000"))
            .await
            .unwrap();
        assert_eq!(report3.matched, Some(false));
    }

    #[test]
    fn test_looks_like_checksum() {
        assert!(looks_like_checksum("d41d8cd98f00b204e9800998ecf8427e").is_some());
        assert!(looks_like_checksum("not a hash").is_none());
    }
}
