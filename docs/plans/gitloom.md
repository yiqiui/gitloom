# GitLoom — Rust + egui 的 IDEA 风格 Git 客户端

> Status: M1–M3 已完成；M4 主体功能已落地（日志/合并变基/推送PR/提交窗口增强/多仓库等）；六目标交叉检查通过，Windows x64 实测通过
> Created: 2026-12-19

## 1. 背景与目标

IDEA 的 Git 插件是很多开发者最顺手的 Git 工作流，但离开 IDE 就用不了。GitLoom 用 Rust + egui 做一个独立、开源（Apache-2.0）的 Git 客户端，界面与操作对齐 IntelliJ IDEA（New UI）的 Git 工具窗口。

成功标准：
- 界面布局、配色、文案、快捷键与 IDEA Git 工具窗口一致（深/浅色主题）。
- 覆盖 Commit、Diff、Log、Branches、Console、Stash、Tags、Remotes、File History、Blame、冲突解决。
- 中英双语可切换，切换后立即生效并持久化。
- 大仓库不卡 UI：所有 git 操作在后台线程执行。
- 项目位置：`D:\workspace\kaifa\jilu\gitloom\`（独立项目文件夹，也是仓库根目录）。

## 2. 范围

### M1–M3（已完成）
- M1：骨架、主题、Commit 窗口、Diff 查看器（并排/统一）
- M2：Log（图形化分支线、筛选、详情）、Branches 弹窗、Console、Worktree 视图
- M3：Stash、Tags、Remotes、File History、Blame/注解、冲突解决对话框、设置

### M4（本轮已落地主体）
- 日志：多选比较、编辑提交说明、丢弃提交、交互式 rebase todo 编辑器、since/until/path 筛选、托管服务提交链接。
- 提交窗口：Staging Area 切换、Changelist 筛选/移动/新建重命名删除（会话内）、创建/应用补丁、忽略文件、Sign commit。
- 合并/变基：合并选项（no-ff/squash/no-commit/自定义消息）、cherry-pick/revert 选项、三路合并基线显示、自动解决、外部合并工具、手工编辑合并结果。
- 推送/PR：推送标签、main/master 强推警告、推送被拒后“更新并推送”、创建 PR（gh/glab 或浏览器比较页）、分支收藏与远程分组。
- 其他：最近检出（reflog）、子模块、初始化仓库、Find Action（Ctrl+Shift+A）、Git 身份配置、多仓库会话与 Fetch/Update/Push All。

### 本轮补齐（M4+）
- Diff 代码语法高亮（轻量单遍 tokenizer + 有界 LRU 缓存，零新增依赖；设置中可开关并持久化）。
- 工具窗口停靠：左侧 / 底部 / 浮动三种模式，标题栏切换按钮 + 设置持久化；新增 `GITLOOM_DOCK` / `GITLOOM_FLOAT` 回归开关。
- 修复 `REBASE_HEAD` 导致的成功 rebase 后仍误报进行中的缺陷（仅以 `rebase-merge/` `rebase-apply/` 判定）。
- 后台 session 关闭语义：稳定 session id 路由 + hidden session 保留，关闭/重开标签不再错投后台结果；`same_repo` 去重测试。
- 真实 git 端到端回归：`rebase` continue/skip/abort、`cherry-pick` continue/abort、`revert` abort、worktree 新建删除、标签推送删除、远程 URL 修改；GUI 截图确认冲突 Continue/Skip/Abort 按钮、diff 高亮、三种停靠形态、worktree/tags/remotes 窗口。

### 仍未完成 / 后续
- 更完整的 IDEA Git 功能清单逐项对照与缺口实现（见下节）。
- macOS/Linux 真实机器运行验证（当前仅交叉编译检查 + CI；本机仅 Windows x64）。

## 3. 设计

### 3.1 架构

```
┌──────────────────────────── eframe / egui ────────────────────────────┐
│ app.rs  AppState(当前仓库、工具窗口布局、选中项、弹窗栈)                 │
│ ui/     theme · i18n · widgets(tree/table/splitter/popup)             │
│         commit · log · branches · console · diff · history · blame    │
│         stash · tags · remotes · conflict · settings · worktree       │
└───────────────┬─────────────────────────────▲─────────────────────────┘
                │ Command(后台执行)             │ Task<T> 结果(generation 校验)
