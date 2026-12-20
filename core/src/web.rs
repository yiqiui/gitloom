//! Hosting services: turning a remote URL into links to commits, branches and pull requests.

/// The kind of hosting service behind a remote URL, which decides the URL shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    GitHub,
    GitLab,
    Bitbucket,
    /// Anything else: treated like GitHub, the most common shape.
    Other,
}

/// A remote URL resolved to the service's web pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebRemote {
    pub host: Host,
    /// `https://host/owner/repo`, without a trailing `.git`.
    pub base: String,
    /// The host name, e.g. `github.com`.
    pub host_name: String,
}

impl WebRemote {
    /// Parses `https://`, `http://`, `ssh://`, `git://` and scp-like `git@host:path` remotes.
    pub fn parse(url: &str) -> Option<WebRemote> {
        let url = url.trim();
        if url.is_empty() {
            return None;
        }
        let (host_name, path) = if let Some(rest) = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))
            .or_else(|| url.strip_prefix("ssh://"))
            .or_else(|| url.strip_prefix("git://"))
        {
            let rest = rest.strip_prefix("git@").unwrap_or(rest);
            let (authority, path) = rest.split_once('/')?;
            let host = authority.rsplit('@').next().unwrap_or(authority);
            let host = host.split(':').next().unwrap_or(host);
            (host.to_string(), path.to_string())
        } else if let Some((user_host, path)) = url.split_once(':') {
            // scp-like: git@github.com:owner/repo.git (no scheme, not a Windows drive path).
            if user_host.contains('/') || user_host.len() <= 1 && !user_host.contains('@') {
                return None;
            }
            let host = user_host.rsplit('@').next().unwrap_or(user_host);
            if host.contains('\\') || host.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                return None;
            }
            (host.to_string(), path.trim_start_matches('/').to_string())
        } else {
            return None;
        };
        let path = path.trim_matches('/').trim_end_matches(".git").to_string();
        if host_name.is_empty() || !path.contains('/') {
            return None;
        }
        let lower = host_name.to_lowercase();
        let host = if lower == "github.com" || lower.ends_with(".github.com") || lower.contains("gitee") {
            Host::GitHub
        } else if lower.contains("gitlab") {
            Host::GitLab
        } else if lower.contains("bitbucket") {
            Host::Bitbucket
        } else {
            Host::Other
        };
        Some(WebRemote {
            host,
            base: format!("https://{host_name}/{path}"),
            host_name,
        })
    }

    /// Web page of a commit.
    pub fn commit_url(&self, hash: &str) -> String {
        match self.host {
            Host::GitLab => format!("{}/-/commit/{hash}", self.base),
            Host::Bitbucket => format!("{}/commits/{hash}", self.base),
            _ => format!("{}/commit/{hash}", self.base),
        }
    }

    /// Web page of a branch or tag.
    pub fn branch_url(&self, branch: &str) -> String {
        let encoded = encode_branch(branch);
        match self.host {
            Host::GitLab => format!("{}/-/tree/{encoded}", self.base),
            Host::Bitbucket => format!("{}/src/{encoded}", self.base),
            _ => format!("{}/tree/{encoded}", self.base),
        }
    }

    /// Page that creates a pull (merge) request from `branch` into `base`.
    pub fn compare_url(&self, base: &str, branch: &str) -> String {
        match self.host {
            Host::GitLab => format!(
                "{}/-/merge_requests/new?merge_request[source_branch]={}&merge_request[target_branch]={}",
                self.base,
                encode_branch(branch),
                encode_branch(base)
            ),
            Host::Bitbucket => format!(
                "{}/pull-requests/new?source={}&dest={}",
                self.base,
                encode_branch(branch),
                encode_branch(base)
            ),
            _ => format!(
                "{}/compare/{}...{}?expand=1",
                self.base,
                encode_branch(base),
                encode_branch(branch)
            ),
        }
    }

    /// Web page of a file (for "Open on GitHub" style actions).
    pub fn file_url(&self, rev: &str, path: &str) -> String {
        let rev = encode_branch(rev);
        let path = path.replace('\\', "/");
        match self.host {
            Host::GitLab => format!("{}/-/blob/{rev}/{path}", self.base),
            Host::Bitbucket => format!("{}/src/{rev}/{path}", self.base),
            _ => format!("{}/blob/{rev}/{path}", self.base),
        }
    }

    /// Whether pull requests can be opened with the `gh` CLI for this remote.
    pub fn uses_gh(&self) -> bool {
        self.host_name.eq_ignore_ascii_case("github.com")
    }

    /// Whether merge requests can be opened with the `glab` CLI for this remote.
    pub fn uses_glab(&self) -> bool {
        self.host == Host::GitLab && self.host_name.eq_ignore_ascii_case("gitlab.com")
    }
}

/// Percent-encodes the characters a branch name may contain that are not safe in a path segment.
pub fn encode_branch(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for b in name.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_usual_remote_shapes() {
        for url in [
            "https://github.com/acme/app.git",
            "https://github.com/acme/app",
            "git@github.com:acme/app.git",
            "ssh://git@github.com/acme/app.git",
            "git://github.com/acme/app.git",
            "https://token@github.com/acme/app.git",
        ] {
            let w = WebRemote::parse(url).unwrap_or_else(|| panic!("{url}"));
            assert_eq!(w.host, Host::GitHub, "{url}");
            assert_eq!(w.base, "https://github.com/acme/app", "{url}");
        }
        let gl = WebRemote::parse("git@gitlab.com:group/sub/app.git").unwrap();
        assert_eq!(gl.host, Host::GitLab);
        assert_eq!(gl.base, "https://gitlab.com/group/sub/app");
        let bb = WebRemote::parse("https://bitbucket.org/team/repo.git").unwrap();
        assert_eq!(bb.host, Host::Bitbucket);
    }

    #[test]
    fn builds_host_specific_links() {
        let gh = WebRemote::parse("git@github.com:acme/app.git").unwrap();
        assert_eq!(gh.commit_url("abc"), "https://github.com/acme/app/commit/abc");
        assert_eq!(gh.branch_url("feat/x"), "https://github.com/acme/app/tree/feat%2Fx");
        assert_eq!(
            gh.compare_url("main", "feat/x"),
            "https://github.com/acme/app/compare/main...feat%2Fx?expand=1"
        );
        assert_eq!(
            gh.file_url("main", "src/main.rs"),
            "https://github.com/acme/app/blob/main/src/main.rs"
        );
        let gl = WebRemote::parse("https://gitlab.com/a/b.git").unwrap();
        assert_eq!(gl.commit_url("abc"), "https://gitlab.com/a/b/-/commit/abc");
        assert!(gl.compare_url("main", "dev").contains("/-/merge_requests/new"));
        let bb = WebRemote::parse("https://bitbucket.org/a/b.git").unwrap();
        assert_eq!(bb.commit_url("abc"), "https://bitbucket.org/a/b/commits/abc");
    }

    #[test]
    fn rejects_things_that_are_not_remotes() {
        assert!(WebRemote::parse("").is_none());
        assert!(WebRemote::parse("C:\\repos\\app").is_none());
        assert!(WebRemote::parse("/home/me/app").is_none());
        assert!(WebRemote::parse("https://example.com/nothing").is_none());
    }
}
