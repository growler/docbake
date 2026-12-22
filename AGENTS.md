# AGENTS.md

Agent instructions for docbake

## North start

Single-binary multi-platform CLI tool (`docbake`) that compiles multi-file
Markdown documentation into single-page HTML, multi-page HTML, DOCX, or PDF (via
Typst), or publish the compiled document to Confluence or Google Docs.

## Key Architecture

- **Entrypoint**: `src/main.rs` → `docbake::run()` (in `src/lib.rs`)
- Cargo feature `cli` (`Cargo.toml`): the default feature. It enables the CLI
  modules (`cli`, `build`, `serve`, `watch`, `publish`, `translate`, the
  renderers, `fmt::command`, and others), the CLI items of `lib.rs`, and the
  crates that only they use. The binary target has `required-features =
  ["cli"]`. Without the feature, only the library builds. In this build, the
  modules that are always on and not public have `allow(dead_code)` in `lib.rs`,
  and the test build also compiles `render_typst`, `render_markdown`,
  `fmt::discovery`, `theme`, and the built-in Mermaid renderer of `diagram` for
  the tests of `graph`, `fmt`, `diagram`, and `labels`. For the test build,
  `include_dir`, `mermaid-rs-renderer`, and `tera` are also dev-dependencies.
  The library build without `cli` does not have the module `theme`. From
  `themes/`, it embeds only `themes/default/labels.yaml` (`include_str!` in
  `src/labels.rs`), and the caller supplies the other theme data, for example
  the diagram themes (`DiagramThemes`). The theme fonts and the `Theme`
  functions that copy theme files or fonts (`copy_assets_to`,
  `copy_parameter_assets_to`, `font_dir`, `export_to`, `logo_asset`) are only in
  the build with `cli`.
- **Font packages** (`theme-fonts/default/<set>/`): the cargo packages
  `docbake-fonts-<set>`, one for each font set of the default theme. They are
  members of the workspace in the root `Cargo.toml` and optional dependencies
  of `docbake` under the feature `cli`, so the package `docbake` holds no font
  file. A font package has no dependency. Its API is `pub static FILES:
  &[(&str, &[u8])]` (`src/lib.rs`): the name and the content of each `.ttf`
  and `LICENSE-*.txt` file. A unit test compares the names with the files in
  the directory. In the root directory, `cargo build`, `cargo test`, and
  `cargo clippy` select only `docbake`; `--workspace` selects all packages.
- **Library API** (`src/lib.rs`): the public modules `markdown`, `conditional`,
  `labels`, `fmt`, `structure`, `debug`, `graph`, `html`, `diagram`, and
  `cache` have `#[doc(hidden)]`. The crate root re-exports `rushdown` and its plugin crates
  (`rushdown_footnote`, `rushdown_meta`, `rushdown_definition_list`,
  `rushdown_fenced_div`, `rushdown_link_attribute`), also with `#[doc(hidden)]`.
  Without `cli`, the fmt printing path (the caption warnings), the Markdown
  printer of the graph output, and the diagram printing path
  (`diagram::report_failure`, `diagram::take_failures`, and the `FAILURES`
  counter) have `#[cfg(any(feature = "cli", test))]`. The library entry point of
  `graph` is `prepare_quietly`: it returns the broken links as `LinkDiagnostic`
  values and prints nothing. `PrepareOptions::asset_prefix` is the text before
  the base-relative path of each local asset target (default `ASSET_DIR` and
  `/`, that is `static/`). Without `cli`, the CLI-only graph functions
  (`prepare_document`, `prepare_document_with_options`, the dump functions) have
  `#[cfg]`. The library entry point of `html` is `render_body`
  (`src/html/body.rs`): it renders the body of a `PreparedDocument` and returns
  the HTML, the footnote list in a separate string, and the diagrams that did
  not render as `DiagramDiagnostic` values. It prints nothing. `render_body`
  applies the caller extensions (`BodyExtension`) after the docbake renderers,
  with the `Rc<RenderState>` of the page, so a caller renderer replaces the
  docbake renderer of the same node kind. `DiagramHtml::Caller` adds no
  `Diagram` renderer. `html` re-exports `Cache`, `DiagramThemes`,
  `MermaidHtmlMode`, and `DiagramDiagnostic`. With `FootnoteHtml::EndnotesWithInlineBodies`, `render_body`
  renders the inline body of each referenced footnote definition one time
  before the body (paragraphs only, `<br>` between them, `id` attributes
  removed, a nested footnote reference as its `<sup>` only) and writes it as
  `<span class="footnote-body" hidden>` after each reference in
  `RenderedBody::html`; `RenderedBody::footnotes` is the same in both modes.
  `MermaidHtmlMode::ClientSide` writes the diagram source and the Mermaid
  script, and `MermaidHtmlMode::Svg` writes inline SVG through `render_diagram`
  and does not set `RenderedBody::has_mermaid`. With
  `DiagramHtml::Inline::dark_themes`, `render_body` writes a light and a dark
  copy of each inline SVG diagram.
  The library entry point of `diagram` is `render_diagram`
  (`src/diagram/render.rs`): it applies the theme text of a `DiagramRequest`,
  runs the diagram tool, and returns the SVG, PNG, or PDF bytes. PDF is
  available for Draw.io and Mermaid only. Without `cli`, a Mermaid SVG needs
  `mmdc`, because the built-in renderer is not in the build.
