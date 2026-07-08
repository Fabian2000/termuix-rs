//! Real per-language syntax highlighting for markdown code blocks, via syntect.
//!
//! Grammars and the theme load once (lazily). Highlighting a block returns, per
//! line, a list of `(text, attribute-mask, fg)` spans; the caller draws them on
//! [`code_bg`] (the theme's background).

use std::sync::OnceLock;

use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, Theme, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

use crate::console::{Attribute, Color};

static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
static DARK_THEME: OnceLock<Theme> = OnceLock::new();
static LIGHT_THEME: OnceLock<Theme> = OnceLock::new();

fn syntaxes() -> &'static SyntaxSet {
    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn load_theme(name: &str) -> Theme {
    let mut themes = ThemeSet::load_defaults().themes;
    themes.remove(name).unwrap_or_default()
}

/// The syntect theme for the requested mode (loaded once).
fn theme(dark: bool) -> &'static Theme {
    if dark {
        DARK_THEME.get_or_init(|| load_theme("base16-ocean.dark"))
    } else {
        LIGHT_THEME.get_or_init(|| load_theme("InspiredGitHub"))
    }
}

/// Map a fence language token to one syntect recognises (aliases + fallback).
fn resolve_lang(lang: &str) -> &str {
    match lang {
        "csharp" | "c#" => "cs",
        "rust" => "rs",
        "python" => "py",
        "javascript" => "js",
        "typescript" => "ts",
        "shell" | "bash" | "zsh" => "sh",
        "yml" => "yaml",
        "c++" => "cpp",
        other => other,
    }
}

/// Highlight `code` as `lang`, returning per line a list of `(text, attrs, fg)`
/// spans. Unknown languages fall back to plain text.
pub(crate) fn highlight(code: &str, lang: &str, dark: bool) -> Vec<Vec<(String, u8, Color)>> {
    let syntaxes = syntaxes();
    let token = resolve_lang(lang);
    let syntax = syntaxes
        .find_syntax_by_token(token)
        .or_else(|| syntaxes.find_syntax_by_extension(token))
        .unwrap_or_else(|| syntaxes.find_syntax_plain_text());
    let mut highlighter = HighlightLines::new(syntax, theme(dark));

    let mut lines = Vec::new();
    for line in LinesWithEndings::from(code) {
        let mut spans = Vec::new();
        if let Ok(ranges) = highlighter.highlight_line(line, syntaxes) {
            for (style, text) in ranges {
                let text = text.trim_end_matches('\n');
                if text.is_empty() {
                    continue;
                }
                let mut attrs = 0;
                if style.font_style.contains(FontStyle::BOLD) {
                    attrs |= Attribute::Bold.bit();
                }
                if style.font_style.contains(FontStyle::UNDERLINE) {
                    attrs |= Attribute::Underline.bit();
                }
                let fg = Color::Rgb(style.foreground.r, style.foreground.g, style.foreground.b);
                spans.push((text.to_owned(), attrs, fg));
            }
        }
        lines.push(spans);
    }
    lines
}
