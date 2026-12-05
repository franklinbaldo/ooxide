//! The cascade: which declaration wins for each property of each element.
//!
//! Rules are indexed by the id, class or tag of their rightmost compound selector, so an element
//! only tests the few rules that can match it. Winning declarations are picked with the CSS
//! cascade order (origin and importance, style attribute, layers, specificity, source order),
//! then `var()` references are substituted and the result is computed.

use crate::computed::{self, ComputedStyle};
use crate::css::{self, Declaration, PseudoElement, RegisteredProperty, RuleKey, Sheet};
use rustc_hash::FxHashMap as HashMap;
use scraper::ElementRef;
use std::sync::Arc;

/// The browser defaults ooxide starts from, written as CSS.
const USER_AGENT_CSS: &str = include_str!("user-agent.css");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    UserAgent,
    Author,
}

struct Entry {
    sheet: Arc<Sheet>,
    origin: Origin,
    /// Cascade rank of each of the sheet's layers, across every author sheet.
    layer_ranks: Vec<u32>,
}

#[derive(Debug, Clone, Copy)]
struct RuleRef {
    sheet: u16,
    rule: u32,
}

#[derive(Default)]
struct Index {
    id: HashMap<Box<str>, Vec<RuleRef>>,
    class: HashMap<Box<str>, Vec<RuleRef>>,
    tag: HashMap<Box<str>, Vec<RuleRef>>,
    universal: Vec<RuleRef>,
}

/// Where a declaration stands in the cascade; the greatest wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Priority {
    tier: u8,
    layer: u32,
    specificity: u32,
    sheet: u16,
    order: u32,
}

const UA_NORMAL: u8 = 0;
const AUTHOR_NORMAL: u8 = 1;
const STYLE_ATTRIBUTE: u8 = 2;
const AUTHOR_IMPORTANT: u8 = 3;
const STYLE_ATTRIBUTE_IMPORTANT: u8 = 4;
const UA_IMPORTANT: u8 = 5;

/// Custom properties of an element. Inherited ones are shared with descendants until one of
/// them declares its own; registered non-inherited ones (`@property … { inherits: false }`,
/// most of Tailwind's `--tw-*`) live on the element only.
#[derive(Debug, Clone, Default)]
pub struct Vars {
    inherited: Arc<HashMap<Arc<str>, Arc<str>>>,
    own: HashMap<Arc<str>, Arc<str>>,
}

/// The styles of an element and of its generated boxes.
#[derive(Debug, Clone)]
pub struct Styled {
    pub style: ComputedStyle,
    pub before: Option<ComputedStyle>,
    pub after: Option<ComputedStyle>,
    pub marker: Option<ComputedStyle>,
    pub first_letter: Option<ComputedStyle>,
    pub vars: Vars,
}

impl Styled {
    /// The parent of the root element.
    pub fn initial() -> Styled {
        Styled {
            style: ComputedStyle::initial(),
            before: None,
            after: None,
            marker: None,
            first_letter: None,
            vars: Vars::default(),
        }
    }
}

pub struct Styler {
    entries: Vec<Entry>,
    index: Index,
    registered: HashMap<Arc<str>, RegisteredProperty>,
    viewport: (f32, f32),
    root_font_size: std::cell::Cell<f32>,
}

#[derive(Clone, Copy)]
enum Value<'a> {
    Plain(&'a str),
    /// A longhand set by a shorthand holding `var()`, split once substituted.
    FromShorthand(&'a str, &'a str),
}

/// Longhands of a shorthand split after `var()` substitution.
type Longhands = Vec<(Box<str>, Box<str>)>;

