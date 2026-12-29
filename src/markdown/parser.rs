use std::ops::Range;

/// Block-level Markdown AST preserving exact byte offsets into the source text.
#[derive(Clone, Debug)]
pub struct Block {
    pub range: Range<usize>,
    /// Visual container indentation in space columns (`\t` = 4), used when blocks
    /// (code blocks, continuation paragraphs, quotes, tables, math blocks, images)
    /// are nested inside single- or multi-level list items.
    pub indent: usize,
    pub kind: BlockKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableAlign {
    Left,
    Center,
    Right,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct TableCell {
    pub range: Range<usize>,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    Bullet,
    Ordered,
    Task,
}

/// One line inside a blockquote, with its nesting depth (`> ` = 1, `> > ` = 2, ...).
#[derive(Clone, Debug)]
pub struct BlockquoteLine {
    pub depth: usize,
    pub content_range: Range<usize>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum BlockKind {
    FrontMatter {
        kind: &'static str, // "YAML" or "TOML"
        body_range: Range<usize>,
    },
    Heading {
        level: u8,
        marker_range: Range<usize>,
        content_range: Range<usize>,
    },
    CodeBlock {
        language: String,
        code_range: Range<usize>,
        /// Number of leading blockquote `>` prefixes on each line (non-zero when nested inside a blockquote).
        quote_depth: usize,
    },
    MathBlock {
        body_range: Range<usize>,
    },
    Blockquote {
        lines: Vec<BlockquoteLine>,
    },
    ListItem {
        kind: ListKind,
        /// Visual indentation width in space columns (`\t` counts as 4).
        indent: usize,
        marker_text: String,
        marker_range: Range<usize>,
        checkbox_byte: Option<usize>,
        checked: Option<bool>,
        content_range: Range<usize>,
    },
    Table {
        headers: Vec<TableCell>,
        alignments: Vec<TableAlign>,
        rows: Vec<Vec<TableCell>>,
    },
    HorizontalRule,
    Toc,
    FootnoteDef {
        label: String,
        content_range: Range<usize>,
    },
    Image {
        alt: String,
        url: String,
        width: Option<f32>,
        centered: bool,
    },
    HtmlComment,
    Paragraph,
    Blank,
}

/// Recursive inline syntax span with exact byte ranges relative to the root line/slice,
/// enabling arbitrarily nested Markdown (e.g. `**单一依赖 \`gpui-kit = "1.1.0"\` 与 \`Root\` 架构**`)
/// and lossless inline syntax expansion when the cursor enters any span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineSpan {
    /// Full span including opening & closing delimiters (relative to root slice).
    pub full_range: Range<usize>,
    /// Inner visible content range (relative to root slice).
    pub inner_range: Range<usize>,
    pub kind: InlineKind,
    /// Recursively parsed nested inline spans inside `inner_range` (empty for atomic leaves like `Code`, `Math`, `Escape`).
    pub children: Vec<InlineSpan>,
}

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineKind {
    Bold,
    Italic,
    BoldItalic,
    Strike,
    Highlight,
    Code,
    Math,
    Link { url: String },
    Image { url: String },
    FootnoteRef { label: String },
    Kbd,
    Underline,
    Escape,
    LineBreak,
}

/// Parse full Markdown text into lossless blocks with exact byte offsets.
pub fn parse_blocks(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let lines = line_slices(text);
    let total = lines.len();
    let mut i = 0;

    // 1. Optional Front Matter (YAML `---` or TOML `+++`) at the very start of the document
    if total >= 2 {
        let first = &text[lines[0].clone()];
        let trimmed = first.trim_end_matches('\r');
        if trimmed == "---" || trimmed == "+++" {
            let delim = trimmed;
            let mut end_idx = None;
            for j in 1..total {
                if text[lines[j].clone()].trim_end_matches('\r') == delim {
                    end_idx = Some(j);
                    break;
                }
            }
            if let Some(j) = end_idx {
                let start = lines[0].start;
                let end = lines[j].end;
                let body_start = if j > 1 { lines[1].start } else { lines[0].end };
                let body_end = if j > 1 { lines[j - 1].end } else { body_start };
                blocks.push(Block {
                    range: start..end,
                    indent: 0,
                    kind: BlockKind::FrontMatter {
                        kind: if delim == "---" { "YAML" } else { "TOML" },
                        body_range: body_start..body_end,
                    },
                });
                i = j + 1;
            }
        }
    }

    while i < total {
        let line_range = lines[i].clone();
        let line = text[line_range.clone()].trim_end_matches('\r');
        let trimmed = line.trim();

        // Blank line
        if trimmed.is_empty() {
            blocks.push(Block {
                range: line_range,
                indent: 0,
                kind: BlockKind::Blank,
            });
            i += 1;
            continue;
        }

        // Fenced Code Block (``` or ~~~), supporting arbitrary list indentation (4, 6, 8+ spaces / tabs)
        // AND fenced code blocks nested inside blockquotes (`> ```lang`, `> > ```lang`, `    > ```lang`).
        if let Some((container_indent, quote_depth, fence_char, fence_len, lang)) =
            parse_fence_open_nested(line)
        {
            let start = line_range.start;
            let mut j = i + 1;
            let mut close_line = None;
            let mut stop_before = None;
            while j < total {
                let raw_cand = text[lines[j].clone()].trim_end_matches('\r');
                let check_slice = if quote_depth > 0 {
                    let (_, qd, q_off) = parse_blockquote_prefix(raw_cand);
                    if qd < quote_depth {
                        // Blockquote container ended before a closing fence appeared
                        stop_before = Some(j);
                        break;
                    }
                    &raw_cand[q_off..]
                } else {
                    raw_cand
                };
                let candidate = check_slice.trim();
                if candidate.len() >= fence_len && candidate.bytes().all(|b| b == fence_char) {
                    close_line = Some(j);
                    break;
                }
                j += 1;
            }
            let (end, code_range, next_i) = if let Some(cj) = close_line {
                let code_start = if i + 1 < cj {
                    lines[i + 1].start
                } else {
                    lines[cj].start
                };
                let code_end = if i + 1 < cj {
                    lines[cj - 1].end
                } else {
                    code_start
                };
                (lines[cj].end, code_start..code_end, cj + 1)
            } else {
                let end_idx = stop_before.unwrap_or(total);
                let code_start = if i + 1 < end_idx {
                    lines[i + 1].start
                } else {
                    line_range.end
                };
                let last_end = if end_idx > i + 1 {
                    lines[end_idx - 1].end
                } else {
                    line_range.end
                };
                (last_end, code_start..last_end, end_idx)
            };
            blocks.push(Block {
                range: start..end,
                indent: container_indent,
                kind: BlockKind::CodeBlock {
                    language: lang,
                    code_range,
                    quote_depth,
                },
            });
            i = next_i;
            continue;
        }

        let (line_indent, _) = leading_indent_cols(line);

        // Display Math Block (`$$ ... $$`)
        if trimmed == "$$" || (trimmed.starts_with("$$") && trimmed.ends_with("$$") && trimmed.len() > 4) {
            if trimmed.len() > 4 && trimmed.starts_with("$$") && trimmed.ends_with("$$") {
                let inner_start = line_range.start + line.find("$$").unwrap_or(0) + 2;
                let inner_end = line_range.start + line.rfind("$$").unwrap_or(line.len());
                blocks.push(Block {
                    range: line_range,
                    indent: line_indent,
                    kind: BlockKind::MathBlock {
                        body_range: inner_start..inner_end.max(inner_start),
                    },
                });
                i += 1;
                continue;
            } else {
                let start = line_range.start;
                let mut j = i + 1;
                let mut close_line = None;
                while j < total {
                    if text[lines[j].clone()].trim() == "$$" {
                        close_line = Some(j);
                        break;
                    }
                    j += 1;
                }
                let (end, body_range, next_i) = if let Some(cj) = close_line {
                    let b_start = if i + 1 < cj { lines[i + 1].start } else { lines[cj].start };
                    let b_end = if i + 1 < cj { lines[cj - 1].end } else { b_start };
                    (lines[cj].end, b_start..b_end, cj + 1)
                } else {
                    let b_start = if i + 1 < total { lines[i + 1].start } else { line_range.end };
                    let b_end = lines[total - 1].end;
                    (b_end, b_start..b_end, total)
                };
                blocks.push(Block {
                    range: start..end,
                    indent: line_indent,
                    kind: BlockKind::MathBlock { body_range },
                });
                i = next_i;
                continue;
            }
        }

        // Standalone [TOC]
        if trimmed.eq_ignore_ascii_case("[TOC]") {
            blocks.push(Block {
                range: line_range,
                indent: line_indent,
                kind: BlockKind::Toc,
            });
            i += 1;
            continue;
        }

        // ATX Heading (# to ######), supporting optional closing `###`
        if let Some((level, marker_len, content_len)) = parse_heading(line) {
            let marker_end = line_range.start + marker_len;
            let content_end = (marker_end + content_len).min(line_range.end);
            blocks.push(Block {
                range: line_range.clone(),
                indent: 0,
                kind: BlockKind::Heading {
                    level,
                    marker_range: line_range.start..marker_end,
                    content_range: marker_end..content_end,
                },
            });
            i += 1;
            continue;
        }

        // Horizontal Rule (---, ***, ___)
        if is_horizontal_rule(trimmed) {
            blocks.push(Block {
                range: line_range,
                indent: line_indent,
                kind: BlockKind::HorizontalRule,
            });
            i += 1;
            continue;
        }

        // GFM Table (header row + separator row)
        if i + 1 < total && line.contains('|') {
            let sep_line = text[lines[i + 1].clone()].trim_end_matches('\r');
            if let Some(alignments) = parse_table_separator(sep_line) {
                let start = line_range.start;
                let headers = parse_table_row(line, line_range.start);
                let mut rows = Vec::new();
                let mut j = i + 2;
                while j < total {
                    let rline = text[lines[j].clone()].trim_end_matches('\r');
                    if rline.trim().is_empty() || !rline.contains('|') {
                        break;
                    }
                    rows.push(parse_table_row(rline, lines[j].start));
                    j += 1;
                }
                let end = lines[j - 1].end;
                blocks.push(Block {
                    range: start..end,
                    indent: line_indent,
                    kind: BlockKind::Table {
                        headers,
                        alignments,
                        rows,
                    },
                });
                i = j;
                continue;
            }
        }

        // Blockquote (`> ...`, supporting multi-level `> > ...` and quotes nested inside lists `    > ...`)
        if trimmed.starts_with('>') {
            let start = line_range.start;
            let mut q_lines = Vec::new();
            let mut j = i;
            let mut block_indent = 0usize;
            while j < total {
                let ql = text[lines[j].clone()].trim_end_matches('\r');
                if !ql.trim_start().starts_with('>') {
                    break;
                }
                // Stop before a fenced code block inside the blockquote so it renders as a CodeBlock
                if j > i && parse_fence_open_nested(ql).is_some() {
                    break;
                }
                let (q_indent, depth, offset) = parse_blockquote_prefix(ql);
                if j == i {
                    block_indent = q_indent;
                }
                let content_start = (lines[j].start + offset).min(lines[j].end);
                q_lines.push(BlockquoteLine {
                    depth,
                    content_range: content_start..lines[j].end,
                });
                j += 1;
            }
            let end = lines[j - 1].end;
            blocks.push(Block {
                range: start..end,
                indent: block_indent,
                kind: BlockKind::Blockquote { lines: q_lines },
            });
            i = j;
            continue;
        }

        // List Item (Task, Bullet, Ordered)
        if let Some(item) = parse_list_item(line, line_range.start, line_range.end) {
            blocks.push(Block {
                range: line_range,
                indent: 0,
                kind: item,
            });
            i += 1;
            continue;
        }

        // Footnote definition (`[^id]: content`)
        if let Some((label, content_offset)) = parse_footnote_def(line) {
            blocks.push(Block {
                range: line_range.clone(),
                indent: 0,
                kind: BlockKind::FootnoteDef {
                    label,
                    content_range: (line_range.start + content_offset)..line_range.end,
                },
            });
            i += 1;
            continue;
        }

        // Standalone HTML comment (`<!-- ... -->`)
        if trimmed.starts_with("<!--") {
            let start = line_range.start;
            let mut j = i;
            let mut end = line_range.end;
            if !trimmed.contains("-->") {
                j += 1;
                while j < total {
                    end = lines[j].end;
                    if text[lines[j].clone()].contains("-->") {
                        break;
                    }
                    j += 1;
                }
            }
            blocks.push(Block {
                range: start..end,
                indent: line_indent,
                kind: BlockKind::HtmlComment,
            });
            i = (j + 1).min(total);
            continue;
        }

        // Multi-line centered HTML image block:
        // <p align="center">
        //   <img src="..." width="112" alt="..." />
        // </p>
        if let Some((end_j, alt, url, width, centered)) = parse_multiline_html_image(text, &lines, i) {
            blocks.push(Block {
                range: line_range.start..lines[end_j].end,
                indent: line_indent,
                kind: BlockKind::Image {
                    alt,
                    url,
                    width,
                    centered,
                },
            });
            i = end_j + 1;
            continue;
        }

        // Standalone Markdown image (`![alt](url)`) or single-line HTML `<img ...>`
        if let Some((alt, url, width, centered)) = parse_standalone_image(trimmed) {
            blocks.push(Block {
                range: line_range,
                indent: line_indent,
                kind: BlockKind::Image {
                    alt,
                    url,
                    width,
                    centered,
                },
            });
            i += 1;
            continue;
        }

        // Paragraph (kept line-by-line for crisp per-line live editing; preserves list-continuation indent)
        blocks.push(Block {
            range: line_range,
            indent: line_indent,
            kind: BlockKind::Paragraph,
        });
        i += 1;
    }

    blocks
}

/// Split text into byte ranges for each line (excluding the trailing `\n`).
pub fn line_slices(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    for (idx, b) in text.bytes().enumerate() {
        if b == b'\n' {
            out.push(start..idx);
            start = idx + 1;
        }
    }
    out.push(start..text.len());
    out
}

/// Measure leading indentation in visual space columns (`\t` = 4) and byte length.
pub fn leading_indent_cols(line: &str) -> (usize, usize) {
    let mut cols = 0usize;
    let mut bytes = 0usize;
    for b in line.bytes() {
        match b {
            b' ' => {
                cols += 1;
                bytes += 1;
            }
            b'\t' => {
                cols += 4;
                bytes += 1;
            }
            _ => break,
        }
    }
    (cols, bytes)
}

/// Strip up to `quote_depth` blockquote `>` markers and up to `max_indent_cols` space columns
/// from the start of `line`, returning the byte offset of the visible content.
pub fn strip_indent_and_quote_prefix(line: &str, max_indent_cols: usize, quote_depth: usize) -> usize {
    let bytes = line.as_bytes();
    let mut i = 0usize;

    if quote_depth > 0 {
        // Skip leading container indentation before the first `>`
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        let mut stripped_q = 0usize;
        while i < bytes.len() && stripped_q < quote_depth {
            let mut sp = 0usize;
            while i + sp < bytes.len() && sp < 3 && bytes[i + sp] == b' ' {
                sp += 1;
            }
            if bytes.get(i + sp) == Some(&b'>') {
                stripped_q += 1;
                i += sp + 1;
                if bytes.get(i) == Some(&b' ') {
                    i += 1;
                }
            } else {
                break;
            }
        }
    }

    if max_indent_cols > 0 {
        let mut cols = 0usize;
        while i < bytes.len() && cols < max_indent_cols {
            match bytes[i] {
                b' ' => {
                    cols += 1;
                    i += 1;
                }
                b'\t' if cols + 4 <= max_indent_cols => {
                    cols += 4;
                    i += 1;
                }
                _ => break,
            }
        }
    }

    i
}

/// Produce a clean dedented string for a code block (stripping list-container indent & blockquote
/// `>` prefixes per line while preserving relative code indentation) for Copy and PDF/syntax highlighting.
pub fn dedent_code_block(code: &str, indent: usize, quote_depth: usize) -> String {
    if indent == 0 && quote_depth == 0 {
        return code.to_string();
    }
    let mut out = String::with_capacity(code.len());
    for (idx, rl) in line_slices(code).into_iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let line = &code[rl];
        let strip = strip_indent_and_quote_prefix(line, if quote_depth > 0 { 0 } else { indent }, quote_depth);
        out.push_str(&line[strip..]);
    }
    out
}

/// Parse leading blockquote `>` prefixes, supporting arbitrary container indentation before the
/// first `>` (e.g. a blockquote nested inside a list item `    > quote`).
/// Returns `(container_indent_cols, quote_depth, content_byte_offset)`.
fn parse_blockquote_prefix(line: &str) -> (usize, usize, usize) {
    let bytes = line.as_bytes();
    let (container_indent, mut i) = leading_indent_cols(line);
    let mut depth = 0usize;
    while i < bytes.len() {
        let mut spaces = 0;
        while i + spaces < bytes.len() && spaces < 3 && bytes[i + spaces] == b' ' {
            spaces += 1;
        }
        if bytes.get(i + spaces) == Some(&b'>') {
            depth += 1;
            i += spaces + 1;
            if bytes.get(i) == Some(&b' ') {
                i += 1;
            }
        } else {
            break;
        }
    }
    if depth == 0 {
        (0, 0, 0)
    } else {
        (container_indent, depth, i)
    }
}

/// Parse an opening fenced code block line (` ```lang ` or `~~~lang`), allowing:
/// - Arbitrary leading list indentation (4, 6, 8+ spaces or tabs)
/// - Optional leading blockquote `>` prefixes (e.g. `> ```bash`, `> > ```rust`, `    > ```bash`)
/// Returns `(container_indent_cols, quote_depth, fence_char, fence_len, language)`.
fn parse_fence_open_nested(line: &str) -> Option<(usize, usize, u8, usize, String)> {
    let (container_indent, quote_depth, rest_start) = if line.trim_start().starts_with('>') {
        parse_blockquote_prefix(line)
    } else {
        let (cols, bytes) = leading_indent_cols(line);
        (cols, 0, bytes)
    };
    let trimmed = line[rest_start..].trim_start();
    let b = *trimmed.as_bytes().first()?;
    if b != b'`' && b != b'~' {
        return None;
    }
    let count = trimmed.bytes().take_while(|&c| c == b).count();
    if count < 3 {
        return None;
    }
    let rest = trimmed[count..].trim();
    if b == b'`' && rest.contains('`') {
        return None;
    }
    let lang = rest.split_whitespace().next().unwrap_or("").to_string();
    Some((container_indent, quote_depth, b, count, lang))
}

/// Returns `(heading_level, marker_byte_len, visible_content_byte_len)`.
/// Strips optional CommonMark closing `#` sequence (e.g. `## Title ##`).
fn parse_heading(line: &str) -> Option<(u8, usize, usize)> {
    let bytes = line.as_bytes();
    let mut lead = 0;
    while lead < bytes.len() && lead < 3 && bytes[lead] == b' ' {
        lead += 1;
    }
    let mut hashes = 0;
    while lead + hashes < bytes.len() && hashes < 6 && bytes[lead + hashes] == b'#' {
        hashes += 1;
    }
    if hashes == 0 {
        return None;
    }
    let after = lead + hashes;
    let marker_len = if after == bytes.len() {
        after
    } else if bytes[after] == b' ' || bytes[after] == b'\t' {
        after + 1
    } else {
        return None;
    };

    let content = &line[marker_len..];
    let mut visible_end = content.len();
    let trimmed_end = content.trim_end_matches([' ', '\t']);
    let trailing_hashes = trimmed_end.bytes().rev().take_while(|&b| b == b'#').count();
    if trailing_hashes > 0 {
        let before_hashes = &trimmed_end[..trimmed_end.len() - trailing_hashes];
        if before_hashes.is_empty()
            || before_hashes.ends_with(' ')
            || before_hashes.ends_with('\t')
        {
            visible_end = before_hashes.trim_end_matches([' ', '\t']).len();
        }
    }

    Some((hashes as u8, marker_len, visible_end))
}

fn is_horizontal_rule(trimmed: &str) -> bool {
    if trimmed.len() < 3 {
        return false;
    }
    let first = match trimmed.bytes().next() {
        Some(c @ (b'-' | b'*' | b'_')) => c,
        _ => return false,
    };
    let mut count = 0;
    for b in trimmed.bytes() {
        if b == first {
            count += 1;
        } else if b != b' ' && b != b'\t' {
            return false;
        }
    }
    count >= 3
}

fn parse_table_separator(line: &str) -> Option<Vec<TableAlign>> {
    let trimmed = line.trim();
    if !trimmed.contains('-') || !trimmed.contains('|') {
        return None;
    }
    let inner = trimmed.trim_start_matches('|').trim_end_matches('|');
    let mut aligns = Vec::new();
    for part in inner.split('|') {
        let p = part.trim();
        if p.is_empty() {
            return None;
        }
        let left = p.starts_with(':');
        let right = p.ends_with(':');
        let dashes = p.trim_start_matches(':').trim_end_matches(':');
        if dashes.is_empty() || !dashes.bytes().all(|b| b == b'-') {
            return None;
        }
        let align = match (left, right) {
            (true, true) => TableAlign::Center,
            (false, true) => TableAlign::Right,
            _ => TableAlign::Left,
        };
        aligns.push(align);
    }
    if aligns.is_empty() {
        None
    } else {
        Some(aligns)
    }
}

/// Split a GFM table row respecting inline code spans and escaped pipes (`\|`).
fn parse_table_row(line: &str, base_offset: usize) -> Vec<TableCell> {
    let mut cells = Vec::new();
    let trimmed = line.trim();
    let lead = line.find(trimmed).unwrap_or(0);
    let inner_start_rel = if trimmed.starts_with('|') { 1 } else { 0 };
    let inner_end_rel = if trimmed.ends_with('|')
        && trimmed.len() > inner_start_rel
        && !trimmed[..trimmed.len() - 1].ends_with('\\')
    {
        trimmed.len() - 1
    } else {
        trimmed.len()
    };
    let inner = &trimmed[inner_start_rel..inner_end_rel];
    let inner_base = base_offset + lead + inner_start_rel;

    let bytes = inner.as_bytes();
    let mut seg_start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b'`' {
            let ticks = bytes[i..].iter().take_while(|&&c| c == b'`').count();
            if let Some(close) = find_closing_ticks(bytes, i + ticks, ticks) {
                i = close + ticks;
                continue;
            }
            i += ticks;
            continue;
        }
        if bytes[i] == b'|' {
            push_table_cell(&mut cells, inner, seg_start..i, inner_base);
            seg_start = i + 1;
        }
        i += 1;
    }
    push_table_cell(&mut cells, inner, seg_start..bytes.len(), inner_base);
    cells
}

