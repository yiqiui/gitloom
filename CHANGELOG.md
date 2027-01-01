# Changelog

All notable changes to GitLoom are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the versioning rules in
[VERSIONING.md](VERSIONING.md).

## [0.3.3] - 2027-01-01

### Added
- **Diff minimap**: a code minimap along the diff's right edge scrolls on click
  and shows a hover preview of the code under the pointer.
- **Hunk & line-level staging**: stage, unstage and discard at file, hunk or
  line granularity; replaced lines highlight the fragments that actually
  changed.
- **Repository dialogs**: IntelliJ-style Open Repository and Clone Repository
  dialogs with recent repositories, a native folder picker and a live
  clone-destination preview.
- **Reflog & undo**: a reflog viewer and undo-last-commit (soft reset, safe on
  root commits).
- **Compare any revisions**: diff arbitrary revisions or commits against each
  other; a background auto-fetch keeps the log fresh.
- **Git LFS page**: pattern list with file status and quick-add chips, plus
  pull / fetch / prune and `track` / `install` management.
- **Local history**: file-level snapshots are taken automatically before
  destructive operations, browsable in a sidebar panel with per-file retention
  configurable in Settings.
- **Push up to here & branch options**: push up to a selected commit, rebase
  that keeps merge commits, remote branch rename, and merge / submodule option
  dialogs; push, pull and fetch gained full option dialogs (force, tags,
  upstream, keep reset modes).
- **PR workflow deepening**: CI checks, reviews and merge actions in the Pull
  Requests workbench; SSH signing format and key settings wired to
  `commit -S`; stacked branches and an AI split-commit assistant.
- **Blame options**: ignore whitespace and revision navigation on line blame;
  commit message history dialog; external editor and terminal launch that
  prefers Windows Terminal when installed.
- **IDEA-style font pickers**: the font family and size selectors became
  anchored dropdowns — a searchable family list that previews each font in its
  own face and marks the current choice, and a fixed size menu; `Esc` now
  closes the menu bar, dropdowns and dialogs.

### Changed
- **Single-row chrome**: the native title bar and the app menu bar merged into
  one row; the menu bar hover-switches between menus and anchors flush under
  the bar like IDEA; menus close on outside click and the keymap flags
  conflicting shortcuts.
- **Caption buttons**: minimize/maximize/close are exposed to UIA (screen
  readers and automation) and maximize-restore returns the window to its
  previous bounds.
- **Language grid**: the settings language page lays cards out in strict
  equal-width columns with per-column aligned labels.
- **Housekeeping**: style-level clippy warnings cleared across core and app;
  dead code and the legacy i18n table swept; background launches no longer
  flash a console window (`CREATE_NO_WINDOW`).

### Fixed
- **i18n**: repaired 211 mangled translations and paste-glue artifacts,
  guarded against Simplified/Traditional cross-contamination, and restored the
  forced English-fallback rule.
- **Commit guard**: committing with nothing staged is rejected with a clear
  message instead of an empty commit; the commit header and diff toolbar stay
  inside narrow window panes.
- **Menu Esc**: `Esc` dismissed nothing when a menu was open because the
  `menu_close` action had no implementation; the menu now closes directly.

## [0.3.2] - 2026-12-28

### Added
- **Clean two-line Git emblem**: the app, window, installer and About icon now
  use a deep slate-blue rounded tile with a blue trunk, coral-orange branch arc
  and Git diamond with evenly sized junction nodes, regenerable with
  `scripts/generate-brand-icons.py`.
- **AI-assisted commit messages**: a magic-wand button beside the commit
  message generates a Conventional Commits subject from the staged diff (or
  working tree fallback) locally offline, with an optional OpenAI-compatible
  LLM endpoint (`AI Base URL`, `AI API Key`, `AI Model` in Settings → Commit)
  that falls back to the offline generator on error. A template button applies
  or edits `commit_template_text`.
- **Pull Request workbench**: the Pull Requests tab now provides PR list
  cards, detail and comment views, a New Pull Request form, branch checkout,
  comment submission and opening PRs in the browser (backed by `gh` / `glab`).
- **Dedicated Commit settings page**: commit signing, pre/post-commit hooks,
  commit templates and AI message settings live under Settings → Commit instead
  of crowding the general Git page; tools route correctly when `tools` is set.
