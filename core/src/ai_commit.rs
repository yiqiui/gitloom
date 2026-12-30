//! AI-assisted commit message generation.
//!
//! Two engines are provided:
//! - [`generate_local`]: deterministic, offline Conventional Commits rules based on the diff,
//!   changed file list and current branch. Never touches the network or settings.
//! - [`generate_llm`]: OpenAI-compatible chat completions API called through the `curl` CLI
//!   (which ships with Windows 10+, macOS and most Linux distributions, avoiding a TLS stack).
//!
//! [`generate_commit_message`] wraps both and falls back to the local rules if the LLM call fails,
//! reporting why via [`GeneratedMessage::fallback_reason`].

use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};

/// Configuration for an OpenAI-compatible chat completions endpoint.
#[derive(Clone, Debug, Default)]
pub struct LlmConfig {
    pub endpoint: String,
    pub api_key: String,
    pub model: String,
}

/// Result of generating a commit message, describing which engine produced it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedMessage {
    pub text: String,
    /// `"llm"` when produced by the remote model, `"local"` when produced by offline rules.
    pub engine: &'static str,
    /// Populated when an LLM attempt failed and the local fallback was used.
    pub fallback_reason: Option<String>,
}

const SYSTEM_PROMPT: &str = "You write commit messages. Respond with ONLY a Conventional Commits message: \
a single imperative English subject line of at most 72 characters in the format type(scope): summary \
(scope optional, type one of feat, fix, docs, style, refactor, test, chore, ci, build), optionally followed \
by one blank line and a short bullet body of at most 5 bullets. Do not wrap the response in markdown code \
fences, do not surround it with quotes, and do not add explanations or commentary.";

const MAX_DIFF_CHARS: usize = 16_000;
const MAX_SUBJECT_CHARS: usize = 72;

/// Normalize a user-supplied base URL into a full `/chat/completions` URL.
///
/// - Already ending in `/chat/completions`: returned unchanged (modulo surrounding whitespace).
/// - Ending in `/` or `/v1` (with or without trailing slash): appends the remaining path segment.
/// - Any other base URL: appends `/chat/completions`.
pub fn normalize_endpoint(endpoint: &str) -> String {
    let mut base = endpoint.trim();
    while base.ends_with('/') && base.len() > 1 {
        base = &base[..base.len() - 1];
    }
    if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    }
}

/// Truncate a unified diff to at most `max_chars` characters, keeping whole file sections
/// (`diff --git ...` boundaries) where possible and a truncation marker at the end.
fn truncate_diff(diff: &str, max_chars: usize) -> String {
    if diff.chars().count() <= max_chars {
        return diff.to_string();
    }
    let marker = "\n... (diff truncated)\n";
    let marker_chars = marker.chars().count();
    let budget = max_chars.saturating_sub(marker_chars + 1);

    // Split into sections starting at each "diff --git " line.
    let mut sections: Vec<&str> = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    let mut offset = 0usize;
    for line in diff.split_inclusive('\n') {
        if line.starts_with("diff --git ") {
            starts.push(offset);
        }
        offset += line.len();
    }
    if starts.is_empty() {
        let clipped: String = diff.chars().take(budget).collect();
        let clipped = clip_to_line_boundary(&clipped);
        return format!("{clipped}{marker}");
    }
    for (i, start) in starts.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(diff.len());
        sections.push(&diff[*start..end]);
    }

    let prefix = &diff[..starts[0]];
    let mut out = String::new();
    if prefix.len() <= budget / 4 {
        out.push_str(prefix);
    }
    let mut added_any = false;
    for section in sections {
        let candidate_chars = out.chars().count() + section.chars().count();
        if candidate_chars <= budget {
            out.push_str(section);
            added_any = true;
        } else {
            break;
        }
    }
    if !added_any {
        // Even the first file section is too large: take its leading lines within budget.
        let remaining_budget = budget.saturating_sub(out.chars().count());
        let first: String = diff.chars().take(remaining_budget).collect();
        let clipped = clip_to_line_boundary(&first);
        return format!("{clipped}{marker}");
    }
    out.push_str(marker);
    out
}

fn clip_to_line_boundary(s: &str) -> &str {
    match s.rfind('\n') {
        Some(pos) if pos > 0 => &s[..pos],
        _ => s,
    }
}

/// Parse the stdout of a chat-completions response and extract the cleaned message content.
///
/// Kept pure (no process spawning) so it can be unit-tested directly.
pub fn parse_llm_response(stdout: &str) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(stdout).map_err(|e| {
        format!(
            "LLM returned invalid JSON ({e}): {}",
            snippet(stdout, 240)
        )
    })?;

    if let Some(err) = value.get("error").filter(|v| !v.is_null()) {
        if let Some(msg) = err.get("message").and_then(|m| m.as_str()) {
            return Err(format!("LLM API error: {msg}"));
        }
        return Err(format!("LLM API error: {err}"));
    }

    let content_value = value
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"));

    let raw_text = match content_value {
        Some(serde_json::Value::String(s)) => s.clone(),
        // Some OpenAI-compatible servers return an array of content parts.
        Some(serde_json::Value::Array(parts)) => {
            let mut joined = String::new();
            for part in parts {
                if let Some(t) = part.get("text").and_then(|t| t.as_str()) {
                    joined.push_str(t);
                }
            }
            joined
        }
        _ => {
            let finish = value
                .get("choices")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("finish_reason"))
                .and_then(|f| f.as_str())
                .unwrap_or("unknown");
            return Err(format!(
                "LLM response missing choices[0].message.content (finish_reason={finish}): {}",
                snippet(stdout, 200)
            ));
        }
    };

    let cleaned = clean_llm_message(&raw_text);
    if cleaned.is_empty() {
        return Err("LLM returned an empty commit message".to_string());
    }
    Ok(cleaned)
}

fn clean_llm_message(raw: &str) -> String {
    let mut text = raw.trim().to_string();
    // Strip markdown fences such as ```text ... ``` or ``` ... ```.
    if text.starts_with("```") {
        if let Some(nl) = text.find('\n') {
            text = text[nl + 1..].to_string();
        } else {
            text = text.trim_start_matches('`').to_string();
        }
        text = text.trim().to_string();
        if let Some(rest) = text.strip_suffix("```") {
            text = rest.trim().to_string();
        }
    }
    // Strip a single pair of wrapping quotes if the model quoted the whole message.
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        text = text[1..text.len() - 1].trim().to_string();
    }
    text
}

fn snippet(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    let s: String = trimmed.chars().take(max_chars).collect();
    if trimmed.chars().count() > max_chars {
        format!("{s}...")
    } else {
        s
    }
}

fn build_user_prompt(diff_text: &str, changed_files: &[String], branch: Option<&str>) -> String {
    let mut prompt = String::new();
    prompt.push_str("Generate a Conventional Commits message for these staged/unstaged changes.\n\n");
    match branch {
        Some(b) if !b.trim().is_empty() => {
            prompt.push_str(&format!("Current branch: {}\n\n", b.trim()));
        }
        _ => prompt.push('\n'),
    }
    if !changed_files.is_empty() {
        prompt.push_str("Changed files:\n");
        for f in changed_files.iter().take(200) {
            prompt.push_str(&format!("- {f}\n"));
        }
        prompt.push('\n');
    }
    prompt.push_str("Diff:\n");
    prompt.push_str(&truncate_diff(diff_text, MAX_DIFF_CHARS));
    prompt
}

