//! GitLoom's hand-drawn icon family.
//!
//! Navigation glyphs are **monochrome, `currentColor` line icons** in the quiet
//! Lucide / IDEA / Zed tradition: consistent 1.7px strokes, rounded caps, no
//! competing hues.  The active item is signalled by the accent tint and a soft
//! selection background, not by rainbow colours on every button.
//!
//! The one intentionally coloured brand mark is `Glyph::Git` — an orange Git
//! diamond framing a four-colour transit commit graph — used where the app
//! must read as a Git client at a glance (title bar / menus / About).

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::gpui::{img, px, Hsla, Image, ImageFormat, ImageSource, Img};
use gpui_kit::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Glyph {
    Git,
    Commit,
    History,
    Branches,
    Worktree,
    Stashes,
    Tags,
    Remotes,
    Submodules,
    PullRequests,
    Lfs,
    LocalHistory,
    Console,
    Settings,
    Refresh,
}

impl Glyph {
    /// Reuse the custom family wherever the starter icon pack is referenced.
    pub(crate) fn from_icon_name(name: &IconName) -> Option<Self> {
        match name {
            IconName::GitCommitHorizontal => Some(Self::Commit),
            IconName::GitBranch => Some(Self::Branches),
            IconName::GitFork => Some(Self::Branches),
            IconName::FolderOpen => Some(Self::Worktree),
            IconName::Archive => Some(Self::Stashes),
            IconName::Tag => Some(Self::Tags),
            IconName::Globe => Some(Self::Remotes),
            IconName::Boxes => Some(Self::Submodules),
            IconName::GitPullRequest => Some(Self::PullRequests),
            IconName::SquareTerminal => Some(Self::Console),
            IconName::Settings => Some(Self::Settings),
            IconName::RefreshCw => Some(Self::Refresh),
            _ => None,
        }
    }