type Winners<'a> = HashMap<&'a str, (Priority, Value<'a>)>;

impl Styler {
    /// `author` sheets in document order; `viewport` is the page content box, in CSS px.
    pub fn new(author: Vec<Arc<Sheet>>, viewport: (f32, f32)) -> Styler {
        let mut sheets = vec![(css::compile(USER_AGENT_CSS), Origin::UserAgent)];
        sheets.extend(author.into_iter().map(|sheet| (sheet, Origin::Author)));

        let ranks = layer_ranks(
            sheets
                .iter()
                .filter(|(_, origin)| *origin == Origin::Author)
                .map(|(sheet, _)| sheet),
        );

        let mut index = Index::default();
        let mut registered = HashMap::default();
        let mut entries = Vec::with_capacity(sheets.len());

        for (position, (sheet, origin)) in sheets.into_iter().enumerate() {
            for (number, rule) in sheet.rules.iter().enumerate() {
                let reference = RuleRef {
                    sheet: position as u16,
                    rule: number as u32,
                };
                match &rule.key {
                    RuleKey::Id(id) => index.id.entry(id.clone()).or_default().push(reference),
                    RuleKey::Class(class) => index
                        .class
                        .entry(class.clone())
                        .or_default()
                        .push(reference),
                    RuleKey::Tag(tag) => index.tag.entry(tag.clone()).or_default().push(reference),
                    RuleKey::Universal => index.universal.push(reference),
                }
            }
            for property in &sheet.properties {
                registered.insert(Arc::from(property.name.as_str()), property.clone());
            }
            let layer_ranks = sheet
                .layers
                .iter()
                .map(|name| ranks.get(name).copied().unwrap_or(0))
                .collect();
            entries.push(Entry {
                sheet,
                origin,
                layer_ranks,
            });
        }

        Styler {
            entries,
            index,
            registered,
            viewport,
            root_font_size: std::cell::Cell::new(16.0),
        }
    }

    pub fn viewport(&self) -> (f32, f32) {
        self.viewport
    }

    /// Styles `element`, whose parent has `parent` styles (`Styled::initial()` for the root).
    /// The style of an anonymous box inside `parent`: inherited properties only.
    pub fn style_anonymous(&self, parent: &Styled) -> Styled {
        Styled {
            style: ComputedStyle::inherit_from(&parent.style),
            before: None,
            after: None,
            marker: None,
            first_letter: None,
            vars: parent.vars.clone(),
        }
    }

    pub fn style(&self, element: ElementRef<'_>, parent: &Styled, is_root: bool) -> Styled {
        let hints = presentational_hints(element);
        let inline = element.value().attr("style").map(css::inline_declarations);

        let mut matched: Vec<(PseudoElement, Priority, &[Declaration])> = Vec::new();
        self.for_each_candidate(element, |reference| {
            let entry = &self.entries[reference.sheet as usize];
            let rule = &entry.sheet.rules[reference.rule as usize];
            if rule
                .media
                .as_ref()
                .is_some_and(|media| !media.matches(self.viewport))
                || !rule.selector.matches(&element)
            {
                return;
            }
            let priority = Priority {
                tier: 0,
                layer: match rule.layer {
                    Some(layer) => entry.layer_ranks[layer as usize] + 1,
                    None => u32::MAX,
                },
                specificity: rule.specificity,
                sheet: reference.sheet,
                order: rule.order,
            };
            matched.push((rule.pseudo, priority, &rule.declarations));
        });

        let mut winners: [Winners<'_>; 5] = Default::default();

        // Presentational hints: author level, below every author rule.
        for declaration in hints.iter().flatten() {
            let priority = Priority {
                tier: AUTHOR_NORMAL,
                layer: 0,
                specificity: 0,
                sheet: 1,
                order: 0,
            };
            insert(&mut winners[0], declaration, priority);
        }
        for (pseudo, priority, declarations) in &matched {
            let origin = self.entries[priority.sheet as usize].origin;
            let slot = match pseudo {
                PseudoElement::None => 0,
                PseudoElement::Before => 1,
                PseudoElement::After => 2,
                PseudoElement::Marker => 3,
                PseudoElement::FirstLetter => 4,
            };
            for declaration in declarations.iter() {
                let mut priority = *priority;
                priority.tier = match (origin, declaration.important) {
                    (Origin::UserAgent, false) => UA_NORMAL,
                    (Origin::UserAgent, true) => UA_IMPORTANT,
                    (Origin::Author, false) => AUTHOR_NORMAL,
                    (Origin::Author, true) => {
                        // Important declarations reverse the layer order: earlier layers win,
                        // and unlayered ones lose to every layer.
                        priority.layer = u32::MAX - priority.layer;
                        AUTHOR_IMPORTANT
                    }
                };
                insert(&mut winners[slot], declaration, priority);
            }
        }
        for declaration in inline.iter().flat_map(|inline| inline.iter()) {
            let tier = if declaration.important {
                STYLE_ATTRIBUTE_IMPORTANT
            } else {
                STYLE_ATTRIBUTE
            };
            insert(
                &mut winners[0],
                declaration,
                Priority {
                    tier,
                    layer: 0,
                    specificity: 0,
                    sheet: 0,
                    order: 0,
                },
            );
        }

        let [own, before, after, marker, first_letter] = winners;
        let (style, vars) = self.compute(&own, &parent.style, &parent.vars);
        if is_root {
            self.root_font_size.set(style.font_size);
        }

        let generated = |winners: &Winners<'_>, needs_content: bool| -> Option<ComputedStyle> {
            if winners.is_empty() {
                return None;
            }
            if needs_content {
                let content = winners.get("content")?;
                if matches!(content.1, Value::Plain("none" | "normal")) {
                    return None;
                }
            }
            Some(self.compute(winners, &style, &vars).0)
        };
        let before = generated(&before, true);
        let after = generated(&after, true);
        let marker = generated(&marker, false);
        let first_letter = generated(&first_letter, false);

        Styled {
            style,
            before,
            after,
            marker,
            first_letter,
            vars,
        }
    }

    fn for_each_candidate(&self, element: ElementRef<'_>, mut visit: impl FnMut(RuleRef)) {
        let value = element.value();
        if let Some(id) = value.id()
            && let Some(rules) = self.index.id.get(id)
        {
            rules.iter().for_each(|reference| visit(*reference));
        }
        let mut seen: Vec<&str> = Vec::new();
        for class in value.classes() {
            if seen.contains(&class) {
                continue;
            }
            seen.push(class);
            if let Some(rules) = self.index.class.get(class) {
                rules.iter().for_each(|reference| visit(*reference));
            }
        }
        if let Some(rules) = self.index.tag.get(value.name()) {
            rules.iter().for_each(|reference| visit(*reference));
        }
        self.index
            .universal
            .iter()
            .for_each(|reference| visit(*reference));
    }

    fn compute(
        &self,
        winners: &Winners<'_>,
        parent: &ComputedStyle,
        parent_vars: &Vars,
    ) -> (ComputedStyle, Vars) {
        let vars = self.custom_properties(winners, parent_vars);
        let lookup = |name: &str| self.lookup(&vars, name);

        let mut declared: HashMap<Box<str>, Box<str>> =
            HashMap::with_capacity_and_hasher(winners.len(), Default::default());
        let mut split: HashMap<&str, Longhands> = HashMap::default();

        for (name, (_, value)) in winners {
            if name.starts_with("--") {
                continue;
            }
            let resolved: Option<Box<str>> = match value {
                Value::Plain(value) if value.contains("var(") => {
                    substitute(value, &lookup, 0).map(Into::into)
                }
                Value::Plain(value) => Some((*value).into()),
                Value::FromShorthand(_, value) if is_wide_keyword(value) => Some((*value).into()),
                Value::FromShorthand(shorthand, value) => {
                    let longhands = split.entry(shorthand).or_insert_with(|| {
                        substitute(value, &lookup, 0)
                            .map(|value| css::expand_shorthand(shorthand, &value))
                            .unwrap_or_default()
                    });
                    longhands
                        .iter()
                        .find(|(longhand, _)| &**longhand == *name)
                        .map(|(_, value)| value.clone())
                }
            };
            // A declaration invalid at computed-value time behaves as `unset`.
            declared.insert((*name).into(), resolved.unwrap_or_else(|| "unset".into()));
        }

        let style = computed::compute(&declared, parent, self.root_font_size.get(), self.viewport);
        (style, vars)
    }

    fn custom_properties(&self, winners: &Winners<'_>, parent: &Vars) -> Vars {
        let mut vars = Vars {
            inherited: parent.inherited.clone(),
            own: HashMap::default(),
        };
        let declared: HashMap<&str, &str> = winners
            .iter()
            .filter(|(name, _)| name.starts_with("--"))
            .filter_map(|(name, (_, value))| match value {
                Value::Plain(value) => Some((*name, *value)),
                Value::FromShorthand(..) => None,
            })
            .collect();
        if declared.is_empty() {
            return vars;
        }

        for (name, raw) in &declared {
            let value = resolve_custom(name, raw, &declared, parent, self, 0);
            let inherits = self
                .registered
                .get(*name)
                .is_none_or(|property| property.inherits);
            let key: Arc<str> = Arc::from(*name);
            match (value, inherits) {
                (Some(value), true) => {
                    Arc::make_mut(&mut vars.inherited).insert(key, Arc::from(value));
                }
                (Some(value), false) => {
                    vars.own.insert(key, Arc::from(value));
                }
                (None, true) => {
                    if vars.inherited.contains_key(*name) {
                        Arc::make_mut(&mut vars.inherited).remove(*name);
                    }
                }
                (None, false) => {}
            }
        }
        vars
    }

    fn lookup(&self, vars: &Vars, name: &str) -> Option<Arc<str>> {
        if let Some(value) = vars.own.get(name).or_else(|| vars.inherited.get(name)) {
            return Some(value.clone());
        }
        let registered = self.registered.get(name)?;
        registered.initial.as_deref().map(Arc::from)
    }
}

/// The value of custom property `name` declared as `raw` on an element.
fn resolve_custom(
    name: &str,
    raw: &str,
    declared: &HashMap<&str, &str>,
    parent: &Vars,
    styler: &Styler,
    depth: u8,
) -> Option<String> {
    let registered_initial = || {
        styler
            .registered
            .get(name)
            .and_then(|property| property.initial.clone())
    };
    let parent_value = || {
        parent
            .own
            .get(name)
            .or_else(|| parent.inherited.get(name))
            .map(|value| value.to_string())
    };
    match raw.trim() {
        "initial" => return registered_initial(),
        "inherit" => return parent_value(),
        "unset" | "revert" | "revert-layer" => {
            return if inherits(styler, name) {
                parent_value()
            } else {
                registered_initial()
            };
        }
        _ => {}
    }
    if !raw.contains("var(") {
        return Some(raw.to_string());
    }
    let lookup = |reference: &str| -> Option<Arc<str>> {
        if reference == name || depth > 16 {
            return None;
        }
        if let Some(other) = declared.get(reference) {
            return resolve_custom(reference, other, declared, parent, styler, depth + 1)
                .map(Arc::from);
        }
        let inherited = if inherits(styler, reference) {
            parent.inherited.get(reference).cloned()
        } else {
            None
        };
        inherited.or_else(|| {
            styler
                .registered
                .get(reference)
                .and_then(|property| property.initial.as_deref())
                .map(Arc::from)
        })
    };
    substitute(raw, &lookup, 0)
}

fn inherits(styler: &Styler, name: &str) -> bool {
    styler
        .registered
        .get(name)
        .is_none_or(|property| property.inherits)
}

fn insert<'a>(winners: &mut Winners<'a>, declaration: &'a Declaration, priority: Priority) {
    let name: &str = &declaration.name;
    if !name.starts_with("--") && css::is_shorthand(name) {
        for longhand in shorthand_longhands(name) {
            let value = Value::FromShorthand(name, &declaration.value);
            keep_greatest(winners, longhand, priority, value);
        }
        return;
    }
    keep_greatest(winners, name, priority, Value::Plain(&declaration.value));
}

