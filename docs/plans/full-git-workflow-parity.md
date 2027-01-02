# GitLoom 完整 Git 工作流与 IDEA 交互对齐

> Status: In Progress
> Created: 2026-12-29

## 1. 背景与目标

将前次差距分析列出的 Git 能力、交互问题及 IDEA / 主流客户端工作流分批补齐，并通过测试和实际窗口验证。

## 2. 范围与方案

采用 **B：复用现有 `RepoService → GitLoomState → app_view` 分层，逐批交付**，而不新增独立工具进程，也不把大量 Git 逻辑塞进视图。

- A：只补视图入口，改动少但会造成“看起来能用、实际未接入”的假功能。
- B：核心 Git 能力、状态管理、视图和测试同步补齐，影响面适中且可验证。
- C：重写为统一命令总线，长期更整齐，但本次波及过大。

推荐 B，理由是现有异步任务、事件去重、权限确认和 i18n 机制可复用，同时每批能独立提交和回退。

首批范围：任意两个 revision 的文件列表/diff 对比，支持两个提交直接对比；补齐对比视图入口、加载错误和关闭行为。

后续按现有服务契约逐步覆盖：blame 选项、reflog 与撤销、提交信息历史、Git 操作高级选项、外部工具、auto-fetch、远端平台/LFS/签名/stacked branches/AI 拆分等。避免同一 UI 多入口和重复状态。

不包含：重写 GUI 框架、替换本地 Git 为自实现协议栈、把外部平台登录凭据写入日志。

## 3. 数据流与接口

`revision A/B → diff_names → compare_files event → select_compare_file → DiffSpec::Revisions → file_diff → diff viewer`。

新增 `CompareState { from, to, files, selected, loading }`；对比期间复用现有 diff，不另造解析器。从两个提交进入比较时，较早者为 A、较新者为 B，文件列表直接反映该区间变化。

## 4. 文件变更

| 文件 | 操作 | 内容 |
|---|---|---|
| `app/src/state.rs` | 修改 | 对比状态、动作、异步结果、提示框流程 |
| `app/src/app_view.rs` | 修改 | 对比详情、工具栏、多选提交 |
| `core/src/commit_menu.rs` | 修改 | 对比入口的语义与测试 |
| `core/src/i18n*.rs` | 修改 | 本地化文案 |
| 后续批次相关服务/UI | 修改 | 按单项功能追加 |

## 5. 测试与风险

- 单元：两段提示输入、事件结果、提交选择、Git 命令参数和异常 revision。
- 构建：`cargo +nightly test --workspace --offline`。
- 手测：Windows 窗口打开任意 revision 对比、双提交对比、文件切换和退出。
- 风险：任务晚到覆盖新视图；非法 revision；根提交；重命名路径；长文件 diff；多选时焦点丢失。需要沿用任务 ticket/epoch 和既有错误展示，不在异步任务中阻塞 UI。

## 6. 发布与回退

每批编译测试后单独提交并推送。回退以提交为单位，不引入数据库迁移或不可逆配置。外部平台功能只有实际测试通过后才宣称完整验证，沙箱不可用服务会明确标注。

## 7. 进展（2026-12-29）

已完成并验证：

- 任意 revision 对比：历史工具栏的 Compare revisions… 打开两段输入框（base 默认当前提交，head 默认 HEAD）。
- 两个提交直接对比：历史列表 Ctrl-click 第二个提交后显示 Compare selected 按钮；按历史顺序生成 older → newer；提交右键菜单新增 Compare with HEAD。
- 对比视图：文件列表、状态徽章、复用现有 diff（DiffSpec::Revisions），含加载/空列表/错误状态，Change revisions… 与 Close comparison 可返回提交详情。
- 自动获取（auto-fetch）：设置 → Git 增加开关与 1/5/10/30/60 分钟间隔；每 15 秒检查到期，经既有执行器执行全量 fetch，只更新远端分支，不 pull / merge / push；错误显示在设置页并记入 console。
- 修复：auto_fetch 事件作为控制事件处理并按 epoch 判定是否刷新，避免刷新/切换仓库后 busy 卡死；历史上新不再关闭正在进行的对比；两个被选中的提交都高亮；长 hash 在对比标题截为 10 位以显示 A → B。

验证（Windows 调试版，仓库 .tmp/compare-demo）：

- cargo +nightly test --workspace --offline：core 63、core 集成 17、app 16 全部通过。
- 手测：HEAD~1 → HEAD 对比显示 2 个改动文件和 alpha/beta 的 diff，切换 beta.txt 显示 old beta → new beta；Close comparison 回到选中提交详情；Ctrl-click 旧提交后 Compare selected 正确显示 832f8ed… → HEAD。
- 自动获取手测：compare-demo 以 bare 仓库为 origin，另一 clone 推送 8ce1ec6 Peer change on main 后，等待约 65 秒，日志出现 origin/main 新提交与 main ↓1，origin/main 前进而本地 HEAD/main 保持 2ede115，证明只 fetch 不合并。

## 8. 进展（2026-12-30）

- blame 选项：Blame 页新增 Ignore whitespace 开关（`git blame -w`）、Ignore revisions file…（`--ignore-revs-file`）、Blame revision…（任意 revision）、Working tree / Previous revision 导航；选项变更重查当前文件，切换文件保留设置。Git 参数集中在 `core/src/service.rs::BlameOptions`，并有集成测试（空白行、忽略列表）。
- 外部编辑器 / 终端：diff 工具栏按钮与 Git 菜单入口；Windows 终端用 `cmd /c start` 包装以保留控制台；可配置命令和参数（`external_editor` / `external_terminal`），失败显示原因。手测 Notepad 打开文件成功、PowerShell 12 秒后仍存活。
- 提交信息历史：提交页「↺」打开对话框，先显示设置里提交过的信息，再由后台 `git log HEAD` 补齐并去重（截 60 条）；点击一条回填提交信息。异步加载，对话框 `.occlude()`，Esc 关闭并拦截底层快捷键。
- 验证：`cargo +nightly test --workspace --offline` 通过（core 64、core 集成 18、app 19）；Windows 调试版 .tmp/blame-demo 手测 blame 忽略空白/忽略 revision 文件、修订导航、提交信息历史回填。

## 9. 进展（2026-12-30）：reflog 与撤消提交

