use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Context, Result};
use notify::RecursiveMode;
use notify_debouncer_mini::{new_debouncer, DebouncedEventBatch};

use crate::cache::Cache;
use crate::cli::{BrokenLinkMode, OutputFormat};
use crate::debug::DebugDumper;
use crate::theme::Theme;

#[allow(clippy::too_many_arguments)]
pub(crate) fn watch_command(
    logger: &DebugDumper,
    cache: &Cache,
    theme: &Theme,
    format: OutputFormat,
    input: &Path,
    output: &Path,
    base: Option<&Path>,
    broken_links: BrokenLinkMode,
    meta_drops: &[String],
    meta_overrides: &[(String, String)],
    meta_file: Option<&Path>,
) -> Result<()> {
    // Resolve base_dir once up front so we know what to watch.
    let (_source, base_dir) = crate::resolve_input_and_base(input, base)?;

    // Initial build. A diagram that does not render prints a warning and
    // does not stop the watch.
    crate::build_output(
        logger,
        cache,
        theme,
        crate::BuildCommandOptions {
            format,
            input,
            output,
            base,
            broken_links,
            meta_drops,
            meta_overrides,
            meta_file,
            language: None,
        },
    )?;

    // Clone everything the watcher callback needs.
    let logger_w = logger.clone();
    let cache_w = cache.clone();
    let theme_w = theme.clone();
    let input_w = input.to_path_buf();
    let output_w = output.to_path_buf();
    let base_w = base.map(Path::to_path_buf);
    let meta_drops_w: Vec<String> = meta_drops.to_vec();
    let meta_w: Vec<(String, String)> = meta_overrides.to_vec();
    let meta_file_w = meta_file.map(Path::to_path_buf);
    let output_paths = output_paths(input, output, format, &base_dir)?;
    let rebuild_lock = Mutex::new(());

    let _debouncer = {
        let mut debouncer = new_debouncer(Duration::from_millis(200), move |result| match result {
            Ok(batch) => {
                if let DebouncedEventBatch::Events(events) = &batch {
                    if events
                        .iter()
                        .all(|event| is_output_path(&event.path, &output_paths))
                    {
                        return;
                    }
                }
                let _guard = rebuild_lock.lock().unwrap();
                eprintln!("File change detected, rebuilding\u{2026}");
                match crate::build_command(
                    &logger_w,
                    &cache_w,
                    &theme_w,
                    crate::BuildCommandOptions {
                        format,
                        input: &input_w,
                        output: &output_w,
                        base: base_w.as_deref(),
                        broken_links,
                        meta_drops: &meta_drops_w,
                        meta_overrides: &meta_w,
                        meta_file: meta_file_w.as_deref(),
                        language: None,
                    },
                ) {
                    Ok(()) => {
                        eprintln!("Rebuild complete.");
                    }
                    Err(e) => {
                        eprintln!("Rebuild failed: {e:#}");
                    }
                }
            }
            Err(e) => {
                eprintln!("File watcher error: {e}");
            }
        })
        .context("failed to create file watcher")?;

        debouncer
            .watcher()
            .watch(base_dir.as_ref(), RecursiveMode::Recursive)
            .with_context(|| format!("failed to watch {}", base_dir.display()))?;

        if let Some(theme_dir) = theme.watch_directory() {
            debouncer
                .watcher()
                .watch(theme_dir, RecursiveMode::Recursive)
                .with_context(|| {
                    format!("failed to watch theme directory {}", theme_dir.display())
                })?;
        }

        debouncer // keep alive; dropped on function exit
    };

    eprintln!("Watching for changes. Press Ctrl+C to stop.");

    // Block the main thread until the process is terminated (Ctrl+C).
    // The file watcher runs on its own thread; the debouncer must stay
    // in scope to remain active.
    loop {
        std::thread::sleep(Duration::from_secs(86400));
    }
}

