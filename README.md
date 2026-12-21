<p align="center">
  <img src="assets/logo.svg" width="96" alt="GitLoom">
</p>

<h1 align="center">GitLoom</h1>

<p align="center">A Git client with the feel of IntelliJ IDEA. 界面与操作对齐 IntelliJ IDEA 的 Git 客户端。</p>

<p align="center">
  <a href="#中文">中文</a> · <a href="#english">English</a>
</p>

<p align="center">
  <img alt="license" src="https://img.shields.io/badge/license-Apache--2.0-blue.svg">
  <img alt="language" src="https://img.shields.io/badge/Rust-egui%200.31-orange.svg">
</p>

---

## 中文

### 简介

GitLoom 是一个独立的桌面 Git 客户端，用 Rust 和 egui 编写，目标是把 IntelliJ IDEA（New UI）里那套 Git 工具窗口的操作习惯搬到 IDE 之外：同样的工具窗口、同样的分组与文案、同样的快捷键、同样的“先选再提交”流程。

所有 Git 操作都通过后台线程调用 `git` 命令行完成，界面不会因为大仓库而卡住。

| 提交窗口 | Git 日志 |
| --- | --- |
| ![Commit](docs/screenshots/commit.png) | ![Log](docs/screenshots/log.png) |

| 分支弹窗 | 合并进行中 |
| --- | --- |
| ![Branches](docs/screenshots/branches.png) | ![Conflicts](docs/screenshots/conflicts.png) |

| 三路合并 | 推送 |
| --- | --- |
| ![Merge](docs/screenshots/merge.png) | ![Push](docs/screenshots/push.png) |

| 简体中文 | 浅色主题 |
| --- | --- |
| ![Chinese](docs/screenshots/commit-zh.png) | ![Light](docs/screenshots/commit-light.png) |

### 功能

**提交（Commit 工具窗口）**
- 按 IDEA 的方式分组：Merge Conflicts / Staged / Changes / Unversioned Files（可切换 Staging Area），带复选框与文件状态配色。
- 更改列表（Changelist）筛选与文件分组移动；新建/重命名/删除更改列表。
- 差异预览：并排或统一视图、行内高亮、上一处/下一处改动、空白符选项、代码语法高亮（带缓存，可开关）、外部差异工具（External Diff）。
- 提交：GPG 签名与密钥、Changelist 持久化、提交消息历史、Reanalyze 检查与自定义检查、Find Action（Ctrl+Shift+A）、可配置 keymap。
- 提交说明：最近说明历史、72 列标尺、Amend、Sign off、指定作者、GPG/SSH 签名提交、`commit.template` 模板预填。
- 工作区干净时自动带入上一条提交说明并提供修补，与 IDEA 一致。
- 回滚、暂存/取消暂存、撤销提交（改动回到已暂存状态）、创建/应用补丁、搁置（Stash）与取消搁置。
- 忽略文件：可写入 `.gitignore` 或 `.git/info/exclude`。
- 提交并推送；推送对话框列出每个分支将要推送的提交数，支持推送标签，落后远端时给出警告并可选择强制推送（对 main/master 给出额外警告）。

**日志（Git 工具窗口）**
- 彩色提交图、分支与标签标注、HEAD 标记、当前分支与非当前分支的明暗区分。
- 按消息、`user:`、`branch:`、`path:`/`file:`、`after:`/`since:`、`before:`/`until:`、哈希前缀筛选；全部/当前分支切换；滚动到底自动加载更多。
- 多选提交并比较版本；编辑提交说明、丢弃提交、从所选提交交互式变基（Pick/Reword/Squash/Fixup/Drop）。
- 右侧详情：作者、日期、父提交、分支与标签、改动文件；底部差异预览。
- 右键菜单：Show Diff、Checkout Revision、New Branch、New Tag、Cherry-Pick（可选不自动提交）、Revert（可选不自动提交）、Undo Commit、Create Patch、在托管服务上打开提交。
- 文件的 Show History 与 Annotate（Blame）。

