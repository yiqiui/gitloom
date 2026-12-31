//! UI strings. The keys are the English texts, so a missing translation falls back to English.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::settings::Lang;

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(lang: Lang) {
    // `System` is a preference, never a concrete translation column.
    LANG.store(lang.resolved() as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::Zh,
        2 => Lang::ZhTw,
        3 => Lang::Ja,
        4 => Lang::Ko,
        5 => Lang::Fr,
        6 => Lang::De,
        7 => Lang::Ru,
        8 => Lang::Es,
        9 => Lang::Pt,
        _ => Lang::En,
    }
}

/// `(English, 简体中文)` pairs.
pub const MESSAGES: &[(&str, &str)] = &[
    ("Commit", "提交"),
    ("Commit...", "提交..."),
    ("Commit Message", "提交信息"),
    ("Commit message", "提交信息"),
    ("Commit message is empty", "提交信息为空"),
    ("Commit and Push", "提交并推送"),
    ("Commit and Push...", "提交并推送..."),
    ("Commit and Push (Active Changelist)", "提交并推送（当前更改列表）"),
    ("Create Patch...", "创建补丁..."),
    ("Amend commit", "修补提交"),
    ("Sign off", "签署提交"),
    ("Sign off by default", "默认签署提交"),
    ("Author", "作者"),
    ("Author name", "作者姓名"),
    ("Author email", "作者邮箱"),
    ("Recent commit messages", "最近的提交信息"),
    ("No recent messages", "没有最近的信息"),
    ("Rollback", "回滚"),
    ("Rollback...", "回滚..."),
    ("Rollback (Ctrl+Alt+Z)", "回滚 (Ctrl+Alt+Z)"),
    ("Changes rolled back", "已回滚更改"),
    ("Stage", "暂存"),
    ("Unstage", "取消暂存"),
    ("Unstaged", "已取消暂存"),
    ("Staged", "已暂存"),
    ("Staged version", "已暂存版本"),
    ("Current version", "当前版本"),
    ("Add to Git", "添加到 Git"),
    ("Added to git", "已添加到 Git"),
    ("Merge Conflicts", "合并冲突"),
    ("Changes", "更改"),
    ("Changes ({n})", "更改 ({n})"),
    ("Unversioned Files", "未纳入版本控制的文件"),
    ("No changes to commit", "没有可提交的更改"),
    ("No changes selected to commit", "未选择要提交的更改"),
    ("Nothing to commit", "没有可提交的内容"),
    ("No local changes to save", "没有可贮藏的本地更改"),
    ("Undo Last Commit", "撤消上次提交"),
    ("Undo Commit", "撤消提交"),
    ("Undo Commit...", "撤消提交..."),
    ("Commit undone", "已撤消提交"),
    ("Edit Commit Message...", "编辑提交信息..."),
    ("Reset Current Branch to Here", "将当前分支重置到此处"),
    ("Reset Current Branch to Here...", "将当前分支重置到此处..."),
    ("Reset completed", "重置完成"),
    ("Soft: keep all changes staged", "软重置：保留所有已暂存的更改"),
    ("Mixed: keep changes in the working tree", "混合重置：保留工作区中的更改"),
    ("Hard: discard all changes", "硬重置：丢弃所有更改"),
    ("Unversioned files will be deleted.", "未纳入版本控制的文件将被删除。"),
    ("Are you sure you want to rollback changes in {n} file(s)?", "确定要回滚 {n} 个文件中的更改吗？"),
    ("Are you sure you want to undo the commit \"{msg}\"? The changes will stay in the working tree.", "确定要撤消提交“{msg}”吗？更改将保留在工作区中。"),
    ("The current branch will be reset to the selected commit: {msg}", "当前分支将重置到所选提交：{msg}"),
    ("Select files to rollback", "请选择要回滚的文件"),
    ("{n} file(s) committed: {msg}", "已提交 {n} 个文件：{msg}"),
    ("Graph", "图"),
    ("Message", "消息"),
    ("Author:", "作者："),
    ("Committer:", "提交者："),
    ("Date", "日期"),
    ("Date:", "日期："),
    ("Hash", "哈希"),
    ("Show Hash Column", "显示哈希列"),
    ("Show Branch Names", "显示分支名称"),
    ("Show Diff Preview", "显示差异预览"),
    ("Clear Filters", "清除筛选器"),
    ("Go to Hash", "转到哈希"),
    ("Commit hash or its prefix", "提交哈希或其前缀"),
    ("Go", "转到"),
    ("All branches", "所有分支"),
    ("Current branch", "当前分支"),
    ("Filter by message, user:name, branch:name or hash", "按消息、user:名称、branch:名称 或哈希筛选"),
    ("Load more commits", "加载更多提交"),
    ("No commits found", "未找到提交"),
    ("Select a commit to see its details", "选择一个提交以查看其详细信息"),
    ("Compare revisions", "比较版本"),
    ("Compare revisions — base", "比较版本 — 基准"),
    ("Compare revisions — head", "比较版本 — 目标"),
    ("Compare with HEAD", "与 HEAD 比较"),
    ("Compare selected", "比较所选提交"),
    ("Compare revisions…", "比较版本…"),
    ("Change revisions…", "更改比较版本…"),
    ("Close comparison", "关闭比较"),
    ("Ctrl-click another commit to compare", "按住 Ctrl 点击另一个提交以比较"),
    ("Two commits selected — compare their changes", "已选择两个提交，可以比较其更改"),
    ("Loading changed files…", "正在加载更改文件…"),
    ("No files changed between these revisions", "这两个版本之间没有文件更改"),
    ("Select two commits to compare", "请选择两个提交进行比较"),
    ("Ignore revisions file…", "忽略修订版本文件…"),
    ("Ignore Revisions File", "忽略修订版本文件"),
    ("Blame revision", "注解修订版本"),
    ("Ignored revisions: {}", "已忽略的修订版本：{}"),
    ("{n} changed files", "{n} 个文件已更改"),
    ("Branches and tags:", "分支和标签："),
    ("Parents:", "父提交："),
    ("Show Diff", "显示差异"),
    ("Checkout Revision", "签出修订版本"),
    ("New Branch...", "新建分支..."),
    ("New Tag...", "新建标签..."),
    ("Cherry-Pick", "拣选"),
    ("Revert Commit", "还原提交"),
    ("Copy Revision Number", "复制修订版本号"),
    ("Copy Short Revision Number", "复制短修订版本号"),
    ("Copy Subject", "复制主题"),
    ("Copy Message", "复制消息"),
    ("Copy Path", "复制路径"),
    ("Copy File Name", "复制文件名"),
    ("Copy Name", "复制名称"),
    ("Show History", "显示历史记录"),
    ("Annotate", "注解"),
    ("Show in File Manager", "在文件管理器中显示"),
    ("This commit has no file changes", "此提交没有文件更改"),
    ("There are no file changes in this commit", "此提交中没有文件更改"),
    ("There are no file changes in this revision", "此修订版本中没有文件更改"),
    ("Select a file to view its diff", "选择文件以查看其差异"),
    ("Select a revision to see its diff", "选择修订版本以查看其差异"),
    ("There are no differences", "没有差异"),
    ("No differences", "没有差异"),
    ("You are about to switch to a detached revision. Proceed?", "即将切换到分离的修订版本。是否继续？"),
    ("Checkout completed", "签出完成"),
    ("Branch created", "已创建分支"),
    ("Branch deleted", "已删除分支"),
    ("Branch renamed", "已重命名分支"),
    ("Completed successfully", "已成功完成"),
    ("More Actions", "更多操作"),
    ("Previous revision", "上一个修订版本"),
    ("Selected revision", "所选修订版本"),
    ("Branches", "分支"),
    ("Branches...", "分支..."),
    ("Local", "本地"),
    ("Remote", "远程"),
    ("Tags", "标签"),
    ("Tags...", "标签..."),
    ("branch name filter", "分支名称筛选器"),
    ("New branch", "新建分支"),
    ("New Branch", "新建分支"),
    ("Branch name", "分支名称"),
    ("Invalid branch name", "分支名称无效"),
    ("Branch:", "分支："),
    ("Checkout", "签出"),
    ("Checkout branch", "签出分支"),
    ("From:", "起点："),
    ("Create", "创建"),
    ("Create Branch", "创建分支"),
    ("Compare with Current", "与当前分支比较"),
    ("Rebase Current onto Selected", "将当前分支变基到所选分支"),
    ("Merge into Current", "合并到当前分支"),
    ("Merge", "合并"),
    ("Rebase", "变基"),
    ("New Branch from Selected", "从所选分支新建分支"),
    ("Rename", "重命名"),
    ("Rename Branch", "重命名分支"),
    ("Delete", "删除"),
    ("Delete Tag", "删除标签"),
    ("Push", "推送"),
    ("Push...", "推送..."),
    ("Pull", "拉取"),
    ("Pull...", "拉取..."),
    ("Fetch", "获取"),
    ("Fetch remotes automatically", "自动获取远程更新"),
    ("Update remote branches in the background. Never pulls, merges or pushes local work", "在后台更新远程分支，不会拉取、合并或推送本地工作"),
    ("Automatic fetch interval", "自动获取间隔"),
    ("Minimum time between background fetches; network errors are reported here", "后台获取的最小时间间隔；网络错误会显示在这里"),
    ("Automatic fetch failed: {error}", "自动获取失败：{error}"),
    ("Update", "更新"),
    ("Update Project", "更新项目"),
    ("Update project:", "更新项目："),
    ("No branches", "没有分支"),
    ("Are you sure you want to delete the branch {name}?", "确定要删除分支 {name} 吗？"),
    ("Are you sure you want to delete the remote branch {name}?", "确定要删除远程分支 {name} 吗？"),
    ("Are you sure you want to delete the tag {name}?", "确定要删除标签 {name} 吗？"),
    ("Tag {name}", "标签 {name}"),
    ("Tag name", "标签名称"),
    ("Invalid tag name", "标签名称无效"),
    ("Annotated tag", "带注释的标签"),
    ("annotated tag", "带注释的标签"),
    ("Lightweight tag", "轻量标签"),
    ("Commit:", "提交："),
    ("Overwrite existing tag", "覆盖现有标签"),
    ("Create Tag", "创建标签"),
    ("New Tag", "新建标签"),
    ("Message (leave empty for a lightweight tag):", "消息（留空则创建轻量标签）："),
    ("Tag created", "已创建标签"),
    ("Tag deleted", "已删除标签"),
    ("Tag pushed", "已推送标签"),
    ("There are no tags", "没有标签"),
    ("gone", "已丢失"),
    ("detached", "分离"),
    ("main", "主工作树"),
    ("locked", "已锁定"),
    ("prunable", "可清理"),
    ("HEAD is detached, select the branches to push", "HEAD 处于分离状态，请选择要推送的分支"),
    ("HEAD is detached, there is nothing to update", "HEAD 处于分离状态，没有可更新的内容"),
    ("The current branch has no upstream branch", "当前分支没有上游分支"),
    ("Cannot update while a merge or rebase is in progress", "合并或变基进行期间无法更新"),
    ("There are no branches to push", "没有可推送的分支"),
    ("Select branches to push", "请选择要推送的分支"),
    ("Push Commits", "推送提交"),
    ("Commits", "提交"),
    ("Commits:", "提交："),
    ("Force push (rewrite remote history)", "强制推送（重写远程历史）"),
    ("Some selected branches are behind their remotes. The push will be rejected unless it is forced.", "部分所选分支落后于其远程分支。除非强制推送，否则推送将被拒绝。"),
    ("Pushed successfully", "推送成功"),
    ("Fetched successfully", "获取成功"),
    ("Pull completed", "拉取完成"),
    ("Merge completed", "合并已完成"),
    ("Rebase completed", "变基已完成"),
    ("Cherry-pick completed", "拣选已完成"),
    ("Revert completed", "还原已完成"),
    ("Updated successfully", "更新成功"),
    ("Push rejected: the remote has commits you do not have", "推送被拒绝：远程包含你本地没有的提交"),
    ("The current branch and {name} have diverged, and the local commits cannot be fast-forwarded.\nChoose how to integrate the remote changes:", "当前分支与 {name} 已经分叉，本地提交无法快进。\n请选择整合远程更改的方式："),
    ("Merge conflicts", "合并冲突"),
    ("{n} files have conflicts that prevent a successful merge", "{n} 个文件存在冲突，无法成功合并"),
    ("Merge in progress", "合并进行中"),
    ("Rebase in progress", "变基进行中"),
    ("Cherry-pick in progress", "拣选进行中"),
    ("Revert in progress", "还原进行中"),
    ("Continue", "继续"),
    ("Skip", "跳过"),
    ("Abort", "中止"),
    ("Conflicts", "冲突"),
    ("Resolve Conflicts...", "解决冲突..."),
    ("There are no conflicts", "没有冲突"),
    ("The following files have conflicts or text problems that prevent a successful merge.\nSelect files and resolve conflicts using one of the actions below.", "以下文件存在冲突或文本问题，无法成功合并。\n请选择文件，并使用下面的操作解决冲突："),
    ("Accept Yours", "接受你的版本"),
    ("Accept Theirs", "接受对方的版本"),
    ("Accept left side", "接受左侧"),
    ("Accept right side", "接受右侧"),
    ("Merge...", "合并..."),
    ("Merge: {name}", "合并：{name}"),
    ("Yours", "你的版本"),
    ("Theirs", "对方的版本"),
    ("Apply", "应用"),
    ("{n} of {total} conflicts resolved", "已解决 {total} 个冲突中的 {n} 个"),
    ("Previous Conflict", "上一个冲突"),
    ("Next Conflict", "下一个冲突"),
    ("Conflict resolved", "冲突已解决"),
    ("Not available for this selection", "此选项不适用于当前所选内容"),
    ("Diff Settings", "差异设置"),
    ("Side-by-side diff viewer", "并排差异查看器"),
    ("Unified diff viewer", "统一差异查看器"),
    ("Switch to Unified Diff Viewer", "切换到统一差异查看器"),
    ("Switch to Side-by-Side Diff Viewer", "切换到并排差异查看器"),
    ("Highlight changed fragments", "高亮显示更改的片段"),
    ("Do not ignore whitespace", "不忽略空白符"),
    ("Ignore whitespace at line ends", "忽略行尾空白符"),
    ("Ignore all whitespace", "忽略所有空白符"),
    ("Previous Change", "上一处更改"),
    ("Next Change", "下一处更改"),
    ("Previous File", "上一个文件"),
    ("Next File", "下一个文件"),
    ("Binary file", "二进制文件"),
    ("The file is too large to display", "文件过大，无法显示"),
    ("Diff viewer:", "差异查看器："),
    ("Side-by-side", "并排"),
    ("Unified", "统一"),
    ("Stashes", "贮藏"),
    ("Stashes...", "贮藏..."),
    ("Stash Changes", "贮藏更改"),
    ("Stash Changes...", "贮藏更改..."),
    ("Create Stash", "创建贮藏"),
    ("Stash message", "贮藏消息"),
    ("Message:", "消息："),
    ("Include untracked files", "包含未纳入版本控制的文件"),
    ("Keep index", "保留暂存区"),
    ("Changes stashed", "已贮藏更改"),
    ("Stash applied", "已应用贮藏"),
    ("Stash applied and dropped", "已应用并丢弃贮藏"),
    ("Stash dropped", "已丢弃贮藏"),
    ("Drop", "丢弃"),
    ("Drop Stash", "丢弃贮藏"),
    ("Are you sure you want to drop {name}?", "确定要丢弃 {name} 吗？"),
    ("Are you sure you want to drop all {n} stashes?", "确定要丢弃全部 {n} 个贮藏吗？"),
    ("Clear Stashes", "清空贮藏"),
    ("Clear All", "全部清除"),
    ("View", "查看"),
    ("Pop", "弹出"),
    ("New Branch from Stash", "从贮藏新建分支"),
    ("A new branch is created from the commit stash@{{{index}}} was made on, the stash is applied to it, and the stash is dropped.", "将在创建 stash@{{{index}}} 时所在的提交上新建分支，应用该贮藏，然后丢弃它。"),
    ("Stash {name}", "贮藏 {name}"),
    ("There are no stashes", "没有贮藏"),
    ("User", "用户"),
    ("Remotes", "远程"),
    ("Manage Remotes...", "管理远程..."),
    ("Add Remote", "添加远程"),
    ("Edit Remote", "编辑远程"),
    ("Edit", "编辑"),
    ("Add", "添加"),
    ("Save", "保存"),
    ("Reset", "重置"),
    ("Undo", "撤消"),
    ("Remove", "移除"),
    ("Remove Remote", "移除远程"),
    ("Are you sure you want to remove the remote {name}?", "确定要移除远程 {name} 吗？"),
    ("Remote updated", "远程已更新"),
    ("There are no remotes", "没有远程"),
    ("Name", "名称"),
    ("Name:", "名称："),
    ("URL", "URL"),
    ("URL:", "URL："),
    ("Push URL:", "推送 URL："),
    ("Use a different URL for pushing", "推送时使用不同的 URL"),
    ("Name and URL are required", "名称和 URL 为必填项"),
    ("Worktree", "工作树"),
    ("Worktrees...", "工作树..."),
    ("Add Worktree", "添加工作树"),
    ("Remove Worktree", "移除工作树"),
    ("Remove Selected Worktree", "移除所选工作树"),
    ("Open Worktree", "打开工作树"),
    ("Prune Worktrees", "清理工作树"),
    ("Worktree updated", "工作树已更新"),
    ("No worktrees", "没有工作树"),
    ("Directory:", "目录："),
    ("Directory is required", "目录为必填项"),
    ("Create a new branch", "创建新分支"),
    ("Check out an existing branch", "签出现有分支"),
    ("Start point:", "起点："),
    ("Are you sure you want to remove the worktree {path}?", "确定要移除工作树 {path} 吗？"),
    ("Path", "路径"),
    ("Status", "状态"),
    ("Branch", "分支"),
    ("History: {name}", "历史记录：{name}"),
    ("Annotate: {name}", "注解：{name}"),
    ("(renamed from {name})", "（重命名自 {name}）"),
    ("There is no history for this file", "此文件没有历史记录"),
    ("There is nothing to annotate", "没有可注解的内容"),
    ("Console", "控制台"),
    ("Use Soft-Wrap in Console", "在控制台中软换行"),
    ("Clear", "清除"),
    ("Copy", "复制"),
    ("A Git client with the feel of IntelliJ IDEA", "一款拥有 IntelliJ IDEA 手感的 Git 客户端"),
    ("Open Repository", "打开仓库"),
    ("Open Repository...", "打开仓库..."),
    ("Clone Repository", "克隆仓库"),
    ("Clone...", "克隆..."),
    ("Clone", "克隆"),
    ("Cloning...", "正在克隆..."),
    ("Clone into:", "克隆到："),
    ("Recent repositories", "最近的仓库"),
    ("No recent repositories", "没有最近的仓库"),
    ("Remove from Recent Repositories", "从最近的仓库中移除"),
    ("Close Repository", "关闭仓库"),
    ("URL and directory are required", "URL 和目录为必填项"),
    ("Browse...", "浏览..."),
    ("Git not found", "未找到 Git"),
    ("Git was not found. Set the path to git in Settings.", "未找到 Git。请在设置中指定 git 的路径。"),
    ("Settings", "设置"),
    ("Settings...", "设置..."),
    ("Appearance", "外观"),
    ("Theme:", "主题："),
    ("System", "系统"),
    ("Dark", "深色"),
    ("Light", "浅色"),
    ("Language:", "语言："),
    ("Git", "Git"),
    ("Git executable:", "Git 可执行文件："),
    ("Check", "检查"),
    ("Git Error", "Git 错误"),
    ("About GitLoom", "关于 GitLoom"),
    ("Help", "帮助"),
    ("Keyboard Shortcuts", "键盘快捷键"),
    ("Git Operations Popup", "Git 操作弹出窗口"),
    ("Close popup", "关闭弹出窗口"),
    ("Close", "关闭"),
    ("Details", "详细信息"),
    ("Refresh", "刷新"),
    ("Loading...", "正在加载..."),
    ("OK", "确定"),
    ("Cancel", "取消"),
    ("Tool Window: Commit", "工具窗口：提交"),
    ("Tool Window: Git Log", "工具窗口：Git 日志"),
    ("Tool Window: Console", "工具窗口：控制台"),
    ("Tool Window: Worktree", "工具窗口：工作树"),
    ("Tool Window", "工具窗口"),
    ("Float window", "浮动窗口"),
    ("Dock to bottom", "停靠到底部"),
    ("Dock to left", "停靠到左侧"),
    ("Syntax highlighting", "语法高亮"),
    ("Add Submodule", "添加子模块"),
    ("Add to .git/info/exclude", "添加到 .git/info/exclude"),
    ("Add to .gitignore", "添加到 .gitignore"),
    ("Add to Favorites", "添加到收藏"),
    ("Add...", "添加..."),
    ("Added to ignore list", "已添加到忽略列表"),
    ("All", "全部"),
    ("Apply Patch...", "应用补丁..."),
    ("Are you sure you want to drop the commit \"{msg}\"?\nThe commits after it will be rewritten.", "确定要丢弃提交“{msg}”吗？\n其后的提交将被改写。"),
    ("Auto-Resolve", "自动解决"),
    ("Base", "基底"),
    ("Branch to merge into", "要合并到的分支"),
    ("Branch to merge into the current branch", "要合并到当前分支的分支"),
    ("Branch with your changes", "包含你的更改的分支"),
    ("Branch, target branch and title are required", "源分支、目标分支和标题为必填项"),
    ("Changelist", "更改列表"),
    ("Cherry-Pick...", "拣选..."),
    ("Click to change the action", "点击可更改操作"),
    ("Commit dropped", "提交已丢弃"),
    ("Commit message changed", "提交信息已更改"),
    ("Commits from the chosen one to HEAD, oldest first. Click an action to change it.", "从所选提交到 HEAD 的提交（按时间从旧到新）。点击操作可更改。"),
    ("Compare Versions", "比较版本"),
    ("Comparing {a} and {b}", "正在比较 {a} 与 {b}"),
    ("Create Pull Request", "创建拉取请求"),
    ("Create Pull Request...", "创建拉取请求..."),
    ("Create with CLI", "使用 CLI 创建"),
    ("Creating a pull request needs the GitHub CLI (gh) or GitLab CLI (glab); use \"Open in Browser\" instead", "创建拉取请求需要 GitHub CLI (gh) 或 GitLab CLI (glab)；请改用“在浏览器中打开”"),
    ("Delete Changelist", "删除更改列表"),
    ("Description:", "描述："),
    ("Do not commit automatically", "不自动提交"),
    ("Drop Commit", "丢弃提交"),
    ("Drop Commit...", "丢弃提交..."),
    ("Edit Commit Message", "编辑提交信息"),
    ("Edit Merged File: {name}", "编辑已合并的文件：{name}"),
    ("Edit Text...", "编辑文本..."),
    ("Email:", "邮箱："),
    ("Enter the branch to merge", "请输入要合并的分支"),
    ("Enter the submodule URL", "请输入子模块 URL"),
    ("External Tool", "外部工具"),
    ("Filters", "筛选"),
    ("Find Action", "查找操作"),
    ("Find Action...", "查找操作..."),
    ("Fixup", "修正"),
    ("Force pushing main or master can overwrite other people's commits.", "强制推送 main 或 master 可能会覆盖他人的提交。"),
    ("Git Identity", "Git 身份"),
    ("Git Identity...", "Git 身份..."),
    ("Global (all repositories)", "全局（所有仓库）"),
    ("HEAD is detached, check out a branch first", "HEAD 处于分离状态，请先签出一个分支"),
    ("Identity saved", "身份已保存"),
    ("Initialize Repository", "初始化仓库"),
    ("Initialize Repository...", "初始化仓库..."),
    ("Interactive Rebase", "交互式变基"),
    ("Interactive Rebase from Here...", "从此处开始交互式变基..."),
    ("Merge Options", "合并选项"),
    ("Merge Options...", "合并选项..."),
    ("Merge message (leave empty to use git's default):", "合并信息（留空则使用 git 默认值）："),
    ("Move to", "移至"),
    ("Move to Default", "移至 Default"),
    ("Name and email are required", "姓名和邮箱为必填项"),
    ("New Changelist", "新建更改列表"),
    ("New Changelist...", "新建更改列表..."),
    ("No changes in this changelist", "此更改列表中没有更改"),
    ("No fast-forward: always create a merge commit", "不快进：始终创建合并提交"),
    ("No matching actions", "没有匹配的操作"),
    ("No recent checkouts", "没有最近的签出"),
    ("Nothing to rebase", "没有可变基的内容"),
    ("Open Commit on {host}", "在 {host} 上打开提交"),
    ("Open in Browser", "在浏览器中打开"),
    ("Patch applied", "补丁已应用"),
    ("Patch created", "补丁已创建"),
    ("Patch files", "补丁文件"),
    ("Path:", "路径："),
    ("Pick", "拣选"),
    ("Pull request created", "拉取请求已创建"),
    ("Pull request title", "拉取请求标题"),
    ("Push All", "全部推送"),
    ("Push tags", "推送标签"),
    ("Recent Checkouts", "最近的签出"),
    ("Recent Checkouts...", "最近的签出..."),
    ("Remove from Favorites", "从收藏中移除"),
    ("Rename Changelist", "重命名更改列表"),
    ("Rename Changelist...", "重命名更改列表..."),
    ("Repositories", "仓库"),
    ("Revert Commit...", "还原提交..."),
    ("Reword", "修改说明"),
    ("Select files to create a patch from", "选择要创建补丁的文件"),
    ("Select two commits to compare (Ctrl+click)", "选择两个提交进行比较（Ctrl+点击）"),
    ("Shelve Changes...", "搁置更改..."),
    ("Sign commit", "签名提交"),
    ("Since (date)", "起始日期"),
    ("Source branch:", "源分支："),
    ("Squash", "压缩"),
    ("Squash commits", "压缩提交"),
    ("Staging Area", "暂存区"),
    ("Start Rebase", "开始变基"),
    ("Submodules", "子模块"),
    ("Submodules updated", "子模块已更新"),
    ("Submodules...", "子模块..."),
    ("Sync", "同步"),
    ("Target branch:", "目标分支："),
    ("The commit message is empty", "提交信息为空"),
    ("The current branch is behind its remote", "当前分支落后于其远程分支"),
    ("The repository has no remote URL", "仓库没有远程 URL"),
    ("This repository has no submodules", "此仓库没有子模块"),
    ("Title:", "标题："),
    ("Type a command name", "输入命令名称"),
    ("Unshelve...", "取消搁置..."),
    ("Until (date)", "截止日期"),
    ("Update All", "全部更新"),
    ("Update Selected", "更新所选"),
    ("Update and Push", "更新并推送"),
    ("{n} files", "{n} 个文件"),
    ("{tool} was not found on PATH", "在 PATH 中找不到 {tool}"),
    ("Stash only selected files", "仅贮藏所选文件"),
    ("Accept Both", "同时接受两侧"),
    ("Fast-forward only", "仅快进"),
    ("Checkout Tag", "签出标签"),

    ("Annotate Revision", "指定修订注解"),
    ("Revision:", "修订版本："),
    ("Branch, tag or commit hash", "分支、标签或提交哈希"),

    ("External Diff", "外部差异工具"),
    ("Lock Worktree", "锁定工作树"),
    ("Unlock Worktree", "解锁工作树"),
    ("Move Worktree", "移动工作树"),
    ("New path:", "新路径："),
    ("New worktree directory", "新工作树目录"),
    ("Move", "移动"),
    ("Pull Requests...", "拉取请求..."),
    ("Pull Requests", "拉取请求"),
    ("No pull requests found", "未找到拉取请求"),
    ("PR number:", "PR 编号："),
    ("Pull request number", "拉取请求编号"),
    ("Latest", "最新"),
    ("Init", "初始化"),
    ("Deinit", "取消初始化"),
    ("Update to latest", "更新到最新"),
    ("Reanalyze", "重新分析"),
    ("Commit checks passed", "提交检查通过"),
    ("{n} commit check(s) failed", "{n} 项提交检查失败"),
    ("Commit message is valid", "提交信息有效"),
    ("Commit subject is longer than 72 characters", "提交主题超过 72 个字符"),
    ("{n} files selected", "已选择 {n} 个文件"),
    ("{n} unresolved conflicts", "{n} 个未解决冲突"),
    ("No unresolved conflicts", "没有未解决冲突"),
    ("Path contains trailing whitespace", "路径包含尾部空白"),
    ("Optimize commits", "优化提交"),
    ("Insert Break", "插入 Break"),
    ("Command or label", "命令或标签"),
    ("Optimized commit", "优化后的提交"),
    ("Line Edit", "逐行编辑"),
    ("Conflict {n}", "冲突 {n}"),
    ("Pull Request #{n}", "拉取请求 #{n}"),
    ("Shelve Changes", "搁置更改"),
    ("Unshelve", "取消搁置"),
    ("Credentials:", "凭据："),
    ("Allow Git credential prompt", "允许 Git 凭据提示"),
    ("Merge into Current (Options...)", "合并到当前分支（选项...）"),
    ("Signing key:", "签名密钥："),
    ("GPG key id (user.signingkey)", "GPG 密钥 ID（user.signingkey）"),
    ("Checkout with Rebase", "带变基签出"),
    ("Set Upstream", "设置上游分支"),
    ("Apply Patch", "应用补丁"),
    ("3-way merge", "三路合并"),
    ("Optimize preview: pick {n} + fixup {m} remaining", "优化预览：pick {n} + 其余 {m} 个 fixup"),
    ("Open at Revision", "在修订版本中打开"),
    ("Commit checks:", "提交检查："),
    ("One check per line", "每行一项检查"),
    ("Save Checks", "保存检查"),
    ("Custom Refspecs", "自定义 Refspec"),
    ("Fetch refspec:", "Fetch refspec："),
    ("Push refspec:", "Push refspec："),
    ("Refspecs", "Refspec"),
    ("Keymap:", "键位："),
    ("action=Ctrl+Key, one per line", "action=Ctrl+Key，每行一项"),
    ("Save Keymap", "保存键位"),
    ("Strategy (-s):", "策略（-s）："),
    ("Strategy option (-X):", "策略选项（-X）："),
    ("File path", "文件路径"),
    ("Line", "行号"),
    ("Inline Review", "行内评审"),
    ("Proxy:", "代理："),
    ("SSH key:", "SSH 密钥："),
    ("Record Key", "录制按键"),
    ("Press a key combination for {action}", "为 {action} 按下组合键"),
    ("Change", "更改"),
    ("Edit at Revision", "在修订版本中编辑"),
    ("Edit at {rev}", "在 {rev} 编辑"),
    ("Open in Editor", "在编辑器中打开"),
    ("Timeline View", "时间线视图"),
    ("Inline blame", "行内注解"),
    ("Hooks:", "钩子："),
    ("Pre-commit command", "提交前命令"),
    ("Post-commit command", "提交后命令"),
    ("Save Hooks", "保存钩子"),
    ("Actions:", "动作："),
    ("name=command, one per line", "name=command，每行一项"),
    ("Save Actions", "保存动作"),
    ("Run Pre-commit Hook", "运行提交前钩子"),
    ("Run Post-commit Hook", "运行提交后钩子"),
    ("No commands yet. Git operations will appear here as they run.", "尚无命令。Git 操作执行时会在这里显示。"),
    ("Shortcut {key} is already used by {action}", "快捷键 {key} 已被 {action} 使用"),
    ("Sign-off:", "签署声明："),
    ("Add Sign-off trailer by default", "默认添加 Sign-off 声明行"),
    ("GPG signing:", "GPG 签名："),
    ("Sign commits with GPG", "使用 GPG 签名提交"),
    ("Commit notes:", "提交备注："),
    ("One note per line, shown in Reanalyze", "每行一项，在重新分析中显示"),
    ("Save notes", "保存备注"),
    ("Pre-commit:", "提交前："),
    ("Post-commit:", "提交后："),
    ("Command run before commit", "提交前执行的命令"),
    ("Command run after commit", "提交后执行的命令"),
    ("Save hooks", "保存钩子"),
    ("Custom actions:", "自定义动作："),
    ("Save actions", "保存动作"),
    ("Shortcuts:", "快捷键："),
    ("Version:", "版本："),
    ("Inline blame:", "行内注解："),
    ("Show author and time beside code lines", "在代码行旁显示作者与时间"),
    ("Hooks & Actions", "钩子与动作"),
    ("Network", "网络"),
    ("Action", "动作"),
    ("Shortcut", "快捷键"),
    ("Note", "提醒"),
    ("Font size:", "字体大小："),
    ("Font family:", "字体："),
    ("Monospace", "等宽字体"),
    ("Keymap", "快捷键"),
    ("Add a comment...", "添加评论..."),
    ("At Revision", "指定版本"),
    ("Comments", "评论"),
    ("External diff opened", "已打开外部差异工具"),
    ("Git identity saved", "Git 身份已保存"),
    ("No repository is open", "未打开仓库"),
    ("Operation updated", "操作已更新"),
    ("Post Comment", "发表评论"),
    ("I understand Hard reset permanently discards all uncommitted changes", "我理解硬重置会永久丢弃所有未提交的更改"),
    ("conflicts with {a}", "与 {a} 冲突"),
    ("Refreshing...", "正在刷新..."),
    ("{n} changes", "{n} 个更改"),
    ("{n} conflicts", "{n} 个冲突"),
    ("GitHub Repository", "GitHub 仓库"),
    ("Releases", "版本发布"),
    ("Changelog", "更新记录"),
    ("Recent Changes", "最近更新"),
    ("Theme Presets", "主题预设"),
    ("General Settings", "常规设置"),
    ("Custom Colors (RGB)", "自定义颜色 (RGB)"),
    ("Background Image", "背景图"),
    ("Accent:", "强调色："),
    ("Background:", "背景色："),
    ("Panel:", "面板色："),
    ("Text:", "文字色："),
    ("Button:", "按钮色："),
    ("Border:", "边框色："),
    ("Opacity:", "不透明度："),
    ("Remove Image", "移除背景图"),
    ("Theme mode:", "明暗模式："),



    ("Language", "语言"),
    ("Theme", "主题"),
    ("Custom RGB colors", "自定义颜色"),
    ("Background image", "背景图片"),
    ("Opacity", "不透明度"),
    ("Font size", "字号"),
    ("Appearance mode", "外观模式"),
    ("Staging Changes", "已暂存的更改"),
    ("Choose...", "选择..."),
    ("Conflict", "冲突"),
    ("Create Repository", "创建仓库"),
    ("Custom Action", "自定义动作"),
    ("Delete Branch", "删除分支"),
    ("Diff", "差异"),
    ("Done", "完成"),
    ("Drop this stash? This cannot be undone.", "要丢弃此贮藏？此操作无法撤销。"),
    ("Edit shortcut", "编辑快捷键"),
    ("Git Log", "Git 日志"),
    ("Local and remote branches", "本地与远程分支"),
    ("Local directory", "本地目录"),
    ("Modules", "子模块"),
    ("Move to Changelist", "移至更改列表"),
    ("New Worktree", "新增工作树"),
    ("No commands executed yet", "尚未执行任何命令"),
    ("No commits", "没有提交"),
    ("No items", "没有项目"),
    ("No local changes", "没有本地更改"),
    ("No pull requests", "没有合并请求"),
    ("Open", "打开"),
    ("Open a repository to get started", "打开仓库以开始使用"),
    ("Please enter a commit message", "请输入提交说明"),
    ("Post-commit hook", "提交后钩子"),
    ("Pre-commit hook", "提交前钩子"),
    ("Recent Repositories", "最近的仓库"),
    ("Search", "搜索"),
    ("Select a commit to see details", "选择提交以查看详情"),
    ("Stage All", "全部暂存"),
    ("Staging area", "暂存区"),
    ("Stash", "贮藏"),
    ("Unstage All", "全部取消暂存"),
    ("Advanced", "高级"),
    ("General", "通用"),
    ("commit_push", "提交并推送"),
    ("rollback", "回滚"),
    ("push", "推送"),
    ("pull", "拉取"),
    ("ops", "Git 操作"),
    ("update", "更新"),
    ("find", "查找"),
    ("refresh", "刷新"),
    ("commit", "提交"),
    ("diff", "差异"),
    ("fetch", "获取"),
    ("Links", "链接"),
    ("Source code", "源代码"),
    ("Version", "版本"),
    ("Custom actions", "自定义动作"),
    ("Error", "错误"),
    ("Replace", "替换"),
    ("Hooks", "钩子"),
    ("Preferences", "偏好设置"),
    ("Run", "运行"),
    ("X", "关闭"),
    ("Resolved", "已解决"),
    ("Resolve Conflicts", "解决冲突"),
    ("Conflicted files", "冲突文件"),
    ("Unresolved", "未解决"),
    ("Resolve unavailable", "无法解析"),
    ("Apply Merged Result", "应用合并结果"),
    ("Apply Result", "应用结果"),
    ("Select a conflicted file", "选择一个冲突文件"),
    ("Select Resolve Conflicts from the workspace header.", "从工作区顶部打开「解决冲突」。"),
    ("Binary files cannot be merged as text. Choose Yours or Theirs instead.", "二进制文件无法按行合并，请选择当前分支或传入分支的版本。"),
    ("Merge result is incomplete. Resolve every conflict or manually edit the result.", "仍有未解决的冲突。请解决全部冲突，或手动编辑结果。"),
    ("Show manual edit", "显示手动编辑"),
    ("Select a line in the merged result to edit it.", "选取合并结果中的一行即可编辑。"),
    ("Copy Commit Hash", "复制提交哈希"),
    ("Copy Commit Subject", "复制提交主题"),
    ("Commit hash copied", "已复制提交哈希"),
    ("Commit subject copied", "已复制提交主题"),
    ("New Branch Here…", "从此新建分支…"),
    ("New Tag Here…", "从此新建标签…"),
    ("Checkout Revision (detached)…", "检出此版本（分离 HEAD）…"),
    ("Reset (Soft)…", "软重置…"),
    ("Reset (Mixed)…", "混合重置…"),
    ("Reset (Hard)…", "强制重置…"),
    ("Commit actions", "提交操作"),
    ("The current branch and {name} have diverged, and the local commits cannot be fast-forwarded.\\nChoose how to integrate the remote changes:", "当前分支与 {name} 已经分叉，本地提交无法快进。\\n请选择整合远程更改的方式："),
    ("The following files have conflicts or text problems that prevent a successful merge.\\nSelect files and resolve conflicts using one of the actions below.", "以下文件存在冲突或文本问题，无法成功合并。\\n请选择文件，并使用下面的操作解决冲突："),
];

