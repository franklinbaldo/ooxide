//! `string-set` and `string()` (CSS Generated Content for Paged Media): a header showing the
//! current chapter. Word can only repeat the text of a paragraph style, with `STYLEREF`, so a
//! string set by headings of one level becomes that field.

use super::targets::Seen;
use super::{Builder, content, heading_level, is_block_level};
use crate::cascade::Styled;
use crate::computed::Display;
use crate::model::{Field, Inline, Run, RunProps};
use crate::values::{split_commas, split_top_level};
use scraper::ElementRef;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Strings {
    named: HashMap<String, Named>,
    /// Headings written with a heading style, by level.
    headings: [u32; 6],
    /// Elements met, since one may be visited twice.
    visited: HashSet<ego_tree::NodeId>,
}

struct Named {
    first: String,
    last: String,
    /// The level of the headings setting the string, when they are all of one level and set it
    /// to their text alone.
    heading: Option<u8>,
    /// How many headings of that level set it.
    count: u32,
}

impl Builder<'_> {
    /// Counts headings and applies the element's `string-set`. `direct`: the element is built
    /// as itself, so a block heading gets its Word heading style.
    pub(super) fn named_strings(&mut self, element: ElementRef<'_>, styled: &Styled, direct: bool) {
        let heading = heading_level(element.value().name()).filter(|_| {
            direct && is_block_level(&styled.style) && styled.style.display == Display::Block
        });
        if heading.is_none() && styled.style.string_set.is_none() {
            return;
        }
        if !self.strings.visited.insert(element.id()) {
            return;
        }
        if let Some(level) = heading {
            self.strings.headings[usize::from(level - 1)] += 1;
        }
        let Some(declared) = styled.style.string_set.clone() else {
            return;
        };
        let seen = self.snapshot(element, styled, direct);
        for assignment in split_commas(&declared) {
            let mut words = split_top_level(assignment).into_iter();
            let Some(name) = words.next() else { continue };
            let values: Vec<&str> = words.collect();
            if values.is_empty() {
                continue;
            }
            let value: String = values
                .iter()
                .map(|item| self.string_item(item, element, &seen))
                .collect();
            let heading = heading.filter(|_| matches!(values[..], ["content()" | "content(text)"]));
            match self.strings.named.get_mut(name) {
                Some(named) => {
                    named.last = value;
                    named.count += 1;
                    if named.heading != heading {
                        named.heading = None;
                    }
                }
                None => {
                    self.strings.named.insert(
                        name.to_string(),
                        Named {
                            first: value.clone(),
                            last: value,
                            heading,
                            count: 1,
                        },
                    );
                }
            }
        }
    }

    fn string_item(&mut self, item: &str, element: ElementRef<'_>, seen: &Seen) -> String {
        match item {
            "content()" | "content(text)" => seen.text.clone(),
            "content(before)" => seen.before.clone(),
            "content(after)" => seen.after.clone(),
            "content(first-letter)" => content::first_letter(&seen.text).to_string(),
            _ => content::text(content::generated(
                item,
                &mut content::Scope {
                    element,
                    counters: &seen.counters,
                    quote_depth: &mut self.quote_depth.clone(),
                    language: self.document.language.as_deref(),
                    diagnostics: self.diagnostics,
                },
            )),
        }
    }

    /// `string(name, position)` in a margin box: nothing when no element sets the string.
    pub(super) fn string_reference(
        &mut self,
        name: &str,
        position: &str,
        props: &RunProps,
    ) -> Option<Inline> {
        let named = self.strings.named.get(name)?;
        let Some(level) = named.heading else {
            self.diagnostics.info(
                "page.string",
                format!(
                    "string({name}) shows its first value: Word only repeats headings of one level"
                ),
            );
            return Some(Inline::Run(Run {
                text: named.first.clone(),
                props: props.clone(),
            }));
        };
        if position == "first-except" {
            self.diagnostics.info(
                "page.string",
                "string(…, first-except) shows the heading on the page that starts with it too",
            );
        }
        if named.count < self.strings.headings[usize::from(level - 1)] {
            self.diagnostics.info(
                "page.string",
                format!("string({name}) follows every level {level} heading, also those without string-set"),
            );
        }
        Some(Inline::Field {
            field: Field::StyleReference {
                style: Arc::from(format!("heading {level}")),
                last: position == "last",
            },
            result: named.last.clone(),
            props: props.clone(),
        })
    }
}
