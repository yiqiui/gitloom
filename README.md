<p align="center">
  <img src="assets/logo.svg" width="96" alt="GitLoom">
</p>

<h1 align="center">GitLoom</h1>

<p align="center">A keyboard-first desktop Git client, shaped by IntelliJ IDEA's tool windows and Zed's calm, minimal workbench.</p>

<p align="center">
  <a href="#中文">中文</a> · <a href="#english">English</a>
</p>

<p align="center">
  <img alt="license" src="https://img.shields.io/badge/license-Apache--2.0-blue.svg">
  <img alt="language" src="https://img.shields.io/badge/Rust-GPUI%200.3-orange.svg">
  <a href="https://github.com/yiqiui/gitloom/releases/latest"><img alt="release" src="https://img.shields.io/github/v/release/yiqiui/gitloom"></a>
  <a href="https://github.com/yiqiui/gitloom/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/yiqiui/gitloom/actions/workflows/ci.yml/badge.svg"></a>
</p>

---

## 中文

### 简介

GitLoom 是一个独立的桌面 Git 客户端：工作区的布局借鉴 **IntelliJ IDEA New UI** 的工具窗口、对象列表与详情面板，整体气质借鉴 **Zed** 的克制层级和键盘优先交互。

- 界面：Rust + GPUI 0.3 + gpui-kit 1.1。
- Git 能力：`gitloom-core` 封装本地 `git` 命令行；读取与操作都在后台线程执行，界面保持可响应。
- 本仓库同时提供 `gitloom` 桌面程序和可独立使用的 `gitloom-core` crate。

### 下载