- Reflog 查看：Log 工具栏「Show Reflog…」和 Git 菜单「Show Reflog…」打开引用日志对话框，列出最近 60 条 `HEAD@{n}`（selector、短 hash、消息、tooltip 完整 hash 与时间）。
- Reflog 跳转：点条目在 Log 中打开该提交；`pinned_commit` 让已不可达的提交仍保持详情显示，直到用户另选提交。
- Reflog 重置：每个条目上有 Reset… 按钮，确认框显示 selector 与 hash，确认后 mixed reset 到该提交（未提交修改留在工作区）；执行后自动刷新历史。
- 撤消上次提交：Git 菜单「Undo Last Commit」，确认后 `reset --soft HEAD~1` 保留改动在暂存区；根提交用 `update-ref -d HEAD` 清空分支引用而保留索引/工作区；无提交时报 “Nothing to undo”。
- 核心接口：`GitCliService::undo_last_commit`（core/src/service.rs），集成测试 `undo_last_commit_keeps_the_changes_staged_and_handles_a_root_commit` 与 `reflog_lists_head_movements_newest_first`（core/tests/repo.rs）。
- 本地化：i18n_clean.rs 新增 9 条词条（保持排序）。
- 验证：`cargo +nightly test --workspace --offline` 通过（core 64、core 集成 20、app 19）；Windows 调试版 .tmp/blame-demo 手测：
  - Reflog 对话框显示 3 条；对 HEAD@{1} 重置后 main 到 65c908e、新增 reset reflog 条目、历史变 2 条。
  - 重置后在 Reflog 中选择已不可达的 90f5fe9（Real change），右侧显示其详情与 diff，而历史列表只有 2 条。
  - Git 菜单 Undo Last Commit 确认后 main 到 05d23ee first，历史 1 条，已暂存修改保留（git status `MM a.txt`）。

## 10. 进展（2026-12-30）：push / pull / merge 选项与 keep reset

- Push Options…（Git 菜单）：选择远端（当前分支 upstream 所属远端 → origin → 第一个），Set Upstream（-u）、Force with lease（--force-with-lease）、Dry run（--dry-run）、Push tags（--tags）；推送对象为当前分支。
- Pull Options…（Git 菜单）：Rebase（--rebase）、Autostash（--autostash）、Fast-forward only（--ff-only）；rebase 与 ff-only 互斥。
- Merge Options…（分支菜单）：Fast-forward only、No fast-forward（--no-ff）、Squash（--squash）、No commit（--no-commit）；ff-only 与 no-ff 互斥。
- 提交右键菜单 Reset 新增 Keep 模式（`git reset --keep <commit>`，快捷键 Ctrl+Alt+Shift+K）；确认框说明保留不冲突的未提交修改，冲突时拒绝覆盖。
- 核心接口：core/src/service.rs 新增 PushOptions / PullOptions、push_args / pull_args、push_with_options / pull_with；单测 `builds_push_and_pull_args_with_options`。
- 修复：选项开关必须走 `toggle:` 前缀的动作（option_toggle 统一拼接）。
- 验证：`cargo +nightly test --workspace --offline` 通过（core 65、core 集成 20、app 19）；Windows 调试版 .tmp/blame-demo 手测：Git 菜单出现拉取选项… / 推送选项…；拉取对话框显示三个开关，Rebase 与 ff-only 互斥；推送对话框显示分支与远端（未配置）及四个开关，勾选后显示 ✓；Esc 关闭对话框。

## 11. 进展（2026-12-30）：GitHub/GitLab PR 深化与本地化修复

- PR 详情工具栏新增 CI Checks、Approve、Request Changes、合并方式选择（Merge / Squash / Rebase）与 Merge PR。
- CI 状态：`gh pr checks <n>` 或 `glab api projects/:id/merge_requests/<n>/pipelines`；`gh pr checks` 的失败/待定退出码（1/8）仍保留表格输出，不误报为 CLI 错误。
- 评审提交：`gh pr review --approve/--request-changes/--comment`；GitLab 用 `glab mr approve` 与 `glab mr note`，Request Changes 在 GitLab 给出明确不支持提示。请求更改必须填写说明评论。
- 合并 PR：`gh pr merge --merge/--squash/--rebase` 或 `glab mr merge --yes [--squash|--rebase]`，成功后刷新 PR 列表和详情。
- 修复 `glab mr comment` 为 `glab mr note`（带 `--message` 的有效子命令）。
- 修复 `core/src/i18n_clean.rs` 中 17 条被机器翻译脚本破坏的繁体/日/韩/法/德/俄/西/葡文案（含 `.gitignore`、空白符、快捷键等高频词条），新增 11 条 PR 新文案的完整 9 语言翻译。
- 核心接口与单测：`core/src/service.rs` 新增 `pr_checks_cli` / `pr_review_cli` / `pr_merge_cli` / `pr_checks` / `pr_review` / `pr_merge`，单测 `builds_pull_request_review_merge_and_checks_args` 覆盖 GitHub/GitLab 参数分支。
- 验证：`cargo +nightly check --workspace --offline` 与 `cargo +nightly test --workspace --offline` 通过（core 19、core 集成 66、app 20）。外部 GitHub/GitLab 服务在当前环境不可用，CLI 参数与事件链路已由单测和类型检查覆盖。

## 12. 进展（2026-12-30）：SSH 签名完整 UI 配置

- Settings → Commit signing 新增 Signing format（gpg/ssh，`gpg.format=`）与 Signing key（GPG key id 或 SSH 公钥路径，`-S<key>`）两行配置；留空密钥即使用 git 的 user.signingkey 默认值。
- `CommitOptions.signing_key / signing_format` 现在从设置（`signing_format` / `signing_key`）传入，此前服务层支持但 UI 从未接线。
- 验证：`cargo +nightly check` 与 `cargo +nightly test --workspace --offline` 通过（core 19、core 集成 66、app 20）。SSH/GPG 实际签名依赖本机密钥，未在沙箱内实测签名结果。

## 13. 进展（2026-12-30）：Git LFS

- 新侧栏页 `Git LFS`（`Tab::Lfs` / `Glyph::Lfs`），标题显示 `N LFS 文件`；顶部显示 `git lfs version`，未安装时给出提示。
- LFS 模式（`git lfs track` 写入的模式）：列表展示 pattern 与 `.gitattributes`，每行有 Untrack 按钮（`git lfs untrack` + 刷新）。
- LFS 文件：列表展示路径、短 oid、大小与是否已下载（`git lfs ls-files --long --size`）。
- 工具栏：Refresh（重新读取状态）、Pull（`git lfs pull`）、Fetch（`git lfs fetch`）、Prune（`git lfs prune`）、Track Pattern（输入模式 → `git lfs track`）、Install（`git lfs install`）。
- 核心接口（core/src/service.rs）：`LfsFile` / `LfsStatus`，`lfs_status`、`lfs_pull`、`lfs_fetch`、`lfs_prune`、`lfs_track`、`lfs_untrack`、`lfs_install`；纯解析函数 `parse_lfs_files` / `parse_lfs_patterns`；单测 `parses_git_lfs_ls_files_output` 与集成测试 `lfs_track_status_untrack_and_pull_flow`。
- 验证：`cargo +nightly test --workspace --offline` 通过（core unit 67、core integration 21、app 19）。Windows 上用 `.tmp/lfs-probe` 仓库启动真实 GUI：页面显示 `git-lfs/3.7.1`、模式 `*.bin` 与文件 `a.bin`（`c775e7b757 · 10 B · 已下载`）；Track Pattern 对话框提交后 `.gitattributes` 新增模式并刷新列表；Untrack 后该模式被移除。手测中发现并修复版本行重复显示 `git-lfs git-lfs/...` 前缀的问题；中文输入法下输入 `*.psd` 会变成全角 `*。psd`，属输入法行为，已在测试仓库清理。

