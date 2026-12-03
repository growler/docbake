---
title:    Docbake User Guide
subtitle: Build HTML, PDF, and DOCX documents from Markdown
lang:     en-US
glossary: ../glossary.md
version:  0.3.1
logo: ../assets/logo.svg
confluence:
  server: https://confluence.example.com
  space: DOCS
  path:
    - "Documentation"
    - "Docbake User Guide"
---
::: {.warning if-format="confluence"}
Do not edit this page. Docbake generates this page from Markdown source files.
:::

# Introduction {#introduction}

Docbake is a command-line program that builds documentation from Markdown files.
This chapter gives a map of the guide, the features of Docbake, and the stages
of a build. Read it first, to find the chapters that you need.

You write the document once, as a set of text files. Docbake makes an HTML page,
an HTML site, a PDF file, or a DOCX file from these files. Docbake also
publishes the same document to Confluence and to Google Docs. Use Docbake to
write and maintain the documentation of a product.

## Reading map {#introduction-map}

The chapters are in the sequence in which a first-time user needs them. Each
chapter is also a reference for one topic. Use this map to find your start
point.

You use Docbake for the first time
:  [Installation](install.md) tells you how to install Docbake and the external
   tools. [Quick start](quick-start.md) is a 10-minute procedure that builds a
   small document. [Agent skill](agent-skill.md) tells you how to install the skill
   that helps a coding agent write documents. [Document structure](document.md)
   tells you how to divide a document into files and how to set its title, version,
   and language.

You write documents
:  [Markdown overview](markdown.md) lists the syntax extensions and the chapter for
   each extension. The chapters from [Text](markdown/text.md) to [Conditional
   content](markdown/conditional.md) are the syntax reference.

You build and publish documents
:  [Command line](builder/cli.md) describes the commands for the daily work:
   `build`, `serve`, `watch`, `check`, and `fmt`. [Output
   formats](builder/formats.md) describes the result of each output format.
   [Publishing](builder/publish.md) describes Confluence and Google Docs.
   [Translation](builder/translate.md) describes the `translate` command, which
   keeps a translated copy of a document. [GitHub Action](builder/github-action.md)
   describes builds in a continuous integration (CI) pipeline.

You change the look of documents
:  [Themes](builder/themes.md) tells you how to select a theme and a font set.
   [Custom themes](builder/theme-dev.md) tells you how to make your own templates
   and styles.

You look for one flag or one limit
:  [Command reference](builder/reference.md) lists each command and each flag.
   [Planned features](roadmap.md) lists the features that are not available in this
   version.

A command stops with an error
:  [Command line](builder/cli.md#cli-broken-links) describes the messages for
   broken links. [Installation](install.md#external-tools) describes the messages
   for a tool that is not installed.

## Formats of this guide {#introduction-guide-formats}

The Docbake web site has this guide for the latest release in four output
formats:

- HTML site: <https://growler.github.io/docbake/site/>
- Single HTML page: <https://growler.github.io/docbake/page/>
- PDF file: <https://growler.github.io/docbake/pdf/>
- DOCX file: <https://growler.github.io/docbake/docx/>. The browser downloads the
  file.

## Features {#introduction-features}

One source for all output formats

:  The `build` command writes the document in one of these output formats:

   - `page` -- one HTML page with a table of contents and a search field
   - `site` -- an HTML site with one page for each source file
   - `pdf` -- a PDF file. Docbake makes it with Typst, a separate program that you
     install.
   - `typst` -- the Typst source of the PDF file
   - `docx` -- a DOCX file for Microsoft Word
   - `markdown` -- one Markdown file that contains the full document

Publishing

:  The `publish` command sends the document to a Confluence page or to a Google
   Docs document.

Translation

:  The `translate` command translates the source files with an AI model or a coding
   agent. It checks the structure of each result and translates again only the
   files that changed.

Markdown with extensions

:  The base syntax is CommonMark. The extensions add file inclusion, captions,
   cross-references, admonitions, more table types, and conditional content.

Diagrams from text

:  You write a diagram in the PlantUML, Mermaid, D2, or Typst language, in the
   document or in a separate file. You can also insert a Draw.io file.

Validation

:  Docbake validates each link when it builds the document. A broken link to a
   different file stops the build. The `check` command validates the links and
   renders the diagrams, and it writes no output files.

Preview

:  The `serve` command shows the document in a browser and loads the page again
   after each change to a source file.

Source formatting

:  The `fmt` command wraps the paragraphs of the Markdown files at 80 columns and
   aligns the tables.

Themes

:  The built-in theme has a light color mode, a dark color mode, and five font
   sets. A custom theme replaces the templates, the styles, and the fonts.

Automation

:  Docbake is one executable file. You can run it on your computer and in a CI
   pipeline. A GitHub Action is available.

## Stages of a build {#introduction-build}

A build has four stages. The figure shows the stages, the inputs, and the
results.

Figure: The stages of a build {#introduction-build-flow}

~~~plantuml
@startuml
left to right direction

rectangle "Markdown files" as src {
    file "Included files" as inc
    file "Root file" as root
}

card steps [
    <b>docbake</b>
    ----
    1. Join the files
    2. Validate the links
    3. Render the diagrams
    4. Write the output
]

rectangle "Diagram tools" as tools

rectangle "Results" as res {
    cloud "Confluence,\nGoogle Docs" as pub
    file "Markdown" as md
    file "DOCX" as docx
    file "PDF" as pdf
    file "HTML page\nor site" as html
}

root --> steps
inc --> steps
steps <-> tools
steps --> html
steps --> pdf
steps --> docx
steps --> md
steps --> pub
@enduml
~~~

1. Join the files. Docbake reads the [root file](document.md#document-root-file).
   This is the file that you give with the `-i` flag. A block of parameters at the
   start of the root file, the [front matter](document.md#document-front-matter),
   sets the title and other document parameters. The root file names other files in
   [include blocks](document.md#include). Docbake puts the contents of these files
   in the place of each include block. [Conditional
   content](markdown/conditional.md) that is not for the selected output format is
   not part of the document.

2. Validate the links. Docbake gives an identifier (ID) to each heading. Then it
   finds the target of each link in the document. A link that has no target is a
   broken link.

3. Render the diagrams. Docbake sends the source of each diagram to the related
   external tool, for example PlantUML. Docbake keeps each result in a directory on
   your computer, the [artifact cache](builder/cli.md#cache), and uses it again in
   later builds.

4. Write the output. Docbake renders the document with the templates and the styles
   of the [theme](builder/themes.md). For a PDF file, Docbake writes a Typst file
   and calls Typst to compile it.

:::include
# [Installation](install.md)
# [Quick start](quick-start.md)
# [Agent skill](agent-skill.md)
# [Document structure](document.md)
# [Markdown overview](markdown.md)
# [Text](markdown/text.md)
# [Code blocks](markdown/code.md)
# [Links and footnotes](markdown/links.md)
# [Lists](markdown/lists.md)
# [Tables](markdown/tables.md)
# [Admonitions](markdown/admonitions.md)
# [Images](markdown/images.md)
# [Diagrams](markdown/diagrams.md)
# [Conditional content](markdown/conditional.md)
# [Command line](builder/cli.md)
# [Output formats](builder/formats.md)
# [Publishing](builder/publish.md)
# [Translation](builder/translate.md)
# [GitHub Action](builder/github-action.md)
# [Themes](builder/themes.md)
# [Custom themes](builder/theme-dev.md)
# [Command reference](builder/reference.md)
# [Planned features](roadmap.md)
:::
