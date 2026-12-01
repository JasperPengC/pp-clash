use std::{io::Write, path::{Path, PathBuf}, time::{Duration, Instant}};
use sha2::{Digest, Sha256};
use tauri::Emitter;

#[derive(Clone, serde::Serialize)]
pub struct DownloadProgress {
    pub phase: &'static str,
    pub received: u64,
    pub total: Option<u64>,
}

pub fn report_progress(app: &tauri::AppHandle, download_id: &str, progress: DownloadProgress) {
    let _ = app.emit("app-update://progress", serde_json::json!({
        "downloadId": download_id, "phase": progress.phase,
        "received": progress.received, "total": progress.total,
    }));
}

pub async fn download_verified(
    client: &reqwest::Client, url: &str, directory: &Path, filename: &str, expected: &str,
    mut progress: impl FnMut(DownloadProgress),
) -> Result<PathBuf, String> {
    let expected = expected.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.chars().all(|value| value.is_ascii_hexdigit()) {
        return Err("发布包缺少有效的 SHA-256 校验值".into());
    }
    if filename.is_empty() || Path::new(filename).file_name().and_then(|value| value.to_str()) != Some(filename) {
        return Err("更新文件名无效".into());
    }
    let mut response = client.get(url).send().await
        .map_err(|error| format!("下载失败：{error}"))?
        .error_for_status().map_err(|error| format!("下载失败：{error}"))?;
    const LIMIT: u64 = 300 * 1024 * 1024;
    let total = response.content_length();
    if total.is_some_and(|size| size > LIMIT) { return Err("安装包超过 300 MB".into()); }
    std::fs::create_dir_all(directory).map_err(|error| format!("准备下载目录失败：{error}"))?;
    let mut file = tempfile::NamedTempFile::new_in(directory).map_err(|error| format!("准备更新文件失败：{error}"))?;
    let mut received = 0u64;
    let mut digest = Sha256::new();
    let mut reported_at = Instant::now();
    progress(DownloadProgress { phase: "downloading", received, total });
    while let Some(chunk) = response.chunk().await.map_err(|error| format!("下载中断：{error}"))? {
        received += chunk.len() as u64;
        if received > LIMIT { return Err("安装包超过 300 MB".into()); }
        file.write_all(&chunk).map_err(|error| format!("写入更新包失败：{error}"))?;
        digest.update(&chunk);
        if reported_at.elapsed() >= Duration::from_millis(150) {
            progress(DownloadProgress { phase: "downloading", received, total });
            reported_at = Instant::now();
        }
    }
    progress(DownloadProgress { phase: "downloading", received, total });
    if received == 0 || total.is_some_and(|size| size != received) {
        return Err("更新包未下载完整，请重新下载".into());
    }
    progress(DownloadProgress { phase: "verifying", received, total });
    if format!("{:x}", digest.finalize()) != expected {
        return Err("安装包校验失败，请重新下载".into());
    }
    let destination = directory.join(filename);
    file.persist(&destination).map_err(|error| format!("保存更新包失败：{error}"))?;
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use std::{io::{Read, Write}, net::TcpListener};
    use sha2::{Digest, Sha256};
    use super::download_verified;

    fn response(bytes: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
            let mut request = [0; 2048];
            stream.read(&mut request).unwrap();
            let _ = stream.write_all(&bytes);
        });
        format!("http://{address}/update.dmg")
    }

    #[tokio::test]
    async fn reports_download_and_verification_before_returning_verified_file() {
        let dir = tempfile::tempdir().unwrap();
        let body = b"verified update package";
        let hash = format!("{:x}", Sha256::digest(body));
        let url = response([format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes(), body.to_vec()].concat());
        let mut progress = Vec::new();
        let path = download_verified(&reqwest::Client::new(), &url, dir.path(), "update.dmg", &hash, |value| progress.push(value)).await.unwrap();
        assert_eq!(std::fs::read(path).unwrap(), body);
        assert_eq!(progress.first().unwrap().received, 0);
        assert!(progress.iter().any(|value| value.phase == "downloading" && value.received == body.len() as u64));
        assert_eq!(progress.last().unwrap().phase, "verifying");
        assert_eq!(progress.last().unwrap().total, Some(body.len() as u64));
    }

    #[tokio::test]
    async fn unknown_length_stays_indeterminate_and_hash_failure_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let url = response(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n6\r\nbroken\r\n0\r\n\r\n".to_vec());
        let mut progress = Vec::new();
        let error = download_verified(&reqwest::Client::new(), &url, dir.path(), "update.dmg", &"a".repeat(64), |value| progress.push(value)).await.unwrap_err();
        assert!(error.contains("校验"));
        assert!(progress.iter().all(|value| value.total.is_none()));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn oversized_response_is_rejected_before_creating_package() {
        let dir = tempfile::tempdir().unwrap();
        let url = response(b"HTTP/1.1 200 OK\r\nContent-Length: 314572801\r\nConnection: close\r\n\r\n".to_vec());
        let error = download_verified(&reqwest::Client::new(), &url, dir.path(), "update.dmg", &"a".repeat(64), |_| {}).await.unwrap_err();
        assert!(error.contains("300"));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn interrupted_response_never_leaves_an_installable_package() {
        let dir = tempfile::tempdir().unwrap();
        let url = response(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nshort".to_vec());
        assert!(download_verified(&reqwest::Client::new(), &url, dir.path(), "update.dmg", &"a".repeat(64), |_| {}).await.is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
