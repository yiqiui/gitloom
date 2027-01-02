<p align="center">
  <img src="assets/logo.svg" width="96" alt="GitLoom">
</p>

<h1 align="center">GitLoom</h1>

<p align="center">借鉴 IntelliJ IDEA 工具窗口与 Zed 极简工作台气质的键盘优先桌面 Git 客户端。</p>

<p align="center">
  <a href="README.md">English</a> · <strong>简体中文</strong>
</p>

<p align="center">
  <img alt="license" src="https://img.shields.io/badge/license-Apache--2.0-blue.svg">
  <img alt="language" src="https://img.shields.io/badge/Rust-GPUI%200.3-orange.svg">
  <a href="https://github.com/yiqiui/gitloom/releases/latest"><img alt="release" src="https://img.shields.io/github/v/release/yiqiui/gitloom"></a>
  <a href="https://github.com/yiqiui/gitloom/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/yiqiui/gitloom/actions/workflows/ci.yml/badge.svg"></a>
</p>

---

![GitLoom 演示：提交图、并排 diff 与代码缩略图、行内 Blame、提交操作与打开仓库对话框](docs/screenshots/demo-zh.gif)

## 简介

GitLoom 是一个独立的桌面 Git 客户端：工作区的布局借鉴 **IntelliJ IDEA New UI** 的工具窗口、对象列表与详情面板，整体气质借鉴 **Zed** 的克制层级和键盘优先交互。

- 界面：Rust + GPUI 0.3 + gpui-kit 1.1。
- Git 能力：`gitloom-core` 封装本地 `git` 命令行；读取与操作都在后台线程执行，界面保持可响应。
- 本仓库同时提供 `gitloom` 桌面程序和可独立使用的 `gitloom-core` crate。

## 下载