/// One page of an OpenAI-compatible chat call: the HTTP request lives here so both
/// the commit-message generator and the commit-split planner share it.
fn chat_completion(config: &LlmConfig, system: &str, user: &str) -> Result<String, String> {
    if config.endpoint.trim().is_empty() {
        return Err("LLM endpoint is not configured".to_string());
    }
    if config.model.trim().is_empty() {
        return Err("LLM model is not configured".to_string());
    }

    let endpoint = normalize_endpoint(&config.endpoint);
    let payload = serde_json::json!({
        "model": config.model.trim(),
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user }
        ],
        "temperature": 0.2
    })
    .to_string();

    let auth_header = format!("Authorization: Bearer {}", config.api_key);
    let mut command = Command::new("curl");
    command
        .args([
            "-sS",
            "-L",
            "--max-time",
            "30",
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "-H",
            &auth_header,
            "-d",
            "@-",
            &endpoint,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: never flash a console window when invoked from the GUI.
        command.creation_flags(0x0800_0000);
    }

    let mut child = command
        .spawn()
        .map_err(|e| format!("failed to spawn curl: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        if let Err(e) = stdin.write_all(payload.as_bytes()) {
            drop(stdin);
            let _ = child.wait();
            return Err(format!("failed to write request body to curl stdin: {e}"));
        }
        // Close stdin explicitly before wait_with_output so curl sees EOF and never deadlocks.
        drop(stdin);
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("failed to wait for curl: {e}"))?;

    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let stderr_snip = snippet(&stderr, 300);
        return Err(if stderr_snip.is_empty() {
            format!("curl exited with status {} (no stderr output)", output.status)
        } else {
            format!("curl failed ({status}): {stderr_snip}", status = output.status)
        });
    }

    parse_llm_response(&String::from_utf8_lossy(&output.stdout))
        .map_err(|e| if stderr.trim().is_empty() { e } else { format!("{e} [stderr: {}]", snippet(&stderr, 160)) })
}

/// Generate a commit message with an OpenAI-compatible LLM via `curl`.
pub fn generate_llm(
    config: &LlmConfig,
    diff_text: &str,
    changed_files: &[String],
    branch: Option<&str>,
) -> Result<String, String> {
    let user = build_user_prompt(diff_text, changed_files, branch);
    chat_completion(config, SYSTEM_PROMPT, &user)
}

// ---------------------------------------------------------------------------
// Commit splitting: suggest how one commit can become several
// ---------------------------------------------------------------------------

/// One group of files that should become its own commit when splitting HEAD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitGroup {
    pub message: String,
    pub files: Vec<String>,
}

/// Result of planning a commit split, describing which engine produced it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitPlan {
    pub groups: Vec<SplitGroup>,
    /// `"llm"` when produced by the remote model, `"local"` when produced by offline rules.
    pub engine: &'static str,
    pub fallback_reason: Option<String>,
}

const SPLIT_SYSTEM_PROMPT: &str = "You split one Git commit into several focused commits. Respond with ONLY a JSON \
array of objects, each shaped like {\"message\": \"Conventional Commits subject\", \"files\": [\"path\"]}. Use only \
paths from the provided changed-file list, and put every file in exactly one group. Order the groups so each commit \
stands on its own (dependencies before their users). Do not wrap the response in markdown fences and do not add \
explanations or commentary.";

fn build_split_prompt(diff_text: &str, files: &[String]) -> String {
    let mut prompt = String::from("Split this single commit into several focused commits.\n\nChanged files:\n");
    for f in files.iter().take(200) {
        prompt.push_str(&format!("- {f}\n"));
    }
    prompt.push_str("\nDiff:\n");
    prompt.push_str(&truncate_diff(diff_text, MAX_DIFF_CHARS));
    prompt
}

