//! Document translation.

mod agent;
mod api;
mod blob;
mod config;
mod front_matter;
mod glossary;
mod pin;
mod state;
mod task;
mod verify;

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::{Map as JsonMap, Value as JsonValue};
use serde_yaml::Mapping;

use crate::cli::BrokenLinkMode;
use crate::conditional::{EffectiveFormat, RenderProfile};
use crate::debug::DebugDumper;
use crate::graph::build::{
    has_meta_block, parse_document_graph_with_options, split_front_matter, ParseOptions, DELIMITERS,
};
use crate::graph::{DocumentGraph, PrepareOptions};
use crate::structure::{self, FileText, Finding, Severity};

use front_matter::SourceRef;
use state::State;
use task::Mode;

/// The hash of the `source` value in the text that the checks read when the
/// target file has no other hash before the run. No file has this blob ID,
/// so a target file with it is stale and has no baseline.
const PENDING_HASH: &str = "0000000000000000000000000000000000000000";

/// The maximum number of link repair rounds of a run.
const LINK_REPAIR_ROUNDS: usize = 2;

/// The formats of the link check, in the order of its issues.
const LINK_CHECK_FORMATS: [EffectiveFormat; 5] = [
    EffectiveFormat::Html,
    EffectiveFormat::Pdf,
    EffectiveFormat::Docx,
    EffectiveFormat::Confluence,
    EffectiveFormat::Markdown,
];

/// Arguments of the `translate` command.
pub(crate) struct Options<'a> {
    pub source_index: &'a Path,
    pub target_dir: &'a Path,
    /// The target language tag. The command-line parser checks the tag.
    pub lang: &'a str,
    pub base: Option<&'a Path>,
    pub translator: Option<&'a str>,
    pub translator_config: Option<&'a Path>,
    pub file: &'a [PathBuf],
    pub force: bool,
    pub full: bool,
    pub check: bool,
    pub touch: bool,
}

/// The values that are the same for each file of a run.
struct RunContext<'a> {
    base_dir: &'a Path,
    source_lang: &'a str,
    target_lang: &'a str,
    full: bool,
    translator: &'a config::Translator,
    glossary: Option<&'a glossary::Glossary>,
    /// The `git` program when the base directory is in a git work tree.
    git: Option<&'a Path>,
    /// The linked automatic IDs of each source file (see `linked_ids`).
    linked_ids: &'a HashMap<PathBuf, Vec<(usize, String)>>,
}

/// Source files of the document and their target paths.
pub(crate) struct Walk {
    /// Source files with a target path, in include order.
    pub(crate) files: Vec<SourceFile>,
    /// Source files outside the source directory, in include order.
    pub(crate) no_target: Vec<PathBuf>,
}

/// A source file and its target path.
pub(crate) struct SourceFile {
    pub(crate) source: PathBuf,
    pub(crate) target: PathBuf,
    /// Full text of the source file on disk.
    pub(crate) text: String,
}

impl SourceFile {
    /// Returns the raw front matter of the source file, if it has one.
    pub(crate) fn front_matter(&self) -> Option<String> {
        split_front_matter(&self.text).0
    }
}

/// Runs the `translate` command and writes the diagnostics of the
/// translation to stderr. See `run_to`.
pub(crate) fn run(logger: &DebugDumper, options: Options<'_>) -> Result<()> {
    run_to(logger, options, &mut io::stderr())
}

/// Runs the `translate` command and writes the diagnostics of the
/// translation to `out`.
///
/// Checks the source index and the base directory. Reads the include graph
/// of the source index, creates the target directory, and computes the
/// target path of each source file. Selects the source files that `--file`
/// names, or all source files when there is no `--file` option.
///
/// Then the function writes a warning for each source file with no target
/// path, and does the root file check of `check_root_front_matter`.
/// It computes the state of the target file of each selected file, and
/// applies `--force` to find the files that need translation. It writes a
/// warning for each unmanaged file that it skips. It scans the target
/// directory for orphans. When a file needs translation, it reads the
/// source language, the glossary, and the translator configuration, and
/// calls `translate_file` for each such file in include order. Then it
/// does the link repair of the translated files (see `repair_links`), and
/// formats them (see `format_files`).
///
/// Then the function writes one `orphan:` line for each orphan, does the
/// link check of `link_check` on the target index, and writes the summary
/// line (see `Summary`) as the last line. The result is an error when one
/// or more files failed. Link errors and a link check that did not run do
/// not make the result an error. A run that stops with an error writes no
/// orphan lines, does no link check, and writes no summary line. A write
/// error of the diagnostics of a file stops the run after the steps of
/// that file (see `KeepFirstError`).
///
/// With `--check`, the function does not create the target directory. After
/// the file selection, it calls `check`, prints the check report to stdout,
/// and returns. The result is an error when the count that `check` returns
/// is more than zero. If the target directory does not exist, the function
/// gives no target directory to `check`.
///
/// With `--touch`, the function also does not create the target directory.
/// After the file selection, it calls `touch` and returns.
fn run_to(logger: &DebugDumper, options: Options<'_>, out: &mut dyn Write) -> Result<()> {
    let (source, base_dir) = crate::resolve_input_and_base(options.source_index, options.base)?;
    let graph = parse_document_graph_with_options(
        &base_dir,
        logger,
        &source,
        ParseOptions {
            transform_diagram_images: false,
        },
    )?;
    if !options.check && !options.touch {
        fs::create_dir_all(options.target_dir).with_context(|| {
            format!(
                "failed to create target dir {}",
                options.target_dir.display()
            )
        })?;
    }
    let mut exists = true;
    let target_dir = match options.target_dir.canonicalize() {
        Err(err) if (options.check || options.touch) && err.kind() == io::ErrorKind::NotFound => {
            exists = false;
            std::path::absolute(options.target_dir)
        }
        result => result,
    }
    .with_context(|| {
        format!(
            "failed to resolve target dir {}",
            options.target_dir.display()
        )
    })?;
    let walk = walk(&graph, &source, &target_dir)?;
    let selected = state::select(&walk, options.file)?;
    if options.check {
        let (report, count) = check(exists.then_some(target_dir.as_path()), &walk, &selected)?;
        print!("{report}");
        if count > 0 {
            bail!("translate --check: {count} file(s) need translation");
        }
        return Ok(());
    }
    if options.touch {
        let source_dir = source.parent().unwrap_or(&base_dir);
        return touch(&base_dir, source_dir, &selected, out);
    }
    let mut summary = Summary::default();
    for path in &walk.no_target {
        writeln!(
            out,
            "warning: {}: the file has no target path (it is outside the source directory); \
             docbake does not translate it",
            task_path(&base_dir, path)
        )?;
        summary.warnings += 1;
    }
    let metadata = &graph.root_document().metadata;
    let root = walk
        .files
        .iter()
        .find(|file| file.source == source)
        .expect("the source index is in the source directory");
    check_root_front_matter(&base_dir, root, metadata)?;
    let mut todo = Vec::new();
    for file in selected {
        let state = state::state(file)?;
        if state == State::Unmanaged && !options.force {
            writeln!(
                out,
                "warning: {}: the target file has no `source` field; docbake did not \
                 translate it (use --force)",
                task_path(&base_dir, &file.target)
            )?;
            summary.warnings += 1;
        }
        if state.needs_translation(options.force) {
            todo.push(file);
        } else {
            summary.skipped += 1;
        }
    }
    let orphans = state::orphans(&target_dir, &walk)?;
    if !todo.is_empty() {
        let source_lang = crate::lang::document_lang(metadata)?;
        let source_dir = source.parent().unwrap_or(&base_dir);
        let glossary = glossary::load(metadata, &base_dir, source_dir)?;
        let translator = config::load(options.translator_config, options.translator)?;
        let git = blob::work_tree_git(&base_dir);
        let linked_ids = linked_ids(logger, &base_dir, &source)?;
        let cx = RunContext {
            base_dir: &base_dir,
            source_lang,
            target_lang: options.lang,
            full: options.full,
            translator: &translator,
            glossary: glossary.as_ref(),
            git: git.as_deref(),
            linked_ids: &linked_ids,
        };
        let mut translated = Vec::new();
        for file in todo {
            let mut file_out = KeepFirstError { out, error: None };
            let outcome = translate_file(&cx, file, None, &mut file_out)?;
            if let Some(err) = file_out.error {
                return Err(err.into());
            }
            match outcome {
                Outcome::Translated { warnings } => {
                    summary.translated += 1;
                    summary.warnings += warnings;
                    translated.push(file);
                }
                Outcome::Failed { warnings } => {
                    summary.failed += 1;
                    summary.warnings += warnings;
                }
            }
        }
        summary.warnings += repair_links(logger, &cx, &root.target, &translated, out)?;
        summary.warnings += format_files(&base_dir, &translated, out)?;
    }
    for path in &orphans {
        writeln!(out, "orphan: {}", task_path(&base_dir, path))?;
    }
    summary.orphans = orphans.len();
    summary.link_errors = link_check(logger, &base_dir, &root.target, out)?;
    writeln!(out, "{summary}")?;
    if summary.failed > 0 {
        bail!("translate: {} file(s) failed", summary.failed);
    }
    Ok(())
}

/// The diagnostics output of one file.
///
/// A failed write to `out` does not stop the steps of the file. The first
/// error of `out` goes to `error`, and the writer then drops all later
/// text. Thus docbake restores the target file or writes it, and writes
/// `<target>.rejected`, also when it cannot write the diagnostics. The
/// caller returns the kept error after the file.
struct KeepFirstError<'a> {
    out: &'a mut dyn Write,
    /// The first write error of `out`, or `None`.
    error: Option<io::Error>,
}

impl Write for KeepFirstError<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.error.is_some() {
            return Ok(buf.len());
        }
        match self.out.write(buf) {
            // `write_all` writes the text again after this error.
            Err(err) if err.kind() == io::ErrorKind::Interrupted => Err(err),
            Err(err) => {
                self.error = Some(err);
                Ok(buf.len())
            }
            result => result,
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.error.is_some() {
            return Ok(());
        }
        if let Err(err) = self.out.flush() {
            self.error = Some(err);
        }
        Ok(())
    }
}

/// The counts of a `translate` run.
#[derive(Default)]
struct Summary {
    /// Files with a new target file.
    translated: usize,
    /// Selected files that docbake did not translate: files with a current
    /// target file, and unmanaged files without `--force`.
    skipped: usize,
    /// Files that `translate_file` failed.
    failed: usize,
    /// The `warning:` lines that docbake wrote. Lines of the agent output
    /// are not in the count.
    warnings: usize,
    /// Orphans in the target directory.
    orphans: usize,
    /// The number of different link errors, or `None` when the link check
    /// did not run.
    link_errors: Option<usize>,
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "summary: translated {}, skipped {}, failed {}, warnings {}, orphans {}, ",
            self.translated, self.skipped, self.failed, self.warnings, self.orphans
        )?;
        match self.link_errors {
            Some(count) => write!(f, "link errors {count}"),
            None => f.write_str("link errors not checked"),
        }
    }
}

/// Does the link check of `docbake check` on the target index `index` and
/// writes one `error:` line to `out` for each different issue. Returns the
/// number of these issues.
///
/// The check reads the include graph of `index` with the base directory
/// `base_dir`. When `index` does not exist, is not below `base_dir`, or the
/// check gives an error, the function writes one `note:` line with the
/// cause and returns `None`.
fn link_check(
    logger: &DebugDumper,
    base_dir: &Path,
    index: &Path,
    out: &mut dyn Write,
) -> Result<Option<usize>> {
    let shown = task_path(base_dir, index);
    let cause = match index.canonicalize() {
        Err(err) if err.kind() == io::ErrorKind::NotFound => format!("{shown} does not exist"),
        Err(err) => format!("failed to resolve {shown}: {err}"),
        Ok(index) if !index.starts_with(base_dir) => format!(
            "{shown} is not below the base directory {} (use -b)",
            base_dir.display()
        ),
        Ok(index) => match link_issues(logger, base_dir, &index) {
            Ok(issues) => {
                for issue in &issues {
                    writeln!(out, "error: {issue}")?;
                }
                return Ok(Some(issues.len()));
            }
            Err(err) => format!("{err:#}"),
        },
    };
    writeln!(out, "note: the link check did not run: {cause}")?;
    Ok(None)
}

/// Returns the issues of `visible_target_issues` for the canonical target
/// index `index` in each format, in the order Html, Pdf, Docx, Confluence,
/// Markdown. Each different issue is in the result one time, at its first
/// position.
fn link_issues(logger: &DebugDumper, base_dir: &Path, index: &Path) -> Result<Vec<String>> {
    let prepared =
        crate::graph::prepare_document(logger, base_dir, index, None, BrokenLinkMode::Warn)?;
    let metadata = prepared.document_metadata();
    let mut seen = HashSet::new();
    let mut issues = Vec::new();
    for format in LINK_CHECK_FORMATS {
        let profile = RenderProfile::from_metadata(format, &metadata)?;
        for issue in crate::visible_target_issues(prepared.graph(), base_dir, &profile)? {
            if seen.insert(issue.clone()) {
                issues.push(issue);
            }
        }
    }
    Ok(issues)
}

/// Runs the link repair of the files `translated`, the files that docbake
/// wrote in this run, and returns the number of `warning:` lines that it
/// wrote to `out`.
///
/// The function does at most `LINK_REPAIR_ROUNDS` rounds. Each round reads
/// the link problems of the target document of the target index
/// `target_index` (see `link_problems`). For each file of `translated` that
/// has problems, in include order, it calls `translate_file` with these
/// problems. A round in which no file has problems ends the repair. When
/// docbake cannot read the target document, the function stops and writes
/// nothing; the link check then writes the cause.
///
/// A failed link repair keeps the target file of the translation; it is
/// not a failed file of the summary.
fn repair_links(
    logger: &DebugDumper,
    cx: &RunContext<'_>,
    target_index: &Path,
    translated: &[&SourceFile],
    out: &mut dyn Write,
) -> Result<usize> {
    let mut warnings = 0;
    if translated.is_empty() {
        return Ok(warnings);
    }
    for _ in 0..LINK_REPAIR_ROUNDS {
        let Ok(problems) = link_problems(logger, cx.base_dir, target_index) else {
            return Ok(warnings);
        };
        let mut repaired = false;
        for file in translated {
            let Some(problems) = problems.get(&canonical(&file.target)) else {
                continue;
            };
            repaired = true;
            let mut file_out = KeepFirstError { out, error: None };
            let outcome = translate_file(cx, file, Some(problems), &mut file_out)?;
            if let Some(err) = file_out.error {
                return Err(err.into());
            }
            warnings += match outcome {
                Outcome::Translated { warnings } | Outcome::Failed { warnings } => warnings,
            };
        }
        if !repaired {
            break;
        }
    }
    Ok(warnings)
}

/// Formats the target file of each file of `translated`, the files that
/// docbake wrote in this run, with the formatter of the `fmt` command, and
/// returns the number of `warning:` lines that it wrote to `out`.
///
/// When docbake cannot read or format a target file, the function writes a
/// warning and keeps the file. For each block that the formatter does not
/// format, the function writes a warning with the line of the block in the
/// written file. An error of the write of a target file is an error of the
/// function.
fn format_files(base_dir: &Path, translated: &[&SourceFile], out: &mut dyn Write) -> Result<usize> {
    let mut warnings = 0;
    for file in translated {
        let formatted = fs::read_to_string(&file.target)
            .map_err(anyhow::Error::from)
            .and_then(|text| Ok((crate::fmt::format_markdown_with_warnings(&text)?, text)));
        let (formatted, text) = match formatted {
            Ok(result) => result,
            Err(err) => {
                writeln!(
                    out,
                    "warning: {}: failed to format the target file: {err:#}",
                    task_path(base_dir, &file.target)
                )?;
                warnings += 1;
                continue;
            }
        };
        for block in &formatted.not_formatted {
            writeln!(
                out,
                "{}",
                crate::fmt::command::not_formatted_warning(
                    task_path(base_dir, &file.target),
                    formatted.output_line(block.line),
                    &block.reason
                )
            )?;
            warnings += 1;
        }
        if formatted.text != text {
            write_file(&file.target, formatted.text.as_bytes())
                .with_context(|| format!("failed to write {}", file.target.display()))?;
        }
    }
    Ok(warnings)
}

/// Returns the canonical form of `path`, or `path` when it cannot be
/// resolved.
fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Reads the document of the index `index` with the canonical base
/// directory `base_dir` and returns the link problems that a change of a
/// link title can fix, for each canonical file path. Prints nothing.
///
/// A problem is an issue of the link check (see `link_issues`) at a line
/// where a link by heading title does not resolve. The problems of a file
/// are in order: each such issue, then the resolution messages of the
/// links by heading title at its line. Each problem is in the result one
/// time.
///
/// Errors: `index` does not exist or is not below `base_dir`, or docbake
/// cannot read the document.
fn link_problems(
    logger: &DebugDumper,
    base_dir: &Path,
    index: &Path,
) -> Result<HashMap<PathBuf, Vec<String>>> {
    let index = index.canonicalize()?;
    if !index.starts_with(base_dir) {
        bail!("{} is not below the base directory", index.display());
    }
    let (prepared, diagnostics) = crate::graph::prepare_quietly(
        logger,
        base_dir,
        &index,
        PrepareOptions {
            transform_diagram_images: true,
            ..Default::default()
        },
    )?;
    let mut by_title: HashMap<(PathBuf, usize), Vec<String>> = HashMap::new();
    for diagnostic in diagnostics.iter().filter(|diagnostic| diagnostic.by_title) {
        by_title
            .entry((canonical(&diagnostic.file), diagnostic.line))
            .or_default()
            .push(diagnostic.display_relative(base_dir));
    }
    let metadata = prepared.document_metadata();
    let mut problems: HashMap<PathBuf, Vec<String>> = HashMap::new();
    for format in LINK_CHECK_FORMATS {
        let profile = RenderProfile::from_metadata(format, &metadata)?;
        for issue in crate::visible_target_issues_in_files(prepared.graph(), base_dir, &profile)? {
            let file = canonical(&issue.file);
            let Some(messages) = by_title.get(&(file.clone(), issue.line)) else {
                continue;
            };
            let list = problems.entry(file).or_default();
            for problem in std::iter::once(&issue.text).chain(messages) {
                if !list.contains(problem) {
                    list.push(problem.clone());
                }
            }
        }
    }
    Ok(problems)
}

