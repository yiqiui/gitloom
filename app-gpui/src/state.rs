//! GPUI application state and background Git service bridge.
//! Reuses `gitloom-core` services and executor without duplicating any Git logic.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gitloom_core::diff::FileDiff;
use gitloom_core::executor::Executor;
use gitloom_core::i18n::{tr, trf};
use gitloom_core::model::{
    change_entries, format_log_date, Branch, BranchInfo, ChangeEntry, Commit, CommandOutput,
    DiffRequest, DiffSpec, Repo, RepoStatus,
};
use gitloom_core::service::{CommitOptions, GitCliService, LogQuery, RepoService, Submodule};
use gitloom_core::settings::Settings;
use gpui_kit::gpui::App;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Commit,
    Log,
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
    pub key: String,
    pub value: Box<dyn std::any::Any + Send>,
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
    pub active_tab: Tab,
    pub selected_change: Option<ChangeEntry>,
    pub diff: Option<FileDiff>,
    pub diff_empty: bool,
    pub commit_message: String,
    pub console: Vec<(bool, String)>,
    pub notice: Option<String>,
    pub error: Option<String>,
    pub loading: bool,
    pub changelists: HashMap<String, String>,
    pub prompt: Option<(String, String, String)>,
    pub confirm: Option<(String, String, String)>,
    pub input: String,
    /// Settings sub-page: appearance, git, languages, keymap, hooks, about
    pub settings_tab: String,
    events: Arc<Mutex<Vec<GitEvent>>>,
    executor: Executor<GitEvent>,
}