**分支**
- 分支弹窗：Local / Remote / Tags，按名称过滤，远程分支按远程名分组，显示领先/落后计数，可收藏分支；Set Upstream、Checkout with Rebase、Merge Options。
- 新建、切换、重命名、删除分支，合并、合并选项（no-ff / squash / no-commit / 自定义消息）、变基到指定分支。

**冲突解决**
- 合并、变基、cherry-pick、revert 中断时，提交窗口顶部出现横幅（Continue / Skip / Abort）；推送被拒绝时可一键“更新并推送”。
- 冲突对话框：对选中文件选择 Merge…、Accept Yours、Accept Theirs、Accept Both。
- 三路合并编辑器：Yours / Base / Theirs 并排，逐个冲突选择一侧，支持自动解决、外部合并工具、手工编辑合并结果，Apply 写回并暂存。
- 冲突全部解决后即可提交完成操作，提交说明自动带入 Git 生成的合并说明。

**其他**
- 多仓库会话：同一窗口打开/切换多个仓库，可一键对所有仓库 Fetch / Update / Push。
- 贮藏（Stashes）：View、Apply、Pop、New Branch、Drop、Clear All，可仅贮藏选中文件。
- 标签：新建、删除、推送、抓取。
- 远程：添加、修改地址、删除、抓取。
- 子模块：查看、更新、同步、添加、初始化、取消初始化、移除、更新到最新。
- 工作树（Worktree）：列表、新建、删除、剪除、锁定/解锁、移动、修复。
- 最近检出（Reflog）快速切换、初始化仓库、Git 身份配置、查找操作（Ctrl+Shift+A）。
- Pull Request：创建/列表/详情/Checkout/评论（`gh` 或 `glab`），Open Commit on host。
- 注解（Annotate/Blame）：可指定分支/标签/提交作为起点。
- 控制台：记录执行的每条 git 命令与输出。
- 更新项目（Pull）：Merge 或 Rebase 策略可在设置里选择。
- 通知与 Git 错误详情。
- 深色 / 浅色 / 跟随系统主题，简体中文 / 英文界面，可随时切换。
- 克隆仓库、最近仓库、欢迎页。

### 快捷键

