# Xuanle — 轻量全局剪切板工具

Windows 剪切板管理工具，基于 [Tauri 2](https://tauri.app/)。内存占用约 50-80MB，成品体积约 5-10MB。

## 下载安装

到 [Releases](https://github.com/xllx-549826/xuanle/releases) 下载 `Xuanle_x.y.z_x64-setup.exe`，双击安装即可（仅支持 Windows 10/11 64 位）。

- 安装包未做代码签名，首次运行时 Windows SmartScreen 可能提示「已保护你的电脑」，点「更多信息 → 仍要运行」即可。
- 历史记录只保存在你自己的电脑上（`%APPDATA%\com.xuanle.app\`），为**本地明文存储**，不会上传到任何地方；请勿把该目录里的文件发给别人。

## 功能

- 🌐 **任意界面呼出**：全局快捷键（默认 `Ctrl+Shift+V`，可改），弹出面板跟随鼠标光标
- 📋 **三类记录**：文字 / 图片 / 文件，点击即粘贴回原窗口
- 🔍 **搜索**：面板内直接输入过滤历史
- 📌 **置顶**：重要条目不被自动清理
- 🔒 **隐私**：忽略名单（如密码管理器）中复制的内容不记录
- 🖥️ **托盘 + 开机自启**
- 🎨 **完全 DIY 主题**：主题色、透明度、模糊、圆角、字号、自定义 CSS

## 使用

| 操作 | 快捷键 / 方式 |
| --- | --- |
| 呼出 / 隐藏面板 | `Ctrl+Shift+V`（可在设置中修改） |
| 粘贴选中条目 | `Enter` 或 鼠标点击条目 |
| 仅复制（不粘贴） | `Ctrl+C` 或 条目上的复制按钮 |
| 置顶 / 取消置顶 | `Ctrl+P` 或 条目上的星标按钮 |
| 删除条目 | `Del` 或 条目上的删除按钮 |
| 快速粘贴第 N 条 | `1` ~ `9` |
| 搜索 | 呼出后直接打字 |
| 打开设置 | 托盘菜单 → 设置… |

## DIY 主题

设置 → 外观 中可调整，也可直接写自定义 CSS。核心 CSS 变量：

```css
--accent       主题色
--opacity      面板背景不透明度 (0.5 ~ 0.95)
--blur         背景模糊强度 (px)
--radius       圆角 (px)
--font-size    字号 (px)
--bg-rgb       背景色 RGB 分量
--text / --text-dim  主/次文字色
--border / --hover   边框 / 悬停色
--danger      危险操作色
```

自定义 CSS 示例（填入设置页的文本框）：

```css
.panel { background: rgba(10, 10, 18, 0.92); }
.entry.selected { box-shadow: inset 2px 0 0 #ff7ab8; }
```

## 数据位置

`%APPDATA%\com.xuanle.app\`

- `config.json` — 配置（快捷键、主题、忽略名单…）
- `history.json` — 剪切板历史
- `images/` — 复制的图片（含缩略图）

## 目录结构

```
├── index.html / settings.html   两个窗口入口（弹窗 / 设置页）
├── src/                         前端（Vite + TypeScript）
│   ├── main.ts                  弹窗逻辑
│   ├── settings.ts              设置页逻辑
│   ├── styles.css               全部样式（CSS 变量驱动）
│   └── api.ts / icons.ts        后端调用封装 / 内联图标
├── src-tauri/                   Rust 后端
│   └── src/
│       ├── lib.rs               启动、托盘、弹窗定位、剪贴板监听
│       ├── clip.rs              剪贴板读写（文本/DIB图片/HDROP文件）
│       ├── history.rs           历史存储与清理
│       ├── config.rs            配置读写
│       ├── fgwin.rs             前台窗口探测与焦点还原
│       ├── paste.rs             模拟 Ctrl+V
│       └── commands.rs          前端可调用的命令
└── tools/gen_icon.py            应用图标生成脚本
```

## 开发

前置要求：Node 20+、Rust（MSVC 工具链）、Visual Studio Build Tools（C++ 工作负载）。

```bash
npm install
npm run tauri dev      # 开发调试（热重载）
npm run tauri build    # 打包发布版（NSIS 安装包 + 独立 exe）
```

重新生成图标：

```bash
python tools/gen_icon.py && npx tauri icon app-icon.png
```

## 许可证

[MIT](LICENSE)
