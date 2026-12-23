//! Everything the user can ask for: commits, rollbacks, branches, remotes, stashes and tags.

use egui::{Context, Key};
use gitloom_core::i18n::{tr, trf};
use gitloom_core::service::Progress;

use crate::app::{
    Attention, BoxAction, Dialog, DiffTarget, GitLoomApp, Notice, Op, PushBranch, ToolTab,
};
use gitloom_core::service::RepoService;

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && !name.contains("..") && !name.contains(' ') && !name.starts_with('-')
}

impl GitLoomApp {
    // ---- Commit tool window ---------------------------------------------

    pub fn is_checked(&self, e: &gitloom_core::model::ChangeEntry) -> bool {
        !e.conflicted && *self.commit.checked.get(&e.key()).unwrap_or(&true)
    }

    pub fn set_checked(&mut self, e: &gitloom_core::model::ChangeEntry, on: bool) {
        self.commit.checked.insert(e.key(), on);
    }

    pub fn checked_entries(&self) -> Vec<gitloom_core::model::ChangeEntry> {
        self.commit
            .entries
            .iter()
            .filter(|e| self.is_checked(e))
            .cloned()
            .collect()
    }

    /// Names of the two sides of a change, the way IDEA labels them.
    pub fn change_labels(&self, e: &gitloom_core::model::ChangeEntry) -> (String, String) {
        let has_staged = self
            .status
            .files
            .iter()
            .any(|f| f.path == e.path && f.staged());
        match (e.staged, e.untracked, has_staged) {
            (true, _, _) => ("HEAD".to_string(), tr("Staged version")),
            (_, true, _) => ("HEAD".to_string(), tr("Current version")),
            (false, false, true) => (tr("Staged version"), tr("Current version")),
            (false, false, false) => ("HEAD".to_string(), tr("Current version")),
        }
    }

    pub fn change_req(
        &self,
        e: &gitloom_core::model::ChangeEntry,
    ) -> gitloom_core::model::DiffRequest {
        use gitloom_core::model::DiffSpec;
        let spec = match (e.staged, e.untracked) {
            (true, _) => DiffSpec::Work {
                path: e.path.clone(),
                staged: true,
            },
            (_, true) => DiffSpec::Untracked {
                path: e.path.clone(),
            },
            _ => DiffSpec::Work {
                path: e.path.clone(),
                staged: false,
            },
        };
        gitloom_core::model::DiffRequest {
            spec,
            ws: self.diff.prefs.ws,
        }
    }

    /// Opens the configured git difftool for a diff target (IDEA's "External Diff").
    /// Opens the configured external merge tool for a conflicted file.
    pub fn open_mergetool(&mut self, path: &str) {
        let p = path.to_string();
        self.run_op(Op::Resolve, move |svc, repo| svc.mergetool(&repo, &p));
    }

    pub fn external_diff(&mut self, req: &gitloom_core::model::DiffRequest) {
        let req = req.clone();
        self.run_op(Op::Diff, move |svc, repo| svc.difftool(&repo, &req.spec));
    }

    pub fn default_pr_base(&self) -> String {
        self.branches
            .iter()
            .find(|b| !b.is_remote && (b.name == "main" || b.name == "master"))
            .map(|b| b.name.clone())
            .unwrap_or_else(|| "main".to_string())
    }

    /// Opens the Create Pull Request dialog (gh pr create, or the compare page in the browser).
    pub fn pull_request_dialog(&mut self) {
        let branch = self.current_branch();
        let base = self.default_pr_base();
        self.dialogs.push(Dialog::PullRequestCreate {
            title: branch,
            base,
            body: String::new(),
            error: None,
        });
    }

    pub fn create_pull_request(&mut self, title: &str, base: &str, body: &str) -> Result<(), String> {
        if title.trim().is_empty() || base.trim().is_empty() {
            return Err(tr("Branch, target branch and title are required"));
        }
        let (t, b, body) = (title.trim().to_string(), base.trim().to_string(), body.to_string());
        self.run_op(Op::PullRequest, move |svc, repo| svc.pr_create(&repo, &t, &body, &b));
        Ok(())
    }

    /// Opens the hosting service's compare page for the current branch in the browser.
    pub fn open_pr_compare(&mut self, base: &str) {
        let branch = self.current_branch();
        let remote = self.default_remote();
        let url = self
            .remotes
            .iter()
            .find(|r| r.name == remote)
            .and_then(|r| gitloom_core::web::WebRemote::parse(&r.fetch_url))
            .map(|w| w.compare_url(base, &branch));
        if let Some(u) = url {
            self.open_url(&u);
        }
    }

    /// Canonical pull-request URL for the current repository's hosting service.
    pub fn pr_url(&self, number: &str) -> String {
        let remote = self.default_remote();
        let url = self.remotes.iter().find(|r| r.name == remote)
            .and_then(|r| gitloom_core::web::WebRemote::parse(&r.fetch_url))
            .map(|w| match w.host {
                gitloom_core::web::Host::GitLab => format!("{}/-/merge_requests/{number}", w.base),
                gitloom_core::web::Host::Bitbucket => format!("{}/pull-requests/{number}", w.base),
                _ => format!("{}/pull/{number}", w.base),
            })
            .unwrap_or_else(|| {
                // Never open the GitLoom project's own PR for an unrelated remote.
                // An empty URL means "no host could be determined" to the caller.
                String::new()
            });
        url
    }

    /// Opens the commit page on the configured hosting service (GitHub/GitLab/Bitbucket).
    /// Compares the two Ctrl/Shift-selected commits (oldest on the left).
    pub fn compare_selected_commits(&mut self) {
        self.compare_selected_commits_impl();
    }

    pub fn open_commit_on_host(&self, hash: &str) {
        let remote = self.default_remote();
        let url = self
            .remotes
            .iter()
            .find(|r| r.name == remote)
            .and_then(|r| gitloom_core::web::WebRemote::parse(&r.fetch_url))
            .map(|w| w.commit_url(hash));
        if let Some(u) = url { self.open_url(&u); }
    }

    /// Opens a URL in the system browser.
    pub fn open_url(&self, url: &str) {
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open").arg(url).spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        }
    }

    /// Checks out a pull request via the GitHub CLI.
    pub fn post_pr_review_inline(&mut self, number: &str, path: &str, line: u32, body: &str) {
        let n = number.to_string();
        let p = path.to_string();
        let b = body.to_string();
        self.run_op(Op::PullRequest, move |svc, repo| svc.pr_review_inline(&repo, &n, &p, line, &b));
    }

    pub fn post_pr_comment(&mut self, number: &str, body: &str) {
        let n = number.to_string();
        let b = body.to_string();
        self.run_op(Op::PullRequest, move |svc, repo| svc.pr_comment(&repo, &n, &b));
    }

