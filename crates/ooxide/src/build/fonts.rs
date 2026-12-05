//! Font families as Word knows them.

use crate::model::EastAsia;
use std::sync::Arc;

/// Fonts every Word installation has, on Windows and on macOS.
const OFFICE_FONTS: &[&str] = &[
    "Aptos",
    "Arial",
    "Arial Black",
    "Arial Narrow",
    "Book Antiqua",
    "Bookman Old Style",
    "Calibri",
    "Cambria",
    "Candara",
    "Century Gothic",
    "Comic Sans MS",
    "Consolas",
    "Constantia",
    "Corbel",
    "Courier New",
    "Franklin Gothic Medium",
    "Garamond",
    "Georgia",
    "Gill Sans MT",
    "Impact",
    "Lucida Console",
    "Lucida Sans Unicode",
    "Palatino Linotype",
    "Rockwell",
    "Segoe UI",
    "Tahoma",
    "Times New Roman",
    "Trebuchet MS",
    "Verdana",
];

/// The Word font for a CSS font stack. CSS falls back along the stack on the reader's machine;
/// Word only takes one name, and substitutes whatever it likes for a font it lacks. So the
/// stack is read for the first font Word surely has: generic families and Apple or web names
/// map to their Office equivalents, and a font Office does not ship is kept only when nothing
/// portable follows it.
pub fn resolve(families: &[Arc<str>]) -> Arc<str> {
    let mut unknown: Option<&Arc<str>> = None;
    for family in families {
        let lower = family.to_ascii_lowercase();
        let mapped = match lower.as_str() {
            "sans-serif" | "ui-sans-serif" | "system-ui" | "-apple-system"
            | "blinkmacsystemfont" | "helvetica" | "helvetica neue" | "arimo"
            | "liberation sans" | "ui-rounded" | "math" | "fangsong" => Some("Arial"),
            "serif" | "ui-serif" | "times" | "tinos" | "liberation serif" => {
                Some("Times New Roman")
            }
            "monospace" | "ui-monospace" | "sfmono-regular" | "menlo" | "monaco" | "courier"
            | "cousine" | "liberation mono" => Some("Courier New"),
            "carlito" => Some("Calibri"),
            "caladea" => Some("Cambria"),
            "palatino" => Some("Palatino Linotype"),
            "segoe ui variable" => Some("Segoe UI"),
            "cursive" => Some("Comic Sans MS"),
            "fantasy" => Some("Impact"),
            _ => OFFICE_FONTS
                .iter()
                .find(|font| font.eq_ignore_ascii_case(&lower))
                .copied(),
        };
        if let Some(mapped) = mapped {
            return Arc::from(mapped);
        }
        if lower.contains("emoji") || lower == "segoe ui symbol" || lower.is_empty() {
            continue;
        }
        unknown.get_or_insert(family);
    }
    unknown
        .cloned()
        .unwrap_or_else(|| Arc::from("Times New Roman"))
}

/// The script of the East Asian characters of `text`: kana mean Japanese, hangul Korean, and
/// ideographs alone are taken as Chinese.
pub fn east_asian_script(text: &str) -> Option<EastAsia> {
    let mut ideographs = false;
    for character in text.chars() {
        match character {
            '\u{3040}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}' | '\u{ff66}'..='\u{ff9f}' => {
                return Some(EastAsia::Japanese);
            }
            '\u{1100}'..='\u{11ff}' | '\u{ac00}'..='\u{d7af}' => return Some(EastAsia::Korean),
            '\u{3000}'..='\u{303f}'
            | '\u{3400}'..='\u{4dbf}'
            | '\u{4e00}'..='\u{9fff}'
            | '\u{f900}'..='\u{faff}'
            | '\u{ff00}'..='\u{ff65}' => ideographs = true,
            _ => {}
        }
    }
    ideographs.then_some(EastAsia::Chinese)
}

