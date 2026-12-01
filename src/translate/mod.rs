//! Document translation.

#[cfg_attr(not(test), expect(dead_code, reason = "callers are not connected yet"))]
mod blob;

use std::fs;
use std::path::Path;

use anyhow::{bail, Context, Result};

/// Arguments of the `translate` command.
pub(crate) struct Options<'a> {
    pub source_index: &'a Path,
    pub target_dir: &'a Path,
    pub lang: &'a str,
    pub base: Option<&'a Path>,
}

/// Runs the `translate` command.
///
/// Checks the source index, the base directory, and the language tag, then
/// creates the target directory. Then returns the error `not implemented`.
pub(crate) fn run(options: Options<'_>) -> Result<()> {
    crate::resolve_input_and_base(options.source_index, options.base)?;
    if !crate::lang::is_language_tag(options.lang) {
        bail!("--lang: invalid language tag '{}'", options.lang);
    }
    fs::create_dir_all(options.target_dir).with_context(|| {
        format!(
            "failed to create target dir {}",
            options.target_dir.display()
        )
    })?;
    bail!("not implemented")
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

        let err = run(Options {
            source_index: &source,
            target_dir: &target,
            lang: "ru_RU",
            base: None,
        })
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
}
