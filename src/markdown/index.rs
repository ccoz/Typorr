use std::collections::HashMap;
use crate::markdown::parser::{Block, BlockKind, strip_inline_markers};

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct HeadingEntry {
    pub level: u8,
    pub title: String,
    pub byte_offset: usize,
    pub line: usize,
}

#[allow(dead_code)]
#[derive(Clone, Debug, Default)]
pub struct DocumentIndex {
    pub headings: Vec<HeadingEntry>,
    pub footnotes: HashMap<String, String>,
    pub words: usize,
    pub chars: usize,
    pub lines: usize,
}

impl DocumentIndex {
    pub fn build(text: &str, blocks: &[Block]) -> Self {
        let mut headings = Vec::new();
        let mut footnotes = HashMap::new();

        for block in blocks {
            match &block.kind {
                BlockKind::Heading { level, content_range, .. } => {
                    let raw = &text[content_range.clone()];
                    let title = strip_inline_markers(raw);
                    if !title.is_empty() {
                        let line = text[..block.range.start].bytes().filter(|&b| b == b'\n').count();
                        headings.push(HeadingEntry {
                            level: *level,
                            title,
                            byte_offset: block.range.start,
                            line,
                        });
                    }
                }
                BlockKind::FootnoteDef { label, content_range } => {
                    footnotes.insert(label.clone(), text[content_range.clone()].trim().to_string());
                }
                _ => {}
            }
        }

        let words = count_words(text);
        let chars = text.chars().filter(|c| !c.is_whitespace()).count();
        let lines = text.bytes().filter(|&b| b == b'\n').count() + 1;

        Self {
            headings,
            footnotes,
            words,
            chars,
            lines,
        }
    }

    /// Reading time at ~300 words or CJK characters per minute, matching TypeDown.
    pub fn reading_minutes(&self) -> usize {
        ((self.words as f32) / 300.0).round().max(1.0) as usize
    }

    /// Find the index of the heading active at `cursor_byte`.
    pub fn active_heading_index(&self, cursor_byte: usize) -> Option<usize> {
        let mut found = None;
        for (idx, h) in self.headings.iter().enumerate() {
            if h.byte_offset <= cursor_byte {
                found = Some(idx);
            } else {
                break;
            }
        }
        found
    }
}

/// Count words like TypeDown: every CJK ideograph counts as 1 word, and each contiguous
/// Latin/numeric word counts as 1 word.
pub fn count_words(text: &str) -> usize {
    let mut count = 0usize;
    let mut in_latin = false;
    for ch in text.chars() {
        if is_cjk(ch) {
            if in_latin {
                in_latin = false;
            }
            count += 1;
        } else if ch.is_alphanumeric() || ch == '\'' || ch == '-' {
            if !in_latin {
                count += 1;
                in_latin = true;
            }
        } else {
            in_latin = false;
        }
    }
    count
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x4E00..=0x9FFF
            | 0x3400..=0x4DBF
            | 0xF900..=0xFAFF
            | 0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0xAC00..=0xD7AF
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_cjk_and_english_words() {
        assert_eq!(count_words("雨后的湖面"), 5);
        assert_eq!(count_words("Hello world, 湖水与纸"), 6);
    }
}
