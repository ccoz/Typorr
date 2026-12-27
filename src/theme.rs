use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, Window, px, rgb};
use serde::{Deserialize, Serialize};

use crate::prefs::Preferences;

/// The paper theme appearance matching TypeDown's exact palettes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
    Kami,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance::Light
    }
}

/// Syntax token color kinds for the 24-language code highlighter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Keyword,
    String,
    Comment,
    Number,
    Type,
    Function,
    Operator,
    Property,
    Punctuation,
    Added,
    Removed,
}

/// Complete color palette for a paper theme (Warm Paper, Charcoal Ink, Kami Editorial).
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub appearance: Appearance,
    pub background: Hsla,
    pub foreground: Hsla,
    pub card: Hsla,
    pub popover: Hsla,
    pub primary: Hsla,
    pub primary_foreground: Hsla,
    pub secondary: Hsla,
    pub muted: Hsla,
    pub muted_foreground: Hsla,
    pub accent: Hsla,
    pub destructive: Hsla,
    pub border: Hsla,
    pub input: Hsla,
    pub sidebar: Hsla,
    pub sidebar_foreground: Hsla,
    pub sidebar_accent: Hsla,
    pub folder: Hsla,
    pub warning: Hsla,
    pub is_dark: bool,
    pub is_kami: bool,
}

#[inline]
fn hex(v: u32) -> Hsla {
    rgb(v).into()
}

#[inline]
pub fn with_alpha(color: Hsla, alpha: f32) -> Hsla {
    Hsla {
        a: alpha.clamp(0.0, 1.0),
        ..color
    }
}