/// Parse the JSON array an LLM returns for a split plan. Tolerates markdown fences
/// and prose around the array by taking the outermost brackets.
pub fn parse_split_plan(text: &str) -> Option<Vec<SplitGroup>> {
    let start = text.find('[')?;
    let end = text.rfind(']')?;
    if end <= start {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(&text[start..=end]).ok()?;
    let mut groups = Vec::new();
    for item in value.as_array()? {
        let message = item.get("message")?.as_str()?.trim().to_string();
        let files: Vec<String> = item
            .get("files")?
            .as_array()?
            .iter()
            .filter_map(|f| f.as_str().map(str::to_string))
            .collect();
        if !message.is_empty() && !files.is_empty() {
            groups.push(SplitGroup { message, files });
        }
    }
    (!groups.is_empty()).then_some(groups)
}

/// Ask the LLM for a split plan and clean it up against the real changed-file list.
pub fn generate_split_plan_llm(
    config: &LlmConfig,
    diff_text: &str,
    files: &[String],
) -> Result<Vec<SplitGroup>, String> {
    let reply = chat_completion(config, SPLIT_SYSTEM_PROMPT, &build_split_prompt(diff_text, files))?;
    let mut groups =
        parse_split_plan(&reply).ok_or_else(|| "LLM did not return a valid JSON split plan".to_string())?;
    let known: std::collections::HashSet<&str> = files.iter().map(|s| s.as_str()).collect();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for g in &mut groups {
        g.files.retain(|f| known.contains(f.as_str()) && seen.insert(f.clone()));
        g.message = g.message.lines().next().unwrap_or("").trim().to_string();
    }
    groups.retain(|g| !g.files.is_empty() && !g.message.is_empty());
    let leftovers: Vec<String> = files.iter().filter(|f| !seen.contains(*f)).cloned().collect();
    if !leftovers.is_empty() {
        groups.push(SplitGroup { message: "chore: remaining changes".to_string(), files: leftovers });
    }
    if groups.is_empty() {
        Err("LLM did not return a valid JSON split plan".to_string())
    } else {
        Ok(groups)
    }
}

/// Deterministic offline split plan: docs, tests, build/config, and one group per module dir.
pub fn split_plan_local(files: &[String]) -> Vec<SplitGroup> {
    let mut groups: Vec<(u8, String, SplitGroup)> = Vec::new();
    for raw in files {
        let path = normalize_path(raw);
        if path.is_empty() {
            continue;
        }
        let (prio, key, message) = split_bucket(&path);
        if let Some(existing) = groups.iter_mut().find(|(_, k, _)| *k == key) {
            if !existing.2.files.contains(&path) {
                existing.2.files.push(path);
            }
            continue;
        }
        groups.push((prio, key, SplitGroup { message, files: vec![path] }));
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    groups.into_iter().map(|(_, _, g)| g).collect()
}

fn split_bucket(path: &str) -> (u8, String, String) {
    let lower = path.to_ascii_lowercase();
    let name = file_name_of(&lower);
    let ext = name.rsplit('.').next().unwrap_or("");
    let segs = path_segments(&lower);
    if ext == "md"
        || ext == "mdx"
        || ext == "txt"
        || lower.starts_with("docs/")
        || lower.contains("/docs/")
        || name.starts_with("readme")
        || name.starts_with("license")
    {
        return (3, "docs".to_string(), "docs: update documentation".to_string());
    }
    let is_test = segs.iter().any(|s| *s == "tests" || *s == "test" || *s == "__tests__")
        || name.contains(".test.")
        || name.ends_with("test.rs")
        || name.ends_with("_test.go")
        || name.starts_with("test_");
    if is_test {
        return (4, "tests".to_string(), "test: update tests".to_string());
    }
    if matches!(ext, "toml" | "yaml" | "yml" | "json" | "ini" | "cfg" | "lock")
        || name == ".gitignore"
        || name == ".gitattributes"
        || name.starts_with(".env")
    {
        return (2, "build".to_string(), "build: update project configuration".to_string());
    }
    let meaningful: Vec<&str> = segs
        .iter()
        .take(segs.len().saturating_sub(1))
        .copied()
        .filter(|s| !matches!(*s, "src" | "lib" | "tests" | "test"))
        .collect();
    let dir = meaningful.last().copied().unwrap_or("code").to_string();
    (1, format!("module:{dir}"), format!("feat({dir}): update {dir} module"))
}

/// Plan a split, preferring the LLM when configured and falling back to offline rules.
pub fn generate_split_plan(diff_text: &str, files: &[String], llm: Option<&LlmConfig>) -> SplitPlan {
    if let Some(cfg) = llm {
        if !cfg.endpoint.trim().is_empty() {
            match generate_split_plan_llm(cfg, diff_text, files) {
                Ok(groups) if !groups.is_empty() => {
                    return SplitPlan { groups, engine: "llm", fallback_reason: None };
                }
                Ok(_) => {
                    return SplitPlan {
                        groups: split_plan_local(files),
                        engine: "local",
                        fallback_reason: Some("LLM returned an empty split plan".to_string()),
                    };
                }
                Err(reason) => {
                    return SplitPlan {
                        groups: split_plan_local(files),
                        engine: "local",
                        fallback_reason: Some(reason),
                    };
                }
            }
        }
    }
    SplitPlan { groups: split_plan_local(files), engine: "local", fallback_reason: None }
}

/// Generate a commit message, preferring the LLM when configured and falling back to local rules.
pub fn generate_commit_message(
    diff_text: &str,
    changed_files: &[String],
    branch: Option<&str>,
    llm: Option<&LlmConfig>,
) -> Result<GeneratedMessage, String> {
    if let Some(cfg) = llm {
        if !cfg.endpoint.trim().is_empty() {
            match generate_llm(cfg, diff_text, changed_files, branch) {
                Ok(text) if !text.trim().is_empty() => {
                    return Ok(GeneratedMessage {
                        text: text.trim().to_string(),
                        engine: "llm",
                        fallback_reason: None,
                    });
                }
                Ok(_) => {
                    let text = generate_local(diff_text, changed_files, branch);
                    return Ok(GeneratedMessage {
                        text,
                        engine: "local",
                        fallback_reason: Some("LLM returned an empty commit message".to_string()),
                    });
                }
                Err(reason) => {
                    let text = generate_local(diff_text, changed_files, branch);
                    return Ok(GeneratedMessage {
                        text,
                        engine: "local",
                        fallback_reason: Some(reason),
                    });
                }
            }
        }
    }
    Ok(GeneratedMessage {
        text: generate_local(diff_text, changed_files, branch),
        engine: "local",
        fallback_reason: None,
    })
}

// ---------------------------------------------------------------------------
// Deterministic offline generator
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Category {
    Docs,
    Test,
    Ci,
    Config,
    Deps,
    BinaryAsset,
    Code,
}

#[derive(Debug)]
struct FileChange {
    path: String,
    old_path: Option<String>,
    is_new: bool,
    is_deleted: bool,
    is_rename: bool,
    is_binary: bool,
    added: usize,
    removed: usize,
    raw_added: Vec<String>,
    raw_removed: Vec<String>,
    decl_names: Vec<String>,
}

impl FileChange {
    fn new(path: String) -> Self {
        Self {
            path,
            old_path: None,
            is_new: false,
            is_deleted: false,
            is_rename: false,
            is_binary: false,
            added: 0,
            removed: 0,
            raw_added: Vec::new(),
            raw_removed: Vec::new(),
            decl_names: Vec::new(),
        }
    }

    fn category(&self) -> Category {
        categorize_path(&self.path, self.is_binary)
    }

    fn churn(&self) -> usize {
        self.added + self.removed
    }
}

fn normalize_path(p: &str) -> String {
    p.trim().trim_matches('"').replace('\\', "/")
}

fn path_segments(path: &str) -> Vec<&str> {
    path.split('/').filter(|s| !s.is_empty()).collect()
}

fn file_name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn stem_of(path: &str) -> &str {
    let name = file_name_of(path);
    match name.rfind('.') {
        Some(0) | None => name,
        Some(pos) => &name[..pos],
    }
}

fn categorize_path(path: &str, is_binary: bool) -> Category {
    let lower = path.to_ascii_lowercase();
    let name = file_name_of(&lower);
    let ext = name.rsplit('.').next().unwrap_or("");

    // CI workflows (often .yml/.yaml, so must precede Config).
    if lower.contains(".github/workflows/")
        || lower.contains("/.github/")
        || lower.starts_with(".github/")
        || lower.contains(".gitlab-ci")
        || lower.contains(".circleci/")
        || lower.contains("azure-pipelines")
        || name == "jenkinsfile"
        || lower.starts_with("ci/")
        || lower.contains("/ci/workflows/")
    {
        return Category::Ci;
    }

    // Tests.
    let segs = path_segments(&lower);
    let is_test_dir = segs.iter().any(|s| *s == "tests" || *s == "__tests__" || *s == "test");
    let is_test_name = lower.ends_with(".test.ts")
        || lower.ends_with(".test.tsx")
        || lower.ends_with(".test.js")
        || lower.ends_with(".test.jsx")
        || lower.ends_with(".test.rs")
        || lower.contains(".test.")
        || name.ends_with("test.rs")
        || name.ends_with("_test.go")
        || (name.starts_with("test_") && ext == "py");
    if is_test_dir || is_test_name {
        return Category::Test;
    }

    // Docs.
    if ext == "md"
        || ext == "mdx"
        || lower.starts_with("docs/")
        || lower.contains("/docs/")
        || name.starts_with("readme")
        || name.starts_with("license")
        || name.starts_with("licence")
        || name.starts_with("changelog")
    {
        return Category::Docs;
    }

    // Dependency manifests & lockfiles.
    const DEP_FILES: &[&str] = &[
        "cargo.toml",
        "cargo.lock",
        "package.json",
        "package-lock.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "go.mod",
        "go.sum",
        "requirements.txt",
        "pyproject.toml",
        "gemfile",
        "gemfile.lock",
        "composer.json",
        "composer.lock",
    ];
    if DEP_FILES.contains(&name) {
        return Category::Deps;
    }

    // Config files.
    if matches!(ext, "toml" | "yaml" | "yml" | "json" | "ini" | "cfg")
        || name == ".gitignore"
        || name == ".gitattributes"
        || name == ".editorconfig"
        || name.starts_with(".env")
        || name == "rust-toolchain"
        || name == "rustfmt.toml"
    {
        return Category::Config;
    }

    // Binary / image assets.
    if is_binary
        || matches!(
            ext,
            "png" | "jpg"
                | "jpeg"
                | "gif"
                | "webp"
                | "ico"
                | "icns"
                | "pdf"
                | "zip"
                | "gz"
                | "tar"
                | "woff"
                | "woff2"
                | "ttf"
                | "otf"
                | "mp4"
                | "webm"
                | "mp3"
                | "wav"
                | "dll"
                | "exe"
                | "so"
                | "dylib"
        )
    {
        return Category::BinaryAsset;
    }

    Category::Code
}

fn parse_diff_files(diff_text: &str) -> Vec<FileChange> {
    let mut files: Vec<FileChange> = Vec::new();
    let mut current: Option<usize> = None;

    for line in diff_text.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let (a_path, b_path) = split_git_header_paths(rest);
            let mut fc = FileChange::new(b_path.clone().or_else(|| a_path.clone()).unwrap_or_default());
            fc.old_path = a_path;
            if fc.path.is_empty() {
                fc.path = "unknown".to_string();
            }
            files.push(fc);
            current = Some(files.len() - 1);
            continue;
        }

        // Handle raw patches that start with ---/+++ without diff --git.
        if line.starts_with("--- ") {
            if current.is_none() {
                files.push(FileChange::new(String::new()));
                current = Some(files.len() - 1);
            }
            if line[4..].trim() == "/dev/null" {
                if let Some(idx) = current {
                    files[idx].is_new = true;
                }
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("+++ ") {
            let p = normalize_path(rest);
            if p == "/dev/null" {
                if let Some(idx) = current {
                    files[idx].is_deleted = true;
                }
            } else {
                let cleaned = p.strip_prefix("b/").unwrap_or(&p).to_string();
                let idx = match current {
                    Some(i) => i,
                    None => {
                        files.push(FileChange::new(cleaned.clone()));
                        let i = files.len() - 1;
                        current = Some(i);
                        i
                    }
                };
                files[idx].path = cleaned;
            }
            continue;
        }

        let Some(idx) = current else { continue };
        let fc = &mut files[idx];
        if line.starts_with("new file mode") {
            fc.is_new = true;
        } else if line.starts_with("deleted file mode") {
            fc.is_deleted = true;
        } else if let Some(from) = line.strip_prefix("rename from ") {
            fc.is_rename = true;
            fc.old_path = Some(normalize_path(from));
        } else if let Some(to) = line.strip_prefix("rename to ") {
            fc.is_rename = true;
            fc.path = normalize_path(to);
        } else if line.starts_with("Binary files") || line.starts_with("GIT binary patch") {
            fc.is_binary = true;
        } else if line.starts_with('+') && !line.starts_with("+++") {
            let content = &line[1..];
            fc.added += 1;
            let trimmed = content.trim();
            if !trimmed.is_empty() {
                for name in extract_decl_names(trimmed) {
                    if !fc.decl_names.contains(&name) {
                        fc.decl_names.push(name);
                    }
                }
                fc.raw_added.push(content.to_string());
            } else {
                fc.raw_added.push(String::new());
            }
        } else if line.starts_with('-') && !line.starts_with("---") {
            let content = &line[1..];
            fc.removed += 1;
            fc.raw_removed.push(content.to_string());
        }
    }

    files.retain(|f| !f.path.is_empty());
    files
}

fn split_git_header_paths(rest: &str) -> (Option<String>, Option<String>) {
    // Typical: a/foo/bar.rs b/foo/bar.rs (or quoted paths with spaces).
    if let Some(pos) = rest.find(" b/") {
        let a = rest[..pos].trim().trim_start_matches("a/");
        let b = rest[pos + 3..].trim();
        return (Some(normalize_path(a)), Some(normalize_path(b)));
    }
    let last = rest.split_whitespace().next_back().unwrap_or(rest);
    (None, Some(normalize_path(last.trim_start_matches("b/"))))
}

fn extract_decl_names(line: &str) -> Vec<String> {
    // Strip common modifiers so `+pub async fn foo` exposes `fn foo`.
    let mut s = line.trim_start();
    for prefix in ["export ", "pub ", "pub(crate) ", "async ", "unsafe ", "extern "] {
        while let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim_start();
        }
    }
    const KEYWORDS: &[&str] = &["fn ", "struct ", "enum ", "trait ", "class ", "def ", "function "];
    for kw in KEYWORDS {
        if let Some(rest) = s.strip_prefix(kw) {
            let ident: String = rest
                .trim_start()
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if ident.len() >= 2 && !is_generic_decl_name(&ident) {
                return vec![ident];
            }
        }
    }
    // JS/TS arrow consts: `const handleClick = (...) =>`
    if let Some(rest) = s.strip_prefix("const ").or_else(|| s.strip_prefix("let ")) {
        let ident: String = rest
            .trim_start()
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if rest.contains("=>") && ident.len() >= 3 && !is_generic_decl_name(&ident) {
            return vec![ident];
        }
    }
    Vec::new()
}

fn is_generic_decl_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "new" | "default" | "main" | "fmt" | "clone" | "drop" | "test" | "tests" | "from" | "into"
    )
}