fn push_table_cell(cells: &mut Vec<TableCell>, inner: &str, rel: Range<usize>, inner_base: usize) {
    let raw = &inner[rel.clone()];
    let trimmed = raw.trim();
    let part_lead = raw.find(trimmed).unwrap_or(0);
    let start = inner_base + rel.start + part_lead;
    let end = start + trimmed.len();
    cells.push(TableCell {
        range: start..end,
        text: trimmed.replace(r"\|", "|"),
    });
}

fn parse_list_item(line: &str, start: usize, end: usize) -> Option<BlockKind> {
    let bytes = line.as_bytes();
    let mut indent_bytes = 0;
    let mut visual_indent = 0;
    while indent_bytes < bytes.len() && (bytes[indent_bytes] == b' ' || bytes[indent_bytes] == b'\t') {
        visual_indent += if bytes[indent_bytes] == b'\t' { 4 } else { 1 };
        indent_bytes += 1;
    }
    let rest = &line[indent_bytes..];
    // Bullet or task: `- `, `* `, `+ `
    if let Some(first) = rest.as_bytes().first().copied() {
        if matches!(first, b'-' | b'*' | b'+') && rest.as_bytes().get(1) == Some(&b' ') {
            if rest.len() >= 6
                && rest.as_bytes()[2] == b'['
                && matches!(rest.as_bytes()[3], b' ' | b'x' | b'X')
                && rest.as_bytes()[4] == b']'
                && rest.as_bytes()[5] == b' '
            {
                let checked = rest.as_bytes()[3] != b' ';
                return Some(BlockKind::ListItem {
                    kind: ListKind::Task,
                    indent: visual_indent,
                    marker_text: rest[..6].to_string(),
                    marker_range: (start + indent_bytes)..(start + indent_bytes + 6),
                    checkbox_byte: Some(start + indent_bytes + 3),
                    checked: Some(checked),
                    content_range: (start + indent_bytes + 6)..end,
                });
            }
            return Some(BlockKind::ListItem {
                kind: ListKind::Bullet,
                indent: visual_indent,
                marker_text: rest[..2].to_string(),
                marker_range: (start + indent_bytes)..(start + indent_bytes + 2),
                checkbox_byte: None,
                checked: None,
                content_range: (start + indent_bytes + 2)..end,
            });
        }
    }
    // Ordered list: `1. ` or `1) `
    let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 && digits <= 9 {
        let sep = rest.as_bytes().get(digits).copied();
        let sp = rest.as_bytes().get(digits + 1).copied();
        if matches!(sep, Some(b'.' | b')')) && sp == Some(b' ') {
            let mlen = digits + 2;
            return Some(BlockKind::ListItem {
                kind: ListKind::Ordered,
                indent: visual_indent,
                marker_text: rest[..mlen].to_string(),
                marker_range: (start + indent_bytes)..(start + indent_bytes + mlen),
                checkbox_byte: None,
                checked: None,
                content_range: (start + indent_bytes + mlen)..end,
            });
        }
    }
    None
}