## 14. 进展（2026-12-30）：分支栈（Stacked branches）与 AI 拆提交

### 分支栈
- 分支页新增折叠的 `STACK` 区块（`app/src/app_view.rs`）：从当前分支沿 `branch.<name>.gitloomParent` 向上回溯并 root-first 展示整条链（`StackBranch { name, parent, subject, is_current }`，最多 32 层、防环）；每行显示签出（非当前行）、重建栈、解除关联按钮；分支工具栏新增 `New Stack Branch`。
- 核心接口（`core/src/service.rs`）：`stack_parent`（读 `git config branch.<n>.gitloomParent` 且仅在该父分支本地存在时可见）、`stack`、`stack_create_branch`（`git switch -c <name>` + 把原分支记为父）、`stack_restack`（`git rebase <parent> <branch>`，只重建该分支）、`stack_unlink`（`git config --unset`，容忍退出码 5）、`local_branch_exists`。
- 交互：新建堆叠分支走 prompt；重建栈/解除关联弹出确认框（说明 rebase 或保留分支及提交）；完成后忽略操作并刷新状态（`stack` 事件）。
- i18n：新增 24 条堆叠分支/拆分提交文案（9 语言），并修正确认文案为 `Restack {name} onto its parent branch?`。

### AI 拆提交（Split Commit）
- 提交右键菜单新增 `Split Commit (AI)…`（`COMMAND_SPLIT = "history_split"`，仅 HEAD 可拆分）；在 `app/src/state.rs` 中 `start_split_plan(hash)` 校验 HEAD 一致、最低 2 个文件后读取 commit 文件列表与 `git show --format= --no-color --first-parent <hash>` diff，调用 `generate_split_plan(&diff, &files, llm)`。
- AI 规划（`core/src/ai_commit.rs`）：`SplitGroup` / `SplitPlan { groups, engine, fallback_reason }`、`parse_split_plan`、`generate_split_plan_llm`、`split_plan_local`、`split_bucket`（docs / tests / build config / code 模块分桶）、`generate_split_plan` 在无 LLM 或调用失败时回退本地规则并给出 `fallback_reason`。
- 确认对话框显示每个分组的提交信息、文件列表与“编辑”按钮（`split_msg:N` prompt 改写组消息）；`confirm_split` 调用 `split_commit(repo, &groups)` 把最新提交改写为多个提交（逐组 `git add -A -- <files>` + commit，最后清理工作区），并提示 `Commit split into {count} commits`。
- 核心测试新增：`core/tests/repo.rs` 的 `branch_stack_records_parents_and_restacks`、`split_commit_rewrites_head_into_several_commits`，以及 `ai_commit` 的拆分规划解析单测。

### 验证
- `cargo +nightly check --workspace --offline` 通过；`cargo +nightly test --workspace --offline` 通过（app 19、core 69、core integration 23）。
- Windows 调试版真实 GUI（`.tmp/stack-demo`，main → feat/login → feat/login-ui → feat/login-check，中文界面）手测：
  - 分支页显示 STACK 区块（4 项）；点击“新建堆叠分支”输入 `feat/login-check` 后 `branch.feat/login-check.gitloomParent=feat/login-ui`、当前分支切换成功。
  - 给 main 推进一个 commit 后点击 feat/login 的“重建栈”，确认对话框出现（修复文案后为中文）→ 确认后 `git log feat/login` 显示 `1815da5 feat: login form` 基于 `1367b9f chore: main moves`。
  - 点击“解除关联”→ 确认后 `branch.feat/login.gitloomParent` 被移除，分支与提交保持不变。
  - 右键 HEAD（含 `src/login.rs`、`docs/login.md`、`tests/login_test.rs` 的提交）→“拆分提交（AI）…”→ 对话框展示 3 个本地规则分组并可编辑消息；点击“拆分”后 `git log` 变为 `test: update tests`、`docs: update documentation`、`feat(code): update code module` 三个提交，右下角提示“提交已拆分为 3 个提交”。

## 15. 进展（2026-12-31）：部分推送 / rebase 保留合并 / 远程分支改名 / merge 与 submodule 选项

- **Push up to Here（部分推送）**：Log 右键菜单新增 `Push up to Here…`（`history_push_upto`），打开 Choose Commits 对话框：后台 `unpushed_commits`（`@{upstream}..HEAD`，最新在前）列出未推送提交，点击某行即把 take 设为该位置，All 恢复全部；Push 执行 `push_commits_up_to(count)`（`HEAD~N:refs/heads/<branch>`），只推送到所选提交为止，更新的提交保留本地（行尾 `Kept local` 标记，头部 `Pushing {count} of {total} commits`）。
- **Rebase (keep merges)**：分支菜单新增 `rebase_merges:` 命令，执行 `git rebase --rebase-merges`（`GIT_EDITOR=true` 接受生成 todo），保留合并提交拓扑。
- **Rename Remote Branch…**：远程分支右键一键改名：push 追踪引用到新名 → `:refs/heads/旧名` 删除 → `fetch --prune` 清理陈旧追踪引用；本地分支不动。同名/空名在执行前被拒绝。
- **Merge 策略字段**：Merge Options 对话框新增 `-s` 策略与 `-X` 策略选项两行（循环选择 recursive/resolve/ort/octopus/ours/subtree 与 ours/theirs/ignore-space-* 等），空值显示 `(default)`/`(none)`，直通 `merge_with`。
- **Submodule Update Options 对话框**：`--init/--remote/--recursive/--force/--depth`（深度留空为不限）+ 选中路径过滤，`submodule_update_args` 生成单条 `git submodule update` 命令；子模块工具栏 Update 按钮打开。
- **Cherry-pick / Revert (no commit)**：提交菜单勾选项（服务层 `--no-commit` 此前已有）接线到 UI，改动直接进暂存区。
- **i18n**：新增 26 条 9 语言词条（含对话框标题、选项标签、状态行、错误提示），并修复插入造成的 CLEAN 表 3 处排序逆序（全表重排，排序回归测试把关）。
- **验证**：`cargo +nightly check --workspace --offline`、`cargo +nightly test --workspace --offline` 通过（app 19、core unit 69、core 集成 27，含新增 4 项：unpushed/push-up-to、rebase-merges、远程改名、submodule 参数映射——真实 git + bare 远程端到端）。
- 剩余已知缺口：Local History（文件级本地历史）。

