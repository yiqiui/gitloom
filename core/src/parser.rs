//! Parsers for the machine-readable output of git commands.

use std::collections::HashMap;

use crate::error::{Error, Result};
use crate::model::*;

const US: char = '\x01';

/// Log format: fields separated by unit separators, records by NUL (`-z`).
pub const LOG_FORMAT: &str = "%H%x01%P%x01%an%x01%ae%x01%at%x01%cn%x01%ce%x01%ct%x01%D%x01%s%x01%b";
pub const BRANCH_FORMAT: &str = "%(refname:short)%01%(refname)%01%(objectname)%01%(HEAD)%01%(upstream:short)%01%(upstream:track)%01%(committerdate:unix)%01%(contents:subject)%01%(symref)";
pub const TAG_FORMAT: &str = "%(refname:short)%01%(objectname)%01%(objecttype)%01%(creatordate:unix)%01%(taggername)%01%(*objectname)";
pub const STASH_FORMAT: &str = "%gd%x01%H%x01%P%x01%ct%x01%gs%x01%an";

fn num(s: &str) -> i64 {
    s.trim().parse().unwrap_or(0)
}

fn parse_commit_fields(f: &[&str]) -> Commit {
    Commit {
        hash: f[0].trim().to_string(),
        parents: f[1].split_whitespace().map(str::to_string).collect(),
        author_name: f[2].to_string(),
        author_email: f[3].to_string(),
        author_time: num(f[4]),
        committer_name: f[5].to_string(),
        committer_email: f[6].to_string(),
        commit_time: num(f[7]),
        refs: if f[8].is_empty() {
            Vec::new()
        } else {
            f[8].split(", ").map(str::to_string).collect()
        },
        subject: f[9].to_string(),
        body: f[10].trim_end().to_string(),
    }
}

pub fn parse_log(input: &str) -> Result<Vec<Commit>> {
    let mut out = Vec::new();
    for rec in input.split('\0') {
        if rec.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = rec.split(US).collect();
        if f.len() < 11 {
            return Err(Error::Parse(format!("log record with {} fields", f.len())));
        }
        out.push(parse_commit_fields(&f));
    }
    Ok(out)
}

/// `git log -z --follow --name-status` with the format ending in `0x02`. With `-z` every field is
/// its own NUL-terminated token: a commit record, then per changed file a status token (`M`,
/// `R100`) followed by one path, or two for renames and copies.
pub fn parse_history(input: &str) -> Result<Vec<HistoryEntry>> {
    let toks: Vec<&str> = input.split('\0').collect();
    let mut out: Vec<HistoryEntry> = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        if let Some((fields, _)) = toks[i].split_once('\x02') {
            let f: Vec<&str> = fields.split(US).collect();
            if f.len() < 11 {
                return Err(Error::Parse(format!("history record with {} fields", f.len())));
            }
            out.push(HistoryEntry { commit: parse_commit_fields(&f), change: None });
            i += 1;
            continue;
        }
        // git puts a newline after each commit record; it lands in front of the first status.
        let status = toks[i].trim_start_matches('\n');
        let is_status = status
            .chars()
            .next()
            .is_some_and(|c| "MADRCTUXB".contains(c))
            && status[1..].chars().all(|c| c.is_ascii_digit())
            && status.len() <= 4;
        if is_status {
            let want = if status.starts_with(['R', 'C']) { 2 } else { 1 };
            let mut paths = Vec::new();
            while i + 1 < toks.len() && paths.len() < want {
                i += 1;
                if !toks[i].trim().is_empty() {
                    paths.push(toks[i].to_string());
                }
            }
            let change = match paths.as_slice() {
                [one] => Some(FileChange { status: status.chars().next().unwrap_or('M'), path: one.clone(), old_path: None }),
                [old, new] => Some(FileChange { status: status.chars().next().unwrap_or('R'), path: new.clone(), old_path: Some(old.clone()) }),
                _ => None,
            };
            if let Some(last) = out.last_mut() {
                if last.change.is_none() {
                    last.change = change;
                }
            }
        }
        i += 1;
    }
    Ok(out)
}

pub fn parse_name_status(input: &str) -> Result<Vec<FileChange>> {
    let mut out = Vec::new();
    for line in input.lines().filter(|l| !l.trim().is_empty()) {
        let mut it = line.splitn(3, '\t');
        let status = it
            .next()
            .and_then(|s| s.chars().next())
            .ok_or_else(|| Error::Parse(format!("name-status line {line:?}")))?;
        let first = it.next().unwrap_or("").to_string();
        let second = it.next().map(str::to_string);
        match (status, second) {
            ('R', Some(to)) | ('C', Some(to)) => out.push(FileChange {
                status,
                path: to,
                old_path: Some(first),
            }),
            _ => out.push(FileChange {
                status,
                path: first,
                old_path: None,
            }),
        }
    }
    Ok(out)
}