    pub fn pr_checkout(&mut self, number: &str) {
        let n = number.trim().to_string();
        if n.is_empty() { return; }
        self.run_op(Op::Checkout, move |svc, repo| svc.pr_checkout(&repo, &n));
    }

    pub fn submodule_update(&mut self, path: &str) {
        let p = path.to_string();
        self.run_op(Op::Submodule, move |svc, repo| svc.submodule_update(&repo, Some(&p)));
    }

    pub fn submodule_update_remote(&mut self, path: &str) {
        let p = path.to_string();
        self.run_op(Op::Submodule, move |svc, repo| svc.submodule_update_remote(&repo, &p));
    }

    pub fn submodule_init(&mut self, path: &str) {
        let p = path.to_string();
        self.run_op(Op::Submodule, move |svc, repo| svc.submodule_init(&repo, &p));
    }

    pub fn submodule_deinit(&mut self, path: &str) {
        let p = path.to_string();
        self.run_op(Op::Submodule, move |svc, repo| svc.submodule_deinit(&repo, &p, false));
    }

    pub fn submodule_remove(&mut self, path: &str) {
        let p = path.to_string();
        self.run_op(Op::Submodule, move |svc, repo| svc.submodule_remove(&repo, &p, false));
    }

    pub fn submodule_sync(&mut self) {
        self.run_op(Op::Submodule, |svc, repo| svc.submodule_sync(&repo));
    }

    /// Re-runs the local pre-commit checks (IDEA's "Reanalyze").
    pub fn reanalyze_commit(&mut self) {
        use crate::app::CommitCheck;
        let mut checks = Vec::new();
        if self.commit.message.trim().is_empty() {
            checks.push(CommitCheck { ok: false, message: tr("Commit message is empty") });
        } else if self.commit.message.trim().lines().next().unwrap_or("").chars().count() > 72 {
            checks.push(CommitCheck { ok: false, message: tr("Commit subject is longer than 72 characters") });
        } else {
            checks.push(CommitCheck { ok: true, message: tr("Commit message is valid") });
        }
        let selected = self.commit.selected.len();
        if selected == 0 && self.status.in_progress.is_none() && !self.commit.amend {
            checks.push(CommitCheck { ok: false, message: tr("No changes selected to commit") });
        } else {
            checks.push(CommitCheck { ok: true, message: trf("{n} files selected", &[("n", &selected.to_string())]) });
        }
        let conflicts = self.status.conflicts().len();
        if conflicts > 0 {
            checks.push(CommitCheck { ok: false, message: trf("{n} unresolved conflicts", &[("n", &conflicts.to_string())]) });
        } else {
            checks.push(CommitCheck { ok: true, message: tr("No unresolved conflicts") });
        }
        for c in self.settings.commit_checks.clone() {
            // These are user-defined reminders, not executed commands; show them as notes.
            checks.push(CommitCheck { ok: true, message: format!("{}: {}", tr("Note"), c) });
        }
        self.commit.checks = checks;
        self.commit.checks_run = true;
    }

    /// Runs a configured custom action script by name.
    pub fn run_custom_action(&mut self, name: &str) {
        let Some(cmd) = self.settings.custom_actions.get(name).cloned() else { return; };
        self.run_op(Op::Config, move |svc, repo| svc.run_script(&repo, &cmd));
    }

    /// Runs the configured pre/post commit hook script.
    pub fn run_hook(&mut self, which: &str) {
        let cmd = if which == "pre" { self.settings.pre_commit_hook.clone() } else { self.settings.post_commit_hook.clone() };
        let Some(cmd) = cmd else { return; };
        self.run_op(Op::Config, move |svc, repo| svc.run_script(&repo, &cmd));
    }

    pub fn do_commit(&mut self, and_push: bool) {
        let message = self.commit.message.trim().to_string();
        if !message.is_empty() {
            let history = &mut self.settings.commit_messages;
            if history.first().map(|s| s.as_str()) != Some(message.as_str()) {
                history.insert(0, message.clone());
                history.truncate(30);
            }
        }
        if message.is_empty() {
            self.notify(Notice::Error, tr("Commit message is empty"), None);
            return;
        }
        let selected = self.checked_entries();
        // With a merge, cherry-pick or revert waiting and every conflict solved, an empty selection
        // means the result equals HEAD: committing still has to finish the operation.
        let finishing = self.status.in_progress.is_some() && self.status.conflicts().is_empty();
        if selected.is_empty() && !self.commit.amend && !finishing {
            self.notify(Notice::Error, tr("No changes selected to commit"), None);
            return;
        }
        let staged: std::collections::HashSet<String> =
            self.status.staged_paths().into_iter().collect();
        let all_staged_selected = selected.iter().all(|e| e.staged);
        let all_index_covered = staged
            .iter()
            .all(|p| selected.iter().any(|e| e.staged && &e.path == p));
        let paths: Vec<String> = {
            let mut v: Vec<String> = selected.iter().map(|e| e.path.clone()).collect();
            v.sort();
            v.dedup();
            v
        };
        let opts = gitloom_core::service::CommitOptions {
            message,
            amend: self.commit.amend,
            signoff: self.commit.signoff,
            no_verify: false,
            author: self.commit.author.clone(),
            paths,
            // Commit the index as is when it holds exactly the selection; otherwise stage the
            // selected files and commit only them.
            stage_and_only: !(selected.is_empty() && finishing)
                && !(all_staged_selected && all_index_covered),
            gpg_sign: self.settings.sign_commits,
            pre_hook: self.settings.pre_commit_hook.clone(),
            post_hook: self.settings.post_commit_hook.clone(),
        };
        // No file selected means the commit only finishes the interrupted operation.
        self.commit.last_count = selected.len();
        self.commit.finishing = self.status.in_progress.filter(|_| selected.is_empty());
        let op = if and_push {
            Op::CommitAndPush
        } else {
            Op::Commit
        };
        self.run_op(op, move |svc, repo| svc.commit(&repo, &opts));
    }

    pub fn rollback(&mut self, entries: Vec<gitloom_core::model::ChangeEntry>) {
        if entries.is_empty() {
            self.notify(Notice::Warning, tr("Select files to rollback"), None);
            return;
        }
        let tracked: Vec<String> = entries
            .iter()
            .filter(|e| !e.untracked)
            .map(|e| e.path.clone())
            .collect();
        let untracked: Vec<String> = entries
            .iter()
            .filter(|e| e.untracked)
            .map(|e| e.path.clone())
            .collect();
        let n = entries.len();
        let mut message = trf(
            "Are you sure you want to rollback changes in {n} file(s)?",
            &[("n", &n.to_string())],
        );
        if !untracked.is_empty() {
            message.push_str("\n\n");
            message.push_str(&tr("Unversioned files will be deleted."));
        }
        let action: BoxAction = Box::new(move |app: &mut GitLoomApp| {
            app.run_op(Op::Rollback, move |svc, repo| {
                svc.rollback(&repo, &tracked, &untracked)
            });
        });
        self.confirm(tr("Rollback"), message, tr("Rollback"), true, action);
    }

