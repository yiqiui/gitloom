//! End-to-end checks against a real git executable.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use gitloom_core::diff;
use gitloom_core::graph;
use gitloom_core::model::*;
use gitloom_core::service::{CommitOptions, GitCliService, LogQuery, Progress, RepoService};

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

fn commit(dir: &Path, message: &str, date: u32) {
    let d = format!("{date} +0000");
    let out = Command::new("git")
        .args(["commit", "-q", "-m", message])
        .current_dir(dir)
        .env("GIT_AUTHOR_DATE", &d)
        .env("GIT_COMMITTER_DATE", &d)
        .output()
        .unwrap();
    assert!(out.status.success());
}

fn temp_repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gitloom-it-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    must(&dir, &["init", "-q", "--initial-branch=main"]);
    must(&dir, &["config", "user.email", "tester@example.com"]);
    must(&dir, &["config", "user.name", "Tester"]);
    must(&dir, &["config", "commit.gpgsign", "false"]);
    // Git for Windows defaults to autocrlf; the tests compare exact bytes.
    must(&dir, &["config", "core.autocrlf", "false"]);
    fs::write(dir.join("src/a.txt"), "one\ntwo\nthree\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "first", 1_700_000_000);
    dir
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
fn blame_and_history_follow_renames() {
    let dir = temp_repo("blame");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    fs::write(dir.join("src/a.txt"), "one\ntwo\nTHREE\n").unwrap();
    must(&dir, &["add", "."]);
    commit(&dir, "third line", 1_700_000_100);
    let blame = svc.blame(&r, "src/a.txt", None).unwrap();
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
fn worktree_tag_remote_end_to_end() {
    let dir = temp_repo("wt-remote-tag");
    let (svc, r) = (GitCliService::new("git"), open(&dir));
    let bare = dir.parent().unwrap().join(format!("gitloom-it-{}-bare.git", std::process::id()));
    let _ = fs::remove_dir_all(&bare);
    must(dir.parent().unwrap(), &["init", "--bare", "-q", bare.to_str().unwrap()]);
    svc.remote_add(&r, "origin", bare.to_str().unwrap()).unwrap();
    let remotes = svc.remotes(&r).unwrap();
    assert_eq!(remotes.len(), 1);
    svc.remote_set_url(&r, "origin", bare.to_str().unwrap(), Some(bare.to_str().unwrap())).unwrap();
    let remotes = svc.remotes(&r).unwrap();
    assert_eq!(remotes[0].fetch_url, bare.to_str().unwrap());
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
