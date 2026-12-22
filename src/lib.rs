// Without the `cli` feature, the modules that have `allow(dead_code)` have
// items that only the CLI code uses.
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
pub(crate) mod bracketed_span;
#[cfg(feature = "cli")]
pub(crate) mod build;
#[doc(hidden)]
pub mod cache;
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
pub(crate) mod caption;
#[cfg(feature = "cli")]
pub mod cli;
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
pub(crate) mod code_block_attribute;
#[doc(hidden)]
pub mod conditional;
#[cfg(feature = "cli")]
pub(crate) mod confluence;
#[cfg(feature = "cli")]
pub(crate) mod credentials;
#[doc(hidden)]
pub mod debug;
#[doc(hidden)]
pub mod diagram;
#[cfg(feature = "cli")]
mod docx;
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
mod email_autolink;
#[doc(hidden)]
pub mod fmt;
#[cfg(feature = "cli")]
pub(crate) mod gdoc;
#[doc(hidden)]
pub mod graph;
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
pub(crate) mod grid_table;
#[doc(hidden)]
pub mod html;
#[cfg(feature = "cli")]
mod html_page;
#[cfg(feature = "cli")]
mod html_site;
#[doc(hidden)]
pub mod labels;
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
pub(crate) mod lang;
#[cfg(feature = "cli")]
mod languages;
#[cfg(feature = "cli")]
mod logo;
#[doc(hidden)]
pub mod markdown;
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
pub(crate) mod multiline_table;
#[cfg(feature = "cli")]
mod publish;
#[cfg(feature = "cli")]
mod render_confluence;
#[cfg(feature = "cli")]
mod render_html;
#[cfg(feature = "cli")]
mod render_html_common;
#[cfg(feature = "cli")]
mod render_html_multi;
#[cfg(any(feature = "cli", test))]
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
mod render_markdown;
#[cfg(any(feature = "cli", test))]
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
mod render_typst;
#[cfg(feature = "cli")]
mod search_index;
#[cfg(feature = "cli")]
mod serve;
#[doc(hidden)]
pub mod structure;
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
pub(crate) mod table_cell_breaks;
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
mod table_source;
#[cfg(any(feature = "cli", test))]
#[cfg_attr(not(feature = "cli"), allow(dead_code))]
pub(crate) mod theme;
#[cfg(feature = "cli")]
mod translate;
#[cfg(feature = "cli")]
mod watch;

#[doc(hidden)]
pub use rushdown;
#[doc(hidden)]
pub use rushdown_definition_list;
#[doc(hidden)]
pub use rushdown_fenced_div;
#[doc(hidden)]
pub use rushdown_footnote;
#[doc(hidden)]
pub use rushdown_link_attribute;
#[doc(hidden)]
pub use rushdown_meta;

#[cfg(feature = "cli")]
use std::fs;
#[cfg(feature = "cli")]
use std::io::BufWriter;
#[cfg(feature = "cli")]
use std::path::{Path, PathBuf};

#[cfg(feature = "cli")]
use crate::build::{build_template_context, compile_typst, copy_assets, render_pdf_template};
#[cfg(feature = "cli")]
use crate::cache::Cache;
#[cfg(feature = "cli")]
use crate::cli::{BrokenLinkMode, CheckFormat, Cli, OutputFormat};
#[cfg(feature = "cli")]
use crate::conditional::{EffectiveFormat, RenderProfile};
#[cfg(feature = "cli")]
use crate::debug::DebugDumper;
#[cfg(feature = "cli")]
use crate::graph::prepare_document;
#[cfg(feature = "cli")]
use crate::html_page::{build_html_document, build_toc};
#[cfg(feature = "cli")]
use crate::html_site::build_multi_page_html_with_languages;
#[cfg(feature = "cli")]
use crate::logo::Logo;
#[cfg(feature = "cli")]
use crate::render_typst::TypstRenderer;
#[cfg(feature = "cli")]
use crate::theme::Theme;
#[cfg(feature = "cli")]
use anyhow::{anyhow, bail, Context, Result};
#[cfg(feature = "cli")]
use serde_json::{Map as JsonMap, Value as JsonValue};

#[cfg(feature = "cli")]
pub fn run(cli: Cli) -> Result<()> {
    let logger = DebugDumper::new(cli.debug_dump);
    let cache = Cache::new(cli.cache.clone(), cli.no_cache)?;
    let theme = Theme::resolve(cli.theme.as_deref(), &cli.theme_set)?;

    match cli.command {
        cli::Command::Build {
            format,
            ref input,
            ref output,
            ref base,
            broken_links,
            ref meta,
            ref meta_drop,
            ref meta_file,
        } => {
            let meta_overrides = parse_meta_pairs(meta)?;
            let options = BuildCommandOptions {
                format,
                input: &input[0],
                output,
                base: base.as_deref(),
                broken_links,
                meta_drops: meta_drop,
                meta_overrides: &meta_overrides,
                meta_file: meta_file.as_deref(),
                language: None,
            };
            if input.len() == 1 {
                build_command(&logger, &cache, &theme, options)
            } else {
                build_language_set_command(&logger, &cache, &theme, input, options)
            }
        }
        cli::Command::Dump { ref path, ref base } => {
            let (source, base_dir) = resolve_input_and_base(path, base.as_deref())?;
            let build = prepare_document(&logger, &base_dir, &source, None, BrokenLinkMode::Error)?;
            print!("{}", build.dump_graph());
            Ok(())
        }
        cli::Command::Parse { ref path, ref base } => {
            let (source, base_dir) = resolve_input_and_base(path, base.as_deref())?;
            let build = prepare_document(&logger, &base_dir, &source, None, BrokenLinkMode::Error)?;
            print!("{}", build.parse_dump()?);
            Ok(())
        }
        cli::Command::Meta { ref input, ref key } => meta_command(input, key),
        cli::Command::Serve {
            format,
            ref input,
            ref base,
            port,
            broken_links,
            ref meta,
            ref meta_drop,
            ref meta_file,
        } => {
            let meta_overrides = parse_meta_pairs(meta)?;
            serve::serve_command(
                &logger,
                &cache,
                &theme,
                format.into(),
                input,
                base.as_deref(),
                port.unwrap_or(0),
                broken_links,
                meta_drop,
                &meta_overrides,
                meta_file.as_deref(),
            )
        }
        cli::Command::Watch {
            format,
            ref input,
            ref output,
            ref base,
            broken_links,
            ref meta,
            ref meta_drop,
            ref meta_file,
        } => {
            let meta_overrides = parse_meta_pairs(meta)?;
            watch::watch_command(
                &logger,
                &cache,
                &theme,
                format,
                input,
                output,
                base.as_deref(),
                broken_links,
                meta_drop,
                &meta_overrides,
                meta_file.as_deref(),
            )
        }
        cli::Command::Check {
            format,
            ref input,
            ref base,
            ref meta,
            ref meta_drop,
            ref meta_file,
        } => {
            let meta_overrides = parse_meta_pairs(meta)?;
            check_command(
                &logger,
                &cache,
                &theme,
                format,
                input,
                base.as_deref(),
                meta_drop,
                &meta_overrides,
                meta_file.as_deref(),
            )
        }
        cli::Command::Fmt { check, ref path } => fmt::command::fmt_command(path, check),
        cli::Command::Translate {
            ref lang,
            ref base,
            ref translator,
            ref translator_config,
            ref file,
            force,
            full,
            check,
            touch,
            ref source_index,
            ref target_dir,
        } => translate::run(
            &logger,
            translate::Options {
                source_index,
                target_dir,
                lang,
                base: base.as_deref(),
                translator: translator.as_deref(),
                translator_config: translator_config.as_deref(),
                file,
                force,
                full,
                check,
                touch,
            },
        ),
        cli::Command::InitTheme { ref target } => {
            theme.export_to(target)?;
            eprintln!("Theme '{}' exported to {}", theme.id(), target.display());
            Ok(())
        }
        cli::Command::Publish { ref target } => match target {
            cli::PublishTarget::Confluence {
                ref input,
                ref base,
                broken_links,
                ref meta,
                ref meta_drop,
                ref meta_file,
            } => {
                let meta_overrides = parse_meta_pairs(meta)?;
                publish::publish_confluence_command(
                    &logger,
                    &cache,
                    &theme,
                    input,
                    base.as_deref(),
                    *broken_links,
                    meta_drop,
                    &meta_overrides,
                    meta_file.as_deref(),
                )
            }
            cli::PublishTarget::Gdoc {
                ref input,
                ref base,
                broken_links,
                ref meta,
                ref meta_drop,
                ref meta_file,
                write_id,
            } => {
                let meta_overrides = parse_meta_pairs(meta)?;
                publish::publish_gdoc_command(
                    &logger,
                    &cache,
                    &theme,
                    input,
                    base.as_deref(),
                    *broken_links,
                    meta_drop,
                    &meta_overrides,
                    meta_file.as_deref(),
                    *write_id,
                )
            }
        },
        cli::Command::Auth { ref target } => match target {
            cli::AuthTarget::Confluence {
                ref server,
                ref email,
                ref token,
            } => auth_confluence(server, email.as_deref(), token.as_deref()),
            cli::AuthTarget::Gdoc {
                ref service_account,
            } => auth_gdoc(service_account.as_deref()),
        },
    }
}

/// Handle `auth confluence [--email <email>] <server> [<token>]`.
///
/// If `token` is `None`, reads the token from standard input.  When stdin
/// is a terminal, a prompt is printed to stderr first.
#[cfg(feature = "cli")]
fn auth_confluence(server: &str, email: Option<&str>, token: Option<&str>) -> Result<()> {
    // The message does not show `server`: it can be a token in the wrong place.
    if !credentials::is_https_url(server) {
        bail!("<SERVER> must be an https:// URL, for example https://confluence.example.com");
    }
    let token = match token {
        Some(t) => t.to_string(),
        None => {
            use std::io::{self, BufRead, IsTerminal};
            let stdin = io::stdin();
            if stdin.is_terminal() {
                eprint!("Enter Confluence token for {}: ", server);
            }
            let mut line = String::new();
            stdin
                .lock()
                .read_line(&mut line)
                .context("failed to read token from stdin")?;
            let trimmed = line.trim().to_string();
            if trimmed.is_empty() {
                bail!("empty token");
            }
            trimmed
        }
    };

    credentials::store_token(server, &token, email)?;
    let normalized = credentials::normalize_server(server);
    eprintln!("Token stored for {normalized}");
    Ok(())
}

/// Handle `auth gdoc [--service-account <path>]`.
///
/// Without `--service-account`: runs the OAuth2 browser consent flow and
/// stores the refresh token.
///
/// With `--service-account <path>`: reads the JSON key file and stores it
/// in the credential store.
#[cfg(feature = "cli")]
fn auth_gdoc(service_account: Option<&Path>) -> Result<()> {
    if let Some(path) = service_account {
        let key_json = fs::read_to_string(path)
            .with_context(|| format!("failed to read service account key: {}", path.display()))?;

        // Validate that it parses as a service account key.
        let _key: gdoc::auth::ServiceAccountKey = serde_json::from_str(&key_json)
            .with_context(|| format!("invalid service account JSON in {}", path.display()))?;

        credentials::store_gdoc_service_account(&key_json)?;
        eprintln!("Service account key stored from {}", path.display());
    } else {
        let cred = gdoc::auth::oauth2_authorization_flow()?;
        let cred_json =
            serde_json::to_string(&cred).context("failed to serialize OAuth credential")?;
        credentials::store_gdoc_oauth(&cred_json)?;
        eprintln!("Google OAuth2 credentials stored successfully");
    }
    Ok(())
}

