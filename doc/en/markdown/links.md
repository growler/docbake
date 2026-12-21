# Links and footnotes {#links}

A link points to a web page, to a file, or to an element of the document that
has an identifier (ID). Docbake validates each link to a file or to an ID during
a build, and it reports the links that have no target. This chapter gives the
link forms, the rules for IDs and captions, and the syntax of footnotes.

In this chapter:

- [Link forms](#links-forms) -- the syntax of a link.
- [Links in the document](#document-links) -- links to sections, files, and
  elements, links by title, and broken links.
- [Identifiers and attributes](#labels) -- the elements that can be a link
  target.
- [Captions](#captions) -- titles and IDs for tables, code blocks, and images.
- [Footnotes](#footnotes) -- notes at the end of the page or the document.

## Link forms {#links-forms}

CommonMark has three forms of a link: the inline link, the automatic link, and
the reference link.

### Inline links

An inline link has the link text in square brackets and the target in
parentheses. Write the parentheses directly after the square brackets. A title
in quotation marks can come after the target.

~~~markdown
The [CommonMark specification](https://spec.commonmark.org/) gives the syntax.

The [CommonMark site](https://commonmark.org/ "CommonMark home page") has a
tutorial.
~~~

:::related
# Result

The [CommonMark specification](https://spec.commonmark.org/) gives the syntax.

The [CommonMark site](https://commonmark.org/ "CommonMark home page") has a
tutorial.
:::

In HTML output, the title becomes the `title` attribute of the `<a>` element. A
browser shows it as a tooltip when the pointer is on the link. PDF and DOCX
output do not use the title.

If the target contains spaces, put it in angle brackets, for example
`[Report](<annual report.pdf>)`.

A link accepts classes and other attributes in curly brackets after the
parentheses, for example `[text](https://example.com){.external}`. HTML output
writes them on the `<a>` element.

### Automatic links {#links-automatic}

Docbake makes a link from a URL (a web address) or an email address in the text.
The link text is the address.

~~~markdown
The specification is at https://spec.commonmark.org/.

Send your questions to someone@example.com.

The project page: <https://example.com/docbake>
~~~

:::related
# Result

The specification is at https://spec.commonmark.org/.

Send your questions to someone@example.com.

The project page: <https://example.com/docbake>
:::

- A URL without marks becomes a link if it starts with `www.`, `http://`, or
  `https://`.
- An email address without marks becomes a link.
- A URL in angle brackets becomes a link. This is the CommonMark form.

PDF output shows the angle brackets as a part of the link text. For a document
that you build to PDF, write the URL without the angle brackets.

Write an email address without angle brackets. If text comes before an address
in angle brackets in the same line, the link gets an incorrect target.

### Reference links {#links-reference}

A reference link has two parts: the link in the text and the link definition.
The link in the text contains only a link label in square brackets. The
definition gives the target for the link label. Reference links keep long
addresses out of the paragraphs.

~~~markdown
The media type is in [RFC 7763]. Refer also to the
[CommonMark specification][spec].

[RFC 7763]: https://www.rfc-editor.org/rfc/rfc7763.html "The text/markdown Media Type"
[spec]: https://spec.commonmark.org/
~~~

:::related
# Result

The media type is in [RFC 7763]. Refer also to the [CommonMark
specification][spec].

[RFC 7763]: https://www.rfc-editor.org/rfc/rfc7763.html "The text/markdown Media Type"

[spec]: https://spec.commonmark.org/
:::

- The form `[label]` uses the link label as the link text. The form
  `[text][label]` has its own link text.
- A definition has the link label in square brackets, a colon, and the target. A
  title in double quotation marks or in parentheses can come after the target.
- A definition can be before or after the link, but it must be in the same file.
  Put all definitions at the end of the file.
- If a link label has no definition, the output shows the square brackets and
  the link label as text.

## Links in the document {#document-links}

A link can point to any element of the document that has an ID, for example a
heading, a caption, or a code block. For the full list, refer to [Identifiers
and attributes](#labels).

~~~markdown
[Link to an ID in the same file](#footnotes)

[Link to an ID in a different file](text.md#headings)

[Link to a file](text.md)
~~~

:::related
# Result

[Link to an ID in the same file](#footnotes)

[Link to an ID in a different file](text.md#headings)

[Link to a file](text.md)
:::

The targets in this example are sections of this guide.

- A target that starts with `#` points to an ID in the same file. For an ID in a
  different file, write the path to the file before the `#` character.
- A target without `#` points to the first heading of the file.
- The file must be a part of the document: the root file or an included file.
- Each output format converts the link to its own form. For example, the `site`
  output format makes a link to the page of the file.

### Paths in links {#links-paths}

A path in a link is relative or absolute:

- Docbake finds a relative path from the directory of the file that contains the
  link.
- An absolute path starts with `/`. Docbake finds it from the base
  directory[^vscode]. Refer to [Base directory](../document.md#base-dir).

The path must point to a file in the base directory or in one of its
subdirectories. The same rules apply to the paths of image files.

Use relative paths for links in a part of a document. You can then include this
part in another document, and the links continue to work.

[^vscode]:
    Visual Studio Code also finds a link that starts with `/` from the workspace
    folder. If the base directory is the workspace folder, the links work in the
    editor and in the build.

### Links by title {#links-by-title}

You can make a link to a heading with the heading text as the target. Write the
heading text as the link title, without inline markup. For a heading in the same
file, write only `#` as the target. For a heading in a different file, write the
path to the file.

~~~markdown
[Inline links](# "Inline links")

[Typographic characters](text.md "Typographic characters in PDF output")
~~~

:::related
# Result

[Inline links](# "Inline links")

[Typographic characters](text.md "Typographic characters in PDF output")
:::

Docbake converts the title to an ID with the rules for [heading
identifiers](text.md#text-heading-ids). Then it looks for this ID in the file.

- Letter case and punctuation in the title have no effect.
- The link finds a heading that has an automatic ID. For a heading with an
  explicit ID, write the ID in the link.
- The link also finds a caption or a code block description with the same text.

### Links to other files {#links-files}

A link can point to a file that is not a Markdown file, for example an archive:
`[Examples](examples.zip)`. The path rules are the same as for Markdown files.
HTML output copies the file to the `static` directory in the output directory
and changes the link to this copy.

### Broken links {#links-broken}

A broken link is a link to a file or to an ID that Docbake cannot find. Docbake
prints a `broken link` message with the file name and the line number.

These links stop the build:

- A link to a different file, when the ID is not in that file.
- A link by title to a different file, when that file has no such heading.
- A link to a file that does not exist.
- A link to a Markdown file that is not a part of the document.

A broken link to an ID in the same file gives only the message. A link by title
to a heading in the same file has the same result. The build continues, and the
exit status is 0:

~~~
$ docbake build -f page -i index.md -o out/index.html
index.md:7: broken link [Limits](#limits): anchor '#limits' not found in index.md
~~~

:::tip
Read the output of the `check` command even when the check passes. A broken link
to an ID in the same file does not change the exit status.
:::

For the full output and the `--broken-links` flag, refer to [Handle broken
links](../builder/cli.md#cli-broken-links) in the chapter Command line.

### Links in DOCX output {#links-docx}

DOCX output has link targets only for headings, captions, links, and images. A
link to the ID of any other element, for example a code block or a bracketed
span, becomes plain text.

### Links in PDF output {#links-pdf}

In PDF output, a link in a heading is not a link target. A link to the ID of
that link becomes plain text.

## Identifiers and attributes {#labels}

An ID is the name of an element, and links use it as a target. You write an
explicit ID in curly brackets: `{#my-id}`. Docbake makes an automatic ID from
the text of some elements, with the rules for [heading
identifiers](text.md#text-heading-ids).

Table: Elements that can have an ID {#links-anchor-types}

| Element        | Syntax                        | Source of the ID                     |
| -------------- | ----------------------------- | ------------------------------------ |
| Heading        | `# Text {#id}`                | Explicit, or automatic from the text |
| Caption        | `Table: Text {#id}`           | Explicit, or automatic from the text |
| Code block     | ```` ```rust Description ```` | Automatic from the description       |
| Code block     | ```` ```rust {#id} ````       | Explicit                             |
| Image          | `![Alt](image.png){#id}`      | Explicit only                        |
| Diagram        | ```` ```mermaid {#id} ````    | Explicit only                        |
| Fenced div     | `:::{#id}`                    | Explicit only                        |
| Bracketed span | `[text]{#id}`                 | Explicit only                        |
| Link           | `[text](target){#id}`         | Explicit only                        |

A table has no ID of its own. To make a link to a table, give the table a
[caption](#captions). For the forms of a fenced div, refer to [Fenced
divs](../markdown.md#fenced-divs).

- All elements use one set of IDs. A code block cannot get the ID of a heading.
- An explicit ID must be unique in the full document, with all included files. A
  repeated explicit ID stops the build with an error.
- If an automatic ID is already in the document, Docbake adds a suffix (`-1`,
  `-2`, and so on).
- An automatic ID changes when the text of the element changes. Give an explicit
  ID to each element that other files link to.
- Use lowercase letters, digits, and hyphens of the ASCII character set (the
  basic Latin characters) in an explicit ID. These characters work in all output
  formats.

### Attributes {#links-attributes}

The curly brackets can contain more than the ID:

~~~
{#id .class key=value}
~~~

`#id`
:  The ID of the element.

`.class`
:  A class. You can write more than one class.

`key=value`
:  Any other attribute. Put a value with spaces in double quotation marks:
   `key="two words"`.

Headings, links, images, code blocks, fenced divs, and bracketed spans accept
attributes. HTML output writes the classes and the other attributes on the
element. You can use them in the style sheet (`style.css`) of a [custom
theme](../builder/theme-dev.md#custom-themes-css).

Some attributes have a function in Docbake:

- The `.unlisted` class of a heading. Refer to [Headings and the table of
  contents](text.md#text-toc).
- The `start` attribute and the `.as-code` class of a code block. Refer to [Code
  block attributes](code.md#code-block-attributes).
- The `width` and `height` attributes of an image. Refer to [Image
  attributes](images.md#image-attributes).
- The `if-format` and `if-variant` attributes of a fenced div. Refer to
  [Conditional content](conditional.md).

## Captions {#captions}

A caption gives a title and an ID to a table, a code block, or an image. PDF and
DOCX output also give it a number. A caption is a separate paragraph that starts
with one of three prefixes:

- `Table:` for a table. Refer to [Table captions](tables.md#table-caption).
- `Listing:` for a code block. Refer to [Code block
  captions](code.md#code-block-caption).
- `Figure:` for an image or a diagram. Refer to [Image
  captions](images.md#image-captions).

~~~markdown
Table: Ports of the gateway

| Port | Use     |
| ---- | ------- |
| 8080 | HTTP    |
| 8443 | HTTPS   |

The [table of ports](#ports-of-the-gateway) lists the two ports.
~~~

:::related
# Result

Table: Ports of the gateway

| Port | Use   |
| ---- | ----- |
| 8080 | HTTP  |
| 8443 | HTTPS |

The [table of ports](#ports-of-the-gateway) lists the two ports.
:::

- Put the caption directly before the block, with an empty line between them.
- Docbake attaches a caption to the block directly after it. If that block
  cannot have a caption, Docbake attaches the caption to the block directly
  before it. Tables, code blocks, images, diagrams, and fenced divs can have a
  caption.
- If no such block is next to the caption, the caption is a usual paragraph.
  Docbake prints a warning with the text `no adjacent captionable block`.
- Docbake makes the ID from the caption text with the rules for [heading
  identifiers](text.md#text-heading-ids). In the example, the ID is
  `ports-of-the-gateway`.
- To set the ID, write `{#id}` at the end of the caption, for example `Table:
  Ports of the gateway {#gateway-ports}`.
- A [link by title](#links-by-title) finds a caption that has an automatic ID:
  `[table](# "Ports of the gateway")`.
- The prefixes `table:`, `listing:`, and `figure:` in lowercase letters also
  work.
- Use the prefix that agrees with the type of the block. If the two disagree,
  PDF output takes the word before the number from the block and DOCX output
  takes it from the prefix.

HTML
:  The caption text is above the block. It has no number.

PDF
:  A table caption and a figure caption are below the block. A listing caption
   is above the block. Each caption has a word and a number, for example "Table
   1: Ports of the gateway". Tables, figures, and listings have separate number
   sequences.

DOCX
:  The caption is above the block, with a word and a number as in PDF output.

Confluence
:  The caption text is a paragraph in italic below the block. It has no number.

The word before the number follows the `lang` document parameter. Refer to
[Language](../document.md#document-lang).

## Footnotes {#footnotes}

A footnote adds a note and does not break the main text. The syntax has two
parts: the footnote reference `[^label]` in the text, and the footnote
definition, which starts with `[^label]:`.

~~~markdown
Docbake numbers the footnotes[^order] in the sequence of the references[^long].

[^order]: A footnote with one paragraph.

[^long]:
    A footnote with two paragraphs. The first paragraph starts on a new line.

    Each line of the two paragraphs has an indent of four spaces.
~~~

:::related
# Result

Docbake numbers the footnotes[^order] in the sequence of the references[^long].

[^order]: A footnote with one paragraph.

[^long]:
    A footnote with two paragraphs. The first paragraph starts on a new line.

    Each line of the two paragraphs has an indent of four spaces.
:::

- The footnote label is only a name in the source. The output shows a number at
  the position of the reference.
- A definition can have more than one paragraph. Indent each paragraph after the
  first with four spaces. The first paragraph can start on a new line with the
  same indent.
- The definition can be before or after the reference, but it must be in the
  same file. Each file has its own set of footnote labels.
- If a footnote label has no definition in the file, the output shows the
  reference as text. The output does not show a definition that has no
  reference.

HTML
:  In the `page` output format, all footnotes are at the end of the document, in
   one number sequence. In the `site` output format, the footnotes of each page
   are at the end of that page. The numbers start from 1 on each page. Each
   footnote has a link back to its reference. The `footnotes` theme parameter
   can also show the text of each footnote beside its reference on a wide
   screen. Refer to [Footnotes](../builder/themes.md#themes-footnotes).

PDF
:  Each footnote is at the bottom of the page that contains its reference. The
   numbers go in one sequence through the full document.

DOCX
:  The same as PDF output.

Confluence
:  All footnotes are in a section at the end of the page.

Markdown
:  The definitions are at the end of the output file.

You can use one footnote label in two or more references. In HTML output, these
references show the same number, and the footnote has a link back to each
reference. In PDF and DOCX output, each reference makes a separate footnote with
its own number.

## Related topics {#links-related}

- [Text](text.md#headings) -- headings and the rules for automatic IDs.
- [Code blocks](code.md#extended-info-string) -- the ID of a code block.
- [Images](images.md) -- links to image files and figure captions.
- [Document structure](../document.md) -- included files and the base directory.
- [Command line](../builder/cli.md#check) -- the `check` command.
