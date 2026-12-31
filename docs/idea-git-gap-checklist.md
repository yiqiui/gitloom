# IDEA Git 功能对照表（按实际代码审计）

> 2026-12-21：本表由代码级审计重写，取代之前过时的版本。
> 图例：**F** 完整；**P** 部分；**M** 缺失。

## 1. Commit
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| Amend / Sign off / Author / Staging Area | F | `commit.rs`、`service.rs` |
| GPG/SSH 签名 | F | `-S` + 设置勾选框 + signing key 输入（`settings_ui.rs`） |
| Changelist（新建/重命名/删除/移动/持久化） | F | `settings.changelists/file_changelists` |
| Commit template | F | `git config commit.template` 预填 |
| Commit checks / Reanalyze | F | 本地检查 + 用户自定义检查（`settings.commit_checks`） |
| Optimize commits | F | Log 右键 fixup 序列 + todo 对话框预览 |
| Commit and Push | F | `Op::CommitAndPush` |
| 提交消息历史 | F | `settings.commit_messages` 持久化 + 选择器 |
| Commit checked files only | F | `checked_entries()` + `--only` |

## 2. Log / History
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| 提交图 / 筛选（消息/用户/分支/hash） | F | `graph.rs`、`log_query()` |
| 路径/日期筛选（after:/before:/path:/file:） | F | `log_query()` 解析 tokens |
| 搜索 / Go to Hash | F | `Dialog::GoToHash` |
| 多选比较版本 | F | Ctrl/Shift 点击 + “Compare Versions” |
| Cherry-pick/revert/reset/reword/drop | F | Log 右键 + rebase 实现 |
| Cherry-pick / Revert (no commit) | F | 提交菜单勾选项，`--no-commit` 直接进暂存区 |
| Push up to Here（部分推送） | F | Log 右键 → Choose Commits 对话框：列出未推送提交（最新在前），点击某条即推送至该条为止，更新的提交保留本地 |
| 交互式 rebase | F | 9 动作 + 重排/插入/autosquash |
| Open Commit on host | F | `WebRemote::commit_url` + Log 右键 |
| Show History / Annotate | F | 文件级 |

## 3. Branches
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| 新建/签出/删除/重命名 | F | `actions.rs` |
| Compare with Current / 收藏 / 最近检出 | F | `branches.rs`、reflog |
| 远程分组 / ahead-behind / gone | F | `parser.rs` |
| Set Upstream | F | `branch --set-upstream-to` |
| Checkout with Rebase | F | `switch --rebase` |
| 远程分支重命名 | F | 分支菜单一键命令：push 新名 → 删除旧名 → `fetch --prune`；本地分支不动 |

## 4. Merge / Rebase
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| Merge Options（no-ff/ff-only/squash/no-commit） | F | 分支菜单 Merge Options… 对话框；ff-only 与 no-ff 互斥 |
| Rebase onto / 交互式 todo / abort-continue-skip | F | 完整 |
| Rebase --rebase-merges | F | 分支菜单 Rebase (keep merges)：保留合并提交拓扑重放 |
| Autosquash | F | `--autosquash` + todo 动作 |
| Merge strategy（-s/-X） | F | Merge Options 对话框中的策略/策略选项字段 |
| Update Project（merge/rebase） | F | 设置策略 |

## 5. Conflicts
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| Accept Yours/Theirs/Both | F | `conflict.rs` |
| 三路编辑器 / 块级 / 逐行编辑 | F | `merge.rs` Line Edit 模式 |
| 自动解决 | F | `merge_segments` 自动计算非冲突块 |
| 外部 merge tool | F | `git mergetool` + 按钮 |
| Continue/Skip/Abort | F | 横幅按钮 |

## 6. Stash / Shelve
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| push/pop/apply/drop/clear/show/new-branch | F | 完整 |
| keep-index / staged-only / 选中文件 | F | `Dialog::Stash` |
| 补丁式 shelveset | F | `stash create/store` + Shelve/Unshelve |

## 7. Tags
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| 轻量/注解/删除/推送/抓取/列表/签出 | F | 完整 |
| Prune tags | F | `fetch --prune --prune-tags` |

## 8. Remotes
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| 增删/重命名/改 URL（fetch+push） | F | 完整 |
| Fetch/Pull/Push/force-with-lease/Push All/Push tags | F | 完整 |
| Push Options（-u/--force-with-lease/--dry-run/--tags） | F | Git 菜单 Push Options… 对话框，可选远端 |
| Pull Options（--rebase/--autostash/--ff-only） | F | Git 菜单 Pull Options… 对话框；rebase 与 ff-only 互斥 |
| 自定义 refspec | F | `remote.<name>.fetch/push` + Refspecs 对话框 |

## 9. Worktrees
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| 新建/删除/列表/prune/lock/unlock/move/repair | F | 完整 |
| 作为仓库打开 | F | `open_repo` |

## 10. Patches
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| 创建补丁（选中/单提交） | F | 完整 |
| 应用补丁 + 预览 + 3way 选项 | F | `Dialog::ApplyPatch` |

## 11. Submodules
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| list/add/update/init/deinit/remove/sync/update-to-latest | F | 完整 |
| Submodule Update Options 对话框 | F | `--init/--remote/--recursive/--force/--depth` 选项 + 路径过滤，映射为一条 `git submodule update` 命令 |