/// Canonicalize an input path and derive the base directory.
#[cfg(feature = "cli")]
pub(crate) fn resolve_input_and_base(
    input: &Path,
    base: Option<&Path>,
) -> Result<(PathBuf, PathBuf)> {
    let source = input
        .canonicalize()
        .with_context(|| format!("failed to resolve input path {}", input.display()))?;
    let base_dir = match base {
        Some(b) => b
            .canonicalize()
            .with_context(|| format!("failed to resolve base directory {}", b.display()))?,
        None => source
            .parent()
            .ok_or_else(|| anyhow!("input path has no parent directory: {}", source.display()))?
            .to_path_buf(),
    };
    if !base_dir.is_dir() {
        bail!("base path is not a directory: {}", base_dir.display());
    }
    if !source.starts_with(&base_dir) {
        bail!(
            "input file {} is not under the base directory {}",
            source.display(),
            base_dir.display()
        );
    }
    Ok((source, base_dir))
}

/// Parse the flat `--meta KEY VALUE …` vector into `(key, value)` pairs.
///
/// Clap's `num_args = 2` guarantees the count is even, so this is an
/// internal consistency check rather than user-facing validation.
#[cfg(feature = "cli")]
fn parse_meta_pairs(raw: &[String]) -> Result<Vec<(String, String)>> {
    debug_assert!(
        raw.len().is_multiple_of(2),
        "clap guarantees --meta always takes two values"
    );
    Ok(raw
        .chunks(2)
        .map(|c| (c[0].clone(), c[1].clone()))
        .collect())
}

/// Load top-level metadata overrides from a YAML file.
///
/// The file must contain a YAML mapping at the top level.  An empty file is
/// treated as an empty mapping.
#[cfg(feature = "cli")]
fn load_meta_file(path: &Path) -> Result<JsonMap<String, JsonValue>> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("failed to read --meta-file path {}", path.display()))?;

    let value: JsonValue = serde_yaml::from_str(&content)
        .with_context(|| format!("failed to parse --meta-file YAML file {}", path.display()))?;

    match value {
        JsonValue::Object(map) => Ok(map),
        JsonValue::Null => Ok(JsonMap::new()),
        _ => bail!(
            "--meta-file path {} must contain a YAML mapping at the top level",
            path.display()
        ),
    }
}

/// Apply top-level metadata overrides loaded from `--meta-file`.
///
/// This merge is shallow by design: each matching top-level key replaces the
/// previous value entirely.
#[cfg(feature = "cli")]
pub(crate) fn apply_meta_file_overrides(
    metadata: &mut JsonMap<String, JsonValue>,
    overrides: &JsonMap<String, JsonValue>,
) {
    for (key, value) in overrides {
        metadata.insert(key.clone(), value.clone());
    }
}

#[cfg(feature = "cli")]
pub(crate) fn apply_meta_file_from_path(
    metadata: &mut JsonMap<String, JsonValue>,
    meta_file: Option<&Path>,
) -> Result<()> {
    if let Some(path) = meta_file {
        let overrides = load_meta_file(path)?;
        apply_meta_file_overrides(metadata, &overrides);
    }
    Ok(())
}

/// Remove keys listed in `--meta-drop` from a metadata map.
///
/// Dot-separated keys navigate into nested objects.  For example,
/// `--meta-drop confluence.path` removes the `path` key from the
/// `confluence` object.  If any intermediate object does not exist,
/// the drop is silently ignored.
#[cfg(feature = "cli")]
pub(crate) fn apply_meta_drops(metadata: &mut JsonMap<String, JsonValue>, drops: &[String]) {
    'outer: for key in drops {
        let parts: Vec<&str> = key.split('.').collect();
        if parts.len() == 1 {
            metadata.remove(parts[0]);
            continue;
        }
        // Navigate to the parent object, then remove the leaf.
        let leaf = parts[parts.len() - 1];
        let parent_parts = &parts[..parts.len() - 1];
        let mut current: &mut JsonValue = match metadata.get_mut(parent_parts[0]) {
            Some(v) => v,
            None => continue,
        };
        for &part in &parent_parts[1..] {
            match current.as_object_mut().and_then(|m| m.get_mut(part)) {
                Some(v) => current = v,
                None => continue 'outer,
            };
        }
        if let Some(obj) = current.as_object_mut() {
            obj.remove(leaf);
        }
    }
}

/// Apply `--meta` overrides to a metadata map.
///
/// Dot-separated keys create or traverse nested objects.  For example,
/// `--meta confluence.server https://x.com` sets
/// `metadata["confluence"]["server"]` to `"https://x.com"`, creating the
/// intermediate `confluence` object if it does not exist.
#[cfg(feature = "cli")]
pub(crate) fn apply_meta_overrides(
    metadata: &mut JsonMap<String, JsonValue>,
    overrides: &[(String, String)],
) -> Result<()> {
    for (key, value) in overrides {
        if key == "variants" {
            match metadata
                .entry("variants".to_string())
                .or_insert_with(|| JsonValue::Array(Vec::new()))
            {
                JsonValue::Array(items) => items.push(JsonValue::String(value.clone())),
                _ => bail!("--meta: 'variants' is not an array"),
            }
            continue;
        }

        let parts: Vec<&str> = key.split('.').collect();
        let mut target = &mut *metadata;
        for &part in &parts[..parts.len() - 1] {
            let entry = target
                .entry(part)
                .or_insert_with(|| JsonValue::Object(JsonMap::new()));
            target = entry.as_object_mut().ok_or_else(|| {
                anyhow!("--meta: '{}' is not an object when setting '{}'", part, key)
            })?;
        }
        if let Some(leaf) = parts.last() {
            target.insert((*leaf).to_string(), JsonValue::String(value.clone()));
        }
    }
    Ok(())
}

/// Read a single metadata value from a document's YAML front matter.
///
/// Returns an error if the file has no front matter (or empty front matter).
/// If the key is not found, prints nothing and returns `Ok(())`.
/// Dot-separated keys traverse nested objects (e.g. `confluence.server`).
#[cfg(feature = "cli")]
fn meta_command(input: &Path, key: &str) -> Result<()> {
    use rushdown_meta::meta_parser_extension;
    use serde_json::Value as JsonValue;

    let content =
        fs::read_to_string(input).with_context(|| format!("failed to read {}", input.display()))?;

    // Check for front matter presence before parsing.
    if graph::build::split_front_matter(&content).0.is_none() {
        bail!("{}: no YAML front matter", input.display());
    }

    // Parse with a minimal rushdown parser (meta extension only).
    let parser = rushdown::parser::Parser::with_extensions(
        rushdown::parser::Options::default(),
        meta_parser_extension(),
    );
    let (mut arena, doc_ref) = parser.parse(&content, rushdown::parser::ParseOptions::default());
    let metadata =
        crate::graph::build::remove_front_matter_block(&mut arena, doc_ref, &content, input)?;

    if metadata.is_empty() {
        bail!("{}: no YAML front matter", input.display());
    }

    // Traverse the dot-separated key path.
    let mut current: &JsonValue = &JsonValue::Object(metadata);
    for part in key.split('.') {
        match current {
            JsonValue::Object(map) => match map.get(part) {
                Some(v) => current = v,
                None => return Ok(()),
            },
            _ => return Ok(()),
        }
    }

    // Print the value.
    match current {
        JsonValue::String(s) => println!("{s}"),
        JsonValue::Null => {}
        JsonValue::Bool(b) => println!("{b}"),
        JsonValue::Number(n) => println!("{n}"),
        _ => println!("{}", serde_json::to_string(current).unwrap()),
    }

    Ok(())
}

/// Resolve the output path from the `-o` flag, the format, and the input
/// file name.  Returns `(output_file, output_dir)` where `output_dir` is
/// the directory that should contain assets (static/ and assets/).
#[cfg(feature = "cli")]
fn resolve_output(output: &Path, input: &Path, format: OutputFormat) -> Result<(PathBuf, PathBuf)> {
    let stem = input
        .file_stem()
        .ok_or_else(|| anyhow!("input path has no file name: {}", input.display()))?
        .to_string_lossy();

    match format {
        OutputFormat::HtmlMulti => {
            // site always produces a directory of pages.
            let dir = output.to_path_buf();
            let file = dir.join("index.html"); // sentinel; actual pages are written individually
            Ok((file, dir))
        }
        _ => {
            let ext = match format {
                OutputFormat::Html => "html",
                OutputFormat::Pdf => "pdf",
                OutputFormat::Markdown => "md",
                OutputFormat::Docx => "docx",
                OutputFormat::Typst => "typ",
                OutputFormat::HtmlMulti => unreachable!(),
            };
            // If -o has a recognised extension, treat as a file path. The
            // extension must match the format.
            if let Some(given_ext) = output.extension() {
                let given = given_ext.to_string_lossy();
                if ["html", "pdf", "md", "docx", "typ"].contains(&given.as_ref()) {
                    if given != ext {
                        bail!(
                            "output file {} has extension .{given}; this format writes .{ext}",
                            output.display()
                        );
                    }
                    let dir = output
                        .parent()
                        .unwrap_or_else(|| Path::new("."))
                        .to_path_buf();
                    return Ok((output.to_path_buf(), dir));
                }
            }
            // Otherwise treat -o as a directory; derive filename from input.
            let file = output.join(format!("{stem}.{ext}"));
            Ok((file, output.to_path_buf()))
        }
    }
}

#[cfg(feature = "cli")]
#[derive(Clone, Copy)]
pub(crate) struct BuildCommandOptions<'a> {
    pub format: OutputFormat,
    pub input: &'a Path,
    pub output: &'a Path,
    pub base: Option<&'a Path>,
    pub broken_links: BrokenLinkMode,
    pub meta_drops: &'a [String],
    pub meta_overrides: &'a [(String, String)],
    pub meta_file: Option<&'a Path>,
    /// The language of this build in a language set.
    pub language: Option<languages::CurrentLanguage<'a>>,
}

/// Build the document, then fail when a diagram did not render. The output
/// is written also when a diagram fails.
#[cfg(feature = "cli")]
pub(crate) fn build_command(
    logger: &DebugDumper,
    cache: &Cache,
    theme: &Theme,
    options: BuildCommandOptions<'_>,
) -> Result<()> {
    crate::diagram::take_failures();
    build_output(logger, cache, theme, options)?;
    diagram_failures()
}

#[cfg(feature = "cli")]
fn diagram_failures() -> Result<()> {
    match crate::diagram::take_failures() {
        0 => Ok(()),
        1 => bail!("1 diagram failed to render"),
        n => bail!("{n} diagrams failed to render"),
    }
}

