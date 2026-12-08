//! 应用更新检查。
//!
//! 读取发布源、比较版本并匹配安装包；安装必须经过系统确认。
//! { "version": "0.2.0", "notes": "...", "url": "https://.../PP-Clash.dmg" }

use std::time::Duration;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    pub url: String,
    pub sha256: Option<String>,
    pub release_url: Option<String>,
    pub published_at: Option<String>,
    pub size: Option<u64>,
}

fn release_notes(release: &serde_json::Value) -> Option<String> {
    release.get("body").and_then(|value| value.as_str())
        .filter(|value| !value.trim().is_empty()).map(str::to_owned)
}

fn android_asset_matches(name: &str, arch: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if !name.ends_with(".apk") || !name.contains("android-") { return false; }
    name.contains("android-universal-") || match arch {
        "aarch64" => name.contains("android-arm64-v8a-") || name.contains("android-aarch64-"),
        "x86_64" => name.contains("android-x86_64-"),
        _ => false,
    }
}

fn release_asset<'a>(assets: &'a [serde_json::Value], target: &str, arch: &str) -> Option<(&'a str, &'a str, &'a serde_json::Value)> {
    let aliases: &[&str] = match arch {
        "x86_64" => &["x86_64", "amd64", "x64"],
        "aarch64" => &["aarch64", "arm64"],
        _ => return None,
    };
    let candidates = || assets.iter().filter_map(|asset| {
        Some((asset.get("name")?.as_str()?, asset.get("browser_download_url")?.as_str()?, asset))
    }).filter(|(name, _, _)| name.to_ascii_lowercase().ends_with(&target.to_ascii_lowercase()))
        .filter(|(name, _, _)| {
            if target == ".apk" { return android_asset_matches(name, arch); }
            let name = name.to_ascii_lowercase();
            let stem = &name[..name.len() - target.len()];
            let matches = |alias: &str| stem.ends_with(&format!("-{alias}")) || stem.contains(&format!("-{alias}-"));
            aliases.iter().any(|alias| matches(alias)) || (target == ".dmg" && matches("universal"))
        });
    candidates().find(|(name, _, _)| !name.to_ascii_lowercase().contains("sha256")
        && (target != ".exe" || name.to_ascii_lowercase().contains("setup")))
        .or_else(|| candidates().next())
}

fn numeric_version(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|part| {
            part.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u64>()
                .unwrap_or(0)
        })
        .collect()
}

/// 返回 true 表示 remote 比 current 新；预发布后缀不参与比较，避免把 rc 当成正式版。
pub fn is_newer(remote: &str, current: &str) -> bool {
    let a = numeric_version(remote);
    let b = numeric_version(current);
    let len = a.len().max(b.len());
    for i in 0..len {
        let av = *a.get(i).unwrap_or(&0);
        let bv = *b.get(i).unwrap_or(&0);
        if av != bv {
            return av > bv;
        }
    }
    false
}

#[tauri::command]
pub async fn check_app_update(
    feed_url: String,
    current_version: String,
) -> Result<Option<UpdateInfo>, String> {
    if !feed_url.starts_with("http://") && !feed_url.starts_with("https://") {
        return Err("更新源必须是 http(s) 链接".to_string());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("PP-Clash")
        .build()
        .map_err(|e| format!("创建更新客户端失败：{e}"))?;
    let resp = client
        .get(&feed_url)
        .send()
        .await
        .map_err(|e| format!("检查更新失败：{e}"))?;
    if !resp.status().is_success() {
        return Err(format!("更新源返回 HTTP {}", resp.status()));
    }
    let text = resp
        .text()
        .await
        .map_err(|e| format!("读取更新源失败：{e}"))?;
    let body: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("更新源返回格式错误：{e}"))?;
    let version = body
        .get("version")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "更新源缺少 version".to_string())?;
    let url = body
        .get("url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "更新源缺少 url".to_string())?;
    let notes = body
        .get("notes")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let sha256 = body
        .get("sha256")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    if !is_newer(version, &current_version) {
        return Ok(None);
    }
    Ok(Some(UpdateInfo {
        version: version.trim_start_matches(['v', 'V']).to_string(),
        notes,
        url: url.to_string(),
        sha256,
        release_url: body.get("releaseUrl").and_then(|value| value.as_str()).map(str::to_owned),
        published_at: body.get("publishedAt").and_then(|value| value.as_str()).map(str::to_owned),
        size: body.get("size").and_then(|value| value.as_u64()),
    }))
}

