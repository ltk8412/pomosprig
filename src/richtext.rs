//! Note text with inline styles, stored as Markdown.
//!
//! Only inline styles are interpreted: `**bold**`, `*italic*` and `~~strikethrough~~`. Every other
//! construct stays visible as typed, and each line is handled separately. The `markdown` crate
//! reads notes. Writing, and moving styles along with edits, happens here.
use markdown::{Constructs, ParseOptions, mdast::Node};
use std::ops::{BitOr, Range};

/// A set of inline styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style(u8);

impl Style {
    pub const BOLD: Self = Self(1);
    pub const ITALIC: Self = Self(2);
    pub const STRIKETHROUGH: Self = Self(4);
    const NONE: Self = Self(0);

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
    pub fn toggled(self, other: Self) -> Self {
        if self.contains(other) {
            self.without(other)
        } else {
            self | other
        }
    }
    fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}
impl BitOr for Style {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Single styles in nesting order, with their Markdown markers.
const SYNTAX: [(Style, &str); 3] = [
    (Style::BOLD, "**"),
    (Style::ITALIC, "*"),
    (Style::STRIKETHROUGH, "~~"),
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RichText {
    text: String,
    /// One style for each byte of `text`.
    styles: Vec<Style>,
}

impl RichText {
    pub fn from_markdown(source: &str) -> Self {
        let mut result = Self::default();
        for (i, line) in source.split('\n').enumerate() {
            if i > 0 {
                result.push("\n", Style::NONE);
            }
            parse_line(line, &mut result);
        }
        result
    }

    pub fn to_markdown(&self) -> String {
        let mut start = 0;
        let lines = self.text.split('\n').map(|line| {
            let range = start..start + line.len();
            start = range.end + 1;
            write_line(line, &self.styles[range])
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The same text on a single line.
    pub fn flattened(&self) -> Self {
        Self {
            text: self.text.replace('\n', " "),
            styles: self.styles.clone(),
        }
    }

    /// Consecutive styled ranges. Plain text is left out.
    pub fn spans(&self) -> Vec<(Range<usize>, Style)> {
        runs(&self.styles)
            .filter(|(_, style)| *style != Style::NONE)
            .collect()
    }

    /// The styles shared by the whole selection, or those that text typed at the cursor gets.
    pub fn style_at(&self, selection: Range<usize>) -> Style {
        if selection.is_empty() {
            return match selection.start.checked_sub(1) {
                Some(previous) => self.styles.get(previous).copied().unwrap_or_default(),
                None => Style::NONE,
            };
        }
        self.text[selection.clone()]
            .char_indices()
            .filter(|(_, c)| !c.is_whitespace())
            .map(|(i, _)| self.styles[selection.start + i])
            .reduce(|a, b| Style(a.0 & b.0))
            .unwrap_or_else(|| self.styles[selection.start])
    }

    /// Adds the style to the selection, or removes it if the whole selection already has it.
    pub fn toggle(&mut self, selection: Range<usize>, style: Style) {
        let remove = self.style_at(selection.clone()).contains(style);
        for s in &mut self.styles[selection] {
            *s = if remove { s.without(style) } else { *s | style };
        }
    }

    /// Adopts text edited elsewhere. `cursor` is its position after the edit and resolves which
    /// of several equal characters changed. New text takes `style`, or that of its surroundings.
    pub fn edit(&mut self, text: &str, cursor: usize, style: Option<Style>) {
        let (old, new) = (self.text.as_bytes(), text.as_bytes());
        let limit = old.len().min(new.len());
        let equal = |(a, b): &(&u8, &u8)| a == b;
        let mut suffix = (old.iter().rev().zip(new.iter().rev()))
            .take(new.len().saturating_sub(cursor).min(limit))
            .take_while(equal)
            .count();
        let mut prefix = (old.iter().zip(new))
            .take(limit - suffix)
            .take_while(equal)
            .count();
        while !text.is_char_boundary(new.len() - suffix)
            || !self.text.is_char_boundary(old.len() - suffix)
        {
            suffix -= 1;
        }
        while !text.is_char_boundary(prefix) || !self.text.is_char_boundary(prefix) {
            prefix -= 1;
        }
        let replaced = prefix..old.len() - suffix;
        let style = style.unwrap_or_else(|| match self.styles.get(prefix) {
            Some(first) if !replaced.is_empty() => *first,
            _ => self.style_at(prefix..prefix),
        });
        let inserted = new.len() - suffix - prefix;
        self.styles
            .splice(replaced, std::iter::repeat_n(style, inserted));
        text.clone_into(&mut self.text);
    }

    fn push(&mut self, text: &str, style: Style) {
        self.text += text;
        self.styles.resize(self.text.len(), style);
    }
}

/// Groups equal neighboring styles.
fn runs(styles: &[Style]) -> impl Iterator<Item = (Range<usize>, Style)> {
    let mut start = 0;
    styles.chunk_by(|a, b| a == b).map(move |run| {
        let range = start..start + run.len();
        start = range.end;
        (range, run[0])
    })
}

fn write_line(line: &str, styles: &[Style]) -> String {
    if line.trim().is_empty() {
        return line.to_owned();
    }
    if styles.iter().all(|s| *s == Style::NONE) {
        return write_spans(line, styles);
    }
    // Markers cannot enclose outer whitespace.
    let mut styles = styles.to_vec();
    for (style, _) in &SYNTAX {
        let mut start = 0;
        for run in styles
            .clone()
            .chunk_by(|a, b| a.contains(*style) == b.contains(*style))
        {
            let range = start..start + run.len();
            start = range.end;
            let inner = &line[range.clone()];
            let leading = inner.len() - inner.trim_start().len();
            let trailing = inner.trim_end().len().max(leading);
            for i in (range.start..range.start + leading).chain(range.start + trailing..range.end) {
                styles[i] = styles[i].without(*style);
            }
        }
    }
    if let Some(source) = write_exactly(line, &styles) {
        return source;
    }
    // Markers cannot express some combinations, such as a style that ends at punctuation
    // right before a letter. Keep every span that still reads back correctly with the ones before it.
    let mut kept = vec![Style::NONE; styles.len()];
    let mut source = write_spans(line, &kept);
    for (style, _) in SYNTAX {
        let only: Vec<_> = styles.iter().map(|s| Style(s.0 & style.0)).collect();
        for (range, _) in runs(&only).filter(|(_, s)| *s == style) {
            let mut candidate = kept.clone();
            for s in &mut candidate[range] {
                *s = *s | style;
            }
            if let Some(written) = write_exactly(line, &candidate) {
                (kept, source) = (candidate, written);
            }
        }
    }
    source
}

/// The Markdown for a line, unless it would read back differently.
fn write_exactly(line: &str, styles: &[Style]) -> Option<String> {
    let source = write_spans(line, styles);
    let mut parsed = RichText::default();
    parse_line(&source, &mut parsed);
    (parsed.text == line && parsed.styles == styles).then_some(source)
}

fn write_spans(line: &str, styles: &[Style]) -> String {
    let mut result = String::new();
    let mut open: Vec<usize> = vec![];
    for (range, style) in runs(styles) {
        while open.iter().any(|&i| !style.contains(SYNTAX[i].0)) {
            result += SYNTAX[open.pop().unwrap()].1;
        }
        let mut missing: Vec<usize> = (0..SYNTAX.len())
            .filter(|i| style.contains(SYNTAX[*i].0) && !open.contains(i))
            .collect();
        // Open the longest span first so that the others can close inside it.
        missing.sort_by_key(|&i| {
            let length = styles[range.start..]
                .iter()
                .take_while(|s| s.contains(SYNTAX[i].0))
                .count();
            std::cmp::Reverse(length)
        });
        for i in missing {
            result += SYNTAX[i].1;
            open.push(i);
        }
        escape(line, range, &mut result);
    }
    while let Some(i) = open.pop() {
        result += SYNTAX[i].1;
    }
    result
}

/// Escapes characters that Markdown would read as inline formatting.
fn escape(line: &str, range: Range<usize>, result: &mut String) {
    let inside_word = |i: usize| {
        let alphanumeric = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        alphanumeric(line[..i].chars().next_back()) && alphanumeric(line[i + 1..].chars().next())
    };
    for (offset, c) in line[range.clone()].char_indices() {
        let i = range.start + offset;
        let special = match c {
            '*' | '`' | '\\' | '~' => true,
            '_' => !inside_word(i),
            '<' => line[i + 1..].starts_with(|c: char| c == '/' || c.is_ascii_alphabetic()),
            _ => false,
        };
        if special {
            result.push('\\');
        }
        result.push(c);
    }
}

/// Inline styles and backslash escapes. Everything else stays literal text.
fn parse_options() -> ParseOptions {
    ParseOptions {
        constructs: Constructs {
            attention: true,
            character_escape: true,
            gfm_strikethrough: true,
            autolink: false,
            block_quote: false,
            character_reference: false,
            code_fenced: false,
            code_indented: false,
            code_text: false,
            definition: false,
            hard_break_escape: false,
            hard_break_trailing: false,
            heading_atx: false,
            heading_setext: false,
            html_flow: false,
            html_text: false,
            label_end: false,
            label_start_image: false,
            label_start_link: false,
            list_item: false,
            thematic_break: false,
            ..Constructs::default()
        },
        gfm_strikethrough_single_tilde: false,
        ..ParseOptions::default()
    }
}

fn parse_line(line: &str, result: &mut RichText) {
    // The parser also ends lines at a carriage return, and it drops outer whitespace.
    for part in line.split_inclusive('\r') {
        let text = part.trim();
        let start = part.len() - part.trim_start().len();
        result.push(&part[..start], Style::NONE);
        match markdown::to_mdast(text, &parse_options()) {
            Ok(node) => push_node(&node, Style::NONE, result),
            Err(_) => result.push(text, Style::NONE),
        }
        result.push(&part[start + text.len()..], Style::NONE);
    }
}

fn push_node(node: &Node, style: Style, result: &mut RichText) {
    let style = match node {
        Node::Text(text) => return result.push(&text.value, style),
        Node::Strong(_) => style | Style::BOLD,
        Node::Emphasis(_) => style | Style::ITALIC,
        Node::Delete(_) => style | Style::STRIKETHROUGH,
        _ => style,
    };
    for child in node.children().into_iter().flatten() {
        push_node(child, style, result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: Style = Style::BOLD;
    const I: Style = Style::ITALIC;
    const S: Style = Style::STRIKETHROUGH;

    fn rich(parts: &[(&str, Style)]) -> RichText {
        let mut result = RichText::default();
        for (text, style) in parts {
            result.push(text, *style);
        }
        result
    }
    #[track_caller]
    fn round_trip(parts: &[(&str, Style)], markdown: &str) {
        let text = rich(parts);
        assert_eq!(text.to_markdown(), markdown);
        assert_eq!(RichText::from_markdown(markdown), text);
    }

    #[test]
    fn writes_and_reads_styles() {
        let plain = Style::NONE;
        round_trip(&[("a ", plain), ("b", B), (" c", plain)], "a **b** c");
        round_trip(&[("i", I), (" ", plain), ("s", S)], "*i* ~~s~~");
        round_trip(&[("é世", B), ("界💝", plain)], "**é世**界💝");
        round_trip(&[("all", B | I | S)], "***~~all~~***");
    }

    #[test]
    fn nests_and_overlaps() {
        round_trip(&[("a ", B), ("b", B | I), (" c", B)], "**a *b* c**");
        round_trip(&[("a", B | I), (" b", B)], "***a* b**");
        round_trip(&[("ab", B), ("cd", B | I), ("ef", I)], "**ab*cd****ef*");
    }

    #[test]
    fn drops_only_what_markers_cannot_express() {
        let plain = Style::NONE;
        for (parts, markdown) in [
            (&[("a", plain), ("\"b\"", B), ("c", plain)][..], "a\"b\"c"),
            (
                &[("a", plain), ("\"b\"", B), ("c ", plain), ("d", I)],
                "a\"b\"c *d*",
            ),
        ] {
            let text = rich(parts);
            assert_eq!(text.to_markdown(), markdown);
            assert_eq!(RichText::from_markdown(markdown).text, text.text);
        }
    }

    #[test]
    fn keeps_literal_text() {
        for (text, markdown) in [
            ("2 * 3 and **x**", r"2 \* 3 and \*\*x\*\*"),
            ("~~no~~ <b>no</b>", r"\~\~no\~\~ \<b>no\</b>"),
            (r"C:\temp\*", r"C:\\temp\\\*"),
            ("snake_case _x_ `y`", r"snake_case \_x\_ \`y\`"),
            (
                "a < b & c > d\n- item\n\n  end",
                "a < b & c > d\n- item\n\n  end",
            ),
        ] {
            round_trip(&[(text, Style::NONE)], markdown);
        }
        // Notes written before formatting existed.
        for text in [
            "2 * 3 * 4",
            "a* b",
            "**",
            "<b>open",
            "</b>",
            "a ~ b ~",
            r"C:\temp",
        ] {
            assert_eq!(RichText::from_markdown(text), rich(&[(text, Style::NONE)]));
        }
    }

    #[test]
    fn ignores_other_markdown() {
        for text in [
            "# title",
            "> quote",
            "- item",
            "1. item",
            "    code",
            "---",
            "```",
            "`a`",
            "&amp;",
            "[a](b)",
            "![a](b)",
            "[a]: b",
            "<http://a.b>",
            "| a |",
            "\ta \t",
            "a\r\rb\r",
            "snake_case_x",
        ] {
            assert_eq!(RichText::from_markdown(text), rich(&[(text, Style::NONE)]));
            let literal = rich(&[(text, Style::NONE)]);
            assert_eq!(RichText::from_markdown(&literal.to_markdown()), literal);
        }
        // Underscores are the other standard way to write these styles.
        let text = RichText::from_markdown("_a_ __b__");
        assert_eq!(text.to_markdown(), "*a* **b**");
    }

    #[test]
    fn styles_lines_separately() {
        let text = rich(&[("one \n two\n\nthree", B)]);
        assert_eq!(text.to_markdown(), "**one** \n **two**\n\n**three**");
        let blank = rich(&[("  ", S)]);
        assert_eq!(blank.to_markdown(), "  ");
    }

    #[test]
    fn every_combination_keeps_its_text() {
        let sample = ["a", " ", "\"", "世", "*"];
        let check = |words: usize, styles: usize| {
            let parts = [
                (sample[words % 5], Style((styles % 8) as u8)),
                (sample[words / 5], Style((styles / 8 % 8) as u8)),
                ("b", Style((styles / 64) as u8)),
            ];
            let text = rich(&parts);
            let saved = RichText::from_markdown(&text.to_markdown());
            assert_eq!(saved.text, text.text);
            for (i, c) in text.text.char_indices().filter(|(_, c)| *c != ' ') {
                assert!(text.styles[i].contains(saved.styles[i]), "{c} in {parts:?}");
            }
            assert_eq!(RichText::from_markdown(&saved.to_markdown()), saved);
        };
        std::thread::scope(|scope| {
            for words in 0..25 {
                scope.spawn(move || (0..512).for_each(|styles| check(words, styles)));
            }
        });
    }

    #[test]
    fn toggles_selection() {
        let mut text = rich(&[("one two", Style::NONE)]);
        text.toggle(0..3, B);
        assert_eq!(text.spans(), [(0..3, B)]);
        assert!(!text.style_at(0..7).contains(B));
        text.toggle(0..7, B);
        assert!(text.style_at(0..7).contains(B));
        text.toggle(4..7, B);
        text.toggle(0..3, I);
        assert_eq!(text.to_markdown(), "***one*** two");
    }

    #[test]
    fn edits_move_styles() {
        let mut text = rich(&[("bb", Style::NONE)]);
        text.toggle(0..1, B);
        // Typing between equal characters continues the style before the cursor.
        text.edit("bbb", 2, None);
        assert_eq!(text.spans(), [(0..2, B)]);
        text.edit("xbbb", 1, None);
        assert_eq!(text.spans(), [(1..3, B)]);
        text.edit("xbbbé", 6, Some(I));
        assert_eq!(text.spans(), [(1..3, B), (4..6, I)]);
        // Sharing the first byte of a character is not a common prefix.
        text.edit("xbbbè", 6, None);
        assert_eq!(text.spans(), [(1..3, B), (4..6, I)]);
        text.edit("xb", 2, None);
        assert_eq!(text.spans(), [(1..2, B)]);
        text.edit("", 0, None);
        assert_eq!(text, RichText::default());
    }
}
