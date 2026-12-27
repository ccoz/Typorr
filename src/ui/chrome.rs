use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    App, Div, InteractiveElement, MouseButton, Window, WindowControlArea, div, prelude::*, px, svg,
};

use crate::assets::Icon;

pub const TITLEBAR_HEIGHT: f32 = if cfg!(target_os = "macos") { 38.0 } else { 36.0 };

/// Draggable empty spacer region inside a custom titlebar.
/// IMPORTANT: Interactive buttons MUST NOT be placed inside a `WindowControlArea::Drag` container,
/// because Windows `WM_NCHITTEST` maps `Drag` to `HTCAPTION` and intercepts `MouseUp` so clicks never fire!
pub fn drag_spacer() -> Div {
    let mut spacer = div()
        .flex_1()
        .h_full()
        .min_w(px(16.0))
        .window_control_area(WindowControlArea::Drag);

    if cfg!(target_os = "linux") {
        spacer = spacer.on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count >= 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        });
    } else if cfg!(target_os = "macos") {
        spacer = spacer.on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count >= 2 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        });
    }

    spacer
}

/// Platform-native window caption controls (Windows & Linux; macOS uses native traffic lights on the left).
pub fn platform_window_controls(window: &Window, cx: &App) -> Div {
    if cfg!(target_os = "macos") || cfg!(target_family = "wasm") {
        return div();
    }

    let is_windows = cfg!(target_os = "windows");
    let is_maximized = window.is_maximized();
    let theme = cx.theme();
    let hover_bg = theme.accent;
    let close_hover_bg = theme.danger;
    let icon_color = theme.muted_foreground;
    let close_hover_fg = theme.danger_foreground;

    div()
        .flex()
        .flex_row()
        .items_center()
        .h(px(TITLEBAR_HEIGHT))
        .flex_none()
        // Minimize
        .child(
            div()
                .id("win-ctrl-min")
                .w(px(40.0))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .when(is_windows, |d| d.window_control_area(WindowControlArea::Min))
                .when(!is_windows, |d| {
                    d.on_click(|_, window, _| window.minimize_window())
                })
                .child(svg().path(Icon::Minimize.path()).size(px(14.0)).text_color(icon_color)),
        )
        // Maximize / Restore
        .child(
            div()
                .id("win-ctrl-max")
                .w(px(40.0))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .when(is_windows, |d| d.window_control_area(WindowControlArea::Max))
                .when(!is_windows, |d| {
                    d.on_click(|_, window, _| window.zoom_window())
                })
                .child(
                    svg()
                        .path(if is_maximized {
                            Icon::Restore.path()
                        } else {
                            Icon::Maximize.path()
                        })
                        .size(px(13.0))
                        .text_color(icon_color),
                ),
        )
        // Close
        .child(
            div()
                .id("win-ctrl-close")
                .w(px(40.0))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(close_hover_bg).text_color(close_hover_fg))
                .when(is_windows, |d| d.window_control_area(WindowControlArea::Close))
                .when(!is_windows, |d| {
                    d.on_click(|_, window, _| window.remove_window())
                })
                .child(svg().path(Icon::X.path()).size(px(14.0)).text_color(icon_color)),
        )
}
