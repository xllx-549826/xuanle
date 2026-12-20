//! Xuanle —— 轻量全局剪切板工具
//!
//! 结构：
//! - config.rs  应用配置（config.json）
//! - history.rs 剪切板历史（history.json + images/）
//! - clip.rs    剪贴板读写（文本 / DIB 图片 / HDROP 文件列表）
//! - fgwin.rs   前台窗口探测与焦点还原
//! - paste.rs   模拟 Ctrl+V
//! - commands.rs 前端命令

mod clip;
mod commands;
mod config;
mod fgwin;
mod history;
mod paste;

use config::AppConfig;
use history::{Entry, EntryKind, History};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::menu::{CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub struct AppState {
    pub history: Mutex<History>,
    pub config: Mutex<AppConfig>,
    /// 最近一次由本程序写入剪贴板的时间（用于跳过自写入的监听）
    pub last_write: Mutex<Instant>,
    /// 最近一个"正常"前台窗口，粘贴时把焦点还给它
    pub last_active: Mutex<isize>,
    pub data_dir: PathBuf,
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_popup(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        toggle_popup(app);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap,
            commands::hide_window,
            commands::show_settings,
            commands::paste_entry,
            commands::copy_entry,
            commands::toggle_pin,
            commands::delete_entry,
            commands::clear_history,
            commands::save_config,
            commands::ignore_current_app,
            commands::open_data_dir,
            commands::pick_background,
            commands::clear_background,
        ])
        .build(tauri::generate_context!())
        .expect("Xuanle 启动失败");

    app.run(|app_handle, event| {
        // 主弹窗失去焦点时自动隐藏（点击别处 / Alt+Tab 等）
        if let tauri::RunEvent::WindowEvent {
            label,
            event: WindowEvent::Focused(false),
            ..
        } = event
        {
            if label == "main" {
                if let Some(w) = app_handle.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
        }
    });
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&data_dir)?;
    let config = AppConfig::load(&data_dir);
    let history = History::load(data_dir.clone());
    let first_run = !data_dir.join("config.json").exists();

    // 全局快捷键
    let _ = app.global_shortcut().register(config.hotkey.as_str());

    // 开机自启状态与配置对齐
    let auto = app.autolaunch();
    let auto_on = auto.is_enabled().unwrap_or(false);
    if config.autostart && !auto_on {
        let _ = auto.enable();
    }
    if !config.autostart && auto_on {
        let _ = auto.disable();
    }

    app.manage(AppState {
        history: Mutex::new(history),
        config: Mutex::new(config),
        last_write: Mutex::new(Instant::now()),
        last_active: Mutex::new(0),
        data_dir: data_dir.clone(),
    });

    build_tray(app)?;

    // 设置窗口：点关闭时隐藏而不是销毁（下次打开保留状态）
    if let Some(w) = app.get_webview_window("settings") {
        let w2 = w.clone();
        w.on_window_event(move |e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w2.hide();
            }
        });
    }

    spawn_watcher(app.handle().clone());

    // 首次运行：引导到设置页
    if first_run {
        show_popup(app.handle());
        open_settings(app.handle());
    }

    Ok(())
}