┌───────────────▼─────────────────────────────┴─────────────────────────┐
│ core/  RepoService(trait) ── GitCliService(封装 git 子进程)             │
│        executor(后台线程 + mpsc) · model · parser · error               │
└────────────────────────────────────────────────────────────────────────┘
```

数据流：UI 发起 `Task::spawn(repo, GitCmd, 回调)` → executor 线程执行 `git` → 结果带 `generation` 回传 → 每帧 `collect()` 时丢弃过期结果、更新 `AppState` → 下一帧重绘。仓库状态每次变更后递增 `generation`，避免旧结果覆盖新状态。

### 3.2 Crate 划分

- `core`（lib，crate 名 `gitloom-core`）：不依赖 egui，可单测。
- `app`（bin，crate 名 `gitloom`）：依赖 `core` 与 eframe。

### 3.3 关键接口

```rust
pub struct Repo { pub root: PathBuf }            // 已打开的仓库

pub trait RepoService: Send + Sync {
    fn status(&self, r: &Repo) -> Result<RepoStatus>;
    fn log(&self, r: &Repo, q: &LogQuery) -> Result<Vec<Commit>>;
    fn branches(&self, r: &Repo) -> Result<Vec<Branch>>;
    fn remotes(&self, r: &Repo) -> Result<Vec<Remote>>;
    fn tags(&self, r: &Repo) -> Result<Vec<Tag>>;
    fn stash_list(&self, r: &Repo) -> Result<Vec<StashEntry>>;
    fn show_file(&self, r: &Repo, rev: &str, path: &str) -> Result<Vec<u8>>;
    fn diff(&self, r: &Repo, spec: &DiffSpec) -> Result<Vec<FileDiff>>;
    fn blame(&self, r: &Repo, path: &str, rev: Option<&str>) -> Result<Vec<BlameLine>>;
    fn run(&self, r: &Repo, args: &[&str]) -> Result<CommandOutput>;
}

