//! Document model → OOXML parts → zip archive.

mod document;
mod styles;
pub(crate) mod xml;

use crate::Error;
use crate::model::{Block, Document, List};
use document::{NAMESPACES, Writer};
use std::fmt::Write as _;
use std::io::{Cursor, Write};
use xml::push_escaped;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const MAIN: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub fn write(document: &Document) -> Result<Vec<u8>, Error> {
    let styles = styles::cluster(document);
    let language = document
        .language
        .clone()
        .unwrap_or_else(|| "en-US".to_string());

    let mut writer = Writer {
        out: String::with_capacity(64 * 1024),
        styles: &styles,
        document,
        drawing: 0,
    };
    writer
        .out
        .push_str(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document "#);
    writer.out.push_str(NAMESPACES);
    writer.out.push_str("><w:body>");
    writer.blocks(&document.body);
    if !matches!(document.body.last(), Some(Block::Paragraph(_))) {
        writer.out.push_str("<w:p/>");
    }
    document::section(&mut writer.out, document);
    writer.out.push_str("</w:body></w:document>");
    let body = std::mem::take(&mut writer.out);

    let mut part = |root: &str, blocks: &[Block]| -> String {
        writer.out = String::with_capacity(4096);
        let _ = write!(
            writer.out,
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:{root} {NAMESPACES}>"#
        );
        writer.blocks(blocks);
        if !matches!(blocks.last(), Some(Block::Paragraph(_))) {
            writer.out.push_str("<w:p/>");
        }
        let _ = write!(writer.out, "</w:{root}>");
        std::mem::take(&mut writer.out)
    };
    let mut story = |name: &'static str, root: &str, blocks: Option<&[Block]>| {
        blocks.map(|blocks| (name, part(root, blocks)))
    };
    let first = document.first_page.as_ref();
    let stories = [
        story("header1", "hdr", document.header.as_deref()),
        story("footer1", "ftr", document.footer.as_deref()),
        story(
            "header2",
            "hdr",
            first.and_then(|first| first.header.as_deref()),
        ),
        story(
            "footer2",
            "ftr",
            first.and_then(|first| first.footer.as_deref()),
        ),
    ];

    let relationships = relationships(document);
    let mut parts: Vec<(String, Vec<u8>, bool)> = vec![
        (
            "[Content_Types].xml".into(),
            content_types(document).into_bytes(),
            true,
        ),
        (
            "_rels/.rels".into(),
            PACKAGE_RELATIONSHIPS.as_bytes().to_vec(),
            true,
        ),
        (
            "docProps/core.xml".into(),
            core_properties(document, &language).into_bytes(),
            true,
        ),
        (
            "docProps/app.xml".into(),
            APP_PROPERTIES.as_bytes().to_vec(),
            true,
        ),
        ("word/document.xml".into(), body.into_bytes(), true),
        (
            "word/_rels/document.xml.rels".into(),
            relationships.document.into_bytes(),
            true,
        ),
        (
            "word/styles.xml".into(),
            styles::write(&styles, &language).into_bytes(),
            true,
        ),
        (
            "word/settings.xml".into(),
            settings(document, &language).into_bytes(),
            true,
        ),
    ];
    if !document.lists.is_empty() {
        parts.push((
            "word/numbering.xml".into(),
            numbering(&document.lists).into_bytes(),
            true,
        ));
    }
    for (name, xml) in stories.into_iter().flatten() {
        parts.push((format!("word/{name}.xml"), xml.into_bytes(), true));
        parts.push((
            format!("word/_rels/{name}.xml.rels"),
            relationships.parts.clone().into_bytes(),
            true,
        ));
    }
    for (index, image) in document.images.iter().enumerate() {
        parts.push((
            format!("word/media/image{index}.{}", image.extension),
            image.bytes.to_vec(),
            false,
        ));
    }

    let mut archive = ZipWriter::new(Cursor::new(Vec::with_capacity(32 * 1024)));
    let deflated = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(6));
    // Pictures are compressed already.
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, bytes, compress) in parts {
        archive
            .start_file(name, if compress { deflated } else { stored })
            .map_err(|error| Error::Archive(error.to_string()))?;
        archive
            .write_all(&bytes)
            .map_err(|error| Error::Archive(error.to_string()))?;
    }
    let cursor = archive
        .finish()
        .map_err(|error| Error::Archive(error.to_string()))?;

    Ok(cursor.into_inner())
}

