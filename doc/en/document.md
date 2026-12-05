# Document structure {#document-structure}

A Docbake document is a tree of [Markdown](markdown.md) files with one root
file. Read this chapter before you divide a document into files.

In this chapter:

- [Root file](#document-root-file) -- the file that you build
- [File inclusion](#include) -- include blocks and heading levels
- [Base directory](#base-dir) -- how Docbake finds a file from a path
- [Front matter](#document-front-matter) -- the block that sets the parameters
- [Document parameters](#document-parameters) -- the reference of all parameters

The examples use the handbook of the [Quick start](quick-start.md), with three
more files:

~~~text
handbook/
  index.md          the root file
  first-day.md
  tools.md
  tools/
    git.md
  assets/
    logo.svg
~~~

## Root file {#document-root-file}

The root file is the file that you give to the `-i` flag. It does two things:

- Its front matter sets the document parameters, for example the title.
- Its text and its include blocks set the sequence of the chapters.

Any Markdown file can be a root file, so you can build one chapter alone. A link
from the chapter to a file that is not in this build is then a broken link.
Refer to [Command line](builder/cli.md#cli-broken-links).

## File inclusion {#include}

An include block puts the contents of other files into a file. The block starts
with the line `:::include` and ends with the line `:::`. Each line in the block
is a heading that contains one link to a file.

In the handbook, the root file includes two files, and `tools.md` includes a
third file:

`index.md`
:  ~~~markdown
   # Welcome {#welcome}

   :::include
   # [First day](first-day.md)
   # [Team tools](tools.md)
   :::
   ~~~

`tools.md`
:  ~~~markdown
   # Team tools

   :::include
   ## [Git](tools/git.md)
   :::
   ~~~

`tools/git.md`
:  ~~~markdown
   # Git

   ## Branch names
   ~~~

The `markdown` output format writes the result as one file. Its headings show
the structure of the document:

~~~
$ docbake build -f markdown -i index.md -o out/handbook.md
$ grep "^#" out/handbook.md
# Welcome {#welcome}
# First day {#first-day}
# Team tools {#team-tools}
## Git {#git}
### Branch names {#branch-names}
~~~

The entry for `tools/git.md` is a level 2 heading, so each heading of this file
moves down by one level.

These are the primary rules:

- The link text of an entry is only for the writer. The output shows the
  headings of the included file.
- A relative path starts from the directory of the file that contains the block.
  A path that starts with `/` starts from the [base directory](#base-dir).
- An include block is a [fenced div](markdown.md#fenced-divs): a block between
  two lines that start with `:::`. It must be at the top level of the file. It
  cannot be in a list, in an admonition, or in another fenced div.
- Docbake removes the front matter of an included file.

### Heading level shift {#document-level-shift}

The heading level of an entry in the include block sets the shift for the
headings of the included file. The table shows the result for a level 1 heading
and a level 2 heading of the file.

Table: Heading level shift {#document-level-shift-table}

| Entry in the include block | `# Title` becomes | `## Section` becomes |
| -------------------------- | ----------------- | -------------------- |
| `# [Title](file.md)`       | Level 1           | Level 2              |
| `## [Title](file.md)`      | Level 2           | Level 3              |
| `### [Title](file.md)`     | Level 3           | Level 4              |

Level 6 is the deepest heading level. If the shift gives a level that is more
than 6, the heading gets level 6.

:::tip
Start each file with a level 1 heading. Then only the include block sets the
depth of the file in the document, and you can use the same file at another
depth in another document.
:::

### More rules for include blocks {#document-include-rules}

The contents of a block:

- A block can have two or more entries. Docbake includes the files in the
  sequence of the entries.
- Text in the block that is not a heading with one link stops the build.
- The link target is a file path without a fragment (`#id`). The heading of an
  entry cannot have attributes.
- A file can have more than one include block, with text between the blocks.
  Text after a block comes after the text of the included files.

The included files:

- If the file of an entry does not exist, the build stops with the error `failed
  to resolve` and the full path that Docbake looked for. The message does not
  name the file that contains the include block.
- An included file can have its own include blocks. A file that includes itself,
  directly or through other files, stops the build with the error `include cycle
  detected`.
- You can include one file two or more times if its headings have no explicit
  IDs. Docbake adds `-1`, `-2` to the automatic IDs of the copies. A repeated
  explicit ID stops the build.

The joined document:

- A link to a source file becomes a link to the related heading in the output.
  Refer to [Links and footnotes](markdown/links.md#document-links).
- In the `site` output format, each included file becomes one HTML page. Refer
  to [Output formats](builder/formats.md#formats-site).

## Base directory {#base-dir}

The base directory is the root of the document sources. It has two functions:

- A path that starts with `/` starts from the base directory. This rule applies
  to include blocks, links, images, and the `logo` parameter.
- All files of the document must be in the base directory. A path that goes out
  of the base directory is an error: `escapes the project root`.

If you do not set the base directory, it is the directory of the root file. For
the handbook, this is the `handbook` directory. The path `/assets/logo.svg` in
the file `tools/git.md` is thus the file `handbook/assets/logo.svg`.

Table: Path resolution {#document-path-table}

| Path                                     | Start point                                 |
| ---------------------------------------- | ------------------------------------------- |
| `image.png` in a Markdown file           | The directory of the file that has the path |
| `../assets/image.png` in a Markdown file | The directory of the file that has the path |
| `logo: assets/logo.svg` in front matter  | The directory of the root file              |
| `/assets/image.png` in any location      | The base directory                          |

The `-b` (`--base`) flag sets the base directory. You need it when a file refers
to a file above the directory of the root file. For example, the root file of
this guide is `doc/en/index.md`, and its logo is `../assets/logo.svg`. Each
command for this guide has the flag `-b doc`:

~~~
$ docbake build -f page -i doc/en/index.md -o out.html -b doc
~~~

The base directory has two more effects:

- The [`serve`](builder/cli.md#serve) and [`watch`](builder/cli.md#watch)
  commands build the document again when a file in the base directory changes.
- HTML output copies images to the `static` directory of the output. Each image
  keeps its path from the base directory. Refer to [Output
  formats](builder/formats.md#formats-html-files).

:::tip
Use relative paths in links and images. Then you can move a directory of
chapters into another document, and its links stay correct.
:::

## Front matter {#document-front-matter}

The front matter is a block of text in the [YAML] data format at the start of
the root file. The block starts and ends with a line of three hyphens. The front
matter of the handbook sets seven document parameters:

~~~markdown
---
title:    Team Handbook
subtitle: For new team members
author:   Jane Doe
version:  "1.0"
date:     2026-01-15
lang:     en-US
logo:     assets/logo.svg
---
# Welcome {#welcome}
~~~

These rules apply:

- The first line of hyphens must be the first line of the file. If text or an
  empty line comes before it, Docbake reads the block as document text and sets
  no document parameters.
- Docbake uses only the front matter of the root file.
- The front matter must be a YAML mapping (lines of the form `key: value`). If
  it is not, the build stops with the error `invalid YAML front matter`.

:::warning
The built-in theme needs the `title` parameter for the `page` and `site` output
formats. Without `title`, the build stops with the error ``Variable `title` is
not defined``. All other document parameters are optional.
:::

## Document parameters {#document-parameters}

A document parameter is a key of the front matter.

### Title page parameters {#document-title-parameters}

Five parameters describe the document: `title`, `subtitle`, `author`, `version`,
and `date`. The built-in theme shows them in these places:

HTML
:  The page header shows `title` and `subtitle`. In the `page` output format, it
   also shows `author` and `date`. The browser tab shows `title`. HTML output
   does not show `version`.

PDF
:  The title page shows the five values. The page header shows `title`, and the
   page footer shows `version`. The file properties contain `title` and
   `author`.

DOCX
:  The title page shows the five values. The page header shows `title`, and the
   page footer shows `version`. The file properties contain `title`.

Markdown
:  The output file has no front matter.

`title`
:  The title of the document. Docbake also uses it as the name of the Google
   Docs document. If `confluence.path` is not set, `title` is the title of the
   Confluence page.

`subtitle`
:  A second line below the title.

`author`
:  The author of the document, as one string. For two or more authors, write the
   names in one string: `author: Jane Doe, John Roe`. A YAML list, for example
   `author: [Ann, Bob]`, works only in PDF output, which shows `Ann, Bob`. The
   `page` output format and DOCX output then show no author.

`version`
:  The version of the document. On the title page of PDF and DOCX output, the
   text is the word "Version" in the document language and the value. Put the
   value in quotation marks. Without them, YAML reads `1.10` as the number 1.1.

`date`
:  The date of the document. Docbake shows the text as you write it and does not
   examine its format. The recommended format is `YYYY-MM-DD`.

:::warning
Do not use the double quotation mark (`"`) in `title`, `subtitle`, `author`, and
`date`. The built-in theme puts these values into the Typst source as they are.
A double quotation mark stops the PDF build.
:::

### Language {#document-lang}

`lang`
:  The language tag of the document, for example `en-US` or `ru-RU`. The default
   is `en`. The Internet standard [RFC 5646] gives the form of the tag.

A tag that is not valid stops the build with the error `invalid language tag`.
The `markdown` output format and the `publish confluence` command do not examine
the tag.

The language selects the words that Docbake adds to the output:

- The default titles of admonitions, for example "Note"
- The words "Table", "Figure", and "Listing" in captions
- The title of the table of contents and the word "Version" on the title page
- The text of the HTML pages, for example "On this page" and "Previous"

The built-in theme has these words in English, Russian, and Spanish. For all
other languages, the words are in English. A theme can add a language or change
the words. Refer to [Labels](builder/theme-dev.md#theme-labels).

HTML
:  The `lang` attribute of the page gets the tag.

PDF
:  [Typst](install.md#install-typst) gets the language and the region. Typst
   uses them for hyphenation.

DOCX
:  The text gets the language.

### Logo {#document-logo}

`logo`
:  The path to the logo file of the document, for example `logo:
   assets/logo.svg`. The file format must be SVG, PNG, or JPEG.

The logo of the document replaces the logo of the theme. These rules apply:

- A relative path starts from the directory of the root file. A path that starts
  with `/` starts from the [base directory](#base-dir).
- The file must be in the base directory.
- If the file does not exist or has another format, the build stops with an
  error.
- If you do not set `logo`, the document uses the theme logo. If the theme has
  no logo, the document has no logo. Refer to [Custom
  themes](builder/theme-dev.md#logo) for the logo of a theme.

HTML
:  The page header shows the logo.

PDF
:  The logo is on the title page and in the page header of the pages after the
   title page.

DOCX
:  The logo is in the same positions as in PDF output. Docbake converts an SVG
   logo to PNG.

### PDF link {#document-pdf}

`pdf`
:  The path to a PDF file of the document, for example `pdf: ../guide.pdf`. The
   built-in theme then shows a PDF button in the page header, to the left of the
   color mode button. The button opens the PDF file.

The value is one of these:

- A string. All languages use this path.
- A mapping from a language code to a path, for example `{en: ../pdf/en.pdf, ru:
  ../pdf/ru.pdf}`. Each language uses the path of its language code. A language
  without a path has no PDF button. The language code is the first part of the
  `lang` document parameter, in lowercase.

These rules apply:

- A relative path starts from the output root. In a [language
  set](builder/formats.md#formats-language-set), the output root of a language
  is the directory of that language, for example `out/en/`.
- Each page of `site` output gets the correct relative link to the PDF file.
- A path that starts with `http://`, `https://`, or `/` stays as it is.
- Docbake does not copy the PDF file and does not examine it. Put the PDF file
  at the path yourself.
- Only the `page` and `site` output formats use this parameter.

The PDF link is a part of the presentation. You can set it for one build with
the `--meta` flag, and keep it out of the front matter:

~~~
$ docbake build -f site -i en/index.md -i ru/index.md -o out/site \
    --meta pdf.en ../../pdf/guide-en.pdf --meta pdf.ru ../../pdf/guide-ru.pdf
~~~

In this example, the PDF files are in `out/pdf/`.

### Variants {#document-variants}

`variants`
:  A list of variant names, for example `variants: ["enterprise", "internal"]`.
   The `if-variant` attribute of a fenced div uses these names to show or hide
   the content of the fenced div.

The value must be a YAML list of strings. Any other value stops the build. Refer
to [Conditional content](markdown/conditional.md#if-variant).

### Publishing targets {#document-publish-parameters}

Two parameters tell the `publish` command where to put the document.

`confluence`
:  The target page in Confluence, with the keys `server`, `space`, and `path`.
   Refer to [Publishing](builder/publish.md#confluence).

`google-docs`
:  The target document in Google Docs, with the keys `id` and `folder`. Refer to
   [Publishing](builder/publish.md#google-docs).

### Other keys {#document-other-keys}

`abstract`
:  A summary of the document. Only the `page` output format shows it, in the
   header of the page. The value is HTML text. Markdown markup has no effect in
   it.

`abstract_title`
:  The heading of the abstract. The default is "Abstract".

`glossary`
:  The path of the glossary file for the `translate` command. The build does not
   use this key. Refer to
   [Translation](builder/translate.md#translate-glossary).

You can add your own keys to the front matter. Docbake gives each key of the
front matter to the templates of the theme as a variable. The built-in theme
uses only the document parameters of this chapter. For example, it does not use
a `keywords` key. A custom theme can use any key. Refer to [Custom
themes](builder/theme-dev.md#templates).

### Parameter overrides {#document-parameter-override}

The `--meta`, `--meta-drop`, and `--meta-file` flags change the document
parameters for one build. They do not change the root file.

~~~
$ docbake build -f pdf -i index.md -o out/handbook.pdf --meta version "1.1"
~~~

Refer to [Command line](builder/cli.md#metadata-overrides). To read a document
parameter in a script, use the `meta` command. Refer to [Command
line](builder/cli.md#meta).

## Related topics {#document-structure-related}

- [Links and footnotes](markdown/links.md) -- links between files and IDs.
- [Conditional content](markdown/conditional.md#if-variant) -- the use of
  `variants`.
- [Command line](builder/cli.md) -- the `build` command and the flags that
  change document parameters.
- [Publishing](builder/publish.md) -- the `confluence` and `google-docs`
  parameters in use.

[YAML]: https://yaml.org/

[RFC 5646]: https://tools.ietf.org/html/rfc5646
