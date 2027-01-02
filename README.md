<p align="center">
  <img src="assets/logo.svg" width="96" alt="GitLoom">
</p>

<h1 align="center">GitLoom</h1>

<p align="center">A keyboard-first desktop Git client, shaped by IntelliJ IDEA's tool windows and Zed's calm, minimal workbench.</p>

<p align="center">
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <img alt="license" src="https://img.shields.io/badge/license-Apache--2.0-blue.svg">
  <img alt="language" src="https://img.shields.io/badge/Rust-GPUI%200.3-orange.svg">
  <a href="https://github.com/yiqiui/gitloom/releases/latest"><img alt="release" src="https://img.shields.io/github/v/release/yiqiui/gitloom"></a>
  <a href="https://github.com/yiqiui/gitloom/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/yiqiui/gitloom/actions/workflows/ci.yml/badge.svg"></a>
</p>

---

![GitLoom demo — commit graph, side-by-side diff with the code minimap, inline blame, commit actions and the Open Repository dialog](docs/screenshots/demo.gif)

## What it is

GitLoom is a standalone desktop Git client. Its workspace borrows the tool-window layout, dense object lists and detail panes of **IntelliJ IDEA's New UI**, while the quiet hierarchy and keyboard-first feel follow **Zed**.

The interface is built with Rust, GPUI 0.3 and gpui-kit 1.1. All Git work lives in the `gitloom-core` crate, which drives the local `git` CLI on background threads. The repository ships both the `gitloom` desktop application and the reusable `gitloom-core` crate.

## Download

