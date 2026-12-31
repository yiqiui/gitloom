//! End-to-end checks against a real git executable.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use gitloom_core::diff;
use gitloom_core::graph;
use gitloom_core::model::*;
use gitloom_core::service::{
    ChangeAction, CommitOptions, GitCliService, LogQuery, Progress, RebaseAction, RebaseStep,
    RepoService, SubmoduleUpdateOptions, submodule_update_args,
};

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .expect("git runs")
}

fn must(dir: &Path, args: &[&str]) {
    let out = git(dir, args);
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

fn commit_result(dir: &Path, message: &str, date: u32) -> std::io::Result<()> {
    let d = format!("{date} +0000");
    let out = Command::new("git")
        .args(["commit", "-q", "-m", message])
        .current_dir(dir)
        .env("GIT_AUTHOR_DATE", &d)
        .env("GIT_COMMITTER_DATE", &d)
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(String::from_utf8_lossy(&out.stderr).to_string()))
    }
}

fn commit(dir: &Path, message: &str, date: u32) {
    commit_result(dir, message, date).expect("commit succeeds");
}

fn git_run(dir: &Path, args: &[&str]) -> std::io::Result<()> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(String::from_utf8_lossy(&out.stderr).to_string()))
    }
}

/// Create a fresh repository with one committed file, ready for the tests.
/// Uses a unique directory under `target/test-tmp` because Git for Windows
/// writes read-only object files that make stale directories undeletable.
fn temp_repo(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-tmp");
    for attempt in 0..32u128 {
        let suffix = format!("{pid}-{name}-{nanos}-{attempt}");
        let dir = base.join(format!("gitloom-it-{suffix}"));
        if fs::create_dir_all(dir.join("src")).is_err() {
            continue;
        }
        if let Err(e) = init_repo(&dir) {
            eprintln!("init failed in {}: {e}", dir.display());
            let _ = fs::remove_dir_all(&dir);
            continue;
        }
        return dir;
    }
    panic!("could not create a temporary repository directory");
}

/// Initialize the repository and create the initial commit the tests rely on.
fn init_repo(dir: &Path) -> std::io::Result<()> {
    git_run(dir, &["init", "-q", "--initial-branch=main"])?;
    git_run(dir, &["config", "user.email", "tester@example.com"])?;
    git_run(dir, &["config", "user.name", "Tester"])?;
    git_run(dir, &["config", "commit.gpgsign", "false"])?;
    // Git for Windows defaults to autocrlf; the tests compare exact bytes.
    git_run(dir, &["config", "core.autocrlf", "false"])?;
    fs::write(dir.join("src/a.txt"), "one\ntwo\nthree\n")?;
    git_run(dir, &["add", "."])?;
    commit_result(dir, "first", 1_700_000_000)
}

fn open(dir: &Path) -> Repo {
    GitCliService::new("git").open(dir).expect("repository is discovered")
}

#[test]
fn status_lists_staged_unstaged_and_untracked() {
    let dir = temp_repo("status");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    fs::write(dir.join("src/a.txt"), "one\nTWO\nthree\n").unwrap();
    fs::write(dir.join("src/new.txt"), "new\n").unwrap();
    let st = svc.status(&r).unwrap();
    assert_eq!(st.branch.as_deref(), Some("main"));
    let entries = change_entries(&st);
    assert_eq!(entries.len(), 2);
    assert!(!entries[0].staged && !entries[0].untracked);
    assert!(entries[1].untracked);
    let new = svc.file_diff(&r, &DiffRequest::new(DiffSpec::Untracked { path: "src/new.txt".into() })).unwrap();
    assert_eq!(new.hunks[0].lines.len(), 1);
    let work = svc.file_diff(&r, &DiffRequest::new(DiffSpec::Work { path: "src/a.txt".into(), staged: false })).unwrap();
    assert_eq!(work.hunks.len(), 1);
    // context, the changed pair, context
    assert_eq!(diff::side_by_side(&work.hunks).len(), 3);
}

#[test]
fn oversized_worktree_and_tracked_diffs_are_capped() {
    let dir = temp_repo("oversized-diff");
    let svc = GitCliService::new("git");
    let repo = open(&dir);

    let untracked = dir.join("src/new-large.txt");
    fs::write(&untracked, vec![b'a'; diff::MAX_DIFF_BYTES + 1]).unwrap();
    let spec = DiffSpec::Untracked {
        path: "src/new-large.txt".into(),
    };
    let shown = svc
        .file_diff(&repo, &DiffRequest::new(spec))
        .expect("large untracked files are reported as too large");
    assert!(shown.too_large);
    assert!(shown.hunks.is_empty());
    fs::remove_file(&untracked).unwrap();

    // A tracked change producing more than MAX_DIFF_BYTES of `git diff`
    // output must be stopped while git is still writing, not materialized
    // and parsed only to be discarded.
    let tracked = dir.join("src/a.txt");
    fs::write(&tracked, vec![b'b'; diff::MAX_DIFF_BYTES + 1]).unwrap();
    let spec = DiffSpec::Work {
        path: "src/a.txt".into(),
        staged: false,
    };
    let shown = svc
        .file_diff(&repo, &DiffRequest::new(spec))
        .expect("oversized tracked diffs are reported, not errored");
    assert!(shown.too_large);
    assert!(shown.hunks.is_empty());
}

#[test]
fn commit_selected_files_then_amend() {
    let dir = temp_repo("commit");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    fs::write(dir.join("src/a.txt"), "changed\n").unwrap();
    fs::write(dir.join("src/b.txt"), "b\n").unwrap();
    must(&dir, &["add", "src/b.txt"]);
    let only = CommitOptions { message: "second".into(), paths: vec!["src/a.txt".into()], stage_and_only: true, ..Default::default() };
    svc.commit(&r, &only).unwrap();
    let st = svc.status(&r).unwrap();
    assert_eq!(st.staged_paths(), vec!["src/b.txt"]);
    let log = svc.log(&r, &LogQuery::new(&["HEAD"], 10)).unwrap();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].subject, "second");
    let index: HashMap<_, _> = log.iter().enumerate().map(|(i, c)| (c.hash.as_str(), i)).collect();
    assert_eq!(graph::build_graph(&log, &index).len(), 2);
    let files = svc.commit_files(&r, &log[0].hash).unwrap();
    assert_eq!((files[0].status, files[0].path.as_str()), ('M', "src/a.txt"));
    // Amending without paths commits the whole index, so b.txt joins the commit.
    svc.commit(&r, &CommitOptions { message: "second amended".into(), amend: true, ..Default::default() }).unwrap();
    let log = svc.log(&r, &LogQuery::new(&["HEAD"], 10)).unwrap();
    assert_eq!((log.len(), log[0].subject.as_str()), (2, "second amended"));
    assert_eq!(svc.commit_files(&r, &log[0].hash).unwrap().len(), 2);
    assert!(!svc.status(&r).unwrap().has_changes());
    assert_eq!(svc.head_commit(&r).unwrap().unwrap().subject, "second amended");
}

#[test]
fn rollback_restores_and_removes() {
    let dir = temp_repo("rollback");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    fs::write(dir.join("src/a.txt"), "x\n").unwrap();
    fs::write(dir.join("src/gone.txt"), "x\n").unwrap();
    svc.rollback(&r, &["src/a.txt".into()], &["src/gone.txt".into()]).unwrap();
    assert!(!dir.join("src/gone.txt").exists());
    assert_eq!(fs::read_to_string(dir.join("src/a.txt")).unwrap(), "one\ntwo\nthree\n");
    assert!(!svc.status(&r).unwrap().has_changes());
}