fn parse_footnote_def(line: &str) -> Option<(String, usize)> {
    if !line.starts_with("[^") {
        return None;
    }
    let close = line.find("]:")?;
    if close <= 2 {
        return None;
    }
    let label = line[2..close].to_string();
    let mut after = close + 2;
    if line.as_bytes().get(after) == Some(&b' ') {
        after += 1;
    }
    Some((label, after))
}

fn parse_standalone_image(trimmed: &str) -> Option<(String, String, Option<f32>, bool)> {
    // 1. Standard Markdown image: `![alt](url)` or `![alt](<url> "title")`
    if trimmed.starts_with("![") && trimmed.ends_with(')') {
        if let Some((alt_end, url_start, url_end)) = parse_link_tail(trimmed, 1) {
            if url_end + 1 == trimmed.len() {
                let alt = trimmed[2..alt_end].to_string();
                let url = clean_markdown_url(&trimmed[url_start..url_end]);
                if !url.is_empty() {
                    return Some((alt, url, None, false));
                }
            }
        }
    }

    // 2. Single-line HTML `<img ...>` or `<p align="center"><img ...></p>`
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("<img") {
        let centered = lower.contains("align=\"center\"") || lower.contains("align='center'");
        if let Some((alt, url, width)) = parse_html_img_tag(trimmed) {
            return Some((alt, url, width, centered));
        }
    }

    None
}

