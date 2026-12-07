#[cfg(test)]
mod check;
#[cfg(test)]
mod corpus;
mod diff;
mod discovery;
mod edit;
mod engine;
mod fingerprint;
#[cfg(test)]
mod generate;
mod renderer;
mod rules;

use std::fmt::Display;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::Path;

use anyhow::{bail, Context, Result};

pub(crate) use self::edit::Formatted;

/// Formats `input` with the rules of the engine. Gives the formatted text and
/// the blocks that are not formatted. Writes the warnings of the caption
/// transform for `input` to stderr.
pub(crate) fn format_markdown(input: &str) -> Result<Formatted> {
    edit::format_source(input)
}

/// Returns the warning line for a block at line `line` of `file` that the
/// formatter does not format.
pub(crate) fn not_formatted_warning(file: impl Display, line: usize, reason: &str) -> String {
    format!("warning: {file}:{line}: the block is not formatted: {reason}")
}

pub(crate) fn format_prepared_markdown(
    prepared: &crate::graph::PreparedDocument,
    profile: &crate::conditional::RenderProfile,
) -> Result<Formatted> {
    engine::format_prepared_markdown(prepared, profile)
}

pub(crate) fn fmt_command(path: &Path, check: bool) -> Result<()> {
    fmt_files(path, check, &mut io::stderr())
}

/// Formats the Markdown files of `path`, or shows the diff of each file that
/// needs a format when `check` is true. Writes a warning for each block that
/// is not formatted, and the messages, to `err`. The line of a warning is a
/// line of the file after the command.
fn fmt_files(path: &Path, check: bool, err: &mut dyn Write) -> Result<()> {
    let files = discovery::discover_markdown_files(path)?;
    if files.is_empty() {
        writeln!(err, "fmt: no markdown files found in {}", path.display())?;
        return Ok(());
    }

    let mut changed = 0usize;
    let ansi_inline = check && std::io::stdout().is_terminal();

    for file in files {
        let original = fs::read_to_string(&file)
            .with_context(|| format!("failed to read {}", file.display()))?;
        let formatted = format_markdown(&original)
            .with_context(|| format!("failed to format {}", file.display()))?;
        for block in &formatted.not_formatted {
            let line = if check {
                block.line
            } else {
                formatted.output_line(block.line)
            };
            writeln!(
                err,
                "{}",
                not_formatted_warning(file.display(), line, &block.reason)
            )?;
        }
        let formatted = formatted.text;
        if original == formatted {
            continue;
        }

        changed += 1;
        if check {
            print!(
                "{}",
                diff::unified_file_diff(&file, &original, &formatted, ansi_inline)
            );
        } else {
            fs::write(&file, formatted)
                .with_context(|| format!("failed to write {}", file.display()))?;
            writeln!(err, "formatted {}", file.display())?;
        }
    }

    if check {
        if changed == 0 {
            writeln!(err, "fmt --check: all files are properly formatted")?;
            return Ok(());
        }
        bail!("fmt --check failed: {changed} file(s) need formatting");
    }

    writeln!(err, "fmt: {changed} file(s) formatted")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use anyhow::Result;

    #[test]
    fn check_mode_fails_when_reformatting_is_needed() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("doc.md");
        fs::write(
            &file,
            "This is a very long paragraph that should be wrapped by the formatter because it exceeds the configured width and needs normalization.\n",
        )?;

        let result = super::fmt_command(&file, true);
        assert!(result.is_err());
        Ok(())
    }

    #[test]
    fn directory_mode_formats_markdown_files_recursively() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let nested = dir.path().join("a").join("b");
        fs::create_dir_all(&nested)?;
        let md = nested.join("note.md");
        let txt = nested.join("note.txt");

        fs::write(&md, "A short line with trailing spaces.   \n")?;
        fs::write(&txt, "keep me")?;

        super::fmt_command(dir.path(), false)?;

        let md_after = fs::read_to_string(&md)?;
        let txt_after = fs::read_to_string(&txt)?;
        assert!(md_after.ends_with("\n"));
        assert_eq!(txt_after, "keep me");
        Ok(())
    }

    /// A list item with a tab after its second marker and a text that the
    /// reflow rule wraps. The rule does not format it.
    fn item_with_tab() -> String {
        format!("- -\t{}\n", ["word"; 20].join(" "))
    }

    const TAB_WARNING: &str =
        "the block is not formatted: the rule does not copy a tab in this container prefix";

    #[test]
    fn check_mode_warns_for_a_block_that_is_not_formatted() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("doc.md");
        fs::write(&file, item_with_tab())?;

        let mut err = Vec::new();
        super::fmt_files(&file, true, &mut err)?;
        assert_eq!(
            String::from_utf8(err)?,
            format!(
                "warning: {}:1: {TAB_WARNING}\nfmt --check: all files are properly formatted\n",
                file.display()
            )
        );
        Ok(())
    }

    #[test]
    fn write_mode_gives_the_same_warning() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("doc.md");
        fs::write(&file, item_with_tab())?;

        let mut err = Vec::new();
        super::fmt_files(&file, false, &mut err)?;
        assert_eq!(
            String::from_utf8(err)?,
            format!(
                "warning: {}:1: {TAB_WARNING}\nfmt: 0 file(s) formatted\n",
                file.display()
            )
        );
        assert_eq!(fs::read_to_string(&file)?, item_with_tab());
        Ok(())
    }

    /// The paragraph before the block gets two more lines, so the warning of
    /// the write mode names the line of the block in the written file.
    #[test]
    fn warning_names_the_line_of_the_file_after_the_command() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("doc.md");
        let input = format!("{}\n\n{}", ["Alpha"; 41].join(" "), item_with_tab());
        fs::write(&file, &input)?;

        let mut err = Vec::new();
        assert!(super::fmt_files(&file, true, &mut err).is_err());
        let err = String::from_utf8(err)?;
        assert_eq!(
            err.lines().next(),
            Some(format!("warning: {}:3: {TAB_WARNING}", file.display()).as_str())
        );

        let mut err = Vec::new();
        super::fmt_files(&file, false, &mut err)?;
        let err = String::from_utf8(err)?;
        assert_eq!(
            err.lines().next(),
            Some(format!("warning: {}:6: {TAB_WARNING}", file.display()).as_str())
        );
        let output = fs::read_to_string(&file)?;
        assert_eq!(output.lines().nth(5), item_with_tab().lines().next());
        Ok(())
    }
}
