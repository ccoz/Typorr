use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Sizable, WindowExt, h_resizable, resizable_panel};
use gpui_kit::{
    App, BoxShadow, Context, Entity, FocusHandle, Focusable, HoverListenerMode,
    KeyBinding, MouseButton, MouseMoveEvent, PathPromptOptions, Subscription, Window,
    actions, div, point, prelude::*, px, svg,
};

use crate::assets::Icon;
use crate::editor::buffer::FindOptions;
use crate::editor::markdown_editor::{EditorEvent, EditorViewMode, MarkdownEditor};
use crate::i18n::t;
use crate::markdown::index::count_words;
use crate::prefs::Preferences;
use crate::theme::{Appearance, Palette, sync_gpui_kit_theme, with_alpha};
use crate::ui::chrome::{TITLEBAR_HEIGHT, drag_spacer, platform_window_controls};
use crate::ui::menu::MenuGroup;
use crate::ui::palette::PaletteKind;
use crate::ui::preferences::PrefsSection;
use crate::ui::{paper_card, tool_button};
use crate::workspace::{
    DocTab, FileEntry, atomic_write, initial_workspace_state, new_empty_doc, scan_tree,
};

actions!(
    typorr_app,
    [
        AppNewDoc,
        AppOpenFile,
        AppOpenFolder,
        AppSave,
        AppSaveAs,
        AppExportPdf,
        AppCloseDoc,
        AppToggleSidebar,
        AppToggleOutline,
        AppToggleSource,
        AppToggleFocus,
        AppFind,
        AppReplace,
        AppCommandPalette,
        AppQuickOpen,
        AppSettings,
        AppZoomIn,
        AppZoomOut,
        AppZoomReset,
        AppEscape,
    ]
);

pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", AppNewDoc, None),
        KeyBinding::new("cmd-n", AppNewDoc, None),
        KeyBinding::new("ctrl-o", AppOpenFile, None),
        KeyBinding::new("cmd-o", AppOpenFile, None),
        // Outline: Typora (`Ctrl+Shift+1` / `⌃⌘1`) + legacy alias (`Ctrl+Shift+O` / `⌘⇧O`)
        KeyBinding::new("ctrl-shift-1", AppToggleOutline, None),
        KeyBinding::new("ctrl-!", AppToggleOutline, None),
        KeyBinding::new("ctrl-cmd-1", AppToggleOutline, None),
        KeyBinding::new("ctrl-shift-o", AppToggleOutline, None),
        KeyBinding::new("cmd-shift-o", AppToggleOutline, None),
        KeyBinding::new("ctrl-s", AppSave, None),
        KeyBinding::new("cmd-s", AppSave, None),
        KeyBinding::new("ctrl-shift-s", AppSaveAs, None),
        KeyBinding::new("cmd-shift-s", AppSaveAs, None),
        KeyBinding::new("ctrl-shift-e", AppExportPdf, None),
        KeyBinding::new("cmd-shift-e", AppExportPdf, None),
        KeyBinding::new("ctrl-w", AppCloseDoc, None),
        KeyBinding::new("cmd-w", AppCloseDoc, None),
        KeyBinding::new("ctrl-shift-l", AppToggleSidebar, None),
        KeyBinding::new("cmd-shift-l", AppToggleSidebar, None),
        KeyBinding::new("ctrl-/", AppToggleSource, None),
        KeyBinding::new("cmd-/", AppToggleSource, None),
        KeyBinding::new("f8", AppToggleFocus, None),
        KeyBinding::new("ctrl-f", AppFind, None),
        KeyBinding::new("cmd-f", AppFind, None),
        KeyBinding::new("ctrl-h", AppReplace, None),
        KeyBinding::new("cmd-alt-f", AppReplace, None),
        KeyBinding::new("ctrl-shift-p", AppCommandPalette, None),
        KeyBinding::new("cmd-shift-p", AppCommandPalette, None),
        KeyBinding::new("ctrl-p", AppQuickOpen, None),
        KeyBinding::new("cmd-p", AppQuickOpen, None),
        KeyBinding::new("ctrl-,", AppSettings, None),
        KeyBinding::new("cmd-,", AppSettings, None),
        // Zoom: Typora (`Ctrl+Shift+=/- /0`) + standard (`Ctrl+=/ -`)
        KeyBinding::new("ctrl-shift-=", AppZoomIn, None),
        KeyBinding::new("ctrl-+", AppZoomIn, None),
        KeyBinding::new("ctrl-=", AppZoomIn, None),
        KeyBinding::new("cmd-=", AppZoomIn, None),
        KeyBinding::new("ctrl-shift--", AppZoomOut, None),
        KeyBinding::new("ctrl-_", AppZoomOut, None),
        KeyBinding::new("ctrl--", AppZoomOut, None),
        KeyBinding::new("cmd--", AppZoomOut, None),
        KeyBinding::new("ctrl-shift-0", AppZoomReset, None),
        KeyBinding::new("ctrl-)", AppZoomReset, None),
        KeyBinding::new("cmd-shift-0", AppZoomReset, None),
        KeyBinding::new("escape", AppEscape, None),
    ]);
}

const DOCK_OFFSET_LEFT: f32 = 12.0;
const DOCK_OFFSET_BOTTOM: f32 = 12.0;
const DOCK_CAPSULE_W: f32 = 108.0;
const DOCK_CAPSULE_H: f32 = 34.0;
const DOCK_FADE_SECS: f32 = 3.0;

pub struct TyporrApp {
    pub prefs: Preferences,
    pub folder: Option<PathBuf>,
    pub expanded_dirs: HashSet<PathBuf>,
    pub tree_entries: Vec<FileEntry>,
    pub tabs: Vec<DocTab>,
    pub active_tab: usize,
    pub next_tab_id: usize,

    // UI overlay state
    pub menu_open: bool,
    pub menu_group: MenuGroup,
    pub slash_open: bool,
    pub settings_open: bool,
    pub prefs_section: PrefsSection,
    pub find_open: bool,
    pub find_replacing: bool,
    pub find_opts: FindOptions,
    pub palette_kind: Option<PaletteKind>,
    pub renaming_title: bool,
    pub creating_file: bool,

