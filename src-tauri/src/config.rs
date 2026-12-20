//! 应用配置：快捷键、历史上限、隐私忽略名单、主题
//! 持久化到数据目录下的 config.json

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

fn d_accent() -> String {
    "#7c6cff".into()
}
fn d_bg() -> String {
    "#181820".into()
}
fn d_text() -> String {
    "#eceaf6".into()
}
fn d_paste() -> String {
    "Enter".into()
}
fn d_copy() -> String {
    "Ctrl+C".into()
}
fn d_pin() -> String {
    "Ctrl+P".into()
}
fn d_del() -> String {
    "Delete".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeConfig {
    /// 主题色（CSS 颜色，hex）
    pub accent: String,
    /// 面板背景色（hex）
    #[serde(default = "d_bg")]
    pub bg_color: String,
    /// 主文字色（hex）
    #[serde(default = "d_text")]
    pub text_color: String,
    /// 面板背景不透明度 0.5 ~ 0.95
    pub opacity: f64,
    /// 背景模糊强度（px）
    pub blur: f64,
    /// 圆角（px）
    pub radius: f64,
    /// 字体大小（px）
    pub font_size: f64,
    /// 用户自定义 CSS，直接注入面板
    #[serde(default)]
    pub custom_css: String,
    /// 面板背景图（数据目录下的图片路径，None = 无）
    #[serde(default)]
    pub bg_image: Option<String>,
}

/// 弹窗内的操作快捷键（可自定义，无修饰键也可）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shortcuts {
    /// 粘贴
    #[serde(default = "d_paste")]
    pub paste: String,
    /// 仅复制
    #[serde(default = "d_copy")]
    pub copy: String,
    /// 置顶
    #[serde(default = "d_pin")]
    pub pin: String,
    /// 删除
    #[serde(default = "d_del")]
    pub delete: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// 全局呼出快捷键，如 "Ctrl+Shift+V"
    pub hotkey: String,
    /// 历史条数上限（置顶项不计入淘汰）
    pub max_history: usize,
    /// 隐私忽略名单：进程名，支持 `*` 后缀通配
    pub ignore_apps: Vec<String>,
    /// 开机自启
    pub autostart: bool,
    pub theme: ThemeConfig,
    /// 弹窗内操作快捷键
    #[serde(default)]
    pub shortcuts: Shortcuts,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            paste: d_paste(),
            copy: d_copy(),
            pin: d_pin(),
            delete: d_del(),
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            hotkey: "Ctrl+Shift+V".into(),
            max_history: 200,
            ignore_apps: vec![],
            autostart: false,
            theme: ThemeConfig {
                accent: d_accent(),
                bg_color: d_bg(),
                text_color: d_text(),
                opacity: 0.84,
                blur: 22.0,
                radius: 14.0,
                font_size: 13.0,
                custom_css: String::new(),
                bg_image: None,
            },
            shortcuts: Shortcuts::default(),
        }
    }
}

impl AppConfig {
    pub fn load(dir: &PathBuf) -> Self {
        std::fs::read_to_string(dir.join("config.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &PathBuf) {
        let _ = std::fs::create_dir_all(dir);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("config.json"), s);
        }
    }

    /// 判断某个进程名是否在忽略名单中（大小写不敏感）
    pub fn is_ignored(&self, exe: &str) -> bool {
        let exe = exe.to_lowercase();
        self.ignore_apps.iter().any(|p| {
            let p = p.trim().to_lowercase();
            if p.is_empty() {
                return false;
            }
            match p.strip_suffix('*') {
                Some(prefix) => exe.starts_with(prefix),
                None => exe == p,
            }
        })
    }
}