/// Build one HTML output for each input into `<output>/<code>/`, then
/// write `<output>/index.html`, which redirects to the first language.
/// The `input` of `options` is not used.
#[cfg(feature = "cli")]
pub(crate) fn build_language_set_command(
    logger: &DebugDumper,
    cache: &Cache,
    theme: &Theme,
    inputs: &[PathBuf],
    options: BuildCommandOptions<'_>,
) -> Result<()> {
    match options.format {
        OutputFormat::HtmlMulti => {}
        OutputFormat::Html if options.output.extension().is_some_and(|ext| ext == "html") => {
            bail!(
                "output {} is a file; with several inputs, the output must be a directory",
                options.output.display()
            );
        }
        OutputFormat::Html => {}
        _ => bail!("several inputs need the page or site format"),
    }

    let mut set: Vec<languages::Language> = Vec::new();
    for input in inputs {
        let language = plan_language(logger, BuildCommandOptions { input, ..options })?;
        if let Some(other) = set.iter().position(|l| l.code == language.code) {
            bail!(
                "inputs {} and {} have the same language code '{}'",
                inputs[other].display(),
                input.display(),
                language.code
            );
        }
        set.push(language);
    }

    crate::diagram::take_failures();
    for (index, input) in inputs.iter().enumerate() {
        let output = options.output.join(&set[index].code);
        build_output(
            logger,
            cache,
            theme,
            BuildCommandOptions {
                input,
                output: &output,
                language: Some(languages::CurrentLanguage {
                    languages: &set,
                    index,
                }),
                ..options
            },
        )?;
    }
    let redirect = options.output.join("index.html");
    fs::write(&redirect, languages::redirect_html(&set))
        .with_context(|| format!("failed to write {}", redirect.display()))?;
    logger.log(format!("wrote {}", redirect.display()));
    diagram_failures()
}

/// Read the language tag of an input and find the output paths of its
/// pages. The paths are relative to the language directory.
#[cfg(feature = "cli")]
fn plan_language(
    logger: &DebugDumper,
    options: BuildCommandOptions<'_>,
) -> Result<languages::Language> {
    let (source, base_dir) = resolve_input_and_base(options.input, options.base)?;
    let doc_name = source
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let build = prepare_document(
        logger,
        &base_dir,
        &source,
        Some(&doc_name),
        BrokenLinkMode::Warn,
    )?;
    let mut metadata = build.document_metadata();
    apply_meta_file_from_path(&mut metadata, options.meta_file)?;
    apply_meta_drops(&mut metadata, options.meta_drops);
    apply_meta_overrides(&mut metadata, options.meta_overrides)?;
    let tag = lang::document_lang(&metadata)
        .with_context(|| format!("in {}", source.display()))?
        .to_string();

    let pages = match options.format {
        OutputFormat::HtmlMulti => {
            let profile =
                RenderProfile::from_metadata(EffectiveFormat::from(options.format), &metadata)?;
            let root_source_dir = source
                .parent()
                .ok_or_else(|| anyhow!("input path has no parent directory"))?;
            crate::html_site::build_multi_page_plan(&build, &profile, root_source_dir, &base_dir)?
                .pages
                .into_iter()
                .map(|page| page.output_path)
                .collect()
        }
        _ => vec![resolve_output(Path::new(""), &source, options.format)?.0],
    };
    Ok(languages::Language {
        code: languages::language_code(&tag),
        tag,
        pages,
    })
}

/// Build the document. A diagram that does not render prints a warning and
/// does not stop the build.
#[cfg(feature = "cli")]
pub(crate) fn build_output(
    logger: &DebugDumper,
    cache: &Cache,
    theme: &Theme,
    options: BuildCommandOptions<'_>,
) -> Result<()> {
    let BuildCommandOptions {
        format,
        input,
        output,
        base,
        broken_links,
        meta_drops,
        meta_overrides,
        meta_file,
        language,
    } = options;
    let (source, base_dir) = resolve_input_and_base(input, base)?;
    let (output_file, output_dir) = resolve_output(output, &source, format)?;
    let doc_name = source
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    logger.log(format!(
        "building {} from {} as {:?}",
        doc_name,
        source.display(),
        format
    ));

    fs::create_dir_all(&output_dir)
        .with_context(|| format!("failed to create output dir {}", output_dir.display()))?;

    let effective_format = EffectiveFormat::from(format);

    // ── Markdown format (no theme needed) ───────────────────────────────
    if matches!(format, OutputFormat::Markdown) {
        let mut build = crate::graph::prepare_document_with_options(
            logger,
            &base_dir,
            &source,
            Some(&doc_name),
            BrokenLinkMode::Warn,
            crate::graph::PrepareOptions {
                transform_diagram_images: false,
                ..Default::default()
            },
        )?;
        let mut metadata = build.document_metadata();
        apply_meta_file_from_path(&mut metadata, meta_file)?;
        apply_meta_drops(&mut metadata, meta_drops);
        apply_meta_overrides(&mut metadata, meta_overrides)?;
        let render_profile = RenderProfile::from_metadata(effective_format, &metadata)?;
        enforce_visible_target_policy(build.graph(), &base_dir, &render_profile, broken_links)?;

        let renderer = render_markdown::MarkdownRenderer::new(render_profile.clone());
        let markdown = renderer.render_document(&mut build)?;
        for block in &markdown.not_formatted {
            eprintln!(
                "{}",
                crate::fmt::command::not_formatted_warning(
                    output_file.display(),
                    markdown.output_line(block.line),
                    &block.reason
                )
            );
        }
        fs::write(&output_file, &markdown.text)
            .with_context(|| format!("failed to write {}", output_file.display()))?;
        logger.log(format!("wrote {}", output_file.display()));
        return Ok(());
    }

    let build = prepare_document(
        logger,
        &base_dir,
        &source,
        Some(&doc_name),
        BrokenLinkMode::Warn,
    )?;

    // ── Build template context from front matter ────────────────────────
    let mut metadata = build.document_metadata();
    apply_meta_file_from_path(&mut metadata, meta_file)?;
    apply_meta_drops(&mut metadata, meta_drops);
    apply_meta_overrides(&mut metadata, meta_overrides)?;
    let render_profile = RenderProfile::from_metadata(effective_format, &metadata)?;

    enforce_visible_target_policy(build.graph(), &base_dir, &render_profile, broken_links)?;
    let labels = theme.labels(lang::document_lang(&metadata)?)?;

    let source_dir = source
        .parent()
        .ok_or_else(|| anyhow!("input path has no parent directory: {}", source.display()))?;
    let logo = Logo::resolve(theme, &metadata, &base_dir, source_dir)?;

    // ── DOCX format (no Tera template) ──────────────────────────────────
    // Uses the same DocxRenderer as `publish gdoc` — diagrams are rendered
    // to PNG and embedded, images are read from disk and embedded.
    if matches!(format, OutputFormat::Docx) {
        let diagram_themes = theme.diagram_themes(crate::diagram::DiagramVariant::Light)?;
        let logo_asset = logo.map(|logo| (logo.data, logo.ext));
        let docx_params = theme.docx_params()?;
        let renderer = docx::DocxRenderer::new(
            cache,
            &diagram_themes,
            logger,
            &base_dir,
            logo_asset,
            &docx_params,
            &labels,
            render_profile.clone(),
        );
        let package = renderer.render(&build, &metadata)?;
        let file = fs::File::create(&output_file)
            .with_context(|| format!("failed to create {}", output_file.display()))?;
        let written = package
            .write_to(BufWriter::new(file))
            .and_then(|w| w.into_inner().map_err(|e| e.into_error().into()))
            .with_context(|| format!("failed to write {}", output_file.display()));
        if let Err(e) = written {
            // Do not leave a partial DOCX file at the output path.
            let _ = fs::remove_file(&output_file);
            return Err(e);
        }
        logger.log(format!("wrote {}", output_file.display()));
        return Ok(());
    }

    // ── Working directory for asset preparation ────────────────────────
    // For PDF output, use a temporary directory so the final output
    // location contains only the .pdf file.  The temp dir is cleaned up
    // automatically when `_temp_dir` is dropped at the end of this
    // function.  For all other formats the working directory *is* the
    // output directory.
    let (_temp_dir, work_dir) = match format {
        OutputFormat::Pdf => {
            let tmp = tempfile::tempdir()
                .context("failed to create temporary directory for PDF build")?;
            let path = tmp.path().to_path_buf();
            (Some(tmp), path)
        }
        _ => (None, output_dir.clone()),
    };

    // ── Collect and copy assets ─────────────────────────────────────────
    let mut document_assets =
        visible_asset_targets_for_profile(build.graph(), &base_dir, &render_profile)?;
    if let Some(source) = logo.as_ref().and_then(|logo| logo.source.clone()) {
        document_assets.insert(source);
    }
    copy_assets(&base_dir, &work_dir, &document_assets, logger)?;
    theme.copy_assets_to(&work_dir)?;
    if matches!(format, OutputFormat::Html | OutputFormat::HtmlMulti) {
        theme.copy_parameter_assets_to(&work_dir)?;
    }

    let style = theme.style_css()?;
    let theme_parameters = theme.parameters()?;
    let mut template_context =
        build_template_context(&metadata, style.as_deref(), &theme_parameters, &labels)?;
    Logo::insert_into(logo.as_ref(), &mut template_context);
    let search = search_index::search_placement(&theme_parameters);
    let footnotes = html_page::footnote_html(&theme_parameters);
    let mermaid = html_page::mermaid_html_mode(&theme_parameters);
    if let Some(language) = language {
        template_context.insert("lang_code", language.code());
    }

    // ── Diagram themes ──────────────────────────────────────────────────
    let diagram_themes = theme.diagram_themes(crate::diagram::DiagramVariant::Light)?;
    let dark_diagram_themes = (matches!(format, OutputFormat::Html | OutputFormat::HtmlMulti)
        && html_page::has_dark_diagrams(&theme_parameters))
    .then(|| theme.diagram_themes(crate::diagram::DiagramVariant::Dark))
    .transpose()?;

    match format {
        OutputFormat::Html => {
            let template = theme.template_for(format)?;
            let toc = build_toc(build.graph(), &render_profile)?;
            if let Some(placement) = search {
                let search_json = search_index::build_search_index(&build, &render_profile)?;
                search_index::output_search_index(
                    placement,
                    &work_dir,
                    &search_json,
                    &mut template_context,
                )?;
            }
            if let Some(language) = language {
                let page = output_file.strip_prefix(&output_dir)?;
                template_context.insert("languages", &language.links(page));
            }
            let html = build_html_document(
                &template,
                &template_context,
                &build,
                &render_profile,
                &toc,
                cache,
                &diagram_themes,
                dark_diagram_themes.as_ref(),
                &labels,
                footnotes,
                mermaid,
            )?;
            fs::write(&output_file, html)
                .with_context(|| format!("failed to write {}", output_file.display()))?;
            logger.log(format!("wrote {}", output_file.display()));
        }
        OutputFormat::HtmlMulti => {
            let template = theme.template_for(format)?;
            let root_source_dir = build
                .graph()
                .root_document()
                .path
                .parent()
                .ok_or_else(|| anyhow!("root document has no parent directory"))?;
            let plan = crate::html_site::build_multi_page_plan(
                &build,
                &render_profile,
                root_source_dir,
                &base_dir,
            )?;
            if let Some(placement) = search {
                let search_json =
                    search_index::build_search_index_multi(&build, &render_profile, &plan)?;
                search_index::output_search_index(
                    placement,
                    &work_dir,
                    &search_json,
                    &mut template_context,
                )?;
            }
            let pages = build_multi_page_html_with_languages(
                &template,
                &template_context,
                &build,
                &render_profile,
                &base_dir,
                cache,
                &diagram_themes,
                dark_diagram_themes.as_ref(),
                &labels,
                footnotes,
                mermaid,
                language,
            )?;
            for page in &pages {
                let target = output_dir.join(&page.path);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)
                        .with_context(|| format!("failed to create {}", parent.display()))?;
                }
                fs::write(&target, &page.html)
                    .with_context(|| format!("failed to write {}", target.display()))?;
                logger.log(format!("wrote {}", target.display()));
            }
        }
        OutputFormat::Pdf => {
            let template = theme.template_for(format)?;
            let renderer = TypstRenderer::new(
                work_dir.clone(),
                cache.clone(),
                diagram_themes.plantuml.clone(),
                diagram_themes.mermaid.clone(),
                diagram_themes.d2.clone(),
                labels.clone(),
                render_profile.clone(),
            );
            let body = renderer.render_document(&build, logger)?;
            let typst = render_pdf_template(&template, &template_context, &body)?;
            let typst_name = output_file
                .file_stem()
                .ok_or_else(|| anyhow!("output path has no file stem"))?;
            let typst_path = work_dir.join(typst_name).with_extension("typ");
            let pdf_path = output_file.with_extension("pdf");
            fs::write(&typst_path, &typst)
                .with_context(|| format!("failed to write {}", typst_path.display()))?;
            let font_dir = theme.font_dir()?;
            compile_typst(
                &typst_path,
                &pdf_path,
                font_dir.as_ref().map(|dir| dir.path()),
            )?;
            logger.log(format!("wrote {}", pdf_path.display()));
        }
        OutputFormat::Typst => {
            let template = theme.template_for(format)?;
            let renderer = TypstRenderer::new(
                work_dir.clone(),
                cache.clone(),
                diagram_themes.plantuml.clone(),
                diagram_themes.mermaid.clone(),
                diagram_themes.d2.clone(),
                labels.clone(),
                render_profile.clone(),
            );
            let body = renderer.render_document(&build, logger)?;
            let typst = render_pdf_template(&template, &template_context, &body)?;
            fs::write(&output_file, &typst)
                .with_context(|| format!("failed to write {}", output_file.display()))?;
            logger.log(format!("wrote {}", output_file.display()));
        }
        OutputFormat::Markdown | OutputFormat::Docx => unreachable!(),
    }

    Ok(())
}

