//! Text documents: Markdown (rendered preview) and plain text
//! (ADR-100, v0.35.0).
//!
//! A tab holds one of three document kinds — PDF, Markdown, or
//! plain text. This module is the UI-free model for the two text
//! kinds: file-type detection, the parsed Markdown block model
//! (via `pulldown-cmark`, the CommonMark reference parser), the
//! heading outline, and the plain-text projection that find /
//! global search run against. Rendering lives in `app.rs`.
//!
//! Detection is extension-first (`.pdf`, `.md`, `.markdown`,
//! `.txt`); a file with no extension — or an unknown one — is
//! sniffed: `%PDF-` magic opens as PDF, clean UTF-8-ish text with
//! no NUL bytes opens as plain text, anything else is rejected
//! with a polite error instead of a garbage tab. Extensionless
//! Markdown is deliberately NOT guessed: it opens as plain text,
//! because a wrong guess renders someone's notes as mangled
//! markup while plain text is always readable.

use std::path::Path;

/// Which kind of document a tab holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocKind {
    Pdf,
    Markdown,
    Text,
}

impl DocKind {
    /// Short badge shown on the tab strip so the three kinds are
    /// distinguishable at a glance.
    pub fn badge(self) -> &'static str {
        match self {
            DocKind::Pdf => "PDF",
            DocKind::Markdown => "MD",
            DocKind::Text => "TXT",
        }
    }

    /// Human name for status bar / document info.
    pub fn label(self) -> &'static str {
        match self {
            DocKind::Pdf => "PDF",
            DocKind::Markdown => "Markdown",
            DocKind::Text => "Plain text",
        }
    }

    pub fn is_text(self) -> bool {
        matches!(self, DocKind::Markdown | DocKind::Text)
    }
}

/// Kind from the file extension alone (case-insensitive).
/// `None` for extensionless or unknown extensions — the caller
/// sniffs the content then (see `sniff_kind`).
pub fn kind_for_path(path: &Path) -> Option<DocKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => Some(DocKind::Pdf),
        "md" | "markdown" => Some(DocKind::Markdown),
        "txt" => Some(DocKind::Text),
        _ => None,
    }
}

/// Kind from the first bytes of a file with no (or an unknown)
/// extension: PDF magic, else clean text, else `None` (reject).
/// "Clean text" = no NUL byte in the sample and valid UTF-8
/// (a trailing partial UTF-8 sequence at the sample edge is
/// tolerated — the sample is a prefix of the file).
pub fn sniff_kind(sample: &[u8]) -> Option<DocKind> {
    if sample.starts_with(b"%PDF-") {
        return Some(DocKind::Pdf);
    }
    if sample.is_empty() || sample.contains(&0) {
        return None;
    }
    match std::str::from_utf8(sample) {
        Ok(_) => Some(DocKind::Text),
        Err(e) if e.error_len().is_none() => Some(DocKind::Text),
        Err(_) => None,
    }
}

/// One run of inline text with its styling. Links carry their
/// destination; the renderer makes http(s) links clickable.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub link: Option<String>,
}

impl Span {
    fn plain(text: impl Into<String>) -> Span {
        Span {
            text: text.into(),
            ..Span::default()
        }
    }
}

/// One flattened list item (nesting is `depth`, not recursion, so
/// rendering and search stay linear).
#[derive(Clone, Debug, PartialEq)]
pub struct ListItem {
    pub depth: usize,
    /// "•" for unordered, "3." for ordered.
    pub marker: String,
    /// Task-list state when the item is a checkbox item.
    pub checked: Option<bool>,
    pub spans: Vec<Span>,
}

/// One rendered Markdown block. `quote` is the blockquote depth
/// (0 = not quoted); quoted blocks draw with a left rule.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading {
        level: u8,
        spans: Vec<Span>,
        quote: u8,
    },
    Paragraph {
        spans: Vec<Span>,
        quote: u8,
    },
    List {
        items: Vec<ListItem>,
        quote: u8,
    },
    Code {
        lang: String,
        text: String,
        quote: u8,
    },
    Table {
        head: Vec<Vec<Span>>,
        rows: Vec<Vec<Vec<Span>>>,
        quote: u8,
    },
    Rule,
}

