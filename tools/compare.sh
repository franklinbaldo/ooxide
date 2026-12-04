#!/usr/bin/env bash
# Renders every corpus document with ooxide, converts the DOCX to PDF with LibreOffice (as a
# stand-in for Word) and writes side-by-side pages: reference PDF left, ooxide right.
#   tools/compare.sh [corpus-name …]      output in corpus/<name>/out/
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
soffice="${SOFFICE:-/Applications/LibreOffice.app/Contents/MacOS/soffice}"

cargo build --release --quiet --manifest-path "$root/Cargo.toml"

names=("$@")
if [ ${#names[@]} -eq 0 ]; then
    names=($(ls "$root/corpus"))
fi

for name in "${names[@]}"; do
    dir="$root/corpus/$name"
    out="$dir/out"
    rm -rf "$out" && mkdir -p "$out"

    "$root/target/release/ooxide" render "$dir/input.html" -o "$out/ooxide.docx"
    "$soffice" --headless -env:UserInstallation="file://$out/lo-profile" \
        --convert-to pdf --outdir "$out" "$out/ooxide.docx" > /dev/null 2>&1
    rm -rf "$out/lo-profile"

    echo "$name: $(swift "$root/tools/side-by-side.swift" "$dir/reference.pdf" "$out/ooxide.pdf" "$out/compare")"
done
