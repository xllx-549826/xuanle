//! 前端可调用的命令

use crate::clip;
use crate::config::AppConfig;
use crate::history::{Entry, EntryKind};
use crate::AppState;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

/// 弹出面板时一次性拉取：历史列表 + 配置
#[tauri::command]
pub fn get_bootstrap(state: State<AppState>) -> (Vec<Entry>, AppConfig) {
    let hist = state.history.lock().unwrap().all();
    let cfg = state.config.lock().unwrap().clone();
    (hist, cfg)
}

#[tauri::command]
pub fn hide_window(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

#[tauri::command]
pub fn show_settings(app: AppHandle) {
    crate::open_settings(&app);
}

/// 写入剪贴板
fn write_entry(e: &Entry) -> Result<(), String> {
    let ok = match e.kind {
        EntryKind::Text => clip::write_text(e.text.as_deref().unwrap_or("")),
        EntryKind::Image => {
            let path = e.image_path.as_deref().ok_or("图片不存在")?;
            let png = std::fs::read(path).map_err(|_| "图片文件已丢失")?;
            let dib = clip::png_to_dib(&png).ok_or("图片解码失败")?;
            clip::write_dib(&dib)
        }
        EntryKind::Files => {
            let files = e.file_paths.as_deref().ok_or("文件列表为空")?;
            clip::write_files(files)
        }
    };
    if ok {
        Ok(())
    } else {
        Err("写入剪贴板失败".into())
    }
}

/// 粘贴：写入剪贴板 → 隐藏面板 → 还原焦点 → 模拟 Ctrl+V
#[tauri::command]
pub fn paste_entry(app: AppHandle, state: State<AppState>, id: u64) -> Result<(), String> {
    let entry = state.history.lock().unwrap().get(id).ok_or("条目不存在")?;
    write_entry(&entry)?;
    *state.last_write.lock().unwrap() = Instant::now();

    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    std::thread::sleep(Duration::from_millis(100));
    let target = *state.last_active.lock().unwrap();
    crate::fgwin::set_foreground(target);
    crate::paste::send_ctrl_v();
    Ok(())
}

/// 仅复制（不粘贴）
#[tauri::command]
pub fn copy_entry(app: AppHandle, state: State<AppState>, id: u64) -> Result<(), String> {
    let entry = state.history.lock().unwrap().get(id).ok_or("条目不存在")?;
    write_entry(&entry)?;
    *state.last_write.lock().unwrap() = Instant::now();
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    Ok(())
}

#[tauri::command]
pub fn toggle_pin(app: AppHandle, state: State<AppState>, id: u64) {
    let all = {
        let mut h = state.history.lock().unwrap();
        h.toggle_pin(id);
        h.all()
    };
    let _ = app.emit("history-updated", all);
}

#[tauri::command]
pub fn delete_entry(app: AppHandle, state: State<AppState>, id: u64) {
    let all = {
        let mut h = state.history.lock().unwrap();
        h.remove(id);
        h.all()
    };
    let _ = app.emit("history-updated", all);
}

#[tauri::command]
pub fn clear_history(app: AppHandle, state: State<AppState>) {
    let all = {
        let mut h = state.history.lock().unwrap();
        h.clear();
        h.all()
    };
    let _ = app.emit("history-updated", all);
}

/// 保存配置：快捷键、开机自启先验证/应用，再落盘
#[tauri::command]
pub fn save_config(app: AppHandle, state: State<AppState>, config: AppConfig) -> Result<(), String> {
    let (old_hotkey, old_auto) = {
        let cfg = state.config.lock().unwrap();
        (cfg.hotkey.clone(), cfg.autostart)
    };

    // 快捷键变更：先注册新键，失败则回滚并报错
    if config.hotkey != old_hotkey {
        let gs = app.global_shortcut();
        gs.unregister_all().map_err(|e| e.to_string())?;
        gs.register(config.hotkey.as_str()).map_err(|e| {
            let _ = gs.register(old_hotkey.as_str()); // 尽力回滚
            e.to_string()
        })?;
    }

    // 开机自启
    if config.autostart != old_auto {
        let auto = app.autolaunch();
        let r = if config.autostart {
            auto.enable()
        } else {
            auto.disable()
        };
        if let Err(e) = r {
            return Err(format!("开机自启设置失败: {e}"));
        }
    }

    config.save(&state.data_dir);
    *state.config.lock().unwrap() = config.clone();

    if let Some(tray) = app.tray_by_id("tray") {
        let _ = tray.set_tooltip(Some(&format!("Xuanle 剪切板 ({})", config.hotkey)));
    }
    let _ = app.emit("config-updated", &config);
    Ok(())
}

/// 把当前前台应用加入隐私忽略名单，返回进程名
#[tauri::command]
pub fn ignore_current_app(state: State<AppState>) -> Result<String, String> {
    let exe = crate::fgwin::foreground_exe().ok_or("无法获取当前前台应用")?;
    let mut cfg = state.config.lock().unwrap();
    if !cfg.ignore_apps.iter().any(|a| a.eq_ignore_ascii_case(&exe)) {
        cfg.ignore_apps.push(exe.clone());
        cfg.save(&state.data_dir);
    }
    Ok(exe)
}

#[tauri::command]
pub fn open_data_dir(state: State<AppState>) {
    let _ = std::process::Command::new("explorer")
        .arg(&state.data_dir)
        .spawn();
}

/// 把用户选择的背景图复制到数据目录并保存配置，返回可访问的路径
#[tauri::command]
pub fn pick_background(app: AppHandle, state: State<AppState>, path: String) -> Result<String, String> {
    let src = std::path::PathBuf::from(&path);
    if !src.is_file() {
        return Err("文件不存在".into());
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_else(|| "png".into());
    let ext = match ext.as_str() {
        "jpg" | "jpeg" => "jpg",
        "png" | "webp" | "gif" | "bmp" => ext.as_str(),
        _ => "png",
    };
    // 唯一文件名（带时间戳）：换图 / 清除后重设都会得到新 URL，避免 WebView 缓存旧图
    let name = format!("background_{}.{}", chrono::Utc::now().timestamp_millis(), ext);
    let dest = state.data_dir.join(&name);
    std::fs::copy(&src, &dest).map_err(|e| format!("复制失败: {e}"))?;
    let new_path = dest.to_string_lossy().into_owned();
    {
        let mut cfg = state.config.lock().unwrap();
        // 删除旧背景图文件
        if let Some(old) = &cfg.theme.bg_image {
            let _ = std::fs::remove_file(old);
        }
        cfg.theme.bg_image = Some(new_path.clone());
        cfg.save(&state.data_dir);
    }
    let cfg = state.config.lock().unwrap().clone();
    let _ = app.emit("config-updated", &cfg);
    Ok(new_path)
}

/// 清除背景图
#[tauri::command]
pub fn clear_background(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    {
        let mut cfg = state.config.lock().unwrap();
        if let Some(p) = &cfg.theme.bg_image {
            let _ = std::fs::remove_file(p);
        }
        cfg.theme.bg_image = None;
        cfg.save(&state.data_dir);
    }
    let cfg = state.config.lock().unwrap().clone();
    let _ = app.emit("config-updated", &cfg);
    Ok(())
}
