//! GitLoom's hand-drawn icon family.
//!
//! The icons share a single 24px grid and a woven-ribbon language: crisp
//! `currentColor` line work with one warm thread woven into every glyph.  The
//! accent thread keeps the rail recognisable at a glance even when inactive,
//! while the main stroke follows the theme (muted grey or accent blue).
//!
//! They are embedded as raw SVG bytes so GPUI's icon renderer can recolour
//! them without touching the asset bundle.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::gpui::{img, px, Hsla, Image, ImageFormat, ImageSource, Img};
use gpui_kit::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Glyph {
    Commit,
    History,
    Branches,
    Worktree,
    Stashes,
    Tags,
    Remotes,
    Submodules,
    PullRequests,
    Console,
    Settings,
    Refresh,
}

impl Glyph {
    /// Reuse the custom family wherever the starter icon pack is referenced.
    pub(crate) fn from_icon_name(name: &IconName) -> Option<Self> {
        match name {
            IconName::GitCommitHorizontal => Some(Self::Commit),
            IconName::GitBranch => Some(Self::History),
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
            Self::Commit => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 3.4 20.6 12 12 20.6 3.4 12Z" stroke-width="1.65"/>
  <circle cx="12" cy="12" r="2.7" fill="#F2A33C" stroke="none"/>
  <path d="M12 6.2v2.2M12 15.6v2.2" stroke-width="1.45" opacity=".55"/>
</svg>"##,
            Self::History => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M20 12a8 8 0 1 1-2.3-5.7" stroke-width="1.65"/>
  <path d="M20.2 4.7v4.7h-4.7" stroke-width="1.65"/>
  <path d="M12 8.2v4.4l2.9 1.7" stroke="#E7BC62" stroke-width="1.9"/>
</svg>"##,
            Self::Branches => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="6.6" cy="5.6" r="2.15"/>
  <circle cx="6.6" cy="18.4" r="2.15"/>
  <path d="M6.6 7.8v8.4"/>
  <path d="M6.6 13.1c3.4 0 5.2-1.2 7.2-3.2 1.1-1.1 2.5-1.7 3.9-1.7"/>
  <circle cx="18.9" cy="8.1" r="2.1" fill="#69C8A2" stroke="none"/>
</svg>"##,
            Self::Worktree => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3.6 8.1V6.5c0-1 .8-1.8 1.8-1.8h4.1l2 2h7.4c1 0 1.7.8 1.7 1.8v8c0 1-.8 1.8-1.8 1.8H5.3c-1 0-1.7-.8-1.7-1.8Z"/>
  <path d="M8.9 16.4v-4.3" stroke="#6BB9F0" stroke-width="1.9"/>
  <circle cx="8.9" cy="11.8" r="1.55" fill="#6BB9F0" stroke="none"/>
  <path d="M8.9 14.3c1.8 0 2.5.9 4.3.9h1.6" stroke="#6BB9F0" stroke-width="1.9"/>
  <circle cx="15.6" cy="15.2" r="1.55" fill="#6BB9F0" stroke="none"/>
</svg>"##,
            Self::Stashes => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 3.4 20.6 8 12 12.6 3.4 8Z"/>
  <path d="M4.3 12.2 12 16 19.7 12.2" opacity=".72"/>
  <path d="M4.3 16.2 12 20 19.7 16.2" opacity=".4"/>
  <path d="M12 6.4v3" stroke="#A796F5" stroke-width="1.9"/>
  <circle cx="12" cy="10.1" r="1.35" fill="#A796F5" stroke="none"/>
</svg>"##,
            Self::Tags => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3.6 11.4V5.5c0-1 .8-1.8 1.8-1.8h5.9l9.1 9.1a1.5 1.5 0 0 1 0 2.1l-6.9 6.9a1.5 1.5 0 0 1-2.1 0Z"/>
  <circle cx="8.1" cy="8.1" r="1.65" fill="#E88BA5" stroke="none"/>
  <path d="M12.1 12.2 16 16.1" stroke="#E88BA5" stroke-width="1.7" opacity=".8"/>
</svg>"##,
            Self::Remotes => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M7.1 18.1h9.2a4 4 0 0 0 .8-7.9A5.7 5.7 0 0 0 6 11.2a3.5 3.5 0 0 0 1.1 6.9Z"/>
  <path d="M12 16.2v-4.4m-2 2 2-2 2 2" stroke="#6BB9F0" stroke-width="1.9"/>
</svg>"##,
            Self::Submodules => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <rect x="8.1" y="3.2" width="7.8" height="7.8" rx="2.2"/>
  <rect x="2.7" y="14.2" width="6.8" height="6.8" rx="2"/>
  <rect x="14.5" y="14.2" width="6.8" height="6.8" rx="2"/>
  <path d="M12 11v2.3M12 13.3H6.1v.9M12 13.3h5.9v.9" opacity=".75"/>
  <circle cx="12" cy="7.1" r="1.3" fill="#A796F5" stroke="none"/>
</svg>"##,
            Self::PullRequests => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="5.9" cy="5.8" r="2.1"/>
  <circle cx="5.9" cy="18.2" r="2.1"/>
  <path d="M5.9 7.9v8.2"/>
  <path d="M5.9 11.7h6.5a3.7 3.7 0 0 0 3.7-3.7V5.7"/>
  <path d="M14 7.8 16.1 5.7l2.1 2.1" stroke="#EA8AA8" stroke-width="1.9"/>
  <circle cx="16.1" cy="18.2" r="1.4" fill="#EA8AA8" stroke="none"/>
  <path d="M16.1 16.8V9" stroke="#EA8AA8" stroke-width="1.7" opacity=".6"/>
</svg>"##,
            Self::Console => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <rect x="3" y="4.1" width="18" height="15.8" rx="3"/>
  <path d="M7 9.3 10.5 12 7 14.7" stroke="#69C8A2" stroke-width="1.95"/>
  <path d="M12.8 15.2h4.2" stroke-width="1.8"/>
</svg>"##,
            Self::Settings => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M4 7h3.4M11.5 7H20M4 12h8.1M16.3 12H20M4 17h4.4M12 17H20"/>
  <circle cx="7.5" cy="7" r="2.3"/>
  <circle cx="14.2" cy="12" r="2.3" fill="#E7BC62" stroke="none"/>
  <circle cx="8.2" cy="17" r="2.3"/>
</svg>"##,
            Self::Refresh => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
  <path d="M19.7 8.4A8.1 8.1 0 0 0 5.2 7.6"/>
  <path d="M5.3 4.3v4.5h4.5"/>
  <path d="M4.3 15.6a8.1 8.1 0 0 0 14.5.8"/>
  <path d="M18.7 19.7v-4.5h-4.5"/>
  <circle cx="12" cy="12" r="1.55" fill="#6BB9F0" stroke="none"/>
</svg>"##,
        }
    }

    pub(crate) fn icon(self, size: f32) -> Icon {
        Icon::default().data(self.svg()).size(px(size))
    }

    /// Coloured variant for the rail.
    ///
    /// GPUI's `Icon` element renders SVG as an alpha mask, which would flatten
    /// the accent thread into the foreground colour.  `img` keeps the full
    /// colour painting, so we bake the requested ink colour into the
    /// `currentColor` slots first.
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