- **CLI** (`src/cli.rs`): subcommands `build`, `dump`, `meta`, `parse`, `serve`,
  `watch`, `check`, `fmt`, `translate`, `init-theme`, `publish`, `auth`. Uses
  clap derive.
- **Core** (`src/lib.rs`): orchestration — `run()`, `build_command()`, output
  path resolution.
- **Graph** (`src/graph/`): document graph construction from `:::include`
  fenced-div directives, heading ID assignment, link rewriting, footnote
  collection. All tests live in `src/graph/mod.rs`.
- **HTML renderer** (`src/render_html.rs`): single-page HTML via `rushdown` HTML
  renderer + Tera templates. For each diagram that does not render, the HTML
  diagram renderer adds a failure record to `RenderState`.
  `RenderState::take_diagram_diagnostics` removes the records and returns them
  as `DiagramDiagnostic` values. After the render of each page,
  `build_html_document` (`src/html_page/mod.rs`) and the multi-page build
  (`src/html_site/build.rs`) print them with `diagram::report_failure`, which
  also counts them for `build`. `build_html_document` renders the body with
  the crate-private `render_body_with_diagnostics` (`src/html/body.rs`),
  which also returns the diagnostics with an error, so the diagnostics are
  printed before the error. Then it adds the footnote list after the body
  and runs the Tera step.
- **HTML multi-page** (`src/render_html_multi.rs`): multi-page HTML output.
- **Language set** (`src/languages.rs`): `build -f page|site` with several `-i`
  roots. `build_language_set_command` (`src/lib.rs`) plans each root (language
  code = primary subtag of `lang`, lowercase; a repeated code is an error),
  builds each into `<out>/<code>/`, and writes `<out>/index.html`, a redirect to
  the first language. Templates get `lang_code` and `languages` (`{code, tag,
  label, href, current, exact}`); `exact` is false when the other language has
  no page with the same path (`href` then goes to its root page). `serve` and
  `watch` take one root only.
- **Typst/PDF renderer** (`src/render_typst.rs`): emits `.typ` markup, then
  shells out to external `typst compile` to produce PDF. **`typst` must be
  installed on PATH.**
- **DOCX renderer** (`src/docx/`): DOCX for `build -f docx` and `publish gdoc`,
  uses `docx-rs`. `mod.rs` holds `DocxRenderer` and `render`; one file for each
  element group (blocks, inline, tables, admonitions, media, title page, header
  and footer, TOC, numbering) and the parallel diagram prefetch.
- **Theme** (`src/theme.rs`): loads theme from a directory or embedded default.
  Convention-based file names.
- **Labels** (`src/labels.rs`): the words that docbake adds to the output
  (admonition default titles, caption words, `version`, `contents`, HTML
  template text). `Theme::labels(lang)` resolves them from `labels.yaml` of the
  theme and of the embedded default theme; `lib.rs`, `serve.rs` and `publish.rs`
  resolve once per build from `document_lang` and pass `Labels` to the renderers
  and to `build_template_context` (Tera `labels`).