#[test]
fn branches_tags_and_stashes() {
    let dir = temp_repo("refs");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    svc.new_branch(&r, "feature", None, true).unwrap();
    fs::write(dir.join("src/a.txt"), "feature\n").unwrap();
    must(&dir, &["commit", "-qam", "feature work"]);
    svc.create_tag(&r, "v1", None, Some("release"), false).unwrap();
    fs::write(dir.join("src/a.txt"), "wip\n").unwrap();
    svc.stash_push(&r, Some("wip stash"), false, false, &[]).unwrap();
    let info = svc.branches(&r).unwrap();
    assert_eq!(info.branches.len(), 2);
    assert!(info.branches.iter().find(|b| b.name == "feature").unwrap().current);
    let tags = svc.tags(&r).unwrap();
    assert_eq!((tags[0].name.as_str(), tags[0].annotated), ("v1", true));
    assert_eq!(tags[0].commit.len(), 40);
    let stashes = svc.stashes(&r).unwrap();
    assert_eq!(stashes.len(), 1);
    assert!(stashes[0].message.contains("wip stash"));
    assert_eq!(svc.stash_files(&r, &stashes[0]).unwrap()[0].path, "src/a.txt");
    svc.stash_apply(&r, 0, true).unwrap();
    assert_eq!(fs::read_to_string(dir.join("src/a.txt")).unwrap(), "wip\n");
    assert!(svc.stashes(&r).unwrap().is_empty());
    svc.rollback(&r, &["src/a.txt".into()], &[]).unwrap();
    svc.checkout(&r, "main").unwrap();
    let feature = svc.branches(&r).unwrap().branches.into_iter().find(|b| b.name == "feature").unwrap();
    // feature is not merged into main, so deleting it needs the force flag.
    svc.delete_branch(&r, &feature, true).unwrap();
    assert_eq!(svc.branches(&r).unwrap().branches.len(), 1);
    svc.delete_tag(&r, "v1").unwrap();
    assert!(svc.tags(&r).unwrap().is_empty());
    assert_eq!(svc.remotes(&r).unwrap().len(), 0);
    assert_eq!(svc.rev_parse(&r, "HEAD").unwrap().len(), 40);
    assert!(svc.rev_parse(&r, "no-such-rev").is_err());
}

#[test]
fn checkout_remote_and_manage_upstream() {
    let origin = temp_repo("branch-tracking-origin");
    let (svc, origin_repo) = (GitCliService::new("git"), open(&origin));
    svc.new_branch(&origin_repo, "feature", None, true).unwrap();
    fs::write(origin.join("src/a.txt"), "feature\n").unwrap();
    must(&origin, &["commit", "-qam", "feature work"]);
    svc.checkout(&origin_repo, "main").unwrap();

    let clone_parent = temp_repo("branch-tracking-clone");
    let local = clone_parent.join("work");
    let origin_arg = origin.to_string_lossy().into_owned();
    let local_arg = local.to_string_lossy().into_owned();
    let cloned = git(&clone_parent, &["clone", "-q", &origin_arg, &local_arg]);
    assert!(
        cloned.status.success(),
        "clone failed: {}",
        String::from_utf8_lossy(&cloned.stderr)
    );

    let (svc, repo) = (GitCliService::new("git"), open(&local));
    let remote = svc
        .branches(&repo)
        .unwrap()
        .branches
        .into_iter()
        .find(|b| b.name == "origin/feature")
        .expect("remote branch is listed");
    assert!(remote.is_remote);

    svc.checkout_remote(&repo, &remote).unwrap();
    let info = svc.branches(&repo).unwrap();
    let feature = info
        .branches
        .iter()
        .find(|b| !b.is_remote && b.name == "feature")
        .expect("tracking branch was created");
    assert!(feature.current);
    assert_eq!(feature.upstream.as_deref(), Some("origin/feature"));

    // A second checkout must reuse the existing local branch rather than fail
    // with "a branch named feature already exists".
    svc.checkout(&repo, "main").unwrap();
    svc.checkout_remote(&repo, &remote).unwrap();
    let info = svc.branches(&repo).unwrap();
    assert_eq!(info.branches.iter().filter(|b| b.name == "feature").count(), 1);

    svc.rename_branch(&repo, "feature", "feature-renamed").unwrap();
    svc.set_upstream(&repo, "feature-renamed", "origin/main").unwrap();
    let info = svc.branches(&repo).unwrap();
    assert!(!info.branches.iter().any(|b| b.name == "feature"));
    let renamed = info
        .branches
        .iter()
        .find(|b| b.name == "feature-renamed")
        .expect("renamed branch is listed");
    assert!(renamed.current);
    assert_eq!(renamed.upstream.as_deref(), Some("origin/main"));
}

