//! GPUI application state and background Git service bridge.
//! Reuses `gitloom-core` services and executor without duplicating any Git logic.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gitloom_core::diff::{side_by_side, FileDiff, SideRow};
use gitloom_core::executor::Executor;
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::{
    change_entries, format_log_date, BlameLine, Branch, BranchInfo, ChangeEntry, Commit,
    CommandOutput, DiffRequest, DiffSpec, InProgress, MergeSegment, Repo, RepoStatus,
};
use gitloom_core::service::{
    CommitOptions, GitCliService, LogQuery, Progress, RebaseAction, RebaseStep,
    RepoService, Submodule, ThreeWay, EMPTY_TREE,
};
use gitloom_core::settings::{Settings, UpdatePolicy};
use gitloom_core::commit_menu::{commit_commands, default_shortcut};
use gpui_kit::gpui::{App, Context};
use crate::GitLoomApp;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Commit,
    Log,
    Blame,
    Branches,
    Worktree,
    Stashes,
    Tags,
    Remotes,
    Submodules,
    PullRequests,
    Console,
    Settings,
}

impl Tab {
    pub fn label(self) -> String {
        match self {
            Tab::Commit => tr("Commit"),
            Tab::Log => tr("Git"),
            Tab::Blame => tr("Blame"),
            Tab::Branches => tr("Branches"),
            Tab::Worktree => tr("Worktree"),
            Tab::Stashes => tr("Stash"),
            Tab::Tags => tr("Tags"),
            Tab::Remotes => tr("Remotes"),
            Tab::Submodules => tr("Modules"),
            Tab::PullRequests => "PRs".to_string(),
            Tab::Console => tr("Console"),
            Tab::Settings => tr("Settings"),
        }
    }
}

pub struct GitEvent {
    pub ticket: u64,
    pub key: String,
    pub value: Box<dyn std::any::Any + Send>,
    /// Read-only results from an older refresh must not overwrite a newer repository view.
    pub epoch: u64,
}

/// The file revision that inline blame annotations were requested for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffBlameTarget {
    pub path: String,
    pub revision: Option<String>,
}

fn blame_target(spec: &DiffSpec) -> Option<DiffBlameTarget> {
    match spec {
        // A staged diff is HEAD -> index, while `git blame` reads the work
        // tree. Hiding annotations there is better than attributing them to
        // the wrong line after an insertion.
        DiffSpec::Work { path, staged: false } => Some(DiffBlameTarget {
            path: path.clone(),
            revision: None,
        }),
        DiffSpec::Revisions { b, path, .. } => Some(DiffBlameTarget {
            path: path.clone(),
            revision: Some(b.clone()),
        }),
        _ => None,
    }
}

fn blame_matches(line: &BlameLine, text: &str) -> bool {
    line.content.trim_end_matches('\r') == text.trim_end_matches('\r')
}

/// A compact edit of the result, not a replacement for the three stored stages.
/// Unapplied edits stay in the resolver; refreshing merges preserves the choices.
#[derive(Clone, Debug)]
pub struct FileConflict {
    pub path: String,
    pub segments: Vec<MergeSegment>,
    pub selected_line: Option<usize>,
    pub editing: bool,
}

impl FileConflict {
    pub fn from_segments(path: String, segments: Vec<MergeSegment>) -> Self {
        Self { path, segments, selected_line: None, editing: false }
    }

    pub fn conflict_count(&self) -> usize {
        self.segments.iter().filter(|s| matches!(s, MergeSegment::Conflict { .. })).count()
    }

    pub fn pending(&self) -> usize {
        self.segments.iter().filter(|s| matches!(s, MergeSegment::Conflict { resolved: None, custom: None, .. })).count()
    }

    pub fn text(&self) -> String {
        gitloom_core::model::merge_text(&self.segments)
    }

    pub fn pick_hunk(&mut self, index: usize, resolution: Option<gitloom_core::model::Side>) -> bool {
        let Some(MergeSegment::Conflict { resolved, custom, .. }) = self.segments.get_mut(index) else {
            return false;
        };
        *custom = None;
        *resolved = resolution;
        true
    }
}

pub struct GitLoomState {
    pub settings: Settings,
    pub service: GitCliService,
    pub repo: Option<Repo>,
    pub status: RepoStatus,
    pub changes: Vec<ChangeEntry>,
    pub commits: Vec<Commit>,
    pub branches: Vec<Branch>,
    pub worktrees: Vec<gitloom_core::model::Worktree>,
    pub stashes: Vec<gitloom_core::model::Stash>,
    pub tags: Vec<gitloom_core::model::Tag>,
    pub remotes: Vec<gitloom_core::model::Remote>,
    pub submodules: Vec<Submodule>,
    pub pr_list: String,
    pub log_filter: String,
    /// Search every local/remote branch and tag for History instead of only HEAD.
    pub log_all_branches: bool,
    pub active_tab: Tab,
    pub selected_change: Option<ChangeEntry>,
    pub selected_commit: Option<Commit>,
    pub commit_files: Vec<gitloom_core::model::FileChange>,
    pub diff: Option<FileDiff>,
    /// True only while a diff request is actually in flight. A selected commit
    /// without a selected file has no request and must not look like loading.
    pub diff_loading: bool,
    /// Side-by-side layout is computed once per loaded diff, not on every frame.
    pub diff_side_rows: Vec<Vec<SideRow>>,
    pub diff_empty: bool,
    pub diff_blame: Vec<BlameLine>,
    pub diff_blame_line: Option<u32>,
    pub diff_blame_target: Option<DiffBlameTarget>,
    pub blame: Vec<BlameLine>,
    pub blame_path: Option<String>,
    /// When set, the log query follows this path instead of the repository log.
    pub follow_path: Option<String>,
    /// Editable interactive-rebase plan, oldest commit first.
    pub rebase_plan: Vec<RebaseStep>,
    pub commit_message: String,
    /// One-shot: the next commit from the Commit view amends HEAD.
    pub amend: bool,
    pub console: Vec<(bool, String)>,
    pub notice: Option<String>,
    pub error: Option<String>,
    pub loading: bool,
    pub changelists: HashMap<String, String>,
    pub prompt: Option<(String, String, String)>,
    /// Bumped whenever a prompt opens so the view knows to replace (and focus)
    /// the shared input widget with the new prompt's initial text.
    pub prompt_version: u64,
    pub confirm: Option<(String, String, String)>,
    pub menu: Option<String>,
    /// Commit and its window-space position while the log context menu is open.
    pub context_menu: Option<(Commit, gpui_kit::gpui::Point<gpui_kit::gpui::Pixels>)>,
    /// Full conflict set for the conflict resolver.
    pub conflict_paths: Vec<String>,
    pub conflict_selected: usize,
    pub conflict_three_way: Option<ThreeWay>,
    /// Selected hunk editing state, keyed by path and latest request generation.
    pub conflict_file: Option<FileConflict>,
    pub conflict_resolver_open: bool,
    pub conflict_error: Option<String>,
    pub editing_line: Option<usize>,
    pub conflict_loading: bool,
    conflict_seq: u64,
    pub conflict_drafts: HashMap<String, FileConflict>,
    pub conflict_status: HashMap<String, &'static str>,
    /// Resolved path awaiting a shift-click bulk action, if any.
    pub conflict_marked: Vec<String>,
    /// Revision the next created branch/tag should start from.
    pub history_base: Option<String>,
    history_op: Option<(u64, String)>,
    pub commit_menu: Vec<gitloom_core::commit_menu::CommitCommand>,
    pub clipboard_hash: Option<String>,
    pub conflict_notice: Option<String>,
    conflict_resolve_seq: u64,
    event_seq: u64,
    pub clipboard_subject: Option<String>,
    pub sidebar_groups: HashMap<String, bool>,
    pub conflicts: Vec<String>,
    pub conflict_text: String,
    pub input: String,
    /// Action whose shortcut is being recorded in the keymap prompt.
    pub keymap_action: Option<String>,
    /// Settings sub-page: appearance, git, languages, keymap, hooks, about
    pub settings_tab: String,
    pub pending_save: bool,
    pub update_entries: Vec<crate::updates::ReleaseEntry>,
    pub update_error: Option<String>,
    pub update_expanded: Option<usize>,
    pub update_checked: bool,
    pub update_loading: bool,
    epoch: u64,
    diff_blame_seq: u64,
    blame_seq: u64,
    pending: usize,
    events: Arc<Mutex<Vec<GitEvent>>>,
    executor: Executor<GitEvent>,
}

