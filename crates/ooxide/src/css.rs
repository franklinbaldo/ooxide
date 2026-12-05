//! Stylesheet compilation.
//!
//! Modern CSS (nesting, `oklch()`, media ranges, `color-mix()` …) is first *downleveled* by
//! lightningcss for an old browser target, which leaves a flat CSS subset that the cascade
//! evaluates. The compiled sheet keeps owned rules with pre-split declarations, and is cached
//! per process: the same Tailwind build is compiled once for every document a worker renders.

use crate::diagnostics::Diagnostics;
use lightningcss::media_query::{
    MediaCondition, MediaFeatureComparison, MediaFeatureId, MediaFeatureName, MediaFeatureValue,
    MediaList, MediaQuery, MediaType, Operator, Qualifier, QueryFeature,
};
use lightningcss::properties::{Property, PropertyId};
use lightningcss::rules::CssRule;
use lightningcss::rules::supports::SupportsCondition;
use lightningcss::stylesheet::{
    MinifyOptions, ParserFlags, ParserOptions, PrinterOptions, StyleAttribute, StyleSheet,
};
use lightningcss::targets::{Browsers, Targets};
use lightningcss::traits::ToCss;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

/// One declaration, with its value serialized back to CSS text.
#[derive(Debug, Clone)]
pub struct Declaration {
    pub name: Box<str>,
    pub value: Box<str>,
    pub important: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PseudoElement {
    None,
    Before,
    After,
    Marker,
    FirstLetter,
}

/// Where the rightmost compound selector puts a rule in the rule index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleKey {
    Id(Box<str>),
    Class(Box<str>),
    Tag(Box<str>),
    Universal,
}

#[derive(Debug)]
pub struct Rule {
    pub selector: scraper::Selector,
    pub key: RuleKey,
    pub specificity: u32,
    pub pseudo: PseudoElement,
    /// Index into [`Sheet::layers`], or `None` for unlayered rules.
    pub layer: Option<u32>,
    pub media: Option<Arc<MediaExpr>>,
    pub declarations: Arc<[Declaration]>,
    /// Source order within the sheet.
    pub order: u32,
}

#[derive(Debug, Clone, Default)]
pub struct PageRule {
    /// `None` for `@page`, else the pseudo-class or name (`first`, `left`, `right`, `blank`, or a page name).
    pub selector: Option<String>,
    pub declarations: Vec<Declaration>,
    /// Margin boxes by name (`bottom-left`, `top-center` …).
    pub margin_boxes: Vec<(String, Vec<Declaration>)>,
}

#[derive(Debug, Clone)]
pub struct FontFace {
    pub family: String,
    pub urls: Vec<String>,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Debug, Clone)]
pub struct RegisteredProperty {
    pub name: String,
    pub inherits: bool,
    pub initial: Option<String>,
}

/// A compiled stylesheet.
#[derive(Debug, Default)]
pub struct Sheet {
    pub rules: Vec<Rule>,
    pub layers: Vec<String>,
    pub pages: Vec<PageRule>,
    pub font_faces: Vec<FontFace>,
    pub properties: Vec<RegisteredProperty>,
    pub warnings: Vec<String>,
}

/// A media query reduced to what can vary when printing a document.
#[derive(Debug, Clone)]
pub enum MediaExpr {
    Const(bool),
    /// `width <op> px`, evaluated against the page content width.
    Width(MediaFeatureComparison, f32),
    Height(MediaFeatureComparison, f32),
    Not(Box<MediaExpr>),
    All(Vec<MediaExpr>),
    Any(Vec<MediaExpr>),
}

impl MediaExpr {
    pub fn matches(&self, viewport: (f32, f32)) -> bool {
        match self {
            MediaExpr::Const(value) => *value,
            MediaExpr::Width(operator, px) => compare(viewport.0, *operator, *px),
            MediaExpr::Height(operator, px) => compare(viewport.1, *operator, *px),
            MediaExpr::Not(inner) => !inner.matches(viewport),
            MediaExpr::All(all) => all.iter().all(|expr| expr.matches(viewport)),
            MediaExpr::Any(any) => any.iter().any(|expr| expr.matches(viewport)),
        }
    }
}

