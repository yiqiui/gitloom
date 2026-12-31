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
    /// Follow the operating system's UI language, evaluated when applied.
    #[default]
    System,
}

impl Lang {
    /// Resolve the selected language against the current system locale.
    pub fn resolved(self) -> Lang {
        if self == Lang::System {
            Lang::from_locale(sys_locale::get_locale().as_deref().unwrap_or("en"))
        } else {
            self
        }
    }

    /// Map a BCP-47 style locale to one of the bundled translations.
    pub fn from_locale(locale: &str) -> Lang {
        let locale = locale.to_lowercase().replace('_', "-");
        let mut parts = locale.split('-');
        let language = parts.next().unwrap_or_default();
        match language {
            "zh" => {
                if locale.contains("hant")
                    || parts.any(|part| matches!(part, "tw" | "hk" | "mo"))
                {
                    Lang::ZhTw
                } else {
                    Lang::Zh
                }
            }
            "ja" => Lang::Ja,
            "ko" => Lang::Ko,
            "fr" => Lang::Fr,
            "de" => Lang::De,
            "ru" => Lang::Ru,
            "es" => Lang::Es,
            "pt" => Lang::Pt,
            _ => Lang::En,
        }
    }
}

/// Accept both the plain enum names written by older versions (`zh`, `zhtw`)
/// and BCP-47 style tags (`zh-CN`, `en-US`, `zh-Hant`). A tag that older builds
/// or a hand-edited settings file left behind used to fail the whole TOML
/// parse and silently reset every other preference to its default.
fn deserialize_lang<'de, D>(deserializer: D) -> Result<Lang, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = String::deserialize(deserializer)?;
    let key = raw.trim().to_ascii_lowercase();
    Ok(match key.as_str() {
        "system" => Lang::System,
        "zh" => Lang::Zh,
        "zhtw" => Lang::ZhTw,
        "ja" => Lang::Ja,
        "ko" => Lang::Ko,
        "fr" => Lang::Fr,
        "de" => Lang::De,
        "ru" => Lang::Ru,
        "es" => Lang::Es,
        "pt" => Lang::Pt,
        "en" => Lang::En,
        other => Lang::from_locale(other),
    })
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
    /// Named preset (e.g. "midnight", "forest", "solarized", "custom").
    pub preset: String,
}