Latest release: **0.3.3** — [GitLoom Releases](https://github.com/yiqiui/gitloom/releases/latest).

| Platform | Architecture | Package |
| --- | --- | --- |
| Windows | x64 | `gitloom-windows-x64.zip` |
| Windows | ARM64 | `gitloom-windows-arm64.zip` |
| macOS | Intel | `gitloom-macos-x64.tar.gz` |
| macOS | Apple Silicon | `gitloom-macos-arm64.tar.gz` |
| Linux | x64 | `gitloom-linux-x64.tar.gz` |
| Linux | ARM64 | `gitloom-linux-arm64.tar.gz` |
| Windows | x64 (installer) | `gitloom-windows-setup.exe` |

Every archive and installer has a matching `.sha256` checksum. On Windows either unzip and run
`gitloom.exe`, or use the installer: it installs for the current user, lets you choose any
writable folder, needs no administrator rights and can add Start menu and optional desktop
shortcuts. On macOS and Linux extract the archive, then run
`chmod +x gitloom && ./gitloom`. Release binaries are not code-signed or notarized, so the OS
may warn about an unknown publisher. See
[docs/releases/v0.3.3.md](docs/releases/v0.3.3.md) for the bilingual release notes.

## Features

- **Changes and commits** — stage/unstage one file, one hunk, one line or everything, and discard at file, hunk or line level; unified or side-by-side diff with syntax highlighting, fragment highlighting inside replaced lines, large-diff protection and a code minimap along the right edge that scrolls on click and shows a hover preview of the code under the pointer; select a diff line to see inline blame (author, time and commit summary); commit or amend, commit and push, sign-off, GPG signing, changelists; a conflict review surface compares local, incoming and base versions and can accept one side, keep both, or edit and apply the merged result. A magic-wand button next to the commit message generates a Conventional Commits subject from the staged diff offline, or from an OpenAI-compatible endpoint configured in Settings → Commit, and an AI split-commit assistant can divide staged changes into several well-scoped commits.
- **History and refs** — commit log with filters, paging, a colored commit graph with merge connectors, and an All branches / HEAD scope toggle; right-click a selected commit to copy its hash or subject, reword, drop, cherry-pick, revert, reset, check out, create a branch or tag there, or open interactive rebase; create, check out, merge (with option dialog), rebase onto, rename and delete remote branches, and favorite branches; tags; stashes (apply/pop/drop); worktrees; remotes; submodules (clone/update option dialogs); a reflog viewer with undo-last-commit (soft reset, safe on root commits); compare any two revisions or commits; and a Pull Requests workbench (list, detail and comments, create PR, checkout branch, open in browser, CI checks, reviews and merge via local `gh` / `glab` CLI).
- **Git LFS** — a dedicated LFS page listing patterns and tracked file status with quick-add chips, plus pull / fetch / prune actions and `git lfs track` / `install` management.
- **Local history** — file-level snapshots taken automatically before destructive operations, browsable in a sidebar panel with per-file retention configurable in Settings.
- **Rewrite and trace** — cherry-pick, revert, reword and drop commits; an interactive rebase plan (pick / reword / squash / fixup / drop / edit); line-by-line blame with ignore-whitespace and revision-navigation options; and a file history that follows renames.
- **Synchronization** — fetch, pull, push, sync and Update Project with option dialogs (force, tags, upstream, keep-merges rebase, keep reset modes), push up to a selected commit, a merge/rebase update policy and Continue / Skip / Abort controls during in-progress merges and rebases; a background auto-fetch keeps the log fresh.
- **Workbench** — Find Action, editable keymap with conflict indicators, command output console, completion inputs, commit message history, pre/post-commit hooks and custom actions written as `name = command`; IntelliJ-style Open Repository and Clone Repository dialogs with recent repositories, a native folder picker and a live clone-destination preview; external editor and terminal launch (Windows Terminal is preferred when installed); the merged single-row title bar and menu bar hover-switch like IDEA, and `Esc` closes menus, dropdowns and dialogs.
- **Updates and device information** — Settings → Updates offers GitHub Releases or a GitHub mirror feed, optional startup checks, a manual check, recent release notes and a link to the release page. About shows the current repository, version, operating system, computer name, architecture and memory.
- **Appearance** — 12 built-in light and dark palettes plus six editable color roles, background image with transparency, an installed font family and 14 sizes from 10 to 28 px for the interface and diff viewer — both picked from IDEA-style anchored dropdowns (the family list is searchable, previews each font in its own face, and marks the current choice), system-locale language detection and ten selectable UI languages laid out on an equal-width grid. The app icon uses a deep slate-blue rounded tile with a blue main line and a coral-orange branch arc forming a clean two-line Git junction; the navigation rail uses restrained monochrome line icons in the spirit of IDEA, Zed and macOS, reserving color for selection and semantic states, while changed/commit file lists carry 11 colored file-type glyphs. Only output produced by `git` itself follows Git's locale.

## Screenshots

<table>
  <tr>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/commit-graph.png"><img src="docs/screenshots/thumbs/v0.3.3/commit-graph.png" alt="Colored commit graph with the All branches and HEAD scope toggle"></a><br><sub>Colored commit graph · All branches / HEAD scope</sub></td>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/commit-diff-minimap.png"><img src="docs/screenshots/thumbs/v0.3.3/commit-diff-minimap.png" alt="Commit details with side-by-side diff and the code minimap"></a><br><sub>Commit details, side-by-side diff and the code minimap</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/open-repository.png"><img src="docs/screenshots/thumbs/v0.3.3/open-repository.png" alt="Open Repository dialog with a directory field, folder picker and recent repositories"></a><br><sub>Open Repository · recent repositories and folder picker</sub></td>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/clone-repository.png"><img src="docs/screenshots/thumbs/v0.3.3/clone-repository.png" alt="Clone Repository dialog with URL, parent directory and destination preview"></a><br><sub>Clone Repository · URL, parent directory and destination preview</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/commit-diff-inline-blame.png"><img src="docs/screenshots/thumbs/v0.3.3/commit-diff-inline-blame.png" alt="Commit details, diff and inline blame"></a><br><sub>Commit details, diff and inline blame</sub></td>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/file-icons.png"><img src="docs/screenshots/thumbs/v0.3.3/file-icons.png" alt="Changed files with colored file type icons"></a><br><sub>Changed files with colored file-type icons</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/commit-actions.png"><img src="docs/screenshots/thumbs/v0.3.3/commit-actions.png" alt="Commit context menu and shortcuts"></a><br><sub>Commit context menu and shortcuts</sub></td>
    <td align="center" width="50%"><a href="docs/screenshots/v0.3.3/pull-requests.png"><img src="docs/screenshots/thumbs/v0.3.3/pull-requests.png" alt="Pull Request workbench with the New Pull Request form; the list needs a logged-in GitHub CLI"></a><br><sub>Pull Request workbench · needs GitHub CLI login</sub></td>
  </tr>
</table>

Click a thumbnail to open the full-size screenshot.

## Run

You need Git on `PATH` (or set its executable in Settings → Git), a **nightly** Rust toolchain with Cargo (GPUI 0.3 depends on nightly), and the usual platform build tooling: MSVC Build Tools on Windows, and X11/Wayland and font development packages on Linux (see [.github/workflows/ci.yml](.github/workflows/ci.yml)).

The CI matrix covers six targets on native runners: Windows x64/ARM64, macOS Intel/Apple Silicon and Linux x64/ARM64.

```powershell
git clone https://github.com/yiqiui/gitloom.git
cd gitloom
cargo +nightly run -p gitloom --release
```

You can also build first and then launch the binary:

```powershell
cargo +nightly build -p gitloom --release
.\target\release\gitloom.exe
```

On first launch, open or clone a repository from the welcome page. Set `GITLOOM_REPOS=<repository path>` to open that repository at startup and watch its `.git/index`.

Settings are stored at `~/.gitloom/settings.toml` (`%USERPROFILE%\.gitloom\settings.toml` on Windows). A corrupt file is moved aside as `settings.toml.bak` and defaults are used.

## Default shortcuts

The keymap is editable under Settings → Keymap; conflicting bindings are rejected, and accepted changes take effect immediately.

| Shortcut | Action |
| --- | --- |
| `Ctrl+K` | Open the Commit tab |
| `Ctrl+Enter` | Commit |
| `Ctrl+Shift+Enter` | Commit and push |
| `Ctrl+Shift+K` | Push |
| `Ctrl+P` | Pull |
| `Ctrl+F` | Fetch |
| `Ctrl+T` | Update Project (merge/rebase per update policy) |
| `Ctrl+Alt+Y` | Refresh |
| `Ctrl+D` | Open the diff for the selection (or the first change) |
| `Ctrl+Shift+A` | Find Action |
| `` Alt+` `` | Open the Git menu |
| `Ctrl+Alt+Z` | Discard the selected change |

With a commit selected: `F2` reword, `Ctrl+Alt+P` cherry-pick, `Ctrl+Alt+U` revert, `Ctrl+Alt+D` drop, `Ctrl+Alt+R` open the interactive rebase plan; `Ctrl+Alt+S` / `M` / `H` reset soft / mixed / hard, `Ctrl+Alt+O` check out that revision, `Ctrl+Alt+B` / `G` create a branch / tag there, and `Ctrl+Alt+C` / `X` copy the full hash / commit subject.

## Repository layout

```text
core/       gitloom-core: models, Git CLI service, graph layout, diff/highlight, settings, i18n
app/        gitloom: GPUI desktop app (main / state / app_view / settings_ui / icon_art)
assets/     Application and README artwork
docs/       Design notes and historical material
.github/    CI and release workflows
```

`gitloom-core` never depends on a GUI library; `app` owns GPUI rendering, window state and dispatching user actions into the core.

## Development checks

```powershell
# Type check (the app requires nightly)
cargo +nightly check -p gitloom --offline

# core unit tests
cargo +nightly test -p gitloom-core --lib --offline

# Real Git end-to-end tests (serial execution on Windows avoids handle contention)
cargo +nightly test -p gitloom-core --test repo -- --test-threads=1

# Full workspace test suite
cargo +nightly test --workspace --offline --no-fail-fast

# Optional Windows installer (Inno Setup 6 -> dist/gitloom-windows-setup.exe and .sha256)
./scripts/build-windows-installer.ps1 -ExePath target/release/gitloom.exe
```

UI-redesign acceptance notes are in [docs/plans/ui-redesign-and-scan-fixes.md](docs/plans/ui-redesign-and-scan-fixes.md); icons, inline blame, review, installation and cross-platform work are recorded in [docs/plans/product-polish-v3.md](docs/plans/product-polish-v3.md) and [docs/plans/product-polish-v4.md](docs/plans/product-polish-v4.md).

## Other notes

- Pull request listing/detail/checkout/create/comment actions rely on an installed and authenticated `gh` (or `glab`) CLI on the local machine.
- GitLoom embeds no Git implementation. Authentication, SSH and proxy behavior come from the local `git` configuration.

## License

Apache-2.0. See [LICENSE](LICENSE).
