use super::{DownloadProgress, LIMIT};
use reqwest::header::{ACCEPT_ENCODING, CONTENT_LENGTH, CONTENT_RANGE, IF_RANGE, RANGE};
use std::{io::Write, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicU64, Ordering}}, time::Duration};

pub(super) enum RangeError { Unsupported, Failed(String) }

pub(super) fn content_range(response: &reqwest::Response) -> Option<(u64, u64, u64)> {
    let value = response.headers().get(CONTENT_RANGE)?.to_str().ok()?.strip_prefix("bytes ")?;
    let (range, total) = value.split_once('/')?;
    let (start, end) = range.split_once('-')?;
    let (start, end, total) = (start.parse().ok()?, end.parse().ok()?, total.parse().ok()?);
    if start <= end && end < total { Some((start, end, total)) } else { None }
}

pub(super) fn part_count(total: u64) -> u64 { if total >= 8 * 1024 * 1024 { 4 } else { 1 } }
pub(super) fn part_path(cache: &Path, index: u64) -> PathBuf { cache.join(format!("{index}.part")) }

async fn fetch_part(
    client: reqwest::Client, url: String, path: PathBuf, start: u64, end: u64, total: u64,
    validator: Option<String>, received: Arc<AtomicU64>, transferred: Arc<AtomicU64>,
) -> Result<(), RangeError> {
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path)
        .map_err(|e| RangeError::Failed(format!("准备下载分片失败：{e}")))?;
    let mut last_error = String::new();
    for attempt in 0..3 {
        let offset = file.metadata().map_err(|e| RangeError::Failed(e.to_string()))?.len();
        if offset == end - start + 1 { return Ok(()); }
        let first = start + offset;
        let mut request = client.get(&url).header(ACCEPT_ENCODING, "identity").header(RANGE, format!("bytes={first}-{end}"));
        if let Some(value) = &validator { request = request.header(IF_RANGE, value); }
        let result = async {
            let mut response = request.send().await.map_err(|e| format!("下载中断：{e}"))?;
            if response.status().is_server_error() || response.status().as_u16() == 429 {
                return Err(format!("下载服务暂时不可用：{}", response.status()));
            }
            if response.status() != reqwest::StatusCode::PARTIAL_CONTENT
                || content_range(&response) != Some((first, end, total))
                || response.headers().get(CONTENT_LENGTH).is_some_and(|v| v.to_str().ok().and_then(|v| v.parse::<u64>().ok()) != Some(end - first + 1)) {
                return Ok(false);
            }
            let mut downloaded = 0;
            while let Some(chunk) = response.chunk().await.map_err(|e| format!("下载中断：{e}"))? {
                if downloaded + chunk.len() as u64 > end - first + 1 { return Ok(false); }
                file.write_all(&chunk).map_err(|e| format!("写入下载分片失败：{e}"))?;
                downloaded += chunk.len() as u64;
                received.fetch_add(chunk.len() as u64, Ordering::SeqCst);
                transferred.fetch_add(chunk.len() as u64, Ordering::SeqCst);
            }
            if downloaded != end - first + 1 { return Err("下载分片未完整接收".into()); }
            file.sync_all().map_err(|e| format!("保存下载分片失败：{e}"))?;
            Ok(true)
        }.await;
        match result {
            Ok(true) => return Ok(()),
            Ok(false) => return Err(RangeError::Unsupported),
            Err(error) => last_error = error,
        }
        if attempt < 2 { tokio::time::sleep(Duration::from_millis(200 * (attempt + 1))).await; }
    }
    Err(RangeError::Failed(format!("{last_error}；已保留下载进度，重试可继续。")))
}

pub(super) async fn download(
    client: &reqwest::Client, url: &str, cache: &Path, total: u64, validator: Option<&str>,
    guard: Arc<tokio::sync::OwnedMutexGuard<()>>, progress: &mut impl FnMut(DownloadProgress),
) -> Result<u64, (RangeError, u64)> {
    let count = part_count(total);
    let mut parts = Vec::new();
    let mut saved = 0;
    for index in 0..count {
        let (start, end) = (total * index / count, total * (index + 1) / count - 1);
        let path = part_path(cache, index);
        let size = match std::fs::metadata(&path) {
            Ok(value) if value.len() <= end - start + 1 => value.len(),
            Ok(_) => { std::fs::remove_file(&path).map_err(|e| (RangeError::Failed(e.to_string()), 0))?; 0 },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
            Err(e) => return Err((RangeError::Failed(e.to_string()), 0)),
        };
        saved += size;
        if size < end - start + 1 { parts.push((path, start, end)); }
    }
    if saved > LIMIT { return Err((RangeError::Failed("安装包超过 300 MB".into()), 0)); }
    let received = Arc::new(AtomicU64::new(saved));
    let transferred = Arc::new(AtomicU64::new(0));
    let report = |progress: &mut dyn FnMut(DownloadProgress)| progress(DownloadProgress {
        phase: "downloading", received: received.load(Ordering::SeqCst), total: Some(total), transferred: transferred.load(Ordering::SeqCst),
    });
    report(progress);
    let mut tasks = tokio::task::JoinSet::new();
    for (path, start, end) in parts {
        let (client, url, validator, received, transferred, guard) =
            (client.clone(), url.to_owned(), validator.map(str::to_owned), received.clone(), transferred.clone(), guard.clone());
        tasks.spawn(async move {
            // 取消主任务时，分片退出前仍持有目录锁，防止重试与旧文件写入重叠。
            let _guard = guard;
            fetch_part(client, url, path, start, end, total, validator, received, transferred).await
        });
    }
    let mut timer = tokio::time::interval(Duration::from_millis(150));
    while !tasks.is_empty() {
        tokio::select! {
            result = tasks.join_next() => {
                let failure = match result {
                    Some(Ok(Ok(()))) | None => None,
                    Some(Ok(Err(error))) => Some(error),
                    Some(Err(error)) => Some(RangeError::Failed(format!("下载分片中断：{error}"))),
                };
                if let Some(error) = failure {
                    tasks.abort_all();
                    while tasks.join_next().await.is_some() {}
                    report(progress);
                    return Err((error, transferred.load(Ordering::SeqCst)));
                }
            }
            _ = timer.tick() => report(progress),
        }
    }
    report(progress);
    Ok(transferred.load(Ordering::SeqCst))
}
