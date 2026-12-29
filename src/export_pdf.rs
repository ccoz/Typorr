use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context as AnyhowContext, Result};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use fontdb::{Database, Family, Query, Source, Style, Weight};
use image::{GenericImageView, ImageFormat};
use pdf_writer::types::{ActionType, AnnotationType, CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use subsetter::{GlyphRemapper, subset};
use ttf_parser::Face;

use crate::editor::markdown_editor::prettify_tex;
use crate::markdown::highlight::{highlight_code, language_label};
use crate::markdown::index::DocumentIndex;
use crate::markdown::parser::{
    BlockKind, InlineKind, InlineSpan, ListKind, TableAlign, TableCell,
    compute_table_column_shares, dedent_code_block, line_slices, parse_blocks, parse_inline_spans,
    strip_indent_and_quote_prefix,
};
use crate::prefs::Preferences;
use crate::theme::TokenKind;

// A4 geometry in PDF points (1 pt = 1/72 inch)
const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
const MARGIN_X: f32 = 54.0;
const MARGIN_TOP: f32 = 56.0;
const MARGIN_BOTTOM: f32 = 56.0;
const CONTENT_W: f32 = PAGE_W - MARGIN_X * 2.0;

// Clean paper print palette (always crisp light ink on white paper for printing/reading)
const INK: [f32; 3] = [0.145, 0.157, 0.176];
const MUTED: [f32; 3] = [0.404, 0.424, 0.459];
const LINK_COLOR: [f32; 3] = [0.227, 0.384, 0.659];
const RULE_COLOR: [f32; 3] = [0.875, 0.863, 0.831];
const CODE_BG: [f32; 3] = [0.957, 0.953, 0.937];
const CODE_BORDER: [f32; 3] = [0.886, 0.875, 0.847];
const QUOTE_BG: [f32; 3] = [0.969, 0.965, 0.953];
const QUOTE_BAR: [f32; 3] = [0.227, 0.384, 0.659];
const HIGHLIGHT_BG: [f32; 3] = [0.996, 0.941, 0.725];
const TABLE_HEADER_BG: [f32; 3] = [0.945, 0.941, 0.922];
const TABLE_BORDER: [f32; 3] = [0.855, 0.843, 0.812];

fn token_rgb(kind: TokenKind) -> [f32; 3] {
    match kind {
        TokenKind::Keyword => [0.569, 0.212, 0.490],
        TokenKind::String => [0.165, 0.482, 0.282],
        TokenKind::Comment => [0.498, 0.525, 0.565],
        TokenKind::Number => [0.690, 0.345, 0.122],
        TokenKind::Type => [0.145, 0.404, 0.631],
        TokenKind::Function => [0.227, 0.384, 0.659],
        TokenKind::Operator => [0.322, 0.349, 0.392],
        TokenKind::Property => [0.490, 0.302, 0.188],
        TokenKind::Punctuation => [0.420, 0.447, 0.490],
        TokenKind::Added => [0.145, 0.510, 0.267],
        TokenKind::Removed => [0.761, 0.220, 0.188],
    }
}

fn zlib_compress(data: &[u8]) -> Vec<u8> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    let _ = enc.write_all(data);
    enc.finish().unwrap_or_else(|_| data.to_vec())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FontRole {
    Body,
    Bold,
    Italic,
    Mono,
    Cjk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FontSlot {
    Embedded(usize),
    Base14(Base14Font),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Base14Font {
    Helvetica,
    HelveticaBold,
    HelveticaOblique,
    Courier,
}

impl Base14Font {
    fn resource_name(self) -> &'static [u8] {
        match self {
            Base14Font::Helvetica => b"FH0",
            Base14Font::HelveticaBold => b"FH1",
            Base14Font::HelveticaOblique => b"FH2",
            Base14Font::Courier => b"FH3",
        }
    }

    fn base_font_name(self) -> &'static [u8] {
        match self {
            Base14Font::Helvetica => b"Helvetica",
            Base14Font::HelveticaBold => b"Helvetica-Bold",
            Base14Font::HelveticaOblique => b"Helvetica-Oblique",
            Base14Font::Courier => b"Courier",
        }
    }

    fn char_width_1000(self, ch: char) -> f32 {
        if matches!(self, Base14Font::Courier) {
            return 600.0;
        }
        match ch {
            ' ' => 278.0,
            'i' | 'l' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' => 278.0,
            'f' | 'j' | 'r' | 't' | '(' | ')' | '[' | ']' => 333.0,
            'm' | 'w' | 'M' | 'W' => 833.0,
            c if c.is_ascii_uppercase() => 667.0,
            c if c.is_ascii_alphanumeric() => 556.0,
            _ => 600.0,
        }
    }
}

struct EmbeddedFont {
    resource_name: String,
    ps_name: String,
    data: Vec<u8>,
    face_index: u32,
    is_cff: bool,
    units_per_em: f32,
    ascent_1000: f32,
    descent_1000: f32,
    cap_height_1000: f32,
    bbox_1000: [f32; 4],
    italic_angle: f32,
    remapper: GlyphRemapper,
    char_to_cid: HashMap<char, u16>,
    cid_to_char: HashMap<u16, char>,
    cid_widths: HashMap<u16, f32>,
    used: bool,
}

impl EmbeddedFont {
    fn from_bytes(resource_name: String, data: Vec<u8>, face_index: u32) -> Option<Self> {
        let face = Face::parse(&data, face_index).ok()?;
        let is_glyf = face.tables().glyf.is_some();
        let is_cff = face.tables().cff.is_some();
        if !is_glyf && !is_cff {
            return None;
        }
        let upm = f32::from(face.units_per_em()).max(1.0);
        let scale = 1000.0 / upm;
        let bbox = face.global_bounding_box();
        let ps_name = face
            .names()
            .into_iter()
            .find(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
            .and_then(|n| n.to_string())
            .map(|s| {
                s.chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                    .collect::<String>()
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("TyporrFont{resource_name}"));

        let ascent_1000 = f32::from(face.ascender()) * scale;
        let descent_1000 = f32::from(face.descender()) * scale;
        let cap_height_1000 = face
            .capital_height()
            .map(|h| f32::from(h) * scale)
            .unwrap_or(ascent_1000 * 0.72);
        let italic_angle = face.italic_angle();

        Some(Self {
            resource_name,
            ps_name,
            data,
            face_index,
            is_cff: !is_glyf && is_cff,
            units_per_em: upm,
            ascent_1000,
            descent_1000,
            cap_height_1000,
            bbox_1000: [
                f32::from(bbox.x_min) * scale,
                f32::from(bbox.y_min) * scale,
                f32::from(bbox.x_max) * scale,
                f32::from(bbox.y_max) * scale,
            ],
            italic_angle,
            remapper: GlyphRemapper::new(),
            char_to_cid: HashMap::new(),
            cid_to_char: HashMap::new(),
            cid_widths: HashMap::new(),
            used: false,
        })
    }

    fn has_glyph(&self, ch: char) -> bool {
        if self.char_to_cid.contains_key(&ch) {
            return true;
        }
        Face::parse(&self.data, self.face_index)
            .ok()
            .and_then(|f| f.glyph_index(ch))
            .is_some_and(|g| g.0 != 0)
    }

    fn map_char(&mut self, ch: char) -> Option<(u16, f32)> {
        if let Some(&cid) = self.char_to_cid.get(&ch) {
            self.used = true;
            let w = *self.cid_widths.get(&cid).unwrap_or(&500.0);
            return Some((cid, w));
        }
        let face = Face::parse(&self.data, self.face_index).ok()?;
        let gid = face.glyph_index(ch)?;
        if gid.0 == 0 {
            return None;
        }
        let cid = self.remapper.remap(gid.0);
        let adv = face
            .glyph_hor_advance(gid)
            .map(|a| f32::from(a) * 1000.0 / self.units_per_em)
            .unwrap_or(500.0);
        self.char_to_cid.insert(ch, cid);
        self.cid_to_char.entry(cid).or_insert(ch);
        self.cid_widths.insert(cid, adv);
        self.used = true;
        Some((cid, adv))
    }
}

struct FontRegistry {
    fonts: Vec<EmbeddedFont>,
    roles: HashMap<FontRole, usize>,
    used_base14: HashMap<Base14Font, bool>,
}

impl FontRegistry {
    fn load(prefs: &Preferences) -> Self {
        let mut db = Database::new();
        db.load_system_fonts();

        let mut reg = Self {
            fonts: Vec::new(),
            roles: HashMap::new(),
            used_base14: HashMap::new(),
        };

        let mut loaded_ids: HashMap<(fontdb::ID, u32), usize> = HashMap::new();

        let mut try_load = |candidates: &[&str], weight: Weight, style: Style, sample_char: Option<char>| -> Option<usize> {
            // First try preferred TrueType (`glyf`) candidates, then accept CFF OpenType too.
            for prefer_glyf in [true, false] {
                for &fam in candidates {
                    let families = [Family::Name(fam)];
                    let query = Query {
                        families: &families,
                        weight,
                        stretch: fontdb::Stretch::Normal,
                        style,
                    };
                    if let Some(id) = db.query(&query) {
                        if let Some(face_info) = db.face(id) {
                            let key = (id, face_info.index);
                            if let Some(&existing_idx) = loaded_ids.get(&key) {
                                if sample_char.map_or(true, |ch| reg.fonts[existing_idx].has_glyph(ch)) {
                                    return Some(existing_idx);
                                }
                                continue;
                            }
                            let bytes = match &face_info.source {
                                Source::Binary(b) => Some(b.as_ref().as_ref().to_vec()),
                                Source::File(path) => std::fs::read(path).ok(),
                                Source::SharedFile(path, _) => std::fs::read(path).ok(),
                            };
                            if let Some(data) = bytes {
                                let res_name = format!("FE{}", reg.fonts.len());
                                if let Some(font) = EmbeddedFont::from_bytes(res_name, data, face_info.index) {
                                    if prefer_glyf && font.is_cff {
                                        continue;
                                    }
                                    if sample_char.map_or(true, |ch| font.has_glyph(ch)) {
                                        let idx = reg.fonts.len();
                                        reg.fonts.push(font);
                                        loaded_ids.insert(key, idx);
                                        return Some(idx);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            None
        };

        let cjk_candidates: &[&str] = if cfg!(target_os = "windows") {
            &["Microsoft YaHei UI", "Microsoft YaHei", "SimHei", "SimSun", "DengXian", "NSimSun"]
        } else if cfg!(target_os = "macos") {
            &["PingFang SC", "Hiragino Sans GB", "Songti SC", "STHeiti", "Arial Unicode MS"]
        } else {
            &[
                "Noto Sans CJK SC",
                "WenQuanYi Micro Hei",
                "WenQuanYi Zen Hei",
                "Droid Sans Fallback",
                "Source Han Sans SC",
                "AR PL UMing CN",
            ]
        };

        let body_candidates: Vec<&str> = {
            let mut v = vec![prefs.body_font_family()];
            if cfg!(target_os = "windows") {
                v.extend(["Microsoft YaHei UI", "Microsoft YaHei", "Segoe UI", "Arial"]);
            } else if cfg!(target_os = "macos") {
                v.extend(["PingFang SC", "Helvetica Neue", "Helvetica", "Arial"]);
            } else {
                v.extend(["Noto Sans CJK SC", "DejaVu Sans", "Liberation Sans", "Noto Sans", "Ubuntu"]);
            }
            v
        };

        let mono_candidates: Vec<&str> = {
            let mut v = vec![prefs.mono_font_family()];
            if cfg!(target_os = "windows") {
                v.extend(["Cascadia Mono", "Consolas", "Courier New"]);
            } else if cfg!(target_os = "macos") {
                v.extend(["Menlo", "Monaco", "Courier New"]);
            } else {
                v.extend(["DejaVu Sans Mono", "Noto Sans Mono", "Liberation Mono", "Ubuntu Mono"]);
            }
            v
        };

        if let Some(idx) = try_load(&body_candidates, Weight::NORMAL, Style::Normal, Some('A')) {
            reg.roles.insert(FontRole::Body, idx);
        }
        if let Some(idx) = try_load(&body_candidates, Weight::BOLD, Style::Normal, Some('A')) {
            reg.roles.insert(FontRole::Bold, idx);
        }
        if let Some(idx) = try_load(&body_candidates, Weight::NORMAL, Style::Italic, Some('A')) {
            reg.roles.insert(FontRole::Italic, idx);
        }
        if let Some(idx) = try_load(&mono_candidates, Weight::NORMAL, Style::Normal, Some('A')) {
            reg.roles.insert(FontRole::Mono, idx);
        }
        if let Some(idx) = try_load(cjk_candidates, Weight::NORMAL, Style::Normal, Some('中')) {
            reg.roles.insert(FontRole::Cjk, idx);
        } else {
            // Last-resort scan of every installed font face in fontdb for any CJK-capable face
            for face_info in db.faces() {
                let bytes = match &face_info.source {
                    Source::Binary(b) => Some(b.as_ref().as_ref().to_vec()),
                    Source::File(path) => std::fs::read(path).ok(),
                    Source::SharedFile(path, _) => std::fs::read(path).ok(),
                };
                if let Some(data) = bytes {
                    let res_name = format!("FE{}", reg.fonts.len());
                    if let Some(font) = EmbeddedFont::from_bytes(res_name, data, face_info.index) {
                        if font.has_glyph('中') {
                            let idx = reg.fonts.len();
                            reg.fonts.push(font);
                            reg.roles.insert(FontRole::Cjk, idx);
                            break;
                        }
                    }
                }
            }
        }

        reg
    }

    fn resolve_char(&mut self, ch: char, bold: bool, italic: bool, mono: bool) -> (FontSlot, u16, f32) {
        let search_order: [FontRole; 5] = if mono {
            [FontRole::Mono, FontRole::Cjk, FontRole::Body, FontRole::Bold, FontRole::Italic]
        } else if bold {
            [FontRole::Bold, FontRole::Cjk, FontRole::Body, FontRole::Italic, FontRole::Mono]
        } else if italic {
            [FontRole::Italic, FontRole::Body, FontRole::Cjk, FontRole::Bold, FontRole::Mono]
        } else {
            [FontRole::Body, FontRole::Cjk, FontRole::Bold, FontRole::Mono, FontRole::Italic]
        };

        for role in search_order {
            if let Some(&idx) = self.roles.get(&role) {
                if let Some((cid, width_1000)) = self.fonts[idx].map_char(ch) {
                    return (FontSlot::Embedded(idx), cid, width_1000);
                }
            }
        }

        // Also scan any other embedded font slots as fallback (e.g. symbols/math)
        for idx in 0..self.fonts.len() {
            if let Some((cid, width_1000)) = self.fonts[idx].map_char(ch) {
                return (FontSlot::Embedded(idx), cid, width_1000);
            }
        }

        // Base14 fallback (for headless fontless environments)
        let b14 = if mono {
            Base14Font::Courier
        } else if bold {
            Base14Font::HelveticaBold
        } else if italic {
            Base14Font::HelveticaOblique
        } else {
            Base14Font::Helvetica
        };
        self.used_base14.insert(b14, true);
        let byte = if ch.is_ascii() && !ch.is_ascii_control() {
            ch as u16
        } else {
            b'?' as u16
        };
        (FontSlot::Base14(b14), byte, b14.char_width_1000(ch))
    }

    fn resource_name(&self, slot: FontSlot) -> Vec<u8> {
        match slot {
            FontSlot::Embedded(idx) => self.fonts[idx].resource_name.as_bytes().to_vec(),
            FontSlot::Base14(b) => b.resource_name().to_vec(),
        }
    }
}

#[derive(Clone, Debug)]
struct StyledSpan {
    text: String,
    size: f32,
    bold: bool,
    italic: bool,
    mono: bool,
    color: [f32; 3],
    bg: Option<[f32; 3]>,
    underline: bool,
    strike: bool,
    link_url: Option<String>,
}

impl StyledSpan {
    fn plain(text: impl Into<String>, size: f32, color: [f32; 3]) -> Self {
        Self {
            text: text.into(),
            size,
            bold: false,
            italic: false,
            mono: false,
            color,
            bg: None,
            underline: false,
            strike: false,
            link_url: None,
        }
    }
}

#[derive(Clone)]
struct ShapedGlyph {
    slot: FontSlot,
    cid: u16,
    width_pt: f32,
}

#[derive(Clone)]
struct ShapedSegment {
    glyphs: Vec<ShapedGlyph>,
    width_pt: f32,
    size: f32,
    color: [f32; 3],
    bg: Option<[f32; 3]>,
    underline: bool,
    strike: bool,
    link_url: Option<String>,
}

struct WrappedLine {
    segments: Vec<ShapedSegment>,
    width_pt: f32,
    max_size: f32,
}

struct LinkAnnotation {
    rect: Rect,
    url: String,
}

struct PdfImageAsset {
    name: String,
    width_px: u32,
    height_px: u32,
    filter: Filter,
    data: Vec<u8>,
    alpha_mask: Option<Vec<u8>>,
}

struct PageBuilder {
    content: Content,
    links: Vec<LinkAnnotation>,
}

impl PageBuilder {
    fn new() -> Self {
        Self {
            content: Content::new(),
            links: Vec::new(),
        }
    }
}

struct PdfDocBuilder {
    fonts: FontRegistry,
    pages: Vec<PageBuilder>,
    images: Vec<PdfImageAsset>,
    cursor_y: f32,
    base_font_size: f32,
    line_height_mult: f32,
    doc_dir: Option<PathBuf>,
}

impl PdfDocBuilder {
    fn new(prefs: &Preferences, doc_dir: Option<PathBuf>) -> Self {
        // Scale screen pt slightly down for crisp A4 print proportions (16pt screen -> ~11pt print)
        let base_font_size = (prefs.font_size * 0.68).clamp(9.5, 16.0);
        Self {
            fonts: FontRegistry::load(prefs),
            pages: vec![PageBuilder::new()],
            images: Vec::new(),
            cursor_y: PAGE_H - MARGIN_TOP,
            base_font_size,
            line_height_mult: prefs.line_height.clamp(1.4, 2.0),
            doc_dir,
        }
    }

    fn current_page(&mut self) -> &mut PageBuilder {
        self.pages.last_mut().expect("always at least one page")
    }

    fn new_page(&mut self) {
        self.pages.push(PageBuilder::new());
        self.cursor_y = PAGE_H - MARGIN_TOP;
    }

    fn ensure_space(&mut self, height: f32) {
        if self.cursor_y - height < MARGIN_BOTTOM && self.cursor_y < PAGE_H - MARGIN_TOP - 2.0 {
            self.new_page();
        }
    }

    fn draw_rect(&mut self, x: f32, y_bottom: f32, w: f32, h: f32, fill: [f32; 3], stroke: Option<([f32; 3], f32)>) {
        let c = &mut self.current_page().content;
        c.save_state();
        c.set_fill_rgb(fill[0], fill[1], fill[2]);
        if let Some((sc, lw)) = stroke {
            c.set_stroke_rgb(sc[0], sc[1], sc[2]);
            c.set_line_width(lw);
            c.rect(x, y_bottom, w, h);
            c.fill_nonzero_and_stroke();
        } else {
            c.rect(x, y_bottom, w, h);
            c.fill_nonzero();
        }
        c.restore_state();
    }

    fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: [f32; 3], width: f32) {
        let c = &mut self.current_page().content;
        c.save_state();
        c.set_stroke_rgb(color[0], color[1], color[2]);
        c.set_line_width(width);
        c.move_to(x1, y1);
        c.line_to(x2, y2);
        c.stroke();
        c.restore_state();
    }

    fn wrap_spans(&mut self, spans: &[StyledSpan], max_width: f32) -> Vec<WrappedLine> {
        let mut lines: Vec<WrappedLine> = Vec::new();
        let mut cur_segs: Vec<ShapedSegment> = Vec::new();
        let mut cur_w = 0.0_f32;
        let mut cur_max_sz = self.base_font_size;

        let flush_line = |lines: &mut Vec<WrappedLine>,
                          segs: &mut Vec<ShapedSegment>,
                          w: &mut f32,
                          max_sz: &mut f32,
                          default_sz: f32| {
            lines.push(WrappedLine {
                segments: std::mem::take(segs),
                width_pt: *w,
                max_size: *max_sz,
            });
            *w = 0.0;
            *max_sz = default_sz;
        };

        for span in spans {
            let parts: Vec<&str> = span.text.split('\n').collect();
            for (part_idx, part) in parts.iter().enumerate() {
                if part_idx > 0 {
                    flush_line(&mut lines, &mut cur_segs, &mut cur_w, &mut cur_max_sz, span.size);
                }
                if part.is_empty() {
                    continue;
                }
                let tokens = tokenize_for_wrap(part);
                for tok in tokens {
                    let mut glyphs = Vec::with_capacity(tok.chars().count());
                    let mut tok_w = 0.0_f32;
                    for ch in tok.chars() {
                        let (slot, cid, w1000) =
                            self.fonts.resolve_char(ch, span.bold, span.italic, span.mono);
                        let w_pt = w1000 * span.size / 1000.0;
                        glyphs.push(ShapedGlyph {
                            slot,
                            cid,
                            width_pt: w_pt,
                        });
                        tok_w += w_pt;
                    }
                    let extra_pad = if span.bg.is_some() { 2.0 } else { 0.0 };

                    if cur_w > 0.0 && cur_w + tok_w + extra_pad > max_width {
                        flush_line(&mut lines, &mut cur_segs, &mut cur_w, &mut cur_max_sz, span.size);
                        // Skip leading whitespace on newly wrapped line
                        if tok.chars().all(|c| c == ' ') {
                            continue;
                        }
                    }

                    // If a single word/token is wider than max_width, break by character
                    if cur_w == 0.0 && tok_w > max_width && glyphs.len() > 1 {
                        let mut chunk = Vec::new();
                        let mut chunk_w = 0.0_f32;
                        for g in glyphs {
                            if !chunk.is_empty() && chunk_w + g.width_pt > max_width {
                                cur_segs.push(ShapedSegment {
                                    glyphs: std::mem::take(&mut chunk),
                                    width_pt: chunk_w,
                                    size: span.size,
                                    color: span.color,
                                    bg: span.bg,
                                    underline: span.underline,
                                    strike: span.strike,
                                    link_url: span.link_url.clone(),
                                });
                                cur_w = chunk_w;
                                cur_max_sz = cur_max_sz.max(span.size);
                                flush_line(&mut lines, &mut cur_segs, &mut cur_w, &mut cur_max_sz, span.size);
                                chunk_w = 0.0;
                            }
                            chunk_w += g.width_pt;
                            chunk.push(g);
                        }
                        if !chunk.is_empty() {
                            cur_segs.push(ShapedSegment {
                                glyphs: chunk,
                                width_pt: chunk_w,
                                size: span.size,
                                color: span.color,
                                bg: span.bg,
                                underline: span.underline,
                                strike: span.strike,
                                link_url: span.link_url.clone(),
                            });
                            cur_w += chunk_w;
                            cur_max_sz = cur_max_sz.max(span.size);
                        }
                        continue;
                    }

                    cur_segs.push(ShapedSegment {
                        glyphs,
                        width_pt: tok_w,
                        size: span.size,
                        color: span.color,
                        bg: span.bg,
                        underline: span.underline,
                        strike: span.strike,
                        link_url: span.link_url.clone(),
                    });
                    cur_w += tok_w;
                    cur_max_sz = cur_max_sz.max(span.size);
                }
            }
        }

        if !cur_segs.is_empty() || lines.is_empty() {
            flush_line(
                &mut lines,
                &mut cur_segs,
                &mut cur_w,
                &mut cur_max_sz,
                self.base_font_size,
            );
        }
        lines
    }

    fn paint_wrapped_line(&mut self, line: &WrappedLine, x_start: f32, baseline_y: f32) {
        let mut x = x_start;
        for seg in &line.segments {
            if let Some(bg) = seg.bg {
                let pad_x = 1.5;
                let y_bot = baseline_y - seg.size * 0.24;
                let h = seg.size * 1.18;
                self.draw_rect(x - pad_x, y_bot, seg.width_pt + pad_x * 2.0, h, bg, None);
            }

            // Group consecutive glyphs sharing the same FontSlot for compact PDF content streams
            let mut idx = 0;
            let mut gx = x;
            while idx < seg.glyphs.len() {
                let slot = seg.glyphs[idx].slot;
                let res_name = self.fonts.resource_name(slot);
                let mut raw_bytes: Vec<u8> = Vec::new();
                let mut run_w = 0.0_f32;
                while idx < seg.glyphs.len() && seg.glyphs[idx].slot == slot {
                    let g = &seg.glyphs[idx];
                    match slot {
                        FontSlot::Embedded(_) => {
                            raw_bytes.extend_from_slice(&g.cid.to_be_bytes());
                        }
                        FontSlot::Base14(_) => {
                            raw_bytes.push((g.cid & 0xFF) as u8);
                        }
                    }
                    run_w += g.width_pt;
                    idx += 1;
                }

                let c = &mut self.current_page().content;
                c.save_state();
                c.set_fill_rgb(seg.color[0], seg.color[1], seg.color[2]);
                c.begin_text();
                c.set_font(Name(&res_name), seg.size);
                c.next_line(gx, baseline_y);
                c.show(Str(&raw_bytes));
                c.end_text();
                c.restore_state();
                gx += run_w;
            }

            if seg.underline {
                let uy = baseline_y - seg.size * 0.14;
                self.draw_line(x, uy, x + seg.width_pt, uy, seg.color, 0.6);
            }
            if seg.strike {
                let sy = baseline_y + seg.size * 0.30;
                self.draw_line(x, sy, x + seg.width_pt, sy, seg.color, 0.7);
            }
            if let Some(url) = &seg.link_url {
                if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:") {
                    self.current_page().links.push(LinkAnnotation {
                        rect: Rect::new(
                            x,
                            baseline_y - seg.size * 0.25,
                            x + seg.width_pt,
                            baseline_y + seg.size * 0.9,
                        ),
                        url: url.clone(),
                    });
                }
            }

            x += seg.width_pt;
        }
    }

    fn emit_inline_spans(
        &self,
        raw: &str,
        base_size: f32,
        base_bold: bool,
        base_italic: bool,
        base_color: [f32; 3],
        out: &mut Vec<StyledSpan>,
    ) {
        let parsed = parse_inline_spans(raw);
        let mut pos = 0usize;
        for sp in parsed {
            if sp.full_range.start > pos {
                let plain = &raw[pos..sp.full_range.start];
                if !plain.is_empty() {
                    out.push(StyledSpan {
                        text: plain.to_string(),
                        size: base_size,
                        bold: base_bold,
                        italic: base_italic,
                        mono: false,
                        color: base_color,
                        bg: None,
                        underline: false,
                        strike: false,
                        link_url: None,
                    });
                }
            }
            self.emit_single_inline(raw, &sp, base_size, base_bold, base_italic, base_color, None, false, false, None, out);
            pos = sp.full_range.end;
        }
        if pos < raw.len() {
            let tail = &raw[pos..];
            if !tail.is_empty() {
                out.push(StyledSpan {
                    text: tail.to_string(),
                    size: base_size,
                    bold: base_bold,
                    italic: base_italic,
                    mono: false,
                    color: base_color,
                    bg: None,
                    underline: false,
                    strike: false,
                    link_url: None,
                });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_single_inline(
        &self,
        raw: &str,
        sp: &InlineSpan,
        size: f32,
        bold: bool,
        italic: bool,
        color: [f32; 3],
        bg: Option<[f32; 3]>,
        underline: bool,
        strike: bool,
        link_url: Option<String>,
        out: &mut Vec<StyledSpan>,
    ) {
        let inner = &raw[sp.inner_range.clone()];
        match &sp.kind {
            InlineKind::LineBreak => {
                out.push(StyledSpan::plain("\n", size, color));
            }
            InlineKind::Escape => {
                out.push(StyledSpan {
                    text: inner.to_string(),
                    size,
                    bold,
                    italic,
                    mono: false,
                    color,
                    bg,
                    underline,
                    strike,
                    link_url,
                });
            }
            InlineKind::Code => {
                out.push(StyledSpan {
                    text: inner.to_string(),
                    size: (size * 0.90).max(8.5),
                    bold,
                    italic: false,
                    mono: true,
                    color,
                    bg: Some(CODE_BG),
                    underline,
                    strike,
                    link_url,
                });
            }
            InlineKind::Kbd => {
                out.push(StyledSpan {
                    text: format!(" {inner} "),
                    size: (size * 0.86).max(8.0),
                    bold: true,
                    italic: false,
                    mono: true,
                    color,
                    bg: Some(CODE_BG),
                    underline,
                    strike,
                    link_url,
                });
            }
            InlineKind::Math => {
                out.push(StyledSpan {
                    text: prettify_tex(inner),
                    size,
                    bold,
                    italic: true,
                    mono: false,
                    color,
                    bg,
                    underline,
                    strike,
                    link_url,
                });
            }
            InlineKind::FootnoteRef { label } => {
                out.push(StyledSpan {
                    text: format!("[{label}]"),
                    size: (size * 0.78).max(7.5),
                    bold: false,
                    italic: false,
                    mono: false,
                    color: LINK_COLOR,
                    bg,
                    underline,
                    strike,
                    link_url,
                });
            }
            InlineKind::Image { url } => {
                let label = if inner.is_empty() { url.as_str() } else { inner };
                out.push(StyledSpan {
                    text: format!("[{label}]"),
                    size,
                    bold,
                    italic: true,
                    mono: false,
                    color: MUTED,
                    bg,
                    underline,
                    strike,
                    link_url: Some(url.clone()),
                });
            }
            InlineKind::Bold => self.emit_nested(inner, size, true, italic, color, bg, underline, strike, link_url, out),
            InlineKind::Italic => self.emit_nested(inner, size, bold, true, color, bg, underline, strike, link_url, out),
            InlineKind::BoldItalic => self.emit_nested(inner, size, true, true, color, bg, underline, strike, link_url, out),
            InlineKind::Strike => self.emit_nested(inner, size, bold, italic, MUTED, bg, underline, true, link_url, out),
            InlineKind::Highlight => self.emit_nested(inner, size, bold, italic, color, Some(HIGHLIGHT_BG), underline, strike, link_url, out),
            InlineKind::Underline => self.emit_nested(inner, size, bold, italic, color, bg, true, strike, link_url, out),
            InlineKind::Link { url } => self.emit_nested(inner, size, bold, italic, LINK_COLOR, bg, true, strike, Some(url.clone()), out),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_nested(
        &self,
        inner: &str,
        size: f32,
        bold: bool,
        italic: bool,
        color: [f32; 3],
        bg: Option<[f32; 3]>,
        underline: bool,
        strike: bool,
        link_url: Option<String>,
        out: &mut Vec<StyledSpan>,
    ) {
        let nested = parse_inline_spans(inner);
        if nested.is_empty() {
            out.push(StyledSpan {
                text: inner.to_string(),
                size,
                bold,
                italic,
                mono: false,
                color,
                bg,
                underline,
                strike,
                link_url,
            });
            return;
        }
        let mut pos = 0usize;
        for child in nested {
            if child.full_range.start > pos {
                out.push(StyledSpan {
                    text: inner[pos..child.full_range.start].to_string(),
                    size,
                    bold,
                    italic,
                    mono: false,
                    color,
                    bg,
                    underline,
                    strike,
                    link_url: link_url.clone(),
                });
            }
            self.emit_single_inline(
                inner,
                &child,
                size,
                bold,
                italic,
                color,
                bg,
                underline,
                strike,
                link_url.clone(),
                out,
            );
            pos = child.full_range.end;
        }
        if pos < inner.len() {
            out.push(StyledSpan {
                text: inner[pos..].to_string(),
                size,
                bold,
                italic,
                mono: false,
                color,
                bg,
                underline,
                strike,
                link_url,
            });
        }
    }

    fn render_markdown(&mut self, text: &str) {
        let blocks = parse_blocks(text);
        let index = DocumentIndex::build(text, &blocks);
        let base_sz = self.base_font_size;
        let line_mult = self.line_height_mult;

        for (block_idx, block) in blocks.iter().enumerate() {
            match &block.kind {
                BlockKind::Blank => {
                    self.cursor_y = (self.cursor_y - base_sz * 0.45).max(MARGIN_BOTTOM);
                }

                BlockKind::HtmlComment => {}

                BlockKind::FootnoteDef { label, content_range } => {
                    let fn_sz = (base_sz * 0.88).max(8.5);
                    let lh = fn_sz * line_mult;
                    let mut spans = vec![StyledSpan {
                        text: format!("[{label}] "),
                        size: fn_sz,
                        bold: true,
                        italic: false,
                        mono: false,
                        color: LINK_COLOR,
                        bg: None,
                        underline: false,
                        strike: false,
                        link_url: None,
                    }];
                    self.emit_inline_spans(&text[content_range.clone()], fn_sz, false, false, MUTED, &mut spans);
                    let wrapped = self.wrap_spans(&spans, CONTENT_W);
                    for wl in &wrapped {
                        self.ensure_space(lh);
                        self.paint_wrapped_line(wl, MARGIN_X, self.cursor_y - fn_sz * 0.85);
                        self.cursor_y -= lh;
                    }
                    self.cursor_y -= 4.0;
                }

                BlockKind::FrontMatter { .. } => {
                    let raw = text[block.range.clone()].trim();
                    if raw.is_empty() {
                        continue;
                    }
                    let code_sz = (base_sz * 0.84).max(8.5);
                    let lh = code_sz * 1.4;
                    let lines_raw: Vec<&str> = raw.lines().collect();
                    let pad = 8.0;
                    let box_h = lines_raw.len() as f32 * lh + pad * 2.0;
                    self.ensure_space(box_h.min(200.0));
                    let top_y = self.cursor_y;
                    let y_bot = (top_y - box_h).max(MARGIN_BOTTOM);
                    self.draw_rect(MARGIN_X, y_bot, CONTENT_W, top_y - y_bot, CODE_BG, Some((CODE_BORDER, 0.5)));
                    let mut y = top_y - pad - code_sz * 0.85;
                    for line in lines_raw {
                        if y < MARGIN_BOTTOM {
                            break;
                        }
                        let spans = [StyledSpan {
                            text: line.to_string(),
                            size: code_sz,
                            bold: false,
                            italic: false,
                            mono: true,
                            color: MUTED,
                            bg: None,
                            underline: false,
                            strike: false,
                            link_url: None,
                        }];
                        let wrapped = self.wrap_spans(&spans, CONTENT_W - pad * 2.0);
                        if let Some(wl) = wrapped.first() {
                            self.paint_wrapped_line(wl, MARGIN_X + pad, y);
                        }
                        y -= lh;
                    }
                    self.cursor_y = y_bot - 10.0;
                }

                BlockKind::Heading { level, content_range, .. } => {
                    let scale = match level {
                        1 => 1.85,
                        2 => 1.42,
                        3 => 1.20,
                        4 => 1.08,
                        5 => 1.00,
                        _ => 0.94,
                    };
                    let h_sz = (base_sz * scale).round();
                    let h_lh = h_sz * 1.32;
                    let top_gap = if block_idx == 0 { 0.0 } else { h_sz * 0.72 };
                    let mut spans = Vec::new();
                    self.emit_inline_spans(&text[content_range.clone()], h_sz, true, false, INK, &mut spans);
                    let wrapped = self.wrap_spans(&spans, CONTENT_W);
                    let total_h = top_gap + wrapped.len() as f32 * h_lh + if *level <= 2 { 10.0 } else { 5.0 };

                    // Orphan heading prevention: keep heading with at least 2 lines of following text
                    self.ensure_space(total_h + base_sz * line_mult * 2.0);
                    if self.cursor_y < PAGE_H - MARGIN_TOP - 1.0 {
                        self.cursor_y -= top_gap;
                    }

                    for wl in &wrapped {
                        self.ensure_space(h_lh);
                        let baseline = self.cursor_y - h_sz * 0.85;
                        self.paint_wrapped_line(wl, MARGIN_X, baseline);
                        self.cursor_y -= h_lh;
                    }
                    if *level <= 2 {
                        let rule_y = self.cursor_y + 2.0;
                        self.draw_line(MARGIN_X, rule_y, MARGIN_X + CONTENT_W, rule_y, RULE_COLOR, 0.7);
                        self.cursor_y -= 8.0;
                    } else {
                        self.cursor_y -= 4.0;
                    }
                }

                BlockKind::Paragraph => {
                    let indent_pt = if block.indent >= 2 {
                        (8.0 + block.indent as f32 * 4.0).min(120.0)
                    } else {
                        0.0
                    };
                    let strip = if block.indent >= 2 {
                        strip_indent_and_quote_prefix(&text[block.range.clone()], block.indent, 0)
                    } else {
                        0
                    };
                    let vis_slice = &text[(block.range.start + strip)..block.range.end];
                    let mut spans = Vec::new();
                    self.emit_inline_spans(vis_slice, base_sz, false, false, INK, &mut spans);
                    let wrapped = self.wrap_spans(&spans, (CONTENT_W - indent_pt).max(80.0));
                    let lh = base_sz * line_mult;
                    for wl in &wrapped {
                        self.ensure_space(lh);
                        let baseline = self.cursor_y - wl.max_size * 0.85;
                        self.paint_wrapped_line(wl, MARGIN_X + indent_pt, baseline);
                        self.cursor_y -= lh;
                    }
                    self.cursor_y -= base_sz * 0.55;
                }

                BlockKind::Blockquote { lines: q_lines } => {
                    let lh = base_sz * line_mult;
                    let pad_x = 12.0;
                    let pad_y = 6.0;
                    let mut laid_out: Vec<(usize, WrappedLine)> = Vec::new();
                    for ql in q_lines {
                        let extra_indent = ql.depth.saturating_sub(1) as f32 * 12.0;
                        let mut spans = Vec::new();
                        self.emit_inline_spans(
                            &text[ql.content_range.clone()],
                            base_sz,
                            false,
                            false,
                            MUTED,
                            &mut spans,
                        );
                        let wrapped = self.wrap_spans(&spans, (CONTENT_W - pad_x * 2.0 - extra_indent).max(80.0));
                        for wl in wrapped {
                            laid_out.push((ql.depth, wl));
                        }
                    }

                    let mut idx = 0;
                    while idx < laid_out.len() {
                        let avail_h = self.cursor_y - MARGIN_BOTTOM;
                        if avail_h < lh + pad_y * 2.0 {
                            self.new_page();
                        }
                        let max_lines = (((self.cursor_y - MARGIN_BOTTOM - pad_y * 2.0) / lh).floor() as usize).max(1);
                        let end = (idx + max_lines).min(laid_out.len());
                        let slice_h = (end - idx) as f32 * lh + pad_y * 2.0;
                        let top_y = self.cursor_y;
                        let bot_y = top_y - slice_h;

                        self.draw_rect(MARGIN_X, bot_y, CONTENT_W, slice_h, QUOTE_BG, None);
                        self.draw_rect(MARGIN_X, bot_y, 2.6, slice_h, QUOTE_BAR, None);

                        let mut y = top_y - pad_y;
                        for (depth, wl) in &laid_out[idx..end] {
                            let extra_indent = depth.saturating_sub(1) as f32 * 12.0;
                            if *depth > 1 {
                                self.draw_rect(
                                    MARGIN_X + pad_x + extra_indent - 8.0,
                                    y - lh + 2.0,
                                    1.5,
                                    lh - 3.0,
                                    RULE_COLOR,
                                    None,
                                );
                            }
                            self.paint_wrapped_line(wl, MARGIN_X + pad_x + extra_indent, y - base_sz * 0.85);
                            y -= lh;
                        }
                        self.cursor_y = bot_y;
                        idx = end;
                        if idx < laid_out.len() {
                            self.new_page();
                        }
                    }
                    self.cursor_y -= 8.0;
                }

                BlockKind::ListItem {
                    kind,
                    indent,
                    marker_text,
                    checked,
                    content_range,
                    ..
                } => {
                    let levels = (*indent + 1) / 2;
                    let indent_pt = levels as f32 * 14.0 + 4.0;
                    let marker_w = 18.0;
                    let text_x = MARGIN_X + indent_pt + marker_w;
                    let text_w = (CONTENT_W - indent_pt - marker_w).max(80.0);
                    let lh = base_sz * line_mult;
                    let is_checked = checked.unwrap_or(false);
                    let color = if is_checked { MUTED } else { INK };

                    let mut spans = Vec::new();
                    self.emit_inline_spans(&text[content_range.clone()], base_sz, false, false, color, &mut spans);
                    if is_checked {
                        for sp in &mut spans {
                            sp.strike = true;
                        }
                    }
                    let wrapped = self.wrap_spans(&spans, text_w);

                    for (li, wl) in wrapped.iter().enumerate() {
                        self.ensure_space(lh);
                        let baseline = self.cursor_y - base_sz * 0.85;
                        if li == 0 {
                            let mx = MARGIN_X + indent_pt;
                            match kind {
                                ListKind::Task => {
                                    let box_sz = base_sz * 0.82;
                                    let box_y = baseline - box_sz * 0.1;
                                    if is_checked {
                                        self.draw_rect(mx + 2.0, box_y, box_sz, box_sz, LINK_COLOR, None);
                                        // White checkmark inside checked box
                                        let c = &mut self.current_page().content;
                                        c.save_state();
                                        c.set_stroke_rgb(1.0, 1.0, 1.0);
                                        c.set_line_width(1.1);
                                        c.move_to(mx + 4.0, box_y + box_sz * 0.48);
                                        c.line_to(mx + 2.0 + box_sz * 0.42, box_y + box_sz * 0.22);
                                        c.line_to(mx + 2.0 + box_sz * 0.80, box_y + box_sz * 0.78);
                                        c.stroke();
                                        c.restore_state();
                                    } else {
                                        self.draw_rect(
                                            mx + 2.0,
                                            box_y,
                                            box_sz,
                                            box_sz,
                                            [1.0, 1.0, 1.0],
                                            Some((MUTED, 0.8)),
                                        );
                                    }
                                }
                                ListKind::Bullet => {
                                    let dot_r = 2.0;
                                    let dy = baseline + base_sz * 0.28;
                                    self.draw_rect(mx + 5.0, dy - dot_r, dot_r * 2.0, dot_r * 2.0, MUTED, None);
                                }
                                ListKind::Ordered => {
                                    let m_spans = [StyledSpan::plain(marker_text.clone(), base_sz * 0.92, MUTED)];
                                    let m_wrapped = self.wrap_spans(&m_spans, marker_w);
                                    if let Some(mw) = m_wrapped.first() {
                                        self.paint_wrapped_line(mw, mx, baseline);
                                    }
                                }
                            }
                        }
                        self.paint_wrapped_line(wl, text_x, baseline);
                        self.cursor_y -= lh;
                    }
                    self.cursor_y -= 2.5;
                }

                BlockKind::CodeBlock { language: lang, code_range, quote_depth } => {
                    let code_sz = (base_sz * 0.86).max(8.5);
                    let lh = code_sz * 1.42;
                    let pad_x = 12.0;
                    let pad_y = 9.0;
                    let indent_pt = if block.indent >= 2 {
                        (8.0 + block.indent as f32 * 4.0).min(120.0)
                    } else {
                        0.0
                    };
                    let quote_pad = if *quote_depth > 0 { 12.0 } else { 0.0 };
                    let box_x = MARGIN_X + indent_pt + quote_pad;
                    let box_w = (CONTENT_W - indent_pt - quote_pad).max(120.0);
                    let dedented = dedent_code_block(&text[code_range.clone()], block.indent, *quote_depth);
                    let code_slice = dedented.as_str();
                    let all_hl = highlight_code(code_slice, lang);
                    let rel_lines = line_slices(code_slice);

                    let mut wrapped_code: Vec<WrappedLine> = Vec::new();
                    for rl in rel_lines {
                        let line_text = &code_slice[rl.clone()];
                        if line_text.is_empty() {
                            wrapped_code.push(WrappedLine {
                                segments: Vec::new(),
                                width_pt: 0.0,
                                max_size: code_sz,
                            });
                            continue;
                        }
                        let mut spans: Vec<StyledSpan> = Vec::new();
                        let mut pos = 0usize;
                        for sp in all_hl
                            .iter()
                            .filter(|sp| sp.range.end > rl.start && sp.range.start < rl.end)
                        {
                            let s = sp.range.start.saturating_sub(rl.start);
                            let e = sp.range.end.min(rl.end) - rl.start;
                            if s > pos {
                                spans.push(StyledSpan {
                                    text: line_text[pos..s].to_string(),
                                    size: code_sz,
                                    bold: false,
                                    italic: false,
                                    mono: true,
                                    color: INK,
                                    bg: None,
                                    underline: false,
                                    strike: false,
                                    link_url: None,
                                });
                            }
                            if e > s {
                                spans.push(StyledSpan {
                                    text: line_text[s..e].to_string(),
                                    size: code_sz,
                                    bold: false,
                                    italic: sp.kind == TokenKind::Comment,
                                    mono: true,
                                    color: token_rgb(sp.kind),
                                    bg: None,
                                    underline: false,
                                    strike: false,
                                    link_url: None,
                                });
                            }
                            pos = e.max(pos);
                        }
                        if pos < line_text.len() {
                            spans.push(StyledSpan {
                                text: line_text[pos..].to_string(),
                                size: code_sz,
                                bold: false,
                                italic: false,
                                mono: true,
                                color: INK,
                                bg: None,
                                underline: false,
                                strike: false,
                                link_url: None,
                            });
                        }
                        let wl = self.wrap_spans(&spans, box_w - pad_x * 2.0);
                        wrapped_code.extend(wl);
                    }
                    if wrapped_code.is_empty() {
                        wrapped_code.push(WrappedLine {
                            segments: Vec::new(),
                            width_pt: 0.0,
                            max_size: code_sz,
                        });
                    }

                    let header_h = if lang.is_empty() { 0.0 } else { 18.0 };
                    let mut idx = 0;
                    while idx < wrapped_code.len() {
                        let chunk_header = if idx == 0 { header_h } else { 0.0 };
                        let min_need = chunk_header + lh + pad_y * 2.0;
                        if self.cursor_y - min_need < MARGIN_BOTTOM {
                            self.new_page();
                        }
                        let max_lines = (((self.cursor_y - MARGIN_BOTTOM - chunk_header - pad_y * 2.0) / lh).floor() as usize).max(1);
                        let end = (idx + max_lines).min(wrapped_code.len());
                        let box_h = chunk_header + (end - idx) as f32 * lh + pad_y * 2.0;
                        let top_y = self.cursor_y;
                        let bot_y = top_y - box_h;

                        if *quote_depth > 0 {
                            self.draw_rect(MARGIN_X + indent_pt, bot_y, 2.6, box_h, QUOTE_BAR, None);
                        }
                        self.draw_rect(box_x, bot_y, box_w, box_h, CODE_BG, Some((CODE_BORDER, 0.5)));

                        let mut y = top_y - pad_y;
                        if chunk_header > 0.0 {
                            let lbl = language_label(lang);
                            let l_spans = [StyledSpan {
                                text: lbl.to_string(),
                                size: 8.5,
                                bold: true,
                                italic: false,
                                mono: true,
                                color: MUTED,
                                bg: None,
                                underline: false,
                                strike: false,
                                link_url: None,
                            }];
                            let lw = self.wrap_spans(&l_spans, box_w - pad_x * 2.0);
                            if let Some(first) = lw.first() {
                                self.paint_wrapped_line(first, box_x + pad_x, y - 7.5);
                            }
                            self.draw_line(
                                box_x,
                                y - 13.0,
                                box_x + box_w,
                                y - 13.0,
                                CODE_BORDER,
                                0.4,
                            );
                            y -= chunk_header;
                        }

                        for wl in &wrapped_code[idx..end] {
                            self.paint_wrapped_line(wl, box_x + pad_x, y - code_sz * 0.85);
                            y -= lh;
                        }
                        self.cursor_y = bot_y;
                        idx = end;
                        if idx < wrapped_code.len() {
                            self.new_page();
                        }
                    }
                    self.cursor_y -= 10.0;
                }

                BlockKind::MathBlock { body_range } => {
                    let pretty = prettify_tex(text[body_range.clone()].trim());
                    let m_sz = base_sz * 1.08;
                    let lh = m_sz * 1.45;
                    let pad = 10.0;
                    let spans = [StyledSpan {
                        text: pretty,
                        size: m_sz,
                        bold: false,
                        italic: true,
                        mono: false,
                        color: INK,
                        bg: None,
                        underline: false,
                        strike: false,
                        link_url: None,
                    }];
                    let wrapped = self.wrap_spans(&spans, CONTENT_W - pad * 2.0);
                    let box_h = wrapped.len() as f32 * lh + pad * 2.0;
                    self.ensure_space(box_h);
                    let top_y = self.cursor_y;
                    let bot_y = top_y - box_h;
                    self.draw_rect(MARGIN_X, bot_y, CONTENT_W, box_h, QUOTE_BG, Some((CODE_BORDER, 0.5)));
                    let mut y = top_y - pad;
                    for wl in &wrapped {
                        let cx = MARGIN_X + ((CONTENT_W - wl.width_pt) * 0.5).max(pad);
                        self.paint_wrapped_line(wl, cx, y - m_sz * 0.85);
                        y -= lh;
                    }
                    self.cursor_y = bot_y - 10.0;
                }

                BlockKind::Table { headers, alignments: aligns, rows } => {
                    let cols = headers.len().max(1);
                    let shares = compute_table_column_shares(headers, rows, cols);
                    let col_widths: Vec<f32> = shares.iter().map(|&s| s * CONTENT_W).collect();
                    let cell_sz = (base_sz * 0.90).max(8.5);
                    let cell_lh = cell_sz * 1.38;
                    let pad_x = 7.0;
                    let pad_y = 5.5;

                    let render_row = |this: &mut Self, cells: &[TableCell], is_header: bool| {
                        let mut wrapped_cells: Vec<Vec<WrappedLine>> = Vec::with_capacity(cols);
                        let mut max_lines = 1usize;
                        for c_idx in 0..cols {
                            let raw_cell = cells.get(c_idx).map(|c| c.text.as_str()).unwrap_or("");
                            let mut spans = Vec::new();
                            this.emit_inline_spans(raw_cell, cell_sz, is_header, false, INK, &mut spans);
                            let w = (col_widths[c_idx] - pad_x * 2.0).max(24.0);
                            let wl = this.wrap_spans(&spans, w);
                            max_lines = max_lines.max(wl.len());
                            wrapped_cells.push(wl);
                        }
                        let row_h = max_lines as f32 * cell_lh + pad_y * 2.0;
                        this.ensure_space(row_h);
                        let top_y = this.cursor_y;
                        let bot_y = top_y - row_h;

                        let bg = if is_header { TABLE_HEADER_BG } else { [1.0, 1.0, 1.0] };
                        this.draw_rect(MARGIN_X, bot_y, CONTENT_W, row_h, bg, Some((TABLE_BORDER, 0.5)));

                        let mut cx = MARGIN_X;
                        for c_idx in 0..cols {
                            let cw = col_widths[c_idx];
                            if c_idx > 0 {
                                this.draw_line(cx, top_y, cx, bot_y, TABLE_BORDER, 0.5);
                            }
                            let align = aligns.get(c_idx).copied().unwrap_or(TableAlign::Left);
                            let mut y = top_y - pad_y;
                            for wl in &wrapped_cells[c_idx] {
                                let tx = match align {
                                    TableAlign::Center => cx + ((cw - wl.width_pt) * 0.5).max(pad_x),
                                    TableAlign::Right => cx + (cw - pad_x - wl.width_pt).max(pad_x),
                                    TableAlign::Left => cx + pad_x,
                                };
                                this.paint_wrapped_line(wl, tx, y - cell_sz * 0.85);
                                y -= cell_lh;
                            }
                            cx += cw;
                        }
                        this.cursor_y = bot_y;
                    };

                    render_row(self, headers, true);
                    for row in rows {
                        render_row(self, row, false);
                    }
                    self.cursor_y -= 10.0;
                }

                BlockKind::HorizontalRule => {
                    self.ensure_space(16.0);
                    let y = self.cursor_y - 7.0;
                    self.draw_line(MARGIN_X, y, MARGIN_X + CONTENT_W, y, RULE_COLOR, 0.8);
                    self.cursor_y -= 16.0;
                }

                BlockKind::Toc => {
                    if index.headings.is_empty() {
                        continue;
                    }
                    let toc_sz = (base_sz * 0.92).max(9.0);
                    let lh = toc_sz * 1.48;
                    let pad = 10.0;
                    let title_h = lh + 4.0;
                    let box_h = title_h + index.headings.len() as f32 * lh + pad * 2.0;
                    self.ensure_space(box_h.min(240.0));

                    let title_spans = [StyledSpan {
                        text: "Table of Contents".to_string(),
                        size: toc_sz,
                        bold: true,
                        italic: false,
                        mono: false,
                        color: MUTED,
                        bg: None,
                        underline: false,
                        strike: false,
                        link_url: None,
                    }];
                    let tw = self.wrap_spans(&title_spans, CONTENT_W - pad * 2.0);
                    if let Some(first) = tw.first() {
                        self.paint_wrapped_line(first, MARGIN_X + pad, self.cursor_y - pad - toc_sz * 0.85);
                    }
                    self.cursor_y -= pad + title_h;

                    for h in &index.headings {
                        self.ensure_space(lh);
                        let indent = (h.level.saturating_sub(1) as f32) * 12.0;
                        let h_spans = [StyledSpan::plain(h.title.clone(), toc_sz, LINK_COLOR)];
                        let hw = self.wrap_spans(&h_spans, (CONTENT_W - pad * 2.0 - indent).max(60.0));
                        if let Some(first) = hw.first() {
                            self.paint_wrapped_line(first, MARGIN_X + pad + indent, self.cursor_y - toc_sz * 0.85);
                        }
                        self.cursor_y -= lh;
                    }
                    self.cursor_y -= 10.0;
                }

                BlockKind::Image { alt, url, width, centered } => {
                    if let Some(img_idx) = self.load_local_image(url) {
                        let asset = &self.images[img_idx];
                        let name = asset.name.clone();
                        let nat_w = asset.width_px.max(1) as f32;
                        let nat_h = asset.height_px.max(1) as f32;

                        let target_w = width
                            .map(|w| (w * 0.75).min(CONTENT_W))
                            .unwrap_or_else(|| (nat_w * 0.75).min(CONTENT_W));
                        let max_h = (PAGE_H - MARGIN_TOP - MARGIN_BOTTOM) * 0.65;
                        let scale = (target_w / nat_w).min(max_h / nat_h).min(1.0);
                        let draw_w = nat_w * scale;
                        let draw_h = nat_h * scale;
                        let caption_h = if alt.is_empty() { 0.0 } else { 16.0 };

                        self.ensure_space(draw_h + caption_h + 12.0);
                        let y_bot = self.cursor_y - draw_h;
                        let x = if *centered || width.is_none() {
                            MARGIN_X + ((CONTENT_W - draw_w) * 0.5).max(0.0)
                        } else {
                            MARGIN_X
                        };

                        let c = &mut self.current_page().content;
                        c.save_state();
                        c.transform([draw_w, 0.0, 0.0, draw_h, x, y_bot]);
                        c.x_object(Name(name.as_bytes()));
                        c.restore_state();
                        self.cursor_y = y_bot - 4.0;

                        if !alt.is_empty() {
                            let cap_spans = [StyledSpan::plain(alt.clone(), (base_sz * 0.84).max(8.0), MUTED)];
                            let cw = self.wrap_spans(&cap_spans, CONTENT_W);
                            if let Some(first) = cw.first() {
                                let cx = MARGIN_X + ((CONTENT_W - first.width_pt) * 0.5).max(0.0);
                                self.paint_wrapped_line(first, cx, self.cursor_y - 9.0);
                            }
                            self.cursor_y -= caption_h;
                        }
                        self.cursor_y -= 8.0;
                    } else {
                        let fallback = if alt.is_empty() {
                            format!("[Image: {url}]")
                        } else {
                            format!("[Image: {alt}]")
                        };
                        let spans = [StyledSpan::plain(fallback, base_sz * 0.9, MUTED)];
                        let wrapped = self.wrap_spans(&spans, CONTENT_W);
                        let lh = base_sz * line_mult;
                        for wl in &wrapped {
                            self.ensure_space(lh);
                            self.paint_wrapped_line(wl, MARGIN_X, self.cursor_y - base_sz * 0.85);
                            self.cursor_y -= lh;
                        }
                        self.cursor_y -= 6.0;
                    }
                }
            }
        }
    }

    fn load_local_image(&mut self, url: &str) -> Option<usize> {
        let trimmed = url.trim();
        if trimmed.is_empty() || trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            return None;
        }
        let path = if let Some(rest) = trimmed.strip_prefix("file://") {
            PathBuf::from(rest)
        } else {
            let p = Path::new(trimmed);
            if p.is_absolute() {
                p.to_path_buf()
            } else if let Some(dir) = &self.doc_dir {
                dir.join(p)
            } else {
                p.to_path_buf()
            }
        };
        let bytes = std::fs::read(&path).ok()?;
        let format = image::guess_format(&bytes).ok()?;
        let dynamic = image::load_from_memory(&bytes).ok()?;
        let (width_px, height_px) = dynamic.dimensions();
        if width_px == 0 || height_px == 0 {
            return None;
        }

        let (filter, data, alpha_mask) = match format {
            ImageFormat::Jpeg if dynamic.color() == image::ColorType::Rgb8 => {
                (Filter::DctDecode, bytes, None)
            }
            _ => {
                let rgb = dynamic.to_rgb8();
                let encoded = zlib_compress(rgb.as_raw());
                let mask = dynamic.color().has_alpha().then(|| {
                    let alphas: Vec<u8> = dynamic.pixels().map(|p| p.2.0[3]).collect();
                    zlib_compress(&alphas)
                });
                (Filter::FlateDecode, encoded, mask)
            }
        };

        let idx = self.images.len();
        self.images.push(PdfImageAsset {
            name: format!("Im{idx}"),
            width_px,
            height_px,
            filter,
            data,
            alpha_mask,
        });
        Some(idx)
    }

    fn add_page_numbers(&mut self) {
        let total = self.pages.len();
        for idx in 0..total {
            let label = format!("{} / {}", idx + 1, total);
            let spans = [StyledSpan::plain(label, 9.0, MUTED)];
            let wrapped = self.wrap_spans(&spans, CONTENT_W);
            if let Some(wl) = wrapped.first() {
                let x = (PAGE_W - wl.width_pt) * 0.5;
                let y = MARGIN_BOTTOM * 0.45;
                let mut gx = x;
                for seg in &wl.segments {
                    let mut i = 0;
                    while i < seg.glyphs.len() {
                        let slot = seg.glyphs[i].slot;
                        let res_name = self.fonts.resource_name(slot);
                        let mut raw_bytes = Vec::new();
                        let mut run_w = 0.0_f32;
                        while i < seg.glyphs.len() && seg.glyphs[i].slot == slot {
                            let g = &seg.glyphs[i];
                            match slot {
                                FontSlot::Embedded(_) => raw_bytes.extend_from_slice(&g.cid.to_be_bytes()),
                                FontSlot::Base14(_) => raw_bytes.push((g.cid & 0xFF) as u8),
                            }
                            run_w += g.width_pt;
                            i += 1;
                        }
                        let c = &mut self.pages[idx].content;
                        c.save_state();
                        c.set_fill_rgb(MUTED[0], MUTED[1], MUTED[2]);
                        c.begin_text();
                        c.set_font(Name(&res_name), 9.0);
                        c.next_line(gx, y);
                        c.show(Str(&raw_bytes));
                        c.end_text();
                        c.restore_state();
                        gx += run_w;
                    }
                }
            }
        }
    }

    fn finish(mut self, title: &str) -> Result<Vec<u8>> {
        self.add_page_numbers();

        let mut pdf = Pdf::new();
        let mut next_id = 1i32;
        let mut alloc = || {
            let r = Ref::new(next_id);
            next_id += 1;
            r
        };

        let catalog_id = alloc();
        let pages_id = alloc();
        let info_id = alloc();

        // Allocate refs for used embedded fonts
        let mut embedded_font_refs: Vec<(usize, Ref)> = Vec::new();
        for (idx, font) in self.fonts.fonts.iter().enumerate() {
            if font.used {
                embedded_font_refs.push((idx, alloc()));
            }
        }
        // Allocate refs for used Base14 fallback fonts
        let mut base14_refs: Vec<(Base14Font, Ref)> = Vec::new();
        for (&b14, &used) in &self.fonts.used_base14 {
            if used {
                base14_refs.push((b14, alloc()));
            }
        }

        // Allocate refs for images
        let mut image_refs: Vec<(Ref, Option<Ref>)> = Vec::new();
        for img in &self.images {
            let im_ref = alloc();
            let smask_ref = img.alpha_mask.as_ref().map(|_| alloc());
            image_refs.push((im_ref, smask_ref));
        }

        // Allocate refs for pages, content streams, and link annotations
        let mut page_ids = Vec::with_capacity(self.pages.len());
        let mut page_content_ids = Vec::with_capacity(self.pages.len());
        let mut page_annot_ids: Vec<Vec<Ref>> = Vec::with_capacity(self.pages.len());
        for page in &self.pages {
            page_ids.push(alloc());
            page_content_ids.push(alloc());
            let mut a_ids = Vec::with_capacity(page.links.len());
            for _ in &page.links {
                a_ids.push(alloc());
            }
            page_annot_ids.push(a_ids);
        }

        pdf.catalog(catalog_id).pages(pages_id);
        pdf.document_info(info_id)
            .title(TextStr(title))
            .creator(TextStr("Typorr"));
        pdf.pages(pages_id)
            .kids(page_ids.iter().copied())
            .count(page_ids.len() as i32);

        // Write pages, content streams, and link annotations
        let pages_built = std::mem::take(&mut self.pages);
        for (pi, page_builder) in pages_built.into_iter().enumerate() {
            let mut page = pdf.page(page_ids[pi]);
            page.media_box(Rect::new(0.0, 0.0, PAGE_W, PAGE_H));
            page.parent(pages_id);
            page.contents(page_content_ids[pi]);
            if !page_annot_ids[pi].is_empty() {
                page.annotations(page_annot_ids[pi].iter().copied());
            }
            {
                let mut res = page.resources();
                {
                    let mut fonts_dict = res.fonts();
                    for &(idx, fref) in &embedded_font_refs {
                        fonts_dict.pair(Name(self.fonts.fonts[idx].resource_name.as_bytes()), fref);
                    }
                    for &(b14, fref) in &base14_refs {
                        fonts_dict.pair(Name(b14.resource_name()), fref);
                    }
                }
                if !self.images.is_empty() {
                    let mut xobjs = res.x_objects();
                    for (img_idx, img) in self.images.iter().enumerate() {
                        xobjs.pair(Name(img.name.as_bytes()), image_refs[img_idx].0);
                    }
                }
            }
            page.finish();

            let raw_stream = page_builder.content.finish();
            let compressed = zlib_compress(&raw_stream);
            pdf.stream(page_content_ids[pi], &compressed)
                .filter(Filter::FlateDecode);

            for (ai, link) in page_builder.links.iter().enumerate() {
                let mut annot = pdf.annotation(page_annot_ids[pi][ai]);
                annot.subtype(AnnotationType::Link);
                annot.rect(link.rect);
                annot.border(0.0, 0.0, 0.0, None);
                annot
                    .action()
                    .action_type(ActionType::Uri)
                    .uri(Str(link.url.as_bytes()));
                annot.finish();
            }
        }

        // Write Base14 fallback fonts (if any)
        for &(b14, fref) in &base14_refs {
            pdf.type1_font(fref)
                .base_font(Name(b14.base_font_name()))
                .encoding_predefined(Name(b"WinAnsiEncoding"));
        }

        // Write subsetted Type0 CID fonts + ToUnicode CMaps
        for &(idx, type0_ref) in &embedded_font_refs {
            let font = &self.fonts.fonts[idx];
            let cid_ref = alloc();
            let desc_ref = alloc();
            let stream_ref = alloc();
            let cmap_ref = alloc();

            let subset_bytes = subset(&font.data, font.face_index, &font.remapper)
                .unwrap_or_else(|_| font.data.clone());
            let compressed_font = zlib_compress(&subset_bytes);

            let base_name = format!("TYPORR+{}", font.ps_name);
            let sys_info = SystemInfo {
                registry: Str(b"Adobe"),
                ordering: Str(b"Identity"),
                supplement: 0,
            };

            pdf.type0_font(type0_ref)
                .base_font(Name(base_name.as_bytes()))
                .encoding_predefined(Name(b"Identity-H"))
                .descendant_font(cid_ref)
                .to_unicode(cmap_ref);

            let mut cid_font = pdf.cid_font(cid_ref);
            cid_font
                .subtype(if font.is_cff {
                    CidFontType::Type0
                } else {
                    CidFontType::Type2
                })
                .base_font(Name(base_name.as_bytes()))
                .system_info(sys_info)
                .font_descriptor(desc_ref)
                .default_width(1000.0);
            if !font.is_cff {
                cid_font.cid_to_gid_map_predefined(Name(b"Identity"));
            }
            {
                let mut widths = cid_font.widths();
                let mut pairs: Vec<(u16, f32)> = font.cid_widths.iter().map(|(&c, &w)| (c, w)).collect();
                pairs.sort_by_key(|&(c, _)| c);
                for (cid, w) in pairs {
                    widths.consecutive(cid, [w]);
                }
            }
            cid_font.finish();

            let mut desc = pdf.font_descriptor(desc_ref);
            desc.name(Name(base_name.as_bytes()))
                .flags(FontFlags::SYMBOLIC)
                .bbox(Rect::new(
                    font.bbox_1000[0],
                    font.bbox_1000[1],
                    font.bbox_1000[2],
                    font.bbox_1000[3],
                ))
                .italic_angle(font.italic_angle)
                .ascent(font.ascent_1000)
                .descent(font.descent_1000)
                .cap_height(font.cap_height_1000)
                .stem_v(80.0);
            if font.is_cff {
                desc.font_file3(stream_ref);
            } else {
                desc.font_file2(stream_ref);
            }
            desc.finish();

            let mut fstream = pdf.stream(stream_ref, &compressed_font);
            fstream.filter(Filter::FlateDecode);
            if font.is_cff {
                fstream.pair(Name(b"Subtype"), Name(b"OpenType"));
            } else {
                fstream.pair(Name(b"Length1"), subset_bytes.len() as i32);
            }
            fstream.finish();

            let mut cmap = UnicodeCmap::new(Name(b"TyporrCMap"), sys_info);
            let mut cmap_pairs: Vec<(u16, char)> = font.cid_to_char.iter().map(|(&c, &ch)| (c, ch)).collect();
            cmap_pairs.sort_by_key(|&(c, _)| c);
            for (cid, ch) in cmap_pairs {
                cmap.pair(cid, ch);
            }
            let cmap_bytes = zlib_compress(&cmap.finish());
            pdf.stream(cmap_ref, &cmap_bytes).filter(Filter::FlateDecode);
        }

        // Write embedded image XObjects
        for (img_idx, img) in self.images.iter().enumerate() {
            let (im_ref, smask_ref) = image_refs[img_idx];
            let mut xobj = pdf.image_xobject(im_ref, &img.data);
            xobj.filter(img.filter);
            xobj.width(img.width_px as i32);
            xobj.height(img.height_px as i32);
            xobj.color_space().device_rgb();
            xobj.bits_per_component(8);
            if let Some(sm) = smask_ref {
                xobj.s_mask(sm);
            }
            xobj.finish();

            if let (Some(sm), Some(mask_data)) = (smask_ref, &img.alpha_mask) {
                let mut smask = pdf.image_xobject(sm, mask_data);
                smask.filter(Filter::FlateDecode);
                smask.width(img.width_px as i32);
                smask.height(img.height_px as i32);
                smask.color_space().device_gray();
                smask.bits_per_component(8);
                smask.finish();
            }
        }

        Ok(pdf.finish())
    }
}

fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x2E80..=0x2FFF
            | 0x3000..=0x30FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFF00..=0xFFEF
    )
}

/// Split text into wrapping tokens: CJK characters wrap individually, while ASCII/Latin words
/// stay intact and trailing whitespace stays attached cleanly.
fn tokenize_for_wrap(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut in_word = false;
    for (idx, ch) in text.char_indices() {
        let len = ch.len_utf8();
        if is_cjk_char(ch) {
            if in_word && idx > start {
                out.push(&text[start..idx]);
                in_word = false;
            }
            out.push(&text[idx..idx + len]);
            start = idx + len;
        } else if ch.is_whitespace() {
            if in_word && idx > start {
                out.push(&text[start..idx]);
                in_word = false;
            }
            out.push(&text[idx..idx + len]);
            start = idx + len;
        } else if !in_word {
            start = idx;
            in_word = true;
        }
    }
    if in_word && start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Render Markdown content into a self-contained PDF byte buffer.
pub fn render_markdown_to_pdf_bytes(
    markdown: &str,
    title: &str,
    prefs: &Preferences,
    doc_dir: Option<&Path>,
) -> Result<Vec<u8>> {
    let mut builder = PdfDocBuilder::new(prefs, doc_dir.map(PathBuf::from));
    builder.render_markdown(markdown);
    builder.finish(title)
}

/// Export Markdown content directly to a `.pdf` file on disk (using atomic write).
pub fn export_markdown_to_pdf(
    markdown: &str,
    title: &str,
    prefs: &Preferences,
    doc_dir: Option<&Path>,
    output_path: &Path,
) -> Result<()> {
    let bytes = render_markdown_to_pdf_bytes(markdown, title, prefs, doc_dir)?;
    let tmp = output_path.with_extension("pdf.tmp");
    std::fs::write(&tmp, &bytes)
        .with_context(|| format!("failed to write temporary PDF {}", tmp.display()))?;
    std::fs::rename(&tmp, output_path)
        .with_context(|| format!("failed to move PDF into {}", output_path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_rich_bilingual_markdown_to_valid_pdf() {
        let sample = "\
# Typorr 导出测试

这是一段包含 **加粗**、*斜体*、`行内代码`、==高亮==、~~删除线~~ 与 [GitHub](https://github.com/ccoz/Typorr) 的正文，以及公式 $E = mc^2$。

[TOC]

## 代码与引用

> 多级引用段落
> > 嵌套引用内容

```rust
fn main() {
    println!(\"Hello Typorr PDF!\");
}
```

## 表格与列表

| 项目 | 特性 | 状态 |
| :--- | :---: | ---: |
| Typorr | 原生 PDF 导出 | 完成 |
| 字体 | 自动子集化 | 100% |

- 无序列表项
1. 有序列表项
- [x] 已完成任务
- [ ] 待办任务

$$
\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}
$$
";
        let prefs = Preferences::default();
        let bytes = render_markdown_to_pdf_bytes(sample, "Typorr Test", &prefs, None)
            .expect("PDF generation should succeed");
        assert!(bytes.starts_with(b"%PDF-1."));
        assert!(bytes.ends_with(b"%%EOF\n") || bytes.ends_with(b"%%EOF"));
        assert!(bytes.len() > 1000, "PDF should contain full document content");
    }
}