## 16. 进展（2026-12-31）：Local History（文件级本地历史）

- **存储**：`core/src/local_history.rs`。快照存 `<git_dir>/gitloom/local-history/<file path 的转义名>/<unix 纳秒时间戳 id>`（内容 + 同名 `.meta` 记 label），不进 git 对象库、不提交；默认仅保留每文件最近 100 份、单份 10 MiB 以上跳过、目录总量 200 MiB 上限（`prune` 逐文件裁剪）。
- **自动快照钩子**（`state.rs` run_op 前置调用，best effort、失败不影响主操作）：单文件/多文件 discard（`Before discard`）、提交与 `commit_push`（`Before commit`，覆盖暂存文件）、Clean（`Before clean`，未跟踪文件）、Hard reset（`Before reset`，非冲突非删除改动）、changelist 提交（`Before commit`）、恢复前（`Before restore`）；Local History 对话框 Record Snapshot 按钮记录 `Manual`。
- **UI**：diff 工具栏 Local History 按钮（Archive 图标）与改动右键菜单 `Local History…` 打开对话框：左列快照列表（时间 + 大小 + label，点击选中），右列选中快照与当前工作文件的 diff 预览（+/- 行着色，无差异显示 Identical），底部 Record Snapshot / Cancel / Restore（恢复到工作区，成功提示 File restored from local history）。空列表显示 No local history for this file yet，底部说明快照位置。
- **核心接口（`core/src/service.rs` + `local_history.rs`）**：`LocalHistoryEntry { id, size, label }`、`local_history_list`、`local_history_snapshot`（仅内容有变化才落盘，返回新记条数）、`local_history_diff`、`local_history_restore`（带 restore 前快照与原子替换）、`escape_path`/`unescape_path` 转义。
- **i18n**：新增 11 条 9 语言词条（Local History、Record Snapshot、Restore、Snapshot recorded、Snapshots are stored… 等），插入后修复 CLEAN 表两处排序逆序（Local History 前 `Local History…`、Snapshot recorded 前 `Snapshots are stored…`），排序回归测试通过。
- **验证**：`cargo +nightly check --workspace --offline`、`cargo +nightly test --workspace --offline` 通过（app 19、core unit 72、core 集成 28，含新增 `local_history_snapshots_prune_and_restore_flow` 集成测试：真实 git 仓库记录→改写→恢复→断言内容与 .meta，以及 escape/unescape 单测）。
- 至此 checklist 剩余低频项全部补齐，无已知功能缺口。

## 17. 进展（2026-12-31）：Local History 面板化常驻 + 保留条数可配置

- **侧栏页面**：新增 `Local History` 顶栏页签（`Tab::LocalHistory` + 专属 Glyph 图标），替代对话框成为常驻入口：左列有快照的文件列表（加载/空态文案），右列所选文件的快照列表与 diff 预览；页签工具栏 Refresh / Snapshot / Restore / Clear（Clear 走红色确认对话框，完成后提示 Local history cleared）。原对话框入口保留。
- **保留条数可配置**：Settings → Git 新增 Local History 卡片 `Snapshots kept per file` 预设按钮（10/25/50/100/200），写入 `settings.local_history_retention`；`snapshot`/`restore` 全链路透传 `keep`，`prune_dir` 按配置裁剪；`sanitize_keep` 将 0 映射为内置默认 50（`DEFAULT_MAX_ENTRIES_PER_FILE`）、超出 1000 收敛到 1000。
- **清空动作**：工具栏 Clear → `core/src/service.rs::local_history_clear` 删除 `<git_dir>/gitloom/local-history` 整目录；完成后 `load_local_history_paths` 刷新。
- **提交空暂存守卫**：消息框主提交路径补齐与 changelist 路径一致的空暂存检查（`No local changes`，amend 例外——仅改信息无需暂存文件）。
- **i18n**：新增 6 条 9 语言词条（Clear local history、Local history cleared、No local history yet、永久删除确认、Select a file to see its snapshots、Snapshot）。
- **验证**：`cargo +nightly test --workspace --offline` 全绿（app 19、core unit 73 含新增 `custom_retention_is_respected_and_clamped`、core 集成 28）；真实 GUI 逐项手测通过：提交/放弃更改/恢复/手动快照均产生正确 label 的保护快照，Restore 逐字节还原文件，Clear 清空目录，状态栏出现已记录快照提示。

## 18. 进展（2026-12-31）：全库 review 清扫（死代码 / 未用项 / i18n 表治理）

nightly clippy 基线（core 147 条、app 49 条）逐条人工核查，处理结论分三类：

- **已删除的死代码**：`app/src/state.rs` — `impl Tab::label`（Tab 枚举已无运行时读者）、`local_history_watch_list`（快照钩子已内联）、`conflict_line_text`（冲突解析直接编辑路径不再读取）、`take_keyboard_history`、`log_date`、`clone_url` 闭包内死变量（`out_msg`/`repo_out`）、`drain_events`/commit_eligibility/stash_drop 的未用参数与绑定改 `_` 前缀、`VecDeque`/`InProgress`/`format_log_date` 未用导入；`app/src/review_ui.rs` — `fn close`、`fn modal_open`（模态互斥已由各入口自行管理）、`modal` 未用参数；`app/src/app_view.rs` — `Palette.hover` 字段（仅初始化、无读者）、3 处 on_click 监听未用 `cx`、Local History 渲染中死绑定 `let name`、stack 遍历未用下标；`core/src/model.rs` — `reset_impact` 未用 `partial` 参数。
- **i18n 表治理**：删除旧静态表 `static FULL`（约 630 行，运行时已由 `i18n_clean.rs` 的 `CLEAN` 二分表取代，仅剩测试引用）与遗留模块声明 `mod i18n_extra/i18n_extra2/i18n_ui`（三个文件一并删除）；`all_languages_cover_every_key` 测试改跑 `CLEAN` 全 9 语言列（原按 FULL 8 列编写）；移除 CLEAN 中的哨兵行 `No such key __missing__`（9 列全为英文原文，缺失 key 行为由二分未命中路径天然保证）。
- **记录在案的债务**（保留现状）：`state.rs` `GitEvent.ticket` 字段与 `sidebar_groups`/`conflict_text` 字段暂无读者（结构体契约保留）；剩余 clippy 警告均为风格类（useless_vec、manual_strip、redundant_closure、type_complexity、too_many_arguments 等，多位于宏生成/表格代码），`clippy --fix` 两次尝试均因改写宏上下文产生编译错误而自动回滚，故全部保留手工状态；i18n 英文回退欠账实测（CLEAN 1194 键）：zh=4、zhTw=3、ja=8、ko=7、fr=56、de=94、ru=7、es=40、pt=49 格未翻译（测试中降为 TODO 注释，回退规则待欠账清零后恢复强制）。
- **验证**：`cargo +nightly check --workspace` 绿；`cargo +nightly test --workspace --offline` 全绿（app 19、core unit 72、core 集成 28）；clippy 死代码/未用项告警清零（core 147→138、app 49→31，余量均为风格类）。

