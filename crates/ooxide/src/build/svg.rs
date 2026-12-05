//! SVG, kept as vectors. Word 2016 and later draw an SVG picture natively (`asvg:svgBlip`) and
//! can convert it to editable shapes; older readers show the PNG fallback every picture also
//! needs, here a transparent pixel.
//!
//! An inline `<svg>` is written out as a standalone file. What the page's CSS did to it is baked
//! in: `currentColor` becomes the element's computed color, and `fill`, `stroke` and
//! `stroke-width` set by stylesheets (`fill-current`, `stroke-2`…) become inline styles.

use super::Builder;
use crate::cascade::Styled;
use crate::computed::{ComputedStyle, SvgPaint};
use crate::model::Image;
use crate::ooxml::xml::push_escaped;
use crate::values::{self, Rgba};
use scraper::{ElementRef, Html, Node};
use std::sync::Arc;

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
const XLINK_NAMESPACE: &str = "http://www.w3.org/1999/xlink";

/// A 1×1 transparent PNG: the fallback of vector pictures.
const TRANSPARENT_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x60, 0x00, 0x02, 0x00,
    0x00, 0x05, 0x00, 0x01, 0xE9, 0xFA, 0xDC, 0xD8, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44,
    0xAE, 0x42, 0x60, 0x82,
];

/// The natural size of an SVG file in px, or `None` when the bytes are not SVG.
pub(super) fn file_size(bytes: &[u8]) -> Option<(f32, f32)> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
    if !head.contains("<svg") {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let document = Html::parse_fragment(text);
    let root = document
        .root_element()
        .descendent_elements()
        .find(|element| element.value().name() == "svg")?;
    Some(natural_size(root))
}

/// The size an `<svg>` asks for in px: its `width` and `height`, completed by the `viewBox`
/// ratio, else the `viewBox` itself, else the 300×150 of every replaced element.
pub(super) fn natural_size(element: ElementRef<'_>) -> (f32, f32) {
    let value = element.value();
    let length = |name: &str| {
        value
            .attr(name)
            .map(str::trim)
            .and_then(|text| text.strip_suffix("px").unwrap_or(text).parse::<f32>().ok())
            .filter(|length| *length > 0.0)
    };
    let view_box = value.attr("viewBox").and_then(|text| {
        let numbers: Vec<f32> = text
            .split(|character: char| character == ',' || character.is_whitespace())
            .filter(|part| !part.is_empty())
            .filter_map(|part| part.parse().ok())
            .collect();
        (numbers.len() == 4 && numbers[2] > 0.0 && numbers[3] > 0.0)
            .then(|| (numbers[2], numbers[3]))
    });
    match (length("width"), length("height"), view_box) {
        (Some(width), Some(height), _) => (width, height),
        (Some(width), None, Some((box_width, box_height))) => {
            (width, width * box_height / box_width)
        }
        (None, Some(height), Some((box_width, box_height))) => {
            (height * box_width / box_height, height)
        }
        (None, None, Some(size)) => size,
        (width, height, None) => (width.unwrap_or(300.0), height.unwrap_or(150.0)),
    }
}

/// Paint with `currentColor` replaced by the color it stands for.
struct Resolved {
    fill: Option<String>,
    stroke: Option<String>,
    stroke_width: Option<Arc<str>>,
}

impl Resolved {
    fn of(paint: &SvgPaint, color: Rgba) -> Resolved {
        Resolved {
            fill: paint.fill.as_deref().map(|value| paint_value(value, color)),
            stroke: paint
                .stroke
                .as_deref()
                .map(|value| paint_value(value, color)),
            stroke_width: paint.stroke_width.clone(),
        }
    }
}

/// A paint value any SVG reader understands: `currentColor` and colors CSS knows but SVG 1.1
/// does not (`oklch()`, `color-mix()`…) become hexadecimal; `none` and `url()` stay.
fn paint_value(value: &str, color: Rgba) -> String {
    let value = current_color(value, color);
    match values::color(&value) {
        Some(values::Color::Rgba(parsed)) if parsed.a <= 0.0 => "none".into(),
        Some(values::Color::Rgba(parsed)) => {
            let white = Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 1.0,
            };
            format!("#{}", parsed.over(white).hex())
        }
        _ => value,
    }
}

