//! Translation state of target files, file selection, and the orphan scan.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::{blob, front_matter, SourceFile, Walk};

/// The state of the target file of one source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    /// The target file does not exist.
    Missing,
    /// The `source` key of the target file has a hash that is different from
    /// the blob ID of the source text.
    Stale,
    /// The `source` key of the target file has the blob ID of the source
    /// text.
    Current,
    /// The target file has no `source` key.
    Unmanaged,
}

impl State {
    /// Returns true when the file must be translated.
    ///
    /// A missing target and a stale target are always translated. A current
    /// target and an unmanaged target are translated only with `force`.
    pub(crate) fn needs_translation(self, force: bool) -> bool {
        match self {
            State::Missing | State::Stale => true,
            State::Current | State::Unmanaged => force,
        }
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            State::Missing => "missing",
            State::Stale => "stale",
            State::Current => "current",
            State::Unmanaged => "unmanaged",
        })
    }
}

/// Returns the state of the target file of `file`.
///
/// The function compares the hash in the `source` key of the target file
/// with the blob ID of `file.text`. It does not compare the path in the
/// `source` key. A target file that cannot be read, a front matter block
/// that is not valid, and a `source` value that is not valid are errors.
pub(crate) fn state(file: &SourceFile) -> Result<State> {
    let text = match fs::read_to_string(&file.target) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(State::Missing),
        Err(err) => {
            return Err(err).with_context(|| format!("failed to read {}", file.target.display()));
        }
    };
    let source = front_matter::split(&text)
        .and_then(|(mapping, _)| front_matter::source_field(&mapping))
        .with_context(|| {
            format!(
                "failed to read the front matter of {}",
                file.target.display()
            )
        })?;
    Ok(match source {
        None => State::Unmanaged,
        Some(source) if source.hash == blob::blob_id(file.text.as_bytes()) => State::Current,
        Some(_) => State::Stale,
    })
}

/// Returns the files of `walk` that `selection` selects, in include order.
///
/// An empty `selection` selects all files. Each path of `selection` must be
/// a source file of `walk` that has a target path. A path that occurs two
/// times selects the file one time.
pub(crate) fn select<'a>(walk: &'a Walk, selection: &[PathBuf]) -> Result<Vec<&'a SourceFile>> {
    if selection.is_empty() {
        return Ok(walk.files.iter().collect());
    }
    let mut selected = HashSet::new();
    for path in selection {
        let resolved = path
            .canonicalize()
            .with_context(|| format!("--file: failed to resolve {}", path.display()))?;
        if walk.no_target.contains(&resolved) {
            bail!(
                "--file: {} has no target path (it is outside the source directory)",
                path.display()
            );
        }
        if !walk.files.iter().any(|file| file.source == resolved) {
            bail!(
                "--file: {} is not a source file of the document",
                path.display()
            );
        }
        selected.insert(resolved);
    }
    Ok(walk
        .files
        .iter()
        .filter(|file| selected.contains(&file.source))
        .collect())
}

/// Returns the orphans in `target_dir`, sorted by path.
///
/// An orphan is a Markdown file with a `source` key in its front matter that
/// is not a target file or a source file of `walk`. The scan goes into each
/// directory of `target_dir`, hidden directories included. The scan does not
/// follow symbolic links, and a symbolic link is not an orphan. A Markdown
/// file that cannot be read, or that has a front matter block that is not
/// valid, is not an orphan. A directory that cannot be read is an error.
///
/// Each path in the result is `target_dir` joined with the names that the
/// scan found.
pub(crate) fn orphans(target_dir: &Path, walk: &Walk) -> Result<Vec<PathBuf>> {
    let mut known: HashSet<PathBuf> = walk.no_target.iter().cloned().collect();
    for file in &walk.files {
        known.insert(file.source.clone());
        match file.target.canonicalize() {
            Ok(real) => {
                known.insert(real);
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(err).with_context(|| {
                    format!("failed to resolve target path {}", file.target.display())
                });
            }
        }
    }
    let mut orphans = Vec::new();
    let mut dirs = vec![target_dir.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let context = || format!("failed to read directory {}", dir.display());
        for entry in fs::read_dir(&dir).with_context(context)? {
            let entry = entry.with_context(context)?;
            let file_type = entry.file_type().with_context(context)?;
            let path = entry.path();
            if file_type.is_dir() {
                dirs.push(path);
            } else if file_type.is_file() && is_markdown(&path) && is_orphan(&path, &known) {
                orphans.push(path);
            }
        }
    }
    orphans.sort();
    Ok(orphans)
}

