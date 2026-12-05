//! The elements links and cross-references point to: their Word bookmarks, and what
//! `target-counter()` and `target-text()` read from them.

use super::content::{self, Counters, Piece};
use super::{Builder, LinkTargetRef, link_content};
use crate::cascade::Styled;
use crate::computed::Display;
use crate::css::Sheet;
use crate::model::*;
use crate::ooxml::xml::bookmark_name;
use scraper::{ElementRef, Html};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Word's limit on bookmark names.
const MAX_NAME: usize = 40;

struct Target {
    bookmark: Bookmark,
    /// The level of a heading, or of the first heading inside the element.
    heading: Option<u8>,
    /// Filled when the builder meets the element: it may never, as under `display: none`.
    seen: Option<Seen>,
}

struct Seen {
    counters: Counters,
    text: String,
    before: String,
    after: String,
}

/// Referenced elements, by HTML id.
#[derive(Default)]
pub(super) struct Targets(HashMap<String, Target>);

impl Targets {
    /// Finds the ids referred to by an attribute holding a fragment (`href="#id"`, or a `data-*`
    /// attribute read by `attr()`) or written in a `target-…()` value, and names their
    /// bookmarks in document order.
    pub fn collect(dom: &Html, sheets: &[Arc<Sheet>]) -> Targets {
        let mut referenced: HashSet<&str> = HashSet::new();
        for node in dom.tree.root().descendants() {
            let Some(element) = ElementRef::wrap(node) else {
                continue;
            };
            for (name, value) in element.value().attrs() {
                if (name == "href" || name.starts_with("data-"))
                    && let Some(id) = value.strip_prefix('#')
                {
                    referenced.insert(id);
                }
            }
        }
        for declaration in sheets
            .iter()
            .flat_map(|sheet| sheet.rules.iter())
            .flat_map(|rule| rule.declarations.iter())
            .filter(|declaration| {
                &*declaration.name == "content" && declaration.value.contains("target-")
            })
        {
            // Literal fragments: `target-counter("#id", page)`.
            for piece in declaration.value.split(['"', '\'', '(', ')', ',']) {
                if let Some(id) = piece.strip_prefix('#') {
                    referenced.insert(id);
                }
            }
        }

        let mut targets = HashMap::new();
        let mut names: HashSet<String> = HashSet::new();
        for node in dom.tree.root().descendants() {
            let Some(element) = ElementRef::wrap(node) else {
                continue;
            };
            let Some(id) = element.value().id() else {
                continue;
            };
            if !referenced.contains(id) || targets.contains_key(id) {
                continue;
            }
            // Word compares bookmark names without case.
            let base = bookmark_name(id);
            let mut name = base.clone();
            let mut suffix = 1;
            while !names.insert(name.to_lowercase()) {
                suffix += 1;
                let tail = format!("_{suffix}");
                name = base.chars().take(MAX_NAME - tail.len()).collect::<String>() + &tail;
            }
            let bookmark = Bookmark {
                name: Arc::from(name),
                id: targets.len() as u32 + 1,
            };
            targets.insert(
                id.to_string(),
                Target {
                    bookmark,
                    heading: std::iter::once(element)
                        .chain(element.descendants().filter_map(ElementRef::wrap))
                        .find_map(|element| super::heading_level(element.value().name())),
                    seen: None,
                },
            );
        }
        Targets(targets)
    }

    /// The heading level of the target whose bookmark is `name`.
    pub fn heading(&self, name: &str) -> Option<u8> {
        self.0
            .values()
            .find(|target| *target.bookmark.name == *name)?
            .heading
    }

    /// The bookmark name a link to `id` points to.
    pub fn name(&self, id: &str) -> Arc<str> {
        match self.0.get(id) {
            Some(target) => target.bookmark.name.clone(),
            None => Arc::from(bookmark_name(id)),
        }
    }
}

