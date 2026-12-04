//! CSS value parsing into the few value types the document model needs.

use lightningcss::traits::Parse;
use lightningcss::values::calc::{Calc, MathFunction};
use lightningcss::values::color::CssColor;
use lightningcss::values::length::{LengthPercentage, LengthValue};
use lightningcss::values::percentage::DimensionPercentage;

/// An sRGB color with straight alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

impl Rgba {
    pub const TRANSPARENT: Rgba = Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 0.0,
    };
    pub const BLACK: Rgba = Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 1.0,
    };
    pub const WHITE: Rgba = Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 1.0,
    };

    pub fn is_transparent(self) -> bool {
        self.a <= 0.001
    }

    pub fn is_opaque(self) -> bool {
        self.a >= 0.999
    }

    /// This color composited over an opaque `background`: Word has no alpha for text,
    /// shading or borders, so translucent colors are blended where they are painted.
    pub fn over(self, background: Rgba) -> Rgba {
        if self.is_opaque() {
            return self;
        }
        let blend = |top: u8, bottom: u8| -> u8 {
            (top as f32 * self.a + bottom as f32 * (1.0 - self.a))
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Rgba {
            r: blend(self.r, background.r),
            g: blend(self.g, background.g),
            b: blend(self.b, background.b),
            a: 1.0,
        }
    }

    pub fn with_alpha(self, factor: f32) -> Rgba {
        Rgba {
            a: self.a * factor,
            ..self
        }
    }

    pub fn hex(self) -> String {
        format!("{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

/// A color as specified: `currentColor` is resolved against the element's `color`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Color {
    Current,
    Rgba(Rgba),
}

pub fn color(text: &str) -> Option<Color> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("currentcolor") {
        return Some(Color::Current);
    }
    let parsed = CssColor::parse_string(text).ok()?;
    match parsed {
        CssColor::CurrentColor => Some(Color::Current),
        CssColor::LightDark(light, _) => match *light {
            CssColor::CurrentColor => Some(Color::Current),
            light => rgba_of(&light).map(Color::Rgba),
        },
        other => rgba_of(&other).map(Color::Rgba),
    }
}

fn rgba_of(color: &CssColor) -> Option<Rgba> {
    match color.to_rgb().ok()? {
        CssColor::RGBA(rgba) => Some(Rgba {
            r: rgba.red,
            g: rgba.green,
            b: rgba.blue,
            // lightningcss stores alpha on 8 bits: back to the percent the source most likely wrote.
            a: (rgba.alpha as f32 / 2.55).round() / 100.0,
        }),
        _ => None,
    }
}

/// What relative lengths resolve against.
#[derive(Debug, Clone, Copy)]
pub struct LengthContext {
    /// The font size `em` refers to, in px.
    pub font_size: f32,
    pub root_font_size: f32,
    /// The page content box, for `vw`/`vh`.
    pub viewport: (f32, f32),
}

/// `px + pct% of a basis`: every `calc()` of lengths and percentages is linear, so it is kept
/// in this form until the basis (usually the containing block width) is known.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LengthPct {
    pub px: f32,
    pub pct: f32,
}

impl LengthPct {
    pub const ZERO: LengthPct = LengthPct { px: 0.0, pct: 0.0 };

    pub fn px(px: f32) -> LengthPct {
        LengthPct { px, pct: 0.0 }
    }

    pub fn resolve(self, basis: f32) -> f32 {
        self.px + self.pct / 100.0 * basis
    }

