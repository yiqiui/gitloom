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

最新版本 **0.4.0**，下载与发布记录：[GitLoom Releases](https://github.com/yiqiui/gitloom/releases/latest)。

| 平台 | 架构 | 发布包 |
| --- | --- | --- |
| Windows | x64 | `gitloom-windows-x64.zip` |
| Windows | ARM64 | `gitloom-windows-arm64.zip` |
| macOS | Intel | `gitloom-macos-x64.tar.gz` |
| macOS | Apple Silicon | `gitloom-macos-arm64.tar.gz` |
| Linux | x64 | `gitloom-linux-x64.tar.gz` |
| Linux | ARM64 | `gitloom-linux-arm64.tar.gz` |
| Windows | x64（安装版） | `gitloom-windows-setup.exe` |

每个压缩包和安装程序都附带同名 `.sha256` 校验和。Windows 解压后运行 `gitloom.exe`，也可以
使用安装程序：它为当前用户安装，可自选任意有写入权限的目录，无需管理员权限，并可创建开始
菜单与可选桌面快捷方式。macOS / Linux 解压后执行 `chmod +x gitloom && ./gitloom`。发布包
未做代码签名或公证，系统可能提示来源未知。已发布版本的更新说明见
[docs/releases/v0.3.1.md](docs/releases/v0.3.1.md)（中英文）；0.4.0 的变更记录见
[docs/releases/v0.4.0.md](docs/releases/v0.4.0.md)（待发布草稿）。

### 功能

- **变更与提交**：按文件/全部暂存与取消暂存，丢弃更改，统一或并排 diff，语法高亮，大 diff 保护；选中 diff 行可查看作者、时间与提交摘要的行内 blame；提交、amend、提交并推送，Sign off，GPG 签名，changelists；冲突审查页可对照本地、传入与共同基底版本，接受一侧、保留两者或手动编辑合并结果。
- **历史与分支**：提交日志与筛选，彩色提交图与合并连线，可在「所有分支」与当前分支（HEAD）之间切换；选中提交后右键即可复制哈希/主题、reword、drop、cherry-pick、revert、reset、checkout、从此处新建分支或标签，或打开交互式 rebase；创建/切换/合并/rebase 到分支、删除、收藏；标签、stash（apply / pop / drop）、worktrees、remotes、submodules；Pull requests 页面支持列表、详情与评论查看、新建 PR、checkout 分支与在浏览器打开（通过本机 `gh` / `glab` CLI）。提交信息旁提供 AI 生成按钮，可根据暂存区 diff 离线生成 Conventional Commits 标题，也支持在「设置 → Commit」配置 OpenAI 兼容接口生成。
- **改写与追溯**：cherry-pick、revert、reword、丢弃提交、交互式 rebase 计划（pick / reword / squash / fixup / drop / edit）、逐行 blame 和紧跟重命名历史的文件日志。
- **同步**：fetch、pull、push、sync、Update Project；更新策略可选 merge 或 rebase；merge/rebase 过程可 Continue / Skip / Abort。
- **工作台**：命令面板（Find Action）、可编辑快捷键、命令输出记录、补全输入、提交前/后 hook、自定义动作（`name = command`）。
- **更新与设备信息**：Settings → Updates 可选择 GitHub Releases 或 GitHub 镜像源，开关启动时自动检查，手动检查更新，查看近期版本说明并打开发布页；About 显示当前仓库、版本、操作系统、计算机名、架构与内存。
- **外观**：内置 12 套明暗配色，也可自定义六种界面颜色；支持背景图与透明度；可选择本机字体家族与 10–28 px 的 14 档字号，界面语言默认跟随系统且可手动选择 10 种语言。应用图标采用深石板蓝圆角底、蓝色主干线与珊瑚橙分支弧线加 Git 菱形的双线地铁交汇设计，线条简洁克制；导航栏采用遵循 IDEA / Zed / macOS 审美的单色线性图标，仅选中态与操作语义着色；变更与提交文件列表带 11 类彩色文件类型标识。仅 `git` 自身的输出沿用其本地化结果。

### 界面截图

![连续彩色提交图：所有分支与 HEAD 切换](docs/screenshots/v0.4.0/commit-graph.png)

![提交详情、diff 与行内 Blame](docs/screenshots/v0.3.0/commit-diff-inline-blame.png)

![变更文件与彩色文件类型图标](docs/screenshots/v0.3.0/file-icons.png)

![提交右键菜单与快捷键](docs/screenshots/v0.4.0/commit-actions.png)

![Pull Request 工作台：列表、新建、详情与评论](docs/screenshots/v0.4.0/pull-requests.png)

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

选中一个提交后：`F2` 改写提交说明，`Ctrl+Alt+P` cherry-pick，`Ctrl+Alt+U` revert，`Ctrl+Alt+D` drop，`Ctrl+Alt+R` 打开交互式 rebase；`Ctrl+Alt+S` / `M` / `H` 分别为 soft / mixed / hard reset，`Ctrl+Alt+O` checkout 该版本，`Ctrl+Alt+B` / `G` 从此处新建分支 / 标签，`Ctrl+Alt+C` / `X` 复制完整哈希 / 提交主题。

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

# 全工作区测试
cargo +nightly test --workspace --offline --no-fail-fast

# 可选的 Windows 安装程序（Inno Setup 6，输出 dist/gitloom-windows-setup.exe 与 .sha256）
./scripts/build-windows-installer.ps1 -ExePath target/release/gitloom.exe
```

界面重做的验收记录见 [docs/plans/ui-redesign-and-scan-fixes.md](docs/plans/ui-redesign-and-scan-fixes.md)，图标、行内 blame、review 和跨平台工作的记录见 [docs/plans/product-polish-v3.md](docs/plans/product-polish-v3.md)，本轮 Git 操作补齐与视觉打磨见 [docs/plans/product-polish-v4.md](docs/plans/product-polish-v4.md)。

### 其他说明

- Pull requests 列表/详情只读操作与新建、评论、checkout 依赖本机已安装并登录的 `gh`（或 `glab`）命令行工具。
- 应用不内置 Git 实现；仓库认证、SSH 和代理行为沿用本机 `git` 的配置。

---

## English

### What it is

GitLoom is a standalone desktop Git client. Its workspace borrows the tool-window layout, dense object lists and detail panes of **IntelliJ IDEA's New UI**, while the quiet hierarchy and keyboard-first feel follow **Zed**.

The interface is built with Rust, GPUI 0.3 and gpui-kit 1.1. All Git work lives in the `gitloom-core` crate, which drives the local `git` CLI on background threads. The repository ships both the `gitloom` desktop application and the reusable `gitloom-core` crate.

### Download

Latest release: **0.4.0** — [GitLoom Releases](https://github.com/yiqiui/gitloom/releases/latest).

| Platform | Architecture | Package |
| --- | --- | --- |
| Windows | x64 | `gitloom-windows-x64.zip` |
| Windows | ARM64 | `gitloom-windows-arm64.zip` |
| macOS | Intel | `gitloom-macos-x64.tar.gz` |
| macOS | Apple Silicon | `gitloom-macos-arm64.tar.gz` |
| Linux | x64 | `gitloom-linux-x64.tar.gz` |
| Linux | ARM64 | `gitloom-linux-arm64.tar.gz` |
| Windows | x64 (installer) | `gitloom-windows-setup.exe` |

Every archive and installer has a matching `.sha256` checksum. On Windows either unzip and run
`gitloom.exe`, or use the installer: it installs for the current user, lets you choose any
writable folder, needs no administrator rights and can add Start menu and optional desktop
shortcuts. On macOS and Linux extract the archive, then run
`chmod +x gitloom && ./gitloom`. Release binaries are not code-signed or notarized, so the OS
may warn about an unknown publisher. See
[docs/releases/v0.3.1.md](docs/releases/v0.3.1.md) for the published bilingual release notes, and
[docs/releases/v0.4.0.md](docs/releases/v0.4.0.md) for the draft 0.4.0 notes.

### Features

- **Changes and commits** — stage/unstage one file or everything, discard, unified or side-by-side diff with syntax highlighting and large-diff protection; select a diff line to see inline blame (author, time and commit summary); commit or amend, commit and push, sign-off, GPG signing, changelists; a conflict review surface compares local, incoming and base versions and can accept one side, keep both, or edit and apply the merged result.
- **History and refs** — commit log with filtering, a colored commit graph with merge connectors, and an All branches / HEAD scope toggle; right-click a selected commit to copy its hash or subject, reword, drop, cherry-pick, revert, reset, check out, create a branch or tag there, or open interactive rebase; create, check out, merge, rebase onto, delete and favorite branches; tags; stashes (apply/pop/drop); worktrees; remotes; submodules; and a Pull Requests workbench (list, detail and comments, create PR, checkout branch, open in browser via local `gh` / `glab` CLI). A magic-wand button next to the commit message generates a Conventional Commits subject from the staged diff offline, or from an OpenAI-compatible endpoint configured in Settings → Commit.
- **Rewrite and trace** — cherry-pick, revert, reword and drop commits; an interactive rebase plan (pick / reword / squash / fixup / drop / edit); line-by-line blame; and a file history that follows renames.
- **Synchronization** — fetch, pull, push, sync and Update Project, with a merge/rebase update policy and Continue / Skip / Abort controls during in-progress merges and rebases.
- **Workbench** — Find Action, editable keymap, command output console, completion inputs, pre/post-commit hooks and custom actions written as `name = command`.
- **Updates and device information** — Settings → Updates offers GitHub Releases or a GitHub mirror feed, optional startup checks, a manual check, recent release notes and a link to the release page. About shows the current repository, version, operating system, computer name, architecture and memory.
- **Appearance** — 12 built-in light and dark palettes plus six editable color roles, background image with transparency, an installed font family and 14 sizes from 10 to 28 px for the interface and diff viewer, system-locale language detection and ten selectable UI languages. The app icon uses a deep slate-blue rounded tile with a blue main line and a coral-orange branch arc forming a clean two-line Git junction; the navigation rail uses restrained monochrome line icons in the spirit of IDEA, Zed and macOS, reserving color for selection and semantic states, while changed/commit file lists carry 11 colored file-type glyphs. Only output produced by `git` itself follows Git's locale.

### Screenshots

![Continuous colored commit graph with the All branches and HEAD scope toggle](docs/screenshots/v0.4.0/commit-graph.png)

![Commit details, diff and inline blame](docs/screenshots/v0.3.0/commit-diff-inline-blame.png)

![Changed files with colored file type icons](docs/screenshots/v0.3.0/file-icons.png)

![Commit context menu and shortcuts](docs/screenshots/v0.4.0/commit-actions.png)

![Pull Request workbench: list, create, detail and comments](docs/screenshots/v0.4.0/pull-requests.png)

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

With a commit selected: `F2` reword, `Ctrl+Alt+P` cherry-pick, `Ctrl+Alt+U` revert, `Ctrl+Alt+D` drop, `Ctrl+Alt+R` open the interactive rebase plan; `Ctrl+Alt+S` / `M` / `H` reset soft / mixed / hard, `Ctrl+Alt+O` check out that revision, `Ctrl+Alt+B` / `G` create a branch / tag there, and `Ctrl+Alt+C` / `X` copy the full hash / commit subject.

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
cargo +nightly test --workspace --offline --no-fail-fast
```

The repo integration suite drives a real `git` executable and benefits from serial execution on Windows to avoid transient file-handle contention. To build the optional Windows installer (requires Inno Setup 6), run `./scripts/build-windows-installer.ps1 -ExePath target/release/gitloom.exe`. UI-redesign acceptance notes are in [docs/plans/ui-redesign-and-scan-fixes.md](docs/plans/ui-redesign-and-scan-fixes.md); icons, inline blame, review, installation and cross-platform work are recorded in [docs/plans/product-polish-v3.md](docs/plans/product-polish-v3.md).

### Other notes

- Pull request listing/detail/checkout/create/comment actions rely on an installed and authenticated `gh` (or `glab`) CLI on the local machine.
- GitLoom embeds no Git implementation. Authentication, SSH and proxy behavior come from the local `git` configuration.

---

## License

Apache-2.0. See [LICENSE](LICENSE).