- **Inno Setup 6 Windows installer**: per-user install with user-selectable
  directory, English and Simplified Chinese wizard (bundled language file),
  optional desktop shortcut, HKCU App Paths registration and SHA-256 checksum.

### Changed
- **Icons**: navigation icons avoid the colored brand logo (settings About uses
  a monochrome info glyph); Git branch actions use a proper branch glyph rather
  than a clock; primary action icons stay monochrome.
- **Multilingual runtime table**: a clean 1,038-key multilingual table prevents
  Simplified/Traditional cross-contamination and foreign script leakage.

### Fixed
- **Commit context menu & shortcuts**: the commit context menu now floats at
  the cursor (no centered modal dim layer) and menu items execute on click;
  keyboard handling runs in the capture phase so `F2`, `Ctrl+K`, `Ctrl+Alt+C`,
  etc. fire reliably while never hijacking text input in dialogs; menu shortcuts
  work while the menu is open and close it cleanly.
- Background read-only status/log refreshes no longer mark commit menu actions
  unavailable or reject shortcuts with "Unsupported action"; only real running
  Git write operations defer history commands.
- Settings pages reset scroll position when switching tabs; commit message
  input stays in sync when cleared or filled programmatically; status bar Find
  Action shortcut hint is clickable.

## [0.3.1] - 2026-12-26

### Added
- **Commit graph in History**: the Log tab now draws the selected history as a
  colored lane-and-node graph with merge connectors. Branch rails keep their
  color from the first fork through the merge, and commit rows remain compact
  with author and date information intact.
- **History scope toggle**: an "All branches" chip in the History header switches
  between all branches, remotes and tags (the default) and the current branch
  only. The current-branch view is labelled HEAD and reloads immediately.

### Fixed
- Corrected the malformed "All branches" translations for Traditional Chinese,
  Japanese, Korean, French, German, Russian, Spanish and Portuguese.

## [0.3.0] - 2026-12-26

### Added
- **Commit actions without leaving the history**: right-click a commit or use its
  keyboard shortcut to copy the full hash or subject, reword, drop, cherry-pick,
  revert, reset (soft / mixed / hard), check out a detached revision, create a
  branch or tag at that commit, or open the interactive rebase plan. Destructive
  actions show a localized confirmation with the target short hash.
- **Keyboard-first history**: `Ctrl+Alt+C / X` copy the hash or subject, `F2`
  rewords, `Ctrl+Alt+D` drops, `Ctrl+Alt+P / U` cherry-picks / reverts,
  `Ctrl+Alt+S / M / H` resets, `Ctrl+Alt+O` checks out, and `Ctrl+Alt+B / G / R`
  create a branch, create a tag or open the rebase plan. Existing profiles
  receive new default bindings without overwriting custom ones.
- **Update center**: choose GitHub Releases or the GitHub mirror feed, turn
  startup checks on or off, run a manual check, read recent release notes and
  open a release page. The About page now shows the current repository, running
  version, operating system, machine name, architecture and memory.
- **A new metro-map app icon**: four coloured lines (blue trunk, amber branch,
  pink east branch and mint return line) form a commit graph that stays legible
  from 16 to 256 pixels. The SVG, window/taskbar icon and installer icon now
  share one source.
- **Typography and locale controls**: interface language defaults to the system
  locale and can still be overridden by any of the ten UI languages; choose an
  installed font family and any of 14 sizes from 10 to 28 px for the interface
  and diff viewer.
- **Windows setup**: a per-user NSIS installer with a freely selectable install
  directory, Start menu and optional desktop shortcuts, an uninstaller, and
  bilingual English / Simplified Chinese pages. It never modifies user settings.
- **Conflict review**: conflict files can be compared and edited in a dedicated
  review surface with local / incoming / base views and actions to accept a
  side, keep both, or edit and apply the merged result.

### Changed
- The commit context menu keeps its actions enabled after selecting a commit,
  localizes its labels and displays the real shortcut for each action. Menu
  rows now align to the left and the keyboard hint is translated.
- The release workflow checks out the repository before publishing, sets the
  GitHub repository explicitly for `gh`, and attaches the Windows installer to
  the release alongside the six archives and their checksums.
- README, screenshots, version metadata and the bilingual release notes have
  been brought up to date for this release.

### Fixed
- The workspace root now has keyboard focus at startup and regains it after a
  prompt closes, so history shortcuts work before any click and continue to
  work after editing a reword message or cancelling a prompt.
