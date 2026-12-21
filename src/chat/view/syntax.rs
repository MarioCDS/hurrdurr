//! Single-pass highlighting. Unknown fences stay literal, and no highlighter
//! or grammar database is started with the dashboard.
use super::paint;
use crate::app::state::Palette;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Language { Plain, CLike, Hash, Json, Sql, Diff, Markup }

pub(super) fn language(name: &str) -> Language {
    match name.to_ascii_lowercase().as_str() {
        "rust" | "rs" | "js" | "jsx" | "javascript" | "ts" | "tsx" | "typescript"
        | "java" | "c" | "cpp" | "c++" | "cs" | "csharp" | "c#" | "go" | "golang"
        | "kotlin" | "swift" | "php" | "zig" | "css" => Language::CLike,
        "py" | "python" | "sh" | "shell" | "bash" | "zsh" | "ps1" | "powershell"
        | "pwsh" | "toml" | "yaml" | "yml" | "rb" | "ruby" => Language::Hash,
        "json" | "jsonc" => Language::Json,
        "html" | "xml" => Language::Markup,
        "sql" => Language::Sql,
        "diff" | "patch" => Language::Diff,
        _ => Language::Plain,
    }
}

fn keyword(s: &str) -> bool {
    matches!(s,
        "as" | "async" | "await" | "break" | "case" | "catch" | "class" | "const"
        | "continue" | "crate" | "def" | "default" | "do" | "elif" | "else" | "enum"
        | "except" | "export" | "extends" | "finally" | "fn" | "for" | "from"
        | "func" | "function" | "if" | "impl" | "import" | "in" | "interface" | "is"
        | "lambda" | "let" | "match" | "mod" | "mut" | "new" | "of" | "package"
        | "param" | "pass" | "private" | "pub" | "public" | "return" | "self" | "static"
        | "struct" | "switch" | "this" | "throw" | "trait" | "try" | "type" | "use"
        | "var" | "void" | "where" | "while" | "with" | "yield" | "then" | "fi" | "done"
    )
}

fn quoted(s: &str, delimiter: u8) -> usize {
    let b = s.as_bytes();
    let mut i = 1;
    while i < b.len() {
        if b[i] == delimiter { return i + 1; }
        i += if b[i] == b'\\' { 2 } else { 1 };
    }
    b.len()
}

pub(super) fn line(out: &mut String, p: &Palette, lang: Language, mut s: &str) {
    use Language::*;
    if lang == Plain || s.len() > 8192 {
        out.push_str(s);
        return;
    }
    if lang == Diff {
        match s.as_bytes().first() {
            Some(b'+') => paint(out, p.green, s),
            Some(b'-') => paint(out, p.red, s),
            Some(b'@') => paint(out, p.blue, s),
            _ => out.push_str(s),
        }
        return;
    }
    let mut previous = 0;
    while let Some(&first) = s.as_bytes().first() {
        if (lang == Hash && first == b'#')
            || (matches!(lang, CLike | Json) && s.starts_with("//"))
            || (lang == Sql && s.starts_with("--"))
            || (lang == Markup && s.starts_with("<!--"))
        {
            paint(out, p.overlay1, s);
            return;
        }
        let (n, ink) = if matches!(first, b'\'' | b'"' | b'`') {
            let n = quoted(s, first);
            let ink = if lang == Json && s[n..].trim_start().starts_with(':') { p.blue } else { p.green };
            (n, Some(ink))
        } else if first.is_ascii_digit() {
            let n = s.bytes().take_while(|c| c.is_ascii_alphanumeric() || matches!(*c, b'_' | b'.')).count();
            (n, Some(p.peach))
        } else if first.is_ascii_alphabetic() || matches!(first, b'_' | b'$') || !first.is_ascii() {
            let n = s.bytes().take_while(|c| c.is_ascii_alphanumeric() || matches!(*c, b'_' | b'$') || !c.is_ascii()).count();
            let word = &s[..n];
            let after = &s[n..];
            let ink = if matches!(word, "true" | "false" | "True" | "False" | "null" | "None" | "nil" | "undefined") {
                Some(p.peach)
            } else if (lang == Sql && ["select","from","as","where","and","or","join","on","by","group","order","insert","into","values","update","set","delete","create","table","limit"].iter().any(|k| word.eq_ignore_ascii_case(k)))
                || (lang == Markup && matches!(previous, b'<' | b'/')) || keyword(word)
            {
                Some(p.mauve)
            } else if after.starts_with('(') || after.starts_with("!(") {
                Some(p.blue)
            } else if first == b'$' || first.is_ascii_uppercase() || (lang == Hash && after.starts_with(':')) {
                Some(p.teal)
            } else { None };
            (n, ink)
        } else {
            (1, None)
        };
        if let Some(ink) = ink { paint(out, ink, &s[..n]); } else { out.push_str(&s[..n]); }
        previous = s.as_bytes()[n - 1];
        s = &s[n..];
    }
}

#[test]
fn hurrdurr_highlighting_round_trips_source() {
    let p = Palette::catppuccin();
    let ansi = regex::Regex::new(r"\x1b\[[0-9;]*m").unwrap();
    for (name, src) in [
        ("RS", "    let café = \"🦀 // hi\"; // ok"),
        ("python", "def add(a): return a + 1 # 世界"),
        ("ts", "const total = a * 42;"),
        ("powershell", "$name = 'a'"),
        ("diff", "+added"),
        ("json", r#"{"test":true,"k":12}"#),
        ("SQL", "SELECT id FROM items"),
        ("sh", "echo \"$HOME\""),
    ] {
        let mut out = String::new();
        line(&mut out, &p, language(name), src);
        assert!(out.contains("\x1b["));
        assert_eq!(ansi.replace_all(&out, ""), src);
    }
}
