use super::download_verified;
use sha2::{Digest, Sha256};
use std::{io::{Read, Write}, net::{TcpListener, TcpStream}, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicUsize, Ordering}}, time::Duration};

struct Server {
    url: String,
    requests: Arc<Mutex<Vec<Option<String>>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Server {
    fn new(handler: impl Fn(Option<&str>, &mut TcpStream) + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/update.dmg", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (log, done, handler) = (requests.clone(), stop.clone(), Arc::new(handler));
        let thread = std::thread::spawn(move || {
            let mut workers = Vec::new();
            while !done.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream.set_nonblocking(false).unwrap();
                        let (log, handler) = (log.clone(), handler.clone());
                        workers.push(std::thread::spawn(move || {
                            stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                            let mut bytes = Vec::new();
                            let mut chunk = [0; 1024];
                            while !bytes.windows(4).any(|w| w == b"\r\n\r\n") && bytes.len() < 8192 {
                                let Ok(count) = stream.read(&mut chunk) else { return; };
                                if count == 0 { return; }
                                bytes.extend_from_slice(&chunk[..count]);
                            }
                            let request = String::from_utf8_lossy(&bytes);
                            let range = request.lines().find_map(|line| line.split_once(':')
                                .filter(|(name, _)| name.eq_ignore_ascii_case("range")).map(|(_, value)| value.trim()));
                            log.lock().unwrap().push(range.map(str::to_owned));
                            handler(range, &mut stream);
                        }));
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(2)),
                    Err(error) => panic!("{error}"),
                }
            }
            for worker in workers { worker.join().unwrap(); }
        });
        Self { url, requests, stop, thread: Some(thread) }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.thread.take().unwrap().join().unwrap();
    }
}

fn bounds(range: &str, total: usize) -> (usize, usize) {
    let (start, end) = range.strip_prefix("bytes=").unwrap().split_once('-').unwrap();
    (start.parse().unwrap(), if end.is_empty() { total - 1 } else { end.parse().unwrap() })
}

fn reply(stream: &mut TcpStream, body: &[u8], range: Option<&str>, truncate: bool, wrong_range: bool) {
    let (start, end) = range.map(|value| bounds(value, body.len())).unwrap_or((0, body.len() - 1));
    let header = match range {
        Some(_) => format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {}-{}/{}\r\n", start + usize::from(wrong_range), end, body.len()),
        None => "HTTP/1.1 200 OK\r\n".into(),
    };
    let count = end - start + 1;
    let _ = write!(stream, "{header}Content-Length: {count}\r\nETag: \"release-1\"\r\nConnection: close\r\n\r\n");
    let sent = if truncate { count.min(2048) } else { count };
    let _ = stream.write_all(&body[start..start + sent]);
    if truncate { std::thread::sleep(Duration::from_millis(20)); }
}

fn client() -> reqwest::Client { reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(5)).build().unwrap() }
fn hash(body: &[u8]) -> String { format!("{:x}", Sha256::digest(body)) }

#[tokio::test]
async fn retries_continue_saved_ranges_after_an_interruption() {
    let body = Arc::new(vec![42u8; 64 * 1024]);
    let interrupted = Arc::new(AtomicBool::new(true));
    let (payload, fail) = (body.clone(), interrupted.clone());
    let server = Server::new(move |range, stream| reply(stream, &payload, range,
        range != Some("bytes=0-0") && fail.load(Ordering::SeqCst), false));
    let dir = tempfile::tempdir().unwrap();
    assert!(download_verified(&client(), &server.url, dir.path(), "update.dmg", &hash(&body), |_| {}).await.is_err());
    assert!(!dir.path().join("update.dmg").exists());
    interrupted.store(false, Ordering::SeqCst);
    server.requests.lock().unwrap().clear();
    let mut progress = Vec::new();
    let path = download_verified(&client(), &server.url, dir.path(), "update.dmg", &hash(&body), |value| progress.push(value)).await.unwrap();
    assert_eq!(std::fs::read(path).unwrap(), *body);
    assert!(progress.first().unwrap().received > 0, "重试必须从缓存进度开始");
    assert!(server.requests.lock().unwrap().iter().flatten().filter(|range| range.as_str() != "bytes=0-0")
        .any(|range| bounds(range, body.len()).0 > 0), "必须发送续传区间");
}

#[tokio::test]
async fn large_packages_use_at_most_four_parallel_ranges() {
    let body = Arc::new(vec![73u8; 8 * 1024 * 1024]);
    let active = Arc::new(AtomicUsize::new(0));
    let maximum = Arc::new(AtomicUsize::new(0));
    let (payload, running, peak) = (body.clone(), active.clone(), maximum.clone());
    let server = Server::new(move |range, stream| {
        if range != Some("bytes=0-0") {
            let value = running.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(value, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(60));
            reply(stream, &payload, range, false, false);
            running.fetch_sub(1, Ordering::SeqCst);
        } else { reply(stream, &payload, range, false, false); }
    });
    let dir = tempfile::tempdir().unwrap();
    let path = download_verified(&client(), &server.url, dir.path(), "update.dmg", &hash(&body), |_| {}).await.unwrap();
    assert_eq!(std::fs::read(path).unwrap(), *body);
    assert!(maximum.load(Ordering::SeqCst) > 1 && maximum.load(Ordering::SeqCst) <= 4);
    assert_eq!(server.requests.lock().unwrap().iter().flatten().filter(|r| r.as_str() != "bytes=0-0").count(), 4);
}

