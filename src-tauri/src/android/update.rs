use std::time::Duration;
use serde_json::json;
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;
use super::Vpn;

#[derive(Default)]
pub struct UpdateDownload(Mutex<()>);

#[tauri::command]
pub async fn android_app_info(app: AppHandle) -> Result<serde_json::Value, String> {
    app.state::<Vpn>().0.run_mobile_plugin_async("appInfo", json!({})).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_external_url(app: AppHandle, url: String) -> Result<(), String> {
    app.state::<Vpn>().0.run_mobile_plugin_async::<serde_json::Value>("openExternal", json!({ "url": url }))
        .await.map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn download_app_update(app: AppHandle, url: String, sha256: Option<String>, download_id: String) -> Result<String, String> {
    let expected = sha256.filter(|hash| hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or("发布包缺少有效的 SHA-256 校验值")?.to_ascii_lowercase();
    let parsed = reqwest::Url::parse(&url).map_err(|_| "更新地址无效")?;
    if parsed.scheme() != "https" || parsed.host_str() != Some("github.com")
        || !parsed.path().contains("/releases/download/") || !parsed.path().ends_with(".apk") {
        return Err("仅支持 GitHub Releases 的 Android 安装包".into());
    }
    let state = app.state::<UpdateDownload>();
    let _guard = state.0.try_lock().map_err(|_| "更新包正在下载")?;
    let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?.join("updates");
    let client = reqwest::Client::builder().connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(300)).user_agent("PP-Clash")
        .build().map_err(|e| e.to_string())?;
    let path = crate::update_download::download_verified(&client, parsed.as_str(), &dir, "update.apk", &expected,
        |progress| crate::update_download::report_progress(&app, &download_id, progress)).await?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub async fn open_downloaded_update(app: AppHandle, path: String) -> Result<(), String> {
    app.state::<Vpn>().0.run_mobile_plugin_async::<serde_json::Value>("openUpdate", json!({ "path": path }))
        .await.map(|_| ()).map_err(|e| e.to_string())
}
