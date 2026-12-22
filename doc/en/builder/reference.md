# Command reference {#command-reference}

This chapter is for lookup. For each `docbake` command, it gives the usage line,
the arguments, and the flags. It also gives the debugging commands, the exit
status, the output streams, and the environment variables.

For the tasks, refer to [Command line](cli.md).

Each usage line in this chapter is the line that the `-h` flag of the command
prints. The `-h` flag prints a short help text, and the `--help` flag prints a
longer text. Docbake wraps the help text to the width of the terminal, to a
maximum of 100 columns. Docbake does not wrap the usage lines.

## docbake {#ref-docbake}

The first part of the output of `docbake -h` lists the commands:

~~~
$ docbake -h
Produce single-page HTML, multi-page HTML, PDF, or DOCX from markdown

Usage: docbake [OPTIONS] <COMMAND>

Commands:
  build       Build a document in the specified format
  dump        Dump the document include-graph for a markdown file
  meta        Read a metadata value from the document's YAML front matter
  parse       Dump the parsed AST for a markdown file
  serve       Serve a document with live-reload on file changes
  watch       Watch source files and rebuild on changes
  check       Validate the document: check all links and render all diagrams
  fmt         Format markdown files in place
  translate   Translate a document into another language
  init-theme  Export the selected theme to a directory for customisation
  publish     Publish a document to an external platform
  auth        Manage authentication credentials for external platforms
  help        Print this message or the help of the given subcommand(s)
~~~

The `help` command prints the full help of a command: `docbake help build` and
`docbake build --help` print the same text.

Each command accepts the global flags, before or after the command name:

`-t <THEME>`, `--theme <THEME>`
:  The name of a built-in theme or the path of a theme directory. Docbake looks
   for a built-in theme with this name first. A value with `./` or a trailing
   `/` is always a path. The default is the built-in theme, which has the name
   `default` in Docbake 0.3.0 and later. Refer to
   [Themes](themes.md#themes-select).

`--theme-set <KEY=VALUE>`
:  Sets one theme parameter. You can give this flag more than once. Refer to
   [Themes](themes.md#theme-parameters). Docbake 0.3.0 and later have this flag.

`--cache <CACHE>`
:  The directory of the artifact cache. Refer to [Artifact cache](cli.md#cache)
   in the chapter Command line.

`--no-cache`
:  Disables the artifact cache.

`--debug-dump`
:  Prints progress messages to `stderr`. Refer to [Progress
   messages](#ref-debugging-flag).

`-h`, `--help`
:  Prints the help text.

`-V`, `--version`
:  Prints the version. Only `docbake` without a command accepts this flag.

Each command loads the theme first. An error in `-t` or `--theme-set` stops also
the commands that do not use the theme, for example `fmt` and `meta`.

## docbake build {#ref-build}

Builds the document in one output format. Refer to [Build a
document](cli.md#build) in the chapter Command line, and to [Output
formats](formats.md).

~~~text
Usage: docbake build [OPTIONS] --format <FORMAT> --input <INPUT>... --output <OUTPUT>
~~~

`-f <FORMAT>`, `--format <FORMAT>`
:  Necessary. The output format: `page`, `site`, `pdf`, `typst`, `markdown`, or
   `docx`. The flag also accepts the names `html` for `page`, `html-multi` for
   `site`, and `docx-gdoc` for `docx`.

`-i <INPUT>...`, `--input <INPUT>...`
:  Necessary. The root file. For `page` and `site`, you can give more than one
   root file, one for each language. Refer to [Language
   set](formats.md#formats-language-set) in the chapter Output formats.

`-o <OUTPUT>`, `--output <OUTPUT>`
:  Necessary. The output file or the output directory. Refer to [Select the
   output path](cli.md#cli-output-path) in the chapter Command line.

`-b <BASE>`, `--base <BASE>`
:  The base directory. The default is the directory of the root file. Refer to
   [Base directory](../document.md#base-dir) in the chapter Document structure.

`--broken-links <BROKEN_LINKS>`
:  The action for a broken link: `warn` or `error`. The default is `error`.
   Refer to [Handle broken links](cli.md#cli-broken-links) in the chapter
   Command line.

`--meta <KEY> <VALUE>`
:  Sets a document parameter. The key accepts dot notation. You can give this
   flag more than once.

`--meta-drop <KEY>`
:  Removes a document parameter before Docbake applies `--meta`. The key accepts
   dot notation. You can give this flag more than once.

`--meta-file <PATH>`
:  Merges the top-level keys of a YAML file into the front matter. You can give
   this flag only once.

For the three `--meta` flags, refer to [Override document
parameters](cli.md#metadata-overrides) in the chapter Command line. With more
than one root file, the three flags apply to each root file.

## docbake serve {#ref-serve}

Shows the document in a browser and builds it again after each change. Refer to
[Preview a document (`serve`)](cli.md#serve) in the chapter Command line.

~~~text
Usage: docbake serve [OPTIONS] --format <FORMAT> --input <INPUT>
~~~

The command accepts the flags of `build` without `-o`, with these differences:

`-f <FORMAT>`, `--format <FORMAT>`
:  Only `page` and `site`.

`-p <PORT>`, `--port <PORT>`
:  The port of the server. The default is a free port that Docbake selects.

`--broken-links <BROKEN_LINKS>`
:  The default is `warn`.

## docbake watch {#ref-watch}

Builds the document again after each change of a source file. Refer to [Build
again after each change (`watch`)](cli.md#watch) in the chapter Command line.

~~~text
Usage: docbake watch [OPTIONS] --format <FORMAT> --input <INPUT> --output <OUTPUT>
~~~

The command accepts the flags of `build`. The default of `--broken-links` is
`warn`.

## docbake check {#ref-check}

Validates the links and the diagrams of the document for one profile. Refer to
[Validate a document (`check`)](cli.md#check) in the chapter Command line.

~~~text
Usage: docbake check [OPTIONS] --format <FORMAT> --input <INPUT>
~~~

`-f <FORMAT>`, `--format <FORMAT>`
:  Necessary. The profile: `html`, `pdf`, `docx`, `confluence`, or `markdown`.

The command also accepts `-i` (necessary), `-b`, `--meta`, `--meta-drop`, and
`--meta-file`, as `build` does. It has no `-o` flag and no `--broken-links`
flag.

## docbake fmt {#ref-fmt}

Formats Markdown files. Refer to [Format the source files (`fmt`)](cli.md#fmt)
in the chapter Command line.

~~~text
Usage: docbake fmt [OPTIONS] <PATH>
~~~

`<PATH>`
:  A Markdown file, or a directory that contains Markdown files.

`--check`
:  Prints diffs and writes no files.

## docbake translate {#ref-translate}

Translates the document into another language. Refer to
[Translation](translate.md).

~~~text
Usage: docbake translate [OPTIONS] --lang <TAG> <SOURCE-INDEX> <TARGET-DIR>
~~~

`<SOURCE-INDEX>`
:  The root file of the source document.

`<TARGET-DIR>`
:  The directory for the translated files.

`--lang <TAG>`
:  Necessary. The target language tag, for example `ru-RU`.

`-b <DIR>`, `--base <DIR>`
:  The base directory. The default is the directory of `<SOURCE-INDEX>`.

`--translator <NAME>`
:  The translator in the configuration file. The default is the value of the
   `default` key.

`--translator-config <FILE>`
:  The translator configuration file. Refer to [Translator
   configuration](translate.md#translate-config) in the chapter Translation.

`--file <PATH>`
:  Process only this source file. You can give this flag more than once. The
   path is relative to the current directory.

`--force`
:  Translate also the current files and the unmanaged files.

`--full`
:  Translate the full source text with no diff.

`--check`
:  Lists the state of each file and translates nothing. Refer to [Check
   mode](translate.md#translate-check-mode) in the chapter Translation.

`--touch`
:  Writes the current source hash into each stale target file and translates
   nothing. Refer to [Accept a translation without a new
   translation](translate.md#translate-touch) in the chapter Translation.

## docbake meta {#ref-meta}

Prints one value from the front matter of the root file. Refer to [Read a
document parameter (`meta`)](cli.md#meta) in the chapter Command line.

~~~text
Usage: docbake meta [OPTIONS] --input <INPUT> <KEY>
~~~

`-i <INPUT>`, `--input <INPUT>`
:  Necessary. The root file.

`<KEY>`
:  The key of the document parameter. A dot selects a key in a nested mapping,
   for example `confluence.server`.

## docbake init-theme {#ref-init-theme}

Copies the selected theme to a new directory, where you can change it. Refer to
[Custom themes](theme-dev.md#custom-themes-start).

~~~text
Usage: docbake init-theme [OPTIONS] <TARGET>
~~~

`<TARGET>`
:  The directory to create. The directory must not exist.

Without `-t`, the command copies the built-in theme. With `--theme-set
KEY=VALUE`, the `theme.yaml` file of the copy has this value as the default of
the theme parameter.

## docbake publish {#ref-publish}

Publishes the document to Confluence or to Google Docs. Refer to
[Publishing](publish.md).

~~~text
Usage: docbake publish [OPTIONS] <COMMAND>
~~~

### docbake publish confluence {#ref-publish-confluence}

Publishes the document as a Confluence page. Refer to
[Confluence](publish.md#confluence) in the chapter Publishing.

~~~text
Usage: docbake publish confluence [OPTIONS] --input <INPUT>
~~~

The command accepts `-i` (necessary), `-b`, `--broken-links`, `--meta`,
`--meta-drop`, and `--meta-file`, as `build` does. The default of
`--broken-links` is `error`.

### docbake publish gdoc {#ref-publish-gdoc}

Publishes the document as a Google Docs document. Refer to [Google
Docs](publish.md#google-docs) in the chapter Publishing.

~~~text
Usage: docbake publish gdoc [OPTIONS] --input <INPUT>
~~~

The command accepts the flags of `publish confluence` and one more flag:

`--write-id`
:  After the command creates a document, it writes the ID of the document into
   the front matter of the root file.

## docbake auth {#ref-auth}

Stores the credentials for the `publish` commands. Refer to
[Credentials](publish.md#credentials) in the chapter Publishing.

~~~text
Usage: docbake auth [OPTIONS] <COMMAND>
~~~

### docbake auth confluence {#ref-auth-confluence}

Stores a Confluence token for one server: a personal access token (PAT) for
Confluence Server and Data Center, or an API token for Confluence Cloud.

~~~text
Usage: docbake auth confluence [OPTIONS] <SERVER> [TOKEN]
~~~

`--email <EMAIL>`
:  The email of the Atlassian account for Confluence Cloud. With this flag,
   Docbake uses Basic authentication with the email and the token. Without this
   flag, Docbake sends the token as a Bearer token and removes the stored email
   for the server.

`<SERVER>`
:  The URL of the Confluence server, for example
   `https://confluence.example.com`. For Confluence Cloud, use the site URL with
   `/wiki`, for example `https://example.atlassian.net/wiki`. The URL must start
   with `https://`. If it does not, the command stops with an error and does not
   store the token.

`[TOKEN]`
:  The token. Without this argument, the command reads the token from `stdin`.
   If `stdin` is a terminal, the command shows a prompt.

### docbake auth gdoc {#ref-auth-gdoc}

Stores the Google credentials for `publish gdoc`.

~~~text
Usage: docbake auth gdoc [OPTIONS]
~~~

`--service-account <SERVICE_ACCOUNT>`
:  The path of the JSON key file of a Google service account. The command stores
   the key and opens no browser. Without this flag, the command opens a browser
   for the Google consent page.

## docbake dump {#ref-dump}

Prints the include graph of the document. Refer to [Debugging](#debugging).

~~~text
Usage: docbake dump [OPTIONS] <PATH>
~~~

`<PATH>`
:  The root file.

`-b <BASE>`, `--base <BASE>`
:  The base directory, as for `build`.

## docbake parse {#ref-parse}

Prints the syntax tree of each file of the document. Refer to
[Debugging](#debugging). The command has the argument and the flag of `dump`.

~~~text
Usage: docbake parse [OPTIONS] <PATH>
~~~

## Debugging {#debugging}

Two commands and one global flag show how Docbake reads a document. Use them
when a link, a heading ID, or a block gives an incorrect result.

The examples use the `handbook` project of the [Quick start](../quick-start.md).
In the output, `/home/jane/handbook` is the path of the project directory.

### Include graph: dump {#ref-debugging-dump}

The `dump` command prints one block for each file of the document to `stdout`.
The root file is `Document[0]`. A block has three lists:

`includes`
:  Each included file, with the shift of its heading levels and its path.

`headings`
:  Each heading of the file, with its level shift, its ID, and its text.

`rewrites`
:  Each link and each image of the file, with the target that Docbake writes to
   the output.

~~~
$ docbake dump index.md
Document[0] /home/jane/handbook/index.md
  includes:
    NodeRef(cell:5, id:5) -> Document[1] shift=0 target=/home/jane/handbook/first-day.md
  headings:
    NodeRef(cell:2, id:2) shift=0 id=welcome text=Welcome
  rewrites:
    NodeRef(cell:12, id:12) => #first-day

Document[1] /home/jane/handbook/first-day.md
  includes: none
  headings:
    NodeRef(cell:1, id:1) shift=0 id=first-day text=First day
  rewrites:
    NodeRef(cell:33, id:34) => #welcome
    NodeRef(cell:37, id:38) => #tools
~~~

Use this command to find the ID that Docbake gives to a heading. The output also
shows the file that an include block or a link refers to.

### Syntax tree: parse {#ref-debugging-parse}

The `parse` command prints the abstract syntax tree (AST) of the root file and
of each included file to `stdout`. Each node shows its type, its position in the
source (`Pos`), its attributes, and its child nodes. The example shows the first
lines of the output.

~~~
$ docbake parse index.md
== Document[0] /home/jane/handbook/index.md ==
Document {
  Ref: NodeRef(cell:0, id:0)
  Pos: None
  Source: []
  HasBlankPreviousLine: false
  Heading {
    Level: 1
    Ref: NodeRef(cell:2, id:2)
    Pos: 73
~~~

If a table or a fenced div shows as plain text, use this command to see how
Docbake reads the block.

The two commands stop with the exit status 1 on any broken link. This includes a
link in a hidden conditional block and a link to an ID in the same file.

### Progress messages {#ref-debugging-flag}

The global `--debug-dump` flag prints progress messages to `stderr`. The
messages name the root file, the output format, each parsed file, each copied
image, and each written file.

~~~
$ docbake --debug-dump build -f page -i index.md -o out/handbook.html
building index from /home/jane/handbook/index.md as Html
parsing /home/jane/handbook/index.md
parsing /home/jane/handbook/first-day.md
prepared document `index`
wrote out/handbook.html
~~~

For the output formats `pdf`, `typst`, and `docx`, the flag also prints warnings
that a build does not show without it. An example is the error message of a
diagram tool that fails:

~~~
warning: failed to render PlantUml diagram for Typst: ERROR
4
Syntax Error? (Assumed diagram type: sequence)
~~~

## Exit status {#ref-exit-status}

`0`
:  The command was successful.

`1`
:  The command found an error. Docbake prints a line that starts with `Error:`
   to `stderr`. Examples are a broken link, a diagram error in `check` or
   `build`, a file that `fmt --check` must change, and a root file without front
   matter in `meta`. More examples are a file that `translate` failed to
   translate, and a file that `translate --check` shows as missing or stale.

`2`
:  The command line is incorrect. Examples are a flag that does not exist, a
   necessary flag that is missing, and a value that the flag does not accept.
   Docbake prints a line that starts with `error:` to `stderr`.

These cases have the exit status 0:

- `publish gdoc` when a diagram tool fails. Refer to [Build a
  document](cli.md#build) in the chapter Command line.
- `check` and `build` when a link refers to an ID that does not exist in the
  same file. Refer to [Handle broken links](cli.md#cli-broken-links) in the
  chapter Command line.
- `meta` when the key does not exist.
- `translate` when the link check of the target document finds errors or does
  not run. Refer to [Link check of the target
  document](translate.md#translate-link-check) in the chapter Translation.

The commands `serve` and `watch` run until you stop them with `Ctrl+C`.

## Output streams {#ref-streams}

Docbake writes data to `stdout` and messages to `stderr`.

`stdout`
:  The value that `meta` prints, the output of `dump` and `parse`, the diff of
   `fmt --check`, and the list of `translate --check`.

`stderr`
:  All other text: the `check passed` line, the `broken link` lines, the
   `warning:` lines, the `Error:` lines, and the `--debug-dump` messages. This
   stream also gets the messages of `fmt`, `init-theme`, `auth`, `serve`,
   `watch`, `publish`, and `translate`, and the URL that `publish gdoc` prints.

So a script can read the value of `meta` from `stdout`, but it must read the URL
of `publish gdoc` from `stderr`.

## Environment variables {#ref-environment}

Docbake reads these environment variables:

`PATH`
:  Docbake looks in `PATH` for the external tools: `typst`, `plantuml`, `mmdc`,
   `d2`, and `drawio`. Refer to [External tools](../install.md#external-tools)
   in the chapter Installation. The `translate` command also looks in `PATH` for
   `git`, for `sh` for a `$(COMMAND)` form, and for the program of an agent
   translator. Refer to [Agent translator](translate.md#translate-agent) in the
   chapter Translation.

`COLUMNS`
:  The width of the help text when the output is not a terminal. The maximum is
   100 columns. If the variable is not set, the width is 100 columns.

`CONFLUENCE_TOKEN`
:  The Confluence token for `publish confluence`. This variable has priority
   over the token that `auth confluence` stores.

`CONFLUENCE_EMAIL`
:  The email of the Atlassian account for `publish confluence` to Confluence
   Cloud. When Docbake has an email, it uses Basic authentication. This variable
   has priority over the email that `auth confluence --email` stores.

`DOCBAKE_GDOC_CLIENT_ID`, `DOCBAKE_GDOC_CLIENT_SECRET`
:  The ID and the secret of the Google OAuth client for `auth gdoc` and `publish
   gdoc`. These variables have priority over the credentials file.

`GOOGLE_APPLICATION_CREDENTIALS`
:  The path of the key file of a Google service account for `publish gdoc`. This
   variable has priority over the stored Google credentials.

`JAVA_TOOL_OPTIONS`
:  Docbake gives this variable to PlantUML and adds the option
   `-Djava.awt.headless=true` to its value. Use this variable for your Java
   options.

`JAVA_OPTS`
:  Docbake gives this variable to PlantUML without a change.

`XDG_CACHE_HOME`, `XDG_CONFIG_HOME`
:  On Linux, these variables set the parent directory of the artifact cache, of
   the credentials file, and of the translator configuration file. Docbake
   ignores a variable that is not an absolute path.

`ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY`, `NO_PROXY`
:  The `translate` command sends the requests of an API translator through the
   proxy of the first variable with a valid URL, in this order: `ALL_PROXY`,
   `all_proxy`, `HTTPS_PROXY`, `https_proxy`, `HTTP_PROXY`, `http_proxy`.
   Docbake supports only HTTP proxies. If the selected variable has a SOCKS
   proxy URL, Docbake connects directly to the endpoint. `NO_PROXY` lists the
   hosts that do not use the proxy. Refer to [API
   translator](translate.md#translate-api) in the chapter Translation.

Variables of the translator configuration
:  The translator configuration file can name environment variables in `$NAME`
   forms. Docbake reads these variables for the selected translator. Refer to
   [Value substitution](translate.md#translate-substitution) in the chapter
   Translation.

Docbake ignores a `CONFLUENCE_TOKEN`, `CONFLUENCE_EMAIL`,
`DOCBAKE_GDOC_CLIENT_ID`, `DOCBAKE_GDOC_CLIENT_SECRET`, or
`GOOGLE_APPLICATION_CREDENTIALS` variable that is empty. For the use of these
variables, refer to [Environment
variables](publish.md#publishing-credentials-env) in the chapter Publishing.

## Related topics {#command-reference-related}

- [Command line](cli.md) -- the tasks that you do with the commands.
- [Publishing](publish.md) -- the `publish` and `auth` commands.
- [Output formats](formats.md#formats-reproducible) -- reproducible output, the
  `SOURCE_DATE_EPOCH` variable, and the network access of the commands.