#[cfg(feature = "cli")]
fn normalize_target(target: &str) -> &str {
    target.trim().trim_matches(['<', '>'])
}

#[cfg(feature = "cli")]
fn is_resolved_internal_target(target: &str) -> bool {
    let target = normalize_target(target);
    target.is_empty()
        || target.starts_with('#')
        || target.contains("://")
        || target.starts_with("mailto:")
        || crate::graph::resolve::strip_asset_dir(target).is_some()
}

#[cfg(feature = "cli")]
pub(crate) fn enforce_visible_target_policy(
    graph: &crate::graph::DocumentGraph,
    base_dir: &Path,
    profile: &RenderProfile,
    mode: BrokenLinkMode,
) -> Result<()> {
    let issues = visible_target_issues(graph, base_dir, profile)?;
    if issues.is_empty() {
        return Ok(());
    }

    for issue in &issues {
        eprintln!("{issue}");
    }

    if mode == BrokenLinkMode::Error {
        bail!(
            "aborting due to {} visible broken target{}",
            issues.len(),
            if issues.len() == 1 { "" } else { "s" }
        );
    }

    Ok(())
}

/// Collect the visible link and image targets that do not resolve. The
/// function prints nothing. The issues are in document order. Each issue
/// has the form `<path>[:<line>]: <message>`. `<path>` is relative to
/// `base_dir`, which must be the base directory given to
/// `prepare_document`. For a file outside `base_dir`, `<path>` is absolute.
/// `<line>` is absent when the target has no source offset.
///
/// The caller gets the graph from `prepare_document` (with
/// `BrokenLinkMode::Warn`) and the profile from
/// `RenderProfile::from_metadata`. The caller prints or counts the issues.
/// `prepare_document` prints each link that does not resolve to standard
/// error. When such a link is visible, it is also an issue of this
/// function.
#[cfg(feature = "cli")]
pub(crate) fn visible_target_issues(
    graph: &crate::graph::DocumentGraph,
    base_dir: &Path,
    profile: &RenderProfile,
) -> Result<Vec<String>> {
    Ok(visible_target_issues_in_files(graph, base_dir, profile)?
        .into_iter()
        .map(|issue| issue.text)
        .collect())
}

/// One issue of `visible_target_issues_in_files`.
#[cfg(feature = "cli")]
pub(crate) struct VisibleIssue {
    /// The path of the file in the graph.
    pub(crate) file: PathBuf,
    /// The 1-based line of the target, or 0 when the target has no source
    /// offset.
    pub(crate) line: usize,
    /// The issue in the form of `visible_target_issues`.
    pub(crate) text: String,
}

/// Returns the issues of `visible_target_issues` with the file and the line
/// of each issue.
#[cfg(feature = "cli")]
pub(crate) fn visible_target_issues_in_files(
    graph: &crate::graph::DocumentGraph,
    base_dir: &Path,
    profile: &RenderProfile,
) -> Result<Vec<VisibleIssue>> {
    let base_dir = base_dir
        .canonicalize()
        .unwrap_or_else(|_| base_dir.to_path_buf());
    let visible_nodes = graph.rendered_nodes_preorder_visible(profile)?;
    let visible_ids: std::collections::HashSet<String> = visible_nodes
        .iter()
        .filter_map(|(doc_id, node_ref, _)| {
            let doc = graph.document(*doc_id);
            doc.arena[*node_ref]
                .attributes()
                .get("id")
                .map(|id| id.str(&doc.source).to_string())
        })
        .collect();

    let mut issues = Vec::new();
    for (doc_id, node_ref, _) in visible_nodes {
        let doc = graph.document(doc_id);
        let rel = doc.path.strip_prefix(&base_dir).unwrap_or(&doc.path);
        let line = |destination: &rushdown::text::Value| {
            crate::graph::resolve::destination_byte_offset(destination).map_or(0, |offset| {
                crate::graph::resolve::byte_offset_to_line(&doc.source, offset)
            })
        };
        let mut push = |line: usize, message: String| {
            let location = match line {
                0 => rel.display().to_string(),
                line => format!("{}:{line}", rel.display()),
            };
            issues.push(VisibleIssue {
                file: doc.path.clone(),
                line,
                text: format!("{location}: {message}"),
            });
        };

        if let rushdown::ast::KindData::Link(link) = doc.arena[node_ref].kind_data() {
            let line = line(link.destination());
            let destination = link.destination().str(&doc.source);
            let target = graph.link_target(doc_id, node_ref).unwrap_or(&destination);
            let hidden_anchor = normalize_target(target)
                .strip_prefix('#')
                .is_some_and(|id| !id.is_empty() && !visible_ids.contains(id));
            if graph.is_broken_target(doc_id, node_ref) || !is_resolved_internal_target(target) {
                push(
                    line,
                    format!(
                        "unresolved visible link target `{}`",
                        normalize_target(target)
                    ),
                );
            } else if hidden_anchor {
                push(
                    line,
                    format!(
                        "visible link target `{}` is in a block hidden \
                         for this format or variant",
                        normalize_target(target)
                    ),
                );
            }
        }

        if let rushdown::ast::KindData::Image(image) = doc.arena[node_ref].kind_data() {
            let line = line(image.destination());
            let destination = image.destination().str(&doc.source);
            let target = graph.image_target(doc_id, node_ref).unwrap_or(&destination);
            if graph.is_broken_target(doc_id, node_ref) || !is_resolved_internal_target(target) {
                push(
                    line,
                    format!(
                        "unresolved visible image target `{}`",
                        normalize_target(target)
                    ),
                );
            }
        }
    }

    Ok(issues)
}

#[cfg(feature = "cli")]
pub(crate) fn visible_asset_targets_for_profile(
    graph: &crate::graph::DocumentGraph,
    base_dir: &Path,
    profile: &RenderProfile,
) -> Result<std::collections::HashSet<PathBuf>> {
    let mut by_static: std::collections::HashMap<String, PathBuf> =
        std::collections::HashMap::new();
    for asset in graph.asset_targets() {
        let static_path = crate::graph::resolve::static_asset_path(base_dir, asset)?;
        by_static.insert(
            static_path.to_string_lossy().replace('\\', "/"),
            asset.clone(),
        );
    }

    let mut visible_assets = std::collections::HashSet::new();
    for (doc_id, node_ref, _) in graph.rendered_nodes_preorder_visible(profile)? {
        let doc = graph.document(doc_id);
        if matches!(
            doc.arena[node_ref].kind_data(),
            rushdown::ast::KindData::Link(_)
        ) {
            if let Some(target) = graph.link_target(doc_id, node_ref) {
                let normalized = normalize_target(target);
                if crate::graph::resolve::strip_asset_dir(normalized).is_some() {
                    if let Some(asset) = by_static.get(normalized) {
                        visible_assets.insert(asset.clone());
                    }
                }
            }
        }
        if matches!(
            doc.arena[node_ref].kind_data(),
            rushdown::ast::KindData::Image(_)
        ) {
            if let Some(target) = graph.image_target(doc_id, node_ref) {
                let normalized = normalize_target(target);
                if crate::graph::resolve::strip_asset_dir(normalized).is_some() {
                    if let Some(asset) = by_static.get(normalized) {
                        visible_assets.insert(asset.clone());
                    }
                }
            }
        }
    }

    Ok(visible_assets)
}

/// Render a Mermaid diagram the same way the build for `format` does.
/// DOCX embeds PNG, which only `mmdc` renders; the other formats use SVG
/// with the built-in renderer as fallback. HTML does not use this function.
#[cfg(feature = "cli")]
fn check_render_mermaid(format: CheckFormat, mmdc: Option<&str>, src: &str) -> Result<Vec<u8>> {
    if matches!(format, CheckFormat::Docx) {
        crate::diagram::render_mermaid_png(mmdc, src, false)
            .map_err(|e| anyhow!("DOCX renders Mermaid only with mmdc: {e}"))
    } else {
        crate::diagram::render_mermaid_svg_auto(mmdc, src, None, false).map(|s| s.into_bytes())
    }
}