## 12. Pull Requests
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| 创建/列表/详情/checkout | F | `gh`/`glab` 自动选择 |
| Open in Browser | F | 从 `gh pr view --json url` 解析真实 URL |
| PR review 评论 | F | 查看/发表评论 |
| GitLab MR | F | `glab mr` 分支 |
| PR diff review（行内评论） | F | `gh api` review inline comment + PR 详情对话框 |
| CI Checks / 状态 | F | `gh pr checks` / `glab api .../pipelines`；失败/待定状态保留表格输出 |
| PR 评审提交（Approve / Request Changes / Comment） | F | `gh pr review`；GitLab 用 `glab mr approve` + `glab mr note`，请求更改在 GitLab 给出明确提示 |
| 合并 PR（Merge / Squash / Rebase） | F | 详情工具栏可循环选择合并方式，`gh pr merge --merge/--squash/--rebase` 或 `glab mr merge --yes` |

## 13. Settings
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| 主题/语言/git 路径/身份/更新策略/忽略列表 | F | 完整 |
| 凭据提示 / signing key / commit checks / keymap | F | 完整 |
| 代理 / SSH 密钥管理图形界面 | F | Settings 中 proxy/SSH key 字段，注入 git -c |

## 14. Shortcuts / Actions
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| 固定快捷键 / VCS 操作浮层 | F | 完整 |
| Find Action (Ctrl+Shift+A) | F | 可搜索命令注册表 |
| 可配置 keymap | F | Settings 中可视化录制（A–Z/F1–F12 等全键位）、冲突检测、`action=key` 持久化 |

## 15. Multi-repo / Annotate / Other
| 功能 | 状态 | 说明 |
| --- | --- | --- |
| 多仓库会话 / Push-Fetch-Update All | F | 完整 |
| Blame 视图 / 修订选择 / 在修订中打开 | F | 完整 |
| Init/Clone/Rollback/Undo/Ignore/Diff/External Diff/Console | F | 完整 |
| Reflog 查看 / 跳转 / 重置 | F | Log 工具栏与 Git 菜单 Show Reflog…；点条目打开提交（含不可达提交），Reset… 确认后 mixed reset |
| 撤消上次提交（Undo Last Commit） | F | Git 菜单；确认后 soft reset，改动保留在暂存区；根提交用 `update-ref -d HEAD` |
| Reset Keep 模式 | F | 提交菜单 Reset (Keep)…：`git reset --keep`，保留不冲突的未提交修改，冲突时拒绝 |
| GitHub/GitLab 认证、SSH/GPG 密钥 UI | F | 依赖 `gh` 登录；SSH key 与 GPG signing key 有 UI 配置 |
| Git LFS 状态 / 跟踪 / 拉取 / 获取 / 清理 / 安装 | F | 侧栏 Git LFS 页：版本与 LFS 模式列表（Untrack 按钮）、LFS 文件列表（oid / 大小 / 是否已下载）；工具栏 Refresh / Pull / Fetch / Prune / Track Pattern / Install |
| Stacked branches（分支栈） | F | 分支页 STACK 区块：新建堆叠分支（记录 `branch.<name>.gitloomParent`）、签出、重建栈（`git rebase <parent> <branch>`）、解除关联；显示当前分支及其父链 |
| AI 拆分提交（Split Commit） | F | 提交右键菜单 Split Commit (AI)…：按文件分组生成提交序列，可逐组编辑消息，确认后把最新提交改写为多个提交；未配置 LLM 时按本地规则分组 |
| Local History（文件级本地历史） | F | diff 工具栏与改动右键菜单 Local History…；快照存 `.git/gitloom/local-history/`（不提交）；discard/commit/clean/hard reset/changelist 提交前自动快照；对话框可查看/对比/恢复/手动记录 |

## 仍缺项
- 可视化按键录制 UI 已实现（KeyRecorder 对话框），支持全部常用键位。
- 在 Blame 中直接编辑文件已实现（读取版本内容并在系统编辑器打开临时副本），不直接写回 git 对象。
- 同类产品特有：GitKraken 风格时间线可视化已实现（Log 日期分组标记）；行内 blame 注解已实现（diff 工具栏 Annotate 按钮）；自定义 hooks/actions 脚本已实现（Settings 配置 + Find Action 运行）。
- 剩余低频项已全部补齐：Local History（IDEA 级文件级本地历史）、`rebase --rebase-merges`、远程分支一键改名、submodule 高级策略、Cherry-pick/Revert no-commit UI、部分推送（Push up to Here）。

## 16. 四角色审查（2026-12-22）
对全部界面、对话框、按钮、功能按资深 UI / 产品 / 架构 / 开发四角色逐项审查并修复，
真实 GUI 截图见 `docs/screenshots/verify-round2/`。本轮修复：
- 8 种非中文语言 i18n 列错位（繁体显示日文等）——已修复并加回归测试；补全缺失翻译。
- Tags/Remotes/Stashes 窗口按钮画到窗口外——重写为标准居中布局并验证。
- 设置窗口无限变大、OK 按钮截断——已修复并验证；快捷键页默认绑定与中文标签正确显示。
- 提交前钩子未执行、Ctrl+P 无效、`git switch --rebase` 无效命令、错误 128 误判为 DIVERGED、
  UI 线程 panic、Hard reset 无确认——全部修复。
- 控制台/差异/注解/日志缓存无界、刷新后 gen=0 陈旧数据回灌、UI 线程阻塞、字体路径错误——全部修复。
- `cargo test` 36 项通过；六个目标平台 `cargo check` 通过。