impl Default for CustomTheme {
    fn default() -> Self {
        CustomTheme {
            accent: "#4C8BF5".into(),
            background: "#2B2D30".into(),
            panel: "#3C3F41".into(),
            text: "#BBBBBB".into(),
            button: "#3C3F41".into(),
            border: "#4B4E51".into(),
            background_image: None,
            background_opacity: 0.22,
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
    #[serde(deserialize_with = "deserialize_lang")]
    pub lang: Lang,
    /// Empty means the system UI font.  A concrete family name is applied to
    /// both the chrome and the editor.
    pub font_family: String,
    pub git_path: Option<String>,
    pub default_clone_dir: Option<String>,
    /// The repositories to open again at the next start, in the order they were shown.
    pub open_repos: Vec<String>,
    pub update_policy: UpdatePolicy,
    pub sign_off: bool,
    /// Sign commits with the configured GPG or SSH key.
    pub sign_commits: bool,
    /// Persisted changelists and their file assignments (path -> list name).
    pub changelists: Vec<String>,
    pub file_changelists: HashMap<String, String>,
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
    /// Base UI font size in points; the GPUI frontend scales its text styles from it.
    pub font_size: f32,
    /// Last selected settings category (ui state, persisted for convenience).
    pub settings_tab: String,
    /// IDEA's staging area: show staged and unstaged changes as separate groups.
    pub staging_area: bool,
    /// Branches pinned to the top of the branch list.
    pub favorite_branches: Vec<String>,
    pub side_by_side: bool,
    /// Diff viewer: color source code tokens.
    pub syntax_highlight: bool,
    /// Diff viewer: show author / date / summary on the active line.
    pub inline_blame: bool,
    /// Let git prompt for HTTPS credentials (off by default to avoid hangs).
    pub credential_prompt: bool,
    /// Custom RGB theme colors and optional background image.
    pub custom_theme: CustomTheme,
    /// Which endpoint the Updates page asks for release notes (`github` or
    /// `mirror`).
    pub update_source: String,
    /// Check the release feed when a new app session starts.
    pub auto_check_updates: bool,
    /// Commit message template applied into the commit box on demand.
    pub commit_template_text: String,
    /// OpenAI-compatible base URL (e.g. https://api.openai.com/v1) for AI commit messages.
    pub ai_base_url: String,
    /// API key for AI commit messages. Empty keeps generation 100% local/offline.
    pub ai_api_key: String,
    /// Model name for AI commit messages (e.g. gpt-4o-mini).
    pub ai_model: String,
    /// Diff viewer: ignore whitespace (0 none, 1 trailing whitespace, 2 all whitespace).
    pub diff_whitespace: u8,
    /// Diff viewer: number of context lines around each hunk.
    pub diff_context: u8,
    /// Fetch remotes in the background after a repository is opened.
    pub auto_fetch: bool,
    /// Minimum number of minutes between automatic fetches.
    pub auto_fetch_minutes: u32,
    /// Commit signing key format: `gpg` or `ssh`.
    pub signing_format: String,
    /// Optional key id (GPG) or public key path (SSH) passed to `-S`.
    pub signing_key: Option<String>,
    /// Recently used commit messages, newest first.
    pub commit_history: Vec<String>,
    /// Command line of the external editor (e.g. `code -g`); empty = OS default.
    pub external_editor: Option<String>,
    /// Command line of the external terminal (e.g. `wt -d`); empty = OS default.
    pub external_terminal: Option<String>,
    /// Local History: how many snapshots to keep per file (0 = built-in default).
    pub local_history_retention: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: Theme::System,
            lang: Lang::System,
            font_family: String::new(),
            git_path: None,
            default_clone_dir: None,
            open_repos: Vec::new(),
            update_policy: UpdatePolicy::Merge,
            sign_off: false,
            sign_commits: false,
            changelists: vec!["Default".to_string()],
            file_changelists: HashMap::new(),
            keymap: default_keymap(),
            proxy: None,
            ssh_key: None,
            custom_actions: std::collections::HashMap::new(),
            pre_commit_hook: None,
            post_commit_hook: None,
            font_size: 13.0,
            settings_tab: "appearance".to_string(),
            staging_area: true,
            favorite_branches: Vec::new(),
            side_by_side: true,
            syntax_highlight: true,
            inline_blame: true,
            credential_prompt: false,
            custom_theme: CustomTheme::default(),
            update_source: "github".to_string(),
            auto_check_updates: true,
            commit_template_text: String::new(),
            ai_base_url: String::new(),
            ai_api_key: String::new(),
            ai_model: "gpt-4o-mini".to_string(),
            diff_whitespace: 0,
            diff_context: 3,
            auto_fetch: false,
            auto_fetch_minutes: 10,
            signing_format: "gpg".to_string(),
            signing_key: None,
            commit_history: Vec::new(),
            external_editor: None,
            external_terminal: None,
            local_history_retention: 50,
        }
    }
}

impl Settings {
    pub fn dir() -> PathBuf {
        // `GITLOOM_CONFIG_DIR` lets portable installs (and the UI tests) keep settings
        // next to the repository instead of in the user profile.
        if let Some(dir) = std::env::var_os("GITLOOM_CONFIG_DIR") {
            if !dir.is_empty() {
                return PathBuf::from(dir);
            }
        }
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
                migrate_legacy_keymap(&mut s.keymap);
                backfill_default_keymap(&mut s.keymap);
                s
            }
            Err(_) => {
                // Windows refuses to rename over an existing file. Drop the
                // previous backup first so a broken settings file is actually
                // set aside instead of being re-read (and re-failing) forever.
                let backup = path.with_extension("toml.bak");
                let _ = fs::remove_file(&backup);
                let _ = fs::rename(&path, &backup);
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
    fn removed_settings_fields_are_tolerated() {
        let mut text = toml::to_string(&Settings::default()).unwrap();
        text.push_str("\nwindow_opacity = 0.5\ntool_dock = \"left\"\n");
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.theme, Settings::default().theme);
    }