- **Build helpers** (`src/build.rs`): template context building, asset copying,
  Typst compilation.
- Markdown parser (`src/markdown.rs`): parser construction (`markdown_parser`)
  and the AST helpers of definition lists and table cells. It re-exports the
  public Markdown helpers (`split_front_matter`, `heading_text`,
  `detect_caption_prefix`, `Diagram`, `diagram_type_for_path`,
  `is_admonition_title_heading`, `admonition_type`). The definition list helpers
  are only in the build with `cli` and in test builds.
- Debug output (`src/debug.rs`): `DebugDumper`, which writes debug messages to
  stderr when `--debug-dump` is set.
- Structure check (`src/structure.rs`): `structure`, which compares the
  headings, anchors, code blocks, inline code, link and image targets, fenced
  divs, tables, and captions of a target file with its source file and gives a
  `Finding` for each difference. It does not use `translate`.
- **Translation** (`src/translate/`): the `translate` command. `mod.rs` holds
  `run` and the pipeline of one file; `state.rs` (file states, selection,
  orphans), `front_matter.rs`, `blob.rs` (git blobs, baseline), `glossary.rs`,
  `config.rs` (translator configuration), `task.rs` (task text), `api.rs` (tool
  loop of an OpenAI-compatible API), `agent.rs` (agent process, directory
  state), `verify.rs` (linked file, preservation, and glossary checks of a
  target file), `pin.rs` (explicit IDs that keep the linked automatic IDs of
  headings and captions).

## Markdown Engine

Uses `rushdown` (crates.io) — **not** `pulldown-cmark` or `comrak`. The rushdown
extension crates (`rushdown-footnote`, `rushdown-highlighting`, `rushdown-meta`,
`rushdown-definition-list`, `rushdown-fenced-div`, `rushdown-link-attribute`)
each have their own API. Consult crate docs or existing usage in
`src/markdown.rs` before adding features.

The crate implements a number of own rushdown extensions:
`src/bracketed_span.rs`, `src/caption.rs` and `src/diagram.rs`.

## CLI Usage

```bash
cargo build                          # build the tool
cargo test                           # run tests

# Build a document
cargo run -- build -f page -b doc -i doc/en/index.md -o target/doc-out/builder.html
cargo run -- build -f pdf -b doc -i doc/en/index.md -o target/doc-out/builder.pdf
cargo run -- build -f site -b doc -i doc/en/index.md -o target/doc-out/builder
cargo run -- build -f docx -b doc -i doc/en/index.md -o target/doc-out/builder.docx

# With a custom theme
cargo run -- -t my-theme build -f page -i doc/en/index.md -o target/out.html

# Export default theme for customisation
cargo run -- init-theme my-theme

# Debug/development
cargo run -- dump doc/en/index.md        # dump the include-graph
cargo run -- parse doc/en/index.md       # dump parsed AST

# Translate a document (translator from the configuration file)
cargo run -- translate -b doc --lang ru-RU doc/en/index.md doc/ru
cargo run -- translate -b doc --lang ru-RU --check doc/en/index.md doc/ru
```

### CLI Flags

Global: `--debug-dump`, `-t/--theme <dir>`, `--theme-set KEY=VALUE`
(repeatable), `--cache <dir>`, `--no-cache`

Build: `-f/--format <page|site|pdf|typst|markdown|docx>`, `-i/--input
<file.md>...` (several roots: language set, `page`/`site` only), `-o/--output
<target>`, `-b/--base <dir>`

Translate: `--lang <TAG>` (required; the clap parser rejects a tag that is not
valid, status 2), `-b/--base <dir>`, `--translator <name>`, `--translator-config
<file>`, `--file <path>` (repeatable), `--force`, `--full`, `--check`,
`--touch` (writes the current source hash into the stale target files and does
not translate; a clap conflict with `--check`, `--force`, and `--full`);
arguments `<SOURCE-INDEX> <TARGET-DIR>`. Without `--translator-config`, the file
is `docbake/translate.yaml` in `dirs::config_dir()`. User documentation is in
`doc/en/builder/translate.md`.

