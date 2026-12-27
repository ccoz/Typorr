pub mod chrome;
pub mod find;
pub mod menu;
pub mod outline;
pub mod palette;
pub mod preferences;
pub mod shell;
pub mod sidebar;
pub mod slash;

use gpui_kit::component::button::{Button, ButtonRounded, ButtonVariants};
use gpui_kit::component::{Selectable, Sizable};
use gpui_kit::{BoxShadow, Div, ElementId, Hsla, SharedString, div, point, prelude::*, px};

use crate::assets::Icon;
use crate::theme::{Palette, with_alpha};

/// Quiet TypeDown icon button built on GPUI Kit 1.1's `Button` with native Tooltip,
/// keyboard focus rings, AccessKit semantics, and soft rounded pill state for page modes.
pub fn tool_button(
    id: impl Into<ElementId>,
    icon: Icon,
    tooltip: impl Into<SharedString>,
    palette: Palette,
    active: bool,
    mode_pill: bool,
    small: bool,
) -> Button {
    let mut btn = Button::new(id)
        .ghost()
        .icon(icon.kit_icon())
        .tooltip(tooltip)
        .selected(active);

    btn = if small { btn.xsmall() } else { btn.small() };
    btn = if mode_pill {
        btn.rounded(ButtonRounded::Size(px(9999.0)))
    } else {
        btn.rounded(ButtonRounded::Medium)
    };

    if active && mode_pill {
        btn = btn
            .bg(palette.mode_pill_bg())
            .text_color(palette.primary);
    } else if active {
        btn = btn
            .bg(palette.accent)
            .text_color(palette.foreground);
    } else {
        btn = btn.text_color(palette.muted_foreground);
    }

    btn
}

/// Paper surface card with subtle border and quiet elevation shadow (matching TypeDown's `card`).
pub fn paper_card(palette: Palette) -> Div {
    let shadow = if palette.is_dark {
        vec![
            BoxShadow {
                color: with_alpha(gpui_kit::black(), 0.45),
                offset: point(px(0.0), px(6.0)),
                blur_radius: px(18.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: with_alpha(gpui_kit::black(), 0.28),
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(5.0),
                spread_radius: px(0.0),
                inset: false,
            },
        ]
    } else {
        vec![
            BoxShadow {
                color: with_alpha(palette.foreground, 0.11),
                offset: point(px(0.0), px(6.0)),
                blur_radius: px(18.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: with_alpha(palette.foreground, 0.06),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(4.0),
                spread_radius: px(0.0),
                inset: false,
            },
        ]
    };

    div()
        .rounded(px(8.0))
        .border_1()
        .border_color(palette.border)
        .bg(palette.popover)
        .shadow(shadow)
}

/// Action button built on GPUI Kit 1.1 `Button`.
pub fn action_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    compact: bool,
) -> Button {
    let mut btn = Button::new(id).label(label);
    btn = if primary { btn.primary() } else { btn.outline() };
    if compact { btn.xsmall() } else { btn.small() }
}

/// Delicate 1px hairline divider.
pub fn hairline_h(color: Hsla) -> Div {
    div().h(px(1.0)).w_full().bg(color)
}
