#![windows_subsystem = "windows"]

//! GitLoom GPUI frontend — a native, keyboard-first Git client.
//! All Git operations live in `gitloom-core`; this crate owns only presentation
//! and the small amount of view state needed to drive it.

mod app_view;
mod review_ui;
mod icon_art;
mod settings_ui;
mod state;
mod updates;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::gpui::{
    px, size, App, Bounds, Context, Entity, FocusHandle, Hsla, IntoElement, Render, Rgba, ScrollHandle,
    SharedString, Window, WindowBounds, WindowOptions,
};
use gpui_kit::prelude::*;
use gpui_kit::Focusable;
use state::{GitLoomState, Tab};


pub(crate) struct GitLoomApp {
    pub(crate) state: GitLoomState,
    pub(crate) commit_input: Entity<TextareaState>,
    commit_input_version_seen: u64,
    pub(crate) prompt_input: Entity<InputState>,
    prompt_version_seen: u64,
    pub(crate) clone_dir_input: Entity<InputState>,
    /// Scroll handle for the diff pane; also drives the minimap viewport frame.
    pub(crate) diff_scroll: ScrollHandle,
    pub(crate) root_focus: FocusHandle,
    prompt_was_open: bool,
    pub(crate) inline_version_seen: Option<(String, usize)>,
    pub(crate) inline_input_value: String,
    pub(crate) inline_focus: bool,
    pub(crate) inline_version_seen_prompt: Option<String>,
    pub(crate) pending_theme: Option<ThemeMode>,
    pub(crate) pending_custom_theme: bool,
    pub(crate) pending_font_size: bool,
    pub(crate) default_font_family: SharedString,
    pub(crate) default_mono_font_family: SharedString,
    pub(crate) font_family_picker_open: bool,
    pub(crate) font_size_picker_open: bool,
    pub(crate) font_search_input: Entity<InputState>,
    /// Window-space position of the picker trigger; the dropdown anchors
    /// under it so the panel follows the clicked control.
    pub(crate) font_picker_anchor: (f32, f32),
    /// Window-space x of the last menu-bar interaction; the dropdown anchors
    /// under it, so the panel follows the trigger even across label widths.
    pub(crate) menu_anchor: f32,
}

/// Convert a `#rrggbb` setting value into a GPUI color.
pub(crate) fn hex(s: &str) -> Option<Hsla> {
    Rgba::try_from(s).ok().map(Into::into)
}

fn apply_custom_theme_colors(t: &gitloom_core::settings::CustomTheme, cx: &mut App) {
    let mut theme = Theme::global(cx).clone();
    if let Some(c) = hex(&t.background) {
        theme.colors.background = c;
    }
    if let Some(c) = hex(&t.panel) {
        theme.colors.tab_bar = c;
        theme.colors.group_box = c;
    }
    if let Some(c) = hex(&t.accent) {
        theme.colors.accent = c;
        theme.colors.primary = c;
    }
    if let Some(c) = hex(&t.text) {
        theme.colors.foreground = c;
    }
    if let Some(c) = hex(&t.button) {
        theme.colors.button = c;
    }
    if let Some(c) = hex(&t.border) {
        theme.colors.border = c;
    }
    cx.set_global(theme);
}