fn clean_module_stem(path: &str) -> String {
    let stem = stem_of(path);
    let lower = stem.to_ascii_lowercase();
    let generic = matches!(
        lower.as_str(),
        "mod" | "lib" | "main" | "index" | "init" | "__init__" | "test" | "tests"
    );
    let mut base = if generic {
        let segs = path_segments(path);
        if segs.len() >= 2 {
            segs[segs.len() - 2].to_string()
        } else {
            stem.to_string()
        }
    } else {
        stem.to_string()
    };
    // Strip test suffixes/prefixes like `state_test` -> `state` or `test_state` -> `state`.
    let bl = base.to_ascii_lowercase();
    if let Some(rest) = bl.strip_suffix("_test") {
        if !rest.is_empty() {
            base = base[..rest.len()].to_string();
        }
    } else if let Some(rest) = bl.strip_prefix("test_") {
        if !rest.is_empty() {
            base = base[base.len() - rest.len()..].to_string();
        }
    }
    sanitize_scope(&base).unwrap_or_default()
}

fn sanitize_scope(raw: &str) -> Option<String> {
    let mut out = String::new();
    let mut last_dash = true; // avoid leading dash
    for ch in raw.trim().chars().flat_map(|c| c.to_lowercase()) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if (ch == '_' || ch == '-' || ch == ' ') && !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.chars().count() > 24 {
        out = out.chars().take(24).collect();
        while out.ends_with('-') {
            out.pop();
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn derive_scope(files: &[FileChange], kind: &str, branch: Option<&str>) -> Option<String> {
    if files.is_empty() {
        return None;
    }
    // If the branch topic names a directory touched by the diff (e.g. fix/graph-label-overlap
    // touching src/graph/...), prefer that cohesive module directory.
    if files.len() <= 4 {
        if let Some(b) = branch {
            let bl = b.trim().to_ascii_lowercase();
            if let Some(slash) = bl.find('/') {
                let topic_part = &bl[slash + 1..];
                let first_topic = topic_part
                    .split(|c: char| c == '-' || c == '_' || c == '/')
                    .next()
                    .unwrap_or("");
                if first_topic.len() >= 3
                    && !matches!(first_topic, "src" | "app" | "core" | "fix" | "bug")
                {
                    let matches_dir = files.iter().any(|f| {
                        let segs = path_segments(&f.path);
                        segs[..segs.len().saturating_sub(1)]
                            .iter()
                            .any(|s| s.to_ascii_lowercase() == first_topic)
                    });
                    if matches_dir {
                        return sanitize_scope(first_topic);
                    }
                }
            }
        }
    }
    if files.len() == 1 {
        let path = &files[0].path;
        let lower = path.to_ascii_lowercase();
        let name = file_name_of(&lower);
        let is_root = !path.contains('/');
        if is_root
            && (name.starts_with("readme")
                || name.starts_with("license")
                || name.starts_with("licence")
                || name.starts_with("changelog")
                || matches!(name, "makefile" | "dockerfile" | "rust-toolchain.toml"))
        {
            return None;
        }
        if files[0].category() == Category::Deps && kind == "chore" {
            return Some("deps".to_string());
        }
        if files[0].category() == Category::Docs {
            if lower.starts_with("docs/") && clean_module_stem(path) != "docs" {
                return Some("docs".to_string());
            }
            if name.starts_with("readme") {
                return None;
            }
        }
        if files[0].category() == Category::Ci {
            return None; // `ci:` without scope is idiomatic.
        }
        let stem = clean_module_stem(path);
        if stem.is_empty() || stem == "config" && kind == "chore" {
            return None;
        }
        return Some(stem);
    }

    // Shared non-generic directory component (deepest common directory).
    let common_dir = deepest_common_dir(files);
    if let Some(dir) = common_dir {
        if let Some(scope) = sanitize_scope(&dir) {
            return Some(scope);
        }
    }

    // All stems identical (e.g. `state.rs` and `state_test.rs`).
    let first_stem = clean_module_stem(&files[0].path);
    if !first_stem.is_empty()
        && files.iter().all(|f| clean_module_stem(&f.path) == first_stem)
    {
        return Some(first_stem);
    }

    // For small sets, prefer the dominant file's module stem.
    if files.len() <= 3 {
        if let Some(best) = files.iter().max_by_key(|f| f.churn()) {
            let stem = clean_module_stem(&best.path);
            if !stem.is_empty() {
                return Some(stem);
            }
        }
    }

    // Most frequent meaningful directory segment across files (excluding `src`, `tests`).
    let mut counts: HashMap<String, usize> = HashMap::new();
    for f in files {
        let segs = path_segments(&f.path);
        if segs.len() < 2 {
            continue;
        }
        for seg in &segs[..segs.len() - 1] {
            let l = seg.to_ascii_lowercase();
            if matches!(l.as_str(), "src" | "tests" | "test" | "__tests__" | "lib" | ".github") {
                continue;
            }
            *counts.entry(l).or_insert(0) += 1;
        }
    }
    let mut ranked: Vec<_> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    if let Some((name, count)) = ranked.first() {
        if *count * 2 >= files.len() {
            if let Some(scope) = sanitize_scope(name) {
                return Some(scope);
            }
        }
    }

    None
}

fn deepest_common_dir(files: &[FileChange]) -> Option<String> {
    let dir_lists: Vec<Vec<&str>> = files
        .iter()
        .map(|f| {
            let mut segs = path_segments(&f.path);
            if segs.len() > 1 {
                segs.pop(); // drop filename
            }
            segs
        })
        .collect();
    let max_depth = dir_lists.iter().map(|d| d.len()).min().unwrap_or(0);
    let mut chosen: Option<&str> = None;
    for depth in 0..max_depth {
        let candidate = dir_lists[0][depth];
        if dir_lists.iter().all(|d| d[depth] == candidate) {
            let lower = candidate.to_ascii_lowercase();
            if !matches!(
                lower.as_str(),
                "src" | "tests" | "test" | "__tests__" | "." | ".."
            ) {
                chosen = Some(candidate);
            }
        } else {
            break;
        }
    }
    chosen.map(|s| s.to_string())
}

fn tokenize_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase())
        .collect()
}

fn has_fix_signal(files: &[FileChange], branch: Option<&str>) -> bool {
    const FIX_WORDS: &[&str] = &[
        "fix",
        "fixes",
        "fixed",
        "bug",
        "bugfix",
        "hotfix",
        "panic",
        "crash",
        "nil",
        "null",
        "overflow",
        "leak",
        "regression",
        "fixme",
    ];
    if let Some(b) = branch {
        let bl = b.trim().to_ascii_lowercase();
        if bl.starts_with("fix/") || bl.starts_with("bugfix/") || bl.starts_with("hotfix/") {
            return true;
        }
        let words = tokenize_words(&bl);
        if words.iter().any(|w| FIX_WORDS.contains(&w.as_str())) {
            return true;
        }
    }
    for f in files {
        for seg in path_segments(&f.path) {
            let words = tokenize_words(seg);
            if words.iter().any(|w| FIX_WORDS.contains(&w.as_str())) {
                return true;
            }
        }
        for line in f.raw_added.iter().chain(f.raw_removed.iter()).take(400) {
            let words = tokenize_words(line);
            if words.iter().any(|w| FIX_WORDS.contains(&w.as_str())) {
                return true;
            }
        }
    }
    false
}

fn humanize(text: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for ch in text.chars() {
        if ch == '_' || ch == '-' || ch == ' ' || ch == '/' || ch == '.' {
            if !cur.is_empty() {
                words.push(cur.to_ascii_lowercase());
                cur.clear();
            }
            prev_lower = false;
            continue;
        }
        if ch.is_uppercase() && prev_lower && !cur.is_empty() {
            words.push(cur.to_ascii_lowercase());
            cur.clear();
        }
        prev_lower = ch.is_lowercase() || ch.is_ascii_digit();
        cur.push(ch);
    }
    if !cur.is_empty() {
        words.push(cur.to_ascii_lowercase());
    }
    // Drop extension-like trailing words.
    while matches!(
        words.last().map(|s| s.as_str()),
        Some("rs" | "py" | "ts" | "tsx" | "js" | "jsx" | "go" | "toml" | "yaml" | "yml")
    ) {
        words.pop();
    }
    words.join(" ")
}

fn branch_phrase_after_prefix(branch: &str, prefixes: &[&str]) -> Option<String> {
    let b = branch.trim();
    let lower = b.to_ascii_lowercase();
    for p in prefixes {
        if let Some(rest) = lower.strip_prefix(p) {
            let rest = rest.trim_matches('/');
            let mut words = humanize(rest);
            // Trim leading ticket numbers like `1234-` or `abc-123-` leftovers.
            for _ in 0..2 {
                if words.starts_with(|c: char| c.is_ascii_digit()) {
                    if let Some(pos) = words.find(' ') {
                        words = words[pos + 1..].to_string();
                    } else {
                        words.clear();
                    }
                }
            }
            let words = words.trim().to_string();
            if !words.is_empty() {
                return Some(words);
            }
        }
    }
    None
}

fn is_pure_whitespace_change(files: &[FileChange]) -> bool {
    let mut added: Vec<String> = Vec::new();
    let mut removed: Vec<String> = Vec::new();
    let mut saw_any = false;
    for f in files {
        if f.is_new || f.is_deleted || f.category() == Category::BinaryAsset {
            return false;
        }
        for l in &f.raw_added {
            saw_any = true;
            added.push(l.chars().filter(|c| !c.is_whitespace()).collect());
        }
        for l in &f.raw_removed {
            saw_any = true;
            removed.push(l.chars().filter(|c| !c.is_whitespace()).collect());
        }
    }
    if !saw_any || added.is_empty() || removed.is_empty() {
        return false;
    }
    added.sort();
    removed.sort();
    added == removed
}

fn choose_type(
    files: &[FileChange],
    branch: Option<&str>,
    whitespace_only: bool,
    added_total: usize,
    removed_total: usize,
) -> &'static str {
    if files.is_empty() {
        return "chore";
    }
    let counts = count_categories(files);
    let n = files.len();
    if counts[Category::Docs as usize] == n {
        return "docs";
    }
    if counts[Category::Ci as usize] == n {
        return "ci";
    }
    if counts[Category::Test as usize] == n {
        return "test";
    }
    if counts[Category::Config as usize] + counts[Category::Deps as usize] == n {
        return "chore";
    }
    if counts[Category::BinaryAsset as usize] == n {
        return "chore";
    }
    if whitespace_only {
        return "style";
    }
    // Mostly test files, with only config/docs companions.
    let non_test_noise = counts[Category::Config as usize] + counts[Category::Docs as usize];
    if counts[Category::Test as usize] * 4 >= n * 3
        && counts[Category::Code as usize] == 0
        && non_test_noise > 0
    {
        return "test";
    }

    if has_fix_signal(files, branch) {
        return "fix";
    }

    let new_code_files = files
        .iter()
        .any(|f| f.is_new && matches!(f.category(), Category::Code | Category::Test));
    let any_decl_added = files.iter().any(|f| !f.decl_names.is_empty());
    if new_code_files || any_decl_added {
        return "feat";
    }

    if added_total >= 8
        && removed_total >= 8
        && counts[Category::Code as usize] > 0
    {
        let ratio = added_total as f64 / removed_total as f64;
        if (0.4..=2.5).contains(&ratio) {
            return "refactor";
        }
    }

    if counts[Category::Code as usize] > 0 && added_total > removed_total * 2 {
        "feat"
    } else {
        "chore"
    }
}