Lint and test with Rust defaults: `cargo fmt --check`, `cargo clippy --workspace
--all-targets -- -D warnings`, `cargo test --workspace`. `--workspace` adds the
font packages. Lint and test the library without the `cli` feature: `cargo
clippy --no-default-features --all-targets -- -D warnings`, `cargo test
--no-default-features`.

## CI/CD

GitHub Actions workflows are in `.github/workflows/`:

- `ci.yml` runs on each push to `main` and on each pull request. It runs fmt and
  clippy (warnings are errors), tests on Linux and macOS, `cargo check` with the
  MSRV toolchain, and a build for each release target. Clippy and the tests run
  with the default features for the workspace, and with `--no-default-features`
  for `docbake` only. The `action` job runs the local action (`uses: ./`) with a
  debug build to make the PDF of `doc/en/index.md`.
- `release.yml` runs when a `vX.Y.Z` tag is pushed. It checks that the tag
  matches the `Cargo.toml` version, builds release binaries on native runners
  (`x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` on
  `ubuntu-24.04-arm`, `aarch64-apple-darwin`, `x86_64-apple-darwin`,
  `x86_64-pc-windows-msvc`), creates a GitHub release with the archives and
  `SHA256SUMS`, and publishes the workspace packages to crates.io: the font
  packages, then `docbake`. The crates.io job reads the crates.io index and
  skips each version that is there, so a new run continues after a partial
  publish. An index status other than 200 and 404 stops the job. The job uses
  the `crates-io` environment and the `CARGO_REGISTRY_TOKEN` secret. The token needs
  the scopes `publish-new` and `publish-update` for `docbake` and
  `docbake-fonts-*`. The `homebrew`
  job runs `.github/homebrew/formula.sh <version> SHA256SUMS` to write
  `Formula/docbake.rb` and pushes it to the tap repository
  `growler/homebrew-tap` (`brew install growler/tap/docbake`). It uses the
  `HOMEBREW_TAP_KEY` secret. This secret is the private half of a deploy key
  with write access on the tap repository.
- `pages.yml` runs when a `vX.Y.Z` tag is pushed, or by hand. It runs the local
  action with a debug build and all diagram tools to build `doc/en/index.md`
  with `-f site -b doc` into `target/action/site` (a test of the action only).
  Then it runs `docbake build` with the installed tools for the language set
  `doc/*/index.md` as `site` (`site/<code>/`) and `page` (`page/<code>/`), as
  `pdf` for each language, and for `doc/en/index.md` as `docx`. The PDF files
  are `pdf/docbake-user-guide.<ver>.<code>.pdf` (`<code>` is the `doc/`
  subdirectory name); `--meta pdf.<code> ../../pdf/...` links each language of
  the site and page to its PDF. The DOCX file is
  `docx/docbake-user-guide-<ver>.docx`, with `<ver>` from `Cargo.toml`.
  `pdf/index.html`, `docx/index.html`, and the root `index.html` are redirects
  to the English PDF, the DOCX file, and `site/`. It deploys the result to
  GitHub Pages at <https://growler.github.io/docbake/>. Pages source is "GitHub
  Actions", and the `github-pages` environment allows deployment from `v*` tags.

`action.yml` in the repository root is a composite GitHub Action for other
repositories (`uses: growler/docbake@vX.Y.Z`). It runs only on Linux x64. It
downloads `docbake-linux-amd64.tar.gz` for the tag in `github.action_ref` (or
the `version` input) and verifies it against `SHA256SUMS`; the `binary` input
skips the download. It installs the opt-in diagram tools (PlantUML, D2, Typst,
Draw.io through `xvfb-run`, and the Mermaid CLI through `npm`; Typst is always
installed for `pdf`, the Mermaid CLI for `docx`), runs `docbake check`, then
`docbake build`. `docbake build` prints a warning for each diagram that fails,
writes the output, and exits 1. Diagram tool versions are pinned in the `env` of
the "Install diagram tools" step. User documentation is in
`doc/en/builder/github-action.md`.

## Constraints

- **MSRV: Rust 1.91** (set in `Cargo.toml`).
- PDF output requires the `typst` binary on PATH — it is invoked as a
  subprocess.
- Document content is in English (`doc/en/`). The tool itself is
  language-agnostic.
- `doc/` is user-facing documentation for document writers on how to use this
  system — not test fixtures or sample data. Treat it as product content.

