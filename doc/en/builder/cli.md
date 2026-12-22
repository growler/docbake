# Command line {#command-line}

You edit, preview, format, validate, and build. This chapter gives the command
for each of these tasks. To look up a flag, refer to [Command
reference](reference.md).

The examples use the `handbook` project of the [Quick start](../quick-start.md).
Run the commands in the `handbook` directory. In the output of the examples,
`/home/jane/handbook` is the path of this directory.

In this chapter:

- [Command form](#cli-command-form) -- the commands and the global flags
- [Build a document](#build), with the [output path](#cli-output-path), the
  [base directory](#cli-base-dir), and [broken links](#cli-broken-links)
- [Override document parameters](#metadata-overrides) for one command
- [Preview a document (`serve`)](#serve)
- [Build again after each change (`watch`)](#watch)
- [Validate a document (`check`)](#check) before a build
- [Format the source files (`fmt`)](#fmt)
- [Read a document parameter (`meta`)](#meta) in a script
- [Artifact cache](#cache) -- the store of rendered diagrams

## Command form {#cli-command-form}

A command line has this form:

~~~text
docbake [global flags] <command> [flags]
~~~

The figure shows the sequence of the commands in your work.

Figure: Commands in the work cycle {#cli-work-cycle}

~~~d2 {width=100%}
direction: right
edit -> serve
edit -> fmt -> check -> build
check -> publish
~~~

The commands are:

`build`
:  Writes the document in one output format. Refer to [Build a
   document](#build).

`serve`
:  Shows the document in a browser and loads the page again after each change.
   Refer to [Preview a document (`serve`)](#serve).

`watch`
:  Builds the document again after each change. Refer to [Build again after each
   change (`watch`)](#watch).

`check`
:  Validates the links and the diagrams. This command writes no files. Refer to
   [Validate a document (`check`)](#check).

`fmt`
:  Formats Markdown source files. Refer to [Format the source files
   (`fmt`)](#fmt).

`meta`
:  Prints one document parameter. Refer to [Read a document parameter
   (`meta`)](#meta).

`publish`, `auth`
:  Publish the document to Confluence or Google Docs, and store the credentials.
   Refer to [Publishing](publish.md).

`translate`
:  Translates the document into another language and keeps the translation in
   sync with the source. Refer to [Translation](translate.md).

`init-theme`
:  Copies a theme to a directory. Refer to [Custom
   themes](theme-dev.md#custom-themes-start).

`dump`, `parse`
:  Print how Docbake reads the document. Use them when a heading ID or a link
   gives an incorrect result. Refer to [Debugging](reference.md#debugging) in
   the chapter Command reference.

### Global flags {#cli-global-flags}

Each command accepts these flags:

`-t <THEME>`, `--theme <THEME>`
:  Selects the theme by name or by directory. The default is the built-in theme.
   Refer to [Themes](themes.md#themes-select).

`--theme-set <KEY=VALUE>`
:  Sets one theme parameter. You can give this flag more than once. Refer to
   [Themes](themes.md#theme-parameters). Docbake 0.3.0 and later have this flag.

`--cache <CACHE>`
:  Sets the directory of the artifact cache. Refer to [Artifact cache](#cache).

`--no-cache`
:  Disables the artifact cache.

`--debug-dump`
:  Prints progress messages to `stderr`. Refer to
   [Debugging](reference.md#debugging) in the chapter Command reference.

You can put a global flag before the command name or after it. These two
commands give the same result:

~~~
$ docbake --theme-set fonts=corporate build -f page -i index.md -o out/handbook.html
$ docbake build -f page -i index.md -o out/handbook.html --theme-set fonts=corporate
~~~

### Help and version {#cli-help}

The `-h` flag prints the short help of `docbake` or of one command. The `--help`
flag and the `help` command print the full help. The `-V` flag prints the
version.

~~~
$ docbake build -h
$ docbake build --help
$ docbake help build
$ docbake -V
docbake 0.6.0
~~~

## Build a document {#build}

The `build` command reads the root file and writes the document in one output
format. The command needs three flags: `-f` (the output format), `-i` (the root
file), and `-o` (the output file or the output directory).

~~~
$ docbake build -f page -i index.md -o out/handbook.html
$ docbake build -f site -i index.md -o out/site
$ docbake build -f pdf -i index.md -o out/handbook.pdf
$ docbake build -f docx -i index.md -o out/handbook.docx
$ docbake build -f markdown -i index.md -o out/handbook.md
$ docbake build -f typst -i index.md -o out/typst
~~~

Refer to [Output formats](formats.md) for the result of each output format. The
`pdf` output format needs [Typst](../install.md#install-typst).

For the `page` and `site` output formats, the `-i` flag accepts more than one
root file, one for each language. Refer to [Language
set](formats.md#formats-language-set) in the chapter Output formats.

When the build is successful, `build` prints no message and exits with the
status 0. For the `pdf` output format, Typst can print its own warnings.

:::warning
When a diagram tool fails or is not installed, `build` prints a line that starts
with `warning:` to `stderr` for each diagram that failed. The command writes the
output with a text in the position of the diagram. Then it prints `Error: N
diagrams failed to render` and the exit status is 1. To find these errors before
a build, run [`check`](#check).
:::

The output shows a diagram that failed in these ways:

HTML
:  The page shows the error message of the diagram tool.

PDF
:  The page shows the diagram source as a code block. For a Draw.io diagram, it
   shows the path of the file.

DOCX
:  The document shows the text `[Diagram rendering error: ...]` with the error
   message.

The `publish gdoc` command prints the warnings and publishes the document with
the error texts. Its exit status stays 0. The `publish confluence` command stops
when a diagram tool fails.

## Select the output path {#cli-output-path}

The value of the `-o` flag is a file name or a directory. The rule depends on
the output format.

For `page`, `pdf`, `docx`, and `markdown`:

- If the value ends with `.html`, `.pdf`, `.md`, or `.docx`, the value is the
  name of the output file.
- If not, the value is the output directory. The file gets the name of the root
  file and the extension of the output format.

Table: Result of the `-o` flag for the root file `index.md` {#cli-output-table}

| Output format | `-o out/handbook.<ext>` | `-o out`         |
| ------------- | ----------------------- | ---------------- |
| `page`        | `out/handbook.html`     | `out/index.html` |
| `pdf`         | `out/handbook.pdf`      | `out/index.pdf`  |
| `docx`        | `out/handbook.docx`     | `out/index.docx` |
| `markdown`    | `out/handbook.md`       | `out/index.md`   |

For `site`, the value is always the output directory. `-f site -o out/site`
writes `out/site/index.html` and one HTML file for each included file. Refer to
[Site](formats.md#formats-site) in the chapter Output formats.

For more than one root file, the value is always the output directory. Each
language goes into a subdirectory with the name of its language code. Refer to
[Language set](formats.md#formats-language-set) in the chapter Output formats.

For `typst`:

- If the value ends with `.typ`, the value is the name of the output file. `-f
  typst -o out/handbook.typ` writes `out/handbook.typ`.
- If not, the value is the output directory. `-f typst -o out/typst` writes
  `out/typst/index.typ`.

Docbake creates the directories of the output path that do not exist. The output
formats `page`, `site`, and `typst` also copy images into the output directory.
Refer to [Document files and theme files](formats.md#formats-html-files) in the
chapter Output formats.

:::note
The extension in `-o` must match the output format. For example, `-f page -o
out/handbook.pdf` stops with an error that names the extension `.html`.
:::

## Set the base directory {#cli-base-dir}

The base directory is the root of the document sources. The `-b` (`--base`) flag
sets it. Without this flag, the base directory is the directory of the root
file. The source of this guide needs the flag:

~~~
$ docbake build -f page -i doc/en/index.md -o out.html -b doc
~~~

Refer to [Base directory](../document.md#base-dir) in the chapter Document
structure.

## Handle broken links {#cli-broken-links}

Docbake validates each link and each image path when it loads the document. For
the rules, refer to [Broken links](../markdown/links.md#links-broken) in the
chapter Links and footnotes. This section describes the messages and the
`--broken-links` flag.

In this example, `first-day.md` has the link `[Git](index.md#git)`, and
`index.md` has no element with the ID `git`:

~~~
$ docbake build -f page -i index.md -o out/handbook.html
first-day.md:8: broken link [Git](index.md#git): anchor '#git' not found in index.md
/home/jane/handbook/first-day.md:NodeRef(cell:43, id:44): unresolved visible link target `index.md#git`
Error: aborting due to 1 visible broken target
~~~

A `broken link` line starts with the file path in the base directory and the
line number. Then it gives the link and the cause. All messages go to `stderr`.

The `--broken-links` flag sets what Docbake does after it prints these lines:

`error`
:  Docbake stops and writes no output file. It creates the output directory if
   the directory does not exist. The exit status is 1. This value is the default
   for `build`, `publish confluence`, and `publish gdoc`.

`warn`
:  Docbake continues and writes the output. This value is the default for
   `serve` and `watch`.

The `check` command has no `--broken-links` flag. It always stops on a broken
link.

Use `warn` when you build one chapter alone. Any Markdown file can be a root
file, but its links to files that are not in this build are broken links:

~~~
$ docbake build -f page -i first-day.md -o out/first-day.html \
    --meta title "First day" --broken-links warn
~~~

Only visible content can stop a command. A broken link in a hidden conditional
block prints its `broken link` line, and the command continues.

:::warning
A link to an ID that does not exist in the same file, for example
`[text](#no-such-id)`, does not stop a command. Docbake prints the `broken link`
line and continues, and `check` passes. Look for `broken link` lines in the
output of `check`.
:::

## Override document parameters {#metadata-overrides}

Three flags change document parameters for one command. The source file does not
change.

`--meta <KEY> <VALUE>`
:  Sets one value. You can give this flag more than once.

`--meta-drop <KEY>`
:  Removes one key. You can give this flag more than once.

`--meta-file <PATH>`
:  Merges the keys of a YAML file into the front matter. You can give this flag
   only once.

The commands `build`, `serve`, `watch`, `check`, `publish confluence`, and
`publish gdoc` accept these flags. For the document parameters, refer to
[Document structure](../document.md#document-parameters).

### Set a value {#cli-meta-set}

~~~
$ docbake build -f pdf -i index.md -o out/handbook.pdf \
    --meta version "1.1" --meta author "John Roe"
~~~

A dot in the key selects a key in a nested mapping, for example
`confluence.space`. If the nested mapping does not exist, Docbake creates it.

The value is always a string. It replaces the old value of the key, and the type
of the old value has no effect. If you give the same key twice, the last value
applies.

If a part of the key is a value that is not a mapping, the command stops:

~~~
$ docbake build -f page -i index.md -o out/handbook.html --meta title.short Handbook
Error: --meta: 'title' is not an object when setting 'title.short'
~~~

### Select variants {#cli-meta-variants}

The `variants` document parameter is a list. Each `--meta variants <NAME>` flag
adds one name to this list. The names from the front matter stay in the list.

~~~
$ docbake build -f page -i index.md -o out/handbook.html \
    --meta variants enterprise --meta variants internal
~~~

To replace the list of the front matter, remove the key first:

~~~
$ docbake build -f page -i index.md -o out/handbook.html \
    --meta-drop variants --meta variants enterprise
~~~

The `if-variant` attribute of a [fenced div](../markdown.md#fenced-divs) uses
this list. Refer to [Conditional
content](../markdown/conditional.md#if-variant).

### Remove a key {#cli-meta-drop}

The `--meta-drop` flag removes a key and all its content. The key accepts dot
notation. A key that does not exist causes no error.

Use this flag to remove a list or a mapping, because `--meta` can set only
strings. For an example with the `confluence.path` list, refer to [Publish the
document](publish.md#publishing-confluence-run) in the chapter Publishing.

### Merge a file {#cli-meta-file}

The `--meta-file` flag reads a YAML file that contains a mapping. Each top-level
key of the file replaces the key with the same name in the front matter. For
example, the file `enterprise.yml` contains these lines:

~~~yaml
title: Enterprise Handbook
variants: ["enterprise"]
~~~

This command builds the handbook with the two values of the file:

~~~
$ docbake build -f page -i index.md -o out/handbook.html --meta-file enterprise.yml
~~~

The merge is not deep. If the file contains the `confluence` key, this key
replaces the full `confluence` mapping of the front matter.

### Order of the changes {#cli-meta-order}

Docbake applies the changes in this order:

1. The front matter of the root file.
2. The file of `--meta-file`.
3. The keys of `--meta-drop`.
4. The values of `--meta`.

The position of the flags on the command line does not change this order. So
`--meta-drop` also removes a key that comes from `--meta-file`.

## Preview a document (`serve`) {#serve}

The `serve` command builds the document, starts a local web server, and opens
the document in the default browser. After each change of a file, Docbake builds
the document again and the browser loads the page again.

~~~
$ docbake serve -f page -i index.md
Serving on http://127.0.0.1:52233
File change detected, rebuilding…
Rebuild complete.
~~~

To stop the server, press `Ctrl+C`.

The command has these properties:

- It accepts only the output formats `page` and `site`.
- The server listens on `127.0.0.1`, so only your computer can connect to it.
- The server selects a free port. To set the port, use the `-p` (`--port`) flag,
  for example `-p 8080`.
- Docbake watches all files in the base directory. If `-t` is a theme directory,
  Docbake also watches this directory.
- The command writes its files to a temporary directory. It writes no files into
  the project.
- The default of `--broken-links` is `warn`, so a broken link does not stop the
  preview.
- If a build fails while the server runs, Docbake prints a line that starts with
  `Rebuild failed:` and continues. The browser shows the last successful build.

For the `site` output format, the browser opens the address `/`, which is the
page `index.html`. This page is the page of the root file. Refer to
[Site](formats.md#formats-site) in the chapter Output formats.

## Build again after each change (`watch`) {#watch}

The `watch` command builds the document and then watches the source files. After
each change of a file, Docbake builds the document again. The command starts no
web server. It accepts the same flags and the same output formats as `build`.

~~~
$ docbake watch -f pdf -i index.md -o ../out/handbook.pdf
Watching for changes. Press Ctrl+C to stop.
File change detected, rebuilding…
Rebuild complete.
~~~

To stop the command, press `Ctrl+C`.

The command watches the same directories as `serve`, and the default of
`--broken-links` is also `warn`. If the first build fails, the command stops
with the exit status 1. If a later build fails, Docbake prints a line that
starts with `Rebuild failed:` and continues. If a diagram does not render in the
first build, Docbake prints a `warning:` line for the diagram and continues.

:::warning
Keep the output path out of the base directory. If the output is in the base
directory, each build changes a watched file. The command then starts a new
build after each build, and does not stop. In the `handbook` project, the `out`
directory is in the base directory, so the example writes to `../out`.
:::

## Validate a document (`check`) {#check}

The `check` command loads the document, validates the links, and renders each
diagram. It writes no output files. Use it before a build, before a commit, and
in continuous integration (CI).

~~~
$ docbake check -f html -i index.md
check passed: 3 anchors, 3 links, 0 diagrams
~~~

The `-f` flag of `check` takes a profile: one of `html`, `pdf`, `docx`,
`confluence`, `markdown`. `html` is the profile of the `page` and `site` output
formats. The profile selects the conditional blocks that are visible. Refer to
[Profiles](../markdown/conditional.md#format-profiles) in the chapter
Conditional content.

If the document is correct, the command prints one line to `stderr` and the exit
status is 0. The line gives the number of elements with an ID (anchors), of
links, and of diagrams in the visible content.

If the visible content has an error, the exit status is 1. The command first
validates the links and stops on a broken link. Refer to [Handle broken
links](#cli-broken-links). Then it renders the diagrams and prints the error
message of each diagram that failed. The message starts with the path of the
file that contains the diagram:

~~~
$ docbake check -f html -i index.md
/home/jane/handbook/first-day.md: ERROR
4
Syntax Error? (Assumed diagram type: sequence)
Error: aborting due to 1 diagram error
~~~

The command renders the diagrams as follows:

- It runs PlantUML, D2, Typst, and Draw.io for the diagrams of these types. If
  one of these tools is not installed, the message is `cannot find binary path`.
- For the `docx` profile, it renders a Mermaid diagram to PNG with the Mermaid
  CLI (`mmdc`), as DOCX output and `publish gdoc` do. If `mmdc` is not
  installed, the message is `DOCX renders Mermaid only with mmdc: cannot find
  binary path`.
- For the other profiles, it renders a Mermaid diagram with `mmdc`. If `mmdc` is
  not installed, it uses the built-in renderer of Docbake.
- For the `html` profile with `--theme-set diagram-variants=both`, it also
  renders the dark copy of each diagram. A diagram gives one error, also when
  the two copies are not correct.
- It does not render a diagram that is in the artifact cache. To render all
  diagrams again, add `--no-cache`.

The command accepts `-b`, `--meta`, `--meta-drop`, and `--meta-file`. The
`variants` document parameter changes the blocks that are visible. Run `check`
once for each profile that you publish.

The command does not validate the templates and the `docx.yaml` file of the
theme. An error in these files stops the build, and `check` passes.

## Format the source files (`fmt`) {#fmt}

The `fmt` command formats one Markdown file, or all `.md` files in a directory
and its subdirectories. The command writes the result into the same files.

~~~
$ docbake fmt .
~~~

The command makes these changes:

- It wraps paragraphs at 80 columns. The 80 columns include the indent and the
  marker of a list item, a block quote, a definition, or a footnote.
- It keeps each hard line break of a paragraph and wraps the text between them.
  It also keeps a line break in a code span, in inline HTML, in a link title,
  and in an attribute value.
- It changes a run of spaces and tabs between the words of a paragraph to one
  space. DOCX output and Google Docs show each space of such a run, so the
  format changes the output of the paragraph in these formats.
- It aligns the columns of pipe tables.
- It removes spaces and tabs at the end of paragraph lines, `#` heading lines,
  and pipe table rows. The spaces of a hard line break stay.
- It changes a line of only spaces and tabs to an empty line. It keeps at most
  one empty line between blocks, and no empty line between the front matter and
  the first block.
- It ends the file with one line break.

The command changes no other text, for example code blocks, HTML blocks, grid
tables, multiline tables, the numbers of list items, and the form of headings. A
file with CRLF line ends keeps them.

The command makes sure that the formatted file is the same document as the
source. When it cannot format a block in this way, the block stays as it is, and
the command writes this line to `stderr`:

~~~text
warning: <file>:<line>: the block is not formatted: <reason>
~~~

`<line>` is the line of the block in the file after the command. The warning
does not change the exit status, also with the `--check` flag.

With the `--check` flag, the command writes no files. It prints a diff to
`stdout` for each file that needs a change, and then the exit status is 1. Use
this mode in CI and in pre-commit hooks. In this example, the file `draft.md` is
not formatted:

~~~
$ docbake fmt --check draft.md
--- a/draft.md
+++ b/draft.md
@@ -1,12 +1,13 @@
 Tools
 =====
 
-Each new team member gets access to the tools of the team on the first day at work.
+Each new team member gets access to the tools of the team on the first day at
+work.
 
-| Tool | Purpose |
-|---|---|
-| Git | Source control |
-| Docbake | Documentation |
+| Tool    | Purpose        |
+| ------- | -------------- |
+| Git     | Source control |
+| Docbake | Documentation  |
 
 1. Ask your mentor
 1. Open the tools page
Error: fmt --check failed: 1 file(s) need formatting
~~~

Format the file. Then the exit status of `fmt --check` is 0:

~~~
$ docbake fmt draft.md
formatted draft.md
fmt: 1 file(s) formatted
$ docbake fmt --check draft.md
fmt --check: all files are properly formatted
~~~

## Read a document parameter (`meta`) {#meta}

The `meta` command prints one value from the front matter of the root file to
`stdout`. Use it in scripts.

~~~
$ docbake meta -i index.md title
Team Handbook
$ docbake meta -i index.md version
1.0
~~~

A dot in the key selects a key in a nested mapping, for example
`confluence.server`. The command prints a string, a number, or a boolean value
as text. It prints a list or a mapping as one line of JSON (JavaScript Object
Notation).

The exit status shows if the file has front matter:

- 0 -- the file has front matter. If the key exists and its value is not null,
  the command prints the value. If not, the command prints nothing.
- 1 -- the file has no front matter, the front matter is empty or is not a
  mapping, or Docbake cannot read the file. The message goes to `stderr`.

This example puts the document version into the name of the PDF file:

~~~
$ VERSION=$(docbake meta -i index.md version)
$ docbake build -f pdf -i index.md -o "out/handbook-$VERSION.pdf"
~~~

The `meta` command reads only the file. It does not accept the flags `--meta`,
`--meta-drop`, and `--meta-file`.

## Artifact cache {#cache}

Docbake keeps each rendered diagram (PlantUML, Mermaid, D2, Draw.io, Typst) in
the artifact cache. A later build takes the diagram from the cache and does not
run the diagram tool again. In a test with four diagrams, `check` took 4.1
seconds with an empty cache and 0.01 seconds with a full cache.

The default cache directory depends on the operating system:

- Linux: `$XDG_CACHE_HOME/docbake`, or `~/.cache/docbake` if the variable is not
  set
- macOS: `~/Library/Caches/docbake`
- Windows: `%LOCALAPPDATA%\docbake`

Two global flags control the cache:

`--cache <CACHE>`
:  Uses another directory. Docbake creates the directory when it stores the
   first diagram.

`--no-cache`
:  Disables the cache. Docbake renders each diagram again. If you give the two
   flags together, `--no-cache` applies.

~~~
$ docbake --cache .cache/docbake build -f page -i index.md -o out/handbook.html
$ docbake --no-cache check -f html -i index.md
~~~

The key of a cache entry is the diagram source with the diagram theme applied.
So a change of the diagram source gives a new entry. A change of a theme
parameter gives a new entry only for the diagram types whose theme file uses
this parameter. In the built-in theme, these are PlantUML and Mermaid. With
`--theme-set diagram-variants=both`, the dark copy of a diagram has its own
entry.

HTML, PDF, and Confluence output use the same entries for PlantUML and D2
diagrams, so Docbake renders each of these diagrams one time for the three
formats. HTML and Confluence output also use the same entries for Typst
diagrams. DOCX output uses PNG images and has its own entries. HTML output also
has its own entries for Draw.io diagrams. All formats of the command `check` use
the shared entries for PlantUML, D2, and Typst diagrams. The command
`check -f html` also uses the Draw.io entries of HTML output, so an HTML build
after this check does not render these diagrams again. With `--theme-set
mermaid=svg`, the same applies to Mermaid diagrams that `mmdc` renders. Docbake
does not keep the result of its built-in Mermaid renderer for HTML output and
for `check -f html`. Each new command thus starts `mmdc` again for a diagram
that `mmdc` cannot render. A running `serve` command starts `mmdc` one time for
such a diagram. After you install or repair `mmdc`, start the `serve` command
again.

The key does not include the version of the diagram tool, and Docbake does not
remove cache entries. To clear the cache, delete the directory. Clear the cache
or use `--no-cache` after you install another version of a diagram tool.

## Related topics {#command-line-related}

- [Command reference](reference.md) -- all flags, the exit status, the output
  streams, and the environment variables.
- [Output formats](formats.md) -- the content of the output for each output
  format.
- [Publishing](publish.md) -- the `publish` and `auth` commands.
- [GitHub Action](github-action.md) -- `check` and `build` in a workflow.
- [Themes](themes.md) -- the `-t` and `--theme-set` flags.