#[cfg(feature = "cli")]
#[allow(clippy::too_many_arguments)]
fn check_command(
    logger: &DebugDumper,
    cache: &Cache,
    theme: &Theme,
    format: CheckFormat,
    input: &Path,
    base: Option<&Path>,
    meta_drops: &[String],
    meta_overrides: &[(String, String)],
    meta_file: Option<&Path>,
) -> Result<()> {
    let (source, base_dir) = resolve_input_and_base(input, base)?;
    let build = prepare_document(logger, &base_dir, &source, None, BrokenLinkMode::Warn)?;

    let mut metadata = build.document_metadata();
    apply_meta_file_from_path(&mut metadata, meta_file)?;
    apply_meta_drops(&mut metadata, meta_drops);
    apply_meta_overrides(&mut metadata, meta_overrides)?;
    let render_profile = RenderProfile::from_metadata(EffectiveFormat::from(format), &metadata)?;

    enforce_visible_target_policy(
        build.graph(),
        &base_dir,
        &render_profile,
        BrokenLinkMode::Error,
    )?;

    let graph = build.graph();
    let visible_nodes = graph.rendered_nodes_preorder_visible(&render_profile)?;

    let anchor_count = visible_nodes
        .iter()
        .filter(|(doc_id, node_ref, _)| {
            graph.document(*doc_id).arena[*node_ref]
                .attributes()
                .contains_key("id")
        })
        .count();
    let link_count = visible_nodes
        .iter()
        .filter(|(doc_id, node_ref, _)| {
            matches!(
                graph.document(*doc_id).arena[*node_ref].kind_data(),
                rushdown::ast::KindData::Link(_)
            )
        })
        .count();

    // ── Image and diagram sizes for PDF ─────────────────────────────────
    if matches!(format, CheckFormat::Pdf) {
        let mut size_errors = Vec::new();
        for (doc_id, node_ref, _) in &visible_nodes {
            let doc = graph.document(*doc_id);
            let is_image = matches!(
                doc.arena[*node_ref].kind_data(),
                rushdown::ast::KindData::Image(_)
            );
            if !is_image
                && !rushdown::matches_extension_kind!(
                    &doc.arena,
                    *node_ref,
                    crate::diagram::Diagram
                )
            {
                continue;
            }
            if let Err(e) =
                crate::render_typst::typst_size_args(&doc.arena, *node_ref, &doc.source, &doc.path)
            {
                size_errors.push(e.to_string());
            }
        }
        if !size_errors.is_empty() {
            for err in &size_errors {
                eprintln!("{err}");
            }
            bail!(
                "aborting due to {} invalid size{}",
                size_errors.len(),
                if size_errors.len() == 1 { "" } else { "s" }
            );
        }
    }

    // ── Diagram themes ──────────────────────────────────────────────────
    let diagram_themes = theme.diagram_themes(crate::diagram::DiagramVariant::Light)?;
    let mut dark_diagram_themes = None;
    let mut mermaid_is_svg = false;
    if matches!(format, CheckFormat::Html) {
        let parameters = theme.parameters()?;
        if html_page::has_dark_diagrams(&parameters) {
            dark_diagram_themes = Some(theme.diagram_themes(crate::diagram::DiagramVariant::Dark)?);
        }
        mermaid_is_svg = matches!(
            html_page::mermaid_html_mode(&parameters),
            crate::diagram::MermaidHtmlMode::Svg
        );
    }

    // ── Render every diagram, collecting errors ─────────────────────────
    let mut diagram_count: usize = 0;
    let mut diagram_errors: Vec<String> = Vec::new();

    for (doc_id, node_ref, _) in visible_nodes {
        let doc = graph.document(doc_id);
        if !rushdown::matches_extension_kind!(&doc.arena, node_ref, crate::diagram::Diagram) {
            continue;
        }
        let diagram = rushdown::as_extension_data!(&doc.arena, node_ref, crate::diagram::Diagram);
        let src = crate::diagram::collect_diagram_source(diagram, &doc.source);
        diagram_count += 1;

        let result: Result<()> = match diagram.diagram_type() {
            crate::diagram::DiagramType::DrawIo if !matches!(format, CheckFormat::Html) => {
                if let Some(path) = diagram.drawio_path() {
                    let cache_key = crate::diagram::drawio_cache_key(path, diagram.drawio_page());
                    crate::diagram::cached_render_bytes(cache, &cache_key, "drawio.pdf", || {
                        crate::diagram::render_drawio(
                            None,
                            path,
                            diagram.drawio_page(),
                            crate::diagram::DrawioFormat::Pdf,
                            None,
                            false,
                        )
                    })
                    .map(|_| ())
                } else {
                    Ok(())
                }
            }
            crate::diagram::DiagramType::Mermaid if !matches!(format, CheckFormat::Html) => {
                let themed =
                    crate::diagram::apply_mermaid_theme(&src, diagram_themes.mermaid.as_deref());
                let tag = if matches!(format, CheckFormat::Docx) {
                    "mermaid.png"
                } else {
                    "mermaid.svg"
                };
                crate::diagram::cached_render_bytes(cache, themed.as_bytes(), tag, || {
                    check_render_mermaid(format, None, &themed)
                })
                .map(|_| ())
            }
            // The outputs with SVG then find the result in the cache.
            kind => {
                // The browser renders the only copy of a client-side diagram.
                let dark_themes = dark_diagram_themes
                    .as_ref()
                    .filter(|_| mermaid_is_svg || kind != crate::diagram::DiagramType::Mermaid);
                crate::diagram::render_html_svg(cache, diagram, &src, &diagram_themes, dark_themes)
                    .and_then(|svg| svg.map_or(Ok(()), |svg| svg.dark.map(|_| ())))
            }
        };

        if let Err(e) = result {
            diagram_errors.push(format!("{}: {e}", doc.path.display()));
        }
    }

    if !diagram_errors.is_empty() {
        for err in &diagram_errors {
            eprintln!("{err}");
        }
        bail!(
            "aborting due to {} diagram error{}",
            diagram_errors.len(),
            if diagram_errors.len() == 1 { "" } else { "s" }
        );
    }

    eprintln!(
        "check passed: {} anchor{}, {} link{}, {} diagram{}",
        anchor_count,
        if anchor_count == 1 { "" } else { "s" },
        link_count,
        if link_count == 1 { "" } else { "s" },
        diagram_count,
        if diagram_count == 1 { "" } else { "s" },
    );
    Ok(())
}

#[cfg(all(test, feature = "cli"))]
mod tests {
    use serde_json::{json, Map as JsonMap, Value as JsonValue};

    use rushdown::ast::{Arena, KindData, NodeRef};
    use rushdown::parser::{self, ParserExtension};

    use crate::html::is_inline_image;

    fn parse(source: &str) -> (Arena, NodeRef) {
        let parser = parser::Parser::with_extensions(
            parser::Options {
                attributes: true,
                ..Default::default()
            },
            parser::gfm(parser::GfmOptions::default())
                .and(rushdown_link_attribute::link_attribute_parser_extension()),
        );
        parser.parse(source, rushdown::parser::ParseOptions::default())
    }

    /// Find the first `Image` node anywhere in the tree.
    fn find_image(arena: &Arena, root: NodeRef) -> Option<NodeRef> {
        let mut stack = vec![root];
        while let Some(nr) = stack.pop() {
            if matches!(arena[nr].kind_data(), KindData::Image(_)) {
                return Some(nr);
            }
            for child in arena[nr].children(arena) {
                stack.push(child);
            }
        }
        None
    }

    #[test]
    fn sole_image_in_paragraph_is_not_inline() {
        let source = "# Heading\n\n![Cat](cat.svg)\n";
        let (arena, doc_ref) = parse(source);
        let img = find_image(&arena, doc_ref).expect("image node should exist");
        assert!(
            !is_inline_image(&arena, img),
            "sole image in paragraph must not be detected as inline"
        );
    }

    #[test]
    fn image_with_text_is_inline() {
        let source = "# Heading\n\nSee ![Cat](cat.svg) here.\n";
        let (arena, doc_ref) = parse(source);
        let img = find_image(&arena, doc_ref).expect("image node should exist");
        assert!(
            is_inline_image(&arena, img),
            "image mixed with text should be detected as inline"
        );
    }

    #[test]
    fn image_with_existing_class_and_text_is_inline() {
        let source = "# Heading\n\nSee ![Cat](cat.svg){.my-class} here.\n";
        let (arena, doc_ref) = parse(source);
        let img = find_image(&arena, doc_ref).expect("image node should exist");
        assert!(
            is_inline_image(&arena, img),
            "image with user class mixed with text should be detected as inline"
        );
    }

    #[test]
    fn repeated_meta_variants_are_collected_as_array() {
        let mut metadata = JsonMap::new();
        crate::apply_meta_overrides(
            &mut metadata,
            &[
                ("variants".to_string(), "mts".to_string()),
                ("variants".to_string(), "foo".to_string()),
            ],
        )
        .unwrap();

        assert_eq!(
            metadata.get("variants"),
            Some(&JsonValue::Array(vec![
                JsonValue::String("mts".to_string()),
                JsonValue::String("foo".to_string()),
            ]))
        );
    }

    #[test]
    fn meta_file_merge_replaces_top_level_keys_without_deep_merge() {
        let mut metadata = JsonMap::new();
        metadata.insert(
            "confluence".to_string(),
            json!({
                "space": "OLD",
                "path": ["Parent", "Leaf"]
            }),
        );
        metadata.insert(
            "title".to_string(),
            JsonValue::String("Original".to_string()),
        );

        let mut flag = JsonMap::new();
        flag.insert(
            "confluence".to_string(),
            json!({
                "server": "https://example.com"
            }),
        );
        flag.insert("version".to_string(), JsonValue::String("2.0".to_string()));

        crate::apply_meta_file_overrides(&mut metadata, &flag);

        assert_eq!(
            metadata.get("title"),
            Some(&JsonValue::String("Original".to_string()))
        );
        assert_eq!(
            metadata.get("version"),
            Some(&JsonValue::String("2.0".to_string()))
        );
        assert_eq!(
            metadata.get("confluence"),
            Some(&json!({ "server": "https://example.com" }))
        );
    }

    #[test]
    fn meta_file_then_drop_then_meta_override_order_is_applied() {
        let mut metadata = JsonMap::new();
        metadata.insert(
            "confluence".to_string(),
            json!({ "space": "OLD", "path": ["Parent", "Leaf"] }),
        );
        metadata.insert(
            "title".to_string(),
            JsonValue::String("Original".to_string()),
        );

        let mut flag = JsonMap::new();
        flag.insert(
            "confluence".to_string(),
            json!({ "server": "https://example.com", "space": "FLAG" }),
        );
        flag.insert(
            "title".to_string(),
            JsonValue::String("From flag".to_string()),
        );

        crate::apply_meta_file_overrides(&mut metadata, &flag);
        crate::apply_meta_drops(
            &mut metadata,
            &["confluence.server".to_string(), "title".to_string()],
        );
        crate::apply_meta_overrides(
            &mut metadata,
            &[
                ("title".to_string(), "From --meta".to_string()),
                ("confluence.space".to_string(), "OVERRIDE".to_string()),
            ],
        )
        .unwrap();

        assert_eq!(
            metadata.get("title"),
            Some(&JsonValue::String("From --meta".to_string()))
        );
        assert_eq!(
            metadata.get("confluence"),
            Some(&json!({ "space": "OVERRIDE" }))
        );
    }