impl GitLoomState {
    pub fn new(_cx: &mut App, dirty: Arc<AtomicBool>) -> Self {
        let settings = Settings::load();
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
            active_tab: Tab::Commit,
            selected_change: None,
            diff: None,
            diff_empty: false,
            commit_message: String::new(),
            console: Vec::new(),
            notice: None,
            error: None,
            loading: false,
            changelists: HashMap::new(),
            prompt: None,
            confirm: None,
            input: String::new(),
            settings_tab: "appearance".to_string(),
            events: Arc::new(Mutex::new(Vec::new())),
            executor,
        };
        if let Ok(t) = std::env::var("GITLOOM_TAB") {
            state.active_tab = match t.as_str() {
                "log" => Tab::Log,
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
        let events = self.events.clone();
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
                        Err(gitloom_core::Error::Invalid(format!("Internal error: {msg}")))
                    });
            let value: Box<dyn std::any::Any + Send> = Box::new(result);
            if let Ok(mut q) = events.lock() {
                q.push(GitEvent { key, value });
            }
            GitEvent {
                key: String::new(),
                value: Box::new(()),
            }
        });
    }

    pub fn run_op<F>(&mut self, job: F)
    where
        F: FnOnce(&GitCliService, &Repo) -> gitloom_core::Result<CommandOutput> + Send + 'static,
    {
        self.spawn("op", job);
    }

    pub fn drain(&mut self) {
        let items: Vec<GitEvent> = self
            .events
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default();
        if items.is_empty() {
            return;
        }
        self.loading = false;
        for ev in items {
            match ev.key.as_str() {
                "status" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<RepoStatus>>() {
                        match *v {
                            Ok(status) => {
                                self.changes = change_entries(&status);
                                self.status = status;
                            }
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                "log" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<Vec<Commit>>>() {
                        if let Ok(commits) = *v {
                            self.commits = commits;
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
                "diff" => {
                    if let Ok(v) = ev.value.downcast::<gitloom_core::Result<FileDiff>>() {
                        match *v {
                            Ok(d) => {
                                self.diff_empty = d.is_empty();
                                self.diff = Some(d);
                            }
                            Err(e) => {
                                self.diff = None;
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                }
                "op" => {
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
                                let selected = self.selected_change.clone();
                                self.refresh();
                                if let Some(c) = selected {
                                    self.select_change(c);
                                }
                            }
                            Err(e) => {
                                self.console.push((false, e.to_string()));
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if self.console.len() > 2000 {
            self.console.drain(..500);
        }
    }

    pub fn open_repo(&mut self, path: PathBuf) {
        match self.service.open(&path) {
            Ok(repo) => {
                self.repo = Some(repo);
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

    pub fn refresh(&mut self) {
        self.error = None;
        self.spawn("status", |s, r| s.status(r));
        self.spawn(
            "log",
            |s, r| s.log(r, &LogQuery { limit: 150, ..Default::default() }),
        );
        self.spawn("branches", |s, r| s.branches(r));
        self.spawn("stashes", |s, r| s.stashes(r));
        self.spawn("tags", |s, r| s.tags(r));
        self.spawn("remotes", |s, r| s.remotes(r));
        self.spawn("submodules", |s, r| s.submodules(r));
    }

    pub fn select_change(&mut self, c: ChangeEntry) {
        self.selected_change = Some(c.clone());
        self.diff = None;
        let spec = if c.untracked {
            DiffSpec::Untracked { path: c.path.clone() }
        } else {
            DiffSpec::Work {
                path: c.path.clone(),
                staged: c.staged,
            }
        };
        self.spawn("diff", move |s, r| s.file_diff(r, &DiffRequest::new(spec)));
    }

    /// Common Git operations, all executed on the background executor.
    pub fn action(&mut self, key: &str) {
        if key == "refresh" {
            self.refresh();
            return;
        }
        if key == "commit" || key == "commit_push" {
            let msg = self.commit_message.clone();
            if msg.trim().is_empty() {
                self.error = Some(tr("Please enter a commit message"));
                return;
            }
            self.commit_message.clear();
            if key == "commit_push" {
                self.run_op(move |s, r| {
                    s.commit(r, &CommitOptions { message: msg, ..Default::default() })?;
                    s.push_upstream(r, false)
                });
            } else {
                self.run_op(move |s, r| {
                    s.commit(r, &CommitOptions { message: msg, ..Default::default() })
                });
            }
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
                _ => return,
            };
            self.prompt = Some((title, init, what.to_string()));
            self.input.clear();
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
            "pull" => self.run_op(|s, r| s.pull(r, false)),
            "pull_rebase" => self.run_op(|s, r| s.pull(r, true)),
            "push" => self.run_op(|s, r| s.push_upstream(r, false)),
            "push_force" => self.run_op(|s, r| s.push_upstream(r, true)),
            "fetch" => self.run_op(|s, r| s.fetch(r, true, true)),
            "sync" => self.run_op(|s, r| {
                s.fetch(r, true, true)?;
                s.pull(r, false)
            }),
            "continue" => self.run_op(|s, r| s.run(r, &["rebase".into(), "--continue".into()])),
            "skip" => self.run_op(|s, r| s.run(r, &["rebase".into(), "--skip".into()])),
            "abort" => self.run_op(|s, r| s.run(r, &["rebase".into(), "--abort".into()])),
            "merge_abort" => self.run_op(|s, r| s.run(r, &["merge".into(), "--abort".into()])),
            "stash_pop" => self.run_op(|s, r| s.stash_apply(r, 0, true)),
            "stash_clear" => self.run_op(|s, r| s.stash_clear(r)),
            "worktree_prune" => self.run_op(|s, r| s.worktree_prune(r)),
            "submodule_update" => self.run_op(|s, r| s.submodule_update(r, None)),
            "submodule_init" => self.run_op(|s, r| s.submodule_sync(r)),
            _ => {}
        }
    }

    pub fn confirm_yes(&mut self) {
        let Some((_, _, key)) = self.confirm.take() else { return };
        if let Some(name) = key.strip_prefix("delete_branch:") {
            let n = name.to_string();
            self.run_op(move |s, r| {
                let b = s.branches(r)?.branches.into_iter().find(|b| b.name == n);
                match b {
                    Some(b) => s.delete_branch(r, &b, true),
                    None => Err(gitloom_core::Error::Invalid(format!("Branch not found: {n}"))),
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
        }
    }

    pub fn submit_prompt(&mut self) {
        let Some((_, _, what)) = self.prompt.take() else { return };
        let value = self.input.trim().to_string();
        if value.is_empty() {
            return;
        }
        match what.as_str() {
            "new_branch" => self.run_op(move |s, r| s.new_branch(r, &value, None, true)),
            "new_tag" => self.run_op(move |s, r| s.create_tag(r, &value, None, None, false)),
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
}