    pub fn stage(&mut self, paths: Vec<String>) {
        self.run_op(Op::Add, move |svc, repo| svc.add(&repo, &paths));
    }

    pub fn unstage(&mut self, paths: Vec<String>) {
        self.run_op(Op::Unstage, move |svc, repo| svc.unstage(&repo, &paths));
    }

    pub fn undo_commit(&mut self) {
        self.run_op(Op::UndoCommit, |svc, repo| svc.reset(&repo, "HEAD~1", 0));
    }

    // ---- patches, ignore lists and changelists ------------------------------

    fn save_patch_dialog(&self, default_name: &str) -> Option<std::path::PathBuf> {
        rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter(tr("Patch files"), &["patch", "diff"])
            .save_file()
    }

    /// IDEA's "Create Patch...": the checked changes against HEAD go into a patch file.
    pub fn create_patch_working(&mut self) {
        let paths: Vec<String> = {
            let mut v: Vec<String> = self
                .commit
                .entries
                .iter()
                .filter(|e| self.is_checked(e) && !e.untracked)
                .map(|e| e.path.clone())
                .collect();
            v.sort();
            v.dedup();
            v
        };
        if paths.is_empty() {
            self.notify(
                Notice::Warning,
                tr("Select files to create a patch from"),
                None,
            );
            return;
        }
        let Some(file) = self.save_patch_dialog("changes.patch") else {
            return;
        };
        self.run_op(Op::Patch, move |svc, repo| {
            svc.create_patch(&repo, &paths, None, &file)
        });
    }

    /// A patch with the changes of one commit.
    pub fn create_patch_commit(&mut self, hash: &str, short: &str) {
        let Some(file) = self.save_patch_dialog(&format!("{short}.patch")) else {
            return;
        };
        let h = hash.to_string();
        self.run_op(Op::Patch, move |svc, repo| {
            svc.create_patch(&repo, &[], Some(&h), &file)
        });
    }

    pub fn apply_patch_dialog(&mut self) {
        let Some(file) = rfd::FileDialog::new()
            .add_filter(tr("Patch files"), &["patch", "diff"])
            .pick_file()
        else { return; };
        self.open_apply_patch_dialog(file);
    }

    pub fn apply_patch(&mut self, file: std::path::PathBuf, three_way: bool) {
        self.run_op(Op::ApplyPatch, move |svc, repo| svc.apply_patch(&repo, &file, three_way));
    }

    pub fn ignore_paths(&mut self, paths: Vec<String>, exclude: bool) {
        if paths.is_empty() {
            return;
        }
        self.run_op(Op::Ignore, move |svc, repo| {
            svc.ignore_paths(&repo, &paths, exclude)
        });
    }

    /// The changelist a path belongs to ("Default" unless moved).
    pub fn changelist_of(&self, path: &str) -> &str {
        self.commit
            .file_cl
            .get(path)
            .map(String::as_str)
            .unwrap_or("Default")
    }

    pub fn new_changelist_dialog(&mut self) {
        let action: crate::app::TextAction = Box::new(|app, value| {
            let name = value.trim().to_string();
            if name.is_empty() {
                return;
            }
            if !app.commit.changelists.iter().any(|c| c == &name) {
                app.commit.changelists.push(name.clone());
            app.save_settings();
            }
            app.commit.active_cl = Some(name);
        });
        self.dialogs.push(Dialog::Prompt {
            title: tr("New Changelist"),
            label: tr("Name:"),
            value: String::new(),
            ok: tr("Create"),
            action,
        });
    }

    pub fn rename_changelist_dialog(&mut self, old: &str) {
        if old == "Default" {
            return;
        }
        let old = old.to_string();
        let (prompt_value, in_action) = (old.clone(), old.clone());
        let action: crate::app::TextAction = Box::new(move |app, value| {
            let old = in_action;
            let new = value.trim().to_string();
            if new.is_empty() || new == old {
                return;
            }
            if app.commit.changelists.iter().any(|c| c == &new) {
                return;
            }
            for c in app.commit.changelists.iter_mut() {
                if *c == old {
                    *c = new.clone();
                }
            }
            for v in app.commit.file_cl.values_mut() {
                if *v == old {
                    *v = new.clone();
                }
            }
            if app.commit.active_cl.as_deref() == Some(old.as_str()) {
                app.commit.active_cl = Some(new);
            }
        });
        self.dialogs.push(Dialog::Prompt {
            title: tr("Rename Changelist"),
            label: tr("Name:"),
            value: prompt_value,
            ok: tr("Rename"),
            action,
        });
    }

    pub fn delete_changelist(&mut self, name: &str) {
        if name == "Default" {
            return;
        }
        self.commit.changelists.retain(|c| c != name);
        self.commit.file_cl.retain(|_, v| v != name);
        self.save_settings();
        if self.commit.active_cl.as_deref() == Some(name) {
            self.commit.active_cl = None;
        }
    }

    /// Moves files out of the active changelist (or into `list`); `None` means "Default".
    pub fn move_to_changelist(&mut self, paths: &[String], list: Option<&str>) {
        for p in paths {
            match list {
                Some(l) if l != "Default" => {
                    self.commit.file_cl.insert(p.clone(), l.to_string());
                }
                _ => {
                    self.commit.file_cl.remove(p);
                }
            }
        }
    }

    // ---- branches ---------------------------------------------------------

    pub fn checkout(&mut self, target: &str) {
        let target = target.to_string();
        self.run_op(Op::Checkout, move |svc, repo| svc.checkout(&repo, &target));
    }

    pub fn checkout_revision(&mut self, rev: &str) {
        let rev = rev.to_string();
        self.run_op(Op::Checkout, move |svc, repo| {
            svc.checkout_detached(&repo, &rev)
        });
    }

    pub fn new_branch_dialog(&mut self, from: Option<String>) {
        // Without a starting point the branch is cut from HEAD, like IDEA's "New Branch".
        let from = from.map(|f| {
            let short = f.len() == 40 && f.chars().all(|c| c.is_ascii_hexdigit());
            if short {
                f[..9].to_string()
            } else {
                f
            }
        });
        self.dialogs.push(Dialog::NewBranch {
            from: from.unwrap_or_default(),
            name: String::new(),
            checkout: true,
            error: None,
        });
    }