## Theme System

Themes are directories with files named by convention:

```
theme-dir/
  template.html              # Tera template for single-page HTML
  template-multipage.html    # Tera template for multi-page HTML
  template.typ               # Tera template for Typst/PDF
  style.css                  # CSS (auto-injected as {{ style }} in HTML templates)
  theme.puml                 # PlantUML theme (inserted after @start* in diagrams)
  theme.mmd                  # Mermaid theme (prepended to diagrams)
  theme.d2                   # D2 theme (prepended to diagrams)
  theme.dark.puml|mmd|d2     # Optional dark-variant diagram themes
  docx.yaml                  # DOCX style parameters (page, fonts, colours, styles)
  labels.yaml                # Words docbake adds to the output, per language
  theme.yaml                 # Theme parameters (`--theme-set KEY=VALUE`)
  assets/                    # Static files referenced by templates
  fonts/                     # Font files, given to Typst with --font-path
```

Embedded themes are bundled from `themes/` via `include_dir`. The directory
`fonts/<set>/` of an embedded theme `<name>` is in the font package
`theme-fonts/<name>/<set>/`, which only the build with the `cli` feature embeds.
The table `EMBEDDED_THEME_FONTS` (`src/theme.rs`) refers to `FILES` of each font
package, and a new font set needs an entry in it. The `Theme` functions show
these files as the `fonts/` directory of the embedded theme: `init-theme` writes
them to `fonts/`, and a parameter asset path below `fonts/` copies from them.
Current built-in: `default`. Use `init-theme` to
export a selected theme for customisation.

`theme.yaml` has `parameters: {<key>: {default, values}}`. `values` is a list of
names or a map name -> fields. `Theme::parameters()` builds the `theme`
namespace of the Tera context: `theme.<key>` is the fields of the selected value
plus `name`. Dashed keys need `theme["web-fonts"]` in Tera. The `assets` field
of a value lists theme-relative paths (rendered with Tera against `theme`); HTML
outputs (page/site/serve/watch) copy them to `assets/<path>`
(`Theme::copy_parameter_assets_to`). `--theme-set` errors on a malformed pair,
an unknown key or value, or a theme without `theme.yaml`. `docx.yaml` is
rendered with Tera against `theme` before parsing; a custom theme without
`docx.yaml` uses the default theme file rendered with the default theme's
parameter defaults. `theme.puml`, `theme.mmd` and `theme.d2` are also rendered
with Tera against `theme` (whole file, comments included), then comment-only
lines are stripped (`'`, `#`, `%%` except `%%{` directives).
`Theme::diagram_themes(DiagramVariant)` reads the light files for `Light` and
the optional `theme.dark.*` files for `Dark`, with the same Tera and comment
rules. A missing dark file gives no theme text for that tool. The HTML outputs
and `check -f html` read the `Dark` files only with `diagram-variants=both`; the
other CLI outputs use `Light`. A different `--theme-set` gives new cache entries
for the diagram types whose theme file uses the parameter. `render_diagram`
hashes a key version (`CACHE_KEY_VERSION`) and all fields of the request except `source_path`. The
HTML outputs and `check -f html` (`diagram::render_html_svg`) use this key, for
Mermaid also (HTML output renders Mermaid only with `mermaid=svg`). The cache
does not keep the result of the built-in Mermaid renderer for this key. `Cache`
and its clones keep the keys of the failed `mmdc` SVG renders in memory
(`Cache::mark_failed`), so one process starts `mmdc` one time for such a diagram,
and each new process starts it again. A running `serve` uses a repaired `mmdc`
for these diagrams only after a restart. All
outputs and `check` formats use it for PlantUML, D2, and Typst SVG
(`diagram::render_text_svg`); the PDF output embeds the source of a Typst
diagram. For Mermaid, the `check` formats other than `html` and the PDF,
DOCX, and Confluence outputs use the themed source as the key; the PDF output
adds the `mmdc` configuration. For Draw.io, these outputs and the `check`
formats other than `html` use the file content and the page. The other PNG of
DOCX uses the themed source.
`init-theme` exports files unrendered; with `--theme-set` it rewrites only the
`default:` line of each given parameter in the exported `theme.yaml`
(`set_parameter_defaults`; a parameter in flow style is an error).