pub struct Executor { /* 线程池 + mpsc::Sender<TaskResult> */ }
impl Executor {
    pub fn submit<T: Send + 'static>(&self, gen: u64, job: impl FnOnce() -> Result<T> + Send + 'static) -> TaskId;
    pub fn collect(&self) -> impl Iterator<Item = (TaskId, u64, Result<Box<dyn Any>>)>;
}
```

Executor 的 `T` 通过 `Box<dyn Any>` 回传，调用方 `downcast` 到具体类型。

### 3.4 Git 命令映射

| 功能 | 命令 |
|---|---|
| 状态 | `git status --porcelain=v2 -z --branch` |
| 日志 | `git log --pretty=format:... --date-order`，按 `--skip/-n` 分页 |
| 分支图 | 从 log 的 parent 字段在本地构建 DAG，计算 lane（与 IDEA 相同的彩色并行线） |
| Diff | `git diff --no-color --unified=3 <spec>`，`--numstat` 取变更行数 |
| 文件内容 | `git show <rev>:<path>` / 工作区直接读 |
| 暂存/撤销暂存 | `git add -- <path>` / `git restore --staged -- <path>` |
| 撤销更改 | `git restore -- <path>` / `git checkout <rev> -- <path>` |
| 提交 | `git commit -m ...`，`--amend`、`-s`(sign-off)、`--author`、`--no-verify` |
| 分支操作 | `switch` `branch` `merge` `rebase` `branch -d/-D` `rebase --onto` `cherry-pick` `revert` `reset` `revert --continue` |
| 远端 | `fetch --all --prune` `pull` `push` `push --force-with-lease` `push -u` `remote add/remove/rename/set-url` |
| Tag | `tag` `tag -a -m` `tag -d` `push --tags` `push --delete origin <tag>` |
| Stash | `stash push -m` `stash list --format=...` `stash apply/pop/drop/show` `branch` |
| Blame | `git blame --porcelain <rev> -- <path>` |
| 文件历史 | `git log --follow -- <path>` |
| Worktree | `worktree list --porcelain` `add` `remove` `prune` |
| 冲突 | `git checkout --ours/--theirs -- <path>`、`git add` 标记已解决 |

所有路径参数以 `--` 结尾的独立参数传入，不拼接字符串，避免路径被当作选项或被注入。

### 3.5 UI 结构（对齐 IDEA）

- 左侧垂直工具条（Commit / Log / Branches / Worktree / Console 图标，对应 IDEA 的工具窗口栏），底部状态栏显示当前分支、同步状态。
- **Commit 窗口**：变更列表（按 Changes / Unversioned / Changelist 分组，勾选框）、提交信息编辑框（最近消息下拉、amend / sign-off 复选）、Commit / Commit and Push / Rollback 工具条。
- **Log 窗口**：左侧图形 lane + 提交列表（Graph / Hash / Subject / Author / Date 列），右侧详情（哈希、作者、提交者、父提交、分支/标签、消息、文件列表），支持按分支、作者、消息、哈希筛选。
- **Branches 弹窗**：Local / Remote / Tags 树，当前分支加粗，选中后右侧显示操作按钮（Checkout、New Branch、Merge、Rebase、Update Project、Push、Rename、Delete）。
- **Diff 查看器**：并排/统一切换、行内高亮、行号、变更块导航、白色空格显示开关；应用到 Commit 窗口右侧、Log 文件列表、History。
- **冲突对话框**：分组展示合并冲突的文件，每个文件可选 Accept Yours / Accept Theirs / Accept Both / Merge（打开 diff 查看器三栏），完成后 `git add`。
- **File History / Blame**：文件级提交列表与逐行注解（作者、日期、哈希、消息），与 IDEA 的 Show History / Annotate 一致。
- **Console**：显示执行的 git 命令与输出，红色显示 stderr 错误。
- **设置**：外观主题（深/浅/跟随系统）、语言（中/英）、git 可执行路径、默认克隆目录。

### 3.6 主题与 Logo

IntelliJ New UI 色板：

| 角色 | 深色 | 浅色 |
|---|---|---|
| 编辑器/窗口背景 | `#1E1F22` | `#F7F8FA` |
| 面板 | `#2B2D30` | `#FFFFFF` |
| 边框 | `#393B40` | `#D8DADE` |
| 主文本 | `#DFE1E5` | `#1E1F22` |
| 次要文本 | `#9DA0A8` | `#6C707E` |
| 强调色 | `#3574F0` | `#3574F0` |
| 选中 | `#2E436E` | `#D4E2FF` |
| 新增 | `#5FAD65` | `#46A758` |
| 删除 | `#DB5C5C` | `#DB5C5C` |
| 修改 | `#D6BF6C` | `#C99522` |

- 字体：UI 字体从系统加载（Windows 优先 Microsoft YaHei UI，macOS PingFang，Linux Noto Sans CJK），保证中文不出现方块；等宽字体用于哈希和 diff。
- Logo：`assets/logo.svg`，圆角方块底色强调蓝，两条分支线（白 + 橙）交汇到一个 commit 圆点，表达"分支为线、merge 成布"。应用内同时提供 `painter` 绘制版本，用于窗口标题栏和 README。
- 名称：**GitLoom**，crate 名 `gitloom` / `gitloom-core`。

### 3.7 国际化