impl Builder<'_> {
    /// Records what cross-references read from a target, and returns its bookmark the first
    /// time the element is met. `entered`: its counters are applied already.
    pub(super) fn visit(
        &mut self,
        element: ElementRef<'_>,
        styled: &Styled,
        entered: bool,
    ) -> Option<Bookmark> {
        if self.running_depth > 0 || styled.style.display == Display::None {
            return None;
        }
        let id = element.value().id()?;
        if self.targets.0.get(id)?.seen.is_some() {
            return None;
        }
        let mut counters = self.counters.clone();
        if !entered {
            counters.enter(&styled.style);
        }
        let mut quote_depth = self.quote_depth;
        let mut text_of = |style: Option<&crate::computed::ComputedStyle>,
                           counters: &mut Counters| {
            let Some(content) = style
                .filter(|style| style.display != Display::None)
                .and_then(|style| {
                    counters.enter(style);
                    style.content.clone()
                })
            else {
                return String::new();
            };
            let pieces = content::generated(
                &content,
                &mut content::Scope {
                    element,
                    counters,
                    quote_depth: &mut quote_depth,
                    language: self.document.language.as_deref(),
                    diagnostics: self.diagnostics,
                },
            );
            pieces
                .into_iter()
                .filter_map(|piece| match piece {
                    Piece::Text(text) => Some(text),
                    _ => None,
                })
                .collect()
        };
        // The counters of `::before` count for the element, as for its heading number.
        let before = text_of(styled.before.as_ref(), &mut counters);
        let after = text_of(styled.after.as_ref(), &mut counters.clone());
        let text = element
            .text()
            .collect::<String>()
            .split_ascii_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let target = self.targets.0.get_mut(id)?;
        target.seen = Some(Seen {
            counters,
            text,
            before,
            after,
        });
        Some(target.bookmark.clone())
    }

    /// Starts the bookmark of an inline element where the next content goes.
    pub(super) fn open_bookmark(
        &mut self,
        bookmark: Bookmark,
        link: &Option<(u32, LinkTargetRef)>,
    ) {
        let paragraph = self.open_paragraph();
        append_marker(paragraph, Inline::BookmarkStart(bookmark), link);
    }

    /// Ends it, unless a paragraph ended in between and closed it already.
    pub(super) fn close_bookmark(&mut self, id: u32, link: &Option<(u32, LinkTargetRef)>) {
        let Some(paragraph) = self.flow().paragraph.as_mut() else {
            return;
        };
        let mut open = Vec::new();
        unclosed(&paragraph.content, &mut open);
        if open.contains(&id) {
            append_marker(paragraph, Inline::BookmarkEnd(id), link);
        }
    }

    /// Moves the pending bookmark of `element` into the open paragraph, after what is written:
    /// its `::before` is not part of the text a `REF` field repeats.
    pub(super) fn start_bookmark_here(&mut self, element: ElementRef<'_>) {
        let Some(id) = element
            .value()
            .id()
            .and_then(|id| self.targets.0.get(id))
            .map(|target| target.bookmark.id)
        else {
            return;
        };
        let flow = self.flow();
        if let Some(paragraph) = flow
            .paragraph
            .as_mut()
            .filter(|paragraph| paragraph.visible)
            && let Some(index) = flow.bookmarks.iter().position(|pending| pending.id == id)
        {
            paragraph.link = None;
            paragraph
                .content
                .push(Inline::BookmarkStart(flow.bookmarks.remove(index)));
        }
    }
}

/// A bookmark marker, inside the current hyperlink if it belongs to it.
fn append_marker(
    paragraph: &mut super::OpenParagraph,
    marker: Inline,
    link: &Option<(u32, LinkTargetRef)>,
) {
    let inside = link.as_ref().is_some_and(|(instance, _)| {
        paragraph.link == Some(*instance)
            && matches!(paragraph.content.last(), Some(Inline::Link { .. }))
    });
    if inside {
        link_content(paragraph, link).push(marker);
    } else {
        paragraph.link = None;
        paragraph.content.push(marker);
    }
}

/// The ids of the bookmarks `content` starts and does not end.
fn unclosed(content: &[Inline], open: &mut Vec<u32>) {
    for inline in content {
        match inline {
            Inline::BookmarkStart(bookmark) => open.push(bookmark.id),
            Inline::BookmarkEnd(id) => open.retain(|open| open != id),
            Inline::Link { content, .. } => unclosed(content, open),
            _ => {}
        }
    }
}

