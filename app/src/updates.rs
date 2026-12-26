//! Software-update discovery.
//!
//! GitLoom ships as a native desktop app, not through an app store.  We read the
//! repository's public Atom release feed instead of the REST API: Atom is cheap,
//! does not consume the unauthenticated API quota, and works through the same
//! optional mirror that users can select from the Updates settings page.

use std::process::{Command, Stdio};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseEntry {
    pub version: String,
    pub date: String,
    pub url: String,
    pub notes: String,
}

pub const OFFICIAL_FEED: &str =
    "https://github.com/yiqiui/gitloom/releases.atom";
pub const MIRROR_PREFIX: &str = "https://gh-proxy.com/";

pub fn source_id(source: &str) -> &'static str {
    if source == "mirror" { "mirror" } else { "github" }
}

pub fn feed_url(source: &str) -> String {
    if source_id(source) == "mirror" {
        format!("{MIRROR_PREFIX}{OFFICIAL_FEED}")
    } else {
        OFFICIAL_FEED.to_string()
    }
}

/// Fetch and parse the latest release notes in a background job.
///
/// `curl` is available by default on macOS and Linux and ships with Windows 10
/// and later.  It gives us redirects, timeouts and proxy support without
/// pulling a TLS stack into the desktop binary.
pub fn fetch(source: &str) -> Result<Vec<ReleaseEntry>, String> {
    let mut command = Command::new("curl");
    command
        .args([
            "-L",
            "--silent",
            "--show-error",
            "--max-time",
            "25",
            "-A",
            "GitLoom",
        ])
        .arg(feed_url(source))
        .stdin(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: the update check must never flash a console.
        command.creation_flags(0x0800_0000);
    }
    let output = command
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let message = stderr.trim();
        return Err(if message.is_empty() {
            format!("curl exited with {}", output.status)
        } else {
            message.to_string()
        });
    }
    parse_atom(&String::from_utf8_lossy(&output.stdout))
}

/// Parse the small Atom subset used by GitHub's releases feed.
pub fn parse_atom(xml: &str) -> Result<Vec<ReleaseEntry>, String> {
    let mut entries = Vec::new();
    for chunk in xml.split("<entry").skip(1) {
        let entry = chunk.split("</entry>").next().unwrap_or(chunk);
        let title = inner(entry, "title").unwrap_or_default();
        let version = title
            .trim()
            .trim_start_matches("GitLoom")
            .trim()
            .trim_start_matches('v')
            .trim()
            .to_string();
        if version.is_empty() {
            continue;
        }
        let date = inner(entry, "updated")
            .unwrap_or_default()
            .chars()
            .take(10)
            .collect::<String>();
        let url = entry
            .split("<link")
            .skip(1)
            .find_map(|part| attribute(part, "href"))
            .filter(|href| href.starts_with("https://"))
            .unwrap_or_default();
        let notes = inner(entry, "content")
            .map(|html| html_to_text(&decode_entities(&html)))
            .unwrap_or_default();
        entries.push(ReleaseEntry {
            version,
            date,
            url,
            notes,
        });
    }
    if entries.is_empty() {
        return Err("The update feed contained no releases".to_string());
    }
    Ok(entries)
}

fn inner<'a>(text: &'a str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = text.find(&open)?;
    let after_open = start + open.len();
    let gt = text[after_open..].find('>')? + after_open;
    let close = format!("</{tag}>");
    let end = text[gt + 1..].find(&close)? + gt + 1;
    Some(text[gt + 1..end].trim().to_string())
}

fn attribute(text: &str, name: &str) -> Option<String> {
    let start = text.find(&format!("{name}=\""))? + name.len() + 2;
    let end = text[start..].find('"')? + start;
    Some(decode_entities(&text[start..end]))
}

fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let Some(end) = tail.find(';').filter(|end| *end <= 12) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let entity = &tail[1..end];
        let decoded = match entity {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "nbsp" => Some(' '),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|n| u32::from_str_radix(n, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|n| n.parse::<u32>().ok()))
                .and_then(char::from_u32),
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &tail[end + 1..];
        } else {
            out.push('&');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

fn html_to_text(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut tag = String::new();
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let lower = tag.to_ascii_lowercase();
                if lower == "br" || lower == "br/" || lower == "br /" {
                    text.push('\n');
                } else if lower.starts_with("li") {
                    text.push_str("\n• ");
                } else if lower.starts_with("/p")
                    || lower.starts_with("/li")
                    || lower.starts_with("/h")
                    || lower.starts_with("/div")
                    || lower.starts_with("/pre")
                {
                    text.push('\n');
                } else if lower.starts_with("p")
                    || lower.starts_with("h2")
                    || lower.starts_with("h3")
                    || lower.starts_with("div")
                {
                    if !text.is_empty() && !text.ends_with('\n') {
                        text.push('\n');
                    }
                }
            }
            _ if in_tag => tag.push(ch),
            _ => text.push(ch),
        }
    }
    let text = decode_entities(&text);
    let mut lines = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if !line.is_empty() {
            lines.push(line.to_string());
        }
    }
    lines.join("\n")
}

/// True when `candidate` is a later stable semantic version than `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    fn parts(v: &str) -> Option<Vec<u64>> {
        let stable = v.trim().trim_start_matches('v');
        let stable = stable.split_once('-').map(|(version, _)| version).unwrap_or(stable);
        if stable.is_empty() { return None; }
        stable.split('.').map(|p| p.parse().ok()).collect()
    }
    let (Some(mut candidate), Some(mut current)) = (parts(candidate), parts(current)) else {
        return false;
    };
    let len = candidate.len().max(current.len());
    candidate.resize(len, 0);
    current.resize(len, 0);
    candidate > current
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<feed>
<entry>
  <updated>2026-12-25T13:34:01Z</updated>
  <link rel="alternate" type="text/html" href="https://github.com/yiqiui/gitloom/releases/tag/v0.1.12"/>
  <title>GitLoom v0.1.12</title>
  <content type="html">&lt;p&gt;中文：行内 Blame 回归。&lt;br&gt;
English: Inline blame returns &amp;amp; works.&lt;/p&gt;
&lt;ul&gt;&lt;li&gt;One&lt;/li&gt;&lt;li&gt;Two&lt;/li&gt;&lt;/ul&gt;</content>
</entry>
<entry>
  <updated>2026-12-24T00:47:15Z</updated>
  <link rel="alternate" type="text/html" href="https://github.com/yiqiui/gitloom/releases/tag/v0.1.10"/>
  <title>GitLoom v0.1.10</title>
  <content type="html">&lt;p&gt;Older&lt;/p&gt;</content>
</entry>
</feed>"#;

    #[test]
    fn parses_atom_entries_and_strips_html() {
        let entries = parse_atom(SAMPLE).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].version, "0.1.12");
        assert_eq!(entries[0].date, "2026-12-25");
        assert_eq!(
            entries[0].url,
            "https://github.com/yiqiui/gitloom/releases/tag/v0.1.12"
        );
        assert!(entries[0].notes.contains("行内 Blame 回归"));
        assert!(entries[0].notes.contains("Inline blame returns & works"));
        assert!(entries[0].notes.contains("• One"));
        assert!(!entries[0].notes.contains("<li>"));
        assert_eq!(entries[1].version, "0.1.10");
    }

    #[test]
    fn compares_semantic_versions_numerically() {
        assert!(is_newer("0.2.0", "0.1.12"));
        assert!(is_newer("0.1.12", "0.1.9"));
        assert!(!is_newer("0.1.12", "0.1.12"));
        assert!(!is_newer("0.1.9", "0.1.12"));
        assert!(is_newer("v1.0.0", "0.99.99"));
        assert!(is_newer("0.3.0", "0.2.0-rc.1"));
        assert!(!is_newer("0.2.0", "0.2.0-rc.1"));
        assert!(!is_newer("0.2.1", "garbage"));
        assert!(is_newer("0.3.999", "0.2-rc.1"));
    }

    #[test]
    fn mirror_uses_the_configured_proxy_prefix() {
        assert_eq!(feed_url("mirror"), format!("{MIRROR_PREFIX}{OFFICIAL_FEED}"));
        assert_eq!(feed_url("anything-else"), OFFICIAL_FEED);
    }
}
