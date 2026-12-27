use gpui_kit::{Context, MouseButton, div, prelude::*, px, svg};

use crate::assets::Icon;
use crate::i18n::t;
use crate::ui::paper_card;
use crate::ui::shell::TyporrApp;

struct SlashItem {
    id: &'static str,
    icon: Icon,
    zh: &'static str,
    en: &'static str,
    snippet: &'static str,
    cursor_offset: usize,
}

const SLASH_ITEMS: &[SlashItem] = &[
    SlashItem { id: "sl-h1", icon: Icon::Heading1, zh: "标题 1", en: "Heading 1", snippet: "# ", cursor_offset: 2 },
    SlashItem { id: "sl-h2", icon: Icon::Heading2, zh: "标题 2", en: "Heading 2", snippet: "## ", cursor_offset: 3 },
    SlashItem { id: "sl-h3", icon: Icon::Heading3, zh: "标题 3", en: "Heading 3", snippet: "### ", cursor_offset: 4 },
    SlashItem { id: "sl-task", icon: Icon::TaskList, zh: "任务列表", en: "Task List", snippet: "- [ ] ", cursor_offset: 6 },
    SlashItem { id: "sl-ul", icon: Icon::BulletList, zh: "无序列表", en: "Bullet List", snippet: "- ", cursor_offset: 2 },
    SlashItem { id: "sl-ol", icon: Icon::OrderedList, zh: "有序列表", en: "Ordered List", snippet: "1. ", cursor_offset: 3 },
    SlashItem { id: "sl-quote", icon: Icon::Quote, zh: "引用", en: "Blockquote", snippet: "> ", cursor_offset: 2 },
    SlashItem { id: "sl-code", icon: Icon::CodeBlock, zh: "代码块", en: "Code Block", snippet: "```rust\n\n```", cursor_offset: 8 },
    SlashItem { id: "sl-math", icon: Icon::Sigma, zh: "公式块 ($$)", en: "Math Block ($$)", snippet: "$$\n\n$$", cursor_offset: 3 },
    SlashItem { id: "sl-table", icon: Icon::Table, zh: "表格", en: "Table", snippet: "| 列 1 | 列 2 | 列 3 |\n|:---|:---:|---:|\n| 内容 | 内容 | 内容 |", cursor_offset: 2 },
    SlashItem { id: "sl-rule", icon: Icon::Rule, zh: "分隔线", en: "Divider", snippet: "---\n", cursor_offset: 4 },
];

impl TyporrApp {
    /// Floating `/` slash command menu matching TypeDown's `slash.png`.
    pub fn render_slash_menu(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;

        let mut list = paper_card(p)
            .w(px(236.0))
            .p(px(6.0))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        for item in SLASH_ITEMS {
            let snippet = item.snippet;
            let cursor_offset = item.cursor_offset;
            list = list.child(
                div()
                    .id(item.id)
                    .h(px(32.0))
                    .px(px(8.0))
                    .rounded(px(7.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.accent))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.slash_open = false;
                        this.insert_snippet(snippet, cursor_offset, cx);
                        this.focus_active_editor(window, cx);
                    }))
                    .child(
                        div()
                            .size(px(22.0))
                            .rounded(px(5.0))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.card)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path(item.icon.path())
                                    .size(px(13.0))
                                    .text_color(p.muted_foreground),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(p.foreground)
                            .child(t(lang, item.zh, item.en)),
                    ),
            );
        }

        div()
            .id("slash-backdrop")
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.slash_open = false;
                this.focus_active_editor(window, cx);
                cx.notify();
            }))
            .child(
                div()
                    .absolute()
                    .top(px(160.0))
                    .left(px(140.0))
                    .child(list),
            )
    }
}
