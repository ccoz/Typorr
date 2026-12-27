use gpui_kit::component::Sizable;
use gpui_kit::component::input::Input;
use gpui_kit::{Context, MouseButton, div, prelude::*, px, svg};

use crate::assets::Icon;
use crate::i18n::t;
use crate::ui::shell::TyporrApp;
use crate::ui::{action_button, paper_card, tool_button};

impl TyporrApp {
    pub fn render_find_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;
        let (total, current) = self
            .active_tab()
            .map(|tab| {
                let ed = tab.editor.read(cx);
                (ed.find_matches.len(), ed.active_match)
            })
            .unwrap_or((0, None));

        let query_empty = self.find_input.read(cx).value().is_empty();
        let count_label = if query_empty {
            String::new()
        } else if total == 0 {
            t(lang, "无结果", "No matches").to_string()
        } else {
            format!("{} / {}", current.unwrap_or(0) + 1, total)
        };

        let opts = self.find_opts.clone();
        let replacing = self.find_replacing;

        paper_card(p)
            .absolute()
            .top(px(10.0))
            .right(px(16.0))
            .w(px(472.0))
            .p(px(6.0))
            .flex()
            .flex_row()
            .items_start()
            .gap(px(4.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id("find-toggle-replace")
                    .h(px(28.0))
                    .w(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.accent))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.find_replacing = !this.find_replacing;
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path(Icon::ChevronRight.path())
                            .size(px(14.0))
                            .text_color(if replacing { p.foreground } else { p.muted_foreground }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(3.0))
                            .child(div().flex_1().child(Input::new(&self.find_input).xsmall().cleanable(true)))
                            .child(
                                tool_button(
                                    "find-case",
                                    Icon::CaseSensitive,
                                    t(lang, "区分大小写", "Case Sensitive"),
                                    p,
                                    opts.case_sensitive,
                                    false,
                                    true,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.find_opts.case_sensitive = !this.find_opts.case_sensitive;
                                    this.run_find(cx);
                                })),
                            )
                            .child(
                                tool_button(
                                    "find-word",
                                    Icon::WholeWord,
                                    t(lang, "全字匹配", "Whole Word"),
                                    p,
                                    opts.whole_word,
                                    false,
                                    true,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.find_opts.whole_word = !this.find_opts.whole_word;
                                    this.run_find(cx);
                                })),
                            )
                            .child(
                                tool_button(
                                    "find-regex",
                                    Icon::Regex,
                                    t(lang, "正则表达式", "Regular Expression"),
                                    p,
                                    opts.regex,
                                    false,
                                    true,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.find_opts.regex = !this.find_opts.regex;
                                    this.run_find(cx);
                                })),
                            )
                            .when(!count_label.is_empty(), |d| {
                                d.child(
                                    div()
                                        .px(px(4.0))
                                        .text_size(px(11.0))
                                        .text_color(if total > 0 { p.muted_foreground } else { p.warning })
                                        .child(count_label),
                                )
                            })
                            .child(
                                tool_button(
                                    "find-prev",
                                    Icon::ArrowUp,
                                    t(lang, "上一处", "Previous"),
                                    p,
                                    false,
                                    false,
                                    true,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.step_find(-1, cx);
                                })),
                            )
                            .child(
                                tool_button(
                                    "find-next",
                                    Icon::ChevronRight,
                                    t(lang, "下一处", "Next"),
                                    p,
                                    false,
                                    false,
                                    true,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.step_find(1, cx);
                                })),
                            )
                            .child(
                                tool_button(
                                    "find-close",
                                    Icon::X,
                                    t(lang, "关闭 Esc", "Close Esc"),
                                    p,
                                    false,
                                    false,
                                    true,
                                )
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.close_find(window, cx);
                                })),
                            ),
                    )
                    .when(replacing, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(4.0))
                                .child(div().flex_1().child(Input::new(&self.replace_input).xsmall()))
                                .child(
                                    action_button("find-replace-one", t(lang, "替换", "Replace"), false, true)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.replace_one(cx);
                                        })),
                                )
                                .child(
                                    action_button("find-replace-all", t(lang, "全部", "All"), false, true)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.replace_all(window, cx);
                                        })),
                                ),
                        )
                    }),
            )
    }
}