    pub fn create_branch(&mut self, name: &str, from: &str, switch: bool) -> Result<(), String> {
        if !valid_name(name) {
            return Err(tr("Invalid branch name"));
        }
        let (n, f) = (name.trim().to_string(), from.trim().to_string());
        self.run_op(Op::NewBranch, move |svc, repo| {
            svc.new_branch(
                &repo,
                &n,
                if f.is_empty() { None } else { Some(&f) },
                switch,
            )
        });
        Ok(())
    }

    pub fn delete_branch(&mut self, branch: gitloom_core::model::Branch) {
        let target = if branch.is_remote {
            branch.local_name().to_string()
        } else {
            branch.name.clone()
        };
        let key = if branch.is_remote {
            "Are you sure you want to delete the remote branch {name}?"
        } else {
            "Are you sure you want to delete the branch {name}?"
        };
        let message = trf(key, &[("name", &target)]);
        let action: BoxAction = Box::new(move |app: &mut GitLoomApp| {
            let b = branch.clone();
            app.run_op(Op::DeleteBranch, move |svc, repo| {
                svc.delete_branch(&repo, &b, true)
            });
        });
        self.confirm(tr("Delete"), message, tr("Delete"), true, action);
    }

    pub fn set_upstream(&mut self, branch: &str, upstream: &str) {
        let (b, u) = (branch.to_string(), upstream.to_string());
        self.run_op(Op::Checkout, move |svc, repo| svc.set_upstream(&repo, &b, &u));
    }

    pub fn checkout_with_rebase(&mut self, branch: &str) {
        let b = branch.to_string();
        self.run_op(Op::Rebase, move |svc, repo| svc.checkout_with_rebase(&repo, &b));
    }

    pub fn rename_branch(&mut self, old: &str, new: &str) -> Result<(), String> {
        if !valid_name(new) {
            return Err(tr("Invalid branch name"));
        }
        let (o, n) = (old.to_string(), new.trim().to_string());
        self.run_op(Op::RenameBranch, move |svc, repo| {
            svc.rename_branch(&repo, &o, &n)
        });
        Ok(())
    }

    /// IDEA's merge options dialog: no-ff, ff-only, squash, no-commit, custom message.
    pub fn merge_options_dialog(&mut self, branch: &str) {
        self.dialogs.push(Dialog::MergeOptions {
            branch: branch.to_string(),
            strategy: String::new(),
            strategy_option: String::new(),
            ff_only: false,
            no_ff: false,
            squash: false,
            no_commit: false,
            message: String::new(),
            error: None,
        });
    }

    pub fn merge_with_options(
        &mut self,
        branch: &str,
        ff_only: bool,
        no_ff: bool,
        squash: bool,
        no_commit: bool,
        message: &str,
        strategy: &str,
        strategy_option: &str,
    ) -> Result<(), String> {
        let b = branch.trim().to_string();
        if b.is_empty() { return Err(tr("Enter the branch to merge")); }
        let m = message.trim();
        let o = gitloom_core::service::MergeOptions {
            ff_only, no_ff, squash, no_commit,
            message: (!m.is_empty()).then(|| m.to_string()),
            strategy: (!strategy.trim().is_empty()).then(|| strategy.trim().to_string()),
            strategy_option: (!strategy_option.trim().is_empty()).then(|| strategy_option.trim().to_string()),
        };
        self.run_op(Op::Merge, move |svc, repo| svc.merge_with(&repo, &b, &o));
        Ok(())
    }

    pub fn merge(&mut self, branch: &str) {
        let b = branch.to_string();
        self.run_op(Op::Merge, move |svc, repo| svc.merge(&repo, &b));
    }

    pub fn rebase_onto(&mut self, onto: &str) {
        let o = onto.to_string();
        self.run_op(Op::Rebase, move |svc, repo| svc.rebase(&repo, Some(&o)));
    }

    pub fn cherry_pick(&mut self, hash: &str) {
        let h = hash.to_string();
        self.run_op(Op::CherryPick, move |svc, repo| {
            svc.cherry_pick(&repo, &h, false)
        });
    }

    pub fn revert(&mut self, hash: &str) {
        let h = hash.to_string();
        self.run_op(Op::Revert, move |svc, repo| svc.revert(&repo, &h));
    }

    pub fn reset_dialog(&mut self, hash: &str, subject: &str) {
        self.dialogs.push(Dialog::Reset {
            hash: hash.to_string(),
            subject: subject.to_string(),
            mode: 1,
        });
    }

    pub fn reset(&mut self, hash: &str, mode: u8) {
        let h = hash.to_string();
        self.run_op(Op::Reset, move |svc, repo| svc.reset(&repo, &h, mode));
    }

    // ---- tags -------------------------------------------------------------

    pub fn tag_dialog(&mut self, target: Option<String>) {
        let target = target.or_else(|| {
            self.log
                .selected
                .and_then(|i| self.log.commits.get(i).map(|c| c.hash.clone()))
        });
        self.dialogs.push(Dialog::Tag {
            target: target.unwrap_or_else(|| "HEAD".to_string()),
            name: String::new(),
            message: String::new(),
            force: false,
            error: None,
        });
    }

    pub fn create_tag(
        &mut self,
        name: &str,
        target: &str,
        message: &str,
        force: bool,
    ) -> Result<(), String> {
        if !valid_name(name) {
            return Err(tr("Invalid tag name"));
        }
        let (n, t, m) = (
            name.trim().to_string(),
            target.to_string(),
            message.to_string(),
        );
        self.run_op(Op::Tag, move |svc, repo| {
            svc.create_tag(&repo, &n, Some(&t), Some(&m), force)
        });
        Ok(())
    }

    pub fn delete_tag(&mut self, name: &str) {
        let message = trf(
            "Are you sure you want to delete the tag {name}?",
            &[("name", name)],
        );
        let n = name.to_string();
        let action: BoxAction = Box::new(move |app: &mut GitLoomApp| {
            app.run_op(Op::DeleteTag, move |svc, repo| svc.delete_tag(&repo, &n));
        });
        self.confirm(tr("Delete Tag"), message, tr("Delete"), true, action);
    }

    pub fn push_tag(&mut self, name: &str) {
        let (n, remote) = (name.to_string(), self.default_remote());
        self.run_op(Op::PushTag, move |svc, repo| {
            svc.push_tag(&repo, &n, &remote)
        });
    }

    /// Checks out a tag at its tagged commit, leaving HEAD detached.
    pub fn checkout_tag(&mut self, name: &str) {
        let n = name.to_string();
        self.run_op(Op::Checkout, move |svc, repo| svc.checkout_tag(&repo, &n));
    }

    // ---- sync -------------------------------------------------------------