#[tokio::test]
async fn ignored_or_incorrect_ranges_fall_back_to_a_verified_full_download() {
    for wrong_range in [false, true] {
        let body = Arc::new(vec![91u8; 64 * 1024]);
        let payload = body.clone();
        let server = Server::new(move |range, stream| {
            if range == Some("bytes=0-0") { reply(stream, &payload, range, false, false); }
            else { reply(stream, &payload, if wrong_range { range } else { None }, false, wrong_range && range.is_some()); }
        });
        let dir = tempfile::tempdir().unwrap();
        let path = download_verified(&client(), &server.url, dir.path(), "update.dmg", &hash(&body), |_| {}).await.unwrap();
        assert_eq!(std::fs::read(path).unwrap(), *body);
        assert!(server.requests.lock().unwrap().iter().any(Option::is_none));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}

#[tokio::test]
async fn changed_release_hash_does_not_reuse_previous_ranges() {
    let old = vec![11u8; 64 * 1024];
    let new = vec![12u8; 64 * 1024];
    let changed = Arc::new(AtomicBool::new(false));
    let switch = changed.clone();
    let server = Server::new(move |range, stream| {
        let updated = switch.load(Ordering::SeqCst);
        reply(stream, if updated { &new } else { &old }, range, !updated && range != Some("bytes=0-0"), false);
    });
    let dir = tempfile::tempdir().unwrap();
    assert!(download_verified(&client(), &server.url, dir.path(), "update.dmg", &hash(&vec![11u8; 64 * 1024]), |_| {}).await.is_err());
    changed.store(true, Ordering::SeqCst);
    let mut progress = Vec::new();
    let path = download_verified(&client(), &server.url, dir.path(), "update.dmg", &hash(&vec![12u8; 64 * 1024]), |value| progress.push(value)).await.unwrap();
    assert_eq!(std::fs::read(path).unwrap(), vec![12u8; 64 * 1024]);
    assert_eq!(progress.first().unwrap().received, 0);
}

#[tokio::test]
async fn concurrent_downloads_cannot_write_the_same_cache() {
    let body = b"verified update";
    let server = Server::new(move |range, stream| { std::thread::sleep(Duration::from_millis(60)); reply(stream, body, range, false, false); });
    let dir = tempfile::tempdir().unwrap();
    let client = client();
    let expected = hash(body);
    let (first, second) = tokio::join!(
        download_verified(&client, &server.url, dir.path(), "update.dmg", &expected, |_| {}),
        download_verified(&client, &server.url, dir.path(), "update.dmg", &expected, |_| {}),
    );
    assert!(first.is_ok());
    assert!(second.unwrap_err().contains("正在下载"));
}

#[tokio::test]
async fn bad_range_checksum_removes_cache_and_never_publishes_a_package() {
    let server = Server::new(|range, stream| reply(stream, b"invalid update", range, false, false));
    let dir = tempfile::tempdir().unwrap();
    let error = download_verified(&client(), &server.url, dir.path(), "update.dmg", &"a".repeat(64), |_| {}).await.unwrap_err();
    assert!(error.contains("校验"));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn rejected_or_truncated_probe_falls_back_to_a_full_download() {
    for status in [400, 416, 206] {
        let server = Server::new(move |range, stream| {
            if range.is_some() {
                if status == 206 {
                    let _ = write!(stream, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-0/14\r\nContent-Length: 1\r\nConnection: close\r\n\r\n");
                } else { let _ = write!(stream, "HTTP/1.1 {status} Rejected\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"); }
            } else { reply(stream, b"verified update", None, false, false); }
        });
        let dir = tempfile::tempdir().unwrap();
        let body = b"verified update";
        let path = download_verified(&client(), &server.url, dir.path(), "update.dmg", &hash(body), |_| {}).await.unwrap();
        assert_eq!(std::fs::read(path).unwrap(), body);
        assert!(server.requests.lock().unwrap().iter().any(Option::is_none));
    }
}

#[tokio::test]
async fn resume_reports_cached_bytes_separately_from_transferred_bytes() {
    let body = Arc::new(vec![42u8; 64 * 1024]);
    let interrupted = Arc::new(AtomicBool::new(true));
    let (payload, fail) = (body.clone(), interrupted.clone());
    let server = Server::new(move |range, stream| reply(stream, &payload, range,
        range != Some("bytes=0-0") && fail.load(Ordering::SeqCst), false));
    let dir = tempfile::tempdir().unwrap();
    assert!(download_verified(&client(), &server.url, dir.path(), "update.dmg", &hash(&body), |_| {}).await.is_err());
    interrupted.store(false, Ordering::SeqCst);
    let mut progress = Vec::new();
    download_verified(&client(), &server.url, dir.path(), "update.dmg", &hash(&body), |value| progress.push(value)).await.unwrap();
    let saved = progress.first().unwrap().received;
    assert!(saved > 0);
    assert_eq!(progress.first().unwrap().transferred, 0);
    assert_eq!(progress.last().unwrap().transferred, body.len() as u64 - saved);
}