fn current_color(value: &str, color: Rgba) -> String {
    let lowered = value.to_ascii_lowercase();
    let Some(start) = lowered.find("currentcolor") else {
        return value.to_string();
    };
    format!(
        "{}#{}{}",
        &value[..start],
        color.hex(),
        &value[start + "currentcolor".len()..]
    )
}

impl Builder<'_> {
    /// An inline `<svg>`, placed like an `<img>`.
    pub(super) fn svg(&mut self, element: ElementRef<'_>, styled: &Styled) {
        let natural = natural_size(element);
        let basis = self.top().width;
        let (width, height) = self.replaced_size(&styled.style, basis, natural.0, natural.1);
        let size = (width / super::TWIPS_PER_PX, height / super::TWIPS_PER_PX);

        let mut out = String::with_capacity(1024);
        self.write_svg(&mut out, element, styled, None, Some((natural, size)));
        let description = element
            .children()
            .filter_map(ElementRef::wrap)
            .find(|child| child.value().name() == "title")
            .map(|title| title.text().collect::<String>().trim().to_string())
            .or_else(|| element.value().attr("aria-label").map(str::to_string))
            .unwrap_or_default();

        self.document.images.push(Image {
            bytes: Arc::from(out.into_bytes()),
            extension: "svg",
            content_type: "image/svg+xml",
        });
        let vector = self.document.images.len() as u32 - 1;
        let fallback = self.fallback_image();
        self.place_image(
            &styled.style,
            fallback,
            Some(vector),
            (width, height),
            description,
        );
    }

    /// The index of the transparent PNG every vector picture falls back to.
    pub(super) fn fallback_image(&mut self) -> u32 {
        if let Some(index) = self.fallback {
            return index;
        }
        self.document.images.push(Image {
            bytes: Arc::from(TRANSPARENT_PNG),
            extension: "png",
            content_type: "image/png",
        });
        let index = self.document.images.len() as u32 - 1;
        self.fallback = Some(index);
        index
    }

    /// Writes `element` as XML. `root` carries the natural and used size of the outermost
    /// `<svg>`, in px.
    fn write_svg(
        &self,
        out: &mut String,
        element: ElementRef<'_>,
        styled: &Styled,
        parent: Option<(&ComputedStyle, &Resolved)>,
        root: Option<((f32, f32), (f32, f32))>,
    ) {
        let style = &styled.style;
        let value = element.value();
        let name = value.name.local.as_ref();
        out.push('<');
        out.push_str(name);
        if let Some((natural, used)) = root {
            out.push_str(&format!(
                r#" xmlns="{SVG_NAMESPACE}" xmlns:xlink="{XLINK_NAMESPACE}" width="{}" height="{}""#,
                round(used.0),
                round(used.1)
            ));
            if value.attr("viewBox").is_none() {
                out.push_str(&format!(
                    r#" viewBox="0 0 {} {}""#,
                    round(natural.0),
                    round(natural.1)
                ));
            }
        }

        // Paint goes inline where a stylesheet set it, and where `currentColor` now stands for
        // another color than on the parent, unless the element's own attribute decides.
        let resolved = Resolved::of(&style.svg_paint, style.color);
        let mut paint = String::new();
        let mut add = |property: &str,
                       raw: &Option<Arc<str>>,
                       own: Option<&str>,
                       inherited: Option<(&Option<Arc<str>>, Option<&str>)>| {
            let Some(own) = own else {
                return;
            };
            let write = match inherited {
                None => true,
                Some((parent_raw, parent_resolved)) => {
                    parent_raw != raw
                        || (Some(own) != parent_resolved && value.attr(property).is_none())
                }
            };
            if write {
                paint.push_str(&format!("{property}:{own};"));
            }
        };
        add(
            "fill",
            &style.svg_paint.fill,
            resolved.fill.as_deref(),
            parent.map(|(parent, resolved)| (&parent.svg_paint.fill, resolved.fill.as_deref())),
        );
        add(
            "stroke",
            &style.svg_paint.stroke,
            resolved.stroke.as_deref(),
            parent.map(|(parent, resolved)| (&parent.svg_paint.stroke, resolved.stroke.as_deref())),
        );
        add(
            "stroke-width",
            &style.svg_paint.stroke_width,
            resolved.stroke_width.as_deref(),
            parent.map(|(parent, resolved)| {
                (
                    &parent.svg_paint.stroke_width,
                    resolved.stroke_width.as_deref(),
                )
            }),
        );

        let mut wrote_style = false;
        for (qualified, attribute) in value.attrs.iter() {
            if &*qualified.ns == "http://www.w3.org/2000/xmlns/" {
                continue;
            }
            let local: &str = &qualified.local;
            let written = match qualified.prefix.as_deref() {
                Some(prefix) if !prefix.is_empty() => format!("{prefix}:{local}"),
                _ => local.to_string(),
            };
            if written == "xmlns" || !is_xml_name(&written) {
                continue;
            }
            if root.is_some() && (written == "width" || written == "height") {
                continue;
            }
            let mut attribute = if matches!(
                written.as_str(),
                "fill" | "stroke" | "stop-color" | "color" | "flood-color" | "lighting-color"
            ) {
                paint_value(attribute, style.color)
            } else {
                current_color(attribute, style.color)
            };
            if written == "style" && !paint.is_empty() {
                if !attribute.trim_end().ends_with(';') && !attribute.trim().is_empty() {
                    attribute.push(';');
                }
                attribute.push_str(&paint);
                wrote_style = true;
            }
            out.push(' ');
            out.push_str(&written);
            out.push_str("=\"");
            push_escaped(out, &attribute);
            out.push('"');
        }
        if !wrote_style && !paint.is_empty() {
            out.push_str(" style=\"");
            push_escaped(out, &paint);
            out.push('"');
        }

        let mut children = element.children().peekable();
        if children.peek().is_none() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for child in children {
            match child.value() {
                Node::Text(text) => push_escaped(out, text),
                Node::Element(element) if is_xml_name(&element.name.local) => {
                    let child = ElementRef::wrap(child).expect("an element");
                    let child_styled = self.styler.style(child, styled, false);
                    self.write_svg(out, child, &child_styled, Some((style, &resolved)), None);
                }
                _ => {}
            }
        }
        out.push_str("</");
        out.push_str(name);
        out.push('>');
    }
}

