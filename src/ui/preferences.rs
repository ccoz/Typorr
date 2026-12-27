use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::{Context, FontWeight, Window, div, img, prelude::*, px, svg};

use crate::assets::Icon;
use crate::i18n::t;
use crate::prefs::{FontPreset, Language, Preferences, RefreshRate, ReturnBehavior};
use crate::theme::{Appearance, Palette, with_alpha};
use crate::ui::chrome::{TITLEBAR_HEIGHT, drag_spacer, platform_window_controls};
use crate::ui::hairline_h;
use crate::ui::shell::TyporrApp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrefsSection {
    General,
    Appearance,
    Shortcuts,
    About,
}

impl TyporrApp {
    /// Full-window Preferences overlay built with GPUI Kit 1.1 components
    /// (`TabBar::segmented`, spring-animated `Switch`, `Kbd` keycaps, `Button`).
    pub fn render_preferences(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;
        let sec = self.prefs_section;

        let nav_items = [
            (PrefsSection::General, Icon::Sliders, t(lang, "通用", "General")),
            (PrefsSection::Appearance, Icon::Palette, t(lang, "外观", "Appearance")),
            (PrefsSection::Shortcuts, Icon::Keyboard, t(lang, "快捷键", "Shortcuts")),
            (PrefsSection::About, Icon::Info, t(lang, "关于", "About")),
        ];

        let left_pad = if cfg!(target_os = "macos") { 76.0 } else { 12.0 };
        let mut left_nav = div()
            .w(px(220.0))
            .h_full()
            .flex_none()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.rail_border())
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .h(px(TITLEBAR_HEIGHT))
                    .flex()
                    .flex_row()
                    .items_center()
                    .pl(px(left_pad))
                    .child(
                        div()
                            .id("prefs-back")
                            .h(px(28.0))
                            .px(px(8.0))
                            .rounded(px(7.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(p.sidebar_accent))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.settings_open = false;
                                this.focus_active_editor(window, cx);
                                cx.notify();
                            }))
                            .child(svg().path(Icon::ArrowLeft.path()).size(px(14.0)).text_color(p.muted_foreground))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(p.sidebar_foreground)
                                    .child(t(lang, "返回写作", "Back to Writing")),
                            ),
                    )
                    .child(drag_spacer()),
            );

        let mut nav_list = div().p(px(10.0)).flex().flex_col().gap(px(3.0));
        for (s, icon, label) in nav_items {
            let active = s == sec;
            nav_list = nav_list.child(
                div()
                    .id(("prefs-nav", s as usize))
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(9.0))
                    .cursor_pointer()
                    .when(active, |d| d.bg(p.sidebar_accent))
                    .when(!active, |d| d.hover(|st| st.bg(with_alpha(p.sidebar_accent, 0.55))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.prefs_section = s;
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path(icon.path())
                            .size(px(15.0))
                            .text_color(if active { p.foreground } else { p.muted_foreground }),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .when(active, |d| d.font_weight(FontWeight::MEDIUM).text_color(p.foreground))
                            .when(!active, |d| d.text_color(p.sidebar_foreground))
                            .child(label),
                    ),
            );
        }
        left_nav = left_nav.child(nav_list);

        let body_content = match sec {
            PrefsSection::Appearance => self.render_prefs_appearance(window, cx).into_any_element(),
            PrefsSection::General => self.render_prefs_general(cx).into_any_element(),
            PrefsSection::Shortcuts => self.render_prefs_shortcuts(cx).into_any_element(),
            PrefsSection::About => self.render_prefs_about(cx).into_any_element(),
        };

        div()
            .id("prefs-overlay")
            .absolute()
            .inset_0()
            .bg(p.background)
            .flex()
            .flex_row()
            .child(left_nav)
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .h(px(TITLEBAR_HEIGHT))
                            .flex()
                            .flex_row()
                            .items_center()
                            .child(drag_spacer())
                            .child(platform_window_controls(window, cx)),
                    )
                    .child(
                        div()
                            .id("prefs-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .px(px(56.0))
                            .pt(px(14.0))
                            .pb(px(56.0))
                            .child(div().max_w(px(640.0)).child(body_content)),
                    ),
            )
    }

    fn render_prefs_appearance(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;

        let themes = [
            (Appearance::Light, t(lang, "暖纸浅色", "Warm Paper"), Palette::warm_paper()),
            (Appearance::Dark, t(lang, "炭墨深色", "Charcoal Ink"), Palette::charcoal_ink()),
            (Appearance::Kami, t(lang, "和纸・印刷", "Kami Editorial"), Palette::kami_editorial()),
        ];

        let mut gallery = div().flex().flex_row().gap(px(16.0));
        for (app_mode, label, sw) in themes {
            let selected = self.prefs.appearance == app_mode;
            gallery = gallery.child(
                div()
                    .id(("swatch", app_mode as usize))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_appearance(app_mode, window, cx);
                    }))
                    .child(
                        div()
                            .w(px(148.0))
                            .h(px(92.0))
                            .p(px(12.0))
                            .rounded(px(9.0))
                            .bg(sw.background)
                            .border_2()
                            .border_color(if selected { p.foreground } else { sw.border })
                            .flex()
                            .flex_col()
                            .gap(px(7.0))
                            .child(div().w(px(62.0)).h(px(7.0)).rounded(px(3.0)).bg(sw.foreground))
                            .child(div().w_full().h(px(1.0)).bg(sw.heading_rule()))
                            .child(div().w(px(110.0)).h(px(4.5)).rounded(px(2.0)).bg(with_alpha(sw.foreground, 0.35)))
                            .child(div().w(px(92.0)).h(px(4.5)).rounded(px(2.0)).bg(with_alpha(sw.foreground, 0.35)))
                            .child(
                                div()
                                    .mt(px(2.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(div().w(px(2.5)).h(px(14.0)).rounded(px(1.0)).bg(sw.primary))
                                    .child(div().flex_1().h(px(14.0)).rounded(px(3.0)).bg(sw.muted)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .when(selected, |d| d.font_weight(FontWeight::MEDIUM).text_color(p.foreground))
                            .when(!selected, |d| d.text_color(p.muted_foreground))
                            .child(label),
                    ),
            );
        }

        let width_idx = if self.prefs.follow_window {
            0
        } else if (self.prefs.text_width - Preferences::TEXT_NARROW).abs() < 40.0 {
            1
        } else {
            2
        };

        let lh_idx = if self.prefs.line_height < 1.58 {
            0
        } else if self.prefs.line_height > 1.82 {
            2
        } else {
            1
        };

        let fp_idx = match self.prefs.font_preset {
            FontPreset::Sans => 0,
            FontPreset::Serif => 1,
            FontPreset::System => 2,
        };

        let f = self.prefs.font_size;
        let src_f = self.prefs.source_font_size;
        let fps_idx = self.prefs.refresh_rate.index();
        let display_hz = window
            .refresh_interval(cx)
            .and_then(RefreshRate::display_hz);
        let fps_hint = match (lang, display_hz) {
            (Language::Zh, Some(hz)) => format!(
                "当前显示器：{hz} Hz · 默认 60 FPS 兼顾省电，高刷屏可切换 90 / 120 / 144 或原生挡位。"
            ),
            (Language::En, Some(hz)) => format!(
                "Display: {hz} Hz · Default 60 FPS balances efficiency; choose 90 / 120 / 144 or Native on high-refresh displays."
            ),
            (Language::Zh, None) => {
                "默认 60 FPS 兼顾流畅与低占用；高刷新率显示器可切换至 90 / 120 / 144 或原生挡位。".to_string()
            }
            (Language::En, None) => {
                "Default 60 FPS balances smoothness and low usage; choose 90 / 120 / 144 or Native on high-refresh displays.".to_string()
            }
        };

        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(
                div()
                    .text_size(px(22.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.foreground)
                    .child(t(lang, "外观", "Appearance")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(section_title(t(lang, "主题", "Theme"), p))
                    .child(gallery),
            )
            .child(hairline_h(p.border))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(section_title(t(lang, "显示与性能", "Display & Performance"), p))
                    .child(
                        setting_row(t(lang, "刷新率 (FPS)", "Frame Rate (FPS)"), p).child(
                            TabBar::new("pref-fps-tabs")
                                .segmented()
                                .xsmall()
                                .selected_index(fps_idx)
                                .on_click(cx.listener(|this, idx: &usize, window, cx| {
                                    this.prefs.refresh_rate = RefreshRate::from_index(*idx);
                                    this.apply_prefs_change(Some(window), cx);
                                }))
                                .child(Tab::new().label("60"))
                                .child(Tab::new().label("90"))
                                .child(Tab::new().label("120"))
                                .child(Tab::new().label("144"))
                                .child(Tab::new().label(t(lang, "原生", "Native"))),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.muted_foreground)
                            .child(fps_hint),
                    ),
            )
            .child(hairline_h(p.border))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(section_title(t(lang, "排版", "Typography"), p))
                    // Font size stepper (Default Mode)
                    .child(
                        setting_row(t(lang, "正文字号", "Body Font Size"), p).child(
                            div()
                                .h(px(30.0))
                                .px(px(4.0))
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(p.border)
                                .bg(p.card)
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    Button::new("font-dec")
                                        .ghost()
                                        .xsmall()
                                        .label("−")
                                        .on_click(cx.listener(|this, _, window, cx| this.adjust_font_size(-1.0, window, cx))),
                                )
                                .child(
                                    div()
                                        .min_w(px(44.0))
                                        .text_center()
                                        .text_size(px(13.0))
                                        .text_color(p.foreground)
                                        .child(format!("{} pt", f.round() as i32)),
                                )
                                .child(
                                    Button::new("font-inc")
                                        .ghost()
                                        .xsmall()
                                        .label("+")
                                        .on_click(cx.listener(|this, _, window, cx| this.adjust_font_size(1.0, window, cx))),
                                ),
                        ),
                    )
                    // Source Mode font size stepper (defaults to 16 pt)
                    .child(
                        setting_row(t(lang, "源码模式字号", "Source Font Size"), p).child(
                            div()
                                .h(px(30.0))
                                .px(px(4.0))
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(p.border)
                                .bg(p.card)
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    Button::new("src-font-dec")
                                        .ghost()
                                        .xsmall()
                                        .label("−")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.adjust_source_font_size(-1.0, window, cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .min_w(px(44.0))
                                        .text_center()
                                        .text_size(px(13.0))
                                        .text_color(p.foreground)
                                        .child(format!("{} pt", src_f.round() as i32)),
                                )
                                .child(
                                    Button::new("src-font-inc")
                                        .ghost()
                                        .xsmall()
                                        .label("+")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.adjust_source_font_size(1.0, window, cx);
                                        })),
                                ),
                        ),
                    )
                    // Text width via GPUI Kit 1.1 segmented TabBar
                    .child(
                        setting_row(t(lang, "正文宽度", "Page Width"), p).child(
                            TabBar::new("pref-width-tabs")
                                .segmented()
                                .xsmall()
                                .selected_index(width_idx)
                                .on_click(cx.listener(|this, idx: &usize, window, cx| {
                                    match *idx {
                                        0 => this.prefs.follow_window = true,
                                        1 => { this.prefs.follow_window = false; this.prefs.text_width = Preferences::TEXT_NARROW; }
                                        _ => { this.prefs.follow_window = false; this.prefs.text_width = Preferences::TEXT_STANDARD; }
                                    }
                                    this.apply_prefs_change(Some(window), cx);
                                }))
                                .child(Tab::new().label(t(lang, "跟随窗口", "Auto")))
                                .child(Tab::new().label(t(lang, "窄", "Narrow")))
                                .child(Tab::new().label(t(lang, "标准", "Standard"))),
                        ),
                    )
                    // Line height via GPUI Kit 1.1 segmented TabBar
                    .child(
                        setting_row(t(lang, "行高", "Line Height"), p).child(
                            TabBar::new("pref-lh-tabs")
                                .segmented()
                                .xsmall()
                                .selected_index(lh_idx)
                                .on_click(cx.listener(|this, idx: &usize, window, cx| {
                                    this.prefs.line_height = match *idx {
                                        0 => 1.50,
                                        2 => 1.95,
                                        _ => 1.72,
                                    };
                                    this.apply_prefs_change(Some(window), cx);
                                }))
                                .child(Tab::new().label(t(lang, "紧凑", "Compact")))
                                .child(Tab::new().label(t(lang, "标准", "Standard")))
                                .child(Tab::new().label(t(lang, "宽松", "Relaxed"))),
                        ),
                    ),
            )
            .child(hairline_h(p.border))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(section_title(t(lang, "字体", "Fonts"), p))
                    .child(
                        setting_row(t(lang, "正文", "Body"), p).child(
                            TabBar::new("pref-font-tabs")
                                .segmented()
                                .xsmall()
                                .selected_index(fp_idx)
                                .on_click(cx.listener(|this, idx: &usize, window, cx| {
                                    this.prefs.font_preset = match *idx {
                                        1 => FontPreset::Serif,
                                        2 => FontPreset::System,
                                        _ => FontPreset::Sans,
                                    };
                                    this.apply_prefs_change(Some(window), cx);
                                }))
                                .child(Tab::new().label(t(lang, "无衬线", "Sans")))
                                .child(Tab::new().label(t(lang, "衬线", "Serif")))
                                .child(Tab::new().label(t(lang, "系统", "System"))),
                        ),
                    )
                    .child(
                        div()
                            .w_full()
                            .px(px(16.0))
                            .py(px(12.0))
                            .rounded(px(8.0))
                            .bg(p.muted)
                            .border_1()
                            .border_color(p.border)
                            .font_family(self.prefs.body_font_family())
                            .text_size(px(f))
                            .text_color(p.foreground)
                            .child("文字落在纸面上，清晰从容。Markdown 中英混排 0123456789"),
                    )
                    .child(
                        div()
                            .w_full()
                            .px(px(16.0))
                            .py(px(10.0))
                            .rounded(px(8.0))
                            .bg(p.muted)
                            .border_1()
                            .border_color(p.border)
                            .font_family(self.prefs.mono_font_family())
                            .text_size(px(src_f))
                            .text_color(p.foreground)
                            .child("const check = (n: number) => n !== 0 ? \"1lI\" : \"0O\" // {} []"),
                    ),
            )
    }

    fn render_prefs_general(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(
                div()
                    .text_size(px(22.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.foreground)
                    .child(t(lang, "通用", "General")),
            )
            .child(
                setting_row(t(lang, "界面语言", "Interface Language"), p).child(
                    TabBar::new("pref-lang-tabs")
                        .segmented()
                        .xsmall()
                        .selected_index(if self.prefs.language == Language::Zh { 0 } else { 1 })
                        .on_click(cx.listener(|this, idx: &usize, window, cx| {
                            this.prefs.language = if *idx == 0 { Language::Zh } else { Language::En };
                            this.apply_prefs_change(Some(window), cx);
                        }))
                        .child(Tab::new().label("简体中文"))
                        .child(Tab::new().label("English")),
                ),
            )
            .child(hairline_h(p.border))
            // Spring-animated GPUI Kit 1.1 Switch components
            .child(
                setting_row(t(lang, "自动保存已关联磁盘的文稿", "Auto-save files linked to disk"), p).child(
                    Switch::new("pref-autosave")
                        .checked(self.prefs.auto_save)
                        .on_click(cx.listener(|this, checked: &bool, window, cx| {
                            this.prefs.auto_save = *checked;
                            this.apply_prefs_change(Some(window), cx);
                        })),
                ),
            )
            .child(
                setting_row(t(lang, "侧栏显示所有文件（不仅限 Markdown）", "Show all files in sidebar"), p).child(
                    Switch::new("pref-all-files")
                        .checked(self.prefs.show_all_files)
                        .on_click(cx.listener(|this, checked: &bool, window, cx| {
                            this.prefs.show_all_files = *checked;
                            this.refresh_tree();
                            this.apply_prefs_change(Some(window), cx);
                        })),
                ),
            )
            .child(hairline_h(p.border))
            .child(
                setting_row(t(lang, "回车键行为", "Return Key"), p).child(
                    TabBar::new("pref-ret-tabs")
                        .segmented()
                        .xsmall()
                        .selected_index(if self.prefs.return_behavior == ReturnBehavior::Paragraph { 0 } else { 1 })
                        .on_click(cx.listener(|this, idx: &usize, window, cx| {
                            this.prefs.return_behavior = if *idx == 0 {
                                ReturnBehavior::Paragraph
                            } else {
                                ReturnBehavior::Line
                            };
                            this.apply_prefs_change(Some(window), cx);
                        }))
                        .child(Tab::new().label(t(lang, "另起一段", "New Paragraph")))
                        .child(Tab::new().label(t(lang, "仅换一行", "Line Break"))),
                ),
            )
    }

    fn render_prefs_shortcuts(&mut self, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;
        let sk = |win: &'static str, mac: &'static str| -> &'static str {
            if cfg!(target_os = "macos") { mac } else { win }
        };

        let rows = [
            (t(lang, "新建 / 打开 / 保存 / 另存为", "New / Open / Save / Save As"), sk("Ctrl+N / O / S / Shift+S", "⌘N / O / S / ⇧S")),
            (t(lang, "导出 PDF", "Export PDF"), sk("Ctrl+Shift+E", "⌘⇧E")),
            (t(lang, "快速打开 / 命令面板", "Quick Open / Command Palette"), sk("Ctrl+P / Ctrl+Shift+P", "⌘P / ⌘⇧P")),
            (t(lang, "查找 / 查找与替换", "Find / Replace"), sk("Ctrl+F / Ctrl+H", "⌘F / ⌘⌥F")),
            (t(lang, "切换源码 / 默认模式", "Toggle Source / Default Mode"), sk("Ctrl+/", "⌘/")),
            (t(lang, "专注模式", "Focus Mode"), "F8"),
            (t(lang, "文件侧栏 / 大纲", "Sidebar / Outline"), sk("Ctrl+Shift+L / Ctrl+Shift+1", "⌘⇧L / ⌃⌘1")),
            (t(lang, "标题 1–6 / 正文段落", "Heading 1–6 / Paragraph"), sk("Ctrl+1..6 / Ctrl+0", "⌘1..6 / ⌘0")),
            (t(lang, "引用", "Blockquote"), sk("Ctrl+Shift+Q", "⌘⌥Q")),
            (t(lang, "有序列表 / 无序列表 / 任务列表", "Ordered / Bullet / Task List"), sk("Ctrl+Shift+[ / ] / 9", "⌘⌥O / U / X")),
            (t(lang, "插入代码块 / 插入公式块", "Insert Code / Math Block"), sk("Ctrl+Shift+K / Ctrl+Shift+M", "⌘⌥C / ⌘⌥B")),
            (t(lang, "插入表格 / 插入目录 [TOC]", "Insert Table / [TOC]"), sk("Ctrl+T / Ctrl+Alt+T", "⌘⌥T / ⌘⌥I")),
            (t(lang, "加粗 / 斜体 / 下划线", "Bold / Italic / Underline"), sk("Ctrl+B / I / U", "⌘B / I / U")),
            (t(lang, "行内代码 / 高亮 / 删除线", "Inline Code / Highlight / Strike"), sk("Ctrl+Shift+` / Shift+H / Alt+Shift+5", "⌘⇧` / ⌘⇧H / ⌘⇧X")),
            (t(lang, "插入链接 / 插入图片", "Insert Link / Image"), sk("Ctrl+K / Ctrl+Shift+I", "⌘K / ⌃⌘I")),
            (t(lang, "放大 / 缩小 / 重置字号", "Zoom In / Out / Reset"), sk("Ctrl+Shift+= / - / 0", "⌘= / ⌘- / ⌘⇧0")),
            (t(lang, "偏好设置", "Preferences"), sk("Ctrl+,", "⌘,")),
        ];

        let mut table = div().flex().flex_col().gap(px(2.0));
        for (name, keys) in rows {
            table = table.child(
                div()
                    .h(px(34.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(with_alpha(p.border, 0.5))
                    .child(div().text_size(px(13.0)).text_color(p.foreground).child(name))
                    .child(Kbd::label(keys)),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(
                div()
                    .text_size(px(22.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.foreground)
                    .child(t(lang, "快捷键", "Shortcuts")),
            )
            .child(table)
    }

    fn render_prefs_about(&mut self, _cx: &mut Context<Self>) -> impl IntoElement {
        const REPO_URL: &str = "https://github.com/ccoz/Typorr";

        let p = self.palette();
        let lang = self.prefs.language;

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(14.0))
                    .child(img("app-icon.png").size(px(56.0)).rounded(px(12.0)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(22.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.foreground)
                                    .child("Typorr"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(p.muted_foreground)
                                    .child(concat!("Version ", env!("CARGO_PKG_VERSION"))),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.5))
                    .line_height(px(22.0))
                    .text_color(p.muted_foreground)
                    .child(t(
                        lang,
                        "Typorr 是一款跨平台原生 Markdown 写作编辑器，采用 GPU 原生渲染，无需 Electron 或 WebView，启动迅速、内存占用低，大文档编辑依然流畅顺滑。支持所见即所得实时排版与源码视图无缝切换，并提供专注模式、多套主题以及文件侧栏与大纲等实用功能。",
                        "Typorr is a native cross-platform Markdown editor with GPU-accelerated rendering—no Electron or WebView—delivering instant startup, low memory usage, and smooth performance even on large documents. It supports live WYSIWYG formatting with seamless source-view switching, plus Focus Mode, multiple themes, and a resizable sidebar and outline.",
                    )),
            )
            .child(hairline_h(p.border))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        setting_row(t(lang, "GitHub 仓库", "GitHub Repository"), p).child(
                            div()
                                .id("about-github-link")
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .cursor_pointer()
                                .text_size(px(13.0))
                                .text_color(p.primary)
                                .hover(|s| s.bg(with_alpha(p.primary, 0.08)))
                                .on_click(|_, _, cx| {
                                    cx.open_url(REPO_URL);
                                })
                                .child(REPO_URL)
                                .child(
                                    svg()
                                        .path(Icon::ExternalLink.path())
                                        .size(px(13.5))
                                        .text_color(p.primary),
                                ),
                        ),
                    )
                    .child(
                        setting_row(t(lang, "开源协议", "License"), p).child(
                            div()
                                .px(px(8.0))
                                .text_size(px(13.0))
                                .text_color(p.muted_foreground)
                                .child("MIT License"),
                        ),
                    ),
            )
    }
}

fn section_title(text: &'static str, p: Palette) -> impl IntoElement {
    div()
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.muted_foreground)
        .child(text)
}

fn setting_row(label: &'static str, p: Palette) -> gpui_kit::Div {
    div()
        .w_full()
        .min_h(px(34.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(div().text_size(px(13.5)).text_color(p.foreground).child(label))
}