const PACKAGE_RELATIONSHIPS: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>"#,
    r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>"#,
    r#"<Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/>"#,
    r#"</Relationships>"#,
);

const APP_PROPERTIES: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>ooxide</Application></Properties>"#,
);

fn content_types(document: &Document) -> String {
    let mut out = String::from(concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
        r#"<Default Extension="xml" ContentType="application/xml"/>"#,
    ));
    let mut extensions: Vec<(&str, &str)> = document
        .images
        .iter()
        .map(|image| (image.extension, image.content_type))
        .collect();
    extensions.sort_unstable();
    extensions.dedup();
    for (extension, content_type) in extensions {
        let _ = write!(
            out,
            r#"<Default Extension="{extension}" ContentType="{content_type}"/>"#
        );
    }
    let overrides = [
        (
            "/word/document.xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
            true,
        ),
        (
            "/word/styles.xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml",
            true,
        ),
        (
            "/word/settings.xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml",
            true,
        ),
        (
            "/word/numbering.xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml",
            !document.lists.is_empty(),
        ),
        (
            "/docProps/core.xml",
            "application/vnd.openxmlformats-package.core-properties+xml",
            true,
        ),
        (
            "/docProps/app.xml",
            "application/vnd.openxmlformats-officedocument.extended-properties+xml",
            true,
        ),
    ];
    for (name, content_type, present) in overrides {
        if present {
            let _ = write!(
                out,
                r#"<Override PartName="{name}" ContentType="{content_type}"/>"#
            );
        }
    }
    for (_, kind, name) in story_relationships(document) {
        let _ = write!(
            out,
            r#"<Override PartName="/word/{name}.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml"/>"#
        );
    }
    out.push_str("</Types>");
    out
}

struct Relationships {
    document: String,
    /// Images and links, for headers and footers.
    parts: String,
}

/// The headers and footers of the document: relationship id, kind and part name.
fn story_relationships(document: &Document) -> Vec<(&'static str, &'static str, &'static str)> {
    let first = document.first_page.as_ref();
    [
        (
            document.header.is_some(),
            ("rIdHeader", "header", "header1"),
        ),
        (
            document.footer.is_some(),
            ("rIdFooter", "footer", "footer1"),
        ),
        (
            first.is_some_and(|first| first.header.is_some()),
            ("rIdHeaderFirst", "header", "header2"),
        ),
        (
            first.is_some_and(|first| first.footer.is_some()),
            ("rIdFooterFirst", "footer", "footer2"),
        ),
    ]
    .into_iter()
    .filter_map(|(present, story)| present.then_some(story))
    .collect()
}