impl Palette {
    pub fn for_appearance(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Light => Self::warm_paper(),
            Appearance::Dark => Self::charcoal_ink(),
            Appearance::Kami => Self::kami_editorial(),
        }
    }

    /// Warm Paper (暖纸浅色) — exact TypeDown light tokens
    pub fn warm_paper() -> Self {
        Self {
            appearance: Appearance::Light,
            background: hex(0xFAF9F5),
            foreground: hex(0x25282D),
            card: hex(0xFFFFFF),
            popover: hex(0xFAF9F5),
            primary: hex(0x3A62A8),
            primary_foreground: hex(0xFFFFFF),
            secondary: hex(0xEFEDE6),
            muted: hex(0xF1EFE9),
            muted_foreground: hex(0x676C75),
            accent: hex(0xEBE9E1),
            destructive: hex(0xCC3D31),
            border: hex(0xE4E1D8),
            input: hex(0xDCD8CE),
            sidebar: hex(0xF2F1EC),
            sidebar_foreground: hex(0x3B3F46),
            sidebar_accent: hex(0xE6E4DC),
            folder: hex(0xC07D28),
            warning: hex(0xB86E12),
            is_dark: false,
            is_kami: false,
        }
    }

    /// Charcoal Ink (炭墨深色) — exact TypeDown dark tokens
    pub fn charcoal_ink() -> Self {
        Self {
            appearance: Appearance::Dark,
            background: hex(0x16181C),
            foreground: hex(0xE3E5E8),
            card: hex(0x1E2126),
            popover: hex(0x181A1F),
            primary: hex(0x8FB4E8),
            primary_foreground: hex(0x0B1220),
            secondary: hex(0x23262C),
            muted: hex(0x1F2227),
            muted_foreground: hex(0x9AA1AB),
            accent: hex(0x282C33),
            destructive: hex(0xFF8A7A),
            border: hex(0x2B2F36),
            input: hex(0x343943),
            sidebar: hex(0x121417),
            sidebar_foreground: hex(0xC9CDD3),
            sidebar_accent: hex(0x1E2126),
            folder: hex(0xE5A94C),
            warning: hex(0xF0B45A),
            is_dark: true,
            is_kami: false,
        }
    }

    /// Kami Editorial (和纸・印刷) — warm parchment, deep ink, ink-blue accent, sand hairline
    pub fn kami_editorial() -> Self {
        Self {
            appearance: Appearance::Kami,
            background: hex(0xFBF8F1),
            foreground: hex(0x1F2430),
            card: hex(0xFFFDF8),
            popover: hex(0xFFFCF5),
            primary: hex(0x2B4C7E),
            primary_foreground: hex(0xFFFFFF),
            secondary: hex(0xF1EBDB),
            muted: hex(0xF4EFE1),
            muted_foreground: hex(0x666459),
            accent: hex(0xEDE6D3),
            destructive: hex(0xB83A2E),
            border: hex(0xE5DEC9),
            input: hex(0xD9D1BA),
            sidebar: hex(0xF4EFE2),
            sidebar_foreground: hex(0x383D49),
            sidebar_accent: hex(0xEAE3D0),
            folder: hex(0xA8741F),
            warning: hex(0xA5600E),
            is_dark: false,
            is_kami: true,
        }
    }

    pub fn inline_code_bg(&self) -> Hsla {
        with_alpha(self.foreground, if self.is_dark { 0.08 } else { 0.05 })
    }

    pub fn selection_bg(&self) -> Hsla {
        with_alpha(self.primary, 0.25)
    }

    pub fn highlight_bg(&self) -> Hsla {
        with_alpha(self.warning, 0.35)
    }

    pub fn heading_rule(&self) -> Hsla {
        if self.is_kami {
            with_alpha(self.primary, 0.33)
        } else {
            self.border
        }
    }

    pub fn quote_border(&self) -> Hsla {
        with_alpha(self.primary, if self.is_kami { 0.80 } else { 0.40 })
    }

    pub fn quote_bg(&self) -> Option<Hsla> {
        if self.is_kami {
            Some(with_alpha(self.primary, 0.06))
        } else {
            None
        }
    }

    pub fn rail_border(&self) -> Hsla {
        with_alpha(self.border, 0.55)
    }

    pub fn mode_pill_bg(&self) -> Hsla {
        with_alpha(self.primary, 0.14)
    }

    pub fn dock_bg(&self) -> Hsla {
        with_alpha(self.card, if self.is_dark { 0.88 } else { 0.90 })
    }

    pub fn dock_border(&self) -> Hsla {
        with_alpha(self.foreground, if self.is_dark { 0.14 } else { 0.12 })
    }

    pub fn dimmed_foreground(&self) -> Hsla {
        with_alpha(self.foreground, 0.36)
    }

    pub fn code_token_color(&self, kind: TokenKind) -> Hsla {
        match self.appearance {
            Appearance::Light => match kind {
                TokenKind::Keyword => hex(0x9A3E8E),
                TokenKind::String => hex(0x4F7A28),
                TokenKind::Comment => hex(0x8B9099),
                TokenKind::Number => hex(0xB5562B),
                TokenKind::Type => hex(0x22789A),
                TokenKind::Function => hex(0x3657A8),
                TokenKind::Operator => hex(0x6E737B),
                TokenKind::Property => hex(0x9A6A1F),
                TokenKind::Punctuation => hex(0x7C8088),
                TokenKind::Added => hex(0x2F7D3B),
                TokenKind::Removed => hex(0xB23A3A),
            },
            Appearance::Dark => match kind {
                TokenKind::Keyword => hex(0xD49BD8),
                TokenKind::String => hex(0xA8C97F),
                TokenKind::Comment => hex(0x7D8590),
                TokenKind::Number => hex(0xF0A070),
                TokenKind::Type => hex(0x79C0D9),
                TokenKind::Function => hex(0x8DB2F2),
                TokenKind::Operator => hex(0xA9AFB8),
                TokenKind::Property => hex(0xE2B66E),
                TokenKind::Punctuation => hex(0x9399A3),
                TokenKind::Added => hex(0x7CC48A),
                TokenKind::Removed => hex(0xF08A8A),
            },
            Appearance::Kami => match kind {
                TokenKind::Keyword => hex(0x7A3B72),
                TokenKind::String => hex(0x4A6B2A),
                TokenKind::Comment => hex(0x8A8678),
                TokenKind::Number => hex(0xA4502A),
                TokenKind::Type => hex(0x1F6F8B),
                TokenKind::Function => hex(0x2B4C7E),
                TokenKind::Operator => hex(0x6A6759),
                TokenKind::Property => hex(0x8F6420),
                TokenKind::Punctuation => hex(0x7A776B),
                TokenKind::Added => hex(0x2F7D3B),
                TokenKind::Removed => hex(0xA63A32),
            },
        }
    }
}