/// Returns true when `path` has the extension `md` in any letter case.
pub(super) fn is_markdown(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

/// Returns true when the file `path` has a `source` key in its front matter
/// and its resolved path is not in `known`.
///
/// A file that cannot be read or resolved, and a file with a front matter
/// block that is not valid, give false.
fn is_orphan(path: &Path, known: &HashSet<PathBuf>) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let Ok((mapping, _)) = front_matter::split(&text) else {
        return false;
    };
    if !mapping.contains_key("source") {
        return false;
    }
    path.canonicalize().is_ok_and(|real| !known.contains(&real))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{walk_of, write};
    use super::*;

    const HASH: &str = "9d5a4e0f1c2b3a4d5e6f708192a3b4c5d6e7f809";

    /// Returns the text of a file with the key `source` and the value
    /// `value` in its front matter.
    fn with_source(value: &str) -> String {
        format!("---\nsource: {value}\n---\n\n# Text\n")
    }

    /// Returns a source file with the text `text` and the target path
    /// `ru/index.md` in `dir`.
    fn source_file(dir: &Path, text: &str) -> SourceFile {
        SourceFile {
            source: dir.join("en").join("index.md"),
            target: dir.join("ru").join("index.md"),
            text: text.to_string(),
        }
    }

    #[test]
    fn no_target_file_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let file = source_file(dir.path(), "# Index\n");

        assert_eq!(state(&file).unwrap(), State::Missing);
    }

    #[test]
    fn target_with_a_different_hash_is_stale() {
        let dir = tempfile::tempdir().unwrap();
        let file = source_file(dir.path(), "# Index\n");
        write(
            &file.target,
            &with_source(&format!("../en/index.md {HASH}")),
        );

        assert_eq!(state(&file).unwrap(), State::Stale);
    }

    #[test]
    fn target_with_the_hash_of_the_source_text_is_current() {
        let dir = tempfile::tempdir().unwrap();
        let mut file = source_file(dir.path(), "# Index\n");
        let hash = blob::blob_id(b"# Index\n");
        write(
            &file.target,
            &with_source(&format!("other/place.md {hash}")),
        );

        assert_eq!(state(&file).unwrap(), State::Current);

        file.text = "# index\n".to_string();
        assert_eq!(state(&file).unwrap(), State::Stale);
    }

    #[test]
    fn target_without_a_source_key_is_unmanaged() {
        let dir = tempfile::tempdir().unwrap();
        let file = source_file(dir.path(), "# Index\n");

        for text in [
            "---\ntitle: Index\nlang: ru-RU\n---\n\n# Index\n",
            "---\n---\n# Index\n",
            "---\n---\n",
            "# Index\n",
            "",
        ] {
            write(&file.target, text);

            assert_eq!(state(&file).unwrap(), State::Unmanaged, "{text:?}");
        }
    }

    #[test]
    fn malformed_source_value_is_an_error_that_names_the_target() {
        let dir = tempfile::tempdir().unwrap();
        let file = source_file(dir.path(), "# Index\n");

        for value in ["../en/index.md", "42", "../en/index.md 9d5a4e0"] {
            write(&file.target, &with_source(value));

            let err = state(&file).unwrap_err();

            assert_eq!(
                err.to_string(),
                format!(
                    "failed to read the front matter of {}",
                    file.target.display()
                ),
                "{value}"
            );
            assert!(format!("{err:#}").contains("invalid source"), "{err:#}");
        }
    }

    #[test]
    fn invalid_front_matter_is_an_error_that_names_the_target() {
        let dir = tempfile::tempdir().unwrap();
        let file = source_file(dir.path(), "# Index\n");
        write(&file.target, "---\ntitle: [Index\n---\n# Index\n");

        let err = state(&file).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!(
                "failed to read the front matter of {}",
                file.target.display()
            )
        );
        assert!(
            format!("{err:#}").contains("invalid YAML front matter"),
            "{err:#}"
        );
    }

    #[test]
    fn target_that_is_a_directory_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let file = source_file(dir.path(), "# Index\n");
        fs::create_dir_all(&file.target).unwrap();

        let err = state(&file).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!("failed to read {}", file.target.display())
        );
    }

    #[test]
    fn target_that_is_not_utf8_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let file = source_file(dir.path(), "# Index\n");
        fs::create_dir_all(file.target.parent().unwrap()).unwrap();
        fs::write(&file.target, b"\xff\xfe").unwrap();

        let err = state(&file).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!("failed to read {}", file.target.display())
        );
    }

    #[cfg(unix)]
    #[test]
    fn target_that_is_a_link_to_no_file_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let file = source_file(dir.path(), "# Index\n");
        fs::create_dir_all(file.target.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink("no-such-file.md", &file.target).unwrap();

        assert_eq!(state(&file).unwrap(), State::Missing);
    }

    #[test]
    fn force_selects_current_and_unmanaged_files() {
        assert!(State::Missing.needs_translation(false));
        assert!(State::Missing.needs_translation(true));
        assert!(State::Stale.needs_translation(false));
        assert!(State::Stale.needs_translation(true));
        assert!(!State::Current.needs_translation(false));
        assert!(State::Current.needs_translation(true));
        assert!(!State::Unmanaged.needs_translation(false));
        assert!(State::Unmanaged.needs_translation(true));
    }

    /// Makes a document in `root` and returns its walk.
    ///
    /// The source index `en/index.md` includes `en/a.md`, `en/b.md`, and
    /// `shared/legal.md`. The file `shared/legal.md` has no target path. The
    /// document does not include the file `en/extra.md`.
    fn document(root: &Path) -> Walk {
        let en = root.join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [A](a.md)\n# [B](b.md)\n# [Legal](../shared/legal.md)\n:::\n",
        );
        write(&en.join("a.md"), "# A\n");
        write(&en.join("b.md"), "# B\n");
        write(&en.join("extra.md"), "# Extra\n");
        write(&root.join("shared").join("legal.md"), "# Legal\n");
        walk_of(&en.join("index.md"), root, &root.join("ru")).unwrap()
    }

    fn selected(walk: &Walk, selection: &[PathBuf]) -> Vec<PathBuf> {
        select(walk, selection)
            .unwrap()
            .iter()
            .map(|file| file.source.clone())
            .collect()
    }

    #[test]
    fn empty_selection_gives_all_files_in_include_order() {
        let dir = tempfile::tempdir().unwrap();
        let walk = document(dir.path());

        let en = dir.path().join("en").canonicalize().unwrap();
        assert_eq!(
            selected(&walk, &[]),
            [en.join("index.md"), en.join("a.md"), en.join("b.md")]
        );
    }

    #[test]
    fn one_path_selects_one_file() {
        let dir = tempfile::tempdir().unwrap();
        let walk = document(dir.path());
        let en = dir.path().join("en");

        let got = selected(&walk, &[en.join("..").join("en").join("a.md")]);

        assert_eq!(got, [en.canonicalize().unwrap().join("a.md")]);
    }

    #[test]
    fn selection_in_reverse_order_gives_include_order() {
        let dir = tempfile::tempdir().unwrap();
        let walk = document(dir.path());
        let en = dir.path().join("en");

        let got = selected(&walk, &[en.join("b.md"), en.join("index.md")]);

        let en = en.canonicalize().unwrap();
        assert_eq!(got, [en.join("index.md"), en.join("b.md")]);
    }

    #[test]
    fn repeated_path_selects_the_file_one_time() {
        let dir = tempfile::tempdir().unwrap();
        let walk = document(dir.path());
        let en = dir.path().join("en");

        let got = selected(
            &walk,
            &[en.join("a.md"), en.join("..").join("en").join("a.md")],
        );

        assert_eq!(got, [en.canonicalize().unwrap().join("a.md")]);
    }

    #[test]
    fn selected_file_outside_the_document_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let walk = document(dir.path());
        let extra = dir.path().join("en").join("extra.md");

        let err = select(&walk, std::slice::from_ref(&extra)).err().unwrap();

        assert_eq!(
            err.to_string(),
            format!(
                "--file: {} is not a source file of the document",
                extra.display()
            )
        );
    }

    #[test]
    fn selected_file_with_no_target_path_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let walk = document(dir.path());
        let legal = dir.path().join("shared").join("legal.md");

        let err = select(&walk, std::slice::from_ref(&legal)).err().unwrap();

        assert_eq!(
            err.to_string(),
            format!(
                "--file: {} has no target path (it is outside the source directory)",
                legal.display()
            )
        );
    }

    #[test]
    fn selected_path_that_does_not_exist_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let walk = document(dir.path());
        let missing = dir.path().join("en").join("missing.md");

        let err = select(&walk, std::slice::from_ref(&missing)).err().unwrap();

        assert_eq!(
            err.to_string(),
            format!("--file: failed to resolve {}", missing.display())
        );
        let cause = err.root_cause().downcast_ref::<io::Error>().unwrap();
        assert_eq!(cause.kind(), io::ErrorKind::NotFound);
    }

    /// Returns the orphans in `target` for the document `en/index.md` in
    /// `root`.
    fn scan(root: &Path, target: &Path) -> Result<Vec<PathBuf>> {
        let walk = walk_of(&root.join("en").join("index.md"), root, target)?;
        orphans(&target.canonicalize().unwrap(), &walk)
    }

    /// Makes the source index `en/index.md` in `root`, with an include of
    /// `en/a.md`. Returns the target directory `ru`, which the function
    /// creates.
    fn target_of_small_document(root: &Path) -> PathBuf {
        let en = root.join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [A](a.md)\n:::\n",
        );
        write(&en.join("a.md"), "# A\n");
        let target = root.join("ru");
        fs::create_dir_all(&target).unwrap();
        target.canonicalize().unwrap()
    }

    fn managed() -> String {
        with_source(&format!("../en/removed.md {HASH}"))
    }

    #[test]
    fn managed_file_with_no_source_file_is_an_orphan() {
        let dir = tempfile::tempdir().unwrap();
        let target = target_of_small_document(dir.path());
        write(&target.join("removed.md"), &managed());

        let got = scan(dir.path(), &target).unwrap();

        assert_eq!(got, [target.join("removed.md")]);
    }

    #[test]
    fn target_of_a_source_file_is_not_an_orphan() {
        let dir = tempfile::tempdir().unwrap();
        let target = target_of_small_document(dir.path());
        write(&target.join("index.md"), &managed());
        write(&target.join("a.md"), &managed());

        let got = scan(dir.path(), &target).unwrap();

        assert!(got.is_empty(), "{got:?}");
    }

    #[test]
    fn file_without_a_source_key_is_not_an_orphan() {
        let dir = tempfile::tempdir().unwrap();
        let target = target_of_small_document(dir.path());
        write(
            &target.join("notes.md"),
            "---\ntitle: Notes\n---\n# Notes\n",
        );
        write(&target.join("plain.md"), "# Plain\n");

        let got = scan(dir.path(), &target).unwrap();

        assert!(got.is_empty(), "{got:?}");
    }

    #[test]
    fn only_files_with_the_md_extension_are_examined() {
        let dir = tempfile::tempdir().unwrap();
        let target = target_of_small_document(dir.path());
        write(&target.join("notes.txt"), &managed());
        write(&target.join("x.md.rejected"), &managed());
        write(&target.join("md"), &managed());
        write(&target.join("UPPER.MD"), &managed());

        let got = scan(dir.path(), &target).unwrap();

        assert_eq!(got, [target.join("UPPER.MD")]);
    }

    #[test]
    fn orphans_in_nested_and_hidden_directories_are_found() {
        let dir = tempfile::tempdir().unwrap();
        let target = target_of_small_document(dir.path());
        let nested = target.join("guide").join("old").join("removed.md");
        let hidden = target.join(".drafts").join("removed.md");
        write(&nested, &managed());
        write(&hidden, &managed());

        let got = scan(dir.path(), &target).unwrap();

        assert_eq!(got, [hidden, nested]);
    }

    #[test]
    fn orphans_are_sorted_by_path() {
        let dir = tempfile::tempdir().unwrap();
        let target = target_of_small_document(dir.path());
        for path in [
            target.join("m.md"),
            target.join("c").join("a.md"),
            target.join("z.md"),
            target.join("a").join("z.md"),
            target.join("b.md"),
            target.join("a").join("b").join("c.md"),
        ] {
            write(&path, &managed());
        }

        let got = scan(dir.path(), &target).unwrap();

        assert_eq!(
            got,
            [
                target.join("a").join("b").join("c.md"),
                target.join("a").join("z.md"),
                target.join("b.md"),
                target.join("c").join("a.md"),
                target.join("m.md"),
                target.join("z.md"),
            ]
        );
    }

    #[test]
    fn file_with_a_source_value_that_is_not_valid_is_an_orphan() {
        let dir = tempfile::tempdir().unwrap();
        let target = target_of_small_document(dir.path());
        write(&target.join("number.md"), &with_source("42"));
        write(&target.join("path.md"), &with_source("../en/removed.md"));

        let got = scan(dir.path(), &target).unwrap();

        assert_eq!(got, [target.join("number.md"), target.join("path.md")]);
    }

    #[test]
    fn files_that_cannot_be_parsed_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let target = target_of_small_document(dir.path());
        fs::write(target.join("binary.md"), b"---\nsource: \xff\xfe\n---\n").unwrap();
        write(
            &target.join("broken.md"),
            "---\nsource: [../en/removed.md\n---\n# Broken\n",
        );
        write(&target.join("removed.md"), &managed());

        let got = scan(dir.path(), &target).unwrap();

        assert_eq!(got, [target.join("removed.md")]);
    }

    #[test]
    fn source_files_in_the_target_dir_are_not_orphans() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("doc").join("en");
        write(
            &en.join("index.md"),
            &format!(
                "---\nsource: ../de/index.md {HASH}\n---\n\n# Index\n\n\
                 :::include\n# [Legal](../shared/legal.md)\n:::\n"
            ),
        );
        write(
            &dir.path().join("doc").join("shared").join("legal.md"),
            &managed(),
        );
        let target = dir.path().join("doc");

        let walk = walk_of(&en.join("index.md"), dir.path(), &target).unwrap();
        let got = orphans(&target.canonicalize().unwrap(), &walk).unwrap();

        assert_eq!(walk.files.len(), 1);
        assert_eq!(walk.no_target.len(), 1);
        assert!(got.is_empty(), "{got:?}");
    }

    #[cfg(unix)]
    #[test]
    fn symbolic_links_are_not_scanned() {
        let dir = tempfile::tempdir().unwrap();
        let target = target_of_small_document(dir.path());
        let outside = dir.path().join("archive");
        write(&outside.join("removed.md"), &managed());
        std::os::unix::fs::symlink(&outside, target.join("archive")).unwrap();
        std::os::unix::fs::symlink(outside.join("removed.md"), target.join("alias.md")).unwrap();

        let got = scan(dir.path(), &target).unwrap();

        assert!(got.is_empty(), "{got:?}");
    }

    #[cfg(unix)]
    #[test]
    fn target_through_a_linked_directory_is_not_an_orphan() {
        let dir = tempfile::tempdir().unwrap();
        let en = dir.path().join("en");
        write(
            &en.join("index.md"),
            "# Index\n\n:::include\n# [Tables](markdown/tables.md)\n:::\n",
        );
        write(&en.join("markdown").join("tables.md"), "# Tables\n");
        let target = dir.path().join("ru");
        write(&target.join("md-real").join("tables.md"), &managed());
        std::os::unix::fs::symlink("md-real", target.join("markdown")).unwrap();

        let got = scan(dir.path(), &target).unwrap();

        assert!(got.is_empty(), "{got:?}");
    }

    #[cfg(unix)]
    #[test]
    fn orphan_path_starts_with_the_target_dir_as_given() {
        let dir = tempfile::tempdir().unwrap();
        let target = target_of_small_document(dir.path());
        write(&target.join("a.md"), &managed());
        write(&target.join("removed.md"), &managed());
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let walk = walk_of(&dir.path().join("en").join("index.md"), dir.path(), &link).unwrap();
        let got = orphans(&link, &walk).unwrap();

        assert_eq!(got, [link.join("removed.md")]);
    }

    #[cfg(unix)]
    #[test]
    fn directory_that_cannot_be_read_is_an_error() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let target = target_of_small_document(dir.path());
        write(&target.join("removed.md"), &managed());
        let locked = target.join("locked");
        fs::create_dir(&locked).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(&locked).is_ok() {
            // The process has access to all directories.
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
            return;
        }

        let result = scan(dir.path(), &target);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

        assert_eq!(
            result.unwrap_err().to_string(),
            format!("failed to read directory {}", locked.display())
        );
    }
}
