use std::path::PathBuf;

use gpui_kit::component::input::Input;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::{Context, MouseButton, Window, div, prelude::*, px, svg};

use crate::assets::Icon;
use crate::i18n::t;
use crate::theme::{Appearance, with_alpha};
use crate::ui::paper_card;
use crate::ui::shell::TyporrApp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteKind {
    Commands,
    QuickOpen,
}

enum PaletteEntry {
    Command {
        label: &'static str,
        shortcut: &'static str,
        icon: Icon,
        run: Box<dyn Fn(&mut TyporrApp, &mut Window, &mut Context<TyporrApp>)>,
    },
    OpenTab {
        idx: usize,
        title: String,
    },
    DiskFile {
        path: PathBuf,
        name: String,
    },
}

impl TyporrApp {
    pub fn render_palette(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;
        let kind = self.palette_kind.unwrap_or(PaletteKind::Commands);
        let query = self.palette_input.read(cx).value().trim().to_lowercase();

        let mut entries: Vec<PaletteEntry> = Vec::new();
        match kind {
            PaletteKind::Commands => {
                let sk = |win: &'static str, mac: &'static str| -> &'static str {
                    if cfg!(target_os = "macos") { mac } else { win }
                };
                let all: Vec<PaletteEntry> = vec![
                    PaletteEntry::Command { label: t(lang, "新建文稿", "New Note"), shortcut: sk("Ctrl+N", "⌘N"), icon: Icon::SquarePen, run: Box::new(|a, w, cx| a.new_document(w, cx)) },
                    PaletteEntry::Command { label: t(lang, "打开文稿…", "Open File…"), shortcut: sk("Ctrl+O", "⌘O"), icon: Icon::FileText, run: Box::new(|a, w, cx| a.prompt_open_file(w, cx)) },
                    PaletteEntry::Command { label: t(lang, "打开文件夹…", "Open Folder…"), shortcut: "", icon: Icon::FolderOpen, run: Box::new(|a, w, cx| a.prompt_open_folder(w, cx)) },
                    PaletteEntry::Command { label: t(lang, "保存", "Save"), shortcut: sk("Ctrl+S", "⌘S"), icon: Icon::Check, run: Box::new(|a, w, cx| a.save_active(false, w, cx)) },
                    PaletteEntry::Command { label: t(lang, "导出 PDF…", "Export PDF…"), shortcut: sk("Ctrl+Shift+E", "⌘⇧E"), icon: Icon::ExternalLink, run: Box::new(|a, w, cx| a.export_pdf(w, cx)) },
                    PaletteEntry::Command { label: t(lang, "切换源码 / 默认模式", "Toggle Source / Default Mode"), shortcut: sk("Ctrl+/", "⌘/"), icon: Icon::Code, run: Box::new(|a, w, cx| a.toggle_source(w, cx)) },
                    PaletteEntry::Command { label: t(lang, "切换专注模式", "Toggle Focus Mode"), shortcut: "F8", icon: Icon::Lamp, run: Box::new(|a, w, cx| a.toggle_focus(w, cx)) },
                    PaletteEntry::Command { label: t(lang, "切换文件侧栏", "Toggle Sidebar"), shortcut: sk("Ctrl+Shift+L", "⌘⇧L"), icon: Icon::Sidebar, run: Box::new(|a, w, cx| a.toggle_sidebar(w, cx)) },
                    PaletteEntry::Command { label: t(lang, "切换大纲", "Toggle Outline"), shortcut: sk("Ctrl+Shift+1", "⌃⌘1"), icon: Icon::Indent, run: Box::new(|a, w, cx| a.toggle_outline(w, cx)) },
                    PaletteEntry::Command { label: t(lang, "主题：暖纸浅色", "Theme: Warm Paper"), shortcut: "", icon: Icon::Palette, run: Box::new(|a, w, cx| a.set_appearance(Appearance::Light, w, cx)) },
                    PaletteEntry::Command { label: t(lang, "主题：炭墨深色", "Theme: Charcoal Ink"), shortcut: "", icon: Icon::Palette, run: Box::new(|a, w, cx| a.set_appearance(Appearance::Dark, w, cx)) },
                    PaletteEntry::Command { label: t(lang, "主题：和纸・印刷", "Theme: Kami Editorial"), shortcut: "", icon: Icon::Palette, run: Box::new(|a, w, cx| a.set_appearance(Appearance::Kami, w, cx)) },
                    PaletteEntry::Command { label: t(lang, "偏好设置", "Preferences"), shortcut: sk("Ctrl+,", "⌘,"), icon: Icon::Settings, run: Box::new(|a, _, cx| { a.settings_open = true; cx.notify(); }) },
                ];
                for e in all {
                    if let PaletteEntry::Command { label, .. } = &e {
                        if query.is_empty() || label.to_lowercase().contains(&query) {
                            entries.push(e);
                        }
                    }
                }
            }
            PaletteKind::QuickOpen => {
                for (idx, tab) in self.tabs.iter().enumerate() {
                    let title = tab.display_name();
                    if query.is_empty() || title.to_lowercase().contains(&query) {
                        entries.push(PaletteEntry::OpenTab { idx, title });
                    }
                }
                for entry in &self.tree_entries {
                    if !entry.is_dir
                        && !self.tabs.iter().any(|tab| tab.path.as_ref() == Some(&entry.path))
                        && (query.is_empty() || entry.name.to_lowercase().contains(&query))
                    {
                        entries.push(PaletteEntry::DiskFile {
                            path: entry.path.clone(),
                            name: entry.name.clone(),
                        });
                    }
                }
            }
        }

