//! Shared by the integration tests; each test crate uses a part of it.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

/// The XML parts of a rendered document, each checked to be well-formed.
pub struct Rendered {
    pub parts: BTreeMap<String, String>,
    pub diagnostics: Vec<ooxide::Diagnostic>,
}

impl Rendered {
    pub fn part(&self, name: &str) -> &str {
        self.parts
            .get(name)
            .unwrap_or_else(|| panic!("missing part {name}"))
    }

    pub fn document(&self) -> &str {
        self.part("word/document.xml")
    }

    /// The body, without the trailing section properties.
    pub fn body(&self) -> &str {
        let document = self.document();
        let start = document.find("<w:body>").expect("body") + "<w:body>".len();
        let end = document.rfind("<w:sectPr").expect("section");
        &document[start..end]
    }

    pub fn has_diagnostic(&self, code: &str) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == code)
    }
}

pub fn render(html: &str) -> Rendered {
    render_with(html, &ooxide::Options::default())
}

pub fn render_with(html: &str, options: &ooxide::Options) -> Rendered {
    let output = ooxide::render(html, options).expect("render");
    unpack(output.bytes, output.diagnostics)
}

pub fn unpack(bytes: Vec<u8>, diagnostics: Vec<ooxide::Diagnostic>) -> Rendered {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip archive");
    let mut parts = BTreeMap::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().unwrap().into_owned();
        if !(name.ends_with(".xml") || name.ends_with(".rels") || name.ends_with(".svg")) {
            continue;
        }
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        match roxmltree::Document::parse(&text) {
            Ok(document) => {
                if let Err(problem) = check_schema_order(&document) {
                    panic!("{name}: {problem}\n{text}");
                }
            }
            Err(error) => panic!("{name} is not well-formed: {error}\n{text}"),
        }
        parts.insert(name, text);
    }
    Rendered { parts, diagnostics }
}