fn parse_multiline_html_image(
    text: &str,
    lines: &[Range<usize>],
    start_idx: usize,
) -> Option<(usize, String, String, Option<f32>, bool)> {
    let first = text[lines[start_idx].clone()].trim();
    let lower = first.to_ascii_lowercase();
    if !(lower.starts_with("<p") && lower.ends_with('>') && !lower.contains("</p>")) {
        return None;
    }
    let centered = lower.contains("align=\"center\"") || lower.contains("align='center'");
    let max_look = (start_idx + 5).min(lines.len());
    let mut img_info: Option<(String, String, Option<f32>)> = None;
    for j in (start_idx + 1)..max_look {
        let l = text[lines[j].clone()].trim();
        let ll = l.to_ascii_lowercase();
        if ll.contains("<img") {
            img_info = parse_html_img_tag(l);
        }
        if ll.contains("</p>") {
            if let Some((alt, url, width)) = img_info {
                return Some((j, alt, url, width, centered));
            }
            return None;
        }
    }
    None
}

fn parse_html_img_tag(snippet: &str) -> Option<(String, String, Option<f32>)> {
    let lower = snippet.to_ascii_lowercase();
    let img_start = lower.find("<img")?;
    let rest = &snippet[img_start..];
    let tag_end = rest.find('>')?;
    let tag = &rest[..=tag_end];
    let src = extract_html_attr(tag, "src")?;
    if src.is_empty() {
        return None;
    }
    let alt = extract_html_attr(tag, "alt").unwrap_or_default();
    let width = extract_html_attr(tag, "width")
        .and_then(|w| w.trim_end_matches("px").trim().parse::<f32>().ok())
        .filter(|w| *w >= 16.0 && *w <= 2000.0);
    Some((alt, src, width))
}

fn extract_html_attr(tag: &str, attr: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut pos = 0;
    while let Some(rel) = lower[pos..].find(attr) {
        let idx = pos + rel;
        let before_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
        let after = idx + attr.len();
        if before_ok {
            let tail = tag[after..].trim_start();
            if let Some(val_part) = tail.strip_prefix('=') {
                let val_part = val_part.trim_start();
                if let Some(rest) = val_part.strip_prefix('"') {
                    if let Some(end_q) = rest.find('"') {
                        return Some(rest[..end_q].to_string());
                    }
                } else if let Some(rest) = val_part.strip_prefix('\'') {
                    if let Some(end_q) = rest.find('\'') {
                        return Some(rest[..end_q].to_string());
                    }
                } else {
                    let end = val_part
                        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
                        .unwrap_or(val_part.len());
                    return Some(val_part[..end].to_string());
                }
            }
        }
        pos = after;
    }
    None
}

fn clean_markdown_url(raw: &str) -> String {
    let t = raw.trim();
    if let Some(rest) = t.strip_prefix('<') {
        if let Some(end) = rest.find('>') {
            return rest[..end].trim().to_string();
        }
    }
    // Strip optional Markdown link/image title: `url "title"` or `url 'title'`
    if let Some(sp) = t.find(|c: char| c.is_whitespace()) {
        let after = t[sp..].trim_start();
        if after.starts_with('"') || after.starts_with('\'') || after.starts_with('(') {
            return t[..sp].to_string();
        }
    }
    t.to_string()
}

