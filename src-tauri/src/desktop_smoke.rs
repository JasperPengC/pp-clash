//! Debug-only integration harness. All storage calls are confined to the fixture.
use crate::{desktop, subscription, AppFlags, KernelState};
use ppclash_core::AppEvent;
use tauri::Manager;

pub struct Smoke(String);

#[tauri::command]
fn load_app_state(
    dir: tauri::State<Smoke>,
    session: Option<String>,
) -> Result<Option<String>, String> {
    subscription::load_app_state(dir.0.clone(), session)
}

#[tauri::command]
fn save_app_state(
    dir: tauri::State<Smoke>,
    content: String,
    session: Option<String>,
) -> Result<(), String> {
    subscription::save_app_state(content, dir.0.clone(), session)
}

#[tauri::command]
fn backup_app_state(dir: tauri::State<Smoke>) -> Result<String, String> {
    subscription::backup_app_state(dir.0.clone())
}

#[tauri::command]
fn list_backups(dir: tauri::State<Smoke>) -> Result<Vec<subscription::BackupEntry>, String> {
    subscription::list_backups(dir.0.clone())
}

#[tauri::command]
fn restore_backup(dir: tauri::State<Smoke>, name: String) -> Result<(), String> {
    subscription::restore_backup(dir.0.clone(), name)
}

#[tauri::command]
fn smoke_step(app: tauri::AppHandle, step: String) -> Result<(), String> {
    println!("desktop-smoke:{step}");
    let bridge = app.state::<desktop::Bridge>();
    match step.as_str() {
        "restored" | "window-reloaded" => Ok(()),
        "close" => bridge.send(AppEvent::Focus {
            page: Some("smoke-close".into()),
        }),
        "reopen" => {
            if !desktop::focus(&app, Some("profiles")) {
                return Err("reopen failed".into());
            }
            Ok(())
        }
        "done" => {
            bridge.send(AppEvent::Shutdown)?;
            Ok(())
        }
        _ => {
            app.exit(1);
            Ok(())
        }
    }
}

pub fn run(port: u16) {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("webview");
    let fixture = dir.path().join("fixture");
    std::fs::create_dir(&fixture).unwrap();
    let legacy = serde_json::json!({
        "profiles":[{"id":"legacy","name":"旧版订阅","url":"https://test.invalid/source","raw":"proxies: []","updatedAt":0}],
        "activeId":null,
        "settings":{"theme":"dark","textSize":"larger","updateCheckOnLaunch":false,
            "overrideText":"rules: []","customRules":["DOMAIN,test.invalid,DIRECT"]}
    });
    std::fs::write(fixture.join("state.json"), legacy.to_string()).unwrap();
    let kernel = KernelState::default();
    *kernel.controller_port.try_lock().unwrap() = port;
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    tauri::Builder::default()
        .manage(Smoke(fixture.to_string_lossy().into_owned()))
        .manage(desktop::Bridge::default())
        .manage(kernel)
        .manage(AppFlags::default())
        .invoke_handler(tauri::generate_handler![
            desktop::native_ready,
            desktop::native_event,
            load_app_state,
            save_app_state,
            backup_app_state,
            list_backups,
            restore_backup,
            smoke_step
        ])
        .setup(move |app| {
            tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
                .visible(false)
                .data_directory(data)
                .initialization_script("window.__PP_DESKTOP_SMOKE__ = true")
                .build()?;
            Ok(())
        })
        .run(context)
        .expect("isolated desktop smoke");
}