// ---------------------------------------------------------------- 托盘

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let (hotkey, auto) = {
        let state = app.state::<AppState>();
        let cfg = state.config.lock().unwrap();
        (cfg.hotkey.clone(), cfg.autostart)
    };

    let show_i = MenuItemBuilder::with_id("show", &format!("显示剪切板 ({hotkey})")).build(app)?;
    let settings_i = MenuItemBuilder::with_id("settings", "设置…").build(app)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let auto_i = CheckMenuItemBuilder::with_id("autostart", "开机自启")
        .checked(auto)
        .build(app)?;
    let clear_i = MenuItemBuilder::with_id("clear", "清空历史").build(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit_i = MenuItemBuilder::with_id("quit", "退出").build(app)?;
    let menu = MenuBuilder::new(app)
        .items(&[&show_i, &settings_i, &sep, &auto_i, &clear_i, &sep2, &quit_i])
        .build()?;

    TrayIconBuilder::with_id("tray")
        .icon(tauri::image::Image::from_bytes(include_bytes!(
            "../icons/32x32.png"
        ))?)
        .tooltip("Xuanle 剪切板")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_popup(app),
            "settings" => open_settings(app),
            "autostart" => {
                let state = app.state::<AppState>();
                let mut cfg = state.config.lock().unwrap();
                cfg.autostart = !cfg.autostart;
                let r = if cfg.autostart {
                    app.autolaunch().enable()
                } else {
                    app.autolaunch().disable()
                };
                if r.is_ok() {
                    cfg.save(&state.data_dir);
                }
            }
            "clear" => {
                let state = app.state::<AppState>();
                let all = {
                    let mut h = state.history.lock().unwrap();
                    h.clear();
                    h.all()
                };
                let _ = app.emit("history-updated", all);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_popup(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

// ---------------------------------------------------------------- 弹窗

pub fn toggle_popup(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
        } else {
            show_popup(app);
        }
    }
}

pub fn show_popup(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    position_near_cursor(&win);
    let _ = win.show();
    let _ = win.set_focus();
}

/// 把面板定位到光标附近，贴屏幕边缘时自动翻转方向
fn position_near_cursor(win: &tauri::WebviewWindow) {
    let Some((cx, cy)) = fgwin::cursor_pos() else {
        return;
    };
    let Ok(mons) = win.available_monitors() else {
        return;
    };
    let size = win
        .outer_size()
        .unwrap_or(tauri::PhysicalSize::new(360, 540));
    let w = size.width as i32;
    let h = size.height as i32;
    let mon = mons.iter().find(|m| {
        let p = m.position();
        let s = m.size();
        cx >= p.x && cx < p.x + s.width as i32 && cy >= p.y && cy < p.y + s.height as i32
    });
    if let Some(mon) = mon {
        let p = mon.position();
        let s = mon.size();
        let mut x = cx + 12;
        let mut y = cy + 12;
        if x + w > p.x + s.width as i32 {
            x = cx - 12 - w;
        }
        if y + h > p.y + s.height as i32 {
            y = cy - 12 - h;
        }
        let _ = win.set_position(tauri::PhysicalPosition::new(x.max(p.x), y.max(p.y)));
    }
}

pub fn open_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

// ---------------------------------------------------------------- 剪贴板监听

fn spawn_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_seq = clip::seqnum();
        loop {
            std::thread::sleep(Duration::from_millis(350));

            // 持续跟踪最近的活动窗口（用于粘贴时还原焦点）
            {
                let state = app.state::<AppState>();
                let mut last = state.last_active.lock().unwrap();
                fgwin::update_last_active(&mut last);
            }

            let seq = clip::seqnum();
            if seq == last_seq {
                continue;
            }
            last_seq = seq;

            let state = app.state::<AppState>();
            // 跳过我们自己写入剪贴板引起的变化
            if state.last_write.lock().unwrap().elapsed() < Duration::from_millis(1500) {
                continue;
            }
            // 隐私：前台应用命中忽略名单
            let ignored = fgwin::foreground_exe()
                .map(|exe| state.config.lock().unwrap().is_ignored(&exe))
                .unwrap_or(false);
            if ignored {
                continue;
            }

            if let Some(entry) = read_current_clip(&state) {
                let max = state.config.lock().unwrap().max_history;
                let all = {
                    let mut hist = state.history.lock().unwrap();
                    let dup = hist.newest().map(|e| e.same_content(&entry)).unwrap_or(false);
                    if dup {
                        // 与顶部条目重复：删除刚写入的图片文件，避免孤儿文件
                        for p in [&entry.image_path, &entry.thumb_path]
                            .into_iter()
                            .flatten()
                        {
                            let _ = std::fs::remove_file(p);
                        }
                    } else {
                        hist.push(entry, max);
                    }
                    hist.all()
                };
                let _ = app.emit("history-updated", all);
            }
        }
    });
}