/// Reads the source document of the index `index` with the canonical base
/// directory `base_dir` and returns, for each canonical source file path,
/// the line and the automatic ID of each heading and caption that a link
/// with a `#id` fragment targets. The lines of a file are in order. Prints
/// nothing.
fn linked_ids(
    logger: &DebugDumper,
    base_dir: &Path,
    index: &Path,
) -> Result<HashMap<PathBuf, Vec<(usize, String)>>> {
    let (prepared, _) = crate::graph::prepare_quietly(
        logger,
        base_dir,
        index,
        PrepareOptions {
            transform_diagram_images: false,
            ..Default::default()
        },
    )?;
    let graph = prepared.graph();
    let mut ids: HashMap<PathBuf, Vec<(usize, String)>> = HashMap::new();
    for (doc_id, node_ref, id) in graph.linked_automatic_anchors() {
        let doc = graph.document(doc_id);
        let line = structure::node_line(&doc.arena, node_ref, &doc.source);
        ids.entry(doc.path.clone())
            .or_default()
            .push((line, id.to_string()));
    }
    for list in ids.values_mut() {
        list.sort_unstable();
        list.dedup();
    }
    Ok(ids)
}

/// Returns an error when the front matter that `front_matter::split` reads
/// from the root file `root` is different from the root metadata
/// `metadata` of the graph.
///
/// The graph reads the front matter of the root file with the Markdown
/// parser, which also accepts delimiter lines other than `---`. Then
/// `front_matter::split` finds no front matter, and a target file would get
/// a second block.
fn check_root_front_matter(
    base_dir: &Path,
    root: &SourceFile,
    metadata: &JsonMap<String, JsonValue>,
) -> Result<()> {
    let same = front_matter::split(&root.text)
        .ok()
        .and_then(|(mapping, _)| serde_json::to_value(mapping).ok())
        .is_some_and(|value| value.as_object() == Some(metadata));
    if !same {
        bail!("{}: {DELIMITERS}", task_path(base_dir, &root.source));
    }
    Ok(())
}

/// The translator of one file.
enum Translation<'a> {
    /// The conversation of an API translator. It continues in the repair
    /// round.
    Api(api::Conversation<'a>),
    /// An agent translator and the prompt of its first run. Each run is a
    /// new process.
    Agent(&'a config::Agent, String),
}

/// The result of `translate_file` for a file that did not stop the run.
enum Outcome {
    /// docbake wrote the target file.
    Translated {
        /// The number of `warning:` lines that docbake wrote for the file.
        warnings: usize,
    },
    /// The file failed.
    Failed {
        /// The number of `warning:` lines that docbake wrote for the file.
        warnings: usize,
    },
}

/// Translates the source file `file`, checks the result, and writes the
/// target file or rejects the result. Writes the diagnostics to `out`.
///
/// Returns `Outcome::Translated` when docbake wrote the target file. A
/// failure of the file is written to `out` as an `error:` line, and the
/// function returns `Outcome::Failed`. The run then continues with the
/// next file. Both outcomes have the number of `warning:` lines that
/// docbake wrote for the file; lines of the agent output are not in this
/// number. An error of a write by docbake (the target file, the restore,
/// `<target>.rejected`, the parent directory) is an error of the function
/// and stops the run. Each write replaces the entry at the path (see
/// `write_file`).
///
/// The steps:
///
/// 1. Check the source file: its front matter must be valid YAML with
///    exact `---` delimiter lines, and each relative link to a file that is
///    not Markdown must resolve from the target file. Get the glossary
///    terms of the file. A target path that exists and is not a regular
///    file fails the file.
/// 2. Select the mode from the target text before the run: create for a
///    missing target file; update for a hash that is different from the
///    hash of the source text, when the repository has the baseline and
///    `--full` is not set; else full update. Write the progress line.
/// 3. Run the translator. Build the front matter of its output again with
///    the pending `source` value (see `PENDING_HASH`), and run the checks
///    on this text.
/// 4. When the checks give findings, run one repair round with this text
///    and the findings, and run the checks again.
/// 5. When the checks give no errors, write the warnings, add the explicit
///    IDs that keep the linked automatic IDs of the source file (see
///    `pin::pin`), store the blob of the source file, write the target
///    file with the new `source` value, and delete `<target>.rejected`.
/// 6. Else write the findings, and for an agent translator the output of
///    the last run, restore the target file (agent translator only), and
///    write the text with the new `source` value to `<target>.rejected`.
///
/// A failed translator run is a failure of the file with no checks and no
/// repair round (see `translate_once`).
///
/// With `links`, the function does a link repair of the current target
/// file: the first run gets the link task with the problems `links` (see
/// `task::link_task`), and the mode of the progress line is
/// `link repair`. All other steps are the same.
fn translate_file(
    cx: &RunContext<'_>,
    file: &SourceFile,
    links: Option<&[String]>,
    out: &mut dyn Write,
) -> Result<Outcome> {
    let source_path = task_path(cx.base_dir, &file.source);
    let target_path = task_path(cx.base_dir, &file.target);
    let source_dir = file.source.parent().unwrap_or(cx.base_dir);
    let source_fm = match front_matter::split(&file.text) {
        Ok((mapping, _)) => mapping,
        Err(err) => {
            writeln!(out, "error: {source_path}: {err:#}")?;
            return Ok(Outcome::Failed { warnings: 0 });
        }
    };
    if file.front_matter().is_none() && has_meta_block(&file.text) {
        writeln!(out, "error: {source_path}: {DELIMITERS}")?;
        return Ok(Outcome::Failed { warnings: 0 });
    }
    let source_text = FileText {
        path: &source_path,
        text: &file.text,
    };
    let linked = verify::linked_files(cx.base_dir, source_text, &file.source, &file.target);
    if !linked.is_empty() {
        let warnings = write_findings(out, &linked)?;
        return Ok(Outcome::Failed { warnings });
    }
    let terms = match cx.glossary {
        Some(glossary) => match glossary::glossary_terms(&file.text, glossary, cx.target_lang) {
            Ok(terms) => terms,
            Err(err) => {
                writeln!(out, "error: {source_path}: {err:#}")?;
                return Ok(Outcome::Failed { warnings: 0 });
            }
        },
        None => Vec::new(),
    };
    let hash = blob::blob_id(file.text.as_bytes());
    let new_ref = match front_matter::source_ref(&file.source, &file.target, &hash) {
        Ok(new_ref) => new_ref,
        Err(err) => {
            writeln!(out, "error: {target_path}: {err:#}")?;
            return Ok(Outcome::Failed { warnings: 0 });
        }
    };
    let read = fs::symlink_metadata(&file.target).and_then(|metadata| {
        let file_type = metadata.file_type();
        if file_type.is_file() {
            fs::read_to_string(&file.target).map(Ok)
        } else {
            Ok(Err(file_type))
        }
    });
    let before = match read {
        Ok(Ok(text)) => Some(text),
        Ok(Err(file_type)) => {
            writeln!(
                out,
                "error: {target_path}: the target path is {}; docbake writes only regular files",
                path_kind(file_type)
            )?;
            return Ok(Outcome::Failed { warnings: 0 });
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => {
            writeln!(
                out,
                "error: {target_path}: failed to read the target file: {err}"
            )?;
            return Ok(Outcome::Failed { warnings: 0 });
        }
    };
    let mut target_fm = None;
    let mut old_hash = None;
    if let Some(before) = &before {
        let parsed = front_matter::split(before)
            .and_then(|(mapping, _)| Ok((front_matter::source_field(&mapping)?, mapping)));
        match parsed {
            Ok((source, mapping)) => {
                old_hash = source.map(|source| source.hash);
                target_fm = Some(mapping);
            }
            Err(err) => {
                writeln!(
                    out,
                    "error: {target_path}: failed to read the front matter: {err:#}"
                )?;
                return Ok(Outcome::Failed { warnings: 0 });
            }
        }
    }
    let baseline = match &old_hash {
        Some(old) if *old != hash && !cx.full => match blob::baseline(source_dir, old) {
            Ok(baseline) => Some(baseline),
            Err(err) => {
                writeln!(out, "error: {source_path}: {err:#}")?;
                return Ok(Outcome::Failed { warnings: 0 });
            }
        },
        _ => None,
    };
    let (mode, mut mode_name) = match (before.as_deref(), &baseline) {
        (None, _) => (Mode::Create, "create".to_string()),
        (Some(target), Some(Ok(baseline))) => {
            (Mode::Update { baseline, target }, "update".to_string())
        }
        (Some(target), Some(Err(reason))) => (
            Mode::FullUpdate { target },
            format!("full update; no baseline: {reason}"),
        ),
        (Some(target), None) => (Mode::FullUpdate { target }, "full update".to_string()),
    };
    let pending_ref = SourceRef {
        path: new_ref.path.clone(),
        hash: match old_hash {
            Some(old) if old != hash => old,
            _ => PENDING_HASH.to_string(),
        },
    };
    let input = task::Input {
        source_lang: cx.source_lang,
        target_lang: cx.target_lang,
        source_path: &source_path,
        target_path: &target_path,
        source_text: &file.text,
        mode,
        glossary: cx.glossary,
        terms: &terms,
    };
    let first = match links {
        Some(problems) => {
            mode_name = "link repair".to_string();
            task::link_task(&input, before.as_deref().unwrap_or_default(), problems)
        }
        None => task::task(&input),
    };
    writeln!(
        out,
        "translate: {source_path} -> {target_path} ({mode_name})"
    )?;
    if let Some(dir) = file.target.parent() {
        fs::create_dir_all(dir)
            .with_context(|| format!("failed to create directory {}", dir.display()))?;
    }
    let mut translation = match cx.translator {
        config::Translator::Api(api) => Translation::Api(api::Conversation::new(
            api,
            &first,
            before.clone().unwrap_or_default(),
            api::Workspace {
                base_dir: cx.base_dir,
                glossary: cx.glossary,
                target_lang: cx.target_lang,
                git: cx.git,
            },
        )),
        config::Translator::Agent(agent) => Translation::Agent(agent, first.text()),
    };
    let rebuild_with = |output: &str, source_ref: &SourceRef| {
        rebuild(
            &source_fm,
            target_fm.as_ref(),
            cx.target_lang,
            source_ref,
            output,
            &target_path,
        )
    };
    let mut repair: Option<(String, Vec<Finding>)> = None;
    loop {
        let Some((output, run)) = translate_once(
            cx,
            &mut translation,
            file,
            &input,
            before.as_deref(),
            repair.as_ref(),
            out,
        )?
        else {
            return Ok(Outcome::Failed { warnings: 0 });
        };
        let (checked, yaml_error) = rebuild_with(&output, &pending_ref)?;
        let target_text = FileText {
            path: &target_path,
            text: &checked,
        };
        let mut findings: Vec<Finding> = yaml_error.into_iter().collect();
        findings.extend(structure::structure(source_text, target_text));
        if let (Mode::Update { baseline, .. }, Some(before_text)) = (&input.mode, &before) {
            match verify::preservation(baseline, source_text, before_text, target_text, &terms) {
                Ok(preservation_findings) => findings.extend(preservation_findings),
                Err(err) => {
                    writeln!(out, "error: {target_path}: {err:#}")?;
                    if let Some(run) = &run {
                        write_agent_output(out, run)?;
                        restore(&file.target, before.as_deref())?;
                    }
                    return Ok(Outcome::Failed { warnings: 0 });
                }
            }
        }
        if cx.glossary.is_some() {
            match verify::glossary(&terms, source_text, target_text) {
                Ok(glossary_findings) => findings.extend(glossary_findings),
                Err(err) => {
                    writeln!(out, "error: {target_path}: {err:#}")?;
                    if let Some(run) = &run {
                        write_agent_output(out, run)?;
                        restore(&file.target, before.as_deref())?;
                    }
                    return Ok(Outcome::Failed { warnings: 0 });
                }
            }
        }
        let errors = findings
            .iter()
            .any(|finding| finding.severity == Severity::Error);
        if findings.is_empty() || (repair.is_some() && !errors) {
            let mut warnings = write_findings(out, &findings)?;
            let ids = cx
                .linked_ids
                .get(&file.source)
                .map_or(&[][..], Vec::as_slice);
            let output = pin::pin(&file.text, &output, ids);
            let (result, _) = rebuild_with(&output, &new_ref)?;
            if let Err(err) = blob::store_blob(source_dir, &file.source) {
                writeln!(out, "warning: {source_path}: {err:#}")?;
                warnings += 1;
            }
            write_file(&file.target, result.as_bytes())
                .with_context(|| format!("failed to write {}", file.target.display()))?;
            let rejected = rejected_path(&file.target);
            match fs::remove_file(&rejected) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => {
                    return Err(err)
                        .with_context(|| format!("failed to delete {}", rejected.display()));
                }
                _ => {}
            }
            return Ok(Outcome::Translated { warnings });
        }
        if repair.is_some() {
            let warnings = write_findings(out, &findings)?;
            if let Some(run) = &run {
                write_agent_output(out, run)?;
                restore(&file.target, before.as_deref())?;
            }
            let (result, _) = rebuild_with(&output, &new_ref)?;
            write_rejected(&file.target, result.as_bytes())?;
            return Ok(Outcome::Failed { warnings });
        }
        repair = Some((checked, findings));
    }
}

/// Runs the translator of `translation` one time for the task of `input`:
/// the first run when `repair` is `None`, else the repair run with the text
/// that the checks read and their findings. The task of the first run is
/// in `translation`.
///
/// Returns the target text after the run and, for an agent translator, the
/// run. Returns `None` when the run failed. Then the function has written
/// the causes, and for an agent translator the agent output, to `out`. It
/// has restored the target file to `before` (agent translator only) and has
/// written the target text as the translator left it to
/// `<target>.rejected` when this text is different from `before`. A missing
/// target file after an agent run and a missing `before` are equal.
///
/// For an agent translator, the repair run gets the text that the checks
/// read in the target file. A failed agent run is a run that does not
/// start, ends with a status that is not zero or at the timeout, changes
/// files other than the target file, or leaves no target file, a target
/// file that is not UTF-8, a target path that is not a regular file, or a
/// target file that cannot be read. For the last two, the function writes
/// no `<target>.rejected`.
fn translate_once(
    cx: &RunContext<'_>,
    translation: &mut Translation<'_>,
    file: &SourceFile,
    input: &task::Input<'_>,
    before: Option<&str>,
    repair: Option<&(String, Vec<Finding>)>,
    out: &mut dyn Write,
) -> Result<Option<(String, Option<agent::Run>)>> {
    let target_path = input.target_path;
    let (agent, first) = match translation {
        Translation::Api(conversation) => {
            let result = match repair {
                None => conversation.run(),
                Some((checked, findings)) => conversation.repair(checked.clone(), findings),
            };
            let text = conversation.target();
            if let Err(err) = result {
                writeln!(out, "error: {target_path}: {err:#}")?;
                if before.map_or(!text.is_empty(), |before| text != before) {
                    write_rejected(&file.target, text.as_bytes())?;
                }
                return Ok(None);
            }
            return Ok(Some((text.to_string(), None)));
        }
        Translation::Agent(agent, first) => (*agent, first),
    };
    let prompt = match repair {
        None => first.clone(),
        Some((checked, findings)) => {
            write_file(&file.target, checked.as_bytes())
                .with_context(|| format!("failed to write {}", file.target.display()))?;
            task::repair_task(input, checked, findings).text()
        }
    };
    let call = agent::Call {
        base_dir: cx.base_dir,
        target: target_path,
        target_path: &file.target,
        git: cx.git,
        prompt: &prompt,
    };
    let result = agent::run(agent, &call);
    let after = read_after_run(&file.target);
    let run = match result {
        Ok(run) => run,
        Err(err) => {
            writeln!(out, "error: {target_path}: {err:#}")?;
            match after {
                Ok(after) => reject_agent_run(&file.target, before, after.as_deref())?,
                Err(cause) => {
                    writeln!(out, "error: {target_path}: {cause}")?;
                    restore(&file.target, before)?;
                }
            }
            return Ok(None);
        }
    };
    let mut failed = false;
    if let Some(cause) = run.failure(agent.timeout) {
        writeln!(out, "error: {target_path}: {cause}")?;
        failed = true;
    }
    if !run.changed_files.is_empty() {
        writeln!(
            out,
            "error: {target_path}: the agent changed files other than the target file:"
        )?;
        for path in &run.changed_files {
            writeln!(out, "  {path}")?;
        }
        failed = true;
    }
    let after = match after {
        Ok(after) => after,
        Err(cause) => {
            writeln!(out, "error: {target_path}: {cause}")?;
            write_agent_output(out, &run)?;
            restore(&file.target, before)?;
            return Ok(None);
        }
    };
    if !failed {
        match after.as_deref().map(std::str::from_utf8) {
            Some(Ok(text)) => return Ok(Some((text.to_string(), Some(run)))),
            Some(Err(_)) => writeln!(
                out,
                "error: {target_path}: the target file is not valid UTF-8 after the agent run"
            )?,
            None => writeln!(
                out,
                "error: {target_path}: the target file does not exist after the agent run"
            )?,
        }
    }
    write_agent_output(out, &run)?;
    reject_agent_run(&file.target, before, after.as_deref())?;
    Ok(None)
}

/// Reads the target file `target` after an agent run. Returns `None` for a
/// missing file. A path that is not a regular file and a read error give
/// the cause of the failure of the file.
fn read_after_run(target: &Path) -> Result<Option<Vec<u8>>, String> {
    let read = fs::symlink_metadata(target).and_then(|metadata| {
        let file_type = metadata.file_type();
        if file_type.is_file() {
            fs::read(target).map(Ok)
        } else {
            Ok(Err(file_type))
        }
    });
    match read {
        Ok(Ok(bytes)) => Ok(Some(bytes)),
        Ok(Err(file_type)) => Err(format!(
            "the target path is {} after the agent run",
            path_kind(file_type)
        )),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(format!(
            "failed to read the target file after the agent run: {err}"
        )),
    }
}

/// Returns the kind of a path that is not a regular file, as the
/// diagnostics show it.
fn path_kind(file_type: fs::FileType) -> &'static str {
    if file_type.is_symlink() {
        "a symbolic link"
    } else if file_type.is_dir() {
        "a directory"
    } else {
        "not a regular file"
    }
}

/// Restores the target file `target` to `before` after a failed agent run,
/// and writes `after`, the content of the target file after the run, to
/// `<target>.rejected` when it exists and is different from `before`.
fn reject_agent_run(target: &Path, before: Option<&str>, after: Option<&[u8]>) -> Result<()> {
    restore(target, before)?;
    match after {
        Some(after) if Some(after) != before.map(str::as_bytes) => write_rejected(target, after),
        _ => Ok(()),
    }
}

/// Builds the front matter of the translator output `output` again with
/// `front_matter::build` and the `source` value `source_ref`.
///
/// `source` is the front matter of the source file and `target` the front
/// matter of the target file before the run. Returns the new text. When the
/// front matter of `output` is not valid YAML, the function takes no value
/// from it, and also returns an error finding at line 1 of `target_path`.
fn rebuild(
    source: &Mapping,
    target: Option<&Mapping>,
    lang: &str,
    source_ref: &SourceRef,
    output: &str,
    target_path: &str,
) -> Result<(String, Option<Finding>)> {
    let (output_fm, body, finding) = match front_matter::split(output) {
        Ok((mapping, body)) => (mapping, body, None),
        Err(err) => (
            Mapping::new(),
            split_front_matter(output).1,
            Some(Finding {
                severity: Severity::Error,
                file: target_path.to_string(),
                line: 1,
                message: format!(
                    "the front matter that the translator wrote is not valid YAML: {err:#}; \
                     docbake did not take `title`, `subtitle`, and `abstract` from it"
                ),
                text: String::new(),
            }),
        ),
    };
    let front_matter = front_matter::build(source, target, &output_fm, lang, source_ref);
    Ok((front_matter::render(&front_matter, body)?, finding))
}

