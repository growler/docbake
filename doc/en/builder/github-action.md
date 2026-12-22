# GitHub Action {#github-action}

The Docbake repository is also a GitHub Action. A workflow in your repository
uses the action to validate and build a document in continuous integration (CI),
for example on each push. This chapter gives complete workflows and describes
each input of the action.

The action does these steps:

1. It makes sure that the runner is Linux x64.
2. It downloads the Docbake release binary and compares its SHA-256 checksum
   with the `SHA256SUMS` file of the release.
3. It installs the diagram tools that you select.
4. It runs `docbake check`. This step fails on broken links and on diagrams that
   the tools cannot render.
5. It runs `docbake build`.

The action runs only on Linux x64 runners, for example `ubuntu-latest`. On any
other runner, the action stops with an error.

The examples build the `handbook` project of the [Quick
start](../quick-start.md). The project is the directory `handbook` of the
repository. The examples use the release tag `v0.6.0`. Replace it with the
release tag that you use.

## Build a PDF file {#github-action-pdf}

This workflow builds a PDF file on each push to `main` and on each pull request.
Then it stores the file as a workflow artifact.

~~~yaml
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
        uses: growler/docbake@v0.6.0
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
~~~

The `output` output of the action is the value of the `output` input. Give a
file name in `output`, so that the next step gets the path of the PDF file.

## Publish a site to GitHub Pages {#github-action-pages}

This workflow builds the document in the `site` output format and deploys it to
GitHub Pages. The Docbake repository publishes this guide in the same way.

~~~yaml
name: Pages

on:
  push:
    branches: [main]
  workflow_dispatch:

concurrency:
  group: pages
  cancel-in-progress: false

permissions:
  contents: read

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: growler/docbake@v0.6.0
        with:
          format: site
          input: handbook/index.md
          output: site
          plantuml: true
          d2: true
      - uses: actions/configure-pages@v6
      - uses: actions/upload-pages-artifact@v5
        with:
          path: site

  deploy:
    needs: build
    runs-on: ubuntu-latest
    permissions:
      pages: write
      id-token: write
    environment:
      name: github-pages
      url: ${{ steps.deployment.outputs.page_url }}
    steps:
      - id: deployment
        uses: actions/deploy-pages@v5
~~~

Before the first run, do these steps in the settings of the repository:

1. Open the "Pages" settings.
2. Set the source to "GitHub Actions".

