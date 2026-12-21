//! Small, line-oriented Markdown renderer for scrollback. Never interprets
//! HTML, fetches URLs or emits terminal hyperlinks from model text.
use super::{color, paint, syntax, View, RESET};
use crate::app::state::Palette;
use std::io::{self, Write};

fn fence(line: &str) -> Option<(u8, usize, &str)> {
    let line = line.trim_start();
    let marker = *line.as_bytes().first()?;
    if !matches!(marker, b'`' | b'~') { return None; }
    let count = line.bytes().take_while(|&b| b == marker).count();
    (count >= 3).then(|| (marker, count, line[count..].trim()))
}

// Limit nesting and pathological single lines while leaving their text intact.
fn inline(out: &mut String, p: &Palette, mut s: &str, depth: u8) {
    if depth > 3 || s.len() > 8192 { out.push_str(s); return; }
    while !s.is_empty() {
        let Some(at) = s.find(['`', '*', '_', '~', '[', '\\']) else {
            out.push_str(s);
            return;
        };
        let before = &s[..at];
        out.push_str(before);
        s = &s[at..];
        let first = s.as_bytes()[0];
        let n = s.bytes().take_while(|&b| b == first).count();
        let marker = &s[..n];
        let rest = &s[n..];
        if first == b'\\' && n == 1 && rest.as_bytes().first().is_some_and(|c| b"\\`*_~[]".contains(c)) {
            out.push(char::from(rest.as_bytes()[0]));
            s = &rest[1..];
            continue;
        }
        if first == b'[' && n == 1 {
            if let Some((label, target)) = rest.split_once("](") {
                if !label.contains('[') {
                    if let Some((url, tail)) = target.split_once(')') {
                        if !url.is_empty() && !url.contains(char::is_whitespace) && !url.contains('(') {
                            out.push_str("\x1b[4m");
                            paint(out, p.blue, label);
                            out.push_str("\x1b[24m");
                            if url != label {
                                out.push_str(" (");
                                paint(out, p.subtext0, url);
                                out.push(')');
                            }
                            s = tail;
                            continue;
                        }
                    }
                }
            }
        }
        if matches!(first, b'`' | b'*' | b'_' | b'~')
            && !(first == b'_' && before.ends_with(char::is_alphanumeric))
            && (first == b'`' || !rest.starts_with(char::is_whitespace))
            && (first != b'~' || n == 2)
        {
            if let Some((body, tail)) = rest.split_once(marker) {
                if !body.is_empty() && (first == b'`' || !body.ends_with(char::is_whitespace)) {
                    if first == b'`' {
                        paint(out, p.teal, body);
                        s = tail;
                        continue;
                    }
                    let style = match marker {
                        "*" | "_" => Some(("\x1b[3m", "\x1b[23m")),
                        "**" | "__" => Some(("\x1b[1m", "\x1b[22m")),
                        "***" | "___" => Some(("\x1b[1;3m", "\x1b[22;23m")),
                        "~~" => Some(("\x1b[9m", "\x1b[29m")),
                        _ => None,
                    };
                    if let Some((open, close)) = style {
                        out.push_str(open);
                        inline(out, p, body, depth + 1);
                        out.push_str(close);
                        s = tail;
                        continue;
                    }
                }
            }
        }
        out.push_str(marker);
        s = rest;
    }
}

fn prose(out: &mut String, view: &View, line: &str) {
    let p = &view.palette;
    let s = line.trim_start();
    out.push_str(&line[..line.len() - s.len()]);
    let hashes = s.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) && s[hashes..].starts_with(' ') {
        out.push_str("\x1b[1m");
        color(out, if hashes <= 2 { p.accent } else { p.mauve }, false);
        inline(out, p, s[hashes..].trim_start(), 0);
        out.push_str(RESET);
    } else if let Some(rest) = s.strip_prefix("> ") {
        paint(out, p.mauve, "│ ");
        color(out, p.subtext0, false);
        inline(out, p, rest, 0);
        out.push_str(RESET);
    } else if matches!(s.trim_end(), "---" | "***" | "___") {
        paint(out, p.surface1, &"─".repeat(view.width.saturating_sub(2).min(64)));
    } else if s.starts_with("- ") || s.starts_with("* ") || s.starts_with("+ ") {
        let rest = &s[2..];
        let body = if rest.starts_with("[x] ") || rest.starts_with("[X] ") {
            paint(out, p.green, "✓ ");
            &rest[4..]
        } else if let Some(body) = rest.strip_prefix("[ ] ") {
            paint(out, p.overlay1, "□ ");
            body
        } else {
            paint(out, p.accent, "• ");
            rest
        };
        inline(out, p, body, 0);
    } else {
        let n = s.bytes().take_while(u8::is_ascii_digit).count();
        if (1..=9).contains(&n) && (s[n..].starts_with(". ") || s[n..].starts_with(") ")) {
            paint(out, p.accent, &s[..n + 2]);
            inline(out, p, &s[n + 2..], 0);
        } else {
            inline(out, p, s, 0);
        }
    }
}