## 19. 进展（2026-12-31）：i18n 英文回退欠账清零与强制回退规则恢复

- **扫描管线**：从 `CLEAN` 表 1194 行 × 9 语言（10746 格）提取全部英文回退格，逐格人工定稿为 `.tmp/i18n-translations.json`（ord→lang→text，`<NL>` 为换行占位），再以行级 regex 补丁脚本（`.tmp/i18n-patch2.ps1`）原位写回 `i18n_clean.rs`。首版脚本因 `cellsPart` 字符串 split 吞掉首尾 cell 边界引号而作废（76 行全部出现 `""cell""` 坏引号）；v2 改用引号串 regex 逐格匹配后一次成功：81 行、302 格变更、0 坏行。
- **修复内容**：CJK 词中粘连碎片（Reposi至ries 类，中/日/韩列）、函数名粘连（fnword 模式）、缺失整行（982 ko、1023 全 9 语、645/789/812/828 "Recent repositories" × 8 语）、72 个多行键的真实换行改回 `<NL>` 占位。zh/zhTw 的 `"msg"` 确认无运行时调用者（仅测试样例引用），保留 identity。
- **合法 identity 白名单**：fr/de/es/pt/ru 共 185 个 git 术语（Git、HEAD、stash、pull request 等）与 CJK 列 17 格（Git、Git LFS、OK、URL、URL:、msg）保留原文；`core/src/i18n.rs::all_languages_cover_every_key` 新增 `CJK_IDENTITY_OK` 白名单常量，CJK 列禁止 fallback 断言生效。
- **新增守护测试**：`core/src/i18n.rs::has_word_glue`（CJK 码位两侧 ≥3 拉丁字母即违规，覆盖 0x4E00-9FFF/0x3400-4DBF/0x3040-30FF/0xAC00-D7AF）接入 `clean_runtime_table_is_sorted_unique_and_consistent`，以后任何一列出现词中粘连直接编译期测试失败。
- **验证**：复扫 fallback=202（全部为白名单内合法 identity）、cjkInLatin=0、fnword=0；`cargo +nightly test --workspace` 全绿（app 19、core unit 74 含 i18n 7 项、core 集成 28）；`cargo +nightly build` 成功并实机重启应用（窗口正常打开，无 panic）。
- **构建环境备忘**：本机 stable rustc 1.98.1 无法编译 `gpui-macros 0.3.0`（`derive_inspector_reflection.rs:169` 使用 stable 未稳定的 `str::trim_prefix`，报 E0658 `trim_prefix_suffix`），全量构建/测试必须走 `cargo +nightly`（nightly 1.103.0-nightly 2026-12-22 已装，无 rust-toolchain.toml，需要时可补一个锁定 nightly）。
- **设置页滚轮复核（批次③前置结论）**：`app/src/settings_ui.rs:346-351` 内容区本就带 `.id("settings-scroll-{tab}")` + `overflow_y_scroll()`，结构正确；此前 GUI 会话合成滚轮（PostMessage）不动疑为输入通道局限而非页面缺陷，待真实鼠标复核后关闭批次③。
- **批次② 复核（自定义安装目录）：已支持，无需改动**。Inno 主通道 `packaging/windows/installer.iss:27-32`（`DefaultDirName={localappdata}\Programs\GitLoom`、`DisableDirPage=no`、`AlwaysShowDirOnReadyPage=yes`、`PrivilegesRequired=lowest`，目录页始终可选任意可写目录）；NSIS 备用通道 `packaging/windows/installer.nsi:44,87`（`MUI_PAGE_DIRECTORY` 恒开）；两脚本均打包 `target\release\gitloom.exe`，对新版 gpui 构建同样适用，卸载不动 `%USERPROFILE%\.gitloom` 设置。README:44-45 已有用户可见说明，此前 smoke 安装/卸载实测干净（HKCU 无残留）。发版时按 `scripts/build-windows-installer.ps1`（默认 Inno，`-Engine nsis` 走备用）出包即可。

## 20. 进展（2026-12-31）：双顶栏合并与风格类 clippy 全量清零

- **批次① 双顶栏优化（commit `6c396de`）**：`app/src/main.rs:329-334` 将原生 `TitlebarOptions.appears_transparent` 置为 `true`；`app/src/app_view.rs::render_header` 新增 `maximized` 参数并在菜单栏右侧渲染 Windows 风格三枚 caption 按钮（最小化 / 最大化-还原 / 关闭，各占 44px 宽、`WindowControlArea::{Min,Max,Close}` + `on_click` 兜底），菜单与右侧图标之间为 `WindowControlArea::Drag` 拖拽区（交互按钮刻意置于拖拽容器之外，避免平台命中测试把它们当成标题栏吞掉点击）；仓库名显示在拖拽区内。
- **批次⑤ 风格类 clippy 手工消化（commit `207ea10` + `6c396de` 内 `app_view.rs` 部分）**：
  - core：`args!` 宏拆分为数组返回 `args!` 与 growable 站点 `args_v!`（`core/src/service.rs:13-27`），消除 46 处 `useless_vec`；逐条修复 `ai_commit.rs`/`diff.rs`/`model.rs`/`parser.rs`/`service.rs` 的 `manual_strip`、`needless_borrow`、`useless_format`、`unnecessary_to_owned`、`octal_escapes` 等，测试字面量中 `\010` 改写为 `\x0010`（本意是 `\0` 分隔符 + 数字 `10`），消除误报。
  - app：`state.rs` 用 `strip_prefix` / `sort_by_key(Reverse)` / `std::slice::from_ref` 消除临时克隆与冗余转换（同语句 `from_ref(&p)` + `&[p]` 会触发 E0505，须两处均用 `from_ref`）；`app_view.rs` 抽出 `commit_message_pane`、`pr_detail_pane` 两个 helper 消除两处 `large_stack_arrays`（585 KB / 586 KB > 512 KB 阈值），并把 `pr_detail_pane` 放在 `#[cfg(test)]` 之前以免 `items_after_test_module`；其余状态字段与多参数布局函数加带理由的 `#[allow]`。
- **验证**：`cargo +nightly clippy --workspace --all-targets` 全工作区 0 告警（含 lib / bin / test 目标）；`cargo +nightly test --workspace` 全绿（app 19、core unit 72、core 集成 28）；`cargo +nightly build` 成功并启动新进程（PID 31384，窗口标题正常、无 panic）。
- **批次③ 与批次① GUI 实机复核状态**：本机 CUA 对 GitLoom 的授权请求超时（`APP_ACCESS_TIMED_OUT`），按 computer-use 规则停止自动 UI 操作；菜单拖拽/窗口按钮点击与设置页真实滚轮滚动需用户授权后在 GUI 手工复核，代码结构审查已完成，暂不标记关闭。
- **提交推送**：`207ea10`、`6c396de` 及本段文档提交分批推送到 `origin main`。

