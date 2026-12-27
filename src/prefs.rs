use std::fs;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};

use crate::theme::Appearance;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Zh,
    En,
}

impl Default for Language {
    fn default() -> Self {
        Language::Zh
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontPreset {
    Sans,
    Serif,
    System,
}

impl Default for FontPreset {
    fn default() -> Self {
        FontPreset::Sans
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReturnBehavior {
    Paragraph,
    Line,
}

impl Default for ReturnBehavior {
    fn default() -> Self {
        ReturnBehavior::Paragraph
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub appearance: Appearance,
    pub language: Language,
    pub font_size: f32,
    pub line_height: f32,
    pub follow_window: bool,
    pub text_width: f32,
    pub side_width: f32,
    pub rail_width: f32,
    pub show_files: bool,
    pub show_outline: bool,
    pub focus: bool,
    pub auto_save: bool,
    pub show_all_files: bool,
    pub font_preset: FontPreset,
    pub return_behavior: ReturnBehavior,
    pub recent_files: Vec<PathBuf>,
    pub last_folder: Option<PathBuf>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            appearance: Appearance::Light,
            language: Language::Zh,
            font_size: 16.0,
            line_height: 1.72,
            follow_window: true,
            text_width: Self::TEXT_STANDARD,
            side_width: 244.0,
            rail_width: 232.0,
            show_files: true,
            show_outline: false,
            focus: false,
            auto_save: false,
            show_all_files: false,
            font_preset: FontPreset::Sans,
            return_behavior: ReturnBehavior::Paragraph,
            recent_files: Vec::new(),
            last_folder: None,
        }
    }
}

impl Preferences {
    pub const TEXT_NARROW: f32 = 668.0;
    pub const TEXT_STANDARD: f32 = 960.0;
    pub const TEXT_FOLLOW_MIN: f32 = 960.0;
    pub const TEXT_FOLLOW_MAX: f32 = 1440.0;

    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("typorr").join("preferences.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut prefs: Self = serde_json::from_str(&raw).unwrap_or_default();
        prefs.sanitize();
        prefs
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
    }

    pub fn sanitize(&mut self) {
        self.font_size = self.font_size.clamp(13.0, 28.0);
        self.line_height = self.line_height.clamp(1.4, 2.2);
        self.text_width = self.text_width.clamp(Self::TEXT_NARROW, 1040.0);
        self.side_width = self.side_width.clamp(210.0, 390.0);
        self.rail_width = self.rail_width.clamp(196.0, 440.0);
    }

    /// Compute the effective text column width:
    /// - `follow_window = true`: starts at the previous Wide width (`960px`) and expands smoothly
    ///   with larger windows (while shrinking cleanly on narrower windows via `horizontal_inset`).
    /// - `follow_window = false`: uses the selected preset (`TEXT_NARROW = 668px` or `TEXT_STANDARD = 960px`).
    pub fn measured_text_width(&self, window_width: f32) -> f32 {
        if self.follow_window {
            (window_width * 0.76)
                .round()
                .clamp(Self::TEXT_FOLLOW_MIN, Self::TEXT_FOLLOW_MAX)
        } else {
            self.text_width
        }
    }

    /// Compute horizontal padding for a pane of `pane_width`, centering the text column cleanly.
    pub fn horizontal_inset(&self, pane_width: f32, window_width: f32) -> f32 {
        let edge = if pane_width < 500.0 {
            24.0
        } else if pane_width < 700.0 {
            48.0
        } else {
            72.0
        };
        let target = self.measured_text_width(window_width);
        ((pane_width - target) * 0.5).floor().max(edge)
    }

    /// Platform-native installed font family (NOT CSS generic names like "sans-serif"),
    /// ensuring GPUI preserves `FontWeight::BOLD` and `FontStyle::Italic` instead of
    /// dropping into the default Regular fallback font stack on Windows / macOS / Linux.
    pub fn body_font_family(&self) -> &'static str {
        match self.font_preset {
            FontPreset::Sans => {
                if cfg!(target_os = "windows") {
                    "Segoe UI"
                } else if cfg!(target_os = "macos") {
                    ".SystemUIFont"
                } else {
                    "DejaVu Sans"
                }
            }
            FontPreset::Serif => self.serif_font_family(),
            FontPreset::System => ".SystemUIFont",
        }
    }

    pub fn serif_font_family(&self) -> &'static str {
        if cfg!(target_os = "windows") || cfg!(target_os = "macos") {
            "Georgia"
        } else {
            "DejaVu Serif"
        }
    }

    pub fn mono_font_family(&self) -> &'static str {
        if cfg!(target_os = "windows") {
            "Consolas"
        } else if cfg!(target_os = "macos") {
            "Menlo"
        } else {
            "DejaVu Sans Mono"
        }
    }

    /// Explicit CJK + Emoji fallback chain so Bold/Italic/Monospace runs preserve their
    /// requested weight and style when shaping Chinese/Japanese/Korean text.
    pub fn body_font_fallbacks(&self) -> gpui_kit::FontFallbacks {
        let list: &[&str] = match self.font_preset {
            FontPreset::Serif => {
                if cfg!(target_os = "windows") {
                    &["SimSun", "NSimSun", "Microsoft YaHei UI", "Microsoft YaHei", "Segoe UI Emoji"]
                } else if cfg!(target_os = "macos") {
                    &["Songti SC", "STSong", "PingFang SC", "Apple Color Emoji"]
                } else {
                    &["Noto Serif CJK SC", "Noto Serif", "Noto Sans CJK SC", "DejaVu Sans"]
                }
            }
            FontPreset::Sans | FontPreset::System => {
                if cfg!(target_os = "windows") {
                    &["Microsoft YaHei UI", "Microsoft YaHei", "SimHei", "Segoe UI Emoji"]
                } else if cfg!(target_os = "macos") {
                    &["PingFang SC", "Hiragino Sans GB", "Apple Color Emoji"]
                } else {
                    &["Noto Sans CJK SC", "Noto Sans", "WenQuanYi Micro Hei", "Liberation Sans"]
                }
            }
        };
        gpui_kit::FontFallbacks::from_fonts(list.iter().map(|s| (*s).to_string()).collect())
    }

    pub fn serif_font_fallbacks(&self) -> gpui_kit::FontFallbacks {
        let list: &[&str] = if cfg!(target_os = "windows") {
            &["SimSun", "NSimSun", "Microsoft YaHei UI", "Segoe UI Emoji"]
        } else if cfg!(target_os = "macos") {
            &["Songti SC", "STSong", "PingFang SC", "Apple Color Emoji"]
        } else {
            &["Noto Serif CJK SC", "Noto Serif", "DejaVu Serif", "Noto Sans CJK SC"]
        };
        gpui_kit::FontFallbacks::from_fonts(list.iter().map(|s| (*s).to_string()).collect())
    }

    pub fn mono_font_fallbacks(&self) -> gpui_kit::FontFallbacks {
        let list: &[&str] = if cfg!(target_os = "windows") {
            &["Cascadia Mono", "Courier New", "Microsoft YaHei UI", "Microsoft YaHei"]
        } else if cfg!(target_os = "macos") {
            &["SF Mono", "Monaco", "PingFang SC"]
        } else {
            &["Noto Sans Mono", "Liberation Mono", "Noto Sans CJK SC", "DejaVu Sans"]
        };
        gpui_kit::FontFallbacks::from_fonts(list.iter().map(|s| (*s).to_string()).collect())
    }

    pub fn push_recent(&mut self, path: PathBuf) {
        self.recent_files.retain(|p| p != &path);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(20);
    }
}