    // Bottom-left dock auto-hide state when file sidebar is collapsed:
    // triggered strictly by the capsule body itself; stays visible while pointer is inside,
    // and smoothly dissolves (opacity 1 -> 0 with gentle 6px downward glide) over 3 seconds,
    // paced to the user's configured RefreshRate (60 / 90 / 120 / 144 / Native Hz).
    dock_hovered: bool,
    dock_opacity: f32,
    dock_fade_active: bool,
    dock_fade_start: Option<Instant>,
    dock_fade_start_opacity: f32,
    dock_fade_last_step: Option<Instant>,

    // Live hardware display refresh interval tracked via `observe_window_display`
    display_refresh_interval: Option<Duration>,
    // Track selection state so plain cursor moves without Outline avoid re-rendering `TyporrApp`
    last_had_selection: bool,

    // GPUI Kit 1.1 native Rope-backed InputState entities
    pub find_input: Entity<InputState>,
    pub replace_input: Entity<InputState>,
    pub palette_input: Entity<InputState>,
    pub title_input: Entity<InputState>,
    pub new_file_input: Entity<InputState>,

    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
    _editor_subs: Vec<Subscription>,
}

impl TyporrApp {
    pub fn new(cli_arg: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut prefs = Preferences::load();
        // Launch-mode defaults:
        // - Opened from a file -> Default Mode (live WYSIWYG editing, NOT Focus Mode),
        //   with clean single-document canvas (File Sidebar & Outline collapsed, freely toggleable)
        // - Opened directly via Typorr executable (or folder) -> new blank doc, Default Mode,
        //   File Sidebar open, Outline closed
        prefs.focus = false;
        if cli_arg.as_ref().is_some_and(|p| p.is_file()) {
            prefs.show_files = false;
            prefs.show_outline = false;
        } else {
            prefs.show_files = true;
            prefs.show_outline = false;
        }
        let lang = prefs.language;

        let (folder, tabs, active_tab) = initial_workspace_state(cli_arg, &prefs, window, cx);
        let expanded_dirs = HashSet::new();
        let tree_entries = folder
            .as_ref()
            .map(|f| scan_tree(f, &expanded_dirs, prefs.show_all_files))
            .unwrap_or_default();

        let find_input = cx.new(|cx| InputState::new(window, cx).placeholder(t(lang, "查找", "Find")));
        let replace_input = cx.new(|cx| InputState::new(window, cx).placeholder(t(lang, "替换为", "Replace with")));
        let palette_input = cx.new(|cx| InputState::new(window, cx).placeholder(t(lang, "搜索…", "Search…")));
        let title_input = cx.new(|cx| InputState::new(window, cx).placeholder(t(lang, "文稿名称", "Document name")));
        let new_file_input = cx.new(|cx| InputState::new(window, cx).placeholder("note.md"));

        let mut subs = Vec::new();
        subs.push(cx.subscribe_in(&find_input, window, |this, _, event: &InputEvent, _w, cx| match event {
            InputEvent::Change => this.run_find(cx),
            InputEvent::PressEnter { .. } => this.step_find(1, cx),
            _ => {}
        }));
        subs.push(cx.subscribe_in(&replace_input, window, |this, _, event: &InputEvent, _w, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.replace_one(cx);
            }
        }));
        subs.push(cx.subscribe_in(&palette_input, window, |_this, _, event: &InputEvent, _w, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        }));
        subs.push(cx.subscribe_in(&title_input, window, |this, state, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => {
                let name = state.read(cx).value().to_string();
                this.commit_title_rename(name, window, cx);
            }
            InputEvent::Blur => {
                if this.renaming_title {
                    let name = state.read(cx).value().to_string();
                    this.commit_title_rename(name, window, cx);
                }
            }
            _ => {}
        }));
        subs.push(cx.subscribe_in(&new_file_input, window, |this, state, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => {
                let name = state.read(cx).value().to_string();
                this.commit_new_file_in_folder(name, window, cx);
            }
            InputEvent::Blur => {
                this.creating_file = false;
                cx.notify();
            }
            _ => {}
        }));

        let display_refresh_interval = window.refresh_interval(cx);
        let app_weak = cx.entity().downgrade();
        subs.push(window.observe_window_display(move |window, cx| {
            let interval = window.refresh_interval(cx);
            let _ = app_weak.update(cx, |app, cx| {
                if app.display_refresh_interval != interval {
                    app.display_refresh_interval = interval;
                    cx.notify();
                }
            });
        }));

        let mut app = Self {
            prefs,
            folder,
            expanded_dirs,
            tree_entries,
            tabs,
            active_tab,
            next_tab_id: 2,
            menu_open: false,
            menu_group: MenuGroup::File,
            slash_open: false,
            settings_open: false,
            prefs_section: PrefsSection::Appearance,
            find_open: false,
            find_replacing: false,
            find_opts: FindOptions::default(),
            palette_kind: None,
            renaming_title: false,
            creating_file: false,
            dock_hovered: false,
            dock_opacity: 0.0,
            dock_fade_active: false,
            dock_fade_start: None,
            dock_fade_start_opacity: 0.0,
            dock_fade_last_step: None,
            display_refresh_interval,
            last_had_selection: false,
            find_input,
            replace_input,
            palette_input,
            title_input,
            new_file_input,
            focus_handle: cx.focus_handle(),
            _subscriptions: subs,
            _editor_subs: Vec::new(),
        };
        app.wire_editor_subscriptions(window, cx);
        app.focus_active_editor(window, cx);
        app
    }

    pub fn palette(&self) -> Palette {
        Palette::for_appearance(self.prefs.appearance)
    }

    pub fn active_tab(&self) -> Option<&DocTab> {
        self.tabs.get(self.active_tab)
    }

    fn wire_editor_subscriptions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._editor_subs.clear();
        for tab in &self.tabs {
            let sub = cx.subscribe_in(&tab.editor, window, |this, _, event: &EditorEvent, window, cx| match event {
                EditorEvent::Changed => {
                    if this.prefs.auto_save {
                        this.auto_save_active(cx);
                    }
                    cx.notify();
                }
                EditorEvent::CursorMoved => {
                    let has_sel = this
                        .active_tab()
                        .map(|t| !t.editor.read(cx).buffer.selection().is_empty())
                        .unwrap_or(false);
                    let need_shell_update =
                        this.prefs.show_outline || has_sel || this.last_had_selection;
                    this.last_had_selection = has_sel;
                    if need_shell_update {
                        cx.notify();
                    }
                }
                EditorEvent::SlashTriggered => {
                    this.slash_open = true;
                    cx.notify();
                }
                EditorEvent::Toast(msg) => this.notify_success(msg.clone(), window, cx),
            });
            self._editor_subs.push(sub);
        }
    }

    pub fn focus_active_editor(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab() {
            let ed = tab.editor.read(cx);
            if ed.mode == EditorViewMode::Source {
                let src = ed.source_editor.clone();
                src.update(cx, |s, cx| s.focus(window, cx));
            } else {
                let fh = ed.focus_handle.clone();
                fh.focus(window, cx);
            }
        } else {
            self.focus_handle.focus(window, cx);
        }
    }

    /// Push a native GPUI Kit 1.1 animated `Notification` via `WindowExt`.
    pub fn notify_success(&self, msg: impl Into<gpui_kit::SharedString>, window: &mut Window, cx: &mut App) {
        window.push_notification(Notification::success(msg), cx);
    }

    pub fn notify_error(&self, msg: impl Into<gpui_kit::SharedString>, window: &mut Window, cx: &mut App) {
        window.push_notification(Notification::error(msg), cx);
    }

    pub fn refresh_tree(&mut self) {
        self.tree_entries = self
            .folder
            .as_ref()
            .map(|f| scan_tree(f, &self.expanded_dirs, self.prefs.show_all_files))
            .unwrap_or_default();
    }

    pub fn apply_prefs_change(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        self.prefs.sanitize();
        self.prefs.save();
        sync_gpui_kit_theme(&self.prefs, window, cx);

        let prefs_clone = self.prefs.clone();
        for tab in &self.tabs {
            tab.editor.update(cx, |ed, cx| ed.sync_prefs(prefs_clone.clone(), cx));
        }
        cx.notify();
    }

    // View mode & chrome toggles
    pub fn toggle_menu(&mut self, cx: &mut Context<Self>) {
        self.menu_open = !self.menu_open;
        self.slash_open = false;
        cx.notify();
    }

    fn reset_dock_auto_hide(&mut self) {
        self.dock_hovered = false;
        self.dock_opacity = 0.0;
        self.dock_fade_active = false;
        self.dock_fade_start = None;
        self.dock_fade_last_step = None;
    }

    fn handle_dock_hover(&mut self, hovered: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.prefs.show_files {
            return;
        }
        if self.dock_hovered == hovered {
            return;
        }
        self.dock_hovered = hovered;
        if hovered {
            // Instant reveal on entering capsule body (cancel any running fade-out).
            self.dock_fade_active = false;
            self.dock_fade_start = None;
            self.dock_fade_last_step = None;
            if self.dock_opacity < 1.0 {
                self.dock_opacity = 1.0;
                cx.notify();
            }
        } else if self.dock_opacity > 0.001 {
            // VSync-aligned smoothstep dissolve + subtle downward glide over 3 seconds,
            // paced to the user's configured RefreshRate (60 / 90 / 120 / 144 / Native Hz).
            let now = Instant::now();
            self.dock_fade_active = true;
            self.dock_fade_start = Some(now);
            self.dock_fade_start_opacity = self.dock_opacity;
            self.dock_fade_last_step = Some(now);
            self.schedule_dock_fade_frame(window, cx);
        } else {
            self.dock_fade_active = false;
            self.dock_fade_start = None;
            self.dock_fade_last_step = None;
        }
    }

    fn schedule_dock_fade_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.on_next_frame(window, |this, window, cx| {
            this.tick_dock_fade(window, cx);
        });
    }

    fn tick_dock_fade(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.dock_fade_active || self.prefs.show_files || self.dock_hovered {
            self.dock_fade_active = false;
            return;
        }
        let Some(start) = self.dock_fade_start else {
            self.dock_fade_active = false;
            return;
        };

        let now = Instant::now();
        let display_interval = window.refresh_interval(cx).or(self.display_refresh_interval);
        let min_interval = self.prefs.refresh_rate.frame_interval(display_interval);
        let elapsed_since_step = self
            .dock_fade_last_step
            .map(|t| now.saturating_duration_since(t))
            .unwrap_or(min_interval);

        if elapsed_since_step + Duration::from_micros(600) < min_interval {
            self.schedule_dock_fade_frame(window, cx);
            return;
        }

        let total_secs = (DOCK_FADE_SECS * self.dock_fade_start_opacity).max(0.05);
        let t = (start.elapsed().as_secs_f32() / total_secs).clamp(0.0, 1.0);
        // Smoothstep cubic curve: soft departure, silky mid-dissolve, gentle settle
        let eased = t * t * (3.0 - 2.0 * t);
        self.dock_opacity = if t >= 1.0 {
            0.0
        } else {
            (self.dock_fade_start_opacity * (1.0 - eased)).clamp(0.0, 1.0)
        };
        self.dock_fade_last_step = Some(now);
        cx.notify();

        if t < 1.0 {
            self.schedule_dock_fade_frame(window, cx);
        } else {
            self.dock_fade_active = false;
            self.dock_fade_start = None;
            self.dock_fade_last_step = None;
        }
    }

    pub fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prefs.show_files = !self.prefs.show_files;
        self.reset_dock_auto_hide();
        self.apply_prefs_change(Some(window), cx);
    }

    pub fn toggle_outline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prefs.show_outline = !self.prefs.show_outline;
        self.apply_prefs_change(Some(window), cx);
    }

    pub fn toggle_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = !self.is_source(cx);
        if let Some(tab) = self.active_tab().cloned() {
            tab.editor.update(cx, |ed, cx| {
                ed.set_mode(
                    if next {
                        EditorViewMode::Source
                    } else {
                        EditorViewMode::Default
                    },
                    window,
                    cx,
                );
            });
        }
        self.apply_prefs_change(Some(window), cx);
    }

    pub fn toggle_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_showing_files = self.prefs.show_files;
        self.prefs.focus = !self.prefs.focus;
        if self.prefs.focus {
            self.prefs.show_files = false;
            self.prefs.show_outline = false;
            if was_showing_files {
                self.reset_dock_auto_hide();
            }
        }
        self.apply_prefs_change(Some(window), cx);
    }

    pub fn set_appearance(&mut self, appearance: Appearance, window: &mut Window, cx: &mut Context<Self>) {
        self.prefs.appearance = appearance;
        self.apply_prefs_change(Some(window), cx);
    }

    pub fn adjust_font_size(&mut self, delta: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.prefs.font_size = (self.prefs.font_size + delta).clamp(13.0, 28.0);
        self.apply_prefs_change(Some(window), cx);
    }

    pub fn adjust_source_font_size(&mut self, delta: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.prefs.source_font_size = (self.prefs.source_font_size + delta).clamp(13.0, 28.0);
        self.apply_prefs_change(Some(window), cx);
    }

    /// Zooms the font size of whichever mode (Default vs Source) is currently active.
    pub fn adjust_active_font_size(&mut self, delta: f32, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_source(cx) {
            self.adjust_source_font_size(delta, window, cx);
        } else {
            self.adjust_font_size(delta, window, cx);
        }
    }

    /// Resets the font size of the currently active mode back to 16pt.
    pub fn reset_active_font_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_source(cx) {
            self.prefs.source_font_size = 16.0;
        } else {
            self.prefs.font_size = 16.0;
        }
        self.apply_prefs_change(Some(window), cx);
    }

    // Document & file operations
    pub fn new_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (title, body) = new_empty_doc(self.prefs.language);
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let prefs = self.prefs.clone();
        let doc_dir = self.folder.clone();
        let editor = cx.new(|cx| MarkdownEditor::new(body, prefs, doc_dir, window, cx));
        self.tabs.push(DocTab {
            id,
            title,
            path: None,
            editor,
        });
        self.active_tab = self.tabs.len() - 1;
        self.wire_editor_subscriptions(window, cx);
        self.focus_active_editor(window, cx);
        cx.notify();
    }

    pub fn activate_tab(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if idx < self.tabs.len() {
            self.active_tab = idx;
            self.renaming_title = false;
            self.focus_active_editor(window, cx);
            cx.notify();
        }
    }

    pub fn close_tab(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if idx >= self.tabs.len() {
            return;
        }
        self.tabs.remove(idx);
        if self.tabs.is_empty() {
            self.active_tab = 0;
        } else if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        self.wire_editor_subscriptions(window, cx);
        self.focus_active_editor(window, cx);
        cx.notify();
    }

    pub fn toggle_dir_expanded(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if !self.expanded_dirs.remove(&dir) {
            self.expanded_dirs.insert(dir);
        }
        self.refresh_tree();
        cx.notify();
    }

    pub fn open_file_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(idx) = self.tabs.iter().position(|t| t.path.as_ref() == Some(&path)) {
            self.activate_tab(idx, window, cx);
            return;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            let msg = t(self.prefs.language, "无法读取文件", "Failed to read file");
            self.notify_error(msg, window, cx);
            return;
        };
        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled.md".to_string());
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let prefs = self.prefs.clone();
        let doc_dir = path.parent().map(PathBuf::from);
        let editor = cx.new(|cx| MarkdownEditor::new(content, prefs, doc_dir, window, cx));
        self.tabs.push(DocTab {
            id,
            title,
            path: Some(path.clone()),
            editor,
        });
        self.active_tab = self.tabs.len() - 1;
        self.prefs.push_recent(path);
        self.prefs.save();
        self.wire_editor_subscriptions(window, cx);
        self.focus_active_editor(window, cx);
        cx.notify();
    }

    pub fn open_folder_path(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.folder = Some(folder.clone());
        self.expanded_dirs.clear();
        self.prefs.last_folder = Some(folder);
        self.prefs.show_files = true;
        self.refresh_tree();
        self.apply_prefs_change(Some(window), cx);
    }

    pub fn prompt_open_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t(self.prefs.language, "打开 Markdown 文稿", "Open Markdown File").into()),
        });
        let win_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(path) = paths.into_iter().next() {
                    let _ = win_handle.update(cx, |_, window, cx| {
                        let _ = this.update(cx, |app, cx| app.open_file_path(path, window, cx));
                    });
                }
            }
        })
        .detach();
    }

    pub fn prompt_open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t(self.prefs.language, "打开文件夹", "Open Folder").into()),
        });
        let win_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(dir) = paths.into_iter().next() {
                    let _ = win_handle.update(cx, |_, window, cx| {
                        let _ = this.update(cx, |app, cx| app.open_folder_path(dir, window, cx));
                    });
                }
            }
        })
        .detach();
    }

    pub fn save_active(&mut self, save_as: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab().cloned() else {
            return;
        };
        let content = tab.editor.read(cx).buffer.text().to_string();
        if !save_as {
            if let Some(path) = tab.path.clone() {
                match atomic_write(&path, &content) {
                    Ok(()) => {
                        tab.editor.update(cx, |ed, cx| {
                            ed.buffer.mark_clean();
                            cx.notify();
                        });
                        self.notify_success(t(self.prefs.language, "已保存", "Saved"), window, cx);
                    }
                    Err(err) => {
                        self.notify_error(format!("Save failed: {err}"), window, cx);
                    }
                }
                return;
            }
        }
        let dir = tab
            .path
            .as_ref()
            .and_then(|p| p.parent().map(PathBuf::from))
            .or_else(|| self.folder.clone())
            .or_else(dirs::document_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        let suggested = tab.display_name();
        let tab_id = tab.id;
        let rx = cx.prompt_for_new_path(&dir, Some(&suggested));
        let win_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                let _ = win_handle.update(cx, |_, window, cx| {
                    let _ = this.update(cx, |app, cx| {
                        if let Some(t_ref) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                            let text = t_ref.editor.read(cx).buffer.text().to_string();
                            match atomic_write(&path, &text) {
                                Ok(()) => {
                                    t_ref.path = Some(path.clone());
                                    t_ref.title = path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_else(|| t_ref.title.clone());
                                    t_ref.editor.update(cx, |ed, cx| {
                                        ed.set_doc_dir(path.parent().map(PathBuf::from));
                                        ed.buffer.mark_clean();
                                        cx.notify();
                                    });
                                    app.refresh_tree();
                                    app.notify_success(t(app.prefs.language, "已保存", "Saved"), window, cx);
                                }
                                Err(err) => app.notify_error(format!("Save failed: {err}"), window, cx),
                            }
                        }
                    });
                });
            }
        })
        .detach();
    }

    fn auto_save_active(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab().cloned() {
            if let Some(path) = tab.path.clone() {
                let text = tab.editor.read(cx).buffer.text().to_string();
                if atomic_write(&path, &text).is_ok() {
                    tab.editor.update(cx, |ed, _| ed.buffer.mark_clean());
                }
            }
        }
    }

    pub fn start_title_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else { return };
        let current = tab.display_name();
        self.renaming_title = true;
        self.title_input.update(cx, |f, cx| {
            f.set_value(current, window, cx);
            f.focus(window, cx);
        });
        cx.notify();
    }

    fn commit_title_rename(&mut self, raw: String, window: &mut Window, cx: &mut Context<Self>) {
        self.renaming_title = false;
        let name = raw.trim().to_string();
        if !name.is_empty() {
            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                if let Some(old_path) = tab.path.clone() {
                    let new_path = old_path.with_file_name(&name);
                    if new_path != old_path && fs::rename(&old_path, &new_path).is_ok() {
                        tab.path = Some(new_path);
                        tab.title = name;
                        self.refresh_tree();
                    }
                } else {
                    tab.title = name;
                }
            }
        }
        self.focus_active_editor(window, cx);
        cx.notify();
    }

    pub fn start_new_file_in_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.folder.is_none() {
            self.new_document(window, cx);
            return;
        }
        self.creating_file = true;
        self.new_file_input.update(cx, |f, cx| {
            f.set_value("untitled.md", window, cx);
            f.focus(window, cx);
        });
        cx.notify();
    }

    fn commit_new_file_in_folder(&mut self, raw: String, window: &mut Window, cx: &mut Context<Self>) {
        self.creating_file = false;
        let mut name = raw.trim().to_string();
        if name.is_empty() {
            cx.notify();
            return;
        }
        if !name.contains('.') {
            name.push_str(".md");
        }
        if let Some(folder) = &self.folder {
            let path = folder.join(&name);
            if !path.exists() {
                let _ = atomic_write(&path, "");
            }
            let content = fs::read_to_string(&path).unwrap_or_default();
            let id = self.next_tab_id;
            self.next_tab_id += 1;
            let prefs = self.prefs.clone();
            let doc_dir = path.parent().map(PathBuf::from);
            let editor = cx.new(|cx| MarkdownEditor::new(content, prefs, doc_dir, window, cx));
            self.tabs.push(DocTab {
                id,
                title: name,
                path: Some(path),
                editor,
            });
            self.active_tab = self.tabs.len() - 1;
            self.refresh_tree();
            self.wire_editor_subscriptions(window, cx);
            self.focus_active_editor(window, cx);
        }
        cx.notify();
    }

    // Editor formatting helpers
    pub fn editor_inline(&mut self, open: &str, close: &str, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab().cloned() {
            tab.editor.update(cx, |ed, cx| ed.apply_inline(open, close, cx));
        }
    }

    pub fn editor_heading(&mut self, level: u8, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab().cloned() {
            tab.editor.update(cx, |ed, cx| ed.apply_heading(level, cx));
        }
    }

    pub fn editor_prefix(&mut self, prefix: &str, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab().cloned() {
            tab.editor.update(cx, |ed, cx| ed.apply_prefix(prefix, cx));
        }
    }

    pub fn insert_snippet(&mut self, snippet: &str, cursor_offset: usize, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab().cloned() {
            tab.editor.update(cx, |ed, cx| ed.insert_snippet(snippet, cursor_offset, cx));
        }
    }

    pub fn export_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab().cloned() else {
            return;
        };
        let markdown = {
            let ed = tab.editor.read(cx);
            if ed.mode == EditorViewMode::Source {
                ed.source_editor.read(cx).value().to_string()
            } else {
                ed.buffer.text().to_string()
            }
        };
        let doc_dir = tab
            .path
            .as_ref()
            .and_then(|p| p.parent().map(PathBuf::from))
            .or_else(|| self.folder.clone());
        let save_dir = doc_dir
            .clone()
            .or_else(dirs::document_dir)
            .unwrap_or_else(|| PathBuf::from("."));

        let base_name = tab.display_name();
        let stem = PathBuf::from(&base_name)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Untitled".to_string());
        let suggested = format!("{stem}.pdf");
        let prefs = self.prefs.clone();
        let lang = self.prefs.language;

        let rx = cx.prompt_for_new_path(&save_dir, Some(&suggested));
        let win_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut path))) = rx.await {
                if path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| !e.eq_ignore_ascii_case("pdf"))
                    .unwrap_or(true)
                {
                    path.set_extension("pdf");
                }
                let out_path = path.clone();
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        crate::export_pdf::export_markdown_to_pdf(
                            &markdown,
                            &stem,
                            &prefs,
                            doc_dir.as_deref(),
                            &out_path,
                        )
                    })
                    .await;
                let _ = win_handle.update(cx, |_, window, cx| {
                    let _ = this.update(cx, |app, cx| match res {
                        Ok(()) => {
                            let fname = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| path.display().to_string());
                            let msg = if lang == crate::prefs::Language::Zh {
                                format!("已导出 PDF：{fname}")
                            } else {
                                format!("Exported PDF: {fname}")
                            };
                            app.notify_success(msg, window, cx);
                        }
                        Err(err) => {
                            let msg = if lang == crate::prefs::Language::Zh {
                                format!("导出 PDF 失败：{err}")
                            } else {
                                format!("PDF export failed: {err}")
                            };
                            app.notify_error(msg, window, cx);
                        }
                    });
                });
            }
        })
        .detach();
    }

    // Find & Replace
    pub fn open_find(&mut self, replacing: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = true;
        self.find_replacing = replacing;
        self.menu_open = false;
        self.find_input.update(cx, |f, cx| {
            f.focus(window, cx);
        });
        self.run_find(cx);
        cx.notify();
    }

    pub fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = false;
        if let Some(tab) = self.active_tab().cloned() {
            tab.editor.update(cx, |ed, cx| ed.clear_find(cx));
        }
        self.focus_active_editor(window, cx);
        cx.notify();
    }

    pub fn run_find(&mut self, cx: &mut Context<Self>) {
        let query = self.find_input.read(cx).value().to_string();
        let opts = self.find_opts.clone();
        if let Some(tab) = self.active_tab().cloned() {
            tab.editor.update(cx, |ed, cx| ed.update_find(&query, &opts, cx));
        }
        cx.notify();
    }

    pub fn step_find(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_tab().cloned() {
            tab.editor.update(cx, |ed, cx| ed.step_find(delta, cx));
        }
        cx.notify();
    }

    pub fn replace_one(&mut self, cx: &mut Context<Self>) {
        let q = self.find_input.read(cx).value().to_string();
        let r = self.replace_input.read(cx).value().to_string();
        let opts = self.find_opts.clone();
        if let Some(tab) = self.active_tab().cloned() {
            tab.editor.update(cx, |ed, cx| ed.replace_current_match(&q, &r, &opts, cx));
        }
        cx.notify();
    }

    pub fn replace_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let q = self.find_input.read(cx).value().to_string();
        let r = self.replace_input.read(cx).value().to_string();
        let opts = self.find_opts.clone();
        if let Some(tab) = self.active_tab().cloned() {
            let count = tab.editor.update(cx, |ed, cx| ed.replace_all_matches(&q, &r, &opts, cx));
            let msg = if self.prefs.language == crate::prefs::Language::Zh {
                format!("已替换 {count} 处")
            } else {
                format!("Replaced {count} occurrences")
            };
            self.notify_success(msg, window, cx);
        }
    }

    // Command palette & Quick open
    pub fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_kind = Some(PaletteKind::Commands);
        self.menu_open = false;
        self.palette_input.update(cx, |f, cx| {
            f.set_value("", window, cx);
            f.focus(window, cx);
        });
        cx.notify();
    }

    pub fn open_quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_kind = Some(PaletteKind::QuickOpen);
        self.menu_open = false;
        self.palette_input.update(cx, |f, cx| {
            f.set_value("", window, cx);
            f.focus(window, cx);
        });
        cx.notify();
    }

    /// Top custom TitleBar where ONLY empty spacer regions have `WindowControlArea::Drag`.
    /// All interactive buttons (`菜单`, `文件侧栏`, `大纲`, `doc-title`) stay outside `Drag`
    /// so Windows `WM_NCHITTEST` (`HTCAPTION`) never swallows clicks!
    fn render_top_title_bar(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;
        let files_shown = self.prefs.show_files;
        let outline_shown = self.prefs.show_outline;
        let doc_title = self.active_tab().map(|t| t.display_name());
        let left_pad = if cfg!(target_os = "macos") { 76.0 } else { 8.0 };

        div()
            .id("typorr-title-bar")
            .w_full()
            .h(px(TITLEBAR_HEIGHT))
            .flex_none()
            .bg(p.background)
            .flex()
            .flex_row()
            .items_center()
            // Left buttons (`≡` Menu + Sidebar toggle) — strictly outside Drag region
            .child(
                div()
                    .h_full()
                    .pl(px(left_pad))
                    .pr(px(4.0))
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        tool_button(
                            "hdr-menu",
                            Icon::Menu,
                            t(lang, "菜单", "Menu"),
                            p,
                            self.menu_open,
                            false,
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(cx))),
                    )
                    .child(
                        tool_button(
                            "hdr-side",
                            Icon::Sidebar,
                            t(lang, "文件侧栏 Ctrl+Shift+L", "File Sidebar Ctrl+Shift+L"),
                            p,
                            files_shown,
                            false,
                            false,
                        )
                        .on_click(cx.listener(|this, _, window, cx| this.toggle_sidebar(window, cx))),
                    ),
            )
            // Draggable spacer left of title
            .child(drag_spacer())
            // Centered clickable document title — outside Drag region so click-to-rename always works
            .when_some(doc_title, |d, title| {
                if self.renaming_title {
                    d.child(
                        div()
                            .w(px(260.0))
                            .flex_none()
                            .child(Input::new(&self.title_input).xsmall()),
                    )
                } else {
                    d.child(
                        div()
                            .id("doc-title")
                            .h(px(26.0))
                            .px(px(12.0))
                            .flex_none()
                            .rounded(px(7.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(with_alpha(p.accent, 0.7)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.start_title_rename(window, cx);
                            }))
                            .text_size(px(13.0))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(p.foreground)
                            .child(title),
                    )
                }
            })
            // Draggable spacer right of title
            .child(drag_spacer())
            // Right button (Outline rail toggle) — strictly outside Drag region
            .child(
                div()
                    .h_full()
                    .px(px(6.0))
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        tool_button(
                            "hdr-outline",
                            Icon::Indent,
                            t(lang, "大纲 Ctrl+Shift+O", "Outline Ctrl+Shift+O"),
                            p,
                            outline_shown,
                            false,
                            false,
                        )
                        .on_click(cx.listener(|this, _, window, cx| this.toggle_outline(window, cx))),
                    ),
            )
            // Native OS caption buttons on Windows & Linux
            .child(platform_window_controls(window, cx))
    }

    /// Bottom-left floating frosted glass dock capsule:
    /// Keeps ONLY Source Mode (`源码模式`), Focus Mode (`专注模式`), and Settings (`设置`).
    /// When the File Sidebar is collapsed, the trigger region is strictly the capsule body itself:
    /// hovering anywhere on the capsule (including its icons) keeps it visible continuously,
    /// and leaving starts a smooth 3-second fade-out animation.
    fn render_dock(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;
        let is_source = self.is_source(cx);
        let is_focus = self.prefs.focus;
        let files_shown = self.prefs.show_files;
        let opacity = if files_shown { 1.0 } else { self.dock_opacity };
        let sink_px = (1.0 - opacity) * 6.0;

        let dock_shadow = if p.is_dark {
            vec![
                BoxShadow {
                    color: with_alpha(gpui_kit::black(), 0.45),
                    offset: point(px(0.0), px(4.0)),
                    blur_radius: px(14.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: with_alpha(gpui_kit::black(), 0.35),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(3.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]
        } else {
            vec![
                BoxShadow {
                    color: with_alpha(p.foreground, 0.13),
                    offset: point(px(0.0), px(4.0)),
                    blur_radius: px(14.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: with_alpha(p.foreground, 0.10),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(3.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]
        };

        let source_tip = if is_source {
            t(lang, "切换至默认模式 Ctrl+/", "Switch to Default Mode Ctrl+/")
        } else {
            t(lang, "源码模式 Ctrl+/", "Source Mode Ctrl+/")
        };

        let make_capsule = |cx: &mut Context<Self>| {
            div()
                .id("floating-dock")
                .w(px(DOCK_CAPSULE_W))
                .h(px(DOCK_CAPSULE_H))
                .px(px(4.0))
                .rounded_full()
                .border_1()
                .border_color(p.dock_border())
                .bg(p.dock_bg())
                .shadow(dock_shadow)
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(px(2.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    tool_button(
                        "dock-source",
                        Icon::Code,
                        source_tip,
                        p,
                        is_source,
                        true,
                        false,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_source(window, cx))),
                )
                .child(
                    tool_button(
                        "dock-focus",
                        Icon::Lamp,
                        t(lang, "专注模式 F8", "Focus Mode F8"),
                        p,
                        is_focus,
                        true,
                        false,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_focus(window, cx))),
                )
                .child(div().mx(px(3.0)).h(px(14.0)).w(px(1.0)).bg(p.border))
                .child(
                    tool_button(
                        "dock-settings",
                        Icon::Settings,
                        t(lang, "偏好设置 Ctrl+,", "Preferences Ctrl+,"),
                        p,
                        self.settings_open,
                        false,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings_open = !this.settings_open;
                        cx.notify();
                    })),
                )
        };

        let dock_el = if opacity > 0.001 {
            Some(
                make_capsule(cx)
                    .opacity(opacity)
                    .when(sink_px > 0.05, |d| d.mt(px(sink_px)))
                    .into_any_element(),
            )
        } else {
            None
        };

        div()
            .id("floating-dock-zone")
            .absolute()
            .bottom(px(DOCK_OFFSET_BOTTOM))
            .left(px(DOCK_OFFSET_LEFT))
            .w(px(DOCK_CAPSULE_W))
            .h(px(DOCK_CAPSULE_H))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(|this, hovered: &bool, window, cx| {
                this.handle_dock_hover(*hovered, window, cx);
            }))
            .when_some(dock_el, |zone, el| zone.child(el))
    }

    fn render_status(&self, cx: &Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;
        let is_focus = self.prefs.focus;

        let text = if let Some(tab) = self.active_tab() {
            let ed = tab.editor.read(cx);
            let sel = ed.buffer.selected_text();
            if !sel.is_empty() {
                let n = count_words(sel);
                if lang == crate::prefs::Language::Zh {
                    format!("选中 {n} 字")
                } else {
                    format!("{n} selected")
                }
            } else {
                let idx = ed.buffer.index();
                let words = idx.words;
                let mins = idx.reading_minutes();
                if lang == crate::prefs::Language::Zh {
                    format!("{words} 字 · {mins} 分钟")
                } else {
                    format!("{words} words · {mins} min")
                }
            }
        } else {
            String::new()
        };

        div()
            .absolute()
            .bottom(px(18.0))
            .right(px(20.0))
            .when(is_focus, |d| d.opacity(0.08).hover(|s| s.opacity(1.0)))
            .text_size(px(11.5))
            .text_color(p.muted_foreground)
            .child(text)
    }

    /// Floating Selection Formatting Bubble Bar built with GPUI Kit 1.1 `Button` + tooltips.
    fn render_selection_bar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;
        paper_card(p)
            .p(px(4.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(2.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                tool_button("sel-bold", Icon::Bold, t(lang, "加粗 Ctrl+B", "Bold Ctrl+B"), p, false, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.editor_inline("**", "**", cx))),
            )
            .child(
                tool_button("sel-italic", Icon::Italic, t(lang, "斜体 Ctrl+I", "Italic Ctrl+I"), p, false, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.editor_inline("*", "*", cx))),
            )
            .child(
                tool_button("sel-underline", Icon::Underline, t(lang, "下划线 Ctrl+U", "Underline Ctrl+U"), p, false, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.editor_inline("<u>", "</u>", cx))),
            )
            .child(
                tool_button("sel-strike", Icon::Strike, t(lang, "删除线 Ctrl+Shift+X", "Strike Ctrl+Shift+X"), p, false, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.editor_inline("~~", "~~", cx))),
            )
            .child(
                tool_button("sel-highlight", Icon::Highlight, t(lang, "高亮 Ctrl+Shift+H", "Highlight Ctrl+Shift+H"), p, false, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.editor_inline("==", "==", cx))),
            )
            .child(
                tool_button("sel-code", Icon::Code, t(lang, "行内代码 Ctrl+`", "Inline Code Ctrl+`"), p, false, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.editor_inline("`", "`", cx))),
            )
            .child(
                tool_button("sel-link", Icon::Link, t(lang, "链接 Ctrl+K", "Link Ctrl+K"), p, false, false, false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(tab) = this.active_tab().cloned() {
                            tab.editor.update(cx, |ed, cx| ed.apply_link(cx));
                        }
                    })),
            )
    }

    fn render_vacant(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let lang = self.prefs.language;

        div()
            .flex_1()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .pb(px(44.0))
            .child(
                div()
                    .w(px(264.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id("vac-new")
                            .h(px(34.0))
                            .px(px(10.0))
                            .rounded(px(8.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(with_alpha(p.accent, 0.7)))
                            .on_click(cx.listener(|this, _, window, cx| this.new_document(window, cx)))
                            .child(svg().path(Icon::SquarePen.path()).size(px(16.0)).text_color(p.muted_foreground))
                            .child(div().flex_1().text_size(px(13.0)).text_color(p.foreground).child(t(lang, "新建文稿", "New Note")))
                            .child(Kbd::label("Ctrl+N")),
                    )
                    .child(
                        div()
                            .id("vac-open-file")
                            .h(px(34.0))
                            .px(px(10.0))
                            .rounded(px(8.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(with_alpha(p.accent, 0.7)))
                            .on_click(cx.listener(|this, _, window, cx| this.prompt_open_file(window, cx)))
                            .child(svg().path(Icon::FileText.path()).size(px(16.0)).text_color(p.muted_foreground))
                            .child(div().flex_1().text_size(px(13.0)).text_color(p.foreground).child(t(lang, "打开文稿…", "Open File…")))
                            .child(Kbd::label("Ctrl+O")),
                    )
                    .child(
                        div()
                            .id("vac-open-folder")
                            .h(px(34.0))
                            .px(px(10.0))
                            .rounded(px(8.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(with_alpha(p.accent, 0.7)))
                            .on_click(cx.listener(|this, _, window, cx| this.prompt_open_folder(window, cx)))
                            .child(svg().path(Icon::FolderOpen.path()).size(px(16.0)).text_color(p.muted_foreground))
                            .child(div().flex_1().text_size(px(13.0)).text_color(p.foreground).child(t(lang, "打开文件夹…", "Open Folder…")))
                            .child(Kbd::label("Ctrl+P")),
                    ),
            )
    }
}

impl Focusable for TyporrApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TyporrApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let files_shown = self.prefs.show_files;
        let outline_shown = self.prefs.show_outline;
        let side_w = self.prefs.side_width;
        let rail_w = self.prefs.rail_width;
        let active_editor = self.active_tab().map(|t| t.editor.clone());
        let has_selection = active_editor
            .as_ref()
            .map(|ed| {
                let e = ed.read(cx);
                e.mode == EditorViewMode::Default && !e.buffer.selection().is_empty()
            })
            .unwrap_or(false)
            && !self.find_open
            && !self.menu_open
            && !self.settings_open
            && self.palette_kind.is_none();

        let center_pane = div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(p.background)
            .when_some(active_editor, |d, editor| d.child(editor))
            .when(self.tabs.is_empty(), |d| d.child(self.render_vacant(cx)))
            .when(self.find_open, |d| d.child(self.render_find_bar(cx)))
            .when(self.slash_open, |d| d.child(self.render_slash_menu(cx)))
            .when(has_selection, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(8.0))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(self.render_selection_bar(cx)),
                )
            });

        // GPUI Kit 1.1 `h_resizable` + `resizable_panel` with hairline-to-pill drag handles!
        let main_columns = h_resizable("typorr-columns")
            .child(
                resizable_panel()
                    .visible(files_shown)
                    .size(px(side_w))
                    .size_range(px(200.0)..px(380.0))
                    .child(self.render_sidebar(cx)),
            )
            .child(resizable_panel().child(center_pane))
            .child(
                resizable_panel()
                    .visible(outline_shown)
                    .size(px(rail_w))
                    .size_range(px(196.0)..px(420.0))
                    .child(self.render_outline(cx)),
            );

        div()
            .id("typorr-shell")
            .track_focus(&self.focus_handle)
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(p.background)
            .text_color(p.foreground)
            .font_family(self.prefs.body_font_family())
            // Track pointer coordinates strictly against the capsule body rectangle so hovering
            // anywhere on the capsule (including icons) keeps it visible, and leaving starts 3s fade.
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                if !this.prefs.show_files && !this.settings_open {
                    let vp = window.viewport_size();
                    let in_capsule = event.position.x >= px(DOCK_OFFSET_LEFT)
                        && event.position.x <= px(DOCK_OFFSET_LEFT + DOCK_CAPSULE_W)
                        && event.position.y >= vp.height - px(DOCK_OFFSET_BOTTOM + DOCK_CAPSULE_H)
                        && event.position.y <= vp.height - px(DOCK_OFFSET_BOTTOM);
                    this.handle_dock_hover(in_capsule, window, cx);
                }
            }))
            // Global window shortcuts
            .on_action(cx.listener(|this, _: &AppNewDoc, window, cx| this.new_document(window, cx)))
            .on_action(cx.listener(|this, _: &AppOpenFile, window, cx| this.prompt_open_file(window, cx)))
            .on_action(cx.listener(|this, _: &AppOpenFolder, window, cx| this.prompt_open_folder(window, cx)))
            .on_action(cx.listener(|this, _: &AppSave, window, cx| this.save_active(false, window, cx)))
            .on_action(cx.listener(|this, _: &AppSaveAs, window, cx| this.save_active(true, window, cx)))
            .on_action(cx.listener(|this, _: &AppExportPdf, window, cx| this.export_pdf(window, cx)))
            .on_action(cx.listener(|this, _: &AppCloseDoc, window, cx| {
                let idx = this.active_tab;
                this.close_tab(idx, window, cx);
            }))
            .on_action(cx.listener(|this, _: &AppToggleSidebar, window, cx| this.toggle_sidebar(window, cx)))
            .on_action(cx.listener(|this, _: &AppToggleOutline, window, cx| this.toggle_outline(window, cx)))
            .on_action(cx.listener(|this, _: &AppToggleSource, window, cx| this.toggle_source(window, cx)))
            .on_action(cx.listener(|this, _: &AppToggleFocus, window, cx| this.toggle_focus(window, cx)))
            .on_action(cx.listener(|this, _: &AppFind, window, cx| this.open_find(false, window, cx)))
            .on_action(cx.listener(|this, _: &AppReplace, window, cx| this.open_find(true, window, cx)))
            .on_action(cx.listener(|this, _: &AppCommandPalette, window, cx| this.open_command_palette(window, cx)))
            .on_action(cx.listener(|this, _: &AppQuickOpen, window, cx| this.open_quick_open(window, cx)))
            .on_action(cx.listener(|this, _: &AppSettings, _, cx| {
                this.settings_open = !this.settings_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &AppZoomIn, window, cx| this.adjust_active_font_size(1.0, window, cx)))
            .on_action(cx.listener(|this, _: &AppZoomOut, window, cx| this.adjust_active_font_size(-1.0, window, cx)))
            .on_action(cx.listener(|this, _: &AppZoomReset, window, cx| this.reset_active_font_size(window, cx)))
            .on_action(cx.listener(|this, _: &AppEscape, window, cx| {
                if this.menu_open {
                    this.menu_open = false;
                } else if this.slash_open {
                    this.slash_open = false;
                } else if this.palette_kind.is_some() {
                    this.palette_kind = None;
                } else if this.find_open {
                    this.close_find(window, cx);
                    return;
                } else if this.settings_open {
                    this.settings_open = false;
                } else if this.renaming_title {
                    this.renaming_title = false;
                } else if this.creating_file {
                    this.creating_file = false;
                }
                this.focus_active_editor(window, cx);
                cx.notify();
            }))
            // Unified TitleBar
            .child(self.render_top_title_bar(window, cx))
            // Resizable 3-column body (Sidebar | Page | Outline)
            .child(div().flex_1().min_h_0().w_full().child(main_columns))
            // Floating bottom-left frosted glass Dock & bottom-right quiet word count
            .when(!self.settings_open, |d| {
                d.child(self.render_dock(cx)).child(self.render_status(cx))
            })
            // Full-window Preferences overlay
            .when(self.settings_open, |d| d.child(self.render_preferences(window, cx)))
            // Command Palette / Quick Open modal
            .when(self.palette_kind.is_some(), |d| d.child(self.render_palette(cx)))
            // Top-left Paper Menu (`≡`)
            .when(self.menu_open, |d| d.child(self.render_paper_menu(window, cx)))
    }
}
