//! GitLoom's hand-drawn icon family.
//!
//! The navigation icons use a **transit-map** language: thick, rounded metro
//! lines in distinct operation colours, station rings and interchange nodes.
//! Each tab owns a palette (commit blue + amber, history teal + gold, branches
//! blue + green, stash violet + cyan, …) so the rail stays readable at a glance
//! even without labels.  Fixed colours are deliberate: replacing the whole
//! glyph with a single theme ink erased the personality the rail had earned.
//!
//! They are embedded as raw SVG bytes so GPUI can paint them without touching
//! the asset bundle.  The mask `Icon` path remains available for compact
//! controls where a monochrome silhouette is the right choice.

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
            Self::Commit => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <path d="M2.6 12h5.1M16.3 12h5.1" stroke="#56A8FF" stroke-width="2.7"/>
  <circle cx="12" cy="12" r="4.3" fill="#171B26" stroke="#FFB454" stroke-width="2.5"/>
  <circle cx="12" cy="12" r="1.3" fill="#FFB454"/>
  <path d="M5.4 16.7h4.1M14.5 16.7h4.1" stroke="#8E7CFF" stroke-width="2" opacity=".9"/>
</svg>"##,
            Self::History => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="8.3" fill="#5EEAD4" fill-opacity=".1" stroke="#40C8BE" stroke-width="2.5"/>
  <path d="M12 7.2V12l3.2 2" stroke="#FFB454" stroke-width="2.4"/>
  <circle cx="12" cy="12" r="1.65" fill="#FFB454"/>
  <path d="M18.5 5.9a8.4 8.4 0 0 1 1.4 2" stroke="#8E7CFF" stroke-width="2.4"/>
  <circle cx="20.2" cy="9.3" r="1.25" fill="#8E7CFF"/>
</svg>"##,
            Self::Branches => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <path d="M6.5 5.3v13.4" stroke="#56A8FF" stroke-width="2.6"/>
  <path d="M6.5 13.3c.2-3 2.6-4 5.3-4h3.6" stroke="#62D39B" stroke-width="2.6"/>
  <circle cx="6.5" cy="5.2" r="2.35" fill="#56A8FF"/>
  <circle cx="6.5" cy="18.9" r="2.35" fill="#56A8FF"/>
  <circle cx="18" cy="9.3" r="2.55" fill="#62D39B"/>
  <circle cx="18" cy="9.3" r="1" fill="#171B26"/>
</svg>"##,
            Self::Worktree => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3.1 7.1c0-1.2.9-2.1 2.1-2.1h4l2.1 2.2h7.4c1.2 0 2.1.9 2.1 2.1v7.6c0 1.2-.9 2.1-2.1 2.1H5.2c-1.2 0-2.1-.9-2.1-2.1Z" fill="#56A8FF" fill-opacity=".13" stroke="#5DB6FF" stroke-width="2.25"/>
  <path d="M8.6 16.3v-4.1m0 2.1c2.1 0 3.3-2 5.6-2" stroke="#FFB454" stroke-width="2.2"/>
  <circle cx="8.6" cy="11.6" r="1.7" fill="#FFB454"/>
  <circle cx="15.1" cy="12.3" r="1.7" fill="#F472B6"/>
</svg>"##,
            Self::Stashes => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 3.4 20.4 7.5 12 11.6 3.6 7.5Z" fill="#A78BFA" fill-opacity=".22" stroke="#B794F4" stroke-width="2.15"/>
  <path d="M4.3 11.4 12 15.1l7.7-3.7" stroke="#56A8FF" stroke-width="2.5"/>
  <path d="M4.3 15.5 12 19.2l7.7-3.7" stroke="#5EEAD4" stroke-width="2.5"/>
  <circle cx="12" cy="7.5" r="1.55" fill="#FFD166"/>
</svg>"##,
            Self::Tags => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3.3 11.2V5.3c0-1.1.9-2 2-2h5.9c.6 0 1.1.2 1.5.6l8.1 8.1c.8.8.8 2.2 0 3l-6.1 6.1a2.1 2.1 0 0 1-3 0l-8.1-8.1a2.1 2.1 0 0 1-.3-1.8Z" fill="#F472B6" fill-opacity=".14" stroke="#F472B6" stroke-width="2.15"/>
  <circle cx="8" cy="8" r="1.8" fill="#FFD166"/>
  <path d="M11.6 11.6 15.9 16" stroke="#F9A8D4" stroke-width="2"/>
  <circle cx="16.4" cy="16.4" r="1.55" fill="#5EEAD4"/>
