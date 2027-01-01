//! The single place that knows which git command implements which feature.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::diff::{self, FileDiff};
use crate::error::{Error, Result};
use crate::local_history::{self, LocalHistoryEntry};
use crate::model::*;
use crate::parser;

/// Builds a fixed-length `[String; N]` argument array. Borrow-only call
/// sites (`&args![...]`) coerce to `&[String]` for free, which is the
/// dominant shape (~130 of 177) and avoids a heap allocation per call.
/// Sites that grow the list at runtime use [`args_v!`] instead.
macro_rules! args {
    ($($x:expr),* $(,)?) => { [$($x.to_string()),*] };
}

/// Builds a growable `Vec<String>` argument list for call sites that
/// push/extend after construction or need one type across match arms.
macro_rules! args_v {
    ($($x:expr),* $(,)?) => { vec![$($x.to_string()),*] };
}

/// Hash of git's empty tree, used to diff the root commit.
pub const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// A command that opens and closes an editor without changing anything.
///
/// Git invokes an editor whenever it needs a commit message (`commit
/// --amend`, `rebase --continue`, …). GitLoom always supplies the message
/// itself, so the editor only has to leave the file untouched.
///
/// The editor is a tiny script in a scratch directory: a PowerShell script on
/// Windows (the native command interpreter is always present and does not
/// depend on the MSYS tools that ship with Git), a shell script elsewhere.
fn noop_editor() -> &'static str {
    static EDITOR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    EDITOR.get_or_init(|| {
        if let Some(dir) = crate::scratch::stable_dir("gitloom-editor") {
            #[cfg(windows)]
            let (file, body) = (dir.join("noop.ps1"), "exit 0\r\n");
            #[cfg(not(windows))]
            let (file, body) = (dir.join("noop.sh"), "#!/bin/sh\nexit 0\n");
            if std::fs::write(&file, body).is_ok() {
                #[cfg(not(windows))]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(
                        &file,
                        std::fs::Permissions::from_mode(0o755),
                    );
                }
                let path = file.to_string_lossy().into_owned();
                #[cfg(windows)]
                {
                    // Git for Windows passes GIT_EDITOR through its bundled
                    // POSIX shell. An unquoted Windows path therefore loses
                    // every backslash (`D:\repo` becomes `D:repo`). Single
                    // quotes keep the whole path literal; an apostrophe is
                    // escaped for the shell only when it actually occurs.
                    let path = path.replace('\'', "'\\''");
                    return format!(
                        "powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File '{path}'"
                    );
                }
                #[cfg(not(windows))]
                return quote_posix_shell(&path);
            }
        }
        // Fall back to the platform shell; both keep the message unchanged.
        if cfg!(windows) {
            "cmd /C exit 0".to_string()
        } else {
            "true".to_string()
        }
    })
}

#[derive(Clone, Debug)]
pub struct GitCliService {
    pub git: String,
    /// Whether to allow git to prompt for HTTPS credentials (off by default for automation).
    pub credential_prompt: bool,
    pub proxy: Option<String>,
    pub ssh_key: Option<String>,
    /// Scratch directory of the interactive rebase that is waiting for a
    /// conflict resolution. It must survive until `--continue` so Git uses the
    /// prepared message editor for the remaining reword/squash steps.
    rebase_editor: std::sync::Arc<std::sync::Mutex<Option<PathBuf>>>,
}

#[derive(Clone, Debug, Default)]
pub struct LogQuery {
    /// Revisions to start from, e.g. `HEAD` or `LogQuery::ALL`.
    pub revs: Vec<String>,
    pub author: Option<String>,
    pub grep: Option<String>,
    /// `--since` / `--until`: a date or git's relative forms ("2 weeks ago").
    pub since: Option<String>,
    pub until: Option<String>,
    /// Only commits touching this path.
    pub path: Option<String>,
    pub limit: usize,
    pub skip: usize,
}

impl LogQuery {
    pub const ALL: [&'static str; 3] = ["--branches", "--remotes", "--tags"];

    pub fn new(revs: &[&str], limit: usize) -> Self {
        LogQuery {
            revs: revs.iter().map(|s| s.to_string()).collect(),
            limit,
            ..LogQuery::default()
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CommitOptions {
    pub message: String,
    pub amend: bool,
    pub signoff: bool,
    pub no_verify: bool,
    /// `(name, email)` to override the author.
    pub author: Option<(String, String)>,
    /// Selected paths.
    pub paths: Vec<String>,
    /// Stage the selected paths first and commit only them, instead of committing the index.
    pub stage_and_only: bool,
    /// Sign the commit with the configured GPG/SSH key (`-S`).
    pub gpg_sign: bool,
    /// Optional key id or public key path passed to `-S<key>`.
    pub signing_key: Option<String>,
    /// Signing format (`gpg` or `ssh`).
    pub signing_format: Option<String>,
    /// Optional hooks executed in the same background job as the commit.
    pub pre_hook: Option<String>,
    pub post_hook: Option<String>,
}

/// What a hunk (or the selected lines inside it) should do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeAction {
    Stage,
    Unstage,
    Discard,
}

/// Options of IDEA's merge dialog.
#[derive(Clone, Debug, Default)]
pub struct MergeOptions {
    /// Only allow a fast-forward; reject when a merge commit would be needed.
    pub ff_only: bool,
    pub no_ff: bool,
    pub squash: bool,
    pub no_commit: bool,
    pub message: Option<String>,
    /// Merge strategy (`-s`), e.g. `ours`, `theirs`, `recursive`, `ort`.
    pub strategy: Option<String>,
    /// Strategy-specific option (`-X`), e.g. `ours`, `theirs`, `patience`.
    pub strategy_option: Option<String>,
}

/// Options of the Push dialog. The default (all false, no remote) is the
/// plain `git push` that pushes the current branch to its upstream.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PushOptions {
    /// Push to this remote. `None` uses the branch's configured upstream.
    pub remote: Option<String>,
    pub set_upstream: bool,
    pub force_with_lease: bool,
    /// Show what would be pushed without changing anything (`--dry-run`).
    pub dry_run: bool,
    /// Push every local tag (`--tags`).
    pub tags: bool,
}

/// Options of the Pull dialog.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PullOptions {
    pub rebase: bool,
    /// Stash local changes and restore them after the pull (`--autostash`).
    pub autostash: bool,
    /// Refuse to create a merge commit (`--ff-only`).
    pub ff_only: bool,
}

/// One line of an interactive rebase todo list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RebaseAction {
    Pick,
    Reword,
    Squash,
    Fixup,
    Drop,
    Edit,
    Exec,
    Break,
    Label,
    Autosquash,
}

impl RebaseAction {
    pub fn verb(self) -> &'static str {
        match self {
            RebaseAction::Pick => "pick",
            RebaseAction::Reword => "reword",
            RebaseAction::Squash => "squash",
            RebaseAction::Fixup => "fixup",
            RebaseAction::Drop => "drop",
            RebaseAction::Edit => "edit",
            RebaseAction::Exec => "exec",
            RebaseAction::Break => "break",
            RebaseAction::Label => "label",
            RebaseAction::Autosquash => "autosquash",
        }
    }
}

#[derive(Clone, Debug)]
pub struct RebaseStep {
    pub hash: String,
    pub action: RebaseAction,
    /// Replacement or combined message; `None` keeps what git would use.
    pub message: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReflogEntry {
    pub hash: String,
    pub selector: String,
    pub subject: String,
    pub time: i64,
}

/// Options for `git blame`, shared by the Blame view and its "previous
/// revision" action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlameOptions {
    /// `-w`: ignore whitespace changes when attributing lines.
    pub ignore_whitespace: bool,
    /// `--ignore-revs-file <file>`: revisions listed in this file are skipped.
    pub ignore_revs_file: Option<String>,
}

/// The exact `git blame` invocation for a path, revision and option set.
pub fn blame_args(path: &str, rev: Option<&str>, options: &BlameOptions) -> Vec<String> {
    let mut a = args_v!["blame", "--porcelain"];
    if options.ignore_whitespace {
        a.push("-w".into());
    }
    if let Some(file) = options
        .ignore_revs_file
        .as_deref()
        .map(str::trim)
        .filter(|f| !f.is_empty())
    {
        a.push("--ignore-revs-file".into());
        a.push(file.to_string());
    }
    if let Some(r) = rev {
        a.push(r.to_string());
    }
    a.push("--".into());
    a.push(path.to_string());
    a
}

/// The exact `git push` invocation for the Push dialog's option set. A remote
/// is paired with the branch name so that an upstream can be set; without a
/// remote the current branch pushes to whatever upstream Git has configured.
pub fn push_args(branch: &str, o: &PushOptions) -> Vec<String> {
    let mut a = vec!["push".to_string()];
    if o.force_with_lease {
        a.push("--force-with-lease".into());
    }
    if o.set_upstream {
        a.push("--set-upstream".into());
    }
    if o.dry_run {
        a.push("--dry-run".into());
    }
    if o.tags {
        a.push("--tags".into());
    }
    if let Some(remote) = o.remote.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        a.push(remote.to_string());
        if !branch.trim().is_empty() {
            a.push(branch.trim().to_string());
        }
    }
    a
}

/// The exact `git pull` invocation for the Pull dialog's option set.
pub fn pull_args(o: &PullOptions) -> Vec<String> {
    let mut a = vec!["pull".to_string()];
    a.push(if o.rebase { "--rebase" } else { "--no-rebase" }.into());
    if o.autostash {
        a.push("--autostash".into());
    }
    if o.ff_only {
        a.push("--ff-only".into());
    }
    a
}

impl ReflogEntry {
    pub fn short(&self) -> &str {
        self.hash.get(..9).unwrap_or(&self.hash)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Submodule {
    pub path: String,
    pub sha: String,
    /// ' ' in sync, '+' at another commit, '-' not initialized, 'U' conflicts.
    pub state: char,
    pub describe: String,
}

/// Options of the Submodule Update dialog (`git submodule update`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubmoduleUpdateOptions {
    /// `--init`: register submodules that are not yet initialized.
    pub init: bool,
    /// `--remote`: use the latest commit of the submodule's remote branch
    /// instead of the commit recorded in the superproject.
    pub remote: bool,
    /// `--recursive`: update nested submodules as well.
    pub recursive: bool,
    /// `--force`: throw away local changes in the submodule.
    pub force: bool,
    /// `--depth N`: shallow fetch depth for the submodule.
    pub depth: Option<String>,
}

/// The exact `git submodule update` invocation for the chosen options and
/// paths. Empty `paths` means every submodule.
pub fn submodule_update_args(paths: &[String], o: &SubmoduleUpdateOptions) -> Vec<String> {
    let mut a: Vec<String> = vec!["submodule".into(), "update".into()];
    if o.init {
        a.push("--init".into());
    }
    if o.remote {
        a.push("--remote".into());
    }
    if o.recursive {
        a.push("--recursive".into());
    }
    if o.force {
        a.push("--force".into());
    }
    if let Some(depth) = o.depth.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        a.push("--depth".into());
        a.push(depth.to_string());
    }
    if !paths.is_empty() {
        a.push("--".into());
        a.extend(paths.iter().cloned());
    }
    a
}

/// Parses `git reflog --format=%H%x1f%gd%x1f%ct%x1f%gs`.
pub fn parse_reflog(text: &str) -> Vec<ReflogEntry> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.splitn(4, '\u{1f}');
            let hash = it.next()?.trim().to_string();
            let selector = it.next()?.to_string();
            let time = it.next()?.parse().unwrap_or(0);
            let subject = it.next().unwrap_or("").to_string();
            (!hash.is_empty()).then_some(ReflogEntry {
                hash,
                selector,
                subject,
                time,
            })
        })
        .collect()
}

/// Parses `git submodule status`.
pub fn parse_submodules(text: &str) -> Vec<Submodule> {
    text.lines()
        .filter_map(|l| {
            let state = l.chars().next()?;
            if !matches!(state, ' ' | '+' | '-' | 'U') {
                return None;
            }
            let rest = &l[1..];
            let mut parts = rest.splitn(2, ' ');
            let sha = parts.next()?.trim().to_string();
            let rest = parts.next().unwrap_or("").trim_end();
            let (path, describe) = match rest.rfind(" (") {
                Some(i) if rest.ends_with(')') => {
                    (rest[..i].to_string(), rest[i + 2..rest.len() - 1].to_string())
                }
                _ => (rest.to_string(), String::new()),
            };
            (!path.is_empty()).then_some(Submodule {
                path,
                sha,
                state,
                describe,
            })
        })
        .collect()
}

/// One branch in a stack. The parent comes from the `branch.<name>.gitloomParent`
/// config key, which GitLoom writes when a stacked branch is created.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StackBranch {
    pub name: String,
    pub parent: Option<String>,
    /// Subject line of the branch tip, used as the row subtitle.
    pub subject: String,
    /// True for the checked-out branch (always the last entry of a stack).
    pub is_current: bool,
}

/// One file registered with Git LFS, as reported by `git lfs ls-files --long --size`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LfsFile {
    pub path: String,
    pub oid: String,
    /// True when the working tree holds the real content instead of the pointer.
    pub downloaded: bool,
    /// Human-readable size as reported by git-lfs (e.g. "10 B").
    pub size: String,
}

/// A snapshot of the repository's Git LFS state for the LFS page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LfsStatus {
    /// Version line of the installed git-lfs; `None` when the lfs subcommand is missing.
    pub version: Option<String>,
    /// Patterns that set `filter=lfs` in tracked `.gitattributes` files.
    pub patterns: Vec<String>,
    pub files: Vec<LfsFile>,
}

/// Parses `git lfs ls-files --long --size` lines: `<oid> <*|-> <path> (<size>)`.
pub fn parse_lfs_files(text: &str) -> Vec<LfsFile> {
    text.lines()
        .filter_map(|raw| {
            let line = raw.trim_end();
            if line.is_empty() {
                return None;
            }
            let (head, size) = match line.rfind(" (") {
                Some(i) if line.ends_with(')') => (&line[..i], line[i + 2..line.len() - 1].to_string()),
                _ => (line, String::new()),
            };
            let mut parts = head.splitn(3, ' ');
            let oid = parts.next().unwrap_or("").to_string();
            let mark = parts.next().unwrap_or("");
            let path = parts.next().unwrap_or("").to_string();
            if oid.is_empty() || path.is_empty() {
                return None;
            }
            Some(LfsFile {
                path,
                oid,
                downloaded: mark == "*",
                size,
            })
        })
        .collect()
}

/// Extracts patterns that set `filter=lfs` from a `.gitattributes` file.
pub fn parse_lfs_patterns(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // A pattern may be quoted when it contains spaces: "my file.bin" filter=lfs.
        let (pattern, rest) = if let Some(after) = line.strip_prefix('"') {
            match after.find('"') {
                Some(end) => (after[..end].to_string(), &after[end + 1..]),
                None => continue,
            }
        } else {
            match line.split_once(char::is_whitespace) {
                Some((p, rest)) => (p.to_string(), rest),
                None => continue,
            }
        };
        if rest.split_whitespace().any(|a| a == "filter=lfs") {
            out.push(pattern);
        }
    }
    out
}

/// The three index stages of a conflicted file.
#[derive(Clone, Debug)]
pub struct ThreeWay {
    pub ours: Vec<u8>,
    pub base: Option<Vec<u8>>,
    pub theirs: Vec<u8>,
    pub binary: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Continue,
    Skip,
    Abort,
}

struct Raw {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    code: i32,
}

