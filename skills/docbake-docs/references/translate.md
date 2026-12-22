# Translation command

`docbake translate` keeps a translated copy of a document in sync with its
source. It reads the include graph of the source index. For each source file
that is missing or stale in the target directory, it runs a translator, checks
the result, and records the hash of the source file in the target file. It
processes one file at a time, in include order. It makes no git commits.

The full user documentation is `doc/en/builder/translate.md` in the docbake
repository. For the glossary file, read `references/glossary.md`.

## Contents

- Command and flags
- Common runs
- File mapping and file states
- Front matter of target files
- Change detection
- Translator configuration
- Checks, repair, and failure
- Output and exit status
- Check mode
- When you are the translator agent

## Command and flags

```text
docbake translate [OPTIONS] --lang <TAG> <SOURCE-INDEX> <TARGET-DIR>
```

`<SOURCE-INDEX>`
:  The root Markdown file of the source document.

`<TARGET-DIR>`
:  The directory for the translated files. Docbake creates it, except with
   `--check` and `--touch`.

`--lang <TAG>`
:  Necessary. A BCP 47 tag, for example `ru-RU`. A tag that is not valid
   (`ru_RU`) is a command line error with exit status 2.

`-b/--base <DIR>`
:  The base directory, as for `build`. The default is the directory of
   `<SOURCE-INDEX>`. Always give a base directory that contains the source
   directory and the target directory. Without it, the link check of the target
   document does not run, and an agent that edits only files in its working
   directory cannot edit the target files.

`--translator <NAME>`
:  A translator from the configuration file. The default is its `default` key.

`--translator-config <FILE>`
:  The configuration file. The default is `docbake/translate.yaml` in the user
   configuration directory: `~/.config/docbake/` on Linux (or
   `$XDG_CONFIG_HOME/docbake/`), `~/Library/Application Support/docbake/` on
   macOS, `%APPDATA%\docbake\` on Windows.

`--file <PATH>`
:  Process only this source file. Repeatable. The path is relative to the
   current directory. A path that is not a source file of the document is an
   error.

`--force`
:  Translate the selected files also when they are current. Also translate
   unmanaged files and add the `source` field to them.

`--full`
:  Translate from the current source text with no diff. The current translation
   is only a terminology reference.

`--check`
:  Do not translate. List each file with its state.

`--touch`
:  Do not translate. Write the current source hash into each stale target file.
   Only the hash in the `source` field changes. Use it with `--file` when a
   source change needs no new translation, for example a corrected typing error.
   Without `--file`, all stale target files become current, also the files whose
   source changes are not translated. No check runs. It is an error with
   `--check`, `--force`, or `--full`. A missing, unmanaged, or invalid target
   file is an error, and then docbake changes no file.

The global flags (`--cache`, `-t`, and others) also apply.

## Common runs

```bash
# First run, or update after a change of the source files
docbake translate -b doc --lang ru-RU doc/en/index.md doc/ru

# Which files need translation (no translator, no writes)
docbake translate -b doc --lang ru-RU --check doc/en/index.md doc/ru

# One file again, from scratch
docbake translate -b doc --lang ru-RU --force --full \
  --file doc/en/builder/cli.md doc/en/index.md doc/ru

# All files again, after a change of the glossary
docbake translate -b doc --lang ru-RU --force --full doc/en/index.md doc/ru

# Accept a stale target file without a new translation
docbake translate -b doc --lang ru-RU --touch \
  --file doc/en/builder/cli.md doc/en/index.md doc/ru

