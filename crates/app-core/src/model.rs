use serde::{Deserialize, Serialize};
use serde_json::Value;

// 与 state.json、托盘共用的只读摘要。忽略 raw、url 和控制器凭据。
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub name: String,
    #[serde(default, rename = "type")]
    pub kind: String,
    pub delay: Option<u32>,
    pub selected: bool,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub now: Option<String>,
    pub manual: bool,
    pub total: usize,
    pub nodes: Vec<Node>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub userinfo: Option<Quota>,
    #[serde(default)]
    pub updated_at: Option<f64>,
    #[serde(default)]
    pub source_type: Option<String>,
    #[serde(default)]
    pub use_proxy: bool,
    #[serde(default)]
    pub auto_update_hours: Option<u32>,
    #[serde(default)]
    pub update_interval_hours: Option<f64>,
    #[serde(default)]
    pub revision: Option<String>,
    #[serde(default)]
    pub source_label: Option<String>,
    #[serde(default)]
    pub expiry_label: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Quota {
    pub upload: f64,
    pub download: f64,
    pub total: f64,
    pub expire: f64,
}

pub fn group_latency_target(group: &str) -> &'static str {
    // 与前端 isStableEgressName 一致，只给 GitHub/开发分组使用独立目标。
    let lower = group.to_lowercase();
    if lower
        .match_indices("git")
        .any(|(index, _)| lower[index + 3..].trim_start().starts_with("hub"))
        || ["代码", "开发", "程序", "固定出口"]
            .iter()
            .any(|name| group.contains(name))
    {
        "https://github.com/robots.txt"
    } else {
        "https://www.google.com/generate_204"
    }
}

pub fn target_latency(proxy: &Value, target: &str) -> Option<u32> {
    // 通用 history 不含目标来源，不能用于当前分组的延迟。
    let state = proxy.get("extra")?.get(target)?;
    if state.get("Alive").and_then(Value::as_bool) == Some(false)
        || state.get("alive").and_then(Value::as_bool) == Some(false)
    {
        return None;
    }
    let delay = state
        .get("History")
        .or_else(|| state.get("history"))?
        .as_array()?
        .last()?
        .get("delay")?
        .as_u64()?;
    u32::try_from(delay).ok().filter(|delay| *delay > 0)
}

