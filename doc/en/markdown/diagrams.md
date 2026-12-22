# Diagrams {#diagrams}

A diagram is text source that Docbake renders to an image at build time. You
keep the source in the Markdown file or in a separate file, and the image is
always up to date. This chapter shows the five diagram types and the rules that
apply to all of them.

Table: Diagram types {#diagrams-types}

| Type     | Language of the code block | File extensions      | Tool             |
| -------- | -------------------------- | -------------------- | ---------------- |
| PlantUML | `plantuml`                 | `.puml`, `.plantuml` | `plantuml`, Java |
| Mermaid  | `mermaid`                  | `.mmd`, `.mermaid`   | `mmdc`           |
| D2       | `d2`                       | `.d2`                | `d2`             |
| Typst    | `typst`                    | `.typ`               | `typst`          |
| Draw.io  | No code block              | `.drawio`            | `drawio`         |

Each output gets the diagram in a form that it can show:

HTML
:   Docbake puts each diagram into the page as inline SVG. Mermaid is the
    exception: by default, the browser renders it. Refer to [Mermaid in HTML,
    PDF, and DOCX](#mermaid-pdf).

PDF
:   Each diagram is a vector image: SVG, or PDF for Draw.io. Typst source goes
    directly into the document.

DOCX
:   Each diagram is a PNG image. Google Docs gets the same images.

Confluence
:   Each diagram is an SVG attachment of the page. Refer to
    [Confluence](../builder/publish.md#confluence) in the chapter Publishing.

Markdown
:   The output keeps the diagram source and does not render it.

## PlantUML {#plantuml-diagrams}

[PlantUML](https://plantuml.com/) renders sequence diagrams, class diagrams, and
other diagrams of the Unified Modeling Language (UML). Write the source in a
code block with the language `plantuml`. Docbake sends the source to the
`plantuml` command.

~~~~markdown
Figure: PlantUML diagram example {#plantuml-example}

~~~plantuml
@startuml
Alice -> Bob: Authentication Request
Bob --> Alice: Authentication Response
@enduml
~~~
~~~~

:::related
# Result

Figure: PlantUML diagram example {#plantuml-example}

~~~plantuml
@startuml
Alice -> Bob: Authentication Request
Bob --> Alice: Authentication Response
@enduml
~~~
:::

## Mermaid {#mermaid-diagrams}

[Mermaid](https://mermaid.js.org/) renders flowcharts, sequence diagrams, and
other diagrams. Write the source in a code block with the language `mermaid`.

~~~~markdown
Figure: Mermaid diagram example {#mermaid-example}

~~~mermaid
sequenceDiagram
    Alice->>Bob: Authentication Request
    Bob-->>Alice: Authentication Response
~~~
~~~~

:::related
# Result

Figure: Mermaid diagram example {#mermaid-example}

~~~mermaid
sequenceDiagram
    Alice->>Bob: Authentication Request
    Bob-->>Alice: Authentication Response
~~~
:::

### Mermaid in HTML, PDF, and DOCX {#mermaid-pdf}

Each output renders a Mermaid diagram in a different way, and only some of them
need the Mermaid CLI (`mmdc`):

HTML
:   Docbake writes the diagram source into the page. The browser of the reader
    renders the diagram with the Mermaid JavaScript library. The page loads the
    library from jsDelivr, a content delivery network (CDN), so the reader must
    have access to the internet. The build needs no tool.

    With `--theme-set mermaid=svg`, Docbake renders the diagram at build time,
    as for PDF output, and puts it into the page as inline SVG. The page then
    does not load the library. Refer to [Mermaid
    diagrams](../builder/themes.md#themes-mermaid) in the chapter Themes.

PDF
:   Docbake renders the diagram to SVG at build time. If `mmdc` is in `PATH`,
    Docbake uses it. If `mmdc` is not in `PATH` or fails, Docbake uses its
    built-in renderer.

DOCX
:   Docbake renders the diagram to PNG with `mmdc`. There is no built-in
    renderer for PNG. Without `mmdc`, the document contains an error message in
    place of the diagram. `check -f docx` fails if `mmdc` is not in `PATH`. The
    same applies to Google Docs.

Confluence
:   Docbake renders the diagram as for PDF output.

The built-in renderer ignores the diagram theme and each `%%{init: ...}%%`
directive. Install `mmdc` to get the fonts and the colors of the theme.

:::warning
In PDF output, a Mermaid flowchart that `mmdc` renders has no text in its nodes.
`build -f pdf` then prints `warning: image contains foreign object`. Look at
each Mermaid flowchart in the PDF. A sequence diagram keeps its text.
:::

## D2 {#d2-diagrams}

[D2](https://d2lang.com/) is a declarative language for diagrams. Write the
source in a code block with the language `d2`. Docbake sends the source to the
`d2` command.

~~~~markdown
Figure: D2 diagram example {#d2-example}

~~~d2 {width=60%}
vars: {
  d2-config: {
    layout-engine: elk
    theme-id: 4
    pad: 10
  }
}
direction: right
Markdown -> Docbake -> PDF
Docbake.shape: hexagon
~~~
~~~~

:::related
# Result

Figure: D2 diagram example {#d2-example}

~~~d2 {width=60%}
vars: {
  d2-config: {
    layout-engine: elk
    theme-id: 4
    pad: 10
  }
}
direction: right
Markdown -> Docbake -> PDF
Docbake.shape: hexagon
~~~
:::

The `vars` block holds the configuration of one diagram, for example the layout
engine, the D2 theme, and the padding. The command `d2 themes` shows the theme
numbers.

Set `width` for each D2 diagram. In HTML output, a D2 diagram without `width`
fills the full width of the text column.

## Typst {#typst-diagrams}

[Typst](https://typst.app/) is the typesetting system that Docbake uses for PDF
output. A code block with the language `typst` holds Typst markup, and the
result of this markup is the diagram. You can use Typst packages for diagrams,
for example [CeTZ](https://typst.app/universe/package/cetz/) or
[Fletcher](https://typst.app/universe/package/fletcher/).

~~~~markdown
Figure: Typst diagram example {#typst-example}

~~~typst
#import "@preview/cetz:0.4.2": canvas, draw

#canvas({
  import draw: *
  circle((0, 0), radius: 1, fill: blue.lighten(80%), name: "in")
  rect((3, -0.7), (6, 0.7), fill: green.lighten(80%), name: "out")
  line("in", "out", mark: (end: ">"))
  content("in", [Source])
  content("out", [Output])
})
~~~
~~~~

:::related
# Result

Figure: Typst diagram example {#typst-example}

~~~typst
#import "@preview/cetz:0.4.2": canvas, draw

#canvas({
  import draw: *
  circle((0, 0), radius: 1, fill: blue.lighten(80%), name: "in")
  rect((3, -0.7), (6, 0.7), fill: green.lighten(80%), name: "out")
  line("in", "out", mark: (end: ">"))
  content("in", [Source])
  content("out", [Output])
})
~~~
:::

HTML
:   Docbake compiles the source to SVG with `typst compile`. It puts the line
    `#set page(width: auto, height: auto, margin: 0pt)` before the source. As a
    result, the SVG has the size of the content and no margins.

PDF
:   Docbake puts the source directly into the Typst source of the document, so
    the diagram uses the fonts and the text settings of the document. Each
    diagram has its own scope: the names of one diagram do not change another
    diagram.

DOCX
:   Docbake compiles the source to PNG, as for HTML output.

## Draw.io {#drawio-diagrams}

[Draw.io](https://www.drawio.com/) is a graphical editor. Its diagrams are
`.drawio` files. Docbake has no code block for Draw.io. To add a diagram, use
the image syntax with the path of the file:

~~~markdown
Figure: Draw.io diagram example {#arch-drawio}

![From Markdown to the outputs](../../assets/pipeline.drawio)
~~~

Result:

Figure: Draw.io diagram example {#arch-drawio}

![From Markdown to the outputs](../../assets/pipeline.drawio)

If the file has more than one page, Docbake uses the first page. To select
another page, write the page number after `#`. Page numbers start at 1:

~~~markdown
![Second page](diagram.drawio#2)
~~~

If the page number is 0 or more than the number of pages in the file, the
diagram does not render and Docbake reports an error.

The `drawio` command converts the file at build time: to SVG for HTML output, to
PDF for PDF output, and to PNG for DOCX output. The rules of [Diagrams from
files](#diagrams-from-files) apply.

## Diagrams from files {#diagrams-from-files}

You can keep the source of each diagram type in a separate file. To add the
diagram, use the image syntax. The file extension selects the diagram type.
Refer to the table [Diagram types](#diagrams-types).

~~~markdown
Figure: PlantUML diagram from a file {#plantuml-file-example}

![A PDF build](../../assets/pdf-build.puml)
~~~

Result:

Figure: PlantUML diagram from a file {#plantuml-file-example}

![A PDF build](../../assets/pdf-build.puml)

The path rules are the rules of images. Refer to [Paths to image
files](images.md#images-paths).

:::warning
Put the image alone in its paragraph. The paragraph can be at the top level, in
a list item, or in a [fenced div](../markdown.md#fenced-divs) such as an
admonition. A diagram file in a line of text, in a link, or in a table cell is
an error: `check` and `build` stop with the message `must be the only content of
its paragraph`.
:::

## Diagram source as code {#show-diagram-code}

To show the source of a diagram and not the image, add the class `.as-code` to
the code block. This is necessary in a text that teaches a diagram language.

~~~~markdown
~~~mermaid {.as-code}
graph LR
  A --> B
~~~
~~~~

:::related
# Result

~~~mermaid {.as-code}
graph LR
  A --> B
~~~
:::

Docbake shows the block as a code block. The class works for `plantuml`,
`mermaid`, `d2`, and `typst`. HTML output shows the source as plain text,
without syntax highlighting. PDF output highlights only `typst` source.

## Captions and size {#diagrams-size}

A diagram accepts a `Figure:` caption and the `width` and `height` attributes.
For captions, refer to [Captions](links.md#captions).

Attributes of a code block
:   Write them in curly brackets after the language: `~~~d2 {#net width=50%}`.

Attributes of a diagram file
:   Write them after the closing parenthesis: `![Net](net.d2){width=50%}`.

The `width` attribute sets the width of the diagram. Use `width` in `%`, as for
an image. In HTML output, the units of a diagram are different from the units of
an image:

HTML
:   The page reads the value as a length of Cascading Style Sheets (CSS), for
    example `50%`, `300px`, or `8cm`. A number without a unit has no effect.
    `height` sets only the height of the box around the diagram, and the diagram
    keeps its size.

PDF
:   Typst accepts `%`, `cm`, `mm`, `in`, `pt`, and `em`. For `px` or a number
    without a unit, `build -f pdf` stops with an error from Typst.

DOCX
:   Docbake accepts the units of images. Refer to
    [Units](images.md#images-units) in the chapter Images.

A diagram without `width` and `height` has the size that the diagram tool gives:

HTML
:   The diagram is not wider than the text column. If the diagram has another
    attribute, for example an ID, the SVG fills the full width of the text
    column.

PDF
:   The diagram is not wider than the text area.

DOCX
:   The size comes from the pixels of the PNG image: at 144 dots per inch (DPI)
    for Typst, at 192 DPI for D2, and at 96 DPI for the other types. The rules
    of [Image size in DOCX](images.md#images-docx-size) apply.

## Diagram themes {#diagrams-themes}

A theme can add lines to the source of each PlantUML, Mermaid, and D2 diagram.
The built-in theme uses this to give PlantUML and Mermaid diagrams a font of the
theme. If a Mermaid diagram contains its own `%%{init: ...}%%` directive, or the
key `config` in its YAML front matter, Docbake does not add the lines of the
theme to this diagram.

In HTML output, `--theme-set diagram-variants=both` gives each diagram a second
copy with dark colors for dark mode. Refer to [Diagram
variants](../builder/themes.md#themes-diagram-variants) in the chapter Themes.

Refer to [Diagram themes](../builder/theme-dev.md#diagram-themes) in the chapter
Custom themes and to [Fonts for diagrams](../install.md#diagram-fonts) in the
chapter Installation.

## Artifact cache {#diagrams-cache}

Docbake keeps each rendered diagram in the artifact cache. If the source of a
diagram does not change, the subsequent build reads the image from the cache and
does not start the diagram tool. Refer to [Artifact
cache](../builder/cli.md#cache) in the chapter Command line.

## Required tools {#diagrams-tools}

Each diagram type needs its command in `PATH` at build time. The table [Diagram
types](#diagrams-types) gives the commands. For Mermaid, the necessary tool
depends on the output format. Refer to [Mermaid in HTML, PDF, and
DOCX](#mermaid-pdf). To install the tools, refer to [External
tools](../install.md#external-tools) in the chapter Installation.

If a diagram tool is absent or fails, `build` prints a warning for each diagram
that failed and writes the output with a text in the position of the diagram.
Then the exit status is 1. Run `check` before each build. It finds these errors
for each profile, with one exception: only `check -f docx` finds a missing
`mmdc`. Refer to [Build a document](../builder/cli.md#build) and [Validate a
document (`check`)](../builder/cli.md#check) in the chapter Command line.

## Related topics {#diagrams-related}

- [Images](images.md) -- paths, captions, and the units of `width` and `height`.
- [Code blocks](code.md#code-block-attributes) -- attributes of a code block.
- [Installation](../install.md#external-tools) -- the diagram tools and fonts.
- [Custom themes](../builder/theme-dev.md#diagram-themes) -- theme files for
  PlantUML, Mermaid, and D2.
- [Command line](../builder/cli.md#cache) -- the artifact cache and the `check`
  command.