# Build the result
docbake check -f html -b doc -i doc/ru/index.md
```

After a run, examine the changes with `git diff`. A second language is a second
run with a different `--lang` and `<TARGET-DIR>`. To build all languages into
one HTML site with a language switch, give each index with `-i`: `docbake build
-f site -b doc -i doc/en/index.md -i doc/ru/index.md -o out`.

## File mapping and file states

The target path of a source file is its path relative to the directory of
`<SOURCE-INDEX>`, added to `<TARGET-DIR>`: `doc/en/markdown/tables.md` becomes
`doc/ru/markdown/tables.md`. Docbake reads all include blocks, also blocks with
`if-format` or `if-variant`. A file that the document includes more than one
time is processed one time.

- A source file outside the directory of `<SOURCE-INDEX>` (for example
  `../common.md`) has no target path. Docbake shows a warning and does not
  translate it. The target files include the same shared file.
- Include paths stay the same in the target files.
- Docbake does not copy images or other files that are not Markdown, and it does
  not change links. Each file that a relative link or image of a source file
  names must exist at the same relative position from the target file before the
  run. Otherwise the file fails before the translator starts. Copy the files, or
  use paths that start with `/` (they resolve through the base directory). A
  link to a `.md` file is not in this check.
- A target path that resolves to a source file is an error, for example a
  `<TARGET-DIR>` that is the source directory.

States:

`missing`
:  No target file. Docbake creates it.

`stale`
:  The hash in the `source` field of the target file differs from the hash of
   the source file. Docbake updates the target file.

`current`
:  The hashes are equal. Docbake skips the file unless `--force` is set.

`unmanaged`
:  The target file has no `source` field. Docbake skips it with a warning unless
   `--force` is set.

An orphan is a Markdown file in `<TARGET-DIR>` with a `source` field that no
source file maps to, usually after a rename or a removal. Docbake prints
`orphan: <path>` and does not delete it.

## Front matter of target files

Docbake writes two fields:

```yaml
lang: ru-RU
source: ../../en/markdown/tables.md 9d5a4e0f1c2b3a4d5e6f708192a3b4c5d6e7f809
```

`source` is the path of the source file relative to the target file, one space,
and the git blob hash of the source file at the last translation or `--touch`
run. Do not edit the hash by hand: it controls change detection.

The translator translates only `title`, `subtitle`, and `abstract`. When Docbake
creates a target file, it copies the other keys except `confluence`,
`google-docs`, and `glossary`. When it updates a target file, it keeps the other
keys of the target file. Thus a later change of `version` in the source does not
reach the target: change the target by hand. Docbake rewrites the front matter
at each update and drops YAML comments.

## Change detection

The hash is the git blob ID of the source file. The source text of the last
translation is the baseline. Docbake gets it with `git cat-file blob <hash>`,
and stores it with `git hash-object -w` after each successful translation.

`create`
:  The target file does not exist.

`update`
:  The baseline exists and `--full` is not set. The translator gets a unified
   diff from the baseline to the current source and changes only the matching
   target text. The preservation check rejects changes elsewhere.

`full update`
:  All other cases: `--full`, no baseline, `--force` on a current or unmanaged
   file. The translator gets the full source and the current translation.

Git removes a blob that no commit uses after `gc.pruneExpire` (two weeks by
default). Commit the source files to keep the baselines. Without a baseline the
mode line shows `full update; no baseline: <reason>`.

## Translator configuration

A YAML file outside the document:

```yaml
default: claude

translators:
  gpt:
    type: api
    endpoint: https://api.openai.com/v1
    model: gpt-5
    api-key: $(gpg --quiet --decrypt ~/.secrets/openai.gpg)
    max-turns: 60
    timeout: 300

  claude:
    type: agent
    command: [claude, -p, "{prompt}", --permission-mode, acceptEdits]
    timeout: 1800
