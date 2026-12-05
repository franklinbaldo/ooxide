//! Generated content: `content` values and CSS counters.

use crate::computed::ComputedStyle;
use crate::diagnostics::Diagnostics;
use crate::model::{Leader, Reference, ReferenceKind, TargetText};
use crate::values::{split_top_level, unquote};
use scraper::ElementRef;
use std::collections::HashMap;

/// CSS counters, scoped like the spec says: a `counter-reset` creates a counter for the
/// element, its following siblings and their descendants.
#[derive(Default, Clone)]
pub struct Counters {
    /// Counter instances by name: (depth of the parent of the element that created it, value).
    instances: HashMap<String, Vec<(usize, i32)>>,
    depth: usize,
}

impl Counters {
    /// Applies an element's `counter-reset`, `counter-increment` and `counter-set`.
    pub fn enter(&mut self, style: &ComputedStyle) {
        self.depth += 1;
        let scope = self.depth - 1;
        if let Some(reset) = &style.counter_reset {
            for (name, value) in pairs(reset, 0) {
                let stack = self.instances.entry(name).or_default();
                match stack.last_mut() {
                    Some(last) if last.0 == scope => last.1 = value,
                    _ => stack.push((scope, value)),
                }
            }
        }
        if let Some(increment) = &style.counter_increment {
            for (name, value) in pairs(increment, 1) {
                let stack = self.instances.entry(name).or_default();
                match stack.last_mut() {
                    Some(last) => last.1 += value,
                    None => stack.push((0, value)),
                }
            }
        }
        if let Some(set) = &style.counter_set {
            for (name, value) in pairs(set, 0) {
                let stack = self.instances.entry(name).or_default();
                match stack.last_mut() {
                    Some(last) => last.1 = value,
                    None => stack.push((0, value)),
                }
            }
        }
    }

    /// Leaves an element: counters its children created go out of scope.
    pub fn leave(&mut self) {
        let depth = self.depth;
        for stack in self.instances.values_mut() {
            while stack.last().is_some_and(|(scope, _)| *scope >= depth) {
                stack.pop();
            }
        }
        self.depth -= 1;
    }

    pub fn value(&self, name: &str) -> i32 {
        self.instances
            .get(name)
            .and_then(|stack| stack.last())
            .map(|(_, value)| *value)
            .unwrap_or(0)
    }

    fn values(&self, name: &str) -> Vec<i32> {
        self.instances
            .get(name)
            .map(|stack| stack.iter().map(|(_, value)| *value).collect())
            .unwrap_or_default()
    }
}

fn pairs(text: &str, default: i32) -> Vec<(String, i32)> {
    let words = split_top_level(text);
    let mut out = Vec::new();
    let mut index = 0;
    while index < words.len() {
        let name = words[index].to_string();
        index += 1;
        let value = words.get(index).and_then(|word| word.parse::<i32>().ok());
        if value.is_some() {
            index += 1;
        }
        if name != "none" {
            out.push((name, value.unwrap_or(default)));
        }
    }
    out
}

/// One piece of a `content` value for `::before` or `::after`.
#[derive(Debug, PartialEq)]
pub enum Piece {
    Text(String),
    /// `leader()`: a tab to the right edge.
    Leader(Leader),
    /// `target-counter()` or `target-text()`.
    Reference(Reference),
}

/// What evaluating a `content` value needs to know about the document.
pub struct Scope<'a> {
    /// The element the pseudo-element belongs to, for `attr()`.
    pub element: ElementRef<'a>,
    pub counters: &'a Counters,
    pub quote_depth: &'a mut usize,
    pub language: Option<&'a str>,
    pub diagnostics: &'a mut Diagnostics,
}