/// A font's natural line height (ascent + descent + line gap) over its size: what Word's
/// "single" line spacing is for that font, and CSS `line-height: normal` about too.
pub fn line_height_ratio(font: &str) -> f32 {
    match font.to_ascii_lowercase().as_str() {
        "arial" | "helvetica" | "helvetica neue" | "liberation sans" | "arimo" => 1.149,
        "times new roman" | "times" | "liberation serif" | "tinos" => 1.149,
        "courier new" | "courier" | "liberation mono" | "cousine" => 1.133,
        "calibri" | "carlito" => 1.221,
        "cambria" | "caladea" => 1.172,
        "aptos" => 1.2,
        "verdana" => 1.215,
        "tahoma" => 1.207,
        "georgia" => 1.136,
        "trebuchet ms" => 1.162,
        "segoe ui" => 1.33,
        "roboto" => 1.172,
        "open sans" => 1.362,
        "lato" => 1.2,
        "inter" => 1.21,
        "garamond" | "eb garamond" => 1.12,
        _ => 1.15,
    }
}

/// Average advance of a character, in em: a coarse measure for table column widths.
pub fn average_advance(font: &str) -> f32 {
    match font.to_ascii_lowercase().as_str() {
        "courier new" | "courier" | "liberation mono" | "cousine" => 0.6,
        "times new roman" | "times" | "georgia" | "garamond" | "cambria" => 0.45,
        "verdana" | "tahoma" | "segoe ui" | "open sans" => 0.55,
        _ => 0.5,
    }
}

/// Approximate advance of `text` in em, from character classes of a proportional sans-serif
/// (a monospace font is 0.6 em per character). Good enough to size table columns.
pub fn text_width_em(text: &str, font: &str, bold: bool, caps: bool) -> f32 {
    let lower = font.to_ascii_lowercase();
    if lower.contains("mono") || lower.contains("courier") {
        return text.chars().count() as f32 * 0.6;
    }
    let serif = matches!(
        lower.as_str(),
        "times new roman" | "times" | "georgia" | "garamond" | "cambria" | "tinos"
    );
    let mut width = 0.0;
    for character in text.chars() {
        let character = if caps {
            character.to_uppercase().next().unwrap_or(character)
        } else {
            character
        };
        width += match character {
            ' ' | '\u{a0}' => 0.278,
            'i' | 'j' | 'l' | '.' | ',' | ':' | ';' | '\'' | '’' | '!' | '|' => 0.24,
            'f' | 't' | 'r' | 'I' | '(' | ')' | '-' | '/' => 0.33,
            'm' | 'w' => 0.8,
            'M' | 'W' => 0.88,
            '0'..='9' => 0.556,
            _ if character.is_uppercase() => 0.68,
            _ if character.is_lowercase() => 0.52,
            _ => 0.6,
        };
    }
    let width = if serif { width * 0.92 } else { width };
    if bold { width * 1.06 } else { width }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word_font(stack: &[&str]) -> String {
        let families: Vec<Arc<str>> = stack.iter().map(|family| Arc::from(*family)).collect();
        resolve(&families).to_string()
    }

    #[test]
    fn the_first_font_word_surely_has_wins() {
        assert_eq!(word_font(&["Helvetica", "Arial", "sans-serif"]), "Arial");
        assert_eq!(word_font(&["Inter", "Georgia", "serif"]), "Georgia");
        assert_eq!(word_font(&["\"Noto Color Emoji\"", "Verdana"]), "Verdana");
        assert_eq!(word_font(&["ui-sans-serif", "system-ui"]), "Arial");
        assert_eq!(word_font(&["Menlo", "monospace"]), "Courier New");
        assert_eq!(word_font(&["calibri"]), "Calibri");
    }

    #[test]
    fn a_font_office_lacks_is_kept_when_nothing_portable_follows() {
        assert_eq!(word_font(&["Brand Sans", "Other Font"]), "Brand Sans");
        assert_eq!(word_font(&[]), "Times New Roman");
    }
}
