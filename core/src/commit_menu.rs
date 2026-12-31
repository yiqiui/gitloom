//! Commit context-menu commands, labels and keyboard shortcuts live in the
//! core model so both the shell and the unit tests agree on the exact action
//! keys. This module deliberately has no UI dependency.

/// Every command reachable from the commit list right-click menu, in display
/// order. Action keys use the same `prefix:argument` shape as the rest of
/// `GitLoomState::action`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitCommand {
    pub action: String,
    pub label: &'static str,
    /// `None` hides the shortcut column for an unavailable shortcut.
    pub shortcut: Option<&'static str>,
    pub enabled: bool,
    pub danger: bool,
}

/// Stable identifiers used in the action key. They are also the suffixes of
/// the matching entries in `Record Shortcut`'s action list.
pub const COMMAND_CHERRY: &str = "history_cherry_pick";
pub const COMMAND_REVERT: &str = "history_revert";
pub const COMMAND_CHERRY_NO_COMMIT: &str = "history_cherry_no_commit";
pub const COMMAND_REVERT_NO_COMMIT: &str = "history_revert_no_commit";
pub const COMMAND_REWORD: &str = "history_reword";
pub const COMMAND_DROP: &str = "history_drop";
pub const COMMAND_RESET_SOFT: &str = "history_reset_soft";
pub const COMMAND_RESET_MIXED: &str = "history_reset_mixed";
pub const COMMAND_RESET_HARD: &str = "history_reset_hard";
pub const COMMAND_RESET_KEEP: &str = "history_reset_keep";
pub const COMMAND_CHECKOUT: &str = "history_checkout";
pub const COMMAND_BRANCH: &str = "history_new_branch";
pub const COMMAND_TAG: &str = "history_new_tag";
pub const COMMAND_COPY_HASH: &str = "history_copy_hash";
pub const COMMAND_COPY_SUBJECT: &str = "history_copy_subject";
pub const COMMAND_REBASE_PLAN: &str = "history_rebase_plan";
pub const COMMAND_COMPARE: &str = "history_compare";
pub const COMMAND_SPLIT: &str = "history_split";
pub const COMMAND_PUSH_UPTO: &str = "history_push_upto";

/// Build the actions for one full commit record. Branch-local resets require
/// the commit to be reachable from HEAD; reword, drop and rebase require a
/// single-parent commit in that lineage. Callers validate those graph rules
/// before enabling the menu; operations on another commit remain possible.
pub fn commit_commands(
    hash: &str,
    subject: &str,
    has_parent: bool,
    local_reset: bool,
) -> Vec<CommitCommand> {
    let mut out = Vec::with_capacity(13);
    let mut push = |key: &str, label: &'static str, enabled: bool, danger: bool| {
        out.push(CommitCommand {
            action: format!("{key}:{hash}"),
            label,
            shortcut: None,
            enabled,
            danger,
        });
    };
    // Rewrites and branch moves. Only hard reset discards local changes.
    push(COMMAND_CHERRY, "Cherry-pick", true, false);
    push(COMMAND_REVERT, "Revert", true, false);
    push(COMMAND_CHERRY_NO_COMMIT, "Cherry-pick (no commit)", true, false);
    push(COMMAND_REVERT_NO_COMMIT, "Revert (no commit)", true, false);
    let soft = has_parent && local_reset;
    push(COMMAND_REWORD, "Reword…", soft, false);
    push(COMMAND_DROP, "Drop…", soft, true);
    push(COMMAND_RESET_SOFT, "Reset (Soft)…", soft, false);
    push(COMMAND_RESET_MIXED, "Reset (Mixed)…", soft, false);
    push(COMMAND_RESET_HARD, "Reset (Hard)…", local_reset, true);
    push(COMMAND_RESET_KEEP, "Reset (Keep)…", local_reset, false);
    push(COMMAND_CHECKOUT, "Checkout Revision (detached)…", true, true);
    push(COMMAND_BRANCH, "New Branch Here…", true, false);
    push(COMMAND_TAG, "New Tag Here…", true, false);
    push(COMMAND_PUSH_UPTO, "Push up to Here…", true, false);
    push(COMMAND_REBASE_PLAN, "Interactive Rebase…", soft, false);
    push(COMMAND_COMPARE, "Compare with HEAD", true, false);
    push(COMMAND_SPLIT, "Split Commit (AI)…", true, false);
    // Copy commands are not Git mutations and are safe at any commit.
    out.push(CommitCommand {
        action: format!("{COMMAND_COPY_HASH}:{hash}"),
        label: "Copy Commit Hash",
        shortcut: None,
        enabled: !hash.is_empty(),
        danger: false,
    });
    out.push(CommitCommand {
        action: format!("{COMMAND_COPY_SUBJECT}:{hash}"),
        label: "Copy Commit Subject",
        shortcut: None,
        enabled: !subject.is_empty(),
        danger: false,
    });
    out
}