/// Apply TypeDown's active paper palette directly into GPUI Kit 1.1's global `Theme`
/// so all `gpui-component` widgets (`Button`, `Input`, `Editor`, `Switch`, `TabBar`,
/// `Notification`, `Tooltip`, `TitleBar`, `Resizable`, `Kbd`) natively wear the paper theme!
pub fn sync_gpui_kit_theme(prefs: &Preferences, window: Option<&mut Window>, cx: &mut App) {
    let p = Palette::for_appearance(prefs.appearance);
    let mode = if p.is_dark { ThemeMode::Dark } else { ThemeMode::Light };
    Theme::change(mode, window, cx);

    let theme = Theme::global_mut(cx);
    theme.font_family = prefs.body_font_family().into();
    theme.mono_font_family = prefs.mono_font_family().into();
    theme.mono_font_size = px(prefs.source_font_size);
    theme.radius = px(8.0);
    theme.radius_lg = px(10.0);

    let c = &mut theme.colors;
    c.background = p.background;
    c.foreground = p.foreground;
    c.primary = p.primary;
    c.primary_foreground = p.primary_foreground;
    c.primary_hover = with_alpha(p.primary, 0.88);
    c.primary_active = with_alpha(p.primary, 0.80);
    c.secondary = p.secondary;
    c.secondary_foreground = p.foreground;
    c.secondary_hover = p.accent;
    c.secondary_active = p.accent;
    c.muted = p.muted;
    c.muted_foreground = p.muted_foreground;
    c.accent = p.accent;
    c.accent_foreground = p.foreground;
    c.border = p.border;
    c.input = p.input;
    c.ring = p.primary;
    c.caret = p.primary;
    c.selection = p.selection_bg();
    c.popover = p.popover;
    c.popover_foreground = p.foreground;
    c.sidebar = p.sidebar;
    c.sidebar_foreground = p.sidebar_foreground;
    c.sidebar_accent = p.sidebar_accent;
    c.sidebar_accent_foreground = p.foreground;
    c.sidebar_border = p.rail_border();
    c.sidebar_primary = p.primary;
    c.sidebar_primary_foreground = p.primary_foreground;
    c.title_bar = p.background;
    c.title_bar_border = with_alpha(p.border, 0.0);
    c.window_border = p.border;
    c.danger = p.destructive;
    c.danger_foreground = p.primary_foreground;
    c.warning = p.warning;
    c.tab_bar = p.secondary;
    c.tab_bar_segmented = p.secondary;
    c.tab = gpui_kit::transparent_black();
    c.tab_foreground = p.muted_foreground;
    c.tab_active = p.card;
    c.tab_active_foreground = p.foreground;
    c.switch = p.input;
    c.switch_thumb = gpui_kit::white();
    c.button = p.card;
    c.button_foreground = p.foreground;
    c.button_hover = p.accent;
    c.button_active = p.secondary;
    c.button_primary = p.foreground;
    c.button_primary_foreground = p.background;
    c.button_primary_hover = with_alpha(p.foreground, 0.88);
    c.list = p.background;
    c.list_hover = with_alpha(p.accent, 0.55);
    c.list_active = p.accent;
    c.list_active_border = p.border;
    c.drag_border = p.primary;
    c.scrollbar = gpui_kit::transparent_black();
    c.scrollbar_thumb = with_alpha(p.foreground, 0.16);
    c.scrollbar_thumb_hover = with_alpha(p.foreground, 0.30);

    cx.refresh_windows();
}