/// The pieces of a `content` value, adjacent text merged.
pub fn generated(content: &str, scope: &mut Scope<'_>) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut out = String::new();
    for item in split_top_level(content) {
        let special = if let Some(arguments) = function(item, "leader") {
            Some(Piece::Leader(leader(arguments, scope.diagnostics)))
        } else if let Some(arguments) = function(item, "target-counter") {
            reference_counter(arguments, scope.element).map(Piece::Reference)
        } else {
            function(item, "target-text")
                .map(|arguments| Piece::Reference(reference_text(arguments, scope.element)))
        };
        if let Some(special) = special {
            if !out.is_empty() {
                pieces.push(Piece::Text(std::mem::take(&mut out)));
            }
            pieces.push(special);
        } else if item.starts_with('"') || item.starts_with('\'') {
            out.push_str(&unquote(item));
        } else if let Some(arguments) = function(item, "counter") {
            let parts: Vec<&str> = arguments.split(',').map(str::trim).collect();
            let value = scope.counters.value(parts[0]);
            out.push_str(&format_counter(
                value,
                parts.get(1).copied().unwrap_or("decimal"),
            ));
        } else if let Some(arguments) = function(item, "counters") {
            let parts: Vec<&str> = split_commas_quoted(arguments);
            let separator = parts
                .get(1)
                .map(|separator| unquote(separator))
                .unwrap_or_default();
            let style = parts.get(2).copied().unwrap_or("decimal");
            let values: Vec<String> = scope
                .counters
                .values(parts[0])
                .into_iter()
                .map(|value| format_counter(value, style))
                .collect();
            out.push_str(&values.join(&separator));
        } else if function(item, "attr").is_some() {
            out.push_str(&string_value(item, scope.element));
        } else {
            let french = scope
                .language
                .is_some_and(|language| language.starts_with("fr"));
            let quote_depth = &mut *scope.quote_depth;
            match item {
                "open-quote" => {
                    out.push_str(if (*quote_depth).is_multiple_of(2) {
                        if french { "« " } else { "“" }
                    } else if french {
                        "“"
                    } else {
                        "‘"
                    });
                    *quote_depth += 1;
                }
                "close-quote" => {
                    *quote_depth = quote_depth.saturating_sub(1);
                    out.push_str(if (*quote_depth).is_multiple_of(2) {
                        if french { " »" } else { "”" }
                    } else if french {
                        "”"
                    } else {
                        "’"
                    });
                }
                "no-open-quote" => *quote_depth += 1,
                "no-close-quote" => *quote_depth = quote_depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    if !out.is_empty() {
        pieces.push(Piece::Text(out));
    }
    pieces
}

/// The text of generated pieces, without leaders and cross-references.
pub fn text(pieces: Vec<Piece>) -> String {
    pieces
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Text(text) => Some(text),
            _ => None,
        })
        .collect()
}

/// The first letter of a text, with the punctuation before it.
pub fn first_letter(text: &str) -> &str {
    let end = text
        .char_indices()
        .find(|(_, character)| character.is_alphanumeric())
        .map_or(0, |(index, letter)| index + letter.len_utf8());
    &text[..end]
}

/// A string, `url()` or `attr()` value.
pub fn string_value(item: &str, element: ElementRef<'_>) -> String {
    if let Some(arguments) = function(item, "attr") {
        let name = arguments.split([' ', ',']).next().unwrap_or_default();
        element.value().attr(name).unwrap_or_default().to_string()
    } else if let Some(url) = function(item, "url") {
        unquote(url)
    } else {
        unquote(item)
    }
}

/// The id of a `#fragment`, or nothing.
fn fragment(item: &str, element: ElementRef<'_>) -> String {
    string_value(item, element)
        .strip_prefix('#')
        .unwrap_or_default()
        .to_string()
}

fn reference_counter(arguments: &str, element: ElementRef<'_>) -> Option<Reference> {
    let parts = split_commas_quoted(arguments);
    let name = parts.get(1)?.trim();
    let kind = if name == "page" {
        ReferenceKind::Page
    } else {
        ReferenceKind::Counter {
            name: name.to_string(),
            style: parts
                .get(2)
                .map_or("decimal", |style| style.trim())
                .to_string(),
        }
    };
    Some(Reference {
        target: fragment(parts[0].trim(), element),
        kind,
    })
}

fn reference_text(arguments: &str, element: ElementRef<'_>) -> Reference {
    let parts = split_commas_quoted(arguments);
    let part = match parts.get(1).map(|part| part.trim()) {
        Some("before" | "content(before)") => TargetText::Before,
        Some("after" | "content(after)") => TargetText::After,
        Some("first-letter" | "content(first-letter)") => TargetText::FirstLetter,
        _ => TargetText::Content,
    };
    Reference {
        target: fragment(parts.first().map_or("", |part| part.trim()), element),
        kind: ReferenceKind::Text(part),
    }
}

fn leader(arguments: &str, diagnostics: &mut Diagnostics) -> Leader {
    match arguments {
        "dotted" => Leader::Dot,
        "solid" => Leader::Underscore,
        "space" => Leader::None,
        string => match unquote(string).as_str() {
            "." => Leader::Dot,
            "_" => Leader::Underscore,
            text if text.trim().is_empty() => Leader::None,
            _ => {
                diagnostics.info(
                    "content.leader",
                    "Word leaders are dots, lines or space: other strings become dots",
                );
                Leader::Dot
            }
        },
    }
}

fn function<'t>(item: &'t str, name: &str) -> Option<&'t str> {
    item.strip_prefix(name)?
        .strip_prefix('(')?
        .strip_suffix(')')
        .map(str::trim)
}

fn split_commas_quoted(text: &str) -> Vec<&str> {
    crate::values::split_commas(text)
}

pub fn format_counter(value: i32, style: &str) -> String {
    match style.trim() {
        "none" => String::new(),
        "lower-alpha" | "lower-latin" => alphabetic(value, b'a'),
        "upper-alpha" | "upper-latin" => alphabetic(value, b'A'),
        "lower-roman" => roman(value).to_lowercase(),
        "upper-roman" => roman(value),
        "decimal-leading-zero" => format!("{value:02}"),
        "disc" => "•".into(),
        "circle" => "○".into(),
        "square" => "▪".into(),
        _ => value.to_string(),
    }
}

fn alphabetic(value: i32, base: u8) -> String {
    if value <= 0 {
        return value.to_string();
    }
    let mut value = value as u32;
    let mut out = Vec::new();
    while value > 0 {
        value -= 1;
        out.push(base + (value % 26) as u8);
        value /= 26;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

fn roman(value: i32) -> String {
    if !(1..4000).contains(&value) {
        return value.to_string();
    }
    let mut value = value;
    let mut out = String::new();
    for (amount, symbol) in [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while value >= amount {
            out.push_str(symbol);
            value -= amount;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_format_and_scope() {
        assert_eq!(format_counter(28, "lower-alpha"), "ab");
        assert_eq!(format_counter(14, "upper-roman"), "XIV");
        let mut counters = Counters::default();
        let wrapper = ComputedStyle::initial();
        counters.enter(&wrapper);
        let mut style = ComputedStyle::initial();
        style.counter_reset = Some("section".into());
        counters.enter(&style);
        let mut item = ComputedStyle::initial();
        item.counter_increment = Some("section".into());
        counters.enter(&item);
        counters.leave();
        counters.enter(&item);
        assert_eq!(counters.value("section"), 2);
        counters.leave();
        counters.leave();
        // Still in scope for the following siblings of the element that reset it…
        assert_eq!(counters.value("section"), 2);
        counters.leave();
        // …and gone with their parent.
        assert_eq!(counters.value("section"), 0);
    }
}