fn decode(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Reads git commands. Split from the write operations so the read side can be replaced later.
pub trait RepoService: Send + Sync {
    fn status(&self, repo: &Repo) -> Result<RepoStatus>;
    fn branches(&self, repo: &Repo) -> Result<BranchInfo>;
    fn remotes(&self, repo: &Repo) -> Result<Vec<Remote>>;
    fn tags(&self, repo: &Repo) -> Result<Vec<Tag>>;
    fn stashes(&self, repo: &Repo) -> Result<Vec<Stash>>;
    fn log(&self, repo: &Repo, q: &LogQuery) -> Result<Vec<Commit>>;
    fn head_commit(&self, repo: &Repo) -> Result<Option<Commit>>;
    fn commit_files(&self, repo: &Repo, hash: &str) -> Result<Vec<FileChange>>;
    /// Files that differ between two revisions (`--name-status`).
    fn diff_names(&self, repo: &Repo, a: &str, b: &str) -> Result<Vec<FileChange>>;
    fn file_diff(&self, repo: &Repo, req: &DiffRequest) -> Result<FileDiff>;
    /// Opens the configured git difftool for one diff target.
    /// Opens the configured external merge tool for one conflicted file.
    fn mergetool(&self, repo: &Repo, path: &str) -> Result<CommandOutput>;
    /// Preview of a patch file (`git apply --stat`).
    fn patch_preview(&self, repo: &Repo, file: &std::path::Path) -> Result<String>;
    fn difftool(&self, repo: &Repo, spec: &DiffSpec) -> Result<CommandOutput>;
    fn show_file_at(&self, repo: &Repo, rev: &str, path: &str) -> Result<String>;
    fn blame(
        &self,
        repo: &Repo,
        path: &str,
        rev: Option<&str>,
        options: &BlameOptions,
    ) -> Result<Vec<BlameLine>>;
    fn history(&self, repo: &Repo, path: &str) -> Result<Vec<HistoryEntry>>;
    fn rev_parse(&self, repo: &Repo, rev: &str) -> Result<String>;
    fn three_way(&self, repo: &Repo, path: &str) -> Result<ThreeWay>;
    fn merge_segments(&self, tw: &ThreeWay) -> Result<(Vec<MergeSegment>, i32)>;
    fn stash_files(&self, repo: &Repo, stash: &Stash) -> Result<Vec<FileChange>>;
    fn run(&self, repo: &Repo, args: &[String]) -> Result<CommandOutput>;
}

impl GitCliService {
    pub fn new(git: impl Into<String>) -> Self {
        GitCliService {
            git: git.into(),
            credential_prompt: false,
            proxy: None,
            ssh_key: None,
            rebase_editor: std::sync::Arc::new(std::sync::Mutex::new(None)),
        }
    }

    pub fn with_credential_prompt(mut self, enabled: bool) -> Self {
        self.credential_prompt = enabled;
        self
    }

    pub fn with_proxy(mut self, proxy: Option<String>) -> Self {
        self.proxy = proxy;
        self
    }

    pub fn with_ssh_key(mut self, key: Option<String>) -> Self {
        self.ssh_key = key;
        self
    }

    fn take_rebase_editor(&self) -> Option<PathBuf> {
        self.rebase_editor
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
    }

    /// Drops the prepared editor once Git has left the rebase state. Keeping
    /// it alive while `rebase-merge`/`rebase-apply` exists is what lets a
    /// conflict resolution continue with the planned messages.
    fn finish_rebase_editor_if_done(&self, repo: &Repo) {
        let in_progress = repo.git_dir.join("rebase-merge").exists()
            || repo.git_dir.join("rebase-apply").exists();
        if !in_progress {
            if let Some(dir) = self.take_rebase_editor() {
                let _ = fs::remove_dir_all(dir);
            }
        }
    }

    fn raw(&self, dir: &Path, args: &[String]) -> Result<Raw> {
        self.raw_with_env(dir, args, &[])
    }

    /// Build a git command with the app's configured environment. Callers that
    /// need bounded output can use the same setup without duplicating it.
    fn configured_command(&self, dir: &Path, args: &[String], envs: &[(&str, &str)]) -> Command {
        let mut cmd = Command::new(&self.git);
        cmd.args(["--literal-pathspecs", "-c", "core.quotepath=false"])
            .args(args)
            .current_dir(dir)
            .stdin(Stdio::null())
            .env("GIT_EDITOR", noop_editor())
            .env("GIT_OPTIONAL_LOCKS", "0");
        if !self.credential_prompt {
            cmd.env("GIT_TERMINAL_PROMPT", "0");
        }
        if let Some(p) = &self.proxy {
            if !p.trim().is_empty() { cmd.arg("-c").arg(format!("http.proxy={}", p.trim())); }
        }
        if let Some(k) = &self.ssh_key {
            if !k.trim().is_empty() {
                // Quote the path so keys under directories with spaces work on every OS.
                let quoted = format!("\"{}\"", k.trim().replace('\\', "/").replace('"', "\\\""));
                cmd.arg("-c").arg(format!("core.sshCommand=ssh -i {quoted}"));
            }
        }
        for (k, v) in envs {
            cmd.env(k, v);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        cmd
    }

    /// Runs git with extra environment variables (editors for interactive rebase, for one).
    fn raw_with_env(&self, dir: &Path, args: &[String], envs: &[(&str, &str)]) -> Result<Raw> {
        let mut cmd = self.configured_command(dir, args, envs);
        let out = cmd
            .output()
            .map_err(|e| Error::Invalid(format!("Cannot start \"{}\": {}", self.git, e)))?;
        Ok(Raw {
            stdout: out.stdout,
            stderr: out.stderr,
            code: out.status.code().unwrap_or(-1),
        })
    }

    fn ok_with_env(
        &self,
        dir: &Path,
        args: &[String],
        envs: &[(&str, &str)],
    ) -> Result<CommandOutput> {
        let r = self.raw_with_env(dir, args, envs)?;
        let out = CommandOutput {
            cmd: format!("{} - git {}", dir.display(), args.join(" ")),
            stdout: decode(&r.stdout),
            stderr: decode(&r.stderr),
            code: r.code,
        };
        if out.code != 0 {
            return Err(Error::Git {
                args: args.join(" "),
                code: out.code,
                stderr: out.stderr,
            });
        }
        Ok(out)
    }

    /// Runs git while keeping at most `max_bytes` of stdout in memory. If the
    /// limit is crossed the child is killed instead of reading a huge diff into
    /// the UI process; stderr is drained on another thread so it cannot block.
    fn raw_limited(&self, dir: &Path, args: &[String], max_bytes: usize) -> Result<(Raw, bool)> {
        use std::io::Read;

        let mut child = self
            .configured_command(dir, args, &[])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error::Invalid(format!("Cannot start \"{}\": {}", self.git, e)))?;
        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::Invalid("Cannot read Git output".into()))?;
        let stderr_thread = child.stderr.take().map(|mut err| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = err.read_to_end(&mut buf);
                buf
            })
        });

        let mut out = Vec::new();
        let mut exceeded = false;
        let mut chunk = [0u8; 64 * 1024];
        loop {
            match stdout.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if out.len().saturating_add(n) > max_bytes {
                        exceeded = true;
                        break;
                    }
                    out.extend_from_slice(&chunk[..n]);
                }
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Error::Invalid(format!(
                        "Cannot read \"{}\" output: {}",
                        self.git, e
                    )));
                }
            }
        }
        if exceeded {
            let _ = child.kill();
        }
        let status = child
            .wait()
            .map_err(|e| Error::Invalid(format!("Cannot wait for \"{}\": {}", self.git, e)))?;
        let stderr = stderr_thread
            .and_then(|thread| thread.join().ok())
            .unwrap_or_default();
        Ok((
            Raw {
                stdout: out,
                stderr,
                code: status.code().unwrap_or(-1),
            },
            exceeded,
        ))
    }

    /// Runs an arbitrary user-configured script/command in the repository directory.
    pub fn run_script(&self, repo: &Repo, command: &str) -> Result<CommandOutput> {
        #[cfg(windows)]
        let mut script = Command::new("cmd");
        #[cfg(windows)]
        {
            script.arg("/C").arg(command)
                .current_dir(&repo.root)
                .env("GIT_TERMINAL_PROMPT", "0");
            use std::os::windows::process::CommandExt;
            // The app is a GUI process: without CREATE_NO_WINDOW every hook
            // and script run pops a console window for its lifetime.
            script.creation_flags(0x0800_0000);
        }
        #[cfg(windows)]
        let out = script
            .output()
            .map_err(|e| Error::Invalid(format!("Cannot run script: {e}")))?;
        #[cfg(not(windows))]
        let out = Command::new("sh")
            .arg("-c").arg(command)
            .current_dir(&repo.root)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .map_err(|e| Error::Invalid(format!("Cannot run script: {e}")))?;
        Ok(CommandOutput {
            cmd: command.to_string(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            code: out.status.code().unwrap_or(-1),
        })
    }

    /// Runs a command in `dir` without checking its exit code.
    pub fn run_in(&self, dir: &Path, args: &[String]) -> Result<CommandOutput> {
        let r = self.raw(dir, args)?;
        Ok(CommandOutput {
            cmd: format!("{} - git {}", dir.display(), args.join(" ")),
            stdout: decode(&r.stdout),
            stderr: decode(&r.stderr),
            code: r.code,
        })
    }

    fn ok(&self, dir: &Path, args: &[String]) -> Result<CommandOutput> {
        let o = self.run_in(dir, args)?;
        if o.code != 0 {
            return Err(Error::Git {
                args: args.join(" "),
                code: o.code,
                stderr: o.stderr,
            });
        }
        Ok(o)
    }

    fn out(&self, dir: &Path, args: &[String]) -> Result<String> {
        Ok(self.ok(dir, args)?.stdout)
    }

    pub fn version(&self) -> Result<String> {
        Ok(self
            .out(Path::new("."), &args!["--version"])?
            .trim()
            .to_string())
    }

    /// Finds the repository containing `dir`.
    pub fn discover(&self, dir: &Path) -> Result<Option<Repo>> {
        if !dir.exists() {
            return Err(Error::NotARepo(dir.display().to_string()));
        }
        let Ok(git_dir) = self.out(dir, &args!["rev-parse", "--absolute-git-dir"]) else {
            return Ok(None);
        };
        let root = self
            .out(dir, &args!["rev-parse", "--show-toplevel"])
            .unwrap_or_else(|_| dir.display().to_string());
        Ok(Some(Repo {
            root: PathBuf::from(root.trim()),
            git_dir: PathBuf::from(git_dir.trim()),
        }))
    }

    pub fn open(&self, dir: &Path) -> Result<Repo> {
        self.discover(dir)?
            .ok_or_else(|| Error::NotARepo(dir.display().to_string()))
    }

    pub fn clone_repo(&self, url: &str, parent: &Path) -> Result<Repo> {
        fs::create_dir_all(parent)?;
        let out = self.run_in(parent, &args!["clone", "--", url])?;
        if out.code != 0 {
            return Err(Error::Git {
                args: format!("clone {url}"),
                code: out.code,
                stderr: out.stderr,
            });
        }
        // git announces the target directory on stderr; fall back to the URL otherwise.
        let name = out
            .stderr
            .lines()
            .find_map(|l| l.strip_prefix("Cloning into '"))
            .and_then(|r| r.split('\'').next())
            .map(str::to_string)
            .or_else(|| {
                url.trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .map(|n| n.trim_end_matches(".git").to_string())
            });
        let dir = name
            .as_deref()
            .map(|n| parent.join(n))
            .unwrap_or_else(|| parent.to_path_buf());
        self.open(&dir)
    }

    fn log_args(q: &LogQuery) -> Vec<String> {
        let mut a = args_v![
            "log",
            "-z",
            "--date-order",
            "--no-color",
            format!("--format={}", parser::LOG_FORMAT),
            format!("--max-count={}", q.limit.max(1)),
        ];
        if q.skip > 0 {
            a.push(format!("--skip={}", q.skip));
        }
        for (flag, value) in [("--author=", &q.author), ("--grep=", &q.grep)] {
            if let Some(v) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                a.push("--regexp-ignore-case".into());
                a.push("--fixed-strings".into());
                a.push(format!("{flag}{v}"));
            }
        }
        for (flag, value) in [("--since=", &q.since), ("--until=", &q.until)] {
            if let Some(v) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                a.push(format!("{flag}{v}"));
            }
        }
        if q.revs.is_empty() {
            a.push("HEAD".into());
        } else {
            a.extend(q.revs.iter().cloned());
        }
        if let Some(p) = q.path.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
            a.push("--".into());
            a.push(p.to_string());
        }
        a
    }

    // ---- write operations -------------------------------------------------

    pub fn commit(&self, repo: &Repo, o: &CommitOptions) -> Result<CommandOutput> {
        // Pre-commit hook runs before the commit and can veto it on a non-zero exit.
        if let Some(hook) = o.pre_hook.as_deref().filter(|s| !s.trim().is_empty()) {
            let out = self.run_script(repo, hook)?;
            if out.code != 0 {
                let detail = if out.stderr.trim().is_empty() {
                    out.stdout.trim()
                } else {
                    out.stderr.trim()
                };
                return Err(Error::Invalid(format!(
                    "Pre-commit hook failed (exit {}): {}",
                    out.code, detail
                )));
            }
        }
        let mut a: Vec<String> = Vec::new();
        if o.gpg_sign {
            if let Some(fmt) = o.signing_format.as_deref().map(str::trim).filter(|f| !f.is_empty() && !f.eq_ignore_ascii_case("gpg")) {
                a.push("-c".into());
                a.push(format!("gpg.format={fmt}"));
            }
        }
        a.extend(args!["commit"]);
        if o.amend {
            a.push("--amend".into());
        }
        if o.signoff {
            a.push("--signoff".into());
        }
        if o.no_verify {
            a.push("--no-verify".into());
        }
        if o.gpg_sign {
            let key = o.signing_key.as_deref().map(str::trim).unwrap_or("");
            a.push(if key.is_empty() { "-S".into() } else { format!("-S{key}") });
        }
        if let Some((name, email)) = &o.author {
            a.push(format!("--author={} <{}>", name.trim(), email.trim()));
        }
        a.push("--message".into());
        a.push(o.message.clone());
        if o.stage_and_only {
            if !o.paths.is_empty() {
                let mut add = args_v!["add", "-A", "--"];
                add.extend(o.paths.iter().cloned());
                self.ok(&repo.root, &add)?;
            }
            a.push("--only".into());
            a.push("--".into());
            a.extend(o.paths.iter().cloned());
        }
        let result = self.ok(&repo.root, &a)?;
        if let Some(hook) = o.post_hook.as_deref().filter(|s| !s.trim().is_empty()) {
            let _ = self.run_script(repo, hook);
        }
        Ok(result)
    }

    /// Splits the HEAD commit into one commit per `(message, files)` group.
    ///
    /// The commit is unwound with `reset --soft <parent>`, the index is reset to the
    /// parent so every changed file shows up as a pending addition, and then each
    /// group's files are staged and committed in order. Requires a clean working
    /// tree: otherwise user changes could not be told apart from the commit's.
    pub fn split_commit(&self, repo: &Repo, groups: &[(String, Vec<String>)]) -> Result<Vec<String>> {
        if groups.is_empty() {
            return Err(Error::Invalid("A split needs at least one commit".to_string()));
        }
        let parent = self.run_in(&repo.root, &args!["rev-parse", "--verify", "--quiet", "HEAD~1"])?;
        if parent.code != 0 {
            return Err(Error::Invalid("Cannot split a root commit".to_string()));
        }
        let parent = parent.stdout.trim().to_string();
        let status = self.out(&repo.root, &args!["status", "--porcelain"])?;
        if !status.trim().is_empty() {
            return Err(Error::Invalid("Commit or stash your changes before splitting a commit".to_string()));
        }
        self.ok(&repo.root, &args!["reset", "--soft", &parent])?;
        self.ok(&repo.root, &args!["reset"])?;
        let mut hashes = Vec::new();
        for (message, files) in groups {
            let mut add = args_v!["add", "-A", "--"];
            add.extend(files.iter().cloned());
            self.ok(&repo.root, &add)?;
            self.ok(&repo.root, &args!["commit", "--no-verify", "-m", message])?;
            let hash = self.out(&repo.root, &args!["rev-parse", "HEAD"])?.trim().to_string();
            hashes.push(hash);
        }
        Ok(hashes)
    }

    /// Discards local changes. Unversioned files are deleted, tracked files restored from HEAD.
    pub fn rollback(
        &self,
        repo: &Repo,
        tracked: &[String],
        untracked: &[String],
    ) -> Result<CommandOutput> {
        let root = &repo.root;
        let mut last = CommandOutput::default();
        if !untracked.is_empty() {
            let mut a = args_v!["clean", "-f", "--"];
            a.extend(untracked.iter().cloned());
            last = self.ok(root, &a)?;
        }
        if !tracked.is_empty() {
            let in_head: Vec<String> = if self
                .out(root, &args!["rev-parse", "--verify", "--quiet", "HEAD"])
                .is_ok()
            {
                let mut a = args_v!["ls-tree", "-r", "--name-only", "-z", "HEAD", "--"];
                a.extend(tracked.iter().cloned());
                self.out(root, &a)?
                    .split('\0')
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            } else {
                Vec::new()
            };
            let rest: Vec<String> = tracked
                .iter()
                .filter(|p| !in_head.contains(p))
                .cloned()
                .collect();
            if !in_head.is_empty() {
                let mut a = args_v!["checkout", "HEAD", "--"];
                a.extend(in_head);
                last = self.ok(root, &a)?;
            }
            if !rest.is_empty() {
                let mut a = args_v!["reset", "-q", "--"];
                a.extend(rest);
                last = self.ok(root, &a)?;
            }
        }
        Ok(last)
    }

    /// Removes untracked files and directories (`git clean -fd`, or `-fdn` for a preview).
    pub fn clean(&self, repo: &Repo, dry_run: bool) -> Result<CommandOutput> {
        let mut a = args_v!["clean", "-fd"];
        if dry_run {
            a.push("-n".into());
        }
        self.ok(&repo.root, &a)
    }

    /// Binary search for a regression: `git bisect <action> [revs...]`.
    pub fn bisect(&self, repo: &Repo, action: &str, revs: &[String]) -> Result<CommandOutput> {
        let mut a = args_v!["bisect"];
        a.push(action.to_string());
        a.extend(revs.iter().cloned());
        self.ok(&repo.root, &a)
    }

    pub fn add(&self, repo: &Repo, paths: &[String]) -> Result<CommandOutput> {
        let mut a = args_v!["add", "-A", "--"];
        a.extend(paths.iter().cloned());
        self.ok(&repo.root, &a)
    }

    pub fn unstage(&self, repo: &Repo, paths: &[String]) -> Result<CommandOutput> {
        let mut a = args_v!["reset", "-q", "--"];
        a.extend(paths.iter().cloned());
        self.ok(&repo.root, &a)
    }

    /// Applies a hunk (or selected lines within it) to the index or the
    /// working tree. Stage reads the index version and writes a new blob for
    /// the hunk's new side; Unstage rewinds the index blob to the old side of a
    /// staged diff; Discard rewrites the working-tree file back to the old
    /// side. Nothing outside the selected hunk is touched.
    pub fn apply_hunk_change(
        &self,
        repo: &Repo,
        req: &DiffRequest,
        hunk_index: usize,
        lines: Option<&[bool]>,
        action: ChangeAction,
    ) -> Result<CommandOutput> {
        let (path, staged) = match &req.spec {
            DiffSpec::Work { path, staged } => (path.as_str(), *staged),
            // A new file is staged from its untracked preview; discarding
            // selected lines removes them from the file on disk.
            DiffSpec::Untracked { path } => (path.as_str(), false),
            _ => {
                return Err(Error::Invalid(
                    "Hunk actions are available for working-tree, staged and untracked changes only"
                        .into(),
                ));
            }
        };
        let before = self.file_diff(repo, req)?;
        let hunk = before
            .hunks
            .get(hunk_index)
            .ok_or_else(|| Error::Invalid("This hunk no longer exists — refresh the diff".into()))?;
        if hunk.lines.iter().all(|l| l.kind == diff::LineKind::Context) {
            return Err(Error::Invalid("This hunk has no changed lines".into()));
        }
        let full = repo.root.join(path);
        match action {
            ChangeAction::Stage => {
                if staged {
                    return Err(Error::Invalid("This change is already staged".into()));
                }
                let index = self.index_text(repo, path);
                let after = diff::apply_hunk(&index, hunk, lines, false);
                if after.is_empty() && !full.exists() {
                    // Staging every removed line of a deleted file must drop
                    // its index entry, not store an empty blob.
                    self.ok(
                        &repo.root,
                        &args!["update-index", "--force-remove", "--", path],
                    )?;
                } else {
                    let mode = self.index_mode(repo, path);
                    self.write_index_text(repo, path, &after, &mode)?;
                }
            }
            ChangeAction::Unstage => {
                if !staged || matches!(req.spec, DiffSpec::Untracked { .. }) {
                    return Err(Error::Invalid("This change is not staged".into()));
                }
                let index = self.index_text(repo, path);
                let after = diff::apply_hunk(&index, hunk, lines, true);
                let mode = self.index_mode(repo, path);
                self.write_index_text(repo, path, &after, &mode)?;
            }
            ChangeAction::Discard => {
                if staged {
                    return Err(Error::Invalid(
                        "This change is staged — unstage it before discarding".into(),
                    ));
                }
                let current = fs::read(&full)
                    .map(|b| decode(&b))
                    .unwrap_or_default();
                let after = diff::apply_hunk(&current, hunk, lines, true);
                if after.is_empty() && matches!(req.spec, DiffSpec::Untracked { .. }) {
                    let _ = fs::remove_file(&full);
                } else {
                    fs::write(&full, after.as_bytes())?;
                }
            }
        }
        Ok(CommandOutput {
            cmd: format!("gitloom hunk {action:?} {}#{hunk_index}", path),
            stdout: String::new(),
            stderr: String::new(),
            code: 0,
        })
    }

    /// Stage-0 contents of `path`, or an empty string when it is untracked.
    fn index_text(&self, repo: &Repo, path: &str) -> String {
        self.out(&repo.root, &args!["show", &format!(":{path}")])
            .unwrap_or_default()
    }

    /// Mode of the staged entry (`100644`, `100755`, …), defaulting to a
    /// regular file for new paths.
    fn index_mode(&self, repo: &Repo, path: &str) -> String {
        self.out(&repo.root, &args!["ls-files", "-s", "--", path])
            .ok()
            .and_then(|text| text.split_whitespace().next().map(str::to_string))
            .filter(|m| m.starts_with("100"))
            .unwrap_or_else(|| "100644".to_string())
    }

    /// Writes `text` as the stage-0 blob of `path`. An empty result for a path
    /// that does not exist in HEAD removes the entry instead, so unstaging the
    /// last line of a new file leaves nothing staged.
    fn write_index_text(&self, repo: &Repo, path: &str, text: &str, mode: &str) -> Result<()> {
        if text.is_empty() {
            let in_head = self
                .run_in(
                    &repo.root,
                    &args!["cat-file", "-e", &format!("HEAD:{path}"),],
                )
                .map(|o| o.code == 0)
                .unwrap_or(false);
            if !in_head {
                let _ = self.run_in(
                    &repo.root,
                    &args!["update-index", "--force-remove", "--", path],
                );
                return Ok(());
            }
        }
        let r = self.raw_with_stdin(
            &repo.root,
            &args!["hash-object", "-w", "--stdin"],
            text.as_bytes(),
        )?;
        if r.code != 0 {
            return Err(Error::Git {
                args: "hash-object -w --stdin".into(),
                code: r.code,
                stderr: decode(&r.stderr),
            });
        }
        let hash = decode(&r.stdout).trim().to_string();
        self.ok(
            &repo.root,
            &args![
                "update-index",
                "--add",
                "--cacheinfo",
                &format!("{mode},{hash},{path}")
            ],
        )?;
        Ok(())
    }

    fn raw_with_stdin(&self, dir: &Path, args: &[String], input: &[u8]) -> Result<Raw> {
        use std::io::Write;

        let mut cmd = self.configured_command(dir, args, &[]);
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error::Invalid(format!("Cannot start \"{}\": {}", self.git, e)))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(input)
                .map_err(|e| Error::Invalid(e.to_string()))?;
        }
        let out = child
            .wait_with_output()
            .map_err(|e| Error::Invalid(e.to_string()))?;
        Ok(Raw {
            stdout: out.stdout,
            stderr: out.stderr,
            code: out.status.code().unwrap_or(-1),
        })
    }

    pub fn checkout(&self, repo: &Repo, target: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["switch", target])
    }

    /// Checks out the local branch that tracks a remote branch.
    ///
    /// `git switch origin/feature` rejects remote refs. Create a local tracking
    /// branch from it, or switch to the existing local branch if one already
    /// has that short name.
    pub fn checkout_remote(&self, repo: &Repo, branch: &Branch) -> Result<CommandOutput> {
        let local = branch.local_name();
        let local_ref = format!("refs/heads/{local}");
        let existing = self.run_in(&repo.root, &args!["show-ref", "--verify", "--quiet", &local_ref])?;
        if existing.code == 0 {
            self.ok(&repo.root, &args!["switch", local])
        } else {
            self.ok(&repo.root, &args!["switch", "--track", "-c", local, &branch.name])
        }
    }

    pub fn checkout_detached(&self, repo: &Repo, rev: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["switch", "--detach", rev])
    }

    /// Checks out a tag at its tagged commit, leaving HEAD detached.
    pub fn checkout_tag(&self, repo: &Repo, name: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["switch", "--detach", &format!("refs/tags/{name}")])
    }

    pub fn new_branch(
        &self,
        repo: &Repo,
        name: &str,
        from: Option<&str>,
        switch: bool,
    ) -> Result<CommandOutput> {
        let from = from.filter(|f| !f.trim().is_empty());
        let a = match (switch, from) {
            (true, Some(f)) => args_v!["switch", "-c", name, f],
            (true, None) => args_v!["switch", "-c", name],
            (false, Some(f)) => args_v!["branch", name, f],
            (false, None) => args_v!["branch", name],
        };
        self.ok(&repo.root, &a)
    }

    pub fn delete_branch(
        &self,
        repo: &Repo,
        branch: &Branch,
        force: bool,
    ) -> Result<CommandOutput> {
        let a = if branch.is_remote {
            args_v![
                "push",
                branch.remote.clone().unwrap_or_default(),
                "--delete",
                branch.local_name()
            ]
        } else if force {
            args_v!["branch", "-D", branch.name]
        } else {
            args_v!["branch", "-d", branch.name]
        };
        self.ok(&repo.root, &a)
    }

    /// Sets the tracking (upstream) branch of a local branch.
    pub fn set_upstream(&self, repo: &Repo, branch: &str, upstream: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["branch", "--set-upstream-to", upstream, branch])
    }

    /// Checks out a branch, rebasing it onto its upstream instead of merging.
    ///
    /// `git switch --rebase` does not exist, so this is a two-step operation:
    /// switch first, then rebase onto the tracking branch when one is configured.
    pub fn checkout_with_rebase(&self, repo: &Repo, branch: &str) -> Result<CommandOutput> {
        let switched = self.ok(&repo.root, &args!["switch", branch])?;
        // `@{upstream}` resolves to the configured tracking branch; if none is set,
        // there is nothing to rebase onto and the plain checkout is the result.
        let upstream = args_v!["rev-parse", "--abbrev-ref", "--quiet", "@{upstream}"];
        let up = self.run_in(&repo.root, &upstream)?;
        if up.code == 0 && !up.stdout.trim().is_empty() {
            let target = up.stdout.trim().to_string();
            self.ok(&repo.root, &args!["rebase", &target])?;
        }
        Ok(switched)
    }

    pub fn rename_branch(&self, repo: &Repo, old: &str, new: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["branch", "-m", old, new])
    }

    /// Renames a branch on the remote: pushes the remote-tracking commit to
    /// the new name, deletes the old remote branch, then prunes the stale
    /// tracking ref. Nothing local changes.
    pub fn rename_remote_branch(
        &self,
        repo: &Repo,
        remote: &str,
        old: &str,
        new: &str,
    ) -> Result<CommandOutput> {
        let new = new.trim().trim_start_matches("refs/heads/");
        if new.is_empty() {
            return Err(Error::Invalid("The branch name cannot be empty".into()));
        }
        if new == old {
            return Err(Error::Invalid(
                "The new branch name matches the old one".into(),
            ));
        }
        let tracking = format!("refs/remotes/{remote}/{old}");
        let exists = |r: &str| {
            self.run_in(
                &repo.root,
                &args!["rev-parse", "--verify", &format!("{r}^{{commit}}")],
            )
            .map(|o| o.code == 0)
            .unwrap_or(false)
        };
        let source = if exists(&tracking) {
            tracking
        } else if exists(&format!("refs/heads/{old}")) {
            format!("refs/heads/{old}")
        } else {
            return Err(Error::Invalid(format!(
                "Branch \"{old}\" was not found on \"{remote}\""
            )));
        };
        let pushed = self.ok(
            &repo.root,
            &args!["push", remote, &format!("{source}:refs/heads/{new}")],
        )?;
        self.ok(
            &repo.root,
            &args!["push", remote, &format!(":refs/heads/{old}")],
        )?;
        let _ = self.run_in(&repo.root, &args!["fetch", remote, "--prune"]);
        Ok(pushed)
    }

    /// Reads the recorded stack parent of `branch`.
    pub fn stack_parent(&self, repo: &Repo, branch: &str) -> Option<String> {
        let key = format!("branch.{branch}.gitloomParent");
        let out = self.run_in(&repo.root, &args!["config", "--get", &key]).ok()?;
        if out.code != 0 {
            return None;
        }
        let value = out.stdout.trim().to_string();
        (!value.is_empty()).then_some(value)
    }

    fn local_branch_exists(&self, repo: &Repo, name: &str) -> bool {
        let r = self.run_in(
            &repo.root,
            &args!["show-ref", "--verify", "--quiet", &format!("refs/heads/{name}")],
        );
        matches!(r, Ok(o) if o.code == 0)
    }

    /// The stack containing the checked-out branch: root first, current branch last.
    ///
    /// Parent links are read from config; links to branches that no longer exist
    /// stop the walk, and a visited set guards against hand-edited cycles.
    pub fn stack(&self, repo: &Repo) -> Result<Vec<StackBranch>> {
        let cur = self.out(&repo.root, &args!["branch", "--show-current"])?.trim().to_string();
        if cur.is_empty() {
            return Err(Error::Invalid("Check out a branch to see its stack".to_string()));
        }
        let mut entries: Vec<StackBranch> = Vec::new();
        let mut next = Some(cur);
        while let Some(name) = next.take() {
            if entries.iter().any(|b| b.name == name) || entries.len() >= 32 {
                break;
            }
            let subject = self
                .out(&repo.root, &args!["log", "-1", "--format=%s", &name])
                .unwrap_or_default()
                .trim()
                .to_string();
            let parent = self.stack_parent(repo, &name).filter(|p| self.local_branch_exists(repo, p));
            let is_current = entries.is_empty();
            entries.push(StackBranch { name: name.clone(), parent: parent.clone(), subject, is_current });
            next = parent;
        }
        entries.reverse();
        Ok(entries)
    }

    /// Creates a branch at HEAD and records the current branch as its stack parent.
    pub fn stack_create_branch(&self, repo: &Repo, name: &str) -> Result<CommandOutput> {
        let cur = self.out(&repo.root, &args!["branch", "--show-current"])?.trim().to_string();
        let created = self.ok(&repo.root, &args!["switch", "-c", name])?;
        if !cur.is_empty() {
            let key = format!("branch.{name}.gitloomParent");
            self.ok(&repo.root, &args!["config", &key, &cur])?;
        }
        Ok(created)
    }

    /// Replays `branch` on top of its recorded parent; only that branch is rebased.
    pub fn stack_restack(&self, repo: &Repo, branch: &str) -> Result<CommandOutput> {
        let Some(parent) = self.stack_parent(repo, branch) else {
            return Err(Error::Invalid(format!("{branch} is not part of a branch stack")));
        };
        self.ok(&repo.root, &args!["rebase", &parent, branch])
    }

    /// Removes the stack link for `branch` without touching the branch itself.
    pub fn stack_unlink(&self, repo: &Repo, branch: &str) -> Result<CommandOutput> {
        let key = format!("branch.{branch}.gitloomParent");
        let out = self.run_in(&repo.root, &args!["config", "--unset", &key])?;
        if out.code != 0 && out.code != 5 {
            return Err(Error::Git {
                args: out.cmd,
                code: out.code,
                stderr: out.stderr,
            });
        }
        Ok(out)
    }

    pub fn merge(&self, repo: &Repo, branch: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["merge", "--no-edit", branch])
    }

    pub fn rebase(&self, repo: &Repo, onto: Option<&str>) -> Result<CommandOutput> {
        let a = match onto {
            Some(o) => args_v!["rebase", o],
            None => args_v!["rebase"],
        };
        self.ok(&repo.root, &a)
    }

    /// Rebases the current branch while preserving merges
    /// (`git rebase --rebase-merges`). The generated todo list is accepted as
    /// is, so there is no editor round-trip.
    pub fn rebase_merges(&self, repo: &Repo, onto: Option<&str>) -> Result<CommandOutput> {
        let mut a = args_v!["rebase", "--rebase-merges"];
        if let Some(o) = onto.map(str::trim).filter(|o| !o.is_empty()) {
            a.push(o.to_string());
        }
        self.ok_with_env(
            &repo.root,
            &a,
            &[("GIT_EDITOR", "true"), ("GIT_SEQUENCE_EDITOR", "true")],
        )
    }

    pub fn cherry_pick(&self, repo: &Repo, hash: &str, no_commit: bool) -> Result<CommandOutput> {
        let mut a = args_v!["cherry-pick"];
        if no_commit {
            a.push("--no-commit".into());
        }
        a.push(hash.to_string());
        self.ok(&repo.root, &a)
    }

    pub fn revert(&self, repo: &Repo, hash: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["revert", "--no-edit", hash])
    }

    /// `mode`: 0 soft, 1 mixed, 2 hard, 3 keep.
    pub fn reset(&self, repo: &Repo, rev: &str, mode: u8) -> Result<CommandOutput> {
        let flag = ["--soft", "--mixed", "--hard", "--keep"][mode as usize % 4];
        self.ok(&repo.root, &args!["reset", flag, rev])
    }

    /// Undo the latest commit while keeping its changes staged: `reset --soft
    /// HEAD~1`. A root commit has no parent to reset to, so its `HEAD` ref is
    /// deleted instead; the index and working tree are left untouched either
    /// way, so the commit's snapshot stays visible as staged changes.
    pub fn undo_last_commit(&self, repo: &Repo) -> Result<CommandOutput> {
        let parent = self.run_in(
            &repo.root,
            &args!["rev-parse", "--verify", "--quiet", "HEAD~1"],
        )?;
        if parent.code == 0 {
            return self.reset(repo, "HEAD~1", 0);
        }
        let head = self.run_in(&repo.root, &args!["rev-parse", "--verify", "--quiet", "HEAD"])?;
        if head.code != 0 {
            return Err(Error::Invalid("Nothing to undo".into()));
        }
        self.ok(&repo.root, &args!["update-ref", "-d", "HEAD"])
    }

    pub fn fetch(&self, repo: &Repo, all: bool, prune: bool) -> Result<CommandOutput> {
        let mut a = args_v!["fetch"];
        if all { a.push("--all".into()); }
        if prune { a.push("--prune".into()); a.push("--prune-tags".into()); }
        self.ok(&repo.root, &a)
    }

    pub fn pull(&self, repo: &Repo, rebase: bool) -> Result<CommandOutput> {
        let flag = if rebase { "--rebase" } else { "--no-rebase" };
        self.ok(&repo.root, &args!["pull", flag])
    }

    pub fn fast_forward(&self, repo: &Repo, upstream: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["merge", "--ff-only", upstream])
    }

    pub fn push(
        &self,
        repo: &Repo,
        remote: &str,
        branches: &[String],
        set_upstream: bool,
        force: bool,
    ) -> Result<CommandOutput> {
        let mut a = args_v!["push"];
        if force {
            a.push("--force-with-lease".into());
        }
        if set_upstream {
            a.push("--set-upstream".into());
        }
        a.push(remote.to_string());
        a.extend(branches.iter().cloned());
        self.ok(&repo.root, &a)
    }

    /// `git push` with no arguments: pushes the current branch to its upstream.
    pub fn push_upstream(&self, repo: &Repo, force: bool) -> Result<CommandOutput> {
        let mut a = args_v!["push"];
        if force {
            a.push("--force-with-lease".into());
        }
        self.ok(&repo.root, &a)
    }

    /// Push from the Push dialog: explicit remote/upstream, safe force, dry
    /// run and tags are all opt-in.
    pub fn push_with_options(
        &self,
        repo: &Repo,
        branch: &str,
        o: &PushOptions,
    ) -> Result<CommandOutput> {
        self.ok(&repo.root, &push_args(branch, o))
    }

    /// Pull with the dialog's options (rebase or merge, autostash, ff-only).
    pub fn pull_with(&self, repo: &Repo, o: &PullOptions) -> Result<CommandOutput> {
        self.ok(&repo.root, &pull_args(o))
    }

    pub fn push_tag(&self, repo: &Repo, name: &str, remote: &str) -> Result<CommandOutput> {
        self.ok(
            &repo.root,
            &args!["push", remote, format!("refs/tags/{name}")],
        )
    }

    pub fn create_tag(
        &self,
        repo: &Repo,
        name: &str,
        target: Option<&str>,
        message: Option<&str>,
        force: bool,
    ) -> Result<CommandOutput> {
        let mut a = args_v!["tag"];
        if force {
            a.push("--force".into());
        }
        if let Some(m) = message.filter(|m| !m.trim().is_empty()) {
            a.push("--annotate".into());
            a.push("--message".into());
            a.push(m.to_string());
        }
        a.push(name.to_string());
        if let Some(t) = target {
            a.push(t.to_string());
        }
        self.ok(&repo.root, &a)
    }

    /// Reads the configured commit template (`git config commit.template`).
    pub fn commit_template(&self, repo: &Repo) -> Option<String> {
        let out = self.out(&repo.root, &args!["config", "--get", "commit.template"]).ok()?;
        let path = PathBuf::from(out.trim());
        let path = if path.is_absolute() { path } else { repo.root.join(path) };
        fs::read_to_string(path).ok()
    }

    pub fn delete_tag(&self, repo: &Repo, name: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["tag", "--delete", name])
    }

    pub fn stash_push(
        &self,
        repo: &Repo,
        message: Option<&str>,
        untracked: bool,
        keep_index: bool,
        paths: &[String],
    ) -> Result<CommandOutput> {
        let mut a = args_v!["stash", "push"];
        if let Some(m) = message.filter(|m| !m.trim().is_empty()) {
            a.push("--message".into());
            a.push(m.to_string());
        }
        if untracked {
            a.push("--include-untracked".into());
        }
        if keep_index {
            a.push("--keep-index".into());
        }
        if !paths.is_empty() {
            a.push("--".into());
            a.extend(paths.iter().cloned());
        }
        self.ok(&repo.root, &a)
    }

    pub fn stash_apply(&self, repo: &Repo, index: usize, pop: bool) -> Result<CommandOutput> {
        let cmd = if pop { "pop" } else { "apply" };
        self.ok(
            &repo.root,
            &args!["stash", cmd, format!("stash@{{{index}}}")],
        )
    }

    pub fn stash_drop(&self, repo: &Repo, index: usize) -> Result<CommandOutput> {
        self.ok(
            &repo.root,
            &args!["stash", "drop", format!("stash@{{{index}}}")],
        )
    }

    pub fn stash_clear(&self, repo: &Repo) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["stash", "clear"])
    }

    /// Creates a patch-like shelveset without touching the working tree (`git stash create/store`).
    pub fn shelve(&self, repo: &Repo, message: &str) -> Result<Option<String>> {
        let out = self.out(&repo.root, &args!["stash", "create", message])?;
        let hash = out.trim().to_string();
        if hash.is_empty() { return Ok(None); }
        self.ok(&repo.root, &args!["stash", "store", "-m", message, &hash])?;
        Ok(Some(hash))
    }

    /// Applies a shelveset by its stash index.
    pub fn unshelve(&self, repo: &Repo, index: usize) -> Result<CommandOutput> {
        self.stash_apply(repo, index, false)
    }

    pub fn stash_branch(&self, repo: &Repo, index: usize, name: &str) -> Result<CommandOutput> {
        self.ok(
            &repo.root,
            &args!["stash", "branch", name, format!("stash@{{{index}}}")],
        )
    }

    pub fn remote_add(&self, repo: &Repo, name: &str, url: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["remote", "add", name, url])
    }

    pub fn remote_set_url(
        &self,
        repo: &Repo,
        name: &str,
        fetch_url: &str,
        push_url: Option<&str>,
    ) -> Result<CommandOutput> {
        let out = self.ok(&repo.root, &args!["remote", "set-url", name, fetch_url])?;
        match push_url
            .map(str::trim)
            .filter(|u| !u.is_empty() && *u != fetch_url.trim())
        {
            Some(p) => self.ok(&repo.root, &args!["remote", "set-url", "--push", name, p]),
            None => Ok(out),
        }
    }

    /// Sets custom fetch/push refspecs for a remote via git config.
    pub fn remote_refspecs(&self, repo: &Repo, name: &str, fetch: Option<&str>, push: Option<&str>) -> Result<CommandOutput> {
        if let Some(f) = fetch.filter(|s| !s.trim().is_empty()) {
            self.ok(&repo.root, &args!["config", &format!("remote.{name}.fetch"), f])?;
        }
        if let Some(p) = push.filter(|s| !s.trim().is_empty()) {
            self.ok(&repo.root, &args!["config", &format!("remote.{name}.push"), p])?;
        }
        Ok(CommandOutput::default())
    }

    pub fn remote_rename(&self, repo: &Repo, old: &str, new: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["remote", "rename", old, new])
    }

    pub fn remote_remove(&self, repo: &Repo, name: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["remote", "remove", name])
    }

    pub fn remote_fetch(&self, repo: &Repo, name: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["fetch", name, "--prune"])
    }

    /// `new_branch` creates the branch, otherwise `branch` (an existing one) is checked out.
    pub fn worktree_add(
        &self,
        repo: &Repo,
        path: &str,
        new_branch: Option<&str>,
        branch: Option<&str>,
        base: Option<&str>,
    ) -> Result<CommandOutput> {
        let mut a = args_v!["worktree", "add"];
        if let Some(nb) = new_branch.filter(|b| !b.trim().is_empty()) {
            a.push("-b".into());
            a.push(nb.to_string());
        }
        a.push(path.to_string());
        if let Some(b) = base.filter(|b| !b.trim().is_empty()).or(branch) {
            a.push(b.to_string());
        }
        self.ok(&repo.root, &a)
    }

    pub fn worktree_remove(&self, repo: &Repo, path: &str, force: bool) -> Result<CommandOutput> {
        let mut a = args_v!["worktree", "remove"];
        if force {
            a.push("--force".into());
        }
        a.push(path.to_string());
        self.ok(&repo.root, &a)
    }

    pub fn worktree_prune(&self, repo: &Repo) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["worktree", "prune"])
    }

    pub fn worktree_lock(&self, repo: &Repo, path: &str, reason: Option<&str>) -> Result<CommandOutput> {
        let mut a = args_v!["worktree", "lock"];
        if let Some(r) = reason.filter(|r| !r.trim().is_empty()) {
            a.push("--reason".into());
            a.push(r.to_string());
        }
        a.push(path.to_string());
        self.ok(&repo.root, &a)
    }

    pub fn worktree_unlock(&self, repo: &Repo, path: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["worktree", "unlock", path])
    }

    pub fn worktree_move(&self, repo: &Repo, path: &str, new_path: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["worktree", "move", path, new_path])
    }

    /// Repairs administrative files of a worktree whose directory was moved externally.
    pub fn worktree_repair(&self, repo: &Repo, path: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["worktree", "repair", path])
    }

    pub fn progress(
        &self,
        repo: &Repo,
        kind: InProgress,
        action: Progress,
    ) -> Result<CommandOutput> {
        let (cmd, flag) = match (kind, action) {
            (InProgress::Merge, Progress::Continue) => {
                return self.ok(&repo.root, &args!["commit", "--no-edit"])
            }
            (InProgress::Merge, Progress::Skip) => {
                return Err(Error::Invalid("A merge cannot be skipped".into()))
            }
            (InProgress::Merge, Progress::Abort) => ("merge", "--abort"),
            (InProgress::Rebase, Progress::Continue) => ("rebase", "--continue"),
            (InProgress::Rebase, Progress::Skip) => ("rebase", "--skip"),
            (InProgress::Rebase, Progress::Abort) => ("rebase", "--abort"),
            (InProgress::CherryPick, Progress::Continue) => ("cherry-pick", "--continue"),
            (InProgress::CherryPick, Progress::Skip) => ("cherry-pick", "--skip"),
            (InProgress::CherryPick, Progress::Abort) => ("cherry-pick", "--abort"),
            (InProgress::Revert, Progress::Continue) => ("revert", "--continue"),
            (InProgress::Revert, Progress::Skip) => ("revert", "--skip"),
            (InProgress::Revert, Progress::Abort) => ("revert", "--abort"),
        };
        let is_rebase = matches!(kind, InProgress::Rebase);
        let pending_editor = if is_rebase && matches!(action, Progress::Continue | Progress::Skip) {
            self.rebase_editor.lock().ok().and_then(|slot| slot.clone())
        } else {
            None
        };
        let result = if let Some(dir) = pending_editor {
            // A rebase stopped at a conflict still has reword/squash steps in
            // its todo. Continuing must use the editor script prepared by
            // `rebase_todo` instead of the no-op editor.
            let script = dir.join("editor.sh");
            if script.is_file() {
                let editor = format!("sh {}", sh_path(&script));
                self.ok_with_env(&repo.root, &args![cmd, flag], &[("GIT_EDITOR", &editor)])
            } else {
                self.ok(&repo.root, &args![cmd, flag])
            }
        } else {
            self.ok(&repo.root, &args![cmd, flag])
        };
        if is_rebase {
            self.finish_rebase_editor_if_done(repo);
        }
        result
    }

    /// Takes one side of a conflicted file and marks it resolved.
    pub fn resolve(&self, repo: &Repo, path: &str, side: Side) -> Result<CommandOutput> {
        let flag = match side {
            Side::Ours => "--ours",
            Side::Theirs => "--theirs",
        };
        self.ok(&repo.root, &args!["checkout", flag, "--", path])?;
        self.ok(&repo.root, &args!["add", "--", path])
    }

    /// Concatenates both sides of a conflicted file and marks it resolved.
    pub fn resolve_both(&self, repo: &Repo, path: &str) -> Result<CommandOutput> {
        let ours = self.stage(repo, 2, path)?.unwrap_or_default();
        let theirs = self.stage(repo, 3, path)?.unwrap_or_default();
        let mut both = Vec::with_capacity(ours.len() + theirs.len() + 1);
        both.extend_from_slice(&ours);
        if !ours.ends_with(b"\n") && !theirs.is_empty() { both.push(0x0Au8); }
        both.extend_from_slice(&theirs);
        self.resolve_with(repo, path, &both)
    }

    pub fn resolve_with(&self, repo: &Repo, path: &str, content: &[u8]) -> Result<CommandOutput> {
        let file = repo.root.join(path);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&file, content)?;
        self.ok(&repo.root, &args!["add", "--", path])
    }

    /// The message git prepared for an interrupted merge, cherry-pick or revert.
    pub fn pending_message(&self, repo: &Repo) -> Option<String> {
        let text = fs::read_to_string(repo.git_dir.join("MERGE_MSG")).ok()?;
        let body = text
            .lines()
            .filter(|l| !l.starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        let body = body.trim().to_string();
        (!body.is_empty()).then_some(body)
    }

    fn stage(&self, repo: &Repo, n: u8, path: &str) -> Result<Option<Vec<u8>>> {
        match self.raw(&repo.root, &args!["show", format!(":{n}:{path}")]) {
            Ok(r) if r.code == 0 => Ok(Some(r.stdout)),
            Ok(_) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Whether the first remote looks like GitLab, so MRs use `glab` instead of `gh`.
    fn uses_glab(&self, repo: &Repo) -> bool {
        if let Ok(out) = self.out(&repo.root, &args!["remote", "-v"]) {
            for line in out.lines() {
                if line.contains("gitlab") { return true; }
            }
        }
        false
    }

    fn cli_run(&self, repo: &Repo, tool: &str, args: &[&str]) -> Result<std::process::Output> {
        let mut cmd = Command::new(tool);
        cmd.args(args)
            .current_dir(&repo.root)
            .env("GIT_TERMINAL_PROMPT", "0");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // gh/glab are console programs: without CREATE_NO_WINDOW the PR
            // page pops a console window on every load.
            cmd.creation_flags(0x0800_0000);
        }
        cmd.output()
            .map_err(|e| Error::Invalid(format!("Cannot start {tool}: {e}")))
    }
    /// Lists pull requests via the GitHub CLI (`gh pr list`).
    pub fn pr_list(&self, repo: &Repo) -> Result<String> {
        let out = if self.uses_glab(repo) {
            self.cli_run(repo, "glab", &["mr", "list"])?
        } else {
            self.cli_run(repo, "gh", &["pr", "list", "--json", "number,title,headRefName,state", "--jq", ".[] | [.number,.title,.headRefName,.state] | @tsv"])?
        };
        if !out.status.success() {
            return Err(Error::Invalid(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Creates a pull request via the GitHub CLI (`gh pr create`).
    pub fn pr_create(&self, repo: &Repo, title: &str, body: &str, base: &str) -> Result<CommandOutput> {
        let out = if self.uses_glab(repo) {
            self.cli_run(repo, "glab", &["mr", "create", "--title", title, "--description", body, "--target-branch", base])?
        } else {
            self.cli_run(repo, "gh", &["pr", "create", "--title", title, "--body", body, "--base", base])?
        };
        Ok(CommandOutput {
            cmd: format!("gh pr create --base {base} --title {title}"),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            code: out.status.code().unwrap_or(-1),
        })
    }

    /// Shows pull request details via the GitHub CLI (`gh pr view`).
    pub fn pr_view(&self, repo: &Repo, number: &str) -> Result<String> {
        let out = if self.uses_glab(repo) {
            self.cli_run(repo, "glab", &["mr", "view", number])?
        } else {
            self.cli_run(repo, "gh", &["pr", "view", number, "--json", "number,title,author,state,body,url,headRefName,baseRefName"])?
        };
        if !out.status.success() {
            return Err(Error::Invalid(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Lists pull request review comments via `gh pr view --comments`.
    pub fn pr_comments(&self, repo: &Repo, number: &str) -> Result<String> {
        let out = if self.uses_glab(repo) {
            self.cli_run(repo, "glab", &["mr", "view", number, "--comments"])?
        } else {
            self.cli_run(repo, "gh", &["pr", "view", number, "--comments"])?
        };
        if !out.status.success() {
            return Err(Error::Invalid(String::from_utf8_lossy(&out.stderr).trim().to_string()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Posts an inline review comment on a specific file/line via the GitHub API.
    pub fn pr_review_inline(&self, repo: &Repo, number: &str, path: &str, line: u32, body: &str) -> Result<CommandOutput> {
        let esc = |v: &str| v.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
        let head = self.pr_head_sha(repo, number)?;
        let payload = format!(
            "{{\"body\":\"{}\",\"commit_id\":\"{}\",\"path\":\"{}\",\"line\":{},\"side\":\"RIGHT\",\"event\":\"COMMENT\"}}",
            esc(body), esc(&head), esc(path), line
        );
        let mut out = Command::new("gh");
        out.args(["api", "--method", "POST", "-H", "Accept: application/vnd.github+json",
                  &format!("repos/{{owner}}/{{repo}}/pulls/{number}/comments"), "--input", "-"])
            .current_dir(&repo.root)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            out.creation_flags(0x0800_0000);
        }
        let out = out
            .spawn()
            .map_err(|e| Error::Invalid(format!("Cannot start gh: {e}")))?;
        let mut child = out;
        use std::io::Write;
        if let Some(stdin) = child.stdin.as_mut() { let _ = stdin.write_all(payload.as_bytes()); }
        let o = child.wait_with_output().map_err(|e| Error::Invalid(e.to_string()))?;
        Ok(CommandOutput {
            cmd: format!("gh api pulls/{number}/comments"),
            stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
            code: o.status.code().unwrap_or(-1),
        })
    }

    fn pr_head_sha(&self, repo: &Repo, number: &str) -> Result<String> {
        let out = self.out(&repo.root, &args!["config", "--get", "remote.origin.url"])?;
        let _ = out;
        // Ask gh for the head SHA of the PR.
        let mut cmd = Command::new("gh");
        cmd.args(["pr", "view", number, "--json", "headRefOid", "--jq", ".headRefOid"])
            .current_dir(&repo.root)
            .env("GIT_TERMINAL_PROMPT", "0");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let o = cmd
            .output()
            .map_err(|e| Error::Invalid(format!("Cannot start gh: {e}")))?;
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    }

    /// Posts a comment to a pull request via `gh pr comment`.
    pub fn pr_comment(&self, repo: &Repo, number: &str, body: &str) -> Result<CommandOutput> {
        let out = if self.uses_glab(repo) {
            self.cli_run(repo, "glab", &["mr", "note", number, "--message", body])?
        } else {
            self.cli_run(repo, "gh", &["pr", "comment", number, "--body", body])?
        };
        Ok(CommandOutput {
            cmd: format!("gh pr comment {number}"),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            code: out.status.code().unwrap_or(-1),
        })
    }

    /// Checks out a pull request via the GitHub CLI (`gh pr checkout`).
    pub fn pr_checkout(&self, repo: &Repo, number: &str) -> Result<CommandOutput> {
        let out = if self.uses_glab(repo) {
            self.cli_run(repo, "glab", &["mr", "checkout", number])?
        } else {
            self.cli_run(repo, "gh", &["pr", "checkout", number])?
        };
        Ok(CommandOutput {
            cmd: format!("gh pr checkout {number}"),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            code: out.status.code().unwrap_or(-1),
        })
    }

    /// CLI arguments for the CI status of a pull request: `(program, args)`.
    fn pr_checks_cli(glab: bool, number: &str) -> (String, Vec<String>) {
        if glab {
            // GitLab has no `glab mr checks`; ask the API for the MR's pipelines.
            (
                "glab".to_string(),
                vec![
                    "api".to_string(),
                    format!("projects/:id/merge_requests/{number}/pipelines"),
                    "--jq".to_string(),
                    r".[] | [.id, .status, (.sha[0:8]), .web_url] | @tsv".to_string(),
                ],
            )
        } else {
            (
                "gh".to_string(),
                vec![
                    "pr".to_string(),
                    "checks".to_string(),
                    number.to_string(),
                ],
            )
        }
    }

    /// CLI arguments for submitting a pull request review: `(program, args)`.
    /// `None` means the GitLab CLI has no equivalent for the requested action.
    fn pr_review_cli(
        glab: bool,
        number: &str,
        action: &str,
        body: &str,
    ) -> Option<(String, Vec<String>)> {
        if glab {
            match action {
                "approve" => Some((
                    "glab".to_string(),
                    vec!["mr".into(), "approve".into(), number.to_string()],
                )),
                "comment" => Some((
                    "glab".to_string(),
                    vec![
                        "mr".into(),
                        "note".into(),
                        number.to_string(),
                        "--message".into(),
                        body.to_string(),
                    ],
                )),
                _ => None,
            }
        } else {
            let mut args: Vec<String> = vec!["pr".into(), "review".into(), number.to_string()];
            match action {
                "approve" => args.push("--approve".into()),
                "request_changes" => args.push("--request-changes".into()),
                _ => args.push("--comment".into()),
            }
            if !body.trim().is_empty() {
                args.push("--body".into());
                args.push(body.to_string());
            }
            Some(("gh".to_string(), args))
        }
    }

    /// CLI arguments for merging a pull request: `(program, args)`.
    fn pr_merge_cli(glab: bool, number: &str, method: &str) -> (String, Vec<String>) {
        if glab {
            let mut args: Vec<String> = vec![
                "mr".into(),
                "merge".into(),
                number.to_string(),
                "--yes".into(),
            ];
            match method {
                "squash" => args.push("--squash".into()),
                "rebase" => args.push("--rebase".into()),
                _ => {}
            }
            ("glab".to_string(), args)
        } else {
            let mut args: Vec<String> =
                vec!["pr".into(), "merge".into(), number.to_string()];
            match method {
                "squash" => args.push("--squash".into()),
                "rebase" => args.push("--rebase".into()),
                _ => args.push("--merge".into()),
            }
            ("gh".to_string(), args)
        }
    }

    /// Returns the CI checks for a pull request. GitHub prints a table even
    /// when checks fail or are pending (non-zero exit), so that output is
    /// returned as-is instead of being treated as an error.
    pub fn pr_checks(&self, repo: &Repo, number: &str) -> Result<String> {
        let (tool, args) = Self::pr_checks_cli(self.uses_glab(repo), number);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self.cli_run(repo, &tool, &refs)?;
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let table = match (stdout.is_empty(), stderr.is_empty()) {
            (true, true) => String::new(),
            (true, false) => stderr,
            (false, true) => stdout,
            (false, false) => format!("{stdout}\n{stderr}"),
        };
        if out.status.success() {
            return Ok(if table.is_empty() {
                String::from("No CI checks reported.")
            } else {
                table
            });
        }
        if out.status.code() == Some(1) || out.status.code() == Some(8) {
            // gh pr checks: 1 = failing, 8 = pending; the table says what.
            if !table.is_empty() {
                return Ok(table);
            }
        }
        Err(Error::Invalid(if table.is_empty() {
            format!("{tool} exited with {}", out.status)
        } else {
            table
        }))
    }

    /// Submits a pull request review. `action` is `approve`,
    /// `request_changes` or `comment`. On GitLab, `glab mr approve` has no
    /// body flag, so a non-empty body is posted as a separate note.
    pub fn pr_review(
        &self,
        repo: &Repo,
        number: &str,
        action: &str,
        body: &str,
    ) -> Result<CommandOutput> {
        let glab = self.uses_glab(repo);
        let (tool, args) = Self::pr_review_cli(glab, number, action, body).ok_or_else(|| {
            Error::Invalid(
                "Request changes is not supported by the GitLab CLI; post a comment instead."
                    .to_string(),
            )
        })?;
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self.cli_run(repo, &tool, &refs)?;
        let mut stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let mut stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        let mut code = out.status.code().unwrap_or(-1);
        if glab && action == "approve" && code == 0 && !body.trim().is_empty() {
            if let Some((t2, a2)) = Self::pr_review_cli(true, number, "comment", body) {
                let r2: Vec<&str> = a2.iter().map(String::as_str).collect();
                if let Ok(o2) = self.cli_run(repo, &t2, &r2) {
                    stdout.push_str(&String::from_utf8_lossy(&o2.stdout));
                    stderr.push_str(&String::from_utf8_lossy(&o2.stderr));
                    if !o2.status.success() {
                        code = o2.status.code().unwrap_or(-1);
                    }
                }
            }
        }
        Ok(CommandOutput {
            cmd: format!("{tool} {}", args.join(" ")),
            stdout,
            stderr,
            code,
        })
    }

    /// Merges a pull request with `method` (`merge`, `squash` or `rebase`).
    pub fn pr_merge(&self, repo: &Repo, number: &str, method: &str) -> Result<CommandOutput> {
        let (tool, args) = Self::pr_merge_cli(self.uses_glab(repo), number, method);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = self.cli_run(repo, &tool, &refs)?;
        Ok(CommandOutput {
            cmd: format!("{tool} {}", args.join(" ")),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            code: out.status.code().unwrap_or(-1),
        })
    }

}

impl RepoService for GitCliService {
    fn status(&self, repo: &Repo) -> Result<RepoStatus> {
        let out = self.out(
            &repo.root,
            &args![
                "status",
                "--porcelain=v2",
                "-z",
                "--branch",
                "--untracked-files=all",
            ],
        )?;
        let mut st = parser::parse_status(out.as_bytes())?;
        let gd = &repo.git_dir;
        st.in_progress = if gd.join("MERGE_HEAD").exists() {
            Some(InProgress::Merge)
        } else if gd.join("rebase-merge").exists() || gd.join("rebase-apply").exists() {
            // Git keeps REBASE_HEAD after a *successful* rebase, so only the state
            // directories mean "interrupted".
            Some(InProgress::Rebase)
        } else if gd.join("CHERRY_PICK_HEAD").exists() {
            Some(InProgress::CherryPick)
        } else if gd.join("REVERT_HEAD").exists() {
            Some(InProgress::Revert)
        } else {
            None
        };
        Ok(st)
    }

    fn branches(&self, repo: &Repo) -> Result<BranchInfo> {
        let fmt = format!("--format={}", parser::BRANCH_FORMAT);
        let mut branches = parser::parse_branches(&self.out(
            &repo.root,
            &args!["for-each-ref", fmt, "refs/heads", "refs/remotes",],
        )?)?;
        let worktrees = parser::parse_worktrees(
            &self.out(&repo.root, &args!["worktree", "list", "--porcelain"])?,
        );
        let here = |p: &str| same_path(p, &repo.root.display().to_string());
        for b in branches.iter_mut() {
            b.worktree = worktrees
                .iter()
                .any(|w| !here(&w.path) && w.branch.as_deref() == Some(b.name.as_str()));
        }
        Ok(BranchInfo {
            branches,
            worktrees,
        })
    }

    fn remotes(&self, repo: &Repo) -> Result<Vec<Remote>> {
        Ok(parser::parse_remotes(
            &self.out(&repo.root, &args!["remote", "--verbose"])?,
        ))
    }

    fn tags(&self, repo: &Repo) -> Result<Vec<Tag>> {
        let fmt = format!("--format={}", parser::TAG_FORMAT);
        parser::parse_tags(&self.out(&repo.root, &args!["for-each-ref", fmt, "refs/tags"])?)
    }

    fn stashes(&self, repo: &Repo) -> Result<Vec<Stash>> {
        let fmt = format!("--format={}", parser::STASH_FORMAT);
        parser::parse_stashes(&self.out(&repo.root, &args!["stash", "list", fmt])?)
    }

    fn log(&self, repo: &Repo, q: &LogQuery) -> Result<Vec<Commit>> {
        match self.out(&repo.root, &Self::log_args(q)) {
            Ok(text) => parser::parse_log(&text),
            // A repository without commits is not an error, it simply has an empty log.
            Err(Error::Git { stderr, .. }) if stderr.contains("does not have any commits yet") => {
                Ok(Vec::new())
            }
            Err(e) => Err(e),
        }
    }

    fn head_commit(&self, repo: &Repo) -> Result<Option<Commit>> {
        let fmt = format!("--format={}", parser::LOG_FORMAT);
        match self.out(
            &repo.root,
            &args!["log", "-z", "--max-count=1", fmt, "HEAD"],
        ) {
            Ok(text) => Ok(parser::parse_log(&text)?.into_iter().next()),
            Err(_) => Ok(None),
        }
    }

    fn commit_files(&self, repo: &Repo, hash: &str) -> Result<Vec<FileChange>> {
        let hash = self.out(
            &repo.root,
            &args!["rev-parse", "--verify", format!("{hash}^0")],
        )?;
        let hash = hash.trim();
        let parents = self.out(&repo.root, &args!["rev-list", "--parents", "-n", "1", hash])?;
        let first = parents.split_whitespace().nth(1).map(str::to_string);
        let mut a = args_v![
            "diff-tree",
            "--no-commit-id",
            "--name-status",
            "-r",
            "--find-renames"
        ];
        match &first {
            Some(p) => {
                a.push(p.clone());
                a.push(hash.to_string());
            }
            None => {
                a.push("--root".into());
                a.push(hash.to_string());
            }
        }
        parser::parse_name_status(&self.out(&repo.root, &a)?)
    }

    fn file_diff(&self, repo: &Repo, req: &DiffRequest) -> Result<FileDiff> {
        let root = &repo.root;
        let mut a = args_v!["diff", "--no-color", "--no-ext-diff", "--no-textconv", "--find-renames"];
        a.push(format!("--unified={}", req.ctx.clamp(0, 30)));
        match req.ws {
            1 => a.push("--ignore-space-at-eol".into()),
            2 => a.push("--ignore-all-space".into()),
            _ => {}
        }
        match &req.spec {
            DiffSpec::None => return Err(Error::Invalid("Empty diff request".into())),
            DiffSpec::Untracked { path } => {
                let full = root.join(path);
                let meta = fs::metadata(&full)?;
                if meta.is_file() && meta.len() > diff::MAX_DIFF_BYTES as u64 {
                    return Ok(diff::FileDiff {
                        spec: req.spec.clone(),
                        path: path.clone(),
                        status: 'A',
                        too_large: true,
                        ..diff::FileDiff::default()
                    });
                }
                return Ok(diff::from_bytes(&fs::read(full)?, &req.spec));
            }
            DiffSpec::Work { path, staged } => {
                if *staged {
                    a.push("--cached".into());
                }
                a.push("--".into());
                a.push(path.clone());
            }
            DiffSpec::Revisions {
                a: x,
                b: y,
                path,
                old_path,
                ..
            } => {
                a.push(x.clone());
                a.push(y.clone());
                a.push("--".into());
                if let Some(o) = old_path {
                    if o != path {
                        a.push(o.clone());
                    }
                }
                a.push(path.clone());
            }
        }
        let (raw, exceeded) = self.raw_limited(root, &a, diff::MAX_DIFF_BYTES)?;
        if exceeded {
            return Ok(diff::FileDiff {
                spec: req.spec.clone(),
                path: req.spec.path().to_string(),
                status: req.spec.status(),
                too_large: true,
                ..diff::FileDiff::default()
            });
        }
        if raw.code != 0 {
            return Err(Error::Git {
                args: a.join(" "),
                code: raw.code,
                stderr: String::from_utf8_lossy(&raw.stderr).into_owned(),
            });
        }
        Ok(diff::parse_unified(
            &decode(&raw.stdout),
            &req.spec,
        ))
    }

    fn diff_names(&self, repo: &Repo, a: &str, b: &str) -> Result<Vec<FileChange>> {
        parser::parse_name_status(&self.out(
            &repo.root,
            &args!["diff", "--name-status", "--find-renames", a, b, "--"],
        )?)
    }

    /// Opens the configured external merge tool for one conflicted file.
    fn mergetool(&self, repo: &Repo, path: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["mergetool", "--no-prompt", "--", path])
    }

    /// Preview of a patch file (`git apply --stat`).
    fn patch_preview(&self, repo: &Repo, file: &std::path::Path) -> Result<String> {
        let out = self.out(&repo.root, &args!["apply", "--stat", &file.display().to_string()])?;
        Ok(out)
    }

    /// Opens the configured git difftool for one diff target (IDEA's "External Diff").
    fn difftool(&self, repo: &Repo, spec: &DiffSpec) -> Result<CommandOutput> {
        let mut a = vec!["difftool".to_string(), "--no-prompt".to_string()];
        match spec {
            DiffSpec::Work { path, staged } => {
                if *staged { a.push("--cached".into()); }
                a.push("--".into());
                a.push(path.clone());
            }
            DiffSpec::Revisions { a: x, b: y, path, old_path, .. } => {
                a.push(x.clone()); a.push(y.clone()); a.push("--".into());
                if let Some(o) = old_path { if o != path { a.push(o.clone()); } }
                a.push(path.clone());
            }
            DiffSpec::Untracked { path } => {
                // `/dev/null` is not a real path on Windows; use a platform-neutral
                // empty temp file so the external diff works on all six targets.
                let empty = crate::scratch::scratch_file(
                    "gitloom-empty",
                    &format!(
                        "{}.tmp",
                        path.chars()
                            .filter(|c| c.is_ascii_alphanumeric())
                            .take(16)
                            .collect::<String>()
                    ),
                )
                .map(|(_, file)| file)
                .unwrap_or_else(|_| {
                    std::env::temp_dir().join(format!(
                        "gitloom-empty-{}.tmp",
                        path.chars()
                            .filter(|c| c.is_ascii_alphanumeric())
                            .take(16)
                            .collect::<String>()
                    ))
                });
                let _ = std::fs::write(&empty, b"");
                a.push("--no-index".into());
                a.push(empty.display().to_string());
                a.push(path.clone());
            }
            DiffSpec::None => return Err(Error::Invalid("No diff target selected".into())),
        }
        // difftool exits non-zero when the user closes it with differences left.
        self.run_in(&repo.root, &a)
    }

    /// Reads a file at a given revision (`git show rev:path`).
    fn show_file_at(&self, repo: &Repo, rev: &str, path: &str) -> Result<String> {
        self.out(&repo.root, &args!["show", &format!("{rev}:{path}")])
    }

    fn blame(
        &self,
        repo: &Repo,
        path: &str,
        rev: Option<&str>,
        options: &BlameOptions,
    ) -> Result<Vec<BlameLine>> {
        parser::parse_blame(&self.out(&repo.root, &blame_args(path, rev, options))?)
    }

    fn history(&self, repo: &Repo, path: &str) -> Result<Vec<HistoryEntry>> {
        let fmt = format!("--format={}%x02", parser::LOG_FORMAT);
        // The history view renders at most 200 entries; reading every renamable
        // commit's name-status for a large repository would waste memory and
        // latency for rows the UI immediately discards.
        parser::parse_history(&self.out(
            &repo.root,
            &args![
                "log",
                "-z",
                "--follow",
                "--name-status",
                "--max-count=200",
                fmt,
                "--",
                path
            ],
        )?)
    }

    fn rev_parse(&self, repo: &Repo, rev: &str) -> Result<String> {
        let out = self.run_in(
            &repo.root,
            &args![
                "rev-parse",
                "--verify",
                "--quiet",
                format!("{rev}^{{commit}}")
            ],
        )?;
        if out.code != 0 {
            return Err(Error::Invalid(format!("Revision not found: {rev}")));
        }
        Ok(out.stdout.trim().to_string())
    }

    fn three_way(&self, repo: &Repo, path: &str) -> Result<ThreeWay> {
        let ours = self.stage(repo, 2, path)?;
        let theirs = self.stage(repo, 3, path)?;
        let base = self.stage(repo, 1, path)?;
        let binary = |b: &Option<Vec<u8>>| {
            b.as_ref()
                .is_some_and(|v| v[..v.len().min(8000)].contains(&0))
        };
        let is_binary = binary(&ours) || binary(&theirs) || binary(&base);
        Ok(ThreeWay {
            ours: ours.unwrap_or_default(),
            base,
            theirs: theirs.unwrap_or_default(),
            binary: is_binary,
        })
    }

    fn merge_segments(&self, tw: &ThreeWay) -> Result<(Vec<MergeSegment>, i32)> {
        if tw.binary {
            return Err(Error::Invalid(
                "Binary files cannot be merged as text. Choose Yours or Theirs instead.".into(),
            ));
        }
        let dir = crate::scratch::scratch_dir("gitloom-merge")?;
        let _ = fs::write(dir.join("ours"), &tw.ours);
        let _ = fs::write(dir.join("base"), tw.base.as_deref().unwrap_or(&[]));
        let _ = fs::write(dir.join("theirs"), &tw.theirs);
        let a = args_v![
            "merge-file",
            "-p",
            "--diff3",
            "-L",
            "Yours",
            "-L",
            "Base",
            "-L",
            "Theirs",
            "ours",
            "base",
            "theirs",
        ];
        let r = self.raw(&dir, &a);
        let _ = fs::remove_dir_all(&dir);
        let r = r?;
        if r.code < 0 || r.code > 127 {
            return Err(Error::Git {
                args: a.join(" "),
                code: r.code,
                stderr: decode(&r.stderr),
            });
        }
        Ok((parse_merge(&decode(&r.stdout)), r.code))
    }

    fn stash_files(&self, repo: &Repo, stash: &Stash) -> Result<Vec<FileChange>> {
        let spec = stash.spec();
        let mut files = parser::parse_name_status(&self.out(
            &repo.root,
            &args![
                "diff",
                "--name-status",
                "--find-renames",
                format!("{spec}^1"),
                spec.clone()
            ],
        )?)?;
        if stash.parents.len() >= 3 {
            for p in self
                .out(
                    &repo.root,
                    &args!["ls-tree", "-r", "--name-only", "-z", format!("{spec}^3")],
                )?
                .split('\0')
                .filter(|s| !s.is_empty())
            {
                files.push(FileChange {
                    status: 'A',
                    path: p.to_string(),
                    old_path: None,
                });
            }
        }
        Ok(files)
    }

    fn run(&self, repo: &Repo, args: &[String]) -> Result<CommandOutput> {
        let out = self.run_in(&repo.root, args)?;
        if out.code != 0 {
            return Err(Error::Git {
                args: args.join(" "),
                code: out.code,
                stderr: out.stderr,
            });
        }
        Ok(out)
    }
}

fn same_path(a: &str, b: &str) -> bool {
    let norm = |p: &str| {
        #[cfg(windows)]
        let p = &p
            .to_string()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_lowercase();
        #[cfg(not(windows))]
        let p = &p.replace('\\', "/").trim_end_matches('/').to_string();
        p.clone()
    };
    norm(a) == norm(b)
}

/// Splits the output of `git merge-file --diff3` into text and conflict segments.
pub fn parse_merge(text: &str) -> Vec<MergeSegment> {
    #[derive(PartialEq)]
    enum Part {
        None,
        Ours,
        Base,
        Theirs,
    }
    let mut segs = Vec::new();
    let mut text_buf = String::new();
    let mut part = Part::None;
    let (mut ours, mut base, mut theirs) = (String::new(), String::new(), String::new());
    let push_line = |buf: &mut String, line: &str| {
        buf.push_str(line);
        buf.push('\n');
    };
    // Lines are stored with their newline, so the final one after the last break is not a line.
    let body = text.strip_suffix('\n').unwrap_or(text);
    for raw in body.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.starts_with("<<<<<<<") {
            if !text_buf.is_empty() {
                segs.push(MergeSegment::Text(std::mem::take(&mut text_buf)));
            }
            (ours, base, theirs) = (String::new(), String::new(), String::new());
            part = Part::Ours;
            continue;
        }
        if line.starts_with("|||||||") && part == Part::Ours {
            part = Part::Base;
            continue;
        }
        if line.starts_with("=======") && part != Part::None {
            part = Part::Theirs;
            continue;
        }
        if line.starts_with(">>>>>>>") && part != Part::None {
            segs.push(MergeSegment::Conflict {
                ours: std::mem::take(&mut ours),
                base: std::mem::take(&mut base),
                theirs: std::mem::take(&mut theirs),
                resolved: None, custom: None, });
            part = Part::None;
            continue;
        }
        match part {
            Part::None => push_line(&mut text_buf, line),
            Part::Ours => push_line(&mut ours, line),
            Part::Base => push_line(&mut base, line),
            Part::Theirs => push_line(&mut theirs, line),
        }
    }
    if !text_buf.is_empty() {
        segs.push(MergeSegment::Text(text_buf));
    }
    segs
}

// ---- the rest of IDEA's Git features, on the same command line -------------

/// A path as git's shell (sh) wants it: forward slashes, double quoted.
fn sh_path(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    format!("\"{}\"", s.replace('"', "\\\""))
}

/// Quote an arbitrary literal for a POSIX shell. Unlike Git's own
/// `core.quotePath` this is used for GIT_EDITOR values, which Git passes to
/// `/bin/sh -c`; paths under macOS's `Application Support` contain spaces.
#[cfg_attr(windows, allow(dead_code))]
fn quote_posix_shell(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

impl GitCliService {
    pub fn merge_with(&self, repo: &Repo, branch: &str, o: &MergeOptions) -> Result<CommandOutput> {
        let mut a = args_v!["merge"];
        if let Some(x) = o.strategy.as_deref().filter(|s| !s.trim().is_empty()) {
            a.push("-s".into()); a.push(x.to_string());
        }
        if let Some(x) = o.strategy_option.as_deref().filter(|s| !s.trim().is_empty()) {
            a.push("-X".into()); a.push(x.to_string());
        }
        if o.ff_only { a.push("--ff-only".into()); }
        if o.no_ff {
            a.push("--no-ff".into());
        }
        if o.no_commit {
            a.push("--no-commit".into());
        }
        if o.squash {
            a.push("--squash".into());
        }
        match o.message.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
            Some(m) => {
                a.push("--message".into());
                a.push(m.to_string());
            }
            None => a.push("--no-edit".into()),
        }
        a.push(branch.to_string());
        self.ok(&repo.root, &a)
    }

    pub fn revert_with(&self, repo: &Repo, hash: &str, no_commit: bool) -> Result<CommandOutput> {
        let mut a = args_v!["revert", "--no-edit"];
        if no_commit {
            a.push("--no-commit".into());
        }
        a.push(hash.to_string());
        self.ok(&repo.root, &a)
    }

    pub fn push_tags(&self, repo: &Repo, remote: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["push", remote, "--tags"])
    }

    /// Check branch-local capabilities against Git, rather than the visible log.
    /// Bits: 1 = reachable from HEAD, 2 = no merge commit from the target to HEAD.
    pub fn commit_command_eligibility(&self, repo: &Repo, full: &str) -> Result<u8> {
        let is_ancestor = |rev: &str| self.out(&repo.root, &args!["merge-base", "--is-ancestor", full, rev]).is_ok();
        if !is_ancestor("HEAD") { return Ok(0); }
        let mut bits = 1u8;
        if self.out(&repo.root, &args!["rev-list", "--merges", &format!("{full}..HEAD")])?.trim().is_empty() { bits |= 2; }
        Ok(bits)
    }

    /// Commits from `full` to `HEAD`, oldest first, for a rebase that rewrites `full` or later.
    pub fn rebase_list(&self, repo: &Repo, full: &str) -> Result<(Vec<String>, bool)> {
        let is_root = self
            .out(&repo.root, &args!["rev-list", "--parents", "-n", "1", full])?
            .split_whitespace()
            .count()
            <= 1;
        let range = if is_root {
            "HEAD".to_string()
        } else {
            format!("{full}^..HEAD")
        };
        let merges = self.out(&repo.root, &args!["rev-list", "--merges", &range])?;
        if !merges.trim().is_empty() {
            return Err(Error::Invalid(
                "The commits include a merge commit; rebasing them is not supported".into(),
            ));
        }
        let list = self
            .out(&repo.root, &args!["rev-list", "--reverse", &range])?
            .lines()
            .map(str::to_string)
            .collect();
        Ok((list, is_root))
    }

    /// Runs an interactive rebase with the todo `steps` (oldest first) in place of the current
    /// branch. Refuses when the branch moved since the steps were picked.
    pub fn rebase_steps(&self, repo: &Repo, steps: &[RebaseStep]) -> Result<CommandOutput> {
        let Some(first) = steps.first() else {
            return Err(Error::Invalid("Nothing to rebase".into()));
        };
        let first_full = self.full_hash(repo, &first.hash)?;
        let parents = self.out(
            &repo.root,
            &args!["rev-list", "--parents", "-n", "1", &first_full],
        )?;
        let count = parents.split_whitespace().count();
        if count > 2 {
            return Err(Error::Invalid(
                "Cannot rebase starting at a merge commit".into(),
            ));
        }
        let base = if count <= 1 {
            None
        } else {
            Some(format!("{first_full}^"))
        };
        let (list, _) = self.rebase_list(repo, &first_full)?;
        let expected: Vec<String> = steps
            .iter()
            .map(|s| self.full_hash(repo, &s.hash))
            .collect::<Result<_>>()?;
        if expected != list {
            return Err(Error::Invalid(
                "The branch changed since the editor was opened; open it again".into(),
            ));
        }
        self.rebase_todo(repo, base.as_deref(), steps)
    }

    /// Rewrites the commits `full` to `HEAD` with the given todo list. `base` is the commit just
    /// before the oldest step; `None` rebases from the root commit.
    ///
    /// The steps are carried out without any editor window: the sequence editor gets the todo
    /// written here and the editor gets one prepared message file per reword or squash step.
    pub fn rebase_todo(
        &self,
        repo: &Repo,
        base: Option<&str>,
        steps: &[RebaseStep],
    ) -> Result<CommandOutput> {
        if steps.is_empty() {
            return Err(Error::Invalid("Nothing to rebase".into()));
        }
        let dir = crate::scratch::scratch_dir("gitloom-rebase")?;
        let mut todo = String::new();
        for s in steps {
            match s.action {
                RebaseAction::Break => todo.push_str("break\n"),
                RebaseAction::Exec => todo.push_str(&format!("exec {}\n", s.hash)),
                RebaseAction::Label => todo.push_str(&format!("label {}\n", s.hash)),
                _ => todo.push_str(&format!("{} {}\n", s.action.verb(), s.hash)),
            }
            if matches!(s.action, RebaseAction::Reword | RebaseAction::Squash) {
                if let Some(m) = s.message.as_deref().filter(|m| !m.trim().is_empty()) {
                    let text = if m.ends_with('\n') { m.to_string() } else { format!("{m}\n") };
                    // Keyed by commit so an editor invocation for a conflicted
                    // `pick` cannot consume the message intended for a later
                    // reword/squash step.
                    fs::write(dir.join(format!("msg-{}", s.hash)), text)?;
                }
            }
        }
        fs::write(dir.join("todo"), &todo)?;
        let script = dir.join("editor.sh");
        // Git's `done` file lives in this repository's rebase state, while
        // the helper scripts live in the shared scratch directory. Pass the
        // absolute path because the two are not necessarily siblings.
        let done_file = sh_path(&repo.git_dir.join("rebase-merge").join("done"));
        fs::write(
            &script,
            format!(
                "#!/bin/sh\n\
                 d={}\n\
                 done={}\n\
                 target=\"$1\"\n\
                 verb=\n\
                 hash=\n\
                 while read -r a b rest; do verb=$a; hash=$b; done < \"$done\"\n\
                 case \"$verb\" in\n\
                   reword|squash) if [ -f \"$d/msg-$hash\" ]; then cp \"$d/msg-$hash\" \"$target\"; fi ;;\n\
                 esac\n",
                sh_path(&dir),
                done_file
            ),
        )?;
        let seq = format!("cp {}", sh_path(&dir.join("todo")));
        let ed = format!("sh {}", sh_path(&script));
        let mut a = args_v!["rebase", "-i"];
        if steps.iter().any(|s| matches!(s.action, RebaseAction::Autosquash)) {
            a.push("--autosquash".into());
        }
        match base {
            Some(b) => a.push(b.to_string()),
            None => a.push("--root".into()),
        }
        // Remember the scripts before Git may stop at a conflict. A later
        // `progress(Continue)` needs the same editor to apply the reword and
        // squash messages that are still in the todo list.
        if let Ok(mut slot) = self.rebase_editor.lock() {
            *slot = Some(dir.clone());
        }
        let r = match self.raw_with_env(
            &repo.root,
            &a,
            &[("GIT_SEQUENCE_EDITOR", &seq), ("GIT_EDITOR", &ed)],
        ) {
            Ok(r) => r,
            Err(e) => {
                self.take_rebase_editor();
                let _ = fs::remove_dir_all(&dir);
                return Err(e);
            }
        };
        let out = CommandOutput {
            cmd: format!("git {}", a.join(" ")),
            stdout: decode(&r.stdout),
            stderr: decode(&r.stderr),
            code: r.code,
        };
        self.finish_rebase_editor_if_done(repo);
        if out.code != 0 {
            return Err(Error::Git {
                args: a.join(" "),
                code: out.code,
                stderr: out.stderr,
            });
        }
        Ok(out)
    }

    fn full_hash(&self, repo: &Repo, rev: &str) -> Result<String> {
        Ok(self
            .out(
                &repo.root,
                &args!["rev-parse", "--verify", &format!("{rev}^{{commit}}")],
            )?
            .trim()
            .to_string())
    }

    /// IDEA's "Edit Commit Message": HEAD is amended, older commits are reworded in a rebase.
    pub fn reword_commit(&self, repo: &Repo, hash: &str, message: &str) -> Result<CommandOutput> {
        let full = self.full_hash(repo, hash)?;
        let head = self.full_hash(repo, "HEAD")?;
        if full == head {
            return self.ok(
                &repo.root,
                &args!["commit", "--amend", "--message", message],
            );
        }
        let (list, is_root) = self.rebase_list(repo, &full)?;
        if !list.iter().any(|h| h == &full) {
            return Err(Error::Invalid(
                "The commit is not on the current branch".into(),
            ));
        }
        let steps: Vec<RebaseStep> = list
            .into_iter()
            .map(|h| {
                let target = h == full;
                RebaseStep {
                    message: if target { Some(message.to_string()) } else { None },
                    action: if target {
                        RebaseAction::Reword
                    } else {
                        RebaseAction::Pick
                    },
                    hash: h,
                }
            })
            .collect();
        let base = if is_root {
            None
        } else {
            Some(format!("{full}^"))
        };
        self.rebase_todo(repo, base.as_deref(), &steps)
    }

    /// IDEA's "Drop Commit": leaves the rest of the branch in place.
    pub fn drop_commit(&self, repo: &Repo, hash: &str) -> Result<CommandOutput> {
        let full = self.full_hash(repo, hash)?;
        let head = self.full_hash(repo, "HEAD")?;
        if full == head {
            // Dropping HEAD is a reset to its first parent.
            let parents = self.out(&repo.root, &args!["rev-list", "--parents", "-n", "1", &full])?;
            let mut it = parents.split_whitespace().skip(1);
            return match it.next() {
                Some(p) => self.ok(&repo.root, &args!["reset", "--hard", p]),
                None => Err(Error::Invalid("The only commit cannot be dropped".into())),
            };
        }
        let (list, is_root) = self.rebase_list(repo, &full)?;
        if !list.iter().any(|h| h == &full) {
            return Err(Error::Invalid(
                "The commit is not on the current branch".into(),
            ));
        }
        if is_root && list.len() < 2 {
            return Err(Error::Invalid("The only commit cannot be dropped".into()));
        }
        let steps: Vec<RebaseStep> = list
            .into_iter()
            .map(|h| RebaseStep {
                action: if h == full {
                    RebaseAction::Drop
                } else {
                    RebaseAction::Pick
                },
                hash: h,
                message: None,
            })
            .collect();
        let base = if is_root {
            None
        } else {
            Some(format!("{full}^"))
        };
        self.rebase_todo(repo, base.as_deref(), &steps)
    }

    pub fn reflog(&self, repo: &Repo, limit: usize) -> Result<Vec<ReflogEntry>> {
        let out = self.out(
            &repo.root,
            &args![
                "reflog",
                format!("--max-count={limit}"),
                "--format=%H%x1f%gd%x1f%ct%x1f%gs"
            ],
        )?;
        Ok(parse_reflog(&out))
    }

    pub fn submodules(&self, repo: &Repo) -> Result<Vec<Submodule>> {
        let out = self.run_in(&repo.root, &args!["submodule", "status"])?;
        if out.code != 0 {
            return Err(Error::Git {
                args: "submodule status".into(),
                code: out.code,
                stderr: out.stderr,
            });
        }
        Ok(parse_submodules(&out.stdout))
    }

    pub fn submodule_update(&self, repo: &Repo, path: Option<&str>) -> Result<CommandOutput> {
        let mut a = args_v!["submodule", "update", "--init"];
        if let Some(p) = path.filter(|p| !p.trim().is_empty()) {
            a.push("--".into());
            a.push(p.to_string());
        }
        self.ok(&repo.root, &a)
    }

    pub fn submodule_add(&self, repo: &Repo, url: &str, path: &str) -> Result<CommandOutput> {
        let mut a = args_v!["submodule", "add", url];
        if !path.trim().is_empty() {
            a.push(path.trim().to_string());
        }
        self.ok(&repo.root, &a)
    }

    pub fn submodule_sync(&self, repo: &Repo) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["submodule", "sync"])
    }

    /// Initializes a submodule already present in the index without updating it.
    pub fn submodule_init(&self, repo: &Repo, path: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["submodule", "init", "--", path])
    }

    /// Deinitializes a submodule, removing its working tree.
    pub fn submodule_deinit(&self, repo: &Repo, path: &str, force: bool) -> Result<CommandOutput> {
        let mut a = args_v!["submodule", "deinit"];
        if force { a.push("--force".into()); }
        a.push("--".into());
        a.push(path.to_string());
        self.ok(&repo.root, &a)
    }

    /// Removes a submodule from the index and its configuration.
    pub fn submodule_remove(&self, repo: &Repo, path: &str, force: bool) -> Result<CommandOutput> {
        let mut a = args_v!["submodule", "deinit", "-f"];
        if force { a.push("--force".into()); }
        a.push("--".into());
        a.push(path.to_string());
        self.ok(&repo.root, &a)?;
        self.ok(&repo.root, &args!["rm", "-f", path])
    }

    /// Updates a submodule to the latest commit on its default branch.
    pub fn submodule_update_remote(&self, repo: &Repo, path: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["submodule", "update", "--init", "--remote", "--", path])
    }

    /// `git submodule update` with the Submodule Update dialog's options.
    pub fn submodule_update_with(
        &self,
        repo: &Repo,
        paths: &[String],
        o: &SubmoduleUpdateOptions,
    ) -> Result<CommandOutput> {
        self.ok(&repo.root, &submodule_update_args(paths, o))
    }

    /// `git submodule sync` restricted to the selected paths (all when empty).
    pub fn submodule_sync_with(&self, repo: &Repo, paths: &[String]) -> Result<CommandOutput> {
        let mut a = args_v!["submodule", "sync"];
        if !paths.is_empty() {
            a.push("--".into());
            a.extend(paths.iter().cloned());
        }
        self.ok(&repo.root, &a)
    }

    /// Commits on HEAD that the current branch's upstream does not have yet,
    /// newest first. Errors when the branch has no upstream.
    pub fn unpushed_commits(&self, repo: &Repo, limit: usize) -> Result<Vec<Commit>> {
        let up = self.run_in(
            &repo.root,
            &args!["rev-parse", "--abbrev-ref", "--quiet", "@{upstream}"],
        )?;
        if up.code != 0 || up.stdout.trim().is_empty() {
            return Err(Error::Invalid(
                "The current branch has no upstream branch".into(),
            ));
        }
        let range = "@{upstream}..HEAD".to_string();
        self.log(
            repo,
            &LogQuery {
                revs: vec![range],
                limit: limit.max(1),
                ..LogQuery::default()
            },
        )
    }

    /// Pushes only the newest `count` commits of the current branch to
    /// `remote`'s `branch` (`HEAD~N:refs/heads/<branch>`).
    pub fn push_commits_up_to(
        &self,
        repo: &Repo,
        remote: &str,
        branch: &str,
        count: usize,
    ) -> Result<CommandOutput> {
        if count == 0 {
            return Err(Error::Invalid("Choose at least one commit to push".into()));
        }
        if branch.trim().is_empty() {
            return Err(Error::Invalid("The branch name cannot be empty".into()));
        }
        // Pushing HEAD~count..HEAD: the source ref is HEAD~(count-1).
        let source = if count == 1 {
            "HEAD".to_string()
        } else {
            format!("HEAD~{}", count - 1)
        };
        self.ok(
            &repo.root,
            &args!["push", remote, &format!("{source}:refs/heads/{}", branch.trim())],
        )
    }

    /// Records local-history snapshots for `paths` under `label`; only files
    /// whose content changed since the newest snapshot are stored.
    /// `keep` is the per-file retention (snapshots kept per file; 0 = default).
    /// Returns how many snapshots were written.
    pub fn local_history_snapshot(
        &self,
        repo: &Repo,
        paths: &[String],
        label: &str,
        keep: usize,
    ) -> Result<usize> {
        local_history::snapshot_all(&repo.git_dir, &repo.root, paths, label, keep)
    }

    /// Lists a file's local-history snapshots, newest first.
    pub fn local_history_list(&self, repo: &Repo, path: &str) -> Result<Vec<LocalHistoryEntry>> {
        local_history::list(&repo.git_dir, path)
    }

    /// Reads one snapshot's exact bytes.
    pub fn local_history_read(&self, repo: &Repo, path: &str, id: &str) -> Result<Vec<u8>> {
        local_history::read(&repo.git_dir, path, id)
    }

    /// Restores one snapshot over the working file (the current content is
    /// snapshotted first, so the restore itself can be reverted).
    pub fn local_history_restore(
        &self,
        repo: &Repo,
        path: &str,
        id: &str,
        keep: usize,
    ) -> Result<()> {
        local_history::restore(&repo.git_dir, &repo.root, path, id, keep)
    }

    /// Every path that has at least one snapshot (deleted files included).
    pub fn local_history_paths(&self, repo: &Repo) -> Result<Vec<String>> {
        local_history::known_paths(&repo.git_dir)
    }

    /// Deletes the whole local-history store for this repository.
    pub fn local_history_clear(&self, repo: &Repo) -> Result<()> {
        local_history::clear(&repo.git_dir)
    }

    /// Unified diff of one snapshot against the current working file
    /// ("" when identical). Binary files yield git's "Binary files differ" line.
    pub fn local_history_diff(&self, repo: &Repo, path: &str, id: &str) -> Result<String> {
        let blob = local_history::blob_path(&repo.git_dir, path, id)?;
        let current = repo.root.join(path.split('/').collect::<PathBuf>());
        if !current.is_file() {
            return Ok(String::new());
        }
        // Forward-slash forms only: git_dir/root come from rev-parse with
        // forward slashes while Path::join adds backslashes, and the mixed
        // form makes git C-quote (and backslash-escape) the header paths.
        let blob_str = blob.display().to_string().replace('\\', "/");
        let current_str = current.display().to_string().replace('\\', "/");
        // git diff --no-index exits 1 when the files differ, 0 when identical.
        let out = self.run_in(
            &repo.root,
            &args!["diff", "--no-index", "--", &blob_str, &current_str],
        )?;
        match out.code {
            0 => Ok(String::new()),
            1 => Ok(out
                .stdout
                .replace(&blob_str, "(snapshot)")
                .replace(&current_str, "(current)")),
            _ => Err(Error::Git {
                args: "diff --no-index".into(),
                code: out.code,
                stderr: out.stderr,
            }),
        }
    }

    /// Creates a repository in `dir` (and the directory itself when needed) and opens it.
    pub fn init_repo(&self, dir: &Path) -> Result<Repo> {
        fs::create_dir_all(dir)?;
        let out = self.run_in(dir, &args!["init"])?;
        if out.code != 0 {
            return Err(Error::Git {
                args: "init".into(),
                code: out.code,
                stderr: out.stderr,
            });
        }
        self.open(dir)
    }

    /// Reads a git config value, `None` when it is not set.
    pub fn config_get(&self, repo: Option<&Repo>, key: &str) -> Result<Option<String>> {
        let dir = repo.map(|r| r.root.as_path()).unwrap_or_else(|| Path::new("."));
        let r = self.raw(dir, &args!["config", "--get", key])?;
        if r.code == 0 {
            let v = decode(&r.stdout).trim().to_string();
            Ok((!v.is_empty()).then_some(v))
        } else {
            Ok(None)
        }
    }

    pub fn config_set(
        &self,
        repo: Option<&Repo>,
        key: &str,
        value: &str,
        global: bool,
    ) -> Result<CommandOutput> {
        let dir = repo.map(|r| r.root.as_path()).unwrap_or_else(|| Path::new("."));
        let mut a = args_v!["config"];
        if global {
            a.push("--global".into());
        }
        a.push(key.to_string());
        a.push(value.to_string());
        self.ok(dir, &a)
    }

    /// Writes a patch file: of a commit (`commit = Some(hash)`) or of the working tree changes
    /// against HEAD, limited to `paths` when given. Binary changes are included.
    pub fn create_patch(
        &self,
        repo: &Repo,
        paths: &[String],
        commit: Option<&str>,
        output: &Path,
    ) -> Result<CommandOutput> {
        let mut a = args_v!["diff", "--binary", "--full-index", "--no-color", "-M"];
        match commit {
            Some(h) => {
                let full = self.full_hash(repo, h)?;
                let parents = self.out(&repo.root, &args!["rev-list", "--parents", "-n", "1", &full])?;
                let parent = parents.split_whitespace().nth(1);
                match parent {
                    Some(p) => {
                        a.push(p.to_string());
                        a.push(full.clone());
                    }
                    None => {
                        a.push(EMPTY_TREE.to_string());
                        a.push(full.clone());
                    }
                }
            }
            None => a.push("HEAD".into()),
        }
        if !paths.is_empty() {
            a.push("--".into());
            a.extend(paths.iter().cloned());
        }
        let r = self.raw(&repo.root, &a)?;
        if r.code != 0 {
            return Err(Error::Git {
                args: a.join(" "),
                code: r.code,
                stderr: decode(&r.stderr),
            });
        }
        if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        fs::write(output, &r.stdout)?;
        Ok(CommandOutput {
            cmd: format!("git {} > {}", a.join(" "), output.display()),
            stdout: format!("{} ({} bytes)", output.display(), r.stdout.len()),
            stderr: String::new(),
            code: 0,
        })
    }

    /// Applies a patch file to the working tree (`git apply`, optionally three-way).
    pub fn apply_patch(&self, repo: &Repo, file: &Path, three_way: bool) -> Result<CommandOutput> {
        let mut a = args_v!["apply"];
        if three_way {
            a.push("--3way".into());
        }
        let full = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
        // Windows canonical paths start with \\?\ which git's shell cannot open.
        let text = full.to_string_lossy().to_string();
        a.push(text.strip_prefix(r"\\?\").unwrap_or(&text).to_string());
        self.ok(&repo.root, &a)
    }

    /// Adds paths to `.gitignore` in the repository root or to `.git/info/exclude`.
    pub fn ignore_paths(
        &self,
        repo: &Repo,
        paths: &[String],
        exclude: bool,
    ) -> Result<CommandOutput> {
        let (file, label) = if exclude {
            (repo.git_dir.join("info").join("exclude"), "info/exclude")
        } else {
            (repo.root.join(".gitignore"), ".gitignore")
        };
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut content = fs::read_to_string(&file).unwrap_or_default();
        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        let mut added = Vec::new();
        for p in paths {
            let cleaned = p.trim().trim_start_matches("./").replace('\\', "/");
            if cleaned.is_empty() {
                continue;
            }
            let mut line = format!("/{cleaned}");
            if line.starts_with('#') || line.starts_with('!') {
                line = format!("\\{line}");
            }
            if !content.lines().any(|l| l == line) {
                content.push_str(&line);
                content.push('\n');
                added.push(line);
            }
        }
        fs::write(&file, content)?;
        Ok(CommandOutput {
            cmd: format!("add to {label}"),
            stdout: added.join("\n"),
            stderr: String::new(),
            code: 0,
        })
    }

    /// URL of a remote, as configured.
    pub fn remote_url(&self, repo: &Repo, remote: &str) -> Option<String> {
        self.out(&repo.root, &args!["remote", "get-url", remote])
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }
}

/// Git LFS: inspect and manage large-file pointers through the git-lfs extension.
impl GitCliService {
    fn lfs_version_at(&self, dir: &Path) -> Option<String> {
        let out = self.run_in(dir, &args!["lfs", "version"]).ok()?;
        if out.code != 0 {
            return None;
        }
        let text = out.stdout.trim().to_string();
        (!text.is_empty()).then_some(text)
    }

    /// Version line of the installed git-lfs, or `None` when the subcommand is missing.
    pub fn lfs_version(&self) -> Option<String> {
        self.lfs_version_at(Path::new("."))
    }

    /// Patterns from tracked `.gitattributes` files plus the files and their fetch state.
    pub fn lfs_status(&self, repo: &Repo) -> Result<LfsStatus> {
        let mut status = LfsStatus::default();
        // Read the patterns from every tracked .gitattributes so they are shown
        // even before git-lfs is installed.
        let listed = self.out(&repo.root, &args!["ls-files", "-z"]).unwrap_or_default();
        for rel in listed
            .split('\0')
            .filter(|p| *p == ".gitattributes" || p.ends_with("/.gitattributes"))
        {
            let Ok(text) = fs::read_to_string(repo.root.join(rel)) else { continue };
            let dir = rel.trim_end_matches(".gitattributes").trim_end_matches('/');
            for pattern in parse_lfs_patterns(&text) {
                let pattern = if dir.is_empty() || pattern.starts_with('/') {
                    pattern
                } else {
                    format!("{dir}/{pattern}")
                };
                if !status.patterns.contains(&pattern) {
                    status.patterns.push(pattern);
                }
            }
        }
        status.version = self.lfs_version_at(&repo.root);
        if status.version.is_some() {
            let out = self.run_in(&repo.root, &args!["lfs", "ls-files", "--long", "--size"])?;
            if out.code != 0 {
                return Err(Error::Git {
                    args: "lfs ls-files".into(),
                    code: out.code,
                    stderr: out.stderr,
                });
            }
            status.files = parse_lfs_files(&out.stdout);
        }
        Ok(status)
    }

    /// Downloads the LFS objects needed by the current checkout.
    pub fn lfs_pull(&self, repo: &Repo) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["lfs", "pull"])
    }

    /// Downloads all LFS objects referenced by the current ref without checking out.
    pub fn lfs_fetch(&self, repo: &Repo) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["lfs", "fetch"])
    }

    /// Removes cached LFS objects that are not needed by recent commits.
    pub fn lfs_prune(&self, repo: &Repo) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["lfs", "prune"])
    }

    /// Adds a pattern to `.gitattributes` so matching files are stored as LFS pointers.
    pub fn lfs_track(&self, repo: &Repo, pattern: &str) -> Result<CommandOutput> {
        let pattern = pattern.trim();
        if pattern.is_empty() {
            return Err(Error::Invalid("Please enter a file pattern (e.g. *.bin)".into()));
        }
        self.ok(&repo.root, &args!["lfs", "track", pattern])
    }

    /// Removes a pattern from `.gitattributes` and from the LFS tracking list.
    pub fn lfs_untrack(&self, repo: &Repo, pattern: &str) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["lfs", "untrack", pattern])
    }

    /// Installs the LFS hooks/filters for this repository only.
    pub fn lfs_install(&self, repo: &Repo) -> Result<CommandOutput> {
        self.ok(&repo.root, &args!["lfs", "install", "--local"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_log_args() {
        let q = LogQuery {
            revs: LogQuery::ALL.iter().map(|s| s.to_string()).collect(),
            author: Some("Al".into()),
            grep: Some("fix".into()),
            since: Some("2024-01-01".into()),
            until: None,
            path: Some("src/main.rs".into()),
            limit: 50,
            skip: 10,
        };
        let a = GitCliService::log_args(&q);
        assert_eq!(a[0], "log");
        assert!(a.iter().any(|i| i == "--skip=10"));
        assert!(a.iter().any(|i| i == "--author=Al"));
        assert!(a.iter().any(|i| i == "--grep=fix"));
        assert!(a.iter().any(|i| i == "--branches"));
        assert!(a.iter().any(|i| i == "--since=2024-01-01"));
        let dash = a.iter().position(|x| x == "--").unwrap();
        assert_eq!(a[dash + 1], "src/main.rs");
        // Paths come after the revision arguments.
        assert!(a[..dash].iter().any(|i| i == "--branches"));
    }

    #[test]
    fn builds_blame_args_with_options() {
        let a = blame_args("src/a.txt", None, &BlameOptions::default());
        assert_eq!(a[..2], ["blame", "--porcelain"]);
        assert_eq!(a[a.len() - 2..], ["--", "src/a.txt"]);
        assert!(!a.iter().any(|i| i == "-w"));
        let options = BlameOptions {
            ignore_whitespace: true,
            ignore_revs_file: Some(" .git-blame-ignore-revs ".into()),
        };
        let a = blame_args("src/a.txt", Some("HEAD^"), &options);
        assert!(a.contains(&"-w".into()));
        let f = a
            .iter()
            .position(|x| x == "--ignore-revs-file")
            .expect("ignore revs flag");
        assert_eq!(a[f + 1], ".git-blame-ignore-revs");
        let dash = a.iter().position(|x| x == "--").unwrap();
        assert_eq!(a[dash - 1], "HEAD^");
    }

    #[test]
    fn parses_merge_output() {
        let raw = "a\n<<<<<<< Yours\nmine\n||||||| Base\nold\n=======\ntheirs\n>>>>>>> Theirs\nb\n";
        let segs = parse_merge(raw);
        assert_eq!(segs.len(), 3);
        assert!(matches!(&segs[0], MergeSegment::Text(t) if t == "a\n"));
        match &segs[1] {
            MergeSegment::Conflict {
                ours,
                base,
                theirs,
                resolved,
                ..
            } => {
                assert_eq!(
                    (ours.as_str(), base.as_str(), theirs.as_str()),
                    ("mine\n", "old\n", "theirs\n")
                );
                assert!(resolved.is_none());
            }
            other => panic!("expected a conflict, got {other:?}"),
        }
    }

    #[test]
    fn builds_push_and_pull_args_with_options() {
        assert_eq!(push_args("main", &PushOptions::default()), ["push"]);
        let o = PushOptions {
            remote: Some(" origin ".into()),
            set_upstream: true,
            force_with_lease: true,
            dry_run: true,
            tags: true,
        };
        assert_eq!(
            push_args("main", &o),
            [
                "push",
                "--force-with-lease",
                "--set-upstream",
                "--dry-run",
                "--tags",
                "origin",
                "main"
            ]
        );
        // A remote without a branch (detached or empty) never emits a bare
        // extra argument.
        let o = PushOptions { remote: Some("origin".into()), ..PushOptions::default() };
        assert_eq!(push_args("", &o), ["push", "origin"]);
        assert_eq!(pull_args(&PullOptions::default()), ["pull", "--no-rebase"]);
        let o = PullOptions { rebase: true, autostash: true, ff_only: false };
        assert_eq!(pull_args(&o), ["pull", "--rebase", "--autostash"]);
        let o = PullOptions { rebase: false, autostash: false, ff_only: true };
        assert_eq!(pull_args(&o), ["pull", "--no-rebase", "--ff-only"]);
    }

    #[test]
    fn paths_compare_case_insensitively_on_windows() {
        if cfg!(windows) {
            assert!(same_path("D:\\Repo\\", "d:/repo"));
        }
        assert!(!same_path("D:/Repo", "D:/Other"));
    }

    #[test]
    fn posix_shell_quoting_preserves_spaces_and_apostrophes() {
        assert_eq!(
            quote_posix_shell("/Users/me/Library/Application Support/gitloom-editor/noop.sh"),
            "'/Users/me/Library/Application Support/gitloom-editor/noop.sh'"
        );
        assert_eq!(quote_posix_shell("/tmp/it's here"), "'/tmp/it'\\''s here'");
    }

    #[test]
    fn builds_pull_request_review_merge_and_checks_args() {
        let (tool, args) = GitCliService::pr_checks_cli(false, "12");
        assert_eq!(tool, "gh");
        assert_eq!(args, ["pr", "checks", "12"]);
        let (tool, args) = GitCliService::pr_checks_cli(true, "12");
        assert_eq!(tool, "glab");
        assert_eq!(args[0], "api");
        assert_eq!(args[1], "projects/:id/merge_requests/12/pipelines");

        let (_, args) = GitCliService::pr_review_cli(false, "7", "approve", "").unwrap();
        assert_eq!(args, ["pr", "review", "7", "--approve"]);
        let (_, args) =
            GitCliService::pr_review_cli(false, "7", "request_changes", "needs tests").unwrap();
        assert_eq!(
            args,
            ["pr", "review", "7", "--request-changes", "--body", "needs tests"]
        );
        let (_, args) = GitCliService::pr_review_cli(false, "7", "comment", "hi").unwrap();
        assert_eq!(args, ["pr", "review", "7", "--comment", "--body", "hi"]);
        let (_, args) = GitCliService::pr_review_cli(true, "7", "comment", "hi").unwrap();
        assert_eq!(args, ["mr", "note", "7", "--message", "hi"]);
        assert!(GitCliService::pr_review_cli(true, "7", "request_changes", "no").is_none());

        let (_, args) = GitCliService::pr_merge_cli(false, "7", "merge");
        assert_eq!(args, ["pr", "merge", "7", "--merge"]);
        let (_, args) = GitCliService::pr_merge_cli(false, "7", "squash");
        assert_eq!(args, ["pr", "merge", "7", "--squash"]);
        let (_, args) = GitCliService::pr_merge_cli(true, "7", "rebase");
        assert_eq!(args, ["mr", "merge", "7", "--yes", "--rebase"]);
    }

    #[test]
    fn parses_lfs_ls_files_and_gitattributes_patterns() {
        let files = parse_lfs_files(
            "c775e7b757ede630cd0aa1113bd102661ab38829ca52a6422ab782862f268646 * a.bin (10 B)\n\
             0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef - dir/my file.bin (1.2 MB)\n",
        );
        assert_eq!(files.len(), 2);
        assert!(files[0].downloaded);
        assert_eq!(files[0].path, "a.bin");
        assert_eq!(files[0].size, "10 B");
        assert!(!files[1].downloaded);
        assert_eq!(files[1].path, "dir/my file.bin");
        assert_eq!(files[1].size, "1.2 MB");
        assert_eq!(files[0].oid.len(), 64);

        let patterns = parse_lfs_patterns(
            "# comment\n*.bin filter=lfs diff=lfs merge=lfs -text\n\"my file.bin\" filter=lfs -text\n*.txt text\n",
        );
        assert_eq!(patterns, ["*.bin", "my file.bin"]);
    }
}