- Escape closes the interactive rebase plan and Enter confirms a pending
  destructive action, matching the buttons in the dialog.
- Selecting another commit clears a stale diff and shows an empty-state prompt
  instead of leaving the previous diff or a permanent loading message behind.
- Soft / mixed / hard reset and checkout confirmations now use the correct
  action and localized copy; commit action labels in Japanese and other
  languages no longer fall back to English.

## [0.1.12] - 2026-12-25

### Changed
- **Desktop shell rewritten for a calmer, IDE-grade workbench** — IDEA New UI's tool-window
  structure (rail, breadcrumb, list, detail and status bar) with Zed-style restraint:
  fewer competing borders, one accent color, quieter typography and consistent 8px spacing.
- The GPUI shell, settings pages, dialogs and new history actions are now fully localized
  through the shared translation tables in all 10 supported languages.
- Restored the original GitLoom logo and Windows icon; the About page now shows the real
  artwork instead of a redrawn approximation.
- Settings rebuilt as a compact dialog with clearer sections, palette previews,
  inline color controls, keymap editor, hooks/actions and a consistent About page.
- Commit view now honors `staging_area` (split Staged/Unstaged groups or one unified list),
  and update/sync uses the configured merge or rebase policy.
- README rewritten for the GPUI application; CI builds the real `gitloom` package.

### Added
- Commit rewriting from the desktop UI: cherry-pick, revert, reword and drop commit, plus
  an interactive rebase plan with pick / reword / squash / fixup / drop / edit steps.
- Blame view, follow-renames file history and dropping stashes from the stash list.
- Amend commit in the Commit pane.
- Restored inline blame in the diff view. Selecting a changed line shows a full-width
  annotation strip with the author, date and commit summary for the active revision; the
  setting is remembered and can also be toggled from the View menu and Find Action.
- Original multi-color navigation icons and 11 colored file-type glyphs for changed and
  committed file lists, replacing the generic monochrome treatment.
- A native six-target CI matrix (Windows x64/ARM64, macOS Intel/Apple Silicon and Linux
  x64/ARM64) with checks, per-target archives, checksums and a single publish job; the app
  now supports `gitloom --version`.

### Fixed
- Prompt dialogs now reset the shared input field, prefill existing values (reword
  messages, keymap shortcuts, hooks and settings), and focus it, so text from the
  previous prompt can no longer leak into the next one.
- Custom-action, shortcut, directory and missing-branch validation errors are localized;
  Find Action also matches action names in the selected language.
- Positional `{}` placeholders in translated counters (changed files, commits, blame lines,
  branches, log filter and changed files in a commit) now substitute their values instead of
  leaving the braces visible.
- Default keyboard bindings now all resolve to real actions; `Ctrl+K` opens Commit and
  `Ctrl+Enter` commits, and the keymap editor shows and saves the actual binding.
- Running a custom action looks up its real command instead of the action name.
- Stale background refresh results from a previous repository or earlier refresh are dropped.
- Commit options (sign-off, signing, hooks) are passed through consistently; signing and
  update-policy settings are exposed in the UI.
- Interactive rebase and Drop Commit now validate plans against the full commit range, so
  filtered logs, follow history or a moved branch cannot silently drop commits; reword and
  squash messages are applied and an editor used during a conflicted rebase keeps its
  temporary files until the operation succeeds. Amend is reset when switching repositories.
- Follow-history reads are bounded and can be cleared; diffs above the configured byte cap
  are rejected before full content is read. Root-commit diffs, rename old-paths, in-progress
  Continue/Skip/Abort dispatch for merge, cherry-pick and revert, and destructive rollback
  confirmation were corrected.
- Legacy key bindings migrate to the new actions (`Ctrl+K` opens Commit, `Ctrl+Enter`
  commits), POSIX editor paths are quoted, blame replies ignore stale requests, and editing
  a color stepper or custom action name rejects invalid or conflicting input.
- Removed the remaining settable-but-unimplemented options (window opacity, commit checks,
  tool dock/float, unused font and window-size fields).

## [0.2.0] - 2026-12-24

