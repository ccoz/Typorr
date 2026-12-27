use gpui_kit::{Context, div, prelude::*, px};

use crate::editor::markdown_editor::EditorViewMode;
use crate::i18n::t;
use crate::theme::with_alpha;
use crate::ui::shell::TyporrApp;

impl TyporrApp {
    pub fn render_outline(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;

        let (headings, active_idx) = if let Some(tab) = self.active_tab() {
            let ed = tab.editor.read(cx);
            let idx = ed.buffer.index();
            let active_offset = if ed.mode == EditorViewMode::Source {
                ed.source_editor.read(cx).cursor()
            } else {
                ed.buffer.cursor()
            };
            let active = idx.active_heading_index(active_offset);
            (idx.headings.clone(), active)
        } else {
            (Vec::new(), None)
        };

        let mut list = div()
            .id("outline-scroll")
            .flex_1()
            .w_full()
            .overflow_y_scroll()
            .pt(px(6.0))
            .pb(px(48.0))
            .pl(px(10.0))
            .pr(px(8.0))
            .flex()
            .flex_col()
            .gap(px(2.0));

        if headings.is_empty() {
            list = list.child(
                div()
                    .flex_1()
                    .w_full()
                    .h(px(260.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.0))
                    .text_color(with_alpha(p.muted_foreground, 0.65))
                    .child(t(lang, "暂无大纲", "No outline")),
            );
        } else {
            let min_level = headings.iter().map(|h| h.level).min().unwrap_or(1);
            for (i, h) in headings.into_iter().enumerate() {
                let is_active = active_idx == Some(i);
                let indent = (h.level.saturating_sub(min_level) as f32) * 12.0 + 10.0;
                let text_size = if h.level > 2 { 12.0 } else { 13.0 };
                let target_offset = h.byte_offset;

                list = list.child(
                    div()
                        .id(("outline-h", i))
                        .h(px(30.0))
                        .pl(px(indent))
                        .pr(px(8.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .when(is_active, |d| d.bg(with_alpha(p.accent, 0.72)))
                        .when(!is_active, |d| d.hover(|s| s.bg(with_alpha(p.accent, 0.35))))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(tab) = this.active_tab().cloned() {
                                tab.editor.update(cx, |ed, cx| {
                                    ed.scroll_to_offset(target_offset, window, cx);
                                });
                            }
                        }))
                        .child(
                            div()
                                .w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_size(px(text_size))
                                .text_color(if is_active { p.foreground } else { p.muted_foreground })
                                .hover(|s| s.text_color(p.foreground))
                                .child(h.title),
                        ),
                );
            }
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.background)
            .child(list)
    }
}
