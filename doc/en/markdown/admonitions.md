# Admonitions {#admonitions}

An admonition is a box that sets a piece of information apart from the body
text, for example a note or a warning. Use an admonition when the reader must
not miss the information. This chapter gives the six admonition types, each with
its own color and default title, and the rules for titles, content, and links.

## Basic form {#admonitions-basic}

An admonition is a [fenced div](../markdown.md#fenced-divs) with the type name
as its class. Start the block with a line that contains `:::` and the type name.
End the block with a line that contains only `:::`.

~~~markdown
:::note
The `check` command does not write output files.
:::
~~~

Result:

:::note
The `check` command does not write output files.
:::

This admonition has no title of its own, so the output shows the default title
of the type, "Note".

Write the type name in lowercase letters. A fenced div with the class `NOTE` is
a plain fenced div. Put an empty line before and after each admonition.

## Admonition types {#admonitions-types}

The type sets the color and the default title of the admonition. Select the type
from the purpose of the text.

~~~markdown
:::note
`note` -- more information about the subject.
:::

:::tip
`tip` -- a recommendation.
:::

:::warning
`warning` -- a condition that can cause an error or a loss of data.
:::

:::caution
`caution` -- an operation that can have unwanted results.
:::

:::important
`important` -- information that the reader must know before the next step.
:::

:::related
`related` -- related material in a neutral style.
:::
~~~

Result:

:::note
`note` -- more information about the subject.
:::

:::tip
`tip` -- a recommendation.
:::

:::warning
`warning` -- a condition that can cause an error or a loss of data.
:::

:::caution
`caution` -- an operation that can have unwanted results.
:::

:::important
`important` -- information that the reader must know before the next step.
:::

:::related
`related` -- related material in a neutral style.
:::

The default titles are "Note", "Tip", "Warning", "Caution", "Important", and
"Related". They are in English for any value of the `lang` document parameter.
For a document in another language, set a title in each admonition.

This guide uses the `related` type with the title "Result" for the result of
each syntax example.

## Admonition titles {#admonitions-title}

If the first block in the admonition is a heading, the heading text becomes the
title of the admonition. It replaces the default title. The level of the heading
has no effect, and the title is not in the table of contents.

~~~markdown
:::tip
## Tip of the day

Check the links before you publish a document.
:::
~~~

Result:

:::tip
## Tip of the day

Check the links before you publish a document.
:::

Write the title as plain text, because two output formats change inline markup
in a title:

HTML
:   The title shows without emphasis.

PDF
:   The title shows inline markup as Typst code.

## Blocks in an admonition {#admonitions-content}

An admonition can contain paragraphs, lists, code blocks, tables, and other
fenced divs.

~~~~markdown
:::note
## Example with different content

Text with **bold**, *italic*, and `code`.

- First item
- Second item

~~~python
def hello():
    print("Hello!")
~~~

| Column A | Column B |
| -------- | -------- |
| One      | Two      |
:::
~~~~

Result:

:::note
## Example with different content

Text with **bold**, *italic*, and `code`.

- First item
- Second item

~~~python
def hello():
    print("Hello!")
~~~

| Column A | Column B |
| -------- | -------- |
| One      | Two      |
:::

DOCX
:   Only the title and the paragraphs have the frame and the fill of the admonition.
    Lists, code blocks, and tables keep their usual styles.

## Links to an admonition {#admonitions-id}

To make a link to an admonition, give the admonition an identifier (ID). Use the
attribute form of a fenced div: write the type name with a period and the ID
with the `#` character, in curly brackets.

~~~markdown
:::{.warning #compatibility-warning}
## Compatibility

This feature is available in version 2.0 and later.
:::

For more information, refer to the [warning](#compatibility-warning).
~~~

Result:

:::{.warning #compatibility-warning}
## Compatibility

This feature is available in version 2.0 and later.
:::

For more information, refer to the [warning](#compatibility-warning).

Put the ID on the fenced div. An ID on the title heading has no target in the
output, and a link to that ID stops a PDF build.

You can add more classes and attributes in the curly brackets. HTML output
writes them to the `<div>` element of the admonition. Refer to [Identifiers and
attributes](links.md#labels) in the chapter Links and footnotes.

## Conditional admonitions {#admonitions-conditional}

The conditional attributes `if-format` and `if-variant` apply to an admonition,
because it is a fenced div. The result of this example depends on the output
format and the variant, so the example has no result here.

~~~markdown
:::{.warning if-format="pdf" if-variant="enterprise"}
## PDF and Enterprise only

This warning is visible only in PDF output of the enterprise variant.
:::
~~~

The root file of this guide starts with a warning that has the
`if-format="confluence"` attribute. You see that warning only on the Confluence
page. Refer to [Conditional admonitions and include
blocks](conditional.md#conditional-elements).

## Admonitions in each output format {#admonitions-output}

HTML
:   A `<div>` element with the classes `admonition` and the type name. The title is
    a `<p class="admonition-title">` element. The style sheet of the theme sets the
    color, the icon, and the default title. The `related` type has a neutral frame
    and no icon.

PDF
:   A box with a colored bar on the left side and the title in a colored line above
    the text.

DOCX
:   A title paragraph and body paragraphs with a fill and a border in the color of
    the type. Each type has two paragraph styles, for example `AdmonitionNoteHeader`
    and `AdmonitionNoteBody`. Refer to [DOCX
    styles](../builder/theme-dev.md#docx-styles) in the chapter Custom themes.

Confluence
:   A Confluence macro: Note, Tip, Warning (for `warning`, `caution`, and
    `important`), or Info (for `related`). The macro shows a title only when the
    admonition sets one.

Markdown
:   A fenced div with the same class and the same content.

## Related topics {#admonitions-related}

- [Conditional content](conditional.md) -- the `if-format` and `if-variant`
  attributes.
- [Links and footnotes](links.md#labels) -- identifiers and attributes.
- [Text](text.md#block-quotes) -- block quotes, for text that you quote from
  another source.