/// Compute proportional column width shares (summing to `1.0`) for a GFM table based on the
/// stripped display width of each column's cells, preventing short label columns from wasting
/// space while wide code/formula columns stay cramped.
pub fn compute_table_column_shares(
    headers: &[TableCell],
    rows: &[Vec<TableCell>],
    col_count: usize,
) -> Vec<f32> {
    if col_count == 0 {
        return Vec::new();
    }
    if col_count == 1 {
        return vec![1.0];
    }

    let mut weights = vec![8.0_f32; col_count];
    for (ci, w) in weights.iter_mut().enumerate() {
        let mut col_widths: Vec<f32> = Vec::with_capacity(rows.len() + 1);
        if let Some(h) = headers.get(ci) {
            col_widths.push(visual_text_units(&strip_inline_markers(&h.text)));
        }
        for row in rows {
            if let Some(cell) = row.get(ci) {
                col_widths.push(visual_text_units(&strip_inline_markers(&cell.text)));
            }
        }
        if !col_widths.is_empty() {
            col_widths.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            // Use the 85th percentile blended with max so one outlier cell doesn't crush other columns
            let p85_idx = ((col_widths.len() - 1) as f32 * 0.85).round() as usize;
            let max_w = *col_widths.last().unwrap_or(&8.0);
            let rep = (col_widths[p85_idx] * 0.65 + max_w * 0.35).clamp(8.0, 56.0);
            *w = rep;
        }
    }

    let total: f32 = weights.iter().sum::<f32>().max(1.0);
    let min_share = (0.14_f32).min(0.8 / col_count as f32);
    let mut shares: Vec<f32> = weights.into_iter().map(|w| (w / total).max(min_share)).collect();
    let norm: f32 = shares.iter().sum::<f32>().max(1e-5);
    for s in &mut shares {
        *s /= norm;
    }
    shares
}

fn visual_text_units(s: &str) -> f32 {
    s.chars()
        .map(|c| if c.is_ascii() { 1.0 } else { 1.8 })
        .sum::<f32>()
}

/// Parse inline Markdown spans recursively within a single line or content slice.
/// Returns non-overlapping sorted top-level spans whose `children` hold any nested spans.
/// Every `full_range` and `inner_range` in the tree is in byte offsets relative to `text`.
pub fn parse_inline_spans(text: &str) -> Vec<InlineSpan> {
    parse_inline_range(text, 0..text.len(), 0)
}

const MAX_INLINE_DEPTH: usize = 10;

fn parse_inline_range(text: &str, range: Range<usize>, depth: usize) -> Vec<InlineSpan> {
    let mut spans = Vec::new();
    if depth >= MAX_INLINE_DEPTH || range.start >= range.end {
        return spans;
    }

    let bytes = text.as_bytes();
    let end = range.end;
    let mut i = range.start;

    while i < end {
        let b = bytes[i];

        // 1. Backslash escape of ASCII punctuation (`\*`, `\_`, `` \` ``, `\[`, `\$`, `\\`, etc.)
        if b == b'\\' && i + 1 < end {
            let next = bytes[i + 1];
            if is_escapable_ascii_punct(next) {
                spans.push(InlineSpan {
                    full_range: i..(i + 2),
                    inner_range: (i + 1)..(i + 2),
                    kind: InlineKind::Escape,
                    children: Vec::new(),
                });
                i += 2;
                continue;
            }
            i += 2;
            continue;
        }

        // 2. Inline code: `...` or ``...`` (atomic leaf — never recursively parsed!)
        if b == b'`' {
            let ticks = bytes[i..end].iter().take_while(|&&c| c == b'`').count();
            if let Some(close) = find_closing_ticks(&bytes[..end], i + ticks, ticks) {
                spans.push(InlineSpan {
                    full_range: i..(close + ticks),
                    inner_range: (i + ticks)..close,
                    kind: InlineKind::Code,
                    children: Vec::new(),
                });
                i = close + ticks;
                continue;
            }
            // Unmatched backtick run: advance past all of them so inner ticks aren't re-matched
            i += ticks;
            continue;
        }

        // 3. Inline math: $...$ (atomic leaf; avoids currency false-positives like `$100 and $200`)
        if b == b'$'
            && bytes.get(i + 1) != Some(&b'$')
            && bytes.get(i + 1).is_some_and(|&c| c != b' ' && c != b'\t')
        {
            if let Some(close) = find_closing_math(text, i + 1, end) {
                spans.push(InlineSpan {
                    full_range: i..(close + 1),
                    inner_range: (i + 1)..close,
                    kind: InlineKind::Math,
                    children: Vec::new(),
                });
                i = close + 1;
                continue;
            }
        }

        // 4. Inline image: ![alt](url) (atomic leaf so `!` is never orphaned before a link)
        if b == b'!' && bytes.get(i + 1) == Some(&b'[') {
            if let Some((alt_end, url_start, url_end)) = parse_link_tail(&text[..end], i + 1) {
                let url = text[url_start..url_end].trim().to_string();
                spans.push(InlineSpan {
                    full_range: i..(url_end + 1),
                    inner_range: (i + 2)..alt_end,
                    kind: InlineKind::Image { url },
                    children: Vec::new(),
                });
                i = url_end + 1;
                continue;
            }
        }

        // 5. Footnote reference: [^label]
        if b == b'[' && bytes.get(i + 1) == Some(&b'^') {
            if let Some(rel) = text[i + 2..end].find(']') {
                let close = i + 2 + rel;
                if close > i + 2 && !text[i + 2..close].contains(char::is_whitespace) {
                    let label = text[i + 2..close].to_string();
                    spans.push(InlineSpan {
                        full_range: i..(close + 1),
                        inner_range: (i + 2)..close,
                        kind: InlineKind::FootnoteRef { label },
                        children: Vec::new(),
                    });
                    i = close + 1;
                    continue;
                }
            }
        }

        // 6. Link: [label](url) — supports nested brackets, balanced parens in URL, and nested inline formatting!
        if b == b'[' {
            if let Some((label_end, url_start, url_end)) = parse_link_tail(&text[..end], i) {
                let url = text[url_start..url_end].trim().to_string();
                let inner = (i + 1)..label_end;
                let children = parse_inline_range(text, inner.clone(), depth + 1);
                spans.push(InlineSpan {
                    full_range: i..(url_end + 1),
                    inner_range: inner,
                    kind: InlineKind::Link { url },
                    children,
                });
                i = url_end + 1;
                continue;
            }
        }

        // 7. Bold+Italic: ***...*** or ___...___ (skipping inline code spans!)
        if (text[i..end].starts_with("***") && can_open_star(text, i, 3, end))
            || (text[i..end].starts_with("___") && can_open_underscore(text, i, 3, end))
        {
            let delim = &text[i..i + 3];
            let is_under = b == b'_';
            if let Some(close) = find_closing_delim(text, i + 3, end, delim, is_under) {
                if close > i + 3 {
                    let inner = (i + 3)..close;
                    let children = parse_inline_range(text, inner.clone(), depth + 1);
                    spans.push(InlineSpan {
                        full_range: i..(close + 3),
                        inner_range: inner,
                        kind: InlineKind::BoldItalic,
                        children,
                    });
                    i = close + 3;
                    continue;
                }
            }
        }

        // 8. Bold: **...** or __...__ (skipping inline code spans & respecting intraword underscores!)
        if (text[i..end].starts_with("**") && can_open_star(text, i, 2, end))
            || (text[i..end].starts_with("__") && can_open_underscore(text, i, 2, end))
        {
            let delim = &text[i..i + 2];
            let is_under = b == b'_';
            if let Some(close) = find_closing_delim(text, i + 2, end, delim, is_under) {
                if close > i + 2 {
                    let inner = (i + 2)..close;
                    let children = parse_inline_range(text, inner.clone(), depth + 1);
                    spans.push(InlineSpan {
                        full_range: i..(close + 2),
                        inner_range: inner,
                        kind: InlineKind::Bold,
                        children,
                    });
                    i = close + 2;
                    continue;
                }
            }
        }

        // 9. Strikethrough: ~~...~~ (skipping inline code spans!)
        if text[i..end].starts_with("~~") && bytes.get(i + 2) != Some(&b'~') {
            if let Some(close) = find_closing_delim(text, i + 2, end, "~~", false) {
                if close > i + 2 {
                    let inner = (i + 2)..close;
                    let children = parse_inline_range(text, inner.clone(), depth + 1);
                    spans.push(InlineSpan {
                        full_range: i..(close + 2),
                        inner_range: inner,
                        kind: InlineKind::Strike,
                        children,
                    });
                    i = close + 2;
                    continue;
                }
            }
        }

        // 10. Highlight: ==...== (skipping inline code spans!)
        if text[i..end].starts_with("==") && bytes.get(i + 2) != Some(&b'=') {
            if let Some(close) = find_closing_delim(text, i + 2, end, "==", false) {
                if close > i + 2 {
                    let inner = (i + 2)..close;
                    let children = parse_inline_range(text, inner.clone(), depth + 1);
                    spans.push(InlineSpan {
                        full_range: i..(close + 2),
                        inner_range: inner,
                        kind: InlineKind::Highlight,
                        children,
                    });
                    i = close + 2;
                    continue;
                }
            }
        }

        // 11. Italic: *...* or _..._ (skipping inline code spans & respecting intraword underscores!)
        if (b == b'*' && can_open_star(text, i, 1, end))
            || (b == b'_' && can_open_underscore(text, i, 1, end))
        {
            let delim = if b == b'*' { "*" } else { "_" };
            let is_under = b == b'_';
            if let Some(close) = find_closing_single_delim(text, i + 1, end, b, is_under) {
                if close > i + 1 {
                    let inner = (i + 1)..close;
                    let children = parse_inline_range(text, inner.clone(), depth + 1);
                    spans.push(InlineSpan {
                        full_range: i..(close + delim.len()),
                        inner_range: inner,
                        kind: InlineKind::Italic,
                        children,
                    });
                    i = close + 1;
                    continue;
                }
            }
        }

        // 12. Inline `<br>`, `<br/>`, `<br />`, Autolinks, and paired inline HTML tags
        if b == b'<' {
            // Inline line break `<br>`, `<br/>`, `<br />` (very common inside GFM table cells!)
            if let Some(close_gt) = text[i + 1..end].find('>') {
                let tag_inner = text[i + 1..i + 1 + close_gt].trim();
                if tag_inner.eq_ignore_ascii_case("br") || tag_inner.eq_ignore_ascii_case("br/") || tag_inner.eq_ignore_ascii_case("br /") {
                    let full_end = i + 2 + close_gt;
                    spans.push(InlineSpan {
                        full_range: i..full_end,
                        inner_range: full_end..full_end,
                        kind: InlineKind::LineBreak,
                        children: Vec::new(),
                    });
                    i = full_end;
                    continue;
                }

                // Autolink
                let candidate = &text[i + 1..i + 1 + close_gt];
                if (candidate.starts_with("https://")
                    || candidate.starts_with("http://")
                    || candidate.starts_with("mailto:"))
                    && !candidate.contains(char::is_whitespace)
                {
                    let inner = (i + 1)..(i + 1 + close_gt);
                    spans.push(InlineSpan {
                        full_range: i..(i + 2 + close_gt),
                        inner_range: inner,
                        kind: InlineKind::Link {
                            url: candidate.to_string(),
                        },
                        children: Vec::new(),
                    });
                    i = i + 2 + close_gt;
                    continue;
                }
            }

            // Paired inline HTML tags
            let mut matched_html = false;
            for (open, close_tag, kind, is_atomic) in [
                ("<kbd>", "</kbd>", InlineKind::Kbd, true),
                ("<code>", "</code>", InlineKind::Code, true),
                ("<u>", "</u>", InlineKind::Underline, false),
                ("<mark>", "</mark>", InlineKind::Highlight, false),
                ("<strong>", "</strong>", InlineKind::Bold, false),
                ("<b>", "</b>", InlineKind::Bold, false),
                ("<em>", "</em>", InlineKind::Italic, false),
                ("<i>", "</i>", InlineKind::Italic, false),
                ("<del>", "</del>", InlineKind::Strike, false),
                ("<s>", "</s>", InlineKind::Strike, false),
            ] {
                if text[i..end].starts_with(open) {
                    if let Some(rel) = text[i + open.len()..end].find(close_tag) {
                        let inner_start = i + open.len();
                        let inner_end = inner_start + rel;
                        let children = if is_atomic {
                            Vec::new()
                        } else {
                            parse_inline_range(text, inner_start..inner_end, depth + 1)
                        };
                        spans.push(InlineSpan {
                            full_range: i..(inner_end + close_tag.len()),
                            inner_range: inner_start..inner_end,
                            kind,
                            children,
                        });
                        i = inner_end + close_tag.len();
                        matched_html = true;
                        break;
                    }
                }
            }
            if matched_html {
                continue;
            }
        }

        i += text[i..end].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }

    spans
}

