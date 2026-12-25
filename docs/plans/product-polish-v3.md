# 商业级产品化：图标、行内 Blame、布局验收与平台/功能对齐

> Status: Done
> Created: 2026-12-25

## 1. 背景与目标

用户要求把 GitLoom 从“功能可用的工具”继续推进到可交付的商业级桌面 Git 客户端：

- 重新设计图标，建立比通用单色图标集更有辨识度的视觉语言；
- 恢复旧版的行内 Blame（diff 中查看某行作者、时间、提交摘要）；
- 验收页面布局与 UI，修复拥挤、对齐、可发现性和信息层级问题；
- 以 IDEA Git 插件为功能基准补齐操作入口，并做代码 Review；
- 覆盖 macOS Intel/Apple Silicon、Linux x64/ARM64、Windows x64/ARM64；
- 控制内存与 CPU 占用，优先消除重复任务和不必要的全量渲染。

## 2. 范围

### In Scope

- 自定义 SVG 图标系列（导航、状态、操作），应用图标的质量检查；
- diff 行内 Blame：设置开关、按需加载、点击行/默认行显示作者、日期、摘要；
- 布局与视觉验收：小窗口、长路径、密集工具栏、英语/中文/日文；
- Git 功能盘点：core 已有但 UI 未接入的能力，以及下一批高价值操作；
- 代码 Review、平台 CI 审计、明显的性能热点修复；
- 测试、构建、截图、真实证据记录。

### Out of Scope（本轮不做）

- 登录 GitHub/GitLab 后端、代码托管平台的 PR 创建/评审界面；
- 更换 Git 实现或引入 WebView/Electron 之类更重的运行时；
- 声称在本地实际运行过 macOS/Linux/ARM 二进制（只能静态核对与依赖 CI）。

## 3. 设计

### 3.1 行内 Blame

数据流：`select_change`/`select_commit_file` → 同时加载 diff 与对应修订的 blame
→ `state.diff_blame` → diff renderer 在选中的可归属行上显示内联注解。

- 只在启用 `settings.inline_blame` 时加载；默认开启。
- Worktree diff 用 `git blame` 当前文件；commit diff 用该提交作为 revision。
- 只在 `new_no` 存在且内容与 blame 行一致时显示，避免 staged/index 与 worktree
  行号错位造成错误归因。
- 显示 `作者, 日期 · 提交摘要`，截断为单行，并在 diff header 显示开关；
  选中行自绘轻微底色 + accent 左边线。
- 设置持久化；旧设置文件缺字段时 serde default 保持兼容。

### 3.2 图标

- 新增 `app/src/icon_art.rs`（或等价模块）拥有原创 SVG bytes，统一 24 网格、
  1.8 描边、圆端点/连接、16–18px 可读；用品牌蓝作 active，弱化为 muted。
- 导航与关键动作优先替换为原创图标；其余继续用 Lucide 兜底。
- 应用图标保留原蓝橙品牌识别，检查 16/32/256px 下是否清楚。

### 3.3 功能与性能

- 依据并行审计报告选高 ROI 项；不新增无法测试的“假入口”。
- 性能优先：避免重复 refresh 的重复 spawn、限制大列表渲染、把长文本布局的
  计算留到可见行，设置变更只保存/刷新需要的范围。
- 六平台：核对 CI matrix 的真实可运行性，补足文档中的平台支持声明。

## 4. 文件级改动

| 文件 | 动作 | 说明 |
|---|---|---|
| `core/src/settings.rs` | 修改 | `inline_blame` 字段、默认与测试 |
| `app/src/state.rs` | 修改 | diff blame 加载、选中行、toggle、动态按钮 |
| `app/src/app_view.rs` | 修改 | 内联注解渲染、交互、图标切换 |
| `app/src/icon_art.rs` | 新增 | 原创 SVG 图标 |
| `app/src/settings_ui.rs` | 修改 | 行内 Blame 开关与说明 |
| `README.md`、`CHANGELOG.md` | 修改 | 新行为与限制 |
| `.github/workflows/ci.yml` | 视审计结果修改 | 六平台构建修正 |

## 5. 测试计划

- 单元测试：settings 默认/序列化、blame 行匹配、toggle。
- `cargo +nightly test --workspace --offline`、`cargo +nightly build -p gitloom --offline`。
- 实机截图：中文 Commit 页、设置页、选中行内 Blame；检查不同窗口宽度。
- 平台：本地仅 Window x64；其余靠静态审计和 CI workflow 检查。

## 6. 风险

