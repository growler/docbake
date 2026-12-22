# docbake

A CLI tool that builds multi-file Markdown documentation into a number of output
formats: single-page HTML, multi-page HTML, PDF (with Typst), DOCX, Confluence,
and Google Docs.

You can run it in a CI pipeline to build and publish documentation.

The [documentation](doc/en/index.md) describes the supported syntax. The
documentation for the latest release is available in these formats:

- HTML site: <https://growler.github.io/docbake/site/>
- Single HTML page: <https://growler.github.io/docbake/page/>
- PDF: <https://growler.github.io/docbake/pdf/>
- DOCX: <https://growler.github.io/docbake/docx/> (the browser downloads the
  file)

## Features

- Output formats: `page`, `site`, `pdf`, `typst`, `markdown`, `docx`
- Diagrams: PlantUML, Mermaid, D2, Typst, DrawIO -- docbake renders them to SVG
  and caches the result
- Themes: the built-in theme `default` and custom themes
- Live reload: the `serve` command rebuilds the document when files change
- Validation: the `check` command validates links and renders all diagrams
- Formatting: the `fmt` command aligns tables and wraps paragraphs
- Publication: publication to Confluence Server through the REST API, and to
  Google Docs

## Installation

On macOS and Linux, install docbake with Homebrew. Homebrew loads formulas only
from trusted taps, so trust the tap first:

```bash
brew trust growler/tap
brew install growler/tap/docbake
```

The formula also installs Typst for PDF output. To install the diagram tools,
add `--with-d2`, `--with-mermaid-cli`, or `--with-plantuml`.

Other ways to install docbake:

