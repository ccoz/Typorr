use gpui_kit::component::Sizable;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::{AnyElement, Context, MouseButton, Window, div, prelude::*, px, svg};

use crate::assets::Icon;
use crate::editor::markdown_editor::EditorViewMode;
use crate::i18n::t;
use crate::theme::Palette;
use crate::ui::shell::TyporrApp;
use crate::ui::{hairline_h, paper_card};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuGroup {
    File,
    Edit,
    Paragraph,
    Format,
    View,
}

impl MenuGroup {
    fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::File,
            1 => Self::Edit,
            2 => Self::Paragraph,
            3 => Self::Format,
            _ => Self::View,
        }
    }

    fn to_index(self) -> usize {
        match self {
            Self::File => 0,
            Self::Edit => 1,
            Self::Paragraph => 2,
            Self::Format => 3,
            Self::View => 4,
        }
    }
}

type MenuAction = Box<dyn Fn(&mut TyporrApp, &mut Window, &mut Context<TyporrApp>)>;

fn make_menu_row(
    id: &'static str,
    label: &'static str,
    shortcut: &'static str,
    checked: Option<bool>,
    p: Palette,
    action: MenuAction,
    cx: &mut Context<TyporrApp>,
) -> AnyElement {
    div()
        .id(id)
        .h(px(28.0))
        .px(px(8.0))
        .rounded(px(7.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(|s| s.bg(p.accent))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.menu_open = false;
            action(this, window, cx);
        }))
        .child(
            div().size(px(15.0)).flex().items_center().justify_center().when(
                checked == Some(true),
                |d| {
                    d.child(
                        svg()
                            .path(Icon::Check.path())
                            .size(px(14.0))
                            .text_color(p.foreground),
                    )
                },
            ),
        )
        .child(
            div()
                .flex_1()
                .text_size(px(13.0))
                .text_color(p.foreground)
                .child(label),
        )
        .when(!shortcut.is_empty(), |d| d.child(Kbd::label(shortcut)))
        .into_any_element()
}

fn make_sep(p: Palette) -> AnyElement {
    div().px(px(8.0)).py(px(4.0)).child(hairline_h(p.border)).into_any_element()
}

impl TyporrApp {
    pub fn render_paper_menu(&mut self, _window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;
        let group = self.menu_group;

        // GPUI Kit 1.1 segmented TabBar for Paper Menu groups (`文件 / 编辑 / 段落 / 格式 / 视图`)
        let tab_bar = div().w_full().p(px(6.0)).border_b_1().border_color(p.border).child(
            TabBar::new("paper-menu-tabs")
                .segmented()
                .xsmall()
                .selected_index(group.to_index())
                .on_click(cx.listener(|this, idx: &usize, _, cx| {
                    this.menu_group = MenuGroup::from_index(*idx);
                    cx.notify();
                }))
                .child(Tab::new().label(t(lang, "文件", "File")))
                .child(Tab::new().label(t(lang, "编辑", "Edit")))
                .child(Tab::new().label(t(lang, "段落", "Paragraph")))
                .child(Tab::new().label(t(lang, "格式", "Format")))
                .child(Tab::new().label(t(lang, "视图", "View"))),
        );

        let is_source = self.is_source(cx);
        let show_files = self.prefs.show_files;
        let show_outline = self.prefs.show_outline;
        let is_focus = self.prefs.focus;
        let sk = |win: &'static str, mac: &'static str| -> &'static str {
            if cfg!(target_os = "macos") { mac } else { win }
        };

