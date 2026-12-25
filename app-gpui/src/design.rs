//! Shared design system: spacing, grouped cards, segmented controls, list rows.
//! Inspired by macOS System Settings / WeChat desktop / IntelliJ IDEA tool windows.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::gpui::{Context, Hsla, IntoElement, MouseButton, SharedString, div, px};
use gpui_kit::prelude::*;

use crate::{GitLoomApp, hex};

pub const CARD_W: f32 = 680.;
pub const PAGE_GAP: f32 = 20.;
pub const ROW_H: f32 = 42.;

/// Grouped settings/content card with title and optional subtitle.
pub fn card(
    title: &str,
    subtitle: Option<&str>,
    body: gpui_kit::gpui::AnyElement,
    panel: Hsla,
    border: Hsla,
    fg: Hsla,
) -> gpui_kit::gpui::AnyElement {
    div().flex().flex_col().w(px(CARD_W)).rounded_lg().border_1().border_color(border)
        .bg(panel).p_4()
        .child(
            div().flex().flex_col().gap_px().mb_3()
                .child(div().text_sm().child(title.to_string()).into_any_element())
                .when_some(subtitle, |d, sub| {
                    d.child(div().text_xs().text_color(fg.opacity(0.5)).child(sub.to_string()).into_any_element())
                })
                .into_any_element(),
        )
        .child(body)
        .into_any_element()
}

/// A row inside a card: label + description on the left, control on the right.
pub fn row(
    label: impl Into<SharedString>,
    desc: Option<&str>,
    control: gpui_kit::gpui::AnyElement,
    border: Hsla,
    fg: Hsla,
    last: bool,
) -> gpui_kit::gpui::AnyElement {
    div().flex().items_center().gap_3().h(px(ROW_H))
        .when(!last, |d| d.border_b_1().border_color(border.opacity(0.55)))
        .child(
            div().flex_1().flex_col().gap_px()
                .child(div().text_xs().child(label.into()).into_any_element())
                .when_some(desc, |d, s| {
                    d.child(div().text_xs().text_color(fg.opacity(0.45)).child(s.to_string()).into_any_element())
                })
                .into_any_element(),
        )
        .child(control)
        .into_any_element()
}

/// macOS-style segmented control (Dark / Light, etc.)
pub fn segmented(
    id: &str,
    options: &[(&str, &str)],
    selected: usize,
    cx: &Context<GitLoomApp>,
    on_select: impl Fn(&mut GitLoomApp, usize) + 'static,
) -> gpui_kit::gpui::AnyElement {
    let on_select = std::rc::Rc::new(on_select);
    let mut children = Vec::new();
    for (i, (key, label)) in options.iter().enumerate() {
        let id_s = format!("seg-{id}-{key}");
        let is_sel = i == selected;
        children.push(
            Button::new(id_s)
                .label(label.to_string())
                .ghost()
                .h(px(24.))
                .text_xs()
                .when(is_sel, |b| {
                    let accent = gpui_kit::component::theme::Theme::global(cx).colors.primary;
                    b.bg(accent.opacity(0.32))
                })
                .on_click(cx.listener({
                    let f = on_select.clone();
                    move |this, _, _, _| f(this, i)
                }))
                .into_any_element(),
        );
    }
    div().flex().gap_px().p_px().rounded_md().bg(gpui_kit::component::theme::Theme::global(cx).colors.border.opacity(0.35))
        .children(children)
        .into_any_element()
}

/// On/Off toggle chip.
pub fn toggle(
    label: &'static str,
    on: bool,
    cx: &Context<GitLoomApp>,
    f: impl Fn(&mut GitLoomApp) + 'static,
) -> gpui_kit::gpui::AnyElement {
    let accent = gpui_kit::component::theme::Theme::global(cx).colors.primary;
    let tag = format!("tg-{label}-{on}");
    let b = Button::new(tag).label(if on { "On" } else { "Off" }).ghost()
        .on_click(cx.listener(move |this, _, _, _| f(this)));
    if on { b.bg(accent.opacity(0.3)).into_any_element() } else { b.into_any_element() }
}

/// Compact page header with title + subtitle + optional trailing action.
pub fn page_header(
    title: impl Into<SharedString>,
    subtitle: Option<&str>,
    actions: Vec<gpui_kit::gpui::AnyElement>,
    fg: Hsla,
) -> gpui_kit::gpui::AnyElement {
    div().flex().items_center().gap_3().mb_1()
        .child(
            div().flex().flex_col().gap_px()
                .child(div().text_lg().child(title.into()).into_any_element())
                .when_some(subtitle, |d, s| {
                    d.child(div().text_xs().text_color(fg.opacity(0.5)).child(s.to_string()).into_any_element())
                })
                .into_any_element(),
        )
        .child(div().flex_1())
        .children(actions)
        .into_any_element()
}

/// Theme color swatch card used in 3-column preset grid.
pub fn swatch(
    id: &str,
    name: &str,
    bg: &str,
    accent_hex: &str,
    is_light: bool,
    is_cur: bool,
    border: Hsla,
    fg: Hsla,
    cx: &Context<GitLoomApp>,
    on_pick: impl Fn(&mut GitLoomApp) + 'static,
) -> gpui_kit::gpui::AnyElement {
    let label_fg = if is_light { "#1E1F22" } else { "#E5E7EB" };
    let accent = gpui_kit::component::theme::Theme::global(cx).colors.primary;
    div().flex().items_center().gap_2().h(px(40.)).px_3().rounded_md()
        .border_2().border_color(if is_cur { accent } else { border })
        .bg(hex(bg).unwrap_or(gpui_kit::component::theme::Theme::global(cx).colors.background))
        .child(div().w(px(10.)).h(px(10.)).rounded_full().bg(hex(accent_hex).unwrap_or(accent)).into_any_element())
        .child(div().flex_1().text_xs().text_color(hex(label_fg).unwrap_or(fg)).child(name.to_string()).into_any_element())
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, _| on_pick(this)))
        .into_any_element()
}

/// Sidebar navigation item.
pub fn nav_item(
    id: &str,
    label: impl Into<SharedString>,
    icon: IconName,
    active: bool,
    accent: Hsla,
    cx: &Context<GitLoomApp>,
) -> gpui_kit::gpui::AnyElement {
    let id_s = id.to_string();
    div().flex().items_center().gap_2().h(px(30.)).px_2().rounded_md()
        .bg(if active { accent.opacity(0.16) } else { Hsla { a: 0.0, h: 0., s: 0., l: 0. } })
        .child(GitLoomApp::icon(icon).size(px(15.)))
        .child(div().text_xs().child(label.into()))
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, _| {
            this.state.settings_tab = id_s.clone();
            this.state.settings.settings_tab = id_s.clone();
            this.state.save_settings();
        }))
        .into_any_element()
}
