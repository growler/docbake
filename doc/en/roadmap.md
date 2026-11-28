# Planned features {#roadmap}

This chapter lists the features that Docbake 0.2.2 does not have. The project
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

Docbake adds some words to the output, and the `lang` document parameter does
not change all of them. These words are English in any language:

- The [default titles of admonitions](markdown/admonitions.md#admonitions-types),
  for example "Note" and "Warning"
- The word "Version" on the title page of PDF and DOCX output
- The text of the HTML controls, for example "Previous" and "Next" in the `site`
  output format

In PDF output, the caption words "Table" and "Figure" and the title of the table
of contents do change with `lang`. The caption word "Listing" changes only for
Russian. Refer to [Document structure](document.md#document-lang).

## Limits of this version {#roadmap-limits}

These chapters describe limits that are not planned features:

- [Images](markdown/images.md#images-formats) -- text in SVG images in DOCX output
- [Text](markdown/text.md#text-escapes) -- backslash escapes in PDF and DOCX
  output
- [Text](markdown/text.md#inline-html) -- HTML tags in the source files
- [Diagrams](markdown/diagrams.md#mermaid-diagrams) -- Mermaid diagrams in HTML
  output
- [Conditional content](markdown/conditional.md#conditional-elements) --
  conditions on include blocks in the `site` output format
- [GitHub Action](builder/github-action.md) -- the supported runners