#[test]
fn blame_and_history_follow_renames() {
    let dir = temp_repo("blame");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    fs::write(dir.join("src/a.txt"), "one\ntwo\nTHREE\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "third line", 1_700_000_100);
    let blame = svc.blame(&r, "src/a.txt", None, &Default::default()).unwrap();
    assert_eq!(blame.len(), 3);
    assert_eq!((blame[2].content.as_str(), blame[2].summary.as_str()), ("THREE", "third line"));
    assert_eq!(blame[0].summary, "first");
    let hist = svc.history(&r, "src/a.txt").unwrap();
    assert_eq!(hist.len(), 2);
    assert_eq!(hist[0].change.as_ref().map(|c| c.status), Some('M'));
    must(&dir, &["mv", "src/a.txt", "src/renamed.txt"]);
    must(&dir, &["commit", "-qm", "rename"]);
    let hist = svc.history(&r, "src/renamed.txt").unwrap();
    assert_eq!(hist.len(), 3);
    assert_eq!(hist[0].change.as_ref().unwrap().old_path.as_deref(), Some("src/a.txt"));
}

#[test]
fn blame_options_ignore_whitespace_and_listed_revisions() {
    let dir = temp_repo("blame-opts");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    fs::write(dir.join("src/a.txt"), "one\n  two  \nthree\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "whitespace only", 1_700_000_500);
    let whitespace_hash =
        String::from_utf8(git(&dir, &["rev-parse", "HEAD"]).stdout).unwrap();

    let plain = svc
        .blame(&r, "src/a.txt", None, &Default::default())
        .unwrap();
    assert_eq!(plain[1].summary, "whitespace only");

    let ignoring_ws = svc
        .blame(
            &r,
            "src/a.txt",
            None,
            &gitloom_core::service::BlameOptions {
                ignore_whitespace: true,
                ignore_revs_file: None,
            },
        )
        .unwrap();
    assert_eq!(ignoring_ws[1].summary, "first");

    fs::write(dir.join(".git-blame-ignore-revs"), whitespace_hash).unwrap();
    let ignoring_rev = svc
        .blame(
            &r,
            "src/a.txt",
            None,
            &gitloom_core::service::BlameOptions {
                ignore_whitespace: false,
                ignore_revs_file: Some(".git-blame-ignore-revs".into()),
            },
        )
        .unwrap();
    assert_eq!(ignoring_rev[1].summary, "first");

    // Blaming an earlier revision shows the content that existed then.
    let previous = svc
        .blame(&r, "src/a.txt", Some("HEAD^"), &Default::default())
        .unwrap();
    assert_eq!(previous[1].content, "two");
}

#[test]
fn merge_conflict_is_resolved_with_merged_content() {
    let dir = temp_repo("merge");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    svc.new_branch(&r, "feature", None, true).unwrap();
    fs::write(dir.join("src/a.txt"), "feature\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "feature edit", 1_700_000_200);
    svc.checkout(&r, "main").unwrap();
    fs::write(dir.join("src/a.txt"), "main\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "main edit", 1_700_000_300);
    assert!(!git(&dir, &["merge", "feature"]).status.success());
    let st = svc.status(&r).unwrap();
    assert_eq!(st.in_progress, Some(InProgress::Merge));
    assert_eq!(st.conflicts(), vec!["src/a.txt"]);
    let tw = svc.three_way(&r, "src/a.txt").unwrap();
    assert_eq!(String::from_utf8_lossy(&tw.ours), "main\n");
    assert_eq!(String::from_utf8_lossy(&tw.theirs), "feature\n");
    assert_eq!(tw.base.as_deref(), Some(&b"one\ntwo\nthree\n"[..]));
    let (mut segs, conflicts) = svc.merge_segments(&tw).unwrap();
    assert_eq!(conflicts, 1);
    if let MergeSegment::Conflict { resolved, .. } = &mut segs[0] {
        *resolved = Some(Side::Theirs);
    }
    let text = merge_text(&segs);
    assert_eq!(text, "feature\n");
    svc.resolve_with(&r, "src/a.txt", text.as_bytes()).unwrap();
    assert!(svc.status(&r).unwrap().conflicts().is_empty());
    svc.progress(&r, InProgress::Merge, Progress::Continue).unwrap();
    assert_eq!(svc.status(&r).unwrap().in_progress, None);
    assert_eq!(fs::read_to_string(dir.join("src/a.txt")).unwrap(), "feature\n");
    let log = svc.log(&r, &LogQuery::new(&LogQuery::ALL, 50)).unwrap();
    assert_eq!(log.len(), 4);
    let index: HashMap<_, _> = log.iter().enumerate().map(|(i, c)| (c.hash.as_str(), i)).collect();
    let rows = graph::build_graph(&log, &index);
    assert_eq!(rows[0].parent_lanes.len(), 2);
    assert!(rows.iter().all(|r| r.pos < r.lanes_in.len()));
}

#[test]
fn taking_one_side_resolves_conflict() {
    let dir = temp_repo("ours");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    svc.new_branch(&r, "feature", None, true).unwrap();
    fs::write(dir.join("src/a.txt"), "feature\n").unwrap();
    must(&dir, &["add", "."]);
    must(&dir, &["commit", "-qm", "feature edit"]);
    svc.checkout(&r, "main").unwrap();
    fs::write(dir.join("src/a.txt"), "main\n").unwrap();
    must(&dir, &["add", "."]);
    must(&dir, &["commit", "-qm", "main edit"]);
    assert!(!git(&dir, &["merge", "feature"]).status.success());
    svc.resolve(&r, "src/a.txt", Side::Ours).unwrap();
    assert_eq!(fs::read_to_string(dir.join("src/a.txt")).unwrap(), "main\n");
    assert!(svc.status(&r).unwrap().conflicts().is_empty());
    svc.progress(&r, InProgress::Merge, Progress::Abort).unwrap();
    let st = svc.status(&r).unwrap();
    assert_eq!((st.in_progress, st.has_changes()), (None, false));
}

#[test]
fn rebase_conflict_continue_skip_abort() {
    let dir = temp_repo("rebase-progress");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    // Continue: conflict during rebase, resolve, --continue clears in-progress.
    svc.new_branch(&r, "feature", None, true).unwrap();
    fs::write(dir.join("src/a.txt"), "feature\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "feature edit", 1_700_000_200);
    svc.checkout(&r, "main").unwrap();
    fs::write(dir.join("src/a.txt"), "main\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "main edit", 1_700_000_300);
    svc.checkout(&r, "feature").unwrap();
    let _ = svc.rebase(&r, Some("main"));
    assert_eq!(svc.status(&r).unwrap().in_progress, Some(InProgress::Rebase));
    assert!(!svc.status(&r).unwrap().conflicts().is_empty());
    svc.resolve_with(&r, "src/a.txt", b"resolved\n").unwrap();
    assert!(svc.status(&r).unwrap().conflicts().is_empty());
    svc.progress(&r, InProgress::Rebase, Progress::Continue).unwrap();
    assert!(svc.status(&r).unwrap().in_progress.is_none());

    // Skip path.
    svc.checkout(&r, "main").unwrap();
    svc.new_branch(&r, "feature2", None, true).unwrap();
    fs::write(dir.join("src/a.txt"), "feature2\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "feature2 edit", 1_700_000_400);
    svc.checkout(&r, "main").unwrap();
    fs::write(dir.join("src/a.txt"), "main2\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "main2 edit", 1_700_000_500);
    svc.checkout(&r, "feature2").unwrap();
    let _ = svc.rebase(&r, Some("main"));
    assert_eq!(svc.status(&r).unwrap().in_progress, Some(InProgress::Rebase));
    svc.progress(&r, InProgress::Rebase, Progress::Skip).unwrap();
    assert!(svc.status(&r).unwrap().in_progress.is_none());

    // Abort path.
    svc.checkout(&r, "main").unwrap();
    svc.new_branch(&r, "feature3", None, true).unwrap();
    fs::write(dir.join("src/a.txt"), "feature3\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "feature3 edit", 1_700_000_600);
    svc.checkout(&r, "main").unwrap();
    fs::write(dir.join("src/a.txt"), "main3\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "main3 edit", 1_700_000_700);
    svc.checkout(&r, "feature3").unwrap();
    let _ = svc.rebase(&r, Some("main"));
    assert_eq!(svc.status(&r).unwrap().in_progress, Some(InProgress::Rebase));
    svc.progress(&r, InProgress::Rebase, Progress::Abort).unwrap();
    let st = svc.status(&r).unwrap();
    assert!(st.in_progress.is_none());
    assert_eq!(st.branch.as_deref(), Some("feature3"));
}

#[test]
fn cherry_pick_and_revert_conflict_abort_continue() {
    let dir = temp_repo("pick-revert");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    fs::write(dir.join("src/a.txt"), "base\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "base2", 1_700_000_100);
    svc.new_branch(&r, "feature", None, true).unwrap();
    fs::write(dir.join("src/a.txt"), "feature\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "feature", 1_700_000_200);
    let feat = svc.rev_parse(&r, "HEAD").unwrap();
    svc.checkout(&r, "main").unwrap();
    fs::write(dir.join("src/a.txt"), "main\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "main", 1_700_000_300);
    let _ = svc.cherry_pick(&r, &feat, false);
    assert_eq!(svc.status(&r).unwrap().in_progress, Some(InProgress::CherryPick));
    svc.progress(&r, InProgress::CherryPick, Progress::Abort).unwrap();
    assert!(svc.status(&r).unwrap().in_progress.is_none());
    let _ = svc.cherry_pick(&r, &feat, false);
    assert_eq!(svc.status(&r).unwrap().in_progress, Some(InProgress::CherryPick));
    svc.resolve_with(&r, "src/a.txt", b"picked\n").unwrap();
    svc.progress(&r, InProgress::CherryPick, Progress::Continue).unwrap();
    assert!(svc.status(&r).unwrap().in_progress.is_none());
    assert!(fs::read_to_string(dir.join("src/a.txt")).unwrap().contains("picked"));
}

#[test]
fn interactive_rebase_uses_planned_message_after_conflict() {
    let dir = temp_repo("rebase-message-conflict");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    svc.new_branch(&r, "feature", None, true).unwrap();
    fs::write(dir.join("src/a.txt"), "feature-a\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "feature edit", 1_700_000_200);
    fs::write(dir.join("src/b.txt"), "second\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "second", 1_700_000_210);
    let first = svc.rev_parse(&r, "HEAD~1").unwrap();

    svc.checkout(&r, "main").unwrap();
    fs::write(dir.join("src/a.txt"), "main-a\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "main edit", 1_700_000_300);
    let main_hash = svc.rev_parse(&r, "main").unwrap();
    svc.checkout(&r, "feature").unwrap();

    let (list, _) = svc.rebase_list(&r, &first).unwrap();
    assert_eq!(list.len(), 2);
    let steps = vec![
        RebaseStep { hash: list[0].clone(), action: RebaseAction::Pick, message: None },
        RebaseStep {
            hash: list[1].clone(),
            action: RebaseAction::Reword,
            message: Some("Reworded after conflict".into()),
        },
    ];
    // Replay the branch on top of the new main commit to force a conflict in
    // the first step; the reword is still ahead of it in the same todo list.
    assert!(svc.rebase_todo(&r, Some(&main_hash), &steps).is_err());
    assert_eq!(svc.status(&r).unwrap().in_progress, Some(InProgress::Rebase));
    svc.resolve_with(&r, "src/a.txt", b"resolved\n").unwrap();
    svc.progress(&r, InProgress::Rebase, Progress::Continue).unwrap();
    assert!(svc.status(&r).unwrap().in_progress.is_none());

    let log = svc.log(&r, &LogQuery::new(&["HEAD"], 10)).unwrap();
    assert_eq!(log[0].subject, "Reworded after conflict");
    assert_eq!(log[1].subject, "feature edit");
}

#[test]
fn interactive_rebase_reword_and_squash_messages_apply() {
    let dir = temp_repo("rebase-reword-squash");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    svc.new_branch(&r, "feature", None, true).unwrap();
    fs::write(dir.join("src/a.txt"), "one-a\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "one change", 1_700_000_200);
    fs::write(dir.join("src/b.txt"), "b\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "two change", 1_700_000_210);
    fs::write(dir.join("src/c.txt"), "c\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "three change", 1_700_000_220);

    let first = svc.rev_parse(&r, "HEAD~2").unwrap();
    let (list, _) = svc.rebase_list(&r, &first).unwrap();
    assert_eq!(list.len(), 3);
    let steps = vec![
        RebaseStep {
            hash: list[0].clone(),
            action: RebaseAction::Reword,
            message: Some("Reworded one".into()),
        },
        RebaseStep { hash: list[1].clone(), action: RebaseAction::Pick, message: None },
        RebaseStep {
            hash: list[2].clone(),
            action: RebaseAction::Squash,
            message: Some("Combined two and three".into()),
        },
    ];
    svc.rebase_steps(&r, &steps).unwrap();
    assert!(svc.status(&r).unwrap().in_progress.is_none());
    let log = svc.log(&r, &LogQuery::new(&["HEAD"], 10)).unwrap();
    let subjects: Vec<&str> = log.iter().take(3).map(|c| c.subject.as_str()).collect();
    assert_eq!(subjects, ["Combined two and three", "Reworded one", "first"]);
}

#[test]
fn worktree_tag_remote_end_to_end() {
    let dir = temp_repo("wt-remote-tag");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    let bare = dir.parent().unwrap().join(format!("gitloom-it-{}-bare.git", std::process::id()));
    let _ = fs::remove_dir_all(&bare);
    must(dir.parent().unwrap(), &["init", "--bare", "-q", bare.to_str().unwrap()]);
    // A relative URL keeps git from reading "C:\..." as an scp-style address.
    let bare_url = format!("../{}", bare.file_name().unwrap().to_string_lossy());
    svc.remote_add(&r, "origin", &bare_url).unwrap();
    let remotes = svc.remotes(&r).unwrap();
    assert_eq!(remotes.len(), 1);
    svc.remote_set_url(&r, "origin", &bare_url, Some(&bare_url)).unwrap();
    let remotes = svc.remotes(&r).unwrap();
    assert_eq!(remotes[0].fetch_url, bare_url);
    svc.create_tag(&r, "v2", None, Some("msg"), false).unwrap();
    svc.push_tag(&r, "v2", "origin").unwrap();
    let out = git(&bare, &["tag", "--list", "v2"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("v2"));
    svc.delete_tag(&r, "v2").unwrap();
    assert!(svc.tags(&r).unwrap().is_empty());
    must(&dir, &["push", "origin", ":refs/tags/v2"]);
    let out = git(&bare, &["tag", "--list", "v2"]);
    assert!(String::from_utf8_lossy(&out.stdout).trim().is_empty());
    let wt = dir.parent().unwrap().join(format!("gitloom-it-{}-wt", std::process::id()));
    let _ = fs::remove_dir_all(&wt);
    svc.worktree_add(&r, wt.to_str().unwrap(), Some("wt-branch"), None, Some("main")).unwrap();
    let list = svc.branches(&r).unwrap().worktrees;
    assert!(list.iter().any(|w| w.branch.as_deref() == Some("wt-branch")));
    svc.worktree_remove(&r, wt.to_str().unwrap(), true).unwrap();
    let list = svc.branches(&r).unwrap().worktrees;
    assert!(!list.iter().any(|w| w.branch.as_deref() == Some("wt-branch")));
    let _ = fs::remove_dir_all(&bare);
    let _ = fs::remove_dir_all(&wt);
}

#[test]
fn gap_fixes_ff_only_tag_checkout_stash_paths_and_accept_both() {
    let dir = temp_repo("gap-fixes");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    use gitloom_core::service::MergeOptions;

    // ff-only merge: fast-forward succeeds, diverged branch is rejected.
    svc.new_branch(&r, "ff", None, true).unwrap();
    fs::write(dir.join("src/ff.txt"), "ff\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "ff", 1_700_000_100);
    svc.checkout(&r, "main").unwrap();
    let ff = MergeOptions { ff_only: true, no_ff: false, squash: false, no_commit: false, message: None, strategy: None, strategy_option: None };
    svc.merge_with(&r, "ff", &ff).unwrap();
    assert_eq!(svc.rev_parse(&r, "ff").unwrap(), svc.rev_parse(&r, "HEAD").unwrap());
    svc.new_branch(&r, "diverged", None, true).unwrap();
    fs::write(dir.join("src/d.txt"), "d\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "d", 1_700_000_200);
    svc.checkout(&r, "main").unwrap();
    fs::write(dir.join("src/m.txt"), "m\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "m", 1_700_000_300);
    assert!(svc.merge_with(&r, "diverged", &ff).is_err());

    // tag checkout detaches HEAD at refs/tags/*
    svc.create_tag(&r, "v-gap", Some("main"), Some("tag"), false).unwrap();
    svc.checkout_tag(&r, "v-gap").unwrap();
    assert!(svc.status(&r).unwrap().detached);
    svc.checkout(&r, "main").unwrap();

    // stash selected files only
    fs::write(dir.join("src/a.txt"), "a-changed\n").unwrap();
    fs::write(dir.join("src/ff.txt"), "ff-changed\n").unwrap();
    svc.stash_push(&r, Some("only a"), false, false, &["src/a.txt".into()]).unwrap();
    assert_eq!(fs::read_to_string(dir.join("src/a.txt")).unwrap(), "one\ntwo\nthree\n");
    assert_eq!(fs::read_to_string(dir.join("src/ff.txt")).unwrap(), "ff-changed\n");

    // Accept Both: concatenate stage 2 + stage 3
    svc.new_branch(&r, "both", None, true).unwrap();
    fs::write(dir.join("src/a.txt"), "ours\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "ours", 1_700_000_400);
    svc.checkout(&r, "main").unwrap();
    fs::write(dir.join("src/a.txt"), "theirs\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "theirs", 1_700_000_500);
    svc.checkout(&r, "both").unwrap();
    let _ = svc.merge(&r, "main");
    assert!(!svc.status(&r).unwrap().conflicts().is_empty());
    svc.resolve_both(&r, "src/a.txt").unwrap();
    let text = fs::read_to_string(dir.join("src/a.txt")).unwrap();
    assert!(text.contains("ours") && text.contains("theirs"), "got {text:?}");
    assert!(svc.status(&r).unwrap().conflicts().is_empty());
}

#[test]
fn commit_command_eligibility_allows_history_rewrites_on_linear_branches() {
    let dir = temp_repo("eligibility");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    let hash = |rev: &str| String::from_utf8_lossy(&git(&dir, &["rev-parse", rev]).stdout).trim().to_string();
    fs::write(dir.join("src/a.txt"), "one\nTWO\nthree\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "second", 1_700_000_100);
    let second = hash("HEAD");
    let first = hash("HEAD~1");

    // Both HEAD and its ancestor are reachable with no merges in between.
    assert_eq!(svc.commit_command_eligibility(&r, &second).unwrap(), 3);
    assert_eq!(svc.commit_command_eligibility(&r, &first).unwrap(), 3);

    // A side-branch commit not reachable from HEAD is not eligible.
    svc.new_branch(&r, "side", None, true).unwrap();
    fs::write(dir.join("src/b.txt"), "side\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "side commit", 1_700_000_200);
    let side = hash("HEAD");
    svc.checkout(&r, "main").unwrap();
    assert_eq!(svc.commit_command_eligibility(&r, &side).unwrap(), 0);

    // Once a merge brings the side branch in, earlier commits lose bit 2.
    must(&dir, &["merge", "--no-ff", "-m", "merge side", "side"]);
    assert_eq!(svc.commit_command_eligibility(&r, &side).unwrap(), 1);
}


#[test]
fn hunk_actions_stage_unstage_discard_and_partial_selection() {
    let dir = temp_repo("hunk-actions");
    let svc = GitCliService::new("git");
    let repo = open(&dir);
    let work = |path: &str, staged: bool| {
        DiffRequest::new(DiffSpec::Work { path: path.into(), staged })
    };
    fn index(dir: &Path, path: &str) -> String {
        String::from_utf8_lossy(&git(dir, &["show", &format!(":{path}")]).stdout).to_string()
    }

    // Two distant edits in one file produce two separate hunks; staging the
    // first must leave the second one in the working tree.
    let base: Vec<String> = (1..=20).map(|i| format!("line {i}")).collect();
    let original = format!("{}\n", base.join("\n"));
    fs::write(dir.join("src/a.txt"), &original).unwrap();
    must(&dir, &["add", "src/a.txt"]);
    commit(&dir, "twenty lines", 1_700_000_300);
    let edited = original
        .replacen("line 2\n", "line TWO\n", 1)
        .replacen("line 19\n", "line NINETEEN\n", 1);
    fs::write(dir.join("src/a.txt"), &edited).unwrap();
    let d = svc.file_diff(&repo, &work("src/a.txt", false)).unwrap();
    assert_eq!(d.hunks.len(), 2);
    svc.apply_hunk_change(&repo, &work("src/a.txt", false), 0, None, ChangeAction::Stage).unwrap();
    assert!(index(&dir, "src/a.txt").contains("line TWO\n"));
    assert!(index(&dir, "src/a.txt").contains("line 19\n"));
    let rest = svc.file_diff(&repo, &work("src/a.txt", false)).unwrap();
    assert_eq!(rest.hunks.len(), 1);
    assert!(rest.hunks[0].lines.iter().any(|l| l.kind == diff::LineKind::Add && l.text == "line NINETEEN"));
    svc.apply_hunk_change(&repo, &work("src/a.txt", false), 0, None, ChangeAction::Stage).unwrap();
    assert_eq!(index(&dir, "src/a.txt"), edited);
    assert!(svc.file_diff(&repo, &work("src/a.txt", false)).unwrap().hunks.is_empty());

    // Unstaging the first hunk returns only those lines of the index to HEAD;
    // the worktree file and the other staged hunk are untouched.
    svc.apply_hunk_change(&repo, &work("src/a.txt", true), 0, None, ChangeAction::Unstage).unwrap();
    let idx = index(&dir, "src/a.txt");
    assert!(idx.contains("line 2\n") && !idx.contains("line TWO"));
    assert!(idx.contains("line NINETEEN\n"));
    assert_eq!(fs::read_to_string(dir.join("src/a.txt")).unwrap(), edited);

    // Stage it again, then unstage both hunks: the index is back to HEAD.
    svc.apply_hunk_change(&repo, &work("src/a.txt", false), 0, None, ChangeAction::Stage).unwrap();
    assert_eq!(index(&dir, "src/a.txt"), edited);
    for _ in 0..2 {
        let sd = svc.file_diff(&repo, &work("src/a.txt", true)).unwrap();
        if sd.hunks.is_empty() {
            break;
        }
        svc.apply_hunk_change(&repo, &work("src/a.txt", true), 0, None, ChangeAction::Unstage).unwrap();
    }
    assert_eq!(index(&dir, "src/a.txt"), original);
    assert!(svc.file_diff(&repo, &work("src/a.txt", true)).unwrap().hunks.is_empty());

    // Line-level selection: stage both hunks again, then unstage only the
    // added side of hunk 0. Reversing an addition alone drops the new line from
    // the index without restoring the old one; the second hunk stays staged.
    svc.apply_hunk_change(&repo, &work("src/a.txt", false), 0, None, ChangeAction::Stage).unwrap();
    svc.apply_hunk_change(&repo, &work("src/a.txt", false), 0, None, ChangeAction::Stage).unwrap();
    assert_eq!(index(&dir, "src/a.txt"), edited);
    let sd = svc.file_diff(&repo, &work("src/a.txt", true)).unwrap();
    let adds: Vec<bool> = sd.hunks[0].lines.iter().map(|l| l.kind == diff::LineKind::Add).collect();
    svc.apply_hunk_change(&repo, &work("src/a.txt", true), 0, Some(&adds), ChangeAction::Unstage).unwrap();
    let idx = index(&dir, "src/a.txt");
    assert!(!idx.contains("line TWO") && !idx.contains("line 2\n"));
    assert!(idx.contains("line NINETEEN\n"));

    // Discard the working-tree changes hunk by hunk once nothing is staged.
    for _ in 0..2 {
        let sd = svc.file_diff(&repo, &work("src/a.txt", true)).unwrap();
        if sd.hunks.is_empty() {
            break;
        }
        svc.apply_hunk_change(&repo, &work("src/a.txt", true), 0, None, ChangeAction::Unstage).unwrap();
    }
    assert_eq!(index(&dir, "src/a.txt"), original);
    let d = svc.file_diff(&repo, &work("src/a.txt", false)).unwrap();
    assert_eq!(d.hunks.len(), 2);
    svc.apply_hunk_change(&repo, &work("src/a.txt", false), 0, None, ChangeAction::Discard).unwrap();
    let now = fs::read_to_string(dir.join("src/a.txt")).unwrap();
    assert!(now.contains("line 2\n") && now.contains("line NINETEEN\n"));
    assert_eq!(svc.file_diff(&repo, &work("src/a.txt", false)).unwrap().hunks.len(), 1);
    svc.apply_hunk_change(&repo, &work("src/a.txt", false), 0, None, ChangeAction::Discard).unwrap();
    assert_eq!(fs::read_to_string(dir.join("src/a.txt")).unwrap(), original);

    // A brand-new file is staged from its untracked preview, line by line.
    fs::write(dir.join("src/fresh.txt"), "n1\nn2\nn3\n").unwrap();
    let ureq = DiffRequest::new(DiffSpec::Untracked { path: "src/fresh.txt".into() });
    let ud = svc.file_diff(&repo, &ureq).unwrap();
    assert_eq!(ud.hunks.len(), 1);
    svc.apply_hunk_change(&repo, &ureq, 0, Some(&[false, true, true]), ChangeAction::Stage).unwrap();
    assert_eq!(index(&dir, "src/fresh.txt"), "n2\nn3\n");
    // Unstaging everything removes the new entry from the index again.
    let sd = svc.file_diff(&repo, &work("src/fresh.txt", true)).unwrap();
    assert_eq!(sd.hunks.len(), 1);
    svc.apply_hunk_change(&repo, &work("src/fresh.txt", true), 0, None, ChangeAction::Unstage).unwrap();
    assert!(!git(&dir, &["ls-files", "--error-unmatch", "src/fresh.txt"]).status.success());
    // The working file was never touched by staging points: all three lines
    // are still on disk and the whole file is untracked again.
    assert_eq!(fs::read_to_string(dir.join("src/fresh.txt")).unwrap(), "n1\nn2\nn3\n");

    // Staging the deletion of a fully staged new file drops its index entry.
    svc.apply_hunk_change(&repo, &ureq, 0, None, ChangeAction::Stage).unwrap();
    assert_eq!(index(&dir, "src/fresh.txt"), "n1\nn2\nn3\n");
    fs::remove_file(dir.join("src/fresh.txt")).unwrap();
    let dd = svc.file_diff(&repo, &work("src/fresh.txt", false)).unwrap();
    assert_eq!(dd.hunks.len(), 1);
    svc.apply_hunk_change(&repo, &work("src/fresh.txt", false), 0, None, ChangeAction::Stage).unwrap();
    assert!(!git(&dir, &["ls-files", "--error-unmatch", "src/fresh.txt"]).status.success());

    // Discarding selected lines of an untracked file removes just those lines.
    fs::write(dir.join("src/fresh2.txt"), "a\nb\nc\n").unwrap();
    let ureq2 = DiffRequest::new(DiffSpec::Untracked { path: "src/fresh2.txt".into() });
    svc.file_diff(&repo, &ureq2).unwrap();
    svc.apply_hunk_change(&repo, &ureq2, 0, Some(&[false, true, false]), ChangeAction::Discard).unwrap();
    assert_eq!(fs::read_to_string(dir.join("src/fresh2.txt")).unwrap(), "a\nc\n");
    svc.apply_hunk_change(&repo, &ureq2, 0, None, ChangeAction::Discard).unwrap();
    assert!(!dir.join("src/fresh2.txt").exists());
}

fn porcelain(dir: &Path) -> String {
    String::from_utf8_lossy(&git(dir, &["status", "--porcelain"]).stdout).to_string()
}

#[test]
fn undo_last_commit_keeps_the_changes_staged_and_handles_a_root_commit() {
    let dir = temp_repo("undo-last-commit");
    let svc = GitCliService::new("git");
    let repo = open(&dir);
    let head = || {
        let out = git(&dir, &["rev-parse", "--verify", "HEAD"]);
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };

    // A regular commit on top of the root: undo moves HEAD to its parent and
    // leaves the committed edits staged (both the changed file and the new one).
    fs::write(dir.join("src/a.txt"), "one\ntwo\nthree\nfour\n").unwrap();
    fs::write(dir.join("src/b.txt"), "brand new\n").unwrap();
    must(&dir, &["add", "-A"]);
    commit(&dir, "second", 1_700_000_100);
    let before = head().expect("second commit exists");
    let out = svc.undo_last_commit(&repo).unwrap();
    assert!(out.code == 0);
    assert_eq!(head().unwrap().len(), 40);
    assert_ne!(head().unwrap(), before);
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).status.success(), true);
    assert_eq!(
        String::from_utf8_lossy(&git(&dir, &["log", "-1", "--format=%s"]).stdout).trim(),
        "first"
    );
    let status = porcelain(&dir);
    assert!(status.contains(" M src/a.txt") || status.contains("M  src/a.txt"), "{status}");
    assert!(status.contains("A  src/b.txt"), "{status}");
    assert!(status.contains("src/a.txt") && !status.contains("?? "), "{status}");
    // The content is still there, both in the working tree and in the index.
    assert_eq!(fs::read_to_string(dir.join("src/b.txt")).unwrap(), "brand new\n");
    assert_eq!(
        String::from_utf8_lossy(&git(&dir, &["show", ":src/b.txt"]).stdout),
        "brand new\n"
    );

    // The root commit: deleting HEAD leaves everything it contained staged.
    svc.undo_last_commit(&repo).unwrap();
    assert!(head().is_none());
    let status = porcelain(&dir);
    assert!(status.contains("A  src/a.txt") && status.contains("A  src/b.txt"), "{status}");
    assert!(!status.contains("?? "), "{status}");
    assert_eq!(fs::read_to_string(dir.join("src/a.txt")).unwrap(), "one\ntwo\nthree\nfour\n");

    // Nothing left to undo: the error is explicit instead of a git failure.
    let err = svc.undo_last_commit(&repo).unwrap_err();
    assert!(err.to_string().contains("Nothing to undo"), "{err}");
}

#[test]
fn reflog_lists_head_movements_newest_first() {
    let dir = temp_repo("reflog");
    let svc = GitCliService::new("git");
    let repo = open(&dir);
    fs::write(dir.join("src/a.txt"), "one\ntwo\nthree\nfour\n").unwrap();
    must(&dir, &["add", "-A"]);
    commit(&dir, "second", 1_700_000_100);
    let head = String::from_utf8_lossy(&git(&dir, &["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string();

    let entries = svc.reflog(&repo, 20).unwrap();
    assert!(entries.len() >= 2, "{entries:?}");
    assert_eq!(entries[0].hash, head);
    assert_eq!(entries[0].selector, "HEAD@{0}");
    assert!(entries[0].subject.contains("second"), "{:?}", entries[0]);
    assert!(entries.iter().any(|e| e.subject.contains("first")), "{entries:?}");
    assert_eq!(entries[0].short().len(), 9);
    assert!(entries.iter().all(|e| e.time > 0));
    let limited = svc.reflog(&repo, 1).unwrap();
    assert_eq!(limited.len(), 1);
    assert_eq!(limited[0].hash, head);
}

#[test]
fn lfs_status_reports_patterns_and_file_download_state() {
    let dir = temp_repo("lfs-status");
    let svc = GitCliService::new("git");
    let repo = open(&dir);
    if svc.lfs_version().is_none() {
        eprintln!("skipping LFS test: git-lfs is not installed");
        return;
    }
    must(&dir, &["lfs", "install", "--local"]);
    fs::write(dir.join("data.bin"), [7u8; 2048]).unwrap();
    let out = svc.lfs_track(&repo, "*.bin").unwrap();
    assert!(out.cmd.contains("lfs track"), "{}", out.cmd);
    must(&dir, &["add", "-A"]);
    commit(&dir, "add binary", 1_700_000_200);

    let st = svc.lfs_status(&repo).unwrap();
    assert!(st.version.is_some());
    assert!(st.patterns.contains(&"*.bin".to_string()), "{:?}", st.patterns);
    assert_eq!(st.files.len(), 1, "{:?}", st.files);
    assert_eq!(st.files[0].path, "data.bin");
    assert!(st.files[0].downloaded, "{:?}", st.files[0]);
    assert_eq!(st.files[0].oid.len(), 64);
    assert!(!st.files[0].size.is_empty(), "{:?}", st.files[0]);

    let untracked = svc.lfs_untrack(&repo, "*.bin").unwrap();
    assert!(untracked.cmd.contains("lfs untrack"), "{}", untracked.cmd);
    let attrs = fs::read_to_string(dir.join(".gitattributes")).unwrap();
    assert!(!attrs.contains("filter=lfs"), "{attrs}");
    let st = svc.lfs_status(&repo).unwrap();
    assert!(st.patterns.is_empty(), "{:?}", st.patterns);
}

#[test]
fn branch_stack_records_parents_and_restacks() {
    let dir = temp_repo("stack");
    let svc = GitCliService::new("git");
    let repo = open(&dir);

    // main -> feature/login -> feature/ui
    let out = svc.stack_create_branch(&repo, "feature/login").unwrap();
    assert!(out.cmd.contains("switch -c"), "{}", out.cmd);
    fs::write(dir.join("src/b.txt"), "login\n").unwrap();
    must(&dir, &["add", "-A"]);
    commit(&dir, "add login", 1_700_000_010);

    let out = svc.stack_create_branch(&repo, "feature/ui").unwrap();
    assert!(out.cmd.contains("switch -c"), "{}", out.cmd);
    fs::write(dir.join("src/c.txt"), "ui\n").unwrap();
    must(&dir, &["add", "-A"]);
    commit(&dir, "add ui", 1_700_000_020);

    let stack = svc.stack(&repo).unwrap();
    let names: Vec<&str> = stack.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, vec!["main", "feature/login", "feature/ui"]);
    assert!(stack[2].is_current);
    assert_eq!(stack[2].parent.as_deref(), Some("feature/login"));
    assert_eq!(stack[1].parent.as_deref(), Some("main"));
    assert_eq!(stack[0].parent, None);
    assert!(stack[2].subject.contains("add ui"), "{:?}", stack[2]);

    // Move the parent branch forward, then restack the child on top of it.
    must(&dir, &["switch", "feature/login"]);
    fs::write(dir.join("src/d.txt"), "more\n").unwrap();
    must(&dir, &["add", "-A"]);
    commit(&dir, "extend login", 1_700_000_030);
    let parent_tip = String::from_utf8_lossy(&git(&dir, &["rev-parse", "feature/login"]).stdout)
        .trim()
        .to_string();

    must(&dir, &["switch", "feature/ui"]);
    let out = svc.stack_restack(&repo, "feature/ui").unwrap();
    assert!(out.cmd.contains("rebase"), "{}", out.cmd);
    let base = String::from_utf8_lossy(&git(&dir, &["merge-base", "feature/login", "feature/ui"]).stdout)
        .trim()
        .to_string();
    assert_eq!(base, parent_tip);
    let log_out = git(&dir, &["log", "--format=%s", "feature/login..feature/ui"]);
    let log = String::from_utf8_lossy(&log_out.stdout);
    assert!(log.contains("add ui"), "{log}");

    // Unlinking keeps the branch but removes the stack parent.
    let out = svc.stack_unlink(&repo, "feature/ui").unwrap();
    assert!(out.cmd.contains("config --unset"), "{}", out.cmd);
    assert!(svc.stack_parent(&repo, "feature/ui").is_none());
    let stack = svc.stack(&repo).unwrap();
    assert_eq!(stack.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), vec!["feature/ui"]);
    assert!(svc.stack_restack(&repo, "feature/ui").is_err());
}

#[test]
fn split_commit_rewrites_head_into_several_commits() {
    let dir = temp_repo("split");
    let svc = GitCliService::new("git");
    let repo = open(&dir);
    let parent = String::from_utf8_lossy(&git(&dir, &["rev-parse", "HEAD"]).stdout).trim().to_string();

    fs::write(dir.join("README.md"), "docs\n").unwrap();
    fs::write(dir.join("src/b.txt"), "code\n").unwrap();
    must(&dir, &["add", "-A"]);
    commit(&dir, "mixed change", 1_700_000_050);
    let mixed = String::from_utf8_lossy(&git(&dir, &["rev-parse", "HEAD"]).stdout).trim().to_string();

    // A dirty working tree must be rejected before anything is moved.
    fs::write(dir.join("scratch.txt"), "x\n").unwrap();
    let err = svc.split_commit(&repo, &[("docs".to_string(), vec!["README.md".to_string()])]).unwrap_err();
    assert!(err.to_string().contains("Commit or stash"), "{err}");
    let _ = fs::remove_file(dir.join("scratch.txt"));
    let head = String::from_utf8_lossy(&git(&dir, &["rev-parse", "HEAD"]).stdout).trim().to_string();
    assert_eq!(head, mixed);

    let groups = vec![
        ("docs: add readme".to_string(), vec!["README.md".to_string()]),
        ("feat: add b".to_string(), vec!["src/b.txt".to_string()]),
    ];
    let hashes = svc.split_commit(&repo, &groups).unwrap();
    assert_eq!(hashes.len(), 2);
    assert_ne!(hashes[0], mixed);

    let subjects_out = git(&dir, &["log", "--format=%s", "HEAD~2..HEAD"]);
    let subjects = String::from_utf8_lossy(&subjects_out.stdout);
    assert!(subjects.contains("docs: add readme"), "{subjects}");
    assert!(subjects.contains("feat: add b"), "{subjects}");
    let first: Vec<String> = String::from_utf8_lossy(&git(&dir, &["show", "--stat", "--format=", "HEAD~1"]).stdout)
        .lines()
        .map(str::to_string)
        .collect();
    assert!(first.iter().any(|l| l.contains("README.md")), "{first:?}");
    assert!(!first.iter().any(|l| l.contains("src/b.txt")), "{first:?}");
    let base = String::from_utf8_lossy(&git(&dir, &["rev-parse", "HEAD~2"]).stdout).trim().to_string();
    assert_eq!(base, parent);
    let status_out = git(&dir, &["status", "--porcelain"]);
    let status = String::from_utf8_lossy(&status_out.stdout);
    assert!(status.trim().is_empty(), "{status}");
}

#[test]
fn unpushed_commits_and_push_up_to_push_only_the_older_part() {
    let dir = temp_repo("push-upto");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    let bare = dir.parent().unwrap().join(format!("gitloom-it-{}-pu-bare.git", std::process::id()));
    let _ = fs::remove_dir_all(&bare);
    must(dir.parent().unwrap(), &["init", "--bare", "-q", bare.to_str().unwrap()]);
    let bare_url = format!("../{}", bare.file_name().unwrap().to_string_lossy());
    svc.remote_add(&r, "origin", &bare_url).unwrap();
    must(&dir, &["push", "-u", "origin", "main"]);

    // Three local commits that the remote does not have yet.
    for (msg, date) in [("c1", 1_700_000_101u32), ("c2", 1_700_000_102), ("c3", 1_700_000_103)] {
        fs::write(dir.join(format!("src/{msg}.txt")), "x\n").unwrap();
        must(&dir, &["add", "."]);
        commit(&dir, msg, date);
    }

    // A branch without an upstream reports a dedicated error.
    must(&dir, &["checkout", "-q", "-b", "no-up"]);
    let err = svc.unpushed_commits(&r, 40).unwrap_err();
    assert!(err.to_string().contains("no upstream"), "{err}");
    must(&dir, &["checkout", "-q", "main"]);

    // Newest first, and the whole unpushed range is listed.
    let list = svc.unpushed_commits(&r, 40).unwrap();
    let subjects: Vec<String> = list.iter().map(|c| c.subject.clone()).collect();
    assert_eq!(subjects, ["c3", "c2", "c1"]);
    let limited = svc.unpushed_commits(&r, 2).unwrap();
    assert_eq!(limited.len(), 2);

    // count = 2 pushes HEAD~1..HEAD, i.e. c1 and c2; c3 stays local.
    svc.push_commits_up_to(&r, "origin", "main", 2).unwrap();
    let remote_head = String::from_utf8_lossy(&git(&bare, &["rev-parse", "refs/heads/main"]).stdout).trim().to_string();
    let expected = String::from_utf8_lossy(&git(&dir, &["rev-parse", "HEAD~1"]).stdout).trim().to_string();
    assert_eq!(remote_head, expected);
    let rest = svc.unpushed_commits(&r, 40).unwrap();
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].subject, "c3");

    // count = 0 is rejected before touching the remote.
    let err = svc.push_commits_up_to(&r, "origin", "main", 0).unwrap_err();
    assert!(err.to_string().contains("Choose at least one commit"), "{err}");
    // An empty branch name is rejected as well.
    let err = svc.push_commits_up_to(&r, "origin", "  ", 1).unwrap_err();
    assert!(err.to_string().contains("branch name"), "{err}");

    let _ = fs::remove_dir_all(&bare);
}

#[test]
fn rebase_merges_keeps_the_merge_commits_and_moves_the_base() {
    let dir = temp_repo("rebase-merges");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    use gitloom_core::service::MergeOptions;

    // feat: one commit, then a real merge of branch "side".
    svc.new_branch(&r, "feat", None, true).unwrap();
    fs::write(dir.join("src/fa.txt"), "fa\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "fa", 1_700_000_110);
    svc.new_branch(&r, "side", None, true).unwrap();
    fs::write(dir.join("src/sb.txt"), "sb\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "sb", 1_700_000_111);
    svc.checkout(&r, "feat").unwrap();
    svc.merge_with(&r, "side", &MergeOptions { no_ff: true, ..Default::default() }).unwrap();
    let merges = String::from_utf8_lossy(&git(&dir, &["rev-list", "--merges", "--count", "HEAD"]).stdout).trim().to_string();
    assert_eq!(merges, "1");

    // main advances while feat keeps its merge commit.
    svc.checkout(&r, "main").unwrap();
    fs::write(dir.join("src/mm.txt"), "mm\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "mm", 1_700_000_112);

    svc.checkout(&r, "feat").unwrap();
    svc.rebase_merges(&r, Some("main")).unwrap();

    // The merge topology survived the rebase and main is now an ancestor.
    let merges = String::from_utf8_lossy(&git(&dir, &["rev-list", "--merges", "--count", "HEAD"]).stdout).trim().to_string();
    assert_eq!(merges, "1");
    let out = git(&dir, &["merge-base", "--is-ancestor", "main", "HEAD"]);
    assert!(out.status.success(), "main is not an ancestor after the rebase");
    let subjects = String::from_utf8_lossy(&git(&dir, &["log", "--format=%s", "main..HEAD"]).stdout).to_string();
    assert!(subjects.contains("fa") && subjects.contains("sb"), "{subjects}");
    let status = String::from_utf8_lossy(&git(&dir, &["status", "--porcelain"]).stdout).to_string();
    assert!(status.trim().is_empty(), "{status}");
}

#[test]
fn rename_remote_branch_moves_the_remote_head_and_prunes_the_old_ref() {
    let dir = temp_repo("rename-remote");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    let bare = dir.parent().unwrap().join(format!("gitloom-it-{}-rn-bare.git", std::process::id()));
    let _ = fs::remove_dir_all(&bare);
    must(dir.parent().unwrap(), &["init", "--bare", "-q", bare.to_str().unwrap()]);
    let bare_url = format!("../{}", bare.file_name().unwrap().to_string_lossy());
    svc.remote_add(&r, "origin", &bare_url).unwrap();
    svc.new_branch(&r, "old-name", None, true).unwrap();
    fs::write(dir.join("src/old.txt"), "old\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "on remote", 1_700_000_120);
    must(&dir, &["push", "-u", "origin", "old-name"]);
    must(&dir, &["fetch", "origin"]);

    // Same name is rejected up front.
    let err = svc.rename_remote_branch(&r, "origin", "old-name", "old-name").unwrap_err();
    assert!(err.to_string().contains("matches the old one"), "{err}");
    let err = svc.rename_remote_branch(&r, "origin", "old-name", "   ").unwrap_err();
    assert!(err.to_string().contains("branch name"), "{err}");

    svc.rename_remote_branch(&r, "origin", "old-name", "new-name").unwrap();
    let heads = String::from_utf8_lossy(&git(&bare, &["ls-remote", "--heads", "."]).stdout).to_string();
    assert!(!heads.contains("old-name"), "{heads}");
    assert!(heads.contains("refs/heads/new-name"), "{heads}");
    let heads_dir = String::from_utf8_lossy(&git(&dir, &["ls-remote", "--heads", "origin"]).stdout).to_string();
    assert!(heads_dir.contains("refs/heads/new-name"), "{heads_dir}");
    assert!(!heads_dir.contains("refs/heads/old-name"), "{heads_dir}");

    // The stale tracking ref was pruned; the local branch is untouched.
    let remotes = String::from_utf8_lossy(&git(&dir, &["branch", "-r"]).stdout).to_string();
    assert!(!remotes.contains("origin/old-name"), "{remotes}");
    let locals = String::from_utf8_lossy(&git(&dir, &["branch", "--format=%(refname:short)"]).stdout).to_string();
    assert!(locals.contains("old-name"), "{locals}");

    let _ = fs::remove_dir_all(&bare);
}

#[test]
fn submodule_update_args_map_the_dialog_options_onto_git_flags() {
    let none = SubmoduleUpdateOptions::default();
    assert_eq!(submodule_update_args(&[], &none), ["submodule", "update"]);
    assert_eq!(
        submodule_update_args(
            &[],
            &SubmoduleUpdateOptions { init: true, remote: true, recursive: true, force: true, depth: None },
        ),
        ["submodule", "update", "--init", "--remote", "--recursive", "--force"]
    );
    // A blank depth is dropped, a numeric depth is forwarded as two args,
    // and paths are guarded behind "--".
    let depth = SubmoduleUpdateOptions { depth: Some(" 5 ".into()), ..Default::default() };
    assert_eq!(
        submodule_update_args(&["sub-a".to_string(), "sub b".to_string()], &depth),
        ["submodule", "update", "--depth", "5", "--", "sub-a", "sub b"]
    );
    let blank = SubmoduleUpdateOptions { depth: Some("  ".into()), ..Default::default() };
    assert_eq!(submodule_update_args(&[], &blank), ["submodule", "update"]);

    // On a repository without submodules the update and the sync are no-ops
    // that still succeed.
    let dir = temp_repo("sub-upd");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    svc.submodule_update_with(&r, &[], &SubmoduleUpdateOptions { init: true, ..Default::default() }).unwrap();
    svc.submodule_sync_with(&r, &[]).unwrap();
}

#[test]
fn local_history_records_restores_and_recovers_deleted_files() {
    let dir = temp_repo("local-history");
    let (svc, r) = (GitCliService::new("git"), open(&dir));

    // Baseline content, committed so the file is tracked.
    fs::write(dir.join("src/app.rs"), "fn main() {}\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "base", 1_700_000_120);

    // Unchanged files are not recorded twice.
    let n = svc.local_history_snapshot(&r, &["src/app.rs".into()], "Before commit", 0).unwrap();
    assert_eq!(n, 1);
    let n = svc.local_history_snapshot(&r, &["src/app.rs".into()], "Before commit", 0).unwrap();
    assert_eq!(n, 0);
    let entries = svc.local_history_list(&r, "src/app.rs").unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].label, "Before commit");
    let id_base = entries[0].id.clone();

    // Modified content is recorded, listed newest first, and diffed.
    fs::write(dir.join("src/app.rs"), "fn main() { panic!() }\n").unwrap();
    let n = svc.local_history_snapshot(&r, &["src/app.rs".into()], "Before discard", 0).unwrap();
    assert_eq!(n, 1);
    let entries = svc.local_history_list(&r, "src/app.rs").unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].label, "Before discard");
    let diff = svc.local_history_diff(&r, "src/app.rs", &id_base).unwrap();
    assert!(diff.contains("-fn main() {}"), "{diff}");
    assert!(diff.contains("+fn main() { panic!() }"), "{diff}");
    assert!(diff.contains("(snapshot)"), "{diff}");
    // Diffing the newest snapshot against the identical current file is empty.
    assert_eq!(svc.local_history_diff(&r, "src/app.rs", &entries[0].id).unwrap(), "");

    // Restore rewrites the working file. The pre-restore state was already the
    // newest snapshot, so content dedup adds no duplicate entry here.
    svc.local_history_restore(&r, "src/app.rs", &id_base, 0).unwrap();
    assert_eq!(fs::read_to_string(dir.join("src/app.rs")).unwrap(), "fn main() {}\n");
    let entries = svc.local_history_list(&r, "src/app.rs").unwrap();
    assert_eq!(entries.len(), 2);
    // A restore is itself revertible through the earlier snapshot, and that
    // second restore records the changed state as "Before restore".
    let panic_id = entries[0].id.clone();
    svc.local_history_restore(&r, "src/app.rs", &panic_id, 0).unwrap();
    assert_eq!(fs::read_to_string(dir.join("src/app.rs")).unwrap(), "fn main() { panic!() }\n");
    let entries = svc.local_history_list(&r, "src/app.rs").unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].label, "Before restore");
    // Back to the base content for the deleted-file section.
    svc.local_history_restore(&r, "src/app.rs", &id_base, 0).unwrap();
    assert_eq!(fs::read_to_string(dir.join("src/app.rs")).unwrap(), "fn main() {}\n");

    // A deleted file is no longer snapshotted, but earlier entries still
    // restore it, byte for byte.
    fs::remove_file(dir.join("src/app.rs")).unwrap();
    let n = svc.local_history_snapshot(&r, &["src/app.rs".into()], "Before commit", 0).unwrap();
    assert_eq!(n, 0);
    assert_eq!(svc.local_history_diff(&r, "src/app.rs", &entries[0].id).unwrap(), "");
    svc.local_history_restore(&r, "src/app.rs", &id_base, 0).unwrap();
    assert_eq!(fs::read_to_string(dir.join("src/app.rs")).unwrap(), "fn main() {}\n");

    // known_paths lists the file; ids are validated before any file access.
    assert!(svc.local_history_paths(&r).unwrap().contains(&"src/app.rs".to_string()));
    let err = svc.local_history_read(&r, "src/app.rs", "../../etc").unwrap_err();
    assert!(err.to_string().contains("invalid local history id"), "{err}");
    let err = svc.local_history_read(&r, "src/app.rs", "999").unwrap_err();
    assert!(err.to_string().contains("not found"), "{err}");
}