```

API translator fields
:  `endpoint` (OpenAI-compatible; Docbake posts to `<endpoint>/chat/completions`
   and does not follow redirects), `model`, `api-key`, `temperature`,
   `reasoning-effort` (set `none` when the server rejects tools with HTTP 400),
   `max-turns` (default 60), `timeout` in seconds (default 300), `headers`.

Agent translator fields
:  `command` (a list, run with no shell, in the base directory) and `timeout` in
   seconds (default 1800). Placeholders in `command`: `{prompt}` (the task text
   as one argument), `{prompt-file}` (a temporary file with the task text; use
   it when the operating system rejects a long command, and always for a Windows
   `.cmd` or `.bat` agent), `{target}`, `{base}`.

Value substitution
:  `$NAME` (environment variable), `$(COMMAND)` (output of `sh -c COMMAND`),
   `$$` (a literal `$`). Any other `$` is an error, so a shell variable in a `sh
   -c` item is `$$1`. Substitution applies to `endpoint`, `model`, `api-key`,
   `headers` values, and `command` items. Put each secret in a `$` form: Docbake
   hides substituted values in error messages, but can quote literal text of the
   file.

The schema is strict: an unknown key, a YAML duplicate key, or a number where a
string is expected (quote numeric `command` items) is an error. Docbake reads
the configuration only when a file needs translation. `--check`, `--touch`, and
a run with nothing to translate need no configuration file.

The API translator works only with tools: `read_file`, `search_files`,
`glossary_lookup`, `git_diff`, `read_target`, `edit_target`, `write_target`, and
`finish`. The tools read every file below the base directory with a name that
does not start with `.`, `.gitignore` is not read, and the content goes to the
API provider. Give a `-b` directory that holds only documentation.

## Checks, repair, and failure

Docbake checks each translator result. A finding is `error: <file>:<line>:
<message>` or `warning: ...`.

Structure checks (errors)
:  Same number and levels of headings; same explicit `{#id}` anchors in order;
   same code blocks in order (identical content for ordinary code blocks; the
   same language for diagram and `markdown` code blocks, whose text the
   translator translates); same inline code spans and link and image targets
   (count of each, any order); same fenced divs with the same classes and
   attributes, and the same include paths; same table rows and columns; same
   caption kinds in order. A caption prefix (`Table:`, `Figure:`, `Listing:`)
   must stay in English.

Preservation check (errors, update mode only)
:  Top-level blocks whose source did not change must stay unchanged in the
   target. A changed list item, table row, or paragraph of a fenced div releases
   the whole block.

Glossary checks
:  A forbidden form in the target is an error. A missing translation of a term
   is a warning. For a do-not-translate entry selected through its `*` block, a
   missing form is an error. Read `references/glossary.md`.

Linked automatic IDs
:  When a link with `#id` points at the automatic ID of a heading or caption,
   Docbake appends the source ID to the translated heading: `## Установка
   {#install}`. A link by title (`[x](# "Heading")`) gets a translated title
   instead, and the link repair corrects titles that do not resolve.

When a check gives errors or warnings, Docbake runs one repair round with the
findings. If errors remain, the file fails: Docbake restores the target file and
writes the rejected result to `<target>.rejected`. A `.rejected` file after a
failed check has the new hash; to accept it, examine it and rename it to the
target file. After a failed translator run, it is only a reference.

After all files, Docbake runs the link repair (at most two rounds), formats the
written target files with the `fmt` formatter, and runs the link check of
`docbake check` on the target index for all five profiles.

## Output and exit status

All messages go to `stderr`. Each translated file starts with `translate:
<source> -> <target> (<mode>)`. The last line is:

```text
summary: translated <n>, skipped <n>, failed <n>, warnings <n>, orphans <n>, link errors <n>
```

With `--touch`, the output has only `touch: <source> -> <target>`, `warning:`,
and `error:` lines, and no summary line.

`link errors not checked` means that the link check did not run; a `note:` line
gives the cause, usually a target directory outside the base directory.

Exit status: `0` when no file failed, `1` when a file failed or the run stopped
with an error, `2` for a command line error. Link errors, warnings, and orphans
do not change the exit status, so read the output, not only the status.

## Check mode

`--check` writes one line per file to `stdout`: `missing`, `stale`, `current`,
`unmanaged`, `orphan`, or `no-target`, then the absolute path. The exit status
is 1 when a file is missing or stale. It reads no configuration and no glossary
and writes nothing. Use it in CI:

```yaml
- run: docbake translate --check -b docs --lang ru-RU docs/en/index.md docs/ru
```

## When you are the translator agent

An agent translator gets a task text with the rules, the glossary parts, the
paths, the mode, and the source and target text. In this case:

- Edit only the target file named in the task. Docbake compares the state of the
  base directory before and after the run. A change to any other file, `git add`
  or `git commit` included, fails the file.
- Keep the structure that the checks compare. Do not translate inline code, link
  targets, image targets, `{#id}` anchors, caption prefixes, or ordinary code
  blocks. Translate the text of `markdown` code blocks and the labels of diagram
  code blocks.
- In update mode, change only the target text that matches the changed source
  text.
- Use the preferred glossary form, or an allowed form. Never write a forbidden
  form. To show a wrong form on purpose, write it as inline code.
- Do not edit `lang` or `source` in the front matter. Docbake writes them.
