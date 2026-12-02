//! Document translation.

#[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
mod agent;
#[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
mod api;
#[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
mod blob;
#[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
mod config;
#[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
mod front_matter;
#[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
mod glossary;
mod state;
#[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
mod task;
#[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
mod verify;

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::graph::build::{parse_document_graph_with_options, split_front_matter, ParseOptions};
use crate::graph::DocumentGraph;
use crate::DebugDumper;

use state::State;

/// Arguments of the `translate` command.
pub(crate) struct Options<'a> {
    pub source_index: &'a Path,
    pub target_dir: &'a Path,
    pub lang: &'a str,
    pub base: Option<&'a Path>,
    pub file: &'a [PathBuf],
    pub force: bool,
    pub check: bool,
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
    #[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
    pub(crate) fn front_matter(&self) -> Option<String> {
        split_front_matter(&self.text).0
    }
}

/// Runs the `translate` command.
///
/// Checks the source index, the base directory, and the language tag. Reads
/// the include graph of the source index, creates the target directory, and
/// computes the target path of each source file. Selects the source files
/// that `--file` names, or all source files when there is no `--file`
/// option. Computes the state of the target file of each selected file, and
/// applies `--force` to find the files that need translation. Scans the
/// target directory for orphans. Then returns the error `not implemented`.
///
/// With `--check`, the function does not create the target directory. After
/// the file selection, it calls `check`, prints the check report to stdout,
/// and returns. The result is an error when the count that `check` returns
/// is more than zero. If the target directory does not exist, the function
/// gives no target directory to `check`.
pub(crate) fn run(logger: &DebugDumper, options: Options<'_>) -> Result<()> {
    let (source, base_dir) = crate::resolve_input_and_base(options.source_index, options.base)?;
    if !crate::lang::is_language_tag(options.lang) {
        bail!("--lang: invalid language tag '{}'", options.lang);
    }
    let graph = parse_document_graph_with_options(
        &base_dir,
        logger,
        &source,
        ParseOptions {
            transform_diagram_images: false,
        },
    )?;
    if !options.check {
        fs::create_dir_all(options.target_dir).with_context(|| {
            format!(
                "failed to create target dir {}",
                options.target_dir.display()
            )
        })?;
    }
    let mut exists = true;
    let target_dir = match options.target_dir.canonicalize() {
        Err(err) if options.check && err.kind() == io::ErrorKind::NotFound => {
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
    for file in selected {
        let _translate = state::state(file)?.needs_translation(options.force);
    }
    let _orphans = state::orphans(&target_dir, &walk)?;
    bail!("not implemented")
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
    fn invalid_lang_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("en").join("index.md");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "# Title\n").unwrap();
        let target = dir.path().join("ru");

        let err = run(
            &DebugDumper::new(false),
            Options {
                source_index: &source,
                target_dir: &target,
                lang: "ru_RU",
                base: None,
                file: &[],
                force: false,
                check: false,
            },
        )
        .unwrap_err();

        assert_eq!(err.to_string(), "--lang: invalid language tag 'ru_RU'");
        assert!(!target.exists());
    }

    #[test]
    fn valid_arguments_create_the_target_dir() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("en").join("index.md");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "# Title\n").unwrap();
        let target = dir.path().join("out").join("ru");

        let cli = crate::cli::Cli::try_parse_from([
            OsStr::new("docbake"),
            OsStr::new("--no-cache"),
            OsStr::new("translate"),
            OsStr::new("--lang"),
            OsStr::new("ru-RU"),
            source.as_os_str(),
            target.as_os_str(),
        ])
        .unwrap();
        let err = crate::run(cli).unwrap_err();

        assert!(target.is_dir());
        assert_eq!(err.to_string(), "not implemented");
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
                file: &[],
                force: false,
                check: false,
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
}
