use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::EditorScrollbarContext;
use gpui_kit::component::input::{Editor, EditorState, InputEvent};
use gpui_kit::component::scroll::{Scrollbar, ScrollbarHandle};
use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId,
    ElementInputHandler, Entity, EntityInputHandler, FocusHandle, Focusable, Font, FontStyle,
    FontWeight, GlobalElementId, Hsla, KeyBinding, LayoutId, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, Pixels, Point, ScrollDelta, ScrollEvent, ScrollHandle,
    SharedString, SharedUri, StrikethroughStyle, StyledText, Subscription, Task, TextLayout,
    TextRun, UTF16Selection, UnderlineStyle, Window, actions, div, fill, img, point, prelude::*,
    px, relative, size, svg,
};

use crate::assets::Icon;
use crate::editor::buffer::{DocumentBuffer, FindOptions};
use crate::i18n::t;
use crate::markdown::highlight::{HighlightSpan, highlight_code, language_label};
use crate::markdown::parser::{
    BlockKind, InlineKind, InlineSpan, ListKind, TableAlign, compute_table_column_shares,
    dedent_code_block, line_slices, parse_inline_spans, strip_indent_and_quote_prefix,
};
use crate::prefs::Preferences;
use crate::theme::{Palette, TokenKind, with_alpha};

actions!(
    markdown_editor,
    [
        EdBackspace,
        EdDelete,
        EdEnter,
        EdTab,
        EdShiftTab,
        EdLeft,
        EdRight,
        EdUp,
        EdDown,
        EdWordLeft,
        EdWordRight,
        EdSelectLeft,
        EdSelectRight,
        EdSelectUp,
        EdSelectDown,
        EdHome,
        EdEnd,
        EdSelectAll,
        EdUndo,
        EdRedo,
        EdCopy,
        EdCut,
        EdPaste,
        EdBold,
        EdItalic,
        EdUnderline,
        EdStrike,
        EdHighlight,
        EdInlineCode,
        EdLink,
        EdImage,
        EdHeading0,
        EdHeading1,
        EdHeading2,
        EdHeading3,
        EdHeading4,
        EdHeading5,
        EdHeading6,
        EdQuote,
        EdOrderedList,
        EdBulletList,
        EdTaskList,
        EdCodeBlock,
        EdMathBlock,
        EdTable,
        EdToc,
    ]
);

