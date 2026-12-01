//! Document translation.

#[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
mod blob;
#[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
mod front_matter;
mod state;

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::graph::build::{parse_document_graph_with_options, split_front_matter, ParseOptions};
use crate::graph::DocumentGraph;
use crate::DebugDumper;

/// Arguments of the `translate` command.
pub(crate) struct Options<'a> {
    pub source_index: &'a Path,
    pub target_dir: &'a Path,
    pub lang: &'a str,
    pub base: Option<&'a Path>,
    pub file: &'a [PathBuf],
    pub force: bool,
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
    fs::create_dir_all(options.target_dir).with_context(|| {
        format!(
            "failed to create target dir {}",
            options.target_dir.display()
        )
    })?;
    let target_dir = options.target_dir.canonicalize().with_context(|| {
        format!(
            "failed to resolve target dir {}",
            options.target_dir.display()
        )
    })?;
    let walk = walk(&graph, &source, &target_dir)?;
    for file in state::select(&walk, options.file)? {
        let _translate = state::state(file)?.needs_translation(options.force);
    }
    let _orphans = state::orphans(&target_dir, &walk)?;
    bail!("not implemented")
}

/// Maps each source file of `graph` to a target path under `target_dir`.
///
/// `source` is the canonical path of the source index, and `target_dir` is a
/// canonical directory. Each source path occurs one time, at the position of
/// its first include. The target path is the path relative to the directory
/// of `source`, joined to `target_dir`. A file outside that directory has no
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

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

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

    pub(super) fn walk_of(source: &Path, base: &Path, target: &Path) -> Result<Walk> {
        let source = source.canonicalize().unwrap();
        let base = base.canonicalize().unwrap();
        fs::create_dir_all(target).unwrap();
        let target = target.canonicalize().unwrap();
        let graph = parse_document_graph_with_options(
            &base,
            &DebugDumper::new(false),
            &source,
            ParseOptions {
                transform_diagram_images: false,
            },
        )?;
        walk(&graph, &source, &target)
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
}
