# Themes and settings

## Theme directory {#theme-dir}

A theme is a directory with files that have conventional names:

~~~
theme-dir/
  template.html              Template for single-page HTML
  template-multipage.html    Template for multi-page HTML
  template.typ               Template for PDF (Typst)
  style.css                  CSS (embedded into HTML as {{ style }})
  theme.puml                 PlantUML theme (inserted into each diagram)
  theme.mmd                  Mermaid theme (inserted into each diagram)
  theme.d2                   D2 theme (inserted into each diagram)
  docx.yaml                  DOCX style settings (page, fonts, colors, styles)
  theme.yaml                 Theme parameters (selected with --theme-set)
  assets/                    Static files that the templates refer to
  fonts/                     Font files for PDF output (Typst --font-path)
~~~

All files are optional. To build a given format, the theme needs only the
related template. For example, to build HTML, the theme needs only
`template.html`.

If a custom theme has no `docx.yaml` file, the Builder uses the `docx.yaml` file
of the `default` theme with the default values of the `default` theme
parameters. The `init-theme` command writes this file into the exported theme.

## Default theme {#default-theme}

If you do not give the `-t`/`--theme` flag, the Builder uses the built-in theme
`default`. This theme is compiled into the executable file, together with its
font files.

The theme uses the fonts of a font set in these roles:

- PDF: the serif font for body text, the sans font for headings and the title, the
  mono font for code.
- HTML and DOCX: the sans font for body text and headings, the mono font for code.