    #[test]
    fn inline_blame_defaults_on_for_old_settings_files() {
        let mut text = toml::to_string(&Settings::default()).unwrap();
        text = text
            .lines()
            .filter(|line| !line.starts_with("inline_blame ="))
            .collect::<Vec<_>>()
            .join("\n");
        let back: Settings = toml::from_str(&text).unwrap();
        assert!(back.inline_blame);
        assert!(Settings::default().inline_blame);
    }

    #[test]
    fn language_tags_and_enum_names_both_parse() {
        let zh: Settings = toml::from_str("lang = \"zh-CN\"").unwrap();
        assert_eq!(zh.lang, Lang::Zh);
        let tw: Settings = toml::from_str("lang = \"zh-TW\"").unwrap();
        assert_eq!(tw.lang, Lang::ZhTw);
        let plain: Settings = toml::from_str("lang = \"zhtw\"").unwrap();
        assert_eq!(plain.lang, Lang::ZhTw);
        let en: Settings = toml::from_str("lang = \"en-US\"").unwrap();
        assert_eq!(en.lang, Lang::En);
        let text = toml::to_string(&Settings::default()).unwrap();
        let sys: Settings = toml::from_str(&text).unwrap();
        assert_eq!(sys.lang, Lang::System);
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
        ("open_commit", "Ctrl+K"), ("commit", "Ctrl+Enter"),
        ("commit_push", "Ctrl+Shift+Enter"), ("push", "Ctrl+Shift+K"),
        ("pull", "Ctrl+P"), ("fetch", "Ctrl+F"), ("update", "Ctrl+T"),
        ("refresh", "Ctrl+Alt+Y"), ("rollback", "Ctrl+Alt+Z"), ("diff", "Ctrl+D"),
        ("prompt:find_action", "Ctrl+Shift+A"), ("menu:git", "Alt+`"),
        ("history_cherry_pick", "Ctrl+Alt+P"), ("history_revert", "Ctrl+Alt+U"),
        ("history_reword", "F2"), ("history_drop", "Ctrl+Alt+D"),
        ("history_new_branch", "Ctrl+Alt+B"), ("history_new_tag", "Ctrl+Alt+G"),
        ("history_rebase_plan", "Ctrl+Alt+R"), ("history_copy_hash", "Ctrl+Alt+C"),
        ("history_reset_soft", "Ctrl+Alt+S"), ("history_reset_mixed", "Ctrl+Alt+M"),
        ("history_reset_hard", "Ctrl+Alt+H"), ("history_checkout", "Ctrl+Alt+O"),
        ("history_copy_subject", "Ctrl+Alt+X"),
    ] {
        m.insert(action.to_string(), key.to_string());
    }
    m
}

/// Upgrades keymaps saved by older releases. The old defaults bound `commit`
/// to Ctrl+K and had no explicit command palette/menu action names. Migrating
/// here keeps those bindings equivalent and, critically, prevents an old
/// Ctrl+K from silently turning into an immediate commit in the new keymap.
pub fn migrate_legacy_keymap(map: &mut std::collections::HashMap<String, String>) {
    let legacy_commit = map.get("commit").is_some_and(|b| normalize_binding(b) == "ctrl+k")
        && !map.contains_key("open_commit");
    if legacy_commit {
        map.remove("commit");
        map.insert("open_commit".into(), "Ctrl+K".into());
        map.insert("commit".into(), "Ctrl+Enter".into());
    }
    if let Some(binding) = map.remove("find") {
        map.entry("prompt:find_action".into()).or_insert(binding);
    }
    if let Some(binding) = map.remove("ops") {
        map.entry("menu:git".into()).or_insert(binding);
    }
}