    pub fn is_zero(self) -> bool {
        self.px.abs() < 0.001 && self.pct.abs() < 0.001
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum LengthPctAuto {
    #[default]
    Auto,
    Length(LengthPct),
}

impl LengthPctAuto {
    #[cfg(test)]
    pub fn resolve(self, basis: f32) -> Option<f32> {
        match self {
            LengthPctAuto::Auto => None,
            LengthPctAuto::Length(length) => Some(length.resolve(basis)),
        }
    }
}

pub fn length_pct(text: &str, context: &LengthContext) -> Option<LengthPct> {
    let text = text.trim();
    if text == "0" {
        return Some(LengthPct::ZERO);
    }
    let parsed = LengthPercentage::parse_string(text).ok()?;
    match evaluate(&parsed, context)? {
        Value::Length(length) => Some(length),
        Value::Number(0.0) => Some(LengthPct::ZERO),
        Value::Number(_) => None,
    }
}

pub fn length_pct_auto(text: &str, context: &LengthContext) -> Option<LengthPctAuto> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("auto") {
        return Some(LengthPctAuto::Auto);
    }
    // Sizing keywords: content-based sizes behave like `auto` in a flow that Word lays out.
    if matches!(
        text,
        "fit-content" | "max-content" | "min-content" | "stretch" | "-webkit-fill-available"
    ) || text.starts_with("fit-content(")
    {
        return Some(LengthPctAuto::Auto);
    }
    length_pct(text, context).map(LengthPctAuto::Length)
}

/// A length without percentages, in px.
pub fn length(text: &str, context: &LengthContext) -> Option<f32> {
    let length = length_pct(text, context)?;
    (length.pct == 0.0).then_some(length.px)
}

#[derive(Debug, Clone, Copy)]
enum Value {
    Number(f32),
    Length(LengthPct),
}

fn evaluate(value: &DimensionPercentage<LengthValue>, context: &LengthContext) -> Option<Value> {
    match value {
        DimensionPercentage::Dimension(length) => {
            Some(Value::Length(LengthPct::px(unit_px(length, context)?)))
        }
        DimensionPercentage::Percentage(percentage) => Some(Value::Length(LengthPct {
            px: 0.0,
            pct: percentage.0 * 100.0,
        })),
        DimensionPercentage::Calc(calc) => evaluate_calc(calc, context),
    }
}

fn evaluate_calc(
    calc: &Calc<DimensionPercentage<LengthValue>>,
    context: &LengthContext,
) -> Option<Value> {
    match calc {
        Calc::Value(value) => evaluate(value, context),
        Calc::Number(number) => Some(Value::Number(*number)),
        Calc::Sum(left, right) => add(
            evaluate_calc(left, context)?,
            evaluate_calc(right, context)?,
        ),
        Calc::Product(factor, inner) => Some(scale(evaluate_calc(inner, context)?, *factor)),
        Calc::Function(function) => evaluate_function(function, context),
    }
}

fn evaluate_function(
    function: &MathFunction<DimensionPercentage<LengthValue>>,
    context: &LengthContext,
) -> Option<Value> {
    // Comparisons between lengths and percentages need the basis; the page content width is
    // the usual containing block, so it stands in for it.
    let magnitude = |value: Value| match value {
        Value::Number(number) => number,
        Value::Length(length) => length.resolve(context.viewport.0),
    };

    match function {
        MathFunction::Calc(inner) => evaluate_calc(inner, context),
        MathFunction::Min(values) | MathFunction::Max(values) => {
            let is_min = matches!(function, MathFunction::Min(_));
            let mut best: Option<Value> = None;
            for value in values {
                let value = evaluate_calc(value, context)?;
                best = match best {
                    None => Some(value),
                    Some(current) => {
                        let replace = if is_min {
                            magnitude(value) < magnitude(current)
                        } else {
                            magnitude(value) > magnitude(current)
                        };
                        Some(if replace { value } else { current })
                    }
                };
            }
            best
        }
        MathFunction::Clamp(min, value, max) => {
            let (min, value, max) = (
                evaluate_calc(min, context)?,
                evaluate_calc(value, context)?,
                evaluate_calc(max, context)?,
            );
            if magnitude(value) < magnitude(min) {
                Some(min)
            } else if magnitude(value) > magnitude(max) {
                Some(max)
            } else {
                Some(value)
            }
        }
        MathFunction::Abs(inner) => match evaluate_calc(inner, context)? {
            Value::Number(number) => Some(Value::Number(number.abs())),
            value => Some(if magnitude(value) < 0.0 {
                scale(value, -1.0)
            } else {
                value
            }),
        },
        _ => None,
    }
}

fn add(left: Value, right: Value) -> Option<Value> {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => Some(Value::Number(a + b)),
        (Value::Length(a), Value::Length(b)) => Some(Value::Length(LengthPct {
            px: a.px + b.px,
            pct: a.pct + b.pct,
        })),
        _ => None,
    }
}

