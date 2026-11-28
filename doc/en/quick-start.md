# Quick start {#quick-start}

This chapter is a 10-minute procedure. You write a small document of two files
and build it as an HTML page. Then you look at it in a browser, validate it, and
build it as a PDF file.

Before you start, install Docbake. For the section [Build a PDF
file](#quick-start-pdf), also install Typst. Refer to
[Installation](install.md).

## Write the document {#quick-start-write}

The example is a handbook for a team. It has a root file and one chapter file.

1. Make a directory with the name `handbook`.

2. In this directory, make the file `index.md` with this text:

   ~~~markdown
   ---
   title: Team Handbook
   author: Jane Doe
   version: "1.0"
   lang: en-US
   ---
   # Welcome {#welcome}

   This handbook tells new team members how the team works.

   Start with the chapter [First day](first-day.md).

   :::include
   # [First day](first-day.md)
   :::
   ~~~

3. In the same directory, make the file `first-day.md` with this text:

   ~~~markdown
   # First day {#first-day}

   On your first day, do these steps:

   1. Get your laptop from the office manager.
   2. Read the [welcome page](index.md#welcome).
   3. Get access to the tools in the [table of tools](#tools).

   Table: Tools of the team {#tools}

   | Tool    | Purpose        |
   | ------- | -------------- |
   | Git     | Source control |
   | Docbake | Documentation  |

   :::tip
   If a step is not clear, speak to your mentor.
   :::
   ~~~

These two files show the primary parts of a Docbake document:

- The file `index.md` is the root file. The block between the two `---` lines is
  the front matter. It sets the title, the author, the version, and the language
  of the document.
- The `:::include` block puts the file `first-day.md` into the document at this
  position. Each line in the block is a heading with a link to one file. The
  number of `#` characters sets the heading level of the included file. Refer to
  [Document structure](document.md#include).
- `{#welcome}`, `{#first-day}`, and `{#tools}` are identifiers (IDs). A link uses
  an ID as its target.
- The links point to source files: `first-day.md` and `index.md#welcome`. Docbake
  changes them into links in the built document.
- The line that starts with `Table:` is the caption of the table.
- The `:::tip` block is an admonition: a marked box for a tip, a note, or a
  warning.

## Build an HTML page {#quick-start-build}

1. Go to the `handbook` directory.

2. Run the `build` command with the `page` output format:

   ~~~
   $ docbake build -f page -i index.md -o out/handbook.html
   ~~~

   The `-f` flag gives the output format. The `-i` flag gives the root file. The
   `-o` flag gives the output file. Docbake makes the `out` directory. When the
   build is successful, the command prints no text.

3. Open the file `out/handbook.html` in a browser.

The page shows the title and the author at the top. The table of contents has
the entries "Welcome" and "First day". The links in the text go to the related
headings and to the table on the same page. The page loads its fonts and its
search library from the internet. Refer to [Output
formats](builder/formats.md#formats-reproducible).

## Preview your changes {#quick-start-serve}

The `serve` command builds the document, starts a local web server, and opens
the document in your browser.

1. Run the `serve` command:

   ~~~
   $ docbake serve -f page -i index.md -p 8080
   Serving on http://127.0.0.1:8080
   ~~~

   The `-p` flag sets the port. If you do not give this flag, Docbake selects a
   free port.

2. Change some text in the file `first-day.md` and save the file. The command
   prints these lines, and the browser shows the new text:

   ~~~
   File change detected, rebuilding…
   Rebuild complete.
   ~~~

3. To stop the server, press `Ctrl+C`.

## Validate the document {#quick-start-check}

The `check` command validates the links and renders the diagrams. It writes no
output files. Use it before each commit and in a continuous integration (CI)
pipeline.

1. Run the `check` command:

   ~~~
   $ docbake check -f html -i index.md
   check passed: 3 anchors, 3 links, 0 diagrams
   ~~~

   For `check`, the value of `-f` is a profile: one of `html`, `pdf`, `docx`,
   `confluence`, and `markdown`. The `html` profile is for the `page` and `site`
   output formats. Refer to [Conditional
   content](markdown/conditional.md#format-profiles).

2. To see an error, open `first-day.md` and change `index.md#welcome` to
   `index.md#wellcome`. Then run the command again:

   ~~~
   $ docbake check -f html -i index.md
   first-day.md:6: broken link [welcome page](index.md#wellcome): anchor '#wellcome' not found in index.md
   /home/jane/handbook/first-day.md:NodeRef(cell:33, id:34): unresolved visible link target `index.md#wellcome`
   Error: aborting due to 1 visible broken target
   ~~~

   The first line gives the file, the line number, and the cause. The line with
   `NodeRef` is an internal reference to the same link. It starts with the full
   path of the file on your computer. The last line gives the number of broken
   links. The exit status is 1.

3. Change the link back to `index.md#welcome`.

The `build` command does the same link validation. With this broken link, the
`build` command prints the same messages and writes no output file.

A broken link to an ID in the same file, for example `[table of tools](#tool)`,
does not stop `check` or `build`. Docbake prints the `broken link` line and
continues. Read the output of `check` even when it prints `check passed`. Refer
to [Links and footnotes](markdown/links.md#links-broken).

## Build a PDF file {#quick-start-pdf}

Run the `build` command with the `pdf` output format:

~~~
$ docbake build -f pdf -i index.md -o out/handbook.pdf
~~~

Docbake writes the file `out/handbook.pdf`. The PDF file has these parts, which
the HTML page does not have:

- A title page with the title, the text "Version 1.0", and the author
- A table of contents with page numbers
- Numbered headings: "1. Welcome" and "2. First day"
- A numbered caption: "Table 1: Tools of the team"
- The title at the top of each page after the title page, and the version and the
  page number at the bottom

The source files are the same for the two output formats.

## Next steps {#quick-start-next}

- To divide a large document into files, refer to [Document
  structure](document.md).
- To learn the syntax of tables, admonitions, diagrams, and more, start with
  [Markdown overview](markdown.md).
- To build an HTML site or a DOCX file, refer to [Output
  formats](builder/formats.md).
- To learn all flags of `build`, `serve`, and `check`, refer to [Command
  line](builder/cli.md).
- To publish the document to Confluence or Google Docs, refer to
  [Publishing](builder/publish.md).