</svg>"##,
            Self::Remotes => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="11.8" cy="12" r="8.3" fill="#56A8FF" fill-opacity=".12" stroke="#56A8FF" stroke-width="2.3"/>
  <path d="M3.6 12h16.4" stroke="#5EEAD4" stroke-width="2.05"/>
  <ellipse cx="11.8" cy="12" rx="3.7" ry="8.3" stroke="#8E7CFF" stroke-width="1.95"/>
  <circle cx="18.4" cy="6.4" r="2.15" fill="#FFB454" stroke="#171B26" stroke-width="1.1"/>
</svg>"##,
            Self::Submodules => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 9.5v3M6.3 14.3v-1c0-1.1.9-2 2-2h7c1.1 0 2 .9 2 2v1" stroke="#8E7CFF" stroke-width="2.05"/>
  <rect x="8.2" y="2.8" width="7.6" height="6.6" rx="2.2" fill="#56A8FF" fill-opacity=".18" stroke="#56A8FF" stroke-width="2.25"/>
  <rect x="2.7" y="14.2" width="7.2" height="6.8" rx="2.1" fill="#FFB454" fill-opacity=".18" stroke="#FFB454" stroke-width="2.25"/>
  <rect x="14.1" y="14.2" width="7.2" height="6.8" rx="2.1" fill="#F472B6" fill-opacity=".18" stroke="#F472B6" stroke-width="2.25"/>
</svg>"##,
            Self::PullRequests => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="6.4" cy="5.1" r="2.3" fill="#56A8FF"/>
  <circle cx="17.6" cy="5.1" r="2.3" fill="#F472B6"/>
  <path d="M6.4 7.4v2.2c0 2.3 1.8 3.5 5.6 3.5" stroke="#56A8FF" stroke-width="2.45"/>
  <path d="M17.6 7.4v2.2c0 2.3-1.8 3.5-5.6 3.5" stroke="#F472B6" stroke-width="2.45"/>
  <path d="M12 13.1v5.8m-2.9-2.7L12 19l2.9-2.8" stroke="#62D39B" stroke-width="2.45"/>
</svg>"##,
            Self::Console => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <rect x="2.8" y="3.8" width="18.4" height="16.4" rx="3.2" fill="#56A8FF" fill-opacity=".1" stroke="#56A8FF" stroke-width="2.25"/>
  <path d="m6.8 8.9 3.3 3.1-3.3 3.1" stroke="#5EEAD4" stroke-width="2.35"/>
  <path d="M12.4 15.1h4.8" stroke="#FFB454" stroke-width="2.45"/>
  <circle cx="18.6" cy="7.2" r="1.15" fill="#F472B6"/>
</svg>"##,
            Self::Settings => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3.4 6.8h17.2M3.4 12h17.2M3.4 17.2h17.2" stroke="#6E85B5" stroke-width="2.1"/>
  <circle cx="8.2" cy="6.8" r="2.55" fill="#5EEAD4" stroke="#171B26" stroke-width="1.2"/>
  <circle cx="15.2" cy="12" r="2.55" fill="#FFB454" stroke="#171B26" stroke-width="1.2"/>
  <circle cx="7.8" cy="17.2" r="2.55" fill="#F472B6" stroke="#171B26" stroke-width="1.2"/>
</svg>"##,
            Self::Refresh => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round">
  <path d="M20 12a8 8 0 1 0-2.4 5.7" stroke="#56A8FF" stroke-width="2.5"/>
  <path d="M20.5 5.5v4.8h-4.8" stroke="#56A8FF" stroke-width="2.45"/>
  <circle cx="12" cy="12" r="1.9" fill="#FFB454"/>
  <path d="M4.2 15.8a8.1 8.1 0 0 0 2.9 2.7" stroke="#5EEAD4" stroke-width="2.2"/>
</svg>"##,
        }
    }

    pub(crate) fn icon(self, size: f32) -> Icon {
        Icon::default().data(self.svg()).size(px(size))
    }

    /// Full-colour variant for the transit-map rail.
    ///
    /// GPUI's `Icon` element renders SVG as an alpha mask, which would flatten
    /// a multi-colour glyph.  `img` keeps the painted colours; `ink` is retained
    /// for any future `currentColor` placeholders, while today's rail glyphs
    /// use an intentional per-operation palette.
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
