//! `cargo bench`: render time of every document of the corpus.

use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use std::path::Path;

fn corpus(c: &mut Criterion) {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut entries: Vec<_> = std::fs::read_dir(&corpus)
        .expect("corpus directory")
        .filter_map(Result::ok)
        .map(|entry| entry.path().join("input.html"))
        .filter(|path| path.is_file())
        .collect();
    entries.sort();

    for path in entries {
        let name = path
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let html = std::fs::read_to_string(&path).unwrap();
        let options = ooxide::Options::default();

        c.bench_function(&name, |b| {
            b.iter(|| ooxide::render(black_box(&html), &options).unwrap())
        });
    }
}

criterion_group!(benches, corpus);
criterion_main!(benches);