impl Block {
    /// The block's plain-text projection (what find searches and
    /// snippets quote). Blocks join with "\n" in the document
    /// projection, so a match never spans two blocks.
    pub fn plain_text(&self) -> String {
        fn spans_text(spans: &[Span]) -> String {
            spans.iter().map(|s| s.text.as_str()).collect()
        }
        match self {
            Block::Heading { spans, .. } | Block::Paragraph { spans, .. } => spans_text(spans),
            Block::List { items, .. } => items
                .iter()
                .map(|item| spans_text(&item.spans))
                .collect::<Vec<_>>()
                .join("\n"),
            Block::Code { text, .. } => text.trim_end_matches('\n').to_string(),
            Block::Table { head, rows, .. } => {
                let mut lines = vec![head
                    .iter()
                    .map(|cell| spans_text(cell))
                    .collect::<Vec<_>>()
                    .join(" | ")];
                for row in rows {
                    lines.push(
                        row.iter()
                            .map(|cell| spans_text(cell))
                            .collect::<Vec<_>>()
                            .join(" | "),
                    );
                }
                lines.join("\n")
            }
            Block::Rule => String::new(),
        }
    }
}

/// One outline entry: a Markdown heading and the block it lives
/// in (the sidebar click target).
#[derive(Clone, Debug, PartialEq)]
pub struct HeadingInfo {
    pub level: u8,
    pub title: String,
    pub block: usize,
}

/// A loaded Markdown or plain-text document.
#[derive(Clone, Debug)]
pub struct TextDocument {
    pub kind: DocKind,
    /// The file content as read (lossy UTF-8 — a stray invalid
    /// byte becomes U+FFFD instead of failing the open).
    pub source: String,
    /// Parsed blocks (Markdown only; empty for plain text).
    pub blocks: Vec<Block>,
    /// Heading outline (Markdown only; empty for plain text).
    pub outline: Vec<HeadingInfo>,
    /// Plain-text projection: block texts joined by "\n" for
    /// Markdown, the source itself for plain text. Find and
    /// global search run against this.
    pub plain: String,
    /// Byte offset of each block's plain text inside `plain`
    /// (Markdown only) — maps a match back to its block.
    pub block_offsets: Vec<usize>,
    pub line_count: usize,
    pub word_count: usize,
}

impl TextDocument {
    pub fn from_source(kind: DocKind, source: String) -> TextDocument {
        let line_count = source.lines().count().max(1);
        match kind {
            DocKind::Markdown => {
                let blocks = parse_markdown(&source);
                let mut plain = String::new();
                let mut block_offsets = Vec::with_capacity(blocks.len());
                let mut outline = Vec::new();
                for (i, block) in blocks.iter().enumerate() {
                    if i > 0 {
                        plain.push('\n');
                    }
                    block_offsets.push(plain.len());
                    let text = block.plain_text();
                    if let Block::Heading { level, .. } = block {
                        if !text.trim().is_empty() {
                            outline.push(HeadingInfo {
                                level: *level,
                                title: text.trim().to_string(),
                                block: i,
                            });
                        }
                    }
                    plain.push_str(&text);
                }
                let word_count = plain.split_whitespace().count();
                TextDocument {
                    kind,
                    source,
                    blocks,
                    outline,
                    plain,
                    block_offsets,
                    line_count,
                    word_count,
                }
            }
            _ => {
                let word_count = source.split_whitespace().count();
                TextDocument {
                    kind,
                    plain: source.clone(),
                    source,
                    blocks: Vec::new(),
                    outline: Vec::new(),
                    block_offsets: Vec::new(),
                    line_count,
                    word_count,
                }
            }
        }
    }

