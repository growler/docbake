# Markdown overview {#markdown}

The Quick start used headings, lists, a table, and an admonition. This chapter
names the base syntax, lists the extensions that Docbake adds, and explains the
example convention of the syntax chapters. Use it to find the section for any
piece of syntax.

## CommonMark base {#markdown-commonmark}

Markdown has many dialects. Docbake uses the
[CommonMark](https://spec.commonmark.org/) specification as the base syntax.
These sections give the base syntax:

- [Paragraphs and line breaks](markdown/text.md#text-paragraphs)
- [Italic, bold, and other inline markup](markdown/text.md#text-inline-markup)
- [Headings](markdown/text.md#headings)
- [Literal characters and backslash escapes](markdown/text.md#text-escapes)
- [Block quotes](markdown/text.md#block-quotes) and [thematic
  breaks](markdown/text.md#text-thematic-breaks)
- [Code spans](markdown/code.md#code-spans) and [code
  blocks](markdown/code.md#code-fenced)
- [Links](markdown/links.md#links-forms)
- [Bullet lists](markdown/lists.md#bullet-lists) and [ordered
  lists](markdown/lists.md#ordered-lists)
- [Blocks in a list item](markdown/lists.md#lists-blocks), for example a code
  block in a step of a procedure
- [Images](markdown/images.md#images-syntax)

Docbake removes the HTML tags that you write in a source file. This applies to
HTML, PDF, and DOCX output. Refer to [Inline
HTML](markdown/text.md#inline-html).

Syntax of other Markdown dialects works only when it is in the list of
[extensions](#markdown-extensions). For example, Docbake reads the GitHub alert
`> [!NOTE]` as a block quote. Use an [admonition](markdown/admonitions.md) for
such a block.

## Extensions {#markdown-extensions}

Docbake adds these extensions to CommonMark. Each link goes to the section that
gives the syntax.

- Text
  - [Strikethrough text](markdown/text.md#text-inline-markup) (`~~text~~`)
  - [Heading attributes](markdown/text.md#headings) (`# Title {#id .class}`)
  - [Bracketed spans](markdown/text.md#text-spans) (`[text]{#id .class}`)
- Code
  - [Syntax highlighting](markdown/code.md#code-highlighting) in code blocks
  - [Descriptions](markdown/code.md#extended-info-string) in the info string of
    a code block (```` ```rust Basic function ````)
  - [Attributes](markdown/code.md#code-block-attributes) and line numbers for
    code blocks (```` ```rust {#id start=1} ````)
- Links
  - [Identifiers and attributes](markdown/links.md#labels) on elements (`{#id}`,
    `{.class}`)
  - [Automatic links](markdown/links.md#links-automatic) for a URL or an email
    address in the text
  - [Links between files](markdown/links.md#document-links)
    (`[text](file.md#id)`) and [links by
    title](markdown/links.md#links-by-title) (`[text](# "Title")`)
  - [Captions](markdown/links.md#captions) for tables, code blocks, and images
    (`Table:`, `Listing:`, `Figure:`)
  - [Footnotes](markdown/links.md#footnotes) (`[^label]`)
- Lists
  - [Definition lists](markdown/lists.md#definition-lists)
  - [Task lists](markdown/lists.md#task-lists) (`- [x] Done`)
- Tables
  - [Pipe tables](markdown/tables.md#pipe-tables)
  - [Multiline tables](markdown/tables.md#multiline-tables)
  - [Grid tables](markdown/tables.md#grid-tables)
  - [Line breaks in cells](markdown/tables.md#tables-line-breaks) (`<br>`)
- Blocks
  - [Fenced divs](#fenced-divs) (`:::name`)
  - [Admonitions](markdown/admonitions.md) (`:::note`, `:::tip`, `:::warning`,
    `:::caution`, `:::important`, `:::related`)
  - [Blocks for specified output formats](markdown/conditional.md#if-format)
    (`:::{if-format="html"}`)
  - [Blocks for specified document variants](markdown/conditional.md#if-variant)
    (`:::{if-variant="enterprise"}`)
- Images and diagrams
  - [Image attributes](markdown/images.md#image-attributes)
    (`![Alt](a.png){width=50%}`)
  - [PlantUML diagrams](markdown/diagrams.md#plantuml-diagrams)
  - [Mermaid diagrams](markdown/diagrams.md#mermaid-diagrams)
  - [Typst diagrams](markdown/diagrams.md#typst-diagrams)
  - [D2 diagrams](markdown/diagrams.md#d2-diagrams)
  - [Draw.io diagrams](markdown/diagrams.md#drawio-diagrams)
- Document
  - [Front matter](document.md#document-parameters) in YAML format with the
    document parameters
  - [Include blocks](document.md#include) (`:::include`)

## Fenced divs {#fenced-divs}

A fenced div is a block between two lines of three or more colons (`:::`).
Docbake uses fenced divs for admonitions, include blocks, conditional content,
and the result boxes of this guide. The opening line has one of two forms:

~~~markdown
:::note
The short form has one class name after the colons.
:::

:::{.note #backup-note data-team="ops"}
The attribute form has classes, an ID, and other attributes in curly brackets.
:::
~~~

Result:

:::note
The short form has one class name after the colons.
:::

:::{.note #backup-note data-team="ops"}
The attribute form has classes, an ID, and other attributes in curly brackets.
:::

`:::note` is the short form of `:::{.note}`. A space after the opening colons is
optional. The closing line contains only colons. A fenced div can contain any
block, also another fenced div. Put an empty line before and after a fenced div.

The class or the attributes select the function of the fenced div:

- A class that is an admonition type, for example `note`, makes an
  [admonition](markdown/admonitions.md).
- The class `include` makes an [include block](document.md#include).
- The attributes `if-format` and `if-variant` make [conditional
  content](markdown/conditional.md).
- Any other class makes a plain block. HTML output writes it as a `<div>`
  element with the classes, the ID, and the other attributes. PDF and DOCX
  output show only the content of the block.

For the attribute syntax, refer to [Identifiers and
attributes](markdown/links.md#labels).

:::warning
Do not make a link to the ID of a plain fenced div in a document that you build
to PDF. PDF output keeps the ID only for an admonition, and the link stops the
build.
:::

## Example convention {#markdown-examples}

The syntax chapters show each example in two parts:

1. A listing with the Markdown source.
2. A box with the title "Result". The box contains the same markup, and Docbake
   builds it with the document.

The result box shows the real output of Docbake for the output format that you
read. This is an example in this convention:

~~~markdown
Docbake supports *italic* text, `code`, and [links](https://example.com).

- First item
- Second item
~~~

:::related
# Result

Docbake supports *italic* text, `code`, and [links](https://example.com).

- First item
- Second item
:::

The convention has these variations:

- When the result is an admonition or another fenced div, the line "Result:"
  replaces the box.
- Some listings have no live result, because the result needs a different file
  or a different output format. The text then gives the result in words.
- In DOCX output, the frame of the result box is only around the title and the
  paragraphs of the box.

If a feature differs between the output formats, a list after the result gives
the difference for HTML, PDF, DOCX, Confluence, and Markdown output.

To try an example, put it in a file with a front matter that sets `title`. As an
alternative, add `--meta title Test` to the `build` command. The `page` and
`site` output formats need a title.