- GPUI 行选择/焦点事件需要编译验证；不能在无窗口环境冒充实机验证。
- i18n 新增字符串必须同步 UI 表；避免英文硬编码。
- 大文件 blame/diff 可能卡主线程：请求需异步，UI 只保存必要数据，显示时限制。

## 7. 实施结果

- **行内 Blame 已恢复。** 选中 diff 行会按需加载当前修订的 blame，并用请求序号丢弃过期结果；
  worktree 使用当前文件，提交视图使用被选中的提交本身。注解显示作者、日期与提交摘要，
  仅在工作区行内容与 blame 行文本一致时显示，避免 staged/index 行号错位造成错误归因。
  在并排和 unified diff 中，注解改为选中行下方的全宽条（作者 · 时间 · 摘要）。早期把
  chip 塞进代码行会因为列宽不足而遮挡代码，实机截图发现后已改成独立注解条。设置中有
  Inline blame 开关，View 菜单和 Find Action 也可切换。中文实机截图
  `.tmp/inline-blame-demo2.png` 已验证选中行、作者/时间/摘要和注解条排版。
- **图标体系。** 导航栏换成原创多色 SVG 图标（`app/src/icon_art.rs`），不再全部依赖
  Lucide 单色字形；变更列表和提交文件列表增加 11 类原创彩色文件类型标识，保留原有
  M/A/D 状态徽标。应用 logo、窗口图标和欢迎页原资产不变。`.tmp/icons-colour.png`、
  `.tmp/icons-files.png` 已做实机截图验收。
- **Code review 整改。** 修复了会导致静默丢提交或跨仓库改写 HEAD 的问题：交互式 rebase
  与 Drop Commit 必须经过完整提交链校验，分支移动或过滤视图不会绕过校验；amend 随仓库
  切换复位。修复了 merge / cherry-pick / revert 冲突时 Continue / Skip / Abort 误用
  rebase 命令、root commit 无法看 diff 与重命名 old_path 丢失、rollback 未确认、
  提交失败时消息丢失、rewrite reword/squash 不生效、旧 keymap 迁移、macOS 路径中
  `GIT_EDITOR` 未转义、blame 返回乱序、颜色步进异常值 panic、自定义动作重名覆盖。
  交互 rebase 的临时 editor 与计划会保留到真正成功，继续冲突时也能使用预置的
  reword/squash 消息。
- **内存与响应。** 单个 diff 原文上限 8 MiB（`diff::MAX_DIFF_BYTES`），超限在读取全文
  前即返回 too_large；并排 diff 的 SideLine 行结构按 hunk 缓存，不再每次重算；切换页面
  时只启动当前页需要的 Git 查询（此前每次 refresh 会同时启动 8 个子进程）；follow
  history 的 max-count 有上限；过期 epoch 与请求 ticket 的结果不会覆盖新状态。
- **六平台 CI。** `.github/workflows/ci.yml` 使用六个原生 runner 目标：
  windows-latest x64、windows-11-arm ARM64、macos-15-intel x64、macos-15 arm64、
  ubuntu-latest x64、ubuntu-24.04-arm arm64；固定 nightly，执行 check/test、release
  构建、`gitloom --version` 冒烟和归档/校验和；所有目标成功后由单独 publish job 发布。
  YAML 已做静态校验。`gitloom --version` 本地实测输出 `gitloom 0.2.0`。
- **验证。** 最终修改后 `cargo +nightly test --workspace --offline` 全通过：app 7、
  core 单元 34、真实 Git 集成 14、doc-tests 0；`cargo +nightly check --workspace
  --offline` 通过（8 个未使用/死代码类 warning）。已用 GPUI 调试构建在 Windows x64
  实机截图检查中文 Commit 页、图标、inline blame 和设置页。CI 配置只做了本地 YAML
  校验与 Windows x64 实跑；macOS/Linux 及 ARM64 runner 尚需在 GitHub Actions 上验证。
- **尚未对齐的 IDEA 能力（后续可继续）**：多冲突列表与三路合并编辑器、全分支 log
  graph / 丰富筛选 / reflog、log 右键 reset/checkout/new branch/tag、分支重命名与
  upstream/compare 菜单、merge 选项 / commit template、Compare / external diff、
  annotated tag / stash 预览与选项、patch/shelve、blame 跳转提交或 annotate 指定
  revision，以及 worktree/remote/submodule/PR/console 的低频补齐。README 已删去未
  实现的“分支重命名”声明，其余未实现项不写成已支持。
