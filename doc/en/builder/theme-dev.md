# Custom themes {#custom-themes}

A custom theme is a directory with templates, a style sheet, and settings files.
Make a custom theme when the theme parameters of the built-in theme are not
enough. For example, your documents must have the colors, the fonts, and the
page layout of your company.

To use a theme, refer to [Themes](themes.md).

In this chapter:

- [Make a theme from the built-in theme](#custom-themes-start) -- the procedure
  to export a theme and to change a color.
- [Theme directory](#theme-dir) -- the files of a theme.
- [Theme parameters file](#theme-yaml) and [Add a font
  set](#custom-themes-font-set) -- your own theme parameters and fonts.
- [Templates](#templates), [CSS and syntax highlighting](#custom-themes-css),
  [Static assets](#custom-themes-assets), and [Theme logo](#logo) -- HTML and
  PDF output.
- [DOCX styles](#docx-styles) -- DOCX output.
- [Diagram themes](#diagram-themes) -- PlantUML, Mermaid, and D2 diagrams.

The examples use the `handbook` project of the [Quick start](../quick-start.md).

## Make a theme from the built-in theme {#custom-themes-start}

The `init-theme` command exports a theme into a directory that it creates.
Without the `-t` flag, it exports the built-in theme. The steps below change the
accent color of the theme.

1. Export the built-in theme. The target directory must not exist.

   ~~~
   $ docbake init-theme my-theme
   Theme 'default' exported to my-theme
   ~~~

2. Edit the exported files. Three files set the accent color:

   - In `style.css`, change `--c-accent`, `--c-accent-hover`, and
     `--c-accent-bg` (HTML output). The file defines them twice: in the `:root`
     rule for light mode and in the `:root[data-theme="dark"]` rule for dark
     mode.
   - In `template.typ`, change the `hfcolor` variable (PDF output). It is the
     color of the page header, the page footer, the level 1 headings, and the
     line on the title page. The link color is a separate `rgb` value in the
     `#show link` rule.
   - In `docx.yaml`, change `accent` in the `colors` section (DOCX output).

3. Build the document with the `-t` flag.

   ~~~
   $ docbake -t my-theme build -f page -i handbook/index.md -o out/handbook.html
   ~~~

4. To see each change in the browser, start the `serve` command with the theme.

   ~~~
   $ docbake -t my-theme serve -f page -i handbook/index.md
   ~~~

In the built-in theme, the accent color of HTML output is green, and the accent
color of PDF and DOCX output is blue.

The `serve` and `watch` commands build the document again when a file in the
theme directory changes. The `check` command does not read the templates and the
`docx.yaml` file. To test a theme, build the document in each output format that
you use.

:::note
If a file is missing in a custom theme, Docbake does not use the file of the
built-in theme. The only exceptions are `docx.yaml` and `labels.yaml`. Refer to
[Theme directory](#theme-dir).
:::

## Theme directory {#theme-dir}

A theme is a directory with files that have fixed names:

~~~text
my-theme/
  template.html              Template for the page output format
  template-multipage.html    Template for the site output format
  template.typ               Template for PDF (Typst)
  style.css                  Style sheet for HTML
  theme.yaml                 Definitions of the theme parameters
  docx.yaml                  DOCX style settings
  labels.yaml                Words that Docbake adds to the output
  theme.puml                 PlantUML theme
  theme.mmd                  Mermaid theme
  theme.d2                   D2 theme
  theme.dark.puml            PlantUML theme for dark mode
  theme.dark.mmd             Mermaid theme for dark mode
  theme.dark.d2              D2 theme for dark mode
  assets/                    Static files and the theme logo
  fonts/                     Font files for PDF output
~~~

The exported built-in theme has all these files, but no `assets/` directory.

All files are optional. Docbake reads only the files that the output format
needs. The table shows the result when a file is missing.

Table: Theme files {#theme-dir-files}

| File                                                 | Used for                              | If the file is missing                      |
| ---------------------------------------------------- | ------------------------------------- | ------------------------------------------- |
| `template.html`                                      | `page` output format                  | The build stops with an error               |
| `template-multipage.html`                            | `site` output format                  | The build stops with an error               |
| `template.typ`                                       | `pdf` and `typst` output formats      | The build stops with an error               |
| `style.css`                                          | HTML templates (the `style` variable) | Docbake does not set the `style` variable   |
| `theme.yaml`                                         | Theme parameters                      | The theme has no theme parameters           |
| `docx.yaml`                                          | `docx` output format, `publish gdoc`  | Docbake uses the file of the built-in theme |
| `labels.yaml`                                        | Words that Docbake adds to the output | Docbake uses the file of the built-in theme |
| `theme.puml`, `theme.mmd`, `theme.d2`                | Diagrams                              | Diagrams of this type get no theme          |
| `theme.dark.puml`, `theme.dark.mmd`, `theme.dark.d2` | Dark copies of the diagrams in HTML   | Diagrams of this type have no dark copy     |
| `assets/`                                            | HTML and PDF templates, theme logo    | No static files, no theme logo              |
| `fonts/`                                             | PDF output                            | Typst uses only the installed fonts         |

So a directory that contains only `template.html` is a theme for the `page`
output format. A build in the `site`, `pdf`, or `typst` output format then stops
with an error message that names the missing template file.

The `docx` output format needs no file from a custom theme. If the theme has no
`docx.yaml` file, Docbake uses the `docx.yaml` file of the built-in theme. The
file then gets the default value of each theme parameter of the built-in theme.
The theme parameters of the custom theme do not change it. When the `init-theme`
command exports a theme without `docx.yaml`, it writes this file into the target
directory.

:::warning
The templates, the `docx.yaml` file, and the diagram themes of the built-in
theme read the theme parameters. If you delete `theme.yaml` from an exported
built-in theme, each HTML, PDF, and DOCX build stops with an error.
:::

## Theme parameters file {#theme-yaml}

The `theme.yaml` file defines the theme parameters of a theme. You select the
values with the `--theme-set` flag. Refer to [Set theme
parameters](themes.md#theme-parameters) in the chapter Themes. Each theme
parameter has a default value and a list of values:

~~~yaml
parameters:
  mode:
    default: light
    values: [light, dark]
  accent:
    default: blue
    values:
      blue: {color: "#1c5fb0"}
      green:
        color: "#0b7a55"
        assets: ["extra", "single.txt"]
~~~

`values` is a list or a mapping:

- A list gives only the names of the values. These values have no fields.
- A mapping gives each value a name and a set of fields. The fields can have any
  names, but not the name `name`.

The value of `default` must be one of the names in `values`.

### The `theme` variable {#theme-yaml-variable}

Docbake gives the selected values to the templates, to `docx.yaml`, and to the
diagram themes in the `theme` variable.

Figure: Where the values of the theme parameters go {#theme-yaml-flow}

~~~plantuml
@startuml
left to right direction
rectangle "theme.yaml\n(default values)" as yaml
rectangle "--theme-set\nKEY=VALUE" as flag
rectangle "theme variable" as var
rectangle "HTML and PDF\ntemplates" as tpl
rectangle "docx.yaml" as docx
rectangle "Diagram themes" as dia
yaml --> var
flag --> var
var --> tpl
var --> docx
var --> dia
@enduml
~~~

For each theme parameter, `theme.<key>` is a mapping. It has the fields of the
selected value and the field `name`, which is the name of the selected value.
For the example above and the flags `--theme-set mode=dark --theme-set
accent=green`:

- `theme.mode.name` is `dark`.
- `theme.accent.name` is `green`.
- `theme.accent.color` is `#0b7a55`.

A template reads these values in the same way as any other variable:

~~~html
<html lang="{{ lang }}" data-mode="{{ theme.mode.name }}">
<style>:root { --accent: {{ theme.accent.color }}; }</style>
~~~

A key with a dash needs the bracket form of Tera, for example
`theme["web-fonts"].name`. A theme without `theme.yaml` gives an empty `theme`
variable.

The `theme` variable replaces a document parameter with the name `theme`. A
template can read this document parameter as `front_matter.theme`.

### The `assets` field {#theme-yaml-assets}

The `assets` field of a value is a list of paths relative to the theme
directory. Each path is a file or a directory in the theme directory. For HTML
output (`page`, `site`, `serve`, and `watch`), Docbake copies each path of the
selected values to `assets/<path>` in the output directory. In the example
above, `--theme-set accent=green` copies `extra/` to `assets/extra/` and
`single.txt` to `assets/single.txt`. Other output formats do not copy these
paths.

Docbake renders each path with Tera and the `theme` variable, so a path can
contain the name of a selected value. The built-in theme copies the directory of
the selected font set in this way:

~~~yaml
  web-fonts:
    default: cdn
    values:
      cdn: {}
      bundled:
        assets: ["fonts/{{ theme.fonts.name }}"]
~~~

If a path does not exist in the theme directory, the HTML build stops with an
error.

### Export a theme with different defaults {#theme-yaml-export}

If you give `--theme-set KEY=VALUE` to the `init-theme` command, the exported
`theme.yaml` file has `VALUE` as the default value of the theme parameter `KEY`.
The exported theme then uses the selected values without the `--theme-set` flag:

~~~
$ docbake --theme-set fonts=corporate init-theme corporate-theme
Theme 'default' exported to corporate-theme
$ docbake -t corporate-theme build -f pdf -i handbook/index.md -o out/handbook.pdf
~~~

Docbake changes only the `default:` line of each theme parameter that you set.
All other lines and all comments stay the same. Write each theme parameter in
block style, with the `default:` key on its own line, as in the examples above.
If a theme parameter that you set has no such line, the command stops and
exports nothing.

## Labels {#theme-labels}

Docbake adds some words to the output, for example the default titles of
admonitions and the caption words. The `labels.yaml` file of the theme gives
these words, the labels, for each language. The `lang` document parameter
selects the language. Refer to [Language](../document.md#document-lang).

Each top-level key of the file is a language tag, for example `ru` or `pt-BR`.
Under each tag, each key is the name of a label, and the value is its text:

~~~yaml
ru:
  note: Примечание
  version: Версия
pt-BR:
  note: Nota
~~~

For each label, Docbake uses the first value that it finds in this order:

1. The `labels.yaml` file of the theme, with the full language tag of the
   document, for example `pt-BR`.
2. The `labels.yaml` file of the theme, with the primary language subtag, for
   example `pt`.
3. The `labels.yaml` file of the built-in theme, with the full language tag.
4. The `labels.yaml` file of the built-in theme, with the primary language
   subtag.
5. The `labels.yaml` file of the built-in theme, with the language `en`.

Docbake compares the language tags without case. A theme file can give only some
labels and some languages. If the theme has no `labels.yaml` file, Docbake uses
the file of the built-in theme. The built-in theme has labels for English
(`en`), Russian (`ru`), and Spanish (`es`). If the two files have no labels for
the document language, Docbake prints a warning and uses the English labels.

These errors stop the build: a top-level key that is not a valid language tag, a
label name that is not in the table below, and a label without text.

Table: Labels {#theme-labels-keys}

| Label                                                       | Text                                                                | English text   |
| ----------------------------------------------------------- | ------------------------------------------------------------------- | -------------- |
| `note`, `warning`, `important`, `caution`, `tip`, `related` | Default title of an admonition of this type                         | Note, Warning  |
| `table`, `figure`, `listing`                                | Word before the caption number in PDF and DOCX output               | Table, Figure  |
| `caption_separator`                                         | Text between the caption number and the caption text, PDF and DOCX  | `: `           |
| `contents`                                                  | Title of the table of contents in PDF output                        | Contents       |
| `version`                                                   | Word before the version on the title page of PDF and DOCX output    | Version        |
| `on_this_page`                                              | Title of the list of the headings of the page, `site` output format | On this page   |
| `previous`, `next`                                          | Links to the previous page and to the next page, `site` format      | Previous, Next |
| `search`                                                    | Placeholder text of the search field, HTML output                   | Search…        |
| `no_results`                                                | Text when the search finds nothing, HTML output                     | No results     |

Docbake itself writes the default titles of admonitions in each output format,
and all labels in DOCX output. In Confluence output, an admonition without a
heading has no title. The templates get all labels in the `labels` variable, for
example `{{ labels.on_this_page | escape }}`. The templates of the built-in
theme print the other labels. A custom template must print them itself.

## Add a font set {#custom-themes-font-set}

The `fonts` theme parameter of the built-in theme has one value for each font
set. To add the fonts of your company, do these steps in an exported theme. The
example adds a font set with the name `company`.

1. Make the directory `fonts/company/` in the theme directory.

2. Put the font files into this directory as TrueType files with these names:

   - `sans-400-normal.ttf`, `sans-400-italic.ttf`, `sans-700-normal.ttf`, and
     `sans-700-italic.ttf`
   - The same four names with `serif-` in the place of `sans-`
   - `mono-400-normal.ttf` and `mono-700-normal.ttf`

   The number is the weight: 400 for regular and 700 for bold.

3. In `theme.yaml`, add a value with the name of the directory to the `fonts`
   theme parameter. To make it the default font set, change the `default:` line.

   ~~~yaml
     fonts:
       default: company
       values:
         company:
           serif: Source Serif 4
           sans: Source Sans 3
           mono: Source Code Pro
           mono_weights: [400, 700]
           ligatures: false
           google: "Source+Sans+3:wght@400;700&family=Source+Code+Pro"
   ~~~

4. Build the document in each output format that you use.

The fields of the value have these functions:

`serif`, `sans`, `mono`
:  The font family names, as the font files contain them.

`mono_weights`
:  The weights of the mono files that HTML output loads.

`ligatures`
:  `true` shows code with ligatures in HTML output.

`google`
:  The font family query for Google Fonts, for the `cdn` value of `web-fonts`.
   If the fonts are not on Google Fonts, set the default of `web-fonts` to
   `bundled`.

Each output gets the font set in a different way:

HTML
:  With `web-fonts=bundled`, Docbake copies `fonts/company/` to
   `assets/fonts/company/`. The page loads the sans files and the mono files by
   the file names of step 2.

PDF
:  Typst reads all font files below `fonts/` and finds each font by its family
   name.

DOCX
:  The file gets only the names of the sans font and the mono font.

PlantUML and Mermaid diagrams also get these font names. Refer to [Fonts and
text size](#diagram-themes-fonts).

## Templates {#templates}

The [Tera](https://keats.github.io/tera/) template engine renders the templates.
Each template of the built-in theme has a comment at its top that lists the
available variables.

These rules apply to all templates:

- Each document parameter of the root file is a variable, for example `title` or
  `version`. The values include the changes from the `--meta`, `--meta-drop`,
  and `--meta-file` flags.
- If a template prints a variable that Docbake did not set, the build stops with
  an error. For an optional value, use a condition such as `{% if title %}`, or
  the `default` filter.
- Docbake does not escape the values that a template prints. To escape a text
  value in HTML, use the `escape` filter, for example `{{ title | escape }}`.

:::note
The HTML templates of the built-in theme print `title` without a condition. For
this reason, the `page` and `site` output formats of the built-in theme need the
`title` document parameter.
:::

### HTML templates {#html-template}

The `page` output format uses `template.html`. The `site` output format uses
`template-multipage.html`, and Docbake renders this template once for each page
of the site.

Listing: A minimal `template.html` {#custom-themes-example-html}

~~~html
<!DOCTYPE html>
<html lang="{{ lang }}">
<head>
  <meta charset="utf-8" />
  <title>{{ title | default(value="") | escape }}</title>
  <style>{{ style | safe }}</style>
</head>
<body>
  {% if title %}
  <header>
    <h1 class="title">{{ title | escape }}</h1>
    {% if subtitle %}<p class="subtitle">{{ subtitle | escape }}</p>{% endif %}
  </header>
  {% endif %}

  <nav id="toc" role="doc-toc">
    {{ toc | safe }}
  </nav>

  <main>
    {{ body | safe }}
  </main>
</body>
</html>
~~~

Listing: A minimal `template-multipage.html` {#custom-themes-example-multipage}

~~~html
<!DOCTYPE html>
<html lang="{{ lang }}">
<head>
  <meta charset="utf-8" />
  <title>{{ page_title | escape }}</title>
  <style>{{ style | safe }}</style>
</head>
<body>
  <nav>
    <a href="{{ root_href }}">Home</a>
    <ul>{{ toc | safe }}</ul>
  </nav>

  <main>
    {{ body | safe }}
  </main>

  <footer>
    {% if prev %}<a href="{{ prev.href }}">{{ prev.title | escape }}</a>{% endif %}
    {% if next %}<a href="{{ next.href }}">{{ next.title | escape }}</a>{% endif %}
  </footer>
</body>
</html>
~~~

The two templates get the variables below from the front matter. Docbake sets
each variable only when the front matter has the related document parameter.

`title`, `subtitle`, `date`, `version`
:  The values of these document parameters.

`author`
:  The authors as one string. If the `author` document parameter is a list,
   Docbake joins the names with a comma and a space.

`authors`
:  A list with one item, the author. Docbake sets it only when the `author`
   document parameter is a string.

`abstract`
:  The value of the `abstract` document parameter. Docbake does not change this
   value, so it can contain HTML.

`abstract_title`
:  The value of the `abstract_title` document parameter. The built-in theme
   shows `Abstract` when the document does not set it.

`lang`
:  The document language, for example `en-US`. If the front matter has no `lang`
   document parameter, the value is `en`.

`pdf`
:  The value of the `pdf` document parameter: a path, or a mapping from a
   language code to a path. Refer to [PDF link](../document.md#document-pdf).

`front_matter`
:  A mapping with all document parameters. Use it for your own document
   parameters and for the ones that have the name of a variable in the next
   list.

Docbake sets the variables below. Each of them replaces a document parameter
with the same name.

`body`
:  The HTML code of the document body. In `template-multipage.html`, it is the
   body of the current page.

`toc`
:  The table of contents. In `template.html`, it is a full `<ul>` element with
   all headings of the document.

`style`
:  The content of the `style.css` file of the theme. If the theme has no
   `style.css` file, Docbake does not set the variable. The expression `{{ style
   | safe }}` then prints nothing and causes no error.

`search_index`
:  The path of the search index file, relative to the output root:
   `assets/search-index.js`. The file is a script. It sets the global variable
   `DOCBAKE_SEARCH_INDEX` to an array. Each item has the fields `title`, `href`,
   `body`, and `snippet`. The `href` field is relative to the output root. To
   load the file, add a `<script>` element with the `src` attribute
   `{{ asset_prefix }}{{ search_index }}`. Docbake sets the variable only when
   the `search` theme parameter has the value `on`, or when the theme has no
   `search` theme parameter.

`search_index_data`
:  The search index as a JSON array, with the same items as the file of
   `search_index`. Docbake sets the variable only when the `search` theme
   parameter has the value `inline`. The JSON has each `<` character as
   `\u003c`, so you can print it in a `<script>` element with `{{
   search_index_data | safe }}`.

`asset_prefix`
:  The relative path from the current page to the output root. It is an empty
   string in `template.html`. In `template-multipage.html`, Docbake calculates
   it for each page, for example `../`.

`logo`
:  The path to the logo, relative to the output root. Docbake does not set it if
   the document has no logo. Refer to [Theme logo](#logo).

`theme`
:  The theme parameters, for example `theme.fonts.sans`. Refer to [Theme
   parameters file](#theme-yaml).

`labels`
:  The labels of the document language, for example `labels.search`. Refer to
   [Labels](#theme-labels).

`live_update`
:  A `<script>` element that loads the page again after each build. Only the
   `serve` command sets it. In all other commands it is an empty string. Print
   it directly before the `</body>` tag.

`lang_code`
:  The language code of the document, for example `es` for `es-ES`. Docbake sets
   it only when it builds a [language set](formats.md#formats-language-set).

`languages`
:  A list of mappings, one for each language of the [language
   set](formats.md#formats-language-set), in the order of the root files.
   Docbake sets it only when it builds a language set. Each mapping has these
   keys:

   - `code` -- the language code, for example `es`.
   - `tag` -- the `lang` document parameter of that language, for example
     `es-ES`.
   - `label` -- the language code in capital letters, for example `ES`.
   - `href` -- the relative link from the current page to the same page in that
     language. If that language has no page with the same path, the link goes to
     its first page.
   - `current` -- `true` for the language of the current page.
   - `exact` -- `true` if that language has a page with the same path.

`template-multipage.html` gets these variables in addition:

`page_title`
:  The title of the current page.

`toc`
:  The tree of all pages, as a sequence of `<li>` elements without the `<ul>`
   element around them. The item of the current page has the class `current`.

`toc_expanded`
:  The tree of all pages as a `<ul>` element. Below each page, it has the
   headings of this page.

`toc_page`
:  The headings of the current page as a `<ul>` element, without the page title.
   It is an empty string if the page has no other headings.

`root_href`
:  The relative link from the current page to the first page of the site.

`breadcrumbs`
:  A list of mappings with the keys `href` and `title`: the parent pages of the
   current page, then the current page. The `href` value of the last item is
   empty.

`prev`, `next`, `up`
:  The previous page, the next page, and the parent page. Each is a mapping with
   the keys `href` and `title`. Docbake does not set a variable if there is no
   such page.

### PDF template {#pdf-template}

The `pdf` and `typst` output formats use `template.typ`. Tera renders this
template, and the result is a Typst file. For the `pdf` output format, Docbake
then compiles this file with `typst compile`.

The template gets the front matter variables of the HTML templates (`title`,
`subtitle`, `date`, `author`, `version`, `front_matter`, and your own document
parameters). It also gets these variables:

`body`
:  The document body as Typst markup.

`lang`
:  The part of the `lang` document parameter before the first hyphen, for
   example `en` for `en-US`. The default is `en`.

`region`
:  The part of the `lang` document parameter after the first hyphen, for example
   `US` for `en-US`. Docbake does not set it if `lang` has no hyphen.

`asset_prefix`
:  An empty string.

`logo`
:  The path to the logo, relative to the directory of the Typst file. Docbake
   does not set it if the document has no logo. Refer to [Theme logo](#logo).

`theme`
:  The theme parameters, for example `theme.fonts.serif`. Refer to [Theme
   parameters file](#theme-yaml).

`labels`
:  The labels of the document language, for example `labels.contents`. Refer to
   [Labels](#theme-labels).

The document body calls functions that the template must define. If the document
uses an element and the template does not define its function, `typst compile`
stops with the error message `unknown variable`.

Table: Typst functions that the template defines {#pdf-template-functions}

| Function                                   | Element                                                      |
| ------------------------------------------ | ------------------------------------------------------------ |
| `code(body, lang: none, start-line: none)` | Code block                                                   |
| `inline-code(body)`                        | Code span                                                    |
| `data-table(has-header: true, ..args)`     | Table. `args` are the arguments of `table`                   |
| `admonition(kind, title, body)`            | Admonition                                                   |
| `task-checkbox(checked)`                   | Box of a task list item                                      |
| `task-bullet()`                            | Bullet of a plain item in a task list                        |
| `thematic-break()`                         | Thematic break                                               |
| `inline-image(..args)`                     | Image in a line of text. `args` are the arguments of `image` |

The `kind` argument of `admonition` is a string. The `title` argument is
content, and it can contain inline markup, links, and footnotes. Do not use
string methods on `title`, for example `title.len()` or `title.split()`.

A document parameter in a Typst string needs an escape for the characters `\`
and `"`. The `typst_string` filter in the example below adds it. The filter also
changes a number to text. In Typst markup, put the value in a string, for
example `[Version #"{{ version | typst_string }}"]`.

The `typst_date` filter changes a `YYYY-MM-DD` date to a Typst `datetime`
expression. For all other values, it gives `auto`. Use it for the document date,
for example `#set document(date: {{ date | typst_date }})`.

~~~typst {.as-code}
#set page(paper: "a4", margin: 2cm)
#set text(lang: "{{ lang | default(value="en") }}", size: 11pt)

// Functions that the document body calls.
#let code(body, lang: none, start-line: none) = block(
  width: 100%, fill: luma(240), inset: 8pt,
  raw(body, block: true, lang: lang),
)
#let inline-code(body) = raw(body)
#let data-table(has-header: true, ..args) = table(..args)
#let admonition(kind, title, body) = block(
  width: 100%, stroke: (left: 2pt), inset: 8pt,
  [*#title* \ #body],
)
#let task-checkbox(checked) = if checked { "[x] " } else { "[ ] " }
#let task-bullet() = sym.bullet
#let thematic-break() = line(length: 100%)
#let inline-image(..args) = box(height: 1em, image(..args))

{% if title %}
#align(center, text(size: 22pt, weight: "bold",
  "{{ title | typst_string }}"))
{% endif %}
{% if author %}
#align(center, text(size: 12pt,
  "{{ author | typst_string }}"))
{% endif %}

{{ body | safe }}
~~~

The `template.typ` file of the built-in theme has more parts: the fonts, the
colors, the page header and footer, the title page, and the table of contents.
To make your own design, start from this file.

For PDF output, Docbake runs `typst compile` with `--font-path` set to the
`fonts/` directory of the theme. Refer to [Fonts in each output
format](themes.md#theme-fonts) in the chapter Themes.

## CSS and syntax highlighting {#custom-themes-css}

If the theme directory has a `style.css` file, Docbake gives its content to the
HTML templates in the `style` variable. This file is the Cascading Style Sheets
(CSS) code of the theme. A template puts it into a `<style>` element:

~~~html
<style>{{ style | safe }}</style>
~~~

Docbake does not render `style.css` with Tera. To use a theme parameter in CSS,
set a CSS custom property in the template. Refer to the example in [The `theme`
variable](#theme-yaml-variable).

For the color modes, the templates of the built-in theme set the `data-theme`
attribute of the `<html>` element to `light` or `dark`. The `:root` rule of
`style.css` has the light colors, and the `:root[data-theme="dark"]` rule has
the dark colors. Refer to [Color modes](themes.md#themes-color-modes) in the
chapter Themes.

### Classes in the document body {#custom-themes-css-classes}

The HTML code in the `body` variable uses these classes:

- `admonition` and the admonition type, for example `admonition note`, on the
  `<div>` element of an admonition. The title of an admonition has the class
  `admonition-title`. An admonition without a heading gets the default title of
  its type.
- `listing` on the `<figure>` element of a code block with a caption.
- `table-wrap` on the `<div>` element around each table. The built-in theme
  scrolls a wide table horizontally in this element.
- `language-<name>` on the `<code>` element of a code block, for example
  `language-python`.
- `line-numbers` on the `<pre>` element of a code block with line numbers. Each
  line is a `<span>` element with the class `code-line`.
- `inline-image` on an image in a line of text.
- `mermaid` on the `<pre>` element of a Mermaid diagram that the browser
  renders. When the theme parameter `mermaid` has the value `svg`, Docbake
  writes an `<svg>` element in place of the `<pre>` element. Refer to [Mermaid
  diagrams](themes.md#themes-mermaid) in the chapter Themes. To use `--theme-set
  mermaid=svg` with a custom theme, the `theme.yaml` file of the theme must have
  the `mermaid` parameter.
- `diagram-light` and `diagram-dark` on the `<div>` elements around the two
  copies of a diagram, when the theme parameter `diagram-variants` has the value
  `both`. A diagram with one copy has no such element. The template must hide
  one of the two elements, as the second `<style>` element of the built-in
  templates does. Refer to [Diagram variants](themes.md#themes-diagram-variants)
  in the chapter Themes. To use `--theme-set diagram-variants=both` with a
  custom theme, the `theme.yaml` file of the theme must have the
  `diagram-variants` parameter.
- `footnotes` on the `<div>` element with the footnotes, `footnote-ref` on a
  link to a footnote, and `footnote-backref` on the link back to the text. When
  the theme parameter `footnotes` has the value `sidenotes`, Docbake writes the
  text of some footnotes after their references. The text is in a `<span>`
  element with the class `footnote-body` and the `hidden` attribute. Refer to
  [Footnotes](themes.md#themes-footnotes) in the chapter Themes. To use
  `--theme-set footnotes=sidenotes` with a custom theme, the `theme.yaml` file
  of the theme must have the `footnotes` parameter.

### Syntax highlighting {#custom-themes-highlighting}

In HTML output, Docbake highlights each code block that has a language. Each
syntax token is a `<span>` element with `hl-` classes, one class for each part
of the scope name of the token. For example, the scope `string.quoted.double`
gives the classes `hl-string hl-quoted hl-double`. The classes of a token in
Rust code end with `hl-rust`.

The style sheet of the theme sets the colors of these classes. The built-in
theme uses rules of this form:

~~~css
pre code .hl-comment { color: var(--hl-comment); }
pre code .hl-string  { color: var(--hl-string); }
~~~

## Static assets {#custom-themes-assets}

Docbake copies the `assets/` directory of the theme to `assets/` in the output
directory. It does this for the `page`, `site`, and `typst` output formats and
for the `serve` command. For the `pdf` output format, Docbake copies the
directory to a temporary build directory, and Typst reads the files from there.

A template refers to these files with a path relative to the output root. Put
the `asset_prefix` variable before the path:

~~~html
<img src="{{ asset_prefix }}assets/banner.svg" alt="" />
~~~

For the other files in the output directory, refer to [Document files and theme
files](formats.md#formats-html-files) in the chapter Output formats.

## Theme logo {#logo}

The theme logo is the first file of this list that is in the `assets/` directory
of the theme:

1. `logo.svg`
2. `logo.png`
3. `logo.jpg`
4. `logo.jpeg`

The theme logo is optional. The built-in theme has no logo.

The `logo` document parameter sets the logo of one document, and this logo
replaces the theme logo. Refer to [Logo](../document.md#document-logo) in the
chapter Document structure.

The templates get the path to the logo in the `logo` variable. The path is
relative to the output root: `assets/logo.svg` for a theme logo, and a path
below `static/` for a document logo. If the document has no logo, Docbake does
not set the `logo` variable. For this reason, a template shows the logo only
when the variable has a value:

~~~html
{% if logo %}
<img src="{{ asset_prefix }}{{ logo }}" alt="logo" />
{% endif %}
~~~

DOCX output puts the logo on the title page and in the page header. The `logo`
section of `docx.yaml` sets the height of the logo in these two locations.

## DOCX styles {#docx-styles}

DOCX output uses no template. The `docx.yaml` file sets the page, the fonts, the
colors, and the styles of the DOCX file. The `docx` output format and the
`publish gdoc` command use the same file.

Docbake renders `docx.yaml` with Tera and the `theme` variable before it reads
the file, so the file can use theme parameters:

~~~yaml
fonts:
  body: "{{ theme.fonts.sans }}"
~~~

The built-in theme also has `replace` filters in these lines. They add the
escape for `\` and `"` in a YAML string with double quotes.

### Sections of the file {#docx-styles-sections}

`page`
:  The paper size and the page margins. `size` is `a4` or `letter`. `margins`
   has the keys `top`, `bottom`, `left`, `right`, `header`, and `footer`. The
   `header` and `footer` values are distances from the page edge.

`logo`
:  The height of the logo on the title page (`title_height`) and in the page
   header (`header_height`). The width keeps the aspect ratio of the image.

`fonts`
:  A mapping from a font role to a font name. The role `body` is necessary. The
   built-in theme has the roles `body`, `heading`, and `mono`. A style selects a
   font with the name of a role.

`colors`
:  A mapping from a color name to a color value. The other sections can use
   these names.

`table`
:  The cell margins (`cell_margins`), the border of the cells (`border`), and
   the fill color of the header row (`header`).

`lists`
:  The indent for each list level (`indent`) and the hanging indent of the
   marker (`hanging`). `BulletList` has the bullet characters of the six list
   levels. `OrderedList` has the number formats of the six list levels:
   `decimal`, `lower_letter`, `upper_letter`, `lower_roman`, or `upper_roman`.
   `TaskList` has the characters for a checked box and an unchecked box.

`styles`
:  The paragraph styles and the character styles. Each key is the ID of a style
   in the DOCX file.

These rules apply to the values:

- A length has a unit: `pt`, `cm`, `mm`, `in`, or `tw` (twips, 1 pt = 20 tw).
- A font size, a border width, and a border space use `pt`.
- `line` without a unit is a multiple of the single line height. `line` with a
  unit is an exact line height.
- A color is a name from `colors` or six hexadecimal digits (`RRGGBB`). Put a
  value that has only digits in quotes, for example `"333333"`.

### Styles {#docx-styles-styles}

A style has these properties. All of them are optional.

- `based_on` -- the ID of the parent style. The style gets the properties of the
  parent style that it does not set.
- `font` -- a font role from `fonts`.
- `size`, `bold`, `italic`, `underline`, `superscript`, `color` -- the format of
  the text.
- `align` -- `left`, `center`, `right`, or `justify`.
- `before`, `after`, `line` -- the space before and after the paragraph, and the
  line spacing.
- `indent` -- the left indent. It also decreases the width that an image in a
  paragraph of this style can have.
- `fill` -- the background color.
- `border`, `border_top`, `border_bottom` -- borders with the keys `width`,
  `color`, and `space`.
- `keep_next`, `hyphenate`, `char_spacing`, `kern`, `proofing`, `snap_to_grid`,
  `contextual_spacing` -- typography settings of the word processor.

For example, the first heading level of the built-in theme:

~~~yaml
  Heading1:
    based_on: Normal
    font: heading
    size: 28pt
    bold: true
    color: accent
    align: left
    before: 18pt
    after: 6pt
    line: 1
    keep_next: true
    border_bottom: {width: 0.5pt, color: accent, space: 1pt}
~~~

The file must define each style that Docbake uses:

- Document text: `Normal`. This style cannot have a `based_on` property.
- Title page: `Title`, `Subtitle`, `DocumentAuthor`, `DocumentDate`,
  `DocumentVersion`.
- Table of contents: `TOC1`, `TOC2`, `TOC3`. The number is the heading level.
- Page header and footer: `Header`, `Footer`.
- Headings: `Heading1` to `Heading6`.
- Text blocks: `Quote`, `ThematicBreak`, `InlineCode`, `CodeBlock`, `Caption`.
- Lists: `ListParagraph`, `DefinitionTerm`, `DefinitionBody`.
- Tables and images: `TableCell`, `TableHeader`, `ImageBlock`, `DiagramError`.
- Admonitions: a header style and a body style for each admonition type, for
  example `AdmonitionNoteHeader` and `AdmonitionNoteBody`.
- Links and footnotes: `Hyperlink`, `FootnoteReference`, `FootnoteText`.

`InlineCode`, `Hyperlink`, and `FootnoteReference` are character styles. They
cannot have paragraph properties such as `align` or `indent`. The file can
define more styles, for example a base style for a group of styles.

If the file is not correct, the build stops. The error message gives the path of
the key, for example:

~~~
styles.Footer.color: unknown colour 'acent'
styles: missing style 'Quote'
~~~

### Styles and the width of images {#docx-styles-images}

The paragraph style of an image sets the width that the image can have: the text
width of the page minus the left indent of the style. If the style sets no
indent, the indent of its base style (`based_on`) applies. An image gets the
style of its paragraph:

- `ImageBlock` -- an image alone in a paragraph, and a diagram.
- `Normal` -- an image in a line of text.
- `Quote`, `DefinitionBody`, or the body style of the admonition -- an image in
  a block quote, in a definition, or in an admonition. The nearest of these
  blocks around the image sets the style.
- `Heading1` to `Heading6`, `DefinitionTerm`, `Caption` -- an image in a
  heading, in a term, or in a caption.

In a list item, the width is the text width minus the indent of the list level.
A diagram and an image with a caption in a list item use the `ImageBlock` width.
In a table cell, the width is the cell width minus the left and right cell
margins. The width of a merged cell is the sum of the widths of its columns.

## Diagram themes {#diagram-themes}

Docbake applies the files `theme.puml`, `theme.mmd`, and `theme.d2` to each
diagram of the related type. As a result, all diagrams in the document get the
same fonts, colors, and styles.

Docbake first renders each file with Tera and the `theme` variable. Then it
removes the empty lines and the comment lines: lines that start with `'`, with
`#`, or with `%%`. It keeps a line that starts with `%%{`, because this is a
Mermaid directive. Text that starts with `{{`, `{%`, or `{#` is Tera syntax,
even in a comment line.

Docbake prepares the three files for each HTML, PDF, and DOCX build, even when
the document has no diagrams. A Tera error in one of these files stops the
build.

The key of a diagram in the artifact cache is the diagram source together with
the theme. For this reason, Docbake renders a diagram again when a `--theme-set`
value changes its theme. Refer to [Artifact cache](cli.md#cache) in the chapter
Command line.

### Dark mode {#diagram-themes-dark}

With `--theme-set diagram-variants=both`, HTML output has a second copy of each
diagram for dark mode. For this copy, Docbake uses `theme.dark.puml`,
`theme.dark.mmd`, and `theme.dark.d2` in place of `theme.puml`, `theme.mmd`, and
`theme.d2`. The rules for Tera and for comment lines are the same. Docbake reads
the dark files only for HTML output with this theme parameter.

If a dark file is missing, or has only comments, the diagrams of this type have
only the light copy. Docbake does not use the light file in its place.

The dark copy is directly on the page background. Set a transparent background
and light text in each dark file, as the built-in theme does. A Draw.io diagram
needs no file: Draw.io selects the dark colors.

If a diagram has two copies, Docbake adds the prefix `light-` or `dark-` to each
`id` value of the SVG.

### Fonts and text size {#diagram-themes-fonts}

PlantUML and the Mermaid CLI (`mmdc`) measure the text with the fonts that are
installed on the computer. If the fonts of the theme are not installed, the tool
calculates the box sizes with another font. HTML and PDF output then show the
text with the font of the theme, and the text can be wider than its box. To
prevent this problem, install the fonts on the computer that builds the
document. Refer to [Fonts for diagrams](../install.md#diagram-fonts) in the
chapter Installation.

In HTML output, the browser renders the Mermaid diagrams with the fonts of the
page. With `--theme-set mermaid=svg`, `mmdc` renders them with the installed
fonts. DOCX output gets PNG pictures, which the diagram tool makes with the
installed fonts.

### PlantUML {#diagram-themes-plantuml}

Docbake inserts the content of `theme.puml` into each PlantUML diagram directly
after the first line (the `@start...` line). The built-in theme sets the sans
font and the mono font of the font set:

~~~
skinparam defaultFontName "{{ theme.fonts.sans }}"
skinparam defaultMonospacedFontName "{{ theme.fonts.mono }}"
~~~

PlantUML reads all text between the first quote and the last quote of a
`skinparam` line as the value. A font name needs no escape.

### Mermaid {#diagram-themes-mermaid}

Docbake inserts the content of `theme.mmd` before the source of each Mermaid
diagram. If the source starts with YAML front matter (between two `---` lines),
Docbake inserts the content after the front matter. Usually this content is an
`%%{init: ...}%%` directive. This directive sets the sans font of the font set:

~~~
%%{init: {"theme": "base", "themeVariables": {"fontFamily": "{{ theme.fonts.sans }}"}}}%%
~~~

The built-in theme also has `replace` filters in this line. They add the escape
for `\` and `"` in the JSON string.

If a diagram contains its own `%%{init` directive, or the key `config` in its
front matter, Docbake does not apply the theme to this diagram. The settings of
the diagram then apply. Docbake also does not apply the theme to a diagram with
indented front matter.

The built-in Mermaid renderer of Docbake ignores the theme. Docbake uses it when
`mmdc` is not in `PATH` or fails.

### D2 {#diagram-themes-d2}

Docbake inserts the content of `theme.d2` before the source of each D2 diagram.
D2 has its own theme system. Refer to the [D2
documentation](https://d2lang.com/tour/themes). The `theme.d2` file of the
built-in theme has only comments, so D2 diagrams get no theme. The
`theme.dark.d2` file of the built-in theme selects a dark theme of D2.

## Related topics {#custom-themes-related}

- [Themes](themes.md) -- theme selection, theme parameters, and fonts in each
  output format.
- [Output formats](formats.md) -- the files that each output format writes.
- [Diagrams](../markdown/diagrams.md) -- the diagram types and their tools.
- [Document structure](../document.md#document-parameters) -- the document
  parameters that the templates get as variables.
- [Command reference](reference.md#ref-init-theme) -- the help text of the
  `init-theme` command.