fn relationships(document: &Document) -> Relationships {
    let mut shared = String::new();
    for (index, image) in document.images.iter().enumerate() {
        let _ = write!(
            shared,
            r#"<Relationship Id="rIdI{index}" Type="{MAIN}/image" Target="media/image{index}.{}"/>"#,
            image.extension
        );
    }
    for (index, link) in document.links.iter().enumerate() {
        let _ = write!(
            shared,
            r#"<Relationship Id="rIdL{index}" Type="{MAIN}/hyperlink" TargetMode="External" Target=""#
        );
        push_escaped(&mut shared, link);
        shared.push_str(r#""/>"#);
    }

    let open = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#;
    let mut main = String::from(open);
    let _ = write!(
        main,
        r#"<Relationship Id="rIdStyles" Type="{MAIN}/styles" Target="styles.xml"/>"#
    );
    let _ = write!(
        main,
        r#"<Relationship Id="rIdSettings" Type="{MAIN}/settings" Target="settings.xml"/>"#
    );
    if !document.lists.is_empty() {
        let _ = write!(
            main,
            r#"<Relationship Id="rIdNumbering" Type="{MAIN}/numbering" Target="numbering.xml"/>"#
        );
    }
    for (id, kind, name) in story_relationships(document) {
        let _ = write!(
            main,
            r#"<Relationship Id="{id}" Type="{MAIN}/{kind}" Target="{name}.xml"/>"#
        );
    }
    main.push_str(&shared);
    main.push_str("</Relationships>");

    Relationships {
        document: main,
        parts: format!("{open}{shared}</Relationships>"),
    }
}

fn core_properties(document: &Document, language: &str) -> String {
    let mut out = String::from(concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" "#,
        r#"xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" "#,
        r#"xmlns:dcmitype="http://purl.org/dc/dcmitype/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">"#,
    ));
    let metadata = &document.metadata;
    let mut element = |name: &str, attributes: &str, value: &Option<String>| {
        if let Some(value) = value {
            let _ = write!(out, "<{name}{attributes}>");
            push_escaped(&mut out, value);
            let _ = write!(out, "</{name}>");
        }
    };
    let date = r#" xsi:type="dcterms:W3CDTF""#;
    element("dc:title", "", &document.title);
    element("dc:subject", "", &metadata.subject);
    element("dc:creator", "", &metadata.author);
    element("cp:keywords", "", &metadata.keywords);
    element("dc:description", "", &metadata.description);
    element("cp:lastModifiedBy", "", &metadata.author);
    element("dcterms:created", date, &metadata.created);
    element("dcterms:modified", date, &metadata.modified);
    element("dc:language", "", &Some(language.to_string()));
    out.push_str("</cp:coreProperties>");
    out
}

fn settings(document: &Document, language: &str) -> String {
    let mut out = String::from(concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:zoom w:percent="100"/><w:defaultTabStop w:val="720"/>"#,
    ));
    if document.hyphenation {
        out.push_str("<w:autoHyphenation/>");
    }
    out.push_str(r#"<w:characterSpacingControl w:val="doNotCompress"/>"#);
    if document.update_fields {
        out.push_str(r#"<w:updateFields w:val="true"/>"#);
    }
    out.push_str(concat!(
        r#"<w:compat>"#,
        r#"<w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/>"#,
        r#"<w:compatSetting w:name="overrideTableStyleFontSizeAndJustification" w:uri="http://schemas.microsoft.com/office/word" w:val="1"/>"#,
        r#"<w:compatSetting w:name="enableOpenTypeFeatures" w:uri="http://schemas.microsoft.com/office/word" w:val="1"/>"#,
        r#"<w:compatSetting w:name="doNotFlipMirrorIndents" w:uri="http://schemas.microsoft.com/office/word" w:val="1"/>"#,
        r#"</w:compat><w:themeFontLang w:val=""#,
    ));
    push_escaped(&mut out, language);
    out.push_str(r#""/></w:settings>"#);
    out
}

fn numbering(lists: &[List]) -> String {
    let mut out = String::from(concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    ));
    for (index, list) in lists.iter().enumerate() {
        let _ = write!(
            out,
            r#"<w:abstractNum w:abstractNumId="{index}"><w:multiLevelType w:val="multilevel"/>"#
        );
        for (level, definition) in list.levels.iter().enumerate() {
            let _ = write!(
                out,
                r#"<w:lvl w:ilvl="{level}"><w:start w:val="{}"/><w:numFmt w:val="{}"/>"#,
                list.start, definition.format
            );
            if definition.hanging == 0 {
                out.push_str(r#"<w:suff w:val="space"/>"#);
            }
            out.push_str(r#"<w:lvlText w:val=""#);
            push_escaped(&mut out, &definition.text);
            let _ = write!(
                out,
                r#""/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{}" w:hanging="{}"/></w:pPr>"#,
                definition.indent_left, definition.hanging
            );
            let mut props = String::new();
            document::write_run_props(
                &mut props,
                &definition.props,
                &crate::model::RunProps::default(),
            );
            out.push_str(&props);
            out.push_str("</w:lvl>");
        }
        out.push_str("</w:abstractNum>");
    }
    for index in 0..lists.len() {
        let _ = write!(
            out,
            r#"<w:num w:numId="{}"><w:abstractNumId w:val="{index}"/></w:num>"#,
            index + 1
        );
    }
    out.push_str("</w:numbering>");
    out
}
