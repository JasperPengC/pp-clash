//! Local controller requests stay in the Rust host even when the WebView is hidden.
use crate::{mihomo, KernelState};
use ppclash_core::{target_latency, AppEvent, LatencyTask};
use serde_json::Value;
use tauri::Manager;

async fn probe(port: u16, secret: &str, task: &LatencyTask) -> Option<u64> {
    let base = format!("http://127.0.0.1:{port}");
    let name =
        percent_encoding::utf8_percent_encode(&task.node_id, percent_encoding::NON_ALPHANUMERIC);
    let target =
        percent_encoding::utf8_percent_encode(&task.target, percent_encoding::NON_ALPHANUMERIC);
    let github = task.target == ppclash_core::group_latency_target("GitHub");
    let expected = if github { "&expected=200" } else { "" };
    let node = format!("/proxies/{name}");
    let path = format!("{node}/delay?url={target}&timeout=3000{expected}");
    let raw = mihomo::request(&base, secret, "GET", &path, None)
        .await
        .ok()?;
    let delay = serde_json::from_str::<Value>(&raw).ok()?["delay"]
        .as_u64()
        .filter(|d| *d > 0)?;
    if !github {
        return Some(delay);
    }
    // A positive delay alone does not prove that expected=200 matched.
    let raw = mihomo::request(&base, secret, "GET", &node, None)
        .await
        .ok()?;
    let proxy = serde_json::from_str::<Value>(&raw).ok()?;
    let entry = &proxy["extra"][&task.target];
    if !entry
        .get("Alive")
        .or_else(|| entry.get("alive"))?
        .as_bool()?
    {
        return None;
    }
    target_latency(&proxy, &task.target).map(u64::from)
}

pub fn measure(
    app: tauri::AppHandle,
    connection: u64,
    batch: u64,
    session: String,
    task: LatencyTask,
) {
    tauri::async_runtime::spawn(async move {
        let bridge = app.state::<crate::desktop::Bridge>();
        let port = *app.state::<KernelState>().controller_port.lock().await;
        let secret = app
            .state::<KernelState>()
            .controller_secret
            .lock()
            .await
            .clone();
        let delay = if bridge.accepts(connection, &session, &task) {
            probe(port, &secret, &task).await
        } else {
            None
        };
        let _ = bridge.reply(connection, AppEvent::Measured { batch, task, delay });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    #[tokio::test]
    async fn github_requires_success_for_the_same_target() {
        for alive in [false, true] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let target = ppclash_core::group_latency_target("开发");
            let server = std::thread::spawn(move || {
                for i in 0..2 {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut reader = BufReader::new(&stream);
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    assert!(line.starts_with("GET /proxies/A%2FB"));
                    if i == 0 {
                        assert!(line.contains("timeout=3000&expected=200"));
                    }
                    loop {
                        line.clear();
                        if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                            break;
                        }
                    }
                    let body = if i == 0 {serde_json::json!({"delay":90})} else {serde_json::json!({"extra":{(target):{"Alive":alive,"History":[{"delay":80}]}}})}.to_string();
                    write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
                        body.len(),
                        body
                    )
                    .unwrap();
                }
            });
            let result = probe(
                port,
                "",
                &LatencyTask {
                    node_id: "A/B".into(),
                    target: target.into(),
                },
            )
            .await;
            assert_eq!(result, alive.then_some(80));
            server.join().unwrap();
        }
    }
}
