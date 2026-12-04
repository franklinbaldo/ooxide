use lightningcss::stylesheet::{
    MinifyOptions, ParserFlags, ParserOptions, PrinterOptions, StyleSheet,
};
use lightningcss::targets::{Browsers, Targets};
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let css = std::fs::read_to_string(path).unwrap();
    let started = Instant::now();
    let targets = Targets {
        browsers: Some(Browsers {
            chrome: Some(80 << 16),
            ..Browsers::default()
        }),
        ..Targets::default()
    };
    let options = ParserOptions {
        flags: ParserFlags::NESTING,
        error_recovery: true,
        ..ParserOptions::default()
    };
    let mut sheet = StyleSheet::parse(&css, options).unwrap();
    sheet
        .minify(MinifyOptions {
            targets,
            ..MinifyOptions::default()
        })
        .unwrap();
    let out = sheet
        .to_css(PrinterOptions {
            targets,
            minify: false,
            ..PrinterOptions::default()
        })
        .unwrap()
        .code;
    eprintln!(
        "{} -> {} bytes in {:?}",
        css.len(),
        out.len(),
        started.elapsed()
    );
    print!("{out}");
}
