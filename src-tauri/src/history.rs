//! 剪切板历史：内存中的双向队列 + history.json 持久化
//! 图片以 PNG 文件形式存放在数据目录 images/ 下，这里只记录路径

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Text,
    Image,
    Files,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    /// Unix 毫秒时间戳
    pub ts: i64,
    pub kind: EntryKind,
    #[serde(default)]
    pub text: Option<String>,
    /// 单行预览文本（列表展示用）
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub image_path: Option<String>,
    #[serde(default)]
    pub thumb_path: Option<String>,
    #[serde(default)]
    pub file_paths: Option<Vec<String>>,
    #[serde(default)]
    pub pinned: bool,
}

impl Entry {
    /// 内容是否与另一个条目相同（用于去重）
    pub fn same_content(&self, other: &Entry) -> bool {
        use EntryKind::*;
        match (&self.kind, &other.kind) {
            (Text, Text) => self.text == other.text,
            (Image, Image) => self
                .image_path
                .as_ref()
                .zip(other.image_path.as_ref())
                .and_then(|(a, b)| {
                    Some(
                        std::fs::metadata(a).ok()?.len() == std::fs::metadata(b).ok()?.len(),
                    )
                })
                .unwrap_or(false),
            (Files, Files) => self.file_paths == other.file_paths,
            _ => false,
        }
    }
}

pub struct History {
    entries: VecDeque<Entry>,
    dir: PathBuf,
    next_id: u64,
}

impl History {
    pub fn load(dir: PathBuf) -> Self {
        let path = dir.join("history.json");
        let (entries, max_id) = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<Entry>>(&s).ok())
            .map(|v: Vec<Entry>| {
                let max = v.iter().map(|e| e.id).max().unwrap_or(0);
                (v.into_iter().collect::<VecDeque<_>>(), max)
            })
            .unwrap_or_default();
        Self {
            entries,
            dir,
            next_id: max_id + 1,
        }
    }

    pub fn all(&self) -> Vec<Entry> {
        self.entries.iter().cloned().collect()
    }

    /// 最新一条（未置顶区最前），用于去重对比
    pub fn newest(&self) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| !e.pinned)
            .or_else(|| self.entries.front())
    }

    pub fn get(&self, id: u64) -> Option<Entry> {
        self.entries.iter().find(|e| e.id == id).cloned()
    }

    pub fn next_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// 新条目插到"未置顶区"最前（所有置顶项之后），保持置顶项始终在顶部；
    /// 超出上限时从队尾淘汰未置顶的旧条目
    pub fn push(&mut self, entry: Entry, max: usize) {
        let idx = self
            .entries
            .iter()
            .position(|e| !e.pinned)
            .unwrap_or(self.entries.len());
        self.entries.insert(idx, entry);
        while self.entries.len() > max {
            match self.entries.iter().rposition(|e| !e.pinned) {
                Some(pos) => {
                    self.entries.remove(pos);
                }
                None => break, // 全部置顶，不再淘汰
            }
        }
        self.save();
    }

    pub fn toggle_pin(&mut self, id: u64) {
        let Some(pos) = self.entries.iter().position(|e| e.id == id) else {
            return;
        };
        let mut e = self.entries.remove(pos).expect("已定位条目");
        e.pinned = !e.pinned;
        if e.pinned {
            // 置顶：移到列表最前
            self.entries.push_front(e);
        } else {
            // 取消置顶：移到未置顶区最前（最后一个置顶项之后）
            let idx = self
                .entries
                .iter()
                .position(|x| !x.pinned)
                .unwrap_or(self.entries.len());
            self.entries.insert(idx, e);
        }
        self.save();
    }

    pub fn remove(&mut self, id: u64) {
        if let Some(e) = self.entries.iter().find(|e| e.id == id) {
            self.delete_image_files(e);
        }
        self.entries.retain(|e| e.id != id);
        self.save();
    }

    pub fn clear(&mut self) {
        for e in self.entries.iter() {
            self.delete_image_files(e);
        }
        self.entries.clear();
        self.save();
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(&self.dir);
        if let Ok(s) = serde_json::to_string_pretty(&self.all()) {
            let _ = std::fs::write(self.dir.join("history.json"), s);
        }
    }

    fn delete_image_files(&self, e: &Entry) {
        for p in [&e.image_path, &e.thumb_path].into_iter().flatten() {
            let _ = std::fs::remove_file(p);
        }
    }
}