fn keep_greatest<'a>(
    winners: &mut Winners<'a>,
    name: &'a str,
    priority: Priority,
    value: Value<'a>,
) {
    match winners.get(name) {
        Some((current, _)) if *current > priority => {}
        _ => {
            winners.insert(name, (priority, value));
        }
    }
}

/// The physical longhands a shorthand sets, interned for the process.
/// `inherit`, `initial`, `unset` or `revert`: valid for every longhand of a shorthand.
fn is_wide_keyword(value: &str) -> bool {
    ["inherit", "initial", "unset", "revert", "revert-layer"]
        .iter()
        .any(|keyword| value.eq_ignore_ascii_case(keyword))
}

fn shorthand_longhands(name: &str) -> &'static [&'static str] {
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, &'static [&'static str]>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::default()));
    let mut cache = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(found) = cache.get(name) {
        return found;
    }

    fn collect(id: lightningcss::properties::PropertyId<'_>, out: &mut Vec<&'static str>) {
        match id.longhands() {
            Some(longhands) => longhands
                .into_iter()
                .for_each(|longhand| collect(longhand, out)),
            None => {
                let name = css::physical(id.name());
                if !out.contains(&name) {
                    out.push(Box::leak(name.to_string().into_boxed_str()));
                }
            }
        }
    }
    let mut out = Vec::new();
    collect(lightningcss::properties::PropertyId::from(name), &mut out);
    let out: &'static [&'static str] = Box::leak(out.into_boxed_slice());
    cache.insert(name.to_string(), out);
    out
}

