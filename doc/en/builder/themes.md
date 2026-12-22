# Themes {#themes}

A theme sets the look of the output: the page layout, the fonts, the colors, and
the style of the diagrams. This chapter tells you how to select a theme, how to
set theme parameters, and how the fonts get into each output format. To make
your own theme, refer to [Custom themes](theme-dev.md).

Docbake has one built-in theme with the name `default`. Theme parameters change
its look. For example, this command builds the handbook of the [Quick
start](../quick-start.md) as a PDF file with the IBM Plex fonts:

~~~
$ docbake --theme-set fonts=corporate build -f pdf \
    -i handbook/index.md -o out/handbook.pdf
~~~

## Parts of a theme {#themes-scope}

A theme is a set of files. Each output uses a different part of the theme:

HTML
:  The page template, the style sheet, the web fonts, and the color modes.

PDF
:  The Typst template and the font files. The `typst` output format uses the
   same template.

DOCX
:  The page size, the margins, the fonts, the colors, and the paragraph styles.
   The `publish gdoc` command uses the same settings.

Confluence
:  Only the style of the diagrams.

Markdown
:  No part. The `markdown` output format does not use the theme.

In each output that shows diagrams, the theme sets the style of PlantUML,
Mermaid, and D2 diagrams.

## Select a theme {#themes-select}

The global flag `-t` (`--theme`) selects the theme. Without this flag, Docbake
uses the built-in theme.

~~~
$ docbake -t my-theme build -f page -i handbook/index.md -o out/handbook.html
~~~

Docbake reads the value of the flag in this order:

1. The name of the built-in theme, `default`.
2. The path to a theme directory.

If the value is not `default` and not a directory, the command stops:

~~~
$ docbake -t no-such-dir build -f page -i handbook/index.md -o out/handbook.html
Error: failed to resolve theme path no-such-dir

Caused by:
    No such file or directory (os error 2)
~~~

:::note
The bare value `default` selects the built-in theme, even when a directory with
this name exists. In this case, Docbake shows a warning. To select a local
directory with the name `default`, give a path, for example `./default` or
`default/`.
:::

## The built-in theme {#default-theme}

The built-in theme is a part of the `docbake` executable file, together with its
font files. It needs no installation.

A font set of the theme has three fonts: a serif font, a sans font, and a mono
font. The outputs use these fonts in different roles:

HTML
:  The sans font for body text and headings, and the mono font for code.

PDF
:  The serif font for body text, the sans font for headings and the title, and
   the mono font for code.

DOCX
:  The same roles as in HTML output.

