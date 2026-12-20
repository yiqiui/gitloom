# IDEA Git 插件功能对照表（逐项落地进展）

> 生成：2026-12-20。依据：`core/src/service.rs`、`app/src/actions.rs`、`app/src/ui/**`、`core/tests/repo.rs` 的代码审查 + 本机 Windows x64 实测。
> 图例：**F** 完整；**P** 部分；**M** 缺失。状态栏随实现更新。

## 1. Commit
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| 提交窗口 / 消息编辑 / 72 列标尺 | F | `ui/commit.rs:39,113,545,595` |
| Sign-off / Sign commit / Amend / Author | F | `ui/commit.rs:609`、`service.rs:386` |
| Staged / Unstaged 分组（Staging Area） | F | `ui/commit.rs:16,69` |
| 最近提交消息 | F | `ui/commit.rs:559` |
| Changelist（筛选/新建/重命名/删除/移动） | P | `actions.rs:271-361`，仅会话内，未持久化 |
| Commit and Push | F | `commit.rs:661`、`actions.rs:147` |
| Rollback / Undo Commit | F | `actions.rs:155-197` |
| Commit 模板（`commit.template`） | F | `service::commit_template` + 打开仓库时预填（`app::request_commit_template`） |
| Commit checks / Reanalyze 面板 | F | Commit 窗口“Reanalyze”按钮 + 本地检查面板（`CommitCheck`） |
| Optimize commits | F | Log 右键“Optimize commits”（从所选提交到 HEAD 全部 Fixup） |

## 2. Log / History
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| 图形化提交图 | F | `ui/log.rs:359`、`core/src/graph.rs` |
| 筛选（消息/用户/分支/日期/路径/hash） | F | `app.rs:1506`、`ui/log.rs:100` |
| 搜索 / Go to Hash | F | `ui/log.rs:19` |
| 多选比较版本 / Show Diff / 详情 | F | `actions.rs:365`、`ui/log.rs:130,515` |
| 复制 hash / subject / message | F | `ui/log.rs:570,621` |
| Checkout / 新分支 / 标签 / cherry-pick / revert / reword / drop / reset / patch / 托管链接 | F | `ui/log.rs:525-580`、`service.rs:1420` |
| 交互式 rebase（Pick/Reword/Squash/Fixup/Drop） | P | `dialogs.rs:715`、`service.rs:1294`；仅动作循环，无重排/插入；不支持 edit/exec/break/label/autosquash |
| 文件历史（`--follow`）| F | `app.rs:1677`、`service.rs:1007` |
| Show History for Selection（项目树/编辑器级） | P | 仅文件右键菜单 |

## 3. Branches
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| 新建/签出/删除/重命名 | F | `actions.rs:868`、`service.rs:478` |
| Compare with Current | F | `app.rs:2254`、`ui/branches.rs:563` |
| Favorite / Recent Checkouts | F | `ui/branches.rs:261`、`actions.rs:782` |
| 远程分支分组 / ahead-behind / gone | F | `ui/branches.rs:214,291` |
| 显式设置跟踪分支（set upstream） | M | 仅 push 时自动 `--set-upstream` |

## 4. Merge / Rebase
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| Merge + no-ff / squash / no-commit / 自定义消息 | F | `service.rs:1221`、`dialogs.rs:925` |
| ff-only 作为合并对话框选项 | F | `MergeOptions::ff_only` + 对话框勾选框（本轮补齐） |
| Rebase onto | F | `service.rs:532`、`actions.rs:1013` |
| 交互式 rebase 完整 todo（重排/插入/更多动作） | P | 见 2 |
| Continue / Skip / Abort | F | `ui/commit.rs:208`、`service.rs:758`；本轮修复 `REBASE_HEAD` 误报 |

## 5. Conflicts
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| 冲突对话框 / Accept Yours / Theirs | F | `ui/conflict.rs:134`、`service.rs:786` |
| 三路合并编辑器 / 块级选择 / 文本编辑 / 自动解决 / 外部工具 | F | `ui/merge.rs:26,318`、`service.rs:816,1262` |
| Accept Both（保留两侧） | F | `resolve_both`（stage 2 + stage 3） + 冲突对话框按钮（本轮补齐） |
| 逐行级冲突编辑（非块级） | F | 三路合并编辑器“Line Edit”模式，逐冲突段行级编辑（`MergeSegment.custom`） |