    /// Which block a byte offset into `plain` falls in
    /// (Markdown). Plain text has no blocks; returns 0 and the
    /// caller jumps by line instead (see `line_at_offset`).
    pub fn block_at_offset(&self, offset: usize) -> usize {
        match self.block_offsets.binary_search(&offset) {
            Ok(i) => i,
            Err(0) => 0,
            Err(i) => i - 1,
        }
    }

    /// Which 0-based line a byte offset into `plain` falls on.
    pub fn line_at_offset(&self, offset: usize) -> usize {
        let upto = offset.min(self.plain.len());
        self.plain[..upto].matches('\n').count()
    }
}

/// One find match in a text document: byte range in `plain`,
/// plus the block (Markdown) or line (plain text) it sits in —
/// the jump target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextMatch {
    pub start: usize,
    pub end: usize,
    pub block: usize,
    pub line: usize,
}

/// All non-overlapping matches of `query` in the document, in
/// reading order. Case-insensitive matching folds per char, so
/// byte offsets always land on char boundaries of the original.
pub fn find_matches(doc: &TextDocument, query: &str, match_case: bool) -> Vec<TextMatch> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if match_case {
        let mut from = 0;
        while let Some(pos) = doc.plain[from..].find(q) {
            let start = from + pos;
            out.push(TextMatch {
                start,
                end: start + q.len(),
                block: doc.block_at_offset(start),
                line: doc.line_at_offset(start),
            });
            from = start + q.len().max(1);
        }
        return out;
    }
    // Case-insensitive: walk char windows. Documents are notes,
    // not corpora — a straightforward scan is fine and exact.
    let hay: Vec<(usize, char)> = doc.plain.char_indices().collect();
    let needle: Vec<char> = q.chars().collect();
    if needle.is_empty() || hay.len() < needle.len() {
        return out;
    }
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        let hit = needle
            .iter()
            .enumerate()
            .all(|(j, nc)| hay[i + j].1.to_lowercase().eq(nc.to_lowercase()));
        if hit {
            let start = hay[i].0;
            let end = if i + needle.len() < hay.len() {
                hay[i + needle.len()].0
            } else {
                doc.plain.len()
            };
            out.push(TextMatch {
                start,
                end,
                block: doc.block_at_offset(start),
                line: doc.line_at_offset(start),
            });
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

/// Split `text` into (before, matched, after) segments for every
/// occurrence of `query` — the renderer's highlight pass. Returns
/// `(segment, is_match, match_ordinal)` triples in order, where
/// `match_ordinal` counts matches from `first_ordinal` so the
/// caller can mark the current match across many spans.
pub fn highlight_segments(
    text: &str,
    query: &str,
    match_case: bool,
    first_ordinal: usize,
) -> Vec<(String, bool, usize)> {
    let q = query.trim();
    if q.is_empty() || text.is_empty() {
        return vec![(text.to_string(), false, first_ordinal)];
    }
    let mut segments = Vec::new();
    let mut ordinal = first_ordinal;
    let mut rest = text;
    loop {
        let found = if match_case {
            rest.find(q).map(|pos| (pos, pos + q.len()))
        } else {
            find_case_insensitive(rest, q)
        };
        let Some((start, end)) = found else {
            if !rest.is_empty() {
                segments.push((rest.to_string(), false, ordinal));
            }
            break;
        };
        if start > 0 {
            segments.push((rest[..start].to_string(), false, ordinal));
        }
        segments.push((rest[start..end].to_string(), true, ordinal));
        ordinal += 1;
        rest = &rest[end..];
        if rest.is_empty() {
            break;
        }
    }
    if segments.is_empty() {
        segments.push((String::new(), false, ordinal));
    }
    segments
}

fn find_case_insensitive(haystack: &str, needle: &str) -> Option<(usize, usize)> {
    let hay: Vec<(usize, char)> = haystack.char_indices().collect();
    let needle_chars: Vec<char> = needle.chars().collect();
    if needle_chars.is_empty() || hay.len() < needle_chars.len() {
        return None;
    }
    for i in 0..=hay.len() - needle_chars.len() {
        let hit = needle_chars
            .iter()
            .enumerate()
            .all(|(j, nc)| hay[i + j].1.to_lowercase().eq(nc.to_lowercase()));
        if hit {
            let start = hay[i].0;
            let end = if i + needle_chars.len() < hay.len() {
                hay[i + needle_chars.len()].0
            } else {
                haystack.len()
            };
            return Some((start, end));
        }
    }
    None
}

/// Strip HTML tags, keeping the text between them (for raw HTML
/// blocks/inline HTML in Markdown — rendered as plain text, never
/// as markup).
fn strip_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

/// Parse Markdown into the flat block model. CommonMark + tables,
/// strikethrough, task lists, footnotes, GFM blockquote tags, and
/// YAML front matter (skipped — it is metadata, not reading
/// matter). Raw HTML degrades to its text content.
pub fn parse_markdown(source: &str) -> Vec<Block> {
    use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_GFM);
    options.insert(Options::ENABLE_YAML_STYLE_METADATA_BLOCKS);
    options.insert(Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS);

    // Inline style state.
    let mut bold = 0usize;
    let mut italic = 0usize;
    let mut strike = 0usize;
    let mut link_stack: Vec<Option<String>> = Vec::new();
    // Image alt-text capture: while Some, inline text goes to the
    // alt buffer instead of the current spans.
    let mut image_alt: Option<(String, String)> = None; // (dest, alt)

    // Block-building state. Exactly one of these collectors is
    // "current" at a time; `spans` is the inline buffer they share.
    let mut blocks: Vec<Block> = Vec::new();
    let mut spans: Vec<Span> = Vec::new();
    let mut quote_depth: u8 = 0;
    let mut heading_level: Option<u8> = None;
    let mut in_paragraph = false;
    let mut code: Option<(String, String)> = None; // (lang, text)
    let mut html_block: Option<String> = None;
    let mut in_metadata = false;
    let mut footnote_label: Option<String> = None;

    // Lists: a stack of (next number for ordered, None for
    // unordered); items flatten into one accumulator per
    // outermost list.
    let mut list_stack: Vec<Option<u64>> = Vec::new();
    let mut list_items: Vec<ListItem> = Vec::new();
    let mut list_quote: u8 = 0;
    let mut current_item: Option<ListItem> = None;

    // Tables.
    // (head cells, body rows) while a table is being built.
    type TableData = (Vec<Vec<Span>>, Vec<Vec<Vec<Span>>>);
    let mut table: Option<TableData> = None;
    let mut table_row: Option<Vec<Vec<Span>>> = None;
    let mut in_table_head = false;
    let mut in_table_cell = false;

    let push_span = |spans: &mut Vec<Span>, span: Span| {
        if span.text.is_empty() {
            return;
        }
        // Merge with the previous span when styling matches, so a
        // paragraph is a handful of spans, not one per word.
        if let Some(last) = spans.last_mut() {
            if last.bold == span.bold
                && last.italic == span.italic
                && last.strikethrough == span.strikethrough
                && last.code == span.code
                && last.link == span.link
            {
                last.text.push_str(&span.text);
                return;
            }
        }
        spans.push(span);
    };

    for event in Parser::new_ext(source, options) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    in_paragraph = true;
                    // A second paragraph inside one list item or
                    // footnote joins with a space.
                    if (current_item.is_some() || footnote_label.is_some()) && !spans.is_empty() {
                        push_span(&mut spans, Span::plain(" "));
                    }
                }
                Tag::Heading { level, .. } => {
                    heading_level = Some(level as u8);
                    spans.clear();
                }
                Tag::BlockQuote(_) => quote_depth = quote_depth.saturating_add(1),
                Tag::CodeBlock(kind) => {
                    let lang = match kind {
                        CodeBlockKind::Fenced(info) => {
                            info.split_whitespace().next().unwrap_or("").to_string()
                        }
                        CodeBlockKind::Indented => String::new(),
                    };
                    code = Some((lang, String::new()));
                }
                Tag::HtmlBlock => html_block = Some(String::new()),
                Tag::MetadataBlock(_) => in_metadata = true,
                Tag::FootnoteDefinition(label) => {
                    footnote_label = Some(label.to_string());
                    spans.clear();
                    push_span(&mut spans, Span::plain(format!("[^{label}]: ")));
                }
                Tag::List(start) => {
                    if list_stack.is_empty() {
                        list_items.clear();
                        list_quote = quote_depth;
                    }
                    list_stack.push(start);
                }
                Tag::Item => {
                    let depth = list_stack.len().saturating_sub(1);
                    let marker = match list_stack.last_mut() {
                        Some(Some(next)) => {
                            let marker = format!("{next}.");
                            *next += 1;
                            marker
                        }
                        _ => "•".to_string(),
                    };
                    // A nested item starts while its parent item is
                    // still open: flush the parent first so reading
                    // order is preserved in the flat list.
                    if let Some(mut parent) = current_item.take() {
                        parent.spans = std::mem::take(&mut spans);
                        list_items.push(parent);
                    }
                    current_item = Some(ListItem {
                        depth,
                        marker,
                        checked: None,
                        spans: Vec::new(),
                    });
                    spans.clear();
                }
                Tag::Table(_) => table = Some((Vec::new(), Vec::new())),
                Tag::TableHead => {
                    in_table_head = true;
                    table_row = Some(Vec::new());
                }
                Tag::TableRow => table_row = Some(Vec::new()),
                Tag::TableCell => {
                    in_table_cell = true;
                    spans.clear();
                }
                Tag::Emphasis => italic += 1,
                Tag::Strong => bold += 1,
                Tag::Strikethrough => strike += 1,
                Tag::Link { dest_url, .. } => {
                    link_stack.push(Some(dest_url.to_string()));
                }
                Tag::Image { dest_url, .. } => {
                    image_alt = Some((dest_url.to_string(), String::new()));
                }
                _ => {}
            },
            Event::End(tag_end) => match tag_end {
                TagEnd::Paragraph => {
                    in_paragraph = false;
                    if current_item.is_some() {
                        // Item spans are collected on Item end.
                    } else if footnote_label.is_some() {
                        // Footnote spans collect until its end.
                    } else if !spans.is_empty() {
                        blocks.push(Block::Paragraph {
                            spans: std::mem::take(&mut spans),
                            quote: quote_depth,
                        });
                    }
                }
                TagEnd::Heading(_) => {
                    let level = heading_level.take().unwrap_or(1);
                    blocks.push(Block::Heading {
                        level,
                        spans: std::mem::take(&mut spans),
                        quote: quote_depth,
                    });
                }
                TagEnd::BlockQuote(_) => quote_depth = quote_depth.saturating_sub(1),
                TagEnd::CodeBlock => {
                    if let Some((lang, text)) = code.take() {
                        blocks.push(Block::Code {
                            lang,
                            text,
                            quote: quote_depth,
                        });
                    }
                }
                TagEnd::HtmlBlock => {
                    if let Some(raw) = html_block.take() {
                        let text = strip_html(&raw);
                        let text = text.trim();
                        if !text.is_empty() {
                            blocks.push(Block::Paragraph {
                                spans: vec![Span::plain(text.to_string())],
                                quote: quote_depth,
                            });
                        }
                    }
                }
                TagEnd::MetadataBlock(_) => in_metadata = false,
                TagEnd::FootnoteDefinition => {
                    footnote_label = None;
                    if !spans.is_empty() {
                        blocks.push(Block::Paragraph {
                            spans: std::mem::take(&mut spans),
                            quote: quote_depth,
                        });
                    }
                }
                TagEnd::Item => {
                    if let Some(mut item) = current_item.take() {
                        item.spans = std::mem::take(&mut spans);
                        list_items.push(item);
                    }
                }
                TagEnd::List(_) => {
                    list_stack.pop();
                    if list_stack.is_empty() && !list_items.is_empty() {
                        blocks.push(Block::List {
                            items: std::mem::take(&mut list_items),
                            quote: list_quote,
                        });
                    }
                }
                TagEnd::TableCell => {
                    in_table_cell = false;
                    if let Some(row) = &mut table_row {
                        row.push(std::mem::take(&mut spans));
                    }
                }
                TagEnd::TableHead => {
                    in_table_head = false;
                    if let (Some((head, _)), Some(row)) = (&mut table, table_row.take()) {
                        *head = row;
                    }
                }
                TagEnd::TableRow => {
                    if let (Some((_, rows)), Some(row)) = (&mut table, table_row.take()) {
                        rows.push(row);
                    }
                }
                TagEnd::Table => {
                    if let Some((head, rows)) = table.take() {
                        blocks.push(Block::Table {
                            head,
                            rows,
                            quote: quote_depth,
                        });
                    }
                }
                TagEnd::Emphasis => italic = italic.saturating_sub(1),
                TagEnd::Strong => bold = bold.saturating_sub(1),
                TagEnd::Strikethrough => strike = strike.saturating_sub(1),
                TagEnd::Link => {
                    link_stack.pop();
                }
                TagEnd::Image => {
                    if let Some((dest, alt)) = image_alt.take() {
                        let label = if alt.trim().is_empty() {
                            "[image]".to_string()
                        } else {
                            format!("[image: {}]", alt.trim())
                        };
                        let mut span = Span::plain(label);
                        span.italic = true;
                        if dest.starts_with("http://") || dest.starts_with("https://") {
                            span.link = Some(dest);
                        }
                        push_span(&mut spans, span);
                    }
                }
                _ => {}
            },
            Event::Text(text) => {
                if in_metadata {
                    continue;
                }
                if let Some((_, buf)) = &mut code {
                    buf.push_str(&text);
                } else if let Some(buf) = &mut html_block {
                    buf.push_str(&text);
                } else if let Some((_, alt)) = &mut image_alt {
                    alt.push_str(&text);
                } else if in_paragraph
                    || heading_level.is_some()
                    || in_table_cell
                    || current_item.is_some()
                    || footnote_label.is_some()
                {
                    push_span(
                        &mut spans,
                        Span {
                            text: text.to_string(),
                            bold: bold > 0,
                            italic: italic > 0,
                            strikethrough: strike > 0,
                            code: false,
                            link: link_stack.last().cloned().flatten(),
                        },
                    );
                }
            }
            Event::Code(text) => {
                if let Some((_, alt)) = &mut image_alt {
                    alt.push_str(&text);
                } else {
                    push_span(
                        &mut spans,
                        Span {
                            text: text.to_string(),
                            bold: bold > 0,
                            italic: italic > 0,
                            strikethrough: strike > 0,
                            code: true,
                            link: link_stack.last().cloned().flatten(),
                        },
                    );
                }
            }
            Event::Html(html) => {
                if let Some(buf) = &mut html_block {
                    buf.push_str(&html);
                }
            }
            Event::InlineHtml(html) => {
                // <br> is the one inline tag with visible meaning.
                let lower = html.to_ascii_lowercase();
                if lower.starts_with("<br") {
                    push_span(&mut spans, Span::plain("\n"));
                }
            }
            Event::SoftBreak => {
                if image_alt.is_none() && code.is_none() {
                    push_span(&mut spans, Span::plain(" "));
                }
            }
            Event::HardBreak => {
                if image_alt.is_none() && code.is_none() {
                    push_span(&mut spans, Span::plain("\n"));
                }
            }
            Event::Rule => blocks.push(Block::Rule),
            Event::TaskListMarker(checked) => {
                if let Some(item) = &mut current_item {
                    item.checked = Some(checked);
                }
            }
            Event::FootnoteReference(label) => {
                let mut span = Span::plain(format!("[^{label}]"));
                span.italic = true;
                push_span(&mut spans, span);
            }
            Event::InlineMath(text) | Event::DisplayMath(text) => {
                let mut span = Span::plain(text.to_string());
                span.code = true;
                push_span(&mut spans, span);
            }
        }
    }
    let _ = in_table_head;
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_from_extension_case_insensitive() {
        assert_eq!(kind_for_path(Path::new("a.PDF")), Some(DocKind::Pdf));
        assert_eq!(kind_for_path(Path::new("a.md")), Some(DocKind::Markdown));
        assert_eq!(
            kind_for_path(Path::new("a.Markdown")),
            Some(DocKind::Markdown)
        );
        assert_eq!(kind_for_path(Path::new("a.txt")), Some(DocKind::Text));
        assert_eq!(kind_for_path(Path::new("README")), None);
        assert_eq!(kind_for_path(Path::new("a.rs")), None);
        assert_eq!(kind_for_path(Path::new("a.pdf.bak")), None);
    }

    #[test]
    fn sniff_pdf_text_and_binary() {
        assert_eq!(sniff_kind(b"%PDF-1.7\n..."), Some(DocKind::Pdf));
        assert_eq!(sniff_kind(b"hello\nworld\n"), Some(DocKind::Text));
        assert_eq!(sniff_kind(b"# notes\n- item\n"), Some(DocKind::Text));
        assert_eq!(sniff_kind(b"\x89PNG\r\n\x1a\n\0\0"), None);
        assert_eq!(sniff_kind(b""), None);
        assert_eq!(sniff_kind(&[0xff, 0xfe, b'a']), None);
        // Trailing partial UTF-8 at the sample edge still counts.
        assert_eq!(sniff_kind("caf\u{e9}".as_bytes()), Some(DocKind::Text));
        let partial = &"caf\u{e9}".as_bytes()[..4];
        assert_eq!(sniff_kind(partial), Some(DocKind::Text));
    }

    const SAMPLE: &str = "\
# Title One

