//! Escaping for text and attribute values.

/// Appends `text` to `out` with the five XML special characters escaped.
pub fn push_escaped(out: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // Characters XML 1.0 does not allow are dropped rather than producing a broken part.
            '\u{0}'..='\u{8}'
            | '\u{b}'
            | '\u{c}'
            | '\u{e}'..='\u{1f}'
            | '\u{fffe}'
            | '\u{ffff}' => {}
            _ => out.push(character),
        }
    }
}

/// A Word bookmark name for an HTML id: letters, digits and underscores, at most 40
/// characters, starting with a letter.
pub fn bookmark_name(id: &str) -> String {
    let mut name: String = id
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    if !name.starts_with(|character: char| character.is_alphabetic()) {
        name.insert(0, 'b');
    }
    name.chars().take(40).collect()
}
