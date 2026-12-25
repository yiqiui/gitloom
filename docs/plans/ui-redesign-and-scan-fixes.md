# UI 重做、首轮扫描问题修复与二轮能力补齐

> Status: Done
> Created: 2026-12-25

## 1. 背景与目标

首轮扫描发现 GitLoom 的 GPUI 界面是功能拼装式布局：层次弱、组件间距不统一、空状态与主次操作混乱；同时存在文档失同步、CI 包名过期、设置项未接线、默认快捷键空动作、自定义动作取名错误、并发刷新可能覆盖新状态等问题。

目标：

- 以 IntelliJ IDEA New UI 的紧凑工作区骨架 + Zed 的克制留白和低对比边界为参照，统一整套界面。
- 保留并恢复原先的蓝底 Git 分支项目图标，不在界面中重画一个替代品。
- 逐项修复扫描出的问题，行为与文档保持一致。

## 2. 范围

### In Scope

- `app/src/main.rs`：窗口外壳、标题栏、工具窗口栏、状态栏、菜单/弹窗、主题与快捷键应用。
- `app/src/app_view.rs`：欢迎页、Commit、Log、Branches、Tags、Stashes 等页面视觉与布局。
- `app/src/settings_ui.rs`：设置页视觉；移除未实现或误导的开关，接线可实现的开关。
- `app/src/state.rs`：提交选项、Pull 策略、默认快捷键动作、自定义动作、刷新代次。
- `core/src/settings.rs` 与测试：删除没有消费者的死字段（保留 serde 兼容）。
- `assets/logo.svg`、`app/assets/icon.ico`：恢复 HEAD 中的原始图标。
- README / CHANGELOG / CI：同步真实功能与包名。

### Out of Scope

- 引入新的第三方 UI 依赖或换框架。
- 重写 Git 核心；仅接线已有核心能力。
- 在本轮重新设计全部 12 个主题的色值（主题机制保留，统一从主题 token 派生界面色）。

## 3. 设计

### 3.1 视觉体系

- 色板集中到一个 `Palette`，不散落硬编码色值：背景/面板/抬升层/边界/前景/弱化文字/accent/语义色。
- 标题栏 38px：原 logo + 品牌名 + 项目名 + 文本菜单；右侧是全局动作。
- 44px 工具窗口栏：仅图标，激活项有 accent 软底和左侧指示条；悬停才显示背景。
- 每个工具页面统一 `PageHeader`：图标块 + 标题 + 一行说明 + 右侧动作。
- 列表行 40–48px，悬停用低透明 accent；分隔以留白和 1px 低对比线为主。
- 空状态统一：描边图标块 + 标题 + 说明文字；不保留大片无意义空白。
- 圆角克制（6–8px），卡片边界透明度降低；主按钮唯一使用 accent 实底。
- 保留所有现有键盘操作、模态和状态栏反馈。

### 3.2 设置项

| 设置 | 处理 |
| --- | --- |
| theme | 启动时按保存值应用；切换主题写回设置；System 按窗口外观解析 |
| staging_area | 实现：关闭后 Changes 显示单列表，不分组 |
| side_by_side | 实现：Diff 可切到左右并排视图（`core::diff::side_by_side`） |
| syntax_highlight | 实现：Diff 文本的轻量词法着色 |
| update_policy | 实现：Ctrl+U/Update 按 Merge/Rebase 执行 pull |
| sign_off | 所有提交路径统一传入 |
| credential_prompt | 确认服务实际使用它，否则删除开关 |
| inline_blame / font_family / tool_dock / tool_float / window_size / window_opacity / commit_checks / commit_messages | 无消费者，从设置模型与 UI 删除 |
| sign_commits / signing_key | 要么接入 `CommitOptions`/git config，要么删除；不保留假开关 |
| pre/post commit hook | 接入统一提交入口并在提交前/后执行 |
| custom actions | 添加格式 `name = command`；执行时按名称查命令；可删除 |
| 默认快捷键 | 消除 update/diff/find/ops 空动作；Ctrl+K 打开 Commit 面板，Ctrl+Enter 提交 |

### 3.3 并发与错误处理

- 状态增加递增的刷新代次；后台读事件带代次，`drain` 丢弃过期代次的只读结果，避免慢响应覆盖新仓库/新刷新。
- Git 操作错误仍进入 `state.error`，状态栏展示。
- 覆盖和破坏性操作保留确认框。

### 3.4 文档与 CI

- CI 中 `-p gitloom-gpui` 改为实际包名 `gitloom`。
- README 功能列表只保留实际可用的入口；CHANGELOG 增加本轮 Unreleased 条目。

## 4. 文件级改动