fn compare(actual: f32, operator: MediaFeatureComparison, expected: f32) -> bool {
    match operator {
        MediaFeatureComparison::Equal => (actual - expected).abs() < 0.01,
        MediaFeatureComparison::GreaterThan => actual > expected,
        MediaFeatureComparison::GreaterThanEqual => actual >= expected,
        MediaFeatureComparison::LessThan => actual < expected,
        MediaFeatureComparison::LessThanEqual => actual <= expected,
    }
}

/// Browser target for downleveling: old enough that nesting, modern colors, media ranges and
/// `:is()` are rewritten, recent enough that custom properties stay as they are.
fn targets() -> Targets {
    Targets {
        browsers: Some(Browsers {
            chrome: Some(80 << 16),
            ..Browsers::default()
        }),
        ..Targets::default()
    }
}

const CACHE_CAPACITY: usize = 32;

/// Compiles a stylesheet, or returns the cached compilation of the same text.
pub fn compile(css: &str) -> Arc<Sheet> {
    static CACHE: OnceLock<Mutex<HashMap<u64, Arc<Sheet>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    let mut hasher = DefaultHasher::new();
    css.hash(&mut hasher);
    let key = hasher.finish();

    if let Some(sheet) = cache.lock().ok().and_then(|cache| cache.get(&key).cloned()) {
        return sheet;
    }

    let sheet = Arc::new(compile_uncached(css));

    if let Ok(mut cache) = cache.lock() {
        if cache.len() >= CACHE_CAPACITY {
            cache.clear();
        }
        cache.insert(key, sheet.clone());
    }

    sheet
}

fn compile_uncached(css: &str) -> Sheet {
    let mut sheet = Sheet::default();
    let flat = match downlevel(css) {
        Ok(flat) => flat,
        Err(message) => {
            sheet.warnings.push(message);
            return sheet;
        }
    };

    let options = ParserOptions {
        error_recovery: true,
        ..ParserOptions::default()
    };
    match StyleSheet::parse(&flat, options) {
        Ok(parsed) => {
            let mut context = Context {
                sheet: &mut sheet,
                order: 0,
            };
            context.rules(&parsed.rules.0, None, None);
        }
        Err(error) => sheet.warnings.push(format!("stylesheet: {error}")),
    }

    sheet
}

fn downlevel(css: &str) -> Result<String, String> {
    let options = ParserOptions {
        flags: ParserFlags::NESTING,
        error_recovery: true,
        ..ParserOptions::default()
    };
    let mut parsed =
        StyleSheet::parse(css, options).map_err(|error| format!("stylesheet: {error}"))?;
    parsed
        .minify(MinifyOptions {
            targets: targets(),
            ..MinifyOptions::default()
        })
        .map_err(|error| format!("stylesheet: {error}"))?;

    parsed
        .to_css(PrinterOptions {
            targets: targets(),
            ..PrinterOptions::default()
        })
        .map(|result| result.code)
        .map_err(|error| format!("stylesheet: {error}"))
}

/// Parses a `style` attribute into declarations (cached like stylesheets).
pub fn inline_declarations(css: &str) -> Arc<[Declaration]> {
    static CACHE: OnceLock<Mutex<HashMap<u64, Arc<[Declaration]>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    let mut hasher = DefaultHasher::new();
    css.hash(&mut hasher);
    let key = hasher.finish();

    if let Some(declarations) = cache.lock().ok().and_then(|cache| cache.get(&key).cloned()) {
        return declarations;
    }

    let declarations: Arc<[Declaration]> = match StyleAttribute::parse(
        css,
        ParserOptions {
            error_recovery: true,
            ..ParserOptions::default()
        },
    ) {
        Ok(attribute) => declarations_of(&attribute.declarations).into(),
        Err(_) => Arc::from(Vec::new()),
    };

    if let Ok(mut cache) = cache.lock() {
        if cache.len() >= 4096 {
            cache.clear();
        }
        cache.insert(key, declarations.clone());
    }

    declarations
}

fn declarations_of(block: &lightningcss::declaration::DeclarationBlock<'_>) -> Vec<Declaration> {
    let mut out = Vec::with_capacity(block.declarations.len() + block.important_declarations.len());
    for (properties, important) in [
        (&block.declarations, false),
        (&block.important_declarations, true),
    ] {
        for property in properties {
            push_longhands(property, important, &mut out);
        }
    }
    out
}