- Download a binary from the
  [releases](https://github.com/growler/docbake/releases).
- Build from source with `cargo install docbake`.

## Usage

```bash
# Single-page HTML
docbake build -f page -i doc/en/index.md -o target/doc/output.html

# Multi-page HTML
docbake build -f site -i doc/en/index.md -o target/doc/html

# PDF
docbake build -f pdf -i doc/en/index.md -o target/doc/output.pdf

# Merged Markdown
docbake build -f markdown -i doc/en/index.md -o target/doc/output.md

# DOCX
docbake build -f docx -i doc/en/index.md -o target/doc/output.docx

# Live-reload server
docbake serve -f page -i doc/en/index.md

# Live-rebuild server (use it for PDF)
docbake watch -f pdf -i doc/en/index.md -o output.pdf

# Validate the document (links and diagrams) for a specific profile
docbake check -f html -i doc/en/index.md

# Format a Markdown file or directory
docbake fmt doc/en

# Check the formatting without a write (diff and exit code)
docbake fmt --check doc/en
```

The `-b/--base` flag sets the root directory for absolute paths in includes and
links. The default is the directory of the input file.

## Cross-compilation

`make mac-cross` cross-compiles on a macOS host with `cargo-zigbuild`. It builds
these targets:

- `x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-musl`
- `x86_64-pc-windows-gnu`
- `aarch64-apple-darwin`
- `x86_64-apple-darwin`

## Themes

Export a theme to customize it (the built-in theme is `default` in Docbake 0.3.0
and later):

```bash
docbake init-theme my-theme
```

The theme directory has this structure:

```
my-theme/
  template.html              # Tera template for single-page HTML
  template-multipage.html    # Tera template for multi-page HTML
  template.typ               # Tera template for Typst/PDF
  style.css                  # CSS (inserted as {{ style }})
  theme.puml                 # Theme for PlantUML diagrams
  theme.mmd                  # Theme for Mermaid diagrams
  theme.d2                   # Theme for D2 diagrams
  theme.dark.puml|mmd|d2     # Diagram themes for dark mode
  docx.yaml                  # DOCX style parameters
  theme.yaml                 # Theme parameters for --theme-set
  assets/                    # Static files for the templates
  fonts/                     # Font files for PDF output
```

Select a theme:

- `docbake -t default build ...` -- the built-in theme, by name
- `docbake -t my-theme build ...` -- a local theme directory

Select a theme parameter with `--theme-set KEY=VALUE`. Docbake 0.3.0 and later
have this flag. The built-in theme has the font sets `academic` (the default),
`corporate`, `versatile`, `contemporary`, and `neutral`:

- `docbake --theme-set fonts=corporate build ...` -- the IBM Plex fonts
- `docbake --theme-set web-fonts=bundled build -f site ...` -- HTML output with
  the font files in the output directory

## Publication to Confluence

The `publish confluence` command publishes a document to Confluence Server. Set
the connection parameters in the front matter of the input file or with CLI
flags:

```yaml
---
title: Document title
confluence:
  server: https://confluence.example.com
  space: PROJ
  path:
    - Parent Page            # find the page by title
    - id:12345678            # or by the page content ID
    - Page title
---
```

Each `path` item (and each `--parent` in the CLI) is a page title or a content
ID with the `id:` prefix. The last item is the name of the target page. The
other items are the chain of parent pages.

Use `id:` when the title of a parent page is long or can change.

Docbake supports Confluence Server and Data Center 7.x, and Confluence Cloud.
For Server and Data Center, it uses a Personal Access Token as a Bearer token.
For Cloud, it uses Basic authentication with the account email and an API token,
and `confluence.server` is the site URL with `/wiki`, for example
`https://example.atlassian.net/wiki`.

Docbake reads the token from the `CONFLUENCE_TOKEN` environment variable and the
email from `CONFLUENCE_EMAIL`. If a variable is not set, docbake uses the value
that you stored with `docbake auth confluence [--email <email>] <server>`. The
token owner must have write permission in the target Confluence space.

## Publication to Google Docs

The `publish gdoc` command renders the document as DOCX and uploads it to Google
Drive as a Google Docs document.

Before you use `docbake auth gdoc`, do these steps:

1. In Google Cloud, create an OAuth client of the type "Desktop app".

2. Give the client ID and the client secret to docbake. Use one of these
   methods:

   - Set the `DOCBAKE_GDOC_CLIENT_ID` and `DOCBAKE_GDOC_CLIENT_SECRET`
     environment variables.
   - Add the `client_id` and `client_secret` keys to the `gdoc` section of the
     credentials file `<config-dir>/docbake/credentials.json`.

   If both are set, the environment variables take precedence.

3. Run `docbake auth gdoc`. Docbake opens a browser for OAuth consent and stores
   the refresh token.

For CI/CD, use `docbake auth gdoc --service-account <key.json>` to store a
service account key.

## CI/CD

The docbake repository is also a GitHub Action. The action downloads the release
binary, installs the diagram tools that you select, runs `docbake check`, and
then runs `docbake build`. It runs only on Linux x64 runners.

This workflow builds a PDF file on each push to `main` and on each pull request,
and stores the file as a workflow artifact:

```yaml
name: Docs

on:
  push:
    branches: [main]
  pull_request:

jobs:
  pdf:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - id: docbake
        uses: growler/docbake@v0.5.0
        with:
          format: pdf
          input: handbook/index.md
          output: out/handbook.pdf
          plantuml: true
          d2: true
      - uses: actions/upload-artifact@v7
        with:
          name: handbook-pdf
          path: ${{ steps.docbake.outputs.output }}
```

The chapter [GitHub Action] of the user guide has more workflows (GitHub Pages,
Confluence) and describes each input of the action.

[GitHub Action]: https://growler.github.io/docbake/site/builder/github-action.html

## Agent skill

The `docbake-docs` skill teaches a coding agent the docbake Markdown syntax and
the `check` and `fmt` commands. The skill is in `skills/docbake-docs/`. It uses
the [Agent Skills](https://agentskills.io) format.

Install the skill in Claude Code as a plugin:

```text
/plugin marketplace add growler/docbake
/plugin install docbake-docs@docbake
```

Install the skill for other agents (Codex, Cursor, OpenCode, and others) with
the [skills](https://github.com/vercel-labs/skills) CLI:

```bash
npx skills add growler/docbake
```

To install the skill manually, copy `skills/docbake-docs/` to the skills
directory of the agent, for example `~/.claude/skills/docbake-docs/`.

## Special thanks

Special thanks to Yusuke Inuzuka ([@yuin](https://github.com/yuin)), the author
of [rushdown](https://github.com/yuin/rushdown). Docbake uses rushdown and its
extension crates to parse and render Markdown. The predecessor of docbake,
written in Go, used [goldmark](https://github.com/yuin/goldmark) by the same
author.