fn is_escapable_ascii_punct(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'"' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b','
            | b'-' | b'.' | b'/' | b':' | b';' | b'<' | b'=' | b'>' | b'?' | b'@' | b'['
            | b'\\' | b']' | b'^' | b'_' | b'`' | b'{' | b'|' | b'}' | b'~'
    )
}

fn prev_char(text: &str, idx: usize) -> Option<char> {
    text[..idx].chars().next_back()
}

fn next_char(text: &str, idx: usize, end: usize) -> Option<char> {
    text[idx..end].chars().next()
}

fn can_open_star(text: &str, i: usize, len: usize, end: usize) -> bool {
    let after = i + len;
    if after >= end {
        return false;
    }
    // Single `*` should not open if immediately followed by another `*`
    if len == 1 && text.as_bytes().get(after) == Some(&b'*') {
        return false;
    }
    !next_char(text, after, end).is_some_and(char::is_whitespace)
}

fn can_open_underscore(text: &str, i: usize, len: usize, end: usize) -> bool {
    let after = i + len;
    if after >= end {
        return false;
    }
    if text.as_bytes().get(after) == Some(&b'_') {
        return false;
    }
    // CommonMark intraword underscore rule: cannot open right after an alphanumeric or another `_`
    if prev_char(text, i).is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
        return false;
    }
    !next_char(text, after, end).is_some_and(char::is_whitespace)
}