/// Pushes a declaration as longhands with physical names, so that the cascade compares
/// `margin` with `margin-left` like a browser does. A shorthand holding `var()` cannot be split
/// before substitution: it is kept whole and split by the cascade.
fn push_longhands(property: &Property<'_>, important: bool, out: &mut Vec<Declaration>) {
    let id = property.property_id();
    if !matches!(property, Property::Unparsed(_) | Property::Custom(_))
        && let Some(longhands) = id.longhands()
    {
        for longhand in longhands {
            if let Some(property) = property.longhand(&longhand) {
                push_longhands(&property, important, out);
            }
        }
        return;
    }

    let name = match property {
        Property::Custom(custom) => custom.name.as_ref().to_string(),
        _ => id.name().to_string(),
    };
    let Ok(value) = property.value_to_css_string(PrinterOptions::default()) else {
        return;
    };

    out.push(Declaration {
        name: physical(&name).into(),
        value: value.into(),
        important,
    });
}

/// Splits a shorthand whose `var()` references were just substituted into physical longhands.
pub fn expand_shorthand(name: &str, value: &str) -> Vec<(Box<str>, Box<str>)> {
    let mut out = Vec::new();
    if let Ok(property) =
        Property::parse_string(PropertyId::from(name), value, ParserOptions::default())
    {
        push_longhands(&property, false, &mut out);
    }
    out.into_iter()
        .map(|declaration| (declaration.name, declaration.value))
        .collect()
}

/// Whether a (physical) property name is a shorthand.
pub fn is_shorthand(name: &str) -> bool {
    PropertyId::from(name).is_shorthand()
}

/// Logical properties in horizontal, left-to-right writing: the only mode ooxide lays out.
pub fn physical(name: &str) -> &str {
    if !(name.contains("inline") || name.contains("block") || name.starts_with("inset")) {
        return name;
    }
    match name {
        "margin-inline-start" => "margin-left",
        "margin-inline-end" => "margin-right",
        "margin-block-start" => "margin-top",
        "margin-block-end" => "margin-bottom",
        "padding-inline-start" => "padding-left",
        "padding-inline-end" => "padding-right",
        "padding-block-start" => "padding-top",
        "padding-block-end" => "padding-bottom",
        "border-inline-start-width" => "border-left-width",
        "border-inline-start-style" => "border-left-style",
        "border-inline-start-color" => "border-left-color",
        "border-inline-end-width" => "border-right-width",
        "border-inline-end-style" => "border-right-style",
        "border-inline-end-color" => "border-right-color",
        "border-block-start-width" => "border-top-width",
        "border-block-start-style" => "border-top-style",
        "border-block-start-color" => "border-top-color",
        "border-block-end-width" => "border-bottom-width",
        "border-block-end-style" => "border-bottom-style",
        "border-block-end-color" => "border-bottom-color",
        "inset-inline-start" => "left",
        "inset-inline-end" => "right",
        "inset-block-start" => "top",
        "inset-block-end" => "bottom",
        "inline-size" => "width",
        "block-size" => "height",
        "min-inline-size" => "min-width",
        "min-block-size" => "min-height",
        "max-inline-size" => "max-width",
        "max-block-size" => "max-height",
        _ => name,
    }
}

struct Context<'a> {
    sheet: &'a mut Sheet,
    order: u32,
}