    /// IDEA's Push dialog: every local branch with unpublished commits, pre-selected.
    pub fn open_push_dialog(&mut self) {
        let default_remote = self.default_remote();
        let branches: Vec<PushBranch> = self
            .branches
            .iter()
            .filter(|b| !b.is_remote)
            .map(|b| {
                let remote = b
                    .upstream
                    .as_deref()
                    .and_then(|u| u.split('/').next())
                    .filter(|r| self.remotes.iter().any(|x| x.name == *r))
                    .unwrap_or(&default_remote)
                    .to_string();
                let unpublished = b.ahead > 0 || b.upstream.is_none() || b.gone;
                PushBranch {
                    name: b.name.clone(),
                    remote,
                    upstream: b.upstream.clone(),
                    ahead: b.ahead,
                    behind: b.behind,
                    include: unpublished,
                    gone: b.gone,
                }
            })
            .collect();
        if branches.is_empty() {
            self.notify(Notice::Info, tr("There are no branches to push"), None);
            return;
        }
        self.dialogs.push(Dialog::Push {
            branches,
            force: false,
        });
    }

    pub fn push(&mut self, branches: Vec<PushBranch>, force: bool) {
        let mut groups: std::collections::BTreeMap<String, Vec<PushBranch>> = Default::default();
        for b in branches.into_iter().filter(|b| b.include) {
            groups.entry(b.remote.clone()).or_default().push(b);
        }
        if groups.is_empty() {
            self.notify(Notice::Warning, tr("Select branches to push"), None);
            return;
        }
        for (remote, list) in groups {
            let set_upstream = list.iter().any(|b| b.upstream.is_none() || b.gone);
            let names: Vec<String> = list.into_iter().map(|b| b.name).collect();
            self.run_op(Op::Push, move |svc, repo| {
                svc.push(&repo, &remote, &names, set_upstream, force)
            });
        }
    }

    pub fn push_current(&mut self, force: bool) {
        let Some(branch) = self.status.branch.clone() else {
            self.notify(
                Notice::Warning,
                tr("HEAD is detached, select the branches to push"),
                None,
            );
            self.open_push_dialog();
            return;
        };
        match self.status.upstream.clone() {
            Some(_) => self.run_op(Op::Push, move |svc, repo| svc.push_upstream(&repo, force)),
            None => {
                let remote = self.default_remote();
                self.run_op(Op::Push, move |svc, repo| {
                    svc.push(&repo, &remote, &[branch], true, force)
                });
            }
        }
    }

    /// Pushes the current branch of every open repository.
    pub fn push_all(&mut self) {
        self.each_session(|app| app.push_repository_current());
    }

    fn push_repository_current(&mut self) {
        if self.repo.is_none() {
            return;
        }
        if self.status.branch.is_some() {
            self.push_current(false);
        }
    }

    pub fn pull(&mut self) {
        if self.status.upstream.is_none() {
            self.notify(
                Notice::Warning,
                tr("The current branch has no upstream branch"),
                None,
            );
            return;
        }
        let rebase = self.settings.update_policy == gitloom_core::settings::UpdatePolicy::Rebase;
        self.run_op(Op::Pull, move |svc, repo| svc.pull(&repo, rebase));
    }

    /// IDEA's Fetch: every remote of every open repository.
    pub fn fetch(&mut self) {
        self.each_session(|app| app.fetch_repository());
    }

    pub fn fetch_repository(&mut self) {
        self.run_op(Op::Fetch, |svc, repo| svc.fetch(&repo, true, true));
    }

    /// IDEA's "Update Project": fetch, then bring every open repository up to date.
    pub fn update_project(&mut self) {
        self.each_session(|app| app.update_repository());
    }

    fn update_repository(&mut self) {
        if self.status.in_progress.is_some() {
            self.notify(
                Notice::Warning,
                tr("Cannot update while a merge or rebase is in progress"),
                None,
            );
            return;
        }
        self.update_after_fetch = true;
        self.run_op(Op::Fetch, |svc, repo| svc.fetch(&repo, true, true));
    }

    pub fn merge_choice(&mut self, upstream: &str, rebase: bool) {
        let up = upstream.to_string();
        if rebase {
            self.run_op(Op::Update, move |svc, repo| svc.rebase(&repo, Some(&up)));
        } else {
            self.run_op(Op::Update, move |svc, repo| svc.merge(&repo, &up));
        }
    }

    // ---- stashes ----------------------------------------------------------

    /// Creates a patch-like shelveset (does not clean the working tree).
    pub fn shelve(&mut self, message: &str) {
        let m = message.to_string();
        self.run_op(Op::Stash, move |svc, repo| {
            match svc.shelve(&repo, &m)? {
                Some(_) => Ok(gitloom_core::model::CommandOutput::default()),
                None => Ok(gitloom_core::model::CommandOutput::default()),
            }
        });
    }

    pub fn unshelve(&mut self, index: usize) {
        self.run_op(Op::UnstashApply, move |svc, repo| svc.unshelve(&repo, index));
    }

    pub fn stash_dialog(&mut self) {
        let selected_only = !self.commit.selected.is_empty();
        self.dialogs.push(Dialog::Stash {
            message: String::new(),
            untracked: false,
            keep_index: false,
            selected_only,
        });
    }

    pub fn stash_push(&mut self, message: &str, untracked: bool, keep_index: bool, selected_only: bool) {
        let m = message.to_string();
        let paths: Vec<String> = if selected_only {
            self.commit.selected.iter().map(|e| e.path.clone()).collect()
        } else {
            Vec::new()
        };
        self.run_op(Op::Stash, move |svc, repo| {
            svc.stash_push(&repo, Some(&m), untracked, keep_index, &paths)
        });
    }

    pub fn stash_apply(&mut self, index: usize, pop: bool) {
        let op = if pop {
            Op::UnstashPop
        } else {
            Op::UnstashApply
        };
        self.run_op(op, move |svc, repo| svc.stash_apply(&repo, index, pop));
    }

    pub fn stash_drop(&mut self, index: usize) {
        let message = trf(
            "Are you sure you want to drop {name}?",
            &[("name", &format!("stash@{{{}}}", index))],
        );
        let action: BoxAction = Box::new(move |app: &mut GitLoomApp| {
            app.run_op(Op::DropStash, move |svc, repo| svc.stash_drop(&repo, index));
        });
        self.confirm(tr("Drop Stash"), message, tr("Drop"), true, action);
    }

    pub fn stash_clear(&mut self) {
        let action: BoxAction = Box::new(|app: &mut GitLoomApp| {
            app.run_op(Op::DropStash, |svc, repo| svc.stash_clear(&repo));
        });
        let n = self.stashes.len();
        self.confirm(
            tr("Clear Stashes"),
            trf(
                "Are you sure you want to drop all {n} stashes?",
                &[("n", &n.to_string())],
            ),
            tr("Clear"),
            true,
            action,
        );
    }

