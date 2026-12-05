# Images {#images}

An image is a file that Docbake puts into the document. The file is a raster
image (PNG or JPEG) or a vector image in the Scalable Vector Graphics (SVG)
format. This chapter shows how to add an image, set its size, and give it a
caption.

To make an image from text source, refer to [Diagrams](diagrams.md).

In this chapter:

- [Image syntax](#images-syntax) and [File formats](#images-formats)
- [Paths to image files](#images-paths)
- [Block images and inline images](#images-inline)
- [Image attributes](#image-attributes): width, height, and units
- [Image captions](#image-captions) and links to an image
- [Default size](#images-default-size) and [Image size in
  DOCX](#images-docx-size)

## Image syntax {#images-syntax}

An image has a description in square brackets and a path in parentheses. A title
in quotation marks and attributes in curly brackets are optional. DOCX output
does not show the text in SVG files. Refer to [File formats](#images-formats).

~~~markdown
![Description](path/to/image.png "Title"){#id .class width=50%}
~~~

Description
:   The text that replaces the image when the image is not available. HTML
    output writes the description to the `alt` attribute.

Path
:   The location of the image file. Refer to [Paths to image
    files](#images-paths).

Title
:   HTML output writes the title to the `title` attribute, and a browser shows
    it as a tooltip. PDF and DOCX output do not use the title.

Attributes
:   An identifier (ID), classes, and the size. Refer to [Image
    attributes](#image-attributes).

This example shows a PNG file at 30% of the text width:

~~~markdown
![A person in the mountains](../../assets/illustration-small.png){width="30%"}
~~~

:::related
# Result

![A person in the mountains](../../assets/illustration-small.png){width="30%"}
:::

### File formats {#images-formats}

HTML, PDF, and DOCX output show PNG, JPEG, and SVG files:

~~~markdown
![A cat](../../assets/cat.svg){#cat width="20%"}
~~~

:::related
# Result

![A cat](../../assets/cat.svg){#cat width="20%"}
:::

HTML
:   The page shows the SVG file. An image with a transparent background shows
    the page background. In dark mode, the black cat of this example is on a
    dark page.

DOCX
:   Docbake converts the SVG file to a PNG image. The PNG image has one pixel
    for each SVG unit. The PNG image does not show the text of the SVG file. If
    the conversion fails, the description (here "A cat") appears in place of the
    image, and the build prints a warning.

For an SVG file with text in a document that you build as DOCX, use a PNG or
JPEG file. To give each output format its own file, refer to [Conditional
content](conditional.md#if-format).

## Paths to image files {#images-paths}

Docbake accepts two forms of a path:

- A relative path starts at the directory of the Markdown file that contains the
  image.
- A path that starts with `/` starts at the base directory.

The image file must be in the base directory or in a directory below it. If the
file does not exist, or if it is not below the base directory, the build stops
with an error. Refer to [Base directory](../document.md#base-dir) in the chapter
Document structure.

The examples in this chapter use the files of this guide. This chapter is the
file `markdown/images.md` in the directory of the language, and the images are
in the directory `assets`. The base directory contains the directory of the
language and `assets`, so these two lines give the same image:

~~~markdown
![A cat](../../assets/cat.svg)
![A cat](/assets/cat.svg)
~~~

A relative path does not change when another root file includes the chapter.

If a path contains spaces, put it in angle brackets:

~~~markdown
![Screen](<../../assets/main screen.png>)
~~~

## Block images and inline images {#images-inline}

The position of the image in the paragraph sets how Docbake shows it:

- An image that is the only content of a paragraph is a block image. Docbake
  shows it as a separate block.
- An image in a paragraph with text is an inline image. It has the height of the
  text line.

~~~markdown
![A person in the mountains](../../assets/illustration-small.png){width="25%"}

The build is complete ![OK](../../assets/ok.png) and the text continues.
~~~

:::related
# Result

![A person in the mountains](../../assets/illustration-small.png){width="25%"}

The build is complete ![OK](../../assets/ok.png) and the text continues.
:::

HTML
:   Docbake adds the class `inline-image` to an inline image. Do not write this
    class. The built-in theme gives it a height of `0.85em`.

PDF
:   An inline image has a height of `1em`.

DOCX
:   An inline image has the height of the font size of the `Normal` style.

Do not set `width` or `height` on an inline image. In HTML output, the theme
keeps the height of the text line, so a `width` value changes the aspect ratio
of the image.

## Image attributes {#image-attributes}

Write the attributes in curly brackets immediately after the closing
parenthesis:

~~~markdown
![Description](path/to/image.png){#id .class width=50%}
~~~

`#id`
:   The ID of the image. Use it as the target of a link. Refer to [Image
    captions](#image-captions).

`.class`
:   A class. HTML output writes the classes to the `<img>` element without
    changes.

`width`, `height`
:   The size of the image.

HTML output writes each other attribute to the `<img>` element. For the rules of
attributes, refer to [Identifiers and attributes](links.md#labels).

You can write a value with or without quotation marks: `width=50%` and
`width="50%"` are the same. The `fmt` command writes the quotation marks.

### Width {#images-width}

The `width` attribute sets the width of the image. The height changes with the
width, so the image keeps its aspect ratio.

:::tip
Use `width` in `%` for an image that all output formats show. `%` is the only
unit that HTML, PDF, and DOCX output read in the same way.
:::

~~~markdown
![A person in the mountains](../../assets/illustration-small.png){width="30%"}
~~~

:::related
# Result

![A person in the mountains](../../assets/illustration-small.png){width="30%"}
:::

### Height {#images-height}

The `height` attribute sets the height of the image in PDF and DOCX output. The
width changes with the height.

~~~markdown
![A person in the mountains](../../assets/illustration-small.png){height="3cm"}
~~~

:::related
# Result

![A person in the mountains](../../assets/illustration-small.png){height="3cm"}
:::

HTML
:   The page does not use the height, because the built-in theme sets `height:
    auto` for images. The image in the box above has its own size. With `width`
    and `height` together, only the width has an effect.

PDF
:   With `width` and `height` together, the image fills the area of the two
    values. It keeps its aspect ratio, and Typst cuts the parts that are not in
    this area.

DOCX
:   With `width` and `height` together, the image gets the two values. Its
    aspect ratio changes.

### Units {#images-units}

Each output format reads the value of `width` and `height` in its own way:

HTML
:   The value goes to the `width` attribute of the `<img>` element. A browser
    reads a number as pixels, and a number with `%` as a part of the text width.
    It ignores the letters of other units: `width=5cm` gives a width of 5
    pixels.

PDF
:   Docbake accepts `%`, `cm`, `mm`, `in`, `pt`, `em`, `px`, and `auto`. A `px`
    value is in pixels at 96 DPI: `200px` gives `150pt`. The units are
    lowercase. A number without a unit or a value with a different unit stops
    `build -f pdf` with an error that gives the file and the line. `check -f
    pdf` finds the same errors.

DOCX
:   Docbake accepts `%`, `cm`, `mm`, `in`, `pt`, `em`, `px`, and a number
    without a unit. A number without a unit is in pixels at 96 dots per inch
    (DPI). `em` is the font size of the `Normal` style. The value `auto` is the
    same as no attribute. A value that is not correct stops the build with an
    error. The largest length is 22 inches.

For a physical width that is the same in the three output formats, write one
image for HTML output and one for PDF and DOCX output:

~~~markdown
:::{if-format="html"}
![Screen](screen.png){width=300px}
:::

:::{if-format="pdf docx"}
![Screen](screen.png){width=8cm}
:::
~~~

Refer to [Conditional content](conditional.md#if-format).

## Image captions {#image-captions}

To add a caption, write a paragraph that starts with `Figure:` immediately
before the image, with an empty line between them. For the rules of captions and
their form in each output format, refer to [Captions](links.md#captions).

~~~markdown
Figure: A person in the mountains {#illustration-caption}

![A person in the mountains](../../assets/illustration-small.png){width="30%"}
~~~

:::related
# Result

Figure: A person in the mountains {#illustration-caption}

![A person in the mountains](../../assets/illustration-small.png){width="30%"}
:::

An image gets an ID only from its caption or from its attributes. Docbake makes
no ID from the description or from the title. Use the ID as the target of a
link:

~~~markdown
Refer to [the illustration](#illustration-caption) and to [the cat](#cat).
~~~

:::related
# Result

Refer to [the illustration](#illustration-caption) and to [the cat](#cat).
:::

In DOCX output, only the link to the caption ID works. The link to the ID of an
image without a caption is plain text. Refer to [Links and
footnotes](links.md#labels).

## Default size {#images-default-size}

Without `width` and `height`, an image keeps its natural size. The file of this
example has 240 x 240 pixels and a resolution of 96 DPI:

~~~markdown
![A person in the mountains](../../assets/illustration-small.png)
~~~

:::related
# Result

![A person in the mountains](../../assets/illustration-small.png)
:::

HTML
:   The image has its size in pixels, here 240 pixels. It is not wider than the
    text column, because the built-in theme sets `max-width: 100%`.

PDF
:   The image has its pixels at the resolution that the file gives, here 6.35
    cm. If the file gives no resolution, Typst uses 72 DPI. If the image does
    not fit in the text area, Typst makes it smaller and keeps its aspect ratio.

DOCX
:   The image has its pixels at 96 DPI, here 6.35 cm. If the image does not fit,
    Docbake makes it smaller. Refer to [Image size in DOCX](#images-docx-size).

An SVG file that has no `width` and no `height` in its `<svg>` element has no
natural size. HTML output shows such a file at the full width of the text
column. The file `cat.svg` of this guide is an example. Set `width` for such an
image.

## Image size in DOCX {#images-docx-size}

DOCX output calculates the size of each image at build time:

- With only `width` or only `height`, the image keeps its aspect ratio.
- An inline image without the two attributes has the height of the font size of
  the `Normal` style (`1em`).
- If the image is wider than the available width or taller than the text area of
  the page, the image becomes smaller. The width and the height decrease by the
  same factor.

A width in `%` is a part of the available width. A height in `%` is a part of
the text height of the page. The available width depends on the paragraph that
contains the image:

- In a list item, it is the text width of the page minus the indent of the list
  level.
- In a table cell, it is the cell width minus the left and right cell margins.
- In other paragraphs, it is the text width of the page minus the left indent of
  the paragraph style.

A diagram in a list item and an image with a caption in a list item do not get
the list indent. To change the indents of the styles, refer to [DOCX
styles](../builder/theme-dev.md#docx-styles) in the chapter Custom themes.

## Image files in the output {#images-output}

HTML output copies each image file to the directory `static` in the output
directory. PDF and DOCX output contain the images in the output file. Refer to
[Output formats](../builder/formats.md#formats-html-files).

A Confluence page gets each image file as an attachment. Refer to
[Confluence](../builder/publish.md#confluence) in the chapter Publishing.

## Related topics {#images-related}

- [Diagrams](diagrams.md) -- images from PlantUML, Mermaid, D2, Typst, and
  Draw.io source.
- [Links and footnotes](links.md#labels) -- IDs, attributes, captions, and links
  to an image.
- [Conditional content](conditional.md#if-format) -- a different image for each
  output format.
- [Document structure](../document.md#base-dir) -- the base directory and path
  rules.