/// The bookmarks `content` starts.
pub(super) fn starts(content: &[Inline], bookmarks: &mut Vec<Bookmark>) {
    for inline in content {
        match inline {
            Inline::BookmarkStart(bookmark) => bookmarks.push(bookmark.clone()),
            Inline::Link { content, .. } => starts(content, bookmarks),
            _ => {}
        }
    }
}

/// Starts `bookmarks` before the content of a paragraph, and ends at its end every bookmark
/// still open.
pub(super) fn wrap(content: &mut Vec<Inline>, bookmarks: Vec<Bookmark>) {
    content.splice(0..0, bookmarks.into_iter().map(Inline::BookmarkStart));
    let mut open = Vec::new();
    unclosed(content, &mut open);
    content.extend(open.into_iter().rev().map(Inline::BookmarkEnd));
}

pub(super) fn first_paragraph(table: &mut Table) -> Option<&mut Paragraph> {
    table
        .rows
        .iter_mut()
        .flat_map(|row| row.cells.iter_mut())
        .flat_map(|cell| cell.blocks.iter_mut())
        .find_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph),
            Block::Table(table) => first_paragraph(table),
        })
}

/// Replaces every cross-reference by a field or text, now that all targets are known.
pub(super) fn resolve(builder: &mut Builder<'_>) {
    let mut document = std::mem::take(&mut builder.document);
    let first = document.first_page.as_mut();
    let (first_header, first_footer) = match first {
        Some(first) => (first.header.as_mut(), first.footer.as_mut()),
        None => (None, None),
    };
    let stories = [
        Some(&mut document.body),
        document.header.as_mut(),
        document.footer.as_mut(),
        first_header,
        first_footer,
    ];
    let mut update = false;
    for blocks in stories.into_iter().flatten() {
        resolve_blocks(builder, blocks, &mut update);
    }
    document.update_fields |= update;
    builder.document = document;
}

fn resolve_blocks(builder: &mut Builder<'_>, blocks: &mut [Block], update: &mut bool) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => resolve_inlines(builder, &mut paragraph.content, update),
            Block::Table(table) => {
                for cell in table.rows.iter_mut().flat_map(|row| row.cells.iter_mut()) {
                    resolve_blocks(builder, &mut cell.blocks, update);
                }
            }
        }
    }
}

fn resolve_inlines(builder: &mut Builder<'_>, content: &mut [Inline], update: &mut bool) {
    for inline in content {
        match inline {
            Inline::Link { content, .. } => resolve_inlines(builder, content, update),
            Inline::Reference { reference, props } => {
                let props = std::mem::take(props);
                let text = |text: String, props: RunProps| Inline::Run(Run { text, props });
                let found = builder
                    .targets
                    .0
                    .get(&reference.target)
                    .and_then(|target| Some((&target.bookmark.name, target.seen.as_ref()?)));
                *inline = match found {
                    Some((name, seen)) => match &reference.kind {
                        ReferenceKind::Page => {
                            *update = true;
                            Inline::Field {
                                field: Field::PageReference(name.clone()),
                                result: "1".to_string(),
                                props,
                            }
                        }
                        ReferenceKind::Counter { name, style } => text(
                            content::format_counter(seen.counters.value(name), style),
                            props,
                        ),
                        ReferenceKind::Text(TargetText::Content) => Inline::Field {
                            field: Field::TextReference(name.clone()),
                            result: seen.text.clone(),
                            props,
                        },
                        ReferenceKind::Text(TargetText::Before) => text(seen.before.clone(), props),
                        ReferenceKind::Text(TargetText::After) => text(seen.after.clone(), props),
                        ReferenceKind::Text(TargetText::FirstLetter) => {
                            let end = seen
                                .text
                                .char_indices()
                                .find(|(_, character)| character.is_alphanumeric())
                                .map_or(0, |(index, letter)| index + letter.len_utf8());
                            text(seen.text[..end].to_string(), props)
                        }
                    },
                    None => {
                        builder.diagnostics.info(
                            "content.target",
                            format!(
                                "a cross-reference has no target in the document: #{}",
                                reference.target
                            ),
                        );
                        text(String::new(), props)
                    }
                };
            }
            _ => {}
        }
    }
}