    /// Shows what a stash changed in the diff window.
    pub fn open_stash_diff(&mut self, index: usize) {
        use gitloom_core::model::{DiffRequest, DiffSpec};
        use gitloom_core::service::EMPTY_TREE;
        let Some(stash) = self.stashes.iter().find(|s| s.index == index) else {
            return;
        };
        let spec = stash.spec();
        let Some(files) = self.stash_files.get(&index).cloned() else {
            self.stash_view = Some(index);
            self.open_stash_files(index);
            return;
        };
        let targets: Vec<crate::app::DiffTarget> = files
            .into_iter()
            .map(|f| {
                // Files that were unversioned live in the stash's third parent.
                let (a, b) = if f.status == 'A' {
                    (EMPTY_TREE.to_string(), format!("{spec}^3"))
                } else {
                    (format!("{spec}^1"), spec.clone())
                };
                DiffTarget {
                    name: f.path.clone(),
                    status: f.status,
                    req: DiffRequest::new(DiffSpec::Revisions {
                        a,
                        b,
                        path: f.path,
                        old_path: f.old_path,
                        status: f.status,
                    }),
                }
            })
            .collect();
        if targets.is_empty() {
            self.notify(Notice::Info, tr("There are no differences"), None);
            return;
        }
        let title = trf("Stash {name}", &[("name", stash.short_hash())]);
        self.open_diff_window(title, format!("{spec}^1"), spec, targets, 0);
    }

    pub fn stash_branch(&mut self, index: usize, name: &str) -> Result<(), String> {
        if !valid_name(name) {
            return Err(tr("Invalid branch name"));
        }
        let n = name.trim().to_string();
        self.run_op(Op::NewBranch, move |svc, repo| {
            svc.stash_branch(&repo, index, &n)
        });
        Ok(())
    }

    // ---- remotes and work trees -------------------------------------------

    pub fn remote_saved(
        &mut self,
        original: Option<&str>,
        name: &str,
        url: &str,
        push_url: &str,
        separate_push: bool,
    ) -> Result<(), String> {
        let (n, u) = (name.trim().to_string(), url.trim().to_string());
        if n.is_empty() || u.is_empty() {
            return Err(tr("Name and URL are required"));
        }
        let p = if separate_push {
            push_url.trim().to_string()
        } else {
            String::new()
        };
        match original {
            Some(old) if old != name => {
                // git has no "rename url" shortcut: rename, then set the URLs.
                let o = old.to_string();
                self.run_op(Op::Remote, move |svc, repo| {
                    svc.run(
                        &repo,
                        &[
                            "remote".to_string(),
                            "rename".to_string(),
                            o.clone(),
                            n.clone(),
                        ],
                    )?;
                    svc.remote_set_url(&repo, &n, &u, Some(&p))
                });
            }
            Some(_) => self.run_op(Op::Remote, move |svc, repo| {
                svc.remote_set_url(&repo, &n, &u, Some(&p))
            }),
            None => self.run_op(Op::Remote, move |svc, repo| {
                svc.remote_add(&repo, &n, &u)?;
                svc.remote_set_url(&repo, &n, &u, Some(&p))
            }),
        }
        Ok(())
    }

    pub fn open_remote_refspecs(&mut self, name: &str) {
        self.dialogs.push(Dialog::RemoteRefspecs { name: name.to_string(), fetch: String::new(), push: String::new(), error: None });
    }

    pub fn save_remote_refspecs(&mut self, name: &str, fetch: &str, push: &str) -> Result<(), String> {
        let (n, f, p) = (name.to_string(), fetch.to_string(), push.to_string());
        self.run_op(Op::Remote, move |svc, repo| svc.remote_refspecs(&repo, &n, Some(&f), Some(&p)));
        Ok(())
    }

    pub fn remote_remove(&mut self, name: &str) {
        let message = trf(
            "Are you sure you want to remove the remote {name}?",
            &[("name", name)],
        );
        let n = name.to_string();
        let action: BoxAction = Box::new(move |app: &mut GitLoomApp| {
            app.run_op(Op::Remote, move |svc, repo| svc.remote_remove(&repo, &n));
        });
        self.confirm(tr("Remove Remote"), message, tr("Remove"), true, action);
    }

    pub fn remote_fetch(&mut self, name: &str) {
        let n = name.to_string();
        self.run_op(Op::Fetch, move |svc, repo| svc.remote_fetch(&repo, &n));
    }

    pub fn worktree_add(
        &mut self,
        dir: &str,
        branch: &str,
        new_branch: bool,
        base: &str,
    ) -> Result<(), String> {
        let d = dir.trim().to_string();
        if d.is_empty() {
            return Err(tr("Directory is required"));
        }
        if new_branch && !valid_name(branch) {
            return Err(tr("Invalid branch name"));
        }
        let (b, base) = (branch.trim().to_string(), base.trim().to_string());
        self.run_op(Op::Worktree, move |svc, repo| {
            svc.worktree_add(
                &repo,
                &d,
                if new_branch { Some(&b) } else { None },
                if new_branch { None } else { Some(&b) },
                if base.is_empty() { None } else { Some(&base) },
            )
        });
        Ok(())
    }

    pub fn worktree_remove(&mut self, path: &str) {
        let message = trf(
            "Are you sure you want to remove the worktree {path}?",
            &[("path", path)],
        );
        let p = path.to_string();
        let action: BoxAction = Box::new(move |app: &mut GitLoomApp| {
            app.run_op(Op::Worktree, move |svc, repo| {
                svc.worktree_remove(&repo, &p, true)
            });
        });
        self.confirm(tr("Remove Worktree"), message, tr("Remove"), true, action);
    }

    pub fn worktree_prune(&mut self) {
        self.run_op(Op::Worktree, |svc, repo| svc.worktree_prune(&repo));
    }

    pub fn worktree_lock(&mut self, path: &str, reason: Option<String>) {
        let p = path.to_string();
        self.run_op(Op::Worktree, move |svc, repo| svc.worktree_lock(&repo, &p, reason.as_deref()));
    }

    pub fn worktree_unlock(&mut self, path: &str) {
        let p = path.to_string();
        self.run_op(Op::Worktree, move |svc, repo| svc.worktree_unlock(&repo, &p));
    }

    pub fn worktree_move(&mut self, path: &str, new_path: String) {
        let p = path.to_string();
        self.run_op(Op::Worktree, move |svc, repo| svc.worktree_move(&repo, &p, &new_path));
    }

    pub fn worktree_repair(&mut self, path: &str) {
        let p = path.to_string();
        self.run_op(Op::Worktree, move |svc, repo| svc.worktree_repair(&repo, &p));
    }

    // ---- in-progress operations and conflicts -----------------------------