fn count_categories(files: &[FileChange]) -> [usize; 7] {
    let mut counts = [0usize; 7];
    for f in files {
        counts[f.category() as usize] += 1;
    }
    counts
}

fn build_summary(
    kind: &str,
    scope: Option<&str>,
    files: &[FileChange],
    branch: Option<&str>,
) -> String {
    let primary = primary_file(files);
    let stem_h = primary
        .map(|f| humanize(&clean_module_stem(&f.path)))
        .unwrap_or_default();
    let scope_h = scope.map(|s| humanize(s)).unwrap_or_default();

    match kind {
        "docs" => {
            if files.len() == 1 {
                let p = &files[0].path;
                if file_name_of(p).to_ascii_lowercase().starts_with("readme") {
                    return "update readme".to_string();
                }
                if clean_module_stem(p) != "docs" && !stem_h.is_empty() {
                    return format!("update {stem_h} documentation");
                }
            }
            if !scope_h.is_empty() && scope != Some("docs") {
                return format!("update {scope_h} documentation");
            }
            "update documentation".to_string()
        }
        "test" => {
            let new_tests = files.iter().any(|f| f.is_new)
                || files.iter().any(|f| f.raw_added.iter().any(|l| l.contains("fn test_") || l.contains("#[test]") || l.contains("it(") || l.contains("test(")));
            let target = if !stem_h.is_empty() { &stem_h } else { &scope_h };
            if !target.is_empty() {
                if new_tests {
                    format!("add tests for {target}")
                } else {
                    format!("update {target} tests")
                }
            } else if new_tests {
                "add missing tests".to_string()
            } else {
                "update tests".to_string()
            }
        }
        "ci" => {
            // Use workflow file name when available, else generic CI phrasing.
            let wf = files.iter().find_map(|f| {
                let segs = path_segments(&f.path);
                if segs.len() >= 2 && segs[segs.len() - 2] == "workflows" {
                    let s = humanize(stem_of(&f.path));
                    if !s.is_empty() && s != "ci" { Some(s) } else { None }
                } else {
                    None
                }
            });
            match wf {
                Some(name) => format!("update {name} workflow"),
                None => "update ci workflow".to_string(),
            }
        }
        "style" => {
            let target = if !scope_h.is_empty() { &scope_h } else if !stem_h.is_empty() { &stem_h } else { "code" };
            format!("format {target}")
        }
        "fix" => {
            if let Some(b) = branch {
                if let Some(rest) = branch_phrase_after_prefix(b, &["fix/", "bugfix/", "hotfix/"]) {
                    let phrase = if starts_with_verb(&rest) { rest } else { format!("handle {rest}") };
                    return phrase;
                }
            }
            // Derive a targeted phrase from the specific failure keyword if present.
            let all_text: String = files
                .iter()
                .flat_map(|f| f.raw_added.iter().chain(f.raw_removed.iter()).cloned())
                .collect::<Vec<_>>()
                .join("\n")
                .to_ascii_lowercase();
            let target = if !stem_h.is_empty() { &stem_h } else if !scope_h.is_empty() { &scope_h } else { "edge cases" };
            if all_text.contains("overflow") {
                format!("prevent overflow in {target}")
            } else if all_text.contains("panic") || all_text.contains("crash") {
                format!("prevent panic in {target}")
            } else if all_text.contains("null") || all_text.contains("nil") {
                format!("handle null values in {target}")
            } else if all_text.contains("leak") {
                format!("fix leak in {target}")
            } else if all_text.contains("regression") {
                format!("fix regression in {target}")
            } else {
                format!("fix {target} handling")
            }
        }
        "feat" => {
            for f in files {
                if let Some(name) = f.decl_names.first() {
                    let h = humanize(name);
                    if h.is_empty() {
                        continue;
                    }
                    if starts_with_verb(&h) {
                        let words = h.split_whitespace().count();
                        if words >= 2 {
                            return h;
                        }
                        let target = if !stem_h.is_empty() { &stem_h } else { &scope_h };
                        if !target.is_empty() && target != &h {
                            return format!("{h} {target}");
                        }
                        return format!("{h} support");
                    }
                    return format!("add {h}");
                }
            }
            if let Some(b) = branch {
                if let Some(rest) = branch_phrase_after_prefix(b, &["feat/", "feature/"]) {
                    return if starts_with_verb(&rest) { rest } else { format!("add {rest}") };
                }
            }
            if let Some(newf) = files.iter().find(|f| f.is_new) {
                let nh = humanize(&clean_module_stem(&newf.path));
                if !nh.is_empty() {
                    return format!("add {nh}");
                }
            }
            let target = if !scope_h.is_empty() { &scope_h } else if !stem_h.is_empty() { &stem_h } else { "support" };
            format!("extend {target} functionality")
        }
        "refactor" => {
            let target = if !scope_h.is_empty() { &scope_h } else if !stem_h.is_empty() { &stem_h } else { "code" };
            format!("refactor {target}")
        }
        _ => {
            // chore
            let has_deps = files.iter().any(|f| f.category() == Category::Deps);
            if has_deps {
                return "update dependencies".to_string();
            }
            if files.len() == 1 {
                let name = file_name_of(&files[0].path).to_ascii_lowercase();
                if name == ".gitignore" {
                    return "update gitignore".to_string();
                }
                if name == "cargo.toml" {
                    return "update cargo manifest".to_string();
                }
            }
            if !scope_h.is_empty() {
                return format!("update {scope_h} configuration");
            }
            "update project configuration".to_string()
        }
    }
}

