# ooxide

**Editable Word documents, generated from HTML and CSS.**

ooxide turns an HTML document into a `.docx` file using a native engine written in Rust. The project includes a Rust library, a command-line tool, and a PHP client with Laravel integration.

> **Early-stage project.** Rendering fidelity depends on the styles used, and differences are reported as diagnostics. Review generated documents before using them in production.

## The idea

Browsers and Microsoft Word lay out documents differently. Rather than converting a screenshot or PDF, ooxide interprets HTML and computed styles, then translates them into OOXML elements that Word can edit.

```text
HTML + CSS + resources
          │
          ▼
  computed styles
          │
          ▼
 document model ─────► DOCX (OOXML)
                            │
                            ▼
                    layout by Word
```

The engine does not reproduce a browser's entire layout system or calculate final pages itself: Word handles that when the document is opened. Choices that cannot be represented exactly are exposed as diagnostics. In strict mode, a warning prevents generation rather than hiding a visible difference.

## Quick start

### Generate a document with the CLI

Requirements: Rust **1.89 or later**.

```sh
cargo build --release
./target/release/ooxide render report.html -o report.docx
```

Relative image and stylesheet paths are resolved from the HTML file's directory. You can set a resource base directory, add a stylesheet, or enable strict mode:

```sh
ooxide render report.html \
  --base ./public \
  --stylesheet ./css/report.css \
  --strict \
  -o report.docx
```

Available options:

| Option | Description |
| --- | --- |
| `-o <file>` | Path of the DOCX to write (required). |
| `--base <directory>` | Base directory for resolving relative `src` and `href` paths. |
| `--stylesheet <file.css>` | Additional CSS stylesheet; may be repeated. |
| `--strict` | Fail if a warning indicates a rendering difference. |
| `--version` | Print the binary version. |

### Use the PHP client

The PHP package requires **PHP 8.3 or later**. It ships the engine: on `composer install` and `composer update`, its Composer plugin downloads the binary of the server's platform from the GitHub release of the installed version, checks it against the release's `SHA256SUMS`, and installs it inside the package. Nothing else to set up.

```sh
composer require mchev/ooxide
```

Composer asks once to allow the plugin (`allow-plugins`). Binaries are published for Linux x64 and arm64 (glibc 2.17 or later, and musl for Alpine), macOS (Intel and Apple Silicon) and Windows x64.

- `vendor/bin/ooxide-install [tag]` installs or repairs the binary by hand.
- `OOXIDE_DOWNLOAD_URL` downloads from a mirror instead of GitHub (a `file://` directory works for servers without internet access); it must hold the `ooxide-<target>` files and their `SHA256SUMS`.
- `OOXIDE_BINARY` uses a binary of your own instead, built with `cargo build --release`.
- `OOXIDE_SKIP_DOWNLOAD=1` skips the download.

A download that fails never fails `composer install`: it is reported, and the commands above fix it.

Then build the engine from this repository's root:

```sh
cargo build --release
export OOXIDE_BINARY="$PWD/target/release/ooxide"
```

The Laravel integration is optional (Laravel **13** is suggested). The service provider and facade are registered automatically:

```php
use Ooxide\Laravel\Facades\Ooxide;

return Ooxide::view('reports.show', ['report' => $report])
    ->name('report.docx')
    ->download();
```

You can also provide HTML directly:

```php
return Ooxide::html($html)
    ->stylesheet($css)
    ->title('Annual report')
    ->download('report.docx');
```

Documents can also be rendered without Laravel:

```php
use Ooxide\Engine;

$engine = new Engine(binary: getenv('OOXIDE_BINARY') ?: 'ooxide');
$document = $engine->render('<h1>Report</h1><p>Hello.</p>');
$document->save('report.docx');

foreach ($document->warnings() as $warning) {
    error_log($warning['code'].': '.$warning['message']);
}
```

The client keeps an `ooxide worker` process running and reuses it for subsequent renders. In Laravel, you can configure it in `config/ooxide.php`; publish the configuration with:

```sh
php artisan vendor:publish --tag=ooxide-config
```

| Variable / option | Purpose |
| --- | --- |
| `OOXIDE_BINARY` | Binary path; defaults to looking for `ooxide` on `PATH`. |
| `timeout` | Maximum time to wait for a worker response, in seconds (30 by default). |
| `OOXIDE_BASE_DIRECTORY` | Base directory for relative image and stylesheet paths. |
| `OOXIDE_STRICT` | Enables strict mode. |

Laravel uses `public_path()` as the default base directory. The engine does not read files outside this directory or fetch resources over the network. You can also provide file contents explicitly with `resources`, or with `resource($reference, $contents)` in Laravel.

The `binary` value is optional: the one installed by the Composer plugin is used by default.

### What the engine does with your CSS