#[cfg(test)]
mod tests {
    use super::{is_newer, android_asset_matches};

    fn assets(names: &[&str]) -> Vec<serde_json::Value> {
        names.iter().map(|name| serde_json::json!({
            "name": name, "browser_download_url": format!("https://github.com/example/app/releases/download/v0.2.4/{name}"),
        })).collect()
    }

    #[test]
    fn release_selection_matches_each_desktop_architecture_regardless_of_asset_order() {
        let mut release = assets(&[
            "PP_Clash-0.2.4-macos-aarch64.dmg", "PP_Clash-0.2.4-macos-x86_64.dmg",
            "PP_Clash-0.2.4-windows-arm64-setup.exe", "PP_Clash-0.2.4-windows-amd64-setup.exe",
            "PP_Clash-0.2.4-linux-arm64.AppImage", "PP_Clash-0.2.4-linux-amd64.AppImage",
        ]);
        for _ in 0..2 {
            for (target, arch, expected) in [
                (".dmg", "x86_64", "PP_Clash-0.2.4-macos-x86_64.dmg"),
                (".dmg", "aarch64", "PP_Clash-0.2.4-macos-aarch64.dmg"),
                (".exe", "x86_64", "PP_Clash-0.2.4-windows-amd64-setup.exe"),
                (".exe", "aarch64", "PP_Clash-0.2.4-windows-arm64-setup.exe"),
                (".AppImage", "x86_64", "PP_Clash-0.2.4-linux-amd64.AppImage"),
                (".AppImage", "aarch64", "PP_Clash-0.2.4-linux-arm64.AppImage"),
            ] {
                let selected = super::release_asset(&release, target, arch).unwrap();
                assert_eq!(selected.0, expected, "{target} {arch}");
                assert!(selected.1.ends_with(expected));
            }
            release.reverse();
        }
    }

    #[test]
    fn release_selection_never_falls_back_to_a_different_or_unspecified_architecture() {
        for (target, names) in [
            (".dmg", vec!["PP_Clash-macos-aarch64.dmg", "PP_Clash-macos.dmg"]),
            (".exe", vec!["PP_Clash-windows-arm64-setup.exe", "PP_Clash-setup.exe"]),
            (".AppImage", vec!["PP_Clash-linux-arm64.AppImage", "PP_Clash.AppImage"]),
        ] {
            assert!(super::release_asset(&assets(&names), target, "x86_64").is_none(), "{target}");
        }
        assert!(super::release_asset(&assets(&["PP_Clash-macos-x86_64.dmg"]), ".dmg", "riscv64").is_none());
    }

    #[test]
    fn release_selection_supports_architecture_aliases_and_safe_windows_fallback() {
        for name in ["PP_Clash-Windows-X64-setup.exe", "PP_Clash-windows-x86_64-setup.exe", "PP_Clash-windows-amd64-setup.exe"] {
            assert_eq!(super::release_asset(&assets(&[name]), ".exe", "x86_64").unwrap().0, name);
        }
        for name in ["PP_Clash-linux-aarch64.AppImage", "PP_Clash-linux-arm64.AppImage"] {
            assert_eq!(super::release_asset(&assets(&[name]), ".AppImage", "aarch64").unwrap().0, name);
        }
        let release = assets(&["PP_Clash-windows-arm64-setup.exe", "PP_Clash-windows-amd64.exe"]);
        assert_eq!(super::release_asset(&release, ".exe", "x86_64").unwrap().0, "PP_Clash-windows-amd64.exe");
        assert!(super::release_asset(&assets(&["PP_Clash-x64debug.exe", "PP_Clash-arm64ec.exe"]), ".exe", "x86_64").is_none());
    }