/// `git status --porcelain=v2 -z --branch`.
pub fn parse_status(input: &[u8]) -> Result<RepoStatus> {
    let mut st = RepoStatus::default();
    let mut toks = input
        .split(|b| *b == 0)
        .filter(|t| !t.is_empty())
        .map(|t| String::from_utf8_lossy(t).into_owned());
    while let Some(tok) = toks.next() {
        if let Some(v) = tok.strip_prefix("# branch.head ") {
            if v == "(detached)" {
                st.detached = true;
            } else {
                st.branch = Some(v.to_string());
            }
        } else if let Some(v) = tok.strip_prefix("# branch.oid ") {
            if v != "(initial)" {
                st.oid = Some(v.to_string());
            }
        } else if let Some(v) = tok.strip_prefix("# branch.upstream ") {
            st.upstream = Some(v.to_string());
        } else if let Some(v) = tok.strip_prefix("# branch.ab ") {
            for part in v.split(' ') {
                if let Some(n) = part.strip_prefix('+') {
                    st.ahead = n.parse().unwrap_or(0);
                } else if let Some(n) = part.strip_prefix('-') {
                    st.behind = n.parse().unwrap_or(0);
                }
            }
        } else if tok.starts_with("# ") || tok.starts_with("! ") {
            continue;
        } else if let Some(p) = tok.strip_prefix("? ") {
            st.files.push(FileEntry {
                path: p.to_string(),
                old_path: None,
                index: '?',
                work: '?',
            });
        } else {
            let bad = || Error::Parse(format!("status record {tok:?}"));
            let (kind, rest) = tok.split_once(' ').ok_or_else(bad)?;
            let (xy, rest) = rest.split_once(' ').ok_or_else(bad)?;
            let mut chars = xy.chars();
            let (x, y) = (chars.next().unwrap_or('.'), chars.next().unwrap_or('.'));
            // 1: sub mH mI mW hH hI path, 2 adds a score, u has three stages.
            let fields = match kind {
                "1" => 7,
                "2" => 8,
                "u" => 9,
                _ => return Err(bad()),
            };
            let parts: Vec<&str> = rest.splitn(fields, ' ').collect();
            if parts.len() != fields {
                return Err(bad());
            }
            let old_path = if kind == "2" { toks.next() } else { None };
            st.files.push(FileEntry {
                path: parts[fields - 1].to_string(),
                old_path,
                index: x,
                work: y,
            });
        }
    }
    Ok(st)
}

fn parse_track(s: &str) -> (u32, u32, bool) {
    let inner = s.trim_matches(|c| c == '[' || c == ']');
    let mut r = (0, 0, false);
    for part in inner.split(", ") {
        if let Some(n) = part.strip_prefix("ahead ") {
            r.0 = n.parse().unwrap_or(0);
        } else if let Some(n) = part.strip_prefix("behind ") {
            r.1 = n.parse().unwrap_or(0);
        } else if part == "gone" {
            r.2 = true;
        }
    }
    r
}

pub fn parse_branches(input: &str) -> Result<Vec<Branch>> {
    let mut out = Vec::new();
    for line in input.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split(US).collect();
        if f.len() < 8 {
            return Err(Error::Parse(format!("branch record with {} fields", f.len())));
        }
        let full = f[1].trim().to_string();
        let is_remote = full.starts_with("refs/remotes/");
        // refs/remotes/origin/HEAD is a symbolic alias for the remote's
        // default branch. Git prints its short name as "origin", which made
        // the Branches page show a fake branch next to origin/main.
        if f.get(8).is_some_and(|value| !value.trim().is_empty()) {
            continue;
        }
        let (ahead, behind, gone) = parse_track(f[5]);
        out.push(Branch {
            name: f[0].trim().to_string(),
            r#ref: full,
            is_remote,
            remote: if is_remote { f[0].split('/').next().map(str::to_string) } else { None },
            head: f[2].trim().to_string(),
            current: f[3].trim() == "*",
            upstream: if f[4].is_empty() { None } else { Some(f[4].to_string()) },
            ahead,
            behind,
            gone,
            time: num(f[6]),
            subject: f[7].to_string(),
            worktree: false,
        });
    }
    Ok(out)
}