The default theme has two parameters. Set them with the `--theme-set` flag (see
[Theme parameters](#theme-parameters)).

`fonts`

:  The font set. The default is `academic`.

   - `academic` -- PT Serif, PT Sans, PT Mono
   - `corporate` -- IBM Plex Serif, IBM Plex Sans, IBM Plex Mono
   - `versatile` -- Source Serif 4, Source Sans 3, Source Code Pro
   - `contemporary` -- Literata, Inter, Fira Code (with code ligatures)
   - `neutral` -- Noto Serif, Noto Sans, Noto Sans Mono

   Each font set has the weights 400 and 700, upright and italic. The mono fonts
   have the upright styles only. PT Mono has only the weight 400. The files are in
   the `fonts/<set>/` directory of the theme, with the license file of each font
   family.

`web-fonts`

:  The source of the fonts in HTML output. The default is `cdn`.

   - `cdn` -- the HTML page loads the fonts from Google Fonts.
   - `bundled` -- the Builder copies the font files of the selected set to
     `assets/fonts/<set>/` in the output directory, and the HTML page loads them from
     there. The page needs no network access for the fonts.

For example, the command below makes a PDF with the IBM Plex fonts:

~~~
$ docbake --theme-set fonts=corporate build -f pdf -i doc/en/index.md -o out.pdf
~~~

The command below makes an HTML site that has its fonts in the output directory:

~~~
$ docbake --theme-set fonts=neutral --theme-set web-fonts=bundled \
    build -f site -i doc/en/index.md -o out -b doc
~~~

PDF output embeds the fonts into the PDF file. DOCX output and Google Docs
publication do not embed the fonts. The DOCX file refers to the fonts by name.
The reader of the DOCX file must have the fonts on the system, or the word
processor uses other fonts.

To make a custom theme, export the built-in theme with the `init-theme` command.
Then edit the exported files:

~~~
$ docbake init-theme my-theme
$ ls my-theme/
docx.yaml  fonts  style.css  template-multipage.html  template.html
template.typ  theme.d2  theme.mmd  theme.puml  theme.yaml
~~~

Then use the theme in a build:

~~~
$ docbake -t my-theme build -f page -i doc/en/index.md -o target/out.html -b doc
~~~

The Builder resolves the `-t`/`--theme` flag in this order:

1. The name of a built-in theme (`default`)
2. The path to a local theme directory

For example, the command below selects the built-in theme `default` explicitly:

~~~
$ docbake -t default build -f page -i doc/en/index.md -o target/out.html -b doc
~~~

## Theme parameters {#theme-parameters}

A theme can have parameters. The `theme.yaml` file in the theme directory
defines them. Each parameter has a default value and a list of permitted values:

~~~yaml
parameters:
  fonts:
    default: academic
    values:
      academic: {serif: PT Serif, sans: PT Sans, mono: PT Mono}
      corporate: {serif: IBM Plex Serif, sans: IBM Plex Sans, mono: IBM Plex Mono}
  web-fonts:
    default: cdn
    values:
      cdn: {}
      bundled:
        assets: ["fonts/{{ theme.fonts.name }}"]
  mode:
    default: light
    values: [light, dark]
~~~

`values` is a map or a list:

- A map gives each value a name and a set of fields.
- A list gives only the value names. These values have no fields.

The global flag `--theme-set KEY=VALUE` selects a value. You can give the flag
more than one time. If you give the same key two times, the last value applies.
A parameter without a `--theme-set` flag uses its default value. The Builder
stops with an error in these conditions:

- The flag does not have the form `KEY=VALUE`.
- The theme has no parameter `KEY`. The error lists the parameters.
- The parameter has no value `VALUE`. The error lists the permitted values.
- The theme has no `theme.yaml` file.

The templates, `docx.yaml`, and the diagram themes get the parameters in the
`theme` variable. For each parameter, `theme.<key>` is an object with the fields
of the selected value and the field `name`, the name of the value. A value
cannot have its own field `name`. For example, with `--theme-set
fonts=corporate`:

- `theme.fonts.name` is `corporate`.
- `theme.fonts.sans` is `IBM Plex Sans`.
- `theme.mode.name` is `light`.

A key with a dash needs the bracket form of Tera, for example
`theme["web-fonts"].name`. A theme without `theme.yaml` gives an empty `theme`
variable.

The `theme` variable replaces a front matter parameter with the name `theme`.
Templates can read the front matter parameter as `front_matter.theme`.

The `assets` field of a value is a list of paths relative to the theme
directory. A path is a file or a directory. The Builder renders each path with
Tera and the `theme` variable. For HTML output (`page`, `site`, `serve`, and
`watch`), the Builder copies each path of the selected values to `assets/<path>`
in the output directory. For example, the path `fonts/academic` goes to
`assets/fonts/academic/`. Other output formats do not copy these paths.

The Builder renders `docx.yaml` with Tera and the `theme` variable before it
reads the file. Without the `--theme-set` flag, the `init-theme` command exports
the theme files without changes.

If you give `--theme-set KEY=VALUE` to the `init-theme` command, the exported
`theme.yaml` file has `VALUE` as the default of the parameter `KEY`. The Builder
changes only the `default:` line of each parameter that you set. All other lines
and comments do not change. Thus the exported theme uses the selected values
without the `--theme-set` flag:

~~~
$ docbake --theme-set fonts=corporate init-theme my-theme
$ docbake -t my-theme build -f pdf -i doc/en/index.md -o out.pdf -b doc
~~~

For this change, each parameter that you set must be a block mapping that has
the `default:` key on its own line, as in the example above. If the Builder
cannot find this line, it stops with an error and does not export the theme.

## Theme fonts {#theme-fonts}

For PDF output, the Builder gives the `fonts/` directory of the theme to Typst
with the `--font-path` flag. For the built-in theme, the Builder writes the font
files to a temporary directory for the time of the build.

Typst searches the fonts on the system together with the fonts in the
`--font-path` directory. If a font of the same family is installed on the
system, Typst can use the installed font in place of the theme files, or
together with them. Examples:

- An installed variable font of Fira Code can replace the static Fira Code files
  of the `contemporary` set. The PDF then can contain a different weight, for
  example Fira Code Light.
- The `academic` set has PT Mono only with the weight 400. If PT Mono Bold is
  installed on the system, Typst uses it for bold code text.

To find the fonts in a PDF file, use a PDF tool, for example `pdffonts out.pdf`.

The `typst` format writes the `.typ` file and the document assets. It does not
write the theme font files. To compile the `.typ` file with the fonts of the
theme, give the font directory to Typst. For the built-in theme, export the
theme with `init-theme` first:

~~~
$ docbake init-theme my-theme
$ docbake build -f typst -i doc/en/index.md -o out -b doc
$ typst compile --font-path my-theme/fonts out/index.typ
~~~

## Base directory {#base-dir}

The `-b`/`--base` flag sets the root directory for the resolution of absolute
paths in `include` directives and links. The Builder resolves paths that start
with `/` relative to the base directory. All included files and resources must
be in the base directory.

If you do not give the flag, the base directory is the directory of the input
file.

~~~
$ docbake build -f page -i doc/en/index.md -o out.html -b doc
~~~

In this example, the base directory is `doc/`. The absolute path
`/assets/image.png` in the Markdown source resolves to `doc/assets/image.png`.

## Templates {#templates}

The [Tera](https://keats.github.io/tera/) template engine processes the
templates. The section [Output formats](formats.md) describes the variables that
are available to a template. Each template in the default theme has a comment
that lists all available variables.

### CSS

If the theme directory contains the `style.css` file, the Builder reads it and
gives it to the template in the `style` variable. A template usually writes its
content in a `<style>` tag:

~~~html
<style>{{ style | safe }}</style>
~~~

### Static assets

The Builder copies the `assets/` directory of the theme into the output
directory. Templates can refer to these files with a relative path, for example:

~~~html
<img src="{{ asset_prefix }}assets/logo.svg" alt="logo" />
~~~

The `asset_prefix` variable is empty for single-page HTML and PDF. For
multi-page HTML, it contains the relative path back to the output root (for
example, `../`).

### Logo {#logo}

The theme logo is the first file of this list in the `assets/` directory of the
theme:

1. `logo.svg`
2. `logo.png`
3. `logo.jpg`
4. `logo.jpeg`

The theme logo is optional. The built-in theme `default` has no logo. The `logo`
front matter parameter sets a different logo for a document (see [Document
parameters](../document.md#document-parameters)). The Builder copies this file
to the `static` subdirectory of the output directory.

The templates get the path to the logo in the `logo` variable. The path is
relative to the output root. If the document has no logo, the `logo` variable is
not set. Templates show the logo only when the variable is set:

~~~html
{% if logo %}
<img src="{{ asset_prefix }}{{ logo }}" alt="logo" />
{% endif %}
~~~

DOCX output and Google Docs publication put the logo on the title page and in
the page header. The `logo` section of `docx.yaml` sets the logo heights.

## Diagram themes {#diagram-themes}

The Builder applies the files `theme.puml`, `theme.mmd`, and `theme.d2` to each
diagram of the related type. Thus all diagrams in the document get the same
fonts, colors, and styles.

The Builder renders each diagram theme file with Tera and the `theme` variable
(see [Theme parameters](#theme-parameters)). It renders the full file, together
with the comments. Then it removes the empty lines and the comment lines:

- Lines that start with `'` (PlantUML comments).
- Lines that start with `%%`, but not with `%%{` (Mermaid comments). A `%%{` line
  is a Mermaid directive, and the Builder keeps it.
- Lines that start with `#` (D2 comments).

Text that starts with `{{`, `{%`, or `{#` is Tera syntax, also in a comment
line. The cache key of a diagram is the diagram source with the theme. Thus a
different `--theme-set` value gives new diagrams.

PlantUML and the Mermaid command-line tool (`mmdc`) measure the text with the
fonts that are installed on the system. If the fonts of the font set are not
installed, the tool calculates the box sizes with a fallback font. HTML and PDF
output show the text in the SVG images with the font of the set. Thus the text
can go out of a box, or a box can have too much empty space. Install the fonts
of the font set on the system to prevent this problem. In HTML output, the
browser draws the Mermaid diagrams with the fonts of the page. DOCX output gets
PNG images of the diagrams. The diagram tool draws these images with the
installed fonts.

### PlantUML

The Builder inserts the content of `theme.puml` into each PlantUML diagram
immediately after the `@start...` line. The default theme uses the sans and the
mono fonts of the font set:

~~~
skinparam defaultFontName "{{ theme.fonts.sans }}"
skinparam defaultMonospacedFontName "{{ theme.fonts.mono }}"
~~~

PlantUML reads the text between the first and the last quote of a `skinparam`
value without changes. Thus a font name needs no escape.

### Mermaid

The Builder inserts the content of `theme.mmd` before the source of each Mermaid
diagram. Usually this content is a `%%{init: ...}%%` directive. The default
theme uses the sans font of the font set:

~~~
%%{init: {"theme": "base", "themeVariables": {"fontFamily": "{{ theme.fonts.sans | replace(from="\\", to="\\\\") | replace(from="\"", to="\\\"") }}"}}}%%
~~~

The `replace` filters escape `\` and `"` in the JSON string.

If a diagram already contains its own `%%{init:` directive, the Builder does not
apply the theme. This prevents conflicts.

### D2

The Builder inserts the content of `theme.d2` before the source of each D2
diagram. D2 has its own theme system. Refer to the [D2
documentation](https://d2lang.com/tour/themes).

## Artifact cache {#cache}

The Builder keeps a cache of rendered diagrams (PlantUML, Mermaid, D2, Draw.io).
The cache makes repeated builds faster. By default, the cache is in the standard
platform directory:

- Linux: `~/.cache/docbake`
- macOS: `~/Library/Caches/docbake`

To use a different cache directory, use the `--cache <dir>` flag. To disable the
cache, use the `--no-cache` flag.