| 快捷键 | 操作 |
| --- | --- |
| `Ctrl+K` | 打开提交窗口，光标进入提交说明 |
| `Ctrl+Enter` | 提交（在提交窗口内） |
| `Ctrl+Shift+K` | 推送 |
| `Ctrl+T` | 更新项目 |
| `Ctrl+Alt+Z` | 回滚 |
| `Ctrl+D` | 显示差异 |
| `Alt+0` / `Alt+9` | 提交窗口 / Git 日志 |
| `` Alt+` `` | Git 操作弹窗 |
| `Ctrl+Shift+A` | 查找操作 |
| `Ctrl+Alt+Y` / `F5` | 刷新 |
| `Esc` | 关闭弹窗 |

### 构建与运行

需要 Rust 工具链（`cargo`）和可用的 `git` 命令。

```sh
cargo build --release
# 可执行文件在 target/release/gitloom
```

也可以直接 `cargo run --release`。首次启动可在欢迎页打开或克隆仓库；之后会自动打开最近的仓库。

设置保存在用户目录下的 `.gitloom/settings.toml`（主题、语言、git 路径、更新策略、最近仓库等）。

### 平台与性能

目标平台：

| 平台 | 架构 | 状态 |
| --- | --- | --- |
| Windows | x64 / arm64 | 本机实测通过（x64）；arm64 交叉编译检查通过 |
| macOS | Intel / Apple Silicon | 代码已适配系统主题/字体，交叉编译检查通过（无 mac 机器实测） |
| Linux | x64 / arm64 | 代码已适配系统主题/字体，交叉编译检查通过（无 Linux 机器实测） |

六个目标均已通过 `cargo check --workspace --target <triple>`；CI workflow（`.github/workflows/ci.yml`）覆盖六目标检查与主机目标测试。

Windows x64 release 实测（demo 仓库，空闲 10s）：工作集约 103 MB，私有内存约 49 MB，空闲 CPU 0%，release 可执行文件约 5.1 MB。界面采用事件驱动刷新（后台任务完成唤醒 + 文件监听），空闲时不做固定轮询。

### 项目结构

```
core/   gitloom-core：git 命令封装、输出解析、diff 布局、日志图形、设置、中英文案
app/    gitloom：egui 界面（app/src/ui 下每个工具窗口一个文件）
assets/ Logo
docs/   设计文档与截图
```

中英文案表由 `tools/i18n/` 下的脚本生成：改完界面文字后依次运行 `keys.py`（扫描源码）和 `i18n_gen.py`（写出 `core/src/i18n.rs`），再 `cargo fmt`。

`gitloom-core` 不依赖界面，可以单独使用。想看它对某个仓库的解析结果：

```sh
cargo run -p gitloom-core --example status -- /path/to/repo
```

测试：

```sh
cargo test --workspace
```

跨平台检查（需已安装对应 target）：

```sh
cargo check --workspace --target x86_64-pc-windows-msvc
cargo check --workspace --target aarch64-pc-windows-msvc
cargo check --workspace --target x86_64-apple-darwin
cargo check --workspace --target aarch64-apple-darwin
cargo check --workspace --target x86_64-unknown-linux-gnu
cargo check --workspace --target aarch64-unknown-linux-gnu
```

### 开发辅助

运行时可设置以下环境变量，用来导出应用自身窗口的画面或自动执行一串操作（便于写文档和回归检查）：

| 变量 | 作用 |
| --- | --- |
| `GITLOOM_SHOT=<png 路径>` | 界面加载完成后把窗口画面写到该文件 |
| `GITLOOM_EXIT=1` | 写完画面后退出 |
| `GITLOOM_TAB=commit\|log\|console\|worktree` | 启动后显示的工具窗口 |
| `GITLOOM_POPUP=branches,settings,push,…` | 加载后自动打开的弹窗或对话框，逗号分隔 |
| `GITLOOM_LANG=en\|zh`、`GITLOOM_THEME=dark\|light` | 界面语言与主题 |
| `GITLOOM_DELAY=<秒>` | 多少秒后截图 |
| `GITLOOM_NO_REPO=1` | 启动时不打开仓库（显示欢迎页） |
| `GITLOOM_DO=stageall,commit:<说明>,fetch,push,…` | 加载后依次执行的操作 |
| `GITLOOM_DOCK=left\|bottom` | 工具窗口停靠位置（用于布局回归） |
| `GITLOOM_FLOAT=1` | 工具窗口以浮动窗口启动（用于布局回归） |

### 路线图

- 逐行级冲突编辑与 PR 详情/review
- Commit checks / Reanalyze 面板

### 致谢

设计与交互参考了 IntelliJ IDEA 的 Git 集成，以及 NightGit、gitcraft、facett-git 和 [rebased](https://github.com/DetachHead/rebased) 等项目。

IntelliJ IDEA 是 JetBrains s.r.o. 的商标。GitLoom 是独立项目，与 JetBrains 没有关联。

### 许可证

[Apache-2.0](LICENSE)

---

## English

### About

GitLoom is a standalone desktop Git client written in Rust with egui. It brings the Git workflow of IntelliJ IDEA's VCS tool windows outside the IDE: the same tool windows, the same groups and wording, the same shortcuts, the same "select, then commit" flow.

Every Git operation runs `git` on a background thread, so the interface stays responsive on large repositories.

### Features

- **Commit tool window**: groups as in IDEA (Merge Conflicts / Staged / Changes / Unversioned Files, with an optional Staging Area view), checkboxes, status colors, diff preview (side-by-side or unified, inline highlighting, whitespace options), changelist filtering and moves, commit message history with a 72-column ruler, amend, sign-off, author override, GPG/SSH signing, rollback, stage/unstage, undo commit, create/apply patch, shelve/unshelve, ignore to `.gitignore` or `.git/info/exclude`, commit and push.
- **Push dialog**: commits per branch, "New branch" for new remotes, push tags, a warning and a force option when a branch is behind its remote (extra warning for main/master).
- **Git log**: colored graph, branch and tag labels, filters (`user:`, `branch:`, `path:`/`file:`, `after:`/`since:`, `before:`/`until:`, hash prefixes), compare two commits, edit commit message, drop commit, interactive rebase from here (Pick/Reword/Squash/Fixup/Drop), details pane, diff preview along the bottom, cherry-pick/revert (with no-commit option), create patch, open commit on the hosting service, file history and annotate.
- **Branches popup**: local, remote and tags, name filter, remote groups, favorites, ahead/behind counts, create, rename, delete, merge, merge options (no-ff / squash / no-commit / custom message), rebase.
- **Conflict resolution**: in-progress banner (Continue / Skip / Abort), "Update and Push" after a rejected push, conflicts dialog (Merge…, Accept Yours, Accept Theirs), a three-way merge editor with base, auto-resolve, external merge tool, manual merged-text editing, and a prefilled merge message for finishing the operation.
- **More**: multiple repositories in one window (Fetch/Update/Push All), stashes, tags, remotes, submodules, worktrees, recent checkouts (reflog), initialize repository, Git identity, Find Action (Ctrl+Shift+A), create pull request via `gh`/`glab` or browser compare page, console, notifications with Git's own error text.
- Dark, light and system themes; English and 简体中文, switchable at any time.

### Shortcuts

`Ctrl+K` commit window · `Ctrl+Enter` commit · `Ctrl+Shift+K` push · `Ctrl+T` update project · `Ctrl+Alt+Z` rollback · `Ctrl+D` show diff · `Alt+0` / `Alt+9` commit / log tool window · `` Alt+` `` Git operations popup · `Ctrl+Shift+A` find action · `Ctrl+Alt+Y` / `F5` refresh · `Esc` close popup