    #[test]
    fn init_theme_writes_docx_yaml() {
        use clap::Parser;
        use std::ffi::OsStr;

        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("theme");
        let cli = crate::cli::Cli::parse_from([
            OsStr::new("docbake"),
            OsStr::new("--no-cache"),
            OsStr::new("init-theme"),
            target.as_os_str(),
        ]);
        crate::run(cli).unwrap();
        assert!(target.join("docx.yaml").is_file());
    }

    fn parse_build_format(value: &str) -> crate::cli::OutputFormat {
        use clap::Parser;

        let cli = crate::cli::Cli::try_parse_from([
            "docbake",
            "build",
            "-f",
            value,
            "-i",
            "doc/index.md",
            "-o",
            "out",
        ])
        .unwrap();
        match cli.command {
            crate::cli::Command::Build { format, .. } => format,
            other => panic!("expected build command, got {other:?}"),
        }
    }

    #[test]
    fn build_format_docx_parses_name_and_alias() {
        use clap::ValueEnum;

        assert!(matches!(
            parse_build_format("docx"),
            crate::cli::OutputFormat::Docx
        ));
        assert!(matches!(
            parse_build_format("docx-gdoc"),
            crate::cli::OutputFormat::Docx
        ));
        assert_eq!(
            crate::cli::OutputFormat::Docx
                .to_possible_value()
                .unwrap()
                .get_name(),
            "docx"
        );
    }