        let mut list = div()
            .id("palette-list")
            .w_full()
            .max_h(px(340.0))
            .overflow_y_scroll()
            .pt(px(6.0))
            .flex()
            .flex_col()
            .gap(px(2.0));

        if entries.is_empty() {
            list = list.child(
                div()
                    .p(px(14.0))
                    .text_size(px(13.0))
                    .text_color(p.muted_foreground)
                    .child(t(lang, "没有匹配项", "No matches")),
            );
        } else {
            for (i, entry) in entries.into_iter().take(40).enumerate() {
                match entry {
                    PaletteEntry::Command { label, shortcut, icon, run } => {
                        list = list.child(
                            div()
                                .id(("pal-cmd", i))
                                .h(px(32.0))
                                .px(px(8.0))
                                .rounded(px(7.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .cursor_pointer()
                                .hover(|s| s.bg(p.accent))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.palette_kind = None;
                                    run(this, window, cx);
                                }))
                                .child(svg().path(icon.path()).size(px(15.0)).text_color(p.muted_foreground))
                                .child(div().flex_1().text_size(px(13.0)).text_color(p.foreground).child(label))
                                .when(!shortcut.is_empty(), |d| d.child(Kbd::label(shortcut))),
                        );
                    }
                    PaletteEntry::OpenTab { idx, title } => {
                        list = list.child(
                            div()
                                .id(("pal-tab", i))
                                .h(px(32.0))
                                .px(px(8.0))
                                .rounded(px(7.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .cursor_pointer()
                                .hover(|s| s.bg(p.accent))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.palette_kind = None;
                                    this.activate_tab(idx, window, cx);
                                }))
                                .child(svg().path(Icon::FileText.path()).size(px(15.0)).text_color(p.primary))
                                .child(div().flex_1().text_size(px(13.0)).text_color(p.foreground).child(title))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.muted_foreground)
                                        .child(t(lang, "已打开", "Open")),
                                ),
                        );
                    }
                    PaletteEntry::DiskFile { path, name } => {
                        let parent_hint = path
                            .parent()
                            .and_then(|d| d.file_name())
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        list = list.child(
                            div()
                                .id(("pal-file", i))
                                .h(px(32.0))
                                .px(px(8.0))
                                .rounded(px(7.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .cursor_pointer()
                                .hover(|s| s.bg(p.accent))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.palette_kind = None;
                                    this.open_file_path(path.clone(), window, cx);
                                }))
                                .child(svg().path(Icon::FileText.path()).size(px(15.0)).text_color(p.muted_foreground))
                                .child(div().flex_1().text_size(px(13.0)).text_color(p.foreground).child(name))
                                .child(div().text_size(px(11.0)).text_color(p.muted_foreground).child(parent_hint)),
                        );
                    }
                }
            }
        }

        div()
            .id("palette-backdrop")
            .absolute()
            .inset_0()
            .bg(with_alpha(gpui_kit::black(), 0.20))
            .flex()
            .justify_center()
            .pt(px(84.0))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.palette_kind = None;
                this.focus_active_editor(window, cx);
                cx.notify();
            }))
            .child(
                paper_card(p)
                    .w(px(520.0))
                    .max_h(px(420.0))
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(Input::new(&self.palette_input).cleanable(true))
                    .child(list),
            )
    }
}
