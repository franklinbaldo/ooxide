//! Random documents from a vocabulary of the HTML and CSS ooxide handles, and of the hostile
//! input it must survive: every render must succeed and every XML part must be well-formed.

mod common;

const TAGS: &[&str] = &[
    "div",
    "p",
    "span",
    "strong",
    "em",
    "a",
    "h1",
    "h3",
    "ul",
    "ol",
    "li",
    "table",
    "thead",
    "tbody",
    "tr",
    "td",
    "th",
    "blockquote",
    "pre",
    "code",
    "sup",
    "sub",
    "br",
    "hr",
    "img",
    "svg",
    "section",
    "header",
    "footer",
    "small",
    "mark",
    "label",
    "input",
    "button",
    "figure",
    "figcaption",
    "dl",
    "dt",
    "dd",
    "caption",
    "colgroup",
    "col",
    "details",
    "summary",
    "nav",
    "q",
];

const STYLES: &[&str] = &[
    "display:flex",
    "display:grid;grid-template-columns:repeat(3,1fr)",
    "display:grid;grid-template-columns:100px auto",
    "display:inline-block",
    "display:none",
    "display:table-cell",
    "display:contents",
    "gap:12px",
    "justify-content:space-between",
    "align-items:center",
    "flex:1",
    "flex-direction:column",
    "flex-wrap:wrap",
    "margin:-20px 0",
    "margin:1em auto",
    "padding:4px 40px",
    "padding:300px",
    "border:1px solid red",
    "border-left:4px dashed #00f",
    "border-radius:8px",
    "background:rgb(0 0 0 / .2)",
    "background:linear-gradient(red,blue)",
    "color:oklch(60% .2 30)",
    "color:color-mix(in srgb, red 30%, blue)",
    "opacity:.5",
    "font-size:0",
    "font-size:300px",
    "font-size:calc(1rem + 2vw)",
    "line-height:0",
    "letter-spacing:-5px",
    "text-transform:uppercase",
    "text-align:justify",
    "white-space:pre",
    "white-space:nowrap",
    "width:150%",
    "width:-10px",
    "max-width:0",
    "height:1px",
    "position:absolute;top:-10px",
    "position:relative;top:4px",
    "float:right",
    "break-before:page",
    "break-inside:avoid",
    "vertical-align:super",
    "list-style:square inside",
    "list-style-type:'→ '",
    "counter-reset:x 3;counter-increment:x",
    "--x:var(--x)",
    "color:var(--missing, var(--also-missing))",
    "writing-mode:vertical-rl",
    "direction:rtl",
    "transform:rotate(45deg)",
    "zoom:2",
    "content:'x'",
    "content:leader(dotted) target-counter(attr(href), page)",
    "content:target-text(attr(href)) leader('~') target-counter(attr(href), x, upper-roman)",
    "content:target-text(attr(data-ref), before) target-counter(\"#target\", page)",
    "content:target-counter() target-text() leader()",
    "string-set:s content()",
    "string-set:s content(before) ' ' counter(x), t attr(id) content(first-letter)",
    "string-set:s",
    "orphans:1",
    "widows:9",
    "orphans:-1;widows:99999999999",
    "hyphens:auto",
    "hyphens:none",
];

const TEXTS: &[&str] = &[
    "Bonjour",
    "a < b && c > d",
    "\"quoted\" 'single'",
    "élève œuvre ß Ω 中文 العربية",
    "emoji 👩‍👩‍👧 ✔︎",
    "control \u{1}\u{8}\u{B}\u{C}\u{1F} chars",
    "non-characters \u{FFFE}\u{FFFF}",
    "lone ]]> marker",
    "soft\u{ad}hy\u{ad}\u{ad}phen\u{ad}",
    "\u{ad}",
    "tab\there\nnewline\r\ncarriage",
    "nbsp\u{a0}thin\u{2009}zero\u{200b}width",
    "",
    "   ",
    "<!-- not a comment -->",
    "&amp; &unknown; &#0; &#xD800; &#x10FFFF;",
];

