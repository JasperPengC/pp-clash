//! Read-only monitoring and connection actions use the host's existing controller.
use crate::{desktop::Bridge, kernel, mihomo, KernelState};
use ppclash_core::{AppEvent, ToolRow};
use serde::Deserialize;
use std::collections::BTreeMap;
use tauri::Manager;

fn row(title: impl Into<String>, detail: impl Into<String>) -> ToolRow {
    ToolRow {
        title: title.into(),
        detail: detail.into(),
        ..Default::default()
    }
}
fn bytes(value: u64) -> String {
    let mut n = value as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if n < 1024. || unit == "TB" {
            return format!("{n:.1} {unit}");
        }
        n /= 1024.;
    }
    unreachable!()
}
fn usage(up: u64, down: u64) -> String {
    format!("↑ {}    ↓ {}", bytes(up), bytes(down))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Connections {
    upload_total: u64,
    download_total: u64,
    connections: Option<Vec<Connection>>,
}
#[derive(Deserialize)]
struct Connection {
    id: String,
    metadata: Metadata,
    upload: u64,
    download: u64,
    chains: Option<Vec<String>>,
    #[serde(default)]
    rule: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Metadata {
    host: String,
    process: String,
    #[serde(rename = "destinationIP")]
    ip: Option<String>,
}
fn rows(data: Connections, traffic: bool) -> Vec<ToolRow> {
    let mut result = vec![];
    let mut totals = BTreeMap::<String, (u64, u64)>::new();
    for c in data.connections.unwrap_or_default() {
        let process = if c.metadata.process.is_empty() {
            "未知进程".into()
        } else {
            c.metadata.process
        };
        if traffic {
            let entry = totals.entry(process).or_default();
            entry.0 = entry.0.saturating_add(c.upload);
            entry.1 = entry.1.saturating_add(c.download);
        } else {
            let host = if c.metadata.host.is_empty() {
                c.metadata.ip.unwrap_or_else(|| "未知地址".into())
            } else {
                c.metadata.host
            };
            let route = c.chains.unwrap_or_default().join(" → ");
            let mut item = row(
                host,
                format!(
                    "{process}   {route}   {}   {}",
                    c.rule,
                    usage(c.upload, c.download)
                ),
            );
            item.button = Some("断开".into());
            item.key = Some(c.id);
            result.push(item);
        }
    }
    if traffic {
        result.push(row(
            "累计流量",
            usage(data.upload_total, data.download_total),
        ));
        let mut sorted: Vec<_> = totals.into_iter().collect();
        sorted.sort_by_key(|(_, (up, down))| std::cmp::Reverse(up.saturating_add(*down)));
        result.extend(
            sorted
                .into_iter()
                .map(|(name, (up, down))| row(name, usage(up, down))),
        );
    }
    result
}
async fn load(
    app: &tauri::AppHandle,
    page: &str,
    key: Option<String>,
) -> Result<Vec<ToolRow>, String> {
    if page == "logs" {
        return Ok(kernel::read_kernel_log(400)
            .await?
            .lines()
            .rev()
            .filter(|l| !l.is_empty())
            .map(|line| row(line, ""))
            .collect());
    }
    if !app.state::<Bridge>().running() {
        return Ok(vec![row("内核未连接", "请先从概览启动连接")]);
    }
    let state = app.state::<KernelState>();
    let port = *state.controller_port.lock().await;
    let secret = state.controller_secret.lock().await.clone();
    let base = format!("http://127.0.0.1:{port}");
    if let Some(id) = key.filter(|id| page == "connections" && !id.is_empty()) {
        let id = percent_encoding::utf8_percent_encode(&id, percent_encoding::NON_ALPHANUMERIC);
        mihomo::request(
            &base,
            &secret,
            "DELETE",
            &format!("/connections/{id}"),
            None,
        )
        .await?;
    }
    let raw = mihomo::request(&base, &secret, "GET", "/connections", None).await?;
    let data = serde_json::from_str(&raw).map_err(|_| "无法读取连接列表")?;
    Ok(rows(data, page == "traffic"))
}

pub fn request(
    app: tauri::AppHandle,
    connection: u64,
    page: String,
    request: u64,
    key: Option<String>,
) {
    tauri::async_runtime::spawn(async move {
        let (rows, error) = match load(&app, &page, key).await {
            Ok(rows) => (rows, None),
            Err(_) => (vec![], Some("读取失败，请检查内核状态后重试".into())),
        };
        let _ = app.state::<Bridge>().reply(
            connection,
            AppEvent::Tool {
                page,
                request,
                rows,
                error,
            },
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn connection_rows_preserve_identity_and_aggregate_active_processes() {
        let raw = serde_json::json!({"uploadTotal":55,"downloadTotal":43,"connections":[
            {"id":"first","metadata":{"process":"test","host":"example.org"},"upload":1,"download":2},
            {"id":"second","metadata":{"process":"test","destinationIP":"127.0.0.1"},"upload":3,"download":4}
        ]});
        let list = rows(serde_json::from_value(raw.clone()).unwrap(), false);
        assert_eq!(list[1].key.as_deref(), Some("second"));
        assert_eq!(list[1].title, "127.0.0.1");
        let list = rows(serde_json::from_value(raw).unwrap(), true);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].detail, usage(55, 43));
        assert_eq!(list[1].detail, usage(4, 6));
    }
}
