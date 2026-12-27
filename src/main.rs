#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod assets;
mod editor;
mod export_pdf;
mod i18n;
mod markdown;
mod prefs;
mod theme;
mod ui;
mod workspace;

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::component::TitleBar;
use gpui_kit::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};

use crate::assets::CompositeAssets;
use crate::editor::markdown_editor::bind_editor_keys;
use crate::prefs::Preferences;
use crate::theme::sync_gpui_kit_theme;
use crate::ui::shell::{TyporrApp, bind_app_keys};

fn main() {
    let cli_arg = std::env::args_os().nth(1).map(PathBuf::from);

    gpui_kit::application()
        .with_assets(CompositeAssets)
        .run(move |cx: &mut App| {
            // Initialize GPUI Kit 1.1 (Base + Component + Theme + Input + Notification + Tooltip + Dialog)
            gpui_kit::init(cx);
            bind_app_keys(cx);
            bind_editor_keys(cx);

            let initial_prefs = Preferences::load();
            sync_gpui_kit_theme(&initial_prefs, None, cx);

            let bounds = Bounds::centered(None, size(px(1260.0), px(830.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(640.0), px(440.0))),
                titlebar: Some(TitleBar::title_bar_options()),
                // Throttle unfocused / low-power windows to preserve low CPU/GPU usage
                // while allowing full 60/90/120/144/Native Hz when active.
                inactive_frame_interval: Some(Duration::from_millis(33)),
                low_power_frame_interval: Some(Duration::from_millis(16)),
                ..TitleBar::window_options()
            };

            // gpui_kit::open_window automatically mounts gpui_kit::base::Root
            // enabling native Notifications, Tooltips, Popovers, Dialogs, Sheets, and WindowBorder!
            gpui_kit::open_window(options, cx, move |window, cx| {
                sync_gpui_kit_theme(&initial_prefs, Some(window), cx);
                cx.new(|cx| TyporrApp::new(cli_arg.clone(), window, cx))
            })
            .detach_and_log_err(cx);

            cx.activate(true);
        });
}