    pub(crate) fn svg(self) -> &'static [u8] {
        match self {
            // The coloured brand mark: a line-combination Git commit graph
            // tipped with an orange Git diamond node. Geometry mirrors
            // `assets/logo.svg` and `scripts/generate-brand-icons.py`.
            Self::Git => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" >
  <g fill="none" stroke-linecap="round" stroke-linejoin="round">
    <path d="M7.5 15.6C7.5 10.8 16.5 12.4 16.5 8.1" stroke="#F0563A" stroke-width="2.3"/>
    <path d="M7.5 4.2V19.8" stroke="#3B8BFF" stroke-width="2.3"/>
  </g>
  <circle cx="7.5" cy="4.2" r="1.52" fill="#3B8BFF"/>
  <circle cx="7.5" cy="19.8" r="1.52" fill="#3B8BFF"/>
  <circle cx="7.5" cy="15.6" r="1.52" fill="#3B8BFF"/>
  <path d="M16.5 3.45 18.85 5.8 16.5 8.15 14.15 5.8Z" fill="#F0563A" stroke="#F0563A" stroke-width="0.4" stroke-linejoin="round"/>
</svg>"##,
            Self::Commit => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="3.6"/><path d="M2.5 12h5.9M15.6 12h5.9"/>
</svg>"##,
            Self::History => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3.2 11a8.8 8.8 0 1 1 2.4 6.6"/><path d="M3 5.6V11h5.4"/><path d="M12 7.4V12l3.1 1.9"/>
</svg>"##,
            Self::Branches => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="6.5" cy="5.5" r="2.2"/><circle cx="6.5" cy="18.5" r="2.2"/><circle cx="17.5" cy="9" r="2.2"/>
  <path d="M6.5 7.7v8.6M17.5 11.2c0 3.9-2.4 5.8-6.3 5.8H8.7"/>
</svg>"##,
            Self::Worktree => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3 7.2A2 2 0 0 1 5 5.2h4l2 2.2h8a2 2 0 0 1 2 2v7.4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>
  <circle cx="8.5" cy="13" r="1.5"/><path d="M12 13h4"/>
</svg>"##,
            Self::Stashes => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <rect x="3" y="3.5" width="18" height="4" rx="1.2"/><path d="M4.8 7.5v11a1.8 1.8 0 0 0 1.8 1.8h10.8a1.8 1.8 0 0 0 1.8-1.8v-11"/>
  <path d="M10 12h4"/>
</svg>"##,
            Self::Tags => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3.5 11.3V5.4a1.9 1.9 0 0 1 1.9-1.9h5.9c.5 0 1 .2 1.4.6l7.9 7.9a1.9 1.9 0 0 1 0 2.7l-5.9 5.9a1.9 1.9 0 0 1-2.7 0l-7.9-7.9a1.9 1.9 0 0 1-.6-1.4Z"/>
  <circle cx="8.2" cy="8.2" r="1.45"/>
</svg>"##,
            Self::Remotes => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="8.8"/><path d="M3.2 12h17.6"/><path d="M12 3.2a13.5 13.5 0 0 1 0 17.6 13.5 13.5 0 0 1 0-17.6Z"/>
</svg>"##,
            Self::Submodules => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <rect x="8" y="2.8" width="8" height="6.4" rx="1.5"/><rect x="2.5" y="14.8" width="7.5" height="6.4" rx="1.5"/><rect x="14" y="14.8" width="7.5" height="6.4" rx="1.5"/>
  <path d="M12 9.2v2.8M6.2 14.8v-1.2a1.6 1.6 0 0 1 1.6-1.6h8.4a1.6 1.6 0 0 1 1.6 1.6v1.2"/>
</svg>"##,
            Self::PullRequests => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="6.5" cy="5.2" r="2.2"/><circle cx="17.5" cy="5.2" r="2.2"/><circle cx="6.5" cy="18.8" r="2.2"/>
  <path d="M6.5 7.4v9.2M17.5 7.4v2.6a4.5 4.5 0 0 1-4.5 4.5h-2.5"/><path d="m12.5 12.5-2.5 2.5 2.5 2.5"/>
</svg>"##,
            Self::Lfs => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <ellipse cx="9.5" cy="5.6" rx="6.3" ry="2.6"/><path d="M3.2 5.6v5.2c0 1.4 2.82 2.6 6.3 2.6"/>
  <path d="M3.2 10.8v5.2c0 1.4 2.82 2.6 6.3 2.6"/><path d="M18 11.5v8"/><path d="m15.4 16.9 2.6 2.6 2.6-2.6"/>
</svg>"##,
            Self::LocalHistory => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <path d="M5 3.8h7l4.2 4.2v3.4"/><path d="M5 3.8A1.8 1.8 0 0 0 3.2 5.6v14.6a1.8 1.8 0 0 0 1.8 1.8h4.3"/>
  <path d="M12 3.8v4.2h4.2"/>
  <circle cx="15.8" cy="16.4" r="4.6"/><path d="M15.8 14.1v2.3l1.7 1.1"/>
</svg>"##,
            Self::Console => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <rect x="2.8" y="3.8" width="18.4" height="16.4" rx="2.5"/><path d="m7 9 3 3-3 3M12.5 15.2h4.5"/>
</svg>"##,
            Self::Settings => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <path d="M4 7h16M4 12h16M4 17h16"/>
  <circle cx="9" cy="7" r="2.1" fill="currentColor" stroke="none"/><circle cx="15" cy="12" r="2.1" fill="currentColor" stroke="none"/><circle cx="10" cy="17" r="2.1" fill="currentColor" stroke="none"/>
</svg>"##,
            Self::Refresh => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <path d="M20.2 11.2a8.2 8.2 0 1 0-2 6.3"/><path d="M20.5 5.5v5.7h-5.7"/>
</svg>"##,
        }
    }

    pub(crate) fn icon(self, size: f32) -> Icon {
        Icon::default().data(self.svg()).size(px(size))
    }

    /// Render with a literal ink colour (used for themed navigation icons and
    /// the coloured Git brand mark).
    pub(crate) fn coloured(self, size: f32, ink: Hsla) -> Img {
        let rgb = ink.to_rgb();
        let hex = format!(
            "#{:02X}{:02X}{:02X}",
            (rgb.r * 255.0).round() as u8,
            (rgb.g * 255.0).round() as u8,
            (rgb.b * 255.0).round() as u8,
        );
        let svg = String::from_utf8_lossy(self.svg()).replace("currentColor", &hex);
        let image = Image::from_bytes(ImageFormat::Svg, svg.into_bytes());
        img(ImageSource::Image(Arc::new(image)))
            .size(px(size))
            .flex_shrink_0()
    }
}