`labels.yaml` maps a language tag to label keys (the fields of
`labels::Labels`). For each key the lookup order is: theme full tag, theme
primary subtag, default full tag, default primary subtag, default `en`; tags
compare without case. A theme without the file uses the default file. An unknown
key, an empty value, or an invalid tag is an error; a language that neither file
has prints a warning. The HTML renderer writes `<p class="admonition-title">`
with the label for an admonition without a heading.

The `default` theme has the parameters `fonts` (`academic` (default): PT
Serif/Sans/Mono; `corporate`: IBM Plex; `versatile`: Source Serif 4, Source Sans
3, Source Code Pro; `contemporary`: Literata, Inter, Fira Code; `neutral`: Noto
Serif, Noto Sans, Noto Sans Mono) and `web-fonts` (`cdn` (default): Google Fonts
link; `bundled`: copies `fonts/<set>/` to `assets/fonts/<set>/` and emits
`@font-face` rules). Font files are static TTF named
`<role>-<weight>-<style>.ttf` in `theme-fonts/default/<set>/` with one
`LICENSE-<family>.txt` per family. Roles: PDF body serif, headings sans; HTML
and DOCX body sans; code mono. PDF builds pass `--font-path` (the embedded
`fonts/` tree is written to a temp dir; a custom theme uses `<theme>/fonts`).
`-f typst` does not write the theme fonts. DOCX does not embed fonts. Typst also
searches the system fonts (no `--ignore-system-fonts`), so an installed font of
the same family can replace or add to the bundled files. PlantUML and Mermaid
measure text with the installed system fonts.

Template context variables are documented in comments at the top of each default
template file.

The `search` parameter of the default theme (`on` (default), `inline`, `off`)
controls the search. With `on`, page/site/serve write the index once per output
root to `assets/search-index.js` (`search_index::output_search_index`; a script
that sets `window.DOCBAKE_SEARCH_INDEX`, so it loads from `file://` pages too)
and set Tera `search_index` to that path. The templates load the index and
Fuse.js when the search field gets the focus. With `inline`, Tera
`search_index_data` is the JSON (each `<` as `\u003c`, so `</script>` in the
text is safe), each page holds it, and Fuse.js loads in `<head>`. Rust reads
`theme.search.name` (`search_index::search_placement`); a theme without the
parameter gets `on`.

The `footnotes` parameter of the default theme (`endnotes` (default),
`sidenotes`) controls the HTML footnotes. Rust reads `theme.footnotes.name`
(`html_page::footnote_html`); a theme without the parameter, or with another
value, gets endnotes. Page, site, serve, and watch read it; the other formats
ignore it. With `sidenotes`, a `<span class="footnote-body" hidden>` with the
inline body follows each footnote reference (`html::FootnoteHtml`). The page
renderer (`html/body.rs`) and the site renderer (`html_site/renderer_hooks.rs`)
share the body and span helpers of `html/body.rs`. The footnote list stays in
both modes. The sidenote CSS is a Tera block in the second `<style>` of both
templates (page from 85em, site from 100em; a span in `.table-wrap` stays
hidden). `style.css` has no sidenote rule, so endnotes output does not change.

The `mermaid` parameter of the default theme (`client` (default), `svg`) selects
the `MermaidHtmlMode` of the page, site, serve, and watch outputs. Rust reads
`theme.mermaid.name` (`html_page::mermaid_html_mode`); a theme without the
parameter, or with another value, gets `client`. The other formats ignore it. The
style rules in an `mmdc` SVG use the `id` of its `<svg>` element as their scope.
Thus `render_diagram` gives `mmdc` an `id` from the hash of the themed source
(`--svgId`, mermaid-cli 10.9.0 or later). `apply_mermaid_theme` puts the theme
after the YAML front matter of the source, and adds no theme when the source has
`%%{init`, the front matter key `config`, or indented front matter.