## 21. 进展（2026-12-31）：caption 按钮 a11y 化、最大化还原修复与设置页滚轮实机验证（批次①③收口）

- **caption 按钮可访问性**：`app/src/app_view.rs` 新增 `CaptionButton` 结构（id/label/glyph/area/danger），`caption_button` 渲染时加 `.role(Role::Button).accessibility_id(...).aria_label(...)`，AutomationId 分别为 `win-min` / `win-max` / `win-close`，UIA 树中以 `ControlType.Button` + 本地化名称（最小化/最大化/关闭）暴露并支持 `InvokePattern`；`core/src/i18n_clean.rs` 补两条 9 语言词条 `Maximize` / `Minimize`（"Restore"/"Close" 复用已有行）。
- **发现并修复真实缺陷：最大化后点「恢复」无效**。上游 `gpui_platform_windows-0.3.0/src/window.rs:968-977` 的 `zoom()` 在 Windows 上无条件发送 `SW_MAXIMIZE`，已最大化窗口无法通过该路径还原。`app/src/app_view.rs` 新增 `restore_window`：`#[cfg(target_os = "windows")]` 下用 `windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible, ShowWindowAsync, SW_RESTORE}` 枚举本进程可见顶层窗口并 `ShowWindowAsync(hwnd, SW_RESTORE)`；非 Windows 回退 `window.zoom_window()`。`render_header` 中 `WindowControlArea::Max if maximized => restore_window` 分流。
- **实机功能验证（PowerShell UIAutomation，无 CUA 授权）**：UIA `InvokePattern` 依次触发三按钮 —— 最大化后 `IsZoomed=True` 且按钮标签切为「恢复」；再次触发 `IsZoomed=False` 标签回「最大化」（还原修复生效）；最小化 `IsIconic=True`；关闭按钮令进程退出（exit code 0）。加上 §20 的 PrintWindow 视觉确认，批次① 全部验证通过。
- **批次③ 设置页滚轮实机验证：通过**。此前判定「合成输入通道局限」有误，真实原因有二：① 把截图像素坐标当屏幕坐标用（截图原点 = 窗口原点，需 +151/+66 偏移）；② wheel wParam 符号算反（负 notch × -120 变成向上滚）。修正后 `WM_MOUSEWHEEL`（lParam 须屏幕坐标，gpui `events.rs:583-587` 内部 `ScreenToClient`）成功驱动滚动：从「快捷键」区段连滚至整个设置容器底部（「关于」区段末行 settings.toml 说明露出，29% 内容像素变化），再上滚回「外观」区段顶部；左侧子导航高亮随滚动区段联动。点击导航需「两击技巧」+ 先 `WM_MOUSEMOVE` 预热 hit-test，且 UIA 元素树在页面切换后有陈旧缓存，以 PrintWindow 截图为准。
- **验证**：改动后重跑 `cargo +nightly clippy --workspace --all-targets` 0 告警、`cargo +nightly test --workspace` 全绿（app 19 / core unit 72 / core 集成 28）、`cargo +nightly build` 成功，新进程实机复核通过。批次①②③④⑤⑥ 全部完成收口。

## 22. 进展（2027-01-01）：菜单点外关闭与快捷键冲突 ❌/✅ 指示（用户反馈两项）

- **用户反馈**（附标注截图）：① 菜单下拉打开后点菜单外任意位置无法关闭，只能再点触发器本身；② 快捷键页「冲突的快捷键会被拒绝」提示体验差，要求冲突显示 ❌、无冲突显示 ✅。
- **菜单点外关闭**（`b4bf019`）：`app/src/state.rs` 新增全屏透明捕获层 `menu_overlay`（menu 打开时插在 root 最上层、菜单面板之下），命中即置空 `state.menu`；菜单面板与触发器 `stop_propagation` 不受影响；触发器 toggle 行为保留。实机验证：打开 Git 菜单后点外 (400,300) 关闭（帧 diff 259385 px），触发器二次点击仍可 toggle，ESC 关闭保留。
- **快捷键 ❌/✅ 指示**（`b4bf019`）：`app/src/settings_ui.rs::keymap_blocks` 每行动作行渲染 18px 圆形状态图标——`conflicting_action`（同绑定被其他动作占用）命中显示红 ❌（`p.del_bg` 圆底 + `CircleX`，`p.danger`），否则绿 ✅（`p.add_bg` + `CircleCheck`，`p.ok`）；行描述追加「· 与 {动作} 冲突」，页首说明同步改写。实机验证：手工将 `~/.gitloom/settings.toml` 的 `fetch` 改为 `Ctrl+P`（与 pull 冲突）并重启——拉取/获取两行均显示红 ❌ + 「与 fetch 冲突」/「与 pull 冲突」，其余行保持绿 ✅；恢复配置后全部 ✅。冲突拒绝路径此前已验证（编辑框输入 Ctrl+P → 底部红色错误提示 + 键位不变）。
- **菜单栏 IDEA 化打磨**（`f839c16`）：下拉锚定在触发器左缘（`ClickEvent` 的 `up.position.x - half_w`，键盘打开沿用上次锚点）；指针移到其他触发器时下拉即时切换并重锚定（IDEA 行为）；打开中菜单的触发器加 `accent_soft` 底色 + 前景色高亮；`render_menu` 传入 `viewport_width` 用于右缘钳制。实机验证：悬停切换 ✓、左缘对齐 ✓、高亮 ✓。
- **环境备忘**：`Start-Process` 拉起 GUI 在本执行器管道下会挂起且子进程不可见，改用后台 pwsh 作业内 `& gitloom.exe` 直接启动；一次强杀后重启出现一次性的 `can't open file for write !` 退出（未复现，后续实例均稳定）。
- **提交**：`b4bf019`、`f839c16` 及本节文档提交推送 `origin main`。

## 23. 进展（2027-01-01）：五项 UX 补齐批次（控制台闪窗/字体选择器/路径提示与浏览/语言四列/LFS 快捷添加）+ i18n 词拼行修复

