//! Boxes without content that only paint: progress bars, dividers and status dots. Word has
//! no empty box, so a bar becomes a table row of exact height whose cells are shaded, and a
//! small dot becomes a bullet glyph in its color.

use super::{Builder, InlineContext, TWIPS_PER_PX, half_points};
use crate::cascade::Styled;
use crate::computed::{ComputedStyle, Display};
use crate::model::*;
use crate::values::{LengthPctAuto, Rgba};
use scraper::{ElementRef, Node};

/// The largest box, in px, written as a glyph.
const MAX_DOT: f32 = 24.0;

fn has_content(element: ElementRef<'_>) -> bool {
    element.children().any(|child| match child.value() {
        Node::Element(_) => true,
        Node::Text(text) => !text.trim().is_empty(),
        _ => false,
    })
}

/// A definite height in px (before zoom).
fn height_of(style: &ComputedStyle) -> Option<f32> {
    match style.height {
        LengthPctAuto::Length(length) if length.pct == 0.0 && length.px > 0.0 => Some(length.px),
        _ => None,
    }
}

fn paints(styled: &Styled) -> bool {
    !styled.style.background_color.is_transparent()
        && styled.before.is_none()
        && styled.after.is_none()
}

/// A block with a height and a background and nothing in it.
pub(super) fn is_bar(element: ElementRef<'_>, styled: &Styled) -> bool {
    !has_content(element) && height_of(&styled.style).is_some() && paints(styled)
}

/// A track holding one filled bar: `<div class="h-2 bg-gray-100"><div class="h-2 w-1/2 …">`.
pub(super) fn progress(
    builder: &Builder<'_>,
    element: ElementRef<'_>,
    styled: &Styled,
) -> Option<Styled> {
    if height_of(&styled.style).is_none() || !paints(styled) {
        return None;
    }
    let mut elements = element.children().filter_map(ElementRef::wrap);
    let child = elements.next()?;
    if elements.next().is_some()
        || element.children().any(|node| match node.value() {
            Node::Text(text) => !text.trim().is_empty(),
            _ => false,
        })
    {
        return None;
    }
    let child_styled = builder.styler.style(child, styled, false);
    (child_styled.style.display != Display::None && is_bar(child, &child_styled))
        .then_some(child_styled)
}

pub(super) fn bar(builder: &mut Builder<'_>, styled: &Styled, fill: Option<Styled>) {
    let style = &styled.style;
    let Some(height) = height_of(style) else {
        return;
    };
    builder.flush();
    let basis = builder.top().width;
    builder.break_before(style);
    builder.add_margin(style.margin[0], style, basis);
    let (margin_left, margin_right) = builder.box_margins(style, basis);
    let width = (basis as f32 - margin_left - margin_right)
        .max(TWIPS_PER_PX * 2.0)
        .round() as i32;
    let behind = builder.top().backdrop;
    let color = |style: &ComputedStyle, behind: Rgba| {
        style
            .background_color
            .with_alpha(style.opacity)
            .over(behind)
    };
    let track = color(style, behind);

    let mut widths = vec![(width, track)];
    if let Some(fill) = fill {
        let filled = builder
            .length_auto(fill.style.width, &fill.style, width)
            .unwrap_or(width as f32)
            .round()
            .clamp(0.0, width as f32) as i32;
        let filled_color = color(&fill.style, track);
        widths = [(filled, filled_color), (width - filled, track)]
            .into_iter()
            .filter(|(width, _)| *width > 0)
            .collect();
    }

    let cells = widths
        .iter()
        .map(|&(width, shading)| {
            let mut paragraph = Paragraph::default();
            paragraph.props.mark.size = 2;
            paragraph.props.line = Some(LineSpacing::Exact(20));
            Cell {
                width,
                span: 1,
                shading: Some(shading),
                blocks: vec![Block::Paragraph(paragraph)],
                ..Cell::default()
            }
        })
        .collect();
    let mut table = Table {
        grid: widths.iter().map(|(width, _)| *width).collect(),
        rows: vec![Row {
            cells,
            cant_split: true,
            height: Some((height * style.zoom * TWIPS_PER_PX).round() as i32),
            exact_height: true,
            ..Row::default()
        }],
        ..Table::default()
    };
    table.props.indent = builder.top().indent_left + margin_left.round() as i32;
    table.props.width = width;
    builder.push_table(table);
    builder.add_margin(style.margin[2], style, basis);
}

/// A small empty inline box with a size and a background: a status dot or a swatch.
pub(super) fn is_dot(element: ElementRef<'_>, styled: &Styled) -> bool {
    !has_content(element)
        && paints(styled)
        && matches!(styled.style.width, LengthPctAuto::Length(length)
            if length.pct == 0.0 && length.px > 0.0 && length.px <= MAX_DOT)
        && height_of(&styled.style).is_some_and(|height| height <= MAX_DOT)
}

pub(super) fn dot(builder: &mut Builder<'_>, styled: &Styled, inline: &InlineContext) {
    let style = &styled.style;
    let height = height_of(style).unwrap_or(8.0) * style.zoom;
    let mut props = builder.run_props(style, inline);
    let behind = inline.background.unwrap_or(builder.top().backdrop);
    props.color = Some(
        style
            .background_color
            .with_alpha(inline.opacity)
            .over(behind),
    );
    // The glyph fills about two thirds of its em.
    props.size = half_points(height * 1.5);
    props.shading = None;
    let glyph = if style.rounded { "●" } else { "■" };
    builder.push_run(glyph.to_string(), &props, &inline.link, false);
}