/// Shortcut hints shown in menus and documentation. The real binding is
/// user-editable in Settings → Keymap; callers replace these with the current
/// binding where one exists.
pub fn default_shortcut(command: &str) -> Option<&'static str> {
    match command {
        COMMAND_CHERRY => Some("Ctrl+Alt+P"),
        COMMAND_REVERT => Some("Ctrl+Alt+U"),
        COMMAND_REWORD => Some("F2"),
        COMMAND_DROP => Some("Ctrl+Alt+D"),
        COMMAND_BRANCH => Some("Ctrl+Alt+B"),
        COMMAND_TAG => Some("Ctrl+Alt+G"),
        COMMAND_RESET_SOFT => Some("Ctrl+Alt+S"),
        COMMAND_RESET_MIXED => Some("Ctrl+Alt+M"),
        COMMAND_RESET_HARD => Some("Ctrl+Alt+H"),
        COMMAND_RESET_KEEP => Some("Ctrl+Alt+Shift+K"),
        COMMAND_CHECKOUT => Some("Ctrl+Alt+O"),
        COMMAND_REBASE_PLAN => Some("Ctrl+Alt+R"),
        COMMAND_COPY_HASH => Some("Ctrl+Alt+C"),
        COMMAND_COPY_SUBJECT => Some("Ctrl+Alt+X"),
        _ => None,
    }
}

pub const COMMAND_INTERACTIVE_REBASE: &str = COMMAND_REBASE_PLAN;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_commit_disables_rewrites_that_need_a_parent() {
        let commands = commit_commands("abc123", "initial", false, false);
        let by_name = |name: &str| {
            commands
                .iter()
                .find(|c| c.action.starts_with(&format!("{name}:")))
                .expect("command present")
        };
        assert!(!by_name(COMMAND_REWORD).enabled);
        assert!(!by_name(COMMAND_DROP).enabled);
        assert!(!by_name(COMMAND_RESET_HARD).enabled);
        assert!(!by_name(COMMAND_REBASE_PLAN).enabled);
        assert!(!by_name(COMMAND_RESET_SOFT).enabled);
        assert!(!by_name(COMMAND_RESET_MIXED).enabled);
        assert!(!by_name(COMMAND_RESET_HARD).enabled);
        assert!(by_name(COMMAND_CHERRY).enabled);
        assert!(by_name(COMMAND_REVERT).enabled);
        assert!(by_name(COMMAND_BRANCH).enabled);
        assert!(by_name(COMMAND_TAG).enabled);
    }

    #[test]
    fn commit_commands_bind_the_requested_hash() {
        let commands = commit_commands("deadbeef", "message", true, true);
        assert!(commands.iter().all(|c| c.action.ends_with("deadbeef")));
        assert!(commands
            .iter()
            .filter(|c| c.danger)
            .any(|c| c.action.starts_with(COMMAND_RESET_HARD)));
        assert!(!commands
            .iter()
            .find(|c| c.action.starts_with(COMMAND_CHERRY))
            .unwrap()
            .danger);
    }

    #[test]
    fn every_default_shortcut_belongs_to_a_visible_command() {
        for command in [
            COMMAND_CHERRY,
            COMMAND_REVERT,
            COMMAND_REWORD,
            COMMAND_DROP,
            COMMAND_RESET_SOFT,
            COMMAND_RESET_MIXED,
            COMMAND_RESET_HARD,
            COMMAND_RESET_KEEP,
            COMMAND_CHECKOUT,
            COMMAND_BRANCH,
            COMMAND_TAG,
            COMMAND_REBASE_PLAN,
            COMMAND_COPY_HASH,
            COMMAND_COPY_SUBJECT,
        ] {
            assert!(default_shortcut(command).is_some(), "{command}");
        }
    }
}