/// 按优先级读取当前剪贴板：文件 > 文本 > 图片
fn read_current_clip(state: &State<AppState>) -> Option<Entry> {
    if let Some(files) = clip::read_files() {
        if !files.is_empty() {
            return make_files_entry(state, files);
        }
    }
    if let Some(text) = clip::read_text() {
        let text = text.trim_end_matches('\u{0}');
        if !text.trim().is_empty() {
            return Some(make_text_entry(state, text));
        }
    }
    if let Some(dib) = clip::read_dib() {
        return make_image_entry(state, &dib);
    }
    None
}

fn make_text_entry(state: &State<AppState>, text: &str) -> Entry {
    const CAP: usize = 20000;
    let full: String = if text.chars().count() > CAP {
        text.chars().take(CAP).collect()
    } else {
        text.to_string()
    };
    let preview: String = full
        .chars()
        .take(200)
        .collect::<String>()
        .replace('\n', " ");
    let id = state.history.lock().unwrap().next_id();
    Entry {
        id,
        ts: now_ms(),
        kind: EntryKind::Text,
        text: Some(full),
        preview: Some(preview),
        image_path: None,
        thumb_path: None,
        file_paths: None,
        pinned: false,
    }
}

fn make_files_entry(state: &State<AppState>, files: Vec<String>) -> Option<Entry> {
    let files: Vec<String> = files.into_iter().take(100).collect();
    let names: Vec<String> = files
        .iter()
        .map(|p| p.rsplit('\\').next().unwrap_or(p).to_string())
        .collect();
    let mut preview = names.join("、");
    if preview.chars().count() > 200 {
        preview = preview.chars().take(200).collect();
    }
    if names.len() < files.len() {
        preview.push_str(&format!("（共 {} 个）", files.len()));
    }
    let id = state.history.lock().unwrap().next_id();
    Some(Entry {
        id,
        ts: now_ms(),
        kind: EntryKind::Files,
        text: None,
        preview: Some(preview),
        image_path: None,
        thumb_path: None,
        file_paths: Some(files),
        pinned: false,
    })
}

fn make_image_entry(state: &State<AppState>, dib: &[u8]) -> Option<Entry> {
    let png = clip::dib_to_png(dib)?;
    let id = state.history.lock().unwrap().next_id();
    let dir = state.data_dir.join("images");
    std::fs::create_dir_all(&dir).ok()?;
    let full = dir.join(format!("{id}.png"));
    let thumb = dir.join(format!("{id}_t.png"));
    std::fs::write(&full, &png).ok()?;
    if let Some(t) = make_thumb(&png, 96) {
        let _ = std::fs::write(&thumb, t);
    } else {
        // 图片本身就很小，缩略图直接用原图
        let _ = std::fs::copy(&full, &thumb);
    }
    let dims = image::load_from_memory(&png)
        .map(|i| format!("{}×{}", i.width(), i.height()))
        .unwrap_or_default();
    Some(Entry {
        id,
        ts: now_ms(),
        kind: EntryKind::Image,
        text: None,
        preview: Some(if dims.is_empty() {
            "图片".into()
        } else {
            format!("图片 {dims}")
        }),
        image_path: Some(full.to_string_lossy().into_owned()),
        thumb_path: Some(thumb.to_string_lossy().into_owned()),
        file_paths: None,
        pinned: false,
    })
}

fn make_thumb(png: &[u8], max: u32) -> Option<Vec<u8>> {
    let img = image::load_from_memory(png).ok()?;
    if img.width() <= max && img.height() <= max {
        return None;
    }
    let t = img.thumbnail(max, max);
    let mut out = Vec::new();
    t.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .ok()?;
    Some(out)
}
