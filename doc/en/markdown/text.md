# Text {#text}

The text of a document has paragraphs, inline markup, and headings. This chapter
gives their syntax, and the rules for heading identifiers, which you use for
each link to a section. It also covers backslash escapes, block quotes, thematic
breaks, bracketed spans, and inline HTML.

## Paragraphs and line breaks {#text-paragraphs}

An empty line separates two paragraphs. Docbake reads a line break in a
paragraph as a space, so you can wrap the source lines at any column. The `fmt`
command wraps paragraphs at 80 columns. Refer to [the `fmt`
command](../builder/cli.md#fmt) in the chapter Command line.

~~~markdown
This is the first paragraph. Its source
has two lines.

This is the second paragraph.
~~~

:::related
# Result

This is the first paragraph. Its source has two lines.

This is the second paragraph.
:::

To start a new line in a paragraph, make a hard line break. Put a backslash
(`\`) at the end of the line, or put two or more spaces there.

~~~markdown
First line\
Second line (break with a backslash)

First line··
Second line (break with two spaces)
~~~

In this listing, each `·` character shows one space.

:::related
# Result

First line\
Second line (break with a backslash)

First line  
Second line (break with two spaces)
:::

:::tip
Use the backslash. It is visible in the source. Some editors remove the spaces
at the end of a line when they save the file.
:::

## Inline markup {#text-inline-markup}

Inline markup changes the style of words in a paragraph.

Table: Inline markup syntax {#inline-markup}

| Syntax              | Result            |
| ------------------- | ----------------- |
| `*italic*`          | *italic*          |
| `_italic_`          | _italic_          |
| `**bold**`          | **bold**          |
| `__bold__`          | __bold__          |
| `***bold italic***` | ***bold italic*** |
| `~~strikethrough~~` | ~~strikethrough~~ |
| `` `code` ``        | `code`            |

- You can put one markup inside another: `**bold with *italic* words**`.
- An underscore in a word is a usual character. For example, the name
  snake_case_name needs no special marks.
- An asterisk in a word starts markup. Refer to [Backslash
  escapes](#text-escapes).
- For code in a sentence, refer to [Code spans](code.md#code-spans).

### Typographic characters in PDF output

In PDF output, Typst replaces these character sequences:

- Two hyphens (`--`) become an en dash.
- Three hyphens (`---`) become an em dash.
- Three periods (`...`) become an ellipsis.
- Straight quotation marks (`"` and `'`) become typographic quotation marks.

The other output formats show these characters as you write them.

## Headings {#headings}

A heading starts with one to six `#` characters and a space. The number of `#`
characters sets the heading level.

~~~markdown
# Chapter

## Section

### Subsection
~~~

- Put an empty line before and after a heading.
- A line with more than six `#` characters is a usual paragraph.
- Do not write section numbers in the heading text. PDF output adds a number to
  each heading.
- An include block can move the headings of an included file to a lower level.
  Refer to [File inclusion](../document.md#include).

Docbake also reads the CommonMark headings that have a line of `=` or `-`
characters below the text. The `fmt` command changes these headings to the `#`
form.

### Heading identifiers {#text-heading-ids}

Each heading has an identifier (ID). A link to the section uses this ID. Refer
to [Links in the document](links.md#document-links).

To set the ID, write it in curly brackets at the end of the heading:

~~~markdown
## Heading {#header-id}
~~~

In HTML output, the result is this element:

~~~html
<h2 id="header-id">Heading</h2>
~~~

An explicit ID stays the same when you change the heading text, so the links to
the section continue to work. An explicit ID must be unique in the full
document. If two elements have the same explicit ID, the build stops with an
error.

The curly brackets can also contain classes and other attributes, for example
`## Heading {#header-id .wide data-level="2"}`. HTML output writes them on the
heading element. Refer to [Identifiers and attributes](links.md#labels).

If a heading has no explicit ID, Docbake makes an automatic ID from the heading
text. A heading can contain inline markup. The ID comes from the text without
the markup.

- Docbake removes digits, hyphens, and underscores from the start of the text and
  changes all letters to lowercase.
- Each sequence of spaces, hyphens, and underscores becomes one hyphen.
- All other punctuation of the ASCII character set (the basic Latin letters,
  digits, and punctuation) goes away. Letters, digits, and all non-ASCII
  characters stay.
- An empty result becomes `heading`. If the document already has the ID, Docbake
  adds `-1`, `-2`, and so on, in the order of the included files.

Table: Examples of automatic heading identifiers {#text-heading-id-examples}

| Heading                   | Identifier            |
| ------------------------- | --------------------- |
| `# 1. Introduction`       | `introduction`        |
| `## Hello_World: Foo.Bar` | `hello-world-foobar`  |
| `## C++ & C#`             | `c-c`                 |
| `## Параметры документа`  | `параметры-документа` |
| `## ???`                  | `heading`             |
| `## Repeat` (first)       | `repeat`              |
| `## Repeat` (second)      | `repeat-1`            |

:::warning
Give an explicit ID to a heading that contains non-ASCII punctuation, for
example `«` or `»`. Typst does not accept these characters in a link target, and
the automatic ID of such a heading stops a PDF build.
:::

### Headings and the table of contents {#text-toc}

The table of contents contains the headings of the document, with the headings
of all included files. To remove a heading from the table of contents, give it
the class `.unlisted` or the class `.unnumbered`. The two classes have the same
effect.

~~~markdown
## Change history {.unlisted}
~~~

The heading stays in the text, and links to the heading work.

HTML
:  The table of contents contains all heading levels. It does not contain a heading
   with one of the two classes.

PDF
:  The table of contents contains three heading levels. The classes have no effect:
   the heading stays in the table of contents and has a number.

DOCX
:  The table of contents contains three heading levels. The classes have no effect.

## Backslash escapes {#text-escapes}

A backslash before a punctuation character of the ASCII character set removes
the markup function of the character. Backslash escapes work only in HTML
output. PDF output, DOCX output, and a Confluence page show the backslash.

~~~markdown
\*not italic\*\
\# not a heading\
\[not a link\]
~~~

:::related
# Result

\*not italic\*\
\# not a heading\
\[not a link\]
:::

These methods show a literal character in all output formats:

- Put the text in a code span: `` `2*3*4` ``.
- Put a space on each side of the character: `2 * 3 * 4`. Markup characters
  between two spaces have no markup function.

HTML character references, for example `&copy;`, have the same limit as
backslash escapes. A backslash before a letter or a digit is a usual backslash.
Escapes have no effect in code spans and code blocks, where the output shows all
characters as they are.

## Block quotes {#block-quotes}

A block quote is a sequence of lines that start with the `>` character. A block
quote can contain any block element, also another block quote.

~~~markdown
> This is a quote.
>
> > A nested quote.
>
> The quote continues.
~~~

:::related
# Result

> This is a quote.
>
> > A nested quote.
>
> The quote continues.
:::

A block quote can contain lists, code blocks, and other markup:

~~~markdown
> An example with code:
>
> ```
> code in a quote
> ```
>
> - list item
~~~

:::related
# Result

> An example with code:
>
> ```
> code in a quote
> ```
>
> - list item
:::

DOCX
:  A nested block quote has the same indent as the block quote that contains it.

## Thematic breaks {#text-thematic-breaks}

A line of three or more `-`, `*`, or `_` characters makes a thematic break. The
output shows a horizontal line between two parts of the text.

~~~markdown
Text before the break.

---

Text after the break.
~~~

:::related
# Result

Text before the break.

---

Text after the break.
:::

Put an empty line before a line of `-` characters. Without the empty line,
Docbake reads the text line before it as a heading. The `fmt` command writes
each thematic break as `---`.

## Bracketed spans {#text-spans}

A bracketed span gives an ID, classes, or other attributes to a part of a
paragraph. Write the text in square brackets and the attributes in curly
brackets directly after it. Use a span with an ID as a link target in a
paragraph.

~~~markdown
The [maximum file size]{#text-span-example} is 10 MB.

Refer to the [size limit](#text-span-example).
~~~

:::related
# Result

The [maximum file size]{#text-span-example} is 10 MB.

Refer to the [size limit](#text-span-example).
:::

HTML
:  The span becomes a `<span>` element with the ID, the classes, and the other
   attributes. A span with a class, for example `[text]{.highlight}`, gets its
   style from the style sheet (`style.css`) of a [custom
   theme](../builder/theme-dev.md#custom-themes-css).

PDF
:  The ID is a link target. The classes and the other attributes have no effect.

DOCX
:  The span is usual text, and a link to its ID is plain text. Refer to [Links in
   DOCX output](links.md#links-docx).

Confluence
:  The page gets an anchor with the ID at the position of the span.

## Inline HTML {#inline-html}

Docbake removes the HTML tags that you write in a source file. Use Markdown
syntax and the Docbake extensions for all markup.

~~~markdown
Text with an <abbr title="Hypertext Markup Language">HTML</abbr> tag.

<div style="color: red">
An HTML block.
</div>
~~~

:::related
# Result

Text with an <abbr title="Hypertext Markup Language">HTML</abbr> tag.

<div style="color: red">
An HTML block.
</div>
:::

The result shows the text between the inline tags, without the tags. The HTML
block is not in the result. An HTML block starts with a block tag, for example
`<div>`, at the start of a line. It ends at the next empty line.

:::warning
Do not put document text in an HTML block. Docbake removes the block and its
text from the output.
:::

HTML
:  The comment `<!-- raw HTML omitted -->` replaces each inline tag and each HTML
   block. The text between inline tags stays.

PDF
:  Docbake removes inline tags and HTML blocks. The text between inline tags stays.

DOCX
:  The same as PDF output.

Confluence
:  Docbake removes inline tags. It sends HTML blocks to Confluence without changes.

Markdown
:  The output contains the HTML without changes.

The tag `<br>` in a table cell is the one exception. It makes a line break in
the cell. Refer to [Hard line breaks in cells](tables.md#tables-line-breaks).

An HTML comment (`<!-- text -->`) is also HTML, so the text of a comment does
not show in the document.

## Related topics {#text-related}

- [Code blocks](code.md) -- code spans and blocks of source code.
- [Links and footnotes](links.md) -- links to headings and to other elements.
- [Lists](lists.md) -- bullet lists, ordered lists, and definition lists.
- [Document structure](../document.md#include) -- heading levels of included
  files.