- `core` 的 `i18n` 模块：键即英文原文，`tr(key)` / `trf(key, &[("name", value)])` 按当前语言取文案；`set_lang` 切换，缺少翻译的键回退为英文。
- 文案表 `core/src/i18n.rs` 由 `tools/i18n/` 下的脚本生成：`keys.py` 扫描源码里的 `tr("…")`，`i18n_gen.py` 按“英文 → 中文”对照表写出 Rust 文件。重新生成后运行 `cargo fmt`。
- 语言与主题存于 `~/.gitloom/settings.toml`（serde + toml），启动时读取。

### 3.8 错误处理

- `core::Error` 枚举：`Git{args, code, stderr}` / `Io` / `Parse` / `NotARepo` / `Invalid`。
- 可预期错误（合并冲突、推送被拒绝、没有可提交内容等）在界面以 IDEA 风格的通知或对话框展示；通知正文显示 Git 的报错原因，完整命令与输出写入 Console。没有文件日志。

## 4. 文件清单

| 文件 | 说明 |
|---|---|
| `Cargo.toml` | workspace：`core`、`app` |
| `README.md` `LICENSE` `.gitignore` | 中英双语说明与截图、Apache-2.0、忽略规则 |
| `assets/logo.svg` | Logo |
| `core/Cargo.toml` | gitloom-core |
| `core/src/lib.rs` | 模块导出 |
| `core/src/error.rs` | Error 枚举 |
| `core/src/model.rs` | RepoStatus、FileEntry、ChangeEntry、Commit、Branch、Tag、Stash、FileChange、BlameLine、MergeSegment 等 |
| `core/src/executor.rs` | 后台线程 executor（thread + mpsc） |
| `core/src/service.rs` | RepoService trait + GitCliService，所有 git 命令的参数都在这里构造 |
| `core/src/parser.rs` | porcelain v2、log、branch、tag、stash、worktree、blame 输出的解析 |
| `core/src/graph.rs` | 提交 DAG → 图形 lane 计算 |
| `core/src/diff.rs` | unified diff 解析、并排/统一布局、行内高亮 |
| `core/src/i18n.rs` | 中英文案表（生成） |
| `core/src/settings.rs` | 设置持久化 |
| `core/examples/status.rs` | 调试小工具：打印某个仓库的状态与分支 |
| `core/tests/repo.rs` | 集成测试 |
| `app/Cargo.toml` | gitloom（bin）：eframe / egui / egui_extras / rfd / ab_glyph / image |
| `app/src/main.rs` | 入口、窗口、图标 |
| `app/src/app.rs` | 状态、任务调度、generation、结果处理，以及开发用的截图/脚本钩子 |
| `app/src/actions.rs` | 用户操作与快捷键 |
| `app/src/ui/mod.rs` | 主菜单、工具窗口栏、状态栏、Git 操作弹窗、布局 |
| `app/src/ui/theme.rs` | New UI 色板、间距、Visuals |
| `app/src/ui/fonts.rs` | 系统字体加载（含中文回退） |
| `app/src/ui/icons.rs` | 手绘线性图标与窗口图标 |
| `app/src/ui/widgets.rs` | 按钮、表头、分割条、搜索框、标签片等通用控件 |
| `app/src/ui/commit.rs` | Commit 窗口 |
| `app/src/ui/diff_view.rs` | Diff 查看器与独立 Diff 窗口 |
| `app/src/ui/log.rs` | Git 日志 |
| `app/src/ui/branches.rs` | Branches 弹窗 |
| `app/src/ui/console.rs` | Console |
| `app/src/ui/worktree.rs` | Worktree 视图 |
| `app/src/ui/stash.rs` `tags.rs` `remotes.rs` | 管理窗口 |
| `app/src/ui/history.rs` `blame.rs` | File History / Annotate |
| `app/src/ui/conflict.rs` `merge.rs` | 冲突对话框、三路合并编辑器 |
| `app/src/ui/dialogs.rs` `settings_ui.rs` | 输入/确认/错误对话框、设置 |
| `app/src/ui/notify.rs` `welcome.rs` | 通知、欢迎页 |
| `tools/i18n/` | 文案扫描与生成脚本 |
| `docs/plans/` `docs/screenshots/` | 本文档、截图 |