impl GitLoomApp {
    pub(crate) fn menu_action(&mut self, action: &str, cx: &mut Context<Self>) {
        // Presets change the palette through the App context, not a window.
        // Apply a queued palette before the palette snapshot is taken for this frame.
        if let Some(mode) = self.pending_theme.take() {
            Theme::change(mode, None, cx);
            self.pending_custom_theme = true;
        }
        if std::mem::take(&mut self.pending_custom_theme) {
            apply_custom_theme_colors(&self.state.settings.custom_theme, cx);
        }
        if action == "font_picker:family" {
            self.font_family_picker_open = !self.font_family_picker_open;
            self.font_size_picker_open = false;
            return;
        }
        if action == "font_picker:size" {
            self.font_size_picker_open = !self.font_size_picker_open;
            self.font_family_picker_open = false;
            return;
        }
        if let Some(size) = action.strip_prefix("font_size:") {
            if let Ok(size) = size.parse::<f32>() {
                let size = size.clamp(8.0, 32.0);
                if (self.state.settings.font_size - size).abs() > f32::EPSILON {
                    self.state.settings.font_size = size;
                    self.pending_font_size = true;
                    self.state.save_settings();
                }
            }
            self.font_family_picker_open = false;
            self.font_size_picker_open = false;
            return;
        }
        if let Some(family) = action.strip_prefix("font_family:") {
            if self.state.settings.font_family != family {
                self.state.settings.font_family = family.to_string();
                self.pending_font_size = true;
                self.state.save_settings();
            }
            self.font_family_picker_open = false;
            self.font_size_picker_open = false;
            return;
        }
        match action {
            "open_commit" | "tab:commit" => {
                self.state.set_tab(Tab::Commit);
                self.state.menu = None;
            }
            "tab:settings" => {
                self.state.set_tab(Tab::Settings);
                self.state.menu = None;
            }
            "theme:light" => {
                self.switch_theme(true);
            }
            "theme:dark" => {
                self.switch_theme(false);
            }
            "font:+" => self.adjust_font(1.0),
            "font:-" => self.adjust_font(-1.0),
            "font_family_system" => {
                self.font_family_picker_open = false;
                self.font_size_picker_open = false;
                if !self.state.settings.font_family.is_empty() {
                    self.state.settings.font_family.clear();
                    self.pending_font_size = true;
                    self.state.save_settings();
                }
            }
            "url:github" => settings_ui::open_url("https://github.com/yiqiui/gitloom"),
            "none" => {}
            _ => self.state.action(action),
        }
    }

    pub(crate) fn run_commit_command(&mut self, action: &str, cx: &mut Context<Self>) {
        let Some((command, arg)) = action.split_once(':') else { return; };
        if !arg.trim().is_empty() {
            self.state.commit_action(command, arg);
        }
        self.state.close_context_menu();
        cx.notify();
    }

    pub(crate) fn select_resolver_file(&mut self, path: String, cx: &mut Context<Self>) {
        self.state.conflict_notice = None;
        self.state.editing_line = None;
        self.state.select_conflict(path);
        cx.notify();
    }

    fn switch_theme(&mut self, light: bool) {
        self.state.settings.theme = if light {
            gitloom_core::settings::Theme::Light
        } else {
            gitloom_core::settings::Theme::Dark
        };
        settings_ui::apply_preset(
            &mut self.state.settings.custom_theme,
            if light { "paper" } else { "idea-dark" },
        );
        self.pending_theme = Some(if light {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        });
        self.pending_custom_theme = true;
        self.pending_font_size = true;
        self.state.save_settings();
    }

    fn adjust_font(&mut self, delta: f32) {
        let current = self.state.settings.font_size;
        let next = (current + delta).clamp(8.0, 32.0);
        if (next - current).abs() > f32::EPSILON {
            self.state.settings.font_size = next;
            self.pending_font_size = true;
            self.state.save_settings();
        }
    }
}

