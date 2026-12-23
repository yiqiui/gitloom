//! Application state and the glue between the UI and git.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Duration;

use egui::Context;
use gitloom_core::diff::FileDiff;
use gitloom_core::executor::Executor;
use gitloom_core::graph::{self, GraphRow};
use gitloom_core::i18n::{self, tr, trf};
use gitloom_core::model::*;
use gitloom_core::service::{GitCliService, LogQuery, RepoService, EMPTY_TREE};
use gitloom_core::settings::{Settings, Theme};

use crate::ui;

/// A deferred action, e.g. what a confirmation dialog runs when accepted.
pub type BoxAction = Box<dyn FnOnce(&mut GitLoomApp) + Send>;

pub type TextAction = Box<dyn FnOnce(&mut GitLoomApp, String) + Send>;

pub fn err(e: gitloom_core::Error) -> String {
    e.to_string()
}

pub fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").chars().take(160).collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToolTab {
    #[default]
    Commit,
    Log,
    Console,
    Worktree,
}

impl ToolTab {
    pub fn title(self) -> String {
        match self {
            ToolTab::Commit => gitloom_core::i18n::tr("Commit"),
            ToolTab::Log => "Git".to_string(),
            ToolTab::Console => gitloom_core::i18n::tr("Console"),
            ToolTab::Worktree => gitloom_core::i18n::tr("Worktree"),
        }
    }
}