### Build and run

You need a Rust toolchain and `git` on the `PATH`.

```sh
cargo build --release
# the executable is target/release/gitloom
```

Settings live in `.gitloom/settings.toml` under your user profile.

### Platforms and performance

Targets: Windows x64/arm64, macOS Intel/Apple Silicon, Linux x64/arm64. All six targets pass `cargo check --workspace --target <triple>` (cross-checked on Windows); CI is configured in `.github/workflows/ci.yml`. Only Windows x64 has been runtime-verified on a real machine.

Windows x64 release (demo repo, idle 10s): ~103 MB working set, ~49 MB private memory, 0% idle CPU, ~5.1 MB release binary. The UI is event-driven (wakeup on background task completion + file watching), with no fixed polling while idle.

### Project layout

```
core/   gitloom-core: git CLI wrapper, output parsers, diff layout, log graph, settings, i18n
app/    gitloom: the egui interface (one file per tool window under app/src/ui)
assets/ Logo
docs/   design notes and screenshots
```

```sh
cargo test --workspace
cargo run -p gitloom-core --example status -- /path/to/repo
```

For screenshots and scripted runs the app reads a few environment variables (`GITLOOM_SHOT`, `GITLOOM_TAB`, `GITLOOM_POPUP`, `GITLOOM_LANG`, `GITLOOM_THEME`, `GITLOOM_DELAY`, `GITLOOM_NO_REPO`, `GITLOOM_DO`); see the table in the Chinese section above.

### Roadmap

GitHub / GitLab pull request integration · interactive rebase todo editor · line-level editing in conflicted files · free docking of tool windows · submodule management.

### License

[Apache-2.0](LICENSE)

IntelliJ IDEA is a trademark of JetBrains s.r.o. GitLoom is an independent project and is not affiliated with JetBrains.