## 5. 测试与验证

- 单元（core，22 个）：parser、graph、diff、i18n、settings、service/web 等。
- 集成（core，11 个，`core/tests/repo.rs`）：在临时目录建真实仓库，覆盖状态解析、提交与修补、回滚、分支/标签/贮藏、blame 与历史（含重命名）、用合并内容解决冲突、取一侧解决冲突、drop/squash、reword、reflog/config/init/merge 选项、patch/ignore 等。
- 界面：应用内置截图导出与脚本化操作（见 README“开发辅助”）。对主要工具窗口、对话框、中英文与深浅主题截图检查；在演示仓库副本上跑通提交、贮藏与弹出、抓取、新建并切换分支、解决冲突并完成合并、推送（成功与被拒绝）、拉取等链路。
- 跨平台：六目标 `cargo check --workspace --target <triple>` 通过（Windows x64/arm64、macOS Intel/Apple Silicon、Linux x64/arm64）；CI 配置于 `.github/workflows/ci.yml`。
- 性能（Windows x64，release，demo 仓库，空闲 10s）：工作集约 103 MB，私有内存约 49 MB，空闲 CPU 0%，release 可执行文件约 5.1 MB；空闲期无固定轮询（任务完成唤醒 + 文件监听）。
- 仍未做端到端实测的部分：macOS/Linux 真机运行；rebase/cherry-pick/revert 中断后 Continue/Skip/Abort 全链路；worktree 新建删除；标签推送删除；远程地址修改。

## 6. 发布与回滚

纯本地应用，无迁移。设置文件损坏时回退默认值并备份为 `settings.toml.bak`。

## 7. 风险与待定

- egui 没有现成的停靠布局，本轮用固定分栏 + 可拖动分割条实现，不实现自由停靠。
- 大仓库 log：先加载 1000 条，滚动到底部再加载 500 条。
- Windows 下中文路径/文件名：所有命令加 `-c core.quotepath=false`，输出按 UTF-8 解码并保留 `-z` 分隔。
- 语法高亮：当前 diff 不做语言级高亮，仅新增/删除/行内高亮；语法高亮/缓存仍待后续实现。

## 8. 实现记录

2026-12-19：M1–M3 完成。2026-12-20：M4 主体功能落地（日志增强、交互式 rebase、合并选项/三路基线/自动解决/手工编辑、推送标签与 PR、changelist/补丁/忽略/签名提交、最近检出/子模块/初始化/Find Action/Git 身份/多仓库），修复 origin/HEAD 远程分组与若干对话框问题，补齐 i18n/README/CI，六目标检查通过，Windows x64 release 空闲实测通过。

调试过程中确认的几条 egui 0.31 约定，后续维护时容易再踩：

- `ui.new_child()` 时必须带唯一的 `id_salt`（这里统一用 `ui.next_auto_id()`）。否则兄弟子区域共享同一个 ID，它们里面的滚动区、输入框会串状态——表现为列表空白、内容错位。
- `egui::Window` 的边框只包裹内容“占用”过的区域。手工定位内容的窗口要在闭包开头先 `set_min_size` 占用它布局所用的区域，而且必须在该 `ui` 的任何 `add_space` 之前，否则每帧都会变高。
- 按内容自适应的窗口（`auto_sized()`）里，按钮行不要用垂直居中的布局（`Align::Center`），它会撑满剩余高度；用 `Align::Min`。
- 弹窗（`Area`）第一帧是量尺寸 pass，尺寸未定；给弹窗固定尺寸并在内容区里声明占用。
- 操作约定与 IDEA 一致：`Ctrl+K` 打开提交窗口并把光标放进提交说明，`Ctrl+Enter` 才提交。