fn scale(value: Value, factor: f32) -> Value {
    match value {
        Value::Number(number) => Value::Number(number * factor),
        Value::Length(length) => Value::Length(LengthPct {
            px: length.px * factor,
            pct: length.pct * factor,
        }),
    }
}

fn unit_px(length: &LengthValue, context: &LengthContext) -> Option<f32> {
    let px = match length {
        LengthValue::Px(value) => *value,
        LengthValue::Em(value) => value * context.font_size,
        LengthValue::Rem(value) => value * context.root_font_size,
        LengthValue::Ex(value) | LengthValue::Ch(value) | LengthValue::Cap(value) => {
            value * context.font_size * 0.5
        }
        LengthValue::Rex(value) | LengthValue::Rch(value) | LengthValue::Rcap(value) => {
            value * context.root_font_size * 0.5
        }
        LengthValue::Ic(value) | LengthValue::Lh(value) => value * context.font_size,
        LengthValue::Ric(value) | LengthValue::Rlh(value) => value * context.root_font_size,
        LengthValue::Vw(value)
        | LengthValue::Lvw(value)
        | LengthValue::Svw(value)
        | LengthValue::Dvw(value)
        | LengthValue::Vi(value)
        | LengthValue::Cqw(value)
        | LengthValue::Cqi(value) => value * context.viewport.0 / 100.0,
        LengthValue::Vh(value)
        | LengthValue::Lvh(value)
        | LengthValue::Svh(value)
        | LengthValue::Dvh(value)
        | LengthValue::Vb(value)
        | LengthValue::Cqh(value)
        | LengthValue::Cqb(value) => value * context.viewport.1 / 100.0,
        LengthValue::Vmin(value) => value * context.viewport.0.min(context.viewport.1) / 100.0,
        LengthValue::Vmax(value) => value * context.viewport.0.max(context.viewport.1) / 100.0,
        other => other.to_px()?,
    };
    px.is_finite().then_some(px)
}

/// A unitless number (`line-height: 1.5`, `flex-grow: 2`).
/// A number, `calc()` included: Tailwind writes line heights as `calc(1.25 / .875)`.
pub fn number(text: &str) -> Option<f32> {
    let text = text.trim();
    let value: f32 = match text.parse() {
        Ok(value) => value,
        Err(_) => <f32 as Parse>::parse_string(text).ok()?,
    };
    value.is_finite().then_some(value)
}

/// Splits a value on top-level white space, keeping function arguments together.
pub fn split_top_level(text: &str) -> Vec<&str> {
    split_on(text, |character| character.is_whitespace())
}

/// Splits a value on top-level commas.
pub fn split_commas(text: &str) -> Vec<&str> {
    split_on(text, |character| character == ',')
}

fn split_on(text: &str, separator: impl Fn(char) -> bool) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0usize;

    for (index, character) in text.char_indices() {
        match quote {
            Some(open) if character == open => quote = None,
            Some(_) => {}
            None => match character {
                '"' | '\'' => quote = Some(character),
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ if depth == 0 && separator(character) => {
                    let part = text[start..index].trim();
                    if !part.is_empty() {
                        parts.push(part);
                    }
                    start = index + character.len_utf8();
                }
                _ => {}
            },
        }
    }

    let part = text[start..].trim();
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