pub fn group_summaries(v: &Value, order: &[String]) -> Vec<Group> {
    let Some(proxies) = v.get("proxies").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut groups: Vec<Group> = proxies
        .iter()
        .filter_map(|(name, info)| {
            let kind = info.get("type").and_then(Value::as_str).unwrap_or("");
            // 未知类型只要具有 all，也保留为只读策略，不能猜测选择语义。
            if !matches!(
                kind,
                "Selector" | "URLTest" | "Fallback" | "LoadBalance" | "Relay"
            ) && !info.get("all").is_some_and(Value::is_array)
            {
                return None;
            }
            let mut seen = std::collections::HashSet::new();
            let all: Vec<&str> = info
                .get("all")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|name| !name.is_empty() && seen.insert(*name))
                .collect();
            let now = if matches!(kind, "Selector" | "URLTest" | "Fallback") {
                info.get("now")
                    .and_then(Value::as_str)
                    .filter(|name| all.contains(name))
            } else {
                None
            };
            // 保留全部候选与原顺序；面板负责虚拟渲染，不在数据层截断。
            let target = group_latency_target(name);
            Some(Group {
                name: name.clone(),
                kind: kind.to_string(),
                now: now.map(String::from),
                manual: kind == "Selector",
                total: all.len(),
                nodes: all
                    .iter()
                    .copied()
                    .map(|candidate| Node {
                        name: candidate.to_string(),
                        kind: proxies
                            .get(candidate)
                            .and_then(|node| node.get("type"))
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .into(),
                        selected: now == Some(candidate),
                        delay: proxies
                            .get(candidate)
                            .and_then(|node| target_latency(node, target)),
                    })
                    .collect(),
            })
        })
        .collect();
    let positions: std::collections::HashMap<&str, usize> = order
        .iter()
        .enumerate()
        .map(|(index, name)| (name.as_str(), index))
        .collect();
    // /proxies 的对象没有订阅原序。未同步到的额外组稳定按名字尾附，GLOBAL最后。
    groups.sort_by(|a, b| {
        positions
            .get(a.name.as_str())
            .copied()
            .unwrap_or(usize::MAX)
            .cmp(
                &positions
                    .get(b.name.as_str())
                    .copied()
                    .unwrap_or(usize::MAX),
            )
            .then_with(|| (a.name == "GLOBAL").cmp(&(b.name == "GLOBAL")))
            .then_with(|| a.name.cmp(&b.name))
    });
    groups
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AppStatus {
    #[default]
    Stopped,
    Starting,
    Running,
    Stopping,
    Failed,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub phase: AppStatus,
    pub generation: Option<String>,
    #[serde(default)]
    pub elevation_prompt: bool,
    pub app_version: Option<String>,
    pub advanced_mode: Option<bool>,
    pub route_group: Option<String>,
    #[serde(default)]
    pub update_available: bool,
    #[serde(default)]
    pub connected_at: Option<u64>,
    pub session: String,
    pub active_id: Option<String>,
    pub profiles: Vec<Profile>,
    pub groups: Vec<Group>,
    pub mode: String,
    pub sys_proxy: bool,
    pub tun: bool,
    pub busy: bool,
    pub refreshing: Vec<String>,
    pub errors: std::collections::HashMap<String, String>,
    pub notice: Option<String>,
    pub mixed_port: u16,
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub text_size: String,
    #[serde(default)]
    pub hidden_extensions: Vec<String>,
    pub fixed: std::collections::HashMap<String, String>,
    pub counts: std::collections::HashMap<String, usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum AppCommand {
    Ready,
    PinExtension {
        id: String,
        pinned: bool,
    },
    Tool {
        page: String,
        request: u64,
        key: Option<String>,
    },
    Elevation {
        confirm: bool,
    },
    Start,
    Stop,
    Restart,
    Proxy {
        enabled: bool,
    },
    Tun {
        enabled: bool,
    },
    Mode {
        mode: String,
    },
    Import {
        request: u64,
        url: String,
        proxy: bool,
    },
    ImportFile,
    EditProfile {
        request: u64,
        revision: Option<String>,
        replacement: Option<String>,
        relink: bool,
        id: String,
        name: String,
        proxy: bool,
        hours: Option<u32>,
    },
    MoveProfile {
        id: String,
        direction: i8,
    },
    RemoveProfile {
        id: String,
    },
    Activate {
        id: String,
    },
    Refresh {
        id: String,
    },
    Select {
        group: String,
        node: String,
    },
    Fixed {
        group: String,
        node: String,
    },
    Open {
        page: String,
    },
    Quit,
    Close,
    Measure {
        batch: u64,
        session: String,
        task: crate::LatencyTask,
    },
    Publish {
        session: String,
        results: Vec<crate::LatencyUpdate>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum AppEvent {
    Focus {
        page: Option<String>,
    },
    State {
        data: Box<Snapshot>,
    },
    Rates {
        up: f64,
        down: f64,
    },
    Measured {
        batch: u64,
        task: crate::LatencyTask,
        delay: Option<u64>,
    },
    ProfileResult {
        request: u64,
        error: Option<String>,
    },
    Failure {
        message: String,
    },
    Tool {
        page: String,
        request: u64,
        rows: Vec<ToolRow>,
        error: Option<String>,
    },
    Shutdown,
}
#[derive(Default, Serialize, Deserialize)]
pub struct RowEditor {
    pub value: String,
    pub input: String,
    pub multiline: bool,
    pub save: String,
    pub remove: Option<String>,
    pub up: Option<String>,
}
#[derive(Default, Serialize, Deserialize)]
pub struct ToolRow {
    pub checked: Option<bool>,
    pub editor: Option<RowEditor>,
    pub title: String,
    pub detail: String,
    pub button: Option<String>,
    pub input: Option<String>,
    pub confirm: Option<String>,
    pub key: Option<String>,
}
