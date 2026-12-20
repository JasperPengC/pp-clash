//! The host owns persisted state, the tray and controller credentials. GPUI only
//! receives display data and sends typed commands through inherited pipes.
use ppclash_core::{group_latency_target, AppCommand, AppEvent, AppStatus, LatencyTask};
use std::{
    collections::HashSet,
    io::{BufRead, BufReader, BufWriter, Write},
    process::Stdio,
    sync::{mpsc, Mutex},
};
use tauri::{Emitter, Manager};

#[derive(Default)]
struct Connection {
    id: u64,
    pipe: Option<mpsc::SyncSender<AppEvent>>,
    session: String,
    allowed: HashSet<LatencyTask>,
    ready: bool,
    running: bool,
    disabled: bool,
    hydrated: bool,
}
#[derive(Default)]
pub struct Bridge(Mutex<Connection>);

impl Bridge {
    pub fn running(&self) -> bool {
        self.0.lock().unwrap().running
    }
    pub fn connected(&self) -> bool {
        self.0.lock().unwrap().pipe.is_some()
    }
    pub fn accepts(&self, id: u64, session: &str, task: &LatencyTask) -> bool {
        let c = self.0.lock().unwrap();
        c.id == id && c.session == session && c.allowed.contains(task)
    }
    pub fn reply(&self, id: u64, event: AppEvent) -> Result<(), String> {
        let mut c = self.0.lock().unwrap();
        if c.id != id {
            return Err("窗口已更换".into());
        }
        let next = if let AppEvent::State { data } = &event {
            let running = data.phase == AppStatus::Running;
            let mut allowed = HashSet::new();
            if running {
                for group in &data.groups {
                    let target = group_latency_target(&group.name);
                    allowed.extend(group.nodes.iter().map(|n| LatencyTask {
                        node_id: n.name.clone(),
                        target: target.into(),
                    }));
                }
            }
            Some((data.session.clone(), running, allowed))
        } else {
            None
        };
        c.pipe
            .as_ref()
            .ok_or("窗口未连接")?
            .try_send(event)
            .map_err(|_| "窗口繁忙或已断开")?;
        if let Some((session, running, allowed)) = next {
            c.session = session;
            c.running = running;
            c.allowed = allowed;
        }
        Ok(())
    }
    pub fn send(&self, event: AppEvent) -> Result<(), String> {
        let id = self.0.lock().unwrap().id;
        self.reply(id, event)
    }
}

fn binary() -> Option<std::path::PathBuf> {
    if std::env::args_os().any(|a| a == "--classic") {
        return None;
    }
    std::env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name(format!("ppclash-desktop{}", std::env::consts::EXE_SUFFIX)))
        .filter(|p| p.is_file())
}

pub fn enabled() -> bool {
    binary().is_some()
}

#[tauri::command]
pub fn show_advanced(app: tauri::AppHandle) {
    crate::focus_editor(&app);
}

#[tauri::command]
pub fn native_event(
    window: tauri::WebviewWindow,
    connection: u64,
    event: AppEvent,
) -> Result<(), String> {
    if window.label() != "main"
        || !matches!(
            event,
            AppEvent::Tool { .. }
                | AppEvent::ProfileResult { .. }
                | AppEvent::State { .. }
                | AppEvent::Failure { .. }
        )
    {
        return Err("无效的窗口事件".into());
    }
    window.state::<Bridge>().reply(connection, event)
}

#[tauri::command]
pub fn native_ready(window: tauri::WebviewWindow) -> Result<Option<u64>, String> {
    if window.label() != "main" {
        return Ok(None);
    }
    window.state::<Bridge>().0.lock().unwrap().hydrated = true;
    start(window)
}

pub fn focus(app: &tauri::AppHandle, page: Option<&str>) -> bool {
    let Some(window) = app.get_webview_window("main") else {
        return false;
    };
    let state = app.state::<Bridge>();
    if !state.0.lock().unwrap().hydrated {
        return false;
    }
    if !state.connected() {
        let Ok(Some(id)) = start(window.clone()) else {
            return false;
        };
        let _ = window.emit("native://connected", id);
    }
    state
        .send(AppEvent::Focus {
            page: page.map(str::to_owned),
        })
        .is_ok()
}