impl Context<'_> {
    fn rules(
        &mut self,
        rules: &[CssRule<'_>],
        layer: Option<&str>,
        media: Option<&Arc<MediaExpr>>,
    ) {
        for rule in rules {
            match rule {
                CssRule::Style(style) => self.style(style, layer, media),
                CssRule::Media(media_rule) => {
                    let expr = media_list(&media_rule.query);
                    if matches!(expr, MediaExpr::Const(false)) {
                        continue;
                    }
                    let combined = match (media, expr) {
                        (_, MediaExpr::Const(true)) => media.cloned(),
                        (None, expr) => Some(Arc::new(expr)),
                        (Some(outer), expr) => {
                            Some(Arc::new(MediaExpr::All(vec![(**outer).clone(), expr])))
                        }
                    };
                    self.rules(&media_rule.rules.0, layer, combined.as_ref());
                }
                CssRule::Supports(supports) => {
                    if supported(&supports.condition) {
                        self.rules(&supports.rules.0, layer, media);
                    }
                }
                CssRule::LayerStatement(statement) => {
                    for name in &statement.names {
                        self.layer_index(&qualified_layer(layer, &layer_name(name)));
                    }
                }
                CssRule::LayerBlock(block) => {
                    let name = match &block.name {
                        Some(name) => qualified_layer(layer, &layer_name(name)),
                        None => qualified_layer(layer, &format!("anonymous-{}", self.order)),
                    };
                    self.layer_index(&name);
                    self.rules(&block.rules.0, Some(&name), media);
                }
                CssRule::Page(page) => self.page(page),
                CssRule::FontFace(font_face) => self.font_face(font_face),
                CssRule::Property(property) => {
                    let initial = property
                        .initial_value
                        .as_ref()
                        .and_then(|value| value.to_css_string(PrinterOptions::default()).ok());
                    self.sheet.properties.push(RegisteredProperty {
                        name: property.name.as_ref().to_string(),
                        inherits: property.inherits,
                        initial,
                    });
                }
                CssRule::Import(_) => self
                    .sheet
                    .warnings
                    .push("@import is not followed: pass every stylesheet in the document".into()),
                // Container queries, scopes, animations and the rest do not apply to a printed
                // document, or cannot be evaluated without a layout.
                _ => {}
            }
        }
    }

    fn layer_index(&mut self, name: &str) -> u32 {
        if let Some(index) = self.sheet.layers.iter().position(|layer| layer == name) {
            return index as u32;
        }
        self.sheet.layers.push(name.to_string());
        (self.sheet.layers.len() - 1) as u32
    }

    fn style(
        &mut self,
        style: &lightningcss::rules::style::StyleRule<'_>,
        layer: Option<&str>,
        media: Option<&Arc<MediaExpr>>,
    ) {
        let declarations: Arc<[Declaration]> = declarations_of(&style.declarations).into();
        if declarations.is_empty() {
            return;
        }
        let layer = layer.map(|name| self.layer_index(name));

        for selector in &style.selectors.0 {
            let Ok(text) = selector.to_css_string(PrinterOptions::default()) else {
                continue;
            };
            let (text, pseudo) = match split_pseudo_element(&text) {
                Some(split) => split,
                None => continue,
            };
            // Selectors that cannot match a printed document (`:hover`, `:focus` …) fail to parse here.
            let Ok(parsed) = scraper::Selector::parse(text) else {
                continue;
            };

            self.order += 1;
            self.sheet.rules.push(Rule {
                selector: parsed,
                key: rule_key(selector),
                specificity: selector.specificity(),
                pseudo,
                layer,
                media: media.cloned(),
                declarations: declarations.clone(),
                order: self.order,
            });
        }
    }

    fn page(&mut self, page: &lightningcss::rules::page::PageRule<'_>) {
        let selectors: Vec<Option<String>> = if page.selectors.is_empty() {
            vec![None]
        } else {
            page.selectors
                .iter()
                .map(|selector| {
                    let pseudo = selector
                        .pseudo_classes
                        .first()
                        .and_then(|pseudo| pseudo.to_css_string(PrinterOptions::default()).ok());
                    pseudo.or_else(|| selector.name.as_ref().map(|name| name.to_string()))
                })
                .collect()
        };

        let declarations = declarations_of(&page.declarations);
        let margin_boxes: Vec<(String, Vec<Declaration>)> = page
            .rules
            .iter()
            .filter_map(|rule| {
                let name = rule
                    .margin_box
                    .to_css_string(PrinterOptions::default())
                    .ok()?;
                Some((name, declarations_of(&rule.declarations)))
            })
            .collect();

        for selector in selectors {
            self.sheet.pages.push(PageRule {
                selector: selector.map(|name| name.trim_start_matches(':').to_string()),
                declarations: declarations.clone(),
                margin_boxes: margin_boxes.clone(),
            });
        }
    }

    fn font_face(&mut self, rule: &lightningcss::rules::font_face::FontFaceRule<'_>) {
        use lightningcss::rules::font_face::{FontFaceProperty, Source};

        let mut face = FontFace {
            family: String::new(),
            urls: Vec::new(),
            bold: false,
            italic: false,
        };
        for property in &rule.properties {
            match property {
                FontFaceProperty::FontFamily(family) => {
                    face.family = family
                        .to_css_string(PrinterOptions::default())
                        .unwrap_or_default();
                    face.family = face.family.trim_matches(['"', '\'']).to_string();
                }
                FontFaceProperty::Source(sources) => {
                    for source in sources {
                        if let Source::Url(url) = source {
                            face.urls.push(url.url.url.to_string());
                        }
                    }
                }
                FontFaceProperty::FontWeight(weight) => {
                    let text = weight
                        .to_css_string(PrinterOptions::default())
                        .unwrap_or_default();
                    face.bold = text
                        .split_whitespace()
                        .next()
                        .map(|first| {
                            first == "bold"
                                || first.parse::<f32>().is_ok_and(|weight| weight >= 600.0)
                        })
                        .unwrap_or(false);
                }
                FontFaceProperty::FontStyle(style) => {
                    let text = style
                        .to_css_string(PrinterOptions::default())
                        .unwrap_or_default();
                    face.italic = text.starts_with("italic") || text.starts_with("oblique");
                }
                _ => {}
            }
        }

        if !face.family.is_empty() && !face.urls.is_empty() {
            self.sheet.font_faces.push(face);
        }
    }
}

