use std::ops::Range;
use std::time::{Duration, Instant};

use regex::{Regex, RegexBuilder};
use unicode_segmentation::UnicodeSegmentation;

use crate::markdown::index::DocumentIndex;
use crate::markdown::parser::{Block, parse_blocks};

#[derive(Clone, Debug)]
struct HistoryEntry {
    text: String,
    selection: Range<usize>,
    reversed: bool,
    timestamp: Instant,
}

#[derive(Clone, Debug, Default)]
pub struct FindOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
}

/// Core UTF-8 lossless Markdown document buffer with undo/redo, selection,
/// smart Markdown editing commands, find/replace, and cached block/index parse.
pub struct DocumentBuffer {
    text: String,
    selection: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    dirty: bool,
    revision: u64,
    blocks: Vec<Block>,
    index: DocumentIndex,
}

#[allow(dead_code)]
impl DocumentBuffer {
    pub fn new(initial: impl Into<String>) -> Self {
        let text = initial.into();
        let blocks = parse_blocks(&text);
        let index = DocumentIndex::build(&text, &blocks);
        Self {
            text,
            selection: 0..0,
            selection_reversed: false,
            marked_range: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            dirty: false,
            revision: 0,
            blocks,
            index,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    pub fn index(&self) -> &DocumentIndex {
        &self.index
    }

    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    pub fn selection_reversed(&self) -> bool {
        self.selection_reversed
    }

    pub fn marked_range(&self) -> Option<Range<usize>> {
        self.marked_range.clone()
    }

    pub fn set_marked_range(&mut self, range: Option<Range<usize>>) {
        self.marked_range = range;
    }

    pub fn cursor(&self) -> usize {
        if self.selection_reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.selection.clone()]
    }

    pub fn clamp_offset(&self, offset: usize) -> usize {
        let mut o = offset.min(self.text.len());
        while o > 0 && !self.text.is_char_boundary(o) {
            o -= 1;
        }
        o
    }

    pub fn set_cursor(&mut self, offset: usize) {
        let o = self.clamp_offset(offset);
        self.selection = o..o;
        self.selection_reversed = false;
    }

    pub fn set_selection(&mut self, range: Range<usize>, reversed: bool) {
        let start = self.clamp_offset(range.start);
        let end = self.clamp_offset(range.end);
        self.selection = start.min(end)..start.max(end);
        self.selection_reversed = reversed;
    }

    pub fn select_to(&mut self, offset: usize) {
        let offset = self.clamp_offset(offset);
        if self.selection_reversed {
            if offset <= self.selection.end {
                self.selection.start = offset;
            } else {
                self.selection_reversed = false;
                self.selection.start = self.selection.end;
                self.selection.end = offset;
            }
        } else if offset >= self.selection.start {
            self.selection.end = offset;
        } else {
            self.selection_reversed = true;
            self.selection.end = self.selection.start;
            self.selection.start = offset;
        }
    }

    pub fn select_all(&mut self) {
        self.selection = 0..self.text.len();
        self.selection_reversed = false;
    }

    /// Replace full contents (e.g. reload from disk).
    pub fn reset_text(&mut self, new_text: String) {
        self.text = new_text;
        self.selection = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.dirty = false;
        self.reparse();
    }

    fn push_undo(&mut self, coalesce: bool) {
        let now = Instant::now();
        if coalesce {
            if let Some(last) = self.undo_stack.last() {
                if now.duration_since(last.timestamp) < Duration::from_millis(450) {
                    return;
                }
            }
        }
        self.undo_stack.push(HistoryEntry {
            text: self.text.clone(),
            selection: self.selection.clone(),
            reversed: self.selection_reversed,
            timestamp: now,
        });
        if self.undo_stack.len() > 200 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn reparse(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.blocks = parse_blocks(&self.text);
        self.index = DocumentIndex::build(&self.text, &self.blocks);
    }

    pub fn replace_range(&mut self, range: Range<usize>, replacement: &str, coalesce: bool) {
        let start = self.clamp_offset(range.start);
        let end = self.clamp_offset(range.end);
        let (start, end) = (start.min(end), start.max(end));
        self.push_undo(coalesce);
        self.text.replace_range(start..end, replacement);
        let new_cursor = start + replacement.len();
        self.selection = new_cursor..new_cursor;
        self.selection_reversed = false;
        self.marked_range = None;
        self.dirty = true;
        self.reparse();
    }

    pub fn insert_text(&mut self, s: &str) {
        let range = self.marked_range.clone().unwrap_or_else(|| self.selection.clone());
        let coalesce = s.len() <= 4 && !s.contains('\n');
        self.replace_range(range, s, coalesce);
    }

    pub fn replace_and_mark(&mut self, range: Option<Range<usize>>, new_text: &str, rel_sel: Option<Range<usize>>) {
        let target = range
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selection.clone());
        let start = self.clamp_offset(target.start);
        let end = self.clamp_offset(target.end);
        let (start, end) = (start.min(end), start.max(end));
        self.push_undo(true);
        self.text.replace_range(start..end, new_text);
        if !new_text.is_empty() {
            self.marked_range = Some(start..(start + new_text.len()));
        } else {
            self.marked_range = None;
        }
        let sel = rel_sel
            .map(|r| (start + r.start).min(self.text.len())..(start + r.end).min(self.text.len()))
            .unwrap_or_else(|| (start + new_text.len())..(start + new_text.len()));
        self.selection = sel;
        self.selection_reversed = false;
        self.dirty = true;
        self.reparse();
    }

    pub fn undo(&mut self) -> bool {
        let Some(entry) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(HistoryEntry {
            text: self.text.clone(),
            selection: self.selection.clone(),
            reversed: self.selection_reversed,
            timestamp: Instant::now(),
        });
        self.text = entry.text;
        self.selection = entry.selection;
        self.selection_reversed = entry.reversed;
        self.marked_range = None;
        self.dirty = true;
        self.reparse();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(entry) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(HistoryEntry {
            text: self.text.clone(),
            selection: self.selection.clone(),
            reversed: self.selection_reversed,
            timestamp: Instant::now(),
        });
        self.text = entry.text;
        self.selection = entry.selection;
        self.selection_reversed = entry.reversed;
        self.marked_range = None;
        self.dirty = true;
        self.reparse();
        true
    }

    pub fn previous_boundary(&self, offset: usize) -> usize {
        let offset = self.clamp_offset(offset);
        self.text[..offset]
            .grapheme_indices(true)
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    pub fn next_boundary(&self, offset: usize) -> usize {
        let offset = self.clamp_offset(offset);
        self.text[offset..]
            .grapheme_indices(true)
            .nth(1)
            .map(|(i, _)| offset + i)
            .unwrap_or(self.text.len())
    }

    pub fn previous_word_boundary(&self, offset: usize) -> usize {
        let mut i = self.previous_boundary(offset);
        while i > 0 {
            let prev = self.previous_boundary(i);
            let ch = self.text[prev..i].chars().next().unwrap_or(' ');
            if !ch.is_whitespace() {
                break;
            }
            i = prev;
        }
        while i > 0 {
            let prev = self.previous_boundary(i);
            let ch = self.text[prev..i].chars().next().unwrap_or(' ');
            if ch.is_whitespace() || ch.is_ascii_punctuation() {
                break;
            }
            i = prev;
        }
        i
    }

    pub fn next_word_boundary(&self, offset: usize) -> usize {
        let mut i = self.clamp_offset(offset);
        while i < self.text.len() {
            let next = self.next_boundary(i);
            let ch = self.text[i..next].chars().next().unwrap_or(' ');
            if !ch.is_whitespace() {
                break;
            }
            i = next;
        }
        while i < self.text.len() {
            let next = self.next_boundary(i);
            let ch = self.text[i..next].chars().next().unwrap_or(' ');
            if ch.is_whitespace() || ch.is_ascii_punctuation() {
                break;
            }
            i = next;
        }
        i
    }

    pub fn line_range_at(&self, offset: usize) -> Range<usize> {
        let offset = self.clamp_offset(offset);
        let start = self.text[..offset].rfind('\n').map(|p| p + 1).unwrap_or(0);
        let end = self.text[offset..]
            .find('\n')
            .map(|p| offset + p)
            .unwrap_or(self.text.len());
        start..end
    }

    pub fn line_col_at(&self, offset: usize) -> (usize, usize) {
        let offset = self.clamp_offset(offset);
        let line = self.text[..offset].bytes().filter(|&b| b == b'\n').count();
        let line_start = self.text[..offset].rfind('\n').map(|p| p + 1).unwrap_or(0);
        let col = self.text[line_start..offset].chars().count();
        (line, col)
    }

    pub fn offset_at_line_col(&self, target_line: usize, target_col: usize) -> usize {
        let mut line = 0usize;
        let mut line_start = 0usize;
        for (idx, b) in self.text.bytes().enumerate() {
            if line == target_line {
                break;
            }
            if b == b'\n' {
                line += 1;
                line_start = idx + 1;
            }
        }
        let line_end = self.text[line_start..]
            .find('\n')
            .map(|p| line_start + p)
            .unwrap_or(self.text.len());
        let line_str = &self.text[line_start..line_end];
        let mut byte_in_line = line_str.len();
        for (col, (byte_idx, _)) in line_str.char_indices().enumerate() {
            if col == target_col {
                byte_in_line = byte_idx;
                break;
            }
        }
        line_start + byte_in_line
    }

    pub fn move_up(&mut self, select: bool) {
        let cur = self.cursor();
        let (line, col) = self.line_col_at(cur);
        let next = if line == 0 {
            0
        } else {
            self.offset_at_line_col(line - 1, col)
        };
        if select {
            self.select_to(next);
        } else {
            self.set_cursor(next);
        }
    }

    pub fn move_down(&mut self, select: bool) {
        let cur = self.cursor();
        let (line, col) = self.line_col_at(cur);
        let total_lines = self.index.lines;
        let next = if line + 1 >= total_lines {
            self.text.len()
        } else {
            self.offset_at_line_col(line + 1, col)
        };
        if select {
            self.select_to(next);
        } else {
            self.set_cursor(next);
        }
    }

    pub fn backspace(&mut self) {
        if self.selection.is_empty() {
            let cur = self.cursor();
            if cur == 0 {
                return;
            }
            let prev = self.previous_boundary(cur);
            self.replace_range(prev..cur, "", true);
        } else {
            let sel = self.selection.clone();
            self.replace_range(sel, "", false);
        }
    }

    pub fn delete(&mut self) {
        if self.selection.is_empty() {
            let cur = self.cursor();
            if cur >= self.text.len() {
                return;
            }
            let next = self.next_boundary(cur);
            self.replace_range(cur..next, "", true);
        } else {
            let sel = self.selection.clone();
            self.replace_range(sel, "", false);
        }
    }

    /// Smart Enter: continues bullet lists, task lists, ordered lists, and blockquotes;
    /// exits empty list/quote items cleanly on second Enter.
    pub fn smart_enter(&mut self) {
        if !self.selection.is_empty() {
            let sel = self.selection.clone();
            self.replace_range(sel, "\n", false);
            return;
        }
        let cur = self.cursor();
        let line_range = self.line_range_at(cur);
        let line = self.text[line_range.clone()].to_string();

        if cur == line_range.end {
            let trimmed_start = line.trim_start();
            let indent = &line[..(line.len() - trimmed_start.len())];

            // Task list item
            if let Some(rest) = trimmed_start
                .strip_prefix("- [ ] ")
                .or_else(|| trimmed_start.strip_prefix("- [x] "))
                .or_else(|| trimmed_start.strip_prefix("- [X] "))
            {
                if rest.trim().is_empty() {
                    self.replace_range(line_range, "", false);
                } else {
                    self.replace_range(cur..cur, &format!("\n{indent}- [ ] "), false);
                }
                return;
            }

            // Bullet list item
            for prefix in ["- ", "* ", "+ "] {
                if let Some(rest) = trimmed_start.strip_prefix(prefix) {
                    if rest.trim().is_empty() {
                        self.replace_range(line_range, "", false);
                    } else {
                        self.replace_range(cur..cur, &format!("\n{indent}{prefix}"), false);
                    }
                    return;
                }
            }

            // Ordered list item
            let digits = trimmed_start.bytes().take_while(|b| b.is_ascii_digit()).count();
            if digits > 0 && digits <= 9 {
                let after = &trimmed_start[digits..];
                if let Some(rest) = after.strip_prefix(". ").or_else(|| after.strip_prefix(") ")) {
                    let sep = after.as_bytes()[0] as char;
                    if rest.trim().is_empty() {
                        self.replace_range(line_range, "", false);
                    } else if let Ok(num) = trimmed_start[..digits].parse::<u64>() {
                        self.replace_range(cur..cur, &format!("\n{indent}{}{sep} ", num + 1), false);
                    }
                    return;
                }
            }

            // Blockquote
            if let Some(rest) = trimmed_start.strip_prefix("> ") {
                if rest.trim().is_empty() {
                    self.replace_range(line_range, "", false);
                } else {
                    self.replace_range(cur..cur, &format!("\n{indent}> "), false);
                }
                return;
            }
        }

        self.replace_range(cur..cur, "\n", false);
    }

    pub fn indent_line(&mut self, outdent: bool) {
        let cur = self.cursor();
        let lr = self.line_range_at(cur);
        if outdent {
            let line = &self.text[lr.clone()];
            let remove = if line.starts_with("  ") {
                2
            } else if line.starts_with('\t') || line.starts_with(' ') {
                1
            } else {
                0
            };
            if remove > 0 {
                self.replace_range(lr.start..(lr.start + remove), "", false);
                self.set_cursor(cur.saturating_sub(remove));
            }
        } else {
            self.replace_range(lr.start..lr.start, "  ", false);
            self.set_cursor(cur + 2);
        }
    }

    /// Toggle inline Markdown wrapping (`**`, `*`, `~~`, `==`, `` ` ``, `<u>`..`</u>`).
    pub fn toggle_inline_wrap(&mut self, open: &str, close: &str) {
        let sel = self.selection.clone();
        if sel.is_empty() {
            let cur = sel.start;
            let insert = format!("{open}{close}");
            self.replace_range(cur..cur, &insert, false);
            self.set_cursor(cur + open.len());
            return;
        }
        let selected = self.text[sel.clone()].to_string();
        // Check if already wrapped inside selection
        if selected.starts_with(open) && selected.ends_with(close) && selected.len() >= open.len() + close.len() {
            let inner = selected[open.len()..(selected.len() - close.len())].to_string();
            let start = sel.start;
            self.replace_range(sel, &inner, false);
            self.set_selection(start..(start + inner.len()), false);
            return;
        }
        // Check if wrapped immediately outside selection
        if sel.start >= open.len()
            && sel.end + close.len() <= self.text.len()
            && &self.text[(sel.start - open.len())..sel.start] == open
            && &self.text[sel.end..(sel.end + close.len())] == close
        {
            let outer_start = sel.start - open.len();
            let outer_end = sel.end + close.len();
            self.replace_range(outer_start..outer_end, &selected, false);
            self.set_selection(outer_start..(outer_start + selected.len()), false);
            return;
        }
        let wrapped = format!("{open}{selected}{close}");
        let start = sel.start;
        self.replace_range(sel, &wrapped, false);
        self.set_selection((start + open.len())..(start + open.len() + selected.len()), false);
    }

    pub fn insert_link(&mut self) {
        let sel = self.selection.clone();
        let selected = self.text[sel.clone()].to_string();
        let start = sel.start;
        if selected.is_empty() {
            self.replace_range(sel, "[链接文本](https://)", false);
            self.set_selection((start + 1)..(start + 1 + "链接文本".len()), false);
        } else {
            let replacement = format!("[{selected}](https://)");
            let url_start = start + selected.len() + 3;
            let url_end = url_start + "https://".len();
            self.replace_range(sel, &replacement, false);
            self.set_selection(url_start..url_end, false);
        }
    }

    /// Set heading level (`0` = paragraph, `1..=6` = `# `..`###### `).
    pub fn set_heading(&mut self, level: u8) {
        let cur = self.cursor();
        let lr = self.line_range_at(cur);
        let line = self.text[lr.clone()].to_string();
        let trimmed = line.trim_start();
        let lead_len = line.len() - trimmed.len();
        let existing_hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
        let strip_len = if existing_hashes > 0 && existing_hashes <= 6 {
            let after = &trimmed[existing_hashes..];
            if after.starts_with(' ') || after.is_empty() {
                lead_len + existing_hashes + usize::from(after.starts_with(' '))
            } else {
                0
            }
        } else {
            0
        };
        let content = &line[strip_len..];
        let new_line = if level == 0 || (existing_hashes == level as usize && strip_len > 0) {
            content.to_string()
        } else {
            format!("{} {}", "#".repeat(level as usize), content)
        };
        let end_cursor = lr.start + new_line.len();
        self.replace_range(lr, &new_line, false);
        self.set_cursor(end_cursor);
    }

    pub fn toggle_line_prefix(&mut self, prefix: &str) {
        let cur = self.cursor();
        let lr = self.line_range_at(cur);
        let line = self.text[lr.clone()].to_string();
        let new_line = if let Some(rest) = line.strip_prefix(prefix) {
            rest.to_string()
        } else {
            format!("{prefix}{line}")
        };
        let end_cursor = lr.start + new_line.len();
        self.replace_range(lr, &new_line, false);
        self.set_cursor(end_cursor);
    }

    /// Toggle a task checkbox byte (`' '` <-> `'x'`) directly in Markdown source.
    pub fn toggle_task_checkbox(&mut self, checkbox_byte: usize) {
        if checkbox_byte < self.text.len() {
            let ch = self.text.as_bytes()[checkbox_byte];
            let next = if ch == b' ' { "x" } else { " " };
            let saved_sel = self.selection.clone();
            let saved_rev = self.selection_reversed;
            self.replace_range(checkbox_byte..(checkbox_byte + 1), next, false);
            self.set_selection(saved_sel, saved_rev);
        }
    }

    /// Replace the current line (e.g. from `/` slash command) with a block snippet and place caret.
    pub fn replace_current_line_with_snippet(&mut self, snippet: &str, cursor_offset_in_snippet: usize) {
        let cur = self.cursor();
        let lr = self.line_range_at(cur);
        let start = lr.start;
        self.replace_range(lr, snippet, false);
        self.set_cursor(start + cursor_offset_in_snippet.min(snippet.len()));
    }

    /// Find all matches in the document.
    pub fn find_all(&self, query: &str, opts: &FindOptions) -> Vec<Range<usize>> {
        if query.is_empty() {
            return Vec::new();
        }
        let pattern = if opts.regex {
            if opts.whole_word {
                format!(r"\b(?:{query})\b")
            } else {
                query.to_string()
            }
        } else {
            let escaped = regex::escape(query);
            if opts.whole_word {
                format!(r"\b{escaped}\b")
            } else {
                escaped
            }
        };
        let Ok(re): Result<Regex, _> = RegexBuilder::new(&pattern)
            .case_insensitive(!opts.case_sensitive)
            .build()
        else {
            return Vec::new();
        };
        re.find_iter(&self.text)
            .take(5000)
            .map(|m| m.start()..m.end())
            .collect()
    }

    pub fn replace_all_matches(&mut self, query: &str, replacement: &str, opts: &FindOptions) -> usize {
        let matches = self.find_all(query, opts);
        if matches.is_empty() {
            return 0;
        }
        self.push_undo(false);
        let count = matches.len();
        for m in matches.into_iter().rev() {
            self.text.replace_range(m, replacement);
        }
        let clamped = self.clamp_offset(self.cursor());
        self.selection = clamped..clamped;
        self.dirty = true;
        self.reparse();
        count
    }

    // UTF-16 <-> UTF-8 helpers for GPUI EntityInputHandler (IME & native text editing)
    pub fn offset_to_utf16(&self, byte_offset: usize) -> usize {
        let byte_offset = self.clamp_offset(byte_offset);
        self.text[..byte_offset].encode_utf16().count()
    }

    pub fn offset_from_utf16(&self, utf16_offset: usize) -> usize {
        let mut utf16 = 0usize;
        let mut utf8 = 0usize;
        for ch in self.text.chars() {
            if utf16 >= utf16_offset {
                break;
            }
            utf16 += ch.len_utf16();
            utf8 += ch.len_utf8();
        }
        utf8
    }

    pub fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    pub fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    pub fn len_utf16(&self) -> usize {
        self.text.encode_utf16().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_undo_redo_and_formatting() {
        let mut buf = DocumentBuffer::new("hello world");
        buf.set_selection(0..5, false);
        buf.toggle_inline_wrap("**", "**");
        assert_eq!(buf.text(), "**hello** world");
        buf.toggle_inline_wrap("**", "**");
        assert_eq!(buf.text(), "hello world");
        assert!(buf.undo());
        assert_eq!(buf.text(), "**hello** world");
        assert!(buf.redo());
        assert_eq!(buf.text(), "hello world");
    }

    #[test]
    fn smart_enter_continues_and_exits_lists() {
        let mut buf = DocumentBuffer::new("- [ ] 任务一");
        buf.set_cursor(buf.len());
        buf.smart_enter();
        assert_eq!(buf.text(), "- [ ] 任务一\n- [ ] ");
        buf.smart_enter();
        assert_eq!(buf.text(), "- [ ] 任务一\n");
    }

    #[test]
    fn find_and_replace_works_with_cjk() {
        let mut buf = DocumentBuffer::new("湖水与纸，湖面平静");
        let hits = buf.find_all("湖", &FindOptions::default());
        assert_eq!(hits.len(), 2);
        let count = buf.replace_all_matches("湖", "海", &FindOptions::default());
        assert_eq!(count, 2);
        assert_eq!(buf.text(), "海水与纸，海面平静");
    }
}