    #[test]
    fn serve_format_accepts_only_page_and_site() {
        use clap::Parser;

        let parse = |value: &str| {
            crate::cli::Cli::try_parse_from(["docbake", "serve", "-f", value, "-i", "a.md"])
        };
        for value in ["page", "html", "site", "html-multi"] {
            assert!(parse(value).is_ok(), "{value} must parse");
        }
        for value in ["pdf", "typst", "markdown", "docx"] {
            let err = parse(value).unwrap_err();
            assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue, "{value}");
        }
    }

    #[test]
    fn resolve_output_docx_derives_file_name_from_input() {
        let (file, dir) = super::resolve_output(
            std::path::Path::new("out"),
            std::path::Path::new("doc/index.md"),
            crate::cli::OutputFormat::Docx,
        )
        .unwrap();
        assert_eq!(file, std::path::Path::new("out/index.docx"));
        assert_eq!(dir, std::path::Path::new("out"));
    }

    #[test]
    fn resolve_output_docx_keeps_explicit_file_path() {
        let (file, dir) = super::resolve_output(
            std::path::Path::new("out/x.docx"),
            std::path::Path::new("doc/index.md"),
            crate::cli::OutputFormat::Docx,
        )
        .unwrap();
        assert_eq!(file, std::path::Path::new("out/x.docx"));
        assert_eq!(dir, std::path::Path::new("out"));
    }

    #[test]
    fn resolve_output_typst_keeps_explicit_file_path() {
        let (file, dir) = super::resolve_output(
            std::path::Path::new("out/x.typ"),
            std::path::Path::new("doc/index.md"),
            crate::cli::OutputFormat::Typst,
        )
        .unwrap();
        assert_eq!(file, std::path::Path::new("out/x.typ"));
        assert_eq!(dir, std::path::Path::new("out"));
    }

    #[test]
    fn resolve_output_rejects_extension_of_other_format() {
        let err = super::resolve_output(
            std::path::Path::new("out/x.pdf"),
            std::path::Path::new("doc/index.md"),
            crate::cli::OutputFormat::Html,
        )
        .unwrap_err();
        assert!(err.to_string().contains(".html"), "{err}");
        let err = super::resolve_output(
            std::path::Path::new("out/x.typ"),
            std::path::Path::new("doc/index.md"),
            crate::cli::OutputFormat::Pdf,
        )
        .unwrap_err();
        assert!(err.to_string().contains(".pdf"), "{err}");
        let err = super::resolve_output(
            std::path::Path::new("out/x.pdf"),
            std::path::Path::new("doc/index.md"),
            crate::cli::OutputFormat::Typst,
        )
        .unwrap_err();
        assert!(err.to_string().contains(".typ"), "{err}");
    }

    /// `build` writes the output and then fails when a diagram does not
    /// render. The D2 source is invalid, so the render fails with or
    /// without `d2` on PATH.
    #[test]
    fn build_fails_when_a_diagram_does_not_render() {
        use crate::cli::OutputFormat;
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("index.md");
        std::fs::write(
            &input,
            "---\ntitle: T\n---\n\n# Heading\n\n```d2\na -> {\n```\n",
        )
        .unwrap();
        let theme = crate::theme::Theme::embedded("default");
        let cache = crate::cache::Cache::new(None, true).unwrap();
        for (format, name) in [
            (OutputFormat::Html, "out.html"),
            (OutputFormat::HtmlMulti, "site"),
            (OutputFormat::Typst, "out.typ"),
            (OutputFormat::Docx, "out.docx"),
        ] {
            let output = dir.path().join(name);
            let err = super::build_command(
                &crate::debug::DebugDumper::new(false),
                &cache,
                &theme,
                super::BuildCommandOptions {
                    format,
                    input: &input,
                    output: &output,
                    base: None,
                    broken_links: crate::cli::BrokenLinkMode::Warn,
                    meta_drops: &[],
                    meta_overrides: &[],
                    meta_file: None,
                    language: None,
                },
            )
            .expect_err(name);
            assert_eq!(err.to_string(), "1 diagram failed to render", "{name}");
            assert!(output.exists(), "{name}");
        }
    }

    /// `build -f docx` stops with an error when a drawio image has other
    /// content in its paragraph. The build does not write the output.
    #[test]
    fn build_docx_rejects_inline_drawio_image() {
        use crate::cli::OutputFormat;
        let dir = tempfile::tempdir().unwrap();
        let page = "<diagram name=\"P\"><mxGraphModel><root><mxCell id=\"0\" />\
                    </root></mxGraphModel></diagram>";
        std::fs::write(
            dir.path().join("two.drawio"),
            format!("<mxfile>{page}{page}</mxfile>"),
        )
        .unwrap();
        let theme = crate::theme::Theme::embedded("default");
        let cache = crate::cache::Cache::new(None, true).unwrap();
        for dest in ["two.drawio", "two.drawio#2"] {
            let input = dir.path().join("index.md");
            std::fs::write(&input, format!("x ![]({dest}) y\n")).unwrap();
            let output = dir.path().join("out.docx");
            let err = super::build_command(
                &crate::debug::DebugDumper::new(false),
                &cache,
                &theme,
                super::BuildCommandOptions {
                    format: OutputFormat::Docx,
                    input: &input,
                    output: &output,
                    base: None,
                    broken_links: crate::cli::BrokenLinkMode::Warn,
                    meta_drops: &[],
                    meta_overrides: &[],
                    meta_file: None,
                    language: None,
                },
            )
            .expect_err(dest);
            assert!(
                format!("{err:#}").contains(&format!(
                    "diagram image `{dest}` must be the only content of its paragraph"
                )),
                "{err:#}"
            );
            assert!(!output.exists(), "{dest}");
        }
    }

    /// The default theme renders page and site output when the front
    /// matter has no `title`.
    #[test]
    fn build_html_without_title() {
        use crate::cli::OutputFormat;
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("index.md");
        std::fs::write(&input, "# Heading\n\nText.\n").unwrap();
        let theme = crate::theme::Theme::embedded("default");
        let cache = crate::cache::Cache::new(None, true).unwrap();
        for (format, name) in [
            (OutputFormat::Html, "out.html"),
            (OutputFormat::HtmlMulti, "site"),
        ] {
            let output = dir.path().join(name);
            super::build_command(
                &crate::debug::DebugDumper::new(false),
                &cache,
                &theme,
                super::BuildCommandOptions {
                    format,
                    input: &input,
                    output: &output,
                    base: None,
                    broken_links: crate::cli::BrokenLinkMode::Warn,
                    meta_drops: &[],
                    meta_overrides: &[],
                    meta_file: None,
                    language: None,
                },
            )
            .unwrap_or_else(|err| panic!("{name}: {err:#}"));
        }
        let html = std::fs::read_to_string(dir.path().join("out.html")).unwrap();
        assert!(html.contains("<title></title>"), "{html}");
        assert!(!html.contains("<h1 class=\"title\">"), "{html}");
        let site = std::fs::read_to_string(dir.path().join("site/index.html")).unwrap();
        assert!(site.contains("<title>Heading</title>"), "{site}");
        assert!(!site.contains("<h1 class=\"title\">"), "{site}");
    }

    /// `--theme-set footnotes=sidenotes` gives page and site output the
    /// `footnote-body` spans and their CSS. The default gives neither.
    #[test]
    fn build_html_sidenotes_from_theme_parameter() {
        use crate::cli::OutputFormat;
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("index.md");
        std::fs::write(
            &input,
            "# Intro\n\nText[^a].\n\n[^a]: Note text.\n\n\
             :::include\n# [Part](a/part.md)\n:::\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.path().join("a")).unwrap();
        std::fs::write(
            dir.path().join("a/part.md"),
            "# Part\n\nMore[^b].\n\n[^b]: Part text.\n",
        )
        .unwrap();
        let cache = crate::cache::Cache::new(None, true).unwrap();
        let build = |sets: &[&str], format, output: &std::path::Path| {
            let sets: Vec<String> = sets.iter().map(|s| s.to_string()).collect();
            let theme = crate::theme::Theme::resolve(None, &sets).unwrap();
            super::build_command(
                &crate::debug::DebugDumper::new(false),
                &cache,
                &theme,
                super::BuildCommandOptions {
                    format,
                    input: &input,
                    output,
                    base: None,
                    broken_links: crate::cli::BrokenLinkMode::Warn,
                    meta_drops: &[],
                    meta_overrides: &[],
                    meta_file: None,
                    language: None,
                },
            )
            .unwrap();
        };
        let read = |path: std::path::PathBuf| std::fs::read_to_string(path).unwrap();
        let span = |text: &str| format!("<span class=\"footnote-body\" hidden>{text}</span>");

        build(
            &["footnotes=sidenotes"],
            OutputFormat::HtmlMulti,
            &dir.path().join("sn-site"),
        );
        for (path, text) in [
            ("sn-site/index.html", "Note text."),
            ("sn-site/a/part.html", "Part text."),
        ] {
            let html = read(dir.path().join(path));
            assert!(html.contains(&span(text)), "{html}");
            assert!(html.contains("(min-width: 100em)"), "{html}");
            assert!(html.contains(".footnote-body[hidden] {"), "{html}");
        }
        build(
            &["footnotes=sidenotes"],
            OutputFormat::Html,
            &dir.path().join("sn-page/out.html"),
        );
        let html = read(dir.path().join("sn-page/out.html"));
        assert!(html.contains(&span("Note text.")), "{html}");
        assert!(html.contains(&span("Part text.")), "{html}");
        assert!(html.contains("(min-width: 85em)"), "{html}");
        assert!(html.contains(".footnote-body[hidden] {"), "{html}");

        build(&[], OutputFormat::HtmlMulti, &dir.path().join("site"));
        build(&[], OutputFormat::Html, &dir.path().join("page/out.html"));
        for path in ["site/index.html", "site/a/part.html", "page/out.html"] {
            let html = read(dir.path().join(path));
            assert!(html.contains("role=\"doc-noteref\""), "{html}");
            assert!(!html.contains("footnote-body"), "{html}");
            // The sidenotes block of the template writes no byte.
            assert!(html.contains("monospace;\n  }\n  \n  </style>"), "{html}");
        }
    }

    /// A custom theme with the default templates and a theme.yaml without
    /// the `footnotes` and `mermaid` parameters gives endnotes and Mermaid
    /// diagrams that the browser renders.
    #[test]
    fn build_html_without_footnotes_and_mermaid_parameters_uses_the_defaults() {
        use crate::cli::OutputFormat;
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("index.md");
        std::fs::write(
            &input,
            "# Intro\n\nText[^a].\n\n[^a]: Note text.\n\n```mermaid\ngraph LR; A-->B\n```\n",
        )
        .unwrap();
        let default_theme = crate::theme::Theme::embedded("default");
        let theme_dir = dir.path().join("theme");
        std::fs::create_dir_all(&theme_dir).unwrap();
        for (format, name) in [
            (OutputFormat::Html, "template.html"),
            (OutputFormat::HtmlMulti, "template-multipage.html"),
        ] {
            let template = default_theme.template_for(format).unwrap();
            std::fs::write(theme_dir.join(name), template).unwrap();
        }
        let theme_yaml = include_str!("../themes/default/theme.yaml");
        let (theme_yaml, _) = theme_yaml
            .split_once("  # Footnotes in HTML output.\n")
            .unwrap();
        std::fs::write(theme_dir.join("theme.yaml"), theme_yaml).unwrap();
        let theme = crate::theme::Theme::custom(&theme_dir);
        let parameters = theme.parameters().unwrap();
        assert!(parameters.get("footnotes").is_none());
        assert!(parameters.get("mermaid").is_none());

        let cache = crate::cache::Cache::new(None, true).unwrap();
        for (format, output) in [
            (OutputFormat::HtmlMulti, dir.path().join("site")),
            (OutputFormat::Html, dir.path().join("page/out.html")),
        ] {
            super::build_command(
                &crate::debug::DebugDumper::new(false),
                &cache,
                &theme,
                super::BuildCommandOptions {
                    format,
                    input: &input,
                    output: &output,
                    base: None,
                    broken_links: crate::cli::BrokenLinkMode::Warn,
                    meta_drops: &[],
                    meta_overrides: &[],
                    meta_file: None,
                    language: None,
                },
            )
            .unwrap();
        }
        for path in ["site/index.html", "page/out.html"] {
            let html = std::fs::read_to_string(dir.path().join(path)).unwrap();
            assert!(html.contains("role=\"doc-noteref\""), "{html}");
            assert!(!html.contains("footnote-body"), "{html}");
            assert!(html.contains("<pre class=\"mermaid\">"), "{html}");
            assert!(html.contains("/npm/mermaid@"), "{html}");
        }
    }

    /// Page and site output write the search index to one script in
    /// `assets/`; the pages load it by path. `--theme-set search=off`
    /// writes no index and no search field.
    #[test]
    fn build_html_search_index_in_assets() {
        use crate::cli::OutputFormat;
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("index.md");
        std::fs::write(
            &input,
            "---\ntitle: Guide\n---\n# Intro\n\nUniqueword.\n\n\
             ```html\n<script>x()</script>\n```\n\n\
             :::include\n# [Part](a/part.md)\n:::\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.path().join("a")).unwrap();
        std::fs::write(dir.path().join("a/part.md"), "# Part\n\nText.\n").unwrap();
        let cache = crate::cache::Cache::new(None, true).unwrap();
        let build = |sets: &[&str], format, output: &std::path::Path| {
            let sets: Vec<String> = sets.iter().map(|s| s.to_string()).collect();
            let theme = crate::theme::Theme::resolve(None, &sets).unwrap();
            super::build_command(
                &crate::debug::DebugDumper::new(false),
                &cache,
                &theme,
                super::BuildCommandOptions {
                    format,
                    input: &input,
                    output,
                    base: None,
                    broken_links: crate::cli::BrokenLinkMode::Warn,
                    meta_drops: &[],
                    meta_overrides: &[],
                    meta_file: None,
                    language: None,
                },
            )
            .unwrap();
        };
        let read = |path: std::path::PathBuf| std::fs::read_to_string(path).unwrap();

        let site = dir.path().join("site");
        build(&[], OutputFormat::HtmlMulti, &site);
        let index = read(site.join("assets/search-index.js"));
        assert!(
            index.starts_with("window.DOCBAKE_SEARCH_INDEX = [{"),
            "{index}"
        );
        assert!(index.contains("Uniqueword"), "{index}");
        let part = read(site.join("a/part.html"));
        assert!(part.contains("class=\"search-input\""), "{part}");
        assert!(
            part.contains("    ASSET_PREFIX + 'assets/search-index.js'\n"),
            "{part}"
        );
        assert!(part.contains("var ASSET_PREFIX = '../';"), "{part}");
        assert!(!part.contains("Uniqueword"), "{part}");

        let page = dir.path().join("page/out.html");
        build(&[], OutputFormat::Html, &page);
        let index = read(dir.path().join("page/assets/search-index.js"));
        assert!(index.contains("\"href\":\"#intro\""), "{index}");
        let html = read(page.clone());
        assert!(html.contains("    'assets/search-index.js'\n"), "{html}");
        assert!(!html.contains("\"snippet\""), "{html}");

        // `inline`: each page holds the index; a `</script>` in the text
        // does not end the `<script>` element.
        for (format, output, html) in [
            (
                OutputFormat::HtmlMulti,
                "inline-site",
                "inline-site/a/part.html",
            ),
            (
                OutputFormat::Html,
                "inline-page/out.html",
                "inline-page/out.html",
            ),
        ] {
            let output = dir.path().join(output);
            build(&["search=inline"], format, &output);
            let root = dir.path().join(html.split('/').next().unwrap());
            assert!(!root.join("assets/search-index.js").exists(), "{html}");
            let html = read(dir.path().join(html));
            assert!(html.contains("class=\"search-input\""), "{html}");
            assert!(html.contains(
                "<script src=\"https://cdn.jsdelivr.net/npm/fuse.js@6.6.2/dist/fuse.min.js\">"
            ));
            assert!(html.contains("window.DOCBAKE_SEARCH_INDEX = [{"), "{html}");
            assert!(html.contains("Uniqueword"), "{html}");
            assert!(html.contains("\\u003c/script>"), "{html}");
            assert_eq!(
                html.matches("</script>").count(),
                html.matches("<script").count()
            );
        }

        for (format, output, html) in [
            (OutputFormat::HtmlMulti, "off-site", "off-site/index.html"),
            (OutputFormat::Html, "off-page/out.html", "off-page/out.html"),
        ] {
            let output = dir.path().join(output);
            build(&["search=off"], format, &output);
            let root = if matches!(format, OutputFormat::Html) {
                output.parent().unwrap().to_path_buf()
            } else {
                output
            };
            assert!(!root.join("assets/search-index.js").exists(), "{html}");
            let html = read(dir.path().join(html));
            assert!(!html.contains("class=\"search-input\""), "{html}");
            assert!(!html.contains("fuse.js"), "{html}");
        }
    }

    fn write_language_set(root: &std::path::Path) -> Vec<std::path::PathBuf> {
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "doc/en/index.md",
            "---\ntitle: Guide\nlang: en-US\n---\n# Intro {#intro}\n\n\
             :::include\n# [Part](a/part.md)\n:::\n",
        );
        write("doc/en/a/part.md", "# Part {#part}\n\nText.\n");
        write(
            "doc/es/index.md",
            "---\ntitle: Guía\nlang: es-ES\n---\n# Introducción {#intro}\n",
        );
        vec![root.join("doc/en/index.md"), root.join("doc/es/index.md")]
    }

    fn build_language_set(
        root: &std::path::Path,
        inputs: &[std::path::PathBuf],
        format: crate::cli::OutputFormat,
        output: &std::path::Path,
        meta_overrides: &[(String, String)],
    ) -> anyhow::Result<()> {
        super::build_language_set_command(
            &crate::debug::DebugDumper::new(false),
            &crate::cache::Cache::new(None, true).unwrap(),
            &crate::theme::Theme::embedded("default"),
            inputs,
            super::BuildCommandOptions {
                format,
                input: &inputs[0],
                output,
                base: Some(&root.join("doc")),
                broken_links: crate::cli::BrokenLinkMode::Warn,
                meta_drops: &[],
                meta_overrides,
                meta_file: None,
                language: None,
            },
        )
    }

    #[test]
    fn build_site_language_set() {
        let dir = tempfile::tempdir().unwrap();
        let inputs = write_language_set(dir.path());
        let out = dir.path().join("site");
        build_language_set(
            dir.path(),
            &inputs,
            crate::cli::OutputFormat::HtmlMulti,
            &out,
            &[],
        )
        .unwrap();

        let read = |path: &str| std::fs::read_to_string(out.join(path)).unwrap();
        let redirect = read("index.html");
        assert!(redirect.contains("url=en/index.html"), "{redirect}");

        let part = read("en/a/part.html");
        assert!(part.contains("<details class=\"lang-switch\""), "{part}");
        assert!(part.contains("hreflang=\"en-US\" href=\"../../en/a/part.html\""));
        // `es` has no `a/part.html`: the link goes to its root page and
        // there is no alternate link.
        assert!(part.contains("href=\"../../es/index.html\""), "{part}");
        assert!(!part.contains("hreflang=\"es-ES\""), "{part}");

        let es = read("es/index.html");
        assert!(es.contains("<html lang=\"es-ES\""), "{es}");
        assert!(es.contains("hreflang=\"en-US\" href=\"../en/index.html\""));
        assert!(es.contains(">ES</summary>"), "{es}");
    }

    #[test]
    fn build_site_language_set_pdf_link() {
        let dir = tempfile::tempdir().unwrap();
        let inputs = write_language_set(dir.path());
        let pdf_link = |out: &std::path::Path, path: &str| {
            let html = std::fs::read_to_string(out.join(path)).unwrap();
            let start = html.find("class=\"pdf-link\" href=\"")?;
            let rest = &html[start + 23..];
            Some(rest[..rest.find('"').unwrap()].to_string())
        };

        // A map: each language gets its own path; a relative path gets
        // the prefix of the page; a language without a path has no link.
        let out = dir.path().join("map");
        let meta = [("pdf.en".to_string(), "../pdf/en.pdf".to_string())];
        build_language_set(
            dir.path(),
            &inputs,
            crate::cli::OutputFormat::HtmlMulti,
            &out,
            &meta,
        )
        .unwrap();
        assert_eq!(pdf_link(&out, "en/index.html").unwrap(), "../pdf/en.pdf");
        assert_eq!(
            pdf_link(&out, "en/a/part.html").unwrap(),
            "../../pdf/en.pdf"
        );
        assert_eq!(pdf_link(&out, "es/index.html"), None);

        // A string: all languages use it; a URL stays as it is.
        let out = dir.path().join("url");
        let meta = [("pdf".to_string(), "https://example.com/g.pdf".to_string())];
        build_language_set(
            dir.path(),
            &inputs,
            crate::cli::OutputFormat::HtmlMulti,
            &out,
            &meta,
        )
        .unwrap();
        for path in ["en/a/part.html", "es/index.html"] {
            assert_eq!(
                pdf_link(&out, path).unwrap(),
                "https://example.com/g.pdf",
                "{path}"
            );
        }
    }

    #[test]
    fn build_page_language_set() {
        let dir = tempfile::tempdir().unwrap();
        let inputs = write_language_set(dir.path());
        let out = dir.path().join("page");
        build_language_set(
            dir.path(),
            &inputs,
            crate::cli::OutputFormat::Html,
            &out,
            &[],
        )
        .unwrap();

        let es = std::fs::read_to_string(out.join("es/index.html")).unwrap();
        assert!(es.contains("hreflang=\"en-US\" href=\"../en/index.html\""));
        assert!(es.contains(">ES</summary>"), "{es}");
        let redirect = std::fs::read_to_string(out.join("index.html")).unwrap();
        assert!(redirect.contains("url=en/index.html"), "{redirect}");

        let err = build_language_set(
            dir.path(),
            &inputs,
            crate::cli::OutputFormat::Html,
            &dir.path().join("out.html"),
            &[],
        )
        .unwrap_err();
        assert!(err.to_string().contains("must be a directory"), "{err:#}");
    }

    #[test]
    fn language_set_rejects_same_code_and_other_formats() {
        let dir = tempfile::tempdir().unwrap();
        let inputs = write_language_set(dir.path());
        let out = dir.path().join("out");
        let lang = [("lang".to_string(), "en-GB".to_string())];
        let err = build_language_set(
            dir.path(),
            &inputs,
            crate::cli::OutputFormat::HtmlMulti,
            &out,
            &lang,
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("same language code 'en'"),
            "{err:#}"
        );

        let err = build_language_set(
            dir.path(),
            &inputs,
            crate::cli::OutputFormat::Pdf,
            &out,
            &[],
        )
        .unwrap_err();
        assert!(err.to_string().contains("page or site format"), "{err:#}");
    }

    #[test]
    fn build_input_takes_several_files() {
        use clap::Parser;

        let cli = crate::cli::Cli::try_parse_from([
            "docbake", "build", "-f", "site", "-i", "en.md", "es.md", "-o", "out",
        ])
        .unwrap();
        match cli.command {
            crate::cli::Command::Build { input, .. } => assert_eq!(input.len(), 2),
            other => panic!("expected build command, got {other:?}"),
        }
    }

    /// `check -f docx` renders Mermaid to PNG with `mmdc` only, as the
    /// DOCX build does. Without `mmdc` the check fails; PDF falls back to
    /// the built-in SVG renderer.
    #[test]
    fn check_mermaid_docx_requires_mmdc() {
        use crate::cli::CheckFormat;
        let missing = "/nonexistent/mmdc";
        let src = "flowchart LR; A-->B";
        let err = super::check_render_mermaid(CheckFormat::Docx, Some(missing), src)
            .expect_err("docx without mmdc");
        assert!(
            err.to_string()
                .starts_with("DOCX renders Mermaid only with mmdc:"),
            "{err}"
        );
        super::check_render_mermaid(CheckFormat::Pdf, Some(missing), src)
            .expect("pdf falls back to the built-in renderer");
    }

    /// `check` fails on a visible link to an anchor that the document
    /// does not have.
    #[test]
    fn check_fails_on_broken_same_file_anchor() {
        use crate::cli::CheckFormat;
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("index.md");
        std::fs::write(&input, "# Heading\n\nSee [x](#missing).\n").unwrap();
        let err = super::check_command(
            &crate::debug::DebugDumper::new(false),
            &crate::cache::Cache::new(None, true).unwrap(),
            &crate::theme::Theme::embedded("default"),
            CheckFormat::Html,
            &input,
            None,
            &[],
            &[],
            None,
        )
        .expect_err("broken anchor");
        assert_eq!(err.to_string(), "aborting due to 1 visible broken target");
    }

    /// `check -f html` renders the dark copies that the HTML output has, and
    /// counts one error for each diagram. A cached SVG that is not valid
    /// UTF-8 is a failure, without a diagram tool.
    #[test]
    fn check_html_renders_dark_diagrams() {
        use crate::cli::CheckFormat;
        use crate::diagram::{store_html_svg, DiagramType, DiagramVariant};

        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("index.md");
        let check = |kind, language: &str, light: &[u8], dark: &[u8], params: &[&str]| {
            std::fs::write(&input, format!("```{language}\na\n```\n")).unwrap();
            let params: Vec<String> = params.iter().map(|p| p.to_string()).collect();
            let theme = crate::theme::Theme::resolve(None, &params).unwrap();
            let cache = crate::cache::Cache::new(Some(dir.path().join("cache")), false).unwrap();
            for (variant, svg) in [(DiagramVariant::Light, light), (DiagramVariant::Dark, dark)] {
                let themes = theme.diagram_themes(variant).unwrap();
                store_html_svg(&cache, kind, "a\n", &themes, variant, svg);
            }
            super::check_command(
                &crate::debug::DebugDumper::new(false),
                &cache,
                &theme,
                CheckFormat::Html,
                &input,
                None,
                &[],
                &[],
                None,
            )
            .map_err(|e| e.to_string())
        };
        let (good, bad) = (b"<svg/>".as_slice(), b"\xff".as_slice());
        let error = Err("aborting due to 1 diagram error".to_string());
        let both = "diagram-variants=both";

        let d2 = |light, dark, params: &[&str]| check(DiagramType::D2, "d2", light, dark, params);
        assert_eq!(d2(good, bad, &[]), Ok(()));
        assert_eq!(d2(good, good, &[both]), Ok(()));
        assert_eq!(d2(good, bad, &[both]), error);
        assert_eq!(d2(bad, bad, &[both]), error);

        let mermaid = |params: &[&str]| check(DiagramType::Mermaid, "mermaid", good, bad, params);
        assert_eq!(mermaid(&[both]), Ok(()));
        assert_eq!(mermaid(&[both, "mermaid=svg"]), error);
    }

    /// A visible-target issue shows the source path relative to the base
    /// directory and the source line of the link or image.
    #[test]
    fn visible_target_issue_shows_relative_path_and_line() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        let input = dir.path().join("index.md");
        std::fs::write(
            &input,
            "# Heading\n\n:::include\n# [Doc](sub/doc.md)\n:::\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("sub/doc.md"),
            "# Doc\n\nSee [other](nofile.md#x).\n\n![pic](nopic.png)\n",
        )
        .unwrap();
        let build = super::prepare_document(
            &crate::debug::DebugDumper::new(false),
            dir.path(),
            &input,
            None,
            super::BrokenLinkMode::Warn,
        )
        .unwrap();
        let profile = super::RenderProfile::from_metadata(
            super::EffectiveFormat::from(crate::cli::CheckFormat::Html),
            &build.document_metadata(),
        )
        .unwrap();
        let issues = super::visible_target_issues(build.graph(), dir.path(), &profile).unwrap();
        assert_eq!(
            issues,
            vec![
                "sub/doc.md:3: unresolved visible link target `nofile.md#x`".to_string(),
                "sub/doc.md:5: unresolved visible image target `nopic.png`".to_string(),
            ]
        );
    }

    /// The visible-target issues of one graph depend on the format of the
    /// profile. A link to an ID in a block that the format hides is an
    /// issue only for that format.
    #[test]
    fn visible_target_issues_depend_on_the_format() {
        use crate::cli::CheckFormat;
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("index.md");
        std::fs::write(
            &input,
            "# Heading\n\nSee [x](#hid).\n\nSee [y](nofile.md).\n\n![pic](nopic.png)\n\n\
             :::{if-format=\"html\"}\n## H {#hid}\n:::\n",
        )
        .unwrap();
        let build = super::prepare_document(
            &crate::debug::DebugDumper::new(false),
            dir.path(),
            &input,
            None,
            super::BrokenLinkMode::Warn,
        )
        .unwrap();
        let issues = |format: CheckFormat| {
            let profile = super::RenderProfile::from_metadata(
                super::EffectiveFormat::from(format),
                &build.document_metadata(),
            )
            .unwrap();
            super::visible_target_issues(build.graph(), dir.path(), &profile).unwrap()
        };
        assert_eq!(
            issues(CheckFormat::Pdf),
            vec![
                "index.md:3: visible link target `#hid` is in a block hidden for this \
                 format or variant"
                    .to_string(),
                "index.md:5: unresolved visible link target `nofile.md`".to_string(),
                "index.md:7: unresolved visible image target `nopic.png`".to_string(),
            ]
        );
        assert_eq!(
            issues(CheckFormat::Html),
            vec![
                "index.md:5: unresolved visible link target `nofile.md`".to_string(),
                "index.md:7: unresolved visible image target `nopic.png`".to_string(),
            ]
        );
    }

    /// `check` fails on a visible link to an ID that only a hidden
    /// conditional block has. The same link passes for the format that
    /// shows the block.
    #[test]
    fn check_fails_on_link_to_hidden_anchor() {
        use crate::cli::CheckFormat;
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("index.md");
        std::fs::write(
            &input,
            "# Heading\n\nSee [x](#hid).\n\n:::{if-format=\"html\"}\n## H {#hid}\n:::\n",
        )
        .unwrap();
        let theme = crate::theme::Theme::embedded("default");
        let cache = crate::cache::Cache::new(None, true).unwrap();
        let check = |format| {
            super::check_command(
                &crate::debug::DebugDumper::new(false),
                &cache,
                &theme,
                format,
                &input,
                None,
                &[],
                &[],
                None,
            )
        };
        let err = check(CheckFormat::Pdf).expect_err("hidden anchor");
        assert_eq!(err.to_string(), "aborting due to 1 visible broken target");
        check(CheckFormat::Html).expect("visible anchor");
    }

    /// `check -f pdf` fails on an image width without a unit. A `px`
    /// width passes.
    #[test]
    fn check_pdf_fails_on_image_width_without_unit() {
        use crate::cli::CheckFormat;
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("index.md");
        std::fs::write(dir.path().join("img.png"), b"").unwrap();
        let theme = crate::theme::Theme::embedded("default");
        let cache = crate::cache::Cache::new(None, true).unwrap();
        let check = |body: &str| {
            std::fs::write(&input, body).unwrap();
            super::check_command(
                &crate::debug::DebugDumper::new(false),
                &cache,
                &theme,
                CheckFormat::Pdf,
                &input,
                None,
                &[],
                &[],
                None,
            )
        };
        let err = check("# H\n\n![a](img.png){width=200}\n").expect_err("bare number");
        assert_eq!(err.to_string(), "aborting due to 1 invalid size");
        check("# H\n\n![a](img.png){width=200px}\n").expect("px width");
        check("# H\n\n:::{if-format=\"html\"}\n![a](img.png){width=200}\n:::\n")
            .expect("hidden bare number");
    }
}