/// Add shortcuts introduced by newer releases to an existing keymap. A user's
/// binding is never overwritten, and a new default is skipped when it would
/// collide with a custom binding. This is what makes commit context-menu
/// shortcuts work for profiles saved before those actions existed.
pub fn backfill_default_keymap(map: &mut std::collections::HashMap<String, String>) {
    for (action, binding) in default_keymap() {
        if map.contains_key(&action) || conflicting_action(map, &action, &binding).is_some() {
            continue;
        }
        map.insert(action, binding);
    }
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
        assert_eq!(conflicting_action(&map, "push", "Ctrl+P"), Some("pull".to_string()));
        // The action's own binding is not a conflict.
        assert_eq!(conflicting_action(&map, "commit", "Ctrl+Enter"), None);
        // A unique binding is fine.
        assert_eq!(conflicting_action(&map, "commit", "Ctrl+Alt+Q"), None);
        // Case-insensitive conflict detection.
        map.insert("push".into(), "ctrl+k".into());
        assert_eq!(conflicting_action(&map, "x", "CTRL+K").is_some(), true);
    }

    #[test]
    fn default_bindings_are_unique_and_have_real_handlers() {
        let map = default_keymap();
        let mut seen = std::collections::HashSet::new();
        for (action, binding) in &map {
            assert!(seen.insert(normalize_binding(binding)), "duplicate {binding}");
            assert!(!action.is_empty());
        }
        assert_eq!(map.get("commit").map(String::as_str), Some("Ctrl+Enter"));
        assert_eq!(map.get("open_commit").map(String::as_str), Some("Ctrl+K"));
        assert_eq!(map.get("prompt:find_action").map(String::as_str), Some("Ctrl+Shift+A"));
        assert_eq!(map.get("menu:git").map(String::as_str), Some("Alt+`"));
    }

    #[test]
    fn migrates_legacy_default_bindings_without_changing_new_ones() {
        let mut old = std::collections::HashMap::from([
            ("commit".to_string(), "Ctrl+K".to_string()),
            ("find".to_string(), "Ctrl+Shift+A".to_string()),
            ("ops".to_string(), "Alt+`".to_string()),
        ]);
        migrate_legacy_keymap(&mut old);
        assert_eq!(old.get("open_commit").map(String::as_str), Some("Ctrl+K"));
        assert_eq!(old.get("commit").map(String::as_str), Some("Ctrl+Enter"));
        assert_eq!(old.get("prompt:find_action").map(String::as_str), Some("Ctrl+Shift+A"));
        assert_eq!(old.get("menu:git").map(String::as_str), Some("Alt+`"));
        assert!(!old.contains_key("find") && !old.contains_key("ops"));

        let mut new = default_keymap();
        let snapshot = new.clone();
        migrate_legacy_keymap(&mut new);
        assert_eq!(new, snapshot);
    }

    #[test]
    fn backfills_new_shortcuts_into_an_old_profile() {
        let mut old = std::collections::HashMap::from([
            ("commit".to_string(), "Ctrl+K".to_string()),
            ("find".to_string(), "Ctrl+Shift+A".to_string()),
            ("ops".to_string(), "Alt+`".to_string()),
        ]);
        migrate_legacy_keymap(&mut old);
        backfill_default_keymap(&mut old);
        assert_eq!(old.get("history_reword").map(String::as_str), Some("F2"));
        assert_eq!(old.get("history_copy_subject").map(String::as_str), Some("Ctrl+Alt+X"));
        assert_eq!(old.get("open_commit").map(String::as_str), Some("Ctrl+K"));
        assert_eq!(old.get("find"), None);

        let mut custom = default_keymap();
        custom.remove("history_reword");
        custom.insert("my_action".into(), "F2".into());
        backfill_default_keymap(&mut custom);
        assert_eq!(custom.get("history_reword"), None);
    }

    #[test]
    fn default_settings_serialize_and_round_trip_in_toml() {
        let text =
            toml::to_string_pretty(&Settings::default()).expect("Settings must serialize to TOML");
        let back: Settings = toml::from_str(&text).expect("serialized settings must parse back");
        assert_eq!(back.diff_whitespace, 0);
        assert_eq!(back.diff_context, 3);
    }
}
