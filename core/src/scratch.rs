//! Short-lived scratch files and directories.
//!
//! `std::env::temp_dir()` can return an MSYS-style path (for example `/tmp`)
//! when a Windows process is launched from a Git Bash shell. Native Windows
//! tools cannot use such a path, so every helper file is created through this
//! module, which prefers the platform temp directory and falls back to the
//! environment variables.

use std::path::PathBuf;

/// Candidate base directories for scratch data, most preferred first.
fn bases() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut push = |p: PathBuf| {
        if !p.as_os_str().is_empty() && !out.contains(&p) {
            out.push(p);
        }
    };
    // `dirs` 5 has no temp_dir(); the known Local AppData layout exists on
    // every Windows install and avoids MSYS-style TEMP values from Git Bash.
    if let Some(d) = dirs::data_local_dir() {
        push(d.join("Temp"));
    }
    for key in ["TEMP", "TMP"] {
        if let Ok(v) = std::env::var(key) {
            if !v.is_empty() {
                push(PathBuf::from(v));
            }
        }
    }
    push(std::env::temp_dir());
    // Some managed Windows machines refuse to create files in %TEMP% for
    // unknown executables, so keep user-local fallbacks.
    if let Ok(v) = std::env::var("XDG_CACHE_HOME") {
        if !v.is_empty() {
            push(PathBuf::from(v).join("gitloom"));
        }
    }
    if let Some(d) = dirs::cache_dir() {
        push(d.join("gitloom"));
    }
    if let Some(d) = dirs::data_local_dir() {
        push(d.join("gitloom").join("tmp"));
    }
    // Last resort: keep scratch files inside the working directory rather
    // than failing the operation outright.
    if let Ok(cwd) = std::env::current_dir() {
        push(cwd.join(".gitloom-tmp"));
    }
    out
}

/// A stable directory that lives for the whole process lifetime.
///
/// Used for helper files that are referenced by several git invocations, such
/// as the no-op editor. The first writable candidate base is used.
pub fn stable_dir(name: &str) -> Option<PathBuf> {
    for base in bases() {
        let dir = base.join(name);
        if std::fs::create_dir_all(&dir).is_ok() {
            return Some(dir);
        }
    }
    None
}

/// Creates a fresh, empty directory that can be used for helper files.
///
/// The directory name is unique per call, so concurrent operations never
/// collide. The caller owns the directory and should remove it when done.
pub fn scratch_dir(prefix: &str) -> std::io::Result<PathBuf> {    let stamp = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let name = format!("{prefix}-{stamp}");
    let mut last: Option<std::io::Error> = None;
    for base in bases() {
        let dir = base.join(&name);
        match std::fs::create_dir_all(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| {
        std::io::Error::other("no writable temporary directory is available")
    }))
}

/// Returns the path of a scratch file inside a freshly created directory.
///
/// The file itself is created empty so that callers can point other tools at
/// it. The containing directory is returned as well so it can be cleaned up.
pub fn scratch_file(prefix: &str, name: &str) -> std::io::Result<(PathBuf, PathBuf)> {
    let dir = scratch_dir(prefix)?;
    let file = dir.join(name);
    std::fs::write(&file, b"")?;
    Ok((dir, file))
}

#[cfg(test)]
mod tests {
    #[test]
    fn creates_a_usable_scratch_directory() {
        let dir = super::scratch_dir("gitloom-test").expect("a scratch directory is available");
        assert!(dir.is_dir());
        let file = dir.join("payload.txt");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "x");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn creates_a_scratch_file() {
        let (dir, file) = super::scratch_file("gitloom-test", "empty.tmp").unwrap();
        assert!(file.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
