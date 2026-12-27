# Product polish v4 — 视觉、提交图与 Git 操作

本轮针对用户反馈（m12659）的集中打磨：图标审美、提交图连续性、界面布局与 IDEA 级 Git 操作覆盖。

## 1. 图标与品牌

- `scripts/generate-brand-icons.py`：PIL 超采样生成 `app/assets/icon.ico`（9 尺寸）与 `assets/logo.svg`。图案为橙色 Git 菱形 + 蓝/橙/粉/薄荷四色地铁换乘线，一眼可辨为 Git。
- `app/src/icon_art.rs`：`Glyph::Git` 与程序图标共用同一几何，24×24 SVG 自绘。
- 侧栏/工具栏图标改为单色线性风格，仅选中态与语义色着色，符合 IDEA / Zed / macOS / iOS 审美；不再大面积多色。

## 2. 提交图与布局

- `core/src/graph.rs`：新增 `GraphRow.out_colors` 与 `lanes_below`，修复分支跨轨道合流时线路错色与断线；新增 2 个回归测试。
- `app/src/app_view.rs`：History 默认选中 HEAD；减少右侧详情空白；精简按钮排布。

## 3. Git 操作补齐

- `core/src/service.rs`：`clean`（`-fd` / `-fdn`）、`bisect`、`checkout_remote`（自动建本地跟踪分支）、`commit_command_eligibility`（按仓库实际可达性判定菜单可用性）。
- `core/src/model.rs`：`ResetImpact` / `reset_impact` 用于重置确认提示。
- `app/src/state.rs` / `app/src/review_ui.rs`：接线上述命令与冲突审查扩展。
- `core/src/i18n.rs`：补齐 26 条缺失简体文案，避免简体中文回退到 `EXTRA_FULL_2` 的繁体列；`zh-TW` 表保持原样。

## 4. 文档与版本

- `Cargo.toml` 升 `0.4.0`；`CHANGELOG.md` 增加 Unreleased 段落；新增双语 `docs/releases/v0.4.0.md`（草稿，未打 tag/发布）。
- `README.md` 同步图标与截图说明（`docs/screenshots/v0.4.0/`）。
- 视觉验证截图见 `docs/screenshots/v0.4.0/`。

## 状态

- 代码编译与全量测试通过；最后仍需还原 `%USERPROFILE%\.gitloom\settings.toml` 的用户原设置（备份 `.tmp/settings-user-snapshot.toml`）。