/// Writes each finding of `findings` to `out` with the label `error:` or
/// `warning:`. Returns the number of `warning:` lines.
fn write_findings(out: &mut dyn Write, findings: &[Finding]) -> Result<usize> {
    let mut warnings = 0;
    for finding in findings {
        let label = match finding.severity {
            Severity::Error => "error",
            Severity::Warning => {
                warnings += 1;
                "warning"
            }
        };
        writeln!(out, "{label}: {finding}")?;
    }
    Ok(warnings)
}

/// Writes the output of the agent run `run` to `out` as written (see
/// `Run::output_text`), after the line `agent output:`, or
/// `agent output (not complete):` when the output is not complete. Adds a
/// final line break when it is missing. Writes nothing for an empty,
/// complete output.
fn write_agent_output(out: &mut dyn Write, run: &agent::Run) -> Result<()> {
    if run.incomplete {
        writeln!(out, "agent output (not complete):")?;
    } else if run.output.is_empty() {
        return Ok(());
    } else {
        writeln!(out, "agent output:")?;
    }
    let text = run.output_text();
    write!(out, "{text}")?;
    if !text.is_empty() && !text.ends_with('\n') {
        writeln!(out)?;
    }
    Ok(())
}

/// Writes `before` to the target file `target` with `write_file`, or
/// deletes the target file when `before` is `None`. A directory at
/// `target` is an error.
fn restore(target: &Path, before: Option<&str>) -> Result<()> {
    let result = match before {
        Some(text) => write_file(target, text.as_bytes()),
        None => match fs::remove_file(target) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        },
    };
    result.with_context(|| format!("failed to restore {}", target.display()))
}

/// Returns the path of the file with the rejected result for the target
/// file `target`: the path with `.rejected` after the file name.
fn rejected_path(target: &Path) -> PathBuf {
    let mut path = OsString::from(target);
    path.push(".rejected");
    PathBuf::from(path)
}

/// Writes `text` to `<target>.rejected` with `write_file`.
fn write_rejected(target: &Path, text: &[u8]) -> Result<()> {
    let path = rejected_path(target);
    write_file(&path, text).with_context(|| format!("failed to write {}", path.display()))
}

/// Writes `bytes` to the file at `path`. Writes a new file
/// `.<name>.docbake-tmp` in the directory of `path`, where `<name>` is the
/// file name of `path`, then renames the new file to `path`. Thus the write
/// does not go through a symbolic link or a hard link at `path`, and a
/// failed write keeps the old file. Deletes a file at the temporary path
/// before the write, and deletes the new file after a failed write. On
/// Unix, the new file has the mode of a file that `fs::write` makes. A
/// directory at `path` is an error. The error of a step on the temporary
/// path names the temporary path.
fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_file_with(path, bytes, &|file, bytes| {
        file.write_all(bytes)?;
        file.sync_all()
    })
}

/// Writes the file at `path` as `write_file` does, with `write` as the step
/// that writes `bytes` to the new file.
fn write_file_with(
    path: &Path,
    bytes: &[u8],
    write: &impl Fn(&mut fs::File, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let Some(name) = path.file_name() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} has no file name", path.display()),
        ));
    };
    let mut temp_name = OsString::from(".");
    temp_name.push(name);
    temp_name.push(".docbake-tmp");
    let temp = path.with_file_name(temp_name);
    let in_temp = |err: io::Error| io::Error::new(err.kind(), format!("{}: {err}", temp.display()));
    match fs::remove_file(&temp) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(in_temp(err)),
        _ => {}
    }
    // The file closes before the rename.
    let result = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .and_then(|mut file| write(&mut file, bytes))
        .map_err(in_temp)
        .and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Returns the check report and the number of files of `selected` that have
/// a missing or stale target file.
///
/// `target_dir` is the target directory, or `None` when the target directory
/// does not exist. The function computes the state of the target file of
/// each file of `selected`. Then it scans `target_dir` for orphans. With
/// `None`, the function does no scan, and the report has no `orphan` line.
/// The `no-target` lines of the report come from `walk`. If the state of a
/// target file or the scan gives an error, the function returns that error
/// and no report.
fn check(
    target_dir: Option<&Path>,
    walk: &Walk,
    selected: &[&SourceFile],
) -> Result<(String, usize)> {
    let mut files = Vec::new();
    for &file in selected {
        files.push((file, state::state(file)?));
    }
    let orphans = match target_dir {
        Some(dir) => state::orphans(dir, walk)?,
        None => Vec::new(),
    };
    let count = files
        .iter()
        .filter(|(_, state)| matches!(state, State::Missing | State::Stale))
        .count();
    Ok((check_report(&files, &orphans, &walk.no_target), count))
}

/// Writes the blob ID of the source text into the `source` key of each
/// stale target file of `selected`, and changes no other byte of the file.
///
/// The function first examines all target files with `needs_touch`. Each
/// error gets an `error:` line in `out`. If there is such a line, the result
/// is an error and the function writes no target file.
///
/// The function stores the source texts of the stale files as git blobs. A
/// failure to store a blob is a warning. Then, for each stale file, it writes
/// the target file and a `touch:` line. `source_dir` is the directory of the
/// source index.
fn touch(
    base_dir: &Path,
    source_dir: &Path,
    selected: &[&SourceFile],
    out: &mut dyn Write,
) -> Result<()> {
    let mut stale = Vec::new();
    let mut failed = 0;
    for &file in selected {
        match needs_touch(file) {
            Ok(true) => stale.push(file),
            Ok(false) => {}
            Err(err) => {
                writeln!(out, "error: {}: {err:#}", task_path(base_dir, &file.target))?;
                failed += 1;
            }
        }
    }
    if failed > 0 {
        bail!("translate --touch: {failed} file(s) failed; docbake changed no file");
    }
    let sources: Vec<&Path> = stale.iter().map(|file| file.source.as_path()).collect();
    for (path, err) in blob::store_blobs(source_dir, &sources) {
        writeln!(out, "warning: {}: {err:#}", task_path(base_dir, path))?;
    }
    for file in stale {
        let text = touched_text(file)
            .with_context(|| format!("failed to update {}", file.target.display()))?;
        write_file(&file.target, text.as_bytes())
            .with_context(|| format!("failed to write {}", file.target.display()))?;
        writeln!(
            out,
            "touch: {} -> {}",
            task_path(base_dir, &file.source),
            task_path(base_dir, &file.target)
        )?;
    }
    Ok(())
}

/// Returns whether the target file of `file` is stale.
///
/// A target file that `touch` cannot make current is an error: a missing,
/// unmanaged, or invalid file, a stale target path that is not a regular
/// file, and a hash that `front_matter::replace_hash` cannot replace.
fn needs_touch(file: &SourceFile) -> Result<bool> {
    match state::state(file)? {
        State::Current => return Ok(false),
        State::Missing => bail!("the target file does not exist"),
        State::Unmanaged => bail!("the target file has no `source` field"),
        State::Stale => {}
    }
    let file_type = fs::symlink_metadata(&file.target)?.file_type();
    if !file_type.is_file() {
        bail!(
            "the target path is {}; docbake writes only regular files",
            path_kind(file_type)
        );
    }
    // The text is not kept, so that only one target text is in memory.
    touched_text(file)?;
    Ok(true)
}

/// Returns the text of the target file of `file` with the blob ID of the
/// source text in its `source` key.
fn touched_text(file: &SourceFile) -> Result<String> {
    let text = fs::read_to_string(&file.target)?;
    front_matter::replace_hash(&text, &blob::blob_id(file.text.as_bytes()))
}

/// Returns the text of the check report.
///
/// The report has one line for each file of `files` with the state of its
/// target file and its source path. Then it has one `orphan` line for each
/// path of `orphans`, and one `no-target` line for each path of `no_target`.
fn check_report(
    files: &[(&SourceFile, State)],
    orphans: &[PathBuf],
    no_target: &[PathBuf],
) -> String {
    let mut report = String::new();
    for (file, state) in files {
        report.push_str(&format!("{state} {}\n", file.source.display()));
    }
    for path in orphans {
        report.push_str(&format!("orphan {}\n", path.display()));
    }
    for path in no_target {
        report.push_str(&format!("no-target {}\n", path.display()));
    }
    report
}

/// Maps each source file of `graph` to a target path under `target_dir`.
///
/// `source` is the canonical path of the source index. `target_dir` is a
/// canonical directory, or the absolute path of a directory that does not
/// exist. Each source path occurs one time, at the position of its first
/// include. The target path is the path relative to the directory of
/// `source`, joined to `target_dir`. A file outside that directory has no
/// target path.
///
/// The mapping uses the resolved (canonical) path of each source file. Thus a
/// symbolic link in the source directory to a file outside that directory has
/// no target path. A symbolic link to a file in the source directory maps to
/// the target path of the file that it points to. In both cases, the target
/// index can include a name that `translate` does not create. The user makes
/// the same link in the target directory.
///
/// If the resolved path of a target path is a source path, the function
/// returns an error. This check finds targets that are a source file through
/// a symbolic link or through a different letter case. The check does not
/// find a hard link between a target file and a source file. The check
/// relies on `canonicalize` to return one spelling for one file.
fn walk(graph: &DocumentGraph, source: &Path, target_dir: &Path) -> Result<Walk> {
    let source_dir = source.parent().unwrap_or(Path::new(""));
    let sources: HashSet<&Path> = graph
        .documents
        .iter()
        .map(|document| document.path.as_path())
        .collect();
    let mut seen = HashSet::new();
    let mut walk = Walk {
        files: Vec::new(),
        no_target: Vec::new(),
    };
    for document in &graph.documents {
        let path = document.path.as_path();
        if !seen.insert(path) {
            continue;
        }
        let Ok(relative) = path.strip_prefix(source_dir) else {
            walk.no_target.push(path.to_path_buf());
            continue;
        };
        let target = target_dir.join(relative);
        match target.canonicalize() {
            Ok(real) if sources.contains(real.as_path()) => {
                if real == target {
                    bail!(
                        "target path {} is a source file of the document",
                        target.display()
                    );
                }
                bail!(
                    "target path {} ({}) is a source file of the document",
                    target.display(),
                    real.display()
                );
            }
            Ok(_) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(err).with_context(|| {
                    format!("failed to resolve target path {}", target.display())
                });
            }
        }
        let text = fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        walk.files.push(SourceFile {
            source: path.to_path_buf(),
            target,
            text,
        });
    }
    Ok(walk)
}