当前版本 **0.1.12**，发布页：[GitLoom Releases](https://github.com/yiqiui/gitloom/releases/latest)。

| 平台 | 架构 | 发布包 |
| --- | --- | --- |
| Windows | x64 | `gitloom-windows-x64.zip` |
| Windows | ARM64 | `gitloom-windows-arm64.zip` |
| macOS | Intel | `gitloom-macos-x64.tar.gz` |
| macOS | Apple Silicon | `gitloom-macos-arm64.tar.gz` |
| Linux | x64 | `gitloom-linux-x64.tar.gz` |
| Linux | ARM64 | `gitloom-linux-arm64.tar.gz` |

每个压缩包都附带同名 `.sha256` 校验和。Windows 解压后运行 `gitloom.exe`；macOS / Linux
解压后执行 `chmod +x gitloom && ./gitloom`。发布包未做代码签名或公证，系统可能提示来源未知。
本版本的详细更新说明见 [docs/releases/v0.1.12.md](docs/releases/v0.1.12.md)（中英文）。

### 功能

- **变更与提交**：按文件/全部暂存与取消暂存，丢弃更改，统一或并排 diff，语法高亮，大 diff 保护；选中 diff 行可查看作者、时间与提交摘要的行内 blame；提交、amend、提交并推送，Sign off，GPG 签名，changelists，冲突文件的 ours / theirs / both 解决。
- **历史与分支**：提交日志与筛选，创建/切换/合并/rebase 到分支、删除、收藏；标签、stash（apply / pop / drop）、worktrees、remotes、submodules 和只读的 Pull requests 列表。
- **改写与追溯**：cherry-pick、revert、reword、丢弃提交、交互式 rebase 计划（pick / reword / squash / fixup / drop / edit）、逐行 blame 和紧跟重命名历史的文件日志。
- **同步**：fetch、pull、push、sync、Update Project；更新策略可选 merge 或 rebase；merge/rebase 过程可 Continue / Skip / Abort。
- **工作台**：命令面板（Find Action）、可编辑快捷键、命令输出记录、补全输入、提交前/后 hook、自定义动作（`name = command`）。
- **外观**：内置 12 套明暗配色，也可自定义六种界面颜色；支持背景图与透明度、界面字号和编辑器/差异开关。导航栏使用原创多色图标，变更与提交文件列表带 11 类彩色文件类型标识。界面与内置说明文字完整支持 10 种语言，仅 `git` 自身的输出沿用其本地化结果。

### 界面截图

![变更与行内 Blame](docs/screenshots/v0.1.12/inline-blame.png)

![彩色文件图标](docs/screenshots/v0.1.12/file-icons.png)

### 运行

前置条件：

- Git 在 `PATH` 中（也可在 Settings → Git 指定可执行文件）。
- Rust **nightly** 工具链（GPUI 0.3 的依赖需要 nightly）与 Cargo。
- Windows 需要 MSVC Build Tools；Linux 需要 X11/Wayland 与字体开发包（见 [.github/workflows/ci.yml](.github/workflows/ci.yml)）。

CI 的构建矩阵用原生 runner 覆盖六个目标：Windows x64/ARM64、macOS Intel/Apple Silicon、Linux x64/ARM64。

```powershell
git clone https://github.com/yiqiui/gitloom.git
cd gitloom
cargo +nightly run -p gitloom --release
```

也可以先构建再运行：

```powershell
cargo +nightly build -p gitloom --release
.\target\release\gitloom.exe
```

首次启动从欢迎页打开仓库、克隆仓库或选择最近仓库。设置 `GITLOOM_REPOS=<仓库路径>` 可直接打开指定仓库并监听它的 `.git/index`。

设置保存在 `~/.gitloom/settings.toml`（Windows 为 `%USERPROFILE%\.gitloom\settings.toml`）。损坏的设置文件会被移到同目录的 `.toml.bak` 后使用默认值。

### 默认快捷键

快捷键可以在 Settings → Keymap 中修改（修改对后续按键立即生效，冲突时拒绝保存）。

| 快捷键 | 动作 |
| --- | --- |
| `Ctrl+K` | 打开 Commit 页 |
| `Ctrl+Enter` | 提交 |
| `Ctrl+Shift+Enter` | 提交并推送 |
| `Ctrl+Shift+K` | 推送 |
| `Ctrl+P` | 拉取 |
| `Ctrl+F` | Fetch |
| `Ctrl+T` | Update Project（按更新策略 merge/rebase） |
| `Ctrl+Alt+Y` | 刷新 |
| `Ctrl+D` | 打开选中项（或第一个变更）的 diff |
| `Ctrl+Shift+A` | Find Action |
| `Alt+\`` | 打开 Git 菜单 |
| `Ctrl+Alt+Z` | 丢弃选中的更改 |

### 项目结构

```text
core/       gitloom-core：模型、Git CLI 服务、图布局、diff/highlight、设置与多语言
app/        gitloom：GPUI 桌面程序（main / state / app_view / settings_ui / icon_art）
assets/     应用与 README 图标
docs/       设计文档与历史资料
.github/    CI 与发布工作流
```

架构边界：`gitloom-core` 不依赖任何 GUI 库；`app` 只负责 GPUI 渲染、窗口状态和把用户动作派发给 core。

### 开发与验证

```powershell
# 编译检查（App 需要 nightly）
cargo +nightly check -p gitloom --offline

# core 单元测试
cargo +nightly test -p gitloom-core --lib --offline

# 真实 Git 端到端测试（需要本机可用的 git；Windows 上建议单独运行以免并发句柄干扰）
cargo +nightly test -p gitloom-core --test repo -- --test-threads=1
```

界面重做的验收记录见 [docs/plans/ui-redesign-and-scan-fixes.md](docs/plans/ui-redesign-and-scan-fixes.md)，本轮图标、行内 blame、review 和跨平台工作的记录见 [docs/plans/product-polish-v3.md](docs/plans/product-polish-v3.md)。

### 其他说明

- Pull requests 页面只展示可读取的列表，不创建或编辑 PR。
- 应用不内置 Git 实现；仓库认证、SSH 和代理行为沿用本机 `git` 的配置。

---

## English

### What it is

GitLoom is a standalone desktop Git client. Its workspace borrows the tool-window layout, dense object lists and detail panes of **IntelliJ IDEA's New UI**, while the quiet hierarchy and keyboard-first feel follow **Zed**.

The interface is built with Rust, GPUI 0.3 and gpui-kit 1.1. All Git work lives in the `gitloom-core` crate, which drives the local `git` CLI on background threads. The repository ships both the `gitloom` desktop application and the reusable `gitloom-core` crate.

### Download

Current version: **0.1.12** — [GitLoom Releases](https://github.com/yiqiui/gitloom/releases/latest).

| Platform | Architecture | Package |
| --- | --- | --- |
| Windows | x64 | `gitloom-windows-x64.zip` |
| Windows | ARM64 | `gitloom-windows-arm64.zip` |
| macOS | Intel | `gitloom-macos-x64.tar.gz` |
| macOS | Apple Silicon | `gitloom-macos-arm64.tar.gz` |
| Linux | x64 | `gitloom-linux-x64.tar.gz` |
| Linux | ARM64 | `gitloom-linux-arm64.tar.gz` |

Every archive has a matching `.sha256` checksum. Unzip and run `gitloom.exe` on Windows; on
macOS and Linux extract the archive, then run `chmod +x gitloom && ./gitloom`. Release
binaries are not code-signed or notarized, so the OS may warn about an unknown publisher.
See [docs/releases/v0.1.12.md](docs/releases/v0.1.12.md) for the bilingual release notes.

### Features

- **Changes and commits** — stage/unstage one file or everything, discard, unified or side-by-side diff with syntax highlighting and large-diff protection; select a diff line to see inline blame (author, time and commit summary); commit or amend, commit and push, sign-off, GPG signing, changelists, and ours/theirs/both conflict resolution.
- **History and refs** — commit log with filtering; create, check out, merge, rebase onto, delete and favorite branches; tags; stashes (apply/pop/drop); worktrees; remotes; submodules; and a read-only Pull requests list.
- **Rewrite and trace** — cherry-pick, revert, reword and drop commits; an interactive rebase plan (pick / reword / squash / fixup / drop / edit); line-by-line blame; and a file history that follows renames.
- **Synchronization** — fetch, pull, push, sync and Update Project, with a merge/rebase update policy and Continue / Skip / Abort controls during in-progress merges and rebases.
- **Workbench** — Find Action, editable keymap, command output console, completion inputs, pre/post-commit hooks and custom actions written as `name = command`.
- **Appearance** — 12 built-in light and dark palettes plus six editable color roles, background image with transparency, UI font size and diff toggles. The navigation rail uses original multi-color icons, and changed/commit file lists carry 11 colored file-type glyphs. The interface and all built-in copy are translated into 10 languages; only output produced by `git` itself follows Git's locale.

### Screenshots

![Changes and inline blame](docs/screenshots/v0.1.12/inline-blame.png)

![Colored file type icons](docs/screenshots/v0.1.12/file-icons.png)

### Run

You need Git on `PATH` (or set its executable in Settings → Git), a **nightly** Rust toolchain with Cargo (GPUI 0.3 depends on nightly), and the usual platform build tooling: MSVC Build Tools on Windows, and X11/Wayland and font development packages on Linux (see [.github/workflows/ci.yml](.github/workflows/ci.yml)).

The CI matrix covers six targets on native runners: Windows x64/ARM64, macOS Intel/Apple Silicon and Linux x64/ARM64.

```powershell
git clone https://github.com/yiqiui/gitloom.git
cd gitloom
cargo +nightly run -p gitloom --release
```

On first launch, open or clone a repository from the welcome page. Set `GITLOOM_REPOS=<repository path>` to open that repository at startup and watch its `.git/index`.

Settings are stored at `~/.gitloom/settings.toml` (`%USERPROFILE%\.gitloom\settings.toml` on Windows). A corrupt file is moved aside as `settings.toml.bak` and defaults are used.

### Default shortcuts

The keymap is editable under Settings → Keymap; conflicting bindings are rejected, and accepted changes take effect immediately.

| Shortcut | Action |
| --- | --- |
| `Ctrl+K` | Open the Commit tab |
| `Ctrl+Enter` | Commit |
| `Ctrl+Shift+Enter` | Commit and push |
| `Ctrl+Shift+K` | Push |
| `Ctrl+P` | Pull |
| `Ctrl+F` | Fetch |
| `Ctrl+T` | Update Project (merge/rebase per update policy) |
| `Ctrl+Alt+Y` | Refresh |
| `Ctrl+D` | Open the diff for the selection (or the first change) |
| `Ctrl+Shift+A` | Find Action |
| `Alt+\`` | Open the Git menu |
| `Ctrl+Alt+Z` | Discard the selected change |

### Repository layout

```text
core/       gitloom-core: models, Git CLI service, graph layout, diff/highlight, settings, i18n
app/        gitloom: GPUI desktop app (main / state / app_view / settings_ui / icon_art)
assets/     Application and README artwork
docs/       Design notes and historical material
.github/    CI and release workflows
```

`gitloom-core` never depends on a GUI library; `app` owns GPUI rendering, window state and dispatching user actions into the core.

### Development checks

```powershell
cargo +nightly check -p gitloom --offline
cargo +nightly test -p gitloom-core --lib --offline
cargo +nightly test -p gitloom-core --test repo -- --test-threads=1
```

The repo integration suite drives a real `git` executable and benefits from serial execution on Windows to avoid transient file-handle contention. UI-redesign acceptance notes are in [docs/plans/ui-redesign-and-scan-fixes.md](docs/plans/ui-redesign-and-scan-fixes.md); this round's icons, inline blame, review and cross-platform work are recorded in [docs/plans/product-polish-v3.md](docs/plans/product-polish-v3.md).

### Other notes

- The Pull requests page only lists what it can read; it does not create or edit PRs.
- GitLoom embeds no Git implementation. Authentication, SSH and proxy behavior come from the local `git` configuration.

---

## License

Apache-2.0. See [LICENSE](LICENSE).