impl GitLoomState {
    pub fn new(_cx: &mut App, dirty: Arc<AtomicBool>) -> Self {
        let mut settings = Settings::load();
        if settings.custom_theme.preset == "midnight" && settings.custom_theme.background.eq_ignore_ascii_case("#0F1B24") {
            settings.custom_theme.preset = "idea-dark".into();
            settings.custom_theme.background = "#2B2D30".into();
            settings.custom_theme.panel = "#3C3F41".into();
            settings.custom_theme.accent = "#4C8BF5".into();
            settings.custom_theme.text = "#BBBBBB".into();
            settings.custom_theme.button = "#3C3F41".into();
            settings.custom_theme.border = "#4B4E51".into();
        }
        gitloom_core::i18n::set_lang(settings.lang);
        let service = Self::make_service(&settings);
        let (executor, _rx) = Executor::channel(move || dirty.store(true, Ordering::Release));
        let mut state = Self {
            settings,
            service,
            repo: None,
            status: RepoStatus::default(),
            changes: Vec::new(),
            commits: Vec::new(),
            branches: Vec::new(),
            worktrees: Vec::new(),
            stashes: Vec::new(),
            tags: Vec::new(),
            remotes: Vec::new(),
            submodules: Vec::new(),
            pr_list: String::new(),
            log_filter: String::new(),
            log_all_branches: true,
            active_tab: Tab::Commit,
            selected_change: None,
            selected_commit: None,
            commit_files: Vec::new(),
            diff: None,
            diff_loading: false,
            diff_side_rows: Vec::new(),
            diff_empty: false,
            diff_blame: Vec::new(),
            diff_blame_line: None,
            diff_blame_target: None,
            blame: Vec::new(),
            blame_path: None,
            follow_path: None,
            rebase_plan: Vec::new(),
            commit_message: String::new(),
        amend: false,
            console: Vec::new(),
            notice: None,
            error: None,
            loading: false,
            changelists: HashMap::new(),
            prompt: None,
            prompt_version: 0,
            confirm: None,
            menu: std::env::var("GITLOOM_MENU").ok(),
            context_menu: None,
            conflict_paths: Vec::new(),
            conflict_selected: 0,
            conflict_three_way: None,
            conflict_file: None,
            conflict_resolver_open: false,
            conflict_error: None,
            conflict_loading: false,
            conflict_seq: 0,
            conflict_resolve_seq: 0,
            event_seq: 0,
            history_op: None,
            commit_menu: Vec::new(),
            clipboard_hash: None,
            editing_line: None,
            conflict_notice: None,
            conflict_drafts: HashMap::new(),
            conflict_status: HashMap::new(),
            conflict_marked: Vec::new(),
            history_base: None,
            clipboard_subject: None,
            sidebar_groups: HashMap::from([
                ("branches".to_string(), true),
                ("tags".to_string(), true),
                ("stashes".to_string(), true),
            ]),
            conflicts: Vec::new(),
            conflict_text: String::new(),
            input: String::new(),
            keymap_action: None,
            settings_tab: "appearance".to_string(),
            pending_save: false,
            update_entries: Vec::new(),
            update_error: None,
            update_expanded: None,
            update_checked: false,
            update_loading: false,
            epoch: 0,
            diff_blame_seq: 0,
            blame_seq: 0,
            pending: 0,
            events: Arc::new(Mutex::new(Vec::new())),
            executor,
        };
        if let Ok(t) = std::env::var("GITLOOM_TAB") {
            state.active_tab = match t.as_str() {
                "log" => Tab::Log,
                "blame" => Tab::Blame,
                "branches" => Tab::Branches,
                "worktree" => Tab::Worktree,
                "stashes" => Tab::Stashes,
                "tags" => Tab::Tags,
                "remotes" => Tab::Remotes,
                "submodules" => Tab::Submodules,
                "prs" => Tab::PullRequests,
                "console" => Tab::Console,
                "settings" => Tab::Settings,
                _ => Tab::Commit,
            };
        }
        state.changelists = state.settings.file_changelists.clone();
        state.settings_tab = state.settings.settings_tab.clone();
        if let Ok(cat) = std::env::var("GITLOOM_SETTINGS_TAB") {
            state.settings_tab = cat;
        }
        let repo = std::env::var("GITLOOM_REPOS")
            .ok()
            .and_then(|v| {
                v.split(',')
                    .next()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
            })
            .or_else(|| state.settings.open_repos.first().map(PathBuf::from));
        if let Some(path) = repo {
            if path.exists() {
                state.open_repo(path);
            }
        }
        if state.settings.auto_check_updates
            && std::env::var_os("GITLOOM_NO_UPDATE_CHECK").is_none()
        {
            state.check_updates();
        }
        state
    }

    fn make_service(s: &Settings) -> GitCliService {
        GitCliService::new(s.git())
            .with_credential_prompt(s.credential_prompt)
            .with_proxy(s.proxy.clone())
            .with_ssh_key(s.ssh_key.clone())
    }

    pub fn rebuild_service(&mut self) {
        self.service = Self::make_service(&self.settings);
    }

    pub fn save_settings(&mut self) {
        let _ = self.settings.save();
        gitloom_core::i18n::set_lang(self.settings.lang);
    }