/// Write operations; used to word the result and to decide what to refresh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    Commit,
    Diff,
    CommitAndPush,
    Push,
    Pull,
    Fetch,
    Update,
    Checkout,
    NewBranch,
    DeleteBranch,
    RenameBranch,
    Merge,
    Rebase,
    CherryPick,
    Revert,
    Reset,
    UndoCommit,
    Stash,
    UnstashApply,
    UnstashPop,
    DropStash,
    Tag,
    DeleteTag,
    PushTag,
    Remote,
    Rollback,
    Add,
    Unstage,
    Resolve,
    Worktree,
    Progress,
    Patch,
    ApplyPatch,
    Ignore,
    Config,
    Submodule,
    PullRequest,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Notice {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

pub struct Notification {
    pub kind: Notice,
    pub text: String,
    pub action: Option<(String, BoxAction)>,
    pub created: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Cmd,
    Out,
    Err,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogScope {
    #[default]
    All,
    Current,
}

pub struct LogState {
    pub commits: Vec<Commit>,
    pub graph: Vec<GraphRow>,
    pub index: HashMap<String, usize>,
    pub text: String,
    pub scope: LogScope,
    pub limit: usize,
    pub loading: bool,
    pub exhausted: bool,
    pub selected: Option<usize>,
    /// Ctrl/Shift-clicked commits for multi-select comparison.
    pub multi: HashSet<usize>,
    pub files: HashMap<String, Vec<FileChange>>,
    pub loading_files: HashSet<String>,
    pub on_head: HashSet<String>,
    pub show_hash: bool,
    pub show_branches: bool,
    pub preview: bool,
    /// Show commits grouped by date (GitKraken-style timeline).
    pub timeline: bool,
    pub list_w: f32,
    /// Height of the commit list and details above the diff preview, as a share of the log.
    pub preview_split: f32,
    pub jump_to: Option<usize>,
    /// Selected row of the file list in the details panel.
    pub file_sel: Option<usize>,
    /// Scroll the list so the selected commit is visible.
    pub scroll_to: bool,
}

impl Default for LogState {
    fn default() -> Self {
        LogState {
            commits: Vec::new(),
            graph: Vec::new(),
            index: HashMap::new(),
            text: String::new(),
            scope: LogScope::All,
            limit: 1000,
            loading: false,
            exhausted: false,
            selected: None,
            multi: HashSet::new(),
            files: HashMap::new(),
            loading_files: HashSet::new(),
            on_head: HashSet::new(),
            show_hash: false,
            show_branches: true,
            preview: true,
            timeline: false,
            list_w: 0.5,
            preview_split: 0.6,
            jump_to: None,
            file_sel: None,
            scroll_to: false,
        }
    }
}

pub struct CommitState {
    pub entries: Vec<ChangeEntry>,
    pub checked: HashMap<(String, bool, bool), bool>,
    pub selected: Vec<ChangeEntry>,
    pub message: String,
    pub amend: bool,
    pub signoff: bool,
    pub author: Option<(String, String)>,
    pub preview: bool,
    pub left_w: f32,
    pub msg_h: f32,
    pub collapsed: HashSet<&'static str>,
    pub message_focused: bool,
    pub last_message: Option<String>,
    pub last_count: usize,
    pub auto_amend_offered: bool,
    /// The interrupted operation whose message git wrote and was already put in the editor.
    pub pending_msg_for: Option<InProgress>,
    /// The interrupted operation a commit with no files selected is finishing.
    pub finishing: Option<InProgress>,
    pub changelists: Vec<String>,
    pub active_cl: Option<String>,
    pub file_cl: HashMap<String, String>,
    /// Results of the local pre-commit checks shown in the Commit window.
    pub checks: Vec<CommitCheck>,
    pub checks_run: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitCheck {
    pub ok: bool,
    pub message: String,
}

impl Default for CommitState {
    fn default() -> Self {
        CommitState {
            entries: Vec::new(),
            checked: HashMap::new(),
            selected: Vec::new(),
            message: String::new(),
            amend: false,
            signoff: false,
            author: None,
            preview: true,
            left_w: 480.0,
            msg_h: 0.42,
            collapsed: HashSet::new(),
            message_focused: false,
            last_message: None,
            last_count: 0,
            auto_amend_offered: false,
            pending_msg_for: None,
            finishing: None,
            changelists: vec!["Default".to_string()],
            active_cl: None,
            file_cl: HashMap::new(),
            checks: Vec::new(),
            checks_run: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiffPrefs {
    pub side_by_side: bool,
    pub inline: bool,
    /// 0: off, 1: ignore at end of line, 2: ignore all.
    pub ws: u8,
    pub syntax_highlight: bool,
    /// Show inline blame annotations in the diff gutter.
    pub inline_blame: bool,
}

#[derive(Default)]
pub struct DiffState {
    pub cache: HashMap<DiffRequest, FileDiff>,
    /// IDEA-style VCS content index: file signature (mtime + size) used to keep
    /// working-tree diffs warm across refreshes and invalidate only edited files.
    pub signatures: HashMap<DiffRequest, (u64, u64)>,
    pub loading: HashSet<DiffRequest>,
    /// Per-file blame data for GitLens-style inline annotations.
    pub blame: HashMap<String, Vec<BlameLine>>,
    pub blame_loading: HashSet<String>,
    pub prefs: DiffPrefs,
    /// `Some(1)` jumps to the next change, `Some(-1)` to the previous one.
    pub jump: Option<i32>,
}

#[derive(Clone, Debug, Default)]
pub struct DiffTarget {
    pub name: String,
    pub status: char,
    pub req: DiffRequest,
}

#[derive(Default)]
pub struct Windows {
    pub stashes: bool,
    pub tags: bool,
    pub remotes: bool,
    pub history: bool,
    pub blame: bool,
    pub diff: bool,
    pub merge: bool,
}

#[derive(Default)]
pub struct HistoryState {
    pub path: String,
    pub entries: Vec<HistoryEntry>,
    pub loading: bool,
    pub selected: Option<usize>,
    pub split: f32,
}

#[derive(Default)]
pub struct BlameState {
    pub path: String,
    /// Revision the blame starts from; `None` means HEAD.
    pub rev: Option<String>,
    pub lines: Vec<BlameLine>,
    pub loading: bool,
    pub error: Option<String>,
    pub selected: Option<String>,
}

pub struct DiffWindowState {
    pub title: String,
    pub left_label: String,
    pub right_label: String,
    pub files: Vec<DiffTarget>,
    pub index: usize,
    pub split: f32,
}

#[derive(Default)]
pub struct MergeState {
    pub path: String,
    /// Show the line-level editor instead of block-side picking.
    pub line_edit: bool,
    pub segments: Vec<MergeSegment>,
    pub conflicts: usize,
    pub loading: bool,
    pub error: Option<String>,
}

impl MergeState {
    pub fn unresolved(&self) -> usize {
        self.segments
            .iter()
            .filter(|s| matches!(s, MergeSegment::Conflict { resolved: None, custom: None, .. }))
            .count()
    }
}

/// Selection in the Branches popup: a local or remote branch, or a tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchSel {
    pub name: String,
    pub remote: bool,
    pub tag: bool,
}

#[derive(Clone)]
pub struct PushBranch {
    pub name: String,
    pub gone: bool,
    pub remote: String,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub include: bool,
}

/// What a notification about a repository in the background offers to show.
pub enum Attention {
    Conflicts,
    MergeChoice(String),
    Push,
}

pub enum Dialog {
    Confirm {
        title: String,
        message: String,
        ok: String,
        danger: bool,
        action: BoxAction,
    },
    NewBranch {
        from: String,
        name: String,
        checkout: bool,
        error: Option<String>,
    },
    RenameBranch {
        old: String,
        name: String,
    },
    Tag {
        target: String,
        name: String,
        message: String,
        force: bool,
        error: Option<String>,
    },
    Stash {
        message: String,
        untracked: bool,
        keep_index: bool,
        selected_only: bool,
    },
    Reset {
        hash: String,
        subject: String,
        mode: u8,
    },
    Remote {
        original: Option<String>,
        name: String,
        url: String,
        push_url: String,
        separate_push: bool,
        error: Option<String>,
    },
    Worktree {
        dir: String,
        branch: String,
        new_branch: bool,
        base: String,
        error: Option<String>,
    },
    WorktreeMove { old: String, new_path: String, error: Option<String> },
    Clone {
        url: String,
        dir: String,
        running: bool,
        error: Option<String>,
    },
    Push {
        branches: Vec<PushBranch>,
        force: bool,
    },
    MergeChoice {
        upstream: String,
    },
    StashBranch {
        index: usize,
        name: String,
    },
    Conflicts {
        files: Vec<String>,
        selected: HashSet<String>,
        error: Option<String>,
    },
    GoToHash {
        value: String,
    },
    PullRequests { list: Option<String>, number: String, error: Option<String> },
    PullRequestCreate { title: String, base: String, body: String, error: Option<String> },
    PullRequestDetail {
        number: String,
        detail: Option<String>,
        comments: Option<String>,
        comment: String,
        review_path: String,
        review_line: String,
        error: Option<String>,
    },
    FindAction { query: String },
    RemoteRefspecs { name: String, fetch: String, push: String, error: Option<String> },
    KeyRecorder { action: String, error: Option<String> },
    Shortcuts,
    BlameEdit { rev: String, path: String, text: Option<String>, error: Option<String> },
    ApplyPatch { file: std::path::PathBuf, preview: Option<String>, three_way: bool, error: Option<String> },
    MergeOptions {
        branch: String,
        strategy: String,
        strategy_option: String,
        ff_only: bool,
        no_ff: bool,
        squash: bool,
        no_commit: bool,
        message: String,
        error: Option<String>,
    },
    /// Full interactive rebase todo editor: reorder, insert, change actions.
    RebaseTodo { steps: Vec<gitloom_core::service::RebaseStep>, base: String, error: Option<String> },
    Submodules { list: Vec<gitloom_core::service::Submodule>, error: Option<String> },
    /// Annotate a file starting from a chosen revision instead of HEAD.
    BlameRevision { path: String, value: String },
    Prompt {
        title: String,
        label: String,
        value: String,
        ok: String,
        action: TextAction,
    },
    Error {
        title: String,
        message: String,
    },
    Settings,
    About,
}

/// One line of the merge editor: what to show on each side and which conflict it belongs to.
#[derive(Clone, Debug, Default)]
pub struct MergeRow {
    pub left: String,
    pub right: String,
    /// 0 plain, 1 unresolved conflict, 2 resolved.
    pub kind: u8,
    /// Index of the conflict segment when this is its first row.
    pub conflict: Option<usize>,
}

pub fn merge_rows(segments: &[MergeSegment]) -> Vec<MergeRow> {
    let plain = |text: &str, kind| {
        split_lines(text).into_iter().map(move |l| MergeRow {
            left: l.clone(),
            right: l,
            kind,
            conflict: None,
        })
    };
    let mut rows = Vec::new();
    for (i, seg) in segments.iter().enumerate() {
        match seg {
            MergeSegment::Text(t) => rows.extend(plain(t, 0)),
            MergeSegment::Conflict {
                custom: _,
                ours,
                base: _,
                theirs,
                resolved,
            } => match resolved {
                Some(Side::Ours) => rows.extend(plain(ours, 2)),
                Some(Side::Theirs) => rows.extend(plain(theirs, 2)),
                None => {
                    let (ours, theirs) = (split_lines(ours), split_lines(theirs));
                    for k in 0..ours.len().max(theirs.len()) {
                        rows.push(MergeRow {
                            left: ours.get(k).cloned().unwrap_or_default(),
                            right: theirs.get(k).cloned().unwrap_or_default(),
                            kind: 1,
                            conflict: if k == 0 { Some(i) } else { None },
                        });
                    }
                }
            },
        }
    }
    rows
}

fn split_lines(text: &str) -> Vec<String> {
    let text = text.strip_suffix('\n').unwrap_or(text);
    if text.is_empty() {
        Vec::new()
    } else {
        text.split('\n').map(str::to_string).collect()
    }
}

pub enum Msg {
    /// A result for the repository in slot `n`; see `GitLoomApp::collect`.
    Session(u64, Box<Msg>),
    /// The watcher of the session saw a change (`true`), or a deferred refresh is due.
    Tick(bool),
    Status(Box<Result<RepoStatus, String>>),
    Branches(Box<Result<BranchInfo, String>>),
    Stashes(Result<Vec<Stash>, String>),
    Remotes(Result<Vec<Remote>, String>),
    Tags(Result<Vec<Tag>, String>),
    Log(Box<Result<Vec<Commit>, String>>, usize, usize),
    HeadCommits(Result<Vec<String>, String>),
    HeadMessage(Result<Option<String>, String>),
    /// The repository's commit template, if any; prefills an empty message.
    CommitTemplate(Option<String>),
    PendingMsg(Result<Option<String>, String>),
    CommitFiles(String, Result<Vec<FileChange>, String>),
    Diff(DiffRequest, Box<Result<FileDiff, String>>),
    DiffBlame(String, Box<Result<Vec<BlameLine>, String>>),
    History(String, Box<Result<Vec<HistoryEntry>, String>>),
    Blame(String, Box<Result<Vec<BlameLine>, String>>),
    StashFiles(usize, Box<Result<Vec<FileChange>, String>>),
    ThreeWay(String, Box<Result<(Vec<MergeSegment>, i32), String>>),
    Names(String, Result<Vec<FileChange>, String>),
    /// Whether the repository was asked for (`false`) or comes from the start-up queue.
    RepoOpened(PathBuf, Box<Result<Repo, String>>, bool),
    Cloned(Box<Result<Repo, String>>),
    Version(Result<String, String>),
    /// Interactive rebase todo loaded for the dialog.
    RebaseTodoLoaded(Box<gitloom_core::Result<(Vec<gitloom_core::service::RebaseStep>, Option<String>)>>),
    /// Pull request list text from `gh pr list`.
    PrList(Result<String, String>),
    Submodules(Result<Vec<gitloom_core::service::Submodule>, String>),
    PrDetail(Result<String, String>),
    PrComments(Result<String, String>),
    PatchPreview(Result<String, String>),
    BlameFile(Result<String, String>),
    Op(Op, Box<Result<CommandOutput, String>>),
}

/// Everything that belongs to one open repository.
pub struct RepoSession {
    /// Stable id assigned to every session; used to route background results safely.
    pub id: u64,
    /// Hidden after the tab was closed but still finishing background work.
    pub hidden: bool,
    /// Background jobs tagged for this session that have not delivered a result yet.
    pub pending: u64,
    pub repo: Option<Repo>,
    /// Bumped by every refresh; status-like results carry it.
    pub gen: u64,
    /// Bumped only when the repository or the log query changes.
    pub log_gen: u64,
    pub status: RepoStatus,
    pub status_loading: bool,
    /// Set once the first status of the repository has arrived.
    pub status_loaded: bool,
    /// Set once the first refresh has been started.
    pub loaded: bool,
    pub branches: Vec<Branch>,
    pub worktrees: Vec<Worktree>,
    pub branches_loading: bool,
    pub remotes: Vec<Remote>,
    pub tags: Vec<Tag>,
    pub stashes: Vec<Stash>,
    pub stashes_loading: bool,
    pub stash_files: HashMap<usize, Vec<FileChange>>,
    pub commit: CommitState,
    pub log: LogState,
    pub diff: DiffState,
    pub console: Vec<(LineKind, String)>,
    pub history: HistoryState,
    pub blame: BlameState,
    pub diff_window: Option<DiffWindowState>,
    pub merge: Option<MergeState>,
    pub branch_sel: Option<BranchSel>,
    pub branch_collapsed: HashSet<&'static str>,
    /// A "Compare with Current" waiting for its file list: (key, title, left label, right label).
    pub pending_compare: Option<(String, String, String, String)>,
    /// Selected rows of the work tree, stash, tag and remote windows.
    pub worktree_sel: Option<usize>,
    pub stash_sel: Option<usize>,
    pub tag_sel: Option<String>,
    pub remote_sel: Option<String>,
    /// A "View" click on a stash whose file list is still loading.
    pub stash_view: Option<usize>,
    /// Stepping request for the merge editor: `Some(1)` next conflict, `Some(-1)` previous.
    pub merge_jump: Option<i32>,
    pub check_conflicts: bool,
    pub update_after_fetch: bool,
    pub diverged_upstream: Option<String>,
    pub last_refresh: f64,
    /// Reports changes under the repository; `None` on file systems that cannot be watched.
    pub watcher: Option<crate::watcher::RepoWatcher>,
    /// Set by the watcher thread, cleared by the frame that acts on it.
    pub fs_dirty: Option<Arc<AtomicBool>>,
    /// A refresh was asked for while one was running.
    pub deferred_refresh: bool,
    /// Why the last refresh of a repository in the background failed.
    pub error: Option<String>,
}

impl RepoSession {
    pub fn empty(id: u64) -> Self {
        RepoSession {
            id,
            hidden: false,
            pending: 0,
            repo: None,
            gen: 0,
            log_gen: 0,
            status: RepoStatus::default(),
            status_loading: false,
            status_loaded: false,
            loaded: false,
            branches: Vec::new(),
            worktrees: Vec::new(),
            branches_loading: false,
            remotes: Vec::new(),
            tags: Vec::new(),
            stashes: Vec::new(),
            stashes_loading: false,
            stash_files: HashMap::new(),
            commit: CommitState::default(),
            log: LogState::default(),
            diff: DiffState::default(),
            console: Vec::new(),
            history: HistoryState {
                split: 0.5,
                ..HistoryState::default()
            },
            blame: BlameState::default(),
            diff_window: None,
            merge: None,
            branch_sel: None,
            branch_collapsed: HashSet::new(),
            pending_compare: None,
            worktree_sel: None,
            stash_sel: None,
            tag_sel: None,
            remote_sel: None,
            stash_view: None,
            merge_jump: None,
            check_conflicts: false,
            update_after_fetch: false,
            diverged_upstream: None,
            last_refresh: 0.0,
            watcher: None,
            fs_dirty: None,
            deferred_refresh: false,
            error: None,
        }
    }
}

/// The application window. It shows one repository at a time (the *active* session) and, through
/// `Deref`, `app.status` and the like always mean the active one, like in IDEA with one project.
pub struct GitLoomApp {
    /// For repaints, the window title and the watcher; actions run without a frame.
    pub ctx: Context,
    pub settings: Settings,
    pub service: GitCliService,
    pub executor: Executor<Msg>,
    pub rx: Receiver<(u64, Msg)>,
    /// The open repositories. Slot 0 always exists and is empty while nothing is open.
    pub sessions: Vec<RepoSession>,
    pub active: usize,
    /// Session id results are being handled for; differs from the active session only in `route`.
    pub routing: u64,
    /// True while handling a result for a non-active session.
    pub routing_background: bool,
    /// Stable id assigned to every session; used to route background results safely.
    pub next_session_id: u64,
    /// Closed sessions that still have in-flight background work.
    pub hidden_sessions: Vec<RepoSession>,
    /// Repositories still to be opened at start-up, one after another.
    pub startup_queue: VecDeque<String>,
    pub tab: ToolTab,
    pub console_wrap: bool,
    pub notifications: Vec<Notification>,
    pub dialogs: Vec<Dialog>,
    pub windows: Windows,
    pub branches_popup: bool,
    pub branches_anchor: egui::Pos2,
    pub branch_filter: String,
    pub ops_popup: bool,
    pub ops_anchor: egui::Pos2,
    pub git_version: Option<Result<String, String>>,
    pub was_focused: bool,
    pub time: f64,
    pub hinted_git: bool,
    /// Built-in screenshot export (GITLOOM_SHOT): where to write and when.
    pub shot_path: Option<PathBuf>,
    pub shot_at: f64,
    pub shot_sent: bool,
    pub quit_after_shot: bool,
    /// Something to open once the repository has loaded (GITLOOM_POPUP).
    pub auto_open: Option<String>,
    /// Tool window asked for on the command line (GITLOOM_TAB).
    pub dev_tab: Option<ToolTab>,
    /// Scripted actions still to run (GITLOOM_DO), one whenever nothing else is in flight.
    pub dev_do: VecDeque<String>,
    pub dev_do_at: f64,
    /// The settings as they were before a scripted or screenshot run touched them.
    pub dev_settings_backup: Option<Settings>,
    /// GITLOOM_TRACE=1: log every frame.
    pub trace_frames: bool,
    /// Open the repository menu on the next frame (GITLOOM_POPUP=repos).
    pub repo_menu: bool,
}

impl std::ops::Deref for GitLoomApp {
    type Target = RepoSession;

    fn deref(&self) -> &RepoSession {
        &self.sessions[self.active]
    }
}

impl std::ops::DerefMut for GitLoomApp {
    fn deref_mut(&mut self) -> &mut RepoSession {
        let i = self.active;
        &mut self.sessions[i]
    }
}

const LOG_MORE: usize = 500;

impl GitLoomApp {
    pub fn new(cc: &eframe::CreationContext<'_>, settings: Settings, args: Vec<String>) -> Self {
        // Results wake the UI thread; while nothing happens the event loop sleeps.
        let ui_ctx = cc.egui_ctx.clone();
        let (executor, rx) = Executor::channel(move || ui_ctx.request_repaint());
        let (sign_off, side_by_side, syntax_highlight, inline_blame) = (settings.sign_off, settings.side_by_side, settings.syntax_highlight, settings.inline_blame);
        let mut app = GitLoomApp {
            ctx: cc.egui_ctx.clone(),
            service: GitCliService::new(settings.git()).with_credential_prompt(settings.credential_prompt).with_proxy(settings.proxy.clone()).with_ssh_key(settings.ssh_key.clone()),
            settings,
            executor,
            rx,
            sessions: vec![RepoSession::empty(1)],
            active: 0,
            routing: 1,
            routing_background: false,
            next_session_id: 2,
            hidden_sessions: Vec::new(),
            startup_queue: VecDeque::new(),
            tab: ToolTab::Commit,
            console_wrap: false,
            notifications: Vec::new(),
            dialogs: Vec::new(),
            windows: Windows::default(),
            branches_popup: false,
            branches_anchor: egui::pos2(0.0, 0.0),
            branch_filter: String::new(),
            ops_popup: false,
            ops_anchor: egui::pos2(0.0, 0.0),
            git_version: None,
            was_focused: true,
            time: 0.0,
            hinted_git: false,
            shot_path: None,
            shot_at: 3.0,
            shot_sent: false,
            quit_after_shot: false,
            auto_open: None,
            dev_tab: None,
            dev_do: VecDeque::new(),
            dev_do_at: 0.0,
            dev_settings_backup: None,
            trace_frames: std::env::var_os("GITLOOM_TRACE").is_some(),
            repo_menu: false,
        };
        app.diff.prefs.side_by_side = side_by_side;
        app.diff.prefs.inline = true;
        app.diff.prefs.syntax_highlight = syntax_highlight;
        app.diff.prefs.inline_blame = inline_blame;
        app.commit.signoff = sign_off;
        app.read_dev_env();
        i18n::set_lang(app.settings.lang);
        ui::fonts::install(&cc.egui_ctx);
        app.apply_theme(&cc.egui_ctx);
        let svc = app.service.clone();
        app.executor
            .spawn(0, move || Msg::Version(svc.version().map_err(err)));
        // The repositories open last time reopen in the background, one after another; the one
        // given on the command line (or the most recent one) is the one shown.
        let mut start: Vec<String> = app.settings.open_repos.clone();
        if let Some(arg) = args.first().filter(|p| !p.trim().is_empty()) {
            start.retain(|p| p != arg);
            start.insert(0, arg.clone());
        } else if start.is_empty() {
            start = app.settings.recent_repos.iter().take(1).cloned().collect();
        }
        if std::env::var_os("GITLOOM_NO_REPO").is_some() {
            start.clear();
        }
        // GITLOOM_REPOS=a,b: the repositories of a scripted run, the first one shown.
        if let Ok(list) = std::env::var("GITLOOM_REPOS") {
            start = list
                .split(',')
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect();
        }
        let mut start = start.into_iter();
        if let Some(first) = start.next() {
            app.startup_queue = start.collect();
            app.open_repo(PathBuf::from(first));
        }
        app
    }

    /// Environment switches for taking screenshots of the app itself (see README).
    fn read_dev_env(&mut self) {
        const KEYS: [&str; 10] = [
            "GITLOOM_SHOT",
            "GITLOOM_REPOS",
            "GITLOOM_DO",
            "GITLOOM_POPUP",
            "GITLOOM_TAB",
            "GITLOOM_LANG",
            "GITLOOM_THEME",
            "GITLOOM_NO_REPO",
            "GITLOOM_DOCK",
            "GITLOOM_FLOAT",
        ];
        if !KEYS.iter().any(|k| std::env::var_os(k).is_some()) {
            return;
        }
        // Restored on exit, so a scripted run leaves the user's settings alone.
        self.dev_settings_backup = Some(self.settings.clone());
        let env = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        if let Some(tab) = env("GITLOOM_TAB") {
            self.dev_tab = Some(match tab.trim() {
                "log" => ToolTab::Log,
                "console" => ToolTab::Console,
                "worktree" => ToolTab::Worktree,
                _ => ToolTab::Commit,
            });
            self.tab = self.dev_tab.unwrap_or(ToolTab::Commit);
        }
        if let Some(lang) = env("GITLOOM_LANG") {
            self.settings.lang = if lang.trim().to_lowercase().starts_with("zh") {
                gitloom_core::settings::Lang::Zh
            } else {
                gitloom_core::settings::Lang::En
            };
        }
        if let Some(theme) = env("GITLOOM_THEME") {
            self.settings.theme = if theme.trim().eq_ignore_ascii_case("light") {
                Theme::Light
            } else {
                Theme::Dark
            };
        }
        if let Some(dock) = env("GITLOOM_DOCK") {
            self.settings.tool_dock = if dock.trim().eq_ignore_ascii_case("bottom") {
                "bottom".to_string()
            } else {
                "left".to_string()
            };
        }
        if env("GITLOOM_FLOAT").is_some_and(|v| v.trim() == "1") {
            self.settings.tool_float = true;
        }
        self.auto_open = env("GITLOOM_POPUP");
        if let Some(script) = env("GITLOOM_DO") {
            self.dev_do = script
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        if let Some(path) = env("GITLOOM_SHOT") {
            self.shot_path = Some(PathBuf::from(path));
            self.shot_at = env("GITLOOM_DELAY")
                .and_then(|d| d.trim().parse().ok())
                .unwrap_or(3.0);
            self.quit_after_shot = env("GITLOOM_EXIT").is_some_and(|v| v.trim() == "1");
        }
    }

    /// Runs the next scripted action, once the repository is loaded and idle.
    fn dev_do_step(&mut self, idle: bool) {
        if !idle || self.dev_do.is_empty() || self.time < self.dev_do_at {
            return;
        }
        let Some(step) = self.dev_do.pop_front() else {
            return;
        };
        let (name, arg) = step.split_once(':').unwrap_or((step.as_str(), ""));
        self.dev_do_at = self.time + 2.0;
        match name {
            "reanalyze" => self.reanalyze_commit(),
            "shortcuts" => self.dialogs.push(crate::app::Dialog::Shortcuts),
            "about" => self.dialogs.push(crate::app::Dialog::About),
            "find" => self.open_find_action(),
            "settings_tab_appearance" => { self.settings.settings_tab = "appearance".to_string(); self.dialogs.push(crate::app::Dialog::Settings); }
            "settings_tab_keymap" => { self.settings.settings_tab = "keymap".to_string(); self.windows.tags = false; self.dialogs.push(crate::app::Dialog::Settings); }
            "stageall" => self.commit.checked.retain(|_, on| {
                *on = true;
                true
            }),
            "commit" => {
                self.commit.message = arg.to_string();
                self.commit.amend = false;
                self.do_commit(false);
            }
            // Commits with whatever the editor holds, e.g. the message prefilled for a merge.
            "commitauto" => {
                self.commit.amend = false;
                self.do_commit(false);
            }
            "amend" => {
                self.commit.message = arg.to_string();
                self.commit.amend = true;
                self.do_commit(false);
            }
            "checkout" => self.checkout(arg),
            "merge" => self.merge(arg),
            "rebase" => self.rebase_onto(arg),
            "stash" => self.stash_push(arg, false, false, false),
            "stashpop" => self.stash_apply(0, true),
            "resolveours" => {
                let paths = self.status.conflicts();
                self.resolve(paths, Side::Ours);
            }
            "resolvetheirs" => {
                let paths = self.status.conflicts();
                self.resolve(paths, Side::Theirs);
            }
            "rollback" => {
                let entries = self.commit.entries.clone();
                self.commit.selected = entries.clone();
                self.rollback(entries);
            }
            "fetch" => self.fetch(),
            "pull" => self.pull(),
            "push" => self.push_current(false),
            "newbranch" => {
                let _ = self.create_branch(arg, "", true);
            }
            "dropstash" => self.stash_drop(0),
            "switch" => self.activate(arg.trim().parse().unwrap_or(0)),
            _ => {}
        }
        eprintln!("dev action {name}");
    }

    /// Waits until the repository is loaded, opens what was asked for and saves the screenshot.
    fn dev_shot(&mut self, ctx: &Context) {
        let Some(path) = self.shot_path.clone() else {
            return;
        };
        // The run is driven by the clock, so keep the frames coming until the picture is taken.
        ctx.request_repaint_after(Duration::from_millis(100));
        let idle = self.executor.running() == 0
            && !self.status_loading
            && !self.branches_loading
            && !self.log.loading
            && self.status_loaded;
        self.dev_do_step(idle);
        let loaded = idle && self.dev_do.is_empty();
        // Keep the real pointer out of the picture: no hover highlight, no tooltip.
        ctx.input_mut(|i| i.events.push(egui::Event::PointerGone));
        if let Some(list) = self.auto_open.take() {
            if !loaded || self.time < 0.5 {
                self.auto_open = Some(list);
                return;
            }
            let first_path = self
                .commit
                .entries
                .first()
                .map(|e| e.path.clone())
                .unwrap_or_default();
            for popup in list.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                match popup {
                    "branches" => {
                        self.branches_anchor = egui::pos2(90.0, 120.0);
                        self.branches_popup = true;
                    }
                    "ops" => {
                        self.ops_anchor = egui::pos2(120.0, 110.0);
                        self.ops_popup = true;
                    }
                    "settings" => self.dialogs.push(Dialog::Settings),
                    "repos" => self.repo_menu = true,
                    "about" => self.dialogs.push(Dialog::About),
                    "gohash" => self.dialogs.push(Dialog::GoToHash {
                        value: String::new(),
                    }),
                    "stashes" => self.windows.stashes = true,
                    "tags" => self.windows.tags = true,
                    "remotes" => self.windows.remotes = true,
                    "push" => self.open_push_dialog(),
                    "newbranch" => self.new_branch_dialog(None),
                    // The diff preview with the first change selected.
                    "select" => {
                        self.commit.selected =
                            self.commit.entries.first().cloned().into_iter().collect()
                    }
                    "history" => {
                        let path = first_path.clone();
                        self.open_file_history(&path);
                    }
                    "blame" => {
                        let path = first_path.clone();
                        self.open_blame(&path);
                    }
                    "focus" => crate::ui::commit::focus_commit(self, ctx),
                    "conflicts" => self.open_conflicts(),
                    "merge" => {
                        let path = first_path.clone();
                        self.open_merge(&path);
                    }
                    "clone" => {
                        let dir = self.settings.default_clone_dir.clone().unwrap_or_default();
                        self.dialogs.push(Dialog::Clone {
                            url: String::new(),
                            dir,
                            running: false,
                            error: None,
                        });
                    }
                    _ => {}
                }
            }
            // Give the popup a moment to load its content.
            self.shot_at = self.shot_at.max(self.time + 2.0);
        }
        if !self.shot_sent && loaded && self.time >= self.shot_at {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            self.shot_sent = true;
            return;
        }
        let mut image = None;
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Screenshot { image: img, .. } = e {
                    image = Some(img.clone());
                }
            }
        });
        let Some(img) = image else {
            return;
        };
        self.shot_path = None;
        let (w, h) = (img.size[0] as u32, img.size[1] as u32);
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for px in &img.pixels {
            let a = px.a() as u32;
            let un = |c: u8| {
                if a == 0 {
                    0
                } else {
                    ((c as u32 * 255) / a).min(255) as u8
                }
            };
            rgba.extend_from_slice(&[un(px.r()), un(px.g()), un(px.b()), px.a()]);
        }
        let result = image::save_buffer(&path, &rgba, w, h, image::ColorType::Rgba8);
        eprintln!("screenshot {}: {} x {}", path.display(), w, h);
        if let Err(e) = result {
            eprintln!("screenshot failed: {e}");
        }
        if self.quit_after_shot {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    pub fn apply_theme(&mut self, ctx: &Context) {
        let pal = ui::theme::from_custom(&self.settings.custom_theme);
        let dark = pal.dark;
        ui::theme::install(ctx, pal);
        // Scale the whole UI with the font-size setting (no extra fonts/payload).
        ctx.set_zoom_factor((self.settings.font_size / 13.0).clamp(0.8, 1.6));
        // Pin the theme so egui does not swap in its own visuals when the OS theme changes.
        ctx.set_theme(if dark {
            egui::ThemePreference::Dark
        } else {
            egui::ThemePreference::Light
        });
        i18n::set_lang(self.settings.lang);
    }

    pub fn tool_dock_left(&self) -> bool { self.settings.tool_dock != "bottom" }
    pub fn set_tool_dock(&mut self, left: bool) {
        self.settings.tool_dock = if left { "left".to_string() } else { "bottom".to_string() };
        self.save_settings();
    }
    pub fn set_tool_float(&mut self, float: bool) {
        self.settings.tool_float = float;
        self.save_settings();
    }
    pub fn save_settings(&mut self) {
        self.settings.side_by_side = self.diff.prefs.side_by_side;
        self.settings.syntax_highlight = self.diff.prefs.syntax_highlight;
        self.settings.inline_blame = self.diff.prefs.inline_blame;
        self.settings.changelists = self.commit.changelists.clone();
        self.settings.file_changelists = self.commit.file_cl.clone();
        self.settings.sign_off = self.commit.signoff;
        self.settings.open_repos = self
            .sessions
            .iter()
            .filter_map(|s| s.repo.as_ref())
            .map(Repo::display)
            .collect();
        let _ = self.settings.save();
    }

    /// Returns the active repository, if any. UI-thread callers must never panic when
    /// a repository is closed while a deferred callback is still pending.
    pub fn repo(&self) -> Option<Repo> {
        self.repo.clone()
    }

    pub fn current_branch(&self) -> String {
        if self.status.detached {
            let head = self.status.head();
            return head.get(..9).unwrap_or(&head).to_string();
        }
        self.status.branch.clone().unwrap_or_default()
    }

    pub fn default_remote(&self) -> String {
        self.remotes
            .iter()
            .find(|r| r.name == "origin")
            .or_else(|| self.remotes.first())
            .map(|r| r.name.clone())
            .unwrap_or_else(|| "origin".to_string())
    }

    /// The stable id of the active session.
    pub fn session_id(&self) -> u64 {
        self.sessions[self.active].id
    }

    pub fn alloc_session_id(&mut self) -> u64 {
        let id = self.next_session_id;
        self.next_session_id += 1;
        id
    }

    pub fn session_index(&self, sid: u64) -> Option<usize> {
        self.sessions.iter().position(|s| s.id == sid)
    }

    pub fn hidden_session_index(&self, sid: u64) -> Option<usize> {
        self.hidden_sessions.iter().position(|s| s.id == sid)
    }

    fn note_spawn(&mut self, sid: u64) {
        if let Some(i) = self.session_index(sid) {
            self.sessions[i].pending += 1;
        } else if let Some(i) = self.hidden_session_index(sid) {
            self.hidden_sessions[i].pending += 1;
        }
    }

    fn note_done(&mut self, sid: u64) {
        if let Some(i) = self.session_index(sid) {
            self.sessions[i].pending = self.sessions[i].pending.saturating_sub(1);
        } else if let Some(i) = self.hidden_session_index(sid) {
            self.hidden_sessions[i].pending = self.hidden_sessions[i].pending.saturating_sub(1);
        }
    }

    fn task<T, F, W>(&mut self, gen: u64, job: F, wrap: W)
    where
        T: Send + 'static,
        F: FnOnce(GitCliService) -> gitloom_core::Result<T> + Send + 'static,
        W: FnOnce(gitloom_core::Result<T>) -> Msg + Send + 'static,
    {
        let svc = self.service.clone();
        let sid = self.session_id();
        self.note_spawn(sid);
        // A panicking job must still deliver a result so loading flags and pending counters
        // are cleared; otherwise the UI would spin forever on "Loading...".
        self.executor.spawn(gen, move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(svc)))
                .unwrap_or_else(|e| {
                    let msg = e.downcast_ref::<&str>().copied()
                        .or_else(|| e.downcast_ref::<String>().map(|s| s.as_str()))
                        .unwrap_or("background task panicked");
                    Err(gitloom_core::Error::Invalid(format!("Internal error: {msg}")))
                });
            Msg::Session(sid, Box::new(wrap(result)))
        });
    }

    /// Runs a write operation. Its result is always accepted, whatever generation it started in.
    pub fn run_op(
        &mut self,
        op: Op,
        job: impl FnOnce(GitCliService, Repo) -> gitloom_core::Result<CommandOutput> + Send + 'static,
    ) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let svc = self.service.clone();
        let sid = self.session_id();
        self.note_spawn(sid);
        self.executor.spawn(0, move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(svc, repo)))
                .unwrap_or_else(|e| {
                    let msg = e.downcast_ref::<&str>().copied()
                        .or_else(|| e.downcast_ref::<String>().map(|s| s.as_str()))
                        .unwrap_or("background operation panicked");
                    Err(gitloom_core::Error::Invalid(format!("Internal error: {msg}")))
                });
            Msg::Session(sid, Box::new(Msg::Op(op, Box::new(result.map_err(err)))))
        });
    }

    // ---- loading ----------------------------------------------------------

    pub fn open_repo(&mut self, path: PathBuf) {
        let shown = path.clone();
        self.task(
            0,
            move |s| s.open(&path),
            move |r| Msg::RepoOpened(shown, Box::new(r.map_err(err)), false),
        );
    }

    /// Closes the active repository; a neighbor (or the welcome page) takes its place.
    pub fn close_repo(&mut self) {
        if self.repo.is_none() {
            return;
        }
        let mut closed = self.sessions.remove(self.active);
        closed.hidden = true;
        // Keep the session while background work is still in flight so late results can be applied.
        if closed.pending > 0
            || closed.status_loading
            || closed.branches_loading
            || closed.log.loading
            || closed.stashes_loading
        {
            self.hidden_sessions.push(closed);
        }
        if self.sessions.is_empty() {
            let id = self.alloc_session_id();
            self.sessions.push(RepoSession::empty(id));
        }
        self.active = self.active.min(self.sessions.len() - 1);
        self.routing = self.session_id();
        self.branch_filter.clear();
        self.branch_sel = None;
        self.close_transient_ui();
        self.update_title();
        self.ensure_loaded();
        self.save_settings();
        self.ctx.request_repaint();
    }

    pub fn start_clone(&mut self, url: String, dir: PathBuf) {
        self.dialogs
            .retain(|d| !matches!(d, Dialog::Clone { running: true, .. }));
        let svc = self.service.clone();
        let sid = self.session_id();
        self.note_spawn(sid);
        self.executor.spawn(0, move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| svc.clone_repo(&url, &dir)))
                .unwrap_or_else(|e| {
                    let msg = e.downcast_ref::<&str>().copied()
                        .or_else(|| e.downcast_ref::<String>().map(|s| s.as_str()))
                        .unwrap_or("clone panicked");
                    Err(gitloom_core::Error::Invalid(format!("Internal error: {msg}")))
                });
            Msg::Session(sid, Box::new(Msg::Cloned(Box::new(result.map_err(err)))))
        });
    }

    /// Shows another open repository.
    pub fn activate(&mut self, i: usize) {
        if i >= self.sessions.len() || i == self.active {
            return;
        }
        // Options of the diff viewer belong to the user, not to the repository.
        let prefs = self.diff.prefs;
        self.active = i;
        self.routing = self.session_id();
        self.diff.prefs = prefs;
        self.branch_filter.clear();
        self.branch_sel = None;
        self.close_transient_ui();
        if let Some(e) = self.error.take() {
            self.notify(Notice::Error, e, None);
        }
        self.update_title();
        self.ensure_loaded();
        self.ctx.request_repaint();
    }

    fn close_transient_ui(&mut self) {
        self.dialogs.clear();
        self.windows = Windows::default();
        self.branches_popup = false;
        self.ops_popup = false;
    }

    fn update_title(&self) {
        let title = match self.repo.as_ref() {
            Some(repo) => format!("{} - GitLoom", repo.name()),
            None => "GitLoom".to_string(),
        };
        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::Title(title));
    }

    /// The first refresh of a repository: watch it and load everything.
    /// Opens the full interactive rebase todo editor for commits from `hash` (oldest) to HEAD.
    pub fn open_rebase_todo(&mut self, hash: &str) {
        let Some(repo) = self.repo.clone() else { return; };
        let h = hash.to_string();
        let svc = self.service.clone();
        let ctx = self.ctx.clone();
        self.task(0, move |s| {
            // Use a synthetic first step only to obtain the list; the real todo is built below.
            let (list, is_root) = s.rebase_list(&repo, &h)?;
            let steps: Vec<gitloom_core::service::RebaseStep> = list.into_iter().map(|x| {
                gitloom_core::service::RebaseStep { hash: x, action: gitloom_core::service::RebaseAction::Pick, message: None }
            }).collect();
            let base = if is_root { None } else { Some(format!("{h}^")) };
            Ok((steps, base))
        }, |r| Msg::RebaseTodoLoaded(Box::new(r)));
        let _ = (svc, ctx);
    }

    /// Executes an edited interactive rebase todo. `base` is the revision before the first step.
    pub fn run_rebase_todo(&mut self, base: String, steps: &[gitloom_core::service::RebaseStep]) -> Result<(), String> {
        if steps.is_empty() { return Err(tr("Nothing to rebase")); }
        let Some(repo) = self.repo.clone() else { return Err(tr("No repository is open")); };
        let steps = steps.to_vec();
        self.task(0, move |s| {
            let b = if base.trim().is_empty() { None } else { Some(base.as_str()) };
            s.rebase_todo(&repo, b, &steps)
        }, |r| Msg::Op(Op::Rebase, Box::new(r.map_err(err))));
        Ok(())
    }

    /// Optimize commits: squash every commit from `hash` to HEAD into one with the given message.
    pub fn optimize_commits(&mut self, hash: &str, message: &str) {
        let Some(repo) = self.repo.clone() else { return; };
        let h = hash.to_string();
        let m = message.to_string();
        self.task(0, move |s| {
            let (list, is_root) = s.rebase_list(&repo, &h)?;
            let steps: Vec<gitloom_core::service::RebaseStep> = list.into_iter().enumerate().map(|(i, x)| {
                gitloom_core::service::RebaseStep {
                    hash: x,
                    action: if i == 0 { gitloom_core::service::RebaseAction::Pick } else { gitloom_core::service::RebaseAction::Fixup },
                    message: if i == 0 { Some(m.clone()) } else { None },
                }
            }).collect();
            let base = if is_root { None } else { Some(format!("{h}^")) };
            s.rebase_todo(&repo, base.as_deref(), &steps)
        }, |r| Msg::Op(Op::Rebase, Box::new(r.map_err(err))));
    }

    pub fn open_pr_detail(&mut self, number: &str) {
        let n = number.to_string();
        self.dialogs.push(Dialog::PullRequestDetail { number: n.clone(), detail: None, comments: None, comment: String::new(), review_path: String::new(), review_line: String::new(), error: None });
        let Some(repo) = self.repo.clone() else { return; };
        let repo2 = repo.clone();
        let n2 = n.clone();
        self.task(0, move |s| s.pr_view(&repo, &n), |r| Msg::PrDetail(r.map_err(err)));
        self.task(0, move |s| s.pr_comments(&repo2, &n2), |r| Msg::PrComments(r.map_err(err)));
    }

    pub fn open_apply_patch_dialog(&mut self, file: std::path::PathBuf) {
        self.dialogs.push(Dialog::ApplyPatch { file: file.clone(), preview: None, three_way: true, error: None });
        let Some(repo) = self.repo.clone() else { return; };
        self.task(0, move |s| s.patch_preview(&repo, &file), |r| Msg::PatchPreview(r.map_err(err)));
    }

    pub fn open_blame_edit(&mut self, rev: &str, path: &str) {
        self.dialogs.push(Dialog::BlameEdit { rev: rev.to_string(), path: path.to_string(), text: None, error: None });
        let Some(repo) = self.repo.clone() else { return; };
        let (r, p) = (rev.to_string(), path.to_string());
        self.task(0, move |s| s.show_file_at(&repo, &r, &p), |r| Msg::BlameFile(r.map_err(err)));
    }

    /// Loads `commit.template` into an empty commit message box (IDEA-style template prefill).
    pub fn request_commit_template(&mut self) {
        let Some(repo) = self.repo.clone() else { return; };
        self.task(0, move |s| Ok(s.commit_template(&repo)), |r| {
            Msg::CommitTemplate(r.unwrap_or(None))
        });
    }

    fn ensure_loaded(&mut self) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.start_watcher(&repo);
        self.refresh(true);
        self.request_commit_template();
    }

    fn open_next_startup(&mut self) {
        let Some(path) = self.startup_queue.pop_front() else {
            return;
        };
        let shown = PathBuf::from(&path);
        self.task(
            0,
            move |s| s.open(std::path::Path::new(&path)),
            move |r| Msg::RepoOpened(shown, Box::new(r.map_err(err)), true),
        );
    }

    /// Runs `f` with the repository in slot `sid` as the active one, e.g. "Push All".
    pub fn with_session(&mut self, sid: usize, f: impl FnOnce(&mut GitLoomApp)) {
        if sid >= self.sessions.len() || self.sessions[sid].repo.is_none() {
            return;
        }
        if sid == self.active {
            f(self);
            return;
        }
        self.sessions.swap(sid, self.active);
        self.routing = self.session_id();
        f(self);
        self.routing = self.session_id();
        self.sessions.swap(sid, self.active);
    }

    /// Runs `f` with every open repository as the active one, e.g. "Fetch All".
    pub fn each_session(&mut self, mut f: impl FnMut(&mut GitLoomApp)) {
        for sid in 0..self.sessions.len() {
            self.with_session(sid, |app| f(app));
        }
    }

    pub fn refresh(&mut self, full: bool) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.gen += 1;
        let gen = self.gen;
        self.status_loading = true;
        self.branches_loading = true;
        self.stashes_loading = true;
        let (r1, r2, r3) = (repo.clone(), repo.clone(), repo.clone());
        self.task(
            gen,
            move |s| s.status(&r1),
            |r| Msg::Status(Box::new(r.map_err(err))),
        );
        self.task(
            gen,
            move |s| s.branches(&r2),
            |r| Msg::Branches(Box::new(r.map_err(err))),
        );
        self.task(
            gen,
            move |s| s.stashes(&r3),
            |r| Msg::Stashes(r.map_err(err)),
        );
        self.last_refresh = self.time;
        // IDEA-style change index: keep working-tree diffs whose file signature
        // (mtime + size) is unchanged; invalidate only files that actually changed.
        // Historical revision diffs are immutable and stay cached.
        let root = repo.root.clone();
        let signatures = self.diff.signatures.clone();
        self.diff.cache.retain(|k, _| {
            if matches!(k.spec, DiffSpec::Revisions { .. }) {
                return true;
            }
            let path = match &k.spec {
                DiffSpec::Work { path, .. } | DiffSpec::Untracked { path } => path,
                _ => return false,
            };
            Self::file_signature(&root, &repo.git_dir, path) == signatures.get(k).copied()
        });
        let cache_keys: Vec<_> = self.diff.cache.keys().cloned().collect();
        self.diff.signatures.retain(|k, _| cache_keys.contains(k));
        self.diff.loading.clear();
        // Blame is HEAD-only and can change whenever any file is edited; drop on refresh.
        self.diff.blame.clear();
        self.diff.blame_loading.clear();
        // Stash indices are positional (`stash@{n}`); after a stash is pushed/applied/dropped
        // cached file lists would point at the wrong stash, so drop them too.
        self.stash_files.clear();
        if full {
            self.log_gen += 1;
            let gen = self.log_gen;
            let (r1, r2) = (repo.clone(), repo.clone());
            self.task(
                gen,
                move |s| s.remotes(&r1),
                |r| Msg::Remotes(r.map_err(err)),
            );
            self.task(gen, move |s| s.tags(&r2), |r| Msg::Tags(r.map_err(err)));
            self.reload_log();
            self.load_head();
        }
    }

    fn log_query(&self, skip: usize, limit: usize) -> LogQuery {
        let mut q = LogQuery {
            limit,
            skip,
            ..LogQuery::default()
        };
        let mut grep = Vec::new();
        for tok in self.log.text.split_whitespace() {
            if let Some(v) = tok.strip_prefix("user:") {
                q.author = Some(v.to_string());
            } else if let Some(v) = tok.strip_prefix("branch:") {
                q.revs = vec![v.to_string()];
            } else if let Some(v) = tok.strip_prefix("after:").or_else(|| tok.strip_prefix("since:")) {
                q.since = Some(v.to_string());
            } else if let Some(v) = tok.strip_prefix("before:").or_else(|| tok.strip_prefix("until:")) {
                q.until = Some(v.to_string());
            } else if let Some(v) = tok.strip_prefix("path:").or_else(|| tok.strip_prefix("file:")) {
                q.path = Some(v.to_string());
            } else if tok.len() >= 4 && tok.chars().all(|c| c.is_ascii_hexdigit()) {
                // A hash prefix answers with the one commit it names.
                q.revs = vec![tok.to_string()];
                q.limit = 1;
            } else {
                grep.push(tok);
            }
        }
        if !grep.is_empty() {
            q.grep = Some(grep.join(" "));
        }
        if q.revs.is_empty() {
            q.revs = match self.log.scope {
                LogScope::All => LogQuery::ALL.iter().map(|s| s.to_string()).collect(),
                LogScope::Current => vec!["HEAD".to_string()],
            };
        }
        q
    }

    pub fn reload_log(&mut self) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let q = self.log_query(0, self.log.limit);
        let limit = q.limit;
        self.log.loading = true;
        let gen = self.log_gen;
        self.task(
            gen,
            move |s| s.log(&repo, &q),
            move |r| Msg::Log(Box::new(r.map_err(err)), 0, limit),
        );
    }

    pub fn load_more_log(&mut self) {
        if self.log.loading || self.log.exhausted || self.log.commits.is_empty() {
            return;
        }
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let skip = self.log.commits.len();
        let q = self.log_query(skip, LOG_MORE);
        let limit = q.limit;
        self.log.loading = true;
        let gen = self.log_gen;
        self.task(
            gen,
            move |s| s.log(&repo, &q),
            move |r| Msg::Log(Box::new(r.map_err(err)), skip, limit),
        );
    }

    fn load_head(&mut self) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let gen = self.log_gen;
        let (r1, r2) = (repo.clone(), repo.clone());
        self.task(
            gen,
            move |s| {
                s.run(
                    &r1,
                    &[
                        "rev-list".to_string(),
                        "--max-count=20000".to_string(),
                        "HEAD".to_string(),
                    ],
                )
                .map(|o| o.stdout.lines().map(str::to_string).collect())
            },
            |r| Msg::HeadCommits(r.map_err(err)),
        );
        self.task(
            gen,
            move |s| s.head_commit(&r2).map(|c| c.map(|c| c.message())),
            |r| Msg::HeadMessage(r.map_err(err)),
        );
    }

    pub fn select_commit(&mut self, i: usize) {
        self.log.selected = Some(i);
        self.log.file_sel = None;
        self.log.scroll_to = true;
        if let Some(h) = self.log.commits.get(i).map(|c| c.hash.clone()) {
            self.request_commit_files(&h);
        }
    }

    pub fn request_commit_files(&mut self, hash: &str) {
        if self.log.files.contains_key(hash) || self.log.loading_files.contains(hash) {
            return;
        }
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let hash = hash.to_string();
        self.log.loading_files.insert(hash.clone());
        let gen = self.log_gen;
        let key = hash.clone();
        self.task(
            gen,
            move |s| s.commit_files(&repo, &hash),
            move |r| Msg::CommitFiles(key, r.map_err(err)),
        );
    }

    /// Loads per-line blame data for a diff target so the viewer can show inline annotations.
    pub fn request_diff_blame(&mut self, req: &DiffRequest) {
        let path = match &req.spec {
            gitloom_core::model::DiffSpec::Work { path, .. } => path.clone(),
            gitloom_core::model::DiffSpec::Untracked { path } => path.clone(),
            gitloom_core::model::DiffSpec::Revisions { path, .. } => path.clone(),
            _ => return,
        };
        if path.is_empty() || self.diff.blame.contains_key(&path) || self.diff.blame_loading.contains(&path) {
            return;
        }
        let Some(repo) = self.repo.clone() else { return; };
        self.diff.blame_loading.insert(path.clone());
        let p = path.clone();
        let key = path.clone();
        self.task(0, move |s| s.blame(&repo, &p, None), move |r| Msg::DiffBlame(key, Box::new(r.map_err(err))));
    }

    /// Cheap content-change signature for the VCS change index: (mtime_ns, file_size).
    /// Only used to decide whether a cached working-tree diff is still valid.
    fn file_signature(root: &std::path::Path, git_dir: &std::path::Path, path: &str) -> Option<(u64, u64)> {
        let meta = std::fs::metadata(root.join(path)).ok()?;
        let mtime = meta.modified().ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos() as u64;
        // git add / reset / commit change the index without touching the worktree file;
        // include the index mtime so staged/unstaged diffs invalidate correctly.
        let index = std::fs::metadata(git_dir.join("index"))
            .and_then(|m| m.modified())
            .map(|t| t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64)
            .unwrap_or(0);
        Some((mtime ^ index, meta.len()))
    }

    pub fn request_diff(&mut self, req: DiffRequest) {
        if self.diff.cache.contains_key(&req) || self.diff.loading.contains(&req) {
            return;
        }
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.diff.loading.insert(req.clone());
        self.request_diff_blame(&req);
        let key = req.clone();
        self.task(
            0,
            move |s| s.file_diff(&repo, &req),
            move |r| Msg::Diff(key, Box::new(r.map_err(err))),
        );
    }

    pub fn diff_of(&self, req: &DiffRequest) -> Option<&FileDiff> {
        self.diff.cache.get(req)
    }

    pub fn open_file_history(&mut self, path: &str) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.history = HistoryState {
            path: path.to_string(),
            split: 0.5,
            ..HistoryState::default()
        };
        self.history.loading = true;
        self.windows.history = true;
        let p = path.to_string();
        let key = p.clone();
        self.task(
            0,
            move |s| s.history(&repo, &p),
            move |r| Msg::History(key, Box::new(r.map_err(err))),
        );
    }

    pub fn open_blame(&mut self, path: &str) {
        self.open_blame_at(path, None);
    }

    /// Annotate from an arbitrary revision (branch, tag or commit hash).
    pub fn open_blame_at(&mut self, path: &str, rev: Option<&str>) {
        let Some(repo) = self.repo.clone() else { return; };
        self.blame = BlameState {
            path: path.to_string(),
            rev: rev.map(str::to_string),
            ..BlameState::default()
        };
        self.blame.loading = true;
        self.windows.blame = true;
        let p = path.to_string();
        let r = rev.map(str::to_string);
        let key = p.clone();
        self.task(0, move |s| s.blame(&repo, &p, r.as_deref()),
            move |r| Msg::Blame(key, Box::new(r.map_err(err))));
    }

    /// Opens the Pull Requests dialog and loads the list via `gh`.
    pub fn open_pull_requests(&mut self) {
        if self.dialogs.iter().any(|d| matches!(d, Dialog::PullRequests { .. })) {
            return;
        }
        self.dialogs.push(Dialog::PullRequests { list: None, number: String::new(), error: None });
        let Some(repo) = self.repo.clone() else { return; };
        self.task(0, move |s| s.pr_list(&repo), |r| Msg::PrList(r.map_err(err)));
    }

    /// Opens the Submodules dialog and loads the list.
    pub fn open_submodules(&mut self) {
        self.dialogs.push(Dialog::Submodules { list: Vec::new(), error: None });
        let Some(repo) = self.repo.clone() else { return; };
        self.task(0, move |s| s.submodules(&repo), |r| Msg::Submodules(r.map_err(err)));
    }

    pub fn open_stash_files(&mut self, index: usize) {
        if self.stash_files.contains_key(&index) {
            return;
        }
        let Some(stash) = self.stashes.iter().find(|s| s.index == index).cloned() else {
            return;
        };
        let Some(repo) = self.repo() else { return; };
        self.task(
            0,
            move |s| s.stash_files(&repo, &stash),
            move |r| Msg::StashFiles(index, Box::new(r.map_err(err))),
        );
    }

    /// Opens the diff window with a list of files on the left, like IDEA's "Changes" browser.
    pub fn open_diff_window(
        &mut self,
        title: String,
        left_label: String,
        right_label: String,
        files: Vec<DiffTarget>,
        select: usize,
    ) {
        let index = select.min(files.len().saturating_sub(1));
        if let Some(t) = files.get(index) {
            self.request_diff(t.req.clone());
        }
        self.diff_window = Some(DiffWindowState {
            title,
            left_label,
            right_label,
            index,
            files,
            split: 0.28,
        });
        self.windows.diff = true;
    }

    pub fn diff_targets(
        &self,
        a: &str,
        b: &str,
        files: Option<&Vec<FileChange>>,
    ) -> Vec<DiffTarget> {
        files
            .map(|fs| {
                fs.iter()
                    .map(|f| DiffTarget {
                        name: f.path.clone(),
                        status: f.status,
                        req: DiffRequest::new(DiffSpec::Revisions {
                            a: a.to_string(),
                            b: b.to_string(),
                            path: f.path.clone(),
                            old_path: f.old_path.clone(),
                            status: f.status,
                        }),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Diffs of a commit against its first parent, plus the labels IDEA shows for the sides.
    pub fn commit_diff(&self, commit: &Commit) -> (Vec<DiffTarget>, String, String) {
        let parent = commit.parents.first();
        let a = parent
            .clone()
            .cloned()
            .unwrap_or_else(|| EMPTY_TREE.to_string());
        let left = parent
            .map(|p| p.get(..9).unwrap_or(p).to_string())
            .unwrap_or_else(|| "000000000".to_string());
        (
            self.diff_targets(&a, &commit.hash, self.log.files.get(&commit.hash)),
            left,
            commit.short_hash().to_string(),
        )
    }

    pub fn open_commit_diff(&mut self, commit: &Commit) {
        let (files, a, b) = self.commit_diff(commit);
        if files.is_empty() {
            self.notify(
                Notice::Info,
                gitloom_core::i18n::tr("This commit has no file changes"),
                None,
            );
            return;
        }
        self.open_diff_window(commit.subject.clone(), a, b, files, 0);
    }

    pub fn open_merge(&mut self, path: &str) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.merge = Some(MergeState {
            path: path.to_string(),
            line_edit: false,
            loading: true,
            ..MergeState::default()
        });
        self.windows.merge = true;
        let (p, key) = (path.to_string(), path.to_string());
        self.task(
            0,
            move |s| s.three_way(&repo, &p).and_then(|tw| s.merge_segments(&tw)),
            move |r| Msg::ThreeWay(key, Box::new(r.map_err(err))),
        );
    }

    // ---- results ----------------------------------------------------------

    fn collect(&mut self, ctx: &Context) {
        let batch: Vec<(u64, Msg)> = self.rx.try_iter().collect();
        if batch.is_empty() {
            return;
        }
        for (gen, msg) in batch {
            let msg = match msg {
                // Opening a repository may add a session, so it is never routed to one.
                Msg::Session(sid, inner)
                    if matches!(inner.as_ref(), Msg::RepoOpened(..) | Msg::Cloned(..)) =>
                {
                    self.note_done(sid);
                    *inner
                }
                Msg::Session(sid, inner) => {
                    self.note_done(sid);
                    if let Some(idx) = self.session_index(sid) {
                        if idx != self.active {
                            self.route(idx, sid, gen, *inner);
                            continue;
                        }
                        *inner
                    } else if let Some(hidx) = self.hidden_session_index(sid) {
                        self.route_hidden(hidx, sid, gen, *inner);
                        continue;
                    } else {
                        continue;
                    }
                }
                msg => msg,
            };
            if self.stale(gen, &msg) {
                continue;
            }
            self.handle(msg);
        }
        ctx.request_repaint();
    }

    /// Whether a result was computed for a state that has been replaced since.
    fn stale(&self, gen: u64, msg: &Msg) -> bool {
        let log_like = matches!(
            msg,
            Msg::Log(..)
                | Msg::HeadCommits(..)
                | Msg::HeadMessage(..)
                | Msg::CommitFiles(..)
                | Msg::Remotes(..)
                | Msg::Tags(..)
        );
        let current = if log_like { self.log_gen } else { self.gen };
        gen != 0 && gen != current
    }

    /// Handles a result for the session at slot `idx`, which is not the one shown. It takes the
    /// active slot for the moment, so everything in `handle` works unchanged.
    fn route(&mut self, idx: usize, sid: u64, gen: u64, msg: Msg) {
        let prev = self.routing;
        let prev_bg = self.routing_background;
        self.sessions.swap(idx, self.active);
        self.routing = sid;
        self.routing_background = true;
        if !self.stale(gen, &msg) {
            self.handle(msg);
        }
        self.routing = prev;
        self.routing_background = prev_bg;
        self.sessions.swap(idx, self.active);
    }

    /// Routes a result to a closed session that still has in-flight work; drops it once finished.
    fn route_hidden(&mut self, hidx: usize, sid: u64, gen: u64, msg: Msg) {
        let mut session = self.hidden_sessions.remove(hidx);
        session.hidden = false;
        self.sessions.push(session);
        let idx = self.sessions.len() - 1;
        self.route(idx, sid, gen, msg);
        let mut session = self.sessions.pop().expect("pushed session");
        if session.pending > 0 {
            session.hidden = true;
            self.hidden_sessions.push(session);
        }
    }

    /// True while a result of a repository in the background is being handled.
    pub fn in_background(&self) -> bool {
        self.routing_background
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            // Unwrapped in `collect`.
            Msg::Session(..) => {}
            Msg::Status(r) => {
                self.status_loading = false;
                match *r {
                    Ok(st) => {
                        self.status = st;
                        self.status_loaded = true;
                        self.after_status();
                    }
                    Err(e) if self.in_background() => self.error = Some(e),
                    Err(e) if self.repo.is_some() => self.notify(Notice::Error, e, None),
                    Err(_) => {}
                }
            }
            Msg::Tick(dirty) => {
                if dirty {
                    self.files_changed();
                } else if self.deferred_refresh
                    && self.executor.running() == 0
                    && self.time - self.last_refresh >= 0.5
                {
                    self.deferred_refresh = false;
                    self.refresh(false);
                }
            }
            Msg::Branches(r) => {
                self.branches_loading = false;
                match *r {
                    Ok(info) => {
                        self.branches = info.branches;
                        self.worktrees = info.worktrees;
                    }
                    Err(e) => self.notify(Notice::Error, e, None),
                }
            }
            Msg::Stashes(r) => {
                self.stashes_loading = false;
                match r {
                    Ok(v) => self.stashes = v,
                    Err(e) => self.notify(Notice::Error, e, None),
                }
            }
            Msg::Remotes(r) => match r {
                Ok(v) => self.remotes = v,
                Err(e) => self.notify(Notice::Error, e, None),
            },
            Msg::Tags(r) => match r {
                Ok(v) => self.tags = v,
                Err(e) => self.notify(Notice::Error, e, None),
            },
            Msg::Log(r, skip, limit) => {
                self.log.loading = false;
                match *r {
                    Ok(new) => {
                        self.log.exhausted = new.len() < limit;
                        if skip == 0 {
                            self.log.commits = new;
                            self.log.files.clear();
                        } else {
                            let known: HashSet<String> =
                                self.log.commits.iter().map(|c| c.hash.clone()).collect();
                            self.log
                                .commits
                                .extend(new.into_iter().filter(|c| !known.contains(&c.hash)));
                        }
                        self.rebuild_graph();
                        self.after_log();
                    }
                    Err(e) => self.notify(Notice::Error, e, None),
                }
            }
            Msg::HeadCommits(r) => {
                if let Ok(v) = r {
                    self.log.on_head = v.into_iter().collect();
                }
            }
            Msg::HeadMessage(r) => {
                self.commit.last_message = r.ok().flatten();
                self.after_status();
            }
            Msg::CommitTemplate(text) => {
                if self.commit.message.trim().is_empty() {
                    if let Some(t) = text {
                        let body = t.lines().filter(|l| !l.trim_start().starts_with('#')).collect::<Vec<_>>().join("
");
                        if !body.trim().is_empty() { self.commit.message = body; }
                    }
                }
            }
            Msg::PendingMsg(r) => {
                // Only an editor that is still empty takes git's message; what the user typed stays.
                if let Ok(Some(m)) = r {
                    if self.commit.message.trim().is_empty() {
                        self.commit.message = m;
                    }
                }
            }
            Msg::CommitFiles(hash, r) => {
                self.log.loading_files.remove(&hash);
                match r {
                    Ok(files) => {
                        if self.log.files.len() >= 512 { self.log.files.clear(); }
                        self.log.files.insert(hash, files);
                    }
                    Err(e) => self.notify(Notice::Error, e, None),
                }
            }
            Msg::DiffBlame(path, r) => {
                self.diff.blame_loading.remove(&path);
                if let Ok(lines) = *r { if self.diff.blame.len() >= 512 { self.diff.blame.clear(); } self.diff.blame.insert(path, lines); }
            }
            Msg::Diff(req, r) => {
                self.diff.loading.remove(&req);
                match *r {
                    Ok(fd) => {
                        if self.diff.cache.len() >= 512 {
                            self.diff.cache.clear();
                            self.diff.signatures.clear();
                        }
                        // Record the content signature so refresh can keep this diff warm.
                        let path = match &req.spec {
                            DiffSpec::Work { path, .. } | DiffSpec::Untracked { path } => Some(path.as_str()),
                            _ => None,
                        };
                        if let (Some(path), Some((root, git_dir))) = (path, self.repo.as_ref().map(|r| (r.root.clone(), r.git_dir.clone()))) {
                            if let Some(sig) = Self::file_signature(&root, &git_dir, path) {
                                self.diff.signatures.insert(req.clone(), sig);
                            }
                        }
                        self.diff.cache.insert(req, fd);
                    }
                    Err(e) => self.notify(Notice::Error, e, None),
                }
            }
            Msg::History(path, r) => {
                self.history.loading = false;
                match *r {
                    Ok(v) if self.history.path == path => self.history.entries = v,
                    Ok(_) => {}
                    Err(e) => self.notify(Notice::Error, e, None),
                }
            }
            Msg::Blame(path, r) => {
                self.blame.loading = false;
                match *r {
                    Ok(v) if self.blame.path == path => self.blame.lines = v,
                    Ok(_) => {}
                    Err(e) => {
                        self.blame.error = Some(e.clone());
                        self.notify(Notice::Error, e, None);
                    }
                }
            }
            Msg::StashFiles(index, r) => match *r {
                Ok(v) => {
                    if self.stash_files.len() >= 128 { self.stash_files.clear(); }
                    self.stash_files.insert(index, v);
                    if self.stash_view == Some(index) {
                        self.stash_view = None;
                        self.open_stash_diff(index);
                    }
                }
                Err(e) => self.notify(Notice::Error, e, None),
            },
            Msg::ThreeWay(path, r) => match *r {
                Ok((segments, conflicts)) => {
                    self.merge = Some(MergeState {
                        path,
                        line_edit: false,
                        segments,
                        conflicts: conflicts.max(0) as usize,
                        loading: false,
                        error: None,
                    });
                }
                Err(e) => {
                    if let Some(m) = self.merge.as_mut().filter(|m| m.path == path) {
                        m.loading = false;
                        m.error = Some(e.clone());
                    }
                    self.notify(Notice::Error, e, None);
                }
            },
            Msg::Names(key, r) => match r {
                Ok(files) => self.compare_ready(key, files),
                Err(e) => self.notify(Notice::Error, e, None),
            },
            Msg::RepoOpened(path, r, background) => self.repo_opened(*r, Some(path), background),
            Msg::Cloned(r) => self.repo_opened(*r, None, false),
            Msg::Version(r) => self.git_version = Some(r),
            Msg::PrList(r) => {
                for d in self.dialogs.iter_mut() {
                    if let Dialog::PullRequests { list, error, .. } = d {
                        match &r {
                            Ok(t) => { *list = Some(t.clone()); *error = None; }
                            Err(e) => *error = Some(e.clone()),
                        }
                    }
                }
            }
            Msg::Submodules(r) => {
                for d in self.dialogs.iter_mut() {
                    if let Dialog::Submodules { list, error } = d {
                        match &r {
                            Ok(v) => { *list = v.clone(); *error = None; }
                            Err(e) => *error = Some(e.clone()),
                        }
                    }
                }
            }
            Msg::RebaseTodoLoaded(r) => match *r {
                Ok((steps, base)) => {
                    self.dialogs.push(Dialog::RebaseTodo { steps, base: base.unwrap_or_default(), error: None });
                }
                Err(e) => self.notify(Notice::Error, err(e), None),
            },
            Msg::PrDetail(r) => {
                for d in self.dialogs.iter_mut() {
                    if let Dialog::PullRequestDetail { detail, error, .. } = d {
                        match &r {
                            Ok(t) => { *detail = Some(t.clone()); *error = None; }
                            Err(e) => *error = Some(e.clone()),
                        }
                    }
                }
            }
            Msg::PrComments(r) => {
                for d in self.dialogs.iter_mut() {
                    if let Dialog::PullRequestDetail { comments, error, .. } = d {
                        match &r {
                            Ok(t) => { *comments = Some(t.clone()); *error = None; }
                            Err(e) => *error = Some(e.clone()),
                        }
                    }
                }
            }
            Msg::PatchPreview(r) => {
                for d in self.dialogs.iter_mut() {
                    if let Dialog::ApplyPatch { preview, error, .. } = d {
                        match &r {
                            Ok(t) => { *preview = Some(t.clone()); }
                            Err(e) => *error = Some(e.clone()),
                        }
                    }
                }
            }
            Msg::BlameFile(r) => {
                for d in self.dialogs.iter_mut() {
                    if let Dialog::BlameEdit { text, error, .. } = d {
                        match &r {
                            Ok(t) => { *text = Some(t.clone()); }
                            Err(e) => *error = Some(e.clone()),
                        }
                    }
                }
            }
            Msg::Op(op, r) => self.on_op(op, *r),
        }
    }

    /// Shows an opened repository, or parks it in a background slot when it comes from the
    /// start-up queue: it is loaded the first time it is shown.
    fn repo_opened(
        &mut self,
        r: Result<Repo, String>,
        requested: Option<PathBuf>,
        background: bool,
    ) {
        match r {
            Ok(repo) => {
                // Open already: just go there.
                if let Some(i) = self
                    .sessions
                    .iter()
                    .position(|s| s.repo.as_ref().is_some_and(|o| same_repo(o, &repo)))
                {
                    if !background {
                        self.activate(i);
                        self.refresh(false);
                    }
                } else if let Some(i) = self
                    .hidden_sessions
                    .iter()
                    .position(|s| s.repo.as_ref().is_some_and(|o| same_repo(o, &repo)))
                {
                    // Closed but still finishing background work: restore it instead of opening a duplicate.
                    let mut session = self.hidden_sessions.remove(i);
                    session.hidden = false;
                    session.diff.prefs = self.diff.prefs;
                    if background {
                        self.sessions.push(session);
                    } else {
                        if self.repo.is_none() {
                            self.sessions[self.active] = session;
                        } else {
                            self.sessions.push(session);
                            self.active = self.sessions.len() - 1;
                        }
                        self.routing = self.session_id();
                        self.branch_filter.clear();
                        self.close_transient_ui();
                        self.tab = self.dev_tab.unwrap_or(ToolTab::Commit);
                        self.update_title();
                        self.ensure_loaded();
                    }
                    self.save_settings();
                } else {
                    self.settings.push_recent(&repo.display());
                    let id = self.alloc_session_id();
                    let mut session = RepoSession::empty(id);
                    session.repo = Some(repo);
                    session.commit.signoff = self.settings.sign_off;
                    session.commit.changelists = self.settings.changelists.clone();
                    session.commit.file_cl = self.settings.file_changelists.clone();
                    session.diff.prefs = self.diff.prefs;
                    if background {
                        self.sessions.push(session);
                    } else {
                        if self.repo.is_none() {
                            self.sessions[self.active] = session;
                        } else {
                            self.sessions.push(session);
                            self.active = self.sessions.len() - 1;
                        }
                        self.routing = self.session_id();
                        self.branch_filter.clear();
                        self.close_transient_ui();
                        self.tab = self.dev_tab.unwrap_or(ToolTab::Commit);
                        self.update_title();
                        self.ensure_loaded();
                    }
                    self.save_settings();
                }
            }
            Err(e) => {
                let _ = requested;
                if !background {
                    self.notify(Notice::Error, e, None);
                }
            }
        }
        self.open_next_startup();
    }

    /// Asks the OS to report changes under the repository instead of asking git again and again.
    fn start_watcher(&mut self, repo: &Repo) {
        let dirty = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&dirty);
        let ui = self.ctx.clone();
        self.watcher = crate::watcher::RepoWatcher::start(&repo.root, &repo.git_dir, move || {
            flag.store(true, Ordering::Release);
            ui.request_repaint();
        });
        self.fs_dirty = Some(dirty);
    }

    /// Jumps to a commit by hash prefix, or filters the log down to it when not loaded yet.
    pub fn go_to_hash(&mut self, prefix: &str) {
        let prefix = prefix.trim();
        if prefix.is_empty() {
            return;
        }
        match self
            .log
            .commits
            .iter()
            .position(|c| c.hash.starts_with(prefix))
        {
            Some(i) => self.select_commit(i),
            None => {
                self.log.text = prefix.to_string();
                self.reload_log();
            }
        }
    }

    /// Compares the two Ctrl/Shift-selected commits (oldest on the left).
    pub fn compare_selected_commits_impl(&mut self) {
        let mut picked: Vec<usize> = self.log.multi.iter().copied().collect();
        picked.sort_unstable();
        if picked.len() < 2 { return; }
        let a = self.log.commits.get(picked[0]).map(|c| c.hash.clone());
        let b = self.log.commits.get(picked[1]).map(|c| c.hash.clone());
        let (Some(a), Some(b)) = (a, b) else { return; };
        let key = format!("{}..{}", a, b);
        let title = format!("{} vs {}", a.chars().take(9).collect::<String>(), b.chars().take(9).collect::<String>());
        let left = a.chars().take(9).collect::<String>();
        self.pending_compare = Some((key.clone(), title, left, b.clone()));
        let Some(repo) = self.repo.clone() else { return; };
        self.task(0, move |s| s.diff_names(&repo, &a, &b), move |r| Msg::Names(key, r.map_err(err)));
    }

    /// IDEA's "Compare with Current": the diff between HEAD and any branch or tag.
    pub fn compare_with_current(&mut self, other: &str) {
        let a = self.status.head();
        let key = format!("{}..{}", a, other);
        let title = format!("HEAD vs {}", other);
        let left = a.get(..9).unwrap_or(&a).to_string();
        self.pending_compare = Some((key.clone(), title, left, other.to_string()));
        let Some(repo) = self.repo() else { return; };
        let b = other.to_string();
        self.task(
            0,
            move |s| s.diff_names(&repo, &a, &b),
            move |r| Msg::Names(key, r.map_err(err)),
        );
    }

    fn compare_ready(&mut self, key: String, files: Vec<FileChange>) {
        if self.log.files.len() >= 512 { self.log.files.clear(); }
        self.log.files.insert(key.clone(), files);
        let pending = self.pending_compare.take().filter(|(k, ..)| *k == key);
        if let Some((k, title, left, right)) = pending {
            let revs = k
                .split_once("..")
                .map(|(a, b)| (a.to_string(), b.to_string()));
            if let Some((a, b)) = revs {
                let targets = self.diff_targets(&a, &b, self.log.files.get(&key));
                if targets.is_empty() {
                    self.notify(Notice::Info, tr("There are no differences"), None);
                } else {
                    self.open_diff_window(title, left, right, targets, 0);
                }
            }
        }
    }

    fn rebuild_graph(&mut self) {
        let log = &mut self.log;
        let commits = &log.commits;
        let index: std::collections::HashMap<&str, usize> = commits
            .iter()
            .enumerate()
            .map(|(i, c)| (c.hash.as_str(), i))
            .collect();
        log.graph = graph::build_graph(commits, &index);
        log.index = commits
            .iter()
            .enumerate()
            .map(|(i, c)| (c.hash.clone(), i))
            .collect();
    }

    fn after_log(&mut self) {
        if self
            .log
            .selected
            .is_some_and(|i| i >= self.log.commits.len())
        {
            self.log.selected = None;
        }
        if let Some(i) = self.log.jump_to.take() {
            self.select_commit(i);
        } else if self.log.selected.is_none() && !self.log.commits.is_empty() {
            // Like IDEA, the first row is current so the details panel is never empty.
            self.select_commit(0);
        } else if let Some(h) = self
            .log
            .selected
            .and_then(|i| self.log.commits.get(i))
            .map(|c| c.hash.clone())
        {
            self.request_commit_files(&h);
        }
    }

    fn after_status(&mut self) {
        let entries = change_entries(&self.status);
        self.commit.entries = entries.clone();
        let set: HashSet<(String, bool, bool)> = entries.iter().map(ChangeEntry::key).collect();
        self.commit.checked.retain(|k, _| set.contains(k));
        for e in &entries {
            self.commit.checked.entry(e.key()).or_insert(true);
        }
        self.commit.selected.retain(|e| set.contains(&e.key()));
        // IDEA fills the editor with the last message and offers to amend when nothing is changed.
        // The status may not have arrived yet; an empty one is not a clean tree.
        let last = self.commit.last_message.clone().unwrap_or_default();
        if self.status.in_progress.is_none() && entries.is_empty() {
            if self.status_loaded && !self.commit.auto_amend_offered && !last.trim().is_empty() {
                if self.commit.message.trim().is_empty() {
                    self.commit.message = last;
                    self.commit.amend = true;
                }
                self.commit.auto_amend_offered = true;
            }
        } else if self.commit.auto_amend_offered {
            // Changes appeared while the pre-filled message was left untouched: never amend by accident.
            if self.commit.message == last {
                self.commit.message.clear();
            }
            self.commit.amend = false;
            self.commit.auto_amend_offered = false;
        }
        // Git writes the message of an interrupted merge, cherry-pick or revert into MERGE_MSG;
        // IDEA starts the editor from it.
        if let Some(kind) = self.status.in_progress {
            if self.commit.message.trim().is_empty() && self.commit.pending_msg_for != Some(kind) {
                self.commit.pending_msg_for = Some(kind);
                if let Some(repo) = self.repo.clone() {
                    self.task(
                        0,
                        move |s| Ok(s.pending_message(&repo)),
                        |r| Msg::PendingMsg(r.map_err(err)),
                    );
                }
            }
        } else {
            self.commit.pending_msg_for = None;
        }
        if self.check_conflicts {
            self.check_conflicts = false;
            self.open_conflicts();
        }
    }

    fn on_op(&mut self, op: Op, r: Result<CommandOutput, String>) {
        match r {
            Ok(out) => {
                self.log_output(&out);
                self.op_succeeded(op);
            }
            Err(e) => self.op_failed(e),
        }
    }

    /// Re-probes the configured git version off the UI thread.
    pub fn check_git_version(&self) {
        let svc = self.service.clone();
        self.executor
            .spawn(0, move || Msg::Version(svc.version().map_err(err)));
    }

    /// Appends a console line, keeping the history bounded (low-memory guarantee).
    fn console_line(&mut self, kind: LineKind, text: String) {
        const MAX_CONSOLE: usize = 2000;
        if self.console.len() >= MAX_CONSOLE {
            let drop = MAX_CONSOLE / 4;
            self.console.drain(..drop);
        }
        self.console.push((kind, text));
    }

    fn log_output(&mut self, out: &CommandOutput) {
        self.console_line(LineKind::Cmd, out.cmd.clone());
        for l in out
            .stdout
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.contains('%'))
        {
            self.console_line(LineKind::Out, l.to_string());
        }
        for l in out
            .stderr
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.contains('%'))
        {
            self.console_line(LineKind::Err, l.to_string());
        }
    }

    fn op_succeeded(&mut self, op: Op) {
        let message = match op {
            Op::Diff => tr("External diff opened"),
            Op::Commit | Op::CommitAndPush => {
                let subject = first_line(&self.commit.message);
                self.commit.message.clear();
                self.commit.amend = false;
                let n = self.commit.last_count;
                // No file was selected: the commit finished an interrupted merge, cherry-pick or revert.
                match (self.commit.finishing.take(), n) {
                    (Some(InProgress::Merge), 0) => tr("Merge completed"),
                    (Some(InProgress::Rebase), 0) => tr("Rebase completed"),
                    (Some(InProgress::CherryPick), 0) => tr("Cherry-pick completed"),
                    (Some(InProgress::Revert), 0) => tr("Revert completed"),
                    _ => trf(
                        "{n} file(s) committed: {msg}",
                        &[("n", &n.to_string()), ("msg", &subject)],
                    ),
                }
            }
            Op::Push => tr("Pushed successfully"),
            Op::Pull => tr("Pull completed"),
            Op::Fetch => tr("Fetched successfully"),
            Op::Update => tr("Updated successfully"),
            Op::Checkout => tr("Checkout completed"),
            Op::NewBranch => tr("Branch created"),
            Op::DeleteBranch => tr("Branch deleted"),
            Op::RenameBranch => tr("Branch renamed"),
            Op::Merge | Op::Rebase | Op::CherryPick | Op::Revert => {
                tr("Completed successfully")
            }
            Op::Reset => tr("Reset completed"),
            Op::UndoCommit => tr("Commit undone"),
            Op::Stash => tr("Changes stashed"),
            Op::UnstashApply => tr("Stash applied"),
            Op::UnstashPop => tr("Stash applied and dropped"),
            Op::DropStash => tr("Stash dropped"),
            Op::Tag => tr("Tag created"),
            Op::DeleteTag => tr("Tag deleted"),
            Op::PushTag => tr("Tag pushed"),
            Op::Remote => tr("Remote updated"),
            Op::Rollback => tr("Changes rolled back"),
            Op::Add => tr("Added to git"),
            Op::Unstage => tr("Unstaged"),
            Op::Resolve => tr("Conflict resolved"),
            Op::Worktree => tr("Worktree updated"),
            Op::Progress => tr("Operation updated"),
            Op::Patch => tr("Patch created"),
            Op::ApplyPatch => tr("Patch applied"),
            Op::Ignore => tr("Added to ignore list"),
            Op::Config => tr("Git identity saved"),
            Op::Submodule => tr("Submodules updated"),
            Op::PullRequest => tr("Pull request created"),
        };
        let light = matches!(op, Op::Rollback | Op::Add | Op::Unstage | Op::Resolve);
        self.refresh(!light);
        if matches!(op, Op::Commit | Op::CommitAndPush) {
            let action: BoxAction = Box::new(|app: &mut GitLoomApp| app.undo_commit());
            self.notify(Notice::Success, message, Some((tr("Rollback"), action)));
        } else {
            self.notify(Notice::Success, message, None);
        }
        if matches!(
            op,
            Op::Merge
                | Op::Rebase
                | Op::CherryPick
                | Op::Revert
                | Op::Pull
                | Op::Update
                | Op::UnstashApply
                | Op::UnstashPop
                | Op::Progress
        ) {
            self.check_conflicts = true;
        }
        if op == Op::Fetch && self.update_after_fetch {
            self.update_after_fetch = false;
            self.integrate_upstream();
        }
        if op == Op::CommitAndPush {
            self.push_current(false);
        }
    }

    fn op_failed(&mut self, e: String) {
        self.console_line(LineKind::Err, e.clone());
        if e == "DIVERGED" {
            if let Some(upstream) = self.diverged_upstream.take() {
                if self.in_background() {
                    self.attention(
                        Notice::Warning,
                        tr("The current branch is behind its remote"),
                        Attention::MergeChoice(upstream),
                    );
                } else {
                    self.dialogs.push(Dialog::MergeChoice { upstream });
                }
            }
            return;
        }
        let conflict =
            e.contains("CONFLICT") || e.contains("needs merge") || e.contains("could not apply");
        let rejected =
            e.contains("rejected") && (e.contains("fast-forward") || e.contains("fetch first"));
        if conflict {
            self.check_conflicts = true;
            self.refresh(false);
            self.notify(Notice::Warning, tr("Merge conflicts"), None);
        } else if rejected {
            let text = tr("Push rejected: the remote has commits you do not have");
            if self.in_background() {
                self.attention(Notice::Error, text, Attention::Push);
            } else {
                self.notify(Notice::Error, text, None);
                self.open_push_dialog();
            }
        } else if e.contains("nothing to commit")
            || e.contains("nothing added to commit")
            || e.contains("no changes added to commit")
        {
            self.refresh(false);
            self.notify(Notice::Warning, tr("Nothing to commit"), None);
        } else if e.contains("No local changes to save") {
            self.refresh(false);
            self.notify(Notice::Info, tr("No local changes to save"), None);
        } else {
            self.refresh(false);
            // IDEA shows git's own complaint; the command line is in the console and under "Details".
            let reason = e
                .lines()
                .skip(1)
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(|l| {
                    l.trim_start_matches("error: ")
                        .trim_start_matches("fatal: ")
                        .to_string()
                })
                .unwrap_or_else(|| first_line(&e));
            let action: BoxAction = Box::new(move |app: &mut GitLoomApp| {
                app.dialogs.push(Dialog::Error {
                    title: tr("Git Error"),
                    message: e,
                });
            });
            self.notify(Notice::Error, reason, Some((tr("Details"), action)));
        }
    }

    fn integrate_upstream(&mut self) {
        if self.status.in_progress.is_some() {
            self.notify(
                Notice::Warning,
                tr("Cannot update while a merge or rebase is in progress"),
                None,
            );
            return;
        }
        let Some(upstream) = self.status.upstream.clone() else {
            if self.status.detached {
                self.notify(
                    Notice::Info,
                    tr("HEAD is detached, there is nothing to update"),
                    None,
                );
            } else {
                self.notify(
                    Notice::Warning,
                    tr("The current branch has no upstream branch"),
                    None,
                );
            }
            return;
        };
        if self.settings.update_policy == gitloom_core::settings::UpdatePolicy::Rebase {
            self.run_op(Op::Update, |svc, repo| svc.pull(&repo, true));
        } else {
            // Fast-forward when possible; otherwise ask, like IDEA's "Merge/Rebase" choice.
            let up = upstream.clone();
            self.diverged_upstream = Some(upstream);
            self.run_op(Op::Update, move |svc, repo| {
                match svc.fast_forward(&repo, &up) {
                    // Exit code 128 is git's generic fatal error (network, auth, lock, bad
                    // object...). Only classify as divergence when git actually says so.
                    Err(gitloom_core::Error::Git { code: 128, stderr, .. })
                        if stderr.contains("not possible to fast-forward")
                            || stderr.contains("divergent branches")
                            || stderr.contains("Need to specify how to reconcile") =>
                    {
                        Err(gitloom_core::Error::Invalid("DIVERGED".into()))
                    }
                    other => other,
                }
            });
        }
    }

    /// Called once per frame. Frames only run on input, on results from git, on file changes and
    /// for the few timers below, so an idle window costs no CPU at all.
    pub fn tick(&mut self, ctx: &Context) {
        self.time = ctx.input(|i| i.time);
        let focused = ctx.input(|i| i.raw.focused);
        let running = self.executor.running();
        // Every repository: what its watcher saw, and the refresh that waited for a running one.
        for sid in 0..self.sessions.len() {
            let Some(s) = self.sessions.get(sid) else { break };
            if s.repo.is_none() || !s.loaded {
                continue;
            }
            let dirty = s
                .fs_dirty
                .as_ref()
                .is_some_and(|d| d.swap(false, Ordering::Release));
            // Without a watcher only the timer below brings refreshes.
            let unwatched = s.watcher.is_none() && running == 0 && self.time - s.last_refresh >= 10.0;
            let deferred = s.deferred_refresh && running == 0 && self.time - s.last_refresh >= 0.5;
            if !(dirty || unwatched || deferred) {
                continue;
            }
            if sid == self.active {
                if dirty || unwatched {
                    self.files_changed();
                } else {
                    self.deferred_refresh = false;
                    self.refresh(false);
                }
            } else {
                let sid_id = self.sessions[sid].id;
                self.route(sid, sid_id, 0, Msg::Tick(dirty || unwatched));
            }
        }
        if self.repo.is_some() {
            // Back to the window, as IDEA does on frame activation.
            if focused && !self.was_focused {
                self.refresh(false);
            }
            // Safety net in case the watcher missed something.
            let every = if self.watcher.is_some() { 60.0 } else { 10.0 };
            let since = self.time - self.last_refresh;
            if focused && running == 0 && since >= every {
                self.refresh(false);
            }
            if focused {
                let next = (every - since).max(0.5);
                ctx.request_repaint_after(Duration::from_secs_f64(next));
            }
        }
        self.was_focused = focused;
        if !self.notifications.is_empty() {
            self.notifications.retain(|n| self.time - n.created < 8.0);
            if let Some(next) = self
                .notifications
                .iter()
                .map(|n| n.created + 8.0 - self.time)
                .min_by(|a, b| a.total_cmp(b))
            {
                ctx.request_repaint_after(Duration::from_secs_f64(next.max(0.05)));
            }
        }
    }

    /// The watcher saw the repository change; refresh unless a refresh is already under way.
    fn files_changed(&mut self) {
        if self.executor.running() > 0 || self.time - self.last_refresh < 0.5 {
            self.deferred_refresh = true;
        } else {
            self.refresh(false);
        }
    }
}