/// Return the custom glyph for a Lucide name, if we designed a replacement.
pub(crate) fn glyph_for(name: &IconName) -> Option<Glyph> {
    Glyph::from_icon_name(name)
}

/// Small colour-coded chips shown in file lists.
///
/// These intentionally use their own palette rather than theme `ink`: they make
/// Rust, Markdown, config and shell files recognisable at a glance in both
/// light and dark themes, much like the file icons in an IDE explorer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileGlyph {
    Rust,
    Markdown,
    Toml,
    Yaml,
    Json,
    Shell,
    Python,
    Web,
    Image,
    Git,
    Generic,
}

impl FileGlyph {
    pub(crate) fn for_path(path: &str) -> Self {
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
        let lower = name.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            ".gitignore" | ".gitattributes" | ".gitmodules" | ".gitkeep"
        ) {
            return Self::Git;
        }
        let ext = lower.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
        match ext {
            "rs" => Self::Rust,
            "md" | "markdown" | "mdx" => Self::Markdown,
            "toml" | "lock" => Self::Toml,
            "yaml" | "yml" => Self::Yaml,
            "json" | "jsonc" => Self::Json,
            "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" => Self::Shell,
            "py" | "pyi" => Self::Python,
            "html" | "css" | "scss" | "js" | "jsx" | "ts" | "tsx" | "vue" | "svelte" => Self::Web,
            "png" | "jpg" | "jpeg" | "gif" | "svg" | "ico" | "webp" | "bmp" => Self::Image,
            _ => Self::Generic,
        }
    }

    pub(crate) fn svg(self) -> &'static [u8] {
        match self {
            Self::Rust => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="#EFA060" fill-opacity=".16" stroke="#EFA060" stroke-opacity=".55" stroke-width="1.25"/>
  <path d="M8.6 17V7.4h3.4c1.6 0 2.8 1.15 2.8 2.65 0 1.45-1.2 2.6-2.8 2.6H8.6m3.1 0 3 4.35" fill="none" stroke="#EFA060" stroke-width="2.05" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##,
            Self::Markdown => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="#6AB4FF" fill-opacity=".16" stroke="#6AB4FF" stroke-opacity=".55" stroke-width="1.25"/>
  <path d="M5.6 17V8l3.4 4.1L12.4 8v9M17.6 8v8.7m-2.6-2.5 2.6 2.7 2.6-2.7" fill="none" stroke="#6AB4FF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##,
            Self::Toml => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="#C08CF7" fill-opacity=".16" stroke="#C08CF7" stroke-opacity=".55" stroke-width="1.25"/>
  <path d="M7.1 8.2h9.8M12 8.2v8.9" fill="none" stroke="#C08CF7" stroke-width="2.05" stroke-linecap="round"/>
  <circle cx="17.2" cy="16.8" r="1.15" fill="#C08CF7"/>
</svg>"##,
            Self::Yaml => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="#D78ACB" fill-opacity=".16" stroke="#D78ACB" stroke-opacity=".55" stroke-width="1.25"/>
  <path d="M7.2 7.8 12 12.8l4.8-5M12 12.8v4.7" fill="none" stroke="#D78ACB" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
  <circle cx="7.2" cy="17.2" r="1.15" fill="#D78ACB"/>
</svg>"##,
            Self::Json => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="#E6BC65" fill-opacity=".16" stroke="#E6BC65" stroke-opacity=".55" stroke-width="1.25"/>
  <path d="M10.2 7.4c-2 0-2 2.1-2 4.6s0 4.6 2 4.6M13.8 7.4c2 0 2 2.1 2 4.6s0 4.6-2 4.6" fill="none" stroke="#E6BC65" stroke-width="2" stroke-linecap="round"/>
  <circle cx="12" cy="12" r="1.05" fill="#E6BC65"/>
</svg>"##,
            Self::Shell => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="#72C79B" fill-opacity=".16" stroke="#72C79B" stroke-opacity=".55" stroke-width="1.25"/>
  <path d="M6.8 8.8 10.7 12l-3.9 3.2M12.6 15.3h4.6" fill="none" stroke="#72C79B" stroke-width="2.05" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##,
            Self::Python => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="#65B5E8" fill-opacity=".16" stroke="#65B5E8" stroke-opacity=".55" stroke-width="1.25"/>
  <path d="M8 12.4V9.2c0-1 .8-1.8 1.8-1.8h4.4c1 0 1.8.8 1.8 1.8v3.1c0 1-.8 1.7-1.8 1.7h-4.4A1.8 1.8 0 0 1 8 12.4Zm8 0v3.2c0 1-.8 1.8-1.8 1.8h-4.4c-1 0-1.8-.8-1.8-1.8v-3.1c0-1 .8-1.7 1.8-1.7h4.4c1 0 1.8.8 1.8 1.6Z" fill="none" stroke="#65B5E8" stroke-width="1.8"/>
  <circle cx="10.2" cy="9.3" r=".85" fill="#65B5E8"/>
  <circle cx="13.8" cy="14.7" r=".85" fill="#65B5E8"/>
</svg>"##,
            Self::Web => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="#5AC8C4" fill-opacity=".16" stroke="#5AC8C4" stroke-opacity=".55" stroke-width="1.25"/>
  <path d="M9.4 8.2 6.2 12l3.2 3.8m5.2-7.6 3.2 3.8-3.2 3.8M13.4 7.4l-2.8 9.2" fill="none" stroke="#5AC8C4" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##,
            Self::Image => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="#9C8DF2" fill-opacity=".16" stroke="#9C8DF2" stroke-opacity=".55" stroke-width="1.25"/>
  <rect x="5.8" y="6.8" width="12.4" height="10.4" rx="2.2" fill="none" stroke="#9C8DF2" stroke-width="1.8"/>
  <circle cx="9.3" cy="10.2" r="1.15" fill="#9C8DF2"/>
  <path d="M6.3 15.6 10.4 12l2.6 2.4 2.2-2 2.7 2.6" fill="none" stroke="#9C8DF2" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##,
            Self::Git => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="#F08563" fill-opacity=".16" stroke="#F08563" stroke-opacity=".55" stroke-width="1.25"/>
  <path d="M12 6.2 17.8 12 12 17.8 6.2 12Z" fill="none" stroke="#F08563" stroke-width="1.8" stroke-linejoin="round"/>
  <path d="M12 9.3v5.4m0-2.7h2.7" fill="none" stroke="#F08563" stroke-width="1.9" stroke-linecap="round"/>
  <circle cx="12" cy="8.9" r="1.15" fill="#F08563"/>
  <circle cx="14.8" cy="12" r="1.15" fill="#F08563"/>
</svg>"##,
            Self::Generic => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="#9AA9BC" fill-opacity=".16" stroke="#9AA9BC" stroke-opacity=".55" stroke-width="1.25"/>
  <path d="M8 7.3h4.2l3.3 3.4V17H8Z" fill="none" stroke="#9AA9BC" stroke-width="1.8" stroke-linejoin="round"/>
  <path d="M12.1 7.5v3.3h3.3M10.2 13.5h4.4M10.2 15.3h3.2" fill="none" stroke="#9AA9BC" stroke-width="1.55" stroke-linecap="round"/>
</svg>"##,
        }
    }

    pub(crate) fn coloured(self, size: f32) -> Img {
        let image = Image::from_bytes(ImageFormat::Svg, self.svg().to_vec());
        img(ImageSource::Image(Arc::new(image)))
            .size(px(size))
            .flex_shrink_0()
    }
}

/// Colour-coded file chip for any path shown in a list.
pub(crate) fn file_glyph(path: &str, size: f32) -> Img {
    FileGlyph::for_path(path).coloured(size)
}