    pub fn progress(&mut self, action: Progress) {
        let Some(kind) = self.status.in_progress else {
            return;
        };
        self.run_op(Op::Progress, move |svc, repo| {
            svc.progress(&repo, kind, action)
        });
    }

    /// During a rebase git's "ours" is the branch being rebased onto, which IDEA calls "theirs".
    fn git_side(&self, side: gitloom_core::model::Side) -> gitloom_core::model::Side {
        use gitloom_core::model::{InProgress, Side};
        if self.status.in_progress == Some(InProgress::Rebase) {
            match side {
                Side::Ours => Side::Theirs,
                Side::Theirs => Side::Ours,
            }
        } else {
            side
        }
    }

    pub fn resolve(&mut self, paths: Vec<String>, side: gitloom_core::model::Side) {
        let side = self.git_side(side);
        self.run_op(Op::Resolve, move |svc, repo| {
            let mut last = Default::default();
            for p in &paths {
                last = svc.resolve(&repo, p, side)?;
            }
            Ok(last)
        });
    }

    /// Keeps both sides of every selected conflict, in ours-then-theirs order.
    pub fn resolve_both(&mut self, paths: Vec<String>) {
        self.run_op(Op::Resolve, move |svc, repo| {
            let mut last = Default::default();
            for p in &paths { last = svc.resolve_both(&repo, p)?; }
            Ok(last)
        });
    }

    pub fn resolve_merged(&mut self, path: &str, text: &str) {
        let (p, bytes) = (path.to_string(), text.as_bytes().to_vec());
        self.run_op(Op::Resolve, move |svc, repo| {
            svc.resolve_with(&repo, &p, &bytes)
        });
    }

    /// Text merge needs both sides in the index; the editor itself reports when it cannot.
    pub fn can_merge_text(&self, _path: &str) -> Result<(), String> {
        Ok(())
    }

    pub fn open_conflicts(&mut self) {
        let conflicts = self.status.conflicts();
        if conflicts.is_empty() {
            self.notify(Notice::Info, tr("There are no conflicts"), None);
            return;
        }
        if self.in_background() {
            self.attention(Notice::Warning, tr("Merge conflicts"), Attention::Conflicts);
            return;
        }
        if !self
            .dialogs
            .iter()
            .any(|d| matches!(d, Dialog::Conflicts { .. }))
        {
            let selected = conflicts.iter().cloned().collect();
            self.dialogs.push(Dialog::Conflicts {
                files: conflicts,
                selected,
                error: None,
            });
        }
    }

    /// Something needs a decision in a repository that is not being shown: tell the user, and
    /// show it when asked for.
    pub fn attention(&mut self, kind: Notice, text: String, what: Attention) {
        let sid = self.routing;
        self.notify(
            kind,
            text,
            Some((
                tr("View"),
                Box::new(move |app: &mut GitLoomApp| {
                    if let Some(i) = app.session_index(sid) {
                        app.activate(i);
                    } else if let Some(h) = app.hidden_session_index(sid) {
                        let mut session = app.hidden_sessions.remove(h);
                        session.hidden = false;
                        app.sessions.push(session);
                        let i = app.sessions.len() - 1;
                        app.activate(i);
                    }
                    match what {
                        Attention::Conflicts => app.open_conflicts(),
                        Attention::MergeChoice(upstream) => {
                            app.dialogs.push(Dialog::MergeChoice { upstream })
                        }
                        Attention::Push => app.open_push_dialog(),
                    }
                }),
            )),
        );
    }

    // ---- dialogs and notifications ----------------------------------------

    pub fn confirm(
        &mut self,
        title: String,
        message: String,
        ok: String,
        danger: bool,
        action: BoxAction,
    ) {
        self.dialogs.push(Dialog::Confirm {
            title,
            message,
            ok,
            danger,
            action,
        });
    }

    pub fn show_error(&mut self, title: String, message: String) {
        self.dialogs.push(Dialog::Error { title, message });
    }

    pub fn notify(&mut self, kind: Notice, text: String, action: Option<(String, BoxAction)>) {
        self.notifications.retain(|n| n.text != text);
        self.notifications.push(crate::app::Notification {
            kind,
            text,
            action,
            created: self.time,
        });
    }

    // ---- desktop integration ----------------------------------------------

    /// Opens the system dialog to choose a folder. Blocks until it closes, like IDEA's dialog.
    pub fn pick_folder(&self) -> Option<std::path::PathBuf> {
        rfd::FileDialog::new().pick_folder()
    }