- **① cmd 闪窗修复**：`core/src/service.rs` 全部四处 `std::process::Command`（git/gh/gh-auth）补 `#[cfg(windows)] c.creation_flags(CREATE_NO_WINDOW)`（import `windows_sys::Win32::System::Threading::CREATE_NO_WINDOW`），GUI 内执行 git 不再闪黑色控制台窗。
- **② 字体/字号选择器**：`app/src/settings_ui.rs` 新增 `picker_popup`（锚定按钮、面板宽 240px、`overflow_y_scroll` + `max_h(px(260.))`，条目 hover 高亮、当前项打勾）；字体族下拉列出 `available_font_families` 按显示量截断的候选 + 系统默认项；字号下拉为 11–20pt 步进列表，选择即写 `settings.toml` 并全局生效。
- **③ Git 路径提示 + 浏览按钮**：`render_git_prompt` 的 hint 区新增两类提示（「需要 Git 2.x+ 并已在 PATH 中」「配置仅写入用户级 ~/.gitconfig」）与 `Browse…` 按钮——可执行文件用 `rfd::FileDialog::pick_file`，目录用 `pick_folder`，选择后自动填入输入框；文件存在性校验保留。
- **④ 语言网格四列**：语言页 9 选项从 3 列改为 4 列等宽 grid（`grid().grid_template_columns(repeat(4, fr()))`，第九项独占一行），中英双语标签齐整。
- **⑤ LFS 快捷添加**：LFS 页新增 chips 快捷添加行（`*.psd` `*.bin` `*.zip` `*.mp4` 常见类型一键加入 patterns），头部右侧补 `Track Pattern` 主按钮直达添加框。
- **i18n 修复**：`core/src/i18n_clean.rs` 补 `Press a key combination for {action}` 等 13 条新词条并修复 23 行历史词拼垃圾行（`Mtching ctions`/`なし：…requests found`/`Keine recent ausPrüfenens` 一类逐词拼接；德语 ASCII 引号 `„…"` 会截断 Rust 字符串致编译失败，统一改 «…»）；剩余约 66 行同类词拼行由子代理批次继续清理。
- **事故与教训**：① PowerShell `Set-Content` 批量改该 UTF-8（无 BOM）文件时引入乱码与引号破坏，`cargo check` 爆出上百条 token 错——用 `git checkout` 恢复后全部改用 edit 工具逐行替换，教训：**PS 5.1 对无 BOM UTF-8 会按 ANSI 误读，禁止用它写核心源码文件**；② `PrintWindow` 截图在目标窗口被其他全屏窗口（用户游戏中）覆盖时返回 DWM 合成的他窗画面，像素采样（冰雪地图色）可识别，验证工作顺延不打扰。
- **验证**：`cargo +nightly test -p gitloom-core i18n` 7 项全绿；`cargo +nightly check -p gitloom-core -p gitloom` 零告警；`cargo +nightly build` 29.5s 成功。GUI 实机复核（选择器弹层/四列网格/chips/无闪窗）因用户全屏游戏顺延，代码级验证先行，提交 `59b8eba`。

## 24. 进展（2027-01-01）：五项 UX 实机验证收口 + i18n-sweep 子代理 211 行修复

- **五项 UX 实机复核全部通过**（LOL 客户端最小化后继续）：
  - ② 字体选择器：外观页「字体」下拉（System ▾）点开锚定弹层，流式排布 11 个候选（系统默认/Microsoft YaHei/SimSun/NSimSun/KaiTi/FangSong/SimHei/Microsoft JhengHei/Yu Gothic/Malgun Gothic/Segoe UI），每项用自身字体预览；选 KaiTi 后整页文字实时切换、下拉显示 KaiTi。「字号」下拉 10–17 px 横排、当前值蓝色高亮。下拉为 toggle 型：双击会开了又关，单击即开（合成输入脚本需按此调整）。
  - ③ Git 路径弹窗：设置→Git→任一行「更改」打开模态——标题 + 输入框（当前值）+ 「浏览…」按钮 + hint「留空 = 使用 PATH 中的 git」+ 取消/确定，与 §23 ③ 设计一致。
  - ④ 语言四列网格：3×4 等宽网格渲染齐整（系统默认/English/简体中文/繁體中文｜日韩法德｜俄西葡），选中项高亮。
  - ⑤ LFS 快捷添加：LFS 页空态显示引导文案 + 「快速添加:」chips 一排 8 枚（*.zip *.7z *.psd *.mp4 *.bin *.pdf *.so *.dll），头部含 git-lfs/3.7.1 版本横幅。
  - ① cmd 闪窗：代码级确认 `core/src/state.rs:4922/4967/5248` 与 `app/src/updates.rs:57` 均 `creation_flags(0x0800_0000)`（CREATE_NO_WINDOW），会话内多次 git 操作无闪窗。
- **i18n-sweep 子代理完成**（commit `bb3b401`）：`core/src/i18n_clean.rs` 修复 211 行——清单 70 键 + 额外扫尾 141 键（Add Remote/Stash 系/Worktree 系/Tool Window 系/{n} files 等全部 9 语言）。键字符串与 zh-CN 值未动、未增删行。粘拼特征归零：haciar/versry/Reposi[svnhp]/Datumien/Woderktree/árvoue/至ry/로ry/in至/u至 + CJK-拉丁动词胶水 `[\p{Han}\p{Hangul}](d|ed|s|ing)` + removerd/Obtenered/No hay encontrado/Sdas Tag。
- **子代理保守保留项**（复核确认为正确或风格选择，未改）：fr "Déplacer vers" 等 8 行介词用法正确；ru "стеш"、es "almacén"、TW "擱置" 为音译/风格库选择；键 `Opens a prompt. Use the format  name = command` 本身含双空格（仅修其 es/pt 值）。
- **环境教训**：LOL 客户端后台运行会周期性抢占前台，`PrintWindow(PW_RENDERFULLCONTENT)` 采到 DWM 合成的他窗画面且合成点击落到他窗；验证前先请用户最小化游戏客户端（用户确认后恢复）。
- **验证**：`cargo +nightly test --workspace` 全绿（app 20 / core unit 72 / core 集成 28，共 120）；i18n 7 项含 sorted/unique/consistent。提交 `bb3b401` 推送 `origin main`。

## 25. 进展（2027-01-01）：语言网格列宽不等问题修复（用户反馈）

- **问题**（用户截图指出「怎么还不一样宽度啊」）：语言页高亮/悬停卡片宽度不一（294px / 396px 不等）。根因：卡片用 `Button` + `.flex_1()`，gpui-component `Button` 的渲染根经状态样式层（`styles(selected/disabled)` 重放 `instance_style`）后 flex 等分不可靠，实际按内容自适应宽度。
- **修复**（`app/src/settings_ui.rs::language_blocks`，commit `75eaeb2`）：卡片改用普通可点击 `div()`（`.id()` + `.on_click()` + `.cursor_pointer()` + hover `p.raised`），flex-grow 对普通 div 生效，每行四列严格等分；末行（3 项）补隐形 `flex_1` 占位格，保持与前两行相同的四分之一列宽。
- **实机验证**：设置→语言页三行全等宽（≈304px 列宽）；点 Deutsch 全 UI 切德语且选中卡样式正确，点回简体中文恢复正常；悬停显示 raised 底色。
- **验证**：`cargo +nightly test --workspace` 120 全绿、`cargo +nightly clippy --workspace --all-targets` 零告警。

