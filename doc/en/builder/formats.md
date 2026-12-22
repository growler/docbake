# Output formats {#output-formats}

Docbake builds one set of Markdown files into six output formats. This chapter
shows what each output format writes and where the files go. It also lists the
differences between the outputs, and the conditions for a reproducible build.

## Format comparison {#formats-comparison}

Select the output format by the use of the document:

- A reader opens one file in a browser and uses the search: `page`. Refer to
  [HTML page and site](#html).
- A web server shows one page for each source file: `site`. Refer to [HTML page
  and site](#html).
- A reader prints the document or gets it as one file: `pdf`. Refer to
  [PDF](#pdf).
- A reviewer edits the document in a word processor: `docx`. Refer to
  [DOCX](#docx).
- You change the Typst markup before the PDF build: `typst`. Refer to
  [Typst](#typst).
- A program reads the full document as plain Markdown: `markdown`. Refer to
  [Markdown](#format-markdown).
- Your team reads Confluence or Google Docs: the `publish` command. Refer to
  [Publishing](publish.md).

Table: Commands and their results {#formats-table}

| Command              | Result                             | Profile      |
| -------------------- | ---------------------------------- | ------------ |
| `build -f page`      | One HTML file                      | `html`       |
| `build -f site`      | One HTML file for each source file | `html`       |
| `build -f pdf`       | One PDF file                       | `pdf`        |
| `build -f typst`     | One `.typ` file                    | `pdf`        |
| `build -f docx`      | One DOCX file                      | `docx`       |
| `build -f markdown`  | One Markdown file                  | `markdown`   |
| `publish confluence` | One Confluence page                | `confluence` |
| `publish gdoc`       | One Google Docs document           | `docx`       |

The profile is the name that `if-format` conditions and the `check -f` flag use.
Refer to [Conditional content](../markdown/conditional.md#format-profiles).

Only the `pdf` output format needs an external tool for the output file itself:
Typst. Diagrams need their own tools. Refer to [External
tools](../install.md#external-tools) in the chapter Installation.

The `-f` flag also accepts three other names: `html` for `page`, `html-multi`
for `site`, and `docx-gdoc` for `docx`. For the rules of the `-o` flag, refer to
[Select the output path](cli.md#cli-output-path) in the chapter Command line.

The `build` command does not stop when a diagram tool fails. Refer to [Build a
document](cli.md#build) in the chapter Command line.

The examples in this chapter use the `handbook` project of the [Quick
start](../quick-start.md): the root file `index.md` and the chapter file
`first-day.md`. Run the commands in the `handbook` directory.

## HTML page and site {#html}

The `page` and `site` output formats write HTML. They use the same theme and the
`html` profile. The `page` output format puts the full document into one file.
The `site` output format writes one page for each source file.

To see the result in a browser while you write, use the [`serve`
command](cli.md#serve). For the fonts and the color modes of the pages, refer to
[Themes](themes.md#default-theme).

### Single page {#formats-page}

~~~
$ docbake build -f page -i index.md -o out/handbook.html
~~~

This command writes the file `out/handbook.html`. The file contains the text of
all source files, the styles, and the scripts. The search index is in the file
`out/assets/search-index.js`. Refer to [Table of contents and
search](#formats-html-toc).

### Site {#formats-site}

~~~
$ docbake build -f site -i index.md -o out/site
~~~

This command writes these files:

~~~text
out/site/
  index.html
  first-day.html
~~~

Docbake makes the pages with these rules:

- The root file and each other source file that has visible content become one
  page each. The root file gets a page also when it contains only an include
  block.
- The page of the root file is `index.html`. If an included file also gives
  `index.html`, for example `index.md` next to the root file, the root file
  keeps its name and the included file gives `index.html`.
- The path of each other page is the path of its source file from the directory
  of the root file. The extension is `.html`.
- A source file that is not below the directory of the root file gets its path
  from the base directory.
- The headings of a page keep the levels that they have in the source file.
- A link to another source file becomes a link to the page of that file.
- Each page has its own footnotes. The footnote numbers start at 1 on each page.

Each page has these navigation elements:

- A sidebar with the tree of all pages. The title of a page is its first
  heading. A root page without headings shows the `title` field of the front
  matter. A different page without headings shows its file name.
- Links to the previous page and to the next page.
- For a page below another page, the path from the top of the tree.
- A list of the headings of the page, with the title "On this page". The
  built-in theme shows this list only in a window that is wider than 1280
  pixels.

The heading level in the [include block](../document.md#include) sets the
position of a page in the tree. A file that you include with `##` goes below the
last file that you included with `#`.

:::tip
Put some text into the root file. A web server then finds `index.html` as the
start page.
:::

Docbake does not delete files from the output directory. If you rename or remove
a source file, delete the output directory before the next build.

### Language set {#formats-language-set}

A language set is one document in more than one language. Each language has its
own root file, for example `docs/en/index.md` and `docs/es/index.md`. To make
the source files of a new language, use the [`translate` command](translate.md).

To build a language set, give more than one root file to the `-i` flag. Only the
`page` and `site` output formats accept more than one root file. The value of
`-o` is always a directory.

~~~
$ docbake build -f site -b docs -i docs/en/index.md docs/es/index.md -o out/site
$ docbake build -f site -b docs -i docs/*/index.md -o out/site
~~~

The first command writes these files:

~~~text
out/site/
  index.html
  en/
    index.html
    first-day.html
  es/
    index.html
    first-day.html
~~~

Docbake builds each root file into its own directory with the rules of the
output format. The name of the directory is the language code. The language code
is the part of the `lang` document parameter before the first hyphen, in
lowercase letters. For example, `es-ES` gives `es`. A root file without `lang`
gets the code `en`. If two root files give the same code, the build stops with
an error. The order of the root files is the order of the languages.

The file `index.html` in the output directory sends the browser to the first
page of the first language.

The header of each page has a language switch. The switch shows the language
code of the page in capital letters, for example `EN`. Click the switch to see
the codes of the other languages. Click a code to open the same page in that
language:

- If the other language has a page with the same path, the browser opens this
  page. The browser stays at the same section of the page, because the
  `translate` command keeps the heading IDs.
- If not, the browser opens the first page of the other language.

The `<head>` element of each page has a `<link rel="alternate" hreflang="...">`
element for each language that has a page with the same path.

Each language directory has its own [document files and theme
files](#formats-html-files) and its own search index.

The `serve` and `watch` commands accept only one root file.

### Document files and theme files {#formats-html-files}

The `page` and `site` output formats can write two directories. For `site`, they
are in the output directory. For `page`, they are next to the HTML file.

`static`
:  The files of the document: the images, the logo, and the other local files
   that the visible text links to. Each file keeps its path from the [base
   directory](../document.md#base-dir).

`assets`
:  The files of the theme: the `assets` directory of a custom theme, and the
   files that the selected theme parameters need, and the search index. The
   built-in theme writes the search index to `assets/search-index.js`. With
   `--theme-set web-fonts=bundled`, it also writes the font files to
   `assets/fonts`.

For example, the handbook gets the image `images/office.png` and the logo
`assets/logo.svg`. The `site` build then writes these files:

~~~text
out/site/
  index.html
  first-day.html
  assets/
    search-index.js
  static/
    assets/
      logo.svg
    images/
      office.png
~~~

All links from the HTML files to these directories are relative. To publish the
result, copy the HTML files together with the two directories.

### Table of contents and search {#formats-html-toc}

In the `page` output format, the sidebar shows the table of contents of the full
document. In the `site` output format, the "On this page" list shows the
headings of one page. To remove a heading from these lists, refer to
[Headings](../markdown/text.md#headings) in the chapter Text.

The header of each page has a search field. The search finds sections by their
heading, by their caption, and by their text. In the `site` output format, the
search finds sections on all pages. To go to the search field, press `/`.

All pages use one search index, the file `assets/search-index.js`. A page loads
the index and the Fuse.js library when the search field gets the focus. The
search also works when the reader opens the HTML file from the disk.

To put the search index into each page, set the `search` theme parameter to
`inline`. To make the output without the search, set it to `off`. Refer to
[Search](themes.md#themes-search).

### Diagrams in HTML {#formats-html-diagrams}

Docbake renders PlantUML, D2, Draw.io, and Typst diagrams during the build. It
puts each result into the HTML file as inline SVG, so diagrams add no files to
the output directory. The browser of the reader renders Mermaid diagrams. With
`--theme-set mermaid=svg`, Docbake also puts Mermaid diagrams into the HTML file
as inline SVG. Refer to [Mermaid in HTML, PDF, and
DOCX](../markdown/diagrams.md#mermaid-pdf) in the chapter Diagrams.

The pages load their fonts and two script libraries from the internet. Refer to
[Reproducible output](#formats-reproducible).

## PDF {#pdf}

The `pdf` output format writes one PDF file. Docbake makes the PDF with the
[Typst](https://typst.app/) typesetting system. The `typst` command must be in
`PATH`. Refer to [External tools](../install.md#external-tools) in the chapter
Installation.

~~~
$ docbake build -f pdf -i index.md -o out/handbook.pdf
~~~

This command writes `out/handbook.pdf` and no other files.

Figure: The steps of a PDF build {#formats-pdf-steps}

~~~plantuml
@startuml
left to right direction
rectangle "Markdown\nfiles" as md
rectangle "Typst markup\nof the text" as body
rectangle "Full\n.typ file" as typ
rectangle "PDF\nfile" as pdf
md --> body : Docbake
body --> typ : template.typ
typ --> pdf : typst compile
@enduml
~~~

A PDF build has these steps:

1. Docbake translates the text of the document to Typst markup.
2. Docbake puts this markup into the `template.typ` template of the theme. The
   result is the full `.typ` file. Refer to [PDF
   template](theme-dev.md#pdf-template) in the chapter Custom themes.
3. Docbake writes the `.typ` file and the document files to a temporary
   directory.
4. Docbake runs `typst compile` and gives the fonts of the theme to Typst. Refer
   to [Fonts in each output format](themes.md#theme-fonts) in the chapter
   Themes.
5. Typst writes the PDF file to the output path.

If the `typst` command is not in `PATH`, the build stops with this message:

~~~
$ docbake build -f pdf -i index.md -o out/handbook.pdf
Error: failed to start `typst compile`

Caused by:
    No such file or directory (os error 2)
~~~

## Typst {#typst}

The `typst` output format writes the `.typ` file of a PDF build and stops before
the `typst compile` step. Use it to examine or to change the Typst markup, or to
compile the PDF on another computer.

~~~
$ docbake build -f typst -i index.md -o out/typst
~~~

The command writes `out/typst/index.typ`. If the `-o` flag ends with `.typ`, it
gives the output file, and the directory of that file is the output directory.
The output directory can contain more files:

- The `.typ` file has the name of the root file. It contains the PlantUML,
  Mermaid, D2, and Typst diagrams as SVG text.
- A `static` directory contains the images of the document, as for HTML output.
- An `assets` directory contains the static files of the theme, if the theme has
  an `assets` directory. Refer to [Static
  assets](theme-dev.md#custom-themes-assets) in the chapter Custom themes.
- Each Draw.io diagram is a PDF file next to the `.typ` file, for example
  `drawio-0.pdf`.

To make the PDF file, run `typst compile out/typst/index.typ`. The output
directory does not contain the fonts of the theme. To give them to Typst, refer
to [Fonts in each output format](themes.md#theme-fonts) in the chapter Themes.

## DOCX {#docx}

The `docx` output format writes one DOCX file for Microsoft Word and compatible
programs. The file contains all images and diagrams.

~~~
$ docbake build -f docx -i index.md -o out/handbook.docx
~~~

The `publish gdoc` command uses the same renderer. So `build -f docx` shows you
the document that Docbake sends to Google Docs. Refer to [Google
Docs](publish.md#google-docs) in the chapter Publishing.

The DOCX file has these properties:

Styles
:  Each element has a named style, for example `Title`, `Heading1`, `Caption`,
   `CodeBlock`, `Quote`, or `DataTable` for tables. To change the page size, the
   fonts, and the colors, refer to [DOCX styles](theme-dev.md#docx-styles) in
   the chapter Custom themes.

Table of contents
:  The table of contents is a field of the word processor. The file tells Word
   to update the fields when it opens the file. Word then asks to update the
   fields and shows the correct page numbers. Until the fields update, each
   entry shows the page number 1.

Diagrams and images
:  Docbake renders each diagram to PNG and converts an SVG logo or image to PNG.
   For the limits, refer to [Images](../markdown/images.md#images-formats).

Fonts
:  The file refers to fonts by name and contains no font files. Refer to [Fonts
   in each output format](themes.md#theme-fonts) in the chapter Themes.

Document properties
:  The title of the document, and a custom property `Version`.

## Markdown {#format-markdown}

The `markdown` output format writes the full document as one Markdown file. Use
it to see the document after Docbake joins the source files. You can also give
the file to a program that reads plain Markdown.

~~~
$ docbake build -f markdown -i index.md -o out/handbook.md
~~~

Docbake makes these changes to the source text:

- It replaces each include block with the text of the included files.
- It removes the front matter.
- It moves each heading to the level that the include block sets.
- It gives each heading an explicit identifier (ID).
- It changes each link to another source file into a link to an ID.
- It moves all footnote definitions to the end of the file.
- It removes the blocks that are hidden for the `markdown` profile.
- It changes each image path to a path from the base directory.
- It writes the Markdown text of each block again. For example, each heading
  starts with `#` characters. The items of an ordered list get consecutive
  numbers from the number of the first item. A thematic break is `---`, or `***`
  at the start of the file.
- It formats the text with the rules of the [`fmt` command](cli.md#fmt).

For example, `first-day.md` has the link `[welcome page](index.md#welcome)`. In
the output file, this link is `[welcome page](#welcome)`.

Other parts of the text stay as they are in the source:

- Docbake does not render diagrams. A diagram code block stays a code block, and
  a link to a diagram file stays an image link. So this output format needs no
  diagram tools.
- Docbake does not copy image files.
- Inline HTML stays in the text.
- A conditional block that is visible keeps its `if-format` and `if-variant`
  attributes.
- A footnote keeps its label.

:::note
If two source files use the same footnote label, the output contains two
definitions with this label. Use labels that are unique in the document when you
build this output format.
:::

When the `fmt` rules cannot format a block of the output, the block stays as
Docbake writes it. Then `build` writes this line to `stderr`:

~~~text
warning: <file>:<line>: the block is not formatted: <reason>
~~~

`<file>` is the output file, and `<line>` is the line of the block in the output
file. The warning does not change the exit status.

## Differences between the outputs {#formats-differences}

Each syntax chapter shows how its element differs between the outputs, directly
after the example. This list has the differences that belong to the full
document:

HTML
:  The page header shows the title. There is no title page. Headings have no
   numbers. The table of contents has all heading levels.

PDF
:  The document starts with a title page and a table of contents with three
   heading levels. The `toc-depth` theme parameter sets the number of levels.
   Headings have numbers, for example `1.2.1.` The page header shows the logo
   and the title. The page footer shows the version and the page number.

DOCX
:  The document starts with a title page and a table of contents with three
   heading levels. Headings have no numbers. The page header and the page footer
   are the same as in PDF output. A document without the `title` parameter has
   no title page.

Confluence
:  The page starts with the table of contents macro of Confluence. Refer to
   [Confluence](publish.md#confluence) in the chapter Publishing.

Markdown
:  The file has no title page and no table of contents.

The title page shows the logo, the title, the subtitle, the version, the date,
and the author. Docbake reads these values from the [document
parameters](../document.md#document-parameters). A value that the document does
not set is missing on the title page.

For the differences of one element, refer to these sections:

- [Captions](../markdown/links.md#captions) -- position and numbers.
- [Footnotes](../markdown/links.md#footnotes) -- end of the document or bottom
  of the page.
- [Inline HTML](../markdown/text.md#inline-html) -- HTML tags in each output.
- [Links in the document](../markdown/links.md#document-links) -- links that
  become plain text.
- [Images](../markdown/images.md#images-formats) -- text in SVG image files in
  DOCX output.
- [Mermaid in HTML, PDF, and DOCX](../markdown/diagrams.md#mermaid-pdf) -- the
  renderer for each output.

## Reproducible output {#formats-reproducible}

Two builds give the same output files when these items are the same: the source
files, the Docbake version, the theme with its theme parameters, and the
versions of the diagram tools. This is true for the output formats `page`,
`site`, `typst`, `docx`, and `markdown`.

A PDF file contains its creation time, so two builds give different files. To
get the same PDF file, set the `SOURCE_DATE_EPOCH` environment variable to a
fixed time before each build. Typst reads this variable.

~~~
$ SOURCE_DATE_EPOCH=1700000000 docbake build -f pdf -i index.md -o out/handbook.pdf
~~~

Docbake reads a rendered diagram from the artifact cache when the diagram source
is the same. A new version of a diagram tool does not change a cached diagram.
Refer to [Artifact cache](cli.md#cache) in the chapter Command line.

The `build` and `check` commands open no network connection. The `publish`
command and the `auth gdoc` command connect to the Confluence server or to
Google.

A PDF file, a DOCX file, and a Markdown file need no network when a reader opens
them. An HTML page of the built-in theme loads these resources in the browser of
the reader:

- The fonts, from Google Fonts. With `--theme-set web-fonts=bundled`, the page
  uses the font files in `assets/fonts`.
- The Fuse.js library for the search, version 6.6.2, from the jsDelivr content
  delivery network (CDN). The page loads it only when the search field gets the
  focus. With `--theme-set search=inline`, the page loads it when it opens. With
  `--theme-set search=off`, the page does not load it.
- The Mermaid library, version 12.4.0, from the same CDN, only on a page with a
  Mermaid diagram. With `--theme-set mermaid=svg`, the page does not load it.

## Related topics {#formats-related}

- [Command line](cli.md) -- the `build` command and the output path.
- [Conditional content](../markdown/conditional.md#if-format) -- text that only
  some output formats show.
- [Publishing](publish.md) -- Confluence and Google Docs.
- [Themes](themes.md) -- theme selection, fonts, and color modes.
- [Custom themes](theme-dev.md#templates) -- the templates of the HTML and PDF
  output formats.