最新版本 **0.3.3**，下载与发布记录：[GitLoom Releases](https://github.com/yiqiui/gitloom/releases/latest)。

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
[docs/releases/v0.3.3.md](docs/releases/v0.3.3.md)（中英文）。

## 功能

- **变更与提交**：按文件、hunk、行或全部进行暂存/取消暂存，并可按文件、hunk 或行丢弃更改；统一或并排 diff，语法高亮，替换行内的变更片段二次高亮，大 diff 保护；diff 右侧提供代码缩略图（minimap），点击跳转，悬停时浮出光标处的代码预览；选中 diff 行可查看作者、时间与提交摘要的行内 blame；提交、amend、提交并推送，Sign off，GPG 签名，changelists；冲突审查页可对照本地、传入与共同基底版本，接受一侧、保留两者或手动编辑合并结果。提交信息旁提供 AI 生成按钮，可根据暂存区 diff 离线生成 Conventional Commits 标题，也支持在「设置 → Commit」配置 OpenAI 兼容接口生成；AI 拆提交助手可将暂存改动按文件拆成多个粒度清晰的提交。
- **历史与分支**：提交日志支持筛选与分页，彩色提交图与合并连线，可在「所有分支」与当前分支（HEAD）之间切换；选中提交后右键即可复制哈希/主题、reword、drop、cherry-pick、revert、reset、checkout、从此处新建分支或标签，或打开交互式 rebase；创建/切换/合并（带选项对话框）/rebase 到分支、重命名远程分支、删除、收藏；标签、stash（apply / pop / drop）、worktrees、remotes、submodules（克隆/更新选项对话框）；reflog 查看器与撤销最近一次提交（soft reset，根提交安全）；任意两个修订版本或提交之间的对比；Pull requests 页面支持列表、详情与评论查看、新建 PR、checkout 分支、在浏览器打开，以及 CI 检查、评审与合并（通过本机 `gh` / `glab` CLI）。
- **Git LFS**：独立的 LFS 页面列出 patterns 与被跟踪文件状态，支持快速添加 chips、pull / fetch / prune 以及 `git lfs track` / `install` 管理。
- **本地历史**：破坏性操作前自动保存文件级快照，侧栏面板中浏览，保留条数可在设置中按文件数配置。
- **改写与追溯**：cherry-pick、revert、reword、丢弃提交、交互式 rebase 计划（pick / reword / squash / fixup / drop / edit）、逐行 blame（忽略空白、按修订导航）和紧跟重命名历史的文件日志。
- **同步**：fetch、pull、push、sync、Update Project，均带选项对话框（force、tags、upstream、keep-merges rebase、keep reset 模式）；可推送至选中提交（Push Up to Here）；更新策略可选 merge 或 rebase；merge/rebase 过程可 Continue / Skip / Abort；后台自动 fetch 保持日志新鲜。
- **工作台**：命令面板（Find Action）、带冲突指示的可编辑快捷键、命令输出记录、补全输入、提交信息历史、提交前/后 hook、自定义动作（`name = command`）；IDEA 风格的「打开仓库」「克隆仓库」对话框，支持最近仓库、目录选择器与克隆目标预览；外部编辑器与终端启动（已安装 Windows Terminal 时优先使用）；原生标题栏与应用菜单栏合并为一行并支持 IDEA 式悬停切换，`Esc` 可关闭菜单、下拉与对话框。
- **更新与设备信息**：Settings → Updates 可选择 GitHub Releases 或 GitHub 镜像源，开关启动时自动检查，手动检查更新，查看近期版本说明并打开发布页；About 显示当前仓库、版本、操作系统、计算机名、架构与内存。
- **外观**：内置 12 套明暗配色，也可自定义六种界面颜色；支持背景图与透明度；可选择本机字体家族与 10–28 px 的 14 档字号——两者均改为 IDEA 式锚定下拉（字体列表可搜索、逐字体预览并勾选当前值）；界面语言默认跟随系统且可手动选择 10 种语言，以等宽网格排布。应用图标采用深石板蓝圆角底、蓝色主干线与珊瑚橙分支弧线加 Git 菱形的双线地铁交汇设计，线条简洁克制；导航栏采用遵循 IDEA / Zed / macOS 审美的单色线性图标，仅选中态与操作语义着色；变更与提交文件列表带 11 类彩色文件类型标识。仅 `git` 自身的输出沿用其本地化结果。

## 界面截图

<table>
  <tr>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/zh/commit-graph.png"><img src="docs/screenshots/thumbs/v0.3.3/zh/commit-graph.png" alt="连续彩色提交图：所有分支与 HEAD 切换"></a><br><sub>连续彩色提交图 · 所有分支 / HEAD 切换</sub></td>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/zh/commit-diff-minimap.png"><img src="docs/screenshots/thumbs/v0.3.3/zh/commit-diff-minimap.png" alt="提交详情、并排 diff 与右侧代码缩略图"></a><br><sub>提交详情、并排 diff 与右侧代码缩略图</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/zh/open-repository.png"><img src="docs/screenshots/thumbs/v0.3.3/zh/open-repository.png" alt="打开仓库对话框：目录输入、浏览与最近仓库"></a><br><sub>打开仓库 · 最近仓库与目录选择器</sub></td>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/zh/clone-repository.png"><img src="docs/screenshots/thumbs/v0.3.3/zh/clone-repository.png" alt="克隆仓库对话框：URL、父目录与克隆目标预览"></a><br><sub>克隆仓库 · URL、父目录与克隆目标预览</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/zh/commit-diff-inline-blame.png"><img src="docs/screenshots/thumbs/v0.3.3/zh/commit-diff-inline-blame.png" alt="提交详情、diff 与行内 Blame"></a><br><sub>提交详情、diff 与行内 Blame</sub></td>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/zh/file-icons.png"><img src="docs/screenshots/thumbs/v0.3.3/zh/file-icons.png" alt="变更文件与彩色文件类型图标"></a><br><sub>变更文件与彩色文件类型图标</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/zh/commit-actions.png"><img src="docs/screenshots/thumbs/v0.3.3/zh/commit-actions.png" alt="提交右键菜单与快捷键"></a><br><sub>提交右键菜单与快捷键</sub></td>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/zh/pull-requests.png"><img src="docs/screenshots/thumbs/v0.3.3/zh/pull-requests.png" alt="Pull Request 工作台与新建表单（列表需要已登录的 GitHub CLI）"></a><br><sub>Pull Request 工作台 · 需要登录 GitHub CLI</sub></td>
  </tr>
</table>

点击缩略图可查看原始大图。

## 运行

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

## 默认快捷键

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
| `` Alt+` `` | 打开 Git 菜单 |
| `Ctrl+Alt+Z` | 丢弃选中的更改 |

选中一个提交后：`F2` 改写提交说明，`Ctrl+Alt+P` cherry-pick，`Ctrl+Alt+U` revert，`Ctrl+Alt+D` drop，`Ctrl+Alt+R` 打开交互式 rebase；`Ctrl+Alt+S` / `M` / `H` 分别为 soft / mixed / hard reset，`Ctrl+Alt+O` checkout 该版本，`Ctrl+Alt+B` / `G` 从此处新建分支 / 标签，`Ctrl+Alt+C` / `X` 复制完整哈希 / 提交主题。

## 项目结构

```text
core/       gitloom-core：模型、Git CLI 服务、图布局、diff/highlight、设置与多语言
app/        gitloom：GPUI 桌面程序（main / state / app_view / settings_ui / icon_art）
assets/     应用与 README 图标
docs/       设计文档与历史资料
.github/    CI 与发布工作流
```

架构边界：`gitloom-core` 不依赖任何 GUI 库；`app` 只负责 GPUI 渲染、窗口状态和把用户动作派发给 core。

## 开发与验证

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

## 其他说明

- Pull requests 列表/详情只读操作与新建、评论、checkout 依赖本机已安装并登录的 `gh`（或 `glab`）命令行工具。
- 应用不内置 Git 实现；仓库认证、SSH 和代理行为沿用本机 `git` 的配置。

## 许可证

Apache-2.0，详见 [LICENSE](LICENSE)。