impl Render for GitLoomApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.state.drain(cx);
        review_ui::sync_inline_editor(self, window, cx);
        let prompt_open = self.state.prompt.is_some();
        if self.prompt_was_open && !prompt_open {
            window.focus(&self.root_focus, cx);
        }
        self.prompt_was_open = prompt_open;
        if std::mem::take(&mut self.inline_focus) {
            self.prompt_input.update(cx, |input, cx| input.focus(window, cx));
        }
        if self.prompt_version_seen != self.state.prompt_version {
            self.prompt_version_seen = self.state.prompt_version;
            let initial = self
                .state
                .prompt
                .as_ref()
                .map(|(_, init, _)| init.clone())
                .unwrap_or_default();
            self.state.input = initial.clone();
            self.prompt_input
                .update(cx, |input, cx| input.set_value(initial, window, cx));
            self.clone_dir_input
                .update(cx, |input, cx| input.set_value(self.state.clone_dir.clone(), window, cx));
            if self.state.prompt.is_some() {
                window.focus(&self.prompt_input.focus_handle(cx), cx);
            }
        }
        if self.commit_input_version_seen != self.state.commit_input_version {
            self.commit_input_version_seen = self.state.commit_input_version;
            let msg = self.state.commit_message.clone();
            self.commit_input.update(cx, |ta, cx| ta.set_value(msg, window, cx));
        }

        let mut theme_changed = false;
        if let Some(mode) = self.pending_theme.take() {
            Theme::change(mode, None, cx);
            theme_changed = true;
        }
        if theme_changed || std::mem::take(&mut self.pending_custom_theme) {
            apply_custom_theme_colors(&self.state.settings.custom_theme, cx);
        }
        if self.pending_font_size {
            self.pending_font_size = false;
            let fs = px(self.state.settings.font_size * 1.15);
            let chosen = self.state.settings.font_family.trim().to_string();
            let (family, mono_family) = if chosen.is_empty() {
                (
                    self.default_font_family.clone(),
                    self.default_mono_font_family.clone(),
                )
            } else {
                (SharedString::from(chosen.clone()), SharedString::from(chosen))
            };
            Theme::update(cx, |t| {
                t.font_size = fs;
                t.mono_font_size = fs * 0.86;
                t.font_family = family;
                t.mono_font_family = mono_family;
            });
        }
        if std::mem::take(&mut self.state.pending_save) {
            self.state.save_settings();
        }
        if let Some(text) = self
            .state
            .clipboard_hash
            .take()
            .or_else(|| self.state.clipboard_subject.take())
        {
            self.state.set_clipboard(text, cx);
        }

        app_view::render_shell(self, window, cx)
    }
}