The `diagram-variants` parameter of the default theme (`light` (default),
`both`) controls the copies of each inline SVG diagram in the page, site, serve,
and watch outputs. Rust reads `theme["diagram-variants"].name`
(`html_page::has_dark_diagrams`); a theme without the parameter, or with another
value, gets light copies only. With `both`, `diagram::render_html_svg` also
renders the `Dark` variant with a transparent background, and the HTML diagram
renderer writes `<div class="diagram-light">` and `<div class="diagram-dark">`.
`diagram/svg_ids.rs` adds the prefix `light-` or `dark-` to the ids of each copy
and to the references to them, after the cache. The light copy has a prefix
also, because `url(#id)` in a diagram with one copy must not find a hidden copy
of another diagram. It is a prefix, because Mermaid 12 has style rules on the
end of an id (`[id$="-arrowhead"]`). A diagram has the light copy only, without
the two `<div>` elements and the prefix, when no dark theme applies
(`takes_dark_theme` in `diagram/theme.rs`: Typst; no dark theme text; Mermaid
with its own settings, C4, or Sankey; PlantUML with `!theme`, salt, ditaa, or
math, without `@start` on the first line, or with two `@start` lines; D2 with
`theme-id`), when both copies are equal, and when the dark copy does not render.
The built-in Mermaid renderer ignores the theme, so it makes no dark copy: a
light copy from it, or no `mmdc`, gives one copy without a failure, and `mmdc`
does not start for the dark copy. A diagram gives one failure: a light failure
stops the dark render, and a dark failure has the text `dark variant:`. `check
-f html` uses the same function and counts the same way. Client-side Mermaid has
one copy. The CSS is a Tera block in the second `<style>` of both templates;
`style.css` has no rule for it, so `light` output does not change.

The default HTML templates show a PDF link in the header, left of the colour
mode switch, when the `pdf` metadata key is set (usually `--meta`, since it is
presentation). The value is a path, or a map language code -> path (`--meta
pdf.en PATH`; the code is `lang_code`, or the primary subtag of `lang` for one
input). A relative path is relative to the output root and gets `asset_prefix`;
`http://`, `https://` and `/` paths stay as they are. Docbake does not copy or
check the file. Tera 2 syntax: `is map`, `is starting_with(pat="...")`.

Artifact cache (rendered diagrams) uses platform-standard user cache directory
by default (`~/.cache/docbake` on Linux, `~/Library/Caches/docbake` on macOS);
override with `--cache <dir>` or disable with `--no-cache`.

## Testing

All unit tests are `#[cfg(test)]` in `src/graph/mod.rs` and other modules, using
`tempfile` for filesystem fixtures. Tests cover include resolution, link
rewriting, heading ID de-duplication, front matter stripping, footnotes,
definition lists, captions, and diagram transforms.

`tests/library.rs` tests the public library API through `docbake::` paths. It
runs with and without the `cli` feature. With `cli`, one test runs the
`docbake fmt` binary and compares its output with
`docbake::fmt::format_markdown`.

## Cross-Compilation

The project uses `cargo-zigbuild` to cross-compile for distribution. After every
major change, **all five targets must compile successfully**:

```bash
cargo build --release                                              # macOS aarch64 (native)
cargo zigbuild --release --target x86_64-unknown-linux-musl        # Linux x86_64 (static)
cargo zigbuild --release --target aarch64-unknown-linux-musl       # Linux aarch64 (static)
cargo zigbuild --release --target x86_64-pc-windows-gnu            # Windows x86_64
cargo zigbuild --release --target x86_64-apple-darwin              # macOS x86_64
```

The host system provides Rust with cross-compilation targets, `zig`, and
`cargo-zigbuild`. `make mac-cross` sets `SDKROOT` to the macOS SDK path from
`xcrun`, sets `CARGO_ZIGBUILD_CACHE_DIR` to `target/.zigbuild-cache`, and puts
an `x86_64-w64-mingw32-dlltool` symlink to `cargo-zigbuild` on PATH. The
`x86_64-pc-windows-gnu` build needs this symlink.

## Nix Package

`flake.nix` exports `overlays.default`, which adds `docbake` to nixpkgs. The
derivation is in `nix/package.nix`. It uses `rustPlatform` from the consumer's
nixpkgs and wraps the binary so that `typst`, `d2`, `plantuml`, and `mmdc` are
on PATH. Tools on the user's PATH take priority. `drawio` is not included.
The source has `theme-fonts/`, because the font packages are path dependencies.
`packages.<system>.default` builds the same derivation for `nix build`.

## Release Process

