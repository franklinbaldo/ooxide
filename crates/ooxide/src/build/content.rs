//! Generated content: `content` values and CSS counters.

use crate::cascade::Styled;
use crate::computed::ComputedStyle;
use crate::values::{split_top_level, unquote};
use std::collections::HashMap;

/// CSS counters, scoped like the spec says: a `counter-reset` creates a counter for the
/// element, its following siblings and their descendants.
#[derive(Default)]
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

    fn value(&self, name: &str) -> i32 {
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

/// The text of a `content` value for `::before` or `::after`.
pub fn generated_text(
    content: &str,
    owner: &Styled,
    counters: &Counters,
    quote_depth: &mut usize,
    language: Option<&str>,
) -> String {
    let mut out = String::new();
    for item in split_top_level(content) {
        if item.starts_with('"') || item.starts_with('\'') {
            out.push_str(&unquote(item));
        } else if let Some(arguments) = function(item, "counter") {
            let parts: Vec<&str> = arguments.split(',').map(str::trim).collect();
            let value = counters.value(parts[0]);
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
            let values: Vec<String> = counters
                .values(parts[0])
                .into_iter()
                .map(|value| format_counter(value, style))
                .collect();
            out.push_str(&values.join(&separator));
        } else if let Some(name) = function(item, "attr") {
            let name = name.split_whitespace().next().unwrap_or_default();
            let _ = (name, owner);
        } else {
            let french = language.is_some_and(|language| language.starts_with("fr"));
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
    out
}

/// `attr()` needs the element: resolved by the builder through this hook.
pub fn attributes(content: &str, element: scraper::ElementRef<'_>) -> String {
    let mut out = content.to_string();
    for item in split_top_level(content) {
        if let Some(name) = function(item, "attr") {
            let name = name.split_whitespace().next().unwrap_or_default();
            let value = element.value().attr(name).unwrap_or_default();
            out = out.replacen(
                item,
                &format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\"")),
                1,
            );
        }
    }
    out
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