/// Replaces every `var(--name, fallback)` in `value`. `None` when a reference has no value and
/// no fallback: the declaration is then invalid at computed-value time.
pub fn substitute(
    value: &str,
    lookup: &dyn Fn(&str) -> Option<Arc<str>>,
    depth: u8,
) -> Option<String> {
    if depth > 16 {
        return None;
    }
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find("var(") {
        out.push_str(&rest[..start]);
        let inner_start = start + 4;
        let end = matching_paren(rest, inner_start)?;
        let inner = &rest[inner_start..end];
        let (name, fallback) = match top_level_comma(inner) {
            Some(comma) => (inner[..comma].trim(), Some(&inner[comma + 1..])),
            None => (inner.trim(), None),
        };
        let replacement = match lookup(name) {
            Some(found) => substitute(&found, lookup, depth + 1)?,
            None => substitute(fallback?.trim(), lookup, depth + 1)?,
        };
        out.push_str(&replacement);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

fn matching_paren(text: &str, from: usize) -> Option<usize> {
    let mut depth = 1;
    for (offset, character) in text[from..].char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(from + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn top_level_comma(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (offset, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => return Some(offset),
            _ => {}
        }
    }
    None
}

/// Cascade rank of every author layer: a layer comes after the layers declared before it,
/// and nested layers come before the rules of their parent.
fn layer_ranks<'a>(sheets: impl Iterator<Item = &'a Arc<Sheet>>) -> HashMap<String, u32> {
    let mut names: Vec<String> = Vec::new();
    for sheet in sheets {
        for name in &sheet.layers {
            let mut prefix = String::new();
            for part in name.split('.') {
                if !prefix.is_empty() {
                    prefix.push('.');
                }
                prefix.push_str(part);
                if !names.contains(&prefix) {
                    names.push(prefix.clone());
                }
            }
        }
    }

    fn visit(parent: Option<&str>, names: &[String], ranks: &mut HashMap<String, u32>) {
        for name in names {
            let own_parent = name.rsplit_once('.').map(|(parent, _)| parent);
            if own_parent == parent {
                visit(Some(name), names, ranks);
                let rank = ranks.len() as u32;
                ranks.insert(name.clone(), rank);
            }
        }
    }
    let mut ranks = HashMap::default();
    visit(None, &names, &mut ranks);
    ranks
}

/// HTML attributes that style an element (`bgcolor`, `width`, `align` …), as declarations.
fn presentational_hints(element: ElementRef<'_>) -> Option<Vec<Declaration>> {
    let value = element.value();
    let mut hints = Vec::new();
    let mut push = |name: &str, text: String| {
        hints.push(Declaration {
            name: name.into(),
            value: text.into(),
            important: false,
        });
    };
    let dimension = |text: &str| -> Option<String> {
        let text = text.trim();
        if let Some(percent) = text.strip_suffix('%') {
            return percent
                .trim()
                .parse::<f32>()
                .ok()
                .map(|number| format!("{number}%"));
        }
        let number: f32 = text.trim_end_matches("px").trim().parse().ok()?;
        Some(format!("{number}px"))
    };
    let tag = value.name();

    for (name, text) in value.attrs() {
        match (name, tag) {
            ("bgcolor", _) => push("background-color", text.to_string()),
            (
                "width",
                "td" | "th" | "table" | "img" | "col" | "colgroup" | "hr" | "svg" | "canvas",
            ) => {
                if let Some(length) = dimension(text) {
                    push("width", length);
                }
            }
            ("height", "td" | "th" | "tr" | "table" | "img" | "svg" | "canvas") => {
                if let Some(length) = dimension(text) {
                    push("height", length);
                }
            }
            ("align", "table") => match text.to_ascii_lowercase().as_str() {
                "center" => {
                    push("margin-left", "auto".into());
                    push("margin-right", "auto".into());
                }
                "right" => push("margin-left", "auto".into()),
                _ => {}
            },
            ("align", "img") => match text.to_ascii_lowercase().as_str() {
                side @ ("left" | "right") => push("float", side.into()),
                "middle" | "center" => push("vertical-align", "middle".into()),
                "top" | "bottom" => push("vertical-align", text.to_ascii_lowercase()),
                _ => {}
            },
            ("align", _) => {
                let align = text.to_ascii_lowercase();
                if matches!(align.as_str(), "left" | "right" | "center" | "justify") {
                    push("text-align", align);
                }
            }
            ("valign", _) => {
                let align = text.to_ascii_lowercase();
                if matches!(align.as_str(), "top" | "middle" | "bottom" | "baseline") {
                    push("vertical-align", align);
                }
            }
            ("color", "font") => push("color", text.to_string()),
            ("face", "font") => push("font-family", text.to_string()),
            ("size", "font") => {
                let size = match text.trim() {
                    "1" | "-2" => "x-small",
                    "2" | "-1" => "small",
                    "3" => "medium",
                    "4" | "+1" => "large",
                    "5" | "+2" => "x-large",
                    "6" | "+3" => "xx-large",
                    "7" | "+4" => "xxx-large",
                    _ => continue,
                };
                push("font-size", size.into());
            }
            ("border", "table") => {
                let width = text.trim().parse::<f32>().unwrap_or(1.0);
                for side in ["top", "right", "bottom", "left"] {
                    push(&format!("border-{side}-width"), format!("{width}px"));
                    push(
                        &format!("border-{side}-style"),
                        if width > 0.0 { "outset" } else { "none" }.into(),
                    );
                }
            }
            ("cellspacing", "table") => {
                if let Some(length) = dimension(text) {
                    push("border-spacing", length);
                }
            }
            ("nowrap", "td" | "th") => push("white-space", "nowrap".into()),
            ("type", "ol" | "li") => {
                let kind = match text {
                    "1" => "decimal",
                    "a" => "lower-alpha",
                    "A" => "upper-alpha",
                    "i" => "lower-roman",
                    "I" => "upper-roman",
                    "disc" | "circle" | "square" => text,
                    _ => continue,
                };
                push("list-style-type", kind.into());
            }
            _ => {}
        }
    }

    // `<table border>` also draws cell borders; `cellpadding` pads the cells.
    if matches!(tag, "td" | "th")
        && let Some(table) = element
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|ancestor| ancestor.value().name() == "table")
    {
        if let Some(border) = table.value().attr("border")
            && border.trim().parse::<f32>().unwrap_or(1.0) > 0.0
        {
            for side in ["top", "right", "bottom", "left"] {
                push(&format!("border-{side}-width"), "1px".into());
                push(&format!("border-{side}-style"), "inset".into());
            }
        }
        if let Some(padding) = table.value().attr("cellpadding").and_then(dimension) {
            for side in ["top", "right", "bottom", "left"] {
                push(&format!("padding-{side}"), padding.clone());
            }
        }
    }

    (!hints.is_empty()).then_some(hints)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::computed::Display;
    use crate::values::Rgba;
    use scraper::{Html, Selector};

    fn style_of(html: &str, css: &str, selector: &str) -> Styled {
        let document = Html::parse_document(html);
        let styler = Styler::new(vec![css::compile(css)], (700.0, 1000.0));
        let target = document
            .select(&Selector::parse(selector).unwrap())
            .next()
            .unwrap();

        let mut chain: Vec<ElementRef<'_>> =
            target.ancestors().filter_map(ElementRef::wrap).collect();
        chain.reverse();
        chain.push(target);

        let mut styled = Styled::initial();
        for (depth, element) in chain.into_iter().enumerate() {
            styled = styler.style(element, &styled, depth == 0);
        }
        styled
    }

    fn rgb(r: u8, g: u8, b: u8) -> Rgba {
        Rgba { r, g, b, a: 1.0 }
    }

    #[test]
    fn specificity_layers_importance_and_style_attribute_decide_the_winner() {
        let css = "@layer base, utilities;
            @layer utilities { .x { color: green } p { margin-top: 3px !important } }
            @layer base { p.x { color: red } p { margin-top: 5px !important } }
            #p { color: blue } span { color: black }";
        // A later layer beats a more specific selector of an earlier one…
        assert_eq!(
            style_of(r#"<p class="x">a</p>"#, css, "p").style.color,
            rgb(0, 128, 0)
        );
        // …and unlayered rules beat every layer.
        assert_eq!(
            style_of(r#"<span class="x">a</span>"#, css, "span")
                .style
                .color,
            Rgba::BLACK
        );
        assert_eq!(
            style_of(r#"<p class="x" id="p">a</p>"#, css, "p")
                .style
                .color,
            rgb(0, 0, 255)
        );
        assert_eq!(
            style_of(r#"<p class="x" id="p" style="color: #fff">a</p>"#, css, "p")
                .style
                .color,
            Rgba::WHITE
        );
        // Important declarations of earlier layers win.
        let margin = style_of(r#"<p>a</p>"#, css, "p").style.margin[0];
        assert_eq!(
            margin,
            crate::values::LengthPctAuto::Length(crate::values::LengthPct::px(5.0))
        );
    }

    #[test]
    fn custom_properties_inherit_substitute_and_fall_back() {
        let css = "@property --tw-ring { syntax: '*'; inherits: false; initial-value: 2px }
            :root { --brand: #c2410c; --space: 0.25rem }
            div { --tw-ring: 9px; --pad: calc(var(--space) * 4) }
            p { color: var(--brand); padding-inline: var(--pad); margin-top: var(--tw-ring); margin-bottom: var(--missing, 7px); border-top-width: var(--missing) }";
        let styled = style_of("<div><p>a</p></div>", css, "p");
        assert_eq!(styled.style.color, rgb(0xc2, 0x41, 0x0c));
        assert_eq!(styled.style.padding[3].px, 16.0);
        assert_eq!(styled.style.padding[1].px, 16.0);
        // Not inherited: the registered initial value.
        assert_eq!(styled.style.margin[0].resolve(0.0), Some(2.0));
        assert_eq!(styled.style.margin[2].resolve(0.0), Some(7.0));
    }

    #[test]
    fn user_agent_defaults_and_presentational_hints_apply_below_author_rules() {
        let styled = style_of(
            "<table><tr><td bgcolor='#ff0000' width='40%'>a</td></tr></table>",
            "",
            "td",
        );
        assert_eq!(styled.style.display, Display::TableCell);
        assert_eq!(styled.style.background_color, rgb(255, 0, 0));
        assert_eq!(
            styled.style.width,
            crate::values::LengthPctAuto::Length(crate::values::LengthPct { px: 0.0, pct: 40.0 })
        );

        let styled = style_of(
            "<table><tr><td bgcolor='#ff0000'>a</td></tr></table>",
            "td { background: blue }",
            "td",
        );
        assert_eq!(styled.style.background_color, rgb(0, 0, 255));
        assert!(style_of("<h1>a</h1>", "", "h1").style.is_bold());
    }

    #[test]
    fn generated_content_is_styled_only_when_it_has_content() {
        let css = "p::before { content: '» '; color: red } p::after { color: blue }";
        let styled = style_of("<p>a</p>", css, "p");
        assert_eq!(
            styled.before.as_ref().map(|style| style.color),
            Some(rgb(255, 0, 0))
        );
        assert!(styled.after.is_none());
    }

    #[test]
    fn substitution_handles_nesting_fallbacks_and_cycles() {
        let lookup = |name: &str| -> Option<Arc<str>> {
            match name {
                "--a" => Some(Arc::from("1px")),
                "--loop" => Some(Arc::from("var(--loop)")),
                _ => None,
            }
        };
        assert_eq!(
            substitute("calc(var(--a) + var(--b, var(--a)))", &lookup, 0).as_deref(),
            Some("calc(1px + 1px)")
        );
        assert_eq!(substitute("var(--b,)", &lookup, 0).as_deref(), Some(""));
        assert_eq!(substitute("var(--b)", &lookup, 0), None);
        assert_eq!(substitute("var(--loop)", &lookup, 0), None);
    }
}