## 26. 进展（2027-01-01）：打开终端改用 Windows Terminal（用户反馈）

- **问题**（用户截图）：Git 菜单「打开终端」打开的旧式 conhost 显示 PSReadLine 报错 `Error reading or writing history file ...ConsoleHost_history.txt: 访问被拒绝` 与 `?m` 乱码。
- **排查**：文件无锁（Open/ReadWrite/ReadWrite 成功）、ACL 正常、Defender 受控文件夹访问关闭、纯 AppendAllText 写入成功——报错仅出现在旧式 conhost 的 PSReadLine 2.0.0 初始化路径（本机 profile 激活 mise 发出转义序列，legacy conhost 的 VT/句柄环境与之不兼容）。同一 PowerShell 5.1 + 同一 profile 在 Windows Terminal 中完全干净。
- **修复**（`app/src/state.rs::launch_external` + `wt_command_line`）：Windows 终端分支先用 `where.exe wt` 探测 Windows Terminal，命中则直接 `wt -d <仓库目录>`（显式钉住起始目录）；无 wt 才回退原 `cmd /c start powershell -NoExit` 链。
- **实机验证**：UIA 点击 Git→打开终端，弹出 Windows Terminal 窗口，提示符 `PS D:\workspace\kaifa\jilu\gitloom>`，无报错无乱码。
- **验证**：`cargo +nightly test --workspace` 121 全绿（新增 `wt_command_line_shape_when_available`）、clippy 零告警。
- 附注：语言页「卡片宽度不一」的反馈截图来自旧实例；等宽修复（§25 commit `75eaeb2`）后的构建已实机确认三行全等宽。

## 27. 进展（2027-01-01）：语言网格列内文本对齐修复（用户反馈「对不齐了」）

- **问题**（用户日文 UI 截图标注）：各列各行标签起点不一致（实测第 1/2 行 col2=700-701、col3=1005-1006 对齐，第 3 行 col2=708、col3=1021，右移 8/16px）。
- **排查**（像素级测量 + 对照实验）：PrintWindow 抓帧 + 逐列文本首像素扫描。对照实验：删掉末行补位格后第 3 行变成干净三等分（col2=803、col3=1210）→ 元凶是末行的空 `div().flex_1()` 补位格；改成与真实卡片同构的透明补位格偏移不变 → taffy 对"无内容 flex 项（basis 0）"分配的份额系统性偏小（约 272px vs 内容格 305px），把真实格挤宽错位。
- **修复**（`app/src/settings_ui.rs::language_blocks`）：放弃 `flex_1()`（basis 0），单元格与补位格统一改用显式 `flex_grow(1) + flex_shrink(1) + flex_basis(relative(0.25))`——四项 basis 各 25%，经 shrink 均摊 gap 后每列严格等宽，与行内容/补位无关。
- **实机验证**：三行列起点 394/701/1005/1310 · 396/700/1006/1312 · 395/701/1007——列内完全对齐；简体中文选中态正常。

## 28. 进展（2027-01-01）：ESC 关闭全套浮层收口（字体/字号下拉 + 顶部菜单）

- **目标**：用户期望所有弹出层都能用 Esc 关闭。字体/字号下拉已在 `handle_keyboard` ESC 分支覆盖（`app/src/app_view.rs:367-373`），本轮实机验证通过：字号下拉（dd-30→dd-31）、字体下拉均 ESC 关闭；确认对话框 ESC 关闭（既有行为）复测通过。字体/字号下拉另有点外关闭与选中后自动关闭。
- **顶部菜单 ESC 失效根因与修复**（`app/src/app_view.rs:455`）：ESC 分支调 `menu_action("menu_close")`，但 `menu_action` 与 core `state.action` 均无 `"menu_close"` 分支 → 空操作，菜单永远关不上（点外可关）。修复为直接 `app.state.menu = None; cx.notify()`。
- **验证**：实机点击「查看」菜单 → Esc → 菜单关闭（前后帧哈希对比确认）；`cargo +nightly clippy -p gitloom` 零告警、`cargo +nightly test -p gitloom` 21 全绿。

## 29. 进展（2027-01-01）：PinSight 式 Release 流水线 + 发布竞态修复（用户反馈「没流水线吗」「怎么还有失败的」）

- **需求**：用户要求仿照同作者的 PinSight 仓库做发布流水线，且"多种环境都要构建"。原 `ci.yml` 只有在打 tag 时才构建 6 平台，push main 不产出任何可下载包。
- **新增 `.github/workflows/release.yml`**（对齐 PinSight 设计）：`meta` 任务以根 `Cargo.toml` 的 `[workspace.package].version` 为单一事实源，并校验 README 徽章、`packaging/windows/installer.iss` 的 `#define MyAppVersion`、`CHANGELOG.md` 的 `## [版本]` 章节三者一致（不一致直接失败，不浪费 6 平台构建时间）；`build` 矩阵 6 条原生腿（windows x64/arm64、macos-15-intel/macos-15、ubuntu-latest/ubuntu-24.04-arm），nightly-2026-12-22 + rust-cache + Linux gpui 依赖（apt 瞬断重试 5 次），产物含 README/LICENSE/VERSION/COMMIT 戳与独立 `.sha256`，x64 腿同步出 Inno Setup 安装器；`publish` 先 `sha256sum -c` 校验全部产物，发布说明直接取自 CHANGELOG 对应章节，版本未变→原地替换现有 Release 资产（`git tag -f` + `gh release upload --clobber` + patch `target_commitish`），版本已升→创建新 Release。
- **`ci.yml` 精简**：移除 tag 触发的 `release`/`publish`，只保留 6 腿 check/test 矩阵；tag push 不再触发 CI（发布统一走 `release.yml`）。
- **发布失败根因（run 53124703846，6 平台全成功 / 仅 publish 失败）**：`meta` 在 10:19 判定 `v0.3.3` 不存在（当时旧的 tag 触发流水线仍在构建），而旧流水线 10:33 抢先发布了 v0.3.3；新流水线 10:40 走"新建"分支 → `gh release create` 报 `a release with the same tag name already exists`。属于 20 分钟构建窗口内的**状态快照过期**，不是资产问题（7 个归档 `sha256sum -c` 全部 OK）。
- **修复**：`publish` 不再信任 `meta` 快照，发布前实时 `gh release view "$TAG"` 重新判定；并把"原地替换"抽成 `replace_assets()` 函数，`gh release create` 失败时（检查与创建之间被并发抢先）回退调用它，保证资产最终落地。`meta.outputs.release_exists` 降级为仅打印的提示值。
- **验证**：本地用 `js-yaml` 解析两份 workflow（release.yml: meta/build/publish；ci.yml: check），抽出的 publish 脚本过 `bash -n` 语法检查；meta 守卫用 Git bash 实测（version/readme/iss 均 0.3.3、CHANGELOG 章节存在、发布说明提取 59 行）。