// Fit simple pipe tables to the pane. Look ahead at most 64 rows without
// consuming the source until we know the entire table can be displayed.
fn table<'a>(out: &mut String, view: &View, header: &'a str, lines: &mut std::str::Lines<'a>) -> bool {
    use unicode_width::UnicodeWidthStr;
    fn cells(line: &str) -> Option<impl Iterator<Item = &str>> {
        Some(line.trim().strip_prefix('|')?.strip_suffix('|')?.split('|').map(str::trim))
    }
    let mut look = lines.clone();
    let Some(head) = cells(header) else { return false };
    let Some(divider) = look.next().and_then(cells) else { return false };
    let count = head.count();
    if !(2..=12).contains(&count) { return false; }
    let mut align = [0; 12];
    let mut cols = 0;
    for segment in divider {
        let dashes = segment.trim_matches(':');
        if cols == count || dashes.len() < 3 || !dashes.bytes().all(|b| b == b'-') { return false; }
        if segment.ends_with(':') { align[cols] = if segment.starts_with(':') { 2 } else { 1 }; }
        cols += 1;
    }
    if cols != count { return false; }
    let mut widths = [0usize; 12];
    let mut rows = 0;
    for row in std::iter::once(header).chain(look.clone()) {
        let Some(fields) = cells(row) else { break };
        if rows >= 64 || row.len() > 1024 || row.contains("\\|") { return false; }
        let mut i = 0;
        for value in fields {
            if i == count { return false; }
            widths[i] = widths[i].max(value.width());
            i += 1;
        }
        if i != count { return false; }
        rows += 1;
    }
    if widths.iter().sum::<usize>() + 3 * (count - 1) >= view.width { return false; }
    let p = &view.palette;
    lines.next();
    for row in 0..rows {
        let line = if row == 0 { header } else { lines.next().unwrap_or_default() };
        if row == 0 { out.push_str("\x1b[1m"); }
        if let Some(fields) = cells(line) {
            for (i, value) in fields.enumerate() {
                if i > 0 { paint(out, p.surface1, " │ "); }
                let space = widths[i] - value.width();
                let left = match align[i] { 1 => space, 2 => space / 2, _ => 0 };
                out.extend(std::iter::repeat_n(' ', left));
                if row == 0 { paint(out, p.accent, value); } else { out.push_str(value); }
                out.extend(std::iter::repeat_n(' ', space - left));
            }
        }
        if row == 0 {
            out.push_str("\x1b[22m\n");
            color(out, p.surface1, false);
            for (i, width) in widths[..count].iter().enumerate() {
                if i > 0 { out.push_str("─┼─"); }
                out.extend(std::iter::repeat_n('─', *width));
            }
            out.push_str(RESET);
        }
        out.push('\n');
    }
    true
}

pub(super) fn render(view: &View, text: &str, out: &mut impl Write) -> io::Result<()> {
    let p = &view.palette;
    let mut buffer = String::new();
    let mut block = None;
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if block.is_none() && line.trim_start().starts_with('|') && table(&mut buffer, view, line, &mut lines) {
            out.write_all(buffer.as_bytes())?;
            buffer.clear();
            continue;
        }
        let marker = fence(line);
        if let Some((open, size, lang)) = block {
            if marker.is_some_and(|(m, count, rest)| m == open && count >= size && rest.is_empty()) {
                paint(&mut buffer, p.surface1, "╰────────");
                block = None;
            } else {
                syntax::line(&mut buffer, p, lang, line);
            }
        } else if let Some((m, n, info)) = marker {
            let name = info.split_whitespace().next().unwrap_or("code");
            let name = if name.len() <= 24 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_+.#".contains(&b)) {
                name
            } else { "code" };
            paint(&mut buffer, p.surface1, "╭─ ");
            paint(&mut buffer, p.mauve, name);
            block = Some((m, n, syntax::language(name)));
        } else {
            prose(&mut buffer, view, line);
        }
        buffer.push('\n');
        if buffer.len() >= 8192 {
            out.write_all(buffer.as_bytes())?;
            buffer.clear();
        }
    }
    if block.is_some() {
        paint(&mut buffer, p.surface1, "╰────────\n");
    }
    out.write_all(buffer.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draw(text: &str) -> String {
        let mut out = Vec::new();
        render(&View { palette: Palette::catppuccin(), width: 75 }, text, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn hurrdurr_table_does_not_consume_following_text() {
        let rendered = draw("| ID | Value |\n| --- | ---: |\n| 甲 | 1 |\nTail");
        assert!(rendered.contains('┼') && rendered.contains('甲'));
        assert!(rendered.ends_with("Tail\n"));
        assert!(draw("| a | b |\n| malformed |\nTail").contains("| malformed |"));
    }

    #[test]
    fn hurrdurr_markdown_handles_code_links_and_lists() {
        let out = draw("## Title\n**bold** and `a_b_c`\n- [x] ok\n> [docs](https://example.org)\n~~~rust\nlet s = \"**x**\";\n~~~\n*fin*");
        for token in ["Title", "\x1b[1mbold", "a_b_c", "✓", "│", "https://example.org", "rust", "**x**", "\x1b[3mfin"] {
            assert!(out.contains(token), "{token:?}");
        }
        assert!(!out.contains("##"));
        assert!(!out.contains("~~~"));
    }

    #[test]
    fn hurrdurr_markdown_preserves_literal_data_and_incomplete_blocks() {
        let out = draw("value_one_two C:\\repo\\a\n````unknown\n**literal** 🐈\n```\n    indented\n````\n# Heading");
        assert!(out.contains("value_one_two C:\\repo\\a"));
        assert!(out.contains("**literal** 🐈\n```\n    indented\n"));
        assert!(out.contains("Heading"));
        assert!(draw("```js\nlet café = 42;").contains("café"));
        assert!(draw(&"[".repeat(10_000)).contains(&"[".repeat(10_000)));
    }
}
