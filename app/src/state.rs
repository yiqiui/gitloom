//! GPUI application state and background Git service bridge.
//! Reuses `gitloom-core` services and executor without duplicating any Git logic.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gitloom_core::diff::{side_by_side, FileDiff, SideRow};
use gitloom_core::diff::LineKind;
use gitloom_core::executor::Executor;
use gitloom_core::i18n::{tr, trf};
use gitloom_core::local_history::LocalHistoryEntry;
use gitloom_core::model::{
    change_entries, reset_impact, BlameLine, Branch, BranchInfo, ChangeEntry, Commit,
    CommandOutput, DiffRequest, DiffSpec, MergeSegment, Repo, RepoStatus,
    ResetImpact,
};
use gitloom_core::service::{
    BlameOptions, ChangeAction, CommitOptions, GitCliService, LfsStatus, LogQuery, MergeOptions,
    Progress, PullOptions, PushOptions, RebaseAction, RebaseStep, ReflogEntry, RepoService,
    StackBranch, Submodule, SubmoduleUpdateOptions, ThreeWay, EMPTY_TREE,
};
use gitloom_core::settings::{Settings, UpdatePolicy};
use gitloom_core::commit_menu::{commit_commands, default_shortcut};
use gpui_kit::gpui::{App, Context};
use crate::GitLoomApp;

/// Commands offered by the Find Action dialog, in their default order.
/// The label is a translation key as well as the English display name.
const FIND_ACTIONS: &[(&str, &str)] = &[
    ("commit", "Commit"),
    ("commit_push", "Commit and Push"),
    ("push", "Push"),
    ("pull", "Pull"),
    ("fetch", "Fetch"),
    ("sync", "Sync"),
    ("refresh", "Refresh"),
    ("open_commit", "Open Commit"),
    ("update", "Update Project"),
    ("diff", "Show Diff"),
    ("prompt:new_branch", "New Branch"),
    ("prompt:new_tag", "New Tag"),
    ("prompt:stash", "Stash"),
    ("stash_pop", "Stash Pop"),
    ("stage_all", "Stage All"),
    ("unstage_all", "Unstage All"),
    ("toggle:staging_area", "Toggle Staging Area"),
    ("toggle:side_by_side", "Toggle Side-by-Side Diff"),
    ("toggle:syntax_highlight", "Toggle Syntax Highlighting"),
    ("toggle:inline_blame", "Inline Blame in Diffs"),
    ("toggle:amend", "Amend Commit"),
    ("commit_generate_message", "Generate with AI"),
    ("commit_apply_template", "Template"),
    ("menu:git", "Git Menu"),
    ("open_terminal", "Open Terminal"),
    ("prompt:clone_url", "Clone repository…"),
    ("prompt:open_repo", "Open repository…"),
    ("compare", "Compare revisions…"),
    ("show_reflog", "Show Reflog…"),
    ("undo_last_commit", "Undo Last Commit"),
    ("show_lfs", "Git LFS"),
    ("show_local_history", "Local History"),
];

/// How many commits History fetches per page; "Load more" adds another page.
const LOG_PAGE: usize = 150;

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
    Lfs,
    LocalHistory,
    Console,
    Settings,
}

/// Resolve a tab slug — the names accepted by `GITLOOM_TAB` and the `tab:`
/// action keys emitted by generic buttons (header gear, blame History, …).
fn tab_from_key(name: &str) -> Option<Tab> {
    Some(match name {
        "commit" => Tab::Commit,
        "log" => Tab::Log,
        "blame" => Tab::Blame,
        "branches" => Tab::Branches,
        "worktree" => Tab::Worktree,
        "stashes" => Tab::Stashes,
        "tags" => Tab::Tags,
        "remotes" => Tab::Remotes,
        "submodules" => Tab::Submodules,
        "prs" => Tab::PullRequests,
        "lfs" => Tab::Lfs,
        "local_history" => Tab::LocalHistory,
        "console" => Tab::Console,
        "settings" => Tab::Settings,
        _ => return None,
    })
}

