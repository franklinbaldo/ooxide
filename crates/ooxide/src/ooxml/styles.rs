//! `styles.xml`: the document's dominant formatting becomes its defaults, and headings get
//! Word heading styles carrying their own look, so that the document stays editable with the
//! style gallery and the navigation pane.

use super::document::write_run_props;
use super::xml::push_escaped;
use crate::model::{Block, Document, Inline, RunProps};
use std::collections::HashMap;
use std::sync::Arc;

/// Run properties each paragraph style provides, which runs only override.
pub struct StyleSet {
    pub normal: RunProps,
    pub headings: [Option<RunProps>; 6],
    /// The `TOC<n>` styles of tables of contents, only those the document uses.
    pub contents: [Option<RunProps>; 9],
}

impl StyleSet {
    pub fn base(&self, style: Option<&str>) -> &RunProps {
        style
            .and_then(|style| {
                if let Some(level) = level_of(style, "Heading") {
                    self.headings.get(level)?.as_ref()
                } else {
                    self.contents.get(level_of(style, "TOC")?)?.as_ref()
                }
            })
            .unwrap_or(&self.normal)
    }
}

/// The index of a numbered style: 0 for `Heading1` with the prefix `Heading`.
fn level_of(style: &str, prefix: &str) -> Option<usize> {
    style
        .strip_prefix(prefix)?
        .parse::<usize>()
        .ok()?
        .checked_sub(1)
}

/// Font, size and color of a run.
type RunKey = (Option<Arc<str>>, u32, Option<String>);

pub fn cluster(document: &Document) -> StyleSet {
    // (font, size, color) weighted by the length of text written with them.
    let mut weights: HashMap<RunKey, usize> = HashMap::new();
    let mut headings: [Option<RunProps>; 6] = Default::default();
    let mut contents: [Option<RunProps>; 9] = Default::default();
    visit(&document.body, &mut |style, inline| {
        if let Inline::Run(run) = inline {
            let key = (
                run.props.font.clone(),
                run.props.size,
                run.props.color.map(|color| color.hex()),
            );
            *weights.entry(key).or_default() += run.text.chars().count();
            // The first run of a numbered style gives the style its look.
            let numbered = style.and_then(|style| match level_of(style, "Heading") {
                Some(level) => headings.get_mut(level),
                None => contents.get_mut(level_of(style, "TOC")?),
            });
            if let Some(look @ None) = numbered {
                *look = Some(RunProps {
                    font: run.props.font.clone(),
                    size: run.props.size,
                    bold: run.props.bold,
                    italic: run.props.italic,
                    color: run.props.color,
                    ..RunProps::default()
                });
            }
        }
    });

    let mut normal = RunProps {
        font: Some(Arc::from("Arial")),
        size: 22,
        ..RunProps::default()
    };
    if let Some(((font, size, _), _)) = weights.iter().max_by_key(|(key, weight)| (**weight, key.1))
    {
        let color = weights
            .iter()
            .filter(|((other_font, other_size, _), _)| other_font == font && other_size == size)
            .max_by_key(|(_, weight)| **weight)
            .and_then(|((_, _, color), _)| color.clone());
        normal.font = font.clone().or(normal.font);
        normal.size = *size;
        normal.color = color.and_then(|hex| {
            let value = u32::from_str_radix(&hex, 16).ok()?;
            Some(crate::values::Rgba {
                r: (value >> 16) as u8,
                g: (value >> 8) as u8,
                b: value as u8,
                a: 1.0,
            })
        });
    }
    StyleSet {
        normal,
        headings,
        contents,
    }
}

fn visit(blocks: &[Block], visit_inline: &mut impl FnMut(Option<&str>, &Inline)) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => {
                let style = paragraph.props.style.as_deref();
                for inline in &paragraph.content {
                    match inline {
                        Inline::Link { content, .. } => content
                            .iter()
                            .for_each(|inline| visit_inline(style, inline)),
                        inline => visit_inline(style, inline),
                    }
                }
            }
            Block::Table(table) => {
                for cell in table.rows.iter().flat_map(|row| row.cells.iter()) {
                    visit(&cell.blocks, visit_inline);
                }
            }
        }
    }
}

pub fn write(styles: &StyleSet, language: &str) -> String {
    let mut out = String::with_capacity(4096);
    out.push_str(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr>"#);
    let font = styles.normal.font.as_deref().unwrap_or("Arial");
    push_fonts(&mut out, font, None);
    if let Some(color) = styles.normal.color {
        out.push_str(&format!(r#"<w:color w:val="{}"/>"#, color.hex()));
    }
    out.push_str(&format!(
        r#"<w:sz w:val="{0}"/><w:szCs w:val="{0}"/><w:lang w:val=""#,
        styles.normal.size
    ));
    push_escaped(&mut out, language);
    out.push_str(r#"" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#);
    out.push_str(r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>"#);
    out.push_str(r#"<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#);
    out.push_str(r#"<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#);
    out.push_str(r#"<w:style w:type="numbering" w:default="1" w:styleId="NoList"><w:name w:val="No List"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#);
    for level in 1..=6 {
        out.push_str(&format!(
            r#"<w:style w:type="paragraph" w:styleId="Heading{level}"><w:name w:val="heading {level}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="9"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:outlineLvl w:val="{}"/></w:pPr>"#,
            level - 1
        ));
        let heading = styles.headings[level - 1]
            .clone()
            .unwrap_or_else(|| RunProps {
                bold: true,
                size: styles.normal.size + [12, 8, 4, 2, 0, 0][level - 1],
                ..RunProps::default()
            });
        let mut props = String::new();
        write_run_props(&mut props, &heading, &styles.normal);
        out.push_str(&props);
        out.push_str("</w:style>");
    }
    for (index, look) in styles.contents.iter().enumerate() {
        let Some(look) = look else { continue };
        let level = index + 1;
        out.push_str(&format!(
            r#"<w:style w:type="paragraph" w:styleId="TOC{level}"><w:name w:val="toc {level}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="39"/><w:unhideWhenUsed/>"#
        ));
        write_run_props(&mut out, look, &styles.normal);
        out.push_str("</w:style>");
    }
    out.push_str("</w:styles>");
    out
}

pub fn push_fonts(out: &mut String, font: &str, east_asia: Option<&str>) {
    out.push_str(r#"<w:rFonts w:ascii=""#);
    push_escaped(out, font);
    out.push_str(r#"" w:hAnsi=""#);
    push_escaped(out, font);
    // A Latin font has no CJK glyphs: East Asian text gets a font of its own.
    if let Some(east_asia) = east_asia {
        out.push_str(r#"" w:hint="eastAsia" w:eastAsia=""#);
        push_escaped(out, east_asia);
    }
    out.push_str(r#"" w:cs=""#);
    push_escaped(out, font);
    out.push_str(r#""/>"#);
}