    #[test]
    fn release_selection_keeps_android_abi_and_macos_universal_support() {
        let android = assets(&["ppclash-android-x86_64-v0.2.4.apk", "ppclash-android-arm64-v8a-v0.2.4.apk"]);
        assert_eq!(super::release_asset(&android, ".apk", "aarch64").unwrap().0, "ppclash-android-arm64-v8a-v0.2.4.apk");
        let universal = assets(&["PP_Clash-macos-universal.dmg"]);
        assert!(super::release_asset(&universal, ".dmg", "x86_64").is_some());
        assert!(super::release_asset(&universal, ".dmg", "aarch64").is_some());
        assert!(super::release_asset(&universal, ".dmg", "riscv64").is_none());
    }

    #[test]
    fn release_notes_keep_the_entire_body() {
        let notes = format!("## 更新说明\n{}\n最后一条重要修复", "完整说明".repeat(200));
        let release = serde_json::json!({ "body": notes });
        assert_eq!(super::release_notes(&release).unwrap(), notes);
    }

    #[test]
    fn android_release_matches_device_abi() {
        assert!(android_asset_matches("ppclash-android-arm64-v8a-v0.2.3.apk", "aarch64"));
        assert!(android_asset_matches("ppclash-android-x86_64-v0.2.3.apk", "x86_64"));
        assert!(android_asset_matches("ppclash-android-universal-v0.2.3.apk", "aarch64"));
        assert!(!android_asset_matches("ppclash-android-x86_64-v0.2.3.apk", "aarch64"));
        assert!(!android_asset_matches("ppclash-windows-arm64-setup.exe", "aarch64"));
        assert!(!android_asset_matches("ppclash-android-arm64-v8a-v0.2.3.apk.sha256", "aarch64"));
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(is_newer("1.0.1", "1.0"));
    }
}

/// 断点续传更新包到应用缓存目录，SHA-256 校验通过后返回本地路径。
#[cfg(desktop)]
#[tauri::command]
pub async fn download_app_update(
    app: tauri::AppHandle,
    url: String,
    sha256: Option<String>,
    download_id: String,
) -> Result<String, String> {
    use tauri::Manager;
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("更新地址必须是 http(s) 链接".to_string());
    }
    let name = url
        .split('?')
        .next()
        .unwrap_or(url.as_str())
        .rsplit('/')
        .next()
        .unwrap_or("PP-Clash-update");
    let safe = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || ".-_".contains(c) { c } else { '_' })
        .collect::<String>();
    let ext = std::path::Path::new(&safe)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    if !matches!(ext, "dmg" | "exe" | "msi" | "zip" | "AppImage") {
        return Err("更新包格式不受支持".to_string());
    }
    let client = reqwest::Client::builder().connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(300)).user_agent("PP-Clash")
        .build().map_err(|e| format!("创建下载客户端失败：{e}"))?;
    let directory = app.path().app_cache_dir().map_err(|e| format!("获取更新缓存目录失败：{e}"))?.join("updates");
    let dest = crate::update_download::download_verified(&client, &url, &directory, &safe,
        sha256.as_deref().unwrap_or(""), |progress| crate::update_download::report_progress(&app, &download_id, progress)).await?;
    Ok(dest.display().to_string())
}

/// 打开已下载的更新包；扩展名必须受支持。
#[cfg(desktop)]
#[tauri::command]
pub fn open_downloaded_update(path: String) -> Result<(), String> {
    let p = std::path::PathBuf::from(&path);
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "dmg" | "exe" | "msi" | "zip" | "appimage") {
        return Err("不支持的更新包格式".to_string());
    }
    if !p.is_file() {
        return Err("更新包不存在".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let status = crate::platform::command("cmd")
            .args(["/C", "start", "", &path])
            .status()
            .map_err(|e| format!("打开更新包失败：{e}"))?;
        if !status.success() { return Err("系统未能打开安装器，请重试".into()); }
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        let status = crate::platform::command("open")
            .arg(&path)
            .status()
            .map_err(|e| format!("打开更新包失败：{e}"))?;
        if !status.success() { return Err("系统未能打开安装器，请重试".into()); }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        if ext == "appimage" {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = std::fs::metadata(&p).map_err(|e| e.to_string())?.permissions();
            permissions.set_mode(permissions.mode() | 0o100);
            std::fs::set_permissions(&p, permissions).map_err(|e| e.to_string())?;
            crate::platform::command(&path).spawn().map_err(|e| format!("打开更新包失败：{e}"))?;
        } else {
            let status = crate::platform::command("xdg-open").arg(&path).status().map_err(|e| format!("打开更新包失败：{e}"))?;
            if !status.success() { return Err("系统未能打开安装器，请重试".into()); }
        }
        Ok(())
    }
}