pub struct GitEvent {
    /// Correlation id carried for future cancellation plumbing; not read yet.
    #[allow(dead_code)]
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

/// Where the pointer rests over the diff minimap. `row` indexes the flattened
/// minimap rows (hunk headers included); `top` is the hover preview's offset
/// from the top of the diff pane, in logical pixels.
#[derive(Clone, Copy)]
pub struct MinimapHover {
    pub row: usize,
    pub top: f32,
}

/// An arbitrary two-revision comparison, shown in place of the commit details
/// in the History pane.
#[derive(Clone, Debug, Default)]
pub struct CompareState {
    pub from: String,
    pub to: String,
    pub files: Vec<gitloom_core::model::FileChange>,
    pub selected: Option<String>,
    pub loading: bool,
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
    pub lfs: Option<LfsStatus>,
    /// Branch stack from the root down to the current branch.
    pub stack: Vec<StackBranch>,
    /// Whether the Branches page stack section is expanded.
    pub stack_open: bool,
    pub log_filter: String,
    /// Structured History filter fields; the search prompt accepts
    /// `author:… path:… since:… until:…` tokens next to free text.
    pub log_author: String,
    pub log_path: String,
    pub log_since: String,
    pub log_until: String,
    /// Number of commits requested for History and whether another page exists.
    pub log_limit: usize,
    pub log_has_more: bool,
    /// Search every local/remote branch and tag for History instead of only HEAD.
    pub log_all_branches: bool,
    pub active_tab: Tab,
    pub selected_change: Option<ChangeEntry>,
    pub selected_commit: Option<Commit>,
    pub commit_files: Vec<gitloom_core::model::FileChange>,
    pub diff: Option<FileDiff>,
    pub selected_commit_file: Option<String>,
    /// Arbitrary two-revision comparison shown above the History file list.
    pub compare: Option<CompareState>,
    /// Base revision kept between the two Compare prompts.
    pub compare_draft_from: String,
    /// Two commits selected for a direct comparison, newest first.
    pub compare_selection: Vec<Commit>,
    /// The spec of the diff currently on screen, so changing diff options
    /// (whitespace, context lines) can rebuild exactly that comparison.
    pub last_diff_spec: Option<DiffSpec>,
    /// True only while a diff request is actually in flight. A selected commit
    /// without a selected file has no request and must not look like loading.
    pub diff_loading: bool,
    /// Side-by-side layout is computed once per loaded diff, not on every frame.
    pub diff_side_rows: Vec<Vec<SideRow>>,
    pub diff_empty: bool,
    pub diff_blame: Vec<BlameLine>,
    pub diff_blame_line: Option<u32>,
    pub diff_blame_target: Option<DiffBlameTarget>,
    /// Pointer position over the diff minimap, driving the hover code preview.
    pub minimap_hover: Option<MinimapHover>,
    /// Changed lines ticked for a partial stage/unstage/discard, keyed by
    /// `(hunk index, old line number, new line number)`.
    pub diff_sel: HashSet<(usize, Option<u32>, Option<u32>)>,
    /// After a hunk action the next status refresh re-selects this path; the
    /// bool says whether the staged entry is the preferred one.
    pub diff_reload: Option<(String, bool)>,
    pub blame: Vec<BlameLine>,
    pub blame_path: Option<String>,
    /// Options and revision of the Blame view (session-scoped).
    pub blame_ignore_ws: bool,
    pub blame_ignore_revs: Option<String>,
    /// Revision shown by the Blame view; `None` blames the working tree.
    pub blame_rev: Option<String>,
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
    /// True while the commit-message history dialog is open.
    pub msg_history_open: bool,
    /// Deduplicated recent commit messages loaded for the history dialog.
    pub msg_history: Vec<String>,
    /// True while the reflog dialog is open.
    pub reflog_open: bool,
    /// Entries loaded for the reflog dialog, newest first.
    pub reflog: Vec<ReflogEntry>,
    pub reflog_loading: bool,
    /// Commit picked from the reflog: keep its details visible even when it is
    /// not reachable from the refreshed history list.
    pinned_commit: Option<String>,
    /// Push options dialog: chosen remote and opt-in switches.
    pub push_dialog: bool,
    pub push_remote: String,
    pub push_set_upstream: bool,
    pub push_force_lease: bool,
    pub push_dry_run: bool,
    pub push_tags: bool,
    /// "Push up to here" target: (hash, remote, branch).
    pub push_upto: Option<(String, String, String)>,
    /// Push-commits dialog: unpushed commits and how many oldest commits up to
    /// the chosen one to push (0 = everything, up to HEAD).
    pub push_commits: Vec<Commit>,
    pub push_commits_dialog: bool,
    pub push_commits_take: usize,
    pub push_commits_loading: bool,
    /// Pull options dialog.
    pub pull_dialog: bool,
    pub pull_rebase_opt: bool,
    pub pull_autostash: bool,
    pub pull_ff_only: bool,
    /// Branch whose merge-options dialog is open, plus its switches.
    pub merge_dialog: Option<String>,
    pub merge_ff_only: bool,
    pub merge_no_ff: bool,
    pub merge_squash: bool,
    pub merge_no_commit_opt: bool,
    /// Merge strategy (`-s`) and strategy option (`-X`) chosen in that dialog.
    pub merge_strategy: String,
    pub merge_strategy_option: String,
    /// Remote branch rename prompt target: (remote, old branch name).
    pub rename_remote_target: Option<(String, String)>,
    /// Local History dialog: the inspected file, its snapshots (newest first)
    /// and the diff preview of the selected snapshot against the working file.
    /// The Local History side panel shares this state.
    pub local_history_dialog: bool,
    pub local_history_path: String,
    pub local_history_entries: Vec<LocalHistoryEntry>,
    pub local_history_selected: usize,
    pub local_history_preview: String,
    pub local_history_preview_loading: bool,
    /// Local History panel: every path that has at least one snapshot.
    pub local_history_paths: Vec<String>,
    pub local_history_paths_loading: bool,
    /// Submodule update options dialog.
    pub submodule_update_dialog: bool,
    pub sub_update_init: bool,
    pub sub_update_remote: bool,
    pub sub_update_recursive: bool,
    pub sub_update_force: bool,
    pub sub_update_depth: String,
    pub menu: Option<String>,
    /// Commit and its window-space position while the log context menu is open.
    pub context_menu: Option<(Commit, gpui_kit::gpui::Point<gpui_kit::gpui::Pixels>)>,
    pub change_menu: Option<(String, gpui_kit::gpui::Point<gpui_kit::gpui::Pixels>)>,
    /// Branch name whose action menu is open in the branch list.
    pub branch_menu: Option<String>,
    /// True while `git bisect` is in progress in the open repository.
    pub bisect_active: bool,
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
    /// In-flight history-rewriting operations (cherry-pick/revert). Unlike
    /// `pending`, background read-only refreshes never set this.
    pub history_busy: usize,
    pub commit_input_version: u64,
    pub ai_busy: bool,
    /// AI split-commit plan shown in the dialog; `split_hash` is its commit.
    pub split_plan: Option<gitloom_core::ai_commit::SplitPlan>,
    pub split_hash: String,
    pub split_loading: bool,
    pub pr_selected: Option<u64>,
    pub pr_detail: String,
    pub pr_comments_text: String,
    pub pr_detail_loading: bool,
    pub pr_creating: bool,
    pub pr_new_title: String,
    pub pr_new_body: String,
    pub pr_base: String,
    pub pr_comment_new: String,
    /// Latest CI checks text fetched for the selected pull request.
    pub pr_checks_text: String,
    pub pr_checks_loading: bool,
    /// Merge method cycled by the PR page: merge, squash or rebase.
    pub pr_merge_method: String,
    pub commit_menu: Vec<gitloom_core::commit_menu::CommitCommand>,
    /// Local capability bits (HEAD-reachable, exclusive to first-parent
    /// lineage, linear to HEAD) for the selected commit.
    pub commit_eligibility: Option<(String, u8)>,
    eligibility_seq: u64,
    reset_preview: Option<(u64, ResetImpact)>,
    reset_seq: u64,
    deferred_history: Option<(u64, String)>,
    rebase_target: Option<String>,
    pub clipboard_hash: Option<String>,
    pub conflict_notice: Option<String>,
    conflict_resolve_seq: u64,
    event_seq: u64,
    pub clipboard_subject: Option<String>,
    /// Reserved sidebar collapse state; the sidebar persists this but does not
    /// read it back until the grouped navigator ships.
    #[allow(dead_code)]
    pub sidebar_groups: HashMap<String, bool>,
    pub conflicts: Vec<String>,
    /// Kept alongside `conflicts` for the upcoming conflict preview pane.
    #[allow(dead_code)]
    pub conflict_text: String,
    pub input: String,
    /// Parent directory entered in the Clone Repository dialog.
    pub clone_dir: String,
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
    /// Tracks the next passive remote update. Fetch never merges or pushes.
    next_auto_fetch: Option<Instant>,
    auto_fetch_busy: bool,
    pub auto_fetch_error: Option<String>,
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
        let (executor, _rx) = Executor::channel(move || { dirty.store(true, Ordering::Release); });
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
            lfs: None,
            stack: Vec::new(),
            stack_open: true,
            log_filter: String::new(),
            log_author: String::new(),
            log_path: String::new(),
            log_since: String::new(),
            log_until: String::new(),
            log_limit: LOG_PAGE,
            log_has_more: false,
            log_all_branches: true,
            active_tab: Tab::Commit,
            selected_change: None,
            selected_commit: None,
            commit_files: Vec::new(),
            diff: None,
            selected_commit_file: None,
            compare: None,
            compare_draft_from: String::new(),
            compare_selection: Vec::new(),
            diff_loading: false,
            diff_side_rows: Vec::new(),
            diff_empty: false,
            diff_blame: Vec::new(),
            diff_blame_line: None,
            diff_blame_target: None,
            last_diff_spec: None,
            minimap_hover: None,
            diff_sel: HashSet::new(),
            diff_reload: None,
            blame: Vec::new(),
            blame_path: None,
            blame_ignore_ws: false,
            blame_ignore_revs: None,
            blame_rev: None,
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
            msg_history_open: false,
            msg_history: Vec::new(),
            reflog_open: false,
            reflog: Vec::new(),
            reflog_loading: false,
            pinned_commit: None,
            push_dialog: false,
            push_remote: String::new(),
            push_set_upstream: false,
            push_force_lease: false,
            push_dry_run: false,
            push_tags: false,
            push_upto: None,
            push_commits: Vec::new(),
            push_commits_dialog: false,
            push_commits_take: 0,
            push_commits_loading: false,
            local_history_dialog: false,
            local_history_path: String::new(),
            local_history_entries: Vec::new(),
            local_history_selected: 0,
            local_history_preview: String::new(),
            local_history_preview_loading: false,
            local_history_paths: Vec::new(),
            local_history_paths_loading: false,
            pull_dialog: false,
            pull_rebase_opt: false,
            pull_autostash: false,
            pull_ff_only: false,
            merge_dialog: None,
            merge_ff_only: false,
            merge_no_ff: false,
            merge_squash: false,
            merge_no_commit_opt: false,
            merge_strategy: String::new(),
            merge_strategy_option: String::new(),
            rename_remote_target: None,
            submodule_update_dialog: false,
            sub_update_init: true,
            sub_update_remote: false,
            sub_update_recursive: false,
            sub_update_force: false,
            sub_update_depth: String::new(),
            menu: std::env::var("GITLOOM_MENU").ok(),
            context_menu: None,
            change_menu: None,
            branch_menu: None,
            bisect_active: false,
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
            history_busy: 0,
            commit_input_version: 0,
            ai_busy: false,
            split_plan: None,
            split_hash: String::new(),
            split_loading: false,
            pr_selected: None,
            pr_detail: String::new(),
            pr_comments_text: String::new(),
            pr_detail_loading: false,
            pr_creating: false,
            pr_new_title: String::new(),
            pr_new_body: String::new(),
            pr_base: "main".to_string(),
            pr_comment_new: String::new(),
            pr_checks_text: String::new(),
            pr_checks_loading: false,
            pr_merge_method: "merge".to_string(),
            commit_menu: Vec::new(),
            commit_eligibility: None,
            eligibility_seq: 0,
            reset_preview: None,
            reset_seq: 0,
            deferred_history: None,
            rebase_target: None,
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
            clone_dir: String::new(),
            keymap_action: None,
            settings_tab: "appearance".to_string(),
            pending_save: false,
            update_entries: Vec::new(),
            update_error: None,
            update_expanded: None,
            update_checked: false,
            update_loading: false,
            next_auto_fetch: None,
            auto_fetch_busy: false,
            auto_fetch_error: None,
            epoch: 0,
            diff_blame_seq: 0,
            blame_seq: 0,
            pending: 0,
            events: Arc::new(Mutex::new(Vec::new())),
            executor,
        };
        if let Ok(t) = std::env::var("GITLOOM_TAB") {
            if let Some(tab) = tab_from_key(&t) {
                state.active_tab = tab;
            }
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
        state.schedule_auto_fetch();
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

    pub fn tick_auto_fetch(&mut self) {
        let due = self.next_auto_fetch.is_some_and(|at| at <= Instant::now());
        if due {
            self.auto_fetch();
        }
    }

    fn schedule_auto_fetch(&mut self) {
        self.next_auto_fetch = self.settings.auto_fetch.then(|| {
            Instant::now() + Duration::from_secs(auto_fetch_interval(self.settings.auto_fetch_minutes))
        });
    }

    pub fn auto_fetch(&mut self) {
        if self.repo.is_none() || !self.settings.auto_fetch || self.auto_fetch_busy {
            return;
        }
        self.schedule_auto_fetch();
        self.auto_fetch_busy = true;
        self.spawn("auto_fetch", |s, r| s.fetch(r, true, false));
    }

    pub fn rebuild_service(&mut self) {
        self.service = Self::make_service(&self.settings);
    }

    pub fn save_settings(&mut self) {
        let _ = self.settings.save();
        gitloom_core::i18n::set_lang(self.settings.lang);
    }

    /// Record a used commit message in the settings history (deduplicated,
    /// newest first, capped) so the message dialog can offer it again.
    pub fn remember_commit_message(&mut self, msg: &str) {
        push_commit_history(&mut self.settings.commit_history, msg);
        self.save_settings();
    }

    /// Open the user's configured external terminal (or an OS default) at the
    /// repository root.
    pub fn open_external_terminal(&self) -> Result<(), String> {
        let Some(repo) = self.repo.as_ref() else {
            return Err(tr("No repository open"));
        };
        launch_external(self.settings.external_terminal.as_deref(), None, &repo.root, true)
    }

    /// Open a file (absolute path) in the user's configured external editor
    /// (or an OS default).
    pub fn open_external_editor(&self, path: &str) -> Result<(), String> {
        let Some(repo) = self.repo.as_ref() else {
            return Err(tr("No repository open"));
        };
        let abs = repo.root.join(path);
        launch_external(
            self.settings.external_editor.as_deref(),
            Some(&abs.display().to_string()),
            &repo.root,
            false,
        )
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
            s.blame(r, &path, revision.as_deref(), &BlameOptions::default())
        });
    }

    /// Current blame options for the Blame view.
    fn blame_options(&self) -> BlameOptions {
        BlameOptions {
            ignore_whitespace: self.blame_ignore_ws,
            ignore_revs_file: self.blame_ignore_revs.clone(),
        }
    }

    /// Re-read the Blame view with the current path, revision and options.
    /// Opening a new path bumps the ticket so a late answer cannot overwrite it.
    fn request_blame(&mut self) {
        let Some(path) = self.blame_path.clone() else {
            return;
        };
        self.blame_seq = self.blame_seq.wrapping_add(1);
        let ticket = self.blame_seq;
        self.blame.clear();
        let rev = self.blame_rev.clone();
        let options = self.blame_options();
        self.spawn(format!("blame:{ticket}"), move |s, r| {
            s.blame(r, &path, rev.as_deref(), &options)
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

    /// True when the diff on screen belongs to the working tree or the index,
    /// so hunks and single lines can be staged, unstaged or discarded.
    pub fn diff_actions_available(&self) -> bool {
        matches!(
            self.diff.as_ref().map(|d| &d.spec),
            Some(DiffSpec::Work { .. }) | Some(DiffSpec::Untracked { .. })
        )
    }

    /// The diff shows the staged side of a change.
    pub fn diff_staged_view(&self) -> bool {
        matches!(
            self.diff.as_ref().map(|d| &d.spec),
            Some(DiffSpec::Work { staged: true, .. })
        )
    }

    /// Tick or untick one changed line. The key is `(hunk, old_no, new_no)`.
    pub fn toggle_diff_line(&mut self, key: (usize, Option<u32>, Option<u32>)) {
        let Some(diff) = self.diff.as_ref() else { return };
        let changed = diff.hunks.get(key.0).is_some_and(|h| {
            h.lines.iter().any(|l| {
                l.old_no == key.1 && l.new_no == key.2 && l.kind != LineKind::Context
            })
        });
        if !changed {
            return;
        }
        if !self.diff_sel.remove(&key) {
            self.diff_sel.insert(key);
        }
    }

    /// Tick every changed line of a hunk, or clear them when all were ticked.
    pub fn toggle_diff_hunk(&mut self, hunk: usize) {
        let Some(h) = self.diff.as_ref().and_then(|d| d.hunks.get(hunk)) else { return };
        let keys: Vec<_> = h
            .lines
            .iter()
            .filter(|l| l.kind != LineKind::Context)
            .map(|l| (hunk, l.old_no, l.new_no))
            .collect();
        if keys.is_empty() {
            return;
        }
        let all = keys.iter().all(|k| self.diff_sel.contains(k));
        for k in keys {
            if all {
                self.diff_sel.remove(&k);
            } else {
                self.diff_sel.insert(k);
            }
        }
    }

    /// Toggle a group of changed lines together (a side-by-side row pair: the
    /// deleted line and the added line that replaced it).
    pub fn toggle_diff_keys(&mut self, keys: &[(usize, Option<u32>, Option<u32>)]) {
        if keys.is_empty() {
            return;
        }
        let all = keys.iter().all(|k| self.diff_sel.contains(k));
        for k in keys {
            if all {
                self.diff_sel.remove(k);
            } else {
                self.diff_sel.insert(*k);
            }
        }
    }

    /// `(all, some)`: whether every / at least one changed line of the hunk is ticked.
    pub fn hunk_selection(&self, hunk: usize) -> (bool, bool) {
        let Some(h) = self.diff.as_ref().and_then(|d| d.hunks.get(hunk)) else {
            return (false, false);
        };
        let keys: Vec<_> = h
            .lines
            .iter()
            .filter(|l| l.kind != LineKind::Context)
            .map(|l| (hunk, l.old_no, l.new_no))
            .collect();
        if keys.is_empty() {
            return (false, false);
        }
        let some = keys.iter().any(|k| self.diff_sel.contains(k));
        let all = keys.iter().all(|k| self.diff_sel.contains(k));
        (all, some)
    }

    pub fn clear_diff_selection(&mut self) {
        self.diff_sel.clear();
    }

    fn spawn_hunk_action(
        &mut self,
        diff: FileDiff,
        jobs: Vec<(usize, Option<Vec<bool>>)>,
        action: ChangeAction,
    ) {
        if jobs.is_empty() {
            return;
        }
        let path = diff.path.clone();
        let spec = diff.spec.clone();
        // Prefer keeping the side the user was working on: after staging one
        // hunk the remaining unstaged diff stays in front, after unstaging the
        // remaining staged diff does. The other side is the fallback.
        self.diff_reload = Some((path, matches!(action, ChangeAction::Unstage)));
        let (ws, ctx) = (self.settings.diff_whitespace, self.settings.diff_context);
        self.spawn("hunk_action", move |s, r| {
            let mut req = DiffRequest::new(spec.clone());
            req.ws = ws;
            req.ctx = ctx;
            let mut out = None;
            for (hi, flags) in &jobs {
                out = Some(s.apply_hunk_change(r, &req, *hi, flags.as_deref(), action)?);
            }
            out.ok_or_else(|| {
                gitloom_core::Error::Invalid("No lines selected for this change".to_string())
            })
        });
    }

    /// Stage, unstage or discard one hunk. When lines inside the hunk are
    /// ticked only those lines are applied (partial hunk staging), otherwise
    /// the whole hunk.
    pub fn hunk_change(&mut self, hunk: usize, action: ChangeAction) {
        let Some(diff) = self.diff.clone() else { return };
        if !self.diff_actions_available() {
            return;
        }
        let Some(h) = diff.hunks.get(hunk) else { return };
        let mut flags = Vec::with_capacity(h.lines.len());
        let mut any = false;
        for l in &h.lines {
            let sel = l.kind != LineKind::Context
                && self.diff_sel.contains(&(hunk, l.old_no, l.new_no));
            any |= sel;
            flags.push(sel);
        }
        let flags = if any { Some(flags) } else { None };
        self.diff_sel.clear();
        self.spawn_hunk_action(diff, vec![(hunk, flags)], action);
    }

    /// Apply the currently ticked lines across every hunk they belong to.
    pub fn apply_diff_selection(&mut self, action: ChangeAction) {
        let Some(diff) = self.diff.clone() else { return };
        if !self.diff_actions_available() {
            return;
        }
        let mut jobs: Vec<(usize, Option<Vec<bool>>)> = Vec::new();
        for (hi, h) in diff.hunks.iter().enumerate() {
            let mut flags = Vec::with_capacity(h.lines.len());
            let mut any = false;
            for l in &h.lines {
                let sel = l.kind != LineKind::Context
                    && self.diff_sel.contains(&(hi, l.old_no, l.new_no));
                any |= sel;
                flags.push(sel);
            }
            if any {
                jobs.push((hi, Some(flags)));
            }
        }
        if jobs.is_empty() {
            return;
        }
        // Descending: applying an earlier hunk shifts the indices of the
        // hunks that follow, so work from the bottom of the file upwards.
        jobs.sort_by_key(|j| std::cmp::Reverse(j.0));
        self.diff_sel.clear();
        self.spawn_hunk_action(diff, jobs, action);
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

    /// Open the "Push up to here" dialog for the current branch. `target` is
    /// an optional full commit hash: when it is among the unpushed commits,
    /// the dialog starts with "push everything up to that commit" selected.
    pub fn open_push_commits_dialog(&mut self, target: Option<String>) {
        let remote = self
            .remotes
            .iter()
            .find(|r| {
                self.status
                    .upstream
                    .as_deref()
                    .is_some_and(|u| u.starts_with(&format!("{}/", r.name)))
            })
            .or_else(|| self.remotes.iter().find(|r| r.name == "origin"))
            .or_else(|| self.remotes.first())
            .map(|r| r.name.clone())
            .unwrap_or_default();
        let branch = self.status.branch.clone().unwrap_or_default();
        self.push_upto = Some((target.filter(|t| !t.is_empty()).unwrap_or_default(), remote, branch));
        self.push_commits.clear();
        self.push_commits_take = 0;
        self.push_commits_loading = true;
        self.push_commits_dialog = true;
        self.spawn("push_commits", move |s, r| s.unpushed_commits(r, 40));
    }

    /// Open the Local History dialog for one working-tree file.
    pub fn open_local_history(&mut self, path: &str) {
        self.local_history_path = path.to_string();
        self.local_history_entries.clear();
        self.local_history_selected = 0;
        self.local_history_preview.clear();
        self.local_history_preview_loading = false;
        self.local_history_dialog = true;
        let p = path.to_string();
        self.spawn("local_history", move |s, r| s.local_history_list(r, &p));
    }

    /// Select one snapshot in the Local History dialog and load its diff
    /// against the current working file.
    pub fn select_local_history(&mut self, idx: usize) {
        if idx >= self.local_history_entries.len() {
            return;
        }
        self.local_history_selected = idx;
        self.local_history_preview.clear();
        self.local_history_preview_loading = true;
        let path = self.local_history_path.clone();
        let id = self.local_history_entries[idx].id.clone();
        self.spawn("local_history_preview", move |s, r| {
            s.local_history_diff(r, &path, &id)
        });
    }

    /// Configured Local History retention (snapshots kept per file).
    fn lh_keep(&self) -> usize {
        self.settings.local_history_retention.min(1000) as usize
    }

    /// Record a manual snapshot of the dialog's file.
    pub fn record_local_history(&mut self) {
        let path = self.local_history_path.clone();
        if path.is_empty() {
            return;
        }
        let keep = self.lh_keep();
        self.spawn("local_history_record", move |s, r| {
            s.local_history_snapshot(r, &[path], "Manual", keep)
        });
    }

    /// Restore the selected snapshot over the working file. The op event
    /// refreshes the app and shows a dedicated notice.
    pub fn restore_local_history(&mut self) {
        if self.local_history_selected >= self.local_history_entries.len() {
            return;
        }
        let path = self.local_history_path.clone();
        let id = self.local_history_entries[self.local_history_selected].id.clone();
        let keep = self.lh_keep();
        self.local_history_dialog = false;
        self.spawn("op:local_history_restore", move |s, r| {
            s.local_history_restore(r, &path, &id, keep)?;
            Ok(CommandOutput {
                cmd: format!("local history restore {path}"),
                stdout: String::new(),
                stderr: String::new(),
                code: 0,
            })
        });
    }

    /// Local History panel: load every path that has snapshots.
    pub fn load_local_history_paths(&mut self) {
        self.local_history_paths.clear();
        self.local_history_paths_loading = true;
        self.spawn("local_history_paths", move |s, r| s.local_history_paths(r));
    }

    /// Local History panel: focus one file's snapshots without opening the
    /// modal dialog (the dialog shares the same state).
    pub fn pick_local_history_file(&mut self, path: &str) {
        self.local_history_path = path.to_string();
        self.local_history_entries.clear();
        self.local_history_selected = 0;
        self.local_history_preview.clear();
        self.local_history_preview_loading = false;
        let p = path.to_string();
        self.spawn("local_history", move |s, r| s.local_history_list(r, &p));
    }

    /// Local History panel: delete every snapshot in this repository.
    pub fn clear_local_history(&mut self) {
        self.spawn("op:local_history_clear", move |s, r| {
            s.local_history_clear(r)?;
            Ok(CommandOutput {
                cmd: "local history clear".to_string(),
                stdout: String::new(),
                stderr: String::new(),
                code: 0,
            })
        });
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
        self.branch_menu = None;
        self.select_commit(commit.clone());
        self.context_menu = Some((commit.clone(), position));
        self.commit_menu = self.history_commands(&commit);
        self.eligibility_seq = self.eligibility_seq.wrapping_add(1);
        let seq = self.eligibility_seq;
        if self.status.in_progress.is_none() && commit.hash.len() >= 40 {
            let hash = commit.hash.clone();
            self.launch_private("commit_eligibility", seq, move |s, r| s.commit_command_eligibility(r, &hash).map(|bits| (hash, bits)));
        }
        cx.notify();
    }
    pub fn show_change_menu(&mut self, path: String, position: gpui_kit::gpui::Point<gpui_kit::gpui::Pixels>, cx: &mut Context<GitLoomApp>) {
        self.context_menu = None;
        self.branch_menu = None;
        if let Some(c) = self.changes.iter().find(|c| c.path == path).cloned() {
            self.selected_change = Some(c);
        }
        self.change_menu = Some((path, position));
        cx.notify();
    }
    pub fn show_branch_menu(&mut self, branch: &str, cx: &mut Context<GitLoomApp>) {
        if self.branch_menu.as_deref() == Some(branch) {
            self.branch_menu = None;
        } else {
            self.close_context_menu();
            self.branch_menu = Some(branch.to_string());
        }
        cx.notify();
    }
    pub fn history_commands(&self, commit: &Commit) -> Vec<gitloom_core::commit_menu::CommitCommand> {
        let ready = self.commit_eligibility.as_ref().filter(|(h, _)| *h == commit.hash)
            .map(|(_, bits)| *bits).filter(|_| !self.pending_operations() && self.status.in_progress.is_none() && commit.hash.len() >= 40);
        let reachable = ready.is_some_and(|b| b & 1 != 0);
        let rewritable = ready.is_some_and(|b| b & 3 == 3) && commit.parents.len() == 1;
        let mut commands = commit_commands(&commit.hash, &commit.subject, reachable, reachable);
        for cmd in &mut commands {
            // Only graph-dependent rewrites need the eligibility result; safe
            // commands (cherry-pick, revert, checkout, branch/tag, copy) stay
            // usable immediately so the menu never opens entirely greyed out.
            if matches!(cmd.action.split_once(':').map(|(id, _)| id).unwrap_or_default(),
                gitloom_core::commit_menu::COMMAND_REWORD | gitloom_core::commit_menu::COMMAND_DROP | gitloom_core::commit_menu::COMMAND_REBASE_PLAN
                if !rewritable) {
                cmd.enabled = false;
            }
            if matches!(cmd.action.split_once(':').map(|(id, _)| id).unwrap_or_default(),
                gitloom_core::commit_menu::COMMAND_RESET_SOFT | gitloom_core::commit_menu::COMMAND_RESET_MIXED | gitloom_core::commit_menu::COMMAND_RESET_HARD | gitloom_core::commit_menu::COMMAND_RESET_KEEP
                if ready.is_none()) {
                cmd.enabled = false;
            }
            if cmd.action.starts_with("history_checkout:") { cmd.enabled = !self.status.detached; }
            if !cmd.enabled { cmd.shortcut = None; }
        }
        commands
    }
    fn launch_private<F, V>(&mut self, key: &str, seq: u64, job: F)
    where
        F: FnOnce(&GitCliService, &Repo) -> gitloom_core::Result<V> + Send + 'static,
        V: Send + 'static,
    {
        self.spawn(format!("private:{key}:{seq}"), job);
    }
    pub fn reset_preview(&self) -> Option<ResetImpact> {
        if self.confirm.as_ref().is_none_or(|(_, _, key)| !key.starts_with("history_reset_")) { return None; }
        self.reset_preview.clone().filter(|(seq, _)| *seq == self.reset_seq).map(|(_, impact)| impact)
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

    pub fn conflict_edit_line(&mut self, index: usize, text: String) {
        let Some(file) = self.conflict_file.as_mut() else { return; };
        if self.conflict_status.get(&file.path) == Some(&"applied") { return; }
        if let Some(MergeSegment::Conflict { custom, .. }) = file.segments.get_mut(index) {
            *custom = Some(text);
            file.selected_line = Some(index);
            file.editing = true;
        }
    }

    pub fn drain(&mut self, cx: &mut Context<GitLoomApp>) {
        let menu_was_open = self.context_menu.is_some();
        self.drain_events(cx);
        // The menu snapshot follows background loading. Right-clicking starts
        // commit-file loading; once the queue is idle the rewrite actions that
        // were waiting on it must become clickable without reopening the menu.
        if menu_was_open && self.context_menu.is_some() {
            if let Some((commit, _)) = self.context_menu.clone() {
                self.commit_menu = self.history_commands(&commit);
            }
        }
        if self.conflict_resolver_open && self.conflict_error.is_none()
            && self.conflict_file.is_none() && !self.conflict_loading
            && !self.conflicts.is_empty() {
            self.select_conflict(self.conflicts.first().unwrap().clone());
        }
    }

    fn drain_events(&mut self, _cx: &mut Context<GitLoomApp>) {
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
            if ev.key.starts_with("op:_history_") {
                self.history_busy = self.history_busy.saturating_sub(1);
                if self.history_busy == 0 { self.history_op = None; }
            }
            let is_control = ev.key == "op"
                || ev.key == "cloned"
                || ev.key == "updates"
                || ev.key == "auto_fetch";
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
                                // A hunk action just finished: the refreshed
                                // status tells us which entry to show now.
                                if let Some((path, prefer_staged)) = self.diff_reload.take() {
                                    let pick = self
                                        .changes
                                        .iter()
                                        .find(|c| c.path == path && c.staged == prefer_staged)
                                        .or_else(|| self.changes.iter().find(|c| c.path == path))
                                        .cloned();
                                    if let Some(c) = pick {
                                        self.select_change(c);
                                    } else {
                                        self.selected_change = None;
                                        self.diff = None;
                                        self.minimap_hover = None;
                                        self.diff_sel.clear();
                                        self.diff_loading = false;
                                        self.diff_side_rows.clear();
                                        self.diff_empty = false;
                                        self.set_diff_blame_target(None);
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
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<(Vec<Commit>, bool)>>() {
                        if let Ok((commits, more)) = *v {
                            self.commits = commits;
                            self.compare_selection
                                .retain(|selected| self.commits.iter().any(|c| c.hash == selected.hash));
                            self.log_has_more = more;
                            self.bisect_active = self.repo.as_ref()
                                .is_some_and(|r| r.git_dir.join("BISECT_LOG").exists());
                            if let Some(selected) = self.selected_commit.clone() {
                                if let Some(fresh) = self.commits.iter().find(|c| c.hash == selected.hash) {
                                    self.selected_commit = Some(fresh.clone());
                                } else if self.pinned_commit.as_deref() != Some(selected.hash.as_str()) {
                                    // A history rewrite moved or removed the selected
                                    // commit. Never leave its stale details on screen.
                                    self.selected_commit = None;
                                    self.commit_files.clear();
                                    self.diff = None;
                                    self.minimap_hover = None;
                                    self.diff_loading = false;
                                    self.diff_side_rows.clear();
                                    self.diff_empty = false;
                                    self.set_diff_blame_target(None);
                                }
                            } else if let Some(first) = self.commits.first().cloned() {
                                // IDEA-style: show HEAD's details immediately instead
                                // of an empty right pane on first load.
                                self.select_commit(first);
                            }
                        }
                    }
                }
                "msg_history" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<Commit>>>() {
                        if let Ok(commits) = *v {
                            let mut msgs = self.settings.commit_history.clone();
                            for c in commits {
                                let msg = c.message().trim_end().to_string();
                                if msg.trim().is_empty() || msgs.iter().any(|m| m == &msg) {
                                    continue;
                                }
                                msgs.push(msg);
                            }
                            msgs.truncate(60);
                            self.msg_history = msgs;
                        }
                    }
                }
                "reflog" => {
                    self.reflog_loading = false;
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<ReflogEntry>>>() {
                        match *v {
                            Ok(mut entries) => {
                                entries.truncate(60);
                                self.reflog = entries;
                            }
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                "reflog_commit" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<Commit>>>() {
                        if let Ok(commits) = *v {
                            if let Some(first) = commits.first().cloned() {
                                let hash = first.hash.clone();
                                self.select_commit(first);
                                self.pinned_commit = Some(hash);
                            }
                        }
                    }
                }
                key if key.starts_with("private:") => {
                    if let Some(_seq) = key.strip_prefix("private:commit_eligibility:").and_then(|s| s.parse::<u64>().ok()).filter(|seq| *seq == self.eligibility_seq) {
                        self.commit_eligibility = None;
                        if let Ok(v) = ev.value.downcast::<gitloom_core::Result<(String, u8)>>() {
                            if let Ok((hash, bits)) = *v { self.commit_eligibility = Some((hash.clone(), bits)); }
                        }
                        if let Some((commit, _)) = &self.context_menu {
                            let menu = self.history_commands(&commit.clone());
                            self.commit_menu = menu;
                        }
                    } else if key.strip_prefix("private:reset_preview:").and_then(|s| s.parse::<u64>().ok()) == Some(self.reset_seq) {
                        if let Ok(v) = ev.value.downcast::<gitloom_core::Result<RepoStatus>>() {
                            if let Ok(status) = *v {
                                let impact = reset_impact(&status, self.status.files.len() > 600);
                                self.reset_preview = Some((self.reset_seq, impact));
                            }
                        }
                    }
                }
                key if key.starts_with("blame:") || key.starts_with("blame_prev:") => {
                    let ticket = key
                        .rsplit_once(':')
                        .and_then(|(_, n)| n.parse::<u64>().ok());
                    if ticket != Some(self.blame_seq) {
                        continue;
                    }
                    if key.starts_with("blame_prev:") {
                        if let Ok(v) =
                            ev.value.downcast::<gitloom_core::Result<(Vec<BlameLine>, String)>>()
                        {
                            match *v {
                                Ok((lines, rev)) => {
                                    self.blame = lines;
                                    self.blame_rev = Some(rev);
                                    self.error = None;
                                }
                                Err(e) => {
                                    self.blame.clear();
                                    self.error = Some(e.to_string());
                                }
                            }
                        }
                    } else if let Ok(v) =
                        ev.value.downcast::<gitloom_core::Result<Vec<BlameLine>>>()
                    {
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
                "stack" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<StackBranch>>>() {
                        match *v {
                            Ok(stack) => self.stack = stack,
                            Err(e) => {
                                // A detached HEAD has no branch stack; keep the
                                // section empty instead of flashing an error.
                                self.stack.clear();
                                let msg = e.to_string();
                                if !msg.contains("Check out a branch") { self.error = Some(msg); }
                            }
                        }
                    }
                }
                "split_plan" => {
                    self.split_loading = false;
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<gitloom_core::ai_commit::SplitPlan>>() {
                        match *v {
                            Ok(plan) => {
                                if plan.groups.is_empty() {
                                    self.error = Some(tr("No split groups were suggested"));
                                } else {
                                    if let Some(reason) = &plan.fallback_reason {
                                        self.notice = Some(trf("Grouped locally (LLM unavailable: {reason})", &[("reason", reason)]));
                                    } else if plan.engine == "llm" {
                                        self.notice = Some(tr("Split plan generated by AI"));
                                    } else {
                                        self.notice = Some(tr("Split plan generated locally"));
                                    }
                                    self.split_plan = Some(plan);
                                    self.error = None;
                                }
                            }
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                "split_commit" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<String>>>() {
                        match *v {
                            Ok(hashes) => {
                                self.split_plan = None;
                                self.split_hash.clear();
                                self.notice = Some(trf("Commit split into {count} commits", &[("count", &hashes.len().to_string())]));
                                self.error = None;
                                self.refresh();
                            }
                            Err(e) => self.error = Some(e.to_string()),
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
                "push_commits" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<Commit>>>() {
                        match *v {
                            Ok(list) => {
                                self.push_commits_loading = false;
                                let target = self
                                    .push_upto
                                    .as_ref()
                                    .map(|(h, _, _)| h.clone())
                                    .filter(|h| !h.is_empty());
                                // take = index + 1 of the "up to here" commit in the
                                // newest-first list; 0 (or a missing target) = HEAD = all.
                                self.push_commits_take = target
                                    .and_then(|h| list.iter().position(|c| c.hash == h))
                                    .map(|i| i + 1)
                                    .unwrap_or(0);
                                self.push_commits = list;
                            }
                            Err(e) => {
                                self.push_commits_loading = false;
                                self.push_commits_dialog = false;
                                self.push_upto = None;
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                }
                "local_history" => {
                    if let Ok(v) =
                        ev.value.downcast::<gitloom_core::Result<Vec<LocalHistoryEntry>>>()
                    {
                        match *v {
                            Ok(entries) => {
                                self.local_history_entries = entries;
                                self.local_history_selected = 0;
                                self.local_history_preview.clear();
                                self.local_history_preview_loading = false;
                                if !self.local_history_entries.is_empty() {
                                    self.select_local_history(0);
                                }
                            }
                            Err(e) => {
                                self.local_history_dialog = false;
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                }
                "local_history_preview" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<String>>() {
                        match *v {
                            Ok(diff) => {
                                self.local_history_preview = diff;
                                self.local_history_preview_loading = false;
                            }
                            Err(e) => {
                                self.local_history_preview.clear();
                                self.local_history_preview_loading = false;
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                }
                "local_history_record" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<usize>>() {
                        if let Ok(n) = *v {
                            self.notice = Some(if n == 0 {
                                tr("No changes to record")
                            } else {
                                tr("Snapshot recorded")
                            });
                            let relevant = (self.local_history_dialog && !self.local_history_path.is_empty())
                                || (self.active_tab == Tab::LocalHistory && !self.local_history_path.is_empty());
                            if relevant {
                                let p = self.local_history_path.clone();
                                self.spawn("local_history", move |s, r| {
                                    s.local_history_list(r, &p)
                                });
                            }
                        }
                    }
                }
                "local_history_paths" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<String>>>() {
                        match *v {
                            Ok(paths) => {
                                self.local_history_paths = paths;
                                self.local_history_paths_loading = false;
                                // Focus the first file on a fresh panel load so
                                // the snapshot list is visible immediately.
                                if self.active_tab == Tab::LocalHistory
                                    && self.local_history_path.is_empty()
                                    && !self.local_history_paths.is_empty()
                                {
                                    let p = self.local_history_paths[0].clone();
                                    self.pick_local_history_file(&p);
                                }
                            }
                            Err(e) => {
                                self.local_history_paths_loading = false;
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                }
                "pr_list" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<String>>() {
                        if let Ok(text) = *v { self.pr_list = text; }
                    }
                }
                "lfs" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<LfsStatus>>() {
                        match *v {
                            Ok(status) => {
                                self.lfs = Some(status);
                                self.error = None;
                            }
                            Err(e) => {
                                self.lfs = None;
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                }
                "commit_files" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<gitloom_core::model::FileChange>>>() {
                        if let Ok(files) = *v {
                            self.commit_files = files;
                            // IDEA-style: show the first changed file's diff immediately
                            // instead of an empty "select a file" pane.
                            self.selected_commit_file = None;
                            if let (Some(commit), Some(first)) = (self.selected_commit.clone(), self.commit_files.first().cloned()) {
                                self.selected_commit_file = Some(first.path.clone());
                                self.select_commit_file(commit.hash, first.path, first.old_path, first.status);
                            }
                        }
                    }
                }
                "compare_files" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<gitloom_core::model::FileChange>>>() {
                        match *v {
                            Ok(files) => {
                                self.error = None;
                                if let Some(c) = self.compare.as_mut() {
                                    c.loading = false;
                                    c.files = files;
                                }
                                let first = self
                                    .compare
                                    .as_ref()
                                    .and_then(|c| c.files.first().cloned());
                                if let Some(first) = first {
                                    if let Some(c) = self.compare.as_mut() {
                                        c.selected = Some(first.path.clone());
                                    }
                                    self.select_compare_file(
                                        first.path,
                                        first.old_path,
                                        first.status,
                                    );
                                }
                            }
                            Err(e) => {
                                if let Some(c) = self.compare.as_mut() {
                                    c.loading = false;
                                }
                                self.error = Some(e.to_string());
                            }
                        }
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
                                self.minimap_hover = None;
                                self.diff_sel.clear();
                                self.rebuild_side_rows();
                                self.seed_diff_blame_line();
                            }
                            Err(e) => {
                                self.diff = None;
                                self.minimap_hover = None;
                                self.diff_sel.clear();
                                self.diff_side_rows.clear();
                                self.diff_blame.clear();
                                self.diff_blame_line = None;
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                }
                "hunk_action" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<CommandOutput>>() {
                        match *v {
                            Ok(out) => {
                                self.console.push((true, out.cmd.clone()));
                                for l in out.stderr.lines().filter(|l| !l.trim().is_empty()) {
                                    self.console.push((false, l.to_string()));
                                }
                                self.notice = Some(tr("Done"));
                                self.error = None;
                                self.refresh();
                            }
                            Err(e) => {
                                self.diff_reload = None;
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
                                if out.code == 0 {
                                    self.notice = Some(tr("Done"));
                                    self.error = None;
                                } else {
                                    self.notice = None;
                                    self.error = Some(if out.stderr.trim().is_empty() { out.stdout.clone() } else { out.stderr.trim().to_string() });
                                }
                                if key == "op:local_history_restore" && out.code == 0 {
                                    self.notice = Some(tr("File restored from local history"));
                                }
                                if key == "op:local_history_clear" && out.code == 0 {
                                    self.notice = Some(tr("Local history cleared"));
                                    self.local_history_entries.clear();
                                    self.local_history_preview.clear();
                                    self.local_history_preview_loading = false;
                                }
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
                                self.deferred_history = None;
                                self.console.push((false, e.to_string()));
                                self.error = Some(e.to_string());
                                if key.starts_with("op:resolve:") { self.conflict_status.remove(&self.conflict_file.as_ref().map(|f| f.path.clone()).unwrap_or_default()); }
                                else { self.history_base = None; }
                            }
                        }
                    }
                }
                "auto_fetch" => {
                    self.auto_fetch_busy = false;
                    if ev.epoch != self.epoch {
                        continue;
                    }
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<CommandOutput>>() {
                        match *v {
                            Ok(out) => {
                                self.auto_fetch_error = None;
                                self.console.push((true, out.cmd));
                                self.refresh();
                            }
                            Err(e) => {
                                let error = e.to_string();
                                self.console.push((false, error.clone()));
                                self.auto_fetch_error = Some(error);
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
                "ai_commit" => {
                    self.ai_busy = false;
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<gitloom_core::ai_commit::GeneratedMessage>>() {
                        match *v {
                            Ok(generated) => {
                                self.commit_message = generated.text;
                                self.commit_input_version = self.commit_input_version.wrapping_add(1);
                                if let Some(reason) = generated.fallback_reason {
                                    self.notice = Some(trf("Generated locally (LLM unavailable: {reason})", &[("reason", &reason)]));
                                } else if generated.engine == "llm" {
                                    self.notice = Some(tr("Commit message generated by AI"));
                                } else {
                                    self.notice = Some(tr("Commit message generated locally"));
                                }
                                self.error = None;
                            }
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                "pr_detail" => {
                    self.pr_detail_loading = false;
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<(String, String)>>() {
                        match *v {
                            Ok((view, comments)) => {
                                self.pr_detail = view;
                                self.pr_comments_text = comments;
                                self.error = None;
                            }
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                "pr_create" => {
                    self.pr_creating = false;
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<CommandOutput>>() {
                        match *v {
                            Ok(out) if out.code == 0 => {
                                self.notice = Some(tr("Pull request created"));
                                self.error = None;
                                self.pr_new_title.clear();
                                self.pr_new_body.clear();
                                let url = out.stdout.lines().map(str::trim).find(|l| l.starts_with("https://"));
                                if let Some(url) = url { self.clipboard_hash = Some(url.to_string()); }
                                self.action("pr_refresh");
                            }
                            Ok(out) => self.error = Some(if out.stderr.trim().is_empty() { out.stdout.clone() } else { out.stderr.trim().to_string() }),
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                "pr_checkout" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<CommandOutput>>() {
                        match *v {
                            Ok(out) if out.code == 0 => {
                                self.notice = Some(tr("Checked out pull request branch"));
                                self.error = None;
                                self.refresh();
                            }
                            Ok(out) => self.error = Some(if out.stderr.trim().is_empty() { out.stdout.clone() } else { out.stderr.trim().to_string() }),
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                "pr_comment" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<CommandOutput>>() {
                        match *v {
                            Ok(out) if out.code == 0 => {
                                self.notice = Some(tr("Comment posted"));
                                self.pr_comment_new.clear();
                                if let Some(n) = self.pr_selected { self.pr_select(n); }
                            }
                            Ok(out) => self.error = Some(if out.stderr.trim().is_empty() { out.stdout.clone() } else { out.stderr.trim().to_string() }),
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                "pr_checks" => {
                    self.pr_checks_loading = false;
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<String>>() {
                        match *v {
                            Ok(text) => {
                                self.pr_checks_text = text;
                                self.error = None;
                            }
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                "pr_review" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<CommandOutput>>() {
                        match *v {
                            Ok(out) if out.code == 0 => {
                                self.notice = Some(tr("Review submitted"));
                                self.error = None;
                                self.pr_comment_new.clear();
                                if let Some(n) = self.pr_selected { self.pr_select(n); }
                            }
                            Ok(out) => self.error = Some(if out.stderr.trim().is_empty() { out.stdout.clone() } else { out.stderr.trim().to_string() }),
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                "pr_merge" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<CommandOutput>>() {
                        match *v {
                            Ok(out) if out.code == 0 => {
                                self.notice = Some(tr("Pull request merged"));
                                self.error = None;
                                self.action("pr_refresh");
                                if let Some(n) = self.pr_selected { self.pr_select(n); }
                            }
                            Ok(out) => self.error = Some(if out.stderr.trim().is_empty() { out.stdout.clone() } else { out.stderr.trim().to_string() }),
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                _ => {}
            }
        }
        self.loading = self.pending > 0;
        if !self.pending_operations() {
            if let Some((epoch, key)) = self.deferred_history.take() {
                if epoch == self.epoch {
                    if let Some((action, hash)) = key.split_once(':') { self.commit_action(action, hash); }
                }
            }
        }
        if self.console.len() > 2000 {
            self.console.drain(..500);
        }
    }

    pub fn open_repo(&mut self, path: PathBuf) {
        // Invalidate anything still in flight for the previous repository.
        self.epoch = self.epoch.wrapping_add(1);
        self.history_busy = 0;
        self.history_op = None;
        self.auto_fetch_busy = false;
        self.auto_fetch_error = None;
        self.schedule_auto_fetch();
        self.ai_busy = false;
        self.clear_resolver();
        self.conflict_resolver_open = false;
        self.context_menu = None;
        self.branch_menu = None;
        self.commit_menu.clear();
        self.commit_eligibility = None;
        self.eligibility_seq = self.eligibility_seq.wrapping_add(1);
        self.deferred_history = None;
        self.reset_seq = self.reset_seq.wrapping_add(1);
        self.reset_preview = None;
        self.rebase_target = None;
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
                self.branch_menu = None;
                self.commits.clear();
                self.branches.clear();
                self.worktrees.clear();
                self.stashes.clear();
                self.tags.clear();
                self.remotes.clear();
                self.submodules.clear();
                self.pr_list.clear();
                self.lfs = None;
                self.stack.clear();
                self.split_plan = None;
                self.split_hash.clear();
                self.commit_files.clear();
                self.compare = None;
                self.compare_selection.clear();
                self.compare_draft_from.clear();
                self.diff = None;
                self.minimap_hover = None;
                self.diff_sel.clear();
                self.diff_reload = None;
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
        if tab == Tab::Commit {
            self.refresh();
        } else {
            self.load_active_tab();
        }
    }

    fn spawn_log(&mut self) {
        if let Some(path) = self.follow_path.clone() {
            // `--follow` keeps history across renames; a plain log -- path does not.
            self.spawn("log", move |s, r| {
                s.history(r, &path)
                    .map(|entries| entries.into_iter().map(|e| e.commit).collect::<Vec<_>>())
                    .map(|commits| (commits, false))
            });
        } else {
            let grep = self.log_filter.clone();
            let revs = if self.log_all_branches {
                LogQuery::ALL.iter().map(|r| r.to_string()).collect()
            } else {
                Vec::new()
            };
            let author = (!self.log_author.trim().is_empty()).then(|| self.log_author.trim().to_string());
            let path = (!self.log_path.trim().is_empty()).then(|| self.log_path.trim().to_string());
            let since = (!self.log_since.trim().is_empty()).then(|| self.log_since.trim().to_string());
            let until = (!self.log_until.trim().is_empty()).then(|| self.log_until.trim().to_string());
            let limit = self.log_limit.max(1);
            self.spawn("log", move |s, r| {
                // Ask for one extra commit so we know whether "Load more" has
                // anything to fetch, without a second Git process.
                let mut commits = s.log(r, &LogQuery {
                    revs,
                    limit: limit + 1,
                    grep: (!grep.trim().is_empty()).then_some(grep),
                    author,
                    path,
                    since,
                    until,
                    ..Default::default()
                })?;
                let more = commits.len() > limit;
                commits.truncate(limit);
                Ok((commits, more))
            });
        }
    }

    /// Kick off only the queries needed by the currently visible page. `branches`
    /// returns branches and worktrees together, so both pages use that task.
    fn load_active_tab(&mut self) {
        match self.active_tab {
            Tab::Log => self.spawn_log(),
            Tab::Branches => {
                self.spawn("branches", |s, r| s.branches(r));
                self.spawn("stack", |s, r| s.stack(r));
            }
            Tab::Worktree => {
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
            Tab::Lfs => {
                self.spawn("lfs", |s, r| s.lfs_status(r));
            }
            Tab::LocalHistory => {
                self.load_local_history_paths();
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

    /// Resolved shortcut for a menu-bar action: the user's keymap wins, the
    /// built-in defaults fill the rest. Empty when the action is unbound —
    /// the dropdown leaves the shortcut column blank in that case.
    pub fn menu_shortcut(&self, action: &str) -> String {
        self.settings.keymap.iter()
            .find(|(id, _)| id.as_str() == action)
            .map(|(_, binding)| binding.clone())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| gitloom_core::settings::default_keymap().get(action).cloned())
            .unwrap_or_default()
    }

    pub fn select_commit(&mut self, c: Commit) {
        self.compare = None;
        self.compare_selection.clear();
        self.pinned_commit = None;
        self.selected_commit = Some(c.clone());
        self.selected_commit_file = None;
        self.diff = None;
        self.minimap_hover = None;
        self.diff_sel.clear();
        self.diff_reload = None;
        self.diff_loading = false;
        self.diff_side_rows.clear();
        self.diff_empty = false;
        self.commit_files = Vec::new();
        self.error = None;
        self.set_diff_blame_target(None);
        let h = c.hash.clone();
        self.spawn("commit_files", move |s, r| s.commit_files(r, &h));
        self.eligibility_seq = self.eligibility_seq.wrapping_add(1);
        let seq = self.eligibility_seq;
        if self.status.in_progress.is_none() && c.hash.len() >= 40 {
            let hash = c.hash.clone();
            self.launch_private("commit_eligibility", seq, move |s, r| s.commit_command_eligibility(r, &hash).map(|bits| (hash, bits)));
        }
    }

    /// Select one commit, or Ctrl-click another one to compare exactly two.
    /// This does not require a platform-specific drag or rubber-band gesture.
    pub fn select_commit_with_modifiers(&mut self, c: Commit, additive: bool) {
        if !additive {
            self.select_commit(c);
            return;
        }
        let Some(current) = self.selected_commit.clone() else {
            self.select_commit(c);
            return;
        };
        if current.hash == c.hash {
            self.compare_selection.clear();
            return;
        }
        self.compare_selection = vec![current, c];
    }

    /// Compare the two marked commits in chronological order.
    pub fn compare_marked(&mut self) {
        let [a, b] = self.compare_selection.as_slice() else {
            self.error = Some(tr("Select two commits to compare"));
            return;
        };
        let (from, to) = ordered_commit_pair(a, b, &self.commits);
        self.run_compare(from, to);
    }

    pub fn compare_from_hash(&mut self, hash: String) {
        self.run_compare(hash, "HEAD".to_string());
    }

    pub fn select_commit_file(
        &mut self,
        hash: String,
        path: String,
        old_path: Option<String>,
        status: char,
    ) {
        self.selected_commit_file = Some(path.clone());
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
        self.minimap_hover = None;
        self.diff_sel.clear();
        self.diff_reload = None;
        self.diff_loading = true;
        self.diff_side_rows.clear();
        self.diff_empty = false;
        self.last_diff_spec = Some(spec.clone());
        let req = self.diff_request(spec);
        self.spawn("diff", move |s, r| s.file_diff(r, &req));
        self.set_diff_blame_target(target);
    }

    /// Ask for the base revision of an arbitrary two-revision comparison.
    pub fn start_compare(&mut self) {
        let initial = self
            .selected_commit
            .as_ref()
            .map(|c| c.hash.clone())
            .unwrap_or_else(|| "HEAD~1".to_string());
        self.compare_draft_from = initial.clone();
        self.open_prompt(tr("Compare revisions — base"), initial, "compare_from".into());
    }

    /// Remember the base revision and ask for the head revision.
    fn compare_ask_head(&mut self, from: String) {
        self.compare_draft_from = from;
        self.open_prompt(tr("Compare revisions — head"), "HEAD".to_string(), "compare_to".into());
    }

    /// Load the file list for `git diff from to`.
    fn run_compare(&mut self, from: String, to: String) {
        self.selected_commit_file = None;
        self.diff = None;
        self.minimap_hover = None;
        self.diff_sel.clear();
        self.diff_reload = None;
        self.diff_loading = false;
        self.diff_side_rows.clear();
        self.diff_empty = false;
        self.last_diff_spec = None;
        self.set_diff_blame_target(None);
        self.compare = Some(CompareState {
            from: from.clone(),
            to: to.clone(),
            loading: true,
            ..Default::default()
        });
        self.spawn("compare_files", move |s, r| s.diff_names(r, &from, &to));
    }

    /// Show one file of the active comparison.
    pub fn select_compare_file(&mut self, path: String, old_path: Option<String>, status: char) {
        let Some(c) = self.compare.clone() else { return };
        if let Some(st) = self.compare.as_mut() {
            st.selected = Some(path.clone());
        }
        let spec = DiffSpec::Revisions {
            a: c.from.clone(),
            b: c.to.clone(),
            path,
            old_path,
            status,
        };
        let target = blame_target(&spec);
        self.diff = None;
        self.minimap_hover = None;
        self.diff_sel.clear();
        self.diff_reload = None;
        self.diff_loading = true;
        self.diff_side_rows.clear();
        self.diff_empty = false;
        self.last_diff_spec = Some(spec.clone());
        let req = self.diff_request(spec);
        self.spawn("diff", move |s, r| s.file_diff(r, &req));
        self.set_diff_blame_target(target);
    }

    /// Leave comparison mode and bring back the selected commit's details.
    pub fn close_compare(&mut self) {
        self.compare = None;
        self.compare_draft_from.clear();
        self.compare_selection.clear();
        self.diff = None;
        self.minimap_hover = None;
        self.diff_sel.clear();
        self.diff_reload = None;
        self.diff_loading = false;
        self.diff_side_rows.clear();
        self.diff_empty = false;
        self.last_diff_spec = None;
        self.set_diff_blame_target(None);
        if let Some(commit) = self.selected_commit.clone() {
            self.select_commit(commit);
        }
    }

    pub fn clone_url(&mut self, url: String, parent: std::path::PathBuf) {
        let svc = self.service.clone();
        let epoch = self.epoch;
        self.pending += 1;
        self.loading = true;
        let events = self.events.clone();
        self.executor.spawn(0, move || {
            let res = svc.clone_repo(&url, &parent);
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
        let next = ((cur + delta) % len + len) % len;
        self.select_change(self.changes[next as usize].clone());
    }

    pub fn select_change(&mut self, c: ChangeEntry) {
        self.selected_change = Some(c.clone());
        self.diff = None;
        self.minimap_hover = None;
        self.diff_sel.clear();
        self.diff_reload = None;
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
        self.last_diff_spec = Some(spec.clone());
        let req = self.diff_request(spec);
        self.spawn("diff", move |s, r| s.file_diff(r, &req));
        self.set_diff_blame_target(target);
    }

    /// A diff request carrying the viewer options chosen in Settings.
    fn diff_request(&self, spec: DiffSpec) -> DiffRequest {
        let mut req = DiffRequest::new(spec);
        req.ws = self.settings.diff_whitespace;
        req.ctx = self.settings.diff_context;
        req
    }

    /// Rebuild the visible diff after an option that changes git's output
    /// (whitespace handling, context lines) was switched in Settings.
    fn reload_diff_with_settings(&mut self) {
        let Some(spec) = self.last_diff_spec.clone() else {
            return;
        };
        if self.diff.is_none() && !self.diff_loading {
            return;
        }
        let req = self.diff_request(spec);
        self.diff_loading = true;
        self.diff_sel.clear();
        self.spawn("diff", move |s, r| s.file_diff(r, &req));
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
            signing_key: self.settings.signing_key.clone(),
            signing_format: (!self.settings.signing_format.trim().is_empty())
                .then(|| self.settings.signing_format.trim().to_string()),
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
        // Tab switches requested by generic buttons (the header settings gear,
        // the blame History button, …) arrive as `tab:<slug>`.
        if let Some(name) = key.strip_prefix("tab:") {
            if let Some(tab) = tab_from_key(name) {
                self.menu = None;
                self.set_tab(tab);
            }
            return;
        }
        if key == "compare" {
            self.start_compare();
            return;
        }
        if key == "compare_marked" {
            self.compare_marked();
            return;
        }
        if key == "compare_close" {
            self.close_compare();
            return;
        }
        if let Some(hash) = key.strip_prefix("history_compare:") {
            self.compare_from_hash(hash.to_string());
            return;
        }
        // Hunk-level and ticked-line actions in the diff viewer.
        if let Some(n) = key.strip_prefix("hunk_stage:").and_then(|v| v.parse::<usize>().ok()) {
            self.hunk_change(n, ChangeAction::Stage);
            return;
        }
        if let Some(n) = key.strip_prefix("hunk_unstage:").and_then(|v| v.parse::<usize>().ok()) {
            self.hunk_change(n, ChangeAction::Unstage);
            return;
        }
        if let Some(n) = key.strip_prefix("hunk_discard:").and_then(|v| v.parse::<usize>().ok()) {
            self.hunk_change(n, ChangeAction::Discard);
            return;
        }
        match key {
            "diff_sel_stage" => {
                self.apply_diff_selection(ChangeAction::Stage);
                return;
            }
            "diff_sel_unstage" => {
                self.apply_diff_selection(ChangeAction::Unstage);
                return;
            }
            "diff_sel_discard" => {
                self.apply_diff_selection(ChangeAction::Discard);
                return;
            }
            "diff_sel_clear" => {
                self.clear_diff_selection();
                return;
            }
            _ => {}
        }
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
            self.log_limit = LOG_PAGE;
            self.refresh();
            return;
        }
        if key == "log_more" {
            if self.log_has_more {
                self.log_limit += LOG_PAGE;
                self.spawn_log();
            }
            return;
        }
        if key == "open_commit" {
            self.set_tab(Tab::Commit);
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
            // Amend only rewrites the message, so it needs no staged files.
            if !self.amend && !self.changes.iter().any(|c| c.staged) {
                self.error = Some(tr("No local changes"));
                return;
            }
            self.remember_commit_message(&msg);
            let Some(options) = self.commit_options(msg, Vec::new(), false) else {
                return;
            };
            // Local history of everything being committed, best effort, so
            // pre-commit states stay recoverable.
            let watch = self
                .changes
                .iter()
                .filter(|c| c.staged)
                .map(|c| c.path.clone())
                .collect::<Vec<_>>();
            let lh_keep = self.lh_keep();
            self.commit_message.clear();
            self.commit_input_version = self.commit_input_version.wrapping_add(1);
            if key == "commit_push" {
                self.run_op(move |s, r| {
                    let _ = s.local_history_snapshot(r, &watch, "Before commit", lh_keep);
                    s.commit(r, &options)?;
                    s.push_upstream(r, false)
                });
            } else {
                self.run_op(move |s, r| {
                    let _ = s.local_history_snapshot(r, &watch, "Before commit", lh_keep);
                    s.commit(r, &options)
                });
            }
            return;
        }
        if key == "commit_show_history" {
            // Settings history (what the user actually typed) first, then git
            // log HEAD loaded off the UI thread, deduplicated, newest first,
            // capped. Show the dialog immediately and fill in the log commits
            // when the background query returns.
            let mut msgs: Vec<String> = self.settings.commit_history.clone();
            msgs.truncate(60);
            self.msg_history = msgs;
            self.msg_history_open = true;
            self.spawn("msg_history", |s, r| {
                s.log(r, &LogQuery::new(&["HEAD"], 40))
            });
            return;
        }
        if key == "msg_history_close" {
            self.msg_history_open = false;
            return;
        }
        if let Some(idx) = key.strip_prefix("msg_history_pick:") {
            let idx: usize = idx.parse().unwrap_or(usize::MAX);
            if let Some(msg) = self.msg_history.get(idx).cloned() {
                self.commit_message = msg;
                self.commit_input_version = self.commit_input_version.wrapping_add(1);
                self.msg_history_open = false;
            }
            return;
        }
        if key == "show_reflog" {
            if self.repo.is_none() {
                return;
            }
            self.reflog.clear();
            self.reflog_loading = true;
            self.reflog_open = true;
            self.spawn("reflog", |s, r| s.reflog(r, 60));
            return;
        }
        if key == "reflog_close" {
            self.reflog_open = false;
            return;
        }
        if let Some(idx) = key.strip_prefix("reflog_pick:") {
            let idx: usize = idx.parse().unwrap_or(usize::MAX);
            if let Some(entry) = self.reflog.get(idx).cloned() {
                self.reflog_open = false;
                let hash = entry.hash;
                self.set_tab(Tab::Log);
                self.spawn("reflog_commit", move |s, r| {
                    s.log(r, &LogQuery::new(&[hash.as_str()], 1))
                });
            }
            return;
        }
        if let Some(idx) = key.strip_prefix("reflog_reset:") {
            let idx: usize = idx.parse().unwrap_or(usize::MAX);
            if let Some(entry) = self.reflog.get(idx).cloned() {
                self.reflog_open = false;
                self.confirm = Some((
                    tr("Reset Branch to Reflog Entry"),
                    trf(
                        "Move the current branch to {selector} ({hash})? Uncommitted changes stay in the working tree.",
                        &[("selector", &entry.selector), ("hash", entry.short())],
                    ),
                    format!("reflog_reset:{idx}"),
                ));
            }
            return;
        }
        if key == "undo_last_commit" {
            if self.repo.is_none() {
                return;
            }
            self.confirm = Some((
                tr("Undo Last Commit"),
                tr("Undo the last commit? Its changes stay staged."),
                "undo_last_commit".to_string(),
            ));
            return;
        }
        if key == "open_terminal" {
            match self.open_external_terminal() {
                Ok(()) => self.notice = Some(tr("Opened terminal")),
                Err(e) => self.error = Some(e),
            }
            return;
        }
        if let Some(rel) = key.strip_prefix("open_editor:") {
            let path = if rel.is_empty() {
                self.selected_change.as_ref().map(|c| c.path.clone())
            } else {
                Some(rel.to_string())
            };
            let Some(path) = path else {
                self.error = Some(tr("No file selected"));
                return;
            };
            match self.open_external_editor(&path) {
                Ok(()) => self.notice = Some(tr("Opened in editor")),
                Err(e) => self.error = Some(e),
            }
            return;
        }
        if key == "rebase_plan" {
            let hash = self.rebase_target.take().or_else(|| self.selected_commit.as_ref().filter(|c| self.commits.iter().any(|x| x.hash == c.hash)).map(|c| c.hash.clone()));
            if let Some(hash) = hash { self.start_rebase_plan(hash); return; }
            self.error = Some(tr("Select a commit first"));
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
            self.blame_path = Some(path.clone());
            // "Annotate" from a diff always starts from the working tree; the
            // revision picker in the Blame view is opt-in.
            self.blame_rev = None;
            self.active_tab = Tab::Blame;
            self.request_blame();
            return;
        }
        if key == "blame_prev" {
            let Some(path) = self.blame_path.clone() else {
                return;
            };
            let rev = self.blame_rev.clone().unwrap_or_else(|| "HEAD".to_string());
            self.blame_seq = self.blame_seq.wrapping_add(1);
            let ticket = self.blame_seq;
            self.blame.clear();
            let options = self.blame_options();
            self.spawn(format!("blame_prev:{ticket}"), move |s, r| {
                let parent = s.rev_parse(r, &format!("{rev}^"))?;
                let lines = s.blame(r, &path, Some(&parent), &options)?;
                Ok::<_, gitloom_core::Error>((lines, parent))
            });
            return;
        }
        if key == "blame_worktree" {
            self.blame_rev = None;
            self.request_blame();
            return;
        }
        if key == "blame_clear_ignore_revs" {
            self.blame_ignore_revs = None;
            self.request_blame();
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
        if let Some(rev) = key.strip_prefix("new_branch_from:") {
            self.history_base = Some(rev.to_string());
            self.open_prompt(tr("New Branch"), String::new(), "new_branch".to_string());
            return;
        }
        if let Some(what) = key.strip_prefix("prompt:") {
            // Branch actions such as "New Branch from Here" pass their base
            // through history_base. A normal prompt must not inherit a stale
            // base from a dialog the user cancelled earlier.
            self.history_base = None;
            if let Some(old) = what.strip_prefix("rename_branch:") {
                self.open_prompt(tr("Rename Branch"), old.to_string(), what.to_string());
                return;
            }
            if let Some(name) = what.strip_prefix("set_upstream:") {
                let upstream = self
                    .branches
                    .iter()
                    .find(|b| b.name == name)
                    .and_then(|b| b.upstream.clone())
                    .unwrap_or_default();
                self.open_prompt(tr("Set Upstream"), upstream, what.to_string());
                return;
            }
            if let Some(name) = what.strip_prefix("rename_remote_branch:") {
                let target = self
                    .branches
                    .iter()
                    .find(|b| b.is_remote && b.name == name)
                    .and_then(|b| {
                        let remote = b.remote.clone()?;
                        let short = b.name.strip_prefix(&format!("{remote}/"))?.to_string();
                        Some((remote, short))
                    })
                    .or_else(|| {
                        name.split_once('/')
                            .map(|(remote, old)| (remote.to_string(), old.to_string()))
                    });
                if let Some((remote, old)) = target {
                    self.rename_remote_target = Some((remote, old.clone()));
                    self.open_prompt(tr("Rename Remote Branch"), old, what.to_string());
                }
                return;
            }
            let (title, init) = match what {
                "new_branch" => (tr("New Branch"), String::new()),
                "new_tag" => (tr("New Tag"), String::new()),
                "stash" => (tr("Stash"), String::new()),
                "remote_add" => (tr("Add Remote"), String::new()),
                "worktree_add" => (tr("New Worktree"), String::new()),
                "checkout_rev" => (tr("Checkout Revision"), String::new()),
                "new_changelist" => (tr("New Changelist"), String::new()),
                "open_repo" => (
                    tr("Open Repository"),
                    self.settings.open_repos.first().cloned().unwrap_or_default(),
                ),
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
                "commit_template" => (tr("Commit template (path):"), String::new()),
                "commit_template_text" => (tr("Commit message template"), self.settings.commit_template_text.clone()),
                "ai_base_url" => (tr("OpenAI-compatible Base URL"), self.settings.ai_base_url.clone()),
                "ai_api_key" => (tr("API Key (empty = offline local generator)"), self.settings.ai_api_key.clone()),
                "ai_model" => (tr("AI Model"), self.settings.ai_model.clone()),
                "pr_base" => (tr("Target base branch"), self.pr_base.clone()),
                "pr_title" => (tr("Pull request title"), self.pr_new_title.clone()),
                "pr_body" => (tr("Pull request description"), self.pr_new_body.clone()),
                "pr_comment" => (tr("Write a comment"), self.pr_comment_new.clone()),
                "proxy" => (tr("Proxy:"), self.settings.proxy.clone().unwrap_or_default()),
                "ssh_key" => (tr("SSH key:"), self.settings.ssh_key.clone().unwrap_or_default()),
                "signing_format" => (
                    tr("Signing format (gpg or ssh)"),
                    self.settings.signing_format.clone(),
                ),
                "signing_key" => (
                    tr("Signing key (GPG key id or SSH public key path; empty = git default)"),
                    self.settings.signing_key.clone().unwrap_or_default(),
                ),
                "keymap_edit" => (tr("Keymap"), String::new()),
                "changelist_move" => (tr("Move to Changelist"), String::new()),
                "log_filter" => (tr("Search"), self.log_query_text()),
                "find_action" => (tr("Find Action"), String::new()),
                "compare_from" => (
                    tr("Compare revisions — base"),
                    self.compare_draft_from.clone(),
                ),
                "compare_to" => (tr("Compare revisions — head"), "HEAD".to_string()),
                "blame_rev" => (
                    tr("Blame revision"),
                    self.blame_rev.clone().unwrap_or_else(|| "HEAD".to_string()),
                ),
                "blame_ignore_revs" => (
                    tr("Ignore Revisions File"),
                    self.blame_ignore_revs.clone().unwrap_or_default(),
                ),
                "external_editor" => (
                    tr("External editor command (e.g. code -g)"),
                    self.settings.external_editor.clone().unwrap_or_default(),
                ),
                "external_terminal" => (
                    tr("External terminal command"),
                    self.settings.external_terminal.clone().unwrap_or_default(),
                ),
                "clone_url" => {
                    self.clone_dir = self.settings.default_clone_dir.clone().unwrap_or_else(|| {
                        std::env::current_dir()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default()
                    });
                    (tr("Clone Repository"), String::new())
                }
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
        if let Some(branch) = key.strip_prefix("merge_options:") {
            self.merge_dialog = Some(branch.to_string());
            self.merge_ff_only = false;
            self.merge_no_ff = false;
            self.merge_squash = false;
            self.merge_no_commit_opt = false;
            self.merge_strategy = String::new();
            self.merge_strategy_option = String::new();
            return;
        }
        if key == "merge_options_cancel" {
            self.merge_dialog = None;
            return;
        }
        if key == "merge_options_confirm" {
            let Some(branch) = self.merge_dialog.take() else { return; };
            let opts = MergeOptions {
                ff_only: self.merge_ff_only,
                no_ff: self.merge_no_ff,
                squash: self.merge_squash,
                no_commit: self.merge_no_commit_opt,
                strategy: (!self.merge_strategy.is_empty()).then(|| self.merge_strategy.clone()),
                strategy_option: (!self.merge_strategy_option.is_empty())
                    .then(|| self.merge_strategy_option.clone()),
                ..MergeOptions::default()
            };
            self.run_op(move |s, r| s.merge_with(r, &branch, &opts));
            return;
        }
        if key == "push_options_cancel" {
            self.push_dialog = false;
            return;
        }
        if key == "pull_options_cancel" {
            self.pull_dialog = false;
            return;
        }
        if let Some(name) = key.strip_prefix("push_remote_pick:") {
            self.push_remote = name.to_string();
            return;
        }
        if let Some(n) = key.strip_prefix("push_take:") {
            if let Ok(n) = n.parse::<usize>() {
                self.push_commits_take = n;
            }
            return;
        }
        if key == "push_commits_all" {
            self.push_commits_take = 0;
            return;
        }
        if let Some(i) = key.strip_prefix("local_history_pick:") {
            if let Ok(i) = i.parse::<usize>() {
                self.select_local_history(i);
            }
            return;
        }
        if let Some(path) = key.strip_prefix("lh_pick:") {
            self.pick_local_history_file(path);
            return;
        }
        if let Some(branch) = key.strip_prefix("rebase_onto:") {
            let b = branch.to_string();
            self.run_op(move |s, r| s.rebase(r, Some(&b)));
            return;
        }
        if let Some(branch) = key.strip_prefix("rebase_merges:") {
            let b = branch.to_string();
            self.run_op(move |s, r| s.rebase_merges(r, Some(&b)));
            return;
        }
        if key == "merge_cycle_strategy" {
            const STRATEGIES: [&str; 6] =
                ["", "ours", "theirs", "octopus", "subtree", "recursive"];
            let at = STRATEGIES
                .iter()
                .position(|s| *s == self.merge_strategy)
                .unwrap_or(0);
            self.merge_strategy = STRATEGIES[(at + 1) % STRATEGIES.len()].to_string();
            return;
        }
        if key == "merge_cycle_strategy_option" {
            const OPTIONS: [&str; 4] = ["", "ours", "theirs", "patience"];
            let at = OPTIONS
                .iter()
                .position(|s| *s == self.merge_strategy_option)
                .unwrap_or(0);
            self.merge_strategy_option = OPTIONS[(at + 1) % OPTIONS.len()].to_string();
            return;
        }
        if key == "log_filter_clear" {
            self.log_filter.clear();
            self.log_author.clear();
            self.log_path.clear();
            self.log_since.clear();
            self.log_until.clear();
            self.log_limit = LOG_PAGE;
            self.follow_path = None;
            self.refresh();
            return;
        }
        if let Some(branch) = key.strip_prefix("checkout:") {
            let b = branch.to_string();
            let remote = self
                .branches
                .iter()
                .find(|item| item.is_remote && item.name == b)
                .cloned();
            if let Some(remote) = remote {
                // `git switch origin/feature` rejects remote-tracking refs.
                self.run_op(move |s, r| s.checkout_remote(r, &remote));
            } else {
                self.run_op(move |s, r| s.checkout(r, &b));
            }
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
        if let Some(_idx) = key.strip_prefix("stash_drop:") {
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
        // --- Changes file context menu -----------------------------------------
        if let Some(arg) = key.strip_prefix("change_") {
            if let Some((op, path)) = arg.split_once(':') {
                let p = path.to_string();
                match op {
                    "stage" => self.run_op(move |s, r| s.add(r, &[p])),
                    "unstage" => self.run_op(move |s, r| s.unstage(r, &[p])),
                    "discard" => {
                        let lh_keep = self.lh_keep();
                        self.run_op(move |s, r| {
                            // Local history first, best effort: discarding is the
                            // one change that must stay recoverable.
                            let _ = s.local_history_snapshot(r, std::slice::from_ref(&p), "Before discard", lh_keep);
                            s.rollback(r, std::slice::from_ref(&p), std::slice::from_ref(&p))
                        })
                    }
                    "local_history" => self.open_local_history(&p),
                    "ignore" => self.run_op(move |s, r| s.ignore_paths(r, &[p], false)),
                    "ignore_exclude" => self.run_op(move |s, r| s.ignore_paths(r, &[p], true)),
                    "patch" => {
                        let out = PathBuf::from(format!("{}.patch", p.rsplit('/').next().unwrap_or("change")));
                        self.run_op(move |s, r| s.create_patch(r, &[p], None, &out));
                    }
                    _ => {}
                }
                return;
            }
        }
        // --- IDEA parity: branch / tag / sync operations -----------------------
        if let Some(branch) = key.strip_prefix("checkout_rebase:") {
            let b = branch.to_string();
            self.run_op(move |s, r| s.checkout_with_rebase(r, &b));
            return;
        }
        if let Some(target) = key.strip_prefix("fast_forward:") {
            let t = target.to_string();
            self.run_op(move |s, r| s.fast_forward(r, &t));
            return;
        }
        if key == "fast_forward" {
            let upstream = self
                .branches
                .iter()
                .find(|b| b.current)
                .and_then(|b| b.upstream.clone())
                .unwrap_or_else(|| format!("{}/{}", self.default_remote(), self.status.branch.clone().unwrap_or_else(|| "HEAD".to_string())));
            self.run_op(move |s, r| s.fast_forward(r, &upstream));
            return;
        }
        if let Some(branch) = key.strip_prefix("merge_no_commit:") {
            let b = branch.to_string();
            self.run_op(move |s, r| s.merge_with(r, &b, &MergeOptions { no_commit: true, ..Default::default() }));
            return;
        }
        if let Some(hash) = key.strip_prefix("revert_no_commit:") {
            let h = hash.to_string();
            self.run_op(move |s, r| s.revert_with(r, &h, true));
            return;
        }
        if let Some(name) = key.strip_prefix("checkout_tag:") {
            let t = name.to_string();
            self.run_op(move |s, r| s.checkout_tag(r, &t));
            return;
        }
        if let Some(name) = key.strip_prefix("push_tag:") {
            let t = name.to_string();
            let remote = self.default_remote();
            self.run_op(move |s, r| s.push_tag(r, &t, &remote));
            return;
        }
        if let Some(name) = key.strip_prefix("push_branch:") {
            let b = name.to_string();
            let remote = self.default_remote();
            self.run_op(move |s, r| s.push(r, &remote, &[b], true, false));
            return;
        }
        // --- IDEA parity: shelve / stash / patch / ignore / clean --------------
        if key == "shelve" {
            self.open_prompt(tr("Shelve Changes"), String::new(), "shelve".to_string());
            return;
        }
        if let Some(idx) = key.strip_prefix("unshelve:") {
            let i: usize = idx.parse().unwrap_or(0);
            self.run_op(move |s, r| s.unshelve(r, i));
            return;
        }
        if let Some(idx) = key.strip_prefix("stash_branch:") {
            self.open_prompt(tr("Stash Branch"), String::new(), format!("stash_branch:{idx}"));
            return;
        }
        if key == "stash_clear" {
            self.confirm = Some((tr("Clear Stashes"), tr("Delete all stashes? This cannot be undone."), key.to_string()));
            return;
        }
        if key == "stash_untracked" {
            self.run_op(|s, r| s.stash_push(r, None, true, false, &[]));
            return;
        }
        if matches!(key, "ignore" | "ignore_exclude") {
            let path = self.selected_change.as_ref().map(|c| c.path.clone());
            if let Some(p) = path {
                let exclude = key == "ignore_exclude";
                self.run_op(move |s, r| s.ignore_paths(r, &[p], exclude));
            }
            return;
        }
        if key == "apply_patch" {
            self.open_prompt(tr("Apply Patch — file path"), String::new(), "apply_patch".to_string());
            return;
        }
        if key == "create_patch" {
            self.open_prompt(tr("Create Patch — file path"), String::new(), "create_patch".to_string());
            return;
        }
        if key == "clean_preview" {
            self.run_op(|s, r| s.clean(r, true));
            return;
        }
        if key == "clean" {
            self.confirm = Some((tr("Clean"), tr("Remove all untracked files and directories? This cannot be undone."), key.to_string()));
            return;
        }
        // --- Stacked branches -------------------------------------------------
        if key == "stack_new_branch" {
            self.open_prompt(tr("New Stack Branch"), String::new(), "stack_new_branch".to_string());
            return;
        }
        if key == "stack_toggle" {
            self.stack_open = !self.stack_open;
            return;
        }
        if let Some(name) = key.strip_prefix("stack_checkout:") {
            let name = name.to_string();
            self.run_op(move |s, r| s.checkout(r, &name));
            return;
        }
        if let Some(name) = key.strip_prefix("stack_restack:") {
            let name = name.to_string();
            self.confirm = Some((
                tr("Restack Branch"),
                trf("Restack {name} onto its parent branch?", &[("name", &name)]),
                format!("stack_restack:{name}"),
            ));
            return;
        }
        if let Some(name) = key.strip_prefix("stack_unlink:") {
            let name = name.to_string();
            self.confirm = Some((
                tr("Remove from Stack"),
                trf("Remove {name} from its branch stack? The branch and its commits are kept.", &[("name", &name)]),
                format!("stack_unlink:{name}"),
            ));
            return;
        }
        // --- AI split commit ----------------------------------------------------
        if let Some(hash) = key.strip_prefix("split_begin:") {
            self.start_split_plan(hash.to_string());
            return;
        }
        if key == "split_cancel" {
            self.split_plan = None;
            self.split_hash.clear();
            return;
        }
        if let Some(idx) = key.strip_prefix("split_msg:") {
            let idx: usize = idx.parse().unwrap_or(usize::MAX);
            if let Some(group) = self.split_plan.as_ref().and_then(|plan| plan.groups.get(idx)) {
                self.open_prompt(tr("Group Commit Message"), group.message.clone(), format!("split_msg:{idx}"));
            }
            return;
        }
        if key == "split_confirm" {
            self.confirm_split();
            return;
        }
        // --- Git LFS ----------------------------------------------------------
        if key == "show_lfs" {
            self.set_tab(Tab::Lfs);
            return;
        }
        // --- Local History panel ----------------------------------------------
        if key == "show_local_history" {
            self.set_tab(Tab::LocalHistory);
            return;
        }
        if key == "lfs_refresh" {
            if self.repo.is_some() {
                self.spawn("lfs", |s, r| s.lfs_status(r));
            }
            return;
        }
        if key == "lfs_pull" {
            self.run_op(|s, r| s.lfs_pull(r));
            return;
        }
        if key == "lfs_fetch" {
            self.run_op(|s, r| s.lfs_fetch(r));
            return;
        }
        if key == "lfs_prune" {
            self.run_op(|s, r| s.lfs_prune(r));
            return;
        }
        if key == "lfs_install" {
            self.run_op(|s, r| s.lfs_install(r));
            return;
        }
        if key == "lfs_track" {
            self.open_prompt(tr("Track LFS Pattern"), String::new(), "lfs_track".to_string());
            return;
        }
        if let Some(pattern) = key.strip_prefix("lfs_untrack:") {
            let p = pattern.to_string();
            self.run_op(move |s, r| s.lfs_untrack(r, &p));
            return;
        }
        // One-click tracking from the quick-add chips on the LFS page.
        if let Some(pattern) = key.strip_prefix("lfs_track_now:") {
            let p = pattern.to_string();
            self.run_op(move |s, r| s.lfs_track(r, &p));
            return;
        }
        // --- IDEA parity: remotes / worktrees / submodules / bisect -----------
        if let Some(name) = key.strip_prefix("remote_edit:") {
            let url = self
                .remotes
                .iter()
                .find(|r| r.name == name)
                .map(|r| r.fetch_url.clone())
                .unwrap_or_default();
            self.open_prompt(tr("Edit Remote URL"), url, format!("remote_edit:{name}"));
            return;
        }
        if let Some(old) = key.strip_prefix("remote_rename:") {
            self.open_prompt(tr("Rename Remote"), old.to_string(), format!("remote_rename:{old}"));
            return;
        }
        if let Some(path) = key.strip_prefix("worktree_lock:") {
            let p = path.to_string();
            self.run_op(move |s, r| s.worktree_lock(r, &p, None));
            return;
        }
        if let Some(path) = key.strip_prefix("worktree_unlock:") {
            let p = path.to_string();
            self.run_op(move |s, r| s.worktree_unlock(r, &p));
            return;
        }
        if let Some(path) = key.strip_prefix("worktree_repair:") {
            let p = path.to_string();
            self.run_op(move |s, r| s.worktree_repair(r, &p));
            return;
        }
        if let Some(path) = key.strip_prefix("worktree_move:") {
            self.open_prompt(tr("Move Worktree — new path"), path.to_string(), format!("worktree_move:{path}"));
            return;
        }
        if key == "worktree_prune" {
            self.run_op(|s, r| s.worktree_prune(r));
            return;
        }
        if key == "submodule_add" {
            self.open_prompt(tr("Add Submodule — URL and path"), String::new(), "submodule_add".to_string());
            return;
        }
        if let Some(path) = key.strip_prefix("submodule_remove:") {
            let p = path.to_string();
            self.confirm = Some((tr("Remove Submodule"), trf("Remove submodule {path}?", &[("path", &p)]), key.to_string()));
            return;
        }
        if let Some(path) = key.strip_prefix("submodule_sync:") {
            let p = path.to_string();
            self.run_op(move |s, r| s.submodule_sync_with(r, &[p]));
            return;
        }
        if key == "submodule_update_options" {
            self.submodule_update_dialog = true;
            self.sub_update_init = true;
            self.sub_update_remote = false;
            self.sub_update_recursive = false;
            self.sub_update_force = false;
            self.sub_update_depth = String::new();
            return;
        }
        if key == "submodule_update_cancel" {
            self.submodule_update_dialog = false;
            return;
        }
        if key == "submodule_update_confirm" {
            self.submodule_update_dialog = false;
            let o = SubmoduleUpdateOptions {
                init: self.sub_update_init,
                remote: self.sub_update_remote,
                recursive: self.sub_update_recursive,
                force: self.sub_update_force,
                depth: (!self.sub_update_depth.is_empty()).then(|| self.sub_update_depth.clone()),
            };
            self.run_op(move |s, r| s.submodule_update_with(r, &[], &o));
            return;
        }
        if key == "bisect_start" {
            self.open_prompt(tr("Bisect — bad revision (blank = HEAD)"), String::new(), "bisect_start".to_string());
            return;
        }
        if let Some(mark) = key.strip_prefix("bisect_mark:") {
            let action = mark.to_string();
            let rev = self.selected_commit.as_ref().map(|c| c.hash.clone()).unwrap_or_else(|| "HEAD".into());
            self.run_op(move |s, r| s.bisect(r, &action, &[rev]));
            return;
        }
        if key == "bisect_reset" || key == "bisect_log" {
            let action = key.strip_prefix("bisect_").unwrap_or("reset").to_string();
            self.run_op(move |s, r| s.bisect(r, &action, &[]));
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
                "blame_ignore_ws" => {
                    self.blame_ignore_ws = !self.blame_ignore_ws;
                    self.request_blame();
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
                "auto_fetch" => {
                    self.settings.auto_fetch = !self.settings.auto_fetch;
                    self.save_settings();
                    if self.settings.auto_fetch {
                        self.next_auto_fetch = Some(Instant::now());
                    } else {
                        self.next_auto_fetch = None;
                    }
                }
                "sign_off" => {
                    self.settings.sign_off = !self.settings.sign_off;
                    self.save_settings();
                }
                "amend" => {
                    self.amend = !self.amend;
                }
                "push_set_upstream" => self.push_set_upstream = !self.push_set_upstream,
                "push_force_lease" => self.push_force_lease = !self.push_force_lease,
                "push_dry_run" => self.push_dry_run = !self.push_dry_run,
                "push_tags" => self.push_tags = !self.push_tags,
                "pull_rebase_opt" => {
                    self.pull_rebase_opt = !self.pull_rebase_opt;
                    if self.pull_rebase_opt {
                        self.pull_ff_only = false;
                    }
                }
                "pull_autostash" => self.pull_autostash = !self.pull_autostash,
                "pull_ff_only" => {
                    self.pull_ff_only = !self.pull_ff_only;
                    if self.pull_ff_only {
                        self.pull_rebase_opt = false;
                    }
                }
                "merge_ff_only" => {
                    self.merge_ff_only = !self.merge_ff_only;
                    if self.merge_ff_only {
                        self.merge_no_ff = false;
                    }
                }
                "merge_no_ff" => {
                    self.merge_no_ff = !self.merge_no_ff;
                    if self.merge_no_ff {
                        self.merge_ff_only = false;
                    }
                }
                "merge_squash" => self.merge_squash = !self.merge_squash,
                "merge_no_commit_opt" => self.merge_no_commit_opt = !self.merge_no_commit_opt,
                "sub_update_init" => self.sub_update_init = !self.sub_update_init,
                "sub_update_remote" => self.sub_update_remote = !self.sub_update_remote,
                "sub_update_recursive" => self.sub_update_recursive = !self.sub_update_recursive,
                "sub_update_force" => self.sub_update_force = !self.sub_update_force,
                "sub_update_depth" => {
                    self.sub_update_depth = match self.sub_update_depth.as_str() {
                        "" => "1",
                        "1" => "5",
                        "5" => "10",
                        _ => "",
                    }
                    .to_string();
                }
                "auto_check_updates" => {
                    self.settings.auto_check_updates = !self.settings.auto_check_updates;
                    self.save_settings();
                }
                _ => {}
            }
            return;
        }
        if let Some(ws) = key.strip_prefix("diff_ws:") {
            if let Ok(v) = ws.parse::<u8>() {
                let v = v.min(2);
                if self.settings.diff_whitespace != v {
                    self.settings.diff_whitespace = v;
                    self.save_settings();
                    self.reload_diff_with_settings();
                }
            }
            return;
        }
        if let Some(ctx) = key.strip_prefix("diff_ctx:") {
            if let Ok(v) = ctx.parse::<u8>() {
                let v = v.min(30);
                if self.settings.diff_context != v {
                    self.settings.diff_context = v;
                    self.save_settings();
                    self.reload_diff_with_settings();
                }
            }
            return;
        }
        if let Some(minutes) = key.strip_prefix("auto_fetch_minutes:") {
            if let Ok(minutes) = minutes.parse::<u32>() {
                self.settings.auto_fetch_minutes = minutes.clamp(1, 1440);
                self.save_settings();
                self.schedule_auto_fetch();
            }
            return;
        }
        if let Some(keep) = key.strip_prefix("local_history_retention:") {
            if let Ok(keep) = keep.parse::<u32>() {
                self.settings.local_history_retention = keep.clamp(1, 1000);
                self.save_settings();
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
            self.remember_commit_message(&msg);
            let Some(options) = self.commit_options(msg, paths.clone(), true) else {
                return;
            };
            let lh_keep = self.lh_keep();
            self.commit_message.clear();
            self.commit_input_version = self.commit_input_version.wrapping_add(1);
            self.run_op(move |s, r| {
                // Keep pre-commit states in local history (best effort).
                let _ = s.local_history_snapshot(r, &paths, "Before commit", lh_keep);
                s.commit(r, &options)
            });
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
        if key == "commit_generate_message" {
            self.commit_generate_message();
            return;
        }
        if key == "commit_apply_template" {
            self.commit_apply_template();
            return;
        }
        if key == "pr_refresh" {
            self.spawn("pr_list", |s, r| s.pr_list(r));
            return;
        }
        if key == "pr_create_submit" {
            self.pr_create_submit();
            return;
        }
        if key == "pr_checkout_selected" {
            if let Some(n) = self.pr_selected {
                self.spawn("pr_checkout", move |s, r| s.pr_checkout(r, &n.to_string()));
            }
            return;
        }
        if key == "pr_comment_submit" {
            if let Some(n) = self.pr_selected {
                let body = self.pr_comment_new.trim().to_string();
                if !body.is_empty() {
                    self.spawn("pr_comment", move |s, r| s.pr_comment(r, &n.to_string(), &body));
                }
            }
            return;
        }
        if key == "pr_open_web" {
            if let Some(url) = self.pr_web_url() {
                crate::settings_ui::open_url(&url);
            }
            return;
        }
        if key == "pr_checks" {
            if let Some(n) = self.pr_selected {
                self.pr_checks_loading = true;
                self.spawn("pr_checks", move |s, r| s.pr_checks(r, &n.to_string()));
            }
            return;
        }
        if key == "pr_approve" || key == "pr_request_changes" {
            if let Some(n) = self.pr_selected {
                let review_action = if key == "pr_approve" { "approve" } else { "request_changes" };
                let body = self.pr_comment_new.trim().to_string();
                if review_action == "request_changes" && body.is_empty() {
                    self.error = Some(tr("Please write a comment explaining the requested changes"));
                    return;
                }
                self.spawn("pr_review", move |s, r| {
                    s.pr_review(r, &n.to_string(), review_action, &body)
                });
            }
            return;
        }
        if key == "pr_merge_selected" {
            if let Some(n) = self.pr_selected {
                let method = self.pr_merge_method.clone();
                self.spawn("pr_merge", move |s, r| s.pr_merge(r, &n.to_string(), &method));
            }
            return;
        }
        if key == "pr_cycle_merge_method" {
            self.pr_merge_method = match self.pr_merge_method.as_str() {
                "merge" => "squash",
                "squash" => "rebase",
                _ => "merge",
            }
            .to_string();
            return;
        }
        if let Some(n) = key.strip_prefix("pr_select:").and_then(|v| v.parse::<u64>().ok()) {
            self.pr_select(n);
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
            "push_options" => {
                self.push_remote = self
                    .remotes
                    .iter()
                    .find(|r| {
                        self.status
                            .upstream
                            .as_deref()
                            .is_some_and(|u| u.starts_with(&format!("{}/", r.name)))
                    })
                    .or_else(|| self.remotes.iter().find(|r| r.name == "origin"))
                    .or_else(|| self.remotes.first())
                    .map(|r| r.name.clone())
                    .unwrap_or_default();
                self.push_set_upstream = false;
                self.push_force_lease = false;
                self.push_dry_run = false;
                self.push_tags = false;
                self.push_dialog = true;
            }
            "push_options_confirm" => {
                let Some(branch) = self.status.branch.clone().filter(|b| !b.is_empty()) else {
                    self.error = Some(tr("Check out a branch before pushing"));
                    return;
                };
                let opts = PushOptions {
                    remote: (!self.push_remote.trim().is_empty())
                        .then(|| self.push_remote.trim().to_string()),
                    set_upstream: self.push_set_upstream,
                    force_with_lease: self.push_force_lease,
                    dry_run: self.push_dry_run,
                    tags: self.push_tags,
                };
                self.push_dialog = false;
                self.run_op(move |s, r| s.push_with_options(r, &branch, &opts));
            }
            "push_select_commits" => {
                self.push_dialog = false;
                self.open_push_commits_dialog(None);
            }
            "push_commits_cancel" => {
                self.push_commits_dialog = false;
                self.push_commits_loading = false;
                self.push_commits.clear();
                self.push_upto = None;
            }
            "local_history_cancel" => {
                self.local_history_dialog = false;
                self.local_history_entries.clear();
                self.local_history_selected = 0;
                self.local_history_preview.clear();
                self.local_history_preview_loading = false;
            }
            "local_history_record" => self.record_local_history(),
            "local_history_restore" => self.restore_local_history(),
            "lh_refresh" => self.load_local_history_paths(),
            "lh_clear" => {
                self.confirm = Some((
                    tr("Clear local history"),
                    tr("Permanently delete every local history snapshot in this repository?"),
                    "lh_clear".to_string(),
                ));
            }
            "push_commits_confirm" => {
                let (_, remote, branch) = self.push_upto.clone().unwrap_or_default();
                let Some(branch) = (!branch.is_empty()).then_some(branch) else {
                    self.error = Some(tr("Check out a branch before pushing"));
                    return;
                };
                if remote.trim().is_empty() {
                    self.error = Some(tr("Select a remote to push to"));
                    return;
                }
                if self.push_commits.is_empty() || self.push_commits_loading {
                    return;
                }
                // take = 1 means "up to HEAD" (everything); clamp guards 0 and
                // stale values larger than the list.
                let count = self.push_commits_take.clamp(1, self.push_commits.len());
                self.push_commits_dialog = false;
                self.push_upto = None;
                self.run_op(move |s, r| s.push_commits_up_to(r, &remote, &branch, count));
            }
            "pull_options" => {
                self.pull_rebase_opt = false;
                self.pull_autostash = false;
                self.pull_ff_only = false;
                self.pull_dialog = true;
            }
            "pull_options_confirm" => {
                let opts = PullOptions {
                    rebase: self.pull_rebase_opt,
                    autostash: self.pull_autostash,
                    ff_only: self.pull_ff_only,
                };
                self.pull_dialog = false;
                self.run_op(move |s, r| s.pull_with(r, &opts));
            }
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

    pub fn defer_keyboard_history(&mut self, key: String) { self.deferred_history = Some((self.epoch, key)); }
    fn start_rebase_plan(&mut self, hash: String) {
        // Build the plan from the complete Git range, not the filtered log.
        self.rebase_plan.clear();
        self.spawn("rebase_plan", move |s, r| s.rebase_list(r, &hash));
    }
    pub fn history_still_available(&self, key: &str) -> bool {
        if self.commit_eligibility.is_none() || self.pending_operations() || self.status.in_progress.is_some() { return false; }
        let (command, hash) = key.split_once(':').unwrap_or_default();
        self.commits.iter().find(|c| c.hash == hash).is_some_and(|c| self.history_commands(c).iter().any(|item| item.enabled && item.action == key && item.action.split_once(':').is_some_and(|(name, _)| name == command)))
    }
    pub fn confirm_yes(&mut self) {
        let Some((_, _, key)) = self.confirm.take() else { return };
        let key = key.as_str();
        if let Some(idx) = key.strip_prefix("reflog_reset:") {
            let idx: usize = idx.parse().unwrap_or(usize::MAX);
            if let Some(entry) = self.reflog.get(idx).cloned() {
                let target = entry.hash;
                self.launch_history("reset", move |s, r| s.reset(r, &target, 1));
            }
        } else if let Some(name) = key.strip_prefix("stack_restack:") {
            let name = name.to_string();
            self.run_op(move |s, r| s.stack_restack(r, &name));
        } else if let Some(name) = key.strip_prefix("stack_unlink:") {
            let name = name.to_string();
            self.run_op(move |s, r| s.stack_unlink(r, &name));
        } else if key == "undo_last_commit" {
            self.launch_history("undo_last_commit", |s, r| s.undo_last_commit(r));
        } else if let Some(hash) = key.strip_prefix("history_rebase_plan:") {
            self.start_rebase_plan(hash.to_string());
        } else if key.starts_with("history_drop:") {
            let target = key.strip_prefix("history_drop:").unwrap_or_default().to_string();
            if !self.history_still_available(key) { self.error = Some(tr("Unsupported action")); return; }
            self.launch_history("drop", move |s, r| s.drop_commit(r, &target));
        } else if let Some(arg) = key.strip_prefix("history_reset_") {
            let (target, mode) = match arg.rsplit_once(':') {
                Some((mode, hash)) => (hash.to_string(), mode.to_string()),
                None => return,
            };
            if !self.history_still_available(key) { self.error = Some(tr("Unsupported action")); return; }
            // Hard reset discards uncommitted changes; snapshot them first
            // (modified files only, best effort) so they stay recoverable.
            let hard_watch: Vec<String> = if mode == "hard" {
                self.changes
                    .iter()
                    .filter(|c| !c.conflicted && !c.deleted)
                    .map(|c| c.path.clone())
                    .collect()
            } else {
                Vec::new()
            };
            let lh_keep = self.lh_keep();
            self.launch_history("reset", move |s, r| {
                if !hard_watch.is_empty() {
                    let _ = s.local_history_snapshot(r, &hard_watch, "Before reset", lh_keep);
                }
                s.reset(r, &target, match mode.as_str() { "soft" => 0, "mixed" => 1, "keep" => 3, _ => 2 })
            });
        } else if key.starts_with("history_checkout:") {
            let target = key.strip_prefix("history_checkout:").unwrap_or_default().to_string();
            if !self.history_still_available(key) { self.error = Some(tr("Unsupported action")); return; }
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
        } else if key == "stash_clear" {
            self.run_op(|s, r| s.stash_clear(r));
        } else if key == "clean" {
            // Clean removes untracked files outright; keep a local-history
            // copy of each first (untracked only, best effort).
            let watch: Vec<String> = self
                .changes
                .iter()
                .filter(|c| c.untracked)
                .map(|c| c.path.clone())
                .collect();
            let lh_keep = self.lh_keep();
            self.run_op(move |s, r| {
                let _ = s.local_history_snapshot(r, &watch, "Before clean", lh_keep);
                s.clean(r, false)
            });
        } else if let Some(path) = key.strip_prefix("submodule_remove:") {
            let p = path.to_string();
            self.run_op(move |s, r| s.submodule_remove(r, &p, true));
        } else if let Some(hash) = key.strip_prefix("drop_commit:") {
            let target = hash.to_string();
            // Let the service build the todo from the full branch history rather
            // than from the (possibly filtered or truncated) visible log.
            self.run_op(move |s, r| s.drop_commit(r, &target));
        } else if let Some(path) = key.strip_prefix("rollback_untracked:") {
            let path = path.to_string();
            self.run_op(move |s, r| s.rollback(r, &[], &[path]));
        } else if let Some(path) = key.strip_prefix("rollback_tracked:") {
            let path = path.to_string();
            self.run_op(move |s, r| s.rollback(r, &[path], &[]));
        } else if key == "lh_clear" {
            self.clear_local_history();
        }
    }

    pub fn submit_prompt(&mut self) {
        let Some((_, _, what)) = self.prompt.clone() else { return };
        let value = self.input.trim().to_string();
        if what == "blame_ignore_revs" {
            self.prompt.take();
            self.blame_ignore_revs = (!value.is_empty()).then_some(value.clone());
            self.request_blame();
            return;
        }
        if what == "blame_rev" {
            self.prompt.take();
            self.blame_rev = (!value.is_empty() && !value.eq_ignore_ascii_case("worktree"))
                .then_some(value.clone());
            self.request_blame();
            return;
        }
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
        if what == "stack_new_branch" {
            self.prompt.take();
            let name = value.clone();
            self.run_op(move |s, r| s.stack_create_branch(r, &name));
            return;
        }
        if let Some(idx) = what.strip_prefix("split_msg:") {
            self.prompt.take();
            let idx: usize = idx.parse().unwrap_or(usize::MAX);
            if let Some(group) = self.split_plan.as_mut().and_then(|plan| plan.groups.get_mut(idx)) {
                group.message = value.clone();
            }
            return;
        }
        if what == "compare_from" {
            self.prompt.take();
            self.compare_ask_head(value);
            return;
        }
        if what == "compare_to" {
            self.prompt.take();
            self.run_compare(self.compare_draft_from.clone(), value);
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
            w if w.starts_with("rename_branch:") => {
                let old = w["rename_branch:".len()..].to_string();
                if value != old {
                    let new = value.clone();
                    self.run_op(move |s, r| s.rename_branch(r, &old, &new));
                }
            }
            w if w.starts_with("set_upstream:") => {
                let branch = w["set_upstream:".len()..].to_string();
                let upstream = value.clone();
                self.run_op(move |s, r| s.set_upstream(r, &branch, &upstream));
            }
            w if w.starts_with("rename_remote_branch:") => {
                if let Some((remote, old)) = self.rename_remote_target.take() {
                    let new = value.clone();
                    self.run_op(move |s, r| s.rename_remote_branch(r, &remote, &old, &new));
                }
            }
            w if w.starts_with("history_new_branch:") => {
                let base = self.history_base.take();
                self.launch_history("new_branch", move |s, r| s.new_branch(r, &value, base.as_deref(), true));
            }
            w if w.starts_with("history_new_tag:") => {
                let base = self.history_base.take();
                self.launch_history("new_tag", move |s, r| s.create_tag(r, &value, base.as_deref(), None, false));
            }
            "stash" => self.run_op(move |s, r| s.stash_push(r, Some(&value), false, false, &[])),
            "shelve" => {
                let msg = value.clone();
                self.run_op(move |s, r| s.shelve(r, &msg).map(|_| CommandOutput::default()));
            }
            w if w.starts_with("stash_branch:") => {
                let idx: usize = w["stash_branch:".len()..].parse().unwrap_or(0);
                let name = value.clone();
                self.run_op(move |s, r| s.stash_branch(r, idx, &name));
            }
            "apply_patch" => {
                let path = PathBuf::from(value.trim());
                self.run_op(move |s, r| s.apply_patch(r, &path, false));
            }
            "create_patch" => {
                let path = PathBuf::from(value.trim());
                self.run_op(move |s, r| s.create_patch(r, &[], None, &path));
            }
            "bisect_start" => {
                let bad = value.trim().to_string();
                let revs: Vec<String> = if bad.is_empty() { Vec::new() } else { vec![bad] };
                self.run_op(move |s, r| s.bisect(r, "start", &revs));
            }
            w if w.starts_with("remote_edit:") => {
                let name = w["remote_edit:".len()..].to_string();
                let url = value.clone();
                self.run_op(move |s, r| s.remote_set_url(r, &name, &url, None));
            }
            w if w.starts_with("remote_rename:") => {
                let old = w["remote_rename:".len()..].to_string();
                let new = value.clone();
                self.run_op(move |s, r| s.remote_rename(r, &old, &new));
            }
            w if w.starts_with("worktree_move:") => {
                let old = w["worktree_move:".len()..].to_string();
                let new = value.clone();
                self.run_op(move |s, r| s.worktree_move(r, &old, &new));
            }
            "submodule_add" => {
                let mut parts = value.split_whitespace();
                if let (Some(url), Some(path)) = (parts.next(), parts.next()) {
                    let u = url.to_string();
                    let p = path.to_string();
                    self.run_op(move |s, r| s.submodule_add(r, &u, &p));
                } else {
                    self.error = Some(tr("Use the format: URL path"));
                }
            }
            "lfs_track" => {
                let pattern = value.trim().to_string();
                if !pattern.is_empty() {
                    self.run_op(move |s, r| s.lfs_track(r, &pattern));
                }
            }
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
            "commit_template" => {
                let path = value.clone();
                self.run_op(move |s, r| s.config_set(Some(r), "commit.template", &path, false));
            }
            "commit_template_text" => {
                self.settings.commit_template_text = value;
                self.save_settings();
                self.notice = Some(tr("Saved"));
            }
            "ai_base_url" => {
                self.settings.ai_base_url = value.trim().to_string();
                self.save_settings();
            }
            "ai_api_key" => {
                self.settings.ai_api_key = value.trim().to_string();
                self.save_settings();
            }
            "ai_model" => {
                self.settings.ai_model = value.trim().to_string();
                self.save_settings();
            }
            "pr_base" => {
                if !value.trim().is_empty() { self.pr_base = value.trim().to_string(); }
            }
            "pr_title" => { self.pr_new_title = value; }
            "pr_body" => { self.pr_new_body = value; }
            "pr_comment" => { self.pr_comment_new = value; }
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
            "signing_format" => {
                let v = value.trim();
                self.settings.signing_format = if v.is_empty() { "gpg".to_string() } else { v.to_string() };
                self.save_settings();
                self.notice = Some(tr("Saved"));
            }
            "signing_key" => {
                self.settings.signing_key = (!value.trim().is_empty()).then(|| value.trim().to_string());
                self.save_settings();
                self.notice = Some(tr("Saved"));
            }
            "external_editor" => {
                self.settings.external_editor = (!value.trim().is_empty()).then(|| value.trim().to_string());
                self.save_settings();
                self.notice = Some(tr("Saved"));
            }
            "external_terminal" => {
                self.settings.external_terminal = (!value.trim().is_empty()).then(|| value.trim().to_string());
                self.save_settings();
                self.notice = Some(tr("Saved"));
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
                self.apply_log_search(&value);
                self.follow_path = None;
                self.log_limit = LOG_PAGE;
                self.refresh();
            }
            w if w.starts_with("reword:") => {
                let hash = w["reword:".len()..].to_string();
                self.edit_commit_message(&hash, &value);
            }
            "clone_url" => {
                let parent = if self.clone_dir.trim().is_empty() {
                    self.settings.default_clone_dir.clone().map(PathBuf::from)
                        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
                } else {
                    PathBuf::from(self.clone_dir.trim())
                };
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
                // Run the first ranked candidate (the same ordering the dialog
                // shows under the input). An ambiguous query such as "open" no
                // longer silently runs the first substring hit: the dialog lists
                // every candidate so the user can pick the intended one.
                if let Some((key, _)) = Self::find_action_matches(&value).into_iter().next() {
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

    /// All commands exposed through Find Action (Ctrl+Shift+A).
    pub fn find_action_matches(query: &str) -> Vec<(&'static str, &'static str)> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut scored: Vec<(u8, usize, (&'static str, &'static str))> = Vec::new();
        for (i, &(key, label)) in FIND_ACTIONS.iter().enumerate() {
            let en = label.to_lowercase();
            let local = tr(label).to_lowercase();
            // Lower rank wins: exact label, prefix, word start, substring of the
            // label, then the internal action id.
            let mut best: Option<u8> = None;
            for text in [en.as_str(), local.as_str()] {
                let rank = if text == q {
                    Some(0)
                } else if text.starts_with(&q) {
                    Some(1)
                } else if text
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| !w.is_empty() && w.starts_with(&q))
                {
                    Some(2)
                } else if text.contains(&q) {
                    Some(3)
                } else {
                    None
                };
                if let Some(r) = rank {
                    best = Some(best.map_or(r, |b: u8| b.min(r)));
                }
            }
            if best.is_none() && key.to_lowercase().contains(&q) {
                best = Some(4);
            }
            if let Some(rank) = best {
                scored.push((rank, i, (key, label)));
            }
        }
        scored.sort_by_key(|(rank, i, _)| (*rank, *i));
        scored.into_iter().map(|(_, _, a)| a).collect()
    }

    /// Text shown in the History search box: the structured qualifiers followed
    /// by free-text grep, in a form `apply_log_search` can read back.
    pub fn log_query_text(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for (key, value) in [
            ("author", &self.log_author),
            ("path", &self.log_path),
            ("since", &self.log_since),
            ("until", &self.log_until),
        ] {
            if !value.trim().is_empty() {
                let v = value.trim();
                if v.chars().any(char::is_whitespace) {
                    parts.push(format!("{key}:\"{v}\""));
                } else {
                    parts.push(format!("{key}:{v}"));
                }
            }
        }
        if !self.log_filter.trim().is_empty() {
            parts.push(self.log_filter.trim().to_string());
        }
        parts.join(" ")
    }

    /// Parse the History search box: `author:… path:… since:… until:…` tokens
    /// fill the structured LogQuery fields, everything else is message grep.
    fn apply_log_search(&mut self, value: &str) {
        let (grep, author, path, since, until) = split_log_search(value);
        self.log_filter = grep;
        self.log_author = author;
        self.log_path = path;
        self.log_since = since;
        self.log_until = until;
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

    pub fn default_remote(&self) -> String {
        self.remotes
            .first()
            .map(|r| r.name.clone())
            .unwrap_or_else(|| "origin".to_string())
    }

    pub fn close_context_menu(&mut self) {
        self.context_menu = None;
        self.branch_menu = None;
        self.change_menu = None;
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

    pub fn pending_operations(&self) -> bool { self.history_busy > 0 }

    fn llm_config(&self) -> Option<gitloom_core::ai_commit::LlmConfig> {
        let endpoint = self.settings.ai_base_url.trim().to_string();
        if endpoint.is_empty() { return None; }
        Some(gitloom_core::ai_commit::LlmConfig {
            endpoint,
            api_key: self.settings.ai_api_key.clone(),
            model: if self.settings.ai_model.trim().is_empty() { "gpt-4o-mini".into() } else { self.settings.ai_model.trim().to_string() },
        })
    }

    pub fn commit_generate_message(&mut self) {
        if self.ai_busy { return; }
        let staged: Vec<String> = self.changes.iter().filter(|c| c.staged).map(|c| c.path.clone()).collect();
        let mut files = staged;
        if files.is_empty() {
            files = self.changes.iter().map(|c| c.path.clone()).collect();
        }
        let branch = self.status.branch.clone();
        let llm = self.llm_config();
        self.ai_busy = true;
        self.error = None;
        self.spawn("ai_commit", move |_s, r| {
            let run_diff = |staged_only: bool| -> String {
                let mut cmd = std::process::Command::new("git");
                cmd.args(if staged_only { &["diff", "--cached", "--no-color"][..] } else { &["diff", "--no-color"][..] }).current_dir(&r.root);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000);
                }
                cmd.output().ok().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
            };
            let mut diff = run_diff(true);
            if diff.trim().is_empty() { diff = run_diff(false); }
            gitloom_core::ai_commit::generate_commit_message(&diff, &files, branch.as_deref(), llm.as_ref())
                .map_err(gitloom_core::Error::Invalid)
        });
    }

    /// Ask the configured LLM (or the local rules) how to split `hash` into
    /// several commits and keep the plan in the dialog.
    pub fn start_split_plan(&mut self, hash: String) {
        if self.split_loading { return; }
        let llm = self.llm_config();
        self.split_loading = true;
        self.split_hash = hash.clone();
        self.error = None;
        self.notice = None;
        self.spawn("split_plan", move |s, r| {
            let head = s.rev_parse(r, "HEAD")?;
            if head != hash {
                return Err(gitloom_core::Error::Invalid(
                    "Only the latest commit can be split. Select HEAD.".to_string(),
                ));
            }
            let mut files: Vec<String> = Vec::new();
            for change in s.commit_files(r, &hash)? {
                if let Some(old) = change.old_path {
                    if !files.contains(&old) { files.push(old); }
                }
                if !files.contains(&change.path) { files.push(change.path); }
            }
            if files.len() < 2 {
                return Err(gitloom_core::Error::Invalid(
                    "Splitting needs a commit with at least two files".to_string(),
                ));
            }
            let mut cmd = std::process::Command::new("git");
            cmd.args(["show", "--format=", "--no-color", "--first-parent", &hash])
                .current_dir(&r.root);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }
            let diff = cmd
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            Ok(gitloom_core::ai_commit::generate_split_plan(&diff, &files, llm.as_ref()))
        });
    }

    fn confirm_split(&mut self) {
        let Some(plan) = self.split_plan.clone() else { return };
        let groups: Vec<(String, Vec<String>)> = plan
            .groups
            .iter()
            .map(|g| (g.message.clone(), g.files.clone()))
            .collect();
        self.split_plan = None;
        self.split_hash.clear();
        self.spawn("split_commit", move |s, r| s.split_commit(r, &groups));
    }

    pub fn commit_apply_template(&mut self) {
        if self.settings.commit_template_text.trim().is_empty() {
            self.action("prompt:commit_template_text");
            return;
        }
        self.commit_message = self.settings.commit_template_text.clone();
        self.commit_input_version = self.commit_input_version.wrapping_add(1);
        self.notice = Some(tr("Template applied to commit message"));
    }

    pub fn pr_select(&mut self, number: u64) {
        self.pr_selected = Some(number);
        self.pr_detail.clear();
        self.pr_comments_text.clear();
        self.pr_checks_text.clear();
        self.pr_checks_loading = false;
        self.pr_detail_loading = true;
        self.spawn("pr_detail", move |s, r| {
            let num = number.to_string();
            let view = s.pr_view(r, &num)?;
            let comments = s.pr_comments(r, &num).unwrap_or_default();
            Ok((view, comments))
        });
    }

    pub fn pr_create_submit(&mut self) {
        if self.pr_creating { return; }
        let title = self.pr_new_title.trim().to_string();
        if title.is_empty() {
            self.error = Some(tr("Please enter a pull request title"));
            return;
        }
        let body = self.pr_new_body.clone();
        let base = if self.pr_base.trim().is_empty() { "main".into() } else { self.pr_base.trim().to_string() };
        self.pr_creating = true;
        self.spawn("pr_create", move |s, r| s.pr_create(r, &title, &body, &base));
    }

    fn pr_web_url(&self) -> Option<String> {
        let n = self.pr_selected?;
        let remote = self.remotes.iter().find(|r| r.name == "origin").or_else(|| self.remotes.first())?;
        let mut url = remote.fetch_url.trim().trim_end_matches(".git").to_string();
        if let Some(rest) = url.strip_prefix("git@") {
            if let Some((host, path)) = rest.split_once(':') { url = format!("https://{host}/{path}"); }
        }
        Some(format!("{url}/pull/{n}"))
    }

    pub fn commit_action(&mut self, command: &str, arg: &str) {
        if !command.starts_with("history_") || arg.is_empty() { return; }
        let Some(commit) = self.commits.iter().find(|c| c.hash == arg).cloned() else {
            self.error = Some(tr("Select a commit first"));
            return;
        };
        let command_key = format!("{command}:{}", commit.hash);
        let known = gitloom_core::commit_menu::commit_commands(&commit.hash, &commit.subject, true, true)
            .iter().any(|c| c.action == command_key);
        if !known { self.error = Some(tr("Unsupported action")); return; }
        if self.pending_operations() {
            self.deferred_history = Some((self.epoch, command_key));
            return;
        }
        self.context_menu = None;
        self.commit_menu.clear();
        let hash = commit.hash.clone();
        let short = commit.short_hash().to_string();
        match command {
            "history_reword" => self.open_prompt(tr("Edit Commit Message"), commit.subject.clone(), format!("history_reword:{hash}")),
            "history_drop" => self.confirm = Some((
                tr("Drop Commit"),
                trf(
                    r#"Drop commit "{short}"? Its descendant commits will be replayed."#,
                    &[("short", &short)],
                ),
                format!("history_drop:{hash}"),
            )),
            "history_reset_soft" | "history_reset_mixed" | "history_reset_hard" | "history_reset_keep" => {
                let mode = match command { "history_reset_soft" => "soft", "history_reset_mixed" => "mixed", "history_reset_keep" => "keep", _ => "hard" };
                let text = match mode {
                    "keep" => trf(
                        "Reset to {short} in keep mode? Uncommitted changes are kept; the reset refuses to overwrite them.",
                        &[("short", &short)],
                    ),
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
                self.reset_seq = self.reset_seq.wrapping_add(1);
                self.reset_preview = None;
                self.launch_private("reset_preview", self.reset_seq, |s, r| s.status(r));
                self.confirm = Some((tr(match mode { "hard" => "Reset (Hard)…", "mixed" => "Reset (Mixed)…", "keep" => "Reset (Keep)…", _ => "Reset (Soft)…" }), text, format!("history_reset_{mode}:{hash}")));
            }
            "history_checkout" => self.confirm = Some((
                tr("Checkout Revision (detached)…"),
                format!("{}\n{}", trf("Checkout {short} (detached HEAD)?", &[("short", &short)]), tr("Uncommitted changes are preserved when Git allows the checkout.")),
                format!("history_checkout:{hash}"),
            )),
            "history_new_branch" => { self.history_base = Some(hash.clone()); self.open_prompt(tr("New Branch"), String::new(), format!("history_new_branch:{hash}")); },
            "history_new_tag" => { self.history_base = Some(hash.clone()); self.open_prompt(tr("New Tag"), String::new(), format!("history_new_tag:{hash}")); },
            "history_rebase_plan" => { self.rebase_target = Some(hash.clone()); self.confirm = Some((tr("Interactive Rebase…"), tr("Choose which commits to rewrite on the current branch."), format!("history_rebase_plan:{hash}"))); }
            "history_compare" => self.compare_from_hash(hash),
            "history_split" => self.start_split_plan(hash),
            "history_copy_hash" => { self.clipboard_hash = Some(hash); self.notice = Some(tr("Copied to clipboard")); }
            "history_copy_subject" => { self.clipboard_subject = Some(commit.subject.clone()); self.notice = Some(tr("Copied to clipboard")); }
            "history_cherry_pick" => { self.launch_history("cherry", move |s, r| s.cherry_pick(r, &hash, false)); }
            "history_revert" => { self.launch_history("revert", move |s, r| s.revert(r, &hash)); }
            "history_cherry_no_commit" => { self.launch_history("cherry", move |s, r| s.cherry_pick(r, &hash, true)); }
            "history_revert_no_commit" => { self.launch_history("revert", move |s, r| s.revert_with(r, &hash, true)); }
            "history_push_upto" => { let target = hash.clone(); self.open_push_commits_dialog(Some(target)); }
            _ => self.error = Some(tr("Unsupported action")),
        }
    }

}

/// Split the History search box into (grep, author, path, since, until).
/// Tokens like `author:alice` fill a LogQuery field; anything else is grep.
fn split_log_search(value: &str) -> (String, String, String, String, String) {
    let (mut grep, mut author, mut path, mut since, mut until) = (
        Vec::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    );
    for token in split_log_tokens(value) {
        if let Some(v) = token.strip_prefix("author:") {
            author = v.to_string();
        } else if let Some(v) = token.strip_prefix("path:") {
            path = v.to_string();
        } else if let Some(v) = token.strip_prefix("since:") {
            since = v.to_string();
        } else if let Some(v) = token.strip_prefix("until:") {
            until = v.to_string();
        } else {
            grep.push(token);
        }
    }
    (grep.join(" "), author, path, since, until)
}

/// Seconds between automatic fetches, with a defensive lower/upper bound.
fn auto_fetch_interval(minutes: u32) -> u64 {
    u64::from(minutes.clamp(1, 1440)) * 60
}

/// Order two commits as (older, newer) using their positions in History.
fn ordered_commit_pair(a: &Commit, b: &Commit, commits: &[Commit]) -> (String, String) {
    let ai = commits.iter().position(|c| c.hash == a.hash);
    let bi = commits.iter().position(|c| c.hash == b.hash);
    match (ai, bi) {
        (Some(ai), Some(bi)) if ai <= bi => (b.hash.clone(), a.hash.clone()),
        _ => (a.hash.clone(), b.hash.clone()),
    }
}

/// Whitespace-split the History search, honouring double quotes so relative
/// dates like `until:"2 days ago"` survive as one token.
fn split_log_tokens(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in value.chars() {
        match ch {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Push a commit message onto the history list: deduplicated, newest first,
/// capped at 30 entries; blank messages are ignored.
fn push_commit_history(history: &mut Vec<String>, msg: &str) {
    let msg = msg.trim_end().to_string();
    if msg.trim().is_empty() {
        return;
    }
    history.retain(|m| m != &msg);
    history.insert(0, msg);
    history.truncate(30);
}

/// Default external tool command line per OS: a terminal shell, or a plain
/// text editor for files.
fn default_external(terminal: bool) -> Vec<String> {
    if cfg!(target_os = "macos") {
        if terminal {
            vec!["open".into(), "-a".into(), "Terminal".into()]
        } else {
            vec!["open".into(), "-t".into()]
        }
    } else if cfg!(target_os = "windows") {
        if terminal {
            vec!["powershell".into(), "-NoExit".into()]
        } else {
            vec!["notepad".into()]
        }
    } else if terminal {
        vec!["x-terminal-emulator".into()]
    } else {
        vec!["xdg-open".into()]
    }
}

/// Resolve Windows Terminal's command line when installed. `where.exe wt`
/// finds the Store app-execution alias on PATH; the returned line opens a
/// profile tab rooted at `cwd`.
#[cfg(windows)]
fn wt_command_line(cwd: &std::path::Path) -> Option<Vec<String>> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("where")
        .arg("wt")
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let first = String::from_utf8_lossy(&out.stdout).lines().next()?.trim().to_string();
    if first.is_empty() {
        return None;
    }
    Some(vec!["wt".into(), "-d".into(), cwd.to_string_lossy().into_owned()])
}

/// Launch an external editor or terminal. `configured` is the user's saved
/// command line (program plus fixed arguments); when `None`/empty an
/// OS-appropriate default is used. `arg` (e.g. the absolute file path) is
/// appended when present, and the process runs with `cwd` as working
/// directory. Detaches immediately — the tool's lifetime is its own.
fn launch_external(
    configured: Option<&str>,
    arg: Option<&str>,
    cwd: &std::path::Path,
    terminal: bool,
) -> Result<(), String> {
    let mut parts = match configured.map(str::trim).filter(|s| !s.is_empty()) {
        Some(cmd) => split_log_tokens(cmd),
        None => default_external(terminal),
    };
    if parts.is_empty() {
        return Err(tr("External tool command is empty"));
    }
    if let Some(arg) = arg {
        parts.push(arg.to_string());
    }
    #[cfg(windows)]
    if terminal {
        // Prefer Windows Terminal when present: a modern tabbed console with
        // proper VT support. The legacy conhost fallback mis-renders PSReadLine
        // (history-write "access denied" noise and stray "?m" artifacts when a
        // profile such as mise emits escape sequences). `wt -d <dir>` also pins
        // the starting directory explicitly instead of relying on cwd
        // inheritance through the cmd wrapper.
        if let Some(parts) = wt_command_line(cwd) {
            let mut cmd = std::process::Command::new(&parts[0]);
            cmd.args(&parts[1..]).current_dir(cwd);
            cmd.spawn().map(|_| ()).map_err(|e| {
                trf("Failed to launch {app}: {err}", &[("app", "wt"), ("err", &e.to_string())])
            })?;
            return Ok(());
        }
        use std::os::windows::process::CommandExt;
        // A direct CreateProcess from this windowless GUI app leaves some
        // terminal programs (powershell.exe) dead within seconds even with
        // -NoExit and null stdio. Going through `cmd /c start` re-launches
        // via ShellExecute, which gives the child its own clean console and
        // environment. The empty quoted title makes the first quoted token
        // be treated as the window title, not the program.
        let mut argv = vec!["/C".to_string(), "start".to_string(), String::new()];
        argv.extend(parts);
        parts = argv;
        let mut cmd = std::process::Command::new("cmd");
        // CREATE_NO_WINDOW on the wrapper itself: cmd exits immediately
        // after `start` and must not flash a console of its own.
        cmd.creation_flags(0x0800_0000);
        cmd.args(&parts).current_dir(cwd);
        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        cmd.spawn().map(|_| ()).map_err(|e| {
            trf("Failed to launch {app}: {err}", &[("app", &parts[3]), ("err", &e.to_string())])
        })?;
        return Ok(());
    }
    let mut cmd = std::process::Command::new(&parts[0]);
    cmd.args(&parts[1..]).current_dir(cwd);
    // Detached launch: never hand our own stdio handles to the child. A GUI
    // process (no console) passes invalid inherited handles, and console
    // programs like powershell.exe exit immediately when they receive them
    // even with -NoExit. Null stdio gives the child fresh handles; with
    // CREATE_NEW_CONSOLE (terminals) they point at the new console.
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NEW_CONSOLE: give terminal tools their own window instead of
        // inheriting the GUI process's (hidden) console.
        if terminal {
            cmd.creation_flags(0x0000_0010);
        }
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| trf("Failed to launch {app}: {err}", &[("app", &parts[0]), ("err", &e.to_string())]))
}

#[cfg(test)]
mod tests {
    use super::GitLoomState;
    use super::split_log_search;
    use super::ordered_commit_pair;
    use super::auto_fetch_interval;
    use super::push_commit_history;
    use gitloom_core::model::Commit;

    #[test]
    fn auto_fetch_interval_is_bounded() {
        assert_eq!(auto_fetch_interval(0), 60);
        assert_eq!(auto_fetch_interval(10), 600);
        assert_eq!(auto_fetch_interval(u32::MAX), 86_400);
    }

    #[test]
    fn tab_slugs_cover_every_tab() {
        use super::{tab_from_key, Tab};
        for (slug, tab) in [
            ("commit", Tab::Commit),
            ("log", Tab::Log),
            ("blame", Tab::Blame),
            ("branches", Tab::Branches),
            ("worktree", Tab::Worktree),
            ("stashes", Tab::Stashes),
            ("tags", Tab::Tags),
            ("remotes", Tab::Remotes),
            ("submodules", Tab::Submodules),
            ("prs", Tab::PullRequests),
            ("lfs", Tab::Lfs),
            ("local_history", Tab::LocalHistory),
            ("console", Tab::Console),
            ("settings", Tab::Settings),
        ] {
            assert_eq!(tab_from_key(slug), Some(tab), "slug {slug}");
        }
        assert_eq!(tab_from_key("unknown"), None);
    }

    #[test]
    fn find_action_lists_all_matching_candidates() {
        let hits = GitLoomState::find_action_matches("open");
        let keys: Vec<&str> = hits.iter().map(|(k, _)| *k).collect();
        assert!(keys.contains(&"open_commit"));
        assert!(keys.contains(&"prompt:open_repo"));
        assert!(!keys.contains(&"commit"));
        assert!(GitLoomState::find_action_matches("").is_empty());
        assert!(GitLoomState::find_action_matches("   ").is_empty());
    }

    #[test]
    fn log_search_qualifiers_fill_query_fields() {
        let (grep, author, path, since, until) =
            split_log_search("fix author:alice path:app/src since:2026-01-01 until:\"2 days ago\"");
        assert_eq!(grep, "fix");
        assert_eq!(author, "alice");
        assert_eq!(path, "app/src");
        assert_eq!(since, "2026-01-01");
        assert_eq!(until, "2 days ago");
        let (grep, _, _, _, _) = split_log_search("plain message");
        assert_eq!(grep, "plain message");
    }

    #[test]
    fn external_defaults_are_os_appropriate() {
        let editor = super::default_external(false);
        let terminal = super::default_external(true);
        assert!(!editor.is_empty());
        assert!(!terminal.is_empty());
        if cfg!(target_os = "windows") {
            assert_eq!(editor[0], "notepad");
            assert_eq!(terminal[0], "powershell");
        }
    }

    #[test]
    fn commit_history_push_dedupes_and_caps() {
        let mut history: Vec<String> = Vec::new();
        for _ in 0..35 {
            push_commit_history(&mut history, "a");
        }
        assert_eq!(history, vec!["a".to_string()]);
        push_commit_history(&mut history, "first\n\nbody line\n");
        assert_eq!(history[0], "first\n\nbody line");
        push_commit_history(&mut history, "b");
        push_commit_history(&mut history, "first\n\nbody line");
        assert_eq!(history[0], "first\n\nbody line");
        assert_eq!(history[1], "b");
        push_commit_history(&mut history, "   ");
        assert_eq!(history.len(), 3);
    }

    #[test]
    fn find_action_exposes_open_terminal() {
        let hits = GitLoomState::find_action_matches("terminal");
        assert!(hits.iter().any(|(k, _)| *k == "open_terminal"));
    }

    #[cfg(windows)]
    #[test]
    fn wt_command_line_shape_when_available() {
        if let Some(parts) = super::wt_command_line(&std::env::temp_dir()) {
            assert_eq!(parts[0], "wt");
            assert_eq!(parts[1], "-d");
            assert_eq!(parts.len(), 3);
            assert!(!parts[2].is_empty());
        }
    }

    #[test]
    fn two_commit_comparison_follows_history_direction() {
        let newer = Commit { hash: "new".into(), ..Default::default() };
        let older = Commit { hash: "old".into(), ..Default::default() };
        let commits = vec![newer.clone(), older.clone()];
        assert_eq!(ordered_commit_pair(&newer, &older, &commits), ("old".into(), "new".into()));
        assert_eq!(ordered_commit_pair(&older, &newer, &commits), ("old".into(), "new".into()));
        assert_eq!(ordered_commit_pair(&older, &newer, &[]), ("old".into(), "new".into()));
    }

    #[test]
    fn find_action_includes_arbitrary_revision_comparison() {
        let keys: Vec<_> = GitLoomState::find_action_matches("compare")
            .into_iter().map(|(key, _)| key).collect();
        assert!(keys.contains(&"compare"));
    }
}
