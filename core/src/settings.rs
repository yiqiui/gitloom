//! User settings persisted to `~/.gitloom/settings.toml`.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Zh,
    ZhTw,
    Ja,
    Ko,
    Fr,
    De,
    Ru,
    Es,
    Pt,
}

/// User-customizable RGB colors for the UI (hex strings like "#2B2D30").
/// Kept as strings so settings stay readable and forward-compatible.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct CustomTheme {
    pub accent: String,
    pub background: String,
    pub panel: String,
    pub text: String,
    pub button: String,
    pub border: String,
    /// Optional background image file (PNG/JPG). Painted behind the main window
    /// with `background_opacity` so it never hurts text legibility.
    pub background_image: Option<String>,
    pub background_opacity: f32,
    /// Overall window transparency (1.0 = opaque).
    pub window_opacity: f32,
    /// Named preset (e.g. "midnight", "forest", "solarized", "custom").
    pub preset: String,
}

impl Default for CustomTheme {
    fn default() -> Self {
        CustomTheme {
            accent: "#3574F0".into(),
            background: "#1E1F22".into(),
            panel: "#2B2D30".into(),
            text: "#DFE1E5".into(),
            button: "#2B2D30".into(),
            border: "#43454A".into(),
            background_image: None,
            background_opacity: 0.22,
            window_opacity: 1.0,
            preset: "idea-dark".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdatePolicy {
    #[default]
    Merge,
    Rebase,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct Settings {
    pub theme: Theme,
    pub lang: Lang,
    pub git_path: Option<String>,
    pub default_clone_dir: Option<String>,
    pub recent_repos: Vec<String>,
    /// The repositories to open again at the next start, in the order they were shown.
    pub open_repos: Vec<String>,
    pub update_policy: UpdatePolicy,
    pub sign_off: bool,
    /// Sign commits with the configured GPG or SSH key.
    pub sign_commits: bool,
    /// GPG signing key id (user.signingkey).
    pub signing_key: Option<String>,
    /// Persisted changelists and their file assignments (path -> list name).
    pub changelists: Vec<String>,
    pub file_changelists: HashMap<String, String>,
    /// Persisted recent commit messages.
    pub commit_messages: Vec<String>,
    /// User-defined pre-commit checks (description strings).
    pub commit_checks: Vec<String>,
    /// Custom key bindings: action id -> key name (e.g. "Ctrl+K").
    pub keymap: std::collections::HashMap<String, String>,
    /// HTTP(S) proxy URL passed to git.
    pub proxy: Option<String>,
    /// SSH private key passed via `core.sshCommand`.
    pub ssh_key: Option<String>,
    /// Custom action scripts: name -> command line.
    pub custom_actions: std::collections::HashMap<String, String>,
    /// Hook scripts run before/after commit.
    pub pre_commit_hook: Option<String>,
    pub post_commit_hook: Option<String>,
    /// Show GitLens-style inline blame annotations in the diff viewer.
    pub inline_blame: bool,
    /// UI font size in points (10-20); applied via egui global scale.
    pub font_size: f32,
    /// Font family: "System" (built-in proportional) or "Mono".
    pub font_family: String,
    /// Last selected settings category (ui state, persisted for convenience).
    pub settings_tab: String,
    /// IDEA's staging area: show staged and unstaged changes as separate groups.
    pub staging_area: bool,
    /// Branches pinned to the top of the Branches popup.
    pub favorite_branches: Vec<String>,
    pub side_by_side: bool,
    /// Diff viewer: color source code tokens.
    pub syntax_highlight: bool,
    /// Tool window dock side: "left" or "bottom".
    pub tool_dock: String,
    /// Tool window floating (undocked) mode.
    pub tool_float: bool,
    /// Let git prompt for HTTPS credentials (off by default to avoid hangs).
    pub credential_prompt: bool,
    pub window_size: Option<[f32; 2]>,
    /// Custom RGB theme colors and optional background image.
    pub custom_theme: CustomTheme,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: Theme::System,
            lang: Lang::En,
            git_path: None,
            default_clone_dir: None,
            recent_repos: Vec::new(),
            open_repos: Vec::new(),
            update_policy: UpdatePolicy::Merge,
            sign_off: false,
            sign_commits: false,
            signing_key: None,
            changelists: vec!["Default".to_string()],
            file_changelists: HashMap::new(),
            commit_messages: Vec::new(),
            commit_checks: Vec::new(),
            keymap: default_keymap(),
            proxy: None,
            ssh_key: None,
            custom_actions: std::collections::HashMap::new(),
            pre_commit_hook: None,
            post_commit_hook: None,
            inline_blame: true,
            font_size: 13.0,
            font_family: "System".to_string(),
            settings_tab: "appearance".to_string(),
            staging_area: true,
            favorite_branches: Vec::new(),
            side_by_side: true,
            syntax_highlight: true,
            tool_dock: "left".to_string(),
            tool_float: false,
            credential_prompt: false,
            window_size: None,
            custom_theme: CustomTheme::default(),
        }
    }
}

impl Settings {
    pub fn dir() -> PathBuf {
        dirs::home_dir()
            .map(|h| h.join(".gitloom"))
            .unwrap_or_else(|| PathBuf::from(".gitloom"))
    }

    pub fn path() -> PathBuf {
        Self::dir().join("settings.toml")
    }

    /// A corrupt file is moved aside instead of failing the start-up.
    pub fn load() -> Settings {
        let path = Self::path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Settings::default();
        };
        match toml::from_str::<Settings>(&text) {
            Ok(mut s) => {
                // Older settings files have an empty keymap; populate defaults while keeping
                // any user-defined overrides.
                if s.keymap.is_empty() {
                    s.keymap = default_keymap();
                }
                s
            }
            Err(_) => {
                let _ = fs::rename(&path, path.with_extension("toml.bak"));
                Settings::default()
            }
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        fs::create_dir_all(Self::dir())?;
        let tmp = Self::dir().join("settings.toml.tmp");
        fs::write(&tmp, toml::to_string_pretty(self).unwrap_or_default())?;
        fs::rename(&tmp, Self::path())
    }

    pub fn git(&self) -> String {
        self.git_path
            .clone()
            .filter(|p| !p.trim().is_empty())
            .unwrap_or_else(|| "git".to_string())
    }

    pub fn push_recent(&mut self, repo: &str) {
        self.recent_repos.retain(|r| r != repo);
        self.recent_repos.insert(0, repo.to_string());
        self.recent_repos.truncate(10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_tolerate_unknown_fields() {
        let s = Settings {
            theme: Theme::Light,
            sign_off: true,
            ..Settings::default()
        };
        let text = toml::to_string(&s).unwrap();
        let back: Settings = toml::from_str(&format!("future_option = 1\n{text}")).unwrap();
        assert_eq!((back.theme, back.sign_off), (Theme::Light, true));
    }

    #[test]
    fn recent_repos_are_unique_and_newest_first() {
        let mut s = Settings::default();
        s.push_recent("a");
        s.push_recent("b");
        s.push_recent("a");
        assert_eq!(s.recent_repos, vec!["a", "b"]);
    }
}

/// Normalizes a shortcut string for comparison: trims, lowercases and unifies the
/// modifier spelling so "Ctrl+Shift+K", "ctrl+shift+k" and "Cmd+Shift+K" compare equal.
pub fn normalize_binding(binding: &str) -> String {
    binding
        .split('+')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| match p.to_ascii_lowercase().as_str() {
            "cmd" | "command" => "ctrl".to_string(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Returns the action name that conflicts with `action`/`binding`, if any.
pub fn conflicting_action(
    keymap: &std::collections::HashMap<String, String>,
    action: &str,
    binding: &str,
) -> Option<String> {
    let want = normalize_binding(binding);
    if want.is_empty() {
        return None;
    }
    keymap
        .iter()
        .find(|(a, b)| a.as_str() != action && normalize_binding(b) == want)
        .map(|(a, _)| a.clone())
}

/// Default key bindings (used to populate the keymap UI and runtime shortcuts).
pub fn default_keymap() -> std::collections::HashMap<String, String> {
    let mut m = std::collections::HashMap::new();
    for (action, key) in [
        ("commit", "Ctrl+K"), ("commit_push", "Ctrl+Shift+Enter"), ("push", "Ctrl+Shift+K"),
        ("pull", "Ctrl+P"), ("fetch", "Ctrl+F"), ("update", "Ctrl+T"),
        ("refresh", "Ctrl+Alt+Y"), ("rollback", "Ctrl+Alt+Z"), ("diff", "Ctrl+D"),
        ("find", "Ctrl+Shift+A"), ("ops", "Alt+`"),
    ] {
        m.insert(action.to_string(), key.to_string());
    }
    m
}

#[cfg(test)]
mod keymap_tests {
    use super::*;

    #[test]
    fn normalize_unifies_case_cmd_and_spacing() {
        assert_eq!(normalize_binding(" Ctrl+Shift+K "), normalize_binding("cmd+shift+k"));
        assert_eq!(normalize_binding("Ctrl+K"), normalize_binding("ctrl + k"));
    }

    #[test]
    fn detects_conflicts_but_not_self() {
        let mut map = default_keymap();
        // A duplicate binding on another action is a conflict.
        assert_eq!(conflicting_action(&map, "push", "Ctrl+K"), Some("commit".to_string()));
        // The action's own binding is not a conflict.
        assert_eq!(conflicting_action(&map, "commit", "Ctrl+K"), None);
        // A unique binding is fine.
        assert_eq!(conflicting_action(&map, "commit", "Ctrl+Alt+Q"), None);
        // Case-insensitive conflict detection.
        map.insert("push".into(), "ctrl+k".into());
        assert_eq!(conflicting_action(&map, "x", "CTRL+K").is_some(), true);
    }
}