/// Removes the quotes of a CSS string and resolves its escapes.
pub fn unquote(text: &str) -> String {
    let text = text.trim();
    let inner = if text.len() >= 2
        && ((text.starts_with('"') && text.ends_with('"'))
            || (text.starts_with('\'') && text.ends_with('\'')))
    {
        &text[1..text.len() - 1]
    } else {
        text
    };

    let mut out = String::with_capacity(inner.len());
    let mut characters = inner.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        let mut hex = String::new();
        while hex.len() < 6
            && characters
                .peek()
                .is_some_and(|next| next.is_ascii_hexdigit())
        {
            hex.push(characters.next().unwrap_or('0'));
        }
        if hex.is_empty() {
            match characters.next() {
                Some('\n') | None => {}
                Some(escaped) => out.push(escaped),
            }
        } else {
            if characters.peek() == Some(&' ') {
                characters.next();
            }
            let code = u32::from_str_radix(&hex, 16).unwrap_or(0xFFFD);
            out.push(
                char::from_u32(code)
                    .filter(|&c| c != '\0')
                    .unwrap_or('\u{FFFD}'),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTEXT: LengthContext = LengthContext {
        font_size: 20.0,
        root_font_size: 16.0,
        viewport: (800.0, 1000.0),
    };

    #[test]
    fn lengths_resolve_units_and_keep_calc_linear() {
        assert_eq!(length_pct("2em", &CONTEXT), Some(LengthPct::px(40.0)));
        assert_eq!(length_pct("1.5rem", &CONTEXT), Some(LengthPct::px(24.0)));
        assert_eq!(length_pct("12pt", &CONTEXT), Some(LengthPct::px(16.0)));
        assert_eq!(
            length_pct("calc(100% - 2rem)", &CONTEXT),
            Some(LengthPct {
                px: -32.0,
                pct: 100.0
            })
        );
        assert_eq!(
            length_pct("calc(0.25rem * 4)", &CONTEXT),
            Some(LengthPct::px(16.0))
        );
        assert_eq!(length_pct("10vw", &CONTEXT), Some(LengthPct::px(80.0)));
        assert_eq!(
            length_pct("max(10px, 2em)", &CONTEXT),
            Some(LengthPct::px(40.0))
        );
        assert_eq!(length_pct_auto("auto", &CONTEXT), Some(LengthPctAuto::Auto));
        assert_eq!(length_pct("red", &CONTEXT), None);
    }

    #[test]
    fn modern_colors_become_srgb_and_blend_over_their_background() {
        assert_eq!(
            color("#c2410c"),
            Some(Color::Rgba(Rgba {
                r: 0xc2,
                g: 0x41,
                b: 0x0c,
                a: 1.0
            }))
        );
        let Some(Color::Rgba(orange)) = color("oklch(70.5% 0.213 47.604)") else {
            panic!("oklch")
        };
        assert!(
            orange.r > 240 && orange.g > 100 && orange.g < 130 && orange.b < 60,
            "{orange:?}"
        );
        assert_eq!(color("currentColor"), Some(Color::Current));
        let Some(Color::Rgba(half)) = color("rgb(0 0 0 / 50%)") else {
            panic!("alpha")
        };
        assert_eq!(
            half.over(Rgba::WHITE),
            Rgba {
                r: 128,
                g: 128,
                b: 128,
                a: 1.0
            }
        );
        let Some(Color::Rgba(mixed)) = color("color-mix(in srgb, #ff0000 50%, transparent)") else {
            panic!("mix")
        };
        assert!((mixed.a - 0.5).abs() < 0.01, "{mixed:?}");
    }

    #[test]
    fn numbers_evaluate_calc() {
        assert_eq!(
            number("calc(1 / .75)").map(|value| (value * 1000.0).round()),
            Some(1333.0)
        );
        assert_eq!(number("1.5"), Some(1.5));
        assert_eq!(number("2px"), None);
    }

    #[test]
    fn values_split_at_the_top_level_only() {
        assert_eq!(
            split_top_level("1px solid rgb(1, 2, 3)"),
            vec!["1px", "solid", "rgb(1, 2, 3)"]
        );
        assert_eq!(
            split_commas("\"Comic Sans\", Arial, sans-serif"),
            vec!["\"Comic Sans\"", "Arial", "sans-serif"]
        );
        assert_eq!(unquote("\"\\00A0\""), "\u{a0}");
        assert_eq!(unquote("'Page '"), "Page ");
    }
}
