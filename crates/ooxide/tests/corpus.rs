//! The documents of `corpus/` render without warnings into parts Word accepts.

mod common;

use std::path::Path;

#[test]
fn every_corpus_document_renders_cleanly() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut rendered = 0;
    for entry in std::fs::read_dir(&corpus).unwrap() {
        let directory = entry.unwrap().path();
        let input = directory.join("input.html");
        if !input.exists() {
            continue;
        }
        let html = std::fs::read_to_string(&input).unwrap();
        let options = ooxide::Options {
            base_directory: Some(directory.clone()),
            ..ooxide::Options::default()
        };

        let output = ooxide::render(&html, &options).unwrap();
        for _ in 0..3 {
            let again = ooxide::render(&html, &options).unwrap();
            assert!(
                again.bytes == output.bytes,
                "{} renders differently from one run to the next",
                directory.display()
            );
        }

        let warnings: Vec<_> = output
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.level == ooxide::Level::Warning)
            .collect();
        assert!(warnings.is_empty(), "{}: {warnings:?}", directory.display());
        common::unpack(output.bytes, output.diagnostics);
        rendered += 1;
    }
    assert!(rendered >= 3);
}