    pub fn spawn<F, V>(&mut self, key: impl Into<String>, job: F)
    where
        F: FnOnce(&GitCliService, &Repo) -> gitloom_core::Result<V> + Send + 'static,
        V: Send + 'static,
    {
        let Some(repo) = self.repo.clone() else { return };
        let svc = self.service.clone();
        let key = key.into();
        let epoch = self.epoch;
        let events = self.events.clone();
        self.event_seq = self.event_seq.wrapping_add(1);
        let ticket = self.event_seq;
        self.pending += 1;
        self.loading = true;
        self.executor.spawn(0, move || {
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&svc, &repo)))
                    .unwrap_or_else(|e| {
                        let msg = e
                            .downcast_ref::<&str>()
                            .copied()
                            .or_else(|| e.downcast_ref::<String>().map(|s| s.as_str()))
                            .unwrap_or("background job panicked");
                        let msg = tr(msg);
                        Err(gitloom_core::Error::Invalid(trf(
                            "Internal error: {message}",
                            &[("message", msg.as_str())],
                        )))
                    });
            let value: Box<dyn std::any::Any + Send> = Box::new(result);
            let key = if key.starts_with("op:resolve:") {
            // Closed modal edits never target a later merge operation.
            format!("op:resolve:{ticket}")
        } else { key };
            if let Ok(mut q) = events.lock() {
                q.push(GitEvent { ticket, key: key.clone(), value, epoch });
            }
            GitEvent {
                ticket,
                key: String::new(),
                value: Box::new(()),
                epoch,
            }
        });
    }

    /// Run an app-wide job (no repository required). `updates` is exempt from
    /// repository-epoch invalidation: opening another repository must not throw
    /// away an in-flight release check.
    pub fn check_updates(&mut self) {
        if self.update_loading {
            return;
        }
        let source = crate::updates::source_id(&self.settings.update_source).to_string();
        self.update_loading = true;
        self.update_error = None;
        self.pending += 1;
        self.loading = true;
        let events = self.events.clone();
        let epoch = self.epoch;
        self.executor.spawn(0, move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                crate::updates::fetch(&source)
            }))
            .unwrap_or_else(|_| Err("Update check panicked".to_string()));
            let value: Box<dyn std::any::Any + Send> = Box::new(result);
            if let Ok(mut q) = events.lock() {
                q.push(GitEvent {
                    ticket: 0,
                    key: "updates".to_string(),
                    value,
                    epoch,
                });
            }
            GitEvent {
                ticket: 0,
                key: String::new(),
                value: Box::new(()),
                epoch,
            }
        });
    }

    /// Replace the blame cache for the diff currently on screen. A new target
    /// invalidates any in-flight request for the previous file.
    fn set_diff_blame_target(&mut self, target: Option<DiffBlameTarget>) {
        self.diff_blame.clear();
        self.diff_blame_line = None;
        self.diff_blame_seq = self.diff_blame_seq.wrapping_add(1);
        self.diff_blame_target = target;
        self.request_diff_blame();
    }

    fn request_diff_blame(&mut self) {
        if !self.settings.inline_blame {
            return;
        }
        let Some(target) = self.diff_blame_target.clone() else {
            return;
        };
        self.diff_blame_seq = self.diff_blame_seq.wrapping_add(1);
        let ticket = self.diff_blame_seq;
        let path = target.path;
        let revision = target.revision;
        self.spawn(format!("diff_blame:{ticket}"), move |s, r| {
            s.blame(r, &path, revision.as_deref())
        });
    }

    /// Pick the first attributable line so the feature is visible without a
    /// click. Added/removed lines win over plain context when both exist.
    fn seed_diff_blame_line(&mut self) {
        if !self.settings.inline_blame || self.diff_blame_line.is_some() {
            return;
        }
        let Some(diff) = self.diff.as_ref() else {
            return;
        };
        for changed_only in [true, false] {
            for line in diff.hunks.iter().flat_map(|h| h.lines.iter()) {
                if changed_only && line.kind == gitloom_core::diff::LineKind::Context {
                    continue;
                }
                let Some(no) = line.new_no else {
                    continue;
                };
                let known = self.diff_blame.iter().any(|b| {
                    b.line_no == no as usize && blame_matches(b, &line.text)
                });
                if known {
                    self.diff_blame_line = Some(no);
                    return;
                }
            }
        }
    }

    pub fn select_diff_blame_line(&mut self, line_no: u32) {
        self.diff_blame_line = Some(line_no);
    }

    /// The annotation for a diff row, only when the blame line really belongs
    /// to the text currently shown at that line number.
    pub fn blame_annotation(&self, line_no: Option<u32>, text: &str) -> Option<&BlameLine> {
        if !self.settings.inline_blame {
            return None;
        }
        let line_no = line_no?;
        self.diff_blame
            .iter()
            .find(|b| b.line_no == line_no as usize && blame_matches(b, text))
    }

    pub fn run_op<F>(&mut self, job: F)
    where
        F: FnOnce(&GitCliService, &Repo) -> gitloom_core::Result<CommandOutput> + Send + 'static,
    {
        self.spawn("op", job);
    }

    /// A history operation changes the branches or the working tree. Do not
    /// apply its outcome to another repository selected while Git was running.
    pub fn launch_history<F>(&mut self, action: &str, job: F)
    where
        F: FnOnce(&GitCliService, &Repo) -> gitloom_core::Result<CommandOutput> + Send + 'static,
    {
        self.history_op = Some((self.epoch, action.to_string()));
        self.spawn(format!("op:_history_{action}"), job);
    }
    pub fn set_clipboard(&mut self, text: String, cx: &mut Context<GitLoomApp>) {
        cx.write_to_clipboard(gpui_kit::gpui::ClipboardItem::new_string(text));
        self.clipboard_hash = None;
        self.clipboard_subject = None;
        self.notice = Some(tr("Copied to clipboard"));
    }
    pub fn show_context_menu(&mut self, commit: Commit, position: gpui_kit::gpui::Point<gpui_kit::gpui::Pixels>, cx: &mut Context<GitLoomApp>) {
        // A right-click selects the commit just like a left click, so keyboard
        // actions and the detail pane always refer to the row the menu is on.
        // Compute availability first: select_commit starts a background job,
        // and a snapshot taken after it would be disabled until that job ends.
        let menu = self.history_commands(&commit);
        self.select_commit(commit.clone());
        self.context_menu = Some((commit.clone(), position));
        self.commit_menu = menu;
        cx.notify();
    }
    fn history_commands(&self, commit: &Commit) -> Vec<gitloom_core::commit_menu::CommitCommand> {
        let full = commit.hash.len() >= 40 && commit.parents.len() == 1;
        let mut out = commit_commands(&commit.hash, &commit.subject, full);
        let merging = self.status.in_progress.is_some();
        for cmd in &mut out {
            let allowed = match cmd.action.split_once(':').map(|x| x.0).unwrap_or_default() {
                gitloom_core::commit_menu::COMMAND_CHERRY | gitloom_core::commit_menu::COMMAND_REVERT => !self.pending_operations() && !merging,
                gitloom_core::commit_menu::COMMAND_REWORD | gitloom_core::commit_menu::COMMAND_DROP |
                gitloom_core::commit_menu::COMMAND_RESET_SOFT | gitloom_core::commit_menu::COMMAND_RESET_MIXED |
                gitloom_core::commit_menu::COMMAND_RESET_HARD | gitloom_core::commit_menu::COMMAND_REBASE_PLAN => full && !self.pending_operations() && !merging,
                gitloom_core::commit_menu::COMMAND_CHECKOUT => !self.pending_operations() && !self.status.detached,
                gitloom_core::commit_menu::COMMAND_BRANCH | gitloom_core::commit_menu::COMMAND_TAG => !self.pending_operations(),
                _ => cmd.enabled,
            };
            cmd.enabled = allowed;
            if !cmd.enabled { cmd.shortcut = None; }
        }
        out
    }
    pub fn edit_commit_message(&mut self, hash: &str, message: &str) {
        let target = hash.to_string();
        let text = message.to_string();
        self.launch_history("reword", move |s, r| s.reword_commit(r, &target, &text));
    }

    fn clear_resolver(&mut self) {
        self.conflict_seq = self.conflict_seq.wrapping_add(1);
        self.conflict_file = None;
        self.conflict_three_way = None;
        self.conflict_loading = false;
        self.conflict_error = None;
        self.conflict_drafts.clear();
        self.conflict_status.clear();
        self.conflict_paths.clear();
        self.editing_line = None;
    }

    pub fn open_resolver(&mut self) {
        self.clear_resolver();
        self.conflict_paths = self.conflicts.clone();
        self.conflict_selected = 0;
        if let Some(p) = self.conflicts.first().cloned() {
            self.select_conflict(p);
        }
    }

    pub fn select_conflict(&mut self, path: String) {
        if !self.conflicts.contains(&path) { return; }
        self.conflict_seq = self.conflict_seq.wrapping_add(1);
        self.conflict_selected = self.conflicts.iter().position(|p| *p == path).unwrap_or(0);
        let ticket = self.conflict_seq;
        self.conflict_file = None;
        self.conflict_three_way = None;
        self.conflict_loading = true;
        self.conflict_error = None;
        self.conflict_notice = None;
        self.editing_line = None;
        self.spawn(format!("conflict_file:{ticket}"), move |svc, repo| {
            let tw = RepoService::three_way(svc, repo, &path)?;
            let segments = if tw.binary { Vec::new() } else { RepoService::merge_segments(svc, &tw)?.0 };
            Ok::<_, gitloom_core::Error>((path, tw, segments))
        });
    }

    pub fn conflict_pick(&mut self, hunk: usize, side: Option<gitloom_core::model::Side>) {
        if let Some(file) = self.conflict_file.as_mut() { file.pick_hunk(hunk, side); }
    }

    pub fn apply_conflict(&mut self, path: String) {
        let Some(file) = self.conflict_file.as_ref().filter(|f| f.path == path) else { return; };
        if file.pending() > 0 {
            self.error = Some(tr("Merge result is incomplete. Resolve every conflict or manually edit the result."));
            return;
        }
        let text = file.text();
        let bytes = text.into_bytes();
        if self.conflict_status.get(&path) == Some(&"applied") { return; }
        self.conflict_resolve_seq = self.conflict_resolve_seq.wrapping_add(1);
        self.conflict_status.insert(path.clone(), "staged");
        let draft = file.clone();
        let ticket = self.conflict_resolve_seq;
        self.conflict_drafts.insert(path.clone(), draft);
        self.conflict_notice = Some(tr("Staging the merge result…"));
        self.spawn(format!("op:resolve:{ticket}"), move |svc, repo| svc.resolve_with(repo, &path, &bytes));
    }

    pub fn conflict_line_text(&self, index: usize, side: gitloom_core::model::Side) -> Option<String> {
        let file = self.conflict_file.as_ref()?;
        match file.segments.get(index)? {
            MergeSegment::Conflict { ours, theirs, resolved, .. } if resolved.is_none() => Some(
                if side == gitloom_core::model::Side::Ours { ours } else { theirs }.to_string()
            ),
            _ => None,
        }
    }

    pub fn conflict_edit_line(&mut self, index: usize, text: String) {
        let Some(file) = self.conflict_file.as_mut() else { return; };
        if self.conflict_status.get(&file.path) == Some(&"applied") { return; }
        if let Some(MergeSegment::Conflict { custom, .. }) = file.segments.get_mut(index) {
            *custom = Some(text);
            file.selected_line = Some(index);
            file.editing = true;
        }
    }

    pub fn drain(&mut self) {
        self.drain_events();
        // The menu snapshot follows background loading. Right-clicking starts
        // commit-file loading; once the queue is idle the rewrite actions that
        // were waiting on it must become clickable without reopening the menu.
        if let Some((commit, _)) = self.context_menu.clone() {
            let menu = self.history_commands(&commit);
            if !menu.is_empty() {
                self.commit_menu = menu;
            }
        }
        if self.conflict_resolver_open && self.conflict_error.is_none()
            && self.conflict_file.is_none() && !self.conflict_loading
            && !self.conflicts.is_empty() {
            self.select_conflict(self.conflicts.first().unwrap().clone());
        }
    }

    fn drain_events(&mut self) {
        let items: Vec<GitEvent> = self
            .events
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default();
        if items.is_empty() {
            return;
        }
        for ev in items {
            self.pending = self.pending.saturating_sub(1);
            let is_control = ev.key == "op" || ev.key == "cloned" || ev.key == "updates" || ev.key.starts_with("op:");
            if ev.epoch != self.epoch && !is_control {
                continue;
            }
            match ev.key.as_str() {
                "status" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<RepoStatus>>() {
                        match *v {
                            Ok(status) => {
                                self.changes = change_entries(&status);
                                let previous = self.conflicts.clone();
                                self.conflicts = status.conflicts();
                                self.conflict_three_way = None;
                                if self.conflict_resolver_open {
                                    let tab = self.active_tab;
                                    if status.in_progress.is_none() || self.conflicts.is_empty() {
                                        self.conflict_resolver_open = false;
                                        self.clear_resolver();
                                    } else if previous != self.conflicts {
                                        let keep = self.conflict_file.as_ref().map(|f| f.path.clone());
                                        self.open_resolver();
                                        if let Some(path) = keep.filter(|p| self.conflicts.contains(p)) {
                                            self.select_conflict(path);
                                        }
                                    }
                                    self.active_tab = tab;
                                }
                                self.status = status;
                                if self.selected_change.is_none() {
                                    if let Some(first) = self.changes.first().cloned() {
                                        self.select_change(first);
                                    }
                                }
                            }
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                key if key.starts_with("conflict_file:") => {
                    if key.strip_prefix("conflict_file:") != Some(self.conflict_seq.to_string().as_str()) { continue; }
                    self.conflict_loading = false;
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<(String, ThreeWay, Vec<MergeSegment>)>>() {
                        match *v {
                            Ok((path, tw, segments)) => {
                                self.conflict_error = None;
                                self.conflict_three_way = Some(tw);
                                let mut file = FileConflict::from_segments(path.clone(), segments);
                                if self.conflict_status.get(&path) == Some(&"applied") {
                                    file.selected_line = file.segments.iter().position(|s| matches!(s, MergeSegment::Conflict { .. }));
                                    file.editing = false;
                                }
                                if file.selected_line.is_some_and(|i| i >= file.segments.len()) {
                                    file.selected_line = None;
                                    file.editing = false;
                                }
                                self.conflict_file = Some(file);
                            }
                            Err(e) => self.conflict_error = Some(e.to_string()),
                        }
                    }
                }
                "log" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<Commit>>>() {
                        if let Ok(commits) = *v {
                            self.commits = commits;
                            if let Some(selected) = self.selected_commit.clone() {
                                if let Some(fresh) = self.commits.iter().find(|c| c.hash == selected.hash) {
                                    self.selected_commit = Some(fresh.clone());
                                } else {
                                    // A history rewrite moved or removed the selected
                                    // commit. Never leave its stale details on screen.
                                    self.selected_commit = None;
                                    self.commit_files.clear();
                                    self.diff = None;
                                    self.diff_loading = false;
                                    self.diff_side_rows.clear();
                                    self.diff_empty = false;
                                    self.set_diff_blame_target(None);
                                }
                            }
                        }
                    }
                }
                key if key.starts_with("blame:") => {
                    let ticket = key
                        .rsplit_once(':')
                        .and_then(|(_, n)| n.parse::<u64>().ok());
                    if ticket != Some(self.blame_seq) {
                        continue;
                    }
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<BlameLine>>>() {
                        match *v {
                            Ok(lines) => {
                                self.blame = lines;
                                self.error = None;
                            }
                            Err(e) => {
                                self.blame.clear();
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                }
                key if key.starts_with("diff_blame:") => {
                    let ticket = key
                        .rsplit_once(':')
                        .and_then(|(_, n)| n.parse::<u64>().ok());
                    if ticket != Some(self.diff_blame_seq) {
                        continue;
                    }
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<BlameLine>>>() {
                        match *v {
                            Ok(lines) => {
                                self.diff_blame = lines;
                                self.seed_diff_blame_line();
                            }
                            Err(_) => {
                                // Inline blame is an optional annotation: a
                                // failed blame must not replace the diff with
                                // a full-pane error.
                                self.diff_blame.clear();
                                self.diff_blame_line = None;
                            }
                        }
                    }
                }
                "branches" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<BranchInfo>>() {
                        if let Ok(info) = *v {
                            self.branches = info.branches;
                            self.worktrees = info.worktrees;
                        }
                    }
                }
                "stashes" => {
                    if let Ok(v) = ev
                        .value
                        .downcast::<gitloom_core::Result<Vec<gitloom_core::model::Stash>>>()
                    {
                        if let Ok(v) = *v {
                            self.stashes = v;
                        }
                    }
                }
                "tags" => {
                    if let Ok(v) = ev
                        .value
                        .downcast::<gitloom_core::Result<Vec<gitloom_core::model::Tag>>>()
                    {
                        if let Ok(v) = *v {
                            self.tags = v;
                        }
                    }
                }
                "remotes" => {
                    if let Ok(v) = ev
                        .value
                        .downcast::<gitloom_core::Result<Vec<gitloom_core::model::Remote>>>()
                    {
                        if let Ok(v) = *v {
                            self.remotes = v;
                        }
                    }
                }
                "submodules" => {
                    if let Ok(v) = ev
                        .value
                        .downcast::<gitloom_core::Result<Vec<Submodule>>>()
                    {
                        if let Ok(v) = *v {
                            self.submodules = v;
                        }
                    }
                }
                "pr_list" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<String>>() {
                        if let Ok(text) = *v { self.pr_list = text; }
                    }
                }
                "commit_files" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<gitloom_core::model::FileChange>>>() {
                        if let Ok(files) = *v { self.commit_files = files; }
                    }
                }
                "rebase_plan" => {
                    if let Ok(v) =
                        ev.value.downcast::<gitloom_core::Result<(Vec<String>, bool)>>()
                    {
                        match *v {
                            Ok((list, _is_root)) => {
                                self.rebase_plan = list
                                    .into_iter()
                                    .map(|hash| RebaseStep {
                                        hash,
                                        action: RebaseAction::Pick,
                                        message: None,
                                    })
                                    .collect();
                                self.error = None;
                            }
                            Err(e) => {
                                self.rebase_plan.clear();
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                }
                "diff" => {
                    self.diff_loading = false;
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<FileDiff>>() {
                        match *v {
                            Ok(d) => {
                                self.diff_empty = d.is_empty();
                                self.diff = Some(d);
                                self.rebuild_side_rows();
                                self.seed_diff_blame_line();
                            }
                            Err(e) => {
                                self.diff = None;
                                self.diff_side_rows.clear();
                                self.diff_blame.clear();
                                self.diff_blame_line = None;
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                }
                key if key == "op" || key.starts_with("op:") => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<CommandOutput>>() {
                        match *v {
                            Ok(out) => {
                                self.console.push((true, out.cmd.clone()));
                                for l in out.stdout.lines().filter(|l| !l.trim().is_empty()) {
                                    self.console.push((false, l.to_string()));
                                }
                                for l in out.stderr.lines().filter(|l| !l.trim().is_empty()) {
                                    self.console.push((false, l.to_string()));
                                }
                                self.notice = Some(tr("Done"));
                                self.error = None;
                                // The branch moved. A rebase plan that was
                                // still open is stale, and a failed plan is
                                // deliberately kept by the error branch.
                                self.rebase_plan.clear();
                                self.conflict_marked.clear();
                                self.history_base = None;
                                if key == "op:rebase" { self.conflict_drafts.clear(); self.conflict_status.clear(); }
                                if key.starts_with("op:resolve:") {
                                    if let Some(file) = self.conflict_file.clone().filter(|f| matches!(self.conflict_status.get(&f.path), Some(&"staged"))) {
                                        self.conflict_drafts.insert(file.path.clone(), file);
                                    }
                                }
                                self.refresh();
                            }
                            Err(e) => {
                                self.console.push((false, e.to_string()));
                                self.error = Some(e.to_string());
                                if key.starts_with("op:resolve:") { self.conflict_status.remove(&self.conflict_file.as_ref().map(|f| f.path.clone()).unwrap_or_default()); }
                                else { self.history_base = None; }
                            }
                        }
                    }
                }
                "cloned" => {
                    self.loading = false;
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Repo>>() {
                        match *v {
                            Ok(repo) => {
                                let root = repo.root.clone();
                                self.open_repo(root);
                            }
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                "updates" => {
                    self.update_loading = false;
                    self.update_checked = true;
                    if let Ok(v) = ev
                        .value
                        .downcast::<Result<Vec<crate::updates::ReleaseEntry>, String>>()
                    {
                        match *v {
                            Ok(entries) => {
                                self.update_entries = entries;
                                self.update_error = None;
                                if self
                                    .update_expanded
                                    .is_some_and(|index| index >= self.update_entries.len())
                                {
                                    self.update_expanded = None;
                                }
                            }
                            Err(error) => self.update_error = Some(error),
                        }
                    }
                }
                _ => {}
            }
        }
        self.loading = self.pending > 0;
        if self.console.len() > 2000 {
            self.console.drain(..500);
        }
    }

    pub fn open_repo(&mut self, path: PathBuf) {
        // Invalidate anything still in flight for the previous repository.
        self.epoch = self.epoch.wrapping_add(1);
        self.clear_resolver();
        self.conflict_resolver_open = false;
        self.context_menu = None;
        match self.service.open(&path) {
            Ok(repo) => {
                self.repo = Some(repo);
                self.selected_change = None;
                self.selected_commit = None;
                self.changes.clear();
                self.status = RepoStatus::default();
                self.conflicts.clear();
                self.conflict_paths.clear();
                self.conflict_selected = 0;
                self.conflict_three_way = None;
                self.conflict_marked.clear();
                self.history_base = None;
                self.context_menu = None;
                self.commits.clear();
                self.branches.clear();
                self.worktrees.clear();
                self.stashes.clear();
                self.tags.clear();
                self.remotes.clear();
                self.submodules.clear();
                self.pr_list.clear();
                self.commit_files.clear();
                self.diff = None;
                self.diff_loading = false;
                self.diff_side_rows.clear();
                self.diff_empty = false;
                self.set_diff_blame_target(None);
                self.blame.clear();
                self.blame_path = None;
                self.follow_path = None;
                self.rebase_plan.clear();
                self.amend = false;
                self.error = None;
                let s = path.display().to_string();
                if !self.settings.open_repos.contains(&s) {
                    self.settings.open_repos.insert(0, s);
                    self.settings.open_repos.truncate(20);
                }
                self.save_settings();
                self.refresh();
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    /// Recompute the expensive side-by-side pairing only when the diff or the
    /// view mode changes. Rendering repeatedly reuses these rows.
    fn rebuild_side_rows(&mut self) {
        self.diff_side_rows = if self.settings.side_by_side {
            self.diff
                .as_ref()
                .map(|d| {
                    d.hunks
                        .iter()
                        .map(|h| side_by_side(std::slice::from_ref(h)))
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
    }

    /// Switch the visible page and lazily fetch the data that page needs. The
    /// old refresh always started eight Git subprocesses; a tab that is not
    /// visible should not pay for its branch/stash/tag/PR queries.
    pub fn set_tab(&mut self, tab: Tab) {
        if self.active_tab == tab {
            return;
        }
        self.active_tab = tab;
        self.load_active_tab();
    }

    fn spawn_log(&mut self) {
        if let Some(path) = self.follow_path.clone() {
            // `--follow` keeps history across renames; a plain log -- path does not.
            self.spawn("log", move |s, r| {
                s.history(r, &path)
                    .map(|entries| entries.into_iter().map(|e| e.commit).collect::<Vec<_>>())
            });
        } else {
            let grep = self.log_filter.clone();
            let revs = if self.log_all_branches {
                LogQuery::ALL.iter().map(|r| r.to_string()).collect()
            } else {
                Vec::new()
            };
            self.spawn("log", move |s, r| s.log(r, &LogQuery {
                revs,
                limit: 150,
                grep: (!grep.trim().is_empty()).then_some(grep),
                ..Default::default()
            }));
        }
    }

    /// Kick off only the queries needed by the currently visible page. `branches`
    /// returns branches and worktrees together, so both pages use that task.
    fn load_active_tab(&mut self) {
        match self.active_tab {
            Tab::Log => self.spawn_log(),
            Tab::Branches | Tab::Worktree => {
                self.spawn("branches", |s, r| s.branches(r));
            }
            Tab::Stashes => {
                self.spawn("stashes", |s, r| s.stashes(r));
            }
            Tab::Tags => {
                self.spawn("tags", |s, r| s.tags(r));
            }
            Tab::Remotes => {
                self.spawn("remotes", |s, r| s.remotes(r));
            }
            Tab::Submodules => {
                self.spawn("submodules", |s, r| s.submodules(r));
            }
            Tab::PullRequests => {
                self.spawn("pr_list", |s, r| s.pr_list(r));
            }
            Tab::Commit | Tab::Blame | Tab::Console | Tab::Settings => {}
        }
    }

    pub fn refresh(&mut self) {
        self.error = None;
        self.epoch = self.epoch.wrapping_add(1);
        self.spawn("status", |s, r| s.status(r));
        self.load_active_tab();
    }

    pub fn commit_menu_shortcut(&self, action: &str) -> Option<String> {
        let command = action.split_once(':').map(|(key, _)| key)?;
        let configured = self.settings.keymap.iter()
            .find(|(id, _)| id.as_str() == command)
            .map(|(_, binding)| binding.clone());
        configured.filter(|s| !s.trim().is_empty())
            .or_else(|| default_shortcut(command).map(str::to_string))
    }

    pub fn select_commit(&mut self, c: Commit) {
        self.selected_commit = Some(c.clone());
        self.diff = None;
        self.diff_loading = false;
        self.diff_side_rows.clear();
        self.diff_empty = false;
        self.commit_files = Vec::new();
        self.error = None;
        self.set_diff_blame_target(None);
        let h = c.hash.clone();
        self.spawn("commit_files", move |s, r| s.commit_files(r, &h));
    }

    pub fn select_commit_file(
        &mut self,
        hash: String,
        path: String,
        old_path: Option<String>,
        status: char,
    ) {
        let base = match self.selected_commit.as_ref() {
            Some(c) if c.hash == hash => c
                .parents
                .first()
                .cloned()
                .unwrap_or_else(|| EMPTY_TREE.to_string()),
            _ => format!("{hash}^"),
        };
        let spec = DiffSpec::Revisions {
            a: base,
            b: hash,
            path: path.clone(),
            old_path,
            status,
        };
        let target = blame_target(&spec);
        self.diff = None;
        self.diff_loading = true;
        self.diff_side_rows.clear();
        self.diff_empty = false;
        self.spawn("diff", move |s, r| s.file_diff(r, &DiffRequest::new(spec)));
        self.set_diff_blame_target(target);
    }

    pub fn clone_url(&mut self, url: String, parent: std::path::PathBuf) {
        let svc = self.service.clone();
        let epoch = self.epoch;
        self.pending += 1;
        self.loading = true;
        let events = self.events.clone();
        self.executor.spawn(0, move || {
            let res = svc.clone_repo(&url, &parent);
            let mut out_msg = None;
            let mut repo_out = None;
            match &res {
                Ok(repo) => { out_msg = Some(tr("Done")); repo_out = Some(repo.clone()); }
                Err(e) => out_msg = Some(e.to_string()),
            }
            let _ = out_msg;
            if let Ok(mut q) = events.lock() {
                q.push(GitEvent { ticket: 0, key: "cloned".into(), value: Box::new(res), epoch });
            }
            GitEvent { ticket: 0, key: String::new(), value: Box::new(()), epoch }
        });
    }

    pub fn cycle_selection(&mut self, delta: isize) {
        if self.changes.is_empty() { return; }
        let cur = self.selected_change.as_ref()
            .and_then(|c| self.changes.iter().position(|x| x.path == c.path))
            .unwrap_or(0) as isize;
        let len = self.changes.len() as isize;
        let next = ((cur + delta) % len + len) % len as isize;
        self.select_change(self.changes[next as usize].clone());
    }

    pub fn select_change(&mut self, c: ChangeEntry) {
        self.selected_commit = None;
        self.selected_change = Some(c.clone());
        self.diff = None;
        self.diff_loading = true;
        self.diff_side_rows.clear();
        self.diff_empty = false;
        let spec = if c.untracked {
            DiffSpec::Untracked { path: c.path.clone() }
        } else {
            DiffSpec::Work {
                path: c.path.clone(),
                staged: c.staged,
            }
        };
        let target = blame_target(&spec);
        self.spawn("diff", move |s, r| s.file_diff(r, &DiffRequest::new(spec)));
        self.set_diff_blame_target(target);
    }

    /// Every commit path (plain, commit-and-push, changelist) uses the same options.
    fn commit_options(
        &mut self,
        message: String,
        paths: Vec<String>,
        stage_and_only: bool,
    ) -> Option<CommitOptions> {
        // Amend applies to the message-box commit path only. Per-file and
        // changelist commits use `--only -- <paths>`, where `--amend` would
        // silently rewrite the tree, so those paths never opt into it.
        if self.amend && stage_and_only {
            self.error = Some(tr("Amend only applies to the message-box commit"));
            return None;
        }
        let amend = self.amend;
        self.amend = false;
        let non_empty = |value: &Option<String>| {
            value.clone().filter(|command| !command.trim().is_empty())
        };
        Some(CommitOptions {
            message,
            amend,
            signoff: self.settings.sign_off,
            gpg_sign: self.settings.sign_commits,
            pre_hook: non_empty(&self.settings.pre_commit_hook),
            post_hook: non_empty(&self.settings.post_commit_hook),
            paths,
            stage_and_only,
            ..Default::default()
        })
    }

    fn open_prompt(&mut self, title: String, initial: String, action: String) {
        self.prompt = Some((title, initial, action));
        self.prompt_version = self.prompt_version.wrapping_add(1);
        self.input.clear();
    }

    /// Common Git operations, all executed on the background executor.
    pub fn action(&mut self, key: &str) {
        if key == "updates:check" {
            self.check_updates();
            return;
        }
        if let Some(source) = key.strip_prefix("updates:source:") {
            let source = crate::updates::source_id(source);
            if self.settings.update_source != source {
                self.settings.update_source = source.to_string();
                self.update_expanded = None;
                self.save_settings();
            }
            return;
        }
        if key == "refresh" {
            self.refresh();
            return;
        }
        if key == "log_all_toggle" {
            self.log_all_branches = !self.log_all_branches;
            self.refresh();
            return;
        }
        if key == "open_commit" {
            self.active_tab = Tab::Commit;
            return;
        }
        if let Some(menu) = key.strip_prefix("menu:") {
            self.menu = if self.menu.as_deref() == Some(menu) {
                None
            } else {
                Some(menu.to_string())
            };
            return;
        }
        if key == "diff" {
            if let Some(commit) = self.selected_commit.clone() {
                self.select_commit(commit);
            } else if let Some(change) = self.selected_change.clone() {
                self.select_change(change);
            } else if let Some(change) = self.changes.first().cloned() {
                self.select_change(change);
            }
            return;
        }
        if key == "commit" || key == "commit_push" {
            let msg = self.commit_message.clone();
            if msg.trim().is_empty() {
                self.error = Some(tr("Please enter a commit message"));
                return;
            }
            let Some(options) = self.commit_options(msg, Vec::new(), false) else {
                return;
            };
            self.commit_message.clear();
            if key == "commit_push" {
                self.run_op(move |s, r| {
                    s.commit(r, &options)?;
                    s.push_upstream(r, false)
                });
            } else {
                self.run_op(move |s, r| s.commit(r, &options));
            }
            return;
        }
        if key == "rebase_plan" {
            let selected = self
                .selected_commit
                .clone()
                .filter(|c| self.commits.iter().any(|x| x.hash == c.hash));
            let Some(selected) = selected else {
                self.error = Some(tr("Select a commit first"));
                return;
            };
            // Build the plan from the complete first-parent-linear range, not
            // from the visible (possibly grep-filtered or follow-filtered) log.
            // A sparse visible log would otherwise rewrite only part of the
            // branch and silently drop the remaining commits.
            let hash = selected.hash;
            self.rebase_plan.clear();
            self.spawn("rebase_plan", move |s, r| s.rebase_list(r, &hash));
            return;
        }
        if let Some(idx) = key.strip_prefix("rebase_cycle:") {
            let idx: usize = idx.parse().unwrap_or(usize::MAX);
            const NEXT: [RebaseAction; 6] = [
                RebaseAction::Pick,
                RebaseAction::Reword,
                RebaseAction::Squash,
                RebaseAction::Fixup,
                RebaseAction::Drop,
                RebaseAction::Edit,
            ];
            let Some((action, message)) = self
                .rebase_plan
                .get(idx)
                .map(|step| (step.action, step.message.clone()))
            else {
                return;
            };
            let at = NEXT.iter().position(|a| *a == action).unwrap_or(0);
            let mut next = NEXT[(at + 1) % NEXT.len()];
            // Git cannot squash or fixup the first commit: there is no
            // earlier commit in the todo list to fold it into.
            if idx == 0 && matches!(next, RebaseAction::Squash | RebaseAction::Fixup) {
                next = NEXT[(NEXT.iter().position(|a| *a == next).unwrap_or(0) + 1) % NEXT.len()];
                if matches!(next, RebaseAction::Squash | RebaseAction::Fixup) {
                    next = RebaseAction::Drop;
                }
            }
            if next == RebaseAction::Reword {
                let subject = self
                    .commits
                    .iter()
                    .find(|c| c.hash == self.rebase_plan[idx].hash)
                    .map(|c| c.subject.clone())
                    .unwrap_or_default();
                self.open_prompt(
                    tr("Edit Commit Message"),
                    message.unwrap_or(subject),
                    format!("rebase_message:{idx}"),
                );
                return;
            }
            if let Some(step) = self.rebase_plan.get_mut(idx) {
                step.action = next;
                step.message = None;
            }
            return;
        }
        if key == "rebase_run" {
            if self.rebase_plan.is_empty() {
                return;
            }
            if matches!(
                self.rebase_plan.first().map(|s| s.action),
                Some(RebaseAction::Squash | RebaseAction::Fixup)
            ) {
                self.error = Some(tr("The first commit cannot be squashed or fixed up"));
                return;
            }
            // Keep the plan until the operation succeeds. A conflict or a
            // stale range then leaves the editor open so it can be retried.
            let steps = self.rebase_plan.clone();
            self.launch_history("rebase", move |s, r| s.rebase_steps(r, &steps));
            return;
        }
        if key == "rebase_cancel" {
            self.rebase_plan.clear();
            return;
        }
        if let Some(hash) = key.strip_prefix("cherry_pick:") {
            let h = hash.to_string();
            self.run_op(move |s, r| s.cherry_pick(r, &h, false));
            return;
        }
        if let Some(hash) = key.strip_prefix("revert:") {
            let h = hash.to_string();
            self.run_op(move |s, r| s.revert(r, &h));
            return;
        }
        if let Some(hash) = key.strip_prefix("reword:") {
            let subject = self
                .commits
                .iter()
                .find(|c| c.hash == hash)
                .map(|c| c.subject.clone())
                .unwrap_or_default();
            self.open_prompt(tr("Edit Commit Message"), subject, key.to_string());
            return;
        }
        if let Some(hash) = key.strip_prefix("drop_commit:") {
            let subject = self
                .commits
                .iter()
                .find(|c| c.hash == hash)
                .map(|c| c.subject.clone())
                .unwrap_or_default();
            self.confirm = Some((
                tr("Drop Commit"),
                trf(
                    "Drop commit \"{subject}\"? Its descendant commits will be replayed.",
                    &[("subject", subject.as_str())],
                ),
                key.to_string(),
            ));
            return;
        }
        if let Some(path) = key.strip_prefix("blame:") {
            let path = path.to_string();
            self.blame_seq = self.blame_seq.wrapping_add(1);
            let ticket = self.blame_seq;
            self.blame.clear();
            self.blame_path = Some(path.clone());
            self.active_tab = Tab::Blame;
            self.spawn(format!("blame:{ticket}"), move |s, r| s.blame(r, &path, None));
            return;
        }
        if let Some(path) = key.strip_prefix("follow_history:") {
            self.follow_path = Some(path.to_string());
            self.log_filter.clear();
            self.selected_commit = None;
            self.active_tab = Tab::Log;
            self.refresh();
            return;
        }
        if let Some(what) = key.strip_prefix("prompt:") {
            let (title, init) = match what {
                "new_branch" => (tr("New Branch"), String::new()),
                "new_tag" => (tr("New Tag"), String::new()),
                "stash" => (tr("Stash"), String::new()),
                "remote_add" => (tr("Add Remote"), String::new()),
                "worktree_add" => (tr("New Worktree"), String::new()),
                "checkout_rev" => (tr("Checkout Revision"), String::new()),
                "new_changelist" => (tr("New Changelist"), String::new()),
                "open_repo" => (tr("Open Repository"), String::new()),
                "custom_action" => (tr("Custom Action — name = command"), String::new()),
                w if w.starts_with("custom_action_edit:") => {
                    let name = w.trim_start_matches("custom_action_edit:");
                    (
                        tr("Edit Custom Action"),
                        format!(
                            "{name} = {}",
                            self.settings.custom_actions.get(name).cloned().unwrap_or_default()
                        ),
                    )
                }
                "hook_pre" => (
                    tr("Pre-commit hook"),
                    self.settings.pre_commit_hook.clone().unwrap_or_default(),
                ),
                "hook_post" => (
                    tr("Post-commit hook"),
                    self.settings.post_commit_hook.clone().unwrap_or_default(),
                ),
                "git_path" => (tr("Git executable:"), self.settings.git_path.clone().unwrap_or_else(|| "git".into())),
                "proxy" => (tr("Proxy:"), self.settings.proxy.clone().unwrap_or_default()),
                "ssh_key" => (tr("SSH key:"), self.settings.ssh_key.clone().unwrap_or_default()),
                "keymap_edit" => (tr("Keymap"), String::new()),
                "changelist_move" => (tr("Move to Changelist"), String::new()),
                "log_filter" => (tr("Search"), String::new()),
                "find_action" => (tr("Find Action"), String::new()),
                "clone_url" => (tr("Clone Repository"), String::new()),
                "clone_dir" => (tr("Local directory"), String::new()),
                "create_repo" => (tr("Create Repository"), String::new()),
                "rename_branch" => (tr("Rename Branch"), String::new()),
                _ => return,
            };
            self.open_prompt(title, init, what.to_string());
            return;
        }
        if let Some(action) = key.strip_prefix("keymap_edit:") {
            let current = self.settings.keymap.get(action).cloned().unwrap_or_default();
            self.keymap_action = Some(action.to_string());
            let title = trf("Shortcut — {action}", &[("action", action)]);
            self.open_prompt(title, current, "keymap_edit".to_string());
            return;
        }
        if let Some(branch) = key.strip_prefix("merge_branch:") {
            let b = branch.to_string();
            self.run_op(move |s, r| s.merge(r, &b));
            return;
        }
        if let Some(branch) = key.strip_prefix("rebase_onto:") {
            let b = branch.to_string();
            self.run_op(move |s, r| s.rebase(r, Some(&b)));
            return;
        }
        if key == "log_filter_clear" {
            self.log_filter.clear();
            self.follow_path = None;
            self.refresh();
            return;
        }
        if let Some(branch) = key.strip_prefix("checkout:") {
            let b = branch.to_string();
            self.run_op(move |s, r| s.checkout(r, &b));
            return;
        }
        if let Some(name) = key.strip_prefix("delete_branch:") {
            self.confirm = Some((tr("Delete Branch"), trf("Delete branch {name}?", &[("name", name)]), key.to_string()));
            return;
        }
        if let Some(idx) = key.strip_prefix("stash_apply:") {
            let i: usize = idx.parse().unwrap_or(0);
            self.run_op(move |s, r| s.stash_apply(r, i, false));
            return;
        }
        if let Some(idx) = key.strip_prefix("stash_pop:") {
            let i: usize = idx.parse().unwrap_or(0);
            self.run_op(move |s, r| s.stash_apply(r, i, true));
            return;
        }
        if let Some(idx) = key.strip_prefix("stash_drop:") {
            self.confirm = Some((tr("Drop Stash"), tr("Drop this stash? This cannot be undone."), key.to_string()));
            return;
        }
        if let Some(name) = key.strip_prefix("delete_tag:") {
            self.confirm = Some((tr("Delete Tag"), trf("Delete tag {name}?", &[("name", name)]), key.to_string()));
            return;
        }
        if let Some(p) = key.strip_prefix("worktree_remove:") {
            self.confirm = Some((tr("Remove Worktree"), trf("Remove worktree {path}?", &[("path", p)]), key.to_string()));
            return;
        }
        if let Some(remote) = key.strip_prefix("remote_fetch:") {
            let rname = remote.to_string();
            self.run_op(move |s, r| s.remote_fetch(r, &rname));
            return;
        }
        if let Some(remote) = key.strip_prefix("remote_remove:") {
            self.confirm = Some((tr("Remove Remote"), trf("Remove remote {name}?", &[("name", remote)]), key.to_string()));
            return;
        }
        if let Some(remote) = key.strip_prefix("tag_push:") {
            let rname = remote.to_string();
            self.run_op(move |s, r| s.push_tags(r, &rname));
            return;
        }
        if let Some(path) = key.strip_prefix("submodule_update:") {
            let p = path.to_string();
            self.run_op(move |s, r| s.submodule_update(r, Some(&p)));
            return;
        }
        if let Some(path) = key.strip_prefix("submodule_init:") {
            let p = path.to_string();
            self.run_op(move |s, r| s.submodule_init(r, &p));
            return;
        }
        if let Some(path) = key.strip_prefix("submodule_deinit:") {
            let p = path.to_string();
            self.run_op(move |s, r| s.submodule_deinit(r, &p, true));
            return;
        }
        if let Some(hash) = key.strip_prefix("checkout_hash:") {
            let h = hash.to_string();
            self.run_op(move |s, r| s.checkout_detached(r, &h));
            return;
        }
        if let Some(side) = key.strip_prefix("resolve:") {
            if let Some(path) = self.conflicts.first().cloned() {
                let s = side.to_string();
                self.run_op(move |svc, r| match s.as_str() {
                    "ours" => svc.resolve(r, &path, gitloom_core::model::Side::Ours),
                    "theirs" => svc.resolve(r, &path, gitloom_core::model::Side::Theirs),
                    _ => svc.resolve_both(r, &path),
                });
                self.conflicts.remove(0);
            }
            return;
        }
        if let Some(flag) = key.strip_prefix("toggle:") {
            match flag {
                "staging_area" => {
                    self.settings.staging_area = !self.settings.staging_area;
                    self.save_settings();
                }
                "side_by_side" => {
                    self.settings.side_by_side = !self.settings.side_by_side;
                    self.rebuild_side_rows();
                    self.save_settings();
                }
                "syntax_highlight" => {
                    self.settings.syntax_highlight = !self.settings.syntax_highlight;
                    self.save_settings();
                }
                "inline_blame" => {
                    self.settings.inline_blame = !self.settings.inline_blame;
                    self.save_settings();
                    if self.settings.inline_blame {
                        if self.diff_blame.is_empty() {
                            self.request_diff_blame();
                        }
                        self.seed_diff_blame_line();
                    }
                }
                "sign_commits" => {
                    self.settings.sign_commits = !self.settings.sign_commits;
                    self.save_settings();
                }
                "credential_prompt" => {
                    self.settings.credential_prompt = !self.settings.credential_prompt;
                    self.rebuild_service();
                    self.save_settings();
                }
                "sign_off" => {
                    self.settings.sign_off = !self.settings.sign_off;
                    self.save_settings();
                }
                "amend" => {
                    self.amend = !self.amend;
                }
                "auto_check_updates" => {
                    self.settings.auto_check_updates = !self.settings.auto_check_updates;
                    self.save_settings();
                }
                _ => {}
            }
            return;
        }
        if let Some(fav) = key.strip_prefix("favorite_branch:") {
            let name = fav.to_string();
            if self.settings.favorite_branches.contains(&name) {
                self.settings.favorite_branches.retain(|b| b != &name);
            } else {
                self.settings.favorite_branches.push(name);
            }
            self.save_settings();
            return;
        }
        if let Some(cl) = key.strip_prefix("changelist_commit:") {
            let name = cl.to_string();
            let paths: Vec<String> = self.changelists.iter()
                .filter(|(_, v)| v.as_str() == name).map(|(p, _)| p.clone()).collect();
            let msg = self.commit_message.clone();
            if msg.trim().is_empty() {
                self.error = Some(tr("Please enter a commit message"));
                return;
            }
            if paths.is_empty() {
                self.error = Some(tr("No local changes"));
                return;
            }
            let Some(options) = self.commit_options(msg, paths, true) else {
                return;
            };
            self.commit_message.clear();
            self.run_op(move |s, r| s.commit(r, &options));
            return;
        }
        if let Some(name) = key.strip_prefix("remove_custom_action:") {
            if self.settings.custom_actions.remove(name).is_some() {
                self.save_settings();
                self.notice = Some(tr("Done"));
            }
            return;
        }
        if let Some(action) = key.strip_prefix("run_script:") {
            let Some(cmd) = self
                .settings
                .custom_actions
                .get(action)
                .cloned()
                .filter(|cmd| !cmd.trim().is_empty())
            else {
                self.error = Some(trf(
                    "Custom action '{action}' has no command",
                    &[("action", action)],
                ));
                return;
            };
            self.run_op(move |s, r| s.run_script(r, &cmd));
            return;
        }
        let selected = self.selected_change.as_ref().map(|c| c.path.clone());
        match key {
            "stage" => {
                if let Some(p) = selected {
                    self.run_op(move |s, r| s.add(r, &[p]));
                }
            }
            "unstage" => {
                if let Some(p) = selected {
                    self.run_op(move |s, r| s.unstage(r, &[p]));
                }
            }
            "stage_all" => {
                let paths = self.changes.iter().map(|c| c.path.clone()).collect::<Vec<_>>();
                self.run_op(move |s, r| s.add(r, &paths));
            }
            "unstage_all" => {
                let paths = self
                    .changes
                    .iter()
                    .filter(|c| c.staged)
                    .map(|c| c.path.clone())
                    .collect::<Vec<_>>();
                self.run_op(move |s, r| s.unstage(r, &paths));
            }
            "pull" | "update" => {
                let rebase = self.settings.update_policy == UpdatePolicy::Rebase;
                self.run_op(move |s, r| s.pull(r, rebase));
            }
            "pull_rebase" => self.run_op(|s, r| s.pull(r, true)),
            "push" => self.run_op(|s, r| s.push_upstream(r, false)),
            "push_force" => self.run_op(|s, r| s.push_upstream(r, true)),
            "fetch" => self.run_op(|s, r| s.fetch(r, true, true)),
            "sync" => {
                let rebase = self.settings.update_policy == UpdatePolicy::Rebase;
                self.run_op(move |s, r| {
                    s.fetch(r, true, true)?;
                    s.pull(r, rebase)
                });
            }
            "continue" | "skip" | "abort" | "merge_abort" => {
                let Some(kind) = self.status.in_progress else {
                    self.error = Some(tr("There is no operation in progress"));
                    return;
                };
                let action = match key {
                    "continue" => Progress::Continue,
                    "skip" => Progress::Skip,
                    _ => Progress::Abort,
                };
                if action == Progress::Skip && !kind.can_skip() {
                    self.error = Some(tr("A merge cannot be skipped"));
                    return;
                }
                self.run_op(move |s, r| s.progress(r, kind, action));
            }
            "stash_pop" => self.run_op(|s, r| s.stash_apply(r, 0, true)),
            "stash_clear" => self.run_op(|s, r| s.stash_clear(r)),
            "worktree_prune" => self.run_op(|s, r| s.worktree_prune(r)),
            "submodule_update" => self.run_op(|s, r| s.submodule_update(r, None)),
            "submodule_init" => self.run_op(|s, r| s.submodule_sync(r)),
            "rollback" => {
                if let Some(c) = self.selected_change.clone() {
                    let body = if c.untracked {
                        tr("Delete this untracked file? This cannot be undone.")
                    } else {
                        tr("Discard uncommitted changes in this file? This cannot be undone.")
                    };
                    let confirm_key = if c.untracked {
                        format!("rollback_untracked:{}", c.path)
                    } else {
                        format!("rollback_tracked:{}", c.path)
                    };
                    self.confirm = Some((tr("Rollback"), body, confirm_key));
                }
            }
            _ => {}
        }
    }

    pub fn confirm_yes(&mut self) {
        let Some((_, _, key)) = self.confirm.take() else { return };
        let key = key.as_str();
        if key.starts_with("history_rebase_plan:") {
            let hash = key["history_rebase_plan:".len()..].to_string();
            self.selected_commit = Some(Commit { hash: hash.clone(), ..Commit::default() });
            self.rebase_plan.clear();
            self.spawn("rebase_plan", move |s, r| s.rebase_list(r, &hash));
        } else if key.starts_with("history_drop:") {
            let target = key["history_drop:".len()..].to_string();
            self.launch_history("drop", move |s, r| s.drop_commit(r, &target));
        } else if let Some(arg) = key.strip_prefix("history_reset_") {
            let (target, mode) = match arg.rsplit_once(':') {
                Some((mode, hash)) => (hash.to_string(), mode.to_string()),
                None => return,
            };
            self.launch_history("reset", move |s, r| s.reset(r, &target, match mode.as_str() { "soft" => 0, "mixed" => 1, _ => 2 }));
        } else if key.starts_with("history_checkout:") {
            let target = key["history_checkout:".len()..].to_string();
            self.launch_history("checkout", move |s, r| s.checkout_detached(r, &target));
        } else if let Some(name) = key.strip_prefix("delete_branch:") {
            let _ = name;
            let n = name.to_string();
            self.run_op(move |s, r| {
                let b = s.branches(r)?.branches.into_iter().find(|b| b.name == n);
                match b {
                    Some(b) => s.delete_branch(r, &b, true),
                    None => Err(gitloom_core::Error::Invalid(trf(
                        "Branch not found: {name}",
                        &[("name", &n)],
                    ))),
                }
            });
        } else if let Some(idx) = key.strip_prefix("stash_drop:") {
            let i: usize = idx.parse().unwrap_or(0);
            self.run_op(move |s, r| s.stash_drop(r, i));
        } else if let Some(name) = key.strip_prefix("delete_tag:") {
            let n = name.to_string();
            self.run_op(move |s, r| s.delete_tag(r, &n));
        } else if let Some(path) = key.strip_prefix("worktree_remove:") {
            let p = path.to_string();
            self.run_op(move |s, r| s.worktree_remove(r, &p, true));
        } else if let Some(remote) = key.strip_prefix("remote_remove:") {
            let name = remote.to_string();
            self.run_op(move |s, repo| s.remote_remove(repo, &name));
        } else if let Some(hash) = key.strip_prefix("drop_commit:") {
            let target = hash.to_string();
            // Let the service build the todo from the full branch history rather
            // than from the (possibly filtered or truncated) visible log.
            self.run_op(move |s, r| s.drop_commit(r, &target));
        } else if let Some(path) = key.strip_prefix("rollback_untracked:") {
            let path = path.to_string();
            self.run_op(move |s, r| s.rollback(r, &[], &[path.clone()]));
        } else if let Some(path) = key.strip_prefix("rollback_tracked:") {
            let path = path.to_string();
            self.run_op(move |s, r| s.rollback(r, &[path.clone()], &[]));
        }
    }

    pub fn submit_prompt(&mut self) {
        let Some((_, _, what)) = self.prompt.clone() else { return };
        let value = self.input.trim().to_string();
        let optional = matches!(
            what.as_str(),
            "hook_pre" | "hook_post" | "git_path" | "proxy" | "ssh_key"
        );
        if value.is_empty() && !optional {
            // Keep the prompt and its input in place so a typo or a missing
            // value does not throw away what the user was editing.
            self.error = Some(tr("This field cannot be empty"));
            return;
        }
        if let Some(hash) = what.strip_prefix("history_reword:") {
            self.prompt.take();
            let target = hash.to_string();
            self.edit_commit_message(&target, &value);
            return;
        }
        self.prompt.take();
        if !matches!(what.as_str(), "new_branch" | "new_tag")
            && !what.starts_with("history_new_branch:")
            && !what.starts_with("history_new_tag:")
        {
            self.history_base = None;
        }
        match what.as_str() {
            "new_branch" => { let base = self.history_base.take(); self.launch_history("new_branch", move |s, r| s.new_branch(r, &value, base.as_deref(), true)); },
            "new_tag" => { let base = self.history_base.take(); self.launch_history("new_tag", move |s, r| s.create_tag(r, &value, base.as_deref(), None, false)); },
            w if w.starts_with("history_new_branch:") => {
                let base = self.history_base.take();
                self.launch_history("new_branch", move |s, r| s.new_branch(r, &value, base.as_deref(), true));
            }
            w if w.starts_with("history_new_tag:") => {
                let base = self.history_base.take();
                self.launch_history("new_tag", move |s, r| s.create_tag(r, &value, base.as_deref(), None, false));
            }
            "stash" => self.run_op(move |s, r| s.stash_push(r, Some(&value), false, false, &[])),
            "remote_add" => {
                let parts: Vec<&str> = value.splitn(2, char::is_whitespace).collect();
                if parts.len() == 2 {
                    let name = parts[0].to_string();
                    let url = parts[1].trim().to_string();
                    self.run_op(move |s, r| s.remote_add(r, &name, &url));
                }
            }
            "worktree_add" => self.run_op(move |s, r| s.worktree_add(r, &value, None, None, None)),
            "checkout_rev" => self.run_op(move |s, r| s.checkout_detached(r, &value)),
            "open_repo" => self.open_repo(PathBuf::from(&value)),
            w if w == "custom_action" || w.starts_with("custom_action_edit:") => {
                let editing = w.strip_prefix("custom_action_edit:");
                let Some((name, command)) = value.split_once('=') else {
                    self.error = Some(tr("Use the format: name = command"));
                    return;
                };
                let (name, command) = (name.trim(), command.trim());
                if name.is_empty() || command.is_empty() {
                    self.error =
                        Some(tr("Custom actions need both a name and a command"));
                    return;
                }
                if editing != Some(name) && self.settings.custom_actions.contains_key(name) {
                    self.error = Some(trf(
                        "Custom action '{name}' already exists",
                        &[("name", name)],
                    ));
                    return;
                }
                if let Some(old) = editing {
                    if old != name {
                        self.settings.custom_actions.remove(old);
                    }
                }
                self.settings
                    .custom_actions
                    .insert(name.to_string(), command.to_string());
                self.save_settings();
                self.notice = Some(tr("Done"));
            }
            "hook_pre" => {
                self.settings.pre_commit_hook = (!value.is_empty()).then(|| value.clone());
                self.save_settings();
            }
            "hook_post" => {
                self.settings.post_commit_hook = (!value.is_empty()).then(|| value.clone());
                self.save_settings();
            }
            "git_path" => {
                self.settings.git_path = (!value.is_empty()).then(|| value.clone());
                self.rebuild_service();
                self.save_settings();
            }
            "proxy" => {
                self.settings.proxy = (!value.is_empty()).then(|| value.clone());
                self.rebuild_service();
                self.save_settings();
            }
            "ssh_key" => {
                self.settings.ssh_key = (!value.is_empty()).then(|| value.clone());
                self.rebuild_service();
                self.save_settings();
            }
            w if w.starts_with("rebase_message:") => {
                let idx: usize = w["rebase_message:".len()..].parse().unwrap_or(usize::MAX);
                if let Some(step) = self.rebase_plan.get_mut(idx) {
                    step.action = RebaseAction::Reword;
                    step.message = Some(value);
                }
            }
            "keymap_edit" => {
                if let Some(action) = self.keymap_action.take() {
                    let binding = value.clone();
                    if let Some(conflict) = gitloom_core::settings::conflicting_action(&self.settings.keymap, &action, &binding) {
                        self.error = Some(trf(
                            "Shortcut conflicts with {conflict}",
                            &[("conflict", &conflict)],
                        ));
                    } else {
                        self.settings.keymap.insert(action, binding);
                        self.notice = Some(tr("Keyboard shortcut updated"));
                        self.save_settings();
                    }
                } else {
                    let parts: Vec<&str> = value.splitn(2, '=').collect();
                    if parts.len() == 2 {
                        let action = parts[0].trim().to_string();
                        let binding = parts[1].trim().to_string();
                        if let Some(conflict) = gitloom_core::settings::conflicting_action(&self.settings.keymap, &action, &binding) {
                            self.error = Some(trf(
                                "Shortcut conflicts with {conflict}",
                                &[("conflict", &conflict)],
                            ));
                        } else {
                            self.settings.keymap.insert(action, binding);
                            self.save_settings();
                        }
                    }
                }
            }
            "log_filter" => {
                self.log_filter = value;
                self.follow_path = None;
                self.refresh();
            }
            w if w.starts_with("reword:") => {
                let hash = w["reword:".len()..].to_string();
                self.edit_commit_message(&hash, &value);
            }
            "clone_url" => {
                let parent = self.settings.default_clone_dir.clone().map(PathBuf::from)
                    .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
                self.clone_url(value, parent);
            }
            "clone_dir" => {
                self.open_repo(PathBuf::from(&value));
            }
            "create_repo" => {
                let dir = PathBuf::from(&value);
                if dir.exists() {
                    match self.service.init_repo(&dir) {
                        Ok(repo) => { let root = repo.root.clone(); self.open_repo(root); }
                        Err(e) => self.error = Some(e.to_string()),
                    }
                } else {
                    self.error = Some(trf(
                        "Directory does not exist: {path}",
                        &[("path", &dir.display().to_string())],
                    ));
                }
            }
            "find_action" => {
                let q = value.to_lowercase();
                let actions = [
                    ("commit", "Commit"), ("commit_push", "Commit and Push"), ("push", "Push"),
                    ("pull", "Pull"), ("fetch", "Fetch"), ("sync", "Sync"), ("refresh", "Refresh"),
                    ("open_commit", "Open Commit"), ("update", "Update Project"), ("diff", "Show Diff"),
                    ("prompt:new_branch", "New Branch"), ("prompt:new_tag", "New Tag"),
                    ("prompt:stash", "Stash"), ("stash_pop", "Stash Pop"),
                    ("stage_all", "Stage All"), ("unstage_all", "Unstage All"),
                    ("toggle:staging_area", "Toggle Staging Area"),
                    ("toggle:side_by_side", "Toggle Side-by-Side Diff"),
                    ("toggle:syntax_highlight", "Toggle Syntax Highlighting"),
                    ("toggle:inline_blame", "Inline Blame in Diffs"),
                    ("toggle:amend", "Amend Commit"),
                    ("menu:git", "Git Menu"),
                ];
                if let Some((key, _)) = actions.iter().find(|(_, label)| {
                    // Accept both the English action name and its localized
                    // label, so Find Action works in every supported language.
                    label.to_lowercase().contains(&q) || tr(label).to_lowercase().contains(&q)
                }) {
                    self.action(key);
                }
            }
            "changelist_move" => {
                if let Some(c) = self.selected_change.clone() {
                    self.changelists.insert(c.path, value);
                }
            }
            "new_changelist" => {
                if !self.settings.changelists.contains(&value) {
                    self.settings.changelists.push(value.clone());
                }
                self.save_settings();
                if let Some(c) = self.selected_change.clone() {
                    self.changelists.insert(c.path, value);
                }
            }
            _ => {}
        }
    }

    pub fn status_text(&self) -> String {
        if let Some(e) = &self.error {
            return e.clone();
        }
        if self.loading {
            return tr("Refreshing...");
        }
        let branch = self
            .status
            .branch
            .clone()
            .unwrap_or_else(|| tr("detached"));
        let n = self.changes.len();
        format!("{branch}  ·  {}", trf("{n} changes", &[("n", &n.to_string())]))
    }

    pub fn log_date(&self, commit: &Commit) -> String {
        format_log_date(commit.author_time)
    }

    pub fn default_remote(&self) -> String {
        self.remotes
            .first()
            .map(|r| r.name.clone())
            .unwrap_or_else(|| "origin".to_string())
    }

    pub fn close_context_menu(&mut self) {
        self.context_menu = None;
    }

    pub fn conflict_choose_line(&mut self, index: usize) {
        if let Some(file) = self.conflict_file.as_mut() {
            if matches!(file.segments.get(index), Some(MergeSegment::Conflict { .. })) {
                file.selected_line = Some(index);
                file.editing = true;
                self.editing_line = Some(index);
            }
        }
    }

    pub fn conflict_input_text(&self, path: &str, index: usize) -> String {
        let Some(file) = self.conflict_file.as_ref().filter(|f| f.path == path) else { return String::new(); };
        file.segments.get(index).and_then(|s| s.resolved_text()).unwrap_or("").to_string()
    }

    pub fn conflict_pick_both(&mut self, index: usize) {
        let Some(file) = self.conflict_file.as_mut() else { return; };
        if let Some(MergeSegment::Conflict { ours, theirs, .. }) = file.segments.get(index) {
            let mut both = ours.clone();
            if !both.is_empty() && !both.ends_with('\n') { both.push('\n'); }
            both.push_str(theirs);
            self.conflict_edit_line(index, both);
        }
    }

    pub fn conflict_fill_empty_combinations(&mut self) {
        let count = self.conflict_file.as_ref().map(|f| f.segments.len()).unwrap_or(0);
        for index in 0..count {
            let unresolved = self.conflict_file.as_ref().and_then(|f| f.segments.get(index)).is_some_and(|s| matches!(s, MergeSegment::Conflict { resolved: None, custom: None, .. }));
            if unresolved { self.conflict_pick_both(index); }
        }
    }

    pub fn conflict_save_custom(&mut self, text: String) {
        let Some(file) = self.conflict_file.as_mut() else { return; };
        if self.conflict_status.get(&file.path) == Some(&"applied") { return; }
        let Some(index) = self.editing_line.or(file.selected_line) else { return; };
        if let Some(MergeSegment::Conflict { custom, .. }) = file.segments.get_mut(index) {
            *custom = Some(text);
            file.selected_line = Some(index);
        }
        file.editing = false;
        self.editing_line = None;
    }

    pub fn pending_operations(&self) -> bool { self.pending > 0 }

    pub fn commit_action(&mut self, command: &str, arg: &str) {
        if !command.starts_with("history_") || arg.is_empty() { return; }
        self.context_menu = None;
        self.commit_menu.clear();
        let Some(commit) = self.commits.iter().find(|c| c.hash == arg).cloned() else {
            self.error = Some(tr("Select a commit first"));
            return;
        };
        let hash = commit.hash.clone();
        let short = commit.short_hash().to_string();
        if !self.history_commands(&commit).iter().any(|cmd| cmd.action == format!("{command}:{hash}") && cmd.enabled) {
            self.error = Some(tr("Unsupported action"));
            return;
        }
        match command {
            "history_reword" => self.open_prompt(tr("Edit Commit Message"), commit.subject.clone(), format!("history_reword:{hash}")),
            "history_drop" => self.confirm = Some((
                tr("Drop Commit"),
                trf(
                    r#"Drop commit "{subject}"? Its descendant commits will be replayed."#,
                    &[("subject", &commit.subject)],
                ),
                format!("history_drop:{hash}"),
            )),
            "history_reset_soft" | "history_reset_mixed" | "history_reset_hard" => {
                let mode = match command { "history_reset_soft" => "soft", "history_reset_mixed" => "mixed", _ => "hard" };
                let text = match mode {
                    "hard" => trf(
                        "Reset to {short} in hard mode? This will discard all uncommitted changes.",
                        &[("short", &short)],
                    ),
                    "mixed" => trf(
                        "Reset to {short} in mixed mode? This will reset your current branch index and leave uncommitted changes.",
                        &[("short", &short)],
                    ),
                    _ => trf(
                        "Reset to {short} in soft mode? This will move branch HEAD but leave both index and working tree unchanged.",
                        &[("short", &short)],
                    ),
                };
                self.confirm = Some((tr("Reset"), text, format!("history_reset_{mode}:{hash}")));
            }
            "history_checkout" => self.confirm = Some((
                tr("Checkout"),
                trf("Checkout {short} (detached HEAD)?", &[("short", &short)]),
                format!("history_checkout:{hash}"),
            )),
            "history_new_branch" => { self.history_base = Some(hash.clone()); self.open_prompt(tr("New Branch"), String::new(), format!("history_new_branch:{hash}")); },
            "history_new_tag" => { self.history_base = Some(hash.clone()); self.open_prompt(tr("New Tag"), String::new(), format!("history_new_tag:{hash}")); },
            "history_rebase_plan" => self.confirm = Some((tr("Interactive Rebase…"), tr("Choose which commits to rewrite on the current branch.").into(), format!("history_rebase_plan:{hash}"))),
            "history_copy_hash" => { self.clipboard_hash = Some(hash); }
            "history_copy_subject" => { self.clipboard_subject = Some(commit.subject.clone()); }
            "history_cherry_pick" => { self.launch_history("cherry", move |s, r| s.cherry_pick(r, &hash, false)); }
            "history_revert" => { self.launch_history("revert", move |s, r| s.revert(r, &hash)); }
            _ => self.error = Some(tr("Unsupported action")),
        }
    }

}