pub fn bind_editor_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", EdBackspace, Some("TyporrEditor")),
        KeyBinding::new("delete", EdDelete, Some("TyporrEditor")),
        KeyBinding::new("enter", EdEnter, Some("TyporrEditor")),
        KeyBinding::new("tab", EdTab, Some("TyporrEditor")),
        KeyBinding::new("shift-tab", EdShiftTab, Some("TyporrEditor")),
        KeyBinding::new("left", EdLeft, Some("TyporrEditor")),
        KeyBinding::new("right", EdRight, Some("TyporrEditor")),
        KeyBinding::new("up", EdUp, Some("TyporrEditor")),
        KeyBinding::new("down", EdDown, Some("TyporrEditor")),
        KeyBinding::new("ctrl-left", EdWordLeft, Some("TyporrEditor")),
        KeyBinding::new("alt-left", EdWordLeft, Some("TyporrEditor")),
        KeyBinding::new("ctrl-right", EdWordRight, Some("TyporrEditor")),
        KeyBinding::new("alt-right", EdWordRight, Some("TyporrEditor")),
        KeyBinding::new("shift-left", EdSelectLeft, Some("TyporrEditor")),
        KeyBinding::new("shift-right", EdSelectRight, Some("TyporrEditor")),
        KeyBinding::new("shift-up", EdSelectUp, Some("TyporrEditor")),
        KeyBinding::new("shift-down", EdSelectDown, Some("TyporrEditor")),
        KeyBinding::new("home", EdHome, Some("TyporrEditor")),
        KeyBinding::new("end", EdEnd, Some("TyporrEditor")),
        KeyBinding::new("ctrl-a", EdSelectAll, Some("TyporrEditor")),
        KeyBinding::new("cmd-a", EdSelectAll, Some("TyporrEditor")),
        KeyBinding::new("ctrl-z", EdUndo, Some("TyporrEditor")),
        KeyBinding::new("cmd-z", EdUndo, Some("TyporrEditor")),
        KeyBinding::new("ctrl-y", EdRedo, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-z", EdRedo, Some("TyporrEditor")),
        KeyBinding::new("cmd-shift-z", EdRedo, Some("TyporrEditor")),
        KeyBinding::new("ctrl-c", EdCopy, Some("TyporrEditor")),
        KeyBinding::new("cmd-c", EdCopy, Some("TyporrEditor")),
        KeyBinding::new("ctrl-x", EdCut, Some("TyporrEditor")),
        KeyBinding::new("cmd-x", EdCut, Some("TyporrEditor")),
        KeyBinding::new("ctrl-v", EdPaste, Some("TyporrEditor")),
        KeyBinding::new("cmd-v", EdPaste, Some("TyporrEditor")),
        // Format (Typora-compatible)
        KeyBinding::new("ctrl-b", EdBold, Some("TyporrEditor")),
        KeyBinding::new("cmd-b", EdBold, Some("TyporrEditor")),
        KeyBinding::new("ctrl-i", EdItalic, Some("TyporrEditor")),
        KeyBinding::new("cmd-i", EdItalic, Some("TyporrEditor")),
        KeyBinding::new("ctrl-u", EdUnderline, Some("TyporrEditor")),
        KeyBinding::new("cmd-u", EdUnderline, Some("TyporrEditor")),
        KeyBinding::new("alt-shift-5", EdStrike, Some("TyporrEditor")),
        KeyBinding::new("alt-%", EdStrike, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-x", EdStrike, Some("TyporrEditor")),
        KeyBinding::new("cmd-shift-x", EdStrike, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-h", EdHighlight, Some("TyporrEditor")),
        KeyBinding::new("cmd-shift-h", EdHighlight, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-`", EdInlineCode, Some("TyporrEditor")),
        KeyBinding::new("ctrl-~", EdInlineCode, Some("TyporrEditor")),
        KeyBinding::new("ctrl-`", EdInlineCode, Some("TyporrEditor")),
        KeyBinding::new("cmd-shift-`", EdInlineCode, Some("TyporrEditor")),
        KeyBinding::new("cmd-`", EdInlineCode, Some("TyporrEditor")),
        KeyBinding::new("ctrl-k", EdLink, Some("TyporrEditor")),
        KeyBinding::new("cmd-k", EdLink, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-i", EdImage, Some("TyporrEditor")),
        KeyBinding::new("ctrl-cmd-i", EdImage, Some("TyporrEditor")),
        // Paragraph (Typora-compatible)
        KeyBinding::new("ctrl-0", EdHeading0, Some("TyporrEditor")),
        KeyBinding::new("cmd-0", EdHeading0, Some("TyporrEditor")),
        KeyBinding::new("ctrl-1", EdHeading1, Some("TyporrEditor")),
        KeyBinding::new("cmd-1", EdHeading1, Some("TyporrEditor")),
        KeyBinding::new("ctrl-2", EdHeading2, Some("TyporrEditor")),
        KeyBinding::new("cmd-2", EdHeading2, Some("TyporrEditor")),
        KeyBinding::new("ctrl-3", EdHeading3, Some("TyporrEditor")),
        KeyBinding::new("cmd-3", EdHeading3, Some("TyporrEditor")),
        KeyBinding::new("ctrl-4", EdHeading4, Some("TyporrEditor")),
        KeyBinding::new("cmd-4", EdHeading4, Some("TyporrEditor")),
        KeyBinding::new("ctrl-5", EdHeading5, Some("TyporrEditor")),
        KeyBinding::new("cmd-5", EdHeading5, Some("TyporrEditor")),
        KeyBinding::new("ctrl-6", EdHeading6, Some("TyporrEditor")),
        KeyBinding::new("cmd-6", EdHeading6, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-q", EdQuote, Some("TyporrEditor")),
        KeyBinding::new("cmd-alt-q", EdQuote, Some("TyporrEditor")),
        KeyBinding::new("cmd-shift-q", EdQuote, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-[", EdOrderedList, Some("TyporrEditor")),
        KeyBinding::new("ctrl-{", EdOrderedList, Some("TyporrEditor")),
        KeyBinding::new("cmd-alt-o", EdOrderedList, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-]", EdBulletList, Some("TyporrEditor")),
        KeyBinding::new("ctrl-}", EdBulletList, Some("TyporrEditor")),
        KeyBinding::new("cmd-alt-u", EdBulletList, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-8", EdBulletList, Some("TyporrEditor")),
        KeyBinding::new("cmd-shift-8", EdBulletList, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-9", EdTaskList, Some("TyporrEditor")),
        KeyBinding::new("cmd-alt-x", EdTaskList, Some("TyporrEditor")),
        KeyBinding::new("cmd-shift-9", EdTaskList, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-k", EdCodeBlock, Some("TyporrEditor")),
        KeyBinding::new("cmd-alt-c", EdCodeBlock, Some("TyporrEditor")),
        KeyBinding::new("ctrl-shift-m", EdMathBlock, Some("TyporrEditor")),
        KeyBinding::new("cmd-alt-b", EdMathBlock, Some("TyporrEditor")),
        KeyBinding::new("ctrl-t", EdTable, Some("TyporrEditor")),
        KeyBinding::new("cmd-alt-t", EdTable, Some("TyporrEditor")),
        KeyBinding::new("ctrl-alt-t", EdToc, Some("TyporrEditor")),
        KeyBinding::new("cmd-alt-i", EdToc, Some("TyporrEditor")),
    ]);
}

#[derive(Clone, Debug)]
pub enum EditorEvent {
    Changed,
    CursorMoved,
    SlashTriggered,
    Toast(String),
}

/// Mapping from a rendered GPUI `TextLayout` back into `DocumentBuffer` byte offsets.
#[derive(Clone)]
struct HitRegion {
    layout: TextLayout,
    /// For each displayed byte index `0..=display_len`, the corresponding buffer byte offset.
    /// Stored in `Rc<[usize]>` so painting & cache hits never clone or reallocate the vector.
    display_to_buf: Rc<[usize]>,
    /// Buffer range covered by this visual line/block.
    buf_range: Range<usize>,
    /// Painted window bounds of this visual line/block (used for accurate scroll sync & outline jump).
    bounds: Bounds<Pixels>,
}

/// High-refresh-rate smooth wheel scroll accumulator for discrete mouse wheel scrolling.
#[derive(Default)]
struct SmoothScrollState {
    active: bool,
    target_y: f32,
    last_step: Option<Instant>,
}

/// Framerate-independent critically-damped exponential decay step for smooth wheel scrolling.
/// Returns `(next_y, finished)`.
fn smooth_scroll_step(current_y: f32, target_y: f32, dt_secs: f32) -> (f32, bool) {
    let diff = target_y - current_y;
    if diff.abs() <= 0.35 {
        return (target_y, true);
    }
    let dt = dt_secs.clamp(0.001, 0.05);
    let alpha = 1.0 - (-18.0_f32 * dt).exp();
    let next_y = current_y + diff * alpha;
    if (target_y - next_y).abs() <= 0.35 {
        (target_y, true)
    } else {
        (next_y, false)
    }
}

#[derive(Clone, Copy, Debug)]
struct PendingScroll {
    byte_offset: usize,
    top_margin_px: f32,
    attempts_left: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RenderCacheKey {
    revision: u64,
    appearance: crate::theme::Appearance,
    font_preset: crate::prefs::FontPreset,
    font_size_bits: u32,
    line_height_bits: u32,
    focus_mode: bool,
}

#[derive(Default)]
struct RenderCache {
    key: Option<RenderCacheKey>,
    /// Cached syntax highlighting spans per CodeBlock `block_idx` (recomputed only when text changes).
    code_highlights: HashMap<usize, Vec<HighlightSpan>>,
    /// Cached inactive line `(display, runs, display_to_buf)` keyed by `(start, end, style_tag)`.
    lines: HashMap<(usize, usize, u8), (SharedString, Vec<TextRun>, Rc<[usize]>)>,
    /// Cached rendered GFM table cells keyed by `(block_idx, is_header, row_idx, col_idx)`.
    table_cells: HashMap<(usize, bool, usize, usize), (SharedString, Vec<TextRun>)>,
}

impl RenderCache {
    fn ensure_valid(&mut self, key: RenderCacheKey) {
        if self.key != Some(key) {
            if self.key.map(|k| k.revision) != Some(key.revision) {
                self.code_highlights.clear();
            }
            self.lines.clear();
            self.table_cells.clear();
            self.key = Some(key);
        }
    }
}

/// Resolve the target vertical scroll offset in Default Mode for `byte_offset` using already-painted
/// `LayoutRegistry` bounds. Returns `None` if `registry` hasn't painted any lines yet.
fn resolve_default_scroll_y(
    reg: &LayoutRegistry,
    scroll_handle: &ScrollHandle,
    byte_offset: usize,
    top_margin_px: f32,
) -> Option<Pixels> {
    if reg.regions.is_empty() {
        return None;
    }
    let idx = reg.regions.partition_point(|r| r.buf_range.end < byte_offset);
    let target_region = reg.regions.get(idx).or_else(|| reg.regions.last())?;

    let screen_y = if byte_offset <= target_region.buf_range.start
        || target_region.display_to_buf.is_empty()
    {
        target_region.bounds.origin.y
    } else {
        let disp_idx = target_region
            .display_to_buf
            .partition_point(|&b| b < byte_offset)
            .min(target_region.display_to_buf.len().saturating_sub(1));
        target_region
            .layout
            .position_for_index(disp_idx)
            .map(|pt| pt.y)
            .unwrap_or(target_region.bounds.origin.y)
    };

    let viewport = scroll_handle.bounds();
    let cur_scroll_y = scroll_handle.offset().y;
    let content_y = screen_y - viewport.origin.y - cur_scroll_y;
    let max_scroll = scroll_handle.max_offset().y.max(px(0.0));
    Some((-(content_y - px(top_margin_px))).clamp(-max_scroll, px(0.0)))
}

impl HitRegion {
    fn buf_offset_for_display(&self, disp_idx: usize) -> usize {
        if self.display_to_buf.is_empty() {
            return self.buf_range.start;
        }
        let clamped = disp_idx.min(self.display_to_buf.len() - 1);
        self.display_to_buf[clamped]
    }
}

#[derive(Default)]
struct LayoutRegistry {
    regions: Vec<HitRegion>,
    cursor_bounds: Option<Bounds<Pixels>>,
    viewport_bounds: Option<Bounds<Pixels>>,
}

/// Custom element wrapping `StyledText` that registers its `TextLayout` for hit-testing,
/// culls off-screen glyph submission for sustained 120/144+ Hz scrolling, and paints the
/// crisp caret directly over wrapped text.
struct EditableLineElement {
    styled: StyledText,
    layout: TextLayout,
    display_to_buf: Rc<[usize]>,
    buf_range: Range<usize>,
    cursor_display_idx: Option<usize>,
    caret_color: Hsla,
    show_caret: bool,
    registry: Rc<RefCell<LayoutRegistry>>,
}

impl EditableLineElement {
    fn new(
        display_text: SharedString,
        runs: Vec<TextRun>,
        display_to_buf: impl Into<Rc<[usize]>>,
        buf_range: Range<usize>,
        cursor_display_idx: Option<usize>,
        caret_color: Hsla,
        show_caret: bool,
        registry: Rc<RefCell<LayoutRegistry>>,
    ) -> Self {
        let styled = StyledText::new(display_text).with_runs(runs);
        let layout = styled.layout().clone();
        Self {
            styled,
            layout,
            display_to_buf: display_to_buf.into(),
            buf_range,
            cursor_display_idx,
            caret_color,
            show_caret,
            registry,
        }
    }
}

impl Element for EditableLineElement {
    type RequestLayoutState = <StyledText as Element>::RequestLayoutState;
    type PrepaintState = <StyledText as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&gpui_kit::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.styled.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&gpui_kit::InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.styled.prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&gpui_kit::InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Viewport culling: skip expensive glyph & run quad submission for lines strictly
        // outside the visible scroll viewport (with a 180px overscan margin for fast 144Hz
        // scrolling), while still recording the zero-copy `HitRegion` for outline/scroll sync.
        let should_paint = self.cursor_display_idx.is_some()
            || match self.registry.borrow().viewport_bounds {
                Some(vp) if vp.size.height > px(0.0) => {
                    let overscan = px(180.0);
                    bounds.bottom() >= vp.top() - overscan
                        && bounds.top() <= vp.bottom() + overscan
                }
                _ => true,
            };

        if should_paint {
            self.styled
                .paint(id, inspector_id, bounds, request_layout, prepaint, window, cx);
        }

        let mut reg = self.registry.borrow_mut();
        reg.regions.push(HitRegion {
            layout: self.layout.clone(),
            display_to_buf: Rc::clone(&self.display_to_buf),
            buf_range: self.buf_range.clone(),
            bounds,
        });

        if let Some(disp_idx) = self.cursor_display_idx {
            let line_h = self.layout.line_height();
            let pos = self
                .layout
                .position_for_index(disp_idx)
                .unwrap_or(bounds.origin);
            let caret_bounds = Bounds::new(point(pos.x, pos.y + px(1.0)), size(px(2.0), (line_h - px(2.0)).max(px(12.0))));
            reg.cursor_bounds = Some(caret_bounds);
            if self.show_caret {
                window.paint_quad(fill(caret_bounds, self.caret_color));
            }
        }
    }
}

/// Invisible input bridge element that attaches GPUI's `EntityInputHandler` for IME
/// across the whole Markdown editor surface and resets the per-frame layout registry.
struct EditorInputBridge {
    editor: Entity<MarkdownEditor>,
    registry: Rc<RefCell<LayoutRegistry>>,
    scroll_handle: ScrollHandle,
}

impl Element for EditorInputBridge {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.registry.borrow_mut().regions.clear();
        self.registry.borrow_mut().cursor_bounds = None;
        let mut style = gpui_kit::Style::default();
        style.size.width = px(0.0).into();
        style.size.height = px(0.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) {
        let vp = self.scroll_handle.bounds();
        self.registry.borrow_mut().viewport_bounds = if vp.size.height > px(0.0) {
            Some(vp)
        } else {
            Some(bounds)
        };
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.editor.read(cx).focus_handle.clone();
        let ime_bounds = self
            .registry
            .borrow()
            .cursor_bounds
            .unwrap_or(bounds);
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(ime_bounds, self.editor.clone()),
            cx,
        );
    }
}

/// Overlay element mounted on the outer full-width Source Mode container so the vertical
/// scrollbar sits flush against the far-right window/pane border rather than hugging the
/// centered Markdown source text column.
struct SourceRightScrollbar {
    ctx_slot: Rc<RefCell<Option<EditorScrollbarContext>>>,
    max_fps: usize,
}

impl Element for SourceRightScrollbar {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        Some("source-right-scrollbar".into())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = gpui_kit::Style::default();
        style.position = gpui_kit::Position::Absolute;
        style.inset.top = px(0.0).into();
        style.inset.right = px(0.0).into();
        style.inset.bottom = px(0.0).into();
        style.inset.left = px(0.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let scroll_ctx = self.ctx_slot.borrow().clone()?;
        let content_size = scroll_ctx.content_size();
        let mut sb = Scrollbar::vertical(&scroll_ctx)
            .viewport_bounds(bounds)
            .scroll_size(content_size)
            .max_fps(self.max_fps)
            .into_any_element();
        sb.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
        Some(sb)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(sb) = prepaint.as_mut() {
            sb.paint(window, cx);
        }
    }
}

/// Trailing zero-size element inside Default Mode's scroll content. Because it paints AFTER all
/// `EditableLineElement`s have populated `LayoutRegistry`, it can resolve any pending byte-offset
/// scroll target (from Source -> Default mode switch or Outline/[TOC] click) to the exact content Y
/// and scroll `ScrollHandle` seamlessly in a single pass.
struct DefaultScrollSyncElement {
    registry: Rc<RefCell<LayoutRegistry>>,
    scroll_handle: ScrollHandle,
    pending: Rc<RefCell<Option<PendingScroll>>>,
}

impl Element for DefaultScrollSyncElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = gpui_kit::Style::default();
        style.size.width = px(0.0).into();
        style.size.height = px(0.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        _cx: &mut App,
    ) {
        let Some(mut req) = self.pending.borrow_mut().take() else {
            return;
        };
        let reg = self.registry.borrow();
        let Some(target_scroll_y) = resolve_default_scroll_y(
            &reg,
            &self.scroll_handle,
            req.byte_offset,
            req.top_margin_px,
        ) else {
            if req.attempts_left > 1 {
                req.attempts_left -= 1;
                *self.pending.borrow_mut() = Some(req);
                window.refresh();
            }
            return;
        };

        let cur_scroll_y = self.scroll_handle.offset().y;
        if (target_scroll_y - cur_scroll_y).abs() > px(2.0) {
            self.scroll_handle.set_offset(point(px(0.0), target_scroll_y));
            window.refresh();
        }
    }
}

/// Trailing zero-size element inside Source Mode's outer container. Because it paints AFTER
/// GPUI Kit's `Editor` finishes laying out its soft-wrapped `DisplayMap` and `line_height`,
/// it resolves any pending byte-offset scroll target (from Default -> Source mode switch or
/// Outline click) to the exact wrapped display row Y without jumping.
struct SourceScrollSyncElement {
    source_editor: Entity<EditorState>,
    pending: Rc<RefCell<Option<PendingScroll>>>,
    fallback_line_h: f64,
}

impl Element for SourceScrollSyncElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = gpui_kit::Style::default();
        style.size.width = px(0.0).into();
        style.size.height = px(0.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _window: &mut Window,
        _cx: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(mut req) = self.pending.borrow_mut().take() else {
            return;
        };

        let ed = self.source_editor.read(cx);
        let has_layout = ed.line_height().is_some();
        if !has_layout && req.attempts_left > 1 {
            req.attempts_left -= 1;
            *self.pending.borrow_mut() = Some(req);
            window.refresh();
            return;
        }

        let clamped = req.byte_offset.min(ed.text().len());
        let display_row = ed.display_map().offset_to_display_row(clamped, false);
        let line_h = ed
            .line_height()
            .map(|h| f64::from(f32::from(h)))
            .unwrap_or(self.fallback_line_h);
        let target_y = -((display_row as f64 * line_h) - f64::from(req.top_margin_px)).max(0.0);
        let cur_y = ed.scroll_y_f64();

        if (target_y - cur_y).abs() > 0.5 || req.attempts_left > 0 {
            let source_editor = self.source_editor.clone();
            window.defer(cx, move |_window, cx| {
                source_editor.update(cx, |ed, cx| {
                    ed.set_scroll_y_f64(target_y, cx);
                });
            });
        }
    }
}

/// View mode of the Markdown editor:
/// - `Default`: Typora-style live-rendered WYSIWYG Markdown that is directly editable in place
/// - `Source`: GPUI Kit 1.1 Rope + Tree-sitter Markdown source editor
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorViewMode {
    Default,
    Source,
}

/// The native GPUI Markdown Editor view supporting Default Mode (Typora-style editable live
/// preview with inline syntax expansion), Source Mode, and Focus Mode.
pub struct MarkdownEditor {
    pub buffer: DocumentBuffer,
    /// GPUI Kit 1.1 native Tree-sitter + Rope source-code editor used in Source Mode (`Ctrl+/`).
    pub source_editor: Entity<EditorState>,
    pub focus_handle: FocusHandle,
    pub scroll_handle: ScrollHandle,
    pub mode: EditorViewMode,
    pub focus_mode: bool,
    pub prefs: Preferences,
    pub palette: Palette,
    /// Directory containing the currently open Markdown file (used to resolve relative image paths).
    pub doc_dir: Option<PathBuf>,
    pub find_matches: Vec<Range<usize>>,
    pub active_match: Option<usize>,
    cursor_visible: bool,
    is_selecting: bool,
    syncing_source: bool,
    copied_code_block: Option<usize>,
    registry: Rc<RefCell<LayoutRegistry>>,
    render_cache: RenderCache,
    smooth_scroll: SmoothScrollState,
    source_scroll: Rc<RefCell<Option<EditorScrollbarContext>>>,
    pending_default_scroll: Rc<RefCell<Option<PendingScroll>>>,
    pending_source_scroll: Rc<RefCell<Option<PendingScroll>>>,
    _blink_task: Task<()>,
    _copy_reset_task: Task<()>,
    _source_sub: Subscription,
}

impl gpui_kit::EventEmitter<EditorEvent> for MarkdownEditor {}

impl MarkdownEditor {
    pub fn new(
        initial_text: impl Into<String>,
        prefs: Preferences,
        doc_dir: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_string: String = initial_text.into();
        let palette = Palette::for_appearance(prefs.appearance);
        let focus_handle = cx.focus_handle();
        let mode = EditorViewMode::Default;

        let source_scroll: Rc<RefCell<Option<EditorScrollbarContext>>> = Rc::new(RefCell::new(None));
        let source_scroll_capture = source_scroll.clone();

        let source_editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language("markdown")
                .soft_wrap(true)
                .line_number(false)
                .searchable(true)
                .default_value(initial_string.clone());
            // Capture the live `EditorScrollbarContext` (which implements `ScrollbarHandle`)
            // and suppress the inner narrow scrollbar so our outer full-width
            // `SourceRightScrollbar` draws flush against the far-right window/pane edge!
            state.set_scrollbar_renderer(Some(Rc::new(move |ctx, _window, _cx| {
                *source_scroll_capture.borrow_mut() = Some(ctx);
                div().into_any_element()
            })));
            state
        });

        let source_sub = cx.subscribe(&source_editor, |this, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) && !this.syncing_source && this.mode == EditorViewMode::Source {
                let updated = state.read(cx).value().to_string();
                if updated != this.buffer.text() {
                    let full = 0..this.buffer.len();
                    this.buffer.replace_range(full, &updated, true);
                    cx.emit(EditorEvent::Changed);
                    cx.notify();
                }
            }
        });

        let mut this = Self {
            buffer: DocumentBuffer::new(initial_string),
            source_editor,
            focus_handle,
            scroll_handle: ScrollHandle::new(),
            mode,
            focus_mode: prefs.focus,
            prefs,
            palette,
            doc_dir,
            find_matches: Vec::new(),
            active_match: None,
            cursor_visible: true,
            is_selecting: false,
            syncing_source: false,
            copied_code_block: None,
            registry: Rc::new(RefCell::new(LayoutRegistry::default())),
            render_cache: RenderCache::default(),
            smooth_scroll: SmoothScrollState::default(),
            source_scroll,
            pending_default_scroll: Rc::new(RefCell::new(None)),
            pending_source_scroll: Rc::new(RefCell::new(None)),
            _blink_task: Task::ready(()),
            _copy_reset_task: Task::ready(()),
            _source_sub: source_sub,
        };
        this.restart_blink(cx);
        this
    }

    pub fn sync_prefs(&mut self, prefs: Preferences, cx: &mut Context<Self>) {
        self.palette = Palette::for_appearance(prefs.appearance);
        self.focus_mode = prefs.focus;
        self.prefs = prefs;
        cx.notify();
    }

    pub fn set_doc_dir(&mut self, doc_dir: Option<PathBuf>) {
        self.doc_dir = doc_dir;
    }

    /// Capture the exact document byte offset currently visible at the top of Default Mode's viewport.
    fn capture_default_anchor(&self) -> (usize, f32) {
        if self.scroll_handle.offset().y >= px(-2.0) {
            return (0, 0.0);
        }
        let reg = self.registry.borrow();
        let viewport = self.scroll_handle.bounds();
        let top_y = viewport.origin.y + px(28.0);

        let idx = reg.regions.partition_point(|r| r.bounds.bottom() < top_y);
        if let Some(region) = reg.regions.get(idx) {
            if region.bounds.origin.y >= top_y {
                return (region.buf_range.start, 0.0);
            }
            let disp_idx = match region
                .layout
                .index_for_position(point(region.bounds.origin.x, top_y))
            {
                Ok(i) | Err(i) => i,
            };
            let offset = region.buf_offset_for_display(disp_idx);
            let line_top = region
                .layout
                .position_for_index(disp_idx)
                .map(|pt| pt.y)
                .unwrap_or(region.bounds.origin.y);
            let sub_px = f32::from((top_y - line_top).max(px(0.0)));
            return (offset, sub_px);
        }
        (self.buffer.cursor(), 0.0)
    }

    /// Capture the exact document byte offset currently visible at the top of Source Mode's viewport.
    fn capture_source_anchor(&self, cx: &App) -> (usize, f32) {
        let ed = self.source_editor.read(cx);
        let scroll_y = ed.scroll_y_f64();
        if scroll_y >= -2.0 {
            return (0, 0.0);
        }
        let line_h = ed
            .line_height()
            .map(|h| f64::from(f32::from(h)))
            .unwrap_or_else(|| f64::from((self.prefs.source_font_size * self.prefs.line_height).round()));
        let top_row = if line_h > 1.0 {
            ((-scroll_y) / line_h).max(0.0).floor() as usize
        } else {
            ed.visible_row_range().map(|r| r.start).unwrap_or(0)
        };
        let sub_px = if line_h > 1.0 {
            ((-scroll_y) - (top_row as f64 * line_h)).max(0.0) as f32
        } else {
            0.0
        };
        let byte_offset = ed.display_map().display_row_column_to_offset(top_row, 0);
        (byte_offset, sub_px)
    }

    pub fn set_mode(&mut self, mode: EditorViewMode, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_smooth_scroll();
        if mode == EditorViewMode::Source && self.mode != EditorViewMode::Source {
            // Capture current Default Mode viewing position BEFORE switching to Source Mode.
            let (anchor_offset, sub_px) = self.capture_default_anchor();
            let text = self.buffer.text().to_string();
            let cur_cursor = self.buffer.cursor().min(text.len());
            let fallback_lh = f64::from((self.prefs.source_font_size * self.prefs.line_height).round());

            self.syncing_source = true;
            self.source_editor.update(cx, |ed, cx| {
                if ed.value().as_ref() != text.as_str() {
                    ed.set_value(text, window, cx);
                }
                let clamped_cursor = cur_cursor.min(ed.text().len());
                ed.set_selected_range(clamped_cursor..clamped_cursor, cx);

                // Apply an immediate scroll estimate so there is zero jump to top on frame 1;
                // `SourceScrollSyncElement` refines it after wrap layout completes.
                let clamped_anchor = anchor_offset.min(ed.text().len());
                let display_row = ed.display_map().offset_to_display_row(clamped_anchor, false);
                let line_h = ed
                    .line_height()
                    .map(|h| f64::from(f32::from(h)))
                    .unwrap_or(fallback_lh);
                let target_y = -((display_row as f64 * line_h) + f64::from(sub_px)).max(0.0);
                ed.set_scroll_y_f64(target_y, cx);
                ed.focus(window, cx);
            });
            self.syncing_source = false;

            *self.pending_source_scroll.borrow_mut() = Some(PendingScroll {
                byte_offset: anchor_offset,
                top_margin_px: -sub_px,
                attempts_left: 3,
            });
            *self.pending_default_scroll.borrow_mut() = None;
        } else if mode != EditorViewMode::Source && self.mode == EditorViewMode::Source {
            // Capture current Source Mode viewing position BEFORE switching to Default Mode.
            let (anchor_offset, sub_px) = self.capture_source_anchor(cx);
            let (text, src_cursor) = {
                let ed = self.source_editor.read(cx);
                (ed.value().to_string(), ed.cursor())
            };
            if text != self.buffer.text() {
                let full = 0..self.buffer.len();
                self.buffer.replace_range(full, &text, false);
            }
            self.buffer.set_cursor(src_cursor.min(self.buffer.len()));
            self.focus_handle.focus(window, cx);

            *self.pending_default_scroll.borrow_mut() = Some(PendingScroll {
                byte_offset: anchor_offset,
                top_margin_px: (28.0 - sub_px).max(0.0),
                attempts_left: 3,
            });
            *self.pending_source_scroll.borrow_mut() = None;
        }
        self.mode = mode;
        self.restart_blink(cx);
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn set_text(&mut self, text: String, cx: &mut Context<Self>) {
        self.buffer.reset_text(text);
        self.find_matches.clear();
        self.active_match = None;
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus_handle.focus(window, cx);
    }

    /// Move cursor to `offset` without forcing a viewport jump (used for in-place block edits).
    pub fn jump_to_offset(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.buffer.set_cursor(offset);
        self.restart_blink(cx);
        cx.emit(EditorEvent::CursorMoved);
        cx.notify();
    }

    fn cancel_smooth_scroll(&mut self) {
        self.smooth_scroll.active = false;
        self.smooth_scroll.last_step = None;
    }

    fn on_default_scroll(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Precision trackpad / touch gestures deliver smooth pixel deltas natively;
        // let GPUI's scroll container apply them directly with zero added latency.
        if matches!(event.delta, ScrollDelta::Pixels(_)) {
            self.cancel_smooth_scroll();
            return;
        }

        let line_h = (self.prefs.font_size * self.prefs.line_height).round();
        let delta_y = f32::from(event.delta.pixel_delta(px(line_h)).y);
        if delta_y.abs() < 0.01 {
            return;
        }

        let current_y = f32::from(self.scroll_handle.offset().y);
        let max_scroll = f32::from(self.scroll_handle.max_offset().y).max(0.0);
        if max_scroll <= 0.5 {
            self.cancel_smooth_scroll();
            return;
        }

        if !self.smooth_scroll.active {
            self.smooth_scroll.target_y = current_y;
        }
        self.smooth_scroll.target_y = (self.smooth_scroll.target_y + delta_y).clamp(-max_scroll, 0.0);
        cx.stop_propagation();

        if !self.smooth_scroll.active {
            self.smooth_scroll.active = true;
            self.smooth_scroll.last_step = Some(Instant::now());
            self.schedule_smooth_scroll_frame(window, cx);
        }
    }

    fn schedule_smooth_scroll_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.on_next_frame(window, |this, window, cx| {
            this.tick_smooth_scroll(window, cx);
        });
    }

    fn tick_smooth_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.smooth_scroll.active || self.mode != EditorViewMode::Default {
            self.cancel_smooth_scroll();
            return;
        }

        let now = Instant::now();
        let min_interval = self
            .prefs
            .refresh_rate
            .frame_interval(window.refresh_interval(cx));
        let elapsed = self
            .smooth_scroll
            .last_step
            .map(|t| now.saturating_duration_since(t))
            .unwrap_or(min_interval);

        // Respect the user's chosen FPS tier (60 / 90 / 120 / 144 / Native) with a tiny
        // sub-millisecond tolerance so VSync jitter never halves the effective refresh rate.
        if elapsed + Duration::from_micros(600) < min_interval {
            self.schedule_smooth_scroll_frame(window, cx);
            return;
        }

        let current_y = f32::from(self.scroll_handle.offset().y);
        let max_scroll = f32::from(self.scroll_handle.max_offset().y).max(0.0);
        let target_y = self.smooth_scroll.target_y.clamp(-max_scroll, 0.0);
        self.smooth_scroll.target_y = target_y;

        let (next_y, finished) = smooth_scroll_step(current_y, target_y, elapsed.as_secs_f32());
        self.scroll_handle.set_offset(point(px(0.0), px(next_y)));
        self.smooth_scroll.last_step = Some(now);
        window.refresh();

        if finished {
            self.cancel_smooth_scroll();
        } else {
            self.schedule_smooth_scroll_frame(window, cx);
        }
    }

    /// Navigate and scroll smoothly & instantaneously to `offset` in BOTH Default Mode and
    /// Source Mode (used by Outline heading clicks and `[TOC]` links).
    pub fn scroll_to_offset(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_smooth_scroll();
        let clamped = offset.min(self.buffer.len());
        self.buffer.set_cursor(clamped);

        if self.mode == EditorViewMode::Source {
            let fallback_lh = f64::from((self.prefs.source_font_size * self.prefs.line_height).round());
            let mut has_layout = false;
            self.source_editor.update(cx, |ed, cx| {
                let target = clamped.min(ed.text().len());
                ed.set_selected_range(target..target, cx);
                let display_row = ed.display_map().offset_to_display_row(target, false);
                let line_h = ed
                    .line_height()
                    .map(|h| {
                        has_layout = true;
                        f64::from(f32::from(h))
                    })
                    .unwrap_or(fallback_lh);
                let target_y = -((display_row as f64 * line_h) - 16.0).max(0.0);
                ed.set_scroll_y_f64(target_y, cx);
                ed.focus(window, cx);
            });
            // Only schedule a deferred correction if Source Mode hasn't laid out yet.
            if !has_layout {
                *self.pending_source_scroll.borrow_mut() = Some(PendingScroll {
                    byte_offset: clamped,
                    top_margin_px: 16.0,
                    attempts_left: 2,
                });
            } else {
                *self.pending_source_scroll.borrow_mut() = None;
            }
        } else {
            self.focus_handle.focus(window, cx);
            // Apply scroll IMMEDIATELY using the live LayoutRegistry so Outline jumps happen in
            // 1 single frame with zero double-render lag! Keep a tiny correction guard only if
            // expanding/collapsing an interactive block above shifted layout by >2px.
            let jumped_now = {
                let reg = self.registry.borrow();
                if let Some(target_y) =
                    resolve_default_scroll_y(&reg, &self.scroll_handle, clamped, 28.0)
                {
                    self.scroll_handle.set_offset(point(px(0.0), target_y));
                    true
                } else {
                    false
                }
            };
            *self.pending_default_scroll.borrow_mut() = Some(PendingScroll {
                byte_offset: clamped,
                top_margin_px: 28.0,
                attempts_left: if jumped_now { 1 } else { 2 },
            });
        }

        self.restart_blink(cx);
        cx.emit(EditorEvent::CursorMoved);
        cx.notify();
    }

    pub fn update_find(&mut self, query: &str, opts: &FindOptions, cx: &mut Context<Self>) {
        self.find_matches = self.buffer.find_all(query, opts);
        if self.find_matches.is_empty() {
            self.active_match = None;
        } else {
            let cur = self.buffer.cursor();
            let idx = self
                .find_matches
                .iter()
                .position(|r| r.start >= cur)
                .unwrap_or(0);
            self.active_match = Some(idx);
            let r = self.find_matches[idx].clone();
            self.buffer.set_selection(r, false);
        }
        cx.notify();
    }

    pub fn step_find(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.find_matches.is_empty() {
            return;
        }
        let len = self.find_matches.len() as isize;
        let current = self.active_match.unwrap_or(0) as isize;
        let next = (current + delta).rem_euclid(len) as usize;
        self.active_match = Some(next);
        let r = self.find_matches[next].clone();
        self.buffer.set_selection(r, false);
        cx.emit(EditorEvent::CursorMoved);
        cx.notify();
    }

    pub fn replace_current_match(&mut self, query: &str, replacement: &str, opts: &FindOptions, cx: &mut Context<Self>) {
        if let Some(idx) = self.active_match {
            if let Some(range) = self.find_matches.get(idx).cloned() {
                self.buffer.replace_range(range, replacement, false);
                cx.emit(EditorEvent::Changed);
                self.update_find(query, opts, cx);
            }
        }
    }

    pub fn replace_all_matches(&mut self, query: &str, replacement: &str, opts: &FindOptions, cx: &mut Context<Self>) -> usize {
        let count = self.buffer.replace_all_matches(query, replacement, opts);
        if count > 0 {
            cx.emit(EditorEvent::Changed);
        }
        self.update_find(query, opts, cx);
        count
    }

    pub fn clear_find(&mut self, cx: &mut Context<Self>) {
        self.find_matches.clear();
        self.active_match = None;
        cx.notify();
    }

    pub fn insert_snippet(&mut self, snippet: &str, cursor_offset: usize, cx: &mut Context<Self>) {
        self.buffer.replace_current_line_with_snippet(snippet, cursor_offset);
        self.restart_blink(cx);
        cx.emit(EditorEvent::Changed);
        cx.notify();
    }

    fn restart_blink(&mut self, cx: &mut Context<Self>) {
        self.cursor_visible = true;
        if self.mode != EditorViewMode::Default {
            self._blink_task = Task::ready(());
            return;
        }
        self._blink_task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(530))
                    .await;
                let res = this.update(cx, |editor, cx| {
                    if editor.mode != EditorViewMode::Default {
                        return false;
                    }
                    editor.cursor_visible = !editor.cursor_visible;
                    cx.notify();
                    true
                });
                if !matches!(res, Ok(true)) {
                    break;
                }
            }
        });
    }

    fn hit_test(&self, pos: Point<Pixels>) -> usize {
        let reg = self.registry.borrow();
        if reg.regions.is_empty() {
            return self.buffer.len();
        }
        let mut best_region: Option<&HitRegion> = None;
        let mut best_dist = f32::INFINITY;
        for region in &reg.regions {
            let b = region.layout.bounds();
            if pos.y >= b.top() && pos.y <= b.bottom() {
                best_region = Some(region);
                break;
            }
            let dist = if pos.y < b.top() {
                f32::from(b.top() - pos.y)
            } else {
                f32::from(pos.y - b.bottom())
            };
            if dist < best_dist {
                best_dist = dist;
                best_region = Some(region);
            }
        }
        if let Some(region) = best_region {
            let disp_idx = match region.layout.index_for_position(pos) {
                Ok(i) | Err(i) => i,
            };
            region.buf_offset_for_display(disp_idx)
        } else {
            self.buffer.len()
        }
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_smooth_scroll();
        self.focus_handle.focus(window, cx);
        self.is_selecting = true;
        let offset = self.hit_test(event.position);
        if event.modifiers.shift {
            self.buffer.select_to(offset);
        } else {
            self.buffer.set_cursor(offset);
        }
        self.restart_blink(cx);
        cx.emit(EditorEvent::CursorMoved);
        cx.notify();
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            let offset = self.hit_test(event.position);
            if offset != self.buffer.cursor() {
                self.buffer.select_to(offset);
                cx.emit(EditorEvent::CursorMoved);
                cx.notify();
            }
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _cx: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn editable(&self) -> bool {
        true
    }

    fn after_edit(&mut self, cx: &mut Context<Self>) {
        self.restart_blink(cx);
        cx.emit(EditorEvent::Changed);
        cx.emit(EditorEvent::CursorMoved);
        cx.notify();
    }

    fn after_move(&mut self, cx: &mut Context<Self>) {
        self.restart_blink(cx);
        cx.emit(EditorEvent::CursorMoved);
        cx.notify();
    }

    // Action handlers
    fn backspace(&mut self, _: &EdBackspace, _w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        self.buffer.backspace();
        self.after_edit(cx);
    }
    fn delete(&mut self, _: &EdDelete, _w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        self.buffer.delete();
        self.after_edit(cx);
    }
    fn enter(&mut self, _: &EdEnter, _w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        self.buffer.smart_enter();
        self.after_edit(cx);
    }
    fn tab(&mut self, _: &EdTab, _w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        self.buffer.indent_line(false);
        self.after_edit(cx);
    }
    fn shift_tab(&mut self, _: &EdShiftTab, _w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        self.buffer.indent_line(true);
        self.after_edit(cx);
    }
    fn left(&mut self, _: &EdLeft, _w: &mut Window, cx: &mut Context<Self>) {
        let sel = self.buffer.selection();
        if sel.is_empty() {
            let prev = self.buffer.previous_boundary(self.buffer.cursor());
            self.buffer.set_cursor(prev);
        } else {
            self.buffer.set_cursor(sel.start);
        }
        self.after_move(cx);
    }
    fn right(&mut self, _: &EdRight, _w: &mut Window, cx: &mut Context<Self>) {
        let sel = self.buffer.selection();
        if sel.is_empty() {
            let next = self.buffer.next_boundary(self.buffer.cursor());
            self.buffer.set_cursor(next);
        } else {
            self.buffer.set_cursor(sel.end);
        }
        self.after_move(cx);
    }
    fn up(&mut self, _: &EdUp, _w: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_up(false);
        self.after_move(cx);
    }
    fn down(&mut self, _: &EdDown, _w: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_down(false);
        self.after_move(cx);
    }
    fn word_left(&mut self, _: &EdWordLeft, _w: &mut Window, cx: &mut Context<Self>) {
        let prev = self.buffer.previous_word_boundary(self.buffer.cursor());
        self.buffer.set_cursor(prev);
        self.after_move(cx);
    }
    fn word_right(&mut self, _: &EdWordRight, _w: &mut Window, cx: &mut Context<Self>) {
        let next = self.buffer.next_word_boundary(self.buffer.cursor());
        self.buffer.set_cursor(next);
        self.after_move(cx);
    }
    fn select_left(&mut self, _: &EdSelectLeft, _w: &mut Window, cx: &mut Context<Self>) {
        let prev = self.buffer.previous_boundary(self.buffer.cursor());
        self.buffer.select_to(prev);
        self.after_move(cx);
    }
    fn select_right(&mut self, _: &EdSelectRight, _w: &mut Window, cx: &mut Context<Self>) {
        let next = self.buffer.next_boundary(self.buffer.cursor());
        self.buffer.select_to(next);
        self.after_move(cx);
    }
    fn select_up(&mut self, _: &EdSelectUp, _w: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_up(true);
        self.after_move(cx);
    }
    fn select_down(&mut self, _: &EdSelectDown, _w: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_down(true);
        self.after_move(cx);
    }
    fn home(&mut self, _: &EdHome, _w: &mut Window, cx: &mut Context<Self>) {
        let lr = self.buffer.line_range_at(self.buffer.cursor());
        self.buffer.set_cursor(lr.start);
        self.after_move(cx);
    }
    fn end(&mut self, _: &EdEnd, _w: &mut Window, cx: &mut Context<Self>) {
        let lr = self.buffer.line_range_at(self.buffer.cursor());
        self.buffer.set_cursor(lr.end);
        self.after_move(cx);
    }
    fn select_all(&mut self, _: &EdSelectAll, _w: &mut Window, cx: &mut Context<Self>) {
        self.buffer.select_all();
        self.after_move(cx);
    }
    fn undo(&mut self, _: &EdUndo, _w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        if self.buffer.undo() {
            self.after_edit(cx);
        }
    }
    fn redo(&mut self, _: &EdRedo, _w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        if self.buffer.redo() {
            self.after_edit(cx);
        }
    }
    fn copy(&mut self, _: &EdCopy, _w: &mut Window, cx: &mut Context<Self>) {
        if !self.buffer.selection().is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.buffer.selected_text().to_string()));
        }
    }
    fn cut(&mut self, _: &EdCut, _w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        if !self.buffer.selection().is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.buffer.selected_text().to_string()));
            let sel = self.buffer.selection();
            self.buffer.replace_range(sel, "", false);
            self.after_edit(cx);
        }
    }
    fn paste(&mut self, _: &EdPaste, _w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
            let normalized = text.replace("\r\n", "\n");
            let sel = self.buffer.selection();
            self.buffer.replace_range(sel, &normalized, false);
            self.after_edit(cx);
        }
    }

    pub fn apply_inline(&mut self, open: &str, close: &str, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        self.buffer.toggle_inline_wrap(open, close);
        self.after_edit(cx);
    }
    pub fn apply_link(&mut self, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        self.buffer.insert_link();
        self.after_edit(cx);
    }
    pub fn apply_image(&mut self, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        let sel = self.buffer.selection();
        if sel.is_empty() {
            let start = sel.start;
            self.buffer.replace_range(sel, "![]()", false);
            self.buffer.set_cursor(start + 4);
        } else {
            let alt = self.buffer.selected_text().to_string();
            let start = sel.start;
            let replacement = format!("![{alt}]()");
            let cursor_pos = start + replacement.len() - 1;
            self.buffer.replace_range(sel, &replacement, false);
            self.buffer.set_cursor(cursor_pos);
        }
        self.after_edit(cx);
    }
    pub fn apply_heading(&mut self, level: u8, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        self.buffer.set_heading(level);
        self.after_edit(cx);
    }
    pub fn apply_prefix(&mut self, prefix: &str, cx: &mut Context<Self>) {
        if !self.editable() { return; }
        self.buffer.toggle_line_prefix(prefix);
        self.after_edit(cx);
    }

    fn copy_code_block(&mut self, block_idx: usize, code: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(code));
        self.copied_code_block = Some(block_idx);
        let msg = t(self.prefs.language, "已复制代码", "Code copied").to_string();
        cx.emit(EditorEvent::Toast(msg));
        cx.notify();
        self._copy_reset_task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(1500)).await;
            let _ = this.update(cx, |ed, cx| {
                if ed.copied_code_block == Some(block_idx) {
                    ed.copied_code_block = None;
                    cx.notify();
                }
            });
        });
    }
}