fn can_close_underscore(text: &str, close_end: usize, end: usize) -> bool {
    !next_char(text, close_end, end).is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Find closing multi-byte delimiter (`**`, `***`, `__`, `___`, `~~`, `==`) while
/// skipping over backslash escapes and inline code spans (`` `...` ``).
fn find_closing_delim(
    text: &str,
    mut i: usize,
    end: usize,
    delim: &str,
    is_underscore: bool,
) -> Option<usize> {
    let bytes = text.as_bytes();
    let dlen = delim.len();
    while i + dlen <= end {
        if bytes[i] == b'\\' && i + 1 < end {
            i += 2;
            continue;
        }
        // Skip inline code spans so `a ** b` inside backticks never closes outer **bold**!
        if bytes[i] == b'`' {
            let ticks = bytes[i..end].iter().take_while(|&&c| c == b'`').count();
            if let Some(close) = find_closing_ticks(&bytes[..end], i + ticks, ticks) {
                i = close + ticks;
                continue;
            }
            i += ticks;
            continue;
        }
        if text[i..end].starts_with(delim) {
            let not_preceded_by_space = !prev_char(text, i).is_some_and(char::is_whitespace);
            let valid_under = !is_underscore || can_close_underscore(text, i + dlen, end);
            if not_preceded_by_space && valid_under {
                return Some(i);
            }
        }
        i += text[i..end].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    None
}

/// Find closing single-byte emphasis delimiter (`*` or `_`), skipping backslash escapes,
/// inline code spans, and nested double-delimiters (`**...**` inside `*...*`!).
fn find_closing_single_delim(
    text: &str,
    mut i: usize,
    end: usize,
    delim: u8,
    is_underscore: bool,
) -> Option<usize> {
    let bytes = text.as_bytes();
    let double = if delim == b'*' { "**" } else { "__" };
    while i < end {
        if bytes[i] == b'\\' && i + 1 < end {
            i += 2;
            continue;
        }
        if bytes[i] == b'`' {
            let ticks = bytes[i..end].iter().take_while(|&&c| c == b'`').count();
            if let Some(close) = find_closing_ticks(&bytes[..end], i + ticks, ticks) {
                i = close + ticks;
                continue;
            }
            i += ticks;
            continue;
        }
        if bytes[i] == delim {
            // If we hit a `**` inside `*italic **bold** italic*`, skip over the inner bold span!
            if bytes.get(i + 1) == Some(&delim) && bytes.get(i + 2) != Some(&delim) {
                if let Some(inner_close) = find_closing_delim(text, i + 2, end, double, is_underscore) {
                    i = inner_close + 2;
                    continue;
                }
            }
            let not_preceded_by_space = !prev_char(text, i).is_some_and(char::is_whitespace);
            let valid_under = !is_underscore || can_close_underscore(text, i + 1, end);
            if not_preceded_by_space && valid_under {
                return Some(i);
            }
        }
        i += text[i..end].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    None
}

/// Find closing `$` for inline math, avoiding currency strings like `$100 and $200`.
fn find_closing_math(text: &str, mut i: usize, end: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    while i < end {
        if bytes[i] == b'\\' && i + 1 < end {
            i += 2;
            continue;
        }
        if bytes[i] == b'$' && bytes.get(i + 1) != Some(&b'$') {
            let prev_is_space = prev_char(text, i).is_some_and(char::is_whitespace);
            let next_is_digit = bytes.get(i + 1).is_some_and(|c| c.is_ascii_digit());
            if !prev_is_space && !next_is_digit {
                return Some(i);
            }
        }
        i += text[i..end].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    None
}

/// Parse `[label](url)` starting at `open_bracket` (`[`), supporting:
/// - inline code spans inside label
/// - balanced `[...]` inside label
/// - balanced `(...)` inside URL (e.g. Wikipedia links)
/// Returns `(close_bracket_idx, url_start_idx, close_paren_idx)`.
fn parse_link_tail(text: &str, open_bracket: usize) -> Option<(usize, usize, usize)> {
    let bytes = text.as_bytes();
    let n = bytes.len();
    if bytes.get(open_bracket) != Some(&b'[') {
        return None;
    }
    let mut i = open_bracket + 1;
    let mut bracket_depth = 1usize;
    let mut close_bracket = None;

    while i < n {
        if bytes[i] == b'\\' && i + 1 < n {
            i += 2;
            continue;
        }
        if bytes[i] == b'`' {
            let ticks = bytes[i..].iter().take_while(|&&c| c == b'`').count();
            if let Some(close) = find_closing_ticks(bytes, i + ticks, ticks) {
                i = close + ticks;
                continue;
            }
            i += ticks;
            continue;
        }
        if bytes[i] == b'[' {
            bracket_depth += 1;
        } else if bytes[i] == b']' {
            bracket_depth -= 1;
            if bracket_depth == 0 {
                close_bracket = Some(i);
                break;
            }
        }
        i += 1;
    }

    let cb = close_bracket?;
    if bytes.get(cb + 1) != Some(&b'(') {
        return None;
    }

    let url_start = cb + 2;
    let mut j = url_start;
    let mut paren_depth = 1usize;
    while j < n {
        if bytes[j] == b'\\' && j + 1 < n {
            j += 2;
            continue;
        }
        if bytes[j] == b'(' {
            paren_depth += 1;
        } else if bytes[j] == b')' {
            paren_depth -= 1;
            if paren_depth == 0 {
                return Some((cb, url_start, j));
            }
        }
        j += 1;
    }
    None
}

fn find_closing_ticks(bytes: &[u8], mut i: usize, count: usize) -> Option<usize> {
    let n = bytes.len();
    while i < n {
        if bytes[i] == b'`' {
            let run = bytes[i..].iter().take_while(|&&c| c == b'`').count();
            if run == count {
                return Some(i);
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

/// Recursively strip inline Markdown delimiters for plain text display (e.g. outline titles, TOC items).
pub fn strip_inline_markers(text: &str) -> String {
    let spans = parse_inline_spans(text);
    if spans.is_empty() {
        return text.trim().to_string();
    }
    let mut out = String::with_capacity(text.len());
    strip_spans_into(text, 0..text.len(), &spans, &mut out);
    out.trim().to_string()
}

fn strip_spans_into(text: &str, range: Range<usize>, spans: &[InlineSpan], out: &mut String) {
    let mut cursor = range.start;
    for span in spans {
        if span.full_range.start > cursor {
            out.push_str(&text[cursor..span.full_range.start]);
        }
        if span.kind == InlineKind::LineBreak {
            out.push(' ');
        } else if span.children.is_empty() {
            out.push_str(&text[span.inner_range.clone()]);
        } else {
            strip_spans_into(text, span.inner_range.clone(), &span.children, out);
        }
        cursor = span.full_range.end;
    }
    if cursor < range.end {
        out.push_str(&text[cursor..range.end]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_tables_code_and_inline() {
        let doc = "# 标题一\n\n正文有 **加粗** 与 `code` 以及 $E=mc^2$ 和 [链接](https://example.com)。\n\n```rust\nfn main() {}\n```\n\n| A | B |\n|---|---:|\n| 1 | 2 |\n";
        let blocks = parse_blocks(doc);
        assert!(matches!(blocks[0].kind, BlockKind::Heading { level: 1, .. }));
        assert!(blocks.iter().any(|b| matches!(b.kind, BlockKind::CodeBlock { .. })));
        assert!(blocks.iter().any(|b| matches!(b.kind, BlockKind::Table { .. })));

        let spans = parse_inline_spans("正文有 **加粗** 与 `code` 以及 $E=mc^2$ 和 [链接](https://example.com)。");
        assert_eq!(spans.len(), 4);
        assert_eq!(spans[0].kind, InlineKind::Bold);
        assert_eq!(spans[1].kind, InlineKind::Code);
        assert_eq!(spans[2].kind, InlineKind::Math);
        assert!(matches!(spans[3].kind, InlineKind::Link { .. }));
    }

    #[test]
    fn parses_nested_bold_with_inline_code() {
        let line = r#"**单一依赖 `gpui-kit = "1.1.0"` 与 `Root` 架构**："#;
        let spans = parse_inline_spans(line);
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].kind, InlineKind::Bold);
        assert_eq!(spans[0].children.len(), 2);
        assert_eq!(spans[0].children[0].kind, InlineKind::Code);
        assert_eq!(&line[spans[0].children[0].inner_range.clone()], r#"gpui-kit = "1.1.0""#);
        assert_eq!(spans[0].children[1].kind, InlineKind::Code);
        assert_eq!(&line[spans[0].children[1].inner_range.clone()], "Root");
        assert_eq!(
            strip_inline_markers(line),
            r#"单一依赖 gpui-kit = "1.1.0" 与 Root 架构："#
        );
    }

    #[test]
    fn handles_code_containing_delimiters_and_deep_nesting() {
        let line = r#"**foo `a ** b` *italic* bar** and [**bold `code`**](https://en.wikipedia.org/wiki/Rust_(lang))"#;
        let spans = parse_inline_spans(line);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].kind, InlineKind::Bold);
        assert_eq!(spans[0].children.len(), 2);
        assert_eq!(spans[0].children[0].kind, InlineKind::Code);
        assert_eq!(&line[spans[0].children[0].inner_range.clone()], "a ** b");
        assert_eq!(spans[0].children[1].kind, InlineKind::Italic);
        assert_eq!(&line[spans[0].children[1].inner_range.clone()], "italic");

        match &spans[1].kind {
            InlineKind::Link { url } => {
                assert_eq!(url, "https://en.wikipedia.org/wiki/Rust_(lang)");
            }
            other => panic!("expected Link, got {other:?}"),
        }
        assert_eq!(spans[1].children.len(), 1);
        assert_eq!(spans[1].children[0].kind, InlineKind::Bold);
        assert_eq!(spans[1].children[0].children.len(), 1);
        assert_eq!(spans[1].children[0].children[0].kind, InlineKind::Code);
    }

    #[test]
    fn avoids_false_positives_on_currency_and_snake_case() {
        let line = r#"价格 $100 到 $200，变量 foo_bar_baz 和 a__b__c，以及 _斜体_ 和 \*转义\*"#;
        let spans = parse_inline_spans(line);
        assert!(!spans.iter().any(|s| s.kind == InlineKind::Math));
        assert_eq!(spans.iter().filter(|s| s.kind == InlineKind::Italic).count(), 1);
        assert_eq!(spans.iter().filter(|s| s.kind == InlineKind::Escape).count(), 2);
        assert_eq!(
            strip_inline_markers(line),
            "价格 $100 到 $200，变量 foo_bar_baz 和 a__b__c，以及 斜体 和 *转义*"
        );
    }

    #[test]
    fn parses_multilevel_blockquote_and_escaped_table_pipes() {
        let doc = "> 外层\n> > 内层\n\n| 语法 | 示例 |\n|---|---|\n| 管道 | `a | b` 和 **加粗** |\n";
        let blocks = parse_blocks(doc);
        match &blocks[0].kind {
            BlockKind::Blockquote { lines } => {
                assert_eq!(lines.len(), 2);
                assert_eq!(lines[0].depth, 1);
                assert_eq!(lines[1].depth, 2);
            }
            other => panic!("expected Blockquote, got {other:?}"),
        }
        let tbl = blocks.iter().find(|b| matches!(b.kind, BlockKind::Table { .. })).unwrap();
        if let BlockKind::Table { rows, .. } = &tbl.kind {
            assert_eq!(rows[0].len(), 2);
            assert_eq!(rows[0][1].text, "`a | b` 和 **加粗**");
        }
    }

    #[test]
    fn computes_proportional_table_shares_and_parses_html_images_and_br() {
        let doc = "<p align=\"center\">\n  <img src=\"assets/Typorr-512.png\" width=\"112\" alt=\"Logo\" />\n</p>\n\n| 功能 | LaTeX | Typst |\n| --- | --- | --- |\n| 分图 | `\\subcaptionbox{分图 A\\label{fig:sub-a}}` | `#subfig-figure(columns: (35%, 35%))`<br>第二行 |\n";
        let blocks = parse_blocks(doc);
        match &blocks[0].kind {
            BlockKind::Image { alt, url, width, centered } => {
                assert_eq!(alt, "Logo");
                assert_eq!(url, "assets/Typorr-512.png");
                assert_eq!(*width, Some(112.0));
                assert!(*centered);
            }
            other => panic!("expected Image, got {other:?}"),
        }

        let tbl = blocks.iter().find(|b| matches!(b.kind, BlockKind::Table { .. })).unwrap();
        if let BlockKind::Table { headers, rows, .. } = &tbl.kind {
            let shares = compute_table_column_shares(headers, rows, 3);
            assert_eq!(shares.len(), 3);
            let sum: f32 = shares.iter().sum();
            assert!((sum - 1.0).abs() < 1e-4);
            // Short label column (`功能`) should take significantly less width than long code columns
            assert!(shares[0] < shares[1]);
            assert!(shares[0] < shares[2]);
            let cell_spans = parse_inline_spans(&rows[0][2].text);
            assert!(cell_spans.iter().any(|s| s.kind == InlineKind::LineBreak));
        }
    }

    #[test]
    fn parses_indented_code_block_and_continuation_paragraph_inside_list() {
        let doc = "\
1. 先停止实例 A。优先尝试优雅停止：

    ```bash
    oci compute instance action \\
      --instance-id \"$INSTANCE_ID\" \\
      --action SOFTSTOP \\
      --wait-for-state STOPPED
    ```

    确认实例为 `STOPPED` 后，重新查询引导卷附件，并记录附件对象的 `id` 与当前新引导卷 ID。
";
        let blocks = parse_blocks(doc);
        assert!(matches!(blocks[0].kind, BlockKind::ListItem { kind: ListKind::Ordered, .. }));

        let code_block = blocks
            .iter()
            .find(|b| matches!(b.kind, BlockKind::CodeBlock { .. }))
            .expect("indented fenced code block inside list item must parse as CodeBlock");
        assert_eq!(code_block.indent, 4);
        if let BlockKind::CodeBlock { language, code_range, quote_depth } = &code_block.kind {
            assert_eq!(language, "bash");
            assert_eq!(*quote_depth, 0);
            let dedented = dedent_code_block(&doc[code_range.clone()], code_block.indent, *quote_depth);
            assert!(dedented.starts_with("oci compute instance action \\"));
            assert!(dedented.contains("\n  --instance-id \"$INSTANCE_ID\" \\"));
            assert!(dedented.ends_with("--wait-for-state STOPPED"));
        }

        let cont_para = blocks
            .iter()
            .find(|b| matches!(b.kind, BlockKind::Paragraph) && doc[b.range.clone()].contains("STOPPED"))
            .expect("continuation paragraph should parse cleanly");
        assert_eq!(cont_para.indent, 4);
    }

    #[test]
    fn parses_deeply_nested_code_blocks_in_lists_and_blockquotes() {
        let doc = "\
- 外层列表
  1. 二层列表

        ```python
        def greet():
            return \"hi\"
        ```

    > 列表里的引用
    > > 列表里的二层引用

> 引用中的代码块：
>
> ```bash
> echo \"hello\"
> ```
";
        let blocks = parse_blocks(doc);
        let code_blocks: Vec<&Block> = blocks
            .iter()
            .filter(|b| matches!(b.kind, BlockKind::CodeBlock { .. }))
            .collect();
        assert_eq!(code_blocks.len(), 2);

        // 1. 8-space nested python code block inside 2-level list
        assert_eq!(code_blocks[0].indent, 8);
        if let BlockKind::CodeBlock { language, code_range, quote_depth } = &code_blocks[0].kind {
            assert_eq!(language, "python");
            assert_eq!(*quote_depth, 0);
            let dedented = dedent_code_block(&doc[code_range.clone()], code_blocks[0].indent, *quote_depth);
            assert_eq!(dedented, "def greet():\n    return \"hi\"");
        }

        // 2. Blockquote nested inside list item
        let list_quote = blocks
            .iter()
            .find(|b| matches!(b.kind, BlockKind::Blockquote { .. }) && b.indent == 4)
            .expect("indented blockquote inside list should preserve indent = 4");
        if let BlockKind::Blockquote { lines } = &list_quote.kind {
            assert_eq!(lines.len(), 2);
            assert_eq!(lines[0].depth, 1);
            assert_eq!(&doc[lines[0].content_range.clone()], "列表里的引用");
            assert_eq!(lines[1].depth, 2);
            assert_eq!(&doc[lines[1].content_range.clone()], "列表里的二层引用");
        }

        // 3. Fenced code block inside blockquote
        if let BlockKind::CodeBlock { language, code_range, quote_depth } = &code_blocks[1].kind {
            assert_eq!(language, "bash");
            assert_eq!(*quote_depth, 1);
            let dedented = dedent_code_block(&doc[code_range.clone()], code_blocks[1].indent, *quote_depth);
            assert_eq!(dedented, "echo \"hello\"");
        }
    }
}