## 6. Stash / Shelve
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| push / pop / apply / drop / clear / show / new branch | F | `service.rs:643`、`ui/stash.rs:119` |
| Stash staged-only / 选中文件 | F | 对话框“仅贮藏所选文件”勾选框，按选中路径调用 `stash_push`（本轮补齐） |
| 真正的 Shelve（补丁式 shelveset） | F | `git stash create/store` + Shelve/Unshelve 按钮 |

## 7. Tags
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| 新建（轻量/注解）/ 删除 / 推送 / 列表 / fetch | F | `dialogs.rs:135`、`ui/tags.rs:47-58` |
| Checkout tag（分离 HEAD） | F | `checkout_tag` + Tags 右键“签出标签”（本轮补齐） |

## 8. Remotes
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| 增删 / fetch+push URL 编辑 / 管理窗口 | F | `ui/remotes.rs:123`、`service.rs:695` |
| Fetch / Pull（merge/rebase）/ Push（force-with-lease）/ Push All / Push tags | F | `actions.rs:1172-1224`、`service.rs:589` |
| Remote rename | F | “编辑远程”对话框改名字时执行 `git remote rename`（`actions.rs:1360`） |

## 9. Worktrees
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| add / remove / list / prune | F | `ui/worktree.rs:12`、`service.rs:725` |
| lock / unlock / move / repair | F | `worktree_lock/unlock/move/repair` + Worktree 工具栏按钮 |

## 10. Patches
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| 创建补丁（选中文件 / 单提交） | F | `actions.rs:208`、`service.rs:1601` |
| 应用补丁 | P | `service.rs:1655` 固定 `--3way`，无预览/选项 |

## 11. Submodules
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| list / add / update(--init) / sync | F | `service.rs:1519`、`dialogs.rs:1148` |
| init / deinit / remove / update-to-latest 独立动作 | F | `submodule_init/deinit/remove/update_remote` + Submodules 对话框 |

## 12. Pull Requests
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| 创建 PR（gh/glab / 浏览器） | F | `actions.rs:541`、`web.rs:96` |
| 列出 PR / Checkout PR / PR 详情 | F | `gh pr list/view/checkout` + Pull Requests 列表/详情/创建对话框（review 评论未做） |

## 13. Settings / Config
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| 主题 / 语言 / git 路径 / 更新策略 / sign-off / 克隆目录 / Git 版本 | F | `ui/settings_ui.rs:50-166` |
| Git 身份（本地/全局） | F | `actions.rs:796`、`service.rs:1567` |
| 忽略文件（.gitignore / .git/info/exclude） | F | `actions.rs:261`、`service.rs:1668` |
| Sign commit 设置项 / GPG 密钥选择 | P | 仅 Commit 页勾选框 |
| Commit 模板设置 | F | 通过 `git config commit.template` 读取 |

## 14. Shortcuts / Actions
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| 快捷键（Ctrl+K/Enter/Shift+K/T/Alt+Z/D/Alt+0/9/…） | F | `actions.rs:1653-1751` |
| Find Action（37 命令） / VCS 操作浮层 | F | `actions.rs:653`、`ui/mod.rs:377` |

## 15. Multi-repo
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| 多仓库会话 / 切换器 / Fetch-Update-Push All | F | `app.rs:764`、`actions.rs:1172`；本轮补稳定 id 路由 |

## 16. Annotate / Blame
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| Blame 视图 / 选中行跳转 | F | `ui/blame.rs`、`service.rs:997` |
| 指定 revision 的 Blame / revision 选择器 | F | `open_blame_at` + Annotate 窗口“Annotate Revision”按钮 |

## 17. Other
| 功能 | 状态 | 证据 / 缺口 |
| --- | --- | --- |
| Init / Clone / Rollback / Undo / Ignore / Show Diff / Console / Git 版本 | F | 见各节 |
| External diff tool（`git difftool`） | F | `service::difftool` + diff 工具栏“External Diff”按钮 |
| HTTPS 凭据交互 | F | 设置里“Allow Git credential prompt”开关，默认关（自动化友好） |
| Push refspec 自定义 / prune-tags UI | M | 无 |

## 优先级（剩余高阶项）
1. PR review 评论（当前已做创建/列表/详情/checkout）
2. Optimize commits 的可视化预览（当前直接执行 fixup 序列）
3. 凭据助手的图形化配置（当前用 git 自带 credential helper）