fn layer_name(name: &lightningcss::rules::layer::LayerName<'_>) -> String {
    name.0
        .iter()
        .map(|part| part.as_ref())
        .collect::<Vec<_>>()
        .join(".")
}

fn qualified_layer(parent: Option<&str>, name: &str) -> String {
    match parent {
        Some(parent) => format!("{parent}.{name}"),
        None => name.to_string(),
    }
}

/// Splits a trailing `::before`, `::after` or `::marker` off a selector. Returns `None` for
/// other pseudo-elements, which never produce document content.
fn split_pseudo_element(text: &str) -> Option<(&str, PseudoElement)> {
    for (suffixes, pseudo) in [
        (["::before", ":before"], PseudoElement::Before),
        (["::after", ":after"], PseudoElement::After),
        (["::marker", "::marker"], PseudoElement::Marker),
        (
            ["::first-letter", ":first-letter"],
            PseudoElement::FirstLetter,
        ),
    ] {
        for suffix in suffixes {
            if let Some(base) = text.strip_suffix(suffix) {
                let base = if base.is_empty() || base.ends_with(' ') || base.ends_with('>') {
                    // `::before` alone, or `.a > ::before`, applies to any element.
                    return Some((leak_universal(base), pseudo));
                } else {
                    base
                };
                return Some((base, pseudo));
            }
        }
    }

    if text.contains("::") || text.contains(":-webkit-") || text.contains(":-moz-") {
        return None;
    }

    Some((text, PseudoElement::None))
}

/// `.a > ::before` → `.a > *`. The few selectors that need it are interned for the process.
fn leak_universal(base: &str) -> &'static str {
    static INTERNED: OnceLock<Mutex<HashMap<String, &'static str>>> = OnceLock::new();
    let interned = INTERNED.get_or_init(|| Mutex::new(HashMap::new()));
    let mut interned = interned
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(found) = interned.get(base) {
        return found;
    }
    let text: &'static str = Box::leak(format!("{base}*").into_boxed_str());
    interned.insert(base.to_string(), text);
    text
}

fn rule_key(selector: &lightningcss::selector::Selector<'_>) -> RuleKey {
    use lightningcss::selector::{Combinator, Component};

    let mut key = RuleKey::Universal;
    let mut iter = selector.iter();
    loop {
        for component in iter.by_ref() {
            match component {
                Component::ID(id) => return RuleKey::Id(id.0.as_ref().into()),
                Component::Class(class) => key = RuleKey::Class(class.0.as_ref().into()),
                Component::LocalName(name) if !matches!(key, RuleKey::Class(_)) => {
                    key = RuleKey::Tag(name.lower_name.0.as_ref().to_ascii_lowercase().into());
                }
                _ => {}
            }
        }
        // `p::before`: the pseudo-element is a compound of its own, keyed by its originating element.
        match iter.next_sequence() {
            Some(Combinator::PseudoElement) if matches!(key, RuleKey::Universal) => continue,
            _ => return key,
        }
    }
}

fn media_list(list: &MediaList<'_>) -> MediaExpr {
    if list.media_queries.is_empty() {
        return MediaExpr::Const(true);
    }
    simplify(MediaExpr::Any(
        list.media_queries.iter().map(media_query).collect(),
    ))
}