| 文件 | 动作 | 说明 |
| --- | --- | --- |
| `docs/plans/ui-redesign-and-scan-fixes.md` | 新增 | 本计划 |
| `assets/logo.svg`、`app/assets/icon.ico` | 恢复 | 从 HEAD 取回原图标 |
| `app/src/main.rs` | 修改 | 重写外壳与 Palette |
| `app/src/app_view.rs` | 修改 | 重写页面视觉 |
| `app/src/settings_ui.rs` | 修改 | 重写设置页 |
| `app/src/state.rs` | 修改 | 设置接线、动作、代次 |
| `core/src/settings.rs` | 修改 | 删除死字段 |
| `core/src/diff.rs` | 可能修改 | 并排视图/高亮辅助 |
| `.github/workflows/*.yml` | 修改 | 包名 |
| `README.md`、`CHANGELOG.md` | 修改 | 同步 |

## 5. 测试计划

- `cargo test --workspace`。
- 新增：默认 keymap 的每个动作均可处理；settings 序列化兼容；提交选项接线。
- `cargo build -p gitloom --release` 或 debug 构建成功。
- 运行应用截图欢迎页、Commit、Log、Settings，检查布局与可读性。

## 6. 回滚

所有改动在本工作区未提交；可逐文件恢复。设置文件读取时对已删除字段容错（serde 默认忽略未知字段）。

## 7. 风险与待确认

- GPUI 布局 API 与截图能力受限，需要边编译边调整。
- 删除设置字段后旧设置文件中的对应键被忽略，不影响读取。
- syntax highlight 只做轻量级、不会阻塞大 diff 的着色。

## 8. 实施结果（2026-12-25）

- 外壳、Commit / History / Branches / Settings 等页面已按 IDEA 工具窗口骨架 + Zed 式低对比层次重做；原蓝底分支图标从 HEAD 恢复，About 页显示实际资源。
- 设置接线：`staging_area`、`side_by_side`、`syntax_highlight`、`update_policy`、`sign_off`、`sign_commits`、`credential_prompt`、pre/post commit hook 均有实际消费者；未实现字段从模型移除并对旧设置文件保持向后兼容。
- 行为修复：默认快捷键全部有实际处理；`Ctrl+K` 打开 Commit、`Ctrl+Enter` 提交；自定义动作按名称执行真实命令；刷新事件带代次，旧代次结果被丢弃；提交路径统一使用 `commit_options()`。
- 文档与 CI：README 改为 GPUI 实际功能/快捷键说明，CI 包名改为 `gitloom`，CHANGELOG 增加 Unreleased 条目。
- 验证：`cargo +nightly check --workspace --offline` 通过；`cargo +nightly test --workspace --offline` 全部通过（app 7、core 30、集成 11）；debug 构建成功并实机截图检查了 Commit / History / Branches / Settings Appearance / About。

## 9. 二轮补齐（2026-12-25）

- 接入 core 已有、但桌面端还没有入口的能力：cherry-pick、revert、reword、丢弃提交、
  交互式 rebase（pick / reword / squash / fixup / drop / edit）、逐行 blame、
  跟随重命名的文件历史、删除 stash，以及 Commit 面板中的 Amend。
- 多语言补齐：新外壳与设置页通过 helper 传入的文案、语言页、快捷键编辑动作以及新增的
  历史操作均接入翻译；`core/src/i18n_ui.rs` 的 UI 表共 164 行，中文简体加 9 个完整语言列。
  审计过程中清除了只剩语言自称/同形译词的误报，并删除了临时审计 example。
- 对话框输入修复：共用输入框会在每次打开 prompt 时递增版本号，渲染时同步初始文本并
  聚焦；reword 预填旧提交信息，快捷键/钩子/路径设置预填当前值，上一次输入不再残留。
  自定义动作、快捷键、目录和分支校验的报错接入 10 语翻译；Find Action 同时匹配英文
  与当前语言的动作名。
- 修复 `trf` 的无名 `{}` 占位符不替换问题：中文界面下“提交 N 个已更改文件”及
  commits / lines / branches / filter / commit files 计数能正确显示数值。
- 验证：`cargo +nightly test --workspace --offline` 全部通过（app 7、core 31、集成 11）；
  `cargo +nightly build -p gitloom --offline` 成功；中文实机截图检查 Commit 页（含
  “提交 21 个已更改文件”、完全本地化的改动列表、操作栏、提交面板与 Amend）和
  Appearance 设置页（导航、标题、说明、明暗标签、自定义颜色与主题切换全部中文化；
  主题名称保留 IntelliJ Light 等产品名）。
- 另以调试启动实机验证 prompt：初始值 “prefilled text” 显示在输入框中，输入框获得焦点
  （光标可见），确认新增的同步逻辑在 GPUI 渲染周期内可正常执行；移除临时调试入口后
  重新构建并全量测试通过。
- 已知边界：diff 内的文件内容、分支/标签等用户数据以及 `git` 自身输出不属于界面文案；
  README 已如实说明。