/// Whether two paths lead to the same repository, whatever their spelling.
fn same_repo(a: &Repo, b: &Repo) -> bool {
    let canon = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    canon(&a.root) == canon(&b.root) && canon(&a.git_dir) == canon(&b.git_dir)
}

impl eframe::App for GitLoomApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(settings) = self.dev_settings_backup.take() {
            let _ = settings.save();
        }
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        // GITLOOM_TRACE=1: why is a frame running? (To check that an idle window stays idle.)
        if self.trace_frames {
            let mut why: Vec<String> = Vec::new();
            ctx.input(|i| {
                for e in &i.events {
                    match e {
                        egui::Event::PointerMoved(_) | egui::Event::PointerGone => {}
                        other => why.push(format!("{other:?}").chars().take(60).collect()),
                    }
                }
            });
            eprintln!("frame t={:.3} running={} {why:?}", self.time, self.executor.running());
        }
        self.collect(ctx);
        self.tick(ctx);
        self.handle_input(ctx);
        self.dev_shot(ctx);
        ui::draw(self, ctx);
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn repo(root: &str, git_dir: &str) -> Repo {
        Repo { root: PathBuf::from(root), git_dir: PathBuf::from(git_dir) }
    }

    #[test]
    fn same_repo_ignores_path_spelling() {
        let a = repo("C:/tmp/demo", "C:/tmp/demo/.git");
        let b = repo("C:/tmp/demo/.", "C:/tmp/demo/.git/");
        assert!(same_repo(&a, &b));
    }

    #[test]
    fn session_ids_are_distinct() {
        let a = RepoSession::empty(1);
        let b = RepoSession::empty(2);
        assert_ne!(a.id, b.id);
        assert!(!a.hidden && !b.hidden);
        assert_eq!((a.pending, b.pending), (0, 0));
    }
}