### Changed
- **IDEA-style Git tool window redesign**: native titlebar, compact menu bar, narrow
  tool-window icon rail with active accent bar, dense 24px file rows with colored
  M/A/D/R badges (filename + directory), IDEA Dark palette (#2B2D30 / #3C3F41 / #4C8BF5),
  monospace diff viewer with two-column line numbers and blue hunk headers, commit message
  and primary Commit button in a compact bottom pane.
- **Binary renamed to `gitloom`** (from `gitloom-gpui`), with an embedded application icon
  for Windows (`.ico` resource) and matching window/taskbar icon.
- **Frontend migrated from egui/eframe to GPUI 0.3.0 + gpui-kit 1.1.0** (Apache-2.0),
  delivering a native-feel desktop UI on Windows, macOS and Linux (x64 and ARM64).
  All Git operations continue to be provided by the unchanged `gitloom-core` service layer.
- CI and release packaging build the `gitloom` package on pinned nightly Rust; release assets
  keep their existing `gitloom-<os>-<arch>` names.
- Settings layout redesigned with a two-pane sidebar, 3x3 theme preset cards, RGB color
  controls, 10-language switcher, keymap conflict indicators, hooks/actions and About.

### Added
- Native Lucide vector icons across the toolbar, rail, settings and dialogs.
- GPUI pages for Commit (with live diff viewer), Git Log, Branches, Worktree, Stashes,
  Tags, Remotes, Submodules, Pull Requests, Console and Settings.
- Modal prompt and destructive-action confirmation dialogs with Cancel and X buttons.
- Persisted keymap keyboard shortcuts wired into GPUI window key events.
- `.git/index` mtime watcher for external-change refresh without git polling.


### Fixed
- Windows main-thread stack overflow caused by deeply nested GPUI element chains
  (resolved by splitting render regions into `AnyElement` boundaries).
- Background Git results now wake the GPUI UI thread through an atomic dirty flag,
  so live repository state appears on startup and after every operation.
- Linux CI linking: added `libxkbcommon-x11-dev` and `RUST_FONTCONFIG_DLOPEN=1` for ARM64 cross builds.
- Selected text contrast and scroll overflow issues found in real 125% DPI screenshots.

## [0.1.10] - 2026-12-20
### 2026-12-22 Complete-fix round

- Background task panics are caught inside `task()` and delivered as errors, so loading
  indicators and pending counters are always cleared (no more stuck spinners).
- Default keymap is pre-populated (commit/push/pull/fetch/update/refresh/rollback/diff/find/ops)
  so the Keymap settings tab shows real bindings and all shortcuts work out of the box.
- Settings footer OK button no longer clipped; window height increased.
- i18n generator fixed to never overwrite the runtime language tables.
- Commit hooks execute around the commit; diff/blame caches invalidate on every refresh.

### 2026-12-22 Multi-role review fixes

- Settings dialog: tabbed two-pane layout (no more scrolling wall or language dropdown overlap);
  fixed window sizing; common UI strings localized for 10 languages using a compact static table.
- Font fallback: added Korean (Malgun Gothic), Japanese (Meiryo) and Cyrillic (Arial) system
  font mappings so CJK/Korean/Russian text no longer renders as tofu.
- i18n generator no longer overwrites the runtime translation tables (would have deleted 8 languages).
- Commit hooks now actually execute around the commit in the background job.
- Diff/blame caches are invalidated on every refresh (watcher-triggered included).
- Commit-and-push keybinding now works; About dialog layout compacted; dark separator color fixed.

### 2026-12-21 Settings/i18n/font polish

- Fixed the Settings dialog growing indefinitely: fixed window size, no feedback loop from
  `available_width()` inside nested layouts, capped scroll width.
- Added 10 UI languages: English, Simplified/Traditional Chinese, Japanese, Korean, French,
  German, Russian, Spanish, Portuguese. Compact static core-string table keeps binary/memory
  overhead tiny; untranslated strings fall back to English.
- Added font size (10–18 pt, via egui zoom, no bundled fonts) and UI font family setting.
- Settings are grouped with stable labels; keymap shortcuts are now functional, conflict-checked,
  and editable from a real table; custom "commit checks" are honestly labelled as notes.
- Console empty state guidance; commit check panel overlap fixed.

### 2026-12-21 UX fix round

- Fixed commit-check panel text overlap (explicit Y coordinates) and double-reserved height.
- Rewrote Settings dialog: grouped sections (Appearance/Git/Commit/Hooks & Actions/Network/Keymap/Clone),
  unique labels, right-aligned buttons, resizable window, Chinese action names, honest "Commit notes" naming.
- Console empty state now shows guidance.
- Shortcuts dialog is now a real table with per-action rebind buttons; recorded bindings are
  actually applied to all major actions; conflict detection prevents duplicate shortcuts.
- Keymap recorder accepts a broad set of keys, not a fixed whitelist.

### 2026-12-21 GitLens-style inline blame

- Diff viewer now shows per-line blame (author · date · summary) on the right of each code line,
  loaded asynchronously and cached per file; toggle in Diff Settings, persisted in settings.
- Confirmed this needs no IDEA-like file system: git blame data is merged into our own diff viewer.
- Replaced per-file REST API sync with a single atomic commit to stop CI failure emails.

### 2026-12-21 final follow-up

- Merge strategy `-s`/`-X` options in the Merge Options dialog.
- PR inline review comments via GitHub API; proxy and SSH key management in Settings.
- Visual keymap recorder; open/edit file at blamed revision; timeline date markers in Log.
- Inline blame entry from the diff toolbar; custom hooks/actions scripts runnable from Find Action.
- CI failure emails caused by per-file REST API sync: replaced with a single atomic commit sync.

### 2026-12-21 follow-up (code-level audit)

- **Fixed misleading docs**: rewrote `docs/idea-git-gap-checklist.md` from an actual code audit.
- **Merge**: wired the existing Merge Options dialog (no-ff / ff-only / squash / no-commit /
  custom message) into the Branches menu; added `git log` date/path filter tokens;
  explicit Set Upstream and Checkout with Rebase.
- **Commit**: GPG signing checkbox + signing key field; persisted changelists and commit
  message history; configurable commit checks; Find Action (Ctrl+Shift+A) command palette;
  visual Optimize preview and autosquash in the rebase todo editor.
- **PR / remotes**: PR browser URL now comes from `gh`/hosting service (no hardcoded repo);
  PR review comments (view/post); GitLab `glab` support; prune-tags on fetch; custom
  fetch/push refspecs dialog; Open Commit on hosting service.
- **Conflicts / patches / blame**: external `git mergetool`; Apply Patch preview with
  3-way toggle; multi-select commit comparison; Open file at blamed revision.
- **Settings**: configurable keymap (action=key) persisted in settings.


### Added

- Six target support with CI verification: Windows x64/ARM64, macOS x64/ARM64,
  Linux x64/ARM64. macOS jobs also run the test suite natively.
- Diff viewer: syntax highlighting with a bounded LRU cache, a settings toggle,
  and an External Diff toolbar action backed by `git difftool`.
- Tool window docking: left, bottom and floating modes, persisted across restarts,
  with `GITLOOM_DOCK` / `GITLOOM_FLOAT` regression switches.
- Conflict resolution: Accept Both, plus end-to-end coverage for
  rebase / cherry-pick / revert Continue, Skip and Abort.
- Worktree lock / unlock / move / repair; tag checkout; `ff-only` merge option;
  stash only selected files; commit template (`commit.template`) prefill.
- Submodule management: init, deinit, remove, update-to-latest and sync.
- Pull Requests: create, list and checkout via the GitHub CLI (`gh`), plus
  browser compare-page fallback.
- Blame/Annotate: choose an arbitrary revision (branch, tag or commit hash).
- Background session routing: stable session ids, hidden sessions keep in-flight
  work, re-opening the same repository restores its pending state.

### Changed

- `REBASE_HEAD` is no longer treated as an in-progress rebase after a successful
  rebase; only `rebase-merge/` and `rebase-apply/` are used as the signal.
- README and the IDEA Git feature checklist updated to match the implemented surface.
- Release builds use fat LTO, a single codegen unit, panic abort and symbol stripping
  for low memory/CPU and small binaries.

### Fixed

- CI macOS runner configuration (`macos-14` was unsupported; both Apple targets now
  use `macos-latest`).
- Several snapshot-recovery compile regressions around dialog borrows and mixed
  egui API versions.

### Added in the 0.1.10 follow-up

- Commit checks / Reanalyze panel: local pre-commit checks with a refresh button.
- Optimize commits: squash a selected range into one commit from the Log context menu.
- Full interactive rebase todo editor: Pick/Reword/Squash/Fixup/Drop/Edit/Exec/Break/Label,
  reorder, insert break, custom messages.
- Line-level conflict editing in the three-way merge editor ("Line Edit" mode).
- Pull request details/review view (`gh pr view`) linked from the PR list.
- Patch-based shelveset: `git stash create/store` with Shelve/Unshelve actions.
- Configurable HTTPS credential prompts (off by default; enable in Settings).

### Outstanding (documented in `docs/idea-git-gap-checklist.md`)

- PR review comments, visual preview for Optimize commits, graphical credential-helper
  setup and custom push refspecs.

## 0.1.10 — Four-role review round (UI / PM / Architect / Engineer)

Complete review of every screen, dialog, button and feature from four senior roles,
with all found defects fixed and real-GUI screenshot verification.

### Fixed — UI / layout (verified by real GUI screenshots)
- Tags / Remotes / Stashes windows: action buttons and Close were painted *outside* the
  window frame. Rewritten with standard centered egui layouts, bounded windows and
  centered anchors; all controls now stay inside the frame.
- Settings: window no longer grows indefinitely; body scroll area is height-bounded so
  the OK footer stays pinned at the bottom; tab rail wraps; all tabs translated.
- Blame / History / Diff / Merge floating windows: bounded sizes and centered anchors
  stop clipping and resize feedback; blame rows clipped to the window body.
- Commit-checks panel was drawn under the message editor (overlap) — space is now reserved.
- Notification two-line text overlapped — each line now gets its own clip rect.
- Diff title bar: long file paths no longer run under the right revision label.
- Log: narrow layouts give the whole area to the commit list instead of a negative-width details pane.
- About / Find Action: centered links; all command names now translated.

### Fixed — i18n (all 10 languages)
- Critical: CORE translation table was off by one column — 繁體 showed Japanese, 日本語 showed
  Korean, Français showed Deutsch, Português fell back to English. Fixed and covered by a
  regression test over all eight non-Chinese locales.
- Added missing translations for Keymap, Find Action commands, PR comments and hard-reset
  confirmation.

### Fixed — correctness / safety
- Pre-commit hook was configured but never executed; it now runs before the commit and
  aborts on a non-zero exit.
- Ctrl+P (Pull) was advertised in the keymap but did nothing; now handled.
- `git switch --rebase` is not a valid git command — "Checkout with Rebase" now does
  switch + rebase onto the tracking branch.
- Generic git exit 128 was always misreported as "DIVERGED"; now detected from git's message.
- Write-operation / clone panics no longer strand `pending` counters and loading flags.
- `repo()` no longer panics on the UI thread when a repository is closed mid-callback.
- Hard reset now requires an explicit confirmation checkbox.
- Keymap recorder accepts all A–Z / F1–F12 / Enter / Escape / Space / Backtick / Tab keys.
- Default `commit_push` binding no longer collides with `push`.
- External diff for untracked files uses a platform-neutral empty file instead of `/dev/null`.
- SSH key paths with spaces are quoted.
- Console, diff/blame/log-file/stash caches are bounded; stale data invalidated on refresh.
- System theme detection and git version check no longer block the UI thread.
- Fixed the malformed Windows `arial.ttf` font path and an empty-font-file panic.

### Verification
- `cargo test`: 36 tests pass.
- `cargo check` on all six targets (Windows/macOS/Linux × x64/ARM64): pass.
- Real GUI screenshots of every major screen and dialog in `docs/screenshots/verify-round2/`.

## 0.1.10 — Dead-button / interaction fix round

Full audit of every button and dialog found a systemic root cause for "buttons do nothing":

### Fixed
- **Cancel buttons across 19 dialogs did nothing**: `ok_cancel()` returned a cancel flag
  that all 16 callers discarded, so the dialog was re-pushed and stayed open. It now
  takes a `&mut close` that both OK and Cancel set; every caller guards its re-push with
  `!close`. Direct Cancel buttons in Confirm / Clone / MergeChoice dialogs also fixed.
- **Modal backdrop swallowed clicks**: an interactive `Order::Middle` Area competed with
  dialog windows for hit-testing; moved to `Order::Background` and made non-interactive.
- **About dialog buried its children**: "Keyboard Shortcuts" / "Settings..." pushed a
  child that About immediately re-pushed over. Now uses the `should_repush` guard.
- **Ops popup "Close" did nothing**: now sets `ops_popup = false`.
- **"Create Patch..." menu item was hardcoded disabled**: wired to `create_patch_working()`.
- **Shortcut conflict indicators**: keymap lists now show ✅ when a binding is unique and
  ❌ with the conflicting action name when it collides; conflict detection shared and
  normalized (case / Cmd=Ctrl) in core settings. KeyRecorder uses the same helper.
- Conflict translations added; regression tests for dialog-stack and cancel guards.

### Verification
- 42 tests pass; 6 target cross-checks pass; real GUI screenshot confirms ✅ markers.

## 0.1.10 — IDEA-index / UX polish round

Guided by IDEA Git's core advantages (VCS change index + consistent visual affordances):

- **VCS change index**: working-tree diffs are now cached with a cheap file signature
  (mtime + size). Refresh keeps diffs for unchanged files warm and invalidates only
  edited files; historical revision diffs stay immutable. Reduces repeated `git diff`
  process spawns while preserving correctness.
- **IDEA-style status bar**: background refresh spinner ("Refreshing..."), in-progress
  operation state (merge/rebase/cherry-pick/revert), and indexed change/conflict count.
- **Commit list status badges**: right-aligned M/A/D/R/U/! status letters with matching
  status colors, path elision to preserve the badge, and removal of a dead color branch.
- **Translated tool stripe**: all tool-window labels now respect the selected language.
- **Repo name elision**: long repository names no longer push the Git/View/Help menus off-screen.
- **Splitter robustness**: commit and log panes scale their minimum sizes on short
  windows instead of crossing clamp bounds (which collapsed the changes list to ~13px).

Verification: 42 tests pass, 6 target cross-checks pass, real GUI screenshot confirms
the change badges, status bar count, and full change row.

## 0.1.10 — Visual redesign & theme studio

Redesigned settings and About dialogs from a senior product/UI perspective (motty / IDEA inspired):

- **Two-pane Settings**: left icon navigation rail, right scrollable content area,
  explicit frame with rounded corners and soft shadow, Cancel + OK footer.
- **Theme studio**: 9 curated presets (IDEA Dark/Light, Midnight Ocean, Everforest,
  Solarized, Monokai, Dracula, Nord, Solarized Light) with live color swatch cards;
  RGB color pickers + hex inputs for accent/background/panel/text/button/border;
  optional background image (PNG/JPG/WebP) with adjustable opacity, cached texture.
- **About dialog**: version, Apache-2.0, GitHub repository / Releases / Changelog
  links, bundled recent-changes list, Shortcuts / Settings buttons, Cancel + OK.
- **Root cause fix for white/mismatched dialogs**: all `egui::Window` instances now
  set an explicit `Frame` from the active palette instead of relying on egui's
  default window frame, eliminating the light-dialog-over-dark-UI bug.
- **All normal dialogs have Cancel + top-right X**; About uses a fixed-size window
  so its footer is never clipped.

Verification: 42 tests pass, 6 target cross-checks pass, real GUI screenshots of
Settings and About verified (`docs/screenshots/verify-round2/`).

## 0.1.10 — Full-screen visual QA & layout fixes

Audited all 18 screens/dialogs with real GUI screenshots and fixed every blocking defect:

- **Root cause of broken windows/cross-panel bleed**: `ui.new_child(UiBuilder::max_rect(screen_rect))`
  mixes screen and parent-local coordinates. Rewrote History, Blame, Commit message pane,
  and Settings with native egui layout (`ScrollArea`, `ui.columns`, explicit child rects
  clipped to their own bounds). History and Blame now stay strictly inside their frames.
- **Settings**: narrow nav rail + wide content area, 3x3 theme preset grid (no clipped cards),
  visible background-image `Browse...` button (fixed-width TextEdit + button), Cancel + OK
  pinned to footer, no bleed-through.
- **Commit panel**: single "Commit Message" header, non-overlapping "Reanalyze" button,
  full commit message editor, visible Commit / Commit and Push buttons, M/A/D/R/U/! badges.
- **Log**: commit details no longer clipped by the preview divider.
- **Stashes**: always-visible "Stash Changes..." primary action even when empty.
- **Tags / Remotes / Stashes / History / Blame**: consistent explicit frames, rounded corners,
  soft shadows, centered anchors, `.collapsible(false)` to remove the stray ▼ arrow, and
  explicit Close buttons.
- **Bottom dock minimum height** raised to 360px so the commit/log panels always fit.
- **Modal backdrop** non-interactive at Middle order: dims the background without swallowing clicks.

42 tests pass, 6 target cross-checks pass, real screenshots in `docs/screenshots/audit-all/`.

## 0.1.10 — Click hit-testing fix + headless click tests

Root cause of "nav buttons painted correctly but do nothing": the settings nav
used `new_child(UiBuilder::max_rect(screen_rect))` with `set_clip_rect`, which
separated painted coordinates from egui's hit-test response rect. Rewrote the
nav with native `ui.horizontal` + `ui.vertical` + `allocate_exact_size(..., Sense::click())`
so painting and hit-testing share the exact same rect.

Added headless egui click tests (`Context::run` with real `RawInput` pointer events)
verifying that:
- clicking the "Git" nav item switches the active settings category
- clicking OK/Cancel closes the settings dialog

Settings window sized to 860x560 so theme presets, RGB colors, background image
upload and the footer are all visible; 44 tests pass, 6 target cross-checks pass.

## 0.1.10 — Three-role review: code / product / UI acceptance

Full code review, product acceptance and UI acceptance performed; all confirmed
BLOCKER/MAJOR defects fixed:

### UI / clickability
- Theme preset cards: uniform 56px height, real `Sense::click()` hit rects,
  preset button color applied, `StrokeKind::Inside`, contrast-aware `on_accent`.
- Settings body: explicit full-height container so RGB/Background sections are
  visible, no giant void, Cancel + OK pinned to footer.
- Removed `.constrain(false)` from fixed-size windows so buttons stay on-screen.
- Conflicts window now has a real title-bar X.
- Previous/Next Change buttons in diff viewer now actually write `app.diff.jump`.
- GoToHash dialog gained a Cancel button; popup stacking and branch selection
  state cleared when opening dialogs / switching repos.
- `scroll_to_rect` drift fixed in log/diff/merge; `segmented()` uses stable IDs.

### Correctness / safety
- Removed `panic = "abort"` so `catch_unwind` job guards actually work in release.
- VCS diff index signature now includes `.git/index` mtime so staged/unstaged
  diffs invalidate on `git add`/`reset`/`commit`.
- `Ctrl+K` focuses the commit message editor; Git "Check" uses the pending path.
- Merge editor counts custom line-edits as resolved; branch Actions uses
  `default_remote()`; background image doesn't cache failed decodes.

### Verification
- 45 tests pass, including 3 headless egui `RawInput` pointer-click tests
  (settings nav, OK/Cancel, theme preset cards).
- 6 target cross-checks pass; real GUI screenshots verified.

## 0.1.10 — Full i18n, Changelists, settings wiring & UI polish

Completed all remaining product-acceptance gaps:

- **Complete 10-language translation**: replaced the 45-row `CORE` fallback with
  a full 610-key × 8-locale `FULL` table (zh-TW, ja, ko, fr, de, ru, es, pt),
  `all_languages_cover_every_key` (non-empty, placeholder parity, no English
  fallback for prose in CJK/Cyrillic).
- **Changelists end-to-end**: active changelist selector, New Changelist, Rename,
  Delete, Move to Default / Move to Changelist / New Changelist in file context
  menu; persisted and applied to the Commit changes list.
- **Settings wiring**: `staging_area` toggle in Commit settings, `favorite_branches`
  pinning + Favorite/Remove Favorite in the Branches popup, `custom_actions` runnable
  from Find Action and from Settings → Hooks & Actions.
- **UI**: top menu bar icons (Git / View / Help), uniform 3x3 theme preset cards,
  compact settings footer, changelist bar aligned above the changes list.

46 tests pass (including 3 real pointer-click tests and full i18n coverage),
6 target cross-checks pass, real GUI screenshots in `docs/screenshots/audit-all/`.

## 0.1.10 — Vector icons & native-feel Settings layout

- Replaced Unicode glyph icons in the Settings nav (which rendered as missing-glyph
  boxes on some systems) with the app's painter-drawn vector `Icon` set.
- Settings window uses `.title_bar(false)` with a custom full-width header + X,
  exact screen-space two-pane layout (nav rail + content card + footer), and
  `.fixed_pos` centering. No empty footer void, no stray collapse dot.
- Top menu bar (Git / View / Help) uses vector icons with non-overlapping labels.
- Replaced slow brute-force grid-sweep click tests with exact rect-based tests
  (0.19s for all 3 real pointer-click tests).
- Fixed test-order dependence on process-global i18n language (CI Linux failure).

46 tests pass, 6 target cross-checks pass.
