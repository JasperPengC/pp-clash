use std::{collections::HashMap, io::{Read, Seek, Write}, path::{Path, PathBuf}, sync::{Arc, Mutex, OnceLock, Weak}, time::{Duration, Instant}};
use reqwest::header::{ACCEPT_ENCODING, ETAG, LAST_MODIFIED, RANGE};
use sha2::{Digest, Sha256};
use tauri::Emitter;

#[path = "update_download_range.rs"]
mod ranges;
const LIMIT: u64 = 300 * 1024 * 1024;

#[derive(Clone, serde::Serialize)]
pub struct DownloadProgress {
    pub phase: &'static str,
    pub received: u64,
    pub total: Option<u64>,
    pub transferred: u64,
}

pub fn report_progress(app: &tauri::AppHandle, download_id: &str, progress: DownloadProgress) {
    let _ = app.emit("app-update://progress", serde_json::json!({
        "downloadId": download_id, "phase": progress.phase,
        "received": progress.received, "total": progress.total, "transferred": progress.transferred,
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
    let guard = download_guard(directory)?;
    let response = match client.get(url).header(ACCEPT_ENCODING, "identity").header(RANGE, "bytes=0-0").send().await {
        Ok(response) if matches!(response.status(), reqwest::StatusCode::OK | reqwest::StatusCode::PARTIAL_CONTENT) => response,
        _ => return download_full(client, url, directory, filename, &expected, 0, &mut progress).await,
    };
    let range = if response.status() == reqwest::StatusCode::PARTIAL_CONTENT { ranges::content_range(&response) } else { None };
    if range.is_some_and(|(_, _, size)| size > LIMIT) { return Err("安装包超过 300 MB".into()); }
    if let Some((0, 0, total)) = range.filter(|_| response.content_length() == Some(1)) {
        let validator = response.headers().get(ETAG).and_then(|v| v.to_str().ok()).filter(|v| !v.starts_with("W/"))
            .or_else(|| response.headers().get(LAST_MODIFIED).and_then(|v| v.to_str().ok())).map(str::to_owned);
        let mut response = response;
        let mut probe_size = 0;
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => { probe_size += chunk.len(); if probe_size > 1 { break; } }
                Ok(None) => break,
                Err(_) => return download_full(client, url, directory, filename, &expected, 0, &mut progress).await,
            }
        }
        if probe_size == 1 {
            std::fs::create_dir_all(directory).map_err(|e| format!("准备下载目录失败：{e}"))?;
            let key = format!("{:x}", Sha256::digest(format!("{url}\n{expected}")));
            let cache = directory.join(format!(".partial-{key}"));
            prepare_cache(directory, &cache, &Manifest { total, validator: validator.clone() })?;
            match ranges::download(client, url, &cache, total, validator.as_deref(), guard.clone(), &mut progress).await {
                Ok(transferred) => {
                    let mut file = tempfile::NamedTempFile::new_in(directory).map_err(|e| format!("准备更新文件失败：{e}"))?;
                    for index in 0..ranges::part_count(total) {
                        let mut part = std::fs::File::open(ranges::part_path(&cache, index)).map_err(|e| format!("读取下载分片失败：{e}"))?;
                        std::io::copy(&mut part, &mut file).map_err(|e| format!("合并下载分片失败：{e}"))?;
                    }
                    let result = verify_and_save(file, directory, filename, &expected, Some(total), transferred, &mut progress);
                    // 下载完成后的缓存不再用于续传；校验失败也必须清除坏分片。
                    let _ = std::fs::remove_dir_all(&cache);
                    return result;
                }
                Err((ranges::RangeError::Failed(error), _)) => return Err(error),
                Err((ranges::RangeError::Unsupported, transferred)) => {
                    std::fs::remove_dir_all(&cache).map_err(|e| format!("重置下载缓存失败：{e}"))?;
                    return download_full(client, url, directory, filename, &expected, transferred, &mut progress).await;
                }
            }
        }
        return download_full(client, url, directory, filename, &expected, 0, &mut progress).await;
    }
    if response.status() == reqwest::StatusCode::PARTIAL_CONTENT {
        return download_full(client, url, directory, filename, &expected, 0, &mut progress).await;
    }
    save_full(response, directory, filename, &expected, 0, &mut progress).await
}

fn download_guard(directory: &Path) -> Result<Arc<tokio::sync::OwnedMutexGuard<()>>, String> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Weak<tokio::sync::Mutex<()>>>>> = OnceLock::new();
    let lock = {
        let mut locks = LOCKS.get_or_init(Default::default).lock().map_err(|_| "下载锁不可用")?;
        locks.retain(|_, value| value.strong_count() > 0);
        match locks.get(directory).and_then(Weak::upgrade) {
            Some(value) => value,
            None => { let value = Arc::new(tokio::sync::Mutex::new(())); locks.insert(directory.to_owned(), Arc::downgrade(&value)); value }
        }
    };
    lock.try_lock_owned().map(Arc::new).map_err(|_| "更新包正在下载".into())
}