#[path = "i18n_clean.rs"]
mod i18n_clean;

pub fn tr(key: &str) -> String {
    let col = match lang() {
        Lang::En | Lang::System => return key.to_string(),
        // Columns of i18n_clean::CLEAN: Zh, ZhTw, Ja, Ko, Fr, De, Ru, Es, Pt.
        Lang::Zh => 0,
        Lang::ZhTw => 1,
        Lang::Ja => 2,
        Lang::Ko => 3,
        Lang::Fr => 4,
        Lang::De => 5,
        Lang::Ru => 6,
        Lang::Es => 7,
        Lang::Pt => 8,
    };
    if let Ok(idx) = i18n_clean::CLEAN.binary_search_by(|row| row.0.cmp(key)) {
        let s = i18n_clean::CLEAN[idx].1[col];
        if !s.is_empty() {
            return s.to_string();
        }
    }
    key.to_string()
}

/// Replaces `{name}` placeholders: `trf("{n} files", &[("n", "3")])`.
///
/// Positional translations use a bare `{}`; pass `"{}"` as the argument name
/// for those (`trf("{} files", &[("{}", "3")])`).
pub fn trf(key: &str, args: &[(&str, &str)]) -> String {
    let mut s = tr(key);
    for (k, v) in args {
        let placeholder = if *k == "{}" { "{}".to_string() } else { format!("{{{k}}}") };
        s = s.replace(&placeholder, v);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The translation locale is process-global. Keep tests that switch it from
    /// observing each other's locale on Rust's parallel test threads.
    static LOCALE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn lock_locale() -> std::sync::MutexGuard<'static, ()> {
        LOCALE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn placeholders(s: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = s;
        while let Some((_, tail)) = rest.split_once('{') {
            match tail.split_once('}') {
                Some((name, after)) => {
                    out.push(
                        name.chars()
                            .take_while(|c| c.is_ascii_alphanumeric())
                            .collect::<String>()
                            .trim()
                            .to_string(),
                    );
                    rest = after;
                }
                None => break,
            }
        }
        let _ = out;
        let named: Vec<String> = {
            let mut names = Vec::new();
            let mut chars = s.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '{' {
                    if chars.peek() == Some(&'{') {
                        chars.next();
                        continue;
                    }
                    let mut name = String::new();
                    while let Some(&n) = chars.peek() {
                        chars.next();
                        if n == '}' {
                            break;
                        }
                        name.push(n);
                    }
                    names.push(name);
                }
            }
            names.sort();
            names
        };
        named
    }

    #[test]
    fn keys_are_unique_and_placeholders_match() {
        for (i, (en, zh)) in MESSAGES.iter().enumerate() {
            assert!(!zh.trim().is_empty(), "empty translation for {en}");
            assert!(
                !MESSAGES[..i].iter().any(|(k, _)| k == en),
                "duplicate key {en}"
            );
            assert_eq!(
                placeholders(en),
                placeholders(zh),
                "placeholder mismatch for {en}"
            );
        }
    }

    #[test]
    fn core_table_uses_the_correct_column_for_every_language() {
        let _locale = lock_locale();
        // Each language must use its own column of CORE, not an adjacent one.
        // Regression: an off-by-one made zh-TW show Japanese, ja show Korean, etc.
        let expected: &[(Lang, &str)] = &[
            (Lang::ZhTw, "設定"),   // Settings, col 0
            (Lang::Ja, "設定"),     // Settings, col 1
            (Lang::Ko, "설정"),     // Settings, col 2
            (Lang::Fr, "Paramètres"), // col 3
            (Lang::De, "Einstellungen"), // col 4
            (Lang::Ru, "Настройки"), // col 5
            (Lang::Es, "Ajustes"), // col 6
            (Lang::Pt, "Configurações"), // col 7
        ];
        for (lang, want) in expected {
            set_lang(*lang);
            assert_eq!(tr("Settings"), *want, "wrong CORE column for {lang:?}");
        }
        set_lang(Lang::En);
    }

    #[test]
    fn translates_or_falls_back() {
        let _locale = lock_locale();
        // Tests share a process-global language; always set the starting locale.
        set_lang(Lang::En);
        assert_eq!(tr("Commit"), "Commit");
        set_lang(Lang::Zh);
        assert_eq!(tr("Commit"), "提交");
        assert_eq!(
            trf("{n} file(s) committed: {msg}", &[("n", "2"), ("msg", "x")]),
            "已提交 2 个文件：x"
        );
        assert_eq!(trf("{} changed files", &[("{}", "3")]), "3 个已更改文件");
        assert_eq!(tr("No such key __missing__"), "No such key __missing__");        set_lang(Lang::En);
    }

    #[test]
    fn all_languages_cover_every_key() {
        let langs = [Lang::Zh, Lang::ZhTw, Lang::Ja, Lang::Ko, Lang::Fr, Lang::De, Lang::Ru, Lang::Es, Lang::Pt];
        for (en, cols) in i18n_clean::CLEAN {
            for (col, lang) in langs.iter().enumerate() {
                let translated = cols[col];
                assert!(!translated.trim().is_empty(), "empty translation for {en} in {lang:?}");
                assert_eq!(placeholders(en), placeholders(translated),
                    "placeholder mismatch for {en} in {lang:?}");
                // CJK columns must genuinely translate; only these ASCII tech
                // terms are conventionally kept verbatim.
                const CJK_IDENTITY_OK: [&str; 6] = ["Git", "Git LFS", "OK", "URL", "URL:", "msg"];
                if col < 4 && translated == *en {
                    assert!(
                        CJK_IDENTITY_OK.contains(en),
                        "verbatim English fallback in {lang:?} for {en}"
                    );
                }
            }
        }
    }

    #[test]
    fn simplified_messages_contain_no_traditional_characters() {
        // Characters that exist only in Traditional Chinese glyph forms.
        let trad = "開庫檔編輯複製貼檢視說專執還揀捨籤壓鉤語介選標圖覽載錯警確儲與變單項產";
        for (en, zh) in MESSAGES {
            for c in zh.chars() {
                assert!(!trad.contains(c), "traditional character '{c}' in Simplified message for '{en}': {zh}");
            }
        }
    }

    /// True when a CJK character sits inside a Latin word (3+ letters on each
    /// side), the signature of the degraded find/replace translations.
    fn has_word_glue(s: &str) -> bool {
        let cs: Vec<char> = s.chars().collect();
        let is_latin = |c: char| c.is_ascii_alphabetic();
        let is_cjk = |c: char| matches!(c as u32,
            0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF | 0xAC00..=0xD7AF);
        for i in 1..cs.len().saturating_sub(1) {
            if is_cjk(cs[i]) {
                let before = cs[..i].iter().rev().take_while(|c| is_latin(**c)).count();
                let after = cs[i + 1..].iter().take_while(|c| is_latin(**c)).count();
                if before >= 3 && after >= 3 {
                    return true;
                }
            }
        }
        false
    }

    #[test]
    fn clean_runtime_table_is_sorted_unique_and_consistent() {
        let mut prev: Option<&str> = None;
        for (en, cols) in i18n_clean::CLEAN {
            if let Some(p) = prev {
                assert!(p < *en, "CLEAN keys not strictly sorted: {p} >= {en}");
            }
            prev = Some(en);
            for (idx, tr) in cols.iter().enumerate() {
                assert!(!tr.trim().is_empty(), "empty col {idx} for {en}");
                assert_eq!(placeholders(en), placeholders(tr), "placeholder mismatch col {idx}: {en}");
                if idx >= 4 {
                    // European languages must never contain CJK/Hangul/Kana fragments.
                    assert!(
                        !tr.chars().any(|c| matches!(c as u32,
                            0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0x3040..=0x30FF)),
                        "CJK fragment leaked into Latin/Cyrillic col {idx} for {en}: {tr}"
                    );
                }
                // Degraded auto-replacements leave CJK glued inside a Latin word
                // (e.g. "Reposi至ries"). No column may contain that pattern.
                assert!(
                    !has_word_glue(tr),
                    "word-glue fragment in col {idx} for {en}: {tr}"
                );
            }
        }
    }

    #[test]
    fn simplified_and_traditional_never_mix_in_runtime() {
        let _locale = lock_locale();
        set_lang(Lang::Zh);
        assert_eq!(tr("Choose..."), "选择...");
        assert_eq!(tr("Settings"), "设置");
        assert_eq!(tr("Undo"), "撤消");
        set_lang(Lang::ZhTw);
        assert_eq!(tr("Choose..."), "選擇...");
        assert_eq!(tr("Settings"), "設定");
        set_lang(Lang::En);
    }
}