fn media_query(query: &MediaQuery<'_>) -> MediaExpr {
    let type_matches = match &query.media_type {
        MediaType::All | MediaType::Print => true,
        MediaType::Screen | MediaType::Custom(_) => false,
    };
    let mut expr = MediaExpr::Const(type_matches);
    if let Some(condition) = &query.condition {
        expr = MediaExpr::All(vec![expr, media_condition(condition)]);
    }
    if matches!(query.qualifier, Some(Qualifier::Not)) {
        expr = MediaExpr::Not(Box::new(expr));
    }
    simplify(expr)
}

fn media_condition(condition: &MediaCondition<'_>) -> MediaExpr {
    match condition {
        MediaCondition::Feature(feature) => media_feature(feature),
        MediaCondition::Not(inner) => MediaExpr::Not(Box::new(media_condition(inner))),
        MediaCondition::Operation {
            operator,
            conditions,
        } => {
            let inner = conditions.iter().map(media_condition).collect();
            match operator {
                Operator::And => MediaExpr::All(inner),
                Operator::Or => MediaExpr::Any(inner),
            }
        }
        _ => MediaExpr::Const(false),
    }
}

/// `400px < width` reads as `width > 400px`.
fn flipped(operator: MediaFeatureComparison) -> MediaFeatureComparison {
    match operator {
        MediaFeatureComparison::GreaterThan => MediaFeatureComparison::LessThan,
        MediaFeatureComparison::GreaterThanEqual => MediaFeatureComparison::LessThanEqual,
        MediaFeatureComparison::LessThan => MediaFeatureComparison::GreaterThan,
        MediaFeatureComparison::LessThanEqual => MediaFeatureComparison::GreaterThanEqual,
        MediaFeatureComparison::Equal => MediaFeatureComparison::Equal,
    }
}