Intro with **bold**, *italic*, ~~gone~~, `code`, and a
[link](https://example.com) here.

## Section

- first
- second
  - nested
- [x] done task
- [ ] open task

1. one
2. two

> quoted words

```rust
fn main() {}
```

---

| A | B |
|---|---|
| 1 | 2 |
";

    #[test]
    fn markdown_blocks_and_outline() {
        let doc = TextDocument::from_source(DocKind::Markdown, SAMPLE.to_string());
        assert_eq!(doc.outline.len(), 2);
        assert_eq!(doc.outline[0].title, "Title One");
        assert_eq!(doc.outline[0].level, 1);
        assert_eq!(doc.outline[1].title, "Section");
        assert_eq!(doc.outline[1].level, 2);
        // Heading, paragraph, heading, list, list, quote para,
        // code, rule, table.
        assert_eq!(doc.blocks.len(), 9);
        assert!(matches!(doc.blocks[0], Block::Heading { level: 1, .. }));
        assert!(matches!(doc.blocks[7], Block::Rule));
        match &doc.blocks[8] {
            Block::Table { head, rows, .. } => {
                assert_eq!(head.len(), 2);
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0][0][0].text, "1");
            }
            other => panic!("expected table, got {other:?}"),
        }
        match &doc.blocks[6] {
            Block::Code { lang, text, .. } => {
                assert_eq!(lang, "rust");
                assert!(text.contains("fn main()"));
            }
            other => panic!("expected code, got {other:?}"),
        }
        match &doc.blocks[5] {
            Block::Paragraph { spans, quote } => {
                assert_eq!(*quote, 1);
                assert_eq!(spans[0].text, "quoted words");
            }
            other => panic!("expected quoted paragraph, got {other:?}"),
        }
    }

    #[test]
    fn markdown_inline_styles_and_link() {
        let doc = TextDocument::from_source(DocKind::Markdown, SAMPLE.to_string());
        let Block::Paragraph { spans, .. } = &doc.blocks[1] else {
            panic!("expected paragraph");
        };
        assert!(spans.iter().any(|s| s.bold && s.text == "bold"));
        assert!(spans.iter().any(|s| s.italic && s.text == "italic"));
        assert!(spans.iter().any(|s| s.strikethrough && s.text == "gone"));
        assert!(spans.iter().any(|s| s.code && s.text == "code"));
        assert!(spans
            .iter()
            .any(|s| s.link.as_deref() == Some("https://example.com") && s.text == "link"));
    }

    #[test]
    fn markdown_lists_nested_ordered_and_tasks() {
        let doc = TextDocument::from_source(DocKind::Markdown, SAMPLE.to_string());
        let Block::List { items, .. } = &doc.blocks[3] else {
            panic!("expected list");
        };
        let texts: Vec<String> = items
            .iter()
            .map(|i| i.spans.iter().map(|s| s.text.as_str()).collect())
            .collect();
        assert_eq!(
            texts,
            ["first", "second", "nested", "done task", "open task"]
        );
        assert_eq!(items[0].depth, 0);
        assert_eq!(items[2].depth, 1);
        assert_eq!(items[3].checked, Some(true));
        assert_eq!(items[4].checked, Some(false));
        let Block::List { items, .. } = &doc.blocks[4] else {
            panic!("expected ordered list");
        };
        assert_eq!(items[0].marker, "1.");
        assert_eq!(items[1].marker, "2.");
    }

    #[test]
    fn markdown_front_matter_and_html_degrade() {
        let src = "---\ntitle: Hi\n---\n\n# Real\n\n<p align=\"center\"><img src=\"x.png\"></p>\n\nAfter.\n";
        let doc = TextDocument::from_source(DocKind::Markdown, src.to_string());
        assert_eq!(doc.outline.len(), 1);
        assert_eq!(doc.outline[0].title, "Real");
        assert!(!doc.plain.contains("title: Hi"));
        assert!(doc.plain.contains("After."));
    }

    #[test]
    fn find_in_markdown_maps_to_blocks() {
        let doc = TextDocument::from_source(DocKind::Markdown, SAMPLE.to_string());
        let hits = find_matches(&doc, "nested", false);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].block, 3); // the list block
        let hits = find_matches(&doc, "TITLE", false);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].block, 0);
        assert!(find_matches(&doc, "TITLE", true).is_empty());
        assert!(find_matches(&doc, "  ", false).is_empty());
        assert!(find_matches(&doc, "absent", false).is_empty());
    }

    #[test]
    fn find_in_plain_text_maps_to_lines() {
        let doc =
            TextDocument::from_source(DocKind::Text, "alpha\nbeta alpha\ngamma\n".to_string());
        let hits = find_matches(&doc, "alpha", false);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].line, 0);
        assert_eq!(hits[1].line, 1);
        assert_eq!(doc.line_count, 3);
        assert!(doc.blocks.is_empty());
        assert!(doc.outline.is_empty());
    }

    #[test]
    fn highlight_segments_split_and_count() {
        let segs = highlight_segments("a Cat b cat c", "cat", false, 5);
        let matched: Vec<&str> = segs
            .iter()
            .filter(|(_, m, _)| *m)
            .map(|(t, _, _)| t.as_str())
            .collect();
        assert_eq!(matched, ["Cat", "cat"]);
        let ordinals: Vec<usize> = segs
            .iter()
            .filter(|(_, m, _)| *m)
            .map(|(_, _, o)| *o)
            .collect();
        assert_eq!(ordinals, [5, 6]);
        // Reassembling yields the original text.
        let joined: String = segs.iter().map(|(t, _, _)| t.as_str()).collect();
        assert_eq!(joined, "a Cat b cat c");
        let segs = highlight_segments("nothing here", "zzz", false, 0);
        assert_eq!(segs.len(), 1);
        assert!(!segs[0].1);
    }
}
