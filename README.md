<p align="center">
  <img src="assets/Typorr-512.png" width="112" alt="Typorr Icon" />
</p>

<h1 align="center">Typorr</h1>

<p align="center">
  <strong>一款基于 Rust 与 GPUI 构建的原生跨平台 Markdown 写作编辑器</strong>
</p>

<p align="center">
  <a href="https://github.com/ccoz/Typorr/releases/latest">下载最新版本</a> ·
  <a href="#核心特性">核心特性</a> ·
  <a href="#安装与升级">安装与升级</a> ·
  <a href="#快捷键">快捷键</a> ·
  <a href="#从源码构建">从源码构建</a>
</p>

---

Typorr 以 GPU 原生渲染打造安静、轻盈的纸面写作空间：无需 Electron 或 WebView，启动迅速、内存占用低，默认提供所见即所得的实时 Markdown 排版编辑体验，并支持与源码视图无缝切换。

## 核心特性

### 1. 主体功能

- **默认模式**：边写边排版；当光标移入标题或样式语法时，Markdown 标记就地以淡墨展开便于精确编辑，光标离开后自动还原为清爽排版。
- **递归嵌套行内语法**：完整支持多层嵌套组合（如`~~**删除加粗**~~`、`==高亮==`、`<u>下划线</u>`、`<kbd>`、反斜杠转义、自动链接、脚注引用 `[^1]` 与防误触的词内下划线 / 货币符号处理）。
- **丰富的块级排版**：
    - 1–6 级标题（含可选闭合 `#` 清理）与细线分隔
    - 24 种编程语言离线代码高亮、代码语言标签与悬停一键复制
    - 完整 GFM 表格（表头与单元格均支持递归行内 Markdown 渲染与对齐）
    - 可点击勾选的任务列表、有序/无序多级缩进列表
    - 多级嵌套引用块（`> >`）、水平分割线、YAML / TOML Front Matter
    - 行内 `$...$` 与块级 `$$...$$` 数学公式排版预览
    - 可点击跳转的文内 `[TOC]` 目录、`/` 斜杠插入菜单与选区浮动格式条
- **源码模式（`Ctrl+/`）**：无缝源码模式，在「默认模式」与「源码模式」之间切换时精准保持当前视口阅读位置。

### 2. 附加功能

- **高刷新率与自定义 FPS 挡位**：采用 GPUI Fast 渲染后端，结合视口裁剪与零拷贝行缓存，大文档滚动与编辑依然流畅低占用；可在「偏好设置 → 外观」中自由切换 `60`（默认）/ `90` / `120` / `144` / `原生` 刷新率挡位（自动检测显示器刷新率），后台与低电量下自动降帧省电。
- **灵活排版设置**：正文字号与源码模式字号独立可调（默认均为 `16pt`，支持 `13pt–28pt` 自由调节）；正文宽度提供 **跟随窗口**、**窄（668px）**、**标准（960px）** 三档；行高提供紧凑 / 标准 / 宽松三档。
- **专注模式（`F8`）**：淡化非当前编辑段落，收起侧栏与大纲，同时顶部按钮与快捷键仍可随时按需展开侧栏或大纲。
- **磨砂悬浮胶囊**：左下角仅保留「源码模式」「专注模式」「偏好设置」三枚图标；展开文件侧栏时常驻显示，收起文件侧栏时鼠标移入胶囊本体立即浮现，移出后缓动平滑淡出。
- **高性能可拖拽三栏布局**：左侧文件侧栏（支持多标签与目录树）与右侧大纲栏可自由拖拽调整宽度；点击大纲任意标题即可在默认模式与源码模式下跳转，配合按文档修订版本缓存的高亮与行级渲染缓存，大文档依然流畅顺滑。
- **智能启动行为**：
    - 直接启动 Typorr：新建空白文稿，默认展开文件侧栏、关闭大纲。
    - 双击或右键打开 `.md` 文件：直接以「默认模式」清爽单文档视图打开该文稿。

### 3. 效率工具

- **查找与替换（`Ctrl+F` / `Ctrl+H`）**：支持大小写敏感、全词匹配与正则表达式。
- **命令面板（`Ctrl+Shift+P`）与快速打开（`Ctrl+P`）**。
- **原生导出 PDF（`Ctrl+Shift+E`）**：内置纯 Rust 跨平台 PDF 引擎，支持中英字体子集嵌入、标题/表格/代码高亮/公式/引用/任务列表/本地图片与可点击链接，无需安装浏览器或外部工具；同时支持可选磁盘文件**自动保存**。

---

## 安装与升级

