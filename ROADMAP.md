# ooxide roadmap

This file is the work plan for ooxide. It is written so that a contributor or a coding agent can take any item and finish it without other context: why the item matters, the syntax users write, what to write in the DOCX, where the code goes, and how to prove it works.

Work through the phases in order. Inside a phase, items are ordered by value. Update the status column of [the overview](#overview) in the same commit that finishes an item.

## Mission

ooxide turns the HTML and CSS a web application already has (Blade views, Tailwind CSS 4, modern CSS) into a `.docx` that people edit in Microsoft Word: real heading styles, native lists, native tables, live fields. It must be fast (milliseconds), safe on hostile input, and installable with `composer require` alone.

The goal is that authors keep one view: it renders in the browser and exports to Word without a second template. That is why every feature below starts from standard HTML and CSS before anything specific to ooxide.

## Rules for every change

### Syntax: standard first, extension last

1. **Standard HTML or CSS** when it exists, even if browsers ignore it for screens (CSS Paged Media, CSS Generated Content for Paged Media, CSS Fragmentation, DPUB-ARIA roles). Example: footnotes are `float: footnote`.
2. **When a specification is vague or large**, implement the common subset, document it in the README and report the rest in diagnostics.
3. **An extension prefixed `-ooxide-`** only where no standard exists, because the concept only exists in Word (named Word styles, comments, tracked revisions). Browsers ignore unknown properties, so the view keeps working on screen. Make `@supports (-ooxide-<property>: <value>)` true for every extension, so authors can write fallbacks: `supported()` in `crates/ooxide/src/css.rs` only accepts what lightningcss parses today, so list the ooxide properties there explicitly.

Never invent HTML elements, Blade directives or comments with meaning. Never require a PHP option for something CSS can say.

### Output

- **Editable first.** Prefer what a Word user expects to edit (styles, fields, native footnotes, content controls) over what only looks right. When the two conflict, choose editability and add a diagnostic.
- **Valid OOXML.** Elements must follow the schema order of the WordprocessingML specification (ECMA-376). `crates/ooxide/tests/common/mod.rs` checks well-formedness and the order of the elements it knows: extend `check_schema_order` when you write a new kind of element. CI validates the corpus and random documents with the Open XML SDK (job "Word schema (Open XML SDK)").
- **Deterministic.** The same input gives the same bytes. No `HashMap` iteration order, timestamps or random ids in the output. `features.rs` and `corpus.rs` re-render and compare bytes.
- **Never panic, never fail on bad input.** Clamp lengths (`bounded()`, `half_points()` in `build/mod.rs`), escape text (`ooxml/xml.rs`), drop what cannot be written and report it.
- **Report what is approximated.** Use `Diagnostics::info` for expected approximations and `Diagnostics::warn` for visible differences, with a stable code `area.thing` (for example `page.footnote`). Warnings make strict mode fail.
- **No network, no files outside `base_directory`.** Resources come from `base_directory` or `Options::resources`.
- **Speed.** Check `cargo bench -p ooxide --bench render` before and after an item that touches the cascade or the builder. A regression above 10% on `showcase` needs a reason.

### Definition of done for an item

1. Rust code with doc comments that explain intent, in the style of the surrounding code.
2. Tests in `crates/ooxide/tests/features.rs` that assert on the WordprocessingML (see the helpers `render`, `render_with`, `Rendered::part`, `Rendered::body`, `Rendered::has_diagnostic`, `count`), one test per behavior and per important failure mode.
3. The new elements and properties added to the vocabulary of `crates/ooxide/tests/random_documents.rs` (`TAGS`, `STYLES`, `ATTRIBUTES` or the stylesheet selectors), so hostile combinations are exercised.
4. The feature used in `corpus/showcase/source.html` (or in a new corpus document), the reference PDF and `input.html` regenerated (see [Corpus](#corpus)), and `tools/compare.sh` run to look at the result.
5. PHP: options or methods added to `php/src/Engine.php` (the `@param array{...}` shape), `php/src/Laravel/PendingDocx.php` and the worker protocol in `crates/ooxide-cli/src/worker.rs` when the item adds an option. PHPUnit tests in `php/tests`.
6. README: the row of the table "What the engine does with your CSS", and an example when the syntax is new.
7. All checks green:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release && composer install && vendor/bin/phpunit
tools/compare.sh showcase
```

8. Checked by hand in Microsoft Word when the item writes a new kind of part or field (Word is the reference; LibreOffice is the second target). Say in the commit message which applications were checked.

### Repository conventions

- English everywhere in the repository. All sample data is fictional: never put real people, companies or customer documents in the corpus or the tests.
- Commits: one item, or one coherent part of it, per commit. No version bump in feature commits.
- Releases: bump `version` in `Cargo.toml`, push a `v<version>` tag. See README, "Development".

## Architecture map

| Step | File | What it does |
| --- | --- | --- |
| Entry | `crates/ooxide/src/lib.rs` | `render(html, &Options) -> Output`; `Options` holds `base_directory`, `resources`, `stylesheets`, `strict`, `title`. |
| CSS | `crates/ooxide/src/css.rs` | Compiles stylesheets with lightningcss (downleveled), builds `Sheet { rules, layers, pages, font_faces, properties }`, evaluates `@media` (print) and `@supports`. |
| Cascade | `crates/ooxide/src/cascade.rs` | Matches rules, applies layers and importance, resolves `var()` and `@property`; produces `Styled { style, before, after, marker, first_letter, vars }`. |
| Computed values | `crates/ooxide/src/computed.rs`, `values.rs` | `ComputedStyle` and its parsing (`apply`, `apply_keyword`). Add new properties here. |
| UA stylesheet | `crates/ooxide/src/user-agent.css` | Default styles of HTML elements. |
| Builder | `crates/ooxide/src/build/mod.rs` | Walks the DOM, turns boxes into `model::Block`s (paragraphs, tables), handles inline content, images, forms, breaks. |
| Builder parts | `build/table.rs` (tables, flex and grid as layout tables), `build/content.rs` (`content`, counters, quotes), `build/page.rs` (`@page`, margin boxes, `running()`), `build/fonts.rs`, `build/svg.rs`, `build/bars.rs`, `build/resources.rs` | |
| Model | `crates/ooxide/src/model.rs` | `Document { body, page, header, footer, first_page, lists, images, links, title, language }`, `Block`, `Paragraph`, `Inline` (`Run`, `Break`, `Tab`, `Image`, `Link`, `Field`, `Bookmark`), `Table`. |
| OOXML | `crates/ooxide/src/ooxml/mod.rs` | Writes the package: parts, content types, relationships, `core.xml`, `settings.xml`, numbering. |
| | `ooxml/document.rs`, `ooxml/styles.rs`, `ooxml/xml.rs` | Body XML, styles part, escaping. |
| CLI and worker | `crates/ooxide-cli/src/main.rs`, `worker.rs` | `ooxide render` and the framed protocol used by PHP. |
| PHP | `php/src/Engine.php`, `Docx.php`, `Laravel/*` | Client, result object, Laravel facade and `PendingDocx`. |

## Overview

Status: `todo`, `wip`, `done`.

| # | Item | Phase | Syntax | Effort | Status |
| --- | --- | --- | --- | --- | --- |
| 1 | Document properties | 1 | `<meta>` | XS | done |
| 2 | Cross-references with page numbers | 1 | `target-counter()`, `target-text()`, `leader()` | M | done |
| 3 | Table of contents | 1 | links with `target-counter()`, `role="doc-toc"` | M | done |
| 4 | Widows, orphans, hyphenation | 1 | `orphans`, `widows`, `hyphens`, `&shy;` | S | done |
| 5 | Running headers from headings | 1 | `string-set`, `string()` | M | done |
| 6 | Footnotes | 2 | `float: footnote` | M | todo |
| 7 | Sections and named pages | 2 | `page`, `@page <name>`, `:left`, `:right` | L | todo |
| 8 | Multi-column text | 2 | `columns`, `column-count`, `column-gap`, `column-rule` | S | todo |
| 9 | Embedded fonts | 2 | `@font-face` | M | todo |
| 10 | Word template | 3 | PHP `template()`, `Options::template` | L | todo |
| 11 | Named Word styles | 3 | `-ooxide-word-style` | M | todo |
| 12 | Numbered captions and lists of figures | 3 | `<figcaption>`, `<caption>`, counters | M | todo |
| 13 | Form fields as content controls | 4 | `<input>`, `<select>`, `<textarea>` | M | todo |
| 14 | Tracked changes | 4 | `<ins>`, `<del>`, `-ooxide-revision` | M | todo |
| 15 | Comments | 4 | `-ooxide-comment` | M | todo |
| 16 | Watermarks | 4 | `position: fixed` | M | todo |
| 17 | Math | 4 | MathML | L | todo |
| 18 | Floating boxes | 5 | `float` on boxes | M | todo |
| 19 | Rounded corners and shadows | 5 | `border-radius`, `box-shadow` | L | todo |
| 20 | Gradients | 5 | `linear-gradient()` | S | todo |
| T1 | Compatibility matrix | all | | S | todo |
| T2 | LibreOffice smoke test in CI | all | | S | todo |

Already done (do not redo): CSS cascade with layers, nesting, `var()`, `calc()`, `@property`, modern colors; flex and grid as layout tables or single paragraphs; tables with `rowspan`, `colspan`, repeated header rows; native lists and counters; `::before`, `::after`, `::marker`, `::first-letter`; hyperlinks and bookmarks; images and SVG (vector with PNG fallback); `@page` size and margins, margin boxes, `running()`, `@page :first`, `PAGE` and `NUMPAGES` fields; document properties, cross-references, tables of contents, running headers from headings, widows, orphans and hyphenation (phase 1); forced page breaks (`break-before`, `break-after`, `page-break-*`) and `break-inside: avoid`; `keep_next` from `break-after: avoid` and headings; East Asian fonts; diagnostics and strict mode; Composer plugin with prebuilt binaries.

## Why these items

Evidence gathered in December 2026 from the most-voted issues of the projects people use for this job, and from commercial converters:

- **Headers, footers, page numbers** are the most frequent complaint (html-docx-js, html-to-docx, CKEditor issue with 74 votes, BookStack with 60). ooxide already covers them: keep them solid.
- **Templates and Word styles**: pandoc's `reference.docx` issues, requests for "a template.docx like pandoc" in html-to-docx, phpdocx's "strict Word styles" mode, the `styleMap` of `docx` 9.11. Companies need their own styles and letterhead. Items 10 and 11.
- **Table of contents, cross-references, lists of figures**: pandoc's internal links to tables, figures and headers (68 votes, 155 comments) and lists of figures (19 votes), python-docx and docxtemplater TOC issues, CKEditor's native TOC. Items 2, 3 and 12.
- **Footnotes**: pandoc (71 votes), recently added by CKEditor and by `docx`. Item 6.
- **Fonts**: html-docx-js ("font-family not imported"), `docx` embedded fonts issues, pandoc templates losing embedded fonts. Item 9.
- **Tracked changes and comments**: python-docx (14 votes), a Claude Code request for DOCX editing with tracked changes (31 votes), CKEditor's export, `docx` comments. Items 14 and 15.
- **Math**: mammoth (20 comments), python-docx (23 comments), supported by `docx` 9.11. Item 17.
- **Watermarks** (python-docx, 9 votes; CKEditor), **checkboxes and forms** (mammoth checkbox issue, 24 comments; pandoc task lists), **floating images and text wrap** (python-docx, 14 comments), **metadata** (html-docx-js, pandoc). Items 1, 13, 16, 18.
- **Compatibility**: "can't open in Word", "compatibility mode" in Google Drive, images missing in OpenOffice, table widths wrong in Word for Mac and Google Docs. Items T1 and T2.

The closest competitor is the `docx/html` entry of [`docx`](https://github.com/dolanmiu/docx) (JavaScript, version 9.11, October 2026): CSS cascade, footnotes, MathML, tracked changes, checkboxes, `styleMap`. ooxide's advantage is layout CSS (flex, grid, Tailwind), paged media, speed and native PHP. The items above close the gap on the rest.

## Phase 1: quick wins with standard syntax

### 1. Document properties

**Goal.** Fill the properties Word shows in File > Info and uses for search: title, author, subject, keywords, description.

**Syntax.** Standard HTML metadata, read from `<head>`:

```html
<title>Quarterly review</title>
<meta name="author" content="Operations team">
<meta name="description" content="Availability, incidents and costs.">
<meta name="keywords" content="availability, incidents">
<meta name="dcterms.subject" content="Operations">
```

Also `<meta name="dcterms.created" content="2026-12-05">` and `<meta name="dcterms.modified">` for dates. Never write the current time when no date is given (determinism).

**Word output.** `docProps/core.xml`: `dc:title`, `dc:creator`, `dc:description`, `cp:keywords`, `dc:subject`, `dcterms:created` and `dcterms:modified` with `xsi:type="dcterms:W3CDTF"`, `cp:lastModifiedBy` equal to the author. Order the elements as the schema does.

**Where.** Read the metadata where the builder reads `<title>` and `lang` (search `title` in `build/mod.rs`); add fields to `model::Document` (a `Metadata` struct); write them in `core_properties()` in `ooxml/mod.rs`. Keep today's rule for the title (`<title>` first, then `Options::title`, see the start of `build/mod.rs`); add no other option.

**Tests.** Every property present in `core.xml`, escaped; absent metadata writes no empty element; an invalid date is ignored with an `info` diagnostic `meta.date`.

### 2. Cross-references with page numbers

**Goal.** "See section 3, page 12" that stays right when Word repaginates.

**Syntax.** [CSS Generated Content for Paged Media](https://www.w3.org/TR/css-gcpm-3/), cross-references and leaders:

```css
.xref::after { content: " (page " target-counter(attr(href), page) ")"; }
.toc a::after { content: leader(dotted) target-counter(attr(href), page); }
.see::before { content: "see " target-text(attr(href)); }
```

**Word output.**

- The target (`id` attribute) already becomes a bookmark. Make sure every element whose `id` is referenced gets one, around the whole paragraph or heading.
- `target-counter(attr(href), page)` becomes a `PAGEREF <bookmark> \h` field. Its cached result is unknown at render time: write `1` as placeholder text and set `<w:updateFields w:val="true"/>` in `settings.xml` so Word updates fields on open (Word asks the user once). Document this behavior in the README. LibreOffice computes the field itself.
- `target-counter(attr(href), <counter>)` for another counter: compute its value at the target from the counters of the build (it is known), write it as text.
- `target-text(attr(href))` becomes a `REF <bookmark> \h` field with the target's text as cached result. `content(before)`, `content(after)` and `content(first-letter)` arguments: write the text, no field.
- `leader(dotted | solid | space | "<string>")` becomes a right-aligned tab stop at the right edge of the content box, with `w:leader="dot"`, `"underscore"` (solid), `"none"` (space); for a string, use `dot` and an `info` diagnostic. The text after the leader goes after the tab. This builds on the existing `ParagraphProps.right_tabs`.

**Where.** `build/content.rs` (`generated_text` returns text only: change it to return a list of pieces, text or field, and adapt its callers); `model::Inline::Field` takes `instruction: &'static str` today: change it to an owned instruction or an enum (`Page`, `NumPages`, `PageRef(String)`, `Ref(String)`) and write it in `ooxml/document.rs` as complex fields (`w:fldChar begin`, `w:instrText`, `separate`, result runs, `end`). Bookmark names must be valid Word bookmark names (40 characters, start with a letter, no spaces): map `id`s to names deterministically, with a stable suffix on collisions.

**Tests.** PAGEREF field with the right bookmark; leader tab with the right `w:leader` and position; `target-text` result; a link to a missing `id` writes the text without a field and an `info` diagnostic `content.target`; `updateFields` present only when the document has such a field.

### 3. Table of contents

**Goal.** A table of contents Word can update (References > Update Table), written as ordinary HTML links.

**Syntax.** The table of contents is written as links to the headings, with item 2's syntax. It stays a usable list of links in a browser:

```html
<nav role="doc-toc" class="toc">
  <ol>
    <li><a href="#summary">Summary</a></li>
    <li><a href="#incidents">Incidents</a>
      <ol><li><a href="#dns">DNS saturation</a></li></ol>
    </li>
  </ol>
</nav>
<style>
  .toc a::after { content: leader(dotted) target-counter(attr(href), page); }
</style>
```

**Word output.**

- Without `role="doc-toc"`, item 2 already gives a static list of hyperlinks with page fields. That is enough to finish step one.
- With `role="doc-toc"` (DPUB-ARIA, standard) on the container: wrap the entries in a `TOC \o "1-<depth>" \h \z \u` complex field, where `<depth>` is the deepest heading level referenced. The field's cached result is the entries ooxide built (paragraphs with hyperlinks, tab leaders and `PAGEREF` fields), so the document looks right before any update, and Word's "Update table" rebuilds it from the headings. Give the entry paragraphs the built-in styles `TOC1`…`TOC9` (add their definitions to `ooxml/styles.rs`, based on the computed style of the entries so the look is kept).
- An empty `<nav role="doc-toc"></nav>` writes only the field with a placeholder entry ("Update the table of contents to fill it"), for authors who want Word to build it entirely.

**Where.** `build/mod.rs` (detect the role on the container, mark the range), `model.rs` (a block-level field wrapper, or `Inline::Field` begin/end markers on the first and last paragraphs), `ooxml/document.rs`, `ooxml/styles.rs`.

**Tests.** The TOC field wraps exactly the entries; entries have `TOC<n>` styles by nesting depth; hyperlinks point to the heading bookmarks; empty `nav` gives a field with placeholder; a TOC without headings is still valid.

### 4. Widows, orphans and hyphenation

**Goal.** Control over lines left alone at the top or bottom of a page, and over hyphenation.

**Syntax.** Standard CSS: `orphans`, `widows`, `hyphens: none | manual | auto`, `&shy;` (U+00AD).

**Word output.**

- Word only has widow control on or off, per paragraph (`w:widowControl`, on by default in Word). `orphans` or `widows` of 1 on a paragraph: write `<w:widowControl w:val="0"/>`. Values of 2 or more: keep the default. Values above 2: an `info` diagnostic `text.widows` once.
- `hyphens: auto` on the root or body: `<w:autoHyphenation/>` in `settings.xml`. `hyphens: none` on an element while the document hyphenates: `<w:suppressAutoHyphens/>` on its paragraphs. Hyphenation that is only on for some elements: turn it on for the document and suppress it elsewhere.
- U+00AD in text: write `<w:softHyphen/>` in the run instead of the character.

**Where.** `computed.rs` (three properties; `hyphens` is inherited), `build/mod.rs` (paragraph properties), `model.rs` (`ParagraphProps`), `ooxml/document.rs` (schema order of `w:pPr` children), `ooxml/mod.rs` (`settings()`).

**Tests.** Each output above, plus the default (no element written).

### 5. Running headers from headings

**Goal.** A header that shows the current chapter title, updated by Word.

**Syntax.** [CSS Generated Content for Paged Media](https://www.w3.org/TR/css-gcpm-3/), named strings:

```css
h2 { string-set: chapter content(); }
@page { @top-right { content: string(chapter); } }
```

**Word output.**

- When the elements that set the string all have a heading style (`Heading<n>`, from item 11's mapping or the default), `string(chapter)` becomes a `STYLEREF "heading <n>"` field (Word's built-in style name, lowercase for built-in headings), with the last value as cached result.
- Otherwise, or when `string-set` combines other values (`content() ", page " counter(page)`), write the first value as text and an `info` diagnostic `page.string`.
- `string(name, first | start | last | first-except)`: `STYLEREF` takes `\l` for the last on the page; map `last` to `\l`, the others to the default, with a diagnostic for `first-except`.

**Where.** `computed.rs` (`string-set`), `build/mod.rs` (record which elements set which string and their level), `build/page.rs` (margin box content), `model.rs` and `ooxml/document.rs` (the field from item 2's refactoring).

**Tests.** STYLEREF with the right style; text fallback with diagnostic; no `string-set` and `string()`: empty, no error.

## Phase 2: document structure

### 6. Footnotes

**Goal.** Native Word footnotes, numbered and placed by Word.

**Syntax.** [CSS Generated Content for Paged Media](https://www.w3.org/TR/css-gcpm-3/), footnotes:

```html
<p>Two incidents<span class="note">INC-201 and INC-207, detailed on the next page.</span> reminded us of the SLO.</p>
<style>
  .note { float: footnote; }
  ::footnote-call { content: counter(footnote); vertical-align: super; font-size: .7em; }
  ::footnote-marker { content: counter(footnote) ". "; }
  @page { @footnote { border-top: 1px solid #ccc; } }
</style>
```

Also accept DPUB-ARIA: `<a role="doc-noteref" href="#n1">1</a>` with `<aside role="doc-footnote" id="n1">…</aside>` becomes a footnote at the reference (the `aside` is removed from the flow). The CSS route is primary.

**Word output.**

- `word/footnotes.xml` with the two separator footnotes Word requires (`w:type="separator"` id -1 and `continuationSeparator` id 0) and one `w:footnote` per note, with ids from 1. Relationship and content type (`application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml`). `settings.xml`: `<w:footnotePr>` with the separator ids.
- At the call: a run with `<w:footnoteReference w:id="n"/>` and the built-in character style `FootnoteReference` (superscript). Word numbers notes itself: ignore the text of `::footnote-call` when it is only `counter(footnote)`; use `w:customMarkFollows` with the text otherwise.
- The note content: paragraphs with the built-in style `FootnoteText`, the first one starting with a `w:footnoteRef` run. Styles of the note's element apply as direct formatting.
- `@footnote` area: Word has one separator per document; a `border-top` color and width can be written in the separator paragraph. Other properties: `info` diagnostic `page.footnote`.
- `footnote-display: inline | block`: Word places notes as paragraphs; `inline` gives an `info` diagnostic.

**Where.** `computed.rs` (`float: footnote`), `css.rs` and `cascade.rs` (`::footnote-call`, `::footnote-marker` pseudo-elements, as `::marker` is done), `build/mod.rs` (take the element out of the flow, build its blocks into a separate flow, emit the reference), `model.rs` (`Document.footnotes: Vec<Vec<Block>>`, `Inline::FootnoteReference(u32)`), `ooxml/mod.rs` (part, relationship, content type, settings), `ooxml/document.rs` (reuse the block writer for the notes part), `ooxml/styles.rs` (three built-in styles).

**Tests.** Part, relationship and content type present only when there are notes; ids sequential in document order; note in a table cell, in a list item, in a heading; nested `float: footnote` inside a note (written inline, diagnostic); DPUB-ARIA route; a footnote in a header (not allowed in Word: written inline, diagnostic).

### 7. Sections and named pages

**Goal.** A landscape page in the middle of a portrait document, different headers per chapter, different margins for an annex. Today, `@page <name>` rules are ignored with the diagnostic `page.selector`.

**Syntax.** [CSS Paged Media](https://www.w3.org/TR/css-page-3/), named pages and left and right pages:

```css
@page wide { size: A4 landscape; margin: 15mm; }
@page annex { @top-center { content: "Annex"; } }
.large-table { page: wide; }
.annex { page: annex; }
@page :left { margin-left: 25mm; }
@page :right { margin-right: 25mm; }
@page :left { @bottom-left { content: counter(page); } }
@page :right { @bottom-right { content: counter(page); } }
```

**Word output.**

- A change of page name starts a new section, as CSS does (a forced page break before an element whose `page` differs from the previous one). Every section but the last ends with a `w:sectPr` in the `w:pPr` of its last paragraph; the last one is the body's `w:sectPr` (already written). Section breaks are `nextPage`.
- Each section has its own `w:pgSz` (with `w:orient="landscape"` when width > height), `w:pgMar`, header and footer references. Identical header or footer content between sections: reuse the same part (`w:headerReference` to the same relationship) to keep the file small; Word's "link to previous" is the absence of a reference, which can be used when content is identical to the previous section.
- `:first` per section: `<w:titlePg/>` and first-page header and footer in that section only. `@page :first` (unnamed) keeps today's behavior on the first section. `:nth()`: not supported, diagnostic.
- `:left` and `:right`: `<w:evenAndOddHeaders/>` in `settings.xml`, `even` header and footer references; margins that differ between left and right pages: `<w:mirrorMargins/>` in settings when they mirror each other, else a diagnostic. A left-to-right document starts on a right page (odd page in Word, the default).
- `break-before: left | right | recto | verso`: section break `evenPage` or `oddPage` where it falls on a section boundary; otherwise a page break and an `info` diagnostic.
- `@page :blank`: diagnostic.

**Model change.** `Document { page, header, footer, first_page }` becomes `Document { sections: Vec<Section> }` with `Section { page, headers: Stories, footers: Stories, title_page: bool, body_range or body: Vec<Block> }` where `Stories { default, first, even }`. Keep the parts writer in `ooxml/mod.rs` generic over the number of header and footer parts (today they are `header1`, `header2`, `footer1`, `footer2`). Update `page.rs`: `Setup` must resolve a page per name and pseudo-class, with the cascade order of `@page` rules (`@page`, then `:left`/`:right`/`:first`/`:blank`, then named, then named with pseudo-class; CSS Paged Media specificity).

**Tests.** A landscape section between two portrait ones (three `w:sectPr`, right sizes and orientation); header parts deduplicated; left and right footers; `:first` in a named section; `page` on an inline element (ignored, as CSS says it applies to boxes at block level); nested named pages (inner wins while it lasts); a table with `page: wide` in a cell (cannot break a section inside a table: diagnostic `page.name`).

### 8. Multi-column text

**Goal.** Newsletter-like or glossary pages in two or three columns.

**Syntax.** Standard: `columns`, `column-count`, `column-width`, `column-gap`, `column-rule`, `column-span: all`, `column-fill`.

**Word output.** Word has columns per section. An element with `column-count` > 1 becomes its own section with `w:type="continuous"` breaks before and after, and `<w:cols w:num="n" w:space="gap" w:sep="1"?/>` (`w:sep` when `column-rule` has a visible style; Word draws a thin rule, color and width are lost: `info` diagnostic). `column-width` alone: compute the count from the content width, as CSS does. `column-span: all` inside: end the column section, write the spanning element in a one-column continuous section, start a new column section. `break-before: column` inside: `<w:br w:type="column"/>`. `column-fill: auto`: no equivalent (Word balances only at continuous breaks): diagnostic.

**Depends on** item 7 (sections in the model).

**Where.** `computed.rs`, `build/mod.rs`, the section model of item 7, `ooxml/document.rs`.

**Tests.** Continuous sections around the columns, `w:cols` attributes, `column-span: all`, column break, columns inside a table cell (not possible in Word: one column and a diagnostic).

### 9. Embedded fonts

**Goal.** The brand font shows on computers that do not have it installed.

**Syntax.** Standard `@font-face` (already parsed into `Sheet::font_faces`):

```css
@font-face { font-family: "Brand Sans"; src: url(fonts/brand-sans.ttf); font-weight: 400; }
@font-face { font-family: "Brand Sans"; src: url(fonts/brand-sans-bold.ttf); font-weight: 700; }
```

**Word output.**

- Fonts used by the document and declared with `@font-face` are embedded in `word/fonts/fontN.odttf`, obfuscated as ECMA-376 Part 2 requires (XOR of the first 32 bytes with the GUID key), with `w:embedRegular`, `w:embedBold`, `w:embedItalic`, `w:embedBoldItalic` and their `w:fontKey` in `word/fontTable.xml`, and `<w:embedTrueTypeFonts/>` in `settings.xml`. The GUID must be derived from the font bytes (a hash), not random, for determinism.
- Formats: TrueType and OpenType (`.ttf`, `.otf`). WOFF and WOFF2 need decompression: WOFF uses zlib, WOFF2 uses Brotli and a table transform. Adding a crate for this needs the maintainer's approval; until then, report `font.format` and skip the face.
- Respect the font's embedding permissions (`OS/2.fsType`): restricted license embedding (bit 1) means do not embed, warning `font.license`. Preview and print, or editable: embed.
- Subsetting is not required at first; a font over 10 MB is skipped with a diagnostic.
- `fonts.rs` maps families to Office fonts (Helvetica to Arial…): an embedded family must keep its own name.

**Where.** `build/fonts.rs`, `build/resources.rs` (load the bytes with the same rules as images), `ooxml/mod.rs` (parts, relationships of `fontTable.xml`, content type `application/vnd.openxmlformats-officedocument.obfuscatedFont`), `ooxml/styles.rs` (font table).

**Tests.** Obfuscation round trip (unit test with a known key), font table entries, `fsType` restricted skipped, unused `@font-face` not embedded, determinism.

## Phase 3: corporate documents

### 10. Word template

**Goal.** Generate documents that use a company's Word template: its styles, theme, fonts, letterhead, page setup. This is what pandoc's `--reference-doc` gives and what companies ask for first.

**Syntax.** A PHP and CLI option, since a template is a file and not a CSS concept:

```php
Ooxide::view('reports.show', $data)->template(resource_path('word/letterhead.dotx'))->download();
```

```sh
ooxide render report.html --template letterhead.dotx -o report.docx
```

Rust: `Options::template: Option<Arc<[u8]>>`. Worker protocol: base64 like resources.

**Word output.** The template is read as a zip (`.dotx` or `.docx`). From it, take:

- `word/styles.xml`: the template's styles. ooxide's generated styles (`Normal`, `Heading1`…`Heading6`, `Hyperlink`, `TOC<n>`, `FootnoteText`…) are only added when the template has no style with that id. Look styles up by id and by name (a template from a non-English Word has localized ids, for example `Titre1`, but the name `heading 1`).
- `word/theme/theme1.xml`, `word/fontTable.xml` (merged with item 9's fonts), `word/numbering.xml` abstract definitions referenced by list styles, `word/settings.xml` values that are not about compatibility (`w:defaultTabStop`, language).
- Headers and footers of the template's last section, with their images, when the HTML has no margin boxes; page size and margins when the HTML has no `@page` size or margin.
- The template's body is not copied.
- The output is always a `.docx` (content type of `document.main`, not `template.main`).

**Direct formatting.** CSS still applies as direct formatting by default. With templates, users often want the opposite: let the template styles decide. Add a CSS switch, not an option: elements with `-ooxide-word-style` (item 11) get only the style and the formatting that differs from it; and a root-level `-ooxide-formatting: styles-only` that writes no direct run or paragraph formatting that a style already gives. Design this carefully and document the rule in the README.

**Where.** New module `crates/ooxide/src/template.rs` (read the zip with the existing `zip` dependency, parse parts with `roxmltree`, already a dev-dependency; promoting it to a dependency is acceptable), `ooxml/mod.rs` (write template parts instead of the generated ones, renumber relationships, carry media of headers), `ooxml/styles.rs` (merge), `lib.rs` (option), CLI, worker, PHP.

**Tests.** Add a small fictional template to `corpus/` (made with Word, styles with distinctive colors). Assert: template styles kept, missing styles added, localized heading ids found by name, template headers used when the HTML has none, HTML headers win when present, invalid template file (not a zip, missing parts) gives an error `template.invalid` and never a broken document.

### 11. Named Word styles

**Goal.** Give paragraphs and runs real Word styles ("Quote", "Intense Emphasis", "Company Note") so that users restyle the document in one place, and so that templates (item 10) apply.

**Syntax.** Extension, since Word style names do not exist in CSS:

```css
blockquote { -ooxide-word-style: "Quote"; }
.note { -ooxide-word-style: "Company Note"; }
.brand { -ooxide-word-style: "Brand Run" character; }
```

Value: a string (the style name), then optionally `paragraph` (default for block boxes) or `character` (default for inline boxes). The property is not inherited; `none`, its initial value, cancels a style set by another rule. `@supports (-ooxide-word-style: "x")` is true.

**Word output.** `w:pStyle` or `w:rStyle` with the style id. When the style does not exist (no template, or not in it), create it in `styles.xml` from the computed style of the first element that uses it (font, size, color, spacing, borders), so that all elements with the style share it, and write on each element only the formatting that differs from the style. Ids are derived from names (remove spaces and invalid characters, keep them unique).

**Where.** `computed.rs` (property, not inherited), `build/mod.rs` (where `props.style` is set for headings, around line 1432), `ooxml/styles.rs` (custom style definitions), item 10 for lookup in templates.

**Tests.** Paragraph and character styles; created style definitions; differences written as direct formatting; same name on different element types (paragraph and character styles must have different ids); interaction with headings (`h2 { -ooxide-word-style: "Chapter" }` keeps the outline level).

### 12. Numbered captions and lists of figures

**Goal.** "Figure 3: Requests per month" that Word numbers, and a list of figures or tables Word can build.

**Syntax.** Standard elements and counters:

```html
<figure><svg>…</svg><figcaption>Requests per month</figcaption></figure>
<style>
  figure { counter-increment: figure; }
  figcaption::before { content: "Figure " counter(figure) ": "; }
</style>
```

**Word output.** `<figcaption>` and `<caption>` paragraphs get the built-in `Caption` style. When their `::before` contains `counter(<name>)` and that counter is only incremented by `figure` or `table` elements, write `SEQ <Name> \* ARABIC` instead of the number (with the number as cached result), so Word renumbers. A list of figures is item 3's syntax with `role="doc-toc"` replaced by a container listing links to figures, written as `TOC \h \z \c "<Name>"`. Use a `-ooxide-toc: figures "Figure"` property on the container if a standard way to tell a figure list from a TOC cannot be found; check DPUB-ARIA first.

**Where.** `build/content.rs` (counter to field), `build/mod.rs`, `ooxml/styles.rs` (`Caption`).

**Tests.** `SEQ` fields with cached numbers, `Caption` style, counter with nested reset (falls back to text, diagnostic), list of figures field.

## Phase 4: interactive and review features

### 13. Form fields as content controls

**Goal.** Forms that people fill in Word: checkboxes they can click, text fields with a placeholder, drop-down lists. Today they become text (`☒`, `☐`, the value or placeholder).

**Syntax.** The HTML form elements already in the view. Opt-out with `-ooxide-form: text` on an element or the root to keep today's static text (for documents meant to be read, not filled). Default: content controls, because they are what a Word user expects from a form.

**Word output.** Structured document tags (`w:sdt`):

- `<input type="checkbox">` and `radio`: `w14:checkbox` with `w14:checked`, `w14:checkedState` (U+2612, font MS Gothic) and `w14:uncheckedState` (U+2610). Declare the `w14` namespace and add it to `mc:Ignorable` on the document root.
- Text `<input>` and `<textarea>`: `w:sdt` with `w:text` (`w:multiLine` for textarea), `w:showingPlcHdr` and a placeholder when empty, with the value otherwise. Keep today's box styling around it.
- `<select>`: `w:dropDownList` with one `w:listItem` per option (`w:displayText`, `w:value`), the selected option as content.
- `<input type="date">`: `w:date` with `w:dateFormat` from the `lang` (`dd/MM/yyyy` for French…).
- `name` attribute: `w:tag`; `<label for>` text: `w:alias`.
- `disabled` or `readonly`: `<w:lock w:val="contentLocked"/>`.

**Where.** `build/mod.rs` (`form_control`, around line 1691), `model.rs` (a new `Inline::Control` variant), `ooxml/document.rs`, the root namespaces of the document part, `tests/common/mod.rs` (schema order of `w:sdtPr`).

**Tests.** Each control, checked and unchecked, empty and filled, `-ooxide-form: text`, controls inside table cells and flex rows, validation by the Open XML SDK (CI).

### 14. Tracked changes

**Goal.** Show proposed changes as Word revisions that reviewers accept or reject: generated amendments, contract redlines, "changes since the last version".

**Syntax.** Standard `<ins>` and `<del>` with `datetime`, opt-in with an extension because today's rendering (underline and strikethrough) is what most documents want:

```html
<p>The fee is <del datetime="2026-11-02">120 €</del><ins datetime="2026-11-02" data-author="Legal team">135 €</ins>.</p>
<style>ins, del { -ooxide-revision: track; }</style>
```

Author: `-ooxide-revision-author: attr(data-author)` (default `attr(data-author)`, then "ooxide").

**Word output.** `w:ins` around inserted runs, `w:del` around deleted runs with `w:delText` instead of `w:t`; `w:id` sequential, `w:author`, `w:date` (only when `datetime` is given; never the current time). Block-level `<ins>`/`<del>` around whole paragraphs: also mark the paragraph mark (`w:rPr/w:ins` or `w:del` inside `w:pPr`). Do not apply the UA underline and strikethrough to tracked elements (Word shows revisions itself).

**Where.** `computed.rs`, `build/mod.rs` (inline context carries the revision), `model.rs` (`Run` gets an optional revision), `ooxml/document.rs`.

**Tests.** Inline insertion and deletion, deleted text in `w:delText`, paragraph-level revision, links and images inside revisions, ids unique, without `-ooxide-revision` output unchanged.

### 15. Comments

**Goal.** Notes for the reader in the review pane: reviewer remarks, data quality flags, "to be confirmed".

**Syntax.** Extension:

```html
<p>Revenue grew <mark class="comment" data-comment="Figure to confirm with finance" data-author="Ops">12 %</mark>.</p>
<style>.comment { -ooxide-comment: attr(data-comment); }</style>
```

Also `-ooxide-comment-author: attr(data-author)` and `-ooxide-comment-initials`. Browsers show the `mark` normally.

**Word output.** `word/comments.xml` (`w:comment` with `w:id`, `w:author`, `w:initials`, content as a paragraph with the `CommentText` style and a `w:annotationRef`), relationship and content type; in the body `w:commentRangeStart`, `w:commentRangeEnd` around the element's content and a run with `w:commentReference` and style `CommentReference`. No `w:date` unless a `datetime` attribute is given. Comment text is plain text in the first version.

**Where.** `computed.rs`, `build/mod.rs`, `model.rs` (`Document.comments`, range markers in `Inline`), `ooxml/mod.rs`, `ooxml/document.rs`, `ooxml/styles.rs`.

**Tests.** Ranges across runs, across a link, across two paragraphs (block element), part present only when used, escaping of comment text.

### 16. Watermarks

**Goal.** "DRAFT" or "CONFIDENTIAL" behind the text of every page.

**Syntax.** Standard: an element with `position: fixed` repeats on every page a browser prints:

```html
<div class="watermark">DRAFT</div>
<style>
  .watermark { position: fixed; top: 45%; left: 0; right: 0; text-align: center;
               font-size: 96px; color: rgb(0 0 0 / .08); transform: rotate(-45deg); }
</style>
```

**Word output.** Fixed elements are placed today in the flow with the diagnostic `layout.position`. Instead: in every header part of the section, an anchored shape behind the text (`behindDoc="1"`, positioned relative to the page with `top`/`left`/`right`/`bottom`). Text-only fixed elements become a WordArt-like text watermark (DrawingML `wps:wsp` text box with `a:rot` from `transform: rotate()`, fill color and transparency from the color's alpha); elements with an image become an anchored picture behind the text. Word's own "watermark" feature uses a VML shape in the header: DrawingML in the header works in current Word and LibreOffice; check both, and fall back to VML only if needed. A fixed element with complex content (tables): keep today's behavior.

**Where.** `build/mod.rs` (around the `Position::Fixed` handling, line 472), `build/page.rs` (attach to headers of every section), `model.rs`, `ooxml/document.rs` (anchored text box writer, `wps` namespace and `mc:AlternateContent` if required).

**Tests.** Shape in every header part, behind text, rotation and transparency values; fixed element with an image; complex fixed content unchanged with diagnostic.

### 17. Math

**Goal.** Equations people can edit in Word's equation editor.

**Syntax.** Standard MathML (`<math>`), which browsers render natively. Inline math: `display="inline"` (default); block math: `display="block"`.

**Word output.** Office Math (`m:oMath` inside the paragraph; `m:oMathPara` for block math). Map the MathML Core elements: `mi`, `mn`, `mo`, `mtext` → `m:r` with `m:t` (and `m:rPr` `m:sty` for normal text); `mfrac` → `m:f`; `msup`, `msub`, `msubsup` → `m:sSup`, `m:sSub`, `m:sSubSup`; `msqrt`, `mroot` → `m:rad`; `mrow` → sequence; `mover`, `munder`, `munderover` → `m:acc`, `m:limUpp`, `m:limLow` or `m:nary` when the base is an n-ary operator (∑, ∫, ∏); `mfenced` and `mo` fences → `m:d`; `mtable` → `m:m`. Unknown elements: write their text and a diagnostic `math.element`. Do not support LaTeX input (that is the application's job before rendering).

**Where.** New module `crates/ooxide/src/build/math.rs`, `model.rs` (`Inline::Math`), `ooxml/document.rs` (`m` namespace on the document root).

**Tests.** One test per construct, nested constructs, block math in its own paragraph, invalid MathML (text and diagnostic), and add MathML to `random_documents.rs`.

## Phase 5: visual fidelity

### 18. Floating boxes

**Goal.** Text that wraps around a floated box (a pull quote, a side note). Images already float (`wp:anchor`).

**Syntax.** Standard `float: left | right` with a `width`, `clear`.

**Word output.** A paragraph frame (`w:framePr` with `w:wrap="around"`, `w:hAnchor="text"`, `w:xAlign` left or right, `w:w`) when the floated box contains only paragraphs; Word edits frames as normal text. Boxes with tables: an anchored text box (`wps:wsp`) with `wrapSquare`. `clear`: Word wraps until the frame ends; `clear: both` after a float needs no special output in most cases; check with Word.

**Where.** `build/mod.rs` (around line 481, the `layout.float` diagnostic), `model.rs` (`ParagraphProps.frame`), `ooxml/document.rs`.

**Tests.** Frame properties, wrap side, floated box in a table cell (keep in flow), floated box with a table.

### 19. Rounded corners and shadows

**Goal.** Cards and badges with rounded corners and shadows, as in the HTML. Today they are drawn square with the info diagnostic `css.border-radius`.

**Research first.** Word paragraphs and table cells cannot have rounded corners. The only way is a DrawingML shape (`a:prstGeom prst="roundRect"`, `a:effectLst/a:outerShdw` for `box-shadow`) containing a text box, anchored or inline. Text boxes are harder to edit and do not flow across pages. Write a short design note in this file before implementing: which boxes become shapes (only small boxes with short text, such as badges and KPI cards, and never boxes that may cross a page), how they size (the shape needs a height: estimate from lines, with `wps:bodyPr` `spAutoFit`), and how they behave in LibreOffice. Behind an opt-in `-ooxide-shape: auto` at first.

### 20. Gradients

**Goal.** Better rendering of `linear-gradient()` backgrounds, used by Tailwind's `bg-gradient-to-*`. Today the background uses a solid fallback.

**Word output.** Paragraph and cell shading cannot be gradients. Keep the solid fallback but choose it well: the color at the middle of the gradient, mixed in OKLab, instead of the first stop. For item 19 shapes, write a DrawingML `a:gradFill` with the stops and the angle.

## Transversal

### T1. Compatibility matrix

**Goal.** Publish what was checked, where. Users ask "does it open in Word for Mac, Google Docs, Pages?" and the history of other converters is full of "Word reports unreadable content".

**Work.** Add a "Compatibility" section to the README: for each release, the corpus documents opened in Microsoft Word (Windows, Mac, web), LibreOffice, Google Docs (import), Apple Pages, and the known differences. Make a short checklist for releases (open without repair prompt, page count, headers, fields updated, images, fonts) in this file, and fill it on each release that adds a part or field type.

### T2. LibreOffice smoke test in CI

**Goal.** Catch documents that LibreOffice cannot open or lays out absurdly.

**Work.** In CI (Linux runner, `apt-get install libreoffice-writer-nogui`), convert every corpus DOCX and 20 random documents to PDF with `soffice --headless --convert-to pdf`, and fail if a conversion fails or a corpus document's page count changes from a recorded value (`corpus/<name>/pages.txt`). Keep the job separate from the Rust job so it does not slow it.

## Corpus

Corpus documents live in `corpus/<name>/`: `source.html` (with `<link rel="stylesheet" href="tailwind.css">` when it uses Tailwind), `app.css` (optional Tailwind entry), generated `tailwind.css` and `input.html`, and `reference.pdf` printed by headless Chrome. Regenerate after editing:

```sh
node tools/tailwind.mjs <directory with node_modules containing tailwindcss 4> corpus/<name>
tools/compare.sh <name>     # writes corpus/<name>/out/compare-pN.png: Chrome left, DOCX in LibreOffice right
```

Chrome does not render some paged-media features (footnotes, `target-counter()`, `string()`). For those, check the DOCX against the specification and by hand in Word, and say so in the corpus document's comment.

When a phase is done, add or extend a corpus document that uses all its features, with fictional data.

## Not planned

- **Filling an existing `.docx` with data at placeholders** (what docxtemplater and PHPWord's TemplateProcessor do). It is a different product; item 10 covers templates for styles and letterhead.
- **Native Word charts** built from data. SVG charts stay vector and look right; editable charts would need the data and a chart part per type.
- **Compiling Tailwind**, running JavaScript, fetching remote resources. The application gives ooxide its compiled CSS and its files.
- **Reading DOCX into HTML** (mammoth's job).
