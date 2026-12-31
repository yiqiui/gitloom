//! Plain data shared between the git layer and the UI.

use std::path::PathBuf;

/// An open repository: the work tree root and the git directory that belongs to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repo {
    pub root: PathBuf,
    pub git_dir: PathBuf,
}

impl Repo {
    pub fn name(&self) -> String {
        self.root
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.root.display().to_string())
    }

    pub fn display(&self) -> String {
        self.root.display().to_string()
    }
}

/// One line of `git status --porcelain=v2`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileEntry {
    pub path: String,
    pub old_path: Option<String>,
    /// Index status (`X` in porcelain v2).
    pub index: char,
    /// Work tree status (`Y` in porcelain v2).
    pub work: char,
}

impl FileEntry {
    pub fn untracked(&self) -> bool {
        self.index == '?'
    }

    pub fn conflicted(&self) -> bool {
        matches!(
            (self.index, self.work),
            ('D', 'D')
                | ('A', 'U')
                | ('U', 'D')
                | ('U', 'A')
                | ('D', 'U')
                | ('A', 'A')
                | ('U', 'U')
        )
    }

    pub fn staged(&self) -> bool {
        !matches!(self.index, '.' | '?' | '!' | 'U') && !self.conflicted()
    }

    pub fn work_changed(&self) -> bool {
        !matches!(self.work, '.' | '?' | '!' | 'U') && !self.conflicted()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InProgress {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

impl InProgress {
    pub fn label(self) -> &'static str {
        match self {
            InProgress::Merge => "Merge",
            InProgress::Rebase => "Rebase",
            InProgress::CherryPick => "Cherry-pick",
            InProgress::Revert => "Revert",
        }
    }

    pub fn can_skip(self) -> bool {
        self != InProgress::Merge
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepoStatus {
    pub branch: Option<String>,
    pub detached: bool,
    /// `None` while the branch is unborn.
    pub oid: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<FileEntry>,
    pub in_progress: Option<InProgress>,
}

impl RepoStatus {
    pub fn head(&self) -> String {
        self.oid.clone().unwrap_or_default()
    }

    pub fn has_changes(&self) -> bool {
        !self.files.is_empty()
    }

    pub fn conflicts(&self) -> Vec<String> {
        self.files
            .iter()
            .filter(|f| f.conflicted())
            .map(|f| f.path.clone())
            .collect()
    }

    pub fn staged_paths(&self) -> Vec<String> {
        self.files
            .iter()
            .filter(|f| f.staged())
            .map(|f| f.path.clone())
            .collect()
    }
}

/// One row of the Commit tool window. A file with both staged and unstaged edits produces two
/// entries, exactly like IntelliJ IDEA.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChangeEntry {
    pub path: String,
    pub old_path: Option<String>,
    pub staged: bool,
    pub untracked: bool,
    pub conflicted: bool,
    pub added: bool,
    pub deleted: bool,
    pub renamed: bool,
}

impl ChangeEntry {
    pub fn key(&self) -> (String, bool, bool) {
        (self.path.clone(), self.staged, self.untracked)
    }

    pub fn file_name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    pub fn parent_dir(&self) -> String {
        match self.path.rfind('/') {
            Some(i) => replace_separator(&self.path[..i]),
            None => String::new(),
        }
    }

    pub fn display_path(&self) -> String {
        replace_separator(&self.path)
    }
}

pub fn replace_separator(p: &str) -> String {
    if std::path::MAIN_SEPARATOR == '/' {
        p.to_string()
    } else {
        p.replace('/', std::path::MAIN_SEPARATOR_STR)
    }
}

/// Groups the changed files the way IDEA does: merge conflicts, staged, changes, unversioned.
pub fn change_entries(status: &RepoStatus) -> Vec<ChangeEntry> {
    let mut conflicts = Vec::new();
    let mut staged = Vec::new();
    let mut changes = Vec::new();
    let mut untracked = Vec::new();
    for f in &status.files {
        if f.conflicted() {
            conflicts.push(ChangeEntry {
                path: f.path.clone(),
                old_path: f.old_path.clone(),
                conflicted: true,
                ..ChangeEntry::default()
            });
            continue;
        }
        if f.staged() {
            staged.push(ChangeEntry {
                path: f.path.clone(),
                old_path: f.old_path.clone(),
                staged: true,
                added: f.index == 'A',
                deleted: f.index == 'D',
                renamed: f.old_path.is_some(),
                ..ChangeEntry::default()
            });
        }
        if f.untracked() {
            untracked.push(ChangeEntry {
                path: f.path.clone(),
                untracked: true,
                added: true,
                ..ChangeEntry::default()
            });
        } else if f.work_changed() {
            changes.push(ChangeEntry {
                path: f.path.clone(),
                old_path: f.old_path.clone(),
                deleted: f.work == 'D',
                renamed: f.old_path.is_some(),
                ..ChangeEntry::default()
            });
        }
    }
    let mut out = conflicts;
    out.extend(staged);
    out.extend(changes);
    out.extend(untracked);
    out
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
    pub subject: String,
    pub body: String,
    pub author_name: String,
    pub author_email: String,
    pub author_time: i64,
    pub committer_name: String,
    pub committer_email: String,
    pub commit_time: i64,
    /// Refs pointing at this commit, as printed by `%D` (e.g. `HEAD -> main`, `tag: v1.0`).
    pub refs: Vec<String>,
}

impl Commit {
    pub fn short_hash(&self) -> &str {
        &self.hash[..self.hash.len().min(9)]
    }

    pub fn message(&self) -> String {
        if self.body.is_empty() {
            self.subject.clone()
        } else {
            format!("{}\n\n{}", self.subject, self.body)
        }
    }

    /// `HEAD -> main` becomes `main`.
    pub fn clean_refs(&self) -> Vec<String> {
        self.refs
            .iter()
            .map(|r| r.strip_prefix("HEAD -> ").unwrap_or(r).trim().to_string())
            .collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub r#ref: String,
    pub is_remote: bool,
    pub remote: Option<String>,
    pub head: String,
    pub current: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub gone: bool,
    pub time: i64,
    pub subject: String,
    /// Checked out in another work tree, so it cannot be checked out here.
    pub worktree: bool,
}

impl Branch {
    pub fn short_head(&self) -> &str {
        &self.head[..self.head.len().min(9)]
    }

    pub fn local_name(&self) -> &str {
        self.name.split_once('/').map(|(_, n)| n).unwrap_or(&self.name)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BranchInfo {
    pub branches: Vec<Branch>,
    pub worktrees: Vec<Worktree>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Worktree {
    pub path: String,
    pub head: String,
    pub branch: Option<String>,
    pub detached: bool,
    pub bare: bool,
    pub main: bool,
    pub locked: bool,
    pub prunable: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    pub fetch_url: String,
    pub push_url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    /// The object the tag ref points to (the tag object itself when annotated).
    pub hash: String,
    /// The commit the tag refers to.
    pub commit: String,
    pub annotated: bool,
    pub time: i64,
    pub tagger: String,
}

impl Tag {
    pub fn short_commit(&self) -> &str {
        &self.commit[..self.commit.len().min(9)]
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stash {
    pub index: usize,
    pub hash: String,
    pub parents: Vec<String>,
    pub time: i64,
    pub message: String,
    pub author: String,
}

impl Stash {
    pub fn spec(&self) -> String {
        format!("stash@{{{}}}", self.index)
    }

    pub fn short_hash(&self) -> &str {
        &self.hash[..self.hash.len().min(9)]
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileChange {
    pub status: char,
    pub path: String,
    pub old_path: Option<String>,
}

impl FileChange {
    pub fn file_name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryEntry {
    pub commit: Commit,
    pub change: Option<FileChange>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlameLine {
    pub hash: String,
    pub author: String,
    pub author_mail: String,
    pub time: i64,
    pub summary: String,
    pub line_no: usize,
    pub content: String,
}

impl BlameLine {
    pub fn short_hash(&self) -> &str {
        &self.hash[..self.hash.len().min(9)]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Ours,
    Theirs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergeSegment {
    Text(String),
    Conflict {
        ours: String,
        base: String,
        theirs: String,
        resolved: Option<Side>,
        /// Manually edited line-level result; takes precedence over `resolved`.
        custom: Option<String>,
    },
}

impl MergeSegment {
    pub fn resolved_text(&self) -> Option<&str> {
        match self {
            MergeSegment::Text(t) => Some(t),
            MergeSegment::Conflict { custom, ours, theirs, resolved, .. } => custom
                .as_deref()
                .or_else(|| match resolved {
                    Some(Side::Ours) => Some(ours.as_str()),
                    Some(Side::Theirs) => Some(theirs.as_str()),
                    None => None,
                }),
        }
    }

    /// Keep a selected side or manual edit while (re)calculating other hunks.
    pub fn refresh_conflict_text(&mut self, fresh: &str) {
        if let MergeSegment::Conflict { ours, .. } = self {
            *ours = fresh.to_string();
        }
    }
}

/// Writes the merged result. Unresolved conflicts keep the diff3 markers, like git would.
pub fn merge_text(segments: &[MergeSegment]) -> String {
    let mut out = String::new();
    for seg in segments {
        match seg {
            MergeSegment::Text(t) => out.push_str(t),
            MergeSegment::Conflict { custom, ours, base, theirs, resolved } => {
                if let Some(text) = custom {
                    out.push_str(text);
                } else {
                    match resolved {
                        Some(Side::Ours) => out.push_str(ours),
                        Some(Side::Theirs) => out.push_str(theirs),
                        None => {
                            out.push_str("<<<<<<< Yours\n");
                            out.push_str(ours);
                            out.push_str("||||||| Base\n");
                            out.push_str(base);
                            out.push_str("=======\n");
                            out.push_str(theirs);
                            out.push_str(">>>>>>> Theirs\n");
                        }
                    }
                }
            }
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandOutput {
    /// Human readable form, e.g. `D:\repo - git commit -m ...`.
    pub cmd: String,
    pub stdout: String,
    pub stderr: String,
    pub code: i32,
}

/// What to diff. All git access goes through `service::file_diff`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum DiffSpec {
    #[default]
    None,
    /// Staged: HEAD to index. Unstaged: index to work tree.
    Work { path: String, staged: bool },
    Untracked { path: String },
    Revisions {
        a: String,
        b: String,
        path: String,
        old_path: Option<String>,
        status: char,
    },
}

impl DiffSpec {
    pub fn path(&self) -> &str {
        match self {
            DiffSpec::None => "",
            DiffSpec::Work { path, .. } | DiffSpec::Untracked { path } | DiffSpec::Revisions { path, .. } => {
                path
            }
        }
    }

    pub fn status(&self) -> char {
        match self {
            DiffSpec::None => 'M',
            DiffSpec::Work { staged, .. } => {
                if *staged {
                    'S'
                } else {
                    'M'
                }
            }
            DiffSpec::Untracked { .. } => 'A',
            DiffSpec::Revisions { status, .. } => *status,
        }
    }
}

/// A diff request plus the whitespace policy it was made with (0 none, 1 at EOL, 2 all)
/// and the number of context lines shown around each hunk.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct DiffRequest {
    pub spec: DiffSpec,
    pub ws: u8,
    pub ctx: u8,
}

impl DiffRequest {
    pub fn new(spec: DiffSpec) -> Self {
        DiffRequest { spec, ws: 0, ctx: 3 }
    }
}

fn local(unix: i64) -> chrono::DateTime<chrono::Local> {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(unix, 0)
        .single()
        .unwrap_or_else(chrono::Local::now)
}

/// Files affected by each reset mode. `partial` also means the snapshot is
/// incomplete (or has an in-progress operation); hide exact counts in the UI.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResetImpact {
    pub partial: bool,
    pub staged: usize,
    pub dirty: usize,
    pub untracked: usize,
    pub conflict: usize,
}

/// Reset does not inspect untracked files. Never present this as an exhaustive
/// desktop cleanup count (or claim untracked files are always kept).
pub fn reset_impact(status: &RepoStatus, _partial: bool) -> ResetImpact {
    let mut out = ResetImpact::default();
    for f in &status.files {
        if f.conflicted() { out.conflict += 1; }
        else {
            if f.staged() { out.staged += 1; }
            if f.work_changed() { out.dirty += 1; }
            if f.untracked() { out.untracked += 1; }
        }
    }
    out
}

pub fn format_date_time(unix: i64) -> String {
    local(unix).format("%Y-%m-%d %H:%M").to_string()
}

/// Formats like the IDEA log: time only for today, weekday inside the last week, then dates.
pub fn format_log_date(unix: i64) -> String {
    use chrono::Datelike;
    let d = local(unix);
    let today = chrono::Local::now().date_naive();
    let days = (today - d.date_naive()).num_days();
    if days == 0 {
        d.format("%H:%M").to_string()
    } else if days > 0 && days < 7 {
        d.format("%a %H:%M").to_string()
    } else if d.year() == today.year() {
        d.format("%b %d %H:%M").to_string()
    } else {
        d.format("%b %d, %Y").to_string()
    }
}