前往 [Releases 页面](https://github.com/ccoz/Typorr/releases/latest) 下载对应平台安装包：

| 平台                      | 推荐安装包                               | 安装与覆盖升级方式                                                                                                                 |
| ------------------------- | ---------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| **Windows (x64)**         | `Typorr-v1.2.1-windows-x86_64-setup.exe` | 支持自定义安装路径；**升级时直接运行新版安装器即可自动识别原路径、关闭运行中进程并原地覆盖升级**                                   |
| **Windows 便携版**        | `Typorr-v1.2.1-windows-x86_64.zip`       | 解压即用，升级时直接替换 `Typorr.exe`                                                                                              |
| **macOS (Apple Silicon)** | `Typorr-v1.2.1-macos-aarch64.tar.gz`     | 解压并将 `Typorr.app` 拖入 `/Applications`；首次打开如遇未公证提示可运行 `xattr -dr com.apple.quarantine /Applications/Typorr.app` |
| **Linux (x64)**           | `Typorr-v1.2.1-linux-x86_64.tar.gz`      | 解压后运行 `./install.sh` 一键安装或覆盖升级至 `~/.local/bin/typorr`，也可直接运行 `./typorr`                                      |

所有平台覆盖升级均完整保留个人配置与偏好设置。

---

## 快捷键

兼容 Typora 快捷键习惯，可无缝迁移：

| 功能                             | Windows / Linux                                         | macOS                          |
| -------------------------------- | ------------------------------------------------------- | ------------------------------ |
| 新建 / 打开 / 保存 / 另存为      | `Ctrl+N` / `Ctrl+O` / `Ctrl+S` / `Ctrl+Shift+S`         | `⌘N` / `⌘O` / `⌘S` / `⌘⇧S`     |
| 导出 PDF                         | `Ctrl+Shift+E`                                          | `⌘⇧E`                          |
| 切换源码 / 默认模式              | `Ctrl+/`                                                | `⌘/`                           |
| 专注模式                         | `F8`                                                    | `F8`                           |
| 显示/隐藏文件侧栏                | `Ctrl+Shift+L`                                          | `⌘⇧L`                          |
| 显示/隐藏大纲                    | `Ctrl+Shift+1`（或 `Ctrl+Shift+O`）                     | `⌃⌘1`（或 `⌘⇧O`）              |
| 查找 / 查找与替换                | `Ctrl+F` / `Ctrl+H`                                     | `⌘F` / `⌘⌥F`                   |
| 快速打开 / 命令面板              | `Ctrl+P` / `Ctrl+Shift+P`                               | `⌘P` / `⌘⇧P`                   |
| 标题 1–6 / 正文段落              | `Ctrl+1..6` / `Ctrl+0`                                  | `⌘1..6` / `⌘0`                 |
| 引用                             | `Ctrl+Shift+Q`                                          | `⌘⌥Q`                          |
| 有序列表 / 无序列表 / 任务列表   | `Ctrl+Shift+[` / `Ctrl+Shift+]` / `Ctrl+Shift+9`        | `⌘⌥O` / `⌘⌥U` / `⌘⌥X`          |
| 插入代码块 / 插入公式块          | `Ctrl+Shift+K` / `Ctrl+Shift+M`                         | `⌘⌥C` / `⌘⌥B`                  |
| 插入表格 / 插入目录 `[TOC]`      | `Ctrl+T` / `Ctrl+Alt+T`                                 | `⌘⌥T` / `⌘⌥I`                  |
| 加粗 / 斜体 / 下划线             | `Ctrl+B` / `Ctrl+I` / `Ctrl+U`                          | `⌘B` / `⌘I` / `⌘U`             |
| 行内代码 / 高亮 / 删除线         | ``Ctrl+Shift+` `` / `Ctrl+Shift+H` / `Alt+Shift+5`      | ``⌘⇧` `` / `⌘⇧H` / `⌘⇧X`       |
| 插入链接 / 插入图片              | `Ctrl+K` / `Ctrl+Shift+I`                               | `⌘K` / `⌃⌘I`                   |
| 放大 / 缩小 / 重置字号           | `Ctrl+Shift+=` / `Ctrl+Shift+-` / `Ctrl+Shift+0`        | `⌘=` / `⌘-` / `⌘⇧0`            |
| 偏好设置                         | `Ctrl+,`                                                | `⌘,`                           |

---

## 从源码构建

### 环境要求

- Rust 1.85+（Edition 2024）
- Linux 构建需安装系统开发依赖：

```bash
sudo apt-get install -y pkg-config libfontconfig1-dev libfreetype-dev \
libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libxcb-xkb-dev \
libwayland-dev libssl-dev libzstd-dev libvulkan-dev
```

### 编译与运行

```bash
# 运行单元测试
cargo test

# 启动编辑器（新建空白文稿）
cargo run

# 直接打开指定 Markdown 文件
cargo run -- /path/to/document.md

# 构建发布版本
cargo build --release
```

---

## 项目结构

```text
Typorr/
├── assets/                   # 应用图标与内置 Lucide SVG 图标资源
├── packaging/windows/        # Windows Inno Setup 安装器脚本 (Typorr.iss)
├── .github/workflows/        # CI 检查与全平台自动打包发布工作流
└── src/
    ├── main.rs               # 应用入口与 GPUI Kit 窗口初始化
    ├── prefs.rs              # 持久化偏好设置、字体回退链与正文宽度计算
    ├── theme.rs              # 暖纸 / 炭墨 / 和纸三套配色与 GPUI Kit 主题同步
    ├── workspace.rs          # 多标签文稿、文件树扫描与原子写盘
    ├── markdown/             # 块级与递归行内解析器、大纲索引、24 语言代码高亮
    ├── editor/               # 无损 UTF-8 文档缓冲、实时编辑器与无缝滚动同步
    └── ui/                   # 主窗口框架、顶部栏、菜单、侧栏、大纲、查找、设置面板
```

## 许可证

本项目基于 [MIT License](LICENSE) 开源。