/// Returns `path` as docbake shows it in a task, in `{target}` of an agent
/// translator, and in a finding.
///
/// The result is the path of `path` relative to `base`, with `/` between the
/// components. It starts with `..` when `path` is outside `base`. When no
/// relative path exists (for example, the paths are on different drives),
/// the result is `path` as it is. A component that is not valid UTF-8 is
/// shown with the Unicode replacement character.
pub(crate) fn task_path(base: &Path, path: &Path) -> String {
    let relative = pathdiff::diff_paths(path, base).filter(|relative| {
        !relative
            .components()
            .any(|part| matches!(part, Component::Prefix(_) | Component::RootDir))
    });
    match relative {
        Some(relative) => relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
        None => path.to_string_lossy().into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::process::{Command, Stdio};

    use clap::Parser;

    use super::*;

    #[test]
    fn valid_arguments_create_the_target_dir() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("en").join("index.md");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "# Title\n").unwrap();
        let target = dir.path().join("out").join("ru");
        let config = dir.path().join("missing.yaml");

        let cli = crate::cli::Cli::try_parse_from([
            OsStr::new("docbake"),
            OsStr::new("--no-cache"),
            OsStr::new("translate"),
            OsStr::new("--lang"),
            OsStr::new("ru-RU"),
            OsStr::new("--translator-config"),
            config.as_os_str(),
            source.as_os_str(),
            target.as_os_str(),
        ])
        .unwrap();
        let err = crate::run(cli).unwrap_err();

        assert!(target.is_dir());
        assert_eq!(
            err.to_string(),
            format!(
                "failed to read translator configuration {}",
                config.display()
            )
        );
    }

    #[test]
    fn source_outside_base_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("en").join("index.md");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "# Title\n").unwrap();
        let base = dir.path().join("other");
        fs::create_dir_all(&base).unwrap();
        let target = dir.path().join("ru");

        let cli = crate::cli::Cli::try_parse_from([
            OsStr::new("docbake"),
            OsStr::new("--no-cache"),
            OsStr::new("translate"),
            OsStr::new("-b"),
            base.as_os_str(),
            OsStr::new("--lang"),
            OsStr::new("ru-RU"),
            OsStr::new("--translator-config"),
            dir.path().join("missing.yaml").as_os_str(),
            source.as_os_str(),
            target.as_os_str(),
        ])
        .unwrap();
        let err = crate::run(cli).unwrap_err();

        assert!(
            err.to_string().contains("is not under the base directory"),
            "{err}"
        );
        assert!(!target.exists());
    }

    pub(super) fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Returns true when the test must not run: git is not on PATH, or one
    /// of `GIT_DIR`, `GIT_WORK_TREE`, `GIT_COMMON_DIR`,
    /// `GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES` and
    /// `GIT_INDEX_FILE` is set and overrides the repository of the test
    /// directory.
    pub(super) fn skip(test: &str) -> bool {
        if which::which("git").is_err() {
            eprintln!("skipping {test}: git not found on PATH");
            return true;
        }
        for var in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_COMMON_DIR",
            "GIT_OBJECT_DIRECTORY",
            "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            "GIT_INDEX_FILE",
        ] {
            if std::env::var_os(var).is_some() {
                eprintln!("skipping {test}: {var} is set");
                return true;
            }
        }
        false
    }

    pub(super) fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args(args)
            .current_dir(dir)
            .stdin(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    }

    pub(super) fn init_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q", "--object-format=sha1"]);
        dir
    }

    /// Commits all files of the repository `dir`.
    pub(super) fn commit(dir: &Path) {
        git(dir, &["add", "-A"]);
        git(
            dir,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-q",
                "-m",
                "commit",
            ],
        );
    }

    pub(super) fn walk_of(source: &Path, base: &Path, target: &Path) -> Result<Walk> {
        fs::create_dir_all(target).unwrap();
        walk_to(source, base, &target.canonicalize().unwrap())
    }

    /// Returns the walk of the source index `source` with the base directory
    /// `base`. `target` is a canonical directory, or the absolute path of a
    /// directory that does not exist. The function does not create `target`.
    fn walk_to(source: &Path, base: &Path, target: &Path) -> Result<Walk> {
        let source = source.canonicalize().unwrap();
        let base = base.canonicalize().unwrap();
        let graph = parse_document_graph_with_options(
            &base,
            &DebugDumper::new(false),
            &source,
            ParseOptions {
                transform_diagram_images: false,
            },
        )?;
        walk(&graph, &source, target)
    }

    fn sources(walk: &Walk) -> Vec<PathBuf> {
        walk.files.iter().map(|file| file.source.clone()).collect()
    }

    #[test]
    fn walk_lists_nested_includes_in_include_order() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [A](a.md)\n:::\n\n:::include\n# [B](b.md)\n:::\n",
        );
        write(
            &en.join("a.md"),
            "# A\n\n:::include\n# [C](sub/c.md)\n:::\n",
        );
        write(&en.join("sub").join("c.md"), "# C\n");
        write(&en.join("b.md"), "# B\n");
        let target = dir.path().join("ru");

        let walk = walk_of(&en.join("index.md"), dir.path(), &target).unwrap();

        let en = en.canonicalize().unwrap();
        let target = target.canonicalize().unwrap();
        assert_eq!(
            sources(&walk),
            [
                en.join("index.md"),
                en.join("a.md"),
                en.join("sub").join("c.md"),
                en.join("b.md"),
            ]
        );
        let targets: Vec<PathBuf> = walk.files.iter().map(|file| file.target.clone()).collect();
        assert_eq!(
            targets,
            [
                target.join("index.md"),
                target.join("a.md"),
                target.join("sub").join("c.md"),
                target.join("b.md"),
            ]
        );
        assert!(walk.no_target.is_empty());
    }

    #[test]
    fn walk_lists_conditional_includes() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::{.include if-variant=\"enterprise\"}\n# [License](license.md)\n:::\n\n\
             :::{.include if-format=\"pdf\"}\n# [Print](print.md)\n:::\n",
        );
        write(&en.join("license.md"), "# License\n");
        write(&en.join("print.md"), "# Print\n");

        let walk = walk_of(&en.join("index.md"), dir.path(), &dir.path().join("ru")).unwrap();

        let en = en.canonicalize().unwrap();
        assert_eq!(
            sources(&walk),
            [
                en.join("index.md"),
                en.join("license.md"),
                en.join("print.md"),
            ]
        );
    }

    #[test]
    fn walk_lists_a_repeated_include_one_time() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [A](a.md)\n# [B](b.md)\n# [A again](a.md)\n:::\n",
        );
        write(&en.join("a.md"), "# A\n");
        write(&en.join("b.md"), "# B\n");

        let walk = walk_of(&en.join("index.md"), dir.path(), &dir.path().join("ru")).unwrap();

        let en = en.canonicalize().unwrap();
        assert_eq!(
            sources(&walk),
            [en.join("index.md"), en.join("a.md"), en.join("b.md")]
        );
    }

    #[test]
    fn file_outside_the_source_dir_has_no_target() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("doc").join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [Legal](../shared/legal.md)\n:::\n",
        );
        write(
            &dir.path().join("doc").join("shared").join("legal.md"),
            "# Legal\n",
        );

        let walk = walk_of(
            &en.join("index.md"),
            dir.path(),
            &dir.path().join("doc").join("ru"),
        )
        .unwrap();

        let doc = dir.path().join("doc").canonicalize().unwrap();
        assert_eq!(sources(&walk), [doc.join("en").join("index.md")]);
        assert_eq!(walk.no_target, [doc.join("shared").join("legal.md")]);
    }

    #[test]
    fn target_equal_to_a_source_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(&en.join("index.md"), "# Index\n");

        let err = walk_of(&en.join("index.md"), dir.path(), &en)
            .err()
            .unwrap();

        let index = en.canonicalize().unwrap().join("index.md");
        assert_eq!(
            err.to_string(),
            format!(
                "target path {} is a source file of the document",
                index.display()
            )
        );
    }

    fn assert_overlap(err: &anyhow::Error) {
        assert!(
            err.to_string().contains("is a source file of the document"),
            "{err}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn target_through_a_symlink_to_a_source_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [C](sub/c.md)\n:::\n",
        );
        write(&en.join("sub").join("c.md"), "# C\n");
        let target = dir.path().join("ru");
        fs::create_dir_all(&target).unwrap();
        std::os::unix::fs::symlink(en.join("sub"), target.join("sub")).unwrap();

        let err = walk_of(&en.join("index.md"), dir.path(), &target)
            .err()
            .unwrap();

        assert_overlap(&err);
    }

    #[test]
    fn target_with_a_different_letter_case_of_a_source_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let probe = dir.path().join("probe");
        fs::write(&probe, "").unwrap();
        if !dir.path().join("PROBE").exists() {
            return;
        }
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [X](Shared/x.md)\n# [Y](../shared/x.md)\n:::\n",
        );
        write(&en.join("Shared").join("x.md"), "# X\n");
        write(&dir.path().join("shared").join("x.md"), "# Y\n");

        let err = walk_of(&en.join("index.md"), dir.path(), dir.path())
            .err()
            .unwrap();

        assert_overlap(&err);
    }

    #[test]
    fn existing_target_that_is_not_a_source_is_ok() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(&en.join("index.md"), "# Index\n");
        let target = dir.path().join("ru");
        write(&target.join("index.md"), "# Index (ru)\n");

        let walk = walk_of(&en.join("index.md"), dir.path(), &target).unwrap();

        assert_eq!(
            walk.files[0].target,
            target.canonicalize().unwrap().join("index.md")
        );
    }

    #[test]
    fn target_equal_to_a_different_source_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [X](x.md)\n# [Sub X](sub/x.md)\n:::\n",
        );
        write(&en.join("x.md"), "# X\n");
        write(&en.join("sub").join("x.md"), "# Sub X\n");

        let err = walk_of(&en.join("index.md"), dir.path(), &en.join("sub"))
            .err()
            .unwrap();

        let sub_x = en.canonicalize().unwrap().join("sub").join("x.md");
        assert_eq!(
            err.to_string(),
            format!(
                "target path {} is a source file of the document",
                sub_x.display()
            )
        );
    }

    #[test]
    fn run_checks_target_paths() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        let source = en.join("index.md");
        write(&source, "# Index\n");

        let cli = crate::cli::Cli::try_parse_from([
            OsStr::new("docbake"),
            OsStr::new("--no-cache"),
            OsStr::new("translate"),
            OsStr::new("--lang"),
            OsStr::new("ru-RU"),
            OsStr::new("--translator-config"),
            dir.path().join("missing.yaml").as_os_str(),
            source.as_os_str(),
            en.as_os_str(),
        ])
        .unwrap();
        let err = crate::run(cli).unwrap_err();

        assert_overlap(&err);
    }

    #[test]
    fn run_checks_the_file_selection() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        let source = en.join("index.md");
        write(&source, "# Index\n");
        let extra = en.join("extra.md");
        write(&extra, "# Extra\n");
        let target = dir.path().join("ru");
        write(
            &target.join("index.md"),
            "---\nsource: ../en/index.md\n---\n\n# Index\n",
        );

        let cli = crate::cli::Cli::try_parse_from([
            OsStr::new("docbake"),
            OsStr::new("--no-cache"),
            OsStr::new("translate"),
            OsStr::new("--lang"),
            OsStr::new("ru-RU"),
            OsStr::new("--translator-config"),
            dir.path().join("missing.yaml").as_os_str(),
            OsStr::new("--file"),
            extra.as_os_str(),
            source.as_os_str(),
            target.as_os_str(),
        ])
        .unwrap();
        let err = crate::run(cli).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!(
                "--file: {} is not a source file of the document",
                extra.display()
            )
        );
    }

    #[test]
    fn run_checks_the_state_of_target_files() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("en").join("index.md");
        write(&source, "# Index\n");
        let target = dir.path().join("ru");
        write(
            &target.join("index.md"),
            "---\nsource: ../en/index.md\n---\n\n# Index\n",
        );

        let cli = crate::cli::Cli::try_parse_from([
            OsStr::new("docbake"),
            OsStr::new("--no-cache"),
            OsStr::new("translate"),
            OsStr::new("--lang"),
            OsStr::new("ru-RU"),
            OsStr::new("--translator-config"),
            dir.path().join("missing.yaml").as_os_str(),
            source.as_os_str(),
            target.as_os_str(),
        ])
        .unwrap();
        let err = crate::run(cli).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!(
                "failed to read the front matter of {}",
                target.canonicalize().unwrap().join("index.md").display()
            )
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlink_to_a_file_outside_the_source_dir_has_no_target() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [Part](part.md)\n:::\n",
        );
        write(&dir.path().join("common").join("part.md"), "# Part\n");
        std::os::unix::fs::symlink("../common/part.md", en.join("part.md")).unwrap();

        let walk = walk_of(&en.join("index.md"), dir.path(), &dir.path().join("ru")).unwrap();

        let root = dir.path().canonicalize().unwrap();
        assert_eq!(sources(&walk), [root.join("en").join("index.md")]);
        assert_eq!(walk.no_target, [root.join("common").join("part.md")]);
        assert!(walk
            .files
            .iter()
            .all(|file| file.target != root.join("ru").join("part.md")));
    }

    #[test]
    fn include_error_stops_before_the_target_dir_is_created() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("en").join("index.md");
        write(
            &source,
            "# Index\n\n:::include\n# [Missing](missing.md)\n:::\n",
        );
        let target = dir.path().join("ru");

        let result = run(
            &DebugDumper::new(false),
            Options {
                source_index: &source,
                target_dir: &target,
                lang: "ru-RU",
                base: None,
                translator: None,
                translator_config: Some(&dir.path().join("missing.yaml")),
                file: &[],
                force: false,
                full: false,
                check: false,
                touch: false,
            },
        );

        assert!(result.is_err());
        assert!(!target.exists());
    }

    #[test]
    fn front_matter_comes_from_the_file_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [A](a.md)\n# [B](b.md)\n:::\n",
        );
        write(&en.join("a.md"), "---\ntitle: Part A\n---\n\n# A\n");
        write(&en.join("b.md"), "# B\n");

        let walk = walk_of(&en.join("index.md"), dir.path(), &dir.path().join("ru")).unwrap();

        assert_eq!(
            walk.files[1].front_matter().as_deref(),
            Some("---\ntitle: Part A\n---\n")
        );
        assert_eq!(walk.files[2].front_matter(), None);
    }

    const HASH: &str = "9d5a4e0f1c2b3a4d5e6f708192a3b4c5d6e7f809";

    /// Returns the text of a target file with the hash `hash` in its
    /// `source` key.
    fn managed(hash: &str) -> String {
        format!("---\nsource: ../en/index.md {hash}\n---\n\n# Text\n")
    }

    /// Returns the text of a target file that is current for the source
    /// text `source`.
    fn current(source: &str) -> String {
        managed(&blob::blob_id(source.as_bytes()))
    }

    /// Makes the source index `en/index.md` in `root`, with an include of
    /// `en/a.md`. Returns the path of the source index.
    fn small_document(root: &Path) -> PathBuf {
        let en = root.join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [A](a.md)\n:::\n",
        );
        write(&en.join("a.md"), "# A\n");
        en.join("index.md")
    }

    /// Makes a document in `root` and its target directory `ru`. Returns the
    /// path of the source index.
    ///
    /// The source index `en/index.md` includes `en/a.md`, `en/b.md`,
    /// `en/c.md`, and `shared/legal.md`. The file `shared/legal.md` has no
    /// target path. The target of `index.md` is current, the target of
    /// `a.md` is stale, `b.md` has no target file, and the target of `c.md`
    /// is unmanaged. The file `ru/removed.md` is an orphan.
    fn mixed_document(root: &Path) -> PathBuf {
        let index = "# Index\n\n:::include\n# [A](a.md)\n# [B](b.md)\n# [C](c.md)\n\
                     # [Legal](../shared/legal.md)\n:::\n";
        let en = root.join("en");
        write(&en.join("index.md"), index);
        write(&en.join("a.md"), "# A\n");
        write(&en.join("b.md"), "# B\n");
        write(&en.join("c.md"), "# C\n");
        write(&root.join("shared").join("legal.md"), "# Legal\n");
        let ru = root.join("ru");
        write(&ru.join("index.md"), &current(index));
        write(&ru.join("a.md"), &managed(HASH));
        write(&ru.join("c.md"), "# C (ru)\n");
        write(&ru.join("removed.md"), &managed(HASH));
        en.join("index.md")
    }

    /// Returns the result of `check` for the source index `source`, the base
    /// directory `base`, the target directory `target`, and the file
    /// selection `file`. The function creates `target` if it does not exist.
    fn check_of(
        source: &Path,
        base: &Path,
        target: &Path,
        file: &[PathBuf],
    ) -> Result<(String, usize)> {
        let walk = walk_of(source, base, target)?;
        let selected = state::select(&walk, file)?;
        check(Some(&target.canonicalize().unwrap()), &walk, &selected)
    }

    /// Runs `docbake translate --check` with the options `options`.
    fn run_check(options: &[&OsStr], source: &Path, target: &Path) -> Result<()> {
        let mut args = vec![
            OsStr::new("docbake"),
            OsStr::new("--no-cache"),
            OsStr::new("translate"),
            OsStr::new("--lang"),
            OsStr::new("ru-RU"),
            OsStr::new("--check"),
        ];
        args.extend_from_slice(options);
        args.push(source.as_os_str());
        args.push(target.as_os_str());
        crate::run(crate::cli::Cli::try_parse_from(args).unwrap())
    }

    #[test]
    fn check_report_lists_states_then_orphans_then_files_with_no_target() {
        let dir = tempfile::tempdir().unwrap();
        let source = mixed_document(dir.path());

        let (report, count) = check_of(&source, dir.path(), &dir.path().join("ru"), &[]).unwrap();

        let root = dir.path().canonicalize().unwrap();
        let en = root.join("en");
        assert_eq!(
            report,
            format!(
                "current {}\nstale {}\nmissing {}\nunmanaged {}\norphan {}\nno-target {}\n",
                en.join("index.md").display(),
                en.join("a.md").display(),
                en.join("b.md").display(),
                en.join("c.md").display(),
                root.join("ru").join("removed.md").display(),
                root.join("shared").join("legal.md").display(),
            )
        );
        assert_eq!(count, 2);
    }

    #[test]
    fn check_with_a_missing_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        let target = dir.path().join("ru");
        write(
            &target.join("index.md"),
            &current(&fs::read_to_string(&source).unwrap()),
        );

        let err = run_check(&[], &source, &target).unwrap_err();

        assert_eq!(
            err.to_string(),
            "translate --check: 1 file(s) need translation"
        );
    }

    #[test]
    fn check_with_a_stale_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        let target = dir.path().join("ru");
        write(
            &target.join("index.md"),
            &current(&fs::read_to_string(&source).unwrap()),
        );
        write(&target.join("a.md"), &managed(HASH));

        let err = run_check(&[], &source, &target).unwrap_err();

        assert_eq!(
            err.to_string(),
            "translate --check: 1 file(s) need translation"
        );
    }

    #[test]
    fn check_with_current_and_unmanaged_files_is_ok() {
        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        let target = dir.path().join("ru");
        write(
            &target.join("index.md"),
            &current(&fs::read_to_string(&source).unwrap()),
        );
        write(&target.join("a.md"), "# A (ru)\n");

        run_check(&[], &source, &target).unwrap();
    }

    #[test]
    fn check_does_not_read_the_glossary() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("en").join("index.md");
        write(&source, "---\nglossary: glossary.md\n---\n\n# Index\n");
        write(&dir.path().join("en").join("glossary.md"), "## t\n");

        let check = run_check(&[], &source, &dir.path().join("ru")).unwrap_err();
        let (run, _) = translate_in(dir.path(), &dir.path().join("missing.yaml"), &[], false);

        assert_eq!(
            check.to_string(),
            "translate --check: 1 file(s) need translation"
        );
        assert!(run
            .unwrap_err()
            .to_string()
            .ends_with("glossary.md:1: entry heading must have level 1, found level 2"));
    }

    #[test]
    fn check_does_not_create_the_target_dir() {
        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        let target = dir.path().join("out").join("ru");

        let err = run_check(&[], &source, &target).unwrap_err();

        assert_eq!(
            err.to_string(),
            "translate --check: 2 file(s) need translation"
        );
        assert!(!dir.path().join("out").exists());
    }

    #[test]
    fn check_with_no_target_dir_reports_each_file_as_missing() {
        let dir = tempfile::tempdir().unwrap();
        let source = mixed_document(dir.path());
        let target = dir.path().join("out").join("ru");

        let walk = walk_to(&source, dir.path(), &target).unwrap();
        let selected = state::select(&walk, &[]).unwrap();
        let (report, count) = check(None, &walk, &selected).unwrap();

        let root = dir.path().canonicalize().unwrap();
        let en = root.join("en");
        assert_eq!(
            report,
            format!(
                "missing {}\nmissing {}\nmissing {}\nmissing {}\nno-target {}\n",
                en.join("index.md").display(),
                en.join("a.md").display(),
                en.join("b.md").display(),
                en.join("c.md").display(),
                root.join("shared").join("legal.md").display(),
            )
        );
        assert_eq!(count, 4);
    }

    #[test]
    fn check_stops_at_a_source_value_that_is_not_valid() {
        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        let target = dir.path().join("ru");
        write(
            &target.join("index.md"),
            "---\nsource: ../en/index.md\n---\n\n# Index\n",
        );

        let err = check_of(&source, dir.path(), &target, &[]).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!(
                "failed to read the front matter of {}",
                target.canonicalize().unwrap().join("index.md").display()
            )
        );
    }

    #[test]
    fn check_with_a_selected_file_outside_the_document_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        let extra = dir.path().join("en").join("extra.md");
        write(&extra, "# Extra\n");
        let target = dir.path().join("ru");

        let err =
            run_check(&[OsStr::new("--file"), extra.as_os_str()], &source, &target).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!(
                "--file: {} is not a source file of the document",
                extra.display()
            )
        );
    }

    #[cfg(unix)]
    #[test]
    fn check_stops_at_a_directory_that_cannot_be_read() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        let target = dir.path().join("ru");
        fs::create_dir_all(&target).unwrap();
        let target = target.canonicalize().unwrap();
        let locked = target.join("locked");
        fs::create_dir(&locked).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(&locked).is_ok() {
            // The process has access to all directories.
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
            return;
        }

        let result = check_of(&source, dir.path(), &target, &[]);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

        assert_eq!(
            result.unwrap_err().to_string(),
            format!("failed to read directory {}", locked.display())
        );
    }

    #[cfg(unix)]
    #[test]
    fn check_with_a_target_dir_below_a_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        write(&dir.path().join("afile"), "text\n");
        let target = dir.path().join("afile").join("ru");

        let err = run_check(&[], &source, &target).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!("failed to resolve target dir {}", target.display())
        );
    }

    #[test]
    fn check_ignores_force() {
        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        let target = dir.path().join("ru");
        write(
            &target.join("index.md"),
            &current(&fs::read_to_string(&source).unwrap()),
        );
        write(&target.join("a.md"), &current("# A\n"));

        run_check(&[OsStr::new("--force")], &source, &target).unwrap();
    }

    #[test]
    fn check_with_a_file_selection_ignores_the_state_of_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let source = mixed_document(dir.path());
        let target = dir.path().join("ru");

        run_check(
            &[
                OsStr::new("-b"),
                dir.path().as_os_str(),
                OsStr::new("--file"),
                source.as_os_str(),
            ],
            &source,
            &target,
        )
        .unwrap();
        let (report, count) =
            check_of(&source, dir.path(), &target, std::slice::from_ref(&source)).unwrap();

        let root = dir.path().canonicalize().unwrap();
        assert_eq!(
            report,
            format!(
                "current {}\norphan {}\nno-target {}\n",
                root.join("en").join("index.md").display(),
                root.join("ru").join("removed.md").display(),
                root.join("shared").join("legal.md").display(),
            )
        );
        assert_eq!(count, 0);
    }

    #[test]
    fn task_path_below_the_base_has_slashes_between_the_components() {
        let base = std::env::temp_dir().join("docs");

        let got = task_path(&base, &base.join("ru").join("sub").join("a.md"));

        assert_eq!(got, "ru/sub/a.md");
    }

    #[test]
    fn task_path_outside_the_base_starts_with_dot_dot() {
        let root = std::env::temp_dir().join("docs");

        let got = task_path(&root.join("en"), &root.join("ru").join("a.md"));

        assert_eq!(got, "../ru/a.md");
    }

    #[cfg(windows)]
    #[test]
    fn task_path_on_another_drive_is_the_path_as_it_is() {
        let got = task_path(Path::new(r"C:\docs"), Path::new(r"D:\ru\a.md"));

        assert_eq!(got, r"D:\ru\a.md");
    }

    /// Returns the sorted names of the entries in `dir`.
    fn names(dir: &Path) -> Vec<OsString> {
        let mut names = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        names.sort();
        names
    }

    #[test]
    fn write_file_with_a_failed_write_step_keeps_the_old_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        fs::write(&path, "old").unwrap();

        let err = write_file_with(&path, b"new text", &|file, bytes| {
            file.write_all(&bytes[..3])?;
            Err(io::Error::other("disk full"))
        })
        .unwrap_err();

        let temp = dir.path().join(".a.md.docbake-tmp");
        assert_eq!(err.to_string(), format!("{}: disk full", temp.display()));
        assert_eq!(fs::read_to_string(&path).unwrap(), "old");
        assert_eq!(names(dir.path()), ["a.md"]);
    }

    #[test]
    fn write_file_names_the_temporary_path_in_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        fs::write(&path, "old").unwrap();
        fs::create_dir(dir.path().join(".a.md.docbake-tmp")).unwrap();

        let err = write_file(&path, b"new").unwrap_err();

        assert!(err.to_string().contains(".a.md.docbake-tmp"), "{err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "old");
    }

    #[test]
    fn write_file_replaces_an_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        fs::write(&path, "old").unwrap();

        write_file(&path, b"new").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(names(dir.path()), ["a.md"]);
    }

    #[test]
    fn write_file_makes_a_new_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");

        write_file(&path, b"new").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(names(dir.path()), ["a.md"]);
    }

    #[test]
    fn write_file_does_not_write_through_a_hard_link() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("other.md");
        fs::write(&other, "old").unwrap();
        let path = dir.path().join("a.md");
        fs::hard_link(&other, &path).unwrap();

        write_file(&path, b"new").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(fs::read_to_string(&other).unwrap(), "old");
        assert_eq!(names(dir.path()), ["a.md", "other.md"]);
    }

    #[cfg(unix)]
    #[test]
    fn write_file_does_not_write_through_a_symbolic_link() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("outside.md");
        fs::write(&outside, "old").unwrap();
        let path = dir.path().join("a.md");
        std::os::unix::fs::symlink(&outside, &path).unwrap();

        write_file(&path, b"new").unwrap();

        assert!(fs::symlink_metadata(&path).unwrap().file_type().is_file());
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(fs::read_to_string(&outside).unwrap(), "old");
    }

    #[cfg(unix)]
    #[test]
    fn write_file_gives_the_mode_of_fs_write() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        let reference = dir.path().join("ref.md");
        fs::write(&reference, "ref").unwrap();

        write_file(&path, b"new").unwrap();

        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode(&path), mode(&reference));
    }

    #[test]
    fn write_file_to_a_directory_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        fs::create_dir(&path).unwrap();

        write_file(&path, b"new").unwrap_err();

        assert!(path.is_dir());
        assert_eq!(names(dir.path()), ["a.md"]);
    }

    #[test]
    fn write_file_deletes_a_leftover_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        fs::write(dir.path().join(".a.md.docbake-tmp"), "partial").unwrap();

        write_file(&path, b"new").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(names(dir.path()), ["a.md"]);
    }

    #[cfg(unix)]
    #[test]
    fn write_file_deletes_a_leftover_symbolic_link() {
        let dir = tempfile::tempdir().unwrap();
        let outside = dir.path().join("outside.md");
        fs::write(&outside, "old").unwrap();
        std::os::unix::fs::symlink(&outside, dir.path().join(".a.md.docbake-tmp")).unwrap();
        let path = dir.path().join("a.md");

        write_file(&path, b"new").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(fs::read_to_string(&outside).unwrap(), "old");
        assert_eq!(names(dir.path()), ["a.md", "outside.md"]);
    }

    /// Returns the `source` value with the path `../en/a.md` and the hash
    /// `hash`.
    fn source_ref_with(hash: &str) -> SourceRef {
        SourceRef {
            path: "../en/a.md".to_string(),
            hash: hash.to_string(),
        }
    }

    #[test]
    fn pending_and_new_texts_are_different_only_in_the_hash() {
        let source = "---\ntitle: Guide\nconfluence:\n  page: 1\n---\n\n# Guide\n\nText.\n";
        let output = "---\ntitle: Руководство\n---\n\n# Руководство\n\nТекст.\n";
        let (source_fm, _) = front_matter::split(source).unwrap();
        let rebuild_with = |hash: &str| {
            rebuild(
                &source_fm,
                None,
                "ru-RU",
                &source_ref_with(hash),
                output,
                "ru/a.md",
            )
            .unwrap()
            .0
        };

        let pending = rebuild_with(PENDING_HASH);
        let new = rebuild_with(HASH);

        let pending: Vec<&str> = pending.lines().collect();
        let new: Vec<&str> = new.lines().collect();
        assert_eq!(pending.len(), new.len());
        for (pending, new) in pending.iter().zip(&new) {
            if pending.starts_with("source:") {
                assert_eq!(*pending, format!("source: ../en/a.md {PENDING_HASH}"));
                assert_eq!(*new, format!("source: ../en/a.md {HASH}"));
            } else {
                assert_eq!(pending, new);
            }
        }
    }

    #[test]
    fn output_with_other_delimiter_lines_gives_an_error_finding() {
        let source = "---\ntitle: Guide\n---\n\n# Guide\n";
        let output = "----\ntitle: Руководство\n----\n\n# Руководство\n";
        let (source_fm, _) = front_matter::split(source).unwrap();

        let (checked, finding) = rebuild(
            &source_fm,
            None,
            "ru-RU",
            &source_ref_with(HASH),
            output,
            "ru/a.md",
        )
        .unwrap();
        let findings = structure::structure(
            FileText {
                path: "en/a.md",
                text: source,
            },
            FileText {
                path: "ru/a.md",
                text: &checked,
            },
        );

        assert_eq!(finding, None);
        assert!(
            findings
                .iter()
                .any(|finding| finding.severity == Severity::Error),
            "{findings:?}"
        );
    }

    #[test]
    fn output_with_front_matter_that_is_not_valid_yaml_gives_an_error_at_line_1() {
        let (source_fm, _) = front_matter::split("---\ntitle: Guide\n---\n\n# Guide\n").unwrap();
        let output = "---\ntitle: [Руководство\n---\n\n# Руководство\n";

        let (checked, finding) = rebuild(
            &source_fm,
            None,
            "ru-RU",
            &source_ref_with(HASH),
            output,
            "ru/a.md",
        )
        .unwrap();

        let finding = finding.unwrap();
        assert_eq!(
            (finding.severity, finding.file.as_str(), finding.line),
            (Severity::Error, "ru/a.md", 1)
        );
        assert!(
            finding
                .message
                .starts_with("the front matter that the translator wrote is not valid YAML: "),
            "{}",
            finding.message
        );
        assert_eq!(
            checked,
            format!(
                "---\ntitle: Guide\nlang: ru-RU\nsource: ../en/a.md {HASH}\n---\n\n# Руководство\n"
            )
        );
    }

    /// Returns the result of `check_root_front_matter` for a source index
    /// with the text `text`.
    fn check_root(text: &str) -> Result<()> {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("en").join("index.md"), text);
        let base = dir.path().canonicalize().unwrap();
        let source = base.join("en").join("index.md");
        let graph = parse_document_graph_with_options(
            &base,
            &DebugDumper::new(false),
            &source,
            ParseOptions {
                transform_diagram_images: false,
            },
        )?;
        let walk = walk(&graph, &source, &base.join("ru"))?;
        check_root_front_matter(&base, &walk.files[0], &graph.root_document().metadata)
    }

    #[test]
    fn root_front_matter_with_values_of_each_kind_passes_the_root_check() {
        let text = "---\n\
                    title: Guide\n\
                    count: 3\n\
                    offset: -7\n\
                    ratio: 1.5\n\
                    draft: false\n\
                    empty: null\n\
                    tags: [a, b]\n\
                    nested:\n  key: value\n  list:\n    - 1\n    - two\n\
                    date: 2024-01-15\n\
                    abstract: |\n  Line one.\n  Line two.\n\
                    ---\n\n# Guide\n";

        check_root(text).unwrap();
    }

    #[test]
    fn root_front_matter_with_other_delimiter_lines_stops_the_run() {
        let err = check_root("----\ntitle: Guide\n----\n\n# Guide\n").unwrap_err();

        assert_eq!(
            err.to_string(),
            "en/index.md: the front matter must start and end with a line that is exactly `---`"
        );
    }

    #[test]
    fn included_file_with_other_delimiter_lines_fails_and_the_run_continues() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [A](a.md)\n# [B](b.md)\n:::\n",
        );
        write(&en.join("a.md"), "----\ntitle: Part A\n----\n\n# A\n");
        write(&en.join("b.md"), "# B\n");
        let config = dir.path().join("translate.yaml");
        write(
            &config,
            "default: a\ntranslators:\n  a:\n    type: agent\n    \
             command: [docbake-test-agent-that-does-not-exist]\n",
        );
        let mut out = Vec::new();

        let err = run_to(
            &DebugDumper::new(false),
            Options {
                source_index: &en.join("index.md"),
                target_dir: &dir.path().join("ru"),
                lang: "ru-RU",
                base: Some(dir.path()),
                translator: None,
                translator_config: Some(&config),
                file: &[en.join("a.md"), en.join("b.md")],
                force: false,
                full: false,
                check: false,
                touch: false,
            },
            &mut out,
        )
        .unwrap_err();

        assert_eq!(err.to_string(), "translate: 2 file(s) failed");
        let out = String::from_utf8(out).unwrap();
        assert!(
            out.starts_with(
                "error: en/a.md: the front matter must start and end with a line that is \
                 exactly `---`\ntranslate: en/b.md -> ru/b.md (create)\n"
            ),
            "{out}"
        );
        assert!(
            out.ends_with(&unchecked(
                "translated 0, skipped 0, failed 2, warnings 0, orphans 0"
            )),
            "{out}"
        );
    }

    /// The configuration of an agent translator with a program that does
    /// not exist.
    const NO_AGENT: &str = "default: a\ntranslators:\n  a:\n    type: agent\n    \
                            command: [docbake-test-agent-that-does-not-exist]\n";

    /// Returns the last two lines of the diagnostics of a run with no
    /// target index `ru/index.md`: the note of the link check, and the
    /// summary line with the counts `counts` and `link errors not checked`.
    fn unchecked(counts: &str) -> String {
        format!(
            "note: the link check did not run: ru/index.md does not exist\n\
             summary: {counts}, link errors not checked\n"
        )
    }

    /// The counts of a run that translated one file.
    const TRANSLATED: &str = "translated 1, skipped 0, failed 0, warnings 0, orphans 0";

    /// The counts of a run with one failed file.
    const FAILED: &str = "translated 0, skipped 0, failed 1, warnings 0, orphans 0";

    /// Runs the translation of `files` of the source index `en/index.md`
    /// in `root` to the target directory `ru`, with the base directory
    /// `root` and the translator configuration `config`. Returns the result
    /// of the run and the diagnostics.
    fn translate_in(
        root: &Path,
        config: &Path,
        files: &[PathBuf],
        full: bool,
    ) -> (Result<()>, String) {
        let mut out = Vec::new();
        let result = run_to(
            &DebugDumper::new(false),
            Options {
                source_index: &root.join("en").join("index.md"),
                target_dir: &root.join("ru"),
                lang: "ru-RU",
                base: Some(root),
                translator: None,
                translator_config: Some(config),
                file: files,
                force: false,
                full,
                check: false,
                touch: false,
            },
            &mut out,
        );
        (result, String::from_utf8(out).unwrap())
    }

    /// Runs `docbake translate --touch` for `files` of the source index
    /// `en/index.md` in `root` with the target directory `ru` and the base
    /// directory `root`. Returns the result of the run and the diagnostics.
    fn touch_in(root: &Path, files: &[PathBuf]) -> (Result<()>, String) {
        let mut out = Vec::new();
        let result = run_to(
            &DebugDumper::new(false),
            Options {
                source_index: &root.join("en").join("index.md"),
                target_dir: &root.join("ru"),
                lang: "ru-RU",
                base: Some(root),
                translator: None,
                translator_config: None,
                file: files,
                force: false,
                full: false,
                check: false,
                touch: true,
            },
            &mut out,
        );
        (result, String::from_utf8(out).unwrap())
    }

    #[test]
    fn touch_changes_only_the_hash_of_a_stale_file() {
        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        let ru = dir.path().join("ru");
        write(
            &ru.join("index.md"),
            &current(&fs::read_to_string(&source).unwrap()),
        );
        let text = |hash: &str| {
            format!("---\n# note\nsource:  '../en/a.md {hash}'\ntitle: \"A\"\n---\n\n# A\n{HASH}")
        };
        let new = text(&blob::blob_id(b"# A\n"));

        for old in [HASH.to_string(), HASH.to_ascii_uppercase()] {
            write(&ru.join("a.md"), &text(&old));

            let (result, out) = touch_in(dir.path(), &[]);

            result.unwrap();
            assert_eq!(out, "touch: en/a.md -> ru/a.md\n");
            assert_eq!(fs::read_to_string(ru.join("a.md")).unwrap(), new);
        }
    }

    #[test]
    fn touch_does_not_write_a_current_file() {
        let dir = tempfile::tempdir().unwrap();
        small_document(dir.path());
        let target = dir.path().join("ru").join("a.md");
        let text = managed(&blob::blob_id(b"# A\n").to_ascii_uppercase());
        write(&target, &text);
        let modified = fs::metadata(&target).unwrap().modified().unwrap();

        let (result, out) = touch_in(dir.path(), &[dir.path().join("en").join("a.md")]);

        result.unwrap();
        assert_eq!(out, "");
        assert_eq!(fs::read_to_string(&target).unwrap(), text);
        assert_eq!(fs::metadata(&target).unwrap().modified().unwrap(), modified);
    }

    #[test]
    fn touch_with_missing_and_unmanaged_files_writes_no_file() {
        let dir = tempfile::tempdir().unwrap();
        mixed_document(dir.path());
        let ru = dir.path().join("ru");

        let (result, out) = touch_in(dir.path(), &[]);

        assert_eq!(
            result.unwrap_err().to_string(),
            "translate --touch: 2 file(s) failed; docbake changed no file"
        );
        assert_eq!(
            out,
            "error: ru/b.md: the target file does not exist\n\
             error: ru/c.md: the target file has no `source` field\n"
        );
        assert_eq!(fs::read_to_string(ru.join("a.md")).unwrap(), managed(HASH));
        assert!(!ru.join("b.md").exists());
        assert_eq!(fs::read_to_string(ru.join("c.md")).unwrap(), "# C (ru)\n");
    }

    #[test]
    fn touch_with_an_invalid_source_field_reports_all_bad_files() {
        let dir = tempfile::tempdir().unwrap();
        mixed_document(dir.path());
        let ru = dir.path().join("ru");
        write(&ru.join("a.md"), "---\nsource: junk\n---\n");

        let (result, out) = touch_in(dir.path(), &[]);

        assert_eq!(
            result.unwrap_err().to_string(),
            "translate --touch: 3 file(s) failed; docbake changed no file"
        );
        let (first, rest) = out.split_once('\n').unwrap();
        assert!(first.starts_with("error: ru/a.md: "), "{out}");
        assert!(first.contains("junk"), "{out}");
        assert_eq!(
            rest,
            "error: ru/b.md: the target file does not exist\n\
             error: ru/c.md: the target file has no `source` field\n"
        );
    }

    #[test]
    fn touch_with_a_hash_that_is_not_plain_text_writes_no_file() {
        let dir = tempfile::tempdir().unwrap();
        small_document(dir.path());
        let ru = dir.path().join("ru");
        write(&ru.join("index.md"), &managed(HASH));
        // The YAML escape `\x61` is the letter `a`.
        let digits = "a".repeat(39);
        let escaped = format!("---\nsource: \"../en/a.md \\x61{digits}\"\n---\n");
        write(&ru.join("a.md"), &escaped);

        let (result, out) = touch_in(dir.path(), &[]);

        assert_eq!(
            fs::read_to_string(ru.join("index.md")).unwrap(),
            managed(HASH)
        );
        assert_eq!(fs::read_to_string(ru.join("a.md")).unwrap(), escaped);
        assert_eq!(
            result.unwrap_err().to_string(),
            "translate --touch: 1 file(s) failed; docbake changed no file"
        );
        assert_eq!(
            out,
            "error: ru/a.md: the hash in the `source` field is not plain text\n"
        );
    }

    #[test]
    fn touch_does_not_create_the_target_dir() {
        let dir = tempfile::tempdir().unwrap();
        // The path of a directory that does not exist is not canonical.
        let root = dir.path().canonicalize().unwrap();
        small_document(&root);

        let (result, out) = touch_in(&root, &[]);

        assert!(result.is_err());
        assert_eq!(
            out,
            "error: ru/index.md: the target file does not exist\n\
             error: ru/a.md: the target file does not exist\n"
        );
        assert!(!root.join("ru").exists());
    }

    #[cfg(unix)]
    #[test]
    fn touch_of_a_symbolic_link_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        small_document(dir.path());
        let other = dir.path().join("other.md");
        write(&other, &managed(HASH));
        let target = dir.path().join("ru").join("a.md");
        fs::create_dir(dir.path().join("ru")).unwrap();
        std::os::unix::fs::symlink(&other, &target).unwrap();

        let (result, out) = touch_in(dir.path(), &[dir.path().join("en").join("a.md")]);

        assert!(result.is_err());
        assert_eq!(
            out,
            "error: ru/a.md: the target path is a symbolic link; \
             docbake writes only regular files\n"
        );
        assert!(target.is_symlink());
        assert_eq!(fs::read_to_string(&other).unwrap(), managed(HASH));
    }

    #[test]
    fn touch_stores_the_source_texts_as_the_baselines() {
        if skip("touch_stores_the_source_texts_as_the_baselines") {
            return;
        }
        let dir = init_repo();
        let index = fs::read_to_string(small_document(dir.path())).unwrap();
        write(&dir.path().join("ru").join("index.md"), &managed(HASH));
        write(&dir.path().join("ru").join("a.md"), &managed(HASH));

        let (result, _) = touch_in(dir.path(), &[]);

        result.unwrap();
        for source in [index.as_str(), "# A\n"] {
            let baseline = blob::baseline(dir.path(), &blob::blob_id(source.as_bytes())).unwrap();
            assert!(matches!(baseline, Ok(text) if text == source));
        }
    }

    #[cfg(unix)]
    #[test]
    fn touch_with_a_failed_blob_store_gives_a_warning_and_writes_the_file() {
        use std::os::unix::fs::PermissionsExt;

        if skip("touch_with_a_failed_blob_store_gives_a_warning_and_writes_the_file") {
            return;
        }
        let dir = init_repo();
        small_document(dir.path());
        let target = dir.path().join("ru").join("a.md");
        write(&target, &managed(HASH));
        let objects = dir.path().join(".git").join("objects");
        let mode = |mode| fs::set_permissions(&objects, fs::Permissions::from_mode(mode));
        mode(0o555).unwrap();
        let probe = objects.join("probe");
        if fs::write(&probe, "").is_ok() {
            // The process can write to all directories.
            fs::remove_file(&probe).unwrap();
            mode(0o755).unwrap();
            return;
        }

        let (result, out) = touch_in(dir.path(), &[dir.path().join("en").join("a.md")]);

        mode(0o755).unwrap();
        result.unwrap();
        assert!(
            out.starts_with("warning: en/a.md: git hash-object failed for "),
            "{out}"
        );
        assert!(out.ends_with("touch: en/a.md -> ru/a.md\n"), "{out}");
        assert_eq!(
            fs::read_to_string(&target).unwrap(),
            managed(&blob::blob_id(b"# A\n"))
        );
    }

    #[test]
    fn included_file_with_front_matter_that_is_not_valid_yaml_fails_and_the_run_continues() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [A](a.md)\n# [B](b.md)\n:::\n",
        );
        write(&en.join("a.md"), "---\ntitle: [Part A\n---\n\n# A\n");
        write(&en.join("b.md"), "# B\n");
        let config = dir.path().join("translate.yaml");
        write(&config, NO_AGENT);

        let (result, out) = translate_in(
            dir.path(),
            &config,
            &[en.join("a.md"), en.join("b.md")],
            false,
        );

        assert_eq!(
            result.unwrap_err().to_string(),
            "translate: 2 file(s) failed"
        );
        let (first, rest) = out.split_once('\n').unwrap();
        assert!(
            first.starts_with("error: en/a.md: invalid YAML front matter: "),
            "{out}"
        );
        assert!(
            rest.starts_with("translate: en/b.md -> ru/b.md (create)\n"),
            "{out}"
        );
    }

    #[test]
    fn invalid_document_lang_stops_the_run_before_the_first_file() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "---\nlang: en_US\n---\n\n# Index\n\n:::include\n# [A](a.md)\n:::\n",
        );
        write(&en.join("a.md"), "# A\n");
        let config = dir.path().join("translate.yaml");
        write(&config, NO_AGENT);

        let (result, out) = translate_in(dir.path(), &config, &[en.join("a.md")], false);

        assert_eq!(
            result.unwrap_err().to_string(),
            "lang: invalid language tag 'en_US'"
        );
        assert_eq!(out, "");
        assert!(!dir.path().join("ru").join("a.md").exists());
    }

    #[test]
    fn file_with_no_target_path_gives_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        let index = "# Index\n\n:::include\n# [Legal](../shared/legal.md)\n:::\n";
        let en = dir.path().join("en");
        write(&en.join("index.md"), index);
        write(&dir.path().join("shared").join("legal.md"), "# Legal\n");
        write(&dir.path().join("ru").join("index.md"), &current(index));
        let config = dir.path().join("translate.yaml");
        write(&config, NO_AGENT);

        let (result, out) = translate_in(dir.path(), &config, &[], false);

        result.unwrap();
        assert_eq!(
            out,
            "warning: shared/legal.md: the file has no target path (it is outside the source \
             directory); docbake does not translate it\n\
             summary: translated 0, skipped 1, failed 0, warnings 1, orphans 0, link errors 0\n"
        );
    }

    #[test]
    fn unmanaged_file_without_force_is_skipped_with_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        let a = source.with_file_name("a.md");
        write(&dir.path().join("ru").join("a.md"), "# A (ru)\n");
        let config = dir.path().join("translate.yaml");
        write(&config, NO_AGENT);

        let (result, out) = translate_in(dir.path(), &config, &[a], false);

        result.unwrap();
        assert_eq!(
            out,
            format!(
                "warning: ru/a.md: the target file has no `source` field; docbake did not \
                 translate it (use --force)\n{}",
                unchecked("translated 0, skipped 1, failed 0, warnings 1, orphans 0")
            )
        );
    }

    #[test]
    fn orphan_gives_an_orphan_line_and_the_count() {
        let dir = tempfile::tempdir().unwrap();
        let source = mixed_document(dir.path());
        let config = dir.path().join("translate.yaml");
        write(&config, NO_AGENT);

        let (result, out) = translate_in(dir.path(), &config, &[source], false);

        result.unwrap();
        assert_eq!(
            out,
            "warning: shared/legal.md: the file has no target path (it is outside the source \
             directory); docbake does not translate it\n\
             orphan: ru/removed.md\n\
             summary: translated 0, skipped 1, failed 0, warnings 1, orphans 1, link errors 0\n"
        );
    }

    #[test]
    fn summary_counts_each_selected_file_one_time() {
        let dir = tempfile::tempdir().unwrap();
        mixed_document(dir.path());
        let config = dir.path().join("translate.yaml");
        write(&config, NO_AGENT);

        let (result, out) = translate_in(dir.path(), &config, &[], false);

        assert_eq!(
            result.unwrap_err().to_string(),
            "translate: 2 file(s) failed"
        );
        assert!(
            out.ends_with(
                "\norphan: ru/removed.md\n\
                 summary: translated 0, skipped 2, failed 2, warnings 2, orphans 1, \
                 link errors 0\n"
            ),
            "{out}"
        );
    }

    #[test]
    fn run_with_no_file_to_translate_does_not_read_the_configuration() {
        let dir = tempfile::tempdir().unwrap();
        target_index(dir.path(), "# Index\n");
        let config = dir.path().join("missing.yaml");

        let (result, out) = translate_in(dir.path(), &config, &[], false);

        result.unwrap();
        assert_eq!(
            out,
            "summary: translated 0, skipped 1, failed 0, warnings 0, orphans 0, link errors 0\n"
        );
    }

    /// Makes the source index `en/index.md` in `root` and its current
    /// target file `ru/index.md` with the body `body`.
    fn target_index(root: &Path, body: &str) {
        let index = "# Index\n";
        write(&root.join("en").join("index.md"), index);
        write(
            &root.join("ru").join("index.md"),
            &format!(
                "---\nsource: ../en/index.md {}\n---\n\n{body}",
                blob::blob_id(index.as_bytes())
            ),
        );
    }

    /// The issues of the HTML format come first, then the issues that only
    /// PDF gives, then the issues that only Markdown gives, also when the
    /// line of a Markdown issue is before the line of a PDF issue.
    #[test]
    fn link_check_writes_each_different_issue_one_time() {
        let dir = tempfile::tempdir().unwrap();
        target_index(
            dir.path(),
            "# Text\n\nSee [x](#missing) and [y](#pdf-only).\n\n\
             :::{if-format=\"markdown\"}\nSee [m](#markdown-only).\n:::\n\n\
             :::{if-format=\"pdf\"}\n## PDF {#pdf-only}\n\nSee [p](#pdf-link).\n:::\n\n\
             :::{if-format=\"html\"}\nSee [z](#html-only).\n:::\n",
        );
        let config = dir.path().join("translate.yaml");
        write(&config, NO_AGENT);

        let (result, out) = translate_in(dir.path(), &config, &[], false);

        result.unwrap();
        assert_eq!(
            out,
            "error: ru/index.md:7: unresolved visible link target `#missing`\n\
             error: ru/index.md:7: visible link target `#pdf-only` is in a block hidden for \
             this format or variant\n\
             error: ru/index.md:20: unresolved visible link target `#html-only`\n\
             error: ru/index.md:16: unresolved visible link target `#pdf-link`\n\
             error: ru/index.md:10: unresolved visible link target `#markdown-only`\n\
             summary: translated 0, skipped 1, failed 0, warnings 0, orphans 0, link errors 5\n"
        );
    }

    #[test]
    fn include_error_in_the_target_index_gives_a_note() {
        let dir = tempfile::tempdir().unwrap();
        target_index(
            dir.path(),
            "# Text\n\n:::include\n# [Missing](missing.md)\n:::\n",
        );
        let config = dir.path().join("translate.yaml");
        write(&config, NO_AGENT);

        let (result, out) = translate_in(dir.path(), &config, &[], false);

        result.unwrap();
        let (note, summary) = out.split_once('\n').unwrap();
        assert!(
            note.starts_with("note: the link check did not run: ru/index.md:8: ")
                && note.contains("missing.md"),
            "{out}"
        );
        assert_eq!(
            summary,
            "summary: translated 0, skipped 1, failed 0, warnings 0, orphans 0, \
             link errors not checked\n"
        );
    }

    #[test]
    fn target_index_outside_the_base_gives_a_note() {
        let dir = tempfile::tempdir().unwrap();
        let source = small_document(dir.path());
        write(
            &dir.path().join("ru").join("index.md"),
            &current(&fs::read_to_string(&source).unwrap()),
        );
        let config = dir.path().join("translate.yaml");
        write(&config, NO_AGENT);
        let mut out = Vec::new();

        run_to(
            &DebugDumper::new(false),
            Options {
                source_index: &source,
                target_dir: &dir.path().join("ru"),
                lang: "ru-RU",
                base: None,
                translator: None,
                translator_config: Some(&config),
                file: std::slice::from_ref(&source),
                force: false,
                full: false,
                check: false,
                touch: false,
            },
            &mut out,
        )
        .unwrap();

        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!(
                "note: the link check did not run: ../ru/index.md is not below the base \
                 directory {} (use -b)\n\
                 summary: translated 0, skipped 1, failed 0, warnings 0, orphans 0, \
                 link errors not checked\n",
                dir.path().canonicalize().unwrap().join("en").display()
            )
        );
    }

    #[test]
    fn agent_output_that_is_not_complete_has_its_own_label() {
        let run = agent::Run {
            end: agent::End::TimedOut,
            output: b"partial".to_vec(),
            incomplete: true,
            changed_files: Vec::new(),
        };
        let mut out = Vec::new();

        write_agent_output(&mut out, &run).unwrap();

        assert_eq!(
            String::from_utf8(out).unwrap(),
            "agent output (not complete):\npartial\n"
        );
    }

    mod api_pipeline {
        use serde_json::json;

        use super::super::api::tests::{call, calls, serve, Seen};
        use super::*;

        /// Returns true when the test must not run: one of `HTTP_PROXY`,
        /// `HTTPS_PROXY`, `ALL_PROXY`, `http_proxy`, `https_proxy` and
        /// `all_proxy` is set. The translator then can send the requests
        /// of the test to the proxy.
        fn proxy_is_set(test: &str) -> bool {
            for var in [
                "HTTP_PROXY",
                "HTTPS_PROXY",
                "ALL_PROXY",
                "http_proxy",
                "https_proxy",
                "all_proxy",
            ] {
                if std::env::var_os(var).is_some() {
                    eprintln!("skipping {test}: {var} is set");
                    return true;
                }
            }
            false
        }

        /// The source text of `en/a.md`.
        const SOURCE: &str = "# Hello\n\nHello, world.\n";

        /// A translation of `SOURCE`.
        const TRANSLATION: &str = "# Привет\n\nПривет, world.\n";

        /// Makes the source index `en/index.md`, with an include of
        /// `en/a.md`, in `root`, and the configuration of an API translator
        /// for `endpoint`. `metadata` is the front matter of the source
        /// index, or empty. Returns the path of the configuration file.
        fn document(root: &Path, endpoint: &str, metadata: &str) -> PathBuf {
            write(
                &root.join("en").join("index.md"),
                &format!("{metadata}# Index\n\n:::include\n# [A](a.md)\n:::\n"),
            );
            write(&root.join("en").join("a.md"), SOURCE);
            let config = root.join("translate.yaml");
            write(
                &config,
                &format!(
                    "default: m\ntranslators:\n  m:\n    type: api\n    \
                     endpoint: {endpoint}\n    model: m-1\n    timeout: 10\n"
                ),
            );
            config
        }

        /// Runs the translation of `en/a.md` in `root` and returns the
        /// diagnostics. Checks that the run succeeds.
        fn run_a(root: &Path, config: &Path, full: bool) -> String {
            let (result, out) = translate_in(root, config, &[root.join("en").join("a.md")], full);
            result.unwrap();
            out
        }

        /// Runs the translation of `en/a.md` in `root` and returns the
        /// diagnostics. Checks that the run gives the error of one failed
        /// file.
        fn run_a_failed(root: &Path, config: &Path, full: bool) -> String {
            let (result, out) = translate_in(root, config, &[root.join("en").join("a.md")], full);
            assert_eq!(
                result.unwrap_err().to_string(),
                "translate: 1 file(s) failed"
            );
            out
        }

        /// Returns the result of `write_target` with `content`, then
        /// `finish`, in one response.
        fn write_and_finish(content: &str) -> (u16, String) {
            calls(vec![
                call("c1", "write_target", json!({ "content": content })),
                call("c2", "finish", json!({ "summary": "done" })),
            ])
        }

        /// Returns the content of the message `index` of the request
        /// `seen`.
        fn message(seen: &Seen, index: usize) -> &str {
            seen.body["messages"][index]["content"].as_str().unwrap()
        }

        /// Returns the content of the last message of the request `seen`.
        fn last_message(seen: &Seen) -> &str {
            let messages = seen.body["messages"].as_array().unwrap();
            messages.last().unwrap()["content"].as_str().unwrap()
        }

        /// Returns the text of `name` in `root`, or `None` when the file
        /// does not exist.
        fn read(root: &Path, name: &str) -> Option<String> {
            fs::read_to_string(root.join(name)).ok()
        }

        #[test]
        fn api_translator_creates_the_target_file() {
            if proxy_is_set("api_translator_creates_the_target_file") {
                return;
            }
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) = serve(vec![write_and_finish(TRANSLATION)]);
            let config = document(dir.path(), &endpoint, "");

            let out = run_a(dir.path(), &config, false);

            let seen = server.join().unwrap();
            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n{}",
                    unchecked(TRANSLATED)
                )
            );
            assert_eq!(
                read(dir.path(), "ru/a.md").unwrap(),
                format!(
                    "---\nlang: ru-RU\nsource: ../en/a.md {}\n---\n{TRANSLATION}",
                    blob::blob_id(SOURCE.as_bytes())
                )
            );
            assert_eq!(read(dir.path(), "ru/a.md.rejected"), None);
            assert_eq!(seen.len(), 1);
            assert!(message(&seen[0], 1).contains("Hello, world."));
        }

        #[test]
        fn failed_file_does_not_stop_the_next_file() {
            if proxy_is_set("failed_file_does_not_stop_the_next_file") {
                return;
            }
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) = serve(vec![server_error(), write_and_finish(TRANSLATION)]);
            let config = document(dir.path(), &endpoint, "");
            let en = dir.path().join("en");
            write(
                &en.join("index.md"),
                "# Index\n\n:::include\n# [A](a.md)\n# [B](b.md)\n:::\n",
            );
            write(&en.join("b.md"), SOURCE);

            let (result, out) = translate_in(
                dir.path(),
                &config,
                &[en.join("a.md"), en.join("b.md")],
                false,
            );

            assert_eq!(server.join().unwrap().len(), 2);
            assert_eq!(
                result.unwrap_err().to_string(),
                "translate: 1 file(s) failed"
            );
            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\nerror: ru/a.md: HTTP 500: boom\n\
                     translate: en/b.md -> ru/b.md (create)\n{}",
                    unchecked("translated 1, skipped 0, failed 1, warnings 0, orphans 0")
                )
            );
            assert_eq!(read(dir.path(), "ru/a.md"), None);
            assert!(read(dir.path(), "ru/b.md").is_some());
        }

        /// The text of `ru/a.md` before the run: a stale target file.
        fn stale() -> String {
            format!("---\nsource: ../en/a.md {HASH}\n---\n\n# Старый\n\nСтарый, world.\n")
        }

        /// The response of a request that fails.
        fn server_error() -> (u16, String) {
            (500, json!({"error": {"message": "boom"}}).to_string())
        }

        #[test]
        fn failed_request_fails_the_file() {
            if proxy_is_set("failed_request_fails_the_file") {
                return;
            }
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) = serve(vec![server_error()]);
            let config = document(dir.path(), &endpoint, "");

            let out = run_a_failed(dir.path(), &config, false);

            server.join().unwrap();
            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\nerror: ru/a.md: HTTP 500: boom\n{}",
                    unchecked(FAILED)
                )
            );
            assert_eq!(read(dir.path(), "ru/a.md"), None);
            assert_eq!(read(dir.path(), "ru/a.md.rejected"), None);
        }

        #[test]
        fn failed_request_after_a_change_rejects_the_text_as_the_translator_left_it() {
            if proxy_is_set(
                "failed_request_after_a_change_rejects_the_text_as_the_translator_left_it",
            ) {
                return;
            }
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) = serve(vec![
                calls(vec![call(
                    "c1",
                    "write_target",
                    json!({ "content": TRANSLATION }),
                )]),
                server_error(),
            ]);
            let config = document(dir.path(), &endpoint, "");
            write(&dir.path().join("ru").join("a.md"), &stale());

            let out = run_a_failed(dir.path(), &config, true);

            server.join().unwrap();
            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (full update)\n\
                     error: ru/a.md: HTTP 500: boom\n{}",
                    unchecked(FAILED)
                )
            );
            assert_eq!(read(dir.path(), "ru/a.md").unwrap(), stale());
            assert_eq!(read(dir.path(), "ru/a.md.rejected").unwrap(), TRANSLATION);
        }

        #[test]
        fn failed_request_with_no_change_writes_no_rejected_file() {
            if proxy_is_set("failed_request_with_no_change_writes_no_rejected_file") {
                return;
            }
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) = serve(vec![
                calls(vec![call(
                    "c1",
                    "write_target",
                    json!({ "content": stale() }),
                )]),
                server_error(),
            ]);
            let config = document(dir.path(), &endpoint, "");
            write(&dir.path().join("ru").join("a.md"), &stale());

            let out = run_a_failed(dir.path(), &config, true);

            server.join().unwrap();
            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (full update)\n\
                     error: ru/a.md: HTTP 500: boom\n{}",
                    unchecked(FAILED)
                )
            );
            assert_eq!(read(dir.path(), "ru/a.md").unwrap(), stale());
            assert_eq!(read(dir.path(), "ru/a.md.rejected"), None);
        }

        /// The front matter of a source index with a glossary.
        const WITH_GLOSSARY: &str = "---\nglossary: glossary.md\n---\n\n";

        /// A glossary with the term `Hello`, its translation `Привет`, and
        /// the forbidden form `Здравствуй`.
        const GLOSSARY: &str = "# Hello\n\n:ru-RU\n\n    Привет\n    !Здравствуй\n";

        /// A translation of `SOURCE` with the forbidden form.
        const FORBIDDEN: &str = "# Здравствуй\n\nЗдравствуй, world.\n";

        #[test]
        fn glossary_terms_reach_the_task_and_a_repair_can_fix_a_glossary_error() {
            if proxy_is_set("glossary_terms_reach_the_task_and_a_repair_can_fix_a_glossary_error") {
                return;
            }
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) = serve(vec![
                write_and_finish(FORBIDDEN),
                write_and_finish(TRANSLATION),
            ]);
            let config = document(dir.path(), &endpoint, WITH_GLOSSARY);
            write(&dir.path().join("en").join("glossary.md"), GLOSSARY);

            let out = run_a(dir.path(), &config, false);

            let seen = server.join().unwrap();
            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n{}",
                    unchecked(TRANSLATED)
                )
            );
            assert!(read(dir.path(), "ru/a.md")
                .unwrap()
                .ends_with(&format!("---\n{TRANSLATION}")));
            assert_eq!(seen.len(), 2);
            let task = message(&seen[0], 1);
            assert!(
                task.contains("## Glossary terms") && task.contains("Привет"),
                "{task}"
            );
            let repair = last_message(&seen[1]);
            assert!(repair.contains("forbidden form"), "{repair}");
        }

        #[test]
        fn glossary_error_after_the_repair_rejects_the_result() {
            if proxy_is_set("glossary_error_after_the_repair_rejects_the_result") {
                return;
            }
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) = serve(vec![
                write_and_finish(FORBIDDEN),
                write_and_finish(FORBIDDEN),
            ]);
            let config = document(dir.path(), &endpoint, WITH_GLOSSARY);
            write(&dir.path().join("en").join("glossary.md"), GLOSSARY);

            let out = run_a_failed(dir.path(), &config, false);

            assert_eq!(server.join().unwrap().len(), 2);
            let forbidden = "the text that starts at this line has the forbidden form \
                             `Здравствуй` of the glossary term `Hello`. Use `Привет`.";
            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     error: ru/a.md:5: {forbidden}\n\
                     error: ru/a.md:7: {forbidden}\n\
                     warning: en/a.md:1: translation of the glossary term `Hello` is missing \
                     in the target. Use `Привет`.\n{}",
                    unchecked("translated 0, skipped 0, failed 1, warnings 1, orphans 0")
                )
            );
            assert_eq!(read(dir.path(), "ru/a.md"), None);
            assert!(read(dir.path(), "ru/a.md.rejected")
                .unwrap()
                .ends_with(&format!("---\n{FORBIDDEN}")));
        }

        /// A translation of `SOURCE` with no translation of the glossary
        /// term `Hello`.
        const NO_TERM: &str = "# Хай\n\nХай, world.\n";

        #[test]
        fn glossary_warning_after_the_repair_is_in_the_warning_count() {
            if proxy_is_set("glossary_warning_after_the_repair_is_in_the_warning_count") {
                return;
            }
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) =
                serve(vec![write_and_finish(NO_TERM), write_and_finish(NO_TERM)]);
            let config = document(dir.path(), &endpoint, WITH_GLOSSARY);
            write(&dir.path().join("en").join("glossary.md"), GLOSSARY);

            let out = run_a(dir.path(), &config, false);

            assert_eq!(server.join().unwrap().len(), 2);
            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     warning: en/a.md:1: translation of the glossary term `Hello` is missing \
                     in the target. Use `Привет`.\n{}",
                    unchecked("translated 1, skipped 0, failed 0, warnings 1, orphans 0")
                )
            );
            assert!(read(dir.path(), "ru/a.md")
                .unwrap()
                .ends_with(&format!("---\n{NO_TERM}")));
            assert_eq!(read(dir.path(), "ru/a.md.rejected"), None);
        }

        /// A source text with a link by heading text.
        const LINKED: &str = "# Hello\n\nSee [the greeting](# \"Hello\").\n";

        /// A translation of `LINKED` with a broken link: the title is not
        /// translated.
        const BROKEN: &str = "# Привет\n\nСм. [приветствие](# \"Hello\").\n";

        /// The translation of `LINKED` after the link repair.
        const FIXED: &str = "# Привет\n\nСм. [приветствие](# \"Привет\").\n";

        /// Makes the document of `document` with the source text `source`
        /// in `en/a.md`, and a current target index `ru/index.md` that
        /// includes `ru/a.md`. Returns the path of the configuration file.
        fn linked_document(root: &Path, endpoint: &str, source: &str) -> PathBuf {
            let config = document(root, endpoint, "");
            write(&root.join("en").join("a.md"), source);
            let index = fs::read_to_string(root.join("en").join("index.md")).unwrap();
            write(
                &root.join("ru").join("index.md"),
                &format!(
                    "---\nsource: ../en/index.md {}\n---\n{index}",
                    blob::blob_id(index.as_bytes())
                ),
            );
            config
        }

        #[test]
        fn link_repair_fixes_a_broken_link_of_a_translated_file() {
            if proxy_is_set("link_repair_fixes_a_broken_link_of_a_translated_file") {
                return;
            }
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) = serve(vec![write_and_finish(BROKEN), write_and_finish(FIXED)]);
            let config = linked_document(dir.path(), &endpoint, LINKED);

            let out = run_a(dir.path(), &config, false);

            let seen = server.join().unwrap();
            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     translate: en/a.md -> ru/a.md (link repair)\n\
                     summary: {TRANSLATED}, link errors 0\n"
                )
            );
            assert_eq!(
                read(dir.path(), "ru/a.md").unwrap(),
                format!(
                    "---\nlang: ru-RU\nsource: ../en/a.md {}\n---\n{FIXED}",
                    blob::blob_id(LINKED.as_bytes())
                )
            );
            assert_eq!(seen.len(), 2);
            let task = message(&seen[1], 1);
            assert!(task.contains("## Mode\n\nLink repair."), "{task}");
            assert!(task.contains("## Link rules\n\n"), "{task}");
            assert!(
                task.contains(
                    "1. ru/a.md:7: unresolved visible link target `#`\n\n\
                     2. ru/a.md:7: broken link [приветствие](#): title 'Hello' resolved to \
                     '#hello', but this anchor was not found in ru/a.md\n"
                ),
                "{task}"
            );
            assert!(task.ends_with(&format!(
                "```markdown\n---\nlang: ru-RU\nsource: ../en/a.md {}\n---\n{BROKEN}```\n",
                blob::blob_id(LINKED.as_bytes())
            )));
        }

        #[test]
        fn link_repair_stops_after_two_rounds() {
            if proxy_is_set("link_repair_stops_after_two_rounds") {
                return;
            }
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) = serve(vec![
                write_and_finish(BROKEN),
                write_and_finish(BROKEN),
                write_and_finish(BROKEN),
            ]);
            let config = linked_document(dir.path(), &endpoint, LINKED);

            let out = run_a(dir.path(), &config, false);

            let seen = server.join().unwrap();
            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     translate: en/a.md -> ru/a.md (link repair)\n\
                     translate: en/a.md -> ru/a.md (link repair)\n\
                     error: ru/a.md:7: unresolved visible link target `#`\n\
                     summary: {TRANSLATED}, link errors 1\n"
                )
            );
            assert_eq!(seen.len(), 3);
            assert!(read(dir.path(), "ru/a.md").unwrap().ends_with(BROKEN));
        }

        #[test]
        fn failed_link_repair_keeps_the_translation() {
            if proxy_is_set("failed_link_repair_keeps_the_translation") {
                return;
            }
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) = serve(vec![
                write_and_finish(BROKEN),
                server_error(),
                server_error(),
            ]);
            let config = linked_document(dir.path(), &endpoint, LINKED);

            let out = run_a(dir.path(), &config, false);

            server.join().unwrap();
            assert!(
                out.ends_with(&format!(
                    "error: ru/a.md:7: unresolved visible link target `#`\n\
                     summary: {TRANSLATED}, link errors 1\n"
                )),
                "{out}"
            );
            assert_eq!(
                read(dir.path(), "ru/a.md").unwrap(),
                format!(
                    "---\nlang: ru-RU\nsource: ../en/a.md {}\n---\n{BROKEN}",
                    blob::blob_id(LINKED.as_bytes())
                )
            );
        }

        /// A source text with a paragraph line longer than the line width
        /// of the formatter.
        const LONG: &str = "# Hello\n\nThe gateway takes the requests of the clients \
                            and sends each request to the service that owns the path.\n";

        /// A translation of `LONG` with a paragraph line longer than the
        /// line width of the formatter.
        const LONG_TRANSLATION: &str = "# Привет\n\nШлюз принимает запросы клиентов и \
                                        отправляет каждый запрос в службу, которая владеет \
                                        этим путём.\n";

        /// `LONG_TRANSLATION` after the formatter.
        const FORMATTED: &str = "# Привет\n\nШлюз принимает запросы клиентов и отправляет \
                                 каждый запрос в службу, которая\nвладеет этим путём.\n";

        #[test]
        fn translated_file_is_formatted() {
            if proxy_is_set("translated_file_is_formatted") {
                return;
            }

            let (out, requests, target) = translate_linked(LONG, LONG_TRANSLATION);

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     summary: {TRANSLATED}, link errors 0\n"
                )
            );
            assert_eq!(requests, 1);
            assert_eq!(target, target_file(LONG, FORMATTED));
        }

        /// The formatter does not format the list item with a tab after its
        /// second marker. The warning names the line of the item in the
        /// target file after the format of the paragraph before it.
        #[test]
        fn translated_block_that_is_not_formatted_gives_a_warning() {
            if proxy_is_set("translated_block_that_is_not_formatted_gives_a_warning") {
                return;
            }
            let item = "- -\tКаждый запрос клиента идёт в шлюз, и шлюз отправляет его в \
                        службу, которая владеет путём.\n";
            let source = format!(
                "{LONG}\n- -\tEach request of a client goes to the gateway, and the gateway \
                 sends it to the service that owns the path.\n"
            );

            let (out, requests, target) =
                translate_linked(&source, &format!("{LONG_TRANSLATION}\n{item}"));

            assert_eq!(
                out,
                "translate: en/a.md -> ru/a.md (create)\n\
                 warning: ru/a.md:10: the block is not formatted: the rule does not copy a \
                 tab in this container prefix\n\
                 summary: translated 1, skipped 0, failed 0, warnings 1, orphans 0, \
                 link errors 0\n"
            );
            assert_eq!(requests, 1);
            assert_eq!(
                target,
                target_file(&source, &format!("{FORMATTED}\n{item}"))
            );
            assert_eq!(target.lines().nth(9), item.lines().next());
        }

        /// Runs the API translator on the source text `source` of `en/a.md`
        /// with the translation `translation`. Returns the output of the
        /// run, the number of requests, and the target file after the run.
        fn translate_linked(source: &str, translation: &str) -> (String, usize, String) {
            let dir = tempfile::tempdir().unwrap();
            let (endpoint, server) = serve(vec![write_and_finish(translation)]);
            let config = linked_document(dir.path(), &endpoint, source);
            let out = run_a(dir.path(), &config, false);
            let seen = server.join().unwrap();
            (out, seen.len(), read(dir.path(), "ru/a.md").unwrap())
        }

        /// Returns the target file with the body `body` for the source text
        /// `source`.
        fn target_file(source: &str, body: &str) -> String {
            format!(
                "---\nlang: ru-RU\nsource: ../en/a.md {}\n---\n{body}",
                blob::blob_id(source.as_bytes())
            )
        }

        #[test]
        fn translated_heading_with_a_linked_automatic_id_keeps_the_id() {
            if proxy_is_set("translated_heading_with_a_linked_automatic_id_keeps_the_id") {
                return;
            }
            let source = "# Hello\n\nSee [x](#hello).\n";

            let (out, requests, target) =
                translate_linked(source, "# Привет\n\nСм. [x](#hello).\n");

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     summary: {TRANSLATED}, link errors 0\n"
                )
            );
            assert_eq!(requests, 1);
            assert_eq!(
                target,
                target_file(source, "# Привет {#hello}\n\nСм. [x](#hello).\n")
            );
        }

        /// A source text with a caption that a link uses by its automatic
        /// ID.
        const CAPTIONED: &str = "# Hello {#hello}\n\n\
                                 Table: Ports of the gateway\n\n\
                                 | Port | Use  |\n\
                                 | ---- | ---- |\n\
                                 | 8080 | HTTP |\n\n\
                                 See [x](#ports-of-the-gateway).\n";

        /// Returns a translation of `CAPTIONED` with the caption line
        /// `caption`.
        fn captioned_translation(caption: &str) -> String {
            format!(
                "# Привет {{#hello}}\n\n\
                 {caption}\n\n\
                 | Порт | Назначение |\n\
                 | ---- | ---------- |\n\
                 | 8080 | HTTP       |\n\n\
                 См. [x](#ports-of-the-gateway).\n"
            )
        }

        #[test]
        fn translated_caption_with_a_linked_automatic_id_keeps_the_id() {
            if proxy_is_set("translated_caption_with_a_linked_automatic_id_keeps_the_id") {
                return;
            }
            let (out, requests, target) =
                translate_linked(CAPTIONED, &captioned_translation("Table: Порты шлюза"));

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     summary: {TRANSLATED}, link errors 0\n"
                )
            );
            assert_eq!(requests, 1);
            assert_eq!(
                target,
                target_file(
                    CAPTIONED,
                    &captioned_translation("Table: Порты шлюза {#ports-of-the-gateway}")
                )
            );
        }

        #[test]
        fn heading_without_a_fragment_link_gets_no_anchor() {
            if proxy_is_set("heading_without_a_fragment_link_gets_no_anchor") {
                return;
            }
            let source = "# Hello\n\n## Setup\n\nSee [x](#hello).\n";

            let (out, requests, target) =
                translate_linked(source, "# Привет\n\n## Настройка\n\nСм. [x](#hello).\n");

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     summary: {TRANSLATED}, link errors 0\n"
                )
            );
            assert_eq!(requests, 1);
            assert_eq!(
                target,
                target_file(
                    source,
                    "# Привет {#hello}\n\n## Настройка\n\nСм. [x](#hello).\n"
                )
            );
        }

        #[test]
        fn untranslated_caption_text_gets_no_anchor() {
            if proxy_is_set("untranslated_caption_text_gets_no_anchor") {
                return;
            }
            let translation = captioned_translation("Table: Ports of the gateway");

            let (out, requests, target) = translate_linked(CAPTIONED, &translation);

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     summary: {TRANSLATED}, link errors 0\n"
                )
            );
            assert_eq!(requests, 1);
            assert_eq!(target, target_file(CAPTIONED, &translation));
        }
    }

    #[cfg(unix)]
    mod pipeline {
        use super::*;

        /// A document in a git repository, and an agent translator that
        /// runs a shell script.
        struct Fixture {
            repo: tempfile::TempDir,
            /// The directory of the script, the configuration file, and the
            /// log of the prompts. It is outside the repository.
            tools: tempfile::TempDir,
        }

        impl Fixture {
            /// Makes the source index `en/index.md`, which includes `en/a.md`,
            /// in a new git repository. Makes an agent script that appends
            /// the prompt to the file `log` of the tools directory, sets
            /// `target`, `prompt`, `source`, and `dir` (the tools
            /// directory), and then runs `script` in the repository.
            fn new(script: &str) -> Self {
                let repo = init_repo();
                let tools = tempfile::tempdir().unwrap();
                write(
                    &repo.path().join("en").join("index.md"),
                    "# Index\n\n:::include\n# [A](a.md)\n:::\n",
                );
                write(
                    &repo.path().join("en").join("a.md"),
                    "# Hello\n\nHello, world.\n\nSecond paragraph.\n",
                );
                let dir = tools.path().display();
                write(
                    &tools.path().join("translate.yaml"),
                    &format!(
                        "default: sh\ntranslators:\n  sh:\n    type: agent\n    \
                         command: [sh, '{dir}/agent.sh', '{{target}}', '{{prompt-file}}']\n    \
                         timeout: 60\n"
                    ),
                );
                let fx = Self { repo, tools };
                fx.set_script(script);
                fx
            }

            /// Writes the agent script with `script` (see `new`).
            fn set_script(&self, script: &str) {
                let dir = self.tools.path().display();
                write(
                    &self.tools.path().join("agent.sh"),
                    &format!(
                        "target=$1\nprompt=$2\ndir='{dir}'\ncat \"$prompt\" >> \"$dir/log\"\n\
                         source=$(sed -n 's/^- Source file: //p' \"$prompt\")\n{script}\n"
                    ),
                );
            }

            /// Returns the path of `name` in the repository.
            fn path(&self, name: &str) -> PathBuf {
                self.repo.path().join(name)
            }

            /// Returns the text of the file `name` in the repository.
            fn read(&self, name: &str) -> String {
                fs::read_to_string(self.path(name)).unwrap()
            }

            /// Returns the prompts of the agent runs, in order.
            fn prompts(&self) -> Vec<String> {
                let log = fs::read_to_string(self.tools.path().join("log")).unwrap_or_default();
                log.split("Translate one file of a Markdown document.")
                    .skip(1)
                    .map(str::to_string)
                    .collect()
            }

            /// Runs the translation of `en/a.md` to `ru/a.md` and returns
            /// the diagnostics. Checks that the run succeeds.
            fn run(&self) -> String {
                let (result, out) = self.run_result();
                result.unwrap();
                out
            }

            /// Runs the translation of `en/a.md` to `ru/a.md` and returns
            /// the diagnostics. Checks that the run gives the error of one
            /// failed file.
            fn run_failed(&self) -> String {
                let (err, out) = self.run_with_error();
                assert_eq!(err.to_string(), "translate: 1 file(s) failed");
                out
            }

            /// Runs the translation of `en/a.md` to `ru/a.md` and returns
            /// the error of the run and the diagnostics.
            fn run_with_error(&self) -> (anyhow::Error, String) {
                let (result, out) = self.run_result();
                (result.unwrap_err(), out)
            }

            /// Runs the translation of `en/a.md` to `ru/a.md` and returns
            /// the result of the run and the diagnostics.
            fn run_result(&self) -> (Result<()>, String) {
                let mut out = Vec::new();
                let result = self.run_to(&mut out);
                (result, String::from_utf8(out).unwrap())
            }

            /// Runs the translation of `en/a.md` to `ru/a.md`, writes the
            /// diagnostics to `out`, and returns the result of the run.
            fn run_to(&self, out: &mut dyn Write) -> Result<()> {
                run_to(
                    &DebugDumper::new(false),
                    Options {
                        source_index: &self.path("en/index.md"),
                        target_dir: &self.path("ru"),
                        lang: "ru-RU",
                        base: Some(self.repo.path()),
                        translator: None,
                        translator_config: Some(&self.tools.path().join("translate.yaml")),
                        file: &[self.path("en/a.md")],
                        force: false,
                        full: false,
                        check: false,
                        touch: false,
                    },
                    out,
                )
            }

            /// Returns the blob ID of `en/a.md`.
            fn hash(&self) -> String {
                blob::blob_id(self.read("en/a.md").as_bytes())
            }

            /// Replaces the second paragraph of `en/a.md`.
            fn change_source(&self) {
                let text = self.read("en/a.md").replace("Second", "Changed");
                fs::write(self.path("en/a.md"), text).unwrap();
            }
        }

        /// The script of an agent that translates `Hello`.
        const TRANSLATE: &str = "sed 's/Hello/Привет/g' \"$source\" > \"$target\"";

        /// Returns the target text of the translation of `en/a.md` with the
        /// hash `hash`.
        fn translated(hash: &str, paragraph: &str) -> String {
            format!(
                "---\nlang: ru-RU\nsource: ../en/a.md {hash}\n---\n\
                 # Привет\n\nПривет, world.\n\n{paragraph} paragraph.\n"
            )
        }

        #[test]
        fn agent_creates_the_target_file() {
            if skip("agent_creates_the_target_file") {
                return;
            }
            let fx = Fixture::new(TRANSLATE);

            let out = fx.run();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n{}",
                    unchecked(TRANSLATED)
                )
            );
            assert_eq!(fx.read("ru/a.md"), translated(&fx.hash(), "Second"));
            assert!(!fx.path("ru/a.md.rejected").exists());
            assert_eq!(fx.prompts().len(), 1);
            git(fx.repo.path(), &["cat-file", "-e", &fx.hash()]);
        }

        #[test]
        fn agent_gets_the_link_task_and_fixes_the_link() {
            if skip("agent_gets_the_link_task_and_fixes_the_link") {
                return;
            }
            let fx = Fixture::new(
                "if grep -q '^Link repair' \"$prompt\"; then \
                 text=$(sed 's/\"Hello\"/\"Привет\"/' \"$target\"); \
                 printf '%s\\n' \"$text\" > \"$target\"; \
                 else sed 's/^# Hello/# Привет/' \"$source\" > \"$target\"; fi",
            );
            write(&fx.path("en/a.md"), "# Hello\n\nSee [it](# \"Hello\").\n");
            let index = fx.read("en/index.md");
            write(
                &fx.path("ru/index.md"),
                &format!(
                    "---\nsource: ../en/index.md {}\n---\n{index}",
                    blob::blob_id(index.as_bytes())
                ),
            );

            let out = fx.run();

            assert_eq!(
                out,
                "translate: en/a.md -> ru/a.md (create)\n\
                 translate: en/a.md -> ru/a.md (link repair)\n\
                 summary: translated 1, skipped 0, failed 0, warnings 0, orphans 0, \
                 link errors 0\n"
            );
            assert_eq!(
                fx.read("ru/a.md"),
                format!(
                    "---\nlang: ru-RU\nsource: ../en/a.md {}\n---\n\
                     # Привет\n\nSee [it](# \"Привет\").\n",
                    fx.hash()
                )
            );
            let prompts = fx.prompts();
            assert_eq!(prompts.len(), 2);
            assert!(
                prompts[1].contains("1. ru/a.md:7: unresolved visible link target `#`\n"),
                "{}",
                prompts[1]
            );
        }

        #[test]
        fn agent_updates_the_target_file() {
            if skip("agent_updates_the_target_file") {
                return;
            }
            let fx = Fixture::new(TRANSLATE);
            fx.run();
            fx.change_source();

            let out = fx.run();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (update)\n{}",
                    unchecked(TRANSLATED)
                )
            );
            assert_eq!(fx.read("ru/a.md"), translated(&fx.hash(), "Changed"));
            let prompts = fx.prompts();
            assert_eq!(prompts.len(), 2);
            assert!(prompts[1].contains("## Changes"), "{}", prompts[1]);
        }

        /// An `out` that fails each write.
        struct FailingOut;

        impl Write for FailingOut {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("diagnostics closed"))
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        #[test]
        fn write_error_of_the_diagnostics_restores_the_target_after_a_failed_agent_run() {
            if skip("write_error_of_the_diagnostics_restores_the_target_after_a_failed_agent_run") {
                return;
            }
            let fx = Fixture::new(TRANSLATE);
            fx.run();
            let before = fx.read("ru/a.md");
            fx.change_source();
            fx.set_script("echo 'agent text' > \"$target\"\nexit 3");

            let err = fx.run_to(&mut FailingOut).unwrap_err();

            assert_eq!(err.to_string(), "diagnostics closed");
            assert_eq!(fx.read("ru/a.md"), before);
            assert_eq!(fx.read("ru/a.md.rejected"), "agent text\n");
        }

        #[test]
        fn write_error_of_the_diagnostics_writes_the_target_after_a_passed_agent_run() {
            if skip("write_error_of_the_diagnostics_writes_the_target_after_a_passed_agent_run") {
                return;
            }
            let fx = Fixture::new(TRANSLATE);
            fx.run();
            fx.change_source();

            let err = fx.run_to(&mut FailingOut).unwrap_err();

            assert_eq!(err.to_string(), "diagnostics closed");
            assert_eq!(fx.read("ru/a.md"), translated(&fx.hash(), "Changed"));
        }

        #[test]
        fn rejected_result_restores_the_target_file() {
            if skip("rejected_result_restores_the_target_file") {
                return;
            }
            let fx =
                Fixture::new("grep -v '^# ' \"$source\" > \"$target\"\necho 'removed the heading'");

            let out = fx.run_failed();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     error: en/a.md:1: level 1 heading is missing in the target\n\
                     agent output:\nremoved the heading\n{}",
                    unchecked(FAILED)
                )
            );
            assert!(!fx.path("ru/a.md").exists());
            assert_eq!(
                fx.read("ru/a.md.rejected"),
                format!(
                    "---\nlang: ru-RU\nsource: ../en/a.md {}\n---\n\nHello, world.\n\n\
                     Second paragraph.\n",
                    fx.hash()
                )
            );
            let prompts = fx.prompts();
            assert_eq!(prompts.len(), 2);
            assert!(prompts[1].contains("## Findings"), "{}", prompts[1]);

            let before = format!("---\nsource: ../en/a.md {HASH}\n---\n# Old\n");
            write(&fx.path("ru/a.md"), &before);

            let out = fx.run_failed();

            assert!(
                out.starts_with(&format!(
                    "translate: en/a.md -> ru/a.md (full update; no baseline: the git \
                     repository does not contain blob {HASH})\n"
                )),
                "{out}"
            );
            assert_eq!(fx.read("ru/a.md"), before);
            assert!(fx.read("ru/a.md.rejected").starts_with(&format!(
                "---\nsource: ../en/a.md {}\nlang: ru-RU\n---\n",
                fx.hash()
            )));
        }

        #[test]
        fn repair_that_passes_writes_the_target_file() {
            if skip("repair_that_passes_writes_the_target_file") {
                return;
            }
            let fx = Fixture::new(&format!(
                "if grep -q '^## Findings' \"$prompt\"; then\n\
                 cp \"$target\" \"$dir/pending.md\"\n{TRANSLATE}\nelse\n\
                 grep -v '^# ' \"$source\" > \"$target\"\nfi"
            ));
            let pending = fx.tools.path().join("pending.md");
            write(&fx.path("ru/a.md.rejected"), "an old result\n");

            let out = fx.run();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n{}",
                    unchecked(TRANSLATED)
                )
            );
            let first = fx.hash();
            assert_eq!(fx.read("ru/a.md"), translated(&first, "Second"));
            assert!(!fx.path("ru/a.md.rejected").exists());
            assert!(fs::read_to_string(&pending)
                .unwrap()
                .contains(&format!("\nsource: ../en/a.md {PENDING_HASH}\n")));
            assert_eq!(fx.prompts().len(), 2);

            fx.change_source();
            let out = fx.run();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (update)\n{}",
                    unchecked(TRANSLATED)
                )
            );
            assert_eq!(fx.read("ru/a.md"), translated(&fx.hash(), "Changed"));
            assert!(fs::read_to_string(&pending)
                .unwrap()
                .contains(&format!("\nsource: ../en/a.md {first}\n")));
            let prompts = fx.prompts();
            assert_eq!(prompts.len(), 4);
            assert!(prompts[3].contains("## Findings"), "{}", prompts[3]);
        }

        #[test]
        fn agent_that_writes_a_second_file_fails_the_file() {
            if skip("agent_that_writes_a_second_file_fails_the_file") {
                return;
            }
            let fx = Fixture::new(&format!(
                "{TRANSLATE}\necho note > notes.md\necho 'wrote notes.md'"
            ));

            let out = fx.run_failed();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     error: ru/a.md: the agent changed files other than the target file:\n  \
                     notes.md\nagent output:\nwrote notes.md\n{}",
                    unchecked(FAILED)
                )
            );
            assert_eq!(fx.prompts().len(), 1);
            assert!(!fx.path("ru/a.md").exists());
            assert_eq!(
                fx.read("ru/a.md.rejected"),
                "# Привет\n\nПривет, world.\n\nSecond paragraph.\n"
            );
            assert!(fx.path("notes.md").exists());
        }

        #[test]
        fn glossary_error_after_an_agent_run_writes_the_agent_output() {
            if skip("glossary_error_after_an_agent_run_writes_the_agent_output") {
                return;
            }
            let fx = Fixture::new(&format!("{TRANSLATE}\necho translated"));
            write(
                &fx.path("en/index.md"),
                "---\nglossary: glossary.md\n---\n\n# Index\n\n:::include\n# [A](a.md)\n:::\n",
            );
            // The matcher of this translation is larger than the size limit
            // of a regular expression.
            write(
                &fx.path("en/glossary.md"),
                &format!("# Hello\n\n:ru-RU\n\n    {}\n", "я".repeat(300_000)),
            );

            let out = fx.run_failed();

            assert!(
                out.starts_with(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     error: ru/a.md: glossary: cannot build the matcher of a term: "
                ),
                "{out}"
            );
            assert!(
                out.ends_with(&format!(
                    "\nagent output:\ntranslated\n{}",
                    unchecked(FAILED)
                )),
                "{out}"
            );
            assert!(!fx.path("ru/a.md").exists());
            assert!(!fx.path("ru/a.md.rejected").exists());
        }

        #[test]
        fn update_can_change_an_unchanged_block_to_fix_a_glossary_error() {
            if skip("update_can_change_an_unchanged_block_to_fix_a_glossary_error") {
                return;
            }
            // The target before the run translates the do-not-translate term
            // `Mermaid CLI` in a paragraph that the update does not change.
            let fixed = "# Привет\n\nИспользуйте Mermaid CLI.\n\nНовый текст.\n";
            let fx = Fixture::new(&format!("printf '%s' '{fixed}' > \"$target\""));
            write(
                &fx.path("en/index.md"),
                "---\nglossary: glossary.md\n---\n\n# Index\n\n:::include\n# [A](a.md)\n:::\n",
            );
            write(
                &fx.path("en/glossary.md"),
                "# Mermaid CLI\n\n:*\n\n    Mermaid CLI\n",
            );
            write(
                &fx.path("en/a.md"),
                "# Hello\n\nUse the Mermaid CLI.\n\nOld text.\n",
            );
            write(
                &fx.path("ru/a.md"),
                &format!(
                    "---\nlang: ru-RU\nsource: ../en/a.md {}\n---\n\
                     # Привет\n\nИспользуйте CLI от Mermaid.\n\nСтарый текст.\n",
                    fx.hash()
                ),
            );
            commit(fx.repo.path());
            write(
                &fx.path("en/a.md"),
                "# Hello\n\nUse the Mermaid CLI.\n\nNew text.\n",
            );

            let (result, out) = fx.run_result();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (update)\n{}",
                    unchecked(TRANSLATED)
                )
            );
            result.unwrap();
            assert_eq!(
                fx.read("ru/a.md"),
                format!(
                    "---\nlang: ru-RU\nsource: ../en/a.md {}\n---\n{fixed}",
                    fx.hash()
                )
            );
            assert!(!fx.path("ru/a.md.rejected").exists());
        }

        #[test]
        fn second_run_with_no_change_skips_the_file() {
            if skip("second_run_with_no_change_skips_the_file") {
                return;
            }
            let fx = Fixture::new(TRANSLATE);
            fx.run();

            let out = fx.run();

            assert_eq!(
                out,
                unchecked("translated 0, skipped 1, failed 0, warnings 0, orphans 0")
            );
            assert_eq!(fx.prompts().len(), 1);
        }

        #[test]
        fn warning_line_in_the_agent_output_is_not_a_warning_of_docbake() {
            if skip("warning_line_in_the_agent_output_is_not_a_warning_of_docbake") {
                return;
            }
            let fx = Fixture::new("echo 'warning: x'\nexit 1");

            let out = fx.run_failed();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     error: ru/a.md: the agent failed: exit status: 1\n\
                     agent output:\nwarning: x\n{}",
                    unchecked(FAILED)
                )
            );
        }

        #[test]
        fn failed_blob_store_gives_a_warning_and_the_file_is_translated() {
            use std::os::unix::fs::PermissionsExt;

            if skip("failed_blob_store_gives_a_warning_and_the_file_is_translated") {
                return;
            }
            let fx = Fixture::new(TRANSLATE);
            let objects = fx.path(".git/objects");
            let mode = |mode| fs::set_permissions(&objects, fs::Permissions::from_mode(mode));
            mode(0o555).unwrap();
            let probe = objects.join("probe");
            if fs::write(&probe, "").is_ok() {
                // The process can write to all directories.
                fs::remove_file(&probe).unwrap();
                mode(0o755).unwrap();
                return;
            }

            let (result, out) = fx.run_result();

            mode(0o755).unwrap();
            result.unwrap();
            assert!(
                out.starts_with(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     warning: en/a.md: git hash-object failed for "
                ),
                "{out}"
            );
            assert!(
                out.ends_with(&unchecked(
                    "translated 1, skipped 0, failed 0, warnings 1, orphans 0"
                )),
                "{out}"
            );
            assert_eq!(fx.read("ru/a.md"), translated(&fx.hash(), "Second"));
        }

        /// Runs a first translation of `en/a.md`, changes the source file,
        /// and sets the agent script to `script`. Returns the target text
        /// after the first translation.
        fn update_with(fx: &Fixture, script: &str) -> String {
            fx.run();
            fx.change_source();
            fx.set_script(script);
            fx.read("ru/a.md")
        }

        /// Checks that `name` in the repository is a regular file.
        fn assert_regular_file(fx: &Fixture, name: &str) {
            let metadata = fs::symlink_metadata(fx.path(name)).unwrap();
            assert!(metadata.file_type().is_file(), "{name}");
        }

        #[test]
        fn symbolic_link_at_the_target_path_after_an_update_run_is_replaced() {
            if skip("symbolic_link_at_the_target_path_after_an_update_run_is_replaced") {
                return;
            }
            let fx = Fixture::new(TRANSLATE);
            let before = update_with(
                &fx,
                "rm -f \"$target\"\nln -s ../en/a.md \"$target\"\nexit 1",
            );
            let source = fx.read("en/a.md");

            let out = fx.run_failed();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (update)\n\
                     error: ru/a.md: the agent failed: exit status: 1\n\
                     error: ru/a.md: the target path is a symbolic link after the agent run\n{}",
                    unchecked(FAILED)
                )
            );
            assert_eq!(fx.read("en/a.md"), source);
            assert_regular_file(&fx, "ru/a.md");
            assert_eq!(fx.read("ru/a.md"), before);
            assert!(!fx.path("ru/a.md.rejected").exists());
        }

        #[test]
        fn hard_link_at_the_target_path_after_an_update_run_is_replaced() {
            if skip("hard_link_at_the_target_path_after_an_update_run_is_replaced") {
                return;
            }
            let fx = Fixture::new(TRANSLATE);
            let before = update_with(&fx, "rm -f \"$target\"\nln -f en/a.md \"$target\"\nexit 1");
            let source = fx.read("en/a.md");

            let out = fx.run_failed();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (update)\n\
                     error: ru/a.md: the agent failed: exit status: 1\n{}",
                    unchecked(FAILED)
                )
            );
            assert_eq!(fx.read("en/a.md"), source);
            assert_eq!(fx.read("ru/a.md"), before);
            assert_eq!(fx.read("ru/a.md.rejected"), source);
        }

        #[test]
        fn symbolic_link_at_the_target_path_after_a_create_run_is_deleted() {
            if skip("symbolic_link_at_the_target_path_after_a_create_run_is_deleted") {
                return;
            }
            let fx = Fixture::new("ln -s ../en/a.md \"$target\"");
            let source = fx.read("en/a.md");

            let out = fx.run_failed();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     error: ru/a.md: the target path is a symbolic link after the agent run\n{}",
                    unchecked(FAILED)
                )
            );
            assert_eq!(fx.read("en/a.md"), source);
            assert!(fs::symlink_metadata(fx.path("ru/a.md")).is_err());
            assert!(!fx.path("ru/a.md.rejected").exists());
        }

        #[test]
        fn hard_link_at_the_target_path_after_a_create_run_does_not_change_the_source() {
            if skip("hard_link_at_the_target_path_after_a_create_run_does_not_change_the_source") {
                return;
            }
            let fx = Fixture::new("ln -f en/a.md \"$target\"");
            let source = fx.read("en/a.md");

            fx.run();

            assert_eq!(fx.read("en/a.md"), source);
        }

        #[test]
        fn directory_at_the_target_path_after_an_agent_run_stops_the_run() {
            if skip("directory_at_the_target_path_after_an_agent_run_stops_the_run") {
                return;
            }
            let fx = Fixture::new("mkdir \"$target\"\necho 'made a directory'\nexit 2");

            let (err, out) = fx.run_with_error();

            assert_eq!(
                out,
                "translate: en/a.md -> ru/a.md (create)\n\
                 error: ru/a.md: the agent failed: exit status: 2\n\
                 error: ru/a.md: the target path is a directory after the agent run\n\
                 agent output:\nmade a directory\n"
            );
            assert_eq!(
                err.to_string(),
                format!(
                    "failed to restore {}",
                    fx.repo
                        .path()
                        .canonicalize()
                        .unwrap()
                        .join("ru")
                        .join("a.md")
                        .display()
                )
            );
        }

        #[test]
        fn symbolic_link_at_the_target_path_before_the_run_fails_the_file() {
            if skip("symbolic_link_at_the_target_path_before_the_run_fails_the_file") {
                return;
            }
            let fx = Fixture::new(TRANSLATE);
            let destination = fx.tools.path().join("elsewhere.md");
            let text = format!("---\nsource: ../en/a.md {HASH}\n---\n\n# Old\n");
            write(&destination, &text);
            fs::create_dir_all(fx.path("ru")).unwrap();
            std::os::unix::fs::symlink(&destination, fx.path("ru/a.md")).unwrap();

            let out = fx.run_failed();

            assert_eq!(
                out,
                format!(
                    "error: ru/a.md: the target path is a symbolic link; docbake writes only \
                     regular files\n{}",
                    unchecked(FAILED)
                )
            );
            assert_eq!(fs::read_link(fx.path("ru/a.md")).unwrap(), destination);
            assert_eq!(fs::read_to_string(&destination).unwrap(), text);
            assert!(fx.prompts().is_empty());
        }

        #[test]
        fn symbolic_link_at_the_rejected_path_is_replaced() {
            if skip("symbolic_link_at_the_rejected_path_is_replaced") {
                return;
            }
            let fx = Fixture::new(&format!(
                "ln -s ../en/a.md \"$target.rejected\"\n{TRANSLATE}"
            ));
            let source = fx.read("en/a.md");

            let out = fx.run_failed();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     error: ru/a.md: the agent changed files other than the target file:\n  \
                     ru/a.md.rejected\n{}",
                    unchecked(FAILED)
                )
            );
            assert_eq!(fx.read("en/a.md"), source);
            assert_regular_file(&fx, "ru/a.md.rejected");
            assert_eq!(
                fx.read("ru/a.md.rejected"),
                "# Привет\n\nПривет, world.\n\nSecond paragraph.\n"
            );
        }

        #[test]
        fn target_file_that_cannot_be_read_after_an_agent_run_fails_the_file() {
            use std::os::unix::fs::PermissionsExt;

            if skip("target_file_that_cannot_be_read_after_an_agent_run_fails_the_file") {
                return;
            }
            let fx = Fixture::new(&format!(
                "{TRANSLATE}\nchmod 000 \"$target\"\necho translated"
            ));
            let probe = fx.tools.path().join("probe");
            write(&probe, "");
            fs::set_permissions(&probe, fs::Permissions::from_mode(0o000)).unwrap();
            if fs::read(&probe).is_ok() {
                // The process can read all files.
                return;
            }

            let out = fx.run_failed();

            assert_eq!(
                out,
                format!(
                    "translate: en/a.md -> ru/a.md (create)\n\
                     error: ru/a.md: failed to read the target file after the agent run: \
                     Permission denied (os error 13)\n\
                     agent output:\ntranslated\n{}",
                    unchecked(FAILED)
                )
            );
            assert!(!fx.path("ru/a.md").exists());
            assert!(!fx.path("ru/a.md.rejected").exists());
        }
    }
}