fn main() {
    // A headless smoke-test path for CI and package scripts: parsing the
    // argument before `gpui_kit::application()` avoids creating a window.
    if std::env::args()
        .skip(1)
        .any(|arg| arg == "--version" || arg == "-V")
    {
        println!("gitloom {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            gpui_kit::component::set_icon_resolver(cx, |path, _| Some(path.into()));

            // Always start from a known built-in theme, then apply the saved
            // custom palette on the same tick. Without the second step a user's
            // colors were only visible after changing a setting.
            Theme::change(ThemeMode::Dark, None, cx);

            let dirty = Arc::new(AtomicBool::new(false));
            let wake = dirty.clone();
            let watch_dirty = dirty.clone();
            // Centre a window that fits the work area. A fixed 1280px window
            // overflows 1366×768 panels (and 125%-scaled 1536px screens), which
            // leaves the right-hand panes off-screen. Leave room for the
            // taskbar/dock and scale the window with the display instead.
            let window_size = cx
                .primary_display()
                .map(|display| {
                    let s = display.bounds().size;
                    size(
                        (s.width - px(96.)).clamp(px(760.), px(1280.)),
                        (s.height - px(120.)).clamp(px(560.), px(800.)),
                    )
                })
                .unwrap_or_else(|| size(px(1280.), px(780.)));
            let bounds = Bounds::centered(None, window_size, cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(gpui_kit::gpui::TitlebarOptions {
                        title: Some("GitLoom".into()),
                        // Draw our own title bar: the header row doubles as the
                        // caption (drag / window controls), so the native bar and
                        // the menu bar collapse into one row.
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    let commit_input = cx.new(|cx| TextareaState::new(window, cx));
                    let prompt_input = cx.new(|cx| InputState::new(window, cx));
                    let clone_dir_input = cx.new(|cx| InputState::new(window, cx));
                    let font_search_input = cx.new(|cx| InputState::new(window, cx));
                    let root_focus = cx.focus_handle();
                    let app = cx.new(|cx| {
                        let state = GitLoomState::new(cx, dirty);
                        let mode = match state.settings.theme {
                            gitloom_core::settings::Theme::Light => ThemeMode::Light,
                            _ => ThemeMode::Dark,
                        };
                        Theme::change(mode, None, cx);
                        apply_custom_theme_colors(&state.settings.custom_theme, cx);
                        let theme = Theme::global(cx).clone();
                        GitLoomApp {
                        state,
                        commit_input: commit_input.clone(),
                        commit_input_version_seen: 0,
                        prompt_input: prompt_input.clone(),
                        prompt_version_seen: 0,
                        clone_dir_input: clone_dir_input.clone(),
                        diff_scroll: ScrollHandle::new(),
                        root_focus: root_focus.clone(),
                        prompt_was_open: false,
                        inline_version_seen: None,
                        inline_input_value: String::new(),
                        inline_focus: false,
                        inline_version_seen_prompt: None,
                        pending_theme: None,
                        pending_custom_theme: false,
                        pending_font_size: true,
                        default_font_family: theme.font_family.clone(),
                        default_mono_font_family: theme.mono_font_family.clone(),
                        font_family_picker_open: false,
                        font_size_picker_open: false,
                        font_search_input: font_search_input.clone(),
                        font_picker_anchor: (82.0, 120.0),
                        menu_anchor: 82.0,
                        }
                    });
                    cx.spawn({
                        let app = app.clone();
                        async move |cx| {
                            loop {
                                cx.background_executor().timer(Duration::from_secs(15)).await;
                                app.update(cx, |app, _| app.state.tick_auto_fetch());
                            }
                        }
                    })
                    .detach();
                    window.focus(&root_focus, cx);

                    let weak = app.downgrade();
                    let commit_ref = commit_input.clone();
                    cx.subscribe(&commit_input, move |_, ev: &InputEvent, cx| {
                        if let InputEvent::Change = ev {
                            if let Some(app) = weak.upgrade() {
                                let value = commit_ref.read(cx).value().to_string();
                                app.update(cx, |this, _| this.state.commit_message = value);
                            }
                        }
                    })
                    .detach();

                    let weak = app.downgrade();
                    let prompt_ref = prompt_input.clone();
                    cx.subscribe(&prompt_input, move |_, ev: &InputEvent, cx| {
                        if let Some(app) = weak.upgrade() {
                            match ev {
                                InputEvent::Change => {
                                    let value = prompt_ref.read(cx).value().to_string();
                                    app.update(cx, |this, _| {
                                        if let Some(index) = this.state.editing_line {
                                            if !value.contains('\n') {
                                                this.inline_input_value = value.clone();
                                                this.state.conflict_edit_line(index, value.clone());
                                            }
                                        }
                                        this.state.input = value;
                                    });
                                }
                                InputEvent::PressEnter { .. } => {
                                    app.update(cx, |this, cx| {
                                        if this.state.editing_line.is_some() {
                                            this.state.conflict_save_custom(this.inline_input_value.clone());
                                        } else {
                                            this.state.submit_prompt();
                                        }
                                        cx.notify();
                                    });
                                }
                                _ => {}
                            }
                        }
                    })
                    .detach();
                    let weak = app.downgrade();
                    let clone_dir_ref = clone_dir_input.clone();
                    cx.subscribe(&clone_dir_input, move |_, ev: &InputEvent, cx| {
                        if let Some(app) = weak.upgrade() {
                            match ev {
                                InputEvent::Change => {
                                    let value = clone_dir_ref.read(cx).value().to_string();
                                    app.update(cx, |this, _| this.state.clone_dir = value);
                                }
                                InputEvent::PressEnter { .. } => {
                                    app.update(cx, |this, cx| {
                                        this.state.submit_prompt();
                                        cx.notify();
                                    });
                                }
                                _ => {}
                            }
                        }
                    })
                    .detach();
                    app
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);

            // Any mutation (including background workers and rapid UI actions)
            // flips the flag and asks the view to render. A 80 ms timer batches
            // these wakes. The repo index is watched so commits made from a
            // terminal show up without pressing refresh.
            let git_dir = std::env::var("GITLOOM_REPOS")
                .ok()
                .and_then(|v| v.split(',').next().map(str::trim).map(str::to_string))
                .filter(|s| !s.is_empty())
                .map(|p| std::path::PathBuf::from(p).join(".git"));
            cx.spawn(async move |cx| {
                let mut last_mtime: Option<std::time::SystemTime> = None;
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(80))
                        .await;
                    if let Some(gd) = &git_dir {
                        if let Ok(meta) = std::fs::metadata(gd.join("index")) {
                            if let Ok(mt) = meta.modified() {
                                if last_mtime.is_some_and(|prev| prev != mt) {
                                    watch_dirty.store(true, Ordering::Release);
                                }
                                last_mtime = Some(mt);
                            }
                        }
                    }
                    if wake.swap(false, Ordering::AcqRel) {
                        cx.refresh();
                    }
                }
            })
            .detach();
        });
}