pub fn parse_tags(input: &str) -> Result<Vec<Tag>> {
    let mut out = Vec::new();
    for line in input.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split(US).collect();
        if f.len() < 6 {
            return Err(Error::Parse(format!("tag record with {} fields", f.len())));
        }
        let annotated = f[2] == "tag";
        out.push(Tag {
            name: f[0].trim().to_string(),
            hash: f[1].trim().to_string(),
            commit: if annotated { f[5].trim().to_string() } else { f[1].trim().to_string() },
            annotated,
            time: num(f[3]),
            tagger: f[4].to_string(),
        });
    }
    Ok(out)
}

pub fn parse_stashes(input: &str) -> Result<Vec<Stash>> {
    let mut out = Vec::new();
    for line in input.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split(US).collect();
        if f.len() < 6 {
            return Err(Error::Parse(format!("stash record with {} fields", f.len())));
        }
        let index = f[0]
            .trim_start_matches("stash@{")
            .trim_end_matches('}')
            .parse()
            .unwrap_or(out.len());
        out.push(Stash {
            index,
            hash: f[1].trim().to_string(),
            parents: f[2].split_whitespace().map(str::to_string).collect(),
            time: num(f[3]),
            message: f[4].to_string(),
            author: f[5].to_string(),
        });
    }
    Ok(out)
}

pub fn parse_remotes(input: &str) -> Vec<Remote> {
    let mut out: Vec<Remote> = Vec::new();
    for line in input.lines().filter(|l| !l.trim().is_empty()) {
        let Some((name, rest)) = line.split_once('\t') else {
            continue;
        };
        let url = rest
            .trim_end_matches(" (push)")
            .trim_end_matches(" (fetch)")
            .trim()
            .to_string();
        match out.iter_mut().find(|r| r.name == name) {
            Some(r) => {
                if rest.ends_with("(push)") {
                    r.push_url = url;
                } else {
                    r.fetch_url = url;
                }
            }
            None => out.push(Remote {
                name: name.to_string(),
                fetch_url: if rest.ends_with("(push)") { String::new() } else { url.clone() },
                push_url: if rest.ends_with("(push)") { url } else { String::new() },
            }),
        }
    }
    for r in &mut out {
        if r.push_url.is_empty() {
            r.push_url = r.fetch_url.clone();
        }
        if r.fetch_url.is_empty() {
            r.fetch_url = r.push_url.clone();
        }
    }
    out
}

pub fn parse_worktrees(input: &str) -> Vec<Worktree> {
    let mut out = Vec::new();
    let mut cur: Option<Worktree> = None;
    for line in input.lines() {
        if line.trim().is_empty() {
            if let Some(w) = cur.take() {
                out.push(w);
            }
            continue;
        }
        let (k, v) = line.split_once(' ').unwrap_or((line, ""));
        let w = cur.get_or_insert_with(Worktree::default);
        match k {
            "worktree" => w.path = v.to_string(),
            "HEAD" => w.head = v.to_string(),
            "branch" => w.branch = v.strip_prefix("refs/heads/").map(str::to_string),
            "detached" => w.detached = true,
            "bare" => w.bare = true,
            "locked" => w.locked = true,
            "prunable" => w.prunable = true,
            _ => {}
        }
    }
    out.extend(cur.take());
    if let Some(first) = out.first_mut() {
        first.main = true;
    }
    out
}