fn media_feature(feature: &QueryFeature<'_, MediaFeatureId>) -> MediaExpr {
    let (name, comparisons): (
        &MediaFeatureName<'_, MediaFeatureId>,
        Vec<(MediaFeatureComparison, &MediaFeatureValue<'_>)>,
    ) = match feature {
        QueryFeature::Plain { name, value } => (name, vec![(MediaFeatureComparison::Equal, value)]),
        QueryFeature::Range {
            name,
            operator,
            value,
        } => (name, vec![(*operator, value)]),
        QueryFeature::Interval {
            name,
            start,
            start_operator,
            end,
            end_operator,
        } => (
            name,
            vec![(flipped(*start_operator), start), (*end_operator, end)],
        ),
        QueryFeature::Boolean { name } => {
            return MediaExpr::Const(matches!(
                name,
                MediaFeatureName::Standard(
                    MediaFeatureId::Color | MediaFeatureId::Width | MediaFeatureId::Height
                )
            ));
        }
    };

    let MediaFeatureName::Standard(id) = name else {
        return MediaExpr::Const(false);
    };

    let parts: Vec<MediaExpr> = comparisons
        .into_iter()
        .map(|(operator, value)| match (id, value) {
            (MediaFeatureId::Width, MediaFeatureValue::Length(length)) => {
                MediaExpr::Width(operator, media_px(length))
            }
            (MediaFeatureId::Height, MediaFeatureValue::Length(length)) => {
                MediaExpr::Height(operator, media_px(length))
            }
            (_, MediaFeatureValue::Ident(ident)) => MediaExpr::Const(matches!(
                (id, ident.0.as_ref()),
                (MediaFeatureId::Orientation, "portrait")
                    | (MediaFeatureId::PrefersColorScheme, "light")
                    | (MediaFeatureId::PrefersReducedMotion, "reduce")
                    | (MediaFeatureId::Hover, "none")
                    | (MediaFeatureId::AnyHover, "none")
                    | (MediaFeatureId::Pointer, "none")
                    | (MediaFeatureId::AnyPointer, "none")
                    | (MediaFeatureId::Scan, "progressive")
            )),
            _ => MediaExpr::Const(false),
        })
        .collect();

    MediaExpr::All(parts)
}

/// Media query lengths: `em` and `rem` are the initial font size, 16px.
fn media_px(length: &lightningcss::values::length::Length) -> f32 {
    use lightningcss::values::length::Length;
    let Length::Value(value) = length else {
        return 0.0;
    };
    let (number, unit) = value.to_unit_value();
    match unit {
        "em" | "rem" => number * 16.0,
        _ => value.to_px().unwrap_or(0.0),
    }
}

fn simplify(expr: MediaExpr) -> MediaExpr {
    match expr {
        MediaExpr::Not(inner) => match simplify(*inner) {
            MediaExpr::Const(value) => MediaExpr::Const(!value),
            other => MediaExpr::Not(Box::new(other)),
        },
        MediaExpr::All(parts) => {
            let mut kept = Vec::new();
            for part in parts.into_iter().map(simplify) {
                match part {
                    MediaExpr::Const(false) => return MediaExpr::Const(false),
                    MediaExpr::Const(true) => {}
                    other => kept.push(other),
                }
            }
            match kept.len() {
                0 => MediaExpr::Const(true),
                1 => kept.pop().unwrap_or(MediaExpr::Const(true)),
                _ => MediaExpr::All(kept),
            }
        }
        MediaExpr::Any(parts) => {
            let mut kept = Vec::new();
            for part in parts.into_iter().map(simplify) {
                match part {
                    MediaExpr::Const(true) => return MediaExpr::Const(true),
                    MediaExpr::Const(false) => {}
                    other => kept.push(other),
                }
            }
            match kept.len() {
                0 => MediaExpr::Const(false),
                1 => kept.pop().unwrap_or(MediaExpr::Const(false)),
                _ => MediaExpr::Any(kept),
            }
        }
        other => other,
    }
}

/// `@supports`: a declaration is supported when lightningcss understands it, which covers
/// everything ooxide resolves itself (colors, `color-mix()`, `calc()` …).
fn supported(condition: &SupportsCondition<'_>) -> bool {
    match condition {
        SupportsCondition::Not(inner) => !supported(inner),
        SupportsCondition::And(all) => all.iter().all(supported),
        SupportsCondition::Or(any) => any.iter().any(supported),
        SupportsCondition::Declaration { property_id, value } => {
            let options = ParserOptions::default();
            matches!(
                Property::parse_string(property_id.clone(), value.as_ref(), options),
                Ok(property) if !matches!(property, Property::Unparsed(_) | Property::Custom(_))
            )
        }
        SupportsCondition::Selector(_) => true,
        _ => false,
    }
}

/// Reports compiler warnings once per document.
pub fn report(sheet: &Sheet, diagnostics: &mut Diagnostics) {
    for warning in &sheet.warnings {
        diagnostics.warn("css.stylesheet", warning.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(css: &str) -> Vec<String> {
        inline_declarations(css)
            .iter()
            .map(|declaration| format!("{}:{}", declaration.name, declaration.value))
            .collect()
    }

    #[test]
    fn shorthands_become_physical_longhands_unless_they_hold_var() {
        let border = names("border: 1px solid red");
        assert!(
            border.contains(&"border-top-width:1px".to_string()),
            "{border:?}"
        );
        assert!(
            border.contains(&"border-left-color:red".to_string()),
            "{border:?}"
        );
        assert_eq!(
            names("margin-inline: 4px"),
            vec!["margin-left:4px", "margin-right:4px"]
        );
        assert_eq!(
            names("padding-inline: var(--x)"),
            vec!["padding-inline:var(--x)"]
        );
        assert_eq!(
            expand_shorthand("padding-inline", "1rem"),
            vec![
                ("padding-left".into(), "1rem".into()),
                ("padding-right".into(), "1rem".into())
            ]
        );
    }

    #[test]
    fn nesting_layers_and_media_compile_to_flat_rules() {
        let sheet = compile(
            "@layer base, utilities; @layer utilities { .a { color: red; &:first-child { color: blue } } }
             @media (width >= 40rem) { .b { color: green } } @media screen { .c { color: red } }
             .d:hover { color: red } p::before { content: 'x' }",
        );
        assert_eq!(sheet.layers, vec!["base", "utilities"]);
        let keys: Vec<_> = sheet
            .rules
            .iter()
            .map(|rule| (rule.key.clone(), rule.pseudo))
            .collect();
        assert_eq!(
            keys,
            vec![
                (RuleKey::Class("a".into()), PseudoElement::None),
                (RuleKey::Class("a".into()), PseudoElement::None),
                (RuleKey::Class("b".into()), PseudoElement::None),
                (RuleKey::Tag("p".into()), PseudoElement::Before),
            ]
        );
        assert!(
            sheet.rules[2]
                .media
                .as_ref()
                .unwrap()
                .matches((700.0, 1000.0))
        );
        assert!(
            !sheet.rules[2]
                .media
                .as_ref()
                .unwrap()
                .matches((600.0, 1000.0))
        );
    }
}