Package versions use tags of the form `vX.Y.Z` (never a `debian/` prefix) for
the `docbake` crate and Debian package. Each font package has its own version,
without a tag. When a file of a font package changes, in the same commit
increase the `version` in its `Cargo.toml`, set the same version in the `=X.Y.Z`
requirement in the root `Cargo.toml`, and update `Cargo.lock`. CI does not check
this. Without a new version, the release job skips the package, and crates.io
keeps the old files.

Release a new package version:

1. **Bump** `version` in `Cargo.toml` and add a `debian/changelog` entry. Use a
   real, current RFC-2822 timestamp (`date -R`) — a changelog date in the
   *future* relative to the build clock used to break reproducibility (see
   below).
2. **Build**: `make debian-package`. Output lands in `target/`
   (`docbake_X.Y.Z_amd64.deb` plus the `-dbgsym` companion); `cargo build` also
   refreshes `Cargo.lock`. The build is byte-for-byte reproducible —
   `override_dh_builddeb` in `debian/rules` pins every staged file's mtime to
   `SOURCE_DATE_EPOCH` before packing, so the hash is stable across runs
   regardless of how the changelog date compares to the build clock (dpkg-deb's
   own clamp is one-directional and is not sufficient on its own).
3. **Commit** the bump (`Cargo.toml`, `Cargo.lock`, `debian/changelog`) and tag
   `vX.Y.Z`.
4. **Push** the commit and the tag. `release.yml` makes the GitHub release and
   publishes `docbake` and the new versions of the font packages to crates.io.

## Include Mechanism

Documents use `:::include{path=relative/file.md}` fenced-div blocks for
transclusion. The system:

- Resolves includes recursively with cycle detection
- Strips YAML front matter from non-root includes
- Rewrites `.md` link targets to `#heading-id` anchors
- De-duplicates heading IDs across repeated includes of the same file

The `-b/--base` flag sets the root directory for absolute path resolution (paths
starting with `/` in includes and links). Defaults to the parent directory of
the input file.

## Git Commit Messages

Every commit is a self-contained unit of knowledge. The message is not just a
changelog entry — it's the **DNA of the change**: the intent, the reasoning, and
a seed prompt that encapsulates everything needed to reproduce the work from
scratch.

A well-written commit message is **hydrated with the most pertinent context from
every angle** — the problem that triggered it, the architectural constraints
that shaped it, the alternatives that were rejected, and the precise technical
details that make it work. It should carry all the traces: enough signal that
any future agent can reconstruct not just *what* changed, but *why* it had to
change, *what else was considered*, and *how* to arrive at the same solution
independently.

The goal is **maximum information density per line**. Every sentence should earn
its place. No filler, no boilerplate — just distilled, essential context that
compounds in value over time as the git history becomes the project's
institutional memory.

To keep commit messages readable, first write it as markdown file, and then run
cargo run -- fmt <message.md>.

### Structure

```
<type>: <concise summary> (imperative mood)

## What Changed
Detailed breakdown of every file/section modified.

## Root Intent
Why this commit exists — the underlying problem or goal,
not the mechanical description of what was done. Include
the failure mode or gap that motivated the work.

## Seed Prompt
The generative kernel of this change. A dense, high-context
instruction that carries enough architectural awareness and
domain knowledge to reproduce an equivalent diff from first
principles. Not a step-by-step script — a briefing that
transmits the essential understanding.

Write it as if encoding the change's DNA into a single
message: what to do, why it matters, what constraints to
respect, and what pitfalls to avoid. A skilled engineer
with codebase access but zero prior context should be able
to produce an equivalent diff from this alone.

## Files Changed
Summary with line counts for quick scanning.
```

### Types

`feat` | `fix` | `refactor` | `docs` | `test` | `chore`

### When to use full format vs simplified

- **Full format**: multi-file changes, architectural decisions, new modules,
  non-obvious fixes
- **Simplified** (type + summary + brief why): typos, single-line fixes,
  dependency bumps

## Development Environment

## Continuous Learning

Cross-session learnings go in `MEMORY.md` (auto-loaded). Decision rationale
belongs in commit messages.

**After hitting a dead end**: identify root cause, note what didn't work,
document if a future agent would hit the same wall.
