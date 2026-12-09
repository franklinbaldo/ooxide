# ooxide for Python

```python
import ooxide

docx, diagnostics = ooxide.render(html, word_paragraphs=True)
```

`word_paragraphs` writes paragraphs as a word processor does: margins do not collapse,
a unitless `line-height` is a multiple of single spacing, and spacing, indents and
alignment are always explicit. Nothing is fetched over the network; with
`base_directory`, files are read only inside it.