/// Whether HTML's lenient tokenizer produced a name XML accepts as well.
fn is_xml_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_')
        && characters.all(|character| {
            character.is_alphanumeric() || matches!(character, '_' | '-' | '.' | ':')
        })
        && name.matches(':').count() <= 1
}

fn round(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size_of(markup: &str) -> (f32, f32) {
        file_size(markup.as_bytes()).expect("an svg")
    }

    #[test]
    fn the_natural_size_completes_one_dimension_from_the_view_box() {
        assert_eq!(size_of(r#"<svg width="40" height="10"/>"#), (40.0, 10.0));
        assert_eq!(
            size_of(r#"<svg width="40px" viewBox="0 0 20 10"/>"#),
            (40.0, 20.0)
        );
        assert_eq!(
            size_of(r#"<svg height="5" viewBox="0,0,20,10"/>"#),
            (10.0, 5.0)
        );
        assert_eq!(size_of(r#"<svg viewBox="0 0 24 24"/>"#), (24.0, 24.0));
        assert_eq!(size_of(r#"<svg width="50%"/>"#), (300.0, 150.0));
        assert_eq!(file_size(b"\x89PNG"), None);
    }

    #[test]
    fn current_color_is_replaced_whatever_its_case() {
        let blue = Rgba {
            r: 0,
            g: 0,
            b: 255,
            a: 1.0,
        };

        assert_eq!(current_color("currentColor", blue), "#0000FF");
        assert_eq!(current_color("CURRENTCOLOR", blue), "#0000FF");
        assert_eq!(current_color("none", blue), "none");
    }

    #[test]
    fn names_html_accepts_but_xml_refuses_are_detected() {
        assert!(is_xml_name("stroke-width"));
        assert!(is_xml_name("xlink:href"));
        assert!(!is_xml_name("b\\\""));
        assert!(!is_xml_name("1x"));
        assert!(!is_xml_name("a:b:c"));
    }
}