        let row_items: Vec<AnyElement> = match group {
            MenuGroup::File => vec![
                make_menu_row("m-new", t(lang, "新建文稿", "New Note"), sk("Ctrl+N", "⌘N"), None, p, Box::new(|app, w, cx| app.new_document(w, cx)), cx),
                make_menu_row("m-open-file", t(lang, "打开文稿…", "Open File…"), sk("Ctrl+O", "⌘O"), None, p, Box::new(|app, w, cx| app.prompt_open_file(w, cx)), cx),
                make_menu_row("m-open-folder", t(lang, "打开文件夹…", "Open Folder…"), "", None, p, Box::new(|app, w, cx| app.prompt_open_folder(w, cx)), cx),
                make_menu_row("m-quick-open", t(lang, "快速打开…", "Quick Open…"), sk("Ctrl+P", "⌘P"), None, p, Box::new(|app, w, cx| app.open_quick_open(w, cx)), cx),
                make_sep(p),
                make_menu_row("m-save", t(lang, "保存", "Save"), sk("Ctrl+S", "⌘S"), None, p, Box::new(|app, w, cx| app.save_active(false, w, cx)), cx),
                make_menu_row("m-save-as", t(lang, "另存为…", "Save As…"), sk("Ctrl+Shift+S", "⌘⇧S"), None, p, Box::new(|app, w, cx| app.save_active(true, w, cx)), cx),
                make_menu_row("m-export-pdf", t(lang, "导出 PDF…", "Export PDF…"), sk("Ctrl+Shift+E", "⌘⇧E"), None, p, Box::new(|app, w, cx| app.export_pdf(w, cx)), cx),
                make_sep(p),
                make_menu_row("m-close", t(lang, "关闭文稿", "Close Document"), sk("Ctrl+W", "⌘W"), None, p, Box::new(|app, w, cx| {
                    let idx = app.active_tab;
                    app.close_tab(idx, w, cx);
                }), cx),
                make_menu_row("m-prefs", t(lang, "偏好设置…", "Preferences…"), sk("Ctrl+,", "⌘,"), None, p, Box::new(|app, _, cx| {
                    app.settings_open = true;
                    cx.notify();
                }), cx),
            ],
            MenuGroup::Edit => vec![
                make_menu_row("m-undo", t(lang, "撤销", "Undo"), sk("Ctrl+Z", "⌘Z"), None, p, Box::new(|app, _, cx| {
                    if let Some(tab) = app.active_tab().cloned() {
                        tab.editor.update(cx, |ed, cx| { ed.buffer.undo(); cx.notify(); });
                    }
                }), cx),
                make_menu_row("m-redo", t(lang, "重做", "Redo"), sk("Ctrl+Y", "⌘⇧Z"), None, p, Box::new(|app, _, cx| {
                    if let Some(tab) = app.active_tab().cloned() {
                        tab.editor.update(cx, |ed, cx| { ed.buffer.redo(); cx.notify(); });
                    }
                }), cx),
                make_sep(p),
                make_menu_row("m-find", t(lang, "查找…", "Find…"), sk("Ctrl+F", "⌘F"), None, p, Box::new(|app, w, cx| app.open_find(false, w, cx)), cx),
                make_menu_row("m-replace", t(lang, "查找与替换…", "Find & Replace…"), sk("Ctrl+H", "⌘⌥F"), None, p, Box::new(|app, w, cx| app.open_find(true, w, cx)), cx),
            ],
            MenuGroup::Paragraph => vec![
                make_menu_row("m-h1", t(lang, "标题 1", "Heading 1"), sk("Ctrl+1", "⌘1"), None, p, Box::new(|app, _, cx| app.editor_heading(1, cx)), cx),
                make_menu_row("m-h2", t(lang, "标题 2", "Heading 2"), sk("Ctrl+2", "⌘2"), None, p, Box::new(|app, _, cx| app.editor_heading(2, cx)), cx),
                make_menu_row("m-h3", t(lang, "标题 3", "Heading 3"), sk("Ctrl+3", "⌘3"), None, p, Box::new(|app, _, cx| app.editor_heading(3, cx)), cx),
                make_menu_row("m-h4", t(lang, "标题 4", "Heading 4"), sk("Ctrl+4", "⌘4"), None, p, Box::new(|app, _, cx| app.editor_heading(4, cx)), cx),
                make_menu_row("m-p", t(lang, "正文段落", "Paragraph"), sk("Ctrl+0", "⌘0"), None, p, Box::new(|app, _, cx| app.editor_heading(0, cx)), cx),
                make_sep(p),
                make_menu_row("m-quote", t(lang, "引用", "Blockquote"), sk("Ctrl+Shift+Q", "⌘⌥Q"), None, p, Box::new(|app, _, cx| app.editor_prefix("> ", cx)), cx),
                make_menu_row("m-ol", t(lang, "有序列表", "Ordered List"), sk("Ctrl+Shift+[", "⌘⌥O"), None, p, Box::new(|app, _, cx| app.editor_prefix("1. ", cx)), cx),
                make_menu_row("m-ul", t(lang, "无序列表", "Bullet List"), sk("Ctrl+Shift+]", "⌘⌥U"), None, p, Box::new(|app, _, cx| app.editor_prefix("- ", cx)), cx),
                make_menu_row("m-task", t(lang, "任务列表", "Task List"), sk("Ctrl+Shift+9", "⌘⌥X"), None, p, Box::new(|app, _, cx| app.editor_prefix("- [ ] ", cx)), cx),
                make_sep(p),
                make_menu_row("m-codeblock", t(lang, "插入代码块", "Insert Code Block"), sk("Ctrl+Shift+K", "⌘⌥C"), None, p, Box::new(|app, _, cx| app.insert_snippet("```\n\n```", 4, cx)), cx),
                make_menu_row("m-math", t(lang, "插入公式块", "Insert Math Block"), sk("Ctrl+Shift+M", "⌘⌥B"), None, p, Box::new(|app, _, cx| app.insert_snippet("$$\n\n$$", 3, cx)), cx),
                make_menu_row("m-table", t(lang, "插入表格", "Insert Table"), sk("Ctrl+T", "⌘⌥T"), None, p, Box::new(|app, _, cx| app.insert_snippet("| 列 1 | 列 2 | 列 3 |\n|:---|:---:|---:|\n| 内容 | 内容 | 内容 |", 2, cx)), cx),
                make_menu_row("m-toc", t(lang, "插入目录 [TOC]", "Insert [TOC]"), sk("Ctrl+Alt+T", "⌘⌥I"), None, p, Box::new(|app, _, cx| app.insert_snippet("[TOC]", 5, cx)), cx),
            ],
            MenuGroup::Format => vec![
                make_menu_row("m-bold", t(lang, "加粗", "Bold"), sk("Ctrl+B", "⌘B"), None, p, Box::new(|app, _, cx| app.editor_inline("**", "**", cx)), cx),
                make_menu_row("m-italic", t(lang, "斜体", "Italic"), sk("Ctrl+I", "⌘I"), None, p, Box::new(|app, _, cx| app.editor_inline("*", "*", cx)), cx),
                make_menu_row("m-underline", t(lang, "下划线", "Underline"), sk("Ctrl+U", "⌘U"), None, p, Box::new(|app, _, cx| app.editor_inline("<u>", "</u>", cx)), cx),
                make_menu_row("m-strike", t(lang, "删除线", "Strikethrough"), sk("Alt+Shift+5", "⌘⇧X"), None, p, Box::new(|app, _, cx| app.editor_inline("~~", "~~", cx)), cx),
                make_menu_row("m-highlight", t(lang, "高亮", "Highlight"), sk("Ctrl+Shift+H", "⌘⇧H"), None, p, Box::new(|app, _, cx| app.editor_inline("==", "==", cx)), cx),
                make_menu_row("m-code", t(lang, "行内代码", "Inline Code"), sk("Ctrl+Shift+`", "⌘⇧`"), None, p, Box::new(|app, _, cx| app.editor_inline("`", "`", cx)), cx),
                make_sep(p),
                make_menu_row("m-link", t(lang, "插入链接", "Insert Link"), sk("Ctrl+K", "⌘K"), None, p, Box::new(|app, _, cx| {
                    if let Some(tab) = app.active_tab().cloned() {
                        tab.editor.update(cx, |ed, cx| ed.apply_link(cx));
                    }
                }), cx),
                make_menu_row("m-image", t(lang, "插入图片", "Insert Image"), sk("Ctrl+Shift+I", "⌃⌘I"), None, p, Box::new(|app, _, cx| {
                    if let Some(tab) = app.active_tab().cloned() {
                        tab.editor.update(cx, |ed, cx| ed.apply_image(cx));
                    }
                }), cx),
            ],
            MenuGroup::View => vec![
                make_menu_row("m-cmd", t(lang, "命令面板…", "Command Palette…"), sk("Ctrl+Shift+P", "⌘⇧P"), None, p, Box::new(|app, w, cx| app.open_command_palette(w, cx)), cx),
                make_menu_row("m-side", t(lang, "文件侧栏", "File Sidebar"), sk("Ctrl+Shift+L", "⌘⇧L"), Some(show_files), p, Box::new(|app, w, cx| app.toggle_sidebar(w, cx)), cx),
                make_menu_row("m-out", t(lang, "大纲", "Outline"), sk("Ctrl+Shift+1", "⌃⌘1"), Some(show_outline), p, Box::new(|app, w, cx| app.toggle_outline(w, cx)), cx),
                make_sep(p),
                make_menu_row("m-src", t(lang, "源码模式", "Source Mode"), sk("Ctrl+/", "⌘/"), Some(is_source), p, Box::new(|app, w, cx| app.toggle_source(w, cx)), cx),
                make_menu_row("m-focus", t(lang, "专注模式", "Focus Mode"), "F8", Some(is_focus), p, Box::new(|app, w, cx| app.toggle_focus(w, cx)), cx),
                make_sep(p),
                make_menu_row("m-zoom-in", t(lang, "放大字号", "Increase Font Size"), sk("Ctrl+Shift+=", "⌘="), None, p, Box::new(|app, w, cx| app.adjust_active_font_size(1.0, w, cx)), cx),
                make_menu_row("m-zoom-out", t(lang, "缩小字号", "Decrease Font Size"), sk("Ctrl+Shift+-", "⌘-"), None, p, Box::new(|app, w, cx| app.adjust_active_font_size(-1.0, w, cx)), cx),
                make_menu_row("m-zoom-reset", t(lang, "重置字号", "Reset Font Size"), sk("Ctrl+Shift+0", "⌘⇧0"), None, p, Box::new(|app, w, cx| app.reset_active_font_size(w, cx)), cx),
            ],
        };

        div()
            .id("paper-menu-backdrop")
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.menu_open = false;
                cx.notify();
            }))
            .child(
                paper_card(p)
                    .absolute()
                    .top(px(42.0))
                    .left(px(8.0))
                    .w(px(336.0))
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(tab_bar)
                    .child(
                        div()
                            .w_full()
                            .p(px(6.0))
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .children(row_items),
                    ),
            )
    }

    pub fn is_source(&self, cx: &Context<Self>) -> bool {
        self.active_tab()
            .map(|tab| tab.editor.read(cx).mode == EditorViewMode::Source)
            .unwrap_or(false)
    }
}
