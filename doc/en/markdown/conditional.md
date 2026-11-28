# Conditional content {#conditional-content}

One set of source files can give different documents: an HTML site and a PDF
file, or a community variant and an enterprise variant. Conditional content is a
block of the document that is visible only in specified output formats or in
specified variants of the document. This chapter gives the two conditional
attributes, their rules, and a full example.

The next sentence is an example. It is different in each output of this guide.

:::{if-format="html"}
You read the HTML output of this guide.
:::

:::{if-format="pdf"}
You read the PDF output of this guide.
:::

:::{if-format="docx"}
You read the DOCX output of this guide.
:::

:::{if-format="confluence"}
You read this guide on a Confluence page.
:::

:::{if-format="markdown"}
You read the Markdown output of this guide.
:::

## Blocks for specified output formats {#if-format}

To limit a block to some output formats, put the block in a [fenced
div](../markdown.md#fenced-divs) with the `if-format` attribute. The value is
one profile name, or two or more profile names with spaces between them.

~~~markdown
:::{if-format="html confluence"}
Use the search field at the top of the page to find a command.
:::

:::{if-format="pdf docx"}
Use the table of contents to find a command.
:::
~~~

Result:

:::{if-format="html confluence"}
Use the search field at the top of the page to find a command.
:::

:::{if-format="pdf docx"}
Use the table of contents to find a command.
:::

## Profiles {#format-profiles}

A profile is a group of output formats that show the same conditional content.
The `if-format` attribute and the `check -f` flag take a profile name. There are
five profile names, in lowercase letters. Each command that reads a document
uses one profile:

`html`
:   `build -f page`, `build -f site`, and `serve`.

`pdf`
:   `build -f pdf` and `build -f typst`.

`docx`
:   `build -f docx` and `publish gdoc`.

`confluence`
:   `publish confluence`.

`markdown`
:   `build -f markdown`.

The `watch` command uses the profile of its `-f` value, as `build` does.

## Blocks for specified variants {#if-variant}

A variant is a named version of the document, for example `enterprise` or
`internal`. To limit a block to some variants, use the `if-variant` attribute.
The value is one variant name, or two or more names with spaces between them.

~~~markdown
:::{if-variant="enterprise"}
## License server

Set the address of the license server in `gateway.yaml`.
:::
~~~

The result depends on the active variants of the build, so this example has no
result here. The block is visible when at least one of its names is active.

To make a variant active for all builds, add it to the `variants` document
parameter. Refer to [Variants](../document.md#document-variants) in the chapter
Document structure.

~~~yaml
variants: ["enterprise", "internal"]
~~~

To make a variant active for one build, use the `--meta variants` flag. Refer to
the section about variants in [Command
line](../builder/cli.md#cli-meta-variants).

~~~
$ docbake build -f page -i guide.md -o out/ --meta variants enterprise
~~~

Variant names are case-sensitive: `Enterprise` and `enterprise` are two
different names. A build without active variants hides each block that has the
`if-variant` attribute.

## Rules for combined conditions {#conditional-rules}

These rules decide if a block is visible:

- If an attribute has two or more values, one value that matches is enough.
- If a block has `if-format` and `if-variant`, the two conditions must be true.
- A fenced div without conditional attributes is always visible.
- A conditional block in a hidden block is hidden.

For example, this block has the two attributes:

~~~markdown
:::{if-format="html pdf" if-variant="enterprise internal"}
This text is for HTML and PDF output of the enterprise and internal variants.
:::
~~~

Table: Visibility of the example block {#conditional-rules-example}

| Command                                    | Block   |
| ------------------------------------------ | ------- |
| `build -f page`                            | Hidden  |
| `build -f page --meta variants beta`       | Hidden  |
| `build -f page --meta variants enterprise` | Visible |
| `build -f pdf --meta variants internal`    | Visible |
| `build -f docx --meta variants enterprise` | Hidden  |

:::note
Only the `if-format` and `if-variant` attributes control the visibility. Classes
such as `:::pdf` or `:::{.html .pdf}` are regular classes of a fenced div, and
the block is visible in each output.
:::

## Content of a hidden block {#conditional-hidden}

A hidden block is not a part of the document for the selected profile. Docbake
does not use its content for:

- The text of the output.
- The table of contents and the navigation.
- The search index of HTML output.
- The numbers of the footnotes.
- The diagrams. Docbake does not run the diagram tool for a hidden diagram.
- The copies of image files in the output directory.

A broken link in a hidden block does not stop the build. Docbake prints the
message about the link and continues.

Docbake gives each heading its identifier (ID) before it hides blocks. This has
two results:

- You cannot use the same explicit ID in two blocks, even when no output shows the
  two blocks together. Docbake stops with a message that starts with `duplicate
  explicit heading id`.
- A link from visible text to an ID in a hidden block is not an error. Put such a
  link in a block with the same condition.

The output formats show these two cases as follows:

HTML
:   A visible block is a `<div>` element without the conditional attributes. A link
    to an ID in a hidden block has no target.

PDF
:   A link to an ID in a hidden block shows as plain text.

Markdown
:   A visible block keeps its conditional attributes.

:::tip
Run `docbake check` once for each profile and each variant that you publish. An
error in a block that one profile hides shows only in a profile that shows the
block. Refer to the `check` section of [Command line](../builder/cli.md#check).
:::

## Conditional admonitions and include blocks {#conditional-elements}

The conditional attributes apply to any fenced div. Admonitions and include
blocks are fenced divs, so you can add a condition to them with the attribute
form. These two examples have no result here, because the first one shows only
on a Confluence page and the second one needs a second file.

An admonition with a condition has the type name as a class:

~~~markdown
:::{.warning if-format="confluence"}
Do not edit this page. Docbake generates this page from Markdown source files.
:::
~~~

An include block with a condition has the `.include` class. This example adds
one chapter only to the `enterprise` variant:

~~~markdown
:::{.include if-variant="enterprise"}
# [License server](license.md)
:::
~~~

The conditional attributes have no effect on headings, code blocks, images, and
bracketed spans. On these elements, they are regular attributes.

:::warning
The `site` output format ignores a condition on an include block. It writes the
page of the included file and adds the page to the navigation. The other output
formats obey the condition.
:::

## Error messages {#conditional-errors}

An incorrect conditional attribute stops the build in each profile, even when
the profile hides the block. The exception is a block inside a hidden block:
Docbake does not read its attributes. The message does not give the file name or
the line number.

`empty if-format attribute`, `empty if-variant attribute`
:   The attribute has no value, for example `if-format=""`.

``unknown format `page` in if-format; expected one of: html pdf docx confluence markdown``
:   The value is not a profile name. The names of output formats, such as `page` or
    `site`, are not profile names. A comma between the names also causes this error.

``metadata key `variants` must be an array of strings``
:   The `variants` document parameter is one string. Write a list: `variants:
    ["enterprise"]`.

``metadata key `variants` must contain only string values``
:   The `variants` list contains a value that is not a string, for example a number.

`--meta: 'variants' is not an array`
:   You used `--meta variants`, and the `variants` document parameter in the front
    matter is not a list.

## Example: two variants from one source {#conditional-example}

The file `guide.md` is the source of a community variant and an enterprise
variant. It also has a warning for the Confluence page and a sentence for PDF
and DOCX output.

~~~markdown
---
title: Gateway guide
---
:::{.warning if-format="confluence"}
Do not edit this page. Docbake generates this page from Markdown source files.
:::

# Installation

Install the `gateway` package.

:::{if-variant="enterprise"}
## License server

Set the address of the license server in `gateway.yaml`.
:::

# Operation

Start the service.

:::{if-format="pdf docx"}
The online version of this guide has a search field.
:::
~~~

Build the community variant. The page has the "Installation" and "Operation"
sections.

~~~
$ docbake build -f page -i guide.md -o community/
~~~

Build the enterprise variant. The page also has the "License server" section.

~~~
$ docbake build -f page -i guide.md -o enterprise/ --meta variants enterprise
~~~

Validate the profiles that you publish. The number of anchors shows that the
enterprise variant has one more heading.

~~~
$ docbake check -f html -i guide.md
check passed: 2 anchors, 0 links, 0 diagrams
$ docbake check -f html -i guide.md --meta variants enterprise
check passed: 3 anchors, 0 links, 0 diagrams
$ docbake check -f confluence -i guide.md --meta variants enterprise
check passed: 3 anchors, 0 links, 0 diagrams
~~~

When the warning is the first block of the Confluence page, `publish confluence`
puts it above the table of contents. Refer to [Warning before the table of
contents](../builder/publish.md#publishing-confluence-warning) in the chapter
Publishing.

## Related topics {#conditional-related}

- [Admonitions](admonitions.md#admonitions-types) -- the admonition types that you
  can use with a condition.
- [Document structure](../document.md#include) -- include blocks and the
  `variants` document parameter.
- [Command line](../builder/cli.md#metadata-overrides) -- the `--meta`,
  `--meta-drop`, and `--meta-file` flags.
- [Output formats](../builder/formats.md#formats-comparison) -- the output formats
  behind each profile.