fn starts_with_verb(phrase: &str) -> bool {
    const VERBS: &[&str] = &[
        "add", "generate", "create", "support", "implement", "enable", "allow", "handle", "render",
        "build", "parse", "fix", "update", "improve", "prevent", "avoid", "refactor", "extend", "expose",
    ];
    phrase
        .split_whitespace()
        .next()
        .map(|w| VERBS.contains(&w))
        .unwrap_or(false)
}

fn primary_file(files: &[FileChange]) -> Option<&FileChange> {
    files.iter().max_by_key(|f| f.churn())
}

fn format_subject(kind: &str, scope: Option<&str>, summary: &str) -> String {
    let clean_summary = summary.trim().trim_end_matches('.').to_string();
    let clean_summary = lowercase_first(&clean_summary);

    let mut prefix = match scope.filter(|s| !s.is_empty()) {
        Some(sc) if sc.chars().count() <= 24 => format!("{kind}({sc}): "),
        _ => format!("{kind}: "),
    };
    // Keep prefix small enough that a meaningful summary fits.
    if prefix.chars().count() > 32 {
        prefix = format!("{kind}: ");
    }
    let prefix_len = prefix.chars().count();
    let budget = MAX_SUBJECT_CHARS.saturating_sub(prefix_len);

    let summary_clipped = truncate_summary(&clean_summary, budget);
    let subject = format!("{prefix}{summary_clipped}");
    debug_assert!(subject.chars().count() <= MAX_SUBJECT_CHARS);
    subject
}

fn lowercase_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn truncate_summary(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let clipped: String = s.chars().take(max_chars).collect();
    let candidate = match clipped.rfind(' ') {
        Some(pos) if pos >= max_chars / 2 => &clipped[..pos],
        _ => &clipped,
    };
    let trimmed = candidate.trim_end_matches([' ', '-', ',', ':', '.', '(']);
    if trimmed.is_empty() {
        s.chars().take(max_chars).collect()
    } else {
        trimmed.to_string()
    }
}