GitHub Pages shows the file `index.html` as the start page. The `site` format
writes the root file to `index.html`. Refer to [Site](formats.md#formats-site)
in the chapter Output formats.

## Publish to Confluence from a workflow {#github-action-publish}

The action has no input for the `publish` commands. Use the action to install
Docbake and the diagram tools. Then run `publish` in a `run` step, and give the
token to this step as a secret.

~~~yaml
name: Publish

on:
  release:
    types: [published]

jobs:
  confluence:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: growler/docbake@v0.6.0
        with:
          format: page
          input: handbook/index.md
          output: out/handbook.html
          plantuml: true
          d2: true
      - run: docbake check -f confluence -i handbook/index.md
      - run: docbake publish confluence -i handbook/index.md
        env:
          CONFLUENCE_TOKEN: ${{ secrets.CONFLUENCE_TOKEN }}
~~~

The check step of the action does not use the `confluence` profile, so the
workflow runs `check -f confluence` in a separate step. The front matter of the
root file sets the target page. Refer to [Confluence](publish.md#confluence) in
the chapter Publishing.

For Google Docs, write the key file of a service account to a file in a step.
Then set the `GOOGLE_APPLICATION_CREDENTIALS` variable of the `publish gdoc`
step to the path of this file. Refer to [Authenticate with a service
account](publish.md#publishing-gdoc-service-account) in the chapter Publishing.

## Inputs {#github-action-inputs}

Three inputs are necessary:

`input`
:  The root file.

`output`
:  The output file or the output directory. Refer to [Select the output
   path](cli.md#cli-output-path) in the chapter Command line.

`format`
:  The output format: `page`, `site`, `pdf`, `typst`, `markdown`, or `docx`.

The other inputs have defaults:

`base`
:  The base directory. The default is the directory of the root file. Refer to
   [Base directory](../document.md#base-dir) in the chapter Document structure.

`theme`
:  A theme name or a theme directory. The default is the built-in theme. Refer
   to [Themes](themes.md#themes-select).

`check`
:  When the value is `true`, the action runs `docbake check` before the build.
   The default is `true`.

`version`
:  The release tag of Docbake to download, for example `v0.6.0`. The default is
   the tag in the `uses:` line.

`binary`
:  The path of a `docbake` binary on the runner. When you set this input, the
   action does not download Docbake.

`plantuml`, `d2`, `typst`, `drawio`, `mermaid`
:  When the value is `true`, the action installs this tool. The default is
   `false`. When `format` is `pdf`, the action always installs Typst. When
   `format` is `docx`, the action always installs the Mermaid CLI.

### The check step {#github-action-check}

The action runs `check` with the profile of the `format` input: `html` for
`page` and `site`, `pdf` for `pdf` and `typst`, `docx`, or `markdown`. Refer to
[Profiles](../markdown/conditional.md#format-profiles) in the chapter
Conditional content.

Keep the `check` input set to `true`. The check step finds broken links and
diagram errors before the build starts. The `build` command also makes the
workflow fail when a diagram does not render. Refer to [Build a
document](cli.md#build) in the chapter Command line.

### The Docbake version {#github-action-version}

The action downloads the file `docbake-linux-amd64.tar.gz` from the release with
the tag of the `version` input. If the input is empty, the action uses the tag
in the `uses:` line.

The tag must have the form `vX.Y.Z`. If the `uses:` line refers to a branch or
to a commit, set the `version` input:

~~~yaml
- uses: growler/docbake@main
  with:
    version: v0.6.0
    format: page
    input: handbook/index.md
    output: out/handbook.html
~~~

To use a binary that an earlier step of the job built or downloaded, set the
`binary` input.

## Outputs {#github-action-outputs}

`output`
:  The path of the build output. This is the value of the `output` input.

## Diagram tools {#github-action-tools}

Select the tools for the diagram types that the document contains:

- PlantUML diagrams need `plantuml: true`. PlantUML needs Java on the runner.
  GitHub-hosted Ubuntu runners have Java.
- D2 diagrams need `d2: true`.
- Typst diagrams need `typst: true`, or the `pdf` output format.
- Draw.io diagrams need `drawio: true`. The action installs Draw.io and Xvfb
  with `sudo apt-get`, and Draw.io runs in a virtual display.
- Mermaid diagrams need no input for the output formats `page`, `site`, `pdf`,
  and `typst`. The `docx` output format renders Mermaid diagrams only with the
  Mermaid CLI (`mmdc`). When `format` is `docx`, the action installs the Mermaid
  CLI with `npm`. The runner must have Node.js 22.13 or later. GitHub-hosted
  Ubuntu runners have Node.js. To install it for a `publish gdoc` step, or for a
  theme with the default value `svg` of the `mermaid` theme parameter, set
  `mermaid: true`. Refer to [Mermaid CLI](../install.md#install-mermaid) in the
  chapter Installation.

The action installs fixed versions of the tools: PlantUML 1.2026.10, D2 0.9.0,
Typst 0.15.1, Draw.io 32.7.4, and Mermaid CLI 12.2.0.

The action installs no fonts. PlantUML and Mermaid measure the text with the
fonts of the runner. Refer to [Fonts for diagrams](../install.md#diagram-fonts)
in the chapter Installation.

The action has no input for the artifact cache. Each run on a new runner renders
all diagrams.

## More Docbake commands in a job {#github-action-more-commands}

The action has inputs only for the flags `-f`, `-i`, `-o`, `-b`, and `-t`. It
has no inputs for `--theme-set`, `--meta`, or `--broken-links`.

The action adds `docbake` and the installed tools to `PATH` for the later steps
of the job. So a `run` step can use all flags and all commands. This example
builds the site with the action and then adds a PDF file to the site:

~~~yaml
steps:
  - uses: actions/checkout@v7
  - uses: growler/docbake@v0.6.0
    with:
      format: site
      input: handbook/index.md
      output: site
      typst: true
  - run: docbake check -f pdf -i handbook/index.md
  - run: docbake build -f pdf -i handbook/index.md -o site/handbook.pdf
~~~

## Other CI systems {#github-action-other-ci}

On another CI system, run the same two commands as the action: `docbake check`,
then `docbake build`. The job needs `docbake` and the diagram tools of the
document in `PATH`. Refer to [External tools](../install.md#external-tools) in
the chapter Installation.

This GitLab CI/CD job downloads the release binary for Linux x64, compares the
checksum, and builds the document in the `site` output format. The job needs
`curl`, `sha256sum`, and `tar` in its image.

~~~yaml
docs:site:
  stage: build
  variables:
    DOCBAKE_URL: https://github.com/growler/docbake/releases/download/v0.6.0
  before_script:
    - curl -fsSLO "$DOCBAKE_URL/docbake-linux-amd64.tar.gz"
    - curl -fsSLO "$DOCBAKE_URL/SHA256SUMS"
    - grep ' docbake-linux-amd64.tar.gz$' SHA256SUMS | sha256sum -c -
    - tar xzf docbake-linux-amd64.tar.gz
  script:
    - ./docbake check -f html -i handbook/index.md
    - ./docbake build -f site -i handbook/index.md -o public
  artifacts:
    paths:
      - public/
~~~

For a PDF file, install Typst in the job and use `check -f pdf` and `build -f
pdf`. To publish to Confluence, set the `CONFLUENCE_TOKEN` variable in the CI/CD
settings and run `docbake publish confluence`. For Confluence Cloud, also set
the `CONFLUENCE_EMAIL` variable.

## Related topics {#github-action-related}

- [Command line](cli.md) -- the `check` and `build` commands that the action
  runs.
- [Publishing](publish.md) -- the `publish` commands and the credentials.
- [Installation](../install.md#external-tools) -- the external tools for PDF
  output and for diagrams.