    /// Shows the file in the system file manager.
    pub fn reveal(&self, path: &str) {
        let Some(repo) = self.repo() else { return; };
        let full = repo.root.join(path);
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("explorer")
                .arg(format!("/select,{}", full.display()))
                .spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open")
                .args(["-R", &full.display().to_string()])
                .spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let _ = std::process::Command::new("xdg-open")
                .arg(full.parent().unwrap_or(std::path::Path::new(".")))
                .spawn();
        }
    }

    pub fn copy_text(&self, ctx: &Context, text: &str) {
        ctx.copy_text(text.to_string());
    }

    pub fn select_tool(&mut self, ctx: &Context, tab: ToolTab) {
        self.tab = tab;
        if tab == ToolTab::Log && self.log.commits.is_empty() && !self.log.loading {
            self.reload_log();
        }
        ctx.request_repaint();
    }

    /// Opens IDEA's Find Action dialog (Ctrl+Shift+A).
    pub fn open_find_action(&mut self) {
        self.dialogs.push(Dialog::FindAction { query: String::new() });
    }

    /// Runs a command selected in Find Action by its stable id.
    pub fn run_command(&mut self, id: &str) {
        match id {
            "commit" => self.do_commit(false),
            "commit_push" => self.do_commit(true),
            "push" => self.push_current(false),
            "pull" => self.pull(),
            "fetch" => self.fetch(),
            "update" => self.update_project(),
            "refresh" => self.refresh(true),
            "commit_tab" => self.tab = ToolTab::Commit,
            "log_tab" => self.select_tool(&self.ctx.clone(), ToolTab::Log),
            "worktree_tab" => self.tab = ToolTab::Worktree,
            "console_tab" => self.tab = ToolTab::Console,
            "stash" => self.stash_dialog(),
            "tags" => self.windows.tags = true,
            "remotes" => self.windows.remotes = true,
            "submodules" => self.open_submodules(),
            "pr" => self.open_pull_requests(),
            "pr_create" => self.pull_request_dialog(),
            "worktrees" => self.tab = ToolTab::Worktree,
            "resolve" => self.open_conflicts(),
            "rollback" => { let e = self.commit.selected.clone(); self.rollback(e); }
            "patch" => self.create_patch_working(),
            "apply_patch" => self.apply_patch_dialog(),
            "find" => self.open_find_action(),
            "hook_pre" => self.run_hook("pre"),
            "hook_post" => self.run_hook("post"),
            "ops" => self.ops_popup = true,
            other => {
                if let Some(name) = other.strip_prefix("custom_action:") {
                    self.run_custom_action(name);
                }
            }
        }
    }

    // ---- keyboard ---------------------------------------------------------

    /// Parses a binding string like "Ctrl+Shift+K" into (Key, ctrl, shift, alt).
    fn parse_binding(binding: &str) -> Option<(Key, bool, bool, bool)> {
        let parts: Vec<&str> = binding.split('+').map(str::trim).collect();
        let name = parts.last()?.to_lowercase();
        let key = match name.as_str() {
            "a" => Key::A, "b" => Key::B, "c" => Key::C, "d" => Key::D, "e" => Key::E,
            "f" => Key::F, "g" => Key::G, "h" => Key::H, "i" => Key::I, "j" => Key::J,
            "k" => Key::K, "l" => Key::L, "m" => Key::M, "n" => Key::N, "o" => Key::O,
            "p" => Key::P, "q" => Key::Q, "r" => Key::R, "s" => Key::S, "t" => Key::T,
            "u" => Key::U, "v" => Key::V, "w" => Key::W, "x" => Key::X, "y" => Key::Y,
            "z" => Key::Z, "enter" => Key::Enter, "escape" => Key::Escape, "space" => Key::Space,
            "f1" => Key::F1, "f2" => Key::F2, "f3" => Key::F3, "f4" => Key::F4,
            "f5" => Key::F5, "f6" => Key::F6, "f7" => Key::F7, "f8" => Key::F8,
            "f9" => Key::F9, "f10" => Key::F10, "f11" => Key::F11, "f12" => Key::F12,
            "backtick" => Key::Backtick, "tab" => Key::Tab,
            _ => return None,
        };
        Some((
            key,
            parts.iter().any(|p| p.eq_ignore_ascii_case("ctrl") || p.eq_ignore_ascii_case("cmd")),
            parts.iter().any(|p| p.eq_ignore_ascii_case("shift")),
            parts.iter().any(|p| p.eq_ignore_ascii_case("alt")),
        ))
    }

    /// Returns true if the user just pressed the configured binding for `action`.
    fn keymap_hit(&self, i: &egui::InputState, action: &str) -> bool {
        let Some(binding) = self.settings.keymap.get(action) else { return false; };
        let Some((key, ctrl, shift, alt)) = Self::parse_binding(binding) else { return false; };
        let m = i.modifiers;
        i.key_pressed(key)
            && (m.ctrl || m.command) == ctrl
            && m.shift == shift
            && m.alt == alt
    }

    pub fn handle_input(&mut self, ctx: &Context) {
        use egui::Modifiers;
        let mut commit = false;
        let mut commit_now = false;
        let mut push = false;
        let mut update = false;
        let mut tab = None;
        let mut rollback = false;
        let mut diff = false;
        let mut ops = false;
        let mut refresh = false;
        let mut escape = false;
        let mut find = false;
        let mut commit_push_hit = false;
        ctx.input(|i| {
            let m: Modifiers = i.modifiers;
            let ctrl = m.ctrl || m.command;
            let key = |k: Key| i.key_pressed(k);
            // Defaults; keymap overrides are applied after the closure.
            commit = key(Key::K) && ctrl && !m.shift;
            commit_now = key(Key::Enter) && ctrl && self.tab == ToolTab::Commit;
            push = key(Key::K) && ctrl && m.shift;
            update = key(Key::T) && ctrl && !m.shift && !m.alt;
            rollback = key(Key::Z) && ctrl && m.alt;
            diff = key(Key::D) && ctrl && !m.shift;
            ops = key(Key::Backtick) && m.alt;
            refresh = (key(Key::Y) && ctrl && m.alt) || key(Key::F5);
            escape = key(Key::Escape);
            find = key(Key::A) && ctrl && m.shift;
            if m.alt && !ctrl {
                if key(Key::Num0) {
                    tab = Some(ToolTab::Commit);
                }
                if key(Key::Num9) {
                    tab = Some(ToolTab::Log);
                }
            }
        });
        // Apply persisted keymap: for each action with a custom binding, suppress the default
        // and fire only when the configured combination is pressed.
        let bound = |name: &str| ctx.input(|i| self.keymap_hit(i, name));
        let mut fetch_hit = false;
        let mut pull_hit = false;
        if self.settings.keymap.contains_key("commit") { commit = bound("commit"); }
        if self.settings.keymap.contains_key("push") { push = bound("push"); }
        if self.settings.keymap.contains_key("pull") && bound("pull") { pull_hit = true; }
        if self.settings.keymap.contains_key("fetch") && bound("fetch") { fetch_hit = true; }
        if self.settings.keymap.contains_key("update") { update = bound("update"); }
        if self.settings.keymap.contains_key("find") { find = bound("find"); }
        if self.settings.keymap.contains_key("rollback") { rollback = bound("rollback"); }
        if self.settings.keymap.contains_key("diff") { diff = bound("diff"); }
        if self.settings.keymap.contains_key("refresh") { refresh = bound("refresh"); }
        if self.settings.keymap.contains_key("commit_push") && bound("commit_push") { commit_push_hit = true; }
        if let Some(tab) = tab {
            self.select_tool(ctx, tab);
        }
        if self.repo.is_none() {
            return;
        }
        if fetch_hit { self.fetch(); }
        if pull_hit { self.pull(); }
        if find {
            self.open_find_action();
        }
        if escape {
            if self.branches_popup || self.ops_popup {
                self.branches_popup = false;
                self.ops_popup = false;
            } else if !self.dialogs.is_empty()
                && !self
                    .dialogs
                    .iter()
                    .any(|d| matches!(d, Dialog::Clone { running: true, .. }))
            {
                self.dialogs.pop();
            }
            ctx.request_repaint();
        }
        if refresh {
            self.refresh(true);
        }
        if ops {
            self.ops_anchor = ctx.input(|i| i.screen_rect()).left_top() + egui::vec2(60.0, 34.0);
            self.ops_popup = true;
        }
        if commit {
            crate::ui::commit::focus_commit(self, ctx);
        }
        if commit_now {
            self.do_commit(false);
        }
        if commit_push_hit {
            self.do_commit(true);
        }
        if push {
            self.open_push_dialog();
        }
        if update {
            self.update_project();
        }
        if rollback {
            let entries = if self.tab == ToolTab::Commit {
                self.commit.selected.clone()
            } else {
                Vec::new()
            };
            self.rollback(entries);
        }
        if diff {
            if let Some(c) = self
                .log
                .selected
                .and_then(|i| self.log.commits.get(i).cloned())
            {
                self.open_commit_diff(&c);
            }
        }
    }
}