impl Focusable for MarkdownEditor {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for MarkdownEditor {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.buffer.range_from_utf16(&range_utf16);
        actual_range.replace(self.buffer.range_to_utf16(&range));
        Some(self.buffer.text()[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let sel = self.buffer.selection();
        Some(UTF16Selection {
            range: self.buffer.range_to_utf16(&sel),
            reversed: self.buffer.selection_reversed(),
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.buffer.range_from_utf16(&range_utf16);
        self.buffer.set_selection(range, false);
        self.after_move(cx);
    }

    fn text_length_utf16(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<usize> {
        Some(self.buffer.len_utf16())
    }

    fn marked_text_range(&self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<Range<usize>> {
        self.buffer.marked_range().map(|r| self.buffer.range_to_utf16(&r))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.buffer.set_marked_range(None);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable() {
            return;
        }
        let range = range_utf16
            .as_ref()
            .map(|r| self.buffer.range_from_utf16(r))
            .or_else(|| self.buffer.marked_range())
            .unwrap_or_else(|| self.buffer.selection());
        self.buffer.replace_range(range, new_text, new_text.len() <= 4);

        // Trigger slash command palette when user types `/` on an otherwise empty line
        if new_text == "/" && self.mode == EditorViewMode::Default {
            let lr = self.buffer.line_range_at(self.buffer.cursor());
            if self.buffer.text()[lr].trim() == "/" {
                cx.emit(EditorEvent::SlashTriggered);
            }
        }
        self.after_edit(cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable() {
            return;
        }
        let range = range_utf16.as_ref().map(|r| self.buffer.range_from_utf16(r));
        let rel_sel = new_selected_range_utf16.as_ref().map(|r| {
            let mut u16_count = 0usize;
            let mut start_u8 = 0usize;
            let mut end_u8 = new_text.len();
            let mut found_start = false;
            for (b_idx, ch) in new_text.char_indices() {
                if !found_start && u16_count >= r.start {
                    start_u8 = b_idx;
                    found_start = true;
                }
                if u16_count >= r.end {
                    end_u8 = b_idx;
                    break;
                }
                u16_count += ch.len_utf16();
            }
            if !found_start {
                start_u8 = new_text.len();
            }
            start_u8..end_u8
        });
        self.buffer.replace_and_mark(range, new_text, rel_sel);
        self.after_edit(cx);
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(self.registry.borrow().cursor_bounds.unwrap_or(bounds))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let offset = self.hit_test(point);
        Some(self.buffer.offset_to_utf16(offset))
    }
}

/// Composed inline formatting state accumulated while walking the recursive `InlineSpan` tree.
/// Allows arbitrary nesting such as `**单一依赖 \`gpui-kit = "1.1.0"\` 与 \`Root\` 架构**`,
/// `[**bold link** with \`code\`](url)`, `~~**deleted bold**~~`, etc.
#[derive(Clone, Copy, Debug, Default)]
struct InlineStyle {
    bold: bool,
    italic: bool,
    code: bool,
    math: bool,
    strike: bool,
    highlight: bool,
    underline: bool,
    link: bool,
    image: bool,
    footnote: bool,
}

impl InlineStyle {
    fn with_kind(mut self, kind: &InlineKind) -> Self {
        match kind {
            InlineKind::Bold => self.bold = true,
            InlineKind::Italic => self.italic = true,
            InlineKind::BoldItalic => {
                self.bold = true;
                self.italic = true;
            }
            InlineKind::Code | InlineKind::Kbd => self.code = true,
            InlineKind::Math => self.math = true,
            InlineKind::Strike => self.strike = true,
            InlineKind::Highlight => self.highlight = true,
            InlineKind::Underline => self.underline = true,
            InlineKind::Link { .. } => self.link = true,
            InlineKind::Image { .. } => self.image = true,
            InlineKind::FootnoteRef { .. } => self.footnote = true,
            InlineKind::Escape | InlineKind::LineBreak => {}
        }
        self
    }

    fn resolve(
        self,
        base_font: &Font,
        serif_font: &Font,
        mono_font: &Font,
        base_color: Hsla,
        palette: Palette,
    ) -> (Font, Hsla, Option<Hsla>, Option<UnderlineStyle>, Option<StrikethroughStyle>) {
        let mut font = if self.code {
            mono_font.clone()
        } else if self.math {
            serif_font.clone()
        } else {
            base_font.clone()
        };

        if self.bold || self.footnote {
            font.weight = if self.bold {
                FontWeight::BOLD
            } else if font.weight == FontWeight::NORMAL {
                FontWeight::SEMIBOLD
            } else {
                font.weight
            };
        }
        if self.italic || self.math {
            font.style = FontStyle::Italic;
        }

        let color = if self.link || self.footnote {
            palette.primary
        } else if self.image {
            palette.primary
        } else if self.strike {
            palette.muted_foreground
        } else {
            base_color
        };

        let bg = if self.code {
            Some(palette.inline_code_bg())
        } else if self.highlight {
            Some(palette.highlight_bg())
        } else {
            None
        };

        let ul = if self.link {
            Some(UnderlineStyle {
                thickness: px(1.0),
                color: Some(with_alpha(palette.primary, 0.7)),
                wavy: false,
            })
        } else if self.underline {
            Some(UnderlineStyle {
                thickness: px(1.0),
                color: Some(color),
                wavy: false,
            })
        } else {
            None
        };

        let st = if self.strike {
            Some(StrikethroughStyle {
                thickness: px(1.2),
                color: Some(palette.muted_foreground),
            })
        } else {
            None
        };

        (font, color, bg, ul, st)
    }
}

type RawRun = (
    Range<usize>,
    Font,
    Hsla,
    Option<Hsla>,
    Option<UnderlineStyle>,
    Option<StrikethroughStyle>,
);

/// Build an inline-styled display line with TypeDown's signature inline syntax expansion
/// and full recursive style composition for nested Markdown syntax.
#[allow(clippy::too_many_arguments)]
fn build_inline_line(
    full_text: &str,
    range: Range<usize>,
    cursor: usize,
    selection: &Range<usize>,
    find_matches: &[Range<usize>],
    active_match: Option<usize>,
    marked_range: Option<&Range<usize>>,
    base_font: Font,
    serif_font: Font,
    mono_font: Font,
    base_color: Hsla,
    palette: Palette,
    allow_expand: bool,
    reveal_prefix_len: usize,
) -> (SharedString, Vec<TextRun>, Vec<usize>, Option<usize>) {
    let slice = &full_text[range.clone()];
    if slice.is_empty() {
        let cursor_idx = if cursor == range.start { Some(0) } else { None };
        // Use a single zero-width-like space run so GPUI still gives the empty line full line-height
        let display = SharedString::from(" ");
        let run = TextRun {
            len: 1,
            font: base_font,
            color: with_alpha(base_color, 0.0),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        return (display, vec![run], vec![range.start, range.start], cursor_idx);
    }

    let mut display = String::with_capacity(slice.len());
    let mut display_to_buf = Vec::with_capacity(slice.len() + 1);
    let mut raw_runs: Vec<RawRun> = Vec::new();

    // Optional revealed block prefix (e.g. `# ` on an active heading)
    let prefix_end = reveal_prefix_len.min(slice.len());
    if prefix_end > 0 {
        let start_d = display.len();
        append_mapped(&mut display, &mut display_to_buf, &slice[..prefix_end], range.start);
        let end_d = display.len();
        raw_runs.push((
            start_d..end_d,
            Font { weight: FontWeight::NORMAL, style: FontStyle::Normal, ..base_font.clone() },
            palette.muted_foreground,
            None,
            None,
            None,
        ));
    }

    let body_slice = &slice[prefix_end..];
    let body_base = range.start + prefix_end;
    let spans: Vec<InlineSpan> = parse_inline_spans(body_slice);

    emit_inline_spans(
        body_slice,
        body_base,
        0..body_slice.len(),
        &spans,
        InlineStyle::default(),
        cursor,
        selection,
        &base_font,
        &serif_font,
        &mono_font,
        base_color,
        palette,
        allow_expand,
        &mut display,
        &mut display_to_buf,
        &mut raw_runs,
    );

    display_to_buf.push(range.end);

    if display.is_empty() {
        display.push(' ');
        display_to_buf = vec![range.start, range.end];
        raw_runs.push((0..1, base_font.clone(), with_alpha(base_color, 0.0), None, None, None));
    }

    let cursor_idx = if cursor >= range.start && cursor <= range.end {
        Some(buf_to_display(&display_to_buf, cursor))
    } else {
        None
    };

    // Apply selection, find matches, and IME marked underlines onto the display runs
    let runs = apply_overlays_to_runs(
        &display,
        &display_to_buf,
        raw_runs,
        selection,
        find_matches,
        active_match,
        marked_range,
        palette,
    );

    (display.into(), runs, display_to_buf, cursor_idx)
}

#[allow(clippy::too_many_arguments)]
fn emit_inline_spans(
    body_slice: &str,
    body_base: usize,
    seg_range: Range<usize>,
    spans: &[InlineSpan],
    style: InlineStyle,
    cursor: usize,
    selection: &Range<usize>,
    base_font: &Font,
    serif_font: &Font,
    mono_font: &Font,
    base_color: Hsla,
    palette: Palette,
    allow_expand: bool,
    display: &mut String,
    display_to_buf: &mut Vec<usize>,
    raw_runs: &mut Vec<RawRun>,
) {
    let mut pos = seg_range.start;
    let (plain_font, plain_color, plain_bg, plain_ul, plain_st) =
        style.resolve(base_font, serif_font, mono_font, base_color, palette);

    for span in spans {
        if span.full_range.start > pos {
            let seg = &body_slice[pos..span.full_range.start];
            let s = display.len();
            append_mapped(display, display_to_buf, seg, body_base + pos);
            let e = display.len();
            raw_runs.push((s..e, plain_font.clone(), plain_color, plain_bg, plain_ul, plain_st));
        }

        let abs_start = body_base + span.full_range.start;
        let abs_end = body_base + span.full_range.end;
        let cursor_inside = allow_expand
            && ((cursor >= abs_start && cursor <= abs_end)
                || (!selection.is_empty() && selection.start < abs_end && selection.end > abs_start));

        let child_style = style.with_kind(&span.kind);
        let open_delim = &body_slice[span.full_range.start..span.inner_range.start];
        let inner_text = &body_slice[span.inner_range.clone()];
        let close_delim = &body_slice[span.inner_range.end..span.full_range.end];

        if cursor_inside && !open_delim.is_empty() {
            let s = display.len();
            append_mapped(display, display_to_buf, open_delim, abs_start);
            let e = display.len();
            raw_runs.push((
                s..e,
                Font { weight: FontWeight::NORMAL, style: FontStyle::Normal, ..base_font.clone() },
                palette.muted_foreground,
                None,
                None,
                None,
            ));
        }

        if !cursor_inside && span.kind == InlineKind::LineBreak {
            let (f, c, bg, ul, st) =
                child_style.resolve(base_font, serif_font, mono_font, base_color, palette);
            let s = display.len();
            append_virtual(display, display_to_buf, "\n", body_base + span.full_range.start);
            let e = display.len();
            raw_runs.push((s..e, f, c, bg, ul, st));
        } else if !cursor_inside && span.kind == InlineKind::Math {
            let (f, c, bg, ul, st) =
                child_style.resolve(base_font, serif_font, mono_font, base_color, palette);
            let pretty = prettify_tex(inner_text);
            let s = display.len();
            append_virtual(display, display_to_buf, &pretty, body_base + span.inner_range.start);
            let e = display.len();
            raw_runs.push((s..e, f, c, bg, ul, st));
        } else if !cursor_inside && matches!(span.kind, InlineKind::Image { .. }) {
            let (f, c, bg, ul, st) =
                child_style.resolve(base_font, serif_font, mono_font, base_color, palette);
            let label = if inner_text.is_empty() { "[image]" } else { inner_text };
            let s = display.len();
            if inner_text.is_empty() {
                append_virtual(display, display_to_buf, label, body_base + span.inner_range.start);
            } else {
                append_mapped(display, display_to_buf, label, body_base + span.inner_range.start);
            }
            let e = display.len();
            raw_runs.push((s..e, f, c, bg, ul, st));
        } else if !span.children.is_empty() {
            emit_inline_spans(
                body_slice,
                body_base,
                span.inner_range.clone(),
                &span.children,
                child_style,
                cursor,
                selection,
                base_font,
                serif_font,
                mono_font,
                base_color,
                palette,
                allow_expand,
                display,
                display_to_buf,
                raw_runs,
            );
        } else if !inner_text.is_empty() {
            let (f, c, bg, ul, st) =
                child_style.resolve(base_font, serif_font, mono_font, base_color, palette);
            let s = display.len();
            append_mapped(display, display_to_buf, inner_text, body_base + span.inner_range.start);
            let e = display.len();
            raw_runs.push((s..e, f, c, bg, ul, st));
        }

        if cursor_inside && !close_delim.is_empty() {
            let s = display.len();
            append_mapped(display, display_to_buf, close_delim, body_base + span.inner_range.end);
            let e = display.len();
            raw_runs.push((
                s..e,
                Font { weight: FontWeight::NORMAL, style: FontStyle::Normal, ..base_font.clone() },
                palette.muted_foreground,
                None,
                None,
                None,
            ));
        }

        pos = span.full_range.end;
    }

    if pos < seg_range.end {
        let seg = &body_slice[pos..seg_range.end];
        let s = display.len();
        append_mapped(display, display_to_buf, seg, body_base + pos);
        let e = display.len();
        raw_runs.push((s..e, plain_font, plain_color, plain_bg, plain_ul, plain_st));
    }
}

/// Build a plain or syntax-colored display line (for code blocks, source mode, front matter).
fn build_raw_line(
    full_text: &str,
    range: Range<usize>,
    cursor: usize,
    selection: &Range<usize>,
    find_matches: &[Range<usize>],
    active_match: Option<usize>,
    marked_range: Option<&Range<usize>>,
    base_font: Font,
    base_color: Hsla,
    highlights: &[(Range<usize>, Hsla, FontWeight, FontStyle)],
    palette: Palette,
) -> (SharedString, Vec<TextRun>, Vec<usize>, Option<usize>) {
    let slice = &full_text[range.clone()];
    if slice.is_empty() {
        let cursor_idx = if cursor == range.start { Some(0) } else { None };
        let run = TextRun {
            len: 1,
            font: base_font,
            color: with_alpha(base_color, 0.0),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        return (SharedString::from(" "), vec![run], vec![range.start, range.start], cursor_idx);
    }

    let mut display = String::with_capacity(slice.len());
    let mut display_to_buf = Vec::with_capacity(slice.len() + 1);
    append_mapped(&mut display, &mut display_to_buf, slice, range.start);
    display_to_buf.push(range.end);

    let mut raw_runs = Vec::new();
    let mut pos = 0usize;
    for (r, color, weight, style) in highlights {
        let s = r.start.min(slice.len());
        let e = r.end.min(slice.len());
        if s >= e || s < pos {
            continue;
        }
        if s > pos {
            raw_runs.push((pos..s, base_font.clone(), base_color, None, None, None));
        }
        raw_runs.push((
            s..e,
            Font { weight: *weight, style: *style, ..base_font.clone() },
            *color,
            None,
            None,
            None,
        ));
        pos = e;
    }
    if pos < slice.len() {
        raw_runs.push((pos..slice.len(), base_font.clone(), base_color, None, None, None));
    }

    let cursor_idx = if cursor >= range.start && cursor <= range.end {
        Some(buf_to_display(&display_to_buf, cursor))
    } else {
        None
    };

    let runs = apply_overlays_to_runs(
        &display,
        &display_to_buf,
        raw_runs,
        selection,
        find_matches,
        active_match,
        marked_range,
        palette,
    );

    (display.into(), runs, display_to_buf, cursor_idx)
}

fn append_mapped(display: &mut String, map: &mut Vec<usize>, seg: &str, buf_start: usize) {
    for (rel_b, ch) in seg.char_indices() {
        let len = ch.len_utf8();
        display.push(ch);
        for k in 0..len {
            map.push(buf_start + rel_b + k);
        }
    }
}

fn append_virtual(display: &mut String, map: &mut Vec<usize>, seg: &str, buf_anchor: usize) {
    for ch in seg.chars() {
        let len = ch.len_utf8();
        display.push(ch);
        for _ in 0..len {
            map.push(buf_anchor);
        }
    }
}

fn buf_to_display(display_to_buf: &[usize], buf_offset: usize) -> usize {
    if display_to_buf.is_empty() {
        return 0;
    }
    display_to_buf
        .partition_point(|&b| b < buf_offset)
        .min(display_to_buf.len() - 1)
}

#[allow(clippy::too_many_arguments)]
fn apply_overlays_to_runs(
    display: &str,
    display_to_buf: &[usize],
    base_runs: Vec<(Range<usize>, Font, Hsla, Option<Hsla>, Option<UnderlineStyle>, Option<StrikethroughStyle>)>,
    selection: &Range<usize>,
    find_matches: &[Range<usize>],
    active_match: Option<usize>,
    marked_range: Option<&Range<usize>>,
    palette: Palette,
) -> Vec<TextRun> {
    let total = display.len();
    if total == 0 {
        return Vec::new();
    }

    // Collect split points in display byte offsets
    let mut cuts = vec![0usize, total];
    for (r, ..) in &base_runs {
        cuts.push(r.start.min(total));
        cuts.push(r.end.min(total));
    }

    let map_range = |buf_r: &Range<usize>| -> Option<Range<usize>> {
        if buf_r.is_empty() {
            return None;
        }
        let line_start = *display_to_buf.first()?;
        let line_end = *display_to_buf.last()?;
        if buf_r.end <= line_start || buf_r.start >= line_end {
            return None;
        }
        let ds = buf_to_display(display_to_buf, buf_r.start.max(line_start)).min(total);
        let de = buf_to_display(display_to_buf, buf_r.end.min(line_end)).min(total);
        if ds < de { Some(ds..de) } else { None }
    };

    let sel_disp = map_range(selection);
    if let Some(r) = &sel_disp {
        cuts.push(r.start);
        cuts.push(r.end);
    }

    let marked_disp = marked_range.and_then(map_range);
    if let Some(r) = &marked_disp {
        cuts.push(r.start);
        cuts.push(r.end);
    }

    let mut match_disps: Vec<(Range<usize>, bool)> = Vec::new();
    for (idx, m) in find_matches.iter().enumerate() {
        if let Some(r) = map_range(m) {
            cuts.push(r.start);
            cuts.push(r.end);
            match_disps.push((r, active_match == Some(idx)));
        }
    }

    // Ensure all cut points lie on UTF-8 char boundaries
    cuts.retain(|&c| c <= total && display.is_char_boundary(c));
    cuts.sort_unstable();
    cuts.dedup();

    let mut out = Vec::with_capacity(cuts.len());
    for pair in cuts.windows(2) {
        let (s, e) = (pair[0], pair[1]);
        if s >= e {
            continue;
        }
        let Some((_, font, color, mut bg, mut ul, st)) = base_runs
            .iter()
            .find(|(r, ..)| s >= r.start && e <= r.end)
            .cloned()
        else {
            continue;
        };

        for (mr, is_active) in &match_disps {
            if s >= mr.start && e <= mr.end {
                bg = Some(if *is_active {
                    with_alpha(palette.warning, 0.55)
                } else {
                    with_alpha(palette.warning, 0.28)
                });
            }
        }
        if let Some(sr) = &sel_disp {
            if s >= sr.start && e <= sr.end {
                bg = Some(palette.selection_bg());
            }
        }
        if let Some(mr) = &marked_disp {
            if s >= mr.start && e <= mr.end {
                ul = Some(UnderlineStyle {
                    thickness: px(1.5),
                    color: Some(palette.primary),
                    wavy: false,
                });
            }
        }

        out.push(TextRun {
            len: e - s,
            font,
            color,
            background_color: bg,
            underline: ul,
            strikethrough: st,
        });
    }
    out
}

/// Clean offline TeX-to-Unicode math display prettifier for quiet reading/preview.
pub fn prettify_tex(tex: &str) -> String {
    let mut s = tex.trim().to_string();
    for env in [
        r"\begin{aligned}",
        r"\end{aligned}",
        r"\begin{align}",
        r"\end{align}",
        r"\begin{align*}",
        r"\end{align*}",
        r"\begin{equation}",
        r"\end{equation}",
        r"\begin{equation*}",
        r"\end{equation*}",
        r"\begin{cases}",
        r"\end{cases}",
    ] {
        s = s.replace(env, "");
    }
    let replacements = [
        (r"\left(", "("),
        (r"\right)", ")"),
        (r"\left[", "["),
        (r"\right]", "]"),
        (r"\left\{", "{"),
        (r"\right\}", "}"),
        (r"\left|", "|"),
        (r"\right|", "|"),
        (r"\leftrightarrow", "↔"),
        (r"\Leftrightarrow", "⇔"),
        (r"\rightarrow", "→"),
        (r"\leftarrow", "←"),
        (r"\Rightarrow", "⇒"),
        (r"\Leftarrow", "⇐"),
        (r"\mapsto", "↦"),
        (r"\to", "→"),
        (r"\approx", "≈"),
        (r"\equiv", "≡"),
        (r"\propto", "∝"),
        (r"\neq", "≠"),
        (r"\ne", "≠"),
        (r"\leq", "≤"),
        (r"\le", "≤"),
        (r"\geq", "≥"),
        (r"\ge", "≥"),
        (r"\times", "×"),
        (r"\cdot", "·"),
        (r"\pm", "±"),
        (r"\mp", "∓"),
        (r"\infty", "∞"),
        (r"\notin", "∉"),
        (r"\in", "∈"),
        (r"\subseteq", "⊆"),
        (r"\subset", "⊂"),
        (r"\supseteq", "⊇"),
        (r"\supset", "⊃"),
        (r"\cup", "∪"),
        (r"\cap", "∩"),
        (r"\forall", "∀"),
        (r"\exists", "∃"),
        (r"\sum", "∑"),
        (r"\prod", "∏"),
        (r"\int", "∫"),
        (r"\partial", "∂"),
        (r"\nabla", "∇"),
        (r"\cdots", "⋯"),
        (r"\ldots", "…"),
        (r"\dots", "…"),
        (r"\pi", "π"),
        (r"\alpha", "α"),
        (r"\beta", "β"),
        (r"\gamma", "γ"),
        (r"\delta", "δ"),
        (r"\Delta", "Δ"),
        (r"\epsilon", "ε"),
        (r"\varepsilon", "ε"),
        (r"\theta", "θ"),
        (r"\lambda", "λ"),
        (r"\mu", "μ"),
        (r"\rho", "ρ"),
        (r"\sigma", "σ"),
        (r"\tau", "τ"),
        (r"\phi", "φ"),
        (r"\omega", "ω"),
        (r"\Omega", "Ω"),
        (r"\sqrt", "√"),
        (r"\mathrm", ""),
        (r"\mathbf", ""),
        (r"\mathcal", ""),
        (r"\text", ""),
        (r"\frac", ""),
        ("^2", "²"),
        ("^3", "³"),
        ("^n", "ⁿ"),
        ("_1", "₁"),
        ("_2", "₂"),
        ("_0", "₀"),
        ("_i", "ᵢ"),
        ("_n", "ₙ"),
        (r"\\", "\n"),
        ("&", " "),
    ];
    for (from, to) in replacements {
        s = s.replace(from, to);
    }
    // Simplify simple `{a}{b}` fraction pairs after `\frac` removal into `(a / b)`
    while let Some(pos) = s.find("}{") {
        let before = &s[..pos];
        let after = &s[pos + 2..];
        if let (Some(open), Some(close)) = (before.rfind('{'), after.find('}')) {
            let num = &before[open + 1..];
            let den = &after[..close];
            let next = format!("{}({num} / {den}){}", &before[..open], &after[close + 1..]);
            s = next;
        } else {
            break;
        }
    }
    s.replace('{', "(").replace('}', ")").trim().to_string()
}

enum ResolvedImage {
    LocalFile(PathBuf),
    RemoteUrl(String),
    Missing,
}

fn percent_decode_path(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn resolve_image_source(url: &str, doc_dir: Option<&Path>) -> ResolvedImage {
    let trimmed = url.trim();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        return ResolvedImage::RemoteUrl(trimmed.to_string());
    }

    let decoded = if let Some(rest) = trimmed.strip_prefix("file:///") {
        let dec = percent_decode_path(rest);
        // On Windows `file:///C:/foo.png` -> `C:/foo.png`; on Unix `/home/foo.png`
        if dec.as_bytes().get(1) == Some(&b':') {
            dec
        } else {
            format!("/{dec}")
        }
    } else if let Some(rest) = trimmed.strip_prefix("file://") {
        percent_decode_path(rest)
    } else {
        percent_decode_path(trimmed)
    };

    let candidate = Path::new(&decoded);
    if candidate.is_absolute() {
        return if candidate.is_file() {
            ResolvedImage::LocalFile(candidate.to_path_buf())
        } else {
            ResolvedImage::Missing
        };
    }

    if let Some(dir) = doc_dir {
        let joined = dir.join(candidate);
        if joined.is_file() {
            return ResolvedImage::LocalFile(joined);
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        let joined = cwd.join(candidate);
        if joined.is_file() {
            return ResolvedImage::LocalFile(joined);
        }
    }

    ResolvedImage::Missing
}

fn render_image_fallback_card(alt: String, url: String, p: Palette, ink: Hsla) -> AnyElement {
    div()
        .w_full()
        .px(px(16.0))
        .py(px(14.0))
        .rounded(px(8.0))
        .bg(p.muted)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(
            svg()
                .path(Icon::ImageOff.path())
                .size(px(18.0))
                .text_color(p.muted_foreground),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink)
                        .child(if alt.is_empty() { url.clone() } else { alt }),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.muted_foreground)
                        .child(url),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prettifies_tex_math() {
        assert_eq!(prettify_tex(r"A = \pi r^2"), "A = π r²");
        assert!(prettify_tex(r"V \approx \frac{h}{3}\left(A_1 + A_2\right)").contains('≈'));
    }

    #[test]
    fn composes_nested_bold_and_inline_code_runs() {
        let line = r#"**单一依赖 `gpui-kit = "1.1.0"` 与 `Root` 架构**："#;
        let prefs = Preferences::default();
        let palette = Palette::warm_paper();
        let body_font = Font {
            family: prefs.body_font_family().into(),
            fallbacks: Some(prefs.body_font_fallbacks()),
            ..Default::default()
        };
        let serif_font = Font {
            family: prefs.serif_font_family().into(),
            fallbacks: Some(prefs.serif_font_fallbacks()),
            ..Default::default()
        };
        let mono_font = Font {
            family: prefs.mono_font_family().into(),
            fallbacks: Some(prefs.mono_font_fallbacks()),
            ..Default::default()
        };
        let empty_sel = 0..0;
        let (disp, runs, _, _) = build_inline_line(
            line,
            0..line.len(),
            usize::MAX,
            &empty_sel,
            &[],
            None,
            None,
            body_font,
            serif_font,
            mono_font.clone(),
            palette.foreground,
            palette,
            true,
            0,
        );
        assert_eq!(disp.as_ref(), r#"单一依赖 gpui-kit = "1.1.0" 与 Root 架构："#);
        // Verify bold runs and nested bold+mono+bg code runs are both present
        let mut cursor = 0;
        let mut saw_bold_text = false;
        let mut saw_bold_code = false;
        for run in &runs {
            let text_seg = &disp[cursor..cursor + run.len];
            cursor += run.len;
            if text_seg.contains("单一依赖") {
                assert_eq!(run.font.weight, FontWeight::BOLD);
                assert!(run.background_color.is_none());
                saw_bold_text = true;
            }
            if text_seg.contains("gpui-kit") || text_seg == "Root" {
                assert_eq!(run.font.weight, FontWeight::BOLD);
                assert_eq!(run.font.family, mono_font.family);
                assert!(run.background_color.is_some());
                saw_bold_code = true;
            }
        }
        assert!(saw_bold_text);
        assert!(saw_bold_code);
    }

    #[test]
    fn smooth_scroll_step_converges_cleanly_at_high_fps() {
        let mut y = 0.0_f32;
        let target = -360.0_f32;
        let dt_144 = 1.0_f32 / 144.0_f32;
        let mut finished = false;
        for _ in 0..120 {
            let (next_y, done) = smooth_scroll_step(y, target, dt_144);
            assert!(next_y <= y && next_y >= target);
            y = next_y;
            if done {
                finished = true;
                break;
            }
        }
        assert!(finished);
        assert_eq!(y, target);
    }

    #[test]
    fn buf_to_display_binary_search_matches_boundaries() {
        let map = [10usize, 11, 12, 12, 15, 20];
        assert_eq!(buf_to_display(&map, 5), 0);
        assert_eq!(buf_to_display(&map, 12), 2);
        assert_eq!(buf_to_display(&map, 13), 4);
        assert_eq!(buf_to_display(&map, 99), 5);
    }

    #[test]
    fn all_typora_shortcut_keystrokes_parse_cleanly() {
        let bindings = [
            "ctrl-shift-k", "cmd-alt-c",
            "ctrl-shift-m", "cmd-alt-b",
            "ctrl-t", "cmd-alt-t",
            "ctrl-alt-t", "cmd-alt-i",
            "ctrl-shift-[", "ctrl-{", "cmd-alt-o",
            "ctrl-shift-]", "ctrl-}", "cmd-alt-u",
            "ctrl-shift-q", "cmd-alt-q", "cmd-shift-q",
            "ctrl-shift-9", "cmd-alt-x",
            "ctrl-shift-`", "ctrl-~", "ctrl-`", "cmd-shift-`",
            "alt-shift-5", "alt-%", "ctrl-shift-x", "cmd-shift-x",
            "ctrl-shift-i", "ctrl-cmd-i",
            "ctrl-shift-1", "ctrl-!", "ctrl-cmd-1",
            "ctrl-shift-=", "ctrl-+", "ctrl-shift--", "ctrl-_",
            "ctrl-shift-0", "ctrl-)", "cmd-shift-0",
            "ctrl-shift-e", "cmd-shift-e",
        ];
        for ks in bindings {
            assert!(
                gpui_kit::Keystroke::parse(ks).is_ok(),
                "invalid GPUI keystroke string: {ks}"
            );
        }
    }
}

impl Render for MarkdownEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let f = self.prefs.font_size;
        let lead = self.prefs.line_height;
        let line_h = (f * lead).round();
        let focused = self.focus_handle.is_focused(window);
        let show_caret = focused && self.cursor_visible;
        let allow_expand = self.mode == EditorViewMode::Default;

        let win_w = f32::from(window.bounds().size.width);
        let side_w = if self.prefs.show_files { self.prefs.side_width } else { 0.0 };
        let rail_w = if self.prefs.show_outline { self.prefs.rail_width } else { 0.0 };
        let pane_w = (win_w - side_w - rail_w).max(360.0);
        let inset_x = self.prefs.horizontal_inset(pane_w, win_w);
        let (pad_top, pad_bottom) = (28.0_f32, 96.0_f32);

        let body_font = Font {
            family: self.prefs.body_font_family().into(),
            fallbacks: Some(self.prefs.body_font_fallbacks()),
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
            ..Default::default()
        };
        let serif_font = Font {
            family: self.prefs.serif_font_family().into(),
            fallbacks: Some(self.prefs.serif_font_fallbacks()),
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
            ..Default::default()
        };
        let mono_font = Font {
            family: self.prefs.mono_font_family().into(),
            fallbacks: Some(self.prefs.mono_font_fallbacks()),
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
            ..Default::default()
        };

        let cursor = self.buffer.cursor();
        let selection = self.buffer.selection();
        let marked = self.buffer.marked_range();

        let scrollbar_fps = self
            .prefs
            .refresh_rate
            .scrollbar_fps(window.refresh_interval(cx));

        if self.mode == EditorViewMode::Source {
            // Source Mode powered by GPUI Kit 1.1's native Rope + Tree-sitter `Editor`.
            // Text is centered with `inset_x` padding, while `SourceRightScrollbar` sits on the
            // full-width outer container flush against the far-right window/pane border!
            let wheel_scroll = self.source_scroll.clone();
            let src_f = self.prefs.source_font_size;
            let src_line_h = (src_f * lead).round();
            let line_h_px = px(src_line_h);
            return div()
                .id("markdown-source-outer")
                .relative()
                .size_full()
                .bg(p.background)
                .on_scroll(move |event, _window, _cx| {
                    if let Some(scroll_ctx) = wheel_scroll.borrow().as_ref() {
                        // Only forward wheel events from the left/right empty paper margins;
                        // inside the editor column, `Editor` handles scrolling natively.
                        if !scroll_ctx.viewport_bounds().contains(&event.position) {
                            let delta = event.delta.pixel_delta(line_h_px);
                            let current = scroll_ctx.offset();
                            let max_y = (scroll_ctx.content_size().height
                                - scroll_ctx.viewport_bounds().size.height)
                                .max(px(0.0));
                            let next_y = (current.y + delta.y).clamp(-max_y, px(0.0));
                            scroll_ctx.set_offset(point(current.x, next_y));
                        }
                    }
                })
                .child(
                    div()
                        .id("markdown-source-container")
                        .size_full()
                        .pl(px(inset_x))
                        .pr(px(inset_x))
                        .pt(px(22.0))
                        .pb(px(56.0))
                        .text_size(px(src_f))
                        .line_height(px(src_line_h))
                        .child(
                            Editor::new(&self.source_editor)
                                .appearance(false)
                                .bordered(false)
                                .text_size(px(src_f))
                                .line_height(px(src_line_h))
                                .h_full(),
                        ),
                )
                .child(SourceRightScrollbar {
                    ctx_slot: self.source_scroll.clone(),
                    max_fps: scrollbar_fps,
                })
                .child(SourceScrollSyncElement {
                    source_editor: self.source_editor.clone(),
                    pending: self.pending_source_scroll.clone(),
                    fallback_line_h: f64::from(src_line_h),
                })
                .into_any_element();
        }

        // Ensure per-revision render caches (code highlights, inactive line TextRuns, table cells)
        // are valid so Outline jumps, scrolling, and cursor blinks run in < 1ms on large docs!
        self.render_cache.ensure_valid(RenderCacheKey {
            revision: self.buffer.revision(),
            appearance: self.prefs.appearance,
            font_preset: self.prefs.font_preset,
            font_size_bits: f.to_bits(),
            line_height_bits: lead.to_bits(),
            focus_mode: self.focus_mode,
        });

        let text = self.buffer.text();
        let can_cache_static_line = selection.is_empty() && self.find_matches.is_empty() && marked.is_none();

        let mut content = div()
            .id("markdown-editor-content")
            .w_full()
            .flex()
            .flex_col()
            .pl(px(inset_x))
            .pr(px(inset_x))
            .pt(px(pad_top))
            .pb(px(pad_bottom))
            .on_scroll(cx.listener(Self::on_default_scroll))
            .child(EditorInputBridge {
                editor: cx.entity(),
                registry: self.registry.clone(),
                scroll_handle: self.scroll_handle.clone(),
            });

        {
            // Default Mode (Typora-style editable live-rendered Markdown)
            let blocks = self.buffer.blocks();
            let headings = &self.buffer.index().headings;
            let focus_dim = self.focus_mode;
            let is_empty_doc = text.is_empty();

            if is_empty_doc {
                let placeholder = t(
                    self.prefs.language,
                    "开始写作，或输入 / 插入块…",
                    "Start writing, or type / for blocks…",
                );
                let run = TextRun {
                    len: placeholder.len(),
                    font: body_font.clone(),
                    color: with_alpha(p.muted_foreground, 0.55),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                content = content.child(
                    div()
                        .w_full()
                        .text_size(px(f))
                        .line_height(px(line_h))
                        .child(EditableLineElement::new(
                            SharedString::from(placeholder),
                            vec![run],
                            vec![0; placeholder.len() + 1],
                            0..0,
                            Some(0),
                            p.primary,
                            show_caret,
                            self.registry.clone(),
                        )),
                );
            }

            for (block_idx, block) in blocks.iter().enumerate() {
                if is_empty_doc {
                    break;
                }
                let block_active = cursor >= block.range.start && cursor <= block.range.end;
                let ink = if focus_dim && !block_active {
                    p.dimmed_foreground()
                } else {
                    p.foreground
                };

                match &block.kind {
                    BlockKind::Blank => {
                        let cur_idx = if cursor == block.range.start { Some(0) } else { None };
                        let run = TextRun {
                            len: 1,
                            font: body_font.clone(),
                            color: with_alpha(ink, 0.0),
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        content = content.child(
                            div()
                                .w_full()
                                .text_size(px(f))
                                .line_height(px((f * 0.85).round()))
                                .child(EditableLineElement::new(
                                    SharedString::from(" "),
                                    vec![run],
                                    vec![block.range.start, block.range.end],
                                    block.range.clone(),
                                    cur_idx,
                                    p.primary,
                                    show_caret,
                                    self.registry.clone(),
                                )),
                        );
                    }

                    BlockKind::Heading {
                        level,
                        marker_range,
                        content_range,
                    } => {
                        let scale = match level {
                            1 => 2.0,
                            2 => 1.48,
                            3 => 1.23,
                            4 => 1.12,
                            5 => 1.0,
                            _ => 0.94,
                        };
                        let h_size = (f * scale).round();
                        let h_line_h = (h_size * 1.35).round();
                        let ruled = *level <= 2;
                        let h_font = Font {
                            family: if p.is_kami {
                                serif_font.family.clone()
                            } else {
                                body_font.family.clone()
                            },
                            fallbacks: if p.is_kami {
                                serif_font.fallbacks.clone()
                            } else {
                                body_font.fallbacks.clone()
                            },
                            weight: FontWeight::BOLD,
                            style: FontStyle::Normal,
                            ..Default::default()
                        };

                        let reveal_marker = allow_expand && block_active;
                        let (target_range, prefix_len) = if reveal_marker {
                            (block.range.clone(), marker_range.len())
                        } else {
                            (content_range.clone(), 0)
                        };

                        let (disp, runs, map, cur_idx) = if !block_active && can_cache_static_line {
                            let cache_key = (target_range.start, target_range.end, *level);
                            let (d, r, m) = self
                                .render_cache
                                .lines
                                .entry(cache_key)
                                .or_insert_with(|| {
                                    let (d, r, m, _) = build_inline_line(
                                        text,
                                        target_range.clone(),
                                        usize::MAX,
                                        &selection,
                                        &[],
                                        None,
                                        None,
                                        h_font,
                                        serif_font.clone(),
                                        mono_font.clone(),
                                        ink,
                                        p,
                                        allow_expand,
                                        0,
                                    );
                                    (d, r, Rc::from(m))
                                });
                            (d.clone(), r.clone(), Rc::clone(m), None)
                        } else {
                            let (d, r, m, c) = build_inline_line(
                                text,
                                target_range.clone(),
                                cursor,
                                &selection,
                                &self.find_matches,
                                self.active_match,
                                marked.as_ref(),
                                h_font,
                                serif_font.clone(),
                                mono_font.clone(),
                                ink,
                                p,
                                allow_expand,
                                prefix_len,
                            );
                            (d, r, Rc::from(m), c)
                        };

                        content = content.child(
                            div()
                                .w_full()
                                .mt(px(if block_idx == 0 { 4.0 } else { 20.0 }))
                                .mb(px(12.0))
                                .when(ruled, |d| {
                                    d.pb(px(7.0))
                                        .border_b_1()
                                        .border_color(p.heading_rule())
                                })
                                .text_size(px(h_size))
                                .line_height(px(h_line_h))
                                .child(EditableLineElement::new(
                                    disp,
                                    runs,
                                    map,
                                    target_range,
                                    cur_idx,
                                    p.primary,
                                    show_caret,
                                    self.registry.clone(),
                                )),
                        );
                    }

                    BlockKind::Paragraph => {
                        let nest_px = if block.indent >= 2 {
                            (10.0 + block.indent as f32 * 5.5).min(180.0)
                        } else {
                            0.0
                        };
                        let prefix_strip = if block.indent >= 2 {
                            strip_indent_and_quote_prefix(&text[block.range.clone()], block.indent, 0)
                        } else {
                            0
                        };
                        let vis_range = if prefix_strip > 0
                            && !(block_active && cursor >= block.range.start && cursor < block.range.start + prefix_strip)
                        {
                            (block.range.start + prefix_strip)..block.range.end
                        } else {
                            block.range.clone()
                        };
                        let apply_indent_px = if vis_range.start > block.range.start { nest_px } else { 0.0 };

                        let (disp, runs, map, cur_idx) = if !block_active && can_cache_static_line {
                            let cache_key = (vis_range.start, vis_range.end, 0);
                            let (d, r, m) = self
                                .render_cache
                                .lines
                                .entry(cache_key)
                                .or_insert_with(|| {
                                    let (d, r, m, _) = build_inline_line(
                                        text,
                                        vis_range.clone(),
                                        usize::MAX,
                                        &selection,
                                        &[],
                                        None,
                                        None,
                                        body_font.clone(),
                                        serif_font.clone(),
                                        mono_font.clone(),
                                        ink,
                                        p,
                                        allow_expand,
                                        0,
                                    );
                                    (d, r, Rc::from(m))
                                });
                            (d.clone(), r.clone(), Rc::clone(m), None)
                        } else {
                            let (d, r, m, c) = build_inline_line(
                                text,
                                vis_range.clone(),
                                cursor,
                                &selection,
                                &self.find_matches,
                                self.active_match,
                                marked.as_ref(),
                                body_font.clone(),
                                serif_font.clone(),
                                mono_font.clone(),
                                ink,
                                p,
                                allow_expand,
                                0,
                            );
                            (d, r, Rc::from(m), c)
                        };
                        content = content.child(
                            div()
                                .w_full()
                                .when(apply_indent_px > 0.0, |d| d.pl(px(apply_indent_px)))
                                .mb(px(10.0))
                                .text_size(px(f))
                                .line_height(px(line_h))
                                .child(EditableLineElement::new(
                                    disp,
                                    runs,
                                    map,
                                    vis_range,
                                    cur_idx,
                                    p.primary,
                                    show_caret,
                                    self.registry.clone(),
                                )),
                        );
                    }

                    BlockKind::Blockquote { lines: q_lines } => {
                        let q_color = if focus_dim && !block_active {
                            p.dimmed_foreground()
                        } else if p.is_kami {
                            p.foreground
                        } else {
                            p.muted_foreground
                        };
                        let q_nest_px = if block.indent >= 2 {
                            (10.0 + block.indent as f32 * 5.5).min(180.0)
                        } else {
                            0.0
                        };
                        let mut q_box = div()
                            .w_full()
                            .when(q_nest_px > 0.0, |d| d.ml(px(q_nest_px)))
                            .my(px(8.0))
                            .pl(px(16.0))
                            .border_l(px(3.0))
                            .border_color(p.quote_border())
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .when_some(p.quote_bg(), |d, bg| {
                                d.bg(bg).py(px(10.0)).pr(px(12.0)).rounded_r(px(6.0))
                            })
                            .when(p.quote_bg().is_none(), |d| d.py(px(4.0)));

                        for ql in q_lines {
                            let cr = &ql.content_range;
                            let extra_depth = ql.depth.saturating_sub(1);
                            let (disp, runs, map, cur_idx) = if !block_active && can_cache_static_line {
                                let cache_key = (cr.start, cr.end, 7);
                                let (d, r, m) = self
                                    .render_cache
                                    .lines
                                    .entry(cache_key)
                                    .or_insert_with(|| {
                                        let (d, r, m, _) = build_inline_line(
                                            text,
                                            cr.clone(),
                                            usize::MAX,
                                            &selection,
                                            &[],
                                            None,
                                            None,
                                            body_font.clone(),
                                            serif_font.clone(),
                                            mono_font.clone(),
                                            q_color,
                                            p,
                                            allow_expand,
                                            0,
                                        );
                                        (d, r, Rc::from(m))
                                    });
                                (d.clone(), r.clone(), Rc::clone(m), None)
                            } else {
                                let (d, r, m, c) = build_inline_line(
                                    text,
                                    cr.clone(),
                                    cursor,
                                    &selection,
                                    &self.find_matches,
                                    self.active_match,
                                    marked.as_ref(),
                                    body_font.clone(),
                                    serif_font.clone(),
                                    mono_font.clone(),
                                    q_color,
                                    p,
                                    allow_expand,
                                    0,
                                );
                                (d, r, Rc::from(m), c)
                            };
                            q_box = q_box.child(
                                div()
                                    .w_full()
                                    .when(extra_depth > 0, |d| {
                                        d.ml(px((extra_depth.saturating_sub(1) as f32) * 14.0))
                                            .pl(px(12.0))
                                            .border_l(px(2.0))
                                            .border_color(with_alpha(p.quote_border(), 0.7))
                                    })
                                    .text_size(px(f))
                                    .line_height(px(line_h))
                                    .child(EditableLineElement::new(
                                        disp,
                                        runs,
                                        map,
                                        cr.clone(),
                                        cur_idx,
                                        p.primary,
                                        show_caret,
                                        self.registry.clone(),
                                    )),
                            );
                        }
                        content = content.child(q_box);
                    }

                    BlockKind::ListItem {
                        kind,
                        indent,
                        marker_text,
                        checkbox_byte,
                        checked,
                        content_range,
                        ..
                    } => {
                        let indent_levels = (*indent + 1) / 2;
                        let indent_px = (indent_levels as f32) * 18.0 + 4.0;
                        let is_checked = checked.unwrap_or(false);
                        let item_color = if is_checked {
                            p.muted_foreground
                        } else {
                            ink
                        };
                        let list_tag = if is_checked { 8 } else { 0 };
                        let (disp, runs, map, cur_idx) = if !block_active && can_cache_static_line {
                            let cache_key = (content_range.start, content_range.end, list_tag);
                            let (d, r, m) = self
                                .render_cache
                                .lines
                                .entry(cache_key)
                                .or_insert_with(|| {
                                    let (d, r, m, _) = build_inline_line(
                                        text,
                                        content_range.clone(),
                                        usize::MAX,
                                        &selection,
                                        &[],
                                        None,
                                        None,
                                        body_font.clone(),
                                        serif_font.clone(),
                                        mono_font.clone(),
                                        item_color,
                                        p,
                                        allow_expand,
                                        0,
                                    );
                                    (d, r, Rc::from(m))
                                });
                            (d.clone(), r.clone(), Rc::clone(m), None)
                        } else {
                            let (d, r, m, c) = build_inline_line(
                                text,
                                content_range.clone(),
                                cursor,
                                &selection,
                                &self.find_matches,
                                self.active_match,
                                marked.as_ref(),
                                body_font.clone(),
                                serif_font.clone(),
                                mono_font.clone(),
                                item_color,
                                p,
                                allow_expand,
                                0,
                            );
                            (d, r, Rc::from(m), c)
                        };

                        let marker_el = match kind {
                            ListKind::Task => {
                                let cb_byte = checkbox_byte.unwrap_or(0);
                                div()
                                    .id(("task-cb", block_idx))
                                    .mt(px((line_h - f) * 0.5))
                                    .mr(px(9.0))
                                    .size(px(f - 1.0))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(if is_checked {
                                        p.primary
                                    } else {
                                        with_alpha(p.muted_foreground, 0.6)
                                    })
                                    .when(is_checked, |d| d.bg(p.primary))
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.editable() {
                                            this.buffer.toggle_task_checkbox(cb_byte);
                                            this.after_edit(cx);
                                        }
                                    }))
                                    .when(is_checked, |d| {
                                        d.child(
                                            svg()
                                                .path(Icon::Check.path())
                                                .size(px(f - 5.0))
                                                .text_color(p.primary_foreground),
                                        )
                                    })
                                    .into_any_element()
                            }
                            ListKind::Bullet => div()
                                .w(px(20.0))
                                .flex_none()
                                .text_size(px(f))
                                .line_height(px(line_h))
                                .text_color(p.muted_foreground)
                                .child("•")
                                .into_any_element(),
                            ListKind::Ordered => div()
                                .min_w(px(24.0))
                                .mr(px(4.0))
                                .flex_none()
                                .text_size(px(f - 1.0))
                                .line_height(px(line_h))
                                .text_color(p.muted_foreground)
                                .child(marker_text.trim().to_string())
                                .into_any_element(),
                        };

                        content = content.child(
                            div()
                                .w_full()
                                .pl(px(indent_px))
                                .mb(px(6.0))
                                .flex()
                                .flex_row()
                                .items_start()
                                .child(marker_el)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_size(px(f))
                                        .line_height(px(line_h))
                                        .when(is_checked, |d| d.line_through())
                                        .child(EditableLineElement::new(
                                            disp,
                                            runs,
                                            map,
                                            content_range.clone(),
                                            cur_idx,
                                            p.primary,
                                            show_caret,
                                            self.registry.clone(),
                                        )),
                                ),
                        );
                    }

                    BlockKind::CodeBlock { language, code_range, quote_depth } => {
                        let code_slice = &text[code_range.clone()];
                        let code_f = (f - 2.0).max(12.0);
                        let code_lh = (f * 1.5).round();
                        let lang_badge = language_label(language);
                        let is_copied = self.copied_code_block == Some(block_idx);
                        let dedented_code = dedent_code_block(code_slice, block.indent, *quote_depth);

                        let mut code_lines_box = div()
                            .w_full()
                            .min_w_0()
                            .pr(px(30.0))
                            .flex()
                            .flex_col();
                        // Compute syntax highlights ONCE per document revision on dedented code!
                        let all_spans = self
                            .render_cache
                            .code_highlights
                            .entry(block_idx)
                            .or_insert_with(|| highlight_code(&dedented_code, language));
                        let rel_lines = line_slices(code_slice);
                        let mut dedent_offset = 0usize;

                        for rl in rel_lines {
                            let raw_line = &code_slice[rl.clone()];
                            let strip = strip_indent_and_quote_prefix(
                                raw_line,
                                if *quote_depth > 0 { 0 } else { block.indent },
                                *quote_depth,
                            );
                            let dedent_len = raw_line.len().saturating_sub(strip);
                            let dedent_start = dedent_offset;
                            let dedent_end = dedent_start + dedent_len;
                            dedent_offset = dedent_end + 1;

                            let raw_abs_start = code_range.start + rl.start;
                            let raw_abs_end = code_range.start + rl.end;
                            let cursor_in_prefix = block_active
                                && cursor >= raw_abs_start
                                && cursor < raw_abs_start + strip;
                            let (abs_r, hl_shift) = if cursor_in_prefix {
                                (raw_abs_start..raw_abs_end, strip)
                            } else {
                                ((raw_abs_start + strip)..raw_abs_end, 0)
                            };

                            let (disp, runs, map, cur_idx) = if !block_active && can_cache_static_line {
                                let cache_key = (abs_r.start, abs_r.end, 10);
                                let (d, r, m) = self
                                    .render_cache
                                    .lines
                                    .entry(cache_key)
                                    .or_insert_with(|| {
                                        let line_hl: Vec<_> = all_spans
                                            .iter()
                                            .filter(|sp| sp.range.end > dedent_start && sp.range.start < dedent_end)
                                            .map(|sp| {
                                                let s = sp.range.start.saturating_sub(dedent_start) + hl_shift;
                                                let e = sp.range.end.min(dedent_end) - dedent_start + hl_shift;
                                                let style = if sp.kind == TokenKind::Comment {
                                                    FontStyle::Italic
                                                } else {
                                                    FontStyle::Normal
                                                };
                                                (s..e, p.code_token_color(sp.kind), FontWeight::NORMAL, style)
                                            })
                                            .collect();
                                        let (d, r, m, _) = build_raw_line(
                                            text,
                                            abs_r.clone(),
                                            usize::MAX,
                                            &selection,
                                            &[],
                                            None,
                                            None,
                                            mono_font.clone(),
                                            ink,
                                            &line_hl,
                                            p,
                                        );
                                        (d, r, Rc::from(m))
                                    });
                                (d.clone(), r.clone(), Rc::clone(m), None)
                            } else {
                                let line_hl: Vec<_> = all_spans
                                    .iter()
                                    .filter(|sp| sp.range.end > dedent_start && sp.range.start < dedent_end)
                                    .map(|sp| {
                                        let s = sp.range.start.saturating_sub(dedent_start) + hl_shift;
                                        let e = sp.range.end.min(dedent_end) - dedent_start + hl_shift;
                                        let style = if sp.kind == TokenKind::Comment {
                                            FontStyle::Italic
                                        } else {
                                            FontStyle::Normal
                                        };
                                        (s..e, p.code_token_color(sp.kind), FontWeight::NORMAL, style)
                                    })
                                    .collect();
                                let (d, r, m, c) = build_raw_line(
                                    text,
                                    abs_r.clone(),
                                    cursor,
                                    &selection,
                                    &self.find_matches,
                                    self.active_match,
                                    marked.as_ref(),
                                    mono_font.clone(),
                                    ink,
                                    &line_hl,
                                    p,
                                );
                                (d, r, Rc::from(m), c)
                            };

                            code_lines_box = code_lines_box.child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_size(px(code_f))
                                    .line_height(px(code_lh))
                                    .child(EditableLineElement::new(
                                        disp,
                                        runs,
                                        map,
                                        abs_r,
                                        cur_idx,
                                        p.primary,
                                        show_caret,
                                        self.registry.clone(),
                                    )),
                            );
                        }

                        let copy_code = dedented_code;
                        let code_group: SharedString = format!("code-block-{block_idx}").into();
                        let code_nest_px = if block.indent >= 2 {
                            (10.0 + block.indent as f32 * 5.5).min(180.0)
                        } else {
                            0.0
                        };
                        let code_card = div()
                            .group(code_group.clone())
                            .relative()
                            .w_full()
                            .overflow_hidden()
                            .my(px(if *quote_depth > 0 { 4.0 } else { 12.0 }))
                            .px(px(16.0))
                            .py(px(12.0))
                            .rounded(px(8.0))
                            .bg(p.muted)
                            .child(code_lines_box)
                            // Top-right hover Copy button (exact TypeDown behavior)
                            .child(
                                div()
                                    .id(("code-copy", block_idx))
                                    .absolute()
                                    .top(px(8.0))
                                    .right(px(8.0))
                                    .size(px(26.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(6.0))
                                    .bg(with_alpha(p.muted, 0.92))
                                    .cursor_pointer()
                                    .opacity(if is_copied || block_active { 1.0 } else { 0.0 })
                                    .group_hover(code_group.clone(), |s| s.opacity(1.0))
                                    .hover(|s| s.bg(p.accent))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_code_block(block_idx, copy_code.clone(), cx);
                                    }))
                                    .child(
                                        svg()
                                            .path(if is_copied { Icon::Check.path() } else { Icon::Copy.path() })
                                            .size(px(14.0))
                                            .text_color(if is_copied { p.foreground } else { p.muted_foreground }),
                                    ),
                            )
                            // Bottom-right quiet language pill (visible when caret is in block or on hover)
                            .when(!lang_badge.is_empty(), |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .bottom(px(6.0))
                                        .right(px(10.0))
                                        .px(px(6.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .text_size(px(11.0))
                                        .text_color(p.muted_foreground)
                                        .opacity(if block_active { 0.9 } else { 0.0 })
                                        .group_hover(code_group.clone(), |s| s.opacity(0.8))
                                        .child(lang_badge),
                                )
                            });

                        let wrapped_code = if *quote_depth > 0 {
                            div()
                                .w_full()
                                .when(code_nest_px > 0.0, |d| d.pl(px(code_nest_px)))
                                .my(px(6.0))
                                .child(
                                    div()
                                        .w_full()
                                        .pl(px(16.0))
                                        .border_l(px(3.0))
                                        .border_color(p.quote_border())
                                        .child(code_card),
                                )
                        } else if code_nest_px > 0.0 {
                            div().w_full().pl(px(code_nest_px)).child(code_card)
                        } else {
                            code_card
                        };
                        content = content.child(wrapped_code);
                    }

                    BlockKind::MathBlock { body_range } => {
                        let raw_tex = &text[body_range.clone()];
                        if allow_expand && block_active {
                            // Editing raw multi-line TeX source losslessly line-by-line
                            let mut edit_box = div()
                                .w_full()
                                .overflow_hidden()
                                .my(px(12.0))
                                .px(px(16.0))
                                .py(px(12.0))
                                .rounded(px(8.0))
                                .bg(p.muted)
                                .border_1()
                                .border_color(with_alpha(p.primary, 0.35))
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.muted_foreground)
                                        .mb(px(2.0))
                                        .child("TeX $$"),
                                );
                            for rl in line_slices(raw_tex) {
                                let abs_r = (body_range.start + rl.start)..(body_range.start + rl.end);
                                let (disp, runs, map, cur_idx) = build_raw_line(
                                    text,
                                    abs_r.clone(),
                                    cursor,
                                    &selection,
                                    &self.find_matches,
                                    self.active_match,
                                    marked.as_ref(),
                                    mono_font.clone(),
                                    p.foreground,
                                    &[],
                                    p,
                                );
                                edit_box = edit_box.child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .text_size(px((f - 2.0).max(12.0)))
                                        .line_height(px(f * 1.5))
                                        .child(EditableLineElement::new(
                                            disp,
                                            runs,
                                            map,
                                            abs_r,
                                            cur_idx,
                                            p.primary,
                                            show_caret,
                                            self.registry.clone(),
                                        )),
                                );
                            }
                            content = content.child(edit_box);
                        } else {
                            // Rendered quiet centered math block (supports multi-line equations)
                            let pretty = prettify_tex(raw_tex);
                            let jump_at = body_range.start;
                            let mut math_lines = div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(4.0));
                            for ml in pretty.lines() {
                                let trimmed_ml = ml.trim();
                                if !trimmed_ml.is_empty() {
                                    math_lines = math_lines.child(
                                        div()
                                            .w_full()
                                            .text_center()
                                            .font_family(self.prefs.serif_font_family())
                                            .italic()
                                            .text_size(px(f + 2.0))
                                            .line_height(px((f + 2.0) * 1.45))
                                            .text_color(ink)
                                            .child(trimmed_ml.to_string()),
                                    );
                                }
                            }
                            content = content.child(
                                div()
                                    .id(("math-block", block_idx))
                                    .w_full()
                                    .overflow_hidden()
                                    .my(px(14.0))
                                    .py(px(10.0))
                                    .px(px(16.0))
                                    .rounded(px(6.0))
                                    .hover(|s| s.bg(with_alpha(p.muted, 0.55)))
                                    .cursor(CursorStyle::IBeam)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.focus_handle.focus(window, cx);
                                        this.jump_to_offset(jump_at, cx);
                                    }))
                                    .child(math_lines),
                            );
                        }
                    }