/// The number of times `needle` occurs in `haystack`.
pub fn count(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// Child sequences of ECMA-376 (wml.xsd, transitional) that Word enforces when it opens a file:
/// an element out of order makes it report the document as damaged.
const SEQUENCES: &[(&str, &[&str])] = &[
    (
        "pPr",
        &[
            "pStyle",
            "keepNext",
            "keepLines",
            "pageBreakBefore",
            "framePr",
            "widowControl",
            "numPr",
            "suppressLineNumbers",
            "pBdr",
            "shd",
            "tabs",
            "suppressAutoHyphens",
            "kinsoku",
            "wordWrap",
            "overflowPunct",
            "topLinePunct",
            "autoSpaceDE",
            "autoSpaceDN",
            "bidi",
            "adjustRightInd",
            "snapToGrid",
            "spacing",
            "ind",
            "contextualSpacing",
            "mirrorIndents",
            "suppressOverlap",
            "jc",
            "textDirection",
            "textAlignment",
            "textboxTightWrap",
            "outlineLvl",
            "divId",
            "cnfStyle",
            "rPr",
            "sectPr",
            "pPrChange",
        ],
    ),
    (
        "rPr",
        &[
            "ins",
            "del",
            "moveFrom",
            "moveTo",
            "rStyle",
            "rFonts",
            "b",
            "bCs",
            "i",
            "iCs",
            "caps",
            "smallCaps",
            "strike",
            "dstrike",
            "outline",
            "shadow",
            "emboss",
            "imprint",
            "noProof",
            "snapToGrid",
            "vanish",
            "webHidden",
            "color",
            "spacing",
            "w",
            "kern",
            "position",
            "sz",
            "szCs",
            "highlight",
            "u",
            "effect",
            "bdr",
            "shd",
            "fitText",
            "vertAlign",
            "rtl",
            "cs",
            "em",
            "lang",
            "eastAsianLayout",
            "specVanish",
            "oMath",
        ],
    ),
    (
        "tcPr",
        &[
            "cnfStyle",
            "tcW",
            "gridSpan",
            "hMerge",
            "vMerge",
            "tcBorders",
            "shd",
            "noWrap",
            "tcMar",
            "textDirection",
            "tcFitText",
            "vAlign",
            "hideMark",
        ],
    ),
    (
        "tblPr",
        &[
            "tblStyle",
            "tblpPr",
            "tblOverlap",
            "bidiVisual",
            "tblStyleRowBandSize",
            "tblStyleColBandSize",
            "tblW",
            "jc",
            "tblCellSpacing",
            "tblInd",
            "tblBorders",
            "shd",
            "tblLayout",
            "tblCellMar",
            "tblLook",
            "tblCaption",
            "tblDescription",
        ],
    ),
    (
        "sectPr",
        &[
            "headerReference|footerReference",
            "footnotePr",
            "endnotePr",
            "type",
            "pgSz",
            "pgMar",
            "paperSrc",
            "pgBorders",
            "lnNumType",
            "pgNumType",
            "cols",
            "formProt",
            "vAlign",
            "noEndnote",
            "titlePg",
            "textDirection",
            "bidi",
            "rtlGutter",
            "docGrid",
        ],
    ),
    (
        "settings",
        &[
            "zoom",
            "defaultTabStop",
            "autoHyphenation",
            "characterSpacingControl",
            "updateFields",
            "compat",
            "themeFontLang",
        ],
    ),
    (
        "pBdr",
        &["top", "left", "bottom", "right", "between", "bar"],
    ),
    (
        "tcBorders",
        &[
            "top",
            "left|start",
            "bottom",
            "right|end",
            "insideH",
            "insideV",
            "tl2br",
            "tr2bl",
        ],
    ),
    (
        "tblBorders",
        &[
            "top",
            "left|start",
            "bottom",
            "right|end",
            "insideH",
            "insideV",
        ],
    ),
    ("tcMar", &["top", "left|start", "bottom", "right|end"]),
    ("tblCellMar", &["top", "left|start", "bottom", "right|end"]),
    ("tbl", &["tblPr", "tblGrid", "tr|bookmarkStart|bookmarkEnd"]),
    ("tc", &["tcPr", "p|tbl|bookmarkStart|bookmarkEnd"]),
    (
        "lvl",
        &[
            "start",
            "numFmt",
            "lvlRestart",
            "pStyle",
            "isLgl",
            "suff",
            "lvlText",
            "lvlPicBulletId",
            "legacy",
            "lvlJc",
            "pPr",
            "rPr",
        ],
    ),
    (
        "style",
        &[
            "name",
            "aliases",
            "basedOn",
            "next",
            "link",
            "autoRedefine",
            "hidden",
            "uiPriority",
            "semiHidden",
            "unhideWhenUsed",
            "qFormat",
            "locked",
            "personal",
            "personalCompose",
            "personalReply",
            "rsid",
            "pPr",
            "rPr",
            "tblPr",
            "trPr",
            "tcPr",
            "tblStylePr",
        ],
    ),
];

/// Bookmarks have unique names and one end each; complex fields nest properly.
fn check_ranges(document: &roxmltree::Document) -> Result<(), String> {
    let mut open = Vec::new();
    let mut names = Vec::new();
    // The fields begun, and whether their result has started.
    let mut fields: Vec<bool> = Vec::new();
    for node in document.descendants().filter(|node| node.is_element()) {
        if node.tag_name().namespace() != Some(W) {
            continue;
        }
        match node.tag_name().name() {
            "bookmarkStart" => {
                let name = node
                    .attribute((W, "name"))
                    .unwrap_or_default()
                    .to_lowercase();
                if name.is_empty() || name.chars().count() > 40 || names.contains(&name) {
                    return Err(format!("invalid or repeated bookmark name {name:?}"));
                }
                names.push(name);
                open.push(node.attribute((W, "id")));
            }
            "bookmarkEnd" => {
                let id = node.attribute((W, "id"));
                let Some(at) = open.iter().position(|open| *open == id) else {
                    return Err(format!("bookmark {id:?} ends without starting"));
                };
                open.remove(at);
            }
            "fldChar" => match node.attribute((W, "fldCharType")) {
                Some("begin") => fields.push(false),
                Some("separate") => match fields.last_mut() {
                    Some(separated @ false) => *separated = true,
                    _ => return Err("a field separator without a field".into()),
                },
                _ => {
                    if fields.pop() != Some(true) {
                        return Err("a field end without a separated field".into());
                    }
                }
            },
            _ => {}
        }
    }
    if !open.is_empty() || !fields.is_empty() {
        return Err("a bookmark or a field is never closed".into());
    }
    Ok(())
}

/// Checks WordprocessingML child order, and that table cells end with a paragraph.
pub fn check_schema_order(document: &roxmltree::Document) -> Result<(), String> {
    check_ranges(document)?;
    for node in document.descendants().filter(|node| node.is_element()) {
        let tag = node.tag_name();
        if tag.namespace() != Some(W) {
            continue;
        }
        let name = tag.name();
        // Column widths are unsigned.
        if name == "gridCol"
            && node
                .attribute((W, "w"))
                .is_some_and(|width| width.starts_with('-'))
        {
            return Err("a w:gridCol has a negative width".into());
        }
        if name == "tc"
            && node
                .children()
                .rev()
                .find(|child| child.is_element())
                .is_none_or(|last| last.tag_name().name() != "p")
        {
            return Err("a w:tc must end with a w:p".into());
        }
        let Some((_, sequence)) = SEQUENCES.iter().find(|(parent, _)| *parent == name) else {
            continue;
        };
        let mut position = 0;
        for child in node.children().filter(|child| child.is_element()) {
            let child_name = child.tag_name().name();
            let Some(index) = sequence
                .iter()
                .position(|names| names.split('|').any(|candidate| candidate == child_name))
            else {
                return Err(format!("w:{child_name} is not allowed in w:{name}"));
            };
            if index < position {
                return Err(format!("w:{child_name} is out of order in w:{name}"));
            }
            position = index;
        }
    }
    Ok(())
}