#[derive(serde::Serialize, serde::Deserialize, PartialEq)]
struct Manifest { total: u64, validator: Option<String> }

fn prepare_cache(directory: &Path, cache: &Path, manifest: &Manifest) -> Result<(), String> {
    for entry in std::fs::read_dir(directory).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if entry.path() != cache && name.strip_prefix(".partial-").is_some_and(|v| v.len() == 64 && v.chars().all(|c| c.is_ascii_hexdigit())) && entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            std::fs::remove_dir_all(entry.path()).map_err(|e| format!("清理旧下载缓存失败：{e}"))?;
        }
    }
    let stored = std::fs::read(cache.join("manifest.json")).ok().and_then(|v| serde_json::from_slice::<Manifest>(&v).ok());
    if stored.as_ref() != Some(manifest) && cache.exists() { std::fs::remove_dir_all(cache).map_err(|e| e.to_string())?; }
    std::fs::create_dir_all(cache).map_err(|e| format!("准备下载缓存失败：{e}"))?;
    let mut file = tempfile::NamedTempFile::new_in(cache).map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut file, manifest).map_err(|e| e.to_string())?;
    file.persist(cache.join("manifest.json")).map_err(|e| format!("保存下载缓存失败：{e}"))?;
    Ok(())
}

async fn download_full(client: &reqwest::Client, url: &str, directory: &Path, filename: &str, expected: &str, transferred: u64, progress: &mut impl FnMut(DownloadProgress)) -> Result<PathBuf, String> {
    let response = client.get(url).header(ACCEPT_ENCODING, "identity").send().await.map_err(|e| format!("下载失败：{e}"))?
        .error_for_status().map_err(|e| format!("下载失败：{e}"))?;
    save_full(response, directory, filename, expected, transferred, progress).await
}

async fn save_full(mut response: reqwest::Response, directory: &Path, filename: &str, expected: &str, mut transferred: u64, progress: &mut impl FnMut(DownloadProgress)) -> Result<PathBuf, String> {
    if response.status() == reqwest::StatusCode::PARTIAL_CONTENT { return Err("服务器返回了不完整的安装包，请重试".into()); }
    let total = response.content_length();
    if total.is_some_and(|size| size > LIMIT) { return Err("安装包超过 300 MB".into()); }
    std::fs::create_dir_all(directory).map_err(|error| format!("准备下载目录失败：{error}"))?;
    let mut file = tempfile::NamedTempFile::new_in(directory).map_err(|error| format!("准备更新文件失败：{error}"))?;
    let mut received = 0u64;
    let mut reported_at = Instant::now();
    progress(DownloadProgress { phase: "downloading", received, total, transferred });
    while let Some(chunk) = response.chunk().await.map_err(|error| format!("下载中断：{error}"))? {
        received += chunk.len() as u64;
        if received > LIMIT { return Err("安装包超过 300 MB".into()); }
        file.write_all(&chunk).map_err(|error| format!("写入更新包失败：{error}"))?;
        transferred += chunk.len() as u64;
        if reported_at.elapsed() >= Duration::from_millis(150) {
            progress(DownloadProgress { phase: "downloading", received, total, transferred });
            reported_at = Instant::now();
        }
    }
    progress(DownloadProgress { phase: "downloading", received, total, transferred });
    if received == 0 || total.is_some_and(|size| size != received) {
        return Err("更新包未下载完整，请重新下载".into());
    }
    verify_and_save(file, directory, filename, expected, total, transferred, progress)
}

fn verify_and_save(mut file: tempfile::NamedTempFile, directory: &Path, filename: &str, expected: &str, total: Option<u64>, transferred: u64, progress: &mut impl FnMut(DownloadProgress)) -> Result<PathBuf, String> {
    let received = file.as_file().metadata().map_err(|e| e.to_string())?.len();
    if received == 0 || received > LIMIT || total.is_some_and(|size| size != received) { return Err("更新包未下载完整，请重新下载".into()); }
    progress(DownloadProgress { phase: "verifying", received, total, transferred });
    file.rewind().map_err(|e| e.to_string())?;
    let mut digest = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|e| format!("读取更新包失败：{e}"))?;
        if count == 0 { break; }
        digest.update(&buffer[..count]);
    }
    if format!("{:x}", digest.finalize()) != expected {
        return Err("安装包校验失败，请重新下载".into());
    }
    file.as_file().sync_all().map_err(|e| format!("保存更新包失败：{e}"))?;
    let destination = directory.join(filename);
    file.persist(&destination).map_err(|error| format!("保存更新包失败：{error}"))?;
    Ok(destination)
}

#[cfg(test)]
#[path = "update_download_tests.rs"]
mod resume_tests;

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