                    BlockKind::Table {
                        headers,
                        alignments,
                        rows,
                    } => {
                        if allow_expand && block_active {
                            // Edit raw table lines losslessly when caret is inside
                            let mut edit_box = div()
                                .w_full()
                                .my(px(10.0))
                                .px(px(14.0))
                                .py(px(10.0))
                                .rounded(px(8.0))
                                .bg(p.muted)
                                .border_1()
                                .border_color(with_alpha(p.primary, 0.35))
                                .flex()
                                .flex_col();
                            let slice = &text[block.range.clone()];
                            for rl in line_slices(slice) {
                                let abs_r = (block.range.start + rl.start)..(block.range.start + rl.end);
                                let (disp, runs, map, cur_idx) = build_raw_line(
                                    text,
                                    abs_r.clone(),
                                    cursor,
                                    &selection,
                                    &self.find_matches,
                                    self.active_match,
                                    marked.as_ref(),
                                    mono_font.clone(),
                                    p.foreground,
                                    &[],
                                    p,
                                );
                                edit_box = edit_box.child(
                                    div()
                                        .w_full()
                                        .text_size(px((f - 2.0).max(12.0)))
                                        .line_height(px(f * 1.5))
                                        .child(EditableLineElement::new(
                                            disp,
                                            runs,
                                            map,
                                            abs_r,
                                            cur_idx,
                                            p.primary,
                                            show_caret,
                                            self.registry.clone(),
                                        )),
                                );
                            }
                            content = content.child(edit_box);
                        } else {
                            // GFM table with proportional column widths, strict block-width wrapping
                            // (no flex-row MaxContent spill!), and hard cell overflow clipping so
                            // long inline code / formulas wrap cleanly and NEVER overlap neighbors!
                            let col_count = headers.len().max(alignments.len()).max(1);
                            let col_shares = compute_table_column_shares(headers, rows, col_count);
                            let header_bg = if p.is_kami { p.secondary } else { p.muted };
                            let zebra_bg = with_alpha(p.muted, if p.is_dark { 0.35 } else { 0.40 });
                            let table_start = block.range.start;

                            let mut tbl = div()
                                .id(("md-table", block_idx))
                                .w_full()
                                .my(px(14.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(p.border)
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.focus_handle.focus(window, cx);
                                    this.jump_to_offset(table_start, cx);
                                }));

                            // Header row (with full inline Markdown support)
                            let mut h_row = div()
                                .w_full()
                                .flex()
                                .flex_row()
                                .items_stretch()
                                .bg(header_bg)
                                .border_b_1()
                                .border_color(p.border);

                            let th_font = Font {
                                weight: FontWeight::SEMIBOLD,
                                ..body_font.clone()
                            };
                            let empty_sel = 0..0;
                            for ci in 0..col_count {
                                let align = alignments.get(ci).copied().unwrap_or(TableAlign::Left);
                                let share = col_shares.get(ci).copied().unwrap_or(1.0 / col_count as f32);
                                let cell_text = headers.get(ci).map(|c| c.text.as_str()).unwrap_or("");
                                let (c_disp, c_runs) = self
                                    .render_cache
                                    .table_cells
                                    .entry((block_idx, true, 0, ci))
                                    .or_insert_with(|| {
                                        let (d, r, _, _) = build_inline_line(
                                            cell_text,
                                            0..cell_text.len(),
                                            usize::MAX,
                                            &empty_sel,
                                            &[],
                                            None,
                                            None,
                                            th_font.clone(),
                                            serif_font.clone(),
                                            mono_font.clone(),
                                            ink,
                                            p,
                                            false,
                                            0,
                                        );
                                        (d, r)
                                    })
                                    .clone();
                                h_row = h_row.child(
                                    div()
                                        .w(relative(share))
                                        .flex_none()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .px(px(12.0))
                                        .py(px(9.0))
                                        .when(ci + 1 < col_count, |d| d.border_r_1().border_color(p.border))
                                        .when(align == TableAlign::Left, |d| d.text_left())
                                        .when(align == TableAlign::Center, |d| d.text_center())
                                        .when(align == TableAlign::Right, |d| d.text_right())
                                        .text_size(px(f - 1.0))
                                        .line_height(px((f * 1.48).round()))
                                        .text_color(ink)
                                        .child(StyledText::new(c_disp).with_runs(c_runs)),
                                );
                            }
                            tbl = tbl.child(h_row);

                            // Data rows (with cached full recursive inline Markdown & clean wrapping)
                            for (ri, row_cells) in rows.iter().enumerate() {
                                let mut d_row = div()
                                    .w_full()
                                    .flex()
                                    .flex_row()
                                    .items_stretch()
                                    .when(ri % 2 == 1, |d| d.bg(zebra_bg))
                                    .when(ri + 1 < rows.len(), |d| d.border_b_1().border_color(p.border));
                                for ci in 0..col_count {
                                    let align = alignments.get(ci).copied().unwrap_or(TableAlign::Left);
                                    let share = col_shares.get(ci).copied().unwrap_or(1.0 / col_count as f32);
                                    let cell_text = row_cells.get(ci).map(|c| c.text.as_str()).unwrap_or("");
                                    let (c_disp, c_runs) = self
                                        .render_cache
                                        .table_cells
                                        .entry((block_idx, false, ri, ci))
                                        .or_insert_with(|| {
                                            let (d, r, _, _) = build_inline_line(
                                                cell_text,
                                                0..cell_text.len(),
                                                usize::MAX,
                                                &empty_sel,
                                                &[],
                                                None,
                                                None,
                                                body_font.clone(),
                                                serif_font.clone(),
                                                mono_font.clone(),
                                                ink,
                                                p,
                                                false,
                                                0,
                                            );
                                            (d, r)
                                        })
                                        .clone();
                                    d_row = d_row.child(
                                        div()
                                            .w(relative(share))
                                            .flex_none()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .px(px(12.0))
                                            .py(px(9.0))
                                            .when(ci + 1 < col_count, |d| d.border_r_1().border_color(p.border))
                                            .when(align == TableAlign::Left, |d| d.text_left())
                                            .when(align == TableAlign::Center, |d| d.text_center())
                                            .when(align == TableAlign::Right, |d| d.text_right())
                                            .text_size(px(f - 1.0))
                                            .line_height(px((f * 1.48).round()))
                                            .text_color(ink)
                                            .child(StyledText::new(c_disp).with_runs(c_runs)),
                                    );
                                }
                                tbl = tbl.child(d_row);
                            }

                            content = content.child(tbl);
                        }
                    }

                    BlockKind::Toc => {
                        if allow_expand && block_active {
                            let (disp, runs, map, cur_idx) = build_raw_line(
                                text,
                                block.range.clone(),
                                cursor,
                                &selection,
                                &self.find_matches,
                                self.active_match,
                                marked.as_ref(),
                                mono_font.clone(),
                                p.muted_foreground,
                                &[],
                                p,
                            );
                            content = content.child(
                                div()
                                    .w_full()
                                    .my(px(8.0))
                                    .text_size(px(f - 1.0))
                                    .line_height(px(line_h))
                                    .child(EditableLineElement::new(
                                        disp,
                                        runs,
                                        map,
                                        block.range.clone(),
                                        cur_idx,
                                        p.primary,
                                        show_caret,
                                        self.registry.clone(),
                                    )),
                            );
                        } else {
                            let mut toc_box = div().w_full().my(px(10.0)).flex().flex_col().gap(px(4.0));
                            let min_lvl = headings.iter().map(|h| h.level).min().unwrap_or(1);
                            if headings.is_empty() {
                                toc_box = toc_box.child(
                                    div()
                                        .text_size(px(f - 2.0))
                                        .text_color(p.muted_foreground)
                                        .child("[TOC]"),
                                );
                            } else {
                                for (hi, h) in headings.iter().enumerate() {
                                    let indent = (h.level.saturating_sub(min_lvl) as f32) * 18.0;
                                    let target = h.byte_offset;
                                    toc_box = toc_box.child(
                                        div()
                                            .id(("toc-row", hi))
                                            .pl(px(indent))
                                            .py(px(1.0))
                                            .cursor_pointer()
                                            .text_size(px(f - 1.5))
                                            .text_color(if h.level == min_lvl { ink } else { p.muted_foreground })
                                            .hover(|s| s.text_color(p.primary))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.scroll_to_offset(target, window, cx);
                                            }))
                                            .child(h.title.clone()),
                                    );
                                }
                            }
                            content = content.child(toc_box);
                        }
                    }

                    BlockKind::HorizontalRule => {
                        if allow_expand && block_active {
                            let (disp, runs, map, cur_idx) = build_raw_line(
                                text,
                                block.range.clone(),
                                cursor,
                                &selection,
                                &self.find_matches,
                                self.active_match,
                                marked.as_ref(),
                                mono_font.clone(),
                                p.muted_foreground,
                                &[],
                                p,
                            );
                            content = content.child(
                                div()
                                    .w_full()
                                    .my(px(10.0))
                                    .text_size(px(f - 1.0))
                                    .line_height(px(line_h))
                                    .child(EditableLineElement::new(
                                        disp,
                                        runs,
                                        map,
                                        block.range.clone(),
                                        cur_idx,
                                        p.primary,
                                        show_caret,
                                        self.registry.clone(),
                                    )),
                            );
                        } else {
                            let jump = block.range.start;
                            content = content.child(
                                div()
                                    .id(("hr", block_idx))
                                    .w_full()
                                    .my(px(18.0))
                                    .h(px(1.0))
                                    .bg(p.border)
                                    .cursor(CursorStyle::IBeam)
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.focus_handle.focus(window, cx);
                                        this.jump_to_offset(jump, cx);
                                    })),
                            );
                        }
                    }

                    BlockKind::FrontMatter { kind, body_range } => {
                        let mut fm_box = div()
                            .w_full()
                            .mb(px(16.0))
                            .px(px(14.0))
                            .py(px(10.0))
                            .rounded(px(8.0))
                            .bg(p.muted)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.muted_foreground)
                                    .mb(px(4.0))
                                    .child(*kind),
                            );
                        let body = &text[body_range.clone()];
                        for rl in line_slices(body) {
                            let abs_r = (body_range.start + rl.start)..(body_range.start + rl.end);
                            let hl = highlight_code(&text[abs_r.clone()], if *kind == "YAML" { "yaml" } else { "toml" })
                                .into_iter()
                                .map(|sp| (sp.range, p.code_token_color(sp.kind), FontWeight::NORMAL, FontStyle::Normal))
                                .collect::<Vec<_>>();
                            let (disp, runs, map, cur_idx) = build_raw_line(
                                text,
                                abs_r.clone(),
                                cursor,
                                &selection,
                                &self.find_matches,
                                self.active_match,
                                marked.as_ref(),
                                mono_font.clone(),
                                p.muted_foreground,
                                &hl,
                                p,
                            );
                            fm_box = fm_box.child(
                                div()
                                    .w_full()
                                    .text_size(px(13.0))
                                    .line_height(px(20.0))
                                    .child(EditableLineElement::new(
                                        disp,
                                        runs,
                                        map,
                                        abs_r,
                                        cur_idx,
                                        p.primary,
                                        show_caret,
                                        self.registry.clone(),
                                    )),
                            );
                        }
                        content = content.child(fm_box);
                    }

                    BlockKind::FootnoteDef { label, content_range } => {
                        let (disp, runs, map, cur_idx) = build_inline_line(
                            text,
                            content_range.clone(),
                            cursor,
                            &selection,
                            &self.find_matches,
                            self.active_match,
                            marked.as_ref(),
                            body_font.clone(),
                            serif_font.clone(),
                            mono_font.clone(),
                            p.muted_foreground,
                            p,
                            allow_expand,
                            0,
                        );
                        content = content.child(
                            div()
                                .w_full()
                                .mt(px(8.0))
                                .pt(px(8.0))
                                .border_t_1()
                                .border_color(with_alpha(p.border, 0.6))
                                .flex()
                                .flex_row()
                                .items_baseline()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.primary)
                                        .child(format!("[{label}]")),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_size(px((f - 2.5).max(12.0)))
                                        .line_height(px((f * 1.45).round()))
                                        .child(EditableLineElement::new(
                                            disp,
                                            runs,
                                            map,
                                            content_range.clone(),
                                            cur_idx,
                                            p.primary,
                                            show_caret,
                                            self.registry.clone(),
                                        )),
                                ),
                        );
                    }

                    BlockKind::HtmlComment => {
                        if allow_expand && block_active {
                            let slice = &text[block.range.clone()];
                            let mut edit_box = div()
                                .w_full()
                                .my(px(4.0))
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .bg(p.muted)
                                .flex()
                                .flex_col();
                            for rl in line_slices(slice) {
                                let abs_r = (block.range.start + rl.start)..(block.range.start + rl.end);
                                let (disp, runs, map, cur_idx) = build_raw_line(
                                    text,
                                    abs_r.clone(),
                                    cursor,
                                    &selection,
                                    &self.find_matches,
                                    self.active_match,
                                    marked.as_ref(),
                                    mono_font.clone(),
                                    p.muted_foreground,
                                    &[],
                                    p,
                                );
                                edit_box = edit_box.child(
                                    div()
                                        .w_full()
                                        .text_size(px(12.5))
                                        .line_height(px(18.0))
                                        .child(EditableLineElement::new(
                                            disp,
                                            runs,
                                            map,
                                            abs_r,
                                            cur_idx,
                                            p.primary,
                                            show_caret,
                                            self.registry.clone(),
                                        )),
                                );
                            }
                            content = content.child(edit_box);
                        }
                    }

                    BlockKind::Image {
                        alt,
                        url,
                        width,
                        centered,
                    } => {
                        if allow_expand && block_active {
                            let slice = &text[block.range.clone()];
                            let mut edit_box = div()
                                .w_full()
                                .my(px(10.0))
                                .px(px(12.0))
                                .py(px(8.0))
                                .rounded(px(6.0))
                                .bg(p.muted)
                                .flex()
                                .flex_col();
                            for rl in line_slices(slice) {
                                let abs_r = (block.range.start + rl.start)..(block.range.start + rl.end);
                                let (disp, runs, map, cur_idx) = build_raw_line(
                                    text,
                                    abs_r.clone(),
                                    cursor,
                                    &selection,
                                    &self.find_matches,
                                    self.active_match,
                                    marked.as_ref(),
                                    mono_font.clone(),
                                    p.muted_foreground,
                                    &[],
                                    p,
                                );
                                edit_box = edit_box.child(
                                    div()
                                        .w_full()
                                        .text_size(px(13.0))
                                        .line_height(px(20.0))
                                        .child(EditableLineElement::new(
                                            disp,
                                            runs,
                                            map,
                                            abs_r,
                                            cur_idx,
                                            p.primary,
                                            show_caret,
                                            self.registry.clone(),
                                        )),
                                );
                            }
                            content = content.child(edit_box);
                        } else {
                            let jump = block.range.start;
                            let resolved = resolve_image_source(url, self.doc_dir.as_deref());
                            let is_svg = url
                                .split('?')
                                .next()
                                .unwrap_or(url)
                                .to_ascii_lowercase()
                                .ends_with(".svg");

                            let visual: AnyElement = match resolved {
                                ResolvedImage::LocalFile(path) if !is_svg => {
                                    let fb_alt = alt.clone();
                                    let fb_url = url.clone();
                                    let mut im = img(path)
                                        .max_w_full()
                                        .max_h(px(520.0))
                                        .object_fit(ObjectFit::ScaleDown)
                                        .rounded(px(6.0))
                                        .with_fallback(move || {
                                            render_image_fallback_card(fb_alt.clone(), fb_url.clone(), p, ink)
                                        });
                                    if let Some(w) = width {
                                        im = im.w(px(*w));
                                    }
                                    im.into_any_element()
                                }
                                ResolvedImage::RemoteUrl(remote) if !is_svg => {
                                    let fb_alt = alt.clone();
                                    let fb_url = url.clone();
                                    let mut im = img(SharedUri::from(remote))
                                        .max_w_full()
                                        .max_h(px(520.0))
                                        .object_fit(ObjectFit::ScaleDown)
                                        .rounded(px(6.0))
                                        .with_fallback(move || {
                                            render_image_fallback_card(fb_alt.clone(), fb_url.clone(), p, ink)
                                        });
                                    if let Some(w) = width {
                                        im = im.w(px(*w));
                                    }
                                    im.into_any_element()
                                }
                                _ => render_image_fallback_card(alt.clone(), url.clone(), p, ink),
                            };

                            content = content.child(
                                div()
                                    .id(("img-card", block_idx))
                                    .w_full()
                                    .my(px(12.0))
                                    .flex()
                                    .flex_col()
                                    .when(*centered || width.is_none(), |d| d.items_center())
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.focus_handle.focus(window, cx);
                                        this.jump_to_offset(jump, cx);
                                    }))
                                    .child(visual)
                                    .when(!alt.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(p.muted_foreground)
                                                .text_center()
                                                .child(alt.clone()),
                                        )
                                    }),
                            );
                        }
                    }
                }
            }
        }

        content = content.child(DefaultScrollSyncElement {
            registry: self.registry.clone(),
            scroll_handle: self.scroll_handle.clone(),
            pending: self.pending_default_scroll.clone(),
        });

        div()
            .id("markdown-editor-outer")
            .relative()
            .size_full()
            .bg(p.background)
            .child(
                div()
                    .id("markdown-editor-scroll")
                    .key_context("TyporrEditor")
                    .track_focus(&self.focus_handle)
                    .size_full()
                    .bg(p.background)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_handle)
                    .cursor(CursorStyle::IBeam)
                    .on_action(cx.listener(Self::backspace))
                    .on_action(cx.listener(Self::delete))
                    .on_action(cx.listener(Self::enter))
                    .on_action(cx.listener(Self::tab))
                    .on_action(cx.listener(Self::shift_tab))
                    .on_action(cx.listener(Self::left))
                    .on_action(cx.listener(Self::right))
                    .on_action(cx.listener(Self::up))
                    .on_action(cx.listener(Self::down))
                    .on_action(cx.listener(Self::word_left))
                    .on_action(cx.listener(Self::word_right))
                    .on_action(cx.listener(Self::select_left))
                    .on_action(cx.listener(Self::select_right))
                    .on_action(cx.listener(Self::select_up))
                    .on_action(cx.listener(Self::select_down))
                    .on_action(cx.listener(Self::home))
                    .on_action(cx.listener(Self::end))
                    .on_action(cx.listener(Self::select_all))
                    .on_action(cx.listener(Self::undo))
                    .on_action(cx.listener(Self::redo))
                    .on_action(cx.listener(Self::copy))
                    .on_action(cx.listener(Self::cut))
                    .on_action(cx.listener(Self::paste))
                    .on_action(cx.listener(|this, _: &EdBold, _, cx| this.apply_inline("**", "**", cx)))
                    .on_action(cx.listener(|this, _: &EdItalic, _, cx| this.apply_inline("*", "*", cx)))
                    .on_action(cx.listener(|this, _: &EdUnderline, _, cx| this.apply_inline("<u>", "</u>", cx)))
                    .on_action(cx.listener(|this, _: &EdStrike, _, cx| this.apply_inline("~~", "~~", cx)))
                    .on_action(cx.listener(|this, _: &EdHighlight, _, cx| this.apply_inline("==", "==", cx)))
                    .on_action(cx.listener(|this, _: &EdInlineCode, _, cx| this.apply_inline("`", "`", cx)))
                    .on_action(cx.listener(|this, _: &EdLink, _, cx| this.apply_link(cx)))
                    .on_action(cx.listener(|this, _: &EdImage, _, cx| this.apply_image(cx)))
                    .on_action(cx.listener(|this, _: &EdHeading0, _, cx| this.apply_heading(0, cx)))
                    .on_action(cx.listener(|this, _: &EdHeading1, _, cx| this.apply_heading(1, cx)))
                    .on_action(cx.listener(|this, _: &EdHeading2, _, cx| this.apply_heading(2, cx)))
                    .on_action(cx.listener(|this, _: &EdHeading3, _, cx| this.apply_heading(3, cx)))
                    .on_action(cx.listener(|this, _: &EdHeading4, _, cx| this.apply_heading(4, cx)))
                    .on_action(cx.listener(|this, _: &EdHeading5, _, cx| this.apply_heading(5, cx)))
                    .on_action(cx.listener(|this, _: &EdHeading6, _, cx| this.apply_heading(6, cx)))
                    .on_action(cx.listener(|this, _: &EdQuote, _, cx| this.apply_prefix("> ", cx)))
                    .on_action(cx.listener(|this, _: &EdOrderedList, _, cx| this.apply_prefix("1. ", cx)))
                    .on_action(cx.listener(|this, _: &EdBulletList, _, cx| this.apply_prefix("- ", cx)))
                    .on_action(cx.listener(|this, _: &EdTaskList, _, cx| this.apply_prefix("- [ ] ", cx)))
                    .on_action(cx.listener(|this, _: &EdCodeBlock, _, cx| this.insert_snippet("```\n\n```", 4, cx)))
                    .on_action(cx.listener(|this, _: &EdMathBlock, _, cx| this.insert_snippet("$$\n\n$$", 3, cx)))
                    .on_action(cx.listener(|this, _: &EdTable, _, cx| {
                        this.insert_snippet("| 列 1 | 列 2 | 列 3 |\n|:---|:---:|---:|\n| 内容 | 内容 | 内容 |", 2, cx);
                    }))
                    .on_action(cx.listener(|this, _: &EdToc, _, cx| this.insert_snippet("[TOC]", 5, cx)))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    .on_mouse_move(cx.listener(Self::on_mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                    .child(content),
            )
            .child(
                Scrollbar::vertical(&self.scroll_handle)
                    .max_fps(scrollbar_fps),
            )
            .into_any_element()
    }
}