To select a font set, refer to [Font sets](#themes-font-sets).

### Color modes {#themes-color-modes}

HTML output of the built-in theme has a light mode and a dark mode:

- On the first visit, the page uses the color mode of the operating system.
- The button in the page header changes the color mode.
- The browser keeps the last selection in its local storage, with the key
  `docbake-theme`.

Diagrams have the colors of a light page. In dark mode, each diagram stays on a
light panel. To get diagrams with dark colors in dark mode, refer to [Diagram
variants](#themes-diagram-variants).

PDF output and DOCX output have one set of colors.

## Set theme parameters {#theme-parameters}

A theme parameter is a named option of a theme. Each theme parameter has a list
of values and a default value. The global flag `--theme-set KEY=VALUE` selects a
value, as the command at the start of this chapter shows. Docbake 0.3.0 and
later have this flag.

- To set two theme parameters, give the flag twice.
- If you give the same key twice, the last value applies.
- A theme parameter without a `--theme-set` flag has its default value.

The built-in theme has seven theme parameters: `fonts`, `web-fonts`, `search`,
`toc-depth`, `footnotes`, `mermaid`, and `diagram-variants`. A custom theme can
have other theme parameters, or none.

### Font sets {#themes-font-sets}

The `fonts` theme parameter selects the font set. The default value is
`academic`.

Table: Values of the `fonts` theme parameter {#themes-font-set-values}

| Value          | Serif font     | Sans font     | Mono font       |
| -------------- | -------------- | ------------- | --------------- |
| `academic`     | PT Serif       | PT Sans       | PT Mono         |
| `corporate`    | IBM Plex Serif | IBM Plex Sans | IBM Plex Mono   |
| `versatile`    | Source Serif 4 | Source Sans 3 | Source Code Pro |
| `contemporary` | Literata       | Inter         | Fira Code       |
| `neutral`      | Noto Serif     | Noto Sans     | Noto Sans Mono  |

Each serif font and each sans font has a regular and a bold weight, each with an
italic form. Each mono font has a regular and a bold weight, without an italic
form. PT Mono has only the regular weight.

In HTML output, the `contemporary` font set shows code with the ligatures of
Fira Code.

### Web fonts {#themes-web-fonts}

The `web-fonts` theme parameter selects the source of the fonts in HTML output.
The default value is `cdn`.

`cdn`
:  The page loads the fonts from Google Fonts, a content delivery network (CDN).
   The browser of the reader must have access to the internet.

`bundled`
:  Docbake copies the font files of the selected font set to
   `assets/fonts/<set>/` in the output directory, and the page loads them from
   there. Publish the `assets` directory together with the HTML files.

If the browser cannot load a font, it shows the text with a system font.

These commands make an HTML site that has its fonts in the output directory:

~~~
$ docbake --theme-set fonts=neutral --theme-set web-fonts=bundled build -f site \
    -i handbook/index.md -o out/site
$ ls out/site/assets/fonts
neutral
~~~

### Search {#themes-search}

The `search` theme parameter sets the location of the search index in HTML
output, or turns the search off. The default value is `on`.

`on`
:  Docbake writes the search index to `assets/search-index.js` in the output
   directory. Each page shows a search field. The page loads the search index
   and the Fuse.js library when the search field gets the focus. Publish the
   `assets` directory together with the HTML files.

`inline`
:  Docbake writes the search index into each HTML page. Each page shows a search
   field and loads the Fuse.js library when it opens. Docbake does not write
   `assets/search-index.js`. In `site` output, each page contains the search
   index of all pages.

`off`
:  Docbake does not write the search index. The pages have no search field.

A custom theme without the `search` theme parameter gets the search index.

This command makes an HTML site without the search:

~~~
$ docbake --theme-set search=off build -f site -i handbook/index.md -o out/site
~~~

### Table of contents depth {#themes-toc-depth}

The `toc-depth` theme parameter sets the number of heading levels in the table
of contents of PDF output. The values are `1` to `6`. The default value is `3`.

This command makes a PDF file with two heading levels in the table of contents:

~~~
$ docbake --theme-set toc-depth=2 build -f pdf -i handbook/index.md -o out/handbook.pdf
~~~

### Footnotes {#themes-footnotes}

The `footnotes` theme parameter sets the location of the footnote text in HTML
output. The default value is `endnotes`.

`endnotes`
:  The footnotes are in a list at the end of the page. Each footnote reference
   is a link to its footnote in the list.

`sidenotes`
:  The footnotes are in the list at the end of the page, as with `endnotes`.
   Docbake also writes the text of the footnote after each reference. On a wide
   screen, the page shows this text in a column at the right of the text,
   adjacent to the line with the reference. The sidenote has no number.

A `page` file shows the sidenotes when the browser window is 85em wide or wider
(1360 pixels at the default font size). A `site` page shows the sidenotes when
the window is 100em wide or wider (1600 pixels). In a narrower window and in
print, the page shows only the footnote list.

Some footnotes are only in the footnote list:

- A footnote that has a block other than a paragraph, for example a list, a code
  block, or a table.
- A footnote that has references only in other footnotes.

A footnote reference in a table cell gets no sidenote.

The `footnotes` theme parameter changes only the `page` and `site` output
formats and the `serve` command. The other output formats ignore it. A custom
theme without the `footnotes` theme parameter gets endnotes.

This command makes an HTML site with sidenotes:

~~~
$ docbake --theme-set footnotes=sidenotes build -f site -i handbook/index.md -o out/site
~~~

### Mermaid diagrams {#themes-mermaid}

The `mermaid` theme parameter selects the program that renders the Mermaid
diagrams of HTML output. The default value is `client`.

`client`
:  The browser of the reader renders the diagrams with the Mermaid JavaScript
   library. The page loads the library from a CDN, so the reader must have
   access to the internet. The build needs no tool.

`svg`
:  Docbake renders the diagrams during the build and puts them into the page as
   inline SVG. The page does not load the Mermaid library and shows the diagrams
   without JavaScript. Install the [Mermaid CLI](../install.md#install-mermaid)
   (`mmdc`), version 10.9.0 or later.

With `svg`, if `mmdc` is not in `PATH` or fails, Docbake uses its built-in
renderer and prints no message. The built-in renderer ignores the diagram theme
and each `%%{init: ...}%%` directive, so the fonts and the colors of the diagram
can be different.

The Mermaid CLI 11.12.0 uses the same `id` values, for example `arrowhead` and
`computer`, in the SVG of each sequence diagram. If one page has sequence
diagrams with different themes, an arrowhead can have the color of another
diagram. A link to a heading with the same `id`, for example "Computer", can go
to the diagram.

The `mermaid` theme parameter changes only the `page` and `site` output formats
and the `serve` command. The other output formats ignore it. A custom theme
without the `mermaid` theme parameter gets `client`.

This command makes an HTML site with Mermaid diagrams as inline SVG:

~~~
$ docbake --theme-set mermaid=svg build -f site -i handbook/index.md -o out/site
~~~

### Diagram variants {#themes-diagram-variants}

The `diagram-variants` theme parameter sets the number of copies of each diagram
in HTML output. The default value is `light`.

`light`
:  Each diagram has one copy with the colors of a light page. In dark mode, the
   diagram is on a light panel.

`both`
:  Each diagram has a light copy and a dark copy. The page shows the copy for
   the color mode. The dark copy has no panel. Print always has the light copy.

With `both`, Docbake runs the diagram tool two times for each new diagram, and
the HTML file contains the two copies.

These diagrams have only the light copy, on the light panel in dark mode:

- Typst diagrams.
- PlantUML diagrams of the types Salt, Ditaa, and Math (`@startsalt`,
  `@startditaa`, `@startmath`, `@startlatex`), and PlantUML diagrams with a
  `!theme` line.
- PlantUML diagrams whose first line does not start with `@start`, or that have
  more than one `@start` line.
- D2 diagrams that set `theme-id`.
- Mermaid diagrams with their own `%%{init: ...}%%` directive, with the key
  `config` in the front matter, or with indented front matter.
- Mermaid diagrams of the types C4 and Sankey.
- All Mermaid diagrams, if the Mermaid CLI (`mmdc`) is not installed, and each
  Mermaid diagram that the built-in renderer of Docbake makes.

With the default value `client` of the `mermaid` theme parameter, the browser
renders one copy of each Mermaid diagram, and `both` does not change it. To get
two copies, also set `mermaid=svg`.

The dark copy keeps each color that the source of the diagram sets. Make sure
that light text is easy to read on these colors.

If the dark copy of a diagram does not render, the page shows the light copy in
the two color modes. The build prints a warning with the text `dark variant`,
and the exit status is 1.

The `diagram-variants` theme parameter changes only the `page` and `site` output
formats, the `serve` command, and the `check -f html` command. The other output
formats ignore it. A custom theme without the `diagram-variants` theme parameter
gets `light`.

This command makes an HTML site with the two copies of each diagram:

~~~
$ docbake --theme-set diagram-variants=both --theme-set mermaid=svg build -f site \
    -i handbook/index.md -o out/site
~~~

### Errors {#themes-parameter-errors}

Docbake stops with an error message when a `--theme-set` flag is not correct.
The message for an unknown key lists the theme parameters of the theme:

~~~
$ docbake --theme-set color=red check -f html -i handbook/index.md
Error: --theme-set color=red: unknown parameter 'color'; parameters: fonts, web-fonts, search, toc-depth, footnotes, mermaid, diagram-variants
~~~

The message for an unknown value lists the values of the theme parameter. A flag
without a key or without a value gives the message `expected KEY=VALUE`. If a
theme has no theme parameters, each `--theme-set` flag is an error.

Docbake reads the `-t` and `--theme-set` flags in all commands. An incorrect
flag also stops a command that does not use the theme, for example `fmt`.

:::tip
To keep a selection without the `--theme-set` flag, export the theme with the
selected values as its defaults. Refer to [Export a theme with different
defaults](theme-dev.md#theme-yaml-export) in the chapter Custom themes.
:::

## Fonts in each output format {#theme-fonts}

The font set is the same in all outputs, but each output gets the font files in
a different way:

HTML
:  The `web-fonts` theme parameter selects the source of the fonts. Refer to
   [Web fonts](#themes-web-fonts).

PDF
:  PDF output embeds the fonts in the PDF file. The reader needs no installed
   fonts.

DOCX
:  DOCX output and `publish gdoc` do not embed the fonts. The file refers to the
   fonts by name. If a font is not installed on the computer of the reader, the
   word processor shows the text with another font.

For PDF output, Docbake gives the font files of the theme to Typst with the
`--font-path` flag. For the built-in theme, it writes them to a temporary
directory during the build.

Typst also searches the fonts that are installed on the computer. An installed
font of the same family can replace the theme files or add to them. For example,
an installed PT Mono Bold font gives bold code text with the `academic` font
set, which has no bold mono file. An installed Fira Code font can replace the
Fira Code files of the `contemporary` font set. To see the fonts in a PDF file,
use a PDF tool, for example `pdffonts out/handbook.pdf`.

PlantUML and the Mermaid CLI measure the text of a diagram with the installed
fonts. Refer to [Fonts for diagrams](../install.md#diagram-fonts) in the chapter
Installation.

### Compile a Typst file with the fonts of the theme {#themes-fonts-typst}

The `typst` output format does not write the font files of the theme. To compile
the `.typ` file with these fonts, give the font directory to Typst. For the
built-in theme, export the theme first:

~~~
$ docbake init-theme my-theme
Theme 'default' exported to my-theme
$ docbake build -f typst -i handbook/index.md -o out/typst
$ typst compile --font-path my-theme/fonts out/typst/index.typ
~~~

## Logo {#themes-logo}

The built-in theme has no logo. To give a document a logo, set the `logo`
document parameter. Refer to [Logo](../document.md#document-logo) in the chapter
Document structure. To give a theme its own logo, refer to [Theme
logo](theme-dev.md#logo) in the chapter Custom themes.

## Related topics {#themes-related}

- [Custom themes](theme-dev.md) -- your own templates, styles, and theme
  parameters.
- [Output formats](formats.md) -- the files that each output format writes.
- [Command line](cli.md) -- the global flags and the `build` command.
- [Installation](../install.md#diagram-fonts) -- the fonts for diagrams.
