//! `role="doc-toc"` (DPUB-ARIA): the links of the container become the entries of a Word table
//! of contents field, which looks like the page until Word rebuilds it from the headings.

use super::{Builder, InlineContext};
use crate::cascade::Styled;
use crate::computed::ComputedStyle;
use crate::model::*;
use scraper::ElementRef;
use std::sync::Arc;

const PLACEHOLDER: &str = "Update the table of contents to fill it";
/// The depth of a table of contents whose entries name no heading.
const DEFAULT_DEPTH: u8 = 3;

pub(super) fn is_toc(element: ElementRef<'_>) -> bool {
    element
        .value()
        .attr("role")
        .is_some_and(|roles| roles.split_ascii_whitespace().any(|role| role == "doc-toc"))
}

impl Builder<'_> {
    /// Builds a table of contents: its entries get the `TOC<n>` styles, inside a `TOC` field.
    pub(super) fn table_of_contents(&mut self, element: ElementRef<'_>, styled: Styled) {
        self.flush();
        let start = self.flow().blocks.len();
        self.toc = Some(self.top().list_depth);
        let style = styled.style.clone();
        self.block_box(element, styled);
        self.flush();
        self.toc = None;

        let flow = self.flows.last_mut().expect("a flow is open");
        let start = start.min(flow.blocks.len());
        let mut depth = None;
        entries(&flow.blocks[start..], &mut |name| {
            depth = depth.max(self.targets.heading(name));
        });
        let instruction = format!(r#"TOC \o "1-{}" \h \z \u"#, depth.unwrap_or(DEFAULT_DEPTH));
        match mark(&mut flow.blocks[start..], &instruction) {
            Marked::Yes => {}
            Marked::InTables => self.diagnostics.info(
                "toc.layout",
                "a table of contents laid out as a table stays a list of links",
            ),
            Marked::NoEntry => self.empty_table_of_contents(&style, instruction),
        }
    }

    /// A table of contents with nothing to show until Word builds it.
    fn empty_table_of_contents(&mut self, style: &ComputedStyle, instruction: String) {
        let props = self.run_props(
            style,
            &InlineContext {
                opacity: 1.0,
                ..InlineContext::default()
            },
        );
        let mut paragraph = Paragraph::default();
        paragraph.props.style = Some(Arc::from("TOC1"));
        paragraph.props.mark = props.clone();
        paragraph.props.spacing_before = self.flow().gap.take();
        paragraph.content = vec![
            Inline::FieldStart(instruction.into()),
            Inline::Run(Run {
                text: PLACEHOLDER.to_string(),
                props,
            }),
            Inline::FieldEnd,
        ];
        self.flow().blocks.push(Block::Paragraph(paragraph));
        self.document.update_fields = true;
    }
}

enum Marked {
    Yes,
    /// No link to a place in the document.
    NoEntry,
    InTables,
}

/// Styles the entries of `blocks` and surrounds them with the field markers. A container drawn
/// as a one-cell table is searched inside.
fn mark(blocks: &mut [Block], instruction: &str) -> Marked {
    let holds_entry = |block: &Block| {
        let mut found = false;
        entries(std::slice::from_ref(block), &mut |_| found = true);
        found
    };
    let Some(first) = blocks.iter().position(holds_entry) else {
        return Marked::NoEntry;
    };
    let last = blocks.iter().rposition(holds_entry).unwrap_or(first);
    if first == last
        && let Block::Table(table) = &mut blocks[first]
        && let [row] = table.rows.as_mut_slice()
        && let [cell] = row.cells.as_mut_slice()
    {
        return mark(&mut cell.blocks, instruction);
    }
    let entries = &mut blocks[first..=last];
    if entries.iter().any(|block| matches!(block, Block::Table(_))) {
        return Marked::InTables;
    }
    let count = entries.len();
    for (index, block) in entries.iter_mut().enumerate() {
        let Block::Paragraph(paragraph) = block else {
            continue;
        };
        if let Some(level) = paragraph.props.toc_level {
            paragraph.props.style = Some(Arc::from(format!("TOC{level}")));
            paragraph.props.outline_level = None;
        }
        if index == 0 {
            paragraph
                .content
                .insert(0, Inline::FieldStart(instruction.into()));
        }
        if index + 1 == count {
            paragraph.content.push(Inline::FieldEnd);
        }
    }
    Marked::Yes
}

/// Visits the bookmarks `blocks` link to.
fn entries(blocks: &[Block], visit: &mut impl FnMut(&str)) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => {
                for inline in &paragraph.content {
                    if let Inline::Link {
                        target: LinkTarget::Bookmark(name),
                        ..
                    } = inline
                    {
                        visit(name);
                    }
                }
            }
            Block::Table(table) => {
                for cell in table.rows.iter().flat_map(|row| row.cells.iter()) {
                    entries(&cell.blocks, visit);
                }
            }
        }
    }
}