| HTML and CSS | In Word |
| --- | --- |
| Cascade, `@layer`, nesting, `var()`, `calc()`, `@property`, `oklch()`, `color-mix()` (Tailwind 4) | Resolved before anything is written |
| Headings, paragraphs, margin collapsing | Heading styles (navigation pane, table of contents), paragraph spacing |
| Boxes with borders, padding, background | Bordered and shaded paragraphs, or a single-cell table |
| `flex`, `grid` | Layout tables; a row that only aligns content (icon + label, badges, `justify-between`) becomes one paragraph |
| `table`, `rowspan`, `colspan`, `border-collapse` | Native tables with merged cells and repeated header rows |
| Lists, CSS counters, `::before`, `::after`, `::marker`, `::first-letter` | Native numbering and text |
| `<a href>`, anchors | Hyperlinks and bookmarks |
| `<img>`, SVG files, inline `<svg>` | Pictures; SVG stays vector (Word 2016 and later), with the page's CSS baked in |
| Empty bars, progress bars, status dots | Shaded rows of exact height, colored glyphs |
| `@page`, margin boxes, `@page :first`, `counter(page)`, `running()` | Page setup, headers and footers, a distinct first page, page number fields |
| `break-before`, `break-inside: avoid` | Page breaks, rows kept whole |

Word has no equivalent for rounded corners, box shadows, absolute positioning or floating boxes: they are approximated or placed in the flow, and reported in the diagnostics. `strict` mode fails instead. Review the result in Word for documents whose layout matters.

### Use the Rust library

The library exposes `render` and the `Options`, `Output`, `Error`, and `Diagnostic` types:

```rust
use ooxide::{Options, render};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = render("<h1>Report</h1>", &Options::default())?;
    std::fs::write("report.docx", output.bytes)?;

    for diagnostic in output.diagnostics {
        eprintln!("{:?}: {}", diagnostic.level, diagnostic.message);
    }

    Ok(())
}
```

## Resources and diagnostics

The options for a render let you configure:

- `base_directory`: directory for resolving relative paths;
- `resources`: file contents keyed by the `src` or `href` reference that uses them;
- `stylesheets`: additional CSS applied as author stylesheets;
- `title`: document title, used when the HTML does not provide one;
- `strict`: fail whenever a warning is emitted.

Diagnostics have a level (`info` or `warning`), a code, and a message. An informational diagnostic describes an approximation; a warning indicates a visible difference or dropped content. In PHP, use `diagnostics()` or `warnings()`. In Rust, diagnostics are available through `Output::diagnostics`. A strict-mode render error also contains the relevant diagnostics.

## Benchmark

The Criterion benchmark measures `ooxide::render` on every `input.html` file in `corpus/`. It includes generating the DOCX bytes, but excludes PHP worker startup, file I/O, and the layout performed later by Word.

Run it with:

```sh
cargo bench -p ooxide --bench render
```

Measured on **December 5, 2026**, on an **Apple M2 (8 cores)** with **Rust 1.99.1**. Criterion used a 1-second warm-up and a 3-second measurement per document; the table gives the midpoint estimate.

| Document | HTML size | Measured time |
| --- | ---: | ---: |
| `plain-invoice` | 7.5 kB | 1.65 ms |
| `tailwind-report` | 17.7 kB | 2.02 ms |
| `showcase` | 51.6 kB | 8.82 ms |

The intervals are the bounds reported by Criterion for this run; results vary by processor, operating system, and system load. For a visual comparison with the corpus reference PDFs, see [`tools/compare.sh`](tools/compare.sh).

### CLI comparison with LibreOffice

LibreOffice can also import the same HTML and export a DOCX. This comparison measures both command-line conversions end to end: each run includes command startup, reading the HTML, conversion, and writing the DOCX. It is separate from the Criterion measurements above, which time only the in-process Ooxide renderer. One warm-up is excluded; the table reports the median of five measured runs per converter and document, with the run order alternated.

Run the comparison after building the release binary:

```sh
cargo build --release
python3 tools/benchmark.py --samples 7
```

Set `SOFFICE` if LibreOffice is not installed at the default path or on `PATH`. The script uses a temporary directory and profile, and removes its generated files when it exits.

Results from the same **Apple M2** machine, with **Ooxide 0.1.0**, **LibreOffice 26.8.3.1**, and **Rust 1.99.1**:

| Document | HTML size | Ooxide CLI | LibreOffice CLI | LO / Ooxide |
| --- | ---: | ---: | ---: | ---: |
| `plain-invoice` | 7.5 kB | 6.4 ms | 791.2 ms | 124.5× |
| `tailwind-report` | 17.7 kB | 7.8 ms | 785.2 ms | 100.5× |
| `showcase` | 51.6 kB | 18.9 ms | 831.4 ms | 43.9× |

These are CLI timings, not a comparison of rendering fidelity. They include process startup and each tool's complete import/export path, so the ratios do not isolate the rendering engines and should not be compared directly with the Criterion timings.

## Repository layout

- `crates/ooxide`: Rust engine, HTML/CSS → document model → OOXML.
- `crates/ooxide-cli`: `ooxide` binary, with the `render` and `worker` commands.
- `php`: PHP client, Laravel integration and the Composer plugin that installs the binary.
- `corpus`: sample documents, source HTML, and reference PDFs.
- `tools/benchmark.py`: end-to-end CLI benchmark against LibreOffice.
- `tools/compare.sh`: generates DOCX files and compares them visually with the references (requires LibreOffice and Swift).

## Development

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release && composer install && vendor/bin/phpunit
tools/compare.sh                 # corpus pages: Chrome on the left, the DOCX in LibreOffice on the right
dotnet run --project tools/validate -- file.docx   # Open XML SDK schema validation (runs in CI)
```

Releases: bump `version` in `Cargo.toml`, then push a `v<version>` tag. The release workflow builds the seven binaries, publishes them with their `SHA256SUMS`, and Packagist picks up the tag.

The package is distributed under the [MIT license](LICENSE).
