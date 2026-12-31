//! File-level local history, independent of git commits: records snapshots of
//! working-tree files before destructive operations so their earlier content
//! can be reviewed and restored — including for deleted files.
//!
//! Storage lives inside the repository's git dir so it is automatically
//! ignored: `<git-dir>/gitloom/local-history/<encoded-path>/<nanos>.{meta,blob}`.
//! `meta` is two lines (repo-relative path, label); `blob` is the exact bytes.

use crate::error::{Error, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Newest entries kept per file when no explicit retention is configured.
pub const DEFAULT_MAX_ENTRIES_PER_FILE: usize = 50;
/// Total storage cap across the repository; oldest snapshots are pruned first.
const MAX_TOTAL_BYTES: u64 = 32 * 1024 * 1024;
/// Files larger than this are never snapshotted (keeps recording cheap).
const MAX_SNAPSHOT_FILE_BYTES: u64 = 8 * 1024 * 1024;

/// Clamps a user-configured retention into a sane range; 0 means the default.
fn sanitize_keep(keep: usize) -> usize {
    match keep {
        0 => DEFAULT_MAX_ENTRIES_PER_FILE,
        1..=1000 => keep,
        _ => 1000,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalHistoryEntry {
    /// Repo-relative path with forward slashes (recovered from the meta file).
    pub path: String,
    /// Why the snapshot was taken, e.g. "Before commit".
    pub label: String,
    /// Snapshot id: unix nanos at record time (also the file stem).
    pub id: String,
    /// Blob size in bytes.
    pub size: u64,
}

fn store_root(git_dir: &Path) -> PathBuf {
    git_dir.join("gitloom").join("local-history")
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Encodes a repo-relative path into one directory-name-safe component.
/// Alphanumerics, `-`, `_` and `.` are kept; everything else is percent-encoded.
/// Over-long names are truncated and suffixed with a 64-bit hash; the meta file
/// still carries the real path so collisions only merge, never lose, entries.
fn encode_path(path: &str) -> String {
    let mut out = String::new();
    for &b in path.as_bytes() {
        let c = b as char;
        if b.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
            out.push(c);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    if out.len() > 100 {
        let hash = format!("{:016x}", fnv1a64(path.as_bytes()));
        out.truncate(60);
        out.push('-');
        out.push_str(&hash);
    }
    out
}

fn dir_for(git_dir: &Path, path: &str) -> PathBuf {
    store_root(git_dir).join(encode_path(path))
}

fn now_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn repo_path(repo_root: &Path, path: &str) -> PathBuf {
    repo_root.join(path.split('/').collect::<PathBuf>())
}

/// Rejects ids that are not pure digits (guards against path traversal).
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
}

fn parse_entries(dir: &Path, path: &str) -> Result<Vec<LocalHistoryEntry>> {
    let mut out = Vec::new();
    let Ok(files) = fs::read_dir(dir) else {
        return Ok(out);
    };
    for entry in files.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("meta") {
            continue;
        }
        let Ok(meta) = fs::read_to_string(&p) else {
            continue;
        };
        let mut lines = meta.lines();
        let (Some(meta_path), label) = (lines.next(), lines.next().unwrap_or("").to_string()) else {
            continue;
        };
        if meta_path != path {
            continue; // encoded-name collision with a different real path
        }
        let Some(id) = p.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let size = p.with_extension("blob").metadata().map(|m| m.len()).unwrap_or(0);
        out.push(LocalHistoryEntry {
            path: path.to_string(),
            label,
            id: id.to_string(),
            size,
        });
    }
    out.sort_by(|a, b| b.id.cmp(&a.id)); // newest first
    Ok(out)
}

/// Removes the oldest entries (both files) past the per-file cap.
fn prune_dir(dir: &Path, keep: usize) -> Result<()> {
    let keep = sanitize_keep(keep);
    let Ok(files) = fs::read_dir(dir) else {
        return Ok(());
    };
    let mut stems: Vec<String> = files
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            (p.extension().and_then(|x| x.to_str()) == Some("blob"))
                .then(|| p.file_stem().and_then(|s| s.to_str()).map(|s| s.to_owned()))
                .flatten()
        })
        .collect();
    if stems.len() <= keep {
        return Ok(());
    }
    stems.sort();
    let excess = stems.len() - keep;
    for stem in &stems[..excess] {
        let _ = fs::remove_file(dir.join(format!("{stem}.blob")));
        let _ = fs::remove_file(dir.join(format!("{stem}.meta")));
    }
    Ok(())
}

/// Enforces the total-storage cap by deleting the oldest blobs repository-wide.
fn enforce_total_cap(git_dir: &Path) -> Result<()> {
    let root = store_root(git_dir);
    let mut blobs: Vec<(String, PathBuf, u64)> = Vec::new();
    let Ok(dirs) = fs::read_dir(&root) else {
        return Ok(());
    };
    for dir in dirs.flatten() {
        let dir_path = dir.path();
        if !dir_path.is_dir() {
            continue;
        }
        if let Ok(files) = fs::read_dir(&dir_path) {
            for f in files.flatten() {
                let p = f.path();
                if p.extension().and_then(|e| e.to_str()) != Some("blob") {
                    continue;
                }
                if let (Some(stem), Ok(meta)) =
                    (p.file_stem().and_then(|s| s.to_str()), f.metadata())
                {
                    blobs.push((stem.to_string(), p, meta.len()));
                }
            }
        }
    }
    let mut total: u64 = blobs.iter().map(|(_, _, size)| *size).sum();
    if total <= MAX_TOTAL_BYTES {
        return Ok(());
    }
    blobs.sort_by(|a, b| a.0.cmp(&b.0)); // oldest ids first
    for (stem, blob, size) in &blobs {
        if total <= MAX_TOTAL_BYTES {
            break;
        }
        let _ = fs::remove_file(blob);
        if let Some(parent) = blob.parent() {
            let _ = fs::remove_file(parent.join(format!("{stem}.meta")));
        }
        total = total.saturating_sub(*size);
    }
    Ok(())
}

/// Records one snapshot for `path` unless the file is missing, too large, or
/// unchanged since the newest snapshot. `keep` is the per-file retention (0 =
/// default). Returns the new entry, if any.
pub fn snapshot(
    git_dir: &Path,
    repo_root: &Path,
    path: &str,
    label: &str,
    keep: usize,
) -> Result<Option<LocalHistoryEntry>> {
    let full = repo_path(repo_root, path);
    let Ok(meta) = fs::metadata(&full) else {
        return Ok(None); // deleted files are simply not snapshotted
    };
    if !meta.is_file() || meta.len() > MAX_SNAPSHOT_FILE_BYTES {
        return Ok(None);
    }
    let bytes = fs::read(&full)?;
    let dir = dir_for(git_dir, path);
    // Skip when identical to the newest snapshot.
    if let Some(newest) = parse_entries(&dir, path)?.first() {
        if matches!(fs::read(dir.join(format!("{}.blob", newest.id))), Ok(prev) if prev == bytes) {
            return Ok(None);
        }
    }
    fs::create_dir_all(&dir)?;
    let mut nanos = now_nanos();
    let id = loop {
        let candidate = format!("{nanos}");
        if !dir.join(format!("{candidate}.blob")).exists() {
            break candidate;
        }
        nanos += 1;
    };
    fs::write(dir.join(format!("{id}.blob")), &bytes)?;
    fs::write(dir.join(format!("{id}.meta")), format!("{path}\n{label}"))?;
    let entry = LocalHistoryEntry {
        path: path.to_string(),
        label: label.to_string(),
        id,
        size: bytes.len() as u64,
    };
    prune_dir(&dir, keep)?;
    enforce_total_cap(git_dir)?;
    Ok(Some(entry))
}

/// Snapshots many paths under one label; returns how many new snapshots landed.
pub fn snapshot_all(
    git_dir: &Path,
    repo_root: &Path,
    paths: &[String],
    label: &str,
    keep: usize,
) -> Result<usize> {
    let mut count = 0;
    for path in paths {
        if snapshot(git_dir, repo_root, path, label, keep)?.is_some() {
            count += 1;
        }
    }
    Ok(count)
}

/// Lists a file's snapshots, newest first.
pub fn list(git_dir: &Path, path: &str) -> Result<Vec<LocalHistoryEntry>> {
    parse_entries(&dir_for(git_dir, path), path)
}

/// Location of a snapshot's blob, validating the id.
pub fn blob_path(git_dir: &Path, path: &str, id: &str) -> Result<PathBuf> {
    if !valid_id(id) {
        return Err(Error::Invalid("invalid local history id".into()));
    }
    let blob = dir_for(git_dir, path).join(format!("{id}.blob"));
    if !blob.is_file() {
        return Err(Error::Invalid(format!("local history entry {id} not found")));
    }
    Ok(blob)
}

/// Reads a snapshot's exact bytes.
pub fn read(git_dir: &Path, path: &str, id: &str) -> Result<Vec<u8>> {
    Ok(fs::read(blob_path(git_dir, path, id)?)?)
}

/// Restores a snapshot's bytes over the working file. The current content
/// (when present) is recorded first, so a restore is itself revertible.
pub fn restore(
    git_dir: &Path,
    repo_root: &Path,
    path: &str,
    id: &str,
    keep: usize,
) -> Result<()> {
    let bytes = read(git_dir, path, id)?;
    let _ = snapshot(git_dir, repo_root, path, "Before restore", keep);
    let full = repo_path(repo_root, path);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&full, &bytes)?;
    Ok(())
}

