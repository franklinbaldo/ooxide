//! Computed styles: typed values for the properties the document model uses.

use crate::values::{
    self, Color, LengthContext, LengthPct, LengthPctAuto, Rgba, length_pct, length_pct_auto,
    split_commas, split_top_level,
};
use rustc_hash::FxHashMap as HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    None,
    Contents,
    Inline,
    InlineBlock,
    Block,
    FlowRoot,
    ListItem,
    Table,
    InlineTable,
    TableRowGroup,
    TableHeaderGroup,
    TableFooterGroup,
    TableRow,
    TableCell,
    TableColumn,
    TableColumnGroup,
    TableCaption,
    Flex,
    InlineFlex,
    Grid,
    InlineGrid,
}

impl Display {
    pub fn is_inline_level(self) -> bool {
        matches!(
            self,
            Display::Inline
                | Display::InlineBlock
                | Display::InlineTable
                | Display::InlineFlex
                | Display::InlineGrid
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Static,
    Relative,
    Absolute,
    Fixed,
    Sticky,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Float {
    None,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Start,
    End,
    Left,
    Right,
    Center,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextTransform {
    None,
    Uppercase,
    Lowercase,
    Capitalize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhiteSpace {
    Normal,
    NoWrap,
    Pre,
    PreWrap,
    PreLine,
}

impl WhiteSpace {
    pub fn preserves_spaces(self) -> bool {
        matches!(self, WhiteSpace::Pre | WhiteSpace::PreWrap)
    }

    pub fn preserves_newlines(self) -> bool {
        matches!(
            self,
            WhiteSpace::Pre | WhiteSpace::PreWrap | WhiteSpace::PreLine
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight {
    Normal,
    Number(f32),
    Px(f32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ListStyleType {
    None,
    Disc,
    Circle,
    Square,
    Decimal,
    DecimalLeadingZero,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
    /// `list-style-type: "– "`.
    String(Arc<str>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderStyle {
    None,
    Solid,
    Dashed,
    Dotted,
    Double,
    Groove,
    Ridge,
    Inset,
    Outset,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Border {
    /// In px; 0 when the style is `none` or `hidden`.
    pub width: f32,
    pub style: BorderStyle,
    pub color: Rgba,
}

impl Border {
    pub const NONE: Border = Border {
        width: 0.0,
        style: BorderStyle::None,
        color: Rgba::BLACK,
    };

    pub fn is_visible(&self) -> bool {
        self.width > 0.0 && self.style != BorderStyle::None && !self.color.is_transparent()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalAlign {
    Baseline,
    Sub,
    Super,
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Break {
    Auto,
    Avoid,
    Page,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Decoration {
    pub underline: bool,
    pub line_through: bool,
    pub overline: bool,
    pub color: Option<Rgba>,
    pub double: bool,
    pub dotted: bool,
    pub dashed: bool,
    pub wavy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexDirection {
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    Normal,
    Start,
    End,
    Center,
    Stretch,
    Baseline,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SvgPaint {
    pub fill: Option<Arc<str>>,
    pub stroke: Option<Arc<str>>,
    pub stroke_width: Option<Arc<str>>,
}

#[derive(Debug, Clone)]
pub struct ComputedStyle {
    // Inherited.
    pub color: Rgba,
    pub font_family: Arc<[Arc<str>]>,
    /// In px, before zoom.
    pub font_size: f32,
    pub font_weight: u16,
    pub italic: bool,
    pub small_caps: bool,
    pub line_height: LineHeight,
    pub letter_spacing: f32,
    pub word_spacing: f32,
    pub text_align: TextAlign,
    pub text_align_last: Option<TextAlign>,
    pub text_indent: LengthPct,
    pub text_transform: TextTransform,
    pub white_space: WhiteSpace,
    pub list_style_type: ListStyleType,
    pub list_style_inside: bool,
    pub border_collapse: bool,
    pub border_spacing: (f32, f32),
    pub caption_bottom: bool,
    pub visibility_hidden: bool,
    pub rtl: bool,
    pub quotes: Option<Arc<str>>,
    pub orphans: u32,
    pub widows: u32,
    /// `hyphens: auto`.
    pub hyphens_auto: bool,

    // Not inherited.
    pub display: Display,
    pub position: Position,
    /// `top` and `bottom`, for relatively positioned inline boxes.
    pub inset_top: LengthPctAuto,
    pub inset_bottom: LengthPctAuto,
    /// `position: running(name)`: moved to the page margin boxes that show it.
    pub running: Option<Arc<str>>,
    pub float: Float,
    pub clear: bool,
    /// Top, right, bottom, left.
    pub margin: [LengthPctAuto; 4],
    pub padding: [LengthPct; 4],
    pub border: [Border; 4],
    pub width: LengthPctAuto,
    pub height: LengthPctAuto,
    pub min_width: LengthPctAuto,
    pub max_width: LengthPctAuto,
    pub min_height: LengthPctAuto,
    pub max_height: LengthPctAuto,
    pub border_box: bool,
    pub background_color: Rgba,
    pub background_image: Option<Arc<str>>,
    pub decoration: Decoration,
    pub vertical_align: VerticalAlign,
    /// A length vertical-align, in px (positive raises).
    pub baseline_shift: f32,
    pub table_layout_fixed: bool,
    pub break_before: Break,
    pub break_after: Break,
    pub break_inside_avoid: bool,
    pub page: Option<Arc<str>>,
    pub flex_direction: FlexDirection,
    pub flex_wrap: bool,
    pub justify_content: Alignment,
    pub align_items: Alignment,
    pub align_self: Alignment,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: LengthPctAuto,
    pub order: i32,
    pub row_gap: LengthPct,
    pub column_gap: LengthPct,
    pub grid_template_columns: Option<Arc<str>>,
    pub grid_template_rows: Option<Arc<str>>,
    pub grid_auto_flow_column: bool,
    pub grid_column_start: Option<Arc<str>>,
    pub grid_column_end: Option<Arc<str>>,
    pub grid_row_start: Option<Arc<str>>,
    pub grid_row_end: Option<Arc<str>>,
    pub content: Option<Arc<str>>,
    pub counter_reset: Option<Arc<str>>,
    pub counter_increment: Option<Arc<str>>,
    pub counter_set: Option<Arc<str>>,
    pub string_set: Option<Arc<str>>,
    pub opacity: f32,
    /// The product of `zoom` on this element and its ancestors.
    pub zoom: f32,
    /// SVG paint, inherited and kept as declared: it is only written back into SVG.
    pub svg_paint: SvgPaint,
    pub rounded: bool,
    pub transformed: bool,
    pub shadowed: bool,
    pub object_fit_contain: bool,
}

impl ComputedStyle {
    /// The initial values, with `font-size: medium` and the default sans-serif.
    pub fn initial() -> ComputedStyle {
        ComputedStyle {
            color: Rgba::BLACK,
            font_family: Arc::from(vec![Arc::from("serif")]),
            font_size: 16.0,
            font_weight: 400,
            italic: false,
            small_caps: false,
            line_height: LineHeight::Normal,
            letter_spacing: 0.0,
            word_spacing: 0.0,
            text_align: TextAlign::Start,
            text_align_last: None,
            text_indent: LengthPct::ZERO,
            text_transform: TextTransform::None,
            white_space: WhiteSpace::Normal,
            list_style_type: ListStyleType::Disc,
            list_style_inside: false,
            border_collapse: false,
            border_spacing: (0.0, 0.0),
            caption_bottom: false,
            visibility_hidden: false,
            rtl: false,
            quotes: None,
            orphans: 2,
            widows: 2,
            hyphens_auto: false,
            display: Display::Inline,
            position: Position::Static,
            inset_top: LengthPctAuto::Auto,
            inset_bottom: LengthPctAuto::Auto,
            running: None,
            float: Float::None,
            clear: false,
            margin: [LengthPctAuto::Length(LengthPct::ZERO); 4],
            padding: [LengthPct::ZERO; 4],
            border: [Border::NONE; 4],
            width: LengthPctAuto::Auto,
            height: LengthPctAuto::Auto,
            min_width: LengthPctAuto::Auto,
            max_width: LengthPctAuto::Auto,
            min_height: LengthPctAuto::Auto,
            max_height: LengthPctAuto::Auto,
            border_box: false,
            background_color: Rgba::TRANSPARENT,
            background_image: None,
            decoration: Decoration::default(),
            vertical_align: VerticalAlign::Baseline,
            baseline_shift: 0.0,
            table_layout_fixed: false,
            break_before: Break::Auto,
            break_after: Break::Auto,
            break_inside_avoid: false,
            page: None,
            flex_direction: FlexDirection::Row,
            flex_wrap: false,
            justify_content: Alignment::Normal,
            align_items: Alignment::Normal,
            align_self: Alignment::Normal,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: LengthPctAuto::Auto,
            order: 0,
            row_gap: LengthPct::ZERO,
            column_gap: LengthPct::ZERO,
            grid_template_columns: None,
            grid_template_rows: None,
            grid_auto_flow_column: false,
            grid_column_start: None,
            grid_column_end: None,
            grid_row_start: None,
            grid_row_end: None,
            content: None,
            counter_reset: None,
            counter_increment: None,
            counter_set: None,
            string_set: None,
            opacity: 1.0,
            zoom: 1.0,
            svg_paint: SvgPaint::default(),
            rounded: false,
            transformed: false,
            shadowed: false,
            object_fit_contain: false,
        }
    }

    /// A child's starting point: inherited properties from `parent`, the rest initial.
    pub fn inherit_from(parent: &ComputedStyle) -> ComputedStyle {
        ComputedStyle {
            color: parent.color,
            font_family: parent.font_family.clone(),
            font_size: parent.font_size,
            font_weight: parent.font_weight,
            italic: parent.italic,
            small_caps: parent.small_caps,
            line_height: parent.line_height,
            letter_spacing: parent.letter_spacing,
            word_spacing: parent.word_spacing,
            text_align: parent.text_align,
            text_align_last: parent.text_align_last,
            text_indent: parent.text_indent,
            text_transform: parent.text_transform,
            white_space: parent.white_space,
            list_style_type: parent.list_style_type.clone(),
            list_style_inside: parent.list_style_inside,
            border_collapse: parent.border_collapse,
            border_spacing: parent.border_spacing,
            caption_bottom: parent.caption_bottom,
            visibility_hidden: parent.visibility_hidden,
            rtl: parent.rtl,
            quotes: parent.quotes.clone(),
            orphans: parent.orphans,
            widows: parent.widows,
            hyphens_auto: parent.hyphens_auto,
            zoom: parent.zoom,
            svg_paint: parent.svg_paint.clone(),
            ..ComputedStyle::initial()
        }
    }

    pub fn is_bold(&self) -> bool {
        self.font_weight >= 600
    }

    /// Used font size in px: computed size times zoom.
    pub fn used_font_size(&self) -> f32 {
        self.font_size * self.zoom
    }

    pub fn has_box_decoration(&self) -> bool {
        !self.background_color.is_transparent() || self.border.iter().any(Border::is_visible)
    }
}

/// Computes the style of an element from its cascaded declarations (longhands only, with
/// `var()` already substituted).
pub fn compute(
    declared: &HashMap<Box<str>, Box<str>>,
    parent: &ComputedStyle,
    root_font_size: f32,
    viewport: (f32, f32),
) -> ComputedStyle {
    let mut style = ComputedStyle::inherit_from(parent);
    let initial = ComputedStyle::initial();

    // `font-size` first: `em` in every other property refers to it.
    if let Some(value) = declared.get("font-size") {
        style.font_size = match keyword(value) {
            Some(Keyword::Inherit | Keyword::Unset) => parent.font_size,
            Some(Keyword::Initial) => 16.0,
            None => font_size(value, parent.font_size, root_font_size, viewport)
                .unwrap_or(parent.font_size),
        };
    }

    let context = LengthContext {
        font_size: style.font_size,
        root_font_size,
        viewport,
    };
    let mut colors = PendingColors::default();

    // `color` before the colors that default to `currentColor`.
    if let Some(value) = declared.get("color") {
        style.color = match keyword(value) {
            Some(Keyword::Initial) => Rgba::BLACK,
            Some(Keyword::Inherit | Keyword::Unset) => parent.color,
            None => match values::color(value) {
                Some(Color::Rgba(rgba)) => rgba,
                Some(Color::Current) | None => parent.color,
            },
        };
    }

    // A fixed order, so that a render never depends on how a hash map lays out its keys.
    let mut ordered: Vec<_> = declared.iter().collect();
    ordered.sort_unstable_by_key(|(name, _)| &**name);
    for (name, value) in ordered {
        let name: &str = name;
        if name == "font-size" || name == "color" {
            continue;
        }
        if let Some(keyword) = keyword(value) {
            apply_keyword(&mut style, name, keyword, parent, &initial);
            continue;
        }
        apply(&mut style, name, value, parent, &context, &mut colors);
    }

    colors.resolve(&mut style);

    if let Some(own) = declared.get("zoom") {
        let factor = zoom(own).unwrap_or(1.0);
        style.zoom = parent.zoom * factor;
    }

    for border in &mut style.border {
        if border.style == BorderStyle::None {
            border.width = 0.0;
        }
    }

    style
}

#[derive(Debug, Clone, Copy)]
enum Keyword {
    Inherit,
    Initial,
    Unset,
}

fn keyword(value: &str) -> Option<Keyword> {
    match value.trim() {
        "inherit" => Some(Keyword::Inherit),
        "initial" => Some(Keyword::Initial),
        "unset" | "revert" | "revert-layer" => Some(Keyword::Unset),
        _ => None,
    }
}

/// `inherit`, `initial` and `unset` for the non-inherited properties ooxide uses; the inherited
/// ones already hold the parent's value, so `inherit` and `unset` leave them alone.
fn apply_keyword(
    style: &mut ComputedStyle,
    name: &str,
    keyword: Keyword,
    parent: &ComputedStyle,
    initial: &ComputedStyle,
) {
    let source = match keyword {
        Keyword::Inherit => parent,
        Keyword::Initial | Keyword::Unset => initial,
    };

    macro_rules! copy {
        ($($field:ident $(.$sub:ident)? $([$index:expr])?),+) => {{ $( style.$field $(.$sub)? $([$index])? = source.$field $(.$sub)? $([$index])?.clone(); )+ }};
    }

    match name {
        "display" => copy!(display),
        "margin-top" => copy!(margin[0]),
        "margin-right" => copy!(margin[1]),
        "margin-bottom" => copy!(margin[2]),
        "margin-left" => copy!(margin[3]),
        "padding-top" => copy!(padding[0]),
        "padding-right" => copy!(padding[1]),
        "padding-bottom" => copy!(padding[2]),
        "padding-left" => copy!(padding[3]),
        "border-top-width" => style.border[0].width = source.border[0].width,
        "border-right-width" => style.border[1].width = source.border[1].width,
        "border-bottom-width" => style.border[2].width = source.border[2].width,
        "border-left-width" => style.border[3].width = source.border[3].width,
        "border-top-style" => style.border[0].style = source.border[0].style,
        "border-right-style" => style.border[1].style = source.border[1].style,
        "border-bottom-style" => style.border[2].style = source.border[2].style,
        "border-left-style" => style.border[3].style = source.border[3].style,
        "border-top-color" => style.border[0].color = source.border[0].color,
        "border-right-color" => style.border[1].color = source.border[1].color,
        "border-bottom-color" => style.border[2].color = source.border[2].color,
        "border-left-color" => style.border[3].color = source.border[3].color,
        "width" => copy!(width),
        "height" => copy!(height),
        "background-color" => copy!(background_color),
        "background-image" => copy!(background_image),
        "text-decoration-line" => {
            copy!(
                decoration.underline,
                decoration.line_through,
                decoration.overline
            )
        }
        "text-decoration-color" => copy!(decoration.color),
        "text-decoration-style" => copy!(
            decoration.double,
            decoration.dotted,
            decoration.dashed,
            decoration.wavy
        ),
        "vertical-align" => copy!(vertical_align, baseline_shift),
        "position" => copy!(position, running),
        "float" => copy!(float),
        _ if matches!(keyword, Keyword::Initial) => {
            // Inherited properties reset to their initial value.
            match name {
                "font-family" => copy!(font_family),
                "font-weight" => copy!(font_weight),
                "font-style" => copy!(italic),
                "line-height" => copy!(line_height),
                "text-align" => copy!(text_align),
                "text-transform" => copy!(text_transform),
                "white-space" | "white-space-collapse" => copy!(white_space),
                "letter-spacing" => copy!(letter_spacing),
                "text-indent" => copy!(text_indent),
                "list-style-type" => copy!(list_style_type),
                "visibility" => copy!(visibility_hidden),
                "orphans" => copy!(orphans),
                "widows" => copy!(widows),
                "hyphens" => copy!(hyphens_auto),
                "fill" => style.svg_paint.fill = None,
                "stroke" => style.svg_paint.stroke = None,
                "stroke-width" => style.svg_paint.stroke_width = None,
                _ => {}
            }
        }
        _ => {}
    }
}

/// Colors that may be `currentColor`, resolved once `color` is known.
#[derive(Default)]
struct PendingColors {
    border: [Option<Color>; 4],
    background: Option<Color>,
    decoration: Option<Color>,
}

impl PendingColors {
    fn resolve(self, style: &mut ComputedStyle) {
        let resolve = |color: Color| match color {
            Color::Current => style.color,
            Color::Rgba(rgba) => rgba,
        };
        for side in 0..4 {
            style.border[side].color = resolve(self.border[side].unwrap_or(Color::Current));
        }
        if let Some(background) = self.background {
            style.background_color = resolve(background);
        }
        if let Some(decoration) = self.decoration {
            style.decoration.color = Some(resolve(decoration));
        }
    }
}

fn apply(
    style: &mut ComputedStyle,
    name: &str,
    value: &str,
    parent: &ComputedStyle,
    context: &LengthContext,
    colors: &mut PendingColors,
) {
    let value = value.trim();
    let side = |prefix: &str| -> Option<usize> {
        match name.strip_prefix(prefix)? {
            "top" => Some(0),
            "right" => Some(1),
            "bottom" => Some(2),
            "left" => Some(3),
            _ => None,
        }
    };

    match name {
        "display" => {
            if let Some(display) = display(value) {
                style.display = display;
            }
        }
        "position" => {
            if let Some(name) = value
                .strip_prefix("running(")
                .and_then(|rest| rest.strip_suffix(')'))
            {
                style.running = Some(Arc::from(name.trim()));
                return;
            }
            style.position = match value {
                "relative" => Position::Relative,
                "absolute" => Position::Absolute,
                "fixed" => Position::Fixed,
                "sticky" => Position::Sticky,
                _ => Position::Static,
            };
        }
        "float" => {
            style.float = match value {
                "left" | "inline-start" => Float::Left,
                "right" | "inline-end" => Float::Right,
                _ => Float::None,
            }
        }
        "clear" => style.clear = value != "none",
        _ if name.starts_with("margin-") => {
            if let (Some(side), Some(length)) = (side("margin-"), length_pct_auto(value, context)) {
                style.margin[side] = length;
            }
        }
        _ if name.starts_with("padding-") => {
            if let (Some(side), Some(length)) = (side("padding-"), length_pct(value, context)) {
                style.padding[side] = LengthPct {
                    px: length.px.max(0.0),
                    pct: length.pct.max(0.0),
                };
            }
        }
        _ if name.starts_with("border-")
            && (name.ends_with("-width")
                || name.ends_with("-style")
                || name.ends_with("-color")) =>
        {
            let edge = &name["border-".len()..name.len() - 6];
            let Some(side) = (match edge {
                "top" => Some(0),
                "right" => Some(1),
                "bottom" => Some(2),
                "left" => Some(3),
                _ => None,
            }) else {
                return;
            };
            match &name[name.len() - 5..] {
                "width" => {
                    style.border[side].width = match value {
                        "thin" => 1.0,
                        "medium" => 3.0,
                        "thick" => 5.0,
                        _ => values::length(value, context).unwrap_or(0.0).max(0.0),
                    }
                }
                "style" => style.border[side].style = border_style(value),
                _ => colors.border[side] = values::color(value),
            }
        }
        _ if name.ends_with("-radius") && name.starts_with("border-") => {
            style.rounded = !matches!(value, "0" | "0px" | "0 0" | "0px 0px");
        }
        "width" | "height" | "min-width" | "max-width" | "min-height" | "max-height" => {
            let Some(length) = (if value == "none" {
                Some(LengthPctAuto::Auto)
            } else {
                length_pct_auto(value, context)
            }) else {
                return;
            };
            match name {
                "width" => style.width = length,
                "height" => style.height = length,
                "min-width" => style.min_width = length,
                "max-width" => style.max_width = length,
                "min-height" => style.min_height = length,
                _ => style.max_height = length,
            }
        }
        "box-sizing" => style.border_box = value == "border-box",
        "background-color" => colors.background = values::color(value),
        "background-image" => {
            style.background_image = (value != "none").then(|| Arc::from(value));
        }
        "font-family" => {
            let families: Vec<Arc<str>> = split_commas(value)
                .iter()
                .map(|family| Arc::from(values::unquote(family)))
                .collect();
            if !families.is_empty() {
                style.font_family = Arc::from(families);
            }
        }
        "font-weight" => {
            style.font_weight = match value {
                "normal" => 400,
                "bold" => 700,
                "bolder" => bolder(parent.font_weight),
                "lighter" => lighter(parent.font_weight),
                _ => values::number(value)
                    .map(|weight| weight.clamp(1.0, 1000.0) as u16)
                    .unwrap_or(style.font_weight),
            }
        }
        "font-style" => style.italic = value.starts_with("italic") || value.starts_with("oblique"),
        "font-variant-caps" => style.small_caps = matches!(value, "small-caps" | "all-small-caps"),
        "line-height" => {
            style.line_height = if value == "normal" {
                LineHeight::Normal
            } else if let Some(number) = values::number(value) {
                LineHeight::Number(number.max(0.0))
            } else if let Some(length) = length_pct(value, context) {
                LineHeight::Px(length.resolve(style.font_size).max(0.0))
            } else {
                style.line_height
            }
        }
        "letter-spacing" => {
            style.letter_spacing = if value == "normal" {
                0.0
            } else {
                values::length(value, context).unwrap_or(0.0)
            }
        }
        "word-spacing" => {
            style.word_spacing = if value == "normal" {
                0.0
            } else {
                values::length(value, context).unwrap_or(0.0)
            }
        }
        "text-align" => {
            if value == "-internal-center" {
                // Table headers center unless an ancestor set an alignment, like browsers do.
                style.text_align = if parent.text_align == TextAlign::Start {
                    TextAlign::Center
                } else {
                    parent.text_align
                };
            } else if let Some(align) = text_align(value) {
                style.text_align = align;
            }
        }
        "top" | "bottom" => {
            if let Some(length) = length_pct_auto(value, context) {
                if name == "top" {
                    style.inset_top = length;
                } else {
                    style.inset_bottom = length;
                }
            }
        }
        "text-align-last" => style.text_align_last = text_align(value),
        "text-indent" => {
            if let Some(length) = length_pct(
                split_top_level(value).first().copied().unwrap_or("0"),
                context,
            ) {
                style.text_indent = length;
            }
        }
        "text-transform" => {
            style.text_transform = match value {
                "uppercase" => TextTransform::Uppercase,
                "lowercase" => TextTransform::Lowercase,
                "capitalize" => TextTransform::Capitalize,
                _ => TextTransform::None,
            }
        }
        "fill" => style.svg_paint.fill = Some(value.trim().into()),
        "stroke" => style.svg_paint.stroke = Some(value.trim().into()),
        "stroke-width" => style.svg_paint.stroke_width = Some(value.trim().into()),
        "white-space" => {
            style.white_space = match value {
                "nowrap" => WhiteSpace::NoWrap,
                "pre" => WhiteSpace::Pre,
                "pre-wrap" | "break-spaces" => WhiteSpace::PreWrap,
                "pre-line" => WhiteSpace::PreLine,
                _ => WhiteSpace::Normal,
            }
        }
        "white-space-collapse" => {
            style.white_space = match value {
                "preserve" | "break-spaces" => WhiteSpace::PreWrap,
                "preserve-breaks" => WhiteSpace::PreLine,
                _ => WhiteSpace::Normal,
            }
        }
        "list-style-type" => style.list_style_type = list_style_type(value),
        "list-style-position" => style.list_style_inside = value == "inside",
        "border-collapse" => style.border_collapse = value == "collapse",
        "border-spacing" => {
            let parts: Vec<f32> = split_top_level(value)
                .iter()
                .filter_map(|part| values::length(part, context))
                .collect();
            style.border_spacing = match parts.as_slice() {
                [both] => (*both, *both),
                [horizontal, vertical, ..] => (*horizontal, *vertical),
                [] => style.border_spacing,
            };
        }
        "caption-side" => style.caption_bottom = value == "bottom",
        "visibility" => style.visibility_hidden = matches!(value, "hidden" | "collapse"),
        "direction" => style.rtl = value == "rtl",
        "orphans" | "widows" => {
            if let Ok(lines @ 1..) = value.parse::<u32>() {
                if name == "orphans" {
                    style.orphans = lines;
                } else {
                    style.widows = lines;
                }
            }
        }
        "hyphens" => style.hyphens_auto = value == "auto",
        "quotes" => style.quotes = (value != "auto").then(|| Arc::from(value)),
        "text-decoration-line" => {
            style.decoration.underline = value.contains("underline");
            style.decoration.line_through = value.contains("line-through");
            style.decoration.overline = value.contains("overline");
        }
        "text-decoration-style" => {
            style.decoration.double = value == "double";
            style.decoration.dotted = value == "dotted";
            style.decoration.dashed = value == "dashed";
            style.decoration.wavy = value == "wavy";
        }
        "text-decoration-color" => colors.decoration = values::color(value),
        "vertical-align" => {
            style.vertical_align = match value {
                "sub" => VerticalAlign::Sub,
                "super" => VerticalAlign::Super,
                "top" | "text-top" => VerticalAlign::Top,
                "middle" => VerticalAlign::Middle,
                "bottom" | "text-bottom" => VerticalAlign::Bottom,
                _ => {
                    if let Some(length) = length_pct(value, context) {
                        style.baseline_shift = length.resolve(style.font_size);
                    }
                    VerticalAlign::Baseline
                }
            }
        }
        "table-layout" => style.table_layout_fixed = value == "fixed",
        "break-before" | "page-break-before" => style.break_before = page_break(value),
        "break-after" | "page-break-after" => style.break_after = page_break(value),
        "break-inside" | "page-break-inside" => {
            style.break_inside_avoid = value.starts_with("avoid")
        }
        "page" => style.page = (value != "auto").then(|| Arc::from(value)),
        "flex-direction" => {
            style.flex_direction = match value {
                "row-reverse" => FlexDirection::RowReverse,
                "column" => FlexDirection::Column,
                "column-reverse" => FlexDirection::ColumnReverse,
                _ => FlexDirection::Row,
            }
        }
        "flex-wrap" => style.flex_wrap = value != "nowrap",
        "justify-content" => style.justify_content = alignment(value),
        "align-items" => style.align_items = alignment(value),
        "align-self" => style.align_self = alignment(value),
        "flex-grow" => style.flex_grow = values::number(value).unwrap_or(0.0).max(0.0),
        "flex-shrink" => style.flex_shrink = values::number(value).unwrap_or(1.0).max(0.0),
        "flex-basis" => {
            if value == "content" {
                style.flex_basis = LengthPctAuto::Auto;
            } else if let Some(length) = length_pct_auto(value, context) {
                style.flex_basis = length;
            }
        }
        "order" => style.order = value.parse().unwrap_or(0),
        "row-gap" | "column-gap" => {
            let gap = if value == "normal" {
                Some(LengthPct::ZERO)
            } else {
                length_pct(value, context)
            };
            if let Some(gap) = gap {
                if name == "row-gap" {
                    style.row_gap = gap;
                } else {
                    style.column_gap = gap;
                }
            }
        }
        "grid-template-columns" => {
            style.grid_template_columns = (value != "none").then(|| Arc::from(value))
        }
        "grid-template-rows" => {
            style.grid_template_rows = (value != "none").then(|| Arc::from(value))
        }
        "grid-auto-flow" => style.grid_auto_flow_column = value.starts_with("column"),
        "grid-column-start" => {
            style.grid_column_start = (value != "auto").then(|| Arc::from(value))
        }
        "grid-column-end" => style.grid_column_end = (value != "auto").then(|| Arc::from(value)),
        "grid-row-start" => style.grid_row_start = (value != "auto").then(|| Arc::from(value)),
        "grid-row-end" => style.grid_row_end = (value != "auto").then(|| Arc::from(value)),
        "content" => {
            style.content = (!matches!(value, "normal" | "none")).then(|| Arc::from(value))
        }
        "counter-reset" => style.counter_reset = (value != "none").then(|| Arc::from(value)),
        "counter-increment" => {
            style.counter_increment = (value != "none").then(|| Arc::from(value))
        }
        "string-set" => style.string_set = (value != "none").then(|| Arc::from(value)),
        "counter-set" => style.counter_set = (value != "none").then(|| Arc::from(value)),
        "opacity" => {
            style.opacity = if let Some(percent) = value.strip_suffix('%') {
                values::number(percent)
                    .map(|percent| percent / 100.0)
                    .unwrap_or(1.0)
            } else {
                values::number(value).unwrap_or(1.0)
            }
            .clamp(0.0, 1.0)
        }
        "object-fit" => style.object_fit_contain = matches!(value, "contain" | "scale-down"),
        "transform" | "translate" | "rotate" | "scale" => {
            style.transformed = !matches!(
                value,
                "none" | "0" | "1" | "translate(0)" | "translate(0, 0)"
            );
        }
        "box-shadow" => {
            style.shadowed = value != "none"
                && split_commas(value).iter().any(|shadow| {
                    !(shadow.contains("#0000")
                        || shadow.contains("transparent")
                        || shadow.contains("rgba(0, 0, 0, 0)"))
                })
        }
        _ => {}
    }
}

fn zoom(value: &str) -> Option<f32> {
    let value = value.trim();
    if value == "normal" || value == "reset" {
        return Some(1.0);
    }
    let factor = match value.strip_suffix('%') {
        Some(percent) => values::number(percent)? / 100.0,
        None => values::number(value)?,
    };
    (factor > 0.0).then_some(factor)
}

fn font_size(value: &str, parent: f32, root: f32, viewport: (f32, f32)) -> Option<f32> {
    let size = match value {
        "xx-small" => 9.0,
        "x-small" => 10.0,
        "small" => 13.0,
        "medium" => 16.0,
        "large" => 18.0,
        "x-large" => 24.0,
        "xx-large" => 32.0,
        "xxx-large" => 48.0,
        "larger" => parent * 1.2,
        "smaller" => parent / 1.2,
        _ => {
            // `em` and `%` in font-size refer to the parent's font size.
            let context = LengthContext {
                font_size: parent,
                root_font_size: root,
                viewport,
            };
            length_pct(value, &context)?.resolve(parent)
        }
    };
    (size.is_finite() && size >= 0.0).then_some(size)
}

fn bolder(weight: u16) -> u16 {
    match weight {
        0..=349 => 400,
        350..=549 => 700,
        _ => 900,
    }
}

fn lighter(weight: u16) -> u16 {
    match weight {
        0..=549 => 100,
        550..=749 => 400,
        _ => 700,
    }
}

fn display(value: &str) -> Option<Display> {
    let words: Vec<&str> = value.split_whitespace().collect();
    let has = |word: &str| words.contains(&word);
    let inline = has("inline") || value.starts_with("inline-");

    Some(match value {
        "none" => Display::None,
        "contents" => Display::Contents,
        "inline" | "inline flow" => Display::Inline,
        "inline-block" | "inline flow-root" => Display::InlineBlock,
        "block" | "block flow" => Display::Block,
        "flow-root" | "block flow-root" => Display::FlowRoot,
        "table" | "block table" => Display::Table,
        "inline-table" | "inline table" => Display::InlineTable,
        "table-row-group" => Display::TableRowGroup,
        "table-header-group" => Display::TableHeaderGroup,
        "table-footer-group" => Display::TableFooterGroup,
        "table-row" => Display::TableRow,
        "table-cell" => Display::TableCell,
        "table-column" => Display::TableColumn,
        "table-column-group" => Display::TableColumnGroup,
        "table-caption" => Display::TableCaption,
        _ if has("list-item") => Display::ListItem,
        _ if value.ends_with("flex") => {
            if inline {
                Display::InlineFlex
            } else {
                Display::Flex
            }
        }
        _ if value.ends_with("grid") => {
            if inline {
                Display::InlineGrid
            } else {
                Display::Grid
            }
        }
        _ => return None,
    })
}

fn text_align(value: &str) -> Option<TextAlign> {
    Some(match value {
        "start" | "match-parent" => TextAlign::Start,
        "end" => TextAlign::End,
        "left" | "-webkit-left" => TextAlign::Left,
        "right" | "-webkit-right" => TextAlign::Right,
        "center" | "-webkit-center" => TextAlign::Center,
        "justify" | "justify-all" => TextAlign::Justify,
        _ => return None,
    })
}

fn border_style(value: &str) -> BorderStyle {
    match value {
        "solid" => BorderStyle::Solid,
        "dashed" => BorderStyle::Dashed,
        "dotted" => BorderStyle::Dotted,
        "double" => BorderStyle::Double,
        "groove" => BorderStyle::Groove,
        "ridge" => BorderStyle::Ridge,
        "inset" => BorderStyle::Inset,
        "outset" => BorderStyle::Outset,
        _ => BorderStyle::None,
    }
}

fn list_style_type(value: &str) -> ListStyleType {
    match value {
        "none" => ListStyleType::None,
        "disc" | "disclosure-closed" | "disclosure-open" => ListStyleType::Disc,
        "circle" => ListStyleType::Circle,
        "square" => ListStyleType::Square,
        "decimal" | "arabic-indic" => ListStyleType::Decimal,
        "decimal-leading-zero" => ListStyleType::DecimalLeadingZero,
        "lower-alpha" | "lower-latin" => ListStyleType::LowerAlpha,
        "upper-alpha" | "upper-latin" => ListStyleType::UpperAlpha,
        "lower-roman" => ListStyleType::LowerRoman,
        "upper-roman" => ListStyleType::UpperRoman,
        _ if value.starts_with('"') || value.starts_with('\'') => {
            ListStyleType::String(Arc::from(values::unquote(value)))
        }
        _ => ListStyleType::Disc,
    }
}

fn page_break(value: &str) -> Break {
    match value {
        "page" | "always" | "left" | "right" | "recto" | "verso" => Break::Page,
        "avoid" | "avoid-page" => Break::Avoid,
        _ => Break::Auto,
    }
}

fn alignment(value: &str) -> Alignment {
    let value = value
        .trim_start_matches("safe ")
        .trim_start_matches("unsafe ");
    match value {
        "flex-start" | "start" | "self-start" | "left" => Alignment::Start,
        "flex-end" | "end" | "self-end" | "right" => Alignment::End,
        "center" => Alignment::Center,
        "stretch" => Alignment::Stretch,
        "baseline" | "first baseline" | "last baseline" => Alignment::Baseline,
        "space-between" => Alignment::SpaceBetween,
        "space-around" => Alignment::SpaceAround,
        "space-evenly" => Alignment::SpaceEvenly,
        _ => Alignment::Normal,
    }
}