const ATTRIBUTES: &[&str] = &[
    r#"id="target""#,
    r##"href="#target""##,
    r##"href="#missing""##,
    r##"data-ref="#other""##,
    r#"id="other""#,
    r#"role="doc-toc""#,
    r#"id="Target""#,
    r##"href="#Target""##,
    r#"href="javascript:alert(1)""#,
    r#"href="https://x.test/?a=1&b=<2>""#,
    r#"colspan="3""#,
    r#"rowspan="4""#,
    r#"colspan="0""#,
    r#"rowspan="-1""#,
    r#"colspan="99999""#,
    r#"src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==""#,
    r#"src="data:image/png;base64,broken""#,
    r#"src="../../../etc/passwd""#,
    r#"alt="a \"b\" <c>""#,
    r#"viewBox="0 0 10 10""#,
    r#"viewBox="nonsense""#,
    r#"width="0""#,
    r#"width="1e9""#,
    r#"start="-5""#,
    r#"type="I""#,
    r#"value="v<a>l""#,
    r#"type="checkbox" checked"#,
    r#"lang="fr""#,
    r#"dir="rtl""#,
    "hidden",
    r##"bgcolor="#ff0""##,
    r#"align="center""#,
    r#"border="2""#,
    r#"cellpadding="10""#,
];

const METADATA: &[&str] = &[
    r#"<meta name="author" content="a <b> &amp; c">"#,
    "<meta name=\"keywords\" content=\"control \u{1} \u{FFFF}\">",
    r#"<meta name="description" content="">"#,
    r#"<meta name="dcterms.created" content="2026-12-05">"#,
    r#"<meta name="dcterms.modified" content="2026-13-45T99:00Z">"#,
];

struct Generator {
    random: fastrand::Rng,
}

impl Generator {
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.random.usize(..items.len())]
    }

    fn node(&mut self, out: &mut String, depth: u32) {
        if depth > 7 || self.random.u8(..4) == 0 {
            out.push_str(self.pick(TEXTS));
            return;
        }
        let tag = self.pick(TAGS);
        out.push('<');
        out.push_str(tag);
        for _ in 0..self.random.usize(..3) {
            out.push(' ');
            out.push_str(self.pick(ATTRIBUTES));
        }
        if self.random.bool() {
            let styles: Vec<&str> = (0..self.random.usize(1..4))
                .map(|_| self.pick(STYLES))
                .collect();
            out.push_str(&format!(
                r#" style="{}""#,
                styles.join(";").replace('"', "'")
            ));
        }
        out.push('>');
        if tag == "svg" {
            out.push_str(r#"<path d="M0 0L10 10" stroke="currentColor"/><text>a&lt;b</text>"#);
        } else {
            for _ in 0..self.random.usize(..4) {
                self.node(out, depth + 1);
            }
        }
        // Leave some elements unclosed: the parser must recover.
        if self.random.u8(..10) != 0 {
            out.push_str(&format!("</{tag}>"));
        }
    }

    fn document(&mut self) -> String {
        let mut out = String::from("<!doctype html><html><head>");
        for _ in 0..self.random.usize(..3) {
            out.push_str(self.pick(METADATA));
        }
        out.push_str("<style>");
        for _ in 0..self.random.usize(..6) {
            out.push_str(&format!(
                "{} {{ {} }}\n",
                self.pick(&[
                    "p",
                    "div",
                    "td",
                    "*",
                    "li::marker",
                    "p::before",
                    "a::after",
                    "div::after",
                    "h1::before",
                    ":root",
                    "a:hover",
                    "@page",
                    "@media print",
                    "h1 + p"
                ]),
                self.pick(STYLES)
            ));
        }
        out.push_str("h3 { string-set: h content() } ");
        out.push_str("@page { @top-center { content: string(s, last) string(h) string(t, first-except) string() } ");
        out.push_str("@bottom-center { content: counter(page) } }</style></head><body>");
        for _ in 0..self.random.usize(1..8) {
            self.node(&mut out, 0);
        }
        out.push_str("</body></html>");
        out
    }
}

#[test]
fn random_documents_render_to_well_formed_parts() {
    let seed = std::env::var("OOXIDE_SEED")
        .ok()
        .and_then(|seed| seed.parse().ok())
        .unwrap_or(0x00de);
    let cases: u64 = std::env::var("OOXIDE_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(300);
    for case in 0..cases {
        let mut generator = Generator {
            random: fastrand::Rng::with_seed(seed + case),
        };
        let html = generator.document();
        let result = std::panic::catch_unwind(|| {
            let output = ooxide::render(&html, &ooxide::Options::default())
                .unwrap_or_else(|error| panic!("render failed: {error:?}"));
            // `OOXIDE_DUMP=dir` keeps the documents, for the Open XML validator of CI.
            if let Ok(directory) = std::env::var("OOXIDE_DUMP") {
                std::fs::write(format!("{directory}/random-{case}.docx"), &output.bytes)
                    .expect("dump directory");
            }
            common::unpack(output.bytes, output.diagnostics);
        });
        if result.is_err() {
            panic!("case {case} (seed {}) failed on:\n{html}", seed + case);
        }
    }
}