fn start(window: tauri::WebviewWindow) -> Result<Option<u64>, String> {
    let Some(path) = binary() else {
        return Ok(None);
    };
    let state = window.state::<Bridge>();
    let mut lock = state.0.lock().unwrap();
    if lock.disabled {
        return Ok(None);
    }
    if lock.pipe.is_some() {
        return Ok(Some(lock.id));
    }
    let mut launcher = crate::platform::command(path);
    #[cfg(debug_assertions)]
    if window.try_state::<crate::desktop_smoke::Smoke>().is_some() {
        launcher.arg(format!("--smoke-{}", lock.id + 1));
    }
    let mut child = launcher
        .arg("--stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动原生窗口失败：{e}"))?;
    let mut input = BufWriter::new(child.stdin.take().unwrap());
    let output = child.stdout.take().unwrap();
    let (send, receive) = mpsc::sync_channel::<AppEvent>(64);
    let id = lock.id + 1;
    *lock = Connection {
        id,
        pipe: Some(send),
        hydrated: true,
        ..Default::default()
    };
    drop(lock);
    drop(state);
    std::thread::spawn(move || {
        for event in receive {
            if serde_json::to_writer(&mut input, &event).is_err()
                || input.write_all(b"\n").is_err()
                || input.flush().is_err()
            {
                break;
            }
        }
    });
    let app = window.app_handle().clone();
    std::thread::spawn(move || {
        let mut closed = false;
        let mut quit = false;
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let Some(json) = line.strip_prefix("ppclash:") else {
                continue;
            };
            let Ok(command) = serde_json::from_str::<AppCommand>(json) else {
                continue;
            };
            match command {
                AppCommand::Ready => {
                    app.state::<Bridge>().0.lock().unwrap().ready = true;
                    let _ = window.hide();
                    let _ = window.emit("window://visible", false);
                }
                AppCommand::Close => {
                    closed = true;
                    break;
                }
                AppCommand::Quit => {
                    closed = true;
                    quit = true;
                    break;
                }
                AppCommand::Open { page } => {
                    crate::focus_editor(&app);
                    let _ = app.emit_to("main", "tray://navigate", page);
                }
                AppCommand::Tool { page, request, key }
                    if matches!(page.as_str(), "logs" | "traffic" | "connections") =>
                {
                    crate::desktop_monitor::request(app.clone(), id, page, request, key);
                }
                AppCommand::Measure {
                    batch,
                    session,
                    task,
                } => crate::desktop_latency::measure(app.clone(), id, batch, session, task),
                _ => {
                    let _ = app.emit_to("main", "native://command", (id, command));
                }
            }
        }
        {
            let state = app.state::<Bridge>();
            let mut c = state.0.lock().unwrap();
            c.pipe.take();
            c.allowed.clear();
            c.disabled = !closed;
        }
        let _ = window.emit("native://disconnected", id);
        let _ = child.wait();
        #[cfg(debug_assertions)]
        if app.try_state::<crate::desktop_smoke::Smoke>().is_some() {
            if id == 2 {
                app.exit(0);
            }
            return;
        }
        if quit || (closed && !*app.state::<crate::AppFlags>().close_to_tray.lock().unwrap()) {
            tauri::async_runtime::spawn(async move {
                let _ = crate::tray::tray_action(app, "quit".into(), None).await;
            });
        } else if !closed {
            crate::focus_editor(&app);
        } else if !app.state::<Bridge>().connected() && !window.is_visible().unwrap_or(false) {
            let _ = window.close();
        }
    });
    Ok(Some(id))
}

pub fn startup_timeout(app: &tauri::AppHandle) {
    let state = app.state::<Bridge>();
    let c = state.0.lock().unwrap();
    if !c.ready {
        drop(c);
        crate::focus_editor(app);
    }
}

#[cfg(test)]
mod tests {
    use super::{mpsc, AppEvent, AppStatus, Bridge, Connection, Mutex};
    use ppclash_core::Snapshot;
    #[test]
    fn full_queue_never_commits_an_undelivered_session() {
        let (tx, _rx) = mpsc::sync_channel(1);
        let bridge = Bridge(Mutex::new(Connection {
            id: 1,
            pipe: Some(tx),
            ..Default::default()
        }));
        let state = |session: &str| AppEvent::State {
            data: Box::new(Snapshot {
                phase: AppStatus::Running,
                session: session.into(),
                ..Default::default()
            }),
        };
        assert!(bridge.reply(0, state("old")).is_err());
        bridge.reply(1, state("first")).unwrap();
        assert!(bridge.reply(1, state("dropped")).is_err());
        assert_eq!(bridge.0.lock().unwrap().session, "first");
    }
}