/// 内置 GitHub Releases 更新检查。
///
/// 只查最新正式 Release，按当前平台和 CPU 架构选择安装包；
/// 优先使用 GitHub 提供的 asset digest，其次读取发布里的 SHA256SUMS.txt。
#[tauri::command]
pub async fn check_github_update(
    repo: String,
    current_version: String,
) -> Result<Option<UpdateInfo>, String> {
    let repo = repo.trim();
    if repo.is_empty()
        || !repo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
        || !repo.contains('/')
    {
        return Err("GitHub 仓库格式应为 owner/repo".to_string());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("PP-Clash")
        .build()
        .map_err(|e| format!("创建更新客户端失败：{e}"))?;
    let response = client
        .get(format!("https://api.github.com/repos/{repo}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("连接 GitHub 失败：{e}"))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(format!("GitHub 仓库或 Release 不存在：{repo}"));
    }
    if !response.status().is_success() {
        return Err(format!("GitHub 返回 HTTP {}", response.status()));
    }
    let release_text = response
        .text()
        .await
        .map_err(|e| format!("读取 GitHub Release 失败：{e}"))?;
    let release: serde_json::Value = serde_json::from_str(&release_text)
        .map_err(|e| format!("GitHub Release 格式错误：{e}"))?;
    let tag = release
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Release 缺少 tag_name".to_string())?;
    if !cfg!(target_os = "android") && !is_newer(tag, &current_version) {
        return Ok(None);
    }
    let notes = release_notes(&release);
    let assets = release
        .get("assets")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let target = if cfg!(target_os = "android") {
        ".apk"
    } else if cfg!(target_os = "macos") {
        ".dmg"
    } else if cfg!(target_os = "windows") {
        ".exe"
    } else {
        ".AppImage"
    };
    let asset = release_asset(&assets, target, std::env::consts::ARCH);
    let Some((asset_name, url, asset)) = asset else {
        if target == ".apk" { return Err("正式发布中暂无适配本机的 Android 安装包".into()); }
        return Err(format!("Release 里没有找到适配本机 {} 架构的 {target} 安装包", std::env::consts::ARCH));
    };
    if !is_newer(tag, &current_version) { return Ok(None); }
    let mut sha256 = asset
        .get("digest")
        .and_then(|v| v.as_str())
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(|s| s.to_ascii_lowercase());
    if sha256.is_none() {
        // 兼容发布里附带的 SHA256SUMS.txt / checksums.txt
        let checksum_url = assets.iter().find_map(|a| {
            let name = a.get("name")?.as_str()?.to_ascii_lowercase();
            if name == "sha256sums" || name == "sha256sums.txt" || name == "checksums.txt" || name == "sha256sum.txt" {
                a.get("browser_download_url")?.as_str()
            } else {
                None
            }
        });
        if let Some(checksum_url) = checksum_url {
            if let Ok(resp) = client.get(checksum_url).send().await {
                if let Ok(text) = resp.text().await {
                    for line in text.lines() {
                        let Some((hash, name)) = line.split_once("  ") else { continue };
                        let name = name.trim().trim_start_matches('*');
                        if name == asset_name && hash.len() == 64 {
                            sha256 = Some(hash.to_ascii_lowercase());
                            break;
                        }
                    }
                }
            }
        }
    }
    Ok(Some(UpdateInfo {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        notes,
        url: url.to_string(),
        sha256,
        release_url: release.get("html_url").and_then(|value| value.as_str()).map(str::to_owned),
        published_at: release.get("published_at").and_then(|value| value.as_str()).map(str::to_owned),
        size: asset.get("size").and_then(|value| value.as_u64()),
    }))
}
