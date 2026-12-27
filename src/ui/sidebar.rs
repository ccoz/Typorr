use std::path::PathBuf;

use gpui_kit::component::Sizable;
use gpui_kit::component::input::Input;
use gpui_kit::{Context, FontWeight, MouseButton, SharedString, div, prelude::*, px, svg};

use crate::assets::Icon;
use crate::i18n::t;
use crate::theme::with_alpha;
use crate::ui::shell::TyporrApp;
use crate::ui::tool_button;

impl TyporrApp {
    pub fn render_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;
        let folder_name = self.folder.as_ref().map(|f| {
            f.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| f.to_string_lossy().to_string())
        });

        let active_id = self.active_tab().map(|t| t.id);
        let active_path = self.active_tab().and_then(|t| t.path.clone());

        let other_tabs: Vec<(usize, String, bool, bool)> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, tab)| {
                if let (Some(folder), Some(path)) = (&self.folder, &tab.path) {
                    !path.starts_with(folder)
                } else {
                    true
                }
            })
            .map(|(idx, tab)| {
                let dirty = tab.editor.read(cx).buffer.dirty();
                let is_active = Some(tab.id) == active_id;
                (idx, tab.display_name(), dirty, is_active)
            })
            .collect();

        let mut list_body = div()
            .id("sidebar-scroll")
            .flex_1()
            .w_full()
            .overflow_y_scroll()
            .px(px(8.0))
            .pt(px(4.0))
            .pb(px(56.0))
            .flex()
            .flex_col()
            .gap(px(2.0));

        // 1. Open documents / Also Open section
        if !other_tabs.is_empty() || self.folder.is_none() {
            let section_label = if self.folder.is_some() {
                t(lang, "其他已打开的", "Also Open")
            } else {
                t(lang, "已打开文稿", "Open Documents")
            };
            list_body = list_body.child(
                div()
                    .h(px(28.0))
                    .pl(px(8.0))
                    .pr(px(2.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.muted_foreground)
                            .child(section_label),
                    )
                    .child(
                        tool_button(
                            "side-new-doc",
                            Icon::Plus,
                            t(lang, "新建文稿 Ctrl+N", "New Note Ctrl+N"),
                            p,
                            false,
                            false,
                            true,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.new_document(window, cx);
                        })),
                    )
                    .when(self.folder.is_none(), |d| {
                        d.child(
                            tool_button(
                                "side-open-folder",
                                Icon::FolderOpen,
                                t(lang, "打开文件夹…", "Open Folder…"),
                                p,
                                false,
                                false,
                                true,
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.prompt_open_folder(window, cx);
                            })),
                        )
                    }),
            );

            for (tab_idx, title, dirty, is_active) in other_tabs {
                let row_group: SharedString = format!("open-doc-{tab_idx}").into();
                list_body = list_body.child(
                    div()
                        .id(("open-doc-row", tab_idx))
                        .group(row_group.clone())
                        .h(px(30.0))
                        .px(px(6.0))
                        .rounded(px(8.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .when(is_active, |d| d.bg(p.sidebar_accent))
                        .when(!is_active, |d| d.hover(|s| s.bg(with_alpha(p.sidebar_accent, 0.5))))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.activate_tab(tab_idx, window, cx);
                        }))
                        .child(
                            div()
                                .size(px(12.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(dirty, |d| {
                                    d.child(div().size(px(6.0)).rounded_full().bg(p.warning))
                                }),
                        )
                        .child(
                            svg()
                                .path(Icon::FileText.path())
                                .size(px(15.0))
                                .flex_none()
                                .text_color(p.muted_foreground),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_size(px(13.0))
                                .when(is_active, |d| d.font_weight(FontWeight::MEDIUM).text_color(p.foreground))
                                .when(!is_active, |d| d.text_color(p.sidebar_foreground))
                                .child(title),
                        )
                        .child(
                            div()
                                .id(("close-doc", tab_idx))
                                .size(px(22.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.0))
                                .opacity(0.0)
                                .group_hover(row_group, |s| s.opacity(1.0))
                                .hover(|s| s.bg(p.accent))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.close_tab(tab_idx, window, cx);
                                }))
                                .child(
                                    svg()
                                        .path(Icon::X.path())
                                        .size(px(13.0))
                                        .text_color(p.muted_foreground),
                                ),
                        ),
                );
            }
        }

        // 2. Folder Tree section
        if let Some(root_name) = folder_name {
            list_body = list_body.child(
                div()
                    .mt(px(6.0))
                    .h(px(28.0))
                    .pl(px(6.0))
                    .pr(px(2.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        svg()
                            .path(Icon::FolderOpen.path())
                            .size(px(15.0))
                            .flex_none()
                            .text_color(p.folder),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.foreground)
                            .child(root_name),
                    )
                    .child(
                        tool_button(
                            "tree-new-file",
                            Icon::Plus,
                            t(lang, "在文件夹中新建文稿", "New Note in Folder"),
                            p,
                            false,
                            false,
                            true,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.start_new_file_in_folder(window, cx);
                        })),
                    )
                    .child(
                        tool_button(
                            "tree-change-folder",
                            Icon::FolderInput,
                            t(lang, "切换文件夹…", "Open Another Folder…"),
                            p,
                            false,
                            false,
                            true,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.prompt_open_folder(window, cx);
                        })),
                    ),
            );

            if self.creating_file {
                list_body = list_body.child(
                    div()
                        .h(px(30.0))
                        .px(px(6.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            svg()
                                .path(Icon::FileText.path())
                                .size(px(15.0))
                                .flex_none()
                                .text_color(p.muted_foreground),
                        )
                        .child(div().flex_1().child(Input::new(&self.new_file_input).xsmall())),
                );
            }

            let tree_snapshot = self.tree_entries.clone();
            for (idx, entry) in tree_snapshot.into_iter().enumerate() {
                let indent = (entry.depth as f32) * 14.0 + 6.0;
                let is_active = !entry.is_dir && active_path.as_ref() == Some(&entry.path);
                let is_dirty = !entry.is_dir
                    && self
                        .tabs
                        .iter()
                        .any(|tab| tab.path.as_ref() == Some(&entry.path) && tab.editor.read(cx).buffer.dirty());
                let entry_path: PathBuf = entry.path.clone();
                let is_dir = entry.is_dir;
                let expanded = entry.expanded;

                list_body = list_body.child(
                    div()
                        .id(("tree-row", idx))
                        .h(px(30.0))
                        .pl(px(indent))
                        .pr(px(8.0))
                        .rounded(px(8.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .when(is_active, |d| d.bg(p.sidebar_accent))
                        .when(!is_active, |d| d.hover(|s| s.bg(with_alpha(p.sidebar_accent, 0.5))))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if is_dir {
                                this.toggle_dir_expanded(entry_path.clone(), cx);
                            } else {
                                this.open_file_path(entry_path.clone(), window, cx);
                            }
                        }))
                        .child(
                            div()
                                .size(px(12.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(is_dir, |d| {
                                    d.child(
                                        svg()
                                            .path(Icon::ChevronRight.path())
                                            .size(px(11.0))
                                            .text_color(if expanded { p.foreground } else { p.muted_foreground }),
                                    )
                                })
                                .when(!is_dir && is_dirty, |d| {
                                    d.child(div().size(px(6.0)).rounded_full().bg(p.warning))
                                }),
                        )
                        .child(
                            svg()
                                .path(if is_dir {
                                    if expanded { Icon::FolderOpen.path() } else { Icon::Folder.path() }
                                } else {
                                    Icon::FileText.path()
                                })
                                .size(px(15.0))
                                .flex_none()
                                .text_color(if is_dir { p.folder } else { p.muted_foreground }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_size(px(13.0))
                                .when(is_active, |d| d.font_weight(FontWeight::MEDIUM).text_color(p.foreground))
                                .when(!is_active, |d| d.text_color(p.sidebar_foreground))
                                .child(entry.name),
                        ),
                );
            }
        }

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.background)
            .child(list_body)
    }
}