/// Deterministic offline Conventional-Commits generator (always available, no network/config).
pub fn generate_local(diff_text: &str, changed_files: &[String], branch: Option<&str>) -> String {
    let mut files = parse_diff_files(diff_text);

    // Merge any additional paths reported by the caller that weren't in diff headers.
    for p in changed_files {
        let norm = normalize_path(p);
        if norm.is_empty() {
            continue;
        }
        let exists = files
            .iter()
            .any(|f| f.path == norm || f.old_path.as_deref() == Some(norm.as_str()));
        if !exists {
            files.push(FileChange::new(norm));
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files.dedup_by(|a, b| a.path == b.path);

    if files.is_empty() {
        if let Some(b) = branch {
            if let Some(rest) = branch_phrase_after_prefix(b, &["feat/", "feature/", "fix/", "bugfix/"]) {
                let kind = if b.trim().to_ascii_lowercase().starts_with("fix") { "fix" } else { "feat" };
                let summary = if starts_with_verb(&rest) { rest } else { format!("update {rest}") };
                return format_subject(kind, None, &summary);
            }
        }
        return format_subject("chore", None, "apply pending changes");
    }

    let added_total: usize = files.iter().map(|f| f.added).sum();
    let removed_total: usize = files.iter().map(|f| f.removed).sum();
    let whitespace_only = is_pure_whitespace_change(&files);
    let kind = choose_type(&files, branch, whitespace_only, added_total, removed_total);
    let scope = derive_scope(&files, kind, branch);
    let summary = build_summary(kind, scope.as_deref(), &files, branch);
    let subject = format_subject(kind, scope.as_deref(), &summary);

    if files.len() < 2 {
        return subject;
    }

    // Body: up to 6 bullet lines summarizing the main file changes.
    let mut by_churn: Vec<&FileChange> = files.iter().collect();
    by_churn.sort_by(|a, b| b.churn().cmp(&a.churn()).then_with(|| a.path.cmp(&b.path)));

    let mut bullets: Vec<String> = Vec::new();
    let max_items = if files.len() > 6 { 5 } else { 6 };
    for f in by_churn.iter().take(max_items) {
        let line = if f.is_deleted {
            format!("- Remove {} (-{})", f.path, f.removed)
        } else if f.is_new {
            format!("- Add {} (+{})", f.path, f.added)
        } else if f.is_rename {
            format!("- Rename to {} (+{}/-{})", f.path, f.added, f.removed)
        } else if f.is_binary {
            format!("- Update {} (binary)", f.path)
        } else {
            format!("- Update {} (+{}/-{})", f.path, f.added, f.removed)
        };
        bullets.push(line);
    }
    if files.len() > 6 {
        bullets.push(format!("- Update {} additional files", files.len() - 5));
    }

    format!("{subject}\n\n{}", bullets.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn subject_of(msg: &str) -> &str {
        msg.lines().next().unwrap_or("")
    }

    #[test]
    fn feat_new_file_with_fn_produces_feat() {
        let diff = "\
diff --git a/core/src/ai_commit.rs b/core/src/ai_commit.rs
new file mode 100644
index 0000000..1111111
--- /dev/null
+++ b/core/src/ai_commit.rs
@@ -0,0 +1,6 @@
+pub fn generate_commit_message() -> String {
+    String::new()
+}
";
        let files = strings(&["core/src/ai_commit.rs"]);
        let msg = generate_local(diff, &files, Some("feat/ai-commit"));
        assert!(subject_of(&msg).starts_with("feat"), "expected feat, got: {msg}");
        assert!(!msg.contains("update files"), "message too generic: {msg}");
        assert!(subject_of(&msg).contains("commit") || subject_of(&msg).contains("ai"));
    }

    #[test]
    fn fix_keyword_and_branch_produces_fix() {
        // Branch fix/* signal.
        let diff = "\
diff --git a/src/graph/layout.rs b/src/graph/layout.rs
--- a/src/graph/layout.rs
+++ b/src/graph/layout.rs
@@ -10,3 +10,4 @@
-fn draw(label: &str) {
-    render(label);
+fn draw(label: &str) {
+    if label.is_empty() { return; } // fix crash on empty label
+    render(label);
}
";
        let files = strings(&["src/graph/layout.rs"]);
        let msg = generate_local(diff, &files, Some("fix/graph-label-overlap"));
        assert!(subject_of(&msg).starts_with("fix"), "expected fix, got: {msg}");
        assert_eq!(subject_of(&msg), "fix(graph): handle graph label overlap");

        // Keyword signal without branch name.
        let msg2 = generate_local(diff, &files, None);
        assert!(subject_of(&msg2).starts_with("fix"), "expected keyword fix, got: {msg2}");
    }

    #[test]
    fn docs_only_produces_docs() {
        let diff = "\
diff --git a/README.md b/README.md
--- a/README.md
+++ b/README.md
@@ -1,2 +1,3 @@
 # GitLoom
+Some new documentation.
";
        let files = strings(&["README.md"]);
        let msg = generate_local(diff, &files, None);
        assert_eq!(subject_of(&msg), "docs: update readme");
    }

    #[test]
    fn test_files_only_produces_test() {
        let diff = "\
diff --git a/tests/parser_test.rs b/tests/parser_test.rs
new file mode 100644
--- /dev/null
+++ b/tests/parser_test.rs
@@ -0,0 +1,4 @@
+#[test]
+fn test_parse_graph() {
+    assert!(true);
+}
";
        let files = strings(&["tests/parser_test.rs"]);
        let msg = generate_local(diff, &files, None);
        assert!(subject_of(&msg).starts_with("test"), "expected test, got: {msg}");
    }

    #[test]
    fn ci_only_produces_ci() {
        let diff = "\
diff --git a/.github/workflows/release.yml b/.github/workflows/release.yml
--- a/.github/workflows/release.yml
+++ b/.github/workflows/release.yml
@@ -1,3 +1,4 @@
 name: release
+on: push
";
        let files = strings(&[".github/workflows/release.yml"]);
        let msg = generate_local(diff, &files, None);
        assert!(subject_of(&msg).starts_with("ci"), "expected ci, got: {msg}");
    }

    #[test]
    fn scope_derivation_prefers_module_stem_and_omits_root_readme() {
        let diff_state = "\
diff --git a/app/src/state.rs b/app/src/state.rs
--- a/app/src/state.rs
+++ b/app/src/state.rs
@@ -1,1 +1,2 @@
+pub fn set_selected_index(i: usize) {}
";
        let msg = generate_local(diff_state, &strings(&["app/src/state.rs"]), None);
        assert!(subject_of(&msg).starts_with("feat(state):"), "unexpected scope: {msg}");

        let diff_readme = "diff --git a/README.md b/README.md\n+hello\n";
        let msg2 = generate_local(diff_readme, &strings(&["README.md"]), None);
        assert!(!subject_of(&msg2).contains('('), "root README should omit scope: {msg2}");
    }

    #[test]
    fn summary_is_capped_at_72_chars_for_long_paths_and_names() {
        let long_path = "very/deeply/nested/directory/structure/with/extremely/long/component/names/commit_message_generation_orchestrator_service.rs";
        let long_fn = "generate_conventional_commit_message_with_extremely_long_identifier_and_options";
        let diff = format!(
            "diff --git a/{p} b/{p}\nnew file mode 100644\n--- /dev/null\n+++ b/{p}\n@@ -0,0 +1,2 @@\n+pub fn {f}() {{}}\n",
            p = long_path,
            f = long_fn
        );
        let msg = generate_local(&diff, &strings(&[long_path]), Some("feature/long-feature-branch-name"));
        assert!(subject_of(&msg).chars().count() <= 72, "subject too long: {}", subject_of(&msg));
        assert!(subject_of(&msg).contains(": "), "missing conventional prefix: {msg}");
    }

    #[test]
    fn empty_diff_is_non_panicking_and_reasonable() {
        let msg = generate_local("", &[], None);
        assert!(!msg.trim().is_empty());
        assert!(subject_of(&msg).contains(':'));
        assert!(subject_of(&msg).chars().count() <= 72);

        // Files provided but no diff text also works.
        let msg2 = generate_local("", &strings(&["src/parser.rs"]), Some("fix/parser-crash"));
        assert!(!msg2.trim().is_empty());
        assert!(subject_of(&msg2).chars().count() <= 72);
    }

    #[test]
    fn whitespace_only_changes_produce_style() {
        let diff = "\
diff --git a/src/parser.rs b/src/parser.rs
--- a/src/parser.rs
+++ b/src/parser.rs
@@ -1,2 +1,2 @@
-    let value = compute();
+let    value = compute();
";
        let msg = generate_local(diff, &strings(&["src/parser.rs"]), None);
        assert!(subject_of(&msg).starts_with("style"), "expected style, got: {msg}");
    }

    #[test]
    fn config_and_lockfiles_produce_chore() {
        let diff = "diff --git a/Cargo.lock b/Cargo.lock\n+package = \"foo\"\n";
        let msg = generate_local(diff, &strings(&["Cargo.lock"]), None);
        assert!(subject_of(&msg).starts_with("chore"), "expected chore, got: {msg}");
    }

    #[test]
    fn endpoint_normalization_handles_common_shapes() {
        assert_eq!(
            normalize_endpoint("https://api.openai.com/v1/chat/completions"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            normalize_endpoint("https://api.openai.com/v1"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            normalize_endpoint("https://api.openai.com/v1/"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            normalize_endpoint("http://127.0.0.1:11434/v1/"),
            "http://127.0.0.1:11434/v1/chat/completions"
        );
        assert_eq!(
            normalize_endpoint("  http://localhost:8080/  "),
            "http://localhost:8080/chat/completions"
        );
    }

    #[test]
    fn parse_llm_response_extracts_plain_and_fenced_content() {
        let plain = r#"{"choices":[{"message":{"role":"assistant","content":"feat(core): add ai commit\n\n- Add module"}}]}"#;
        assert_eq!(
            parse_llm_response(plain).unwrap(),
            "feat(core): add ai commit\n\n- Add module"
        );

        let fenced = r#"{"choices":[{"message":{"content":"```text\nfix(ui): handle null selection\n```"}}]}"#;
        assert_eq!(parse_llm_response(fenced).unwrap(), "fix(ui): handle null selection");

        let quoted = r#"{"choices":[{"message":{"content":"\"docs: update readme\""}}]}"#;
        assert_eq!(parse_llm_response(quoted).unwrap(), "docs: update readme");
    }

    #[test]
    fn parse_llm_response_surfaces_api_errors_and_bad_json() {
        let err_body = r#"{"error":{"message":"Incorrect API key provided","type":"invalid_request_error"}}"#;
        let err = parse_llm_response(err_body).unwrap_err();
        assert!(err.contains("Incorrect API key provided"), "got: {err}");

        assert!(parse_llm_response("<html>502 Bad Gateway</html>").is_err());

        let empty = r#"{"choices":[{"message":{"content":"   "}}]}"#;
        assert!(parse_llm_response(empty).is_err());

        let no_choices = r#"{"id":"chatcmpl-1"}"#;
        assert!(parse_llm_response(no_choices).is_err());
    }

    #[test]
    fn diff_truncation_respects_limit_and_boundaries() {
        let mut big = String::new();
        for i in 0..40 {
            big.push_str(&format!(
                "diff --git a/src/file_{i}.rs b/src/file_{i}.rs\n--- a/src/file_{i}.rs\n+++ b/src/file_{i}.rs\n"
            ));
            for _ in 0..20 {
                big.push_str("+some added code line that fills up space in the prompt payload\n");
            }
        }
        let truncated = truncate_diff(&big, MAX_DIFF_CHARS);
        assert!(truncated.chars().count() <= MAX_DIFF_CHARS);
        assert!(truncated.contains("diff --git a/src/file_0.rs"));
        assert!(truncated.contains("(diff truncated)"));

        // Single gigantic first section.
        let huge_single = format!("diff --git a/a.rs b/a.rs\n{}", "+x".repeat(20_000));
        let t2 = truncate_diff(&huge_single, MAX_DIFF_CHARS);
        assert!(t2.chars().count() <= MAX_DIFF_CHARS);
    }

    #[test]
    fn generate_commit_message_uses_local_without_llm_or_endpoint() {
        let diff = "diff --git a/README.md b/README.md\n+hello\n";
        let files = strings(&["README.md"]);
        let local = generate_commit_message(diff, &files, None, None).unwrap();
        assert_eq!(local.engine, "local");
        assert!(local.fallback_reason.is_none());
        assert_eq!(local.text, "docs: update readme");

        // Empty endpoint skips the LLM without spawning curl.
        let cfg = LlmConfig {
            endpoint: "   ".to_string(),
            api_key: "dummy".to_string(),
            model: "dummy".to_string(),
        };
        let msg2 = generate_commit_message(diff, &files, None, Some(&cfg)).unwrap();
        assert_eq!(msg2.engine, "local");
        assert!(msg2.fallback_reason.is_none());
    }

    #[test]
    fn parse_split_plan_reads_json_array_and_ignores_prose() {
        let reply = "Here you go:\n```json\n[{\"message\":\"docs: add guide\",\"files\":[\"docs/a.md\"]},{\"message\":\"feat: add core\",\"files\":[\"core/src/x.rs\",\"core/src/y.rs\"]}]\n```\n";
        let groups = parse_split_plan(reply).unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].message, "docs: add guide");
        assert_eq!(groups[1].files, vec!["core/src/x.rs", "core/src/y.rs"]);
        assert!(parse_split_plan("no json here").is_none());
        assert!(parse_split_plan("[]").is_none());
    }

    #[test]
    fn local_split_plan_groups_docs_tests_build_and_modules() {
        let files = strings(&[
            "docs/guide.md",
            "app/src/view.rs",
            "app/src/state.rs",
            "core/src/service.rs",
            "tests/e2e.rs",
            "Cargo.toml",
        ]);
        let plan = split_plan_local(&files);
        let messages: Vec<&str> = plan.iter().map(|g| g.message.as_str()).collect();
        assert!(messages.contains(&"docs: update documentation"), "{messages:?}");
        assert!(messages.contains(&"test: update tests"), "{messages:?}");
        assert!(messages.contains(&"build: update project configuration"), "{messages:?}");
        // Two app files land in one directory group, and every file appears exactly once.
        let app = plan.iter().find(|g| g.files.contains(&"app/src/view.rs".to_string())).unwrap();
        assert_eq!(app.files.len(), 2, "{:?}", app.files);
        let mut all: Vec<String> = plan.iter().flat_map(|g| g.files.clone()).collect();
        all.sort();
        let mut expected = files.clone();
        expected.sort();
        assert_eq!(all, expected);

        // Without an endpoint the planner must stay offline.
        let p = generate_split_plan("", &files, None);
        assert_eq!(p.engine, "local");
        assert!(p.fallback_reason.is_none());
        assert_eq!(p.groups, plan);
    }
}