/// Return the paths that the build writes. All formats write the output
/// file. page also writes the `static` and `assets` directories next to it.
/// site and typst write the full output directory. When that directory
/// contains the base directory, only its `static` and `assets` directories
/// are output paths.
fn output_paths(
    input: &Path,
    output: &Path,
    format: OutputFormat,
    base_dir: &Path,
) -> Result<Vec<PathBuf>> {
    let (output_file, output_dir) = crate::resolve_output(output, input, format)?;
    let output_file = normalize(&output_file);
    let output_dir = normalize(&output_dir);
    let asset_dirs = [
        output_dir.join(crate::graph::ASSET_DIR),
        output_dir.join("assets"),
    ];
    let mut paths = vec![output_file];
    match format {
        OutputFormat::Html => paths.extend(asset_dirs),
        OutputFormat::HtmlMulti | OutputFormat::Typst => {
            if base_dir.starts_with(&output_dir) {
                paths.extend(asset_dirs);
            } else {
                paths.push(output_dir);
            }
        }
        OutputFormat::Pdf | OutputFormat::Markdown | OutputFormat::Docx => {}
    }
    Ok(paths)
}

/// Return true when `path` is one of `output_paths` or is inside one of them.
fn is_output_path(path: &Path, output_paths: &[PathBuf]) -> bool {
    let path = normalize(path);
    output_paths.iter().any(|output| path.starts_with(output))
}

/// Make `path` absolute and resolve symbolic links, so that it compares
/// equal to the paths that the file watcher reports. A path that does not
/// exist keeps its file name below the resolved parent directory. An empty
/// path is the current directory.
fn normalize(path: &Path) -> PathBuf {
    if path.as_os_str().is_empty() {
        return normalize(Path::new("."));
    }
    if let Ok(path) = path.canonicalize() {
        return path;
    }
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => normalize(parent).join(name),
        _ => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_below_base_dir_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let input = base.join("doc.md");
        std::fs::write(&input, "# Doc\n").unwrap();
        std::fs::create_dir(base.join("out")).unwrap();
        std::fs::write(base.join("out/doc.html"), "").unwrap();

        let paths = output_paths(
            &input,
            &dir.path().join("out/doc.html"),
            OutputFormat::Html,
            &base,
        )
        .unwrap();

        assert!(is_output_path(&base.join("out/doc.html"), &paths));
        assert!(is_output_path(&base.join("out/static/style.css"), &paths));
        assert!(!is_output_path(&input, &paths));
    }

    #[test]
    fn output_next_to_input_ignores_output_file_and_assets() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let input = base.join("doc.md");
        std::fs::write(&input, "# Doc\n").unwrap();

        let paths =
            output_paths(&input, &base.join("doc.html"), OutputFormat::Html, &base).unwrap();

        assert!(is_output_path(&base.join("doc.html"), &paths));
        assert!(is_output_path(&base.join("static/img/p.svg"), &paths));
        assert!(!is_output_path(&input, &paths));
        assert!(!is_output_path(&base.join("img/p.svg"), &paths));
    }

    #[test]
    fn empty_output_dir_is_the_current_directory() {
        let cwd = std::env::current_dir().unwrap().canonicalize().unwrap();
        assert_eq!(normalize(Path::new("")), cwd);
    }

    #[test]
    fn page_output_dir_with_sources_is_watched() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let input = base.join("doc.md");
        std::fs::write(&input, "# Doc\n").unwrap();
        std::fs::create_dir(base.join("img")).unwrap();

        let paths = output_paths(
            &input,
            &base.join("img/doc.html"),
            OutputFormat::Html,
            &base,
        )
        .unwrap();

        assert!(is_output_path(&base.join("img/doc.html"), &paths));
        assert!(is_output_path(&base.join("img/static/img/p.svg"), &paths));
        assert!(!is_output_path(&base.join("img/p.svg"), &paths));
    }

    #[test]
    fn pdf_output_dir_below_base_dir_is_watched() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let input = base.join("doc.md");
        std::fs::write(&input, "# Doc\n").unwrap();
        std::fs::create_dir(base.join("img")).unwrap();

        let paths =
            output_paths(&input, &base.join("img/doc.pdf"), OutputFormat::Pdf, &base).unwrap();

        assert!(is_output_path(&base.join("img/doc.pdf"), &paths));
        assert!(!is_output_path(&base.join("img/p.svg"), &paths));
    }

    #[test]
    fn site_output_dir_below_base_dir_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let input = base.join("doc.md");
        std::fs::write(&input, "# Doc\n").unwrap();

        let paths =
            output_paths(&input, &base.join("site"), OutputFormat::HtmlMulti, &base).unwrap();

        assert!(is_output_path(&base.join("site/page/index.html"), &paths));
        assert!(!is_output_path(&input, &paths));
    }
}
