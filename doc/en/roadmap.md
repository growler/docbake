# Planned features {#roadmap}

This chapter lists the features that Docbake 0.4.0 does not have. The project
plans to add them. The last section lists the chapters that describe the limits
of this version.

## Automatic numbers in ordered lists {#roadmap-auto-numbering}

The marker `#.` will start an item of an ordered list, and Docbake will supply
the number. In this version, Docbake reads `#.` as text. Start each item with a
number. Refer to [Lists](markdown/lists.md#ordered-lists).

## Simple tables {#roadmap-simple-tables}

The simple table syntax of Pandoc (`simple_tables`) is not available. A simple
table has no pipe characters, and a line of hyphens below the header sets the
columns. In this version, use one of the available table types: pipe tables,
multiline tables, or grid tables. Refer to [Tables](markdown/tables.md).

## Translation of fixed text {#roadmap-localization}

The `lang` document parameter selects the language of the words that Docbake
adds to the output. Refer to [Labels](builder/theme-dev.md#theme-labels). The
text for screen readers in the HTML templates of the built-in theme is in
English for all languages, for example the `aria-label` attribute "Search
documentation".

## Limits of this version {#roadmap-limits}

These chapters describe limits that are not planned features:

- [Images](markdown/images.md#images-formats) -- text in SVG images in DOCX
  output
- [Text](markdown/text.md#text-escapes) -- backslash escapes in PDF and DOCX
  output
- [Text](markdown/text.md#inline-html) -- HTML tags in the source files
- [Diagrams](markdown/diagrams.md#mermaid-diagrams) -- Mermaid diagrams in HTML
  output
- [GitHub Action](builder/github-action.md) -- the supported runners