/// Every distinct path that has at least one snapshot (for recovering deleted
/// files). Paths no longer on disk can still be restored.
pub fn known_paths(git_dir: &Path) -> Result<Vec<String>> {
    let root = store_root(git_dir);
    let mut paths: Vec<String> = Vec::new();
    let Ok(dirs) = fs::read_dir(&root) else {
        return Ok(paths);
    };
    for dir in dirs.flatten() {
        let dir_path = dir.path();
        if !dir_path.is_dir() {
            continue;
        }
        if let Ok(files) = fs::read_dir(&dir_path) {
            for f in files.flatten() {
                let p = f.path();
                if p.extension().and_then(|e| e.to_str()) != Some("meta") {
                    continue;
                }
                if let Ok(meta) = fs::read_to_string(&p) {
                    if let Some(path) = meta.lines().next() {
                        if !path.is_empty() && !paths.iter().any(|x| x == path) {
                            paths.push(path.to_string());
                        }
                    }
                }
            }
        }
    }
    paths.sort();
    Ok(paths)
}

/// Drops the entire local-history store (used by tests and future cleanup UI).
pub fn clear(git_dir: &Path) -> Result<()> {
    let _ = fs::remove_dir_all(store_root(git_dir));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_paths_safely() {
        assert_eq!(encode_path("src/app.rs"), "src%2Fapp.rs");
        assert_eq!(encode_path("a b"), "a%20b");
        // Unicode is percent-encoded byte-by-byte (UTF-8).
        assert_eq!(encode_path("a中"), "a%E4%B8%AD");
        // Long paths are truncated and suffixed with a 16-hex-digit hash.
        let long = "a".repeat(200);
        let enc = encode_path(&long);
        assert_eq!(enc.len(), 60 + 1 + 16);
        assert!(enc.starts_with(&long[..60]));
        assert!(enc.ends_with(&format!("-{:016x}", fnv1a64(long.as_bytes()))));
    }

    #[test]
    fn fnv_is_stable() {
        assert_eq!(fnv1a64(b""), 0xcbf29ce484222325);
        assert_eq!(fnv1a64(b"a"), 0xaf63dc4c8601ec8c);
    }

    #[test]
    fn prunes_past_the_per_file_cap() {
        // Same base as the integration tests: %TEMP% is not writable here, and
        // a per-run name avoids stale delete-pending directories.
        let tmp = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/test-tmp")
            .join(format!("gitloom-lh-unit-{}-{}", std::process::id(), now_nanos()));
        fs::create_dir_all(&tmp).unwrap();
        let file = tmp.join("f.txt");
        fs::write(&file, "x").unwrap();
        let mut recorded = 0;
        for i in 0..(DEFAULT_MAX_ENTRIES_PER_FILE + 5) {
            fs::write(&file, format!("v{i}")).unwrap();
            if snapshot(&tmp, &tmp, "f.txt", "test", 0).unwrap().is_some() {
                recorded += 1;
            }
        }
        assert_eq!(recorded, DEFAULT_MAX_ENTRIES_PER_FILE + 5);
        let kept = list(&tmp, "f.txt").unwrap();
        assert_eq!(kept.len(), DEFAULT_MAX_ENTRIES_PER_FILE);
        // The newest snapshot survived the prune.
        assert_eq!(read(&tmp, "f.txt", &kept[0].id).unwrap(), b"v54");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn custom_retention_is_respected_and_clamped() {
        let tmp = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/test-tmp")
            .join(format!("gitloom-lh-unit-{}-{}", std::process::id(), now_nanos()));
        fs::create_dir_all(&tmp).unwrap();
        let file = tmp.join("f.txt");
        fs::write(&file, "x").unwrap();
        for i in 0..4 {
            fs::write(&file, format!("v{i}")).unwrap();
            let _ = snapshot(&tmp, &tmp, "f.txt", "test", 2).unwrap();
        }
        assert_eq!(list(&tmp, "f.txt").unwrap().len(), 2);
        // Out-of-range retention clamps to 1000, not to the default.
        assert_eq!(sanitize_keep(0), DEFAULT_MAX_ENTRIES_PER_FILE);
        assert_eq!(sanitize_keep(2), 2);
        assert_eq!(sanitize_keep(999_999), 1000);
        let _ = fs::remove_dir_all(&tmp);
    }
}

