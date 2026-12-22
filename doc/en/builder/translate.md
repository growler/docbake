# Translation {#translation}

The `translate` command keeps a translated copy of a document in sync with its
source. The command reads the include graph of the source document. For each
source file, it finds the target file. If the target file is missing, or if the
source file changed after the last translation, the command runs a translator.
Then Docbake checks the result and records the hash of the source file in the
target file.

The translator is one of these:

- An OpenAI-compatible chat completions API. Docbake runs the tool loop with the
  model.
- A command-line agent, for example Claude Code. The agent runs in the base
  directory and edits the target file.

The translator configuration is in a file outside the document. The document has
only a reference to the glossary.

Docbake processes the files one at a time, in include order. It does not make
git commits. You examine the changes with `git diff`.

The examples use a project in the directory `/home/jane/project`. The source
files are in `docs/en`, and the translated files go to `docs/ru`. Run the
commands in the project directory.

In this chapter:

- [Translate a document](#translate-procedure) -- the procedure
- [Command](#translate-command) -- the arguments, the flags, and the exit status
- [File mapping](#translate-file-mapping) -- the target path and the state of
  each file
- [Front matter of target files](#translate-front-matter)
- [Change detection](#translate-change-detection) -- the hash and the baseline
- [Glossary](#translate-glossary) -- the terms of the translation
- [Translator configuration](#translate-config)
- [Translation task](#translate-task) -- the text that the translator gets
- [API translator](#translate-api) and [Agent translator](#translate-agent)
- [Checks](#translate-checks) of each translated file
- [Repair and failure](#translate-repair)
- [Output of a run](#translate-output)
- [Check mode](#translate-check-mode) -- the list of files that need translation

## Translate a document {#translate-procedure}

1. Write the translator configuration file. Refer to [Translator
   configuration](#translate-config).

2. Optional: write a glossary, and add the `glossary` key to the front matter of
   the source index. Refer to [Glossary](#translate-glossary).

3. Run the command:

   ~~~
   $ docbake translate -b docs --lang ru-RU docs/en/index.md docs/ru
   ~~~

4. Read the output. Refer to [Output of a run](#translate-output). Examine the
   changes with `git diff`.

5. Build the target document:

   ~~~
   $ docbake build -f page -b docs -i docs/ru/index.md -o out/ru.html
   ~~~

6. After a change of the source files, do step 3 again. Docbake translates only
   the files that are missing or stale.

Use a base directory that contains the source directory and the target
directory. Then a path that starts with `/` has the same meaning in the source
document and in the target document. The link check after the run needs this
base directory. An agent that edits only the files in its working directory also
needs it.

## Command {#translate-command}

~~~text
Usage: docbake translate [OPTIONS] --lang <TAG> <SOURCE-INDEX> <TARGET-DIR>
~~~

Arguments:

`<SOURCE-INDEX>`
:  The root Markdown file of the source document.

`<TARGET-DIR>`
:  The directory for the translated files. Docbake creates it if it does not
   exist. Docbake creates it before it checks the target paths. If the run then
   stops with an error, the directory stays. With `--check` or `--touch`,
   Docbake does not create it.

Flags:

`--lang <TAG>`
:  Necessary. The target language as a BCP 47 tag, for example `ru-RU`. A tag
   that is not valid is an error of the command line:

   ~~~
   $ docbake translate --lang ru_RU docs/en/index.md docs/ru
   error: invalid value 'ru_RU' for '--lang <TAG>': invalid language tag 'ru_RU'

   For more information, try '--help'.
   ~~~

`-b <DIR>`, `--base <DIR>`
:  The base directory, as for `build`. Docbake uses it for paths that start with
   `/`. The default is the directory of `<SOURCE-INDEX>`. The tools of the API
   translator read and search only the files in this directory. An agent runs in
   this directory. Refer to [Base directory](../document.md#base-dir).

`--translator <NAME>`
:  The name of a translator in the configuration file. The default is the value
   of the `default` key of the configuration file.

`--translator-config <FILE>`
:  The configuration file. For the default path, refer to [Translator
   configuration](#translate-config).

`--file <PATH>`
:  Process only this source file. You can give this flag more than once. The
   path is relative to the current directory. If the path is not a source file
   of the document, Docbake stops with an error before it translates a file.
   Docbake also stops when the file has no target path.

`--force`
:  Translate the selected files also when they are current. Also translate the
   unmanaged files and add the `source` field to them.

`--full`
:  Translate from the current source text with no diff. The translator gets the
   current translation only as a reference for terminology.

`--check`
:  Do not translate. List each file with its state. Refer to [Check
   mode](#translate-check-mode).

`--touch`
:  Do not translate. Write the current hash of the source file into each stale
   target file. You cannot use this flag with `--check`, `--force`, or `--full`.
   Refer to [Accept a translation without a new translation](#translate-touch).

The command also accepts the [global flags](cli.md#cli-global-flags).

Exit status:

`0`
:  No file failed.

`1`
:  At least one file failed, or the run stopped with an error. With `--check`:
   at least one file is missing or stale. With `--touch`: at least one file is
   missing or unmanaged, or the run stopped with an error.

`2`
:  The command line is not valid.

Link errors, a link check that did not run, warnings, and orphan files do not
change the exit status.

## File mapping {#translate-file-mapping}

Docbake reads the include graph of `<SOURCE-INDEX>`. It reads all include
blocks, also the blocks with an `if-format` or `if-variant` attribute. Each
Markdown file of the graph is a source file. If the document includes a file
more than one time, Docbake processes the file one time, at its first include.

The target path of a source file is its path relative to the directory of
`<SOURCE-INDEX>`, added to `<TARGET-DIR>`:

~~~text
docs/en/index.md            -> docs/ru/index.md
docs/en/markdown/tables.md  -> docs/ru/markdown/tables.md
~~~

Rules:

- An include target must be in the base directory. An include target outside the
  base directory stops the command with an error.
- A source file in the base directory and outside the directory of
  `<SOURCE-INDEX>` has no target path. Examples are `../common.md`, and
  `/shared/legal.md` when `/shared` is in the base directory. Docbake shows a
  warning and does not translate the file. With `--touch`, Docbake ignores the
  file and shows no warning. The target files include the same file.
- Docbake uses the resolved path of each source file. A symbolic link in the
  source directory to a file outside this directory has no target path. A
  symbolic link to a file in the source directory gets the target path of the
  file that it points to. Docbake does not make the link in the target
  directory, so the target index includes a name that does not exist. Make the
  same link in the target directory.
- If the resolved target path of a source file is a source file of the document,
  Docbake stops with an error before it writes a file. An example is a
  `<TARGET-DIR>` that is the directory of `<SOURCE-INDEX>`. The check also finds
  a source file through a symbolic link or through a different letter case.
- Docbake does not copy images or other files that are not Markdown.
- The include paths in the target files are the same as in the source files. The
  target index includes the target files.
- Docbake does not change links. The files that a relative link or image of a
  source file names must exist for the target file before the run. This rule
  applies to all files that are not Markdown files, for example
  `../assets/cat.svg`. Copy these files to the same relative position, or use
  paths that start with `/`. Refer to [Linked file
  check](#translate-linked-files).

Each source file has one of these states:

`missing`
:  The target file does not exist. Docbake creates it.

`stale`
:  The target file has a `source` field, and the hash in it is different from
   the hash of the source file. Docbake updates the target file.

`current`
:  The two hashes are equal. Docbake skips the file. With `--force`, Docbake
   translates it.

`unmanaged`
:  The target file exists and has no `source` field. Docbake skips it and shows
   a warning. With `--force`, Docbake translates the file and adds the `source`
   field.

Docbake reads the target file of each selected file before it translates a file,
also in check mode. Docbake stops with an error in these conditions:

- Docbake cannot read a target file. For example, the target path is a
  directory, or the text is not valid UTF-8.
- The front matter or the `source` field of a target file is not valid.

A target path must be a regular file or must not exist. Do not put a special
file, for example a FIFO, at a target path: the read can block.

An orphan file is a Markdown file in `<TARGET-DIR>` that has a `source` field
and is not the target of a source file. The cause is a source file that you
removed or renamed. After the files of a run, Docbake writes one line `orphan:
<path>` for each orphan file. The path is relative to the base directory.
Docbake does not delete orphan files. The search for orphan files does not
follow symbolic links. An `orphan:` line is not a warning.

## Front matter of target files {#translate-front-matter}

Docbake adds two fields to the front matter of each target file:

~~~yaml
lang: ru-RU
source: ../../en/markdown/tables.md 9d5a4e0f1c2b3a4d5e6f708192a3b4c5d6e7f809
~~~

`lang`
:  The value of `--lang`. In the target index, this field sets the language of
   the target document. Refer to [Language](../document.md#document-lang).

`source`
:  The path of the source file, relative to the directory of the target file,
   then one space, then the hash of the source file at the last translation.
   Docbake splits the value at the last space, so the path can contain spaces.

Docbake writes `lang` and `source`. The translator translates only the values of
`title`, `subtitle`, and `abstract`. For the other keys, these rules apply:

- When Docbake creates a target file, it copies all other keys from the source
  file, except `confluence`, `google-docs`, and `glossary`. The publishing
  targets are different for each language. The `glossary` path is relative to
  the source index.
- When Docbake updates a target file, it keeps the values of all other keys in
  the target file. Thus a later change of such a key in the source file, for
  example `version`, does not go to the target file. Make this change in the
  target file.

The translator can edit the full target file, the front matter included. After
the translator stops, Docbake makes the front matter again with the rules above.
It takes a translated value only when the source file has the key and the value
in the translator output is a string. If the front matter of the translator
output is not valid YAML or is not a mapping, Docbake takes no value from it,
and the checks give an error at line 1.

Docbake writes the front matter of a target file again at each update. It does
not keep comments in the front matter.

The front matter of a source file must start and end with a line that is exactly
`---`. The build also accepts other lines, for example `----`. These rules
apply:

- If the front matter of the root file has other lines, Docbake stops before the
  first file. This check does not run in check mode or with `--touch`.
- If Docbake translates another source file, and the front matter of that file
  has other lines or is not valid YAML, the file fails. The run continues.
- A source file can have front matter with other lines that is also not a valid
  YAML mapping. Then Docbake stops with an error before the first file. This
  check also runs in check mode.

In a translation run, the target file gets the new hash only after the
translation passes the checks. With `--touch`, Docbake writes the new hash with
no translation and no checks. For the value of `source` during a run, refer to
[Repair and failure](#translate-repair).

## Change detection {#translate-change-detection}

The hash is the git blob ID of the source file: the SHA-1 of `blob
<length>\0<content>`, as 40 hexadecimal digits. Docbake calculates it from the
bytes of the file. It does not run git for this.

The source text of the last translation is the baseline. To get the baseline,
Docbake runs `git cat-file blob -- <hash>` in the directory of the source file.
Docbake selects one of these modes for each file:

`create`
:  The target file does not exist.

`update`
:  The hash in the target file is different from the hash of the source file,
   the git repository has the baseline, and `--full` is not set. The translator
   gets a unified diff from the baseline to the current source text.

`full update`
:  All other cases, for example `--full`, no baseline, a current file with
   `--force`, or an unmanaged file with `--force`. The translator gets the
   current source text and the current translation, with no diff.

There is no baseline in these conditions. The `translate:` line of the file
shows the reason:

- `git not found` -- git is not on `PATH`.
- `not in a git repository` -- the directory of the source file is not in a git
  repository.
- `the git repository does not contain blob <hash>` -- `git cat-file` exits with
  a status other than 0, for any cause.
- `the git repository uses the <format> object format` -- the repository uses an
  object format other than SHA-1.

These git errors fail the file: a git program that cannot start, and a
repository that `git rev-parse` cannot open. A baseline that is not valid UTF-8
also fails the file.

After a translation passes the checks, Docbake runs `git hash-object -w
--no-filters -- <source>` in the directory of the source file. This step writes
the source text to the git repository as a blob. The next run then has the
baseline, also when the source file is not committed. If this step fails,
Docbake shows a warning and writes the target file.

Git removes a blob that no commit uses after the time of `gc.pruneExpire`. The
default is two weeks. After that time, the next run has no baseline and makes a
full update. Commit the source files to keep the baselines.

### Accept a translation without a new translation {#translate-touch}

Some changes of a source file need no new translation, for example the
correction of a typing error. After such a change, the target file is stale. Use
`--touch` to make the target file current with no translation:

~~~
$ docbake translate -b docs --lang ru-RU --touch --file docs/en/index.md \
    docs/en/index.md docs/ru
touch: en/index.md -> ru/index.md
~~~

Docbake replaces the hash in the `source` field of each selected stale target
file. All other bytes of the file stay the same. Docbake does not change current
files. It does not run the translator or the checks, and it does not read the
translator configuration.

Without `--file`, Docbake selects all source files. Then all stale target files
become current, also the files with source changes that you did not translate.
Use `--file` to select only the files that need no new translation.

After an interrupt of an agent run, a target file can contain text that Docbake
did not check. Such a file can be stale, and `--touch` makes it current. Then
the next run does not translate it. Examine such files before you use `--touch`.
Refer to [Repair and failure](#translate-repair).

Docbake examines all selected target files before it changes a file. It writes
an `error:` line for each file that has one of these conditions:

- The target file is missing or unmanaged.
- Docbake cannot read the target file, or its front matter or `source` field is
  not valid.
- The target path of a stale file is a symbolic link.
- The hash in the `source` field of a stale file contains YAML escapes.

If there is such a line, Docbake stops with exit status 1 and changes no file.

As after a translation, Docbake writes the source text to the git repository as
a blob. The next run then has the baseline. If this step fails, Docbake shows a
warning and writes the target file.

## Glossary {#translate-glossary}

The front matter of the source index can name a glossary file:

~~~yaml
glossary: glossary.md
~~~

The path is relative to the source index. A path that starts with `/` is
relative to the base directory. The file must be in the base directory. One
glossary file contains all target languages.

Docbake reads the glossary only when a selected file needs translation. An error
in the `glossary` key or in the glossary file stops the run before the first
file.

A run with `--check` does not read the glossary and does not report a glossary
error.

The glossary is a Markdown file with a strict structure:

~~~text
Use formal address. Keep product names in English.

:ru-RU
:   Use the quotation marks « » and the dash « — ». Write each heading as a noun
    phrase.

        «Публикация документа»

    Use «хост» for a computer.

:es-ES
:   Use the Spanish of Spain.

# include directive | include directives

The `:::include` block that inserts another file.

:ru-RU

    директива включения
    директивы включения
    !инклюд

# Docbake

The product name.

:*

    Docbake
~~~

The [`fmt` command](cli.md#fmt) formats each file with the extension `md`. Give
the glossary file this extension, so that `fmt` formats it.

Parts of the file:

Preamble
:  The blocks before the first language block of the preamble and before the
   first entry heading. The preamble contains instructions for all target
   languages. The translator gets the preamble in each task, with its Markdown
   markup. The preamble is optional.

Language block of the preamble
:  An item of a [definition list](../markdown/lists.md#definition-lists). The
   first line of the item is a block header: `:` and a language tag, or `:*` for
   all target languages. The definition contains the instructions for this
   language. It can have more than one block. Write the definition marker as `:`
   and three spaces, as in the example. Then a code block in the definition has
   an indent of eight spaces: four spaces for the definition and four spaces for
   the code block. The translator gets the definition of the selected block in
   each task, after the preamble.

Entry heading
:  A level 1 heading starts an entry. The heading text is the source term. More
   forms of the source term follow, each after ` | `. The heading is plain text:
   Docbake does not read Markdown markup in it.

Note
:  The blocks between the entry heading and the first language block of the
   entry. The note gives the context of the term to the translator, with its
   Markdown markup. The note is optional.

Language block of an entry
:  A block header in a paragraph of one line, then an empty line, then an
   [indented code block](../markdown/code.md#code-indented). The block header is
   `:` and a language tag, or `:*` for all target languages. Each line of the
   code block has an indent of four spaces. The lines are plain text.

The lines of a language block of an entry:

- The first line is the preferred translation.
- Each further line is an allowed form, for example an inflected form.
- A line that starts with `!` is a forbidden translation.

An entry is a do-not-translate entry when the preferred form or an allowed form
of its `*` block is equal to a source form of the heading. In the example, the
entry `Docbake` is a do-not-translate entry.

Two entries can have the same source term. Use this for a term with more than
one meaning. Write a note in each entry.

### Language selection {#translate-glossary-lang}

Docbake looks for a block in this order: the full target tag, then the tag
without its last subtag at each step, then `*`. It uses the first block that it
finds. For `ru-RU`, the order is `:ru-RU`, `:ru`, `:*`. For `zh-Hant-TW`, the
order is `:zh-Hant-TW`, `:zh-Hant`, `:zh`, `:*`. The comparison ignores letter
case.

Docbake uses one block and does not merge blocks. The same rule selects the
language block of the preamble. If an entry has no block for the target
language, the entry does not apply to this language.

### Markdown rules of the glossary {#translate-glossary-markdown}

These rules apply:

- Docbake reads the glossary with the Markdown parser of the documents and
  examines only the top-level blocks. A heading or a block header in a code
  block, a list item, a block quote, or a fenced div is text of that block.
- Docbake reads a heading in the `#` form and a heading with a line of `=` or
  `-` characters below the text. A text line with a `---` line directly below it
  is a level 2 heading, and thus an error. An empty line before the `---` line
  prevents this.
- The source term does not include a closing sequence of `#` characters of a
  heading in the `#` form. It also does not include a `{...}` block that the
  Markdown parser reads as an attribute block of the heading. Thus `# printf
  {args}` gives the source term `printf`. A backslash before the `{` keeps the
  `{...}` text and the backslash in the source term: `# x \{args}` gives the
  source term `x \{args}`. Docbake does not resolve backslash escapes (refer to
  [Term matching](#translate-term-matching)). Thus this term matches only text
  that has the same backslash.
- The glossary can start with [front
  matter](../document.md#document-front-matter). Docbake does not use its keys.
  The front matter must be a YAML mapping. A first line that has only `-`
  characters starts the front matter. When no closing line follows, the front
  matter holds the full file. Then the glossary has no entry, or the run stops
  with the front matter error.
- A line of a top-level paragraph that starts with `:` is a block header. The
  `fmt` command wraps the lines of a paragraph. It can move a word that starts
  with `:` and has more characters, for example `:::include`, to the start of a
  line. The next `translate` run then stops with the error `a block header must
  be a paragraph of one line`. Write such a word as inline code.
- A fenced div, a fenced code block, or an HTML comment with no end in the
  preamble text holds the rest of the file. Then the rest of the file is
  preamble text: the glossary has no entry, and Docbake gives no error.
- Docbake ignores a byte order mark at the start of the file.

### Glossary errors {#translate-glossary-errors}

Docbake rejects the glossary with an error that gives the file and the line in
these conditions:

- The front matter is not a YAML mapping. This error gives only the file.
- A heading has a level other than 1.
- The source term is empty, or a form is empty.
- A form of the heading starts or ends with `|`.
- A language block has a tag that is not a valid BCP 47 tag and is not `*`.
- An entry or the preamble has two blocks with the same tag. Tags that are
  different only in letter case are the same tag.
- A top-level paragraph of more than one line has a line that starts with `:`.
  Refer to [Markdown rules of the glossary](#translate-glossary-markdown).
- A fenced code block comes directly after a block header of an entry. The
  message is `language block '<tag>' must be an indented code block`.
- No code block comes directly after a block header of an entry. The message is
  `language block '<tag>' has no lines`. A diagram code block after a block
  header also gives this message. A diagram code block is a fenced code block
  with the language `mermaid`, `plantuml`, `typst`, or `d2`, and without the
  class `.as-code`.
- A line of a language block of an entry has an indent of more than four spaces.
- A language block of an entry has an empty line between two lines.
- The first line of a language block of an entry starts with `!`.
- A forbidden form is empty, for example a line with only `!`.
- A definition list of the preamble has a block header and also a definition
  list term that is not a block header.
- A block header of the preamble has no definition of its own, or it has more
  than one definition.
- The definition of a block header of the preamble is empty.
- The preamble has a block header in a paragraph.
- An entry has a block header in a definition list.
- Text follows a language block in the same entry or in the preamble.
- An entry has no language block.

### Term matching {#translate-term-matching}

Docbake finds a term in the text with these rules:

- A match has no word character directly before it and directly after it. A word
  character is a Unicode letter, mark, or decimal digit, or a connector
  character such as `_`. Thus `.NET` does not match in `ASP.NET`, and `term`
  matches in `long-term`.
- In text with no spaces between words, for example Chinese, Japanese, or Thai,
  a term matches only between characters that are not word characters.
- If the form contains an uppercase letter, the match is case-sensitive.
  Otherwise, the match ignores letter case.
- Each sequence of whitespace characters in a form matches one or more
  whitespace characters in the text. Line breaks and no-break spaces are
  whitespace characters.

Docbake searches the text of each block separately, for example a paragraph, a
heading, a paragraph of a list item, a table cell, or a definition term. A term
does not match across two blocks. Inline code, an inline HTML tag, and an
autolink divide the text of a block. A term does not match across them. Docbake
searches the link text and the alternative text of images.

Docbake does not search these parts:

- Code blocks, diagram code blocks included, and HTML blocks.
- Inline code, autolinks, link targets, and the titles of links and images.
- The caption prefixes `Table:`, `Figure:`, and `Listing:` at the start of a
  paragraph, and the same words with a lowercase first letter. Also the
  attribute block at the end of such a paragraph.
- The front matter keys other than `title`, `subtitle`, and `abstract`.

Docbake searches the text as it is in the file. It does not resolve backslash
escapes (`C\#`) or character references (`&nbsp;`). The same rules apply to the
source forms and to the target forms.

## Translator configuration {#translate-config}

The default configuration file is `translate.yaml` in the `docbake` directory of
the user configuration directory:

Linux
:  `$XDG_CONFIG_HOME/docbake/translate.yaml`. If the variable is not set or is
   not an absolute path, the path is `~/.config/docbake/translate.yaml`.

macOS
:  `~/Library/Application Support/docbake/translate.yaml`

Windows
:  `%APPDATA%\docbake\translate.yaml`

The `--translator-config` flag selects a different file.

Docbake reads the configuration file only when at least one selected file needs
translation. It reads the file one time, before the first file. A run with
nothing to translate needs no configuration file. A configuration error stops
the run before the first file.

The file is YAML:

~~~yaml
default: claude

translators:
  gpt:
    type: api
    endpoint: https://api.openai.com/v1
    model: gpt-5
    api-key: $(gpg --quiet --decrypt ~/.secrets/openai.gpg)
    max-turns: 60
    timeout: 300
    headers:
      X-Project: $DOCBAKE_PROJECT

  local:
    type: api
    endpoint: http://localhost:11434/v1
    model: qwen3:32b
    api-key: $OLLAMA_KEY
    temperature: 0.2

  claude:
    type: agent
    command: [claude, -p, "{prompt}", --permission-mode, acceptEdits]
    timeout: 1800
~~~

`default`
:  The name of the translator that Docbake uses when you do not give
   `--translator`.

`translators`
:  One entry for each translator. The `type` field is `api` or `agent`.

The file must be valid YAML as a whole. A syntax error or a duplicate key at any
level is an error, also in a translator that is not selected. Docbake examines
only the top level of the file and the fields of the selected translator:

- `default` and each translator name are YAML strings. A name that YAML reads as
  a number, a boolean, or null needs quotes.
- Each key of the selected translator is a string.
- An unknown key at the top level or in the selected translator is an error.
- The types are strict. Docbake does not change a number or a boolean to a
  string. Put quotes around a numeric item of `command`, and around a numeric
  name or value of `headers`, for example `"2"`.

### Fields of an API translator {#translate-config-api}

`endpoint`
:  The base URL. Docbake removes each `/` at the end and sends the requests to
   `<endpoint>/chat/completions`. Docbake does not follow redirects: a 3xx
   status is an error that tells you to set `endpoint` to the final URL.

`model`
:  The model name.

`api-key`
:  Optional. Docbake sends it as `Authorization: Bearer <api-key>`. If the value
   is empty, Docbake sends no `Authorization` header.

`temperature`
:  Optional. Absent or `null`: Docbake sends no temperature, and the server uses
   its default. Some models accept only their default temperature. For such a
   model, remove the `temperature` field.

`reasoning-effort`
:  Optional. A string that Docbake sends as `reasoning_effort` with no change,
   for example `none`, `low`, or `high`. The server examines the value. Absent
   or `null`: Docbake sends no reasoning effort, and the server uses its
   default. Some models do not accept function tools on `/chat/completions` with
   their default reasoning effort. The server then sends HTTP 400. For such a
   model, set `reasoning-effort: none`.

`max-turns`
:  The maximum number of model responses for one file, the repair round
   included. The default is 60. Each [link repair](#translate-link-repair) of a
   file has a separate count.

`timeout`
:  The time limit for one HTTP request, in seconds. The value is 1 or more. The
   default is 300. A very large value gives no time limit.

`headers`
:  Optional. More HTTP headers. A `headers` key `Authorization` together with
   `api-key` sends two `Authorization` headers.

### Fields of an agent translator {#translate-config-agent}

`command`
:  The program and its arguments, as a list of strings. The list must not be
   empty. Docbake runs the program with no shell. The working directory is the
   base directory. For the search of the program, refer to [Agent
   translator](#translate-agent).

`timeout`
:  The time limit for one run, in seconds. The value is 1 or more. The default
   is 1800. A very large value gives no time limit. The value `0` is an error.

The `command` items can contain these placeholders:

`{prompt}`
:  The full task text.

`{prompt-file}`
:  The path of a temporary file that contains the task text.

`{target}`
:  The path of the target file, as the task gives it. It can start with `..`.
   Refer to [Translation task](#translate-task).

`{base}`
:  The absolute path of the base directory.

Docbake replaces the placeholders in each item of `command`, the program
included, in one pass. It does not examine the inserted text again. Text in
braces that is not a placeholder stays as it is. There is no escape form.

The flags in the `claude` example (`-p`, `--permission-mode`) are flags of the
agent program. For the flags of an agent, refer to the documentation of the
agent.

### Value substitution {#translate-substitution}

Docbake replaces these forms in some string values of the configuration file:

`$NAME`
:  The value of the environment variable `NAME`. `NAME` starts with an ASCII
   letter or `_`, and contains ASCII letters, ASCII digits, and `_`. If the
   variable is not set, or if its value is not valid Unicode, Docbake stops with
   an error.

`$(COMMAND)`
:  The standard output of `COMMAND`, with all line breaks at the end removed.
   Docbake runs `sh -c COMMAND`. On Windows, Docbake runs `cmd /D /S /C
   "COMMAND"`. The command runs in the current directory of Docbake. It ends at
   the `)` that balances the first `(`. Docbake does not read quotes in the
   command. The command uses the terminal of Docbake for standard input and
   standard error, so `gpg` can ask for a passphrase. If the command exits with
   a status other than 0, or if its output is not valid Unicode, Docbake stops
   with an error.

`$$`
:  A literal `$`.

A `$` that does not start one of these forms is an error. A `$(` with no
balancing `)` is an error. Thus, in a `sh -c` item of `command`, write `$$1` for
the shell variable `$1`:

~~~yaml
command: [sh, -c, 'my-agent --task-file "$$1"', sh, "{prompt-file}"]
~~~

On Windows, a `$(COMMAND)` with a line break is not supported: it is an error.

The exit status of a pipeline is the status of its last command. If `gpg` fails
in `$(gpg --quiet --decrypt key.gpg | tr -d '\n')`, the status of `tr` is 0, and
the value is empty. An empty value is valid. For an empty `api-key`, Docbake
sends no `Authorization` header.

Docbake does the substitution only for the selected translator, one time for
each run, before the first file. The substitution applies to these fields, in
this order: `endpoint`, `model`, `api-key`, the values of `headers` in the byte
order of the header names, and the items of `command`. It does not apply to
`type`, `temperature`, `reasoning-effort`, `max-turns`, `timeout`, and the keys
of `headers`. Docbake runs each `$(COMMAND)` one time for each occurrence. The
first error stops the substitution, so no later command starts. Docbake does not
examine a substituted value again for `$` forms. Docbake replaces the
placeholders of `command` after the substitution, so it also replaces a
placeholder in a substituted value.

Docbake does not write the substituted values to error messages. An error
message gives the configuration file, the translator, the field, and the name of
a variable. It does not give the text of a command or a value. A message about a
value of the wrong type can quote the literal text of the file:

~~~
Error: translate.yaml: translator 'number': invalid type: integer `2`, expected a string
~~~

Thus, write each secret as a `$NAME` or `$(COMMAND)` form.

## Translation task {#translate-task}

For each file to translate, Docbake makes a task. The task contains these parts,
in this order:

1. The rules. The rules tell the translator to translate from the source
   language to `--lang` and to keep the Markdown structure that the checks
   compare. Inline code, link targets, image targets, and the caption prefixes
   `Table:`, `Figure:`, and `Listing:` stay unchanged. Code blocks stay
   unchanged, except the text labels of a diagram code block and the text of a
   `markdown` code block. In the front matter, the translator translates only
   `title`, `subtitle`, and `abstract`. It edits only the target file. The title
   of a [link by title](../markdown/links.md#links-by-title) is the translated
   text of the heading.
2. The glossary preamble and its language block for the target language.
3. The glossary entries that match the source file, for the target language,
   with their notes.
4. The paths of the source file and the target file.
5. The mode: create, update, or full update.
6. For an update: the unified diff from the baseline to the current source text,
   and the instruction to change only the target text that matches the changed
   source text.
7. The current source text.
8. The current target text, if the file exists.

In a full update, the task tells the translator to translate the full source
again and to use the current target text only as a reference for terminology.

The paths in the task are relative to the base directory, with `/`. When
`<TARGET-DIR>` is outside the base directory, the target path starts with `..`.

The source language is the `lang` field of `<SOURCE-INDEX>`. If the field is
absent or null, the source language is `en`. A tag that is not valid stops the
run with an error. Docbake does not compare the source language with `--lang`.

A diagram code block is a fenced code block with the language `mermaid`,
`plantuml`, `typst`, or `d2`, and without the class `.as-code`. The translator
can translate the text labels in a diagram code block. A code block with the
class `.as-code` is an ordinary code block, and the translator does not change
it. Refer to [Diagrams](../markdown/diagrams.md) and to [Diagram source as
code](../markdown/code.md#code-as-code).

A code block with the language `markdown` is an example of Markdown text. The
translator translates the text in it and keeps the language, the Markdown
syntax, the `{#id}` anchors, the inline code, the link targets, the image
targets, and the caption prefixes. The structure check compares only the
language of such a code block. Use the language `markdown` for an example that
shows text to translate. Use another language, for example `text`, for an
example that must stay unchanged.

The caption prefixes `Table:`, `Figure:`, and `Listing:` stay in English. A
translated prefix makes the caption an ordinary paragraph, and the checks give
an error. The built document shows the caption words in the language of `lang`
when the output format supports it. Refer to
[Language](../document.md#document-lang).

## API translator {#translate-api}

Docbake sends a system message and a user message. The system message contains
the rules and the instruction to change the target text only with the tools. The
user message contains the other parts of the task. Docbake sends the tool
definitions with `tool_choice: auto`. It sends `temperature` and
`reasoning_effort` only when the configuration has them.

Docbake runs all tool calls of a response in order. A tool call that fails gives
an error result to the model, and the loop continues. The loop ends when a
response has a call of `finish`, or has no tool calls. If the loop reaches
`max-turns`, the file fails.

Docbake keeps the target text in memory during the loop and the repair round. It
writes the target file only after the checks.

Docbake does not retry a request. These conditions fail the file:

- A request fails.
- The server sends a status other than 2xx.
- The response is not JSON, or has no message object in `choices[0]`.

The next run translates only the files that are missing or stale, so it
translates a failed missing or stale file again. For a file that failed in a
`--force` run, use `--force` again.

The error of a request shows the HTTP status and at most 500 characters of text
from the server, or the text of the network error. In this text, Docbake
replaces the API key and each value of a `$NAME` or `$(COMMAND)` form with
`***`. A secret that the server changes before it sends it back is not replaced.
The text can show literal text of the configuration file, for example the host
or the model. Thus, a secret belongs in a `$` form.

Docbake sends the requests through the proxy of the first variable with a valid
URL, in this order: `ALL_PROXY`, `all_proxy`, `HTTPS_PROXY`, `https_proxy`,
`HTTP_PROXY`, `http_proxy`. This order applies also to an endpoint with
`http://`. Docbake supports only HTTP proxies. If the selected variable has a
SOCKS proxy URL, Docbake connects directly to the endpoint. `NO_PROXY` lists the
hosts that do not use the proxy. For a local endpoint, put its host in
`NO_PROXY`.

### Tools of the API translator {#translate-api-tools}

`read_file(path)`
:  Returns the text of a file in the base directory. A path that is not a
   regular file, a file larger than 256 KiB, and text that is not UTF-8 give an
   error result.

`search_files(pattern, path?)`
:  Searches with a regular expression in the files with the extension `md`, in
   any letter case, below the base directory or below `path`. If `path` is a
   file, Docbake searches it with any extension. The pattern uses the syntax of
   the Rust `regex` crate and is case-sensitive. Start the pattern with `(?i)`
   to ignore letter case. The result has at most 200 lines `path:line:text`, in
   path order, then one note line if there are more matches. Docbake cuts the
   text of a line after 500 characters.

`glossary_lookup(query)`
:  Returns each glossary entry with a source form that contains `query` and a
   language block that applies to the target language. Refer to [Language
   selection](#translate-glossary-lang). The comparison ignores letter case.
   Docbake offers this tool only when the document has a glossary.

`git_diff(path, revision?)`
:  Returns the git diff of the file `path` against `revision`. The default
   revision is `HEAD`. A revision that starts with `-` or contains `:` gives an
   error result. A diff larger than 256 KiB gives an error result. Docbake
   offers this tool only when git is on `PATH` and the base directory is in a
   git work tree.

`read_target()`
:  Returns the current target text, with all edits.

`edit_target(old, new)`
:  Replaces `old` with `new` in the target text. `old` must occur exactly one
   time.

`write_target(content)`
:  Replaces the full target text.

`finish(summary)`
:  Ends the loop after the other calls of the response.

The paths of `read_file`, `search_files`, and `git_diff` are relative to the
base directory. A path that starts with `/` is also relative to the base
directory. Docbake rejects these paths before it reads the file system:

- A path with a drive prefix or a network prefix.
- A path with a root.
- A path that goes above the base directory with `..`.

Then Docbake resolves the symbolic links. It rejects a path outside the base
directory, and a path with a name below the base directory that starts with `.`.

The walk of `search_files` does not follow symbolic links. It skips each name
that starts with `.` or is not valid UTF-8. It skips each file that it cannot
read or that is larger than 8 MiB. It does not read `.gitignore`.

:::warning
The model can read each file below the base directory that has no name that
starts with `.`. The text of these files goes to the API provider. The search
does not read `.gitignore`, so the ignored files are also available. Give a `-b`
directory that contains only the documentation.
:::

## Agent translator {#translate-agent}

Docbake runs the agent command one time for the translation, and one more time
for a repair round. Each run is a new process. The agent edits the target file.

The agent runs in the base directory. Some agents permit edits only in their
working directory. For such an agent, give a `-b` directory that contains the
target directory.

Docbake sets no limit on the files that an agent can read or change. The
permission settings of the agent apply. The [directory state
check](#translate-agent-state) finds changes only after the run and only in the
base directory.

Docbake finds the program of `command` with these rules:

- Docbake searches a program name with no path separator on `PATH`.
- A relative program name with a path separator is relative to the current
  directory of Docbake.
- On Windows, Docbake also tries each extension of `PATHEXT`.

The task text goes to the agent through a placeholder:

- `{prompt-file}`: Docbake writes the task text to a new file in the temporary
  directory of the system. On Unix, only the user can read this file. Docbake
  deletes the file after the run. If Docbake stops during the run, for example
  after `Ctrl+C`, the file stays. An agent with limited file access must have
  read access to the temporary directory. Otherwise, use `{prompt}`.

- `{prompt}`: the full task text, with the source text and the target text, is
  one argument. The operating system limits the length of a command. If the
  operating system rejects the command as too long, the file fails with this
  error:

  ~~~text
  the agent command is too long for the operating system; use `{prompt-file}` in place of `{prompt}`
  ~~~

On Windows, an agent that is a `.cmd` or `.bat` file needs `{prompt-file}`.
Windows does not accept a line break in an argument of such a program.

The agent gets the environment of Docbake and an empty standard input. Its
standard output and standard error go to one pipe. Docbake keeps the last 256
KiB of this output.

An exit status other than 0 fails the file, with no checks and no repair round.
A timeout also fails the file. At the timeout, Docbake stops the agent process.
On Windows, Docbake also stops the child processes of the agent. On Unix, a
child process of the agent can continue after the timeout. After the agent
process ends, Docbake waits at most 5 seconds for the end of the output.

Docbake shows the agent output only when the file fails. It shows the output as
it is, after the line `agent output:`. When Docbake did not get all of the
output, the line is `agent output (not complete):`. Example:

~~~
translate: en/guide/setup.md -> ru/guide/setup.md (full update)
error: ru/guide/setup.md: the agent failed: exit status: 3
agent output:
agent says hi
~~~

Thus, give a secret to the agent through an environment variable. Do not put a
secret in an item of `command`. An error message names an item of `command` as
`command[N]` and does not show its value.

### Directory state {#translate-agent-state}

Before and after each run of the agent, Docbake records the state of the base
directory:

- In a git work tree, Docbake runs `git --no-optional-locks status --porcelain
  -z -uall -- .` in the base directory. The state of each path is its status
  letters and its git blob ID.
- Outside a git work tree, the state is the git blob ID of each Markdown file
  that the walk of `search_files` finds.

If the agent changed a file other than the target file, the file fails. Docbake
writes this line, then each changed path on its own line:

~~~text
error: <target>: the agent changed files other than the target file:
~~~

Docbake does not revert the changed files. In a git work tree, `git add` and
`git commit` by the agent are changes: they change the status letters or remove
paths from the list.

Do not change files in the base directory during a run. A change that you or
another program make during a run is a change, and the file fails.

Docbake does not find these changes:

- A change to an ignored file.
- A change to a file outside the base directory.
- A change to a file in a submodule that git shows as changed before the run.
- A change to a file in a repository in the base directory that is not a
  submodule.
- A change that the agent reverses before it ends.
- A change to a file that is a hard link to the target file.
- A change that a child process of the agent makes after Docbake records the
  state after the run.
- A change to a tracked file when the index and the disk have a different letter
  case for the base directory or a parent directory. Then git lists no tracked
  file below the base directory.
- Outside a git work tree, a change to one of these files:
  - A file that is not Markdown.
  - A symbolic link.
  - A file with a name that is not UTF-8.
  - A file with a hidden name, or a file in a hidden directory.

If a file fails after the agent run, a translation of the file can be in
`<target>.rejected`. Refer to [Repair and failure](#translate-repair).

## Checks {#translate-checks}

Docbake runs the checks on the result of each translator run. The linked file
check runs before the translator.

Docbake parses each file alone. It does not expand the include blocks. The front
matter lines count, so the line numbers are the lines of the file.

A check gives findings. A finding has the form `<file>:<line>: <message>`, with
the label `error:` or `warning:`. A finding for a missing item names the source
file and line. A finding for an added or changed item names the target file and
line. A preservation finding names the target file and line. Example:

~~~
error: en/guide/setup.md:3: level 2 heading is missing in the target
error: en/guide/setup.md:3: anchor {#install} is missing in the target
~~~

### Linked file check {#translate-linked-files}

Docbake runs this check before the translator, on the source text. For each
relative link or image of the source file that resolves from the source file,
the same path must exist from the directory of the target file. A link to a file
with the extension `md` in lowercase is not in the check. An image is always in
the check. If a file does not exist, the file fails. Docbake does not run the
translator and writes no `<target>.rejected` file.

Docbake does not check links that start with `/`, because they resolve through
the base directory in the same way from each file. To correct a failure, copy
the linked files to the same relative position, or use paths that start with
`/`.

### Structure checks {#translate-structure-checks}

Each failure is an error. The source file and the target file must have:

- The same number and levels of headings.
- The same explicit anchors (`{#id}`), in the same order.
- The same code blocks, in the same order. For a diagram code block, the diagram
  language must be the same. For a code block with the language `markdown`, the
  language must be the same. For an ordinary code block, the language and the
  content must be the same. A removed or added `.as-code` class is an error.
- The same inline code spans, with the same count of each, in any order.
- The same link targets and image targets, with the same count of each, in any
  order.
- The same fenced divs, with the same classes and attribute values, in the same
  order. An include block must have the same paths. This rule applies also to
  the admonitions.
- The same number of rows and columns in each table, in the same order.
- The same caption kinds (table, figure, listing), in the same order.

These rules apply to the structure checks:

- The line ends of a code block can change between `\r\n` and `\n`. The checks
  do not compare the description after the language or the attributes of a code
  block, except `{#id}`. The anchor check compares each `{#id}`.
- A target anchor that is the automatic ID of a source heading or caption does
  not give an error. Refer to [Linked automatic IDs](#translate-linked-ids).
- A caption prefix must stay `Table:`, `Figure:`, or `Listing:`. A translated
  prefix gives an error.
- A bare URL must stay a link. For example, a URL in the quotation marks « »
  that the parser does not read as a link gives an error about the link target.
  A bare URL that becomes an autolink (`<https://...>`) is equal.
- A finding for a missing heading, code block, fenced div, table, or caption can
  give the line of an adjacent item of the same kind.
- A finding for an inline code span, a link target, or an image target can give
  the line of another occurrence of the same item.

### Preservation check {#translate-preservation-check}

This check runs only for an update. It finds changes in the target text at the
positions where the source text did not change. Each failure is an error.

- The check compares top-level blocks: for example a paragraph, a list, a table,
  or a fenced div.
- A change in one item of a list, in one row of a table, or in one paragraph of
  a fenced div releases the full block. The translator can then change all of
  the block.
- The check does not run when the last translation and the source text of that
  time have a different number of top-level blocks.
- The check does not protect a block that the other checks need to change.
  Before the check, Docbake runs the structure check and the glossary checks on
  the target text before the run. These blocks are released:
  - Each block with a structure finding, in the source text or in the target
    text. A finding can be at the line of an adjacent item, so the block of that
    item can also be released.
  - Each block of the target text with a forbidden form of a glossary term.
  - For a glossary term with no preferred or allowed form in the target text,
    each block where the source text has a form of the term.
- A change of the line ends is not a change. A change of the spaces at the end
  of a line is a change.
- The finding shows the text of the block before the run.

### Glossary checks {#translate-glossary-checks}

The glossary checks use only the entries that apply to the target language and
have a source form in the source file. Refer to [Language
selection](#translate-glossary-lang) and [Term
matching](#translate-term-matching).

- A forbidden form of an entry in the target text is an error. Docbake gives one
  error for each form and for each line where a text part starts.
- A missing translation of a term is a warning. For a do-not-translate entry,
  when Docbake selects the `*` block for the target language, a missing form is
  an error.
- For two entries that have a common source form (the same text, letter case
  included), one of the translations is sufficient.

Example findings:

~~~
error: ru/guide/setup.md:8: the text that starts at this line has the forbidden form `инсталлятор` of the glossary term `installer`. Use `установщик` or an allowed form.
warning: en/guide/setup.md:5: translation of the glossary term `installer` is missing in the target. Use `установщик` or an allowed form.
~~~

Follow these rules for the glossary:

- If the text must show a wrong form, write it as inline code. Docbake does not
  search inline code.
- Do not make a word forbidden when it is part of a preferred or allowed form of
  the same block. Such a form gives an error each time.
- The line of a glossary finding is the line where the text block or the text
  part starts. For a front matter value, the line is 1.
- After a change of the glossary, run the translation again with `--full`. Add
  `--force` for the files that are current. An update changes only the blocks
  that the preservation check releases.

### Linked automatic IDs {#translate-linked-ids}

A heading or a caption with no `{#id}` gets an automatic ID from its text. A
translated text gives a different automatic ID. Docbake keeps the source ID of
each heading and caption that a link with a `#id` fragment refers to. The link
can be in the same file or in another file of the source document.

When a file passes the checks, Docbake finds the target heading or caption at
the same position among the headings or the captions of the file. If this item
has no `{#id}` and its text gives a different automatic ID, Docbake adds the
source ID at the end of its text. For example, the source heading `## Install`
and the target heading `## Установка` give `## Установка {#install}`.

Docbake adds no ID in these conditions:

- The link is a [link by title](../markdown/links.md#links-by-title). The
  translator writes the translated heading text in the title. Refer to [Link
  repair](#translate-link-repair).
- The automatic ID of the source heading has a suffix for a repeated ID, for
  example `-1`.
- The file of the heading or the caption is not in the run. Docbake adds IDs
  only to the target files that it writes.

### Link repair {#translate-link-repair}

After all files, Docbake does the link repair of the files that it wrote in the
run. Each round of the link repair has these steps:

1. Docbake reads the target document of the target index, as the link check
   does. It finds the [links by title](../markdown/links.md#links-by-title) that
   do not resolve and that the link check gives as an issue.
2. For each file of the run that has such links, in include order, Docbake
   writes the line `translate: <source> -> <target> (link repair)` and runs the
   translator with a link task. The checks, the repair round, and the result are
   the same as for a translation. Refer to [Repair and
   failure](#translate-repair).

Docbake does at most two rounds. A round with no such links ends the link
repair. The link repair does not run when the link check cannot run.

The link task contains the rules, the glossary parts, the paths, the mode, the
link rules, the problems, the source text, and the current target text. The link
rules tell how Docbake makes a heading ID and how it resolves a link by title.
They tell the translator to change only the title of each link. The problems are
the issues of the link check and the `broken link` messages for these links.

The link repair changes only link titles, because the structure checks compare
the link targets with the source file. All other link errors stay in the result
of the link check.

- API translator: each link repair is a new conversation with the tools of the
  API translator.
- Agent translator: Docbake runs the command with the link task.

A failed link repair does not fail the file, and the summary does not count it
as a failed file. The target file keeps the translation of the run. The warnings
of the link repair are in the warning count.

### Formatting of target files {#translate-format}

After the link repair, Docbake formats each target file that it wrote in the
run. It uses the formatter of the [`fmt` command](cli.md#fmt). Docbake writes no
line for a formatted file. The `source` value does not change, because it
contains the hash of the source text.

If Docbake cannot read or format a target file, it writes a warning and keeps
the file. The file stays in the `translated` count.

When the formatter cannot format a block of a target file, the block stays as it
is, and Docbake writes this warning:

~~~text
warning: <target>:<line>: the block is not formatted: <reason>
~~~

`<line>` is the line of the block in the formatted target file. The file stays
in the `translated` count, and the warning count includes the warning.

### Link check of the target document {#translate-link-check}

After all files, Docbake runs the link check of `docbake check` on the target
index, `<TARGET-DIR>/<index name>`, with the base directory of the run. The
check runs for each profile: `html`, `pdf`, `docx`, `confluence`, and
`markdown`. Docbake writes each different issue one time, as a line `error:
<issue>`. To see the result of one format, run [`docbake check`](cli.md#check)
with `-f <format>` on the target index.

Link errors and a link check that did not run do not change the exit status.

The link check runs only when the target index exists and is below the base
directory. It also does not run when Docbake cannot read the target document,
for example when an include target is missing. When the link check does not run,
Docbake writes a `note:` line with the cause.

With the default base directory, a target directory next to the source directory
is not below the base directory:

~~~
$ docbake translate --lang ru-RU docs/en/index.md docs/ru
note: the link check did not run: ../ru/index.md is not below the base directory /home/jane/project/docs/en (use -b)
summary: translated 0, skipped 2, failed 0, warnings 0, orphans 0, link errors not checked
~~~

Give a `-b` directory that contains the source directory and the target
directory.

A broken link can show two times: as a `broken link` line of the link resolution
and as an `error:` line of the link check. Refer to [Handle broken
links](cli.md#cli-broken-links).

:::tip
Docbake keeps the [linked automatic IDs](#translate-linked-ids) only in the
files of the run. When a new link refers to the automatic ID of a heading in a
current target file, the link breaks in the target document. Run the translation
of the file with the heading again with `--force --file <source>`.
:::

## Repair and failure {#translate-repair}

If a check gives errors or warnings, Docbake runs one repair round. The repair
round gets the target text that the checks read and the findings.

- API translator: Docbake sends the findings in the same conversation. The turns
  of the repair round count against `max-turns`.
- Agent translator: Docbake writes the text that the checks read to the target
  file and runs the command again with a repair task.

After the repair round, Docbake runs the checks again. Then:

- If there are no errors, Docbake writes the warnings, adds the [linked
  automatic IDs](#translate-linked-ids), and stores the blob of the source file.
  Then it writes the target file with the new hash and deletes
  `<target>.rejected`.
- If there are errors, the file fails. Docbake writes the findings. For an agent
  translator, Docbake restores the target file to its state before the first
  run, or deletes it if it did not exist. Docbake writes the result with the new
  hash to `<target>.rejected`.

A result that the checks rejected has the new hash. To accept it, rename
`<target>.rejected` to the target file. The next update has a baseline only when
the git repository has the source text of that version. For example, `git add`
or `git commit` of the source file adds this text.

After a failed run, `<target>.rejected` has the text as the translator left it.
Its `source` field has the value of before the run, or the temporary value of a
repair run, or the field is absent. Use this file only as a reference. Do not
rename it to the target file.

A run of the translator fails in these conditions:

- API translator: a request fails, the server sends a status other than 2xx, the
  response is not JSON or has no message object, or the loop reaches
  `max-turns`.
- Agent translator: the agent does not start, ends with a status other than 0,
  or reaches the timeout. The agent changes a file other than the target file.
  After the run, the target file is missing, is not valid UTF-8, is not a
  regular file, or cannot be read. Docbake cannot record the state of the base
  directory.

After a failed run, Docbake runs no checks and no repair round. It restores the
target file. If the repair run fails, Docbake does not write the findings of the
first check. Docbake writes the text of the translator to `<target>.rejected`
only if this text is different from the target text before the run.

These errors also fail a file. Docbake writes the error and continues with the
next file.

- An error of the source front matter.
- A linked file error.
- An error of the `source` path.
- A target path that is not a regular file, for example a symbolic link.
- A baseline error.
- A glossary error.
- A target file that Docbake cannot read, or a target file with front matter
  that is not valid. This applies when the error starts after Docbake reads the
  state of the file. Before that, such an error stops the run.

Docbake deletes `<target>.rejected` after a success. A failure that writes no
`<target>.rejected` file keeps an old one.

A symbolic link at the target path of a file that needs translation fails the
file. Docbake replaces the target file at each write. It writes the text to a
new file `.<name>.docbake-tmp` in the directory of the target file, where
`<name>` is the name of the target file. Then it renames the new file to the
target path. Thus a write of Docbake does not go through a symbolic link or a
hard link. A hard link to the target file keeps the content that it had before
the write. The new file has the default permissions. Docbake writes
`<target>.rejected` in the same way.

An agent that edits the target file in place also changes each hard link to the
target file. Docbake does not find this change and does not restore the hard
link.

An I/O error when Docbake writes or deletes a file stops the run. If a write
fails, for example on a full disk, the target file and `<target>.rejected` stay
as they were before the write. Docbake deletes the new file. If the write was
after an agent run, the target file can contain the text that the agent wrote.
Docbake did not complete its work on this text. Examine the file with `git
diff`. Then restore the committed version of the target file, or run `docbake
translate --force --full --file <source>` for this file.

If Docbake stops during a write, a file `.<name>.docbake-tmp` can stay in the
directory of the target file. The next write of Docbake to the same path deletes
this file. You can also delete it.

Do not run two `docbake translate` commands for the same target directory at the
same time. Two writes to the same file at the same time can give an incomplete
file.

Before a repair run of an agent, Docbake writes a temporary `source` value to
the target file. This value has the hash that the `source` field had before the
run. If there was no such hash, or if it was equal to the new hash, the value
has 40 zeros. If Docbake stops during a run, for example after `Ctrl+C`, a
target file can be in one of these states:

- The `source` field has a hash of 40 zeros. The state is stale, and the next
  run makes a full update.
- The target file has no `source` field. The state is unmanaged. Use `--force`,
  or delete the file.
- After an interrupt of an agent run, the target file can contain text that
  Docbake did not check. This applies to each state, `current` included. Examine
  the file with `git diff`. Then restore the committed version of the target
  file, or run `docbake translate --force --full --file <source>` for this file.

The API translator does not change the target file on disk. For an API
translator, Docbake writes the target file only after the checks. Thus an
interrupt of an API run leaves the target file as it was.

## Output of a run {#translate-output}

Docbake writes the messages of a run to `stderr`. With `--touch`, the output has
only `touch:`, `warning:`, and `error:` lines, and no summary line. This section
gives the output of a translation run.

Before Docbake runs the translator for a file, it writes this line:

~~~text
translate: <source> -> <target> (<mode>)
~~~

`<source>` and `<target>` are the paths of the task. `<mode>` is `create`,
`update`, `full update`, `full update; no baseline: <reason>`, or `link repair`.
A file that fails before Docbake selects the mode gets only its `error:` lines.

Docbake writes the lines of a run in this order:

1. A warning for each source file that has no target path.
2. A warning for each selected unmanaged file that Docbake does not translate.
3. For each file to translate, in include order: its `translate:` line, its
   findings, its `error:` lines and warnings, and its agent output.
4. The lines of the link repair, with the same lines for each file.
5. A warning for each target file that Docbake cannot format, and for each block
   of a target file that the formatter does not format.
6. The `orphan:` lines.
7. The lines of the link check: the `broken link` lines and the `error:` lines,
   or one `note:` line.
8. The summary line.

The summary line is the last line of the run report:

~~~text
summary: translated <n>, skipped <n>, failed <n>, warnings <n>, orphans <n>, link errors <n>
~~~

When a file failed, the line `Error: translate: <n> file(s) failed` follows the
summary line. When the link check did not run, the last item is `link errors not
checked`.

`translated`
:  The files that Docbake translated and wrote.

`skipped`
:  The selected files that need no translation: the current files, and the
   unmanaged files without `--force`.

`failed`
:  The files that failed.

`warnings`
:  The `warning:` lines. The lines of an agent output are not in this count.

`orphans`
:  The orphan files.

`link errors`
:  The different issues of the link check.

The sum of `translated`, `skipped`, and `failed` is the number of selected
files. A run that stops with an error writes no orphan lines, no link check
lines, and no summary line. It ends with a line `Error: <cause>`. Lines with the
cause (`Caused by:`) can follow this line.

The first run creates the target files. The source index links to the automatic
ID of a heading in `guide/setup.md`. Docbake adds this ID to the translated
heading:

~~~
$ docbake translate -b docs --lang ru-RU docs/en/index.md docs/ru
translate: en/index.md -> ru/index.md (create)
translate: en/guide/setup.md -> ru/guide/setup.md (create)
summary: translated 2, skipped 0, failed 0, warnings 0, orphans 0, link errors 0
~~~

After a change of `docs/en/guide/setup.md`, the next run updates only this file.
The target directory has an orphan file:

~~~
$ docbake translate -b docs --lang ru-RU docs/en/index.md docs/ru
translate: en/guide/setup.md -> ru/guide/setup.md (update)
orphan: ru/guide/old.md
summary: translated 1, skipped 1, failed 0, warnings 0, orphans 1, link errors 0
~~~

A run with a failed file. In this example, the translator `fail` is an agent
command that writes one line and exits with the status 3:

~~~
$ docbake translate -b docs --lang ru-RU --translator fail --force --file docs/en/guide/setup.md docs/en/index.md docs/ru
translate: en/guide/setup.md -> ru/guide/setup.md (full update)
error: ru/guide/setup.md: the agent failed: exit status: 3
agent output:
agent says hi
summary: translated 0, skipped 0, failed 1, warnings 0, orphans 0, link errors 0
Error: translate: 1 file(s) failed
~~~

## Check mode {#translate-check-mode}

`docbake translate --check` lists each selected file with its state. It also
lists the orphan files and the source files that have no target path. Each line
has one of these forms:

- `<state> <path>`, where `<state>` is `missing`, `stale`, `current`, or
  `unmanaged`, and `<path>` is the absolute path of the source file.
- `orphan <path>`, where `<path>` is the absolute path of the orphan file.
- `no-target <path>`, where `<path>` is the absolute path of the source file.

Docbake writes the list to `stdout`. If a file is missing or stale, the exit
status is 1, and Docbake writes an `Error:` line to `stderr`:

~~~
$ docbake translate --check -b docs --lang ru-RU docs/en/index.md docs/ru
unmanaged /home/jane/project/docs/en/index.md
stale /home/jane/project/docs/en/guide/setup.md
orphan /home/jane/project/docs/ru/old.md
Error: translate --check: 1 file(s) need translation
~~~

Check mode does not read the translator configuration and does not write to the
file system. If `<TARGET-DIR>` does not exist, each selected file is missing,
and there are no orphan files. A target file that Docbake cannot read, or a
target file with front matter that is not valid, stops check mode with an error.

Use check mode in CI to find translations that are not current. For example, add
this step to a GitHub Actions job after the Docbake action:

~~~yaml
  - run: docbake translate --check -b docs --lang ru-RU docs/en/index.md docs/ru
~~~

Refer to [More Docbake commands in a
job](github-action.md#github-action-more-commands).

## Related topics {#translate-related}

- [Command reference](reference.md#ref-translate) -- the flags of `translate`.
- [Validate a document (`check`)](cli.md#check) -- the link check for one format
  of the target document.
- [Language set](formats.md#formats-language-set) -- an HTML page or site with a
  language switch, from the source document and its translations.
- [Document structure](../document.md#document-lang) -- the `lang` document
  parameter.
- [Document structure](../document.md#base-dir) -- the base directory.
- [Diagrams](../markdown/diagrams.md) -- diagram code blocks and the `.as-code`
  class.
