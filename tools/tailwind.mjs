// Builds the Tailwind CSS of a corpus document and inlines it, as a page would ship it.
//
//   node tools/tailwind.mjs <directory holding node_modules with tailwindcss 4> corpus/<name>
//
// Reads <name>/source.html and <name>/app.css (Tailwind entry, optional: defaults to
// `@import "tailwindcss";`), writes <name>/tailwind.css and <name>/input.html, where the
// `<link rel="stylesheet" href="tailwind.css">` of the source is replaced by the CSS itself.

import { createRequire } from 'node:module';
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import path from 'node:path';

const [packages, corpus] = process.argv.slice(2);
if (!packages || !corpus) {
    console.error('usage: node tools/tailwind.mjs <dir with node_modules> <corpus dir>');
    process.exit(1);
}

const require = createRequire(path.resolve(packages, 'package.json'));
const { compile, optimize } = await import(require.resolve('@tailwindcss/node'));
const { Scanner } = require('@tailwindcss/oxide');

const directory = path.resolve(corpus);
const source = readFileSync(path.join(directory, 'source.html'), 'utf8');
const entry = path.join(directory, 'app.css');
const css = existsSync(entry) ? readFileSync(entry, 'utf8') : '@import "tailwindcss";';

const compiler = await compile(css, {
    base: path.resolve(packages),
    onDependency: () => {},
});
const candidates = new Scanner({}).scanFiles([{ content: source, extension: 'html' }]);
const built = optimize(compiler.build(candidates), { minify: false }).code;

writeFileSync(path.join(directory, 'tailwind.css'), built);
const link = '<link rel="stylesheet" href="tailwind.css">';
if (!source.includes(link)) {
    throw new Error(`source.html must contain ${link}`);
}
writeFileSync(
    path.join(directory, 'input.html'),
    source.replace(link, () => `<style>\n${built}</style>`),
);
console.log(`${corpus}: ${candidates.length} candidates, ${built.length} bytes of CSS`);
