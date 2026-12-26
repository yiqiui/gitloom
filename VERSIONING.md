# Versioning & Release Rules

GitLoom follows a conservative, user-visible SemVer-like scheme suited to a desktop
application before 1.0. It is inspired by Rust/Cargo SemVer, Keep a Changelog and
Conventional Commits.

## 1. Version format

`MAJOR.MINOR.PATCH` — for example `0.1.10`.

Before `1.0.0`:

- **PATCH** (`0.1.9 → 0.1.10`): bug fixes, small feature additions, internal refactors,
  UI polish, CI/documentation changes. No migration needed.
- **MINOR** (`0.1.10 → 0.2.0`): new user-visible feature areas, new Git operations,
  changes to persisted settings or UI layout that users may notice.
- **MAJOR** (`0.1.10 → 1.0.0`): stable public UI/CLI/config contract, or any breaking
  change to repository/session behaviour.

After `1.0.0`, standard SemVer applies: MAJOR for breaking changes, MINOR for
backward-compatible features, PATCH for backward-compatible fixes.

## 2. Commit message convention

Use Conventional Commits in English or Chinese:

- `feat: ...` — new user-visible feature (usually MINOR before 1.0)
- `fix: ...` — bug fix (PATCH)
- `perf: ...` — performance improvement (PATCH)
- `refactor: ...` — internal change with no behaviour change (PATCH)
- `docs: ...`, `ci: ...`, `chore: ...`, `test: ...` — tooling/docs (PATCH or no release)
- `BREAKING CHANGE: ...` in the commit body — MAJOR

Examples already used in this repo: `CI: use macos-latest ...`, `GitLoom: IDEA-style ...`.

## 3. Release checklist

1. Update `version.workspace` in `Cargo.toml`; `cargo check` refreshes `Cargo.lock`.
2. Add a dated section to `CHANGELOG.md` with Added / Changed / Fixed / Removed.
3. Run and pass locally: `cargo build -q`, `cargo test -q`, `cargo build --release -q`.
4. Push to `main`; GitHub Actions CI must pass all 6 platform targets:
   Windows x64/ARM64, macOS x64/ARM64, Linux x64/ARM64.
5. Tag `vX.Y.Z` and push the tag. The `release` workflow tests and builds all six
   targets, packages the six archives plus the Windows x64 setup program, and
   uploads them as release artifacts.
6. Write bilingual release notes to `docs/releases/vX.Y.Z.md` (Chinese + English)
   and commit it **before** tagging. The publish job uses that file as the GitHub
   Release body and marks the release as `--latest`.

## 4. Platforms and artifacts

| Target | Artifact |
| --- | --- |
| `x86_64-pc-windows-msvc` | `gitloom-windows-x64.zip` |
| `aarch64-pc-windows-msvc` | `gitloom-windows-arm64.zip` |
| `x86_64-apple-darwin` | `gitloom-macos-x64.tar.gz` |
| `aarch64-apple-darwin` | `gitloom-macos-arm64.tar.gz` |
| `x86_64-unknown-linux-gnu` | `gitloom-linux-x64.tar.gz` |
| `aarch64-unknown-linux-gnu` | `gitloom-linux-arm64.tar.gz` |
| `x86_64-pc-windows-msvc` | `gitloom-windows-setup.exe` (additional installer) |

Release profile is optimised for size and low overhead: `opt-level = 3`, fat LTO,
one codegen unit, `strip = "symbols"`.

Each archive and installer is published with a matching `.sha256` checksum. Release notes are
bilingual (Chinese and English) and live in `docs/releases/v<version>.md`; the publish
job reads that file for the GitHub Release body. The Windows installer reads its version from
the Cargo workspace and offers a user-selectable install directory.

## 5. Licence

Apache-2.0. Every release keeps the `LICENSE` file and the licence badge in README.