/// `git blame --porcelain`.
pub fn parse_blame(input: &str) -> Result<Vec<BlameLine>> {
    let mut out = Vec::new();
    let mut meta: HashMap<&str, (String, String, i64, String)> = HashMap::new();
    let mut lines = input.lines();
    while let Some(line) = lines.next() {
        if line.is_empty() {
            continue;
        }
        let mut it = line.split(' ');
        let sha = it.next().unwrap_or("").trim();
        let final_no: usize = it.nth(1).unwrap_or("0").parse().unwrap_or(0);
        if sha.len() < 7 {
            return Err(Error::Parse(format!("blame header {line:?}")));
        }
        let known = meta.contains_key(sha);
        let (mut author, mut mail, mut time, mut summary) = (String::new(), String::new(), 0i64, String::new());
        let mut content = String::new();
        for l in lines.by_ref() {
            if let Some(c) = l.strip_prefix('\t') {
                content = c.to_string();
                break;
            }
            if known {
                continue;
            }
            if let Some(v) = l.strip_prefix("author ") {
                author = v.to_string();
            } else if let Some(v) = l.strip_prefix("author-mail ") {
                mail = v.trim().trim_matches('<').trim_matches('>').to_string();
            } else if let Some(v) = l.strip_prefix("author-time ") {
                time = num(v);
            } else if let Some(v) = l.strip_prefix("summary ") {
                summary = v.to_string();
            }
        }
        if let Some(m) = meta.get(sha) {
            (author, mail, time, summary) = m.clone();
        } else {
            meta.insert(sha, (author.clone(), mail.clone(), time, summary.clone()));
        }
        out.push(BlameLine {
            hash: sha.to_string(),
            author,
            author_mail: mail,
            time,
            summary,
            line_no: final_no,
            content,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_status_v2() {
        let raw = b"# branch.oid abc123\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\0\
            1 .M N... 100644 100644 100644 h1 h2 src/a.txt\0\
            1 M. N... 100644 100644 100644 h1 h2 src/b.txt\0\
            2 R. N... 100644 100644 100644 h1 h2 R100 new.txt\0old.txt\0\
            ? src/new.txt\0\
            u UU N... 100644 100644 100644 100644 h1 h2 h3 src/c.txt\0";
        let st = parse_status(raw).unwrap();
        assert_eq!(st.branch.as_deref(), Some("main"));
        assert_eq!((st.ahead, st.behind), (2, 1));
        assert_eq!(st.files.len(), 5);
        assert!(st.files[0].work_changed() && !st.files[0].staged());
        assert!(st.files[1].staged() && !st.files[1].work_changed());
        assert_eq!(st.files[2].old_path.as_deref(), Some("old.txt"));
        assert!(st.files[3].untracked());
        assert!(st.files[4].conflicted());
        assert_eq!(st.conflicts(), vec!["src/c.txt"]);
    }

    #[test]
    fn parses_log_records() {
        // \x00 disambiguates the null separator from the following digit of a timestamp.
        let raw = "h1\0p1\0Alice\0a@x.io\x0010\0Alice\0a@x.io\x0011\0HEAD -> main, tag: v1\0Subject\0Body line".to_string();
        let commits = parse_log(&raw.replace('\0', &US.to_string())).unwrap();
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].parents, vec!["p1"]);
        assert_eq!(commits[0].subject, "Subject");
        assert_eq!(commits[0].body, "Body line");
        assert_eq!(commits[0].clean_refs(), vec!["main", "tag: v1"]);
    }

    #[test]
    fn parses_name_status() {
        let files = parse_name_status("M\tsrc/a.txt\nR100\told.txt\tnew.txt\nA\tc.txt\n").unwrap();
        assert_eq!(files.len(), 3);
        assert_eq!((files[1].status, files[1].old_path.as_deref()), ('R', Some("old.txt")));
    }

    #[test]
    fn parses_branch_tracking() {
        let raw = "main\0refs/heads/main\0abcdef\0*\0origin/main\0[ahead 1, behind 3]\x0017000000000\0Subject".to_string();
        let b = parse_branches(&raw.replace('\0', &US.to_string())).unwrap();
        assert!(b[0].current);
        assert_eq!((b[0].ahead, b[0].behind, b[0].gone), (1, 3, false));
    }

    #[test]
    fn parses_branch_skips_symbolic_remote_head() {
        let raw = (
            "main\0refs/heads/main\0abcdef\0*\0\0\x0017000000000\0Subject\0\n\
             origin\0refs/remotes/origin/HEAD\0abcdef\0\0\0\x0017000000000\0Subject\0refs/remotes/origin/main"
        )
        .to_string();
        let b = parse_branches(&raw.replace('\0', &US.to_string())).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].name, "main");
    }

    #[test]
    fn parses_blame_porcelain() {
        let raw = "aaa1111 3 1 2\nauthor Bob\nauthor-mail <b@x.io>\nauthor-time 1700000000\nsummary First\n\tone\n\
            aaa1111 4 2\n\ttwo\n\
            bbb2222 9 3\nauthor Cindy\nauthor-mail <c@x.io>\nauthor-time 1700000001\nsummary Second\n\tthree\n";
        let lines = parse_blame(raw).unwrap();
        assert_eq!(lines.len(), 3);
        assert_eq!((lines[0].author.as_str(), lines[0].summary.as_str()), ("Bob", "First"));
        assert_eq!(lines[1].author, "Bob");
        assert_eq!((lines[2].author.as_str(), lines[2].content.as_str()), ("Cindy", "three"));
    }
}
