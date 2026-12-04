use std::io::{Cursor, Read};

#[test]
fn renders_a_docx_archive_with_the_word_parts_and_escaped_text() {
    let rendered = ooxide::render(
        "<h1>Rapport &amp; synthèse</h1><p>A &lt; B</p>",
        &ooxide::Options::default(),
    )
    .unwrap();

    let mut archive = zip::ZipArchive::new(Cursor::new(rendered.bytes)).unwrap();
    let names: Vec<String> = archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    for part in [
        "[Content_Types].xml",
        "_rels/.rels",
        "word/_rels/document.xml.rels",
        "word/styles.xml",
        "word/document.xml",
    ] {
        assert!(names.iter().any(|name| name == part), "missing {part}");
    }
    let mut document = String::new();
    archive
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut document)
        .unwrap();
    assert!(document.contains(r#"<w:pStyle w:val="Heading1"/>"#));
    assert!(document.contains("Rapport &amp; synthèse"));
    assert!(document.contains("A &lt; B"));
}
