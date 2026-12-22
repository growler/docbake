use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

use crate::conditional::EffectiveFormat;
pub use crate::graph::BrokenLinkMode;

#[derive(Debug, Parser)]
#[command(
    name = "docbake",
    version,
    max_term_width = 100,
    about = "Produce single-page HTML, multi-page HTML, PDF, or DOCX from markdown"
)]
pub struct Cli {
    #[arg(long, global = true)]
    pub debug_dump: bool,

    /// Theme name or directory.
    ///
    /// Resolution order:
    /// 1. built-in embedded theme name (`default`)
    /// 2. local filesystem directory
    ///
    /// When omitted the built-in `default` theme is used.
    #[arg(short = 't', long, global = true)]
    pub theme: Option<PathBuf>,

    /// Set a theme parameter from the theme `theme.yaml` (repeatable).
    ///
    /// Example: `--theme-set fonts=corporate`.
    #[arg(long = "theme-set", value_name = "KEY=VALUE", global = true)]
    pub theme_set: Vec<String>,

    /// Override the default cache directory for rendered artifacts.
    #[arg(long, global = true)]
    pub cache: Option<PathBuf>,

    /// Disable artifact caching entirely.
    #[arg(long, global = true)]
    pub no_cache: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OutputFormat {
    #[value(name = "page", alias = "html")]
    Html,
    #[value(name = "site", alias = "html-multi")]
    HtmlMulti,
    Pdf,
    Typst,
    Markdown,
    /// DOCX document. The same renderer makes the DOCX for `publish gdoc`.
    /// Alias: `docx-gdoc`.
    #[value(name = "docx", alias = "docx-gdoc")]
    Docx,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ServeFormat {
    #[value(name = "page", alias = "html")]
    Html,
    #[value(name = "site", alias = "html-multi")]
    HtmlMulti,
}

impl From<ServeFormat> for OutputFormat {
    fn from(format: ServeFormat) -> Self {
        match format {
            ServeFormat::Html => OutputFormat::Html,
            ServeFormat::HtmlMulti => OutputFormat::HtmlMulti,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CheckFormat {
    Html,
    Pdf,
    Docx,
    Confluence,
    Markdown,
}

impl From<OutputFormat> for EffectiveFormat {
    fn from(format: OutputFormat) -> Self {
        match format {
            OutputFormat::Html | OutputFormat::HtmlMulti => Self::Html,
            OutputFormat::Pdf | OutputFormat::Typst => Self::Pdf,
            OutputFormat::Docx => Self::Docx,
            OutputFormat::Markdown => Self::Markdown,
        }
    }
}

impl From<CheckFormat> for EffectiveFormat {
    fn from(format: CheckFormat) -> Self {
        match format {
            CheckFormat::Html => Self::Html,
            CheckFormat::Pdf => Self::Pdf,
            CheckFormat::Docx => Self::Docx,
            CheckFormat::Confluence => Self::Confluence,
            CheckFormat::Markdown => Self::Markdown,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Build a document in the specified format.
    Build {
        /// Output format.
        #[arg(short = 'f', long)]
        format: OutputFormat,

        /// Root markdown file.  Several files (page and site formats
        /// only) build one output for each language into
        /// `<output>/<code>/`; the code is the primary subtag of `lang`.
        #[arg(short = 'i', long, num_args = 1.., required = true)]
        input: Vec<PathBuf>,

        /// Output file or directory.
        #[arg(short = 'o', long)]
        output: PathBuf,

        /// Base directory for absolute path resolution.
        /// Defaults to the parent directory of the input file.
        #[arg(short = 'b', long)]
        base: Option<PathBuf>,

        /// How to handle broken links: "warn" prints diagnostics and
        /// continues, "error" aborts the build.  Defaults to "error".
        #[arg(long, default_value = "error")]
        broken_links: BrokenLinkMode,

        /// Override a front-matter value.  Repeatable.
        /// Key may use dot-notation (e.g. "confluence.server").
        #[arg(long = "meta", value_names = ["KEY", "VALUE"], num_args = 2)]
        meta: Vec<String>,

        /// Remove a front-matter key before applying --meta overrides.
        /// Repeatable.  Key may use dot-notation (e.g. "confluence.path").
        #[arg(long = "meta-drop", value_name = "KEY")]
        meta_drop: Vec<String>,

        /// Merge top-level metadata keys from a YAML file.
        /// Keys with the same name replace front-matter keys.
        #[arg(long = "meta-file", value_name = "PATH")]
        meta_file: Option<PathBuf>,
    },

    /// Dump the document include-graph for a markdown file.
    Dump {
        path: PathBuf,

        /// Base directory for absolute path resolution.
        /// Defaults to the parent directory of the input file.
        #[arg(short = 'b', long)]
        base: Option<PathBuf>,
    },

    /// Read a metadata value from the document's YAML front matter.
    Meta {
        /// Root markdown file.
        #[arg(short = 'i', long)]
        input: PathBuf,

        /// Metadata key (dot-separated for nested access, e.g. "confluence.server").
        key: String,
    },

    /// Dump the parsed AST for a markdown file.
    Parse {
        path: PathBuf,

        /// Base directory for absolute path resolution.
        /// Defaults to the parent directory of the input file.
        #[arg(short = 'b', long)]
        base: Option<PathBuf>,
    },

    /// Serve a document with live-reload on file changes.
    Serve {
        /// Output format.
        #[arg(short = 'f', long)]
        format: ServeFormat,

        /// Root markdown file.
        #[arg(short = 'i', long)]
        input: PathBuf,

        /// Base directory for absolute path resolution.
        /// Defaults to the parent directory of the input file.
        #[arg(short = 'b', long)]
        base: Option<PathBuf>,

        /// Port to listen on.  If not specified, an available port is
        /// chosen automatically.
        #[arg(short = 'p', long)]
        port: Option<u16>,

        /// How to handle broken links: "warn" prints diagnostics and
        /// continues, "error" aborts the build.  Defaults to "warn".
        #[arg(long, default_value = "warn")]
        broken_links: BrokenLinkMode,

        /// Override a front-matter value.  Repeatable.
        /// Key may use dot-notation (e.g. "confluence.server").
        #[arg(long = "meta", value_names = ["KEY", "VALUE"], num_args = 2)]
        meta: Vec<String>,

        /// Remove a front-matter key before applying --meta overrides.
        /// Repeatable.  Key may use dot-notation (e.g. "confluence.path").
        #[arg(long = "meta-drop", value_name = "KEY")]
        meta_drop: Vec<String>,

        /// Merge top-level metadata keys from a YAML file.
        /// Keys with the same name replace front-matter keys.
        #[arg(long = "meta-file", value_name = "PATH")]
        meta_file: Option<PathBuf>,
    },

    /// Watch source files and rebuild on changes.
    Watch {
        /// Output format.
        #[arg(short = 'f', long)]
        format: OutputFormat,

        /// Root markdown file.
        #[arg(short = 'i', long)]
        input: PathBuf,

        /// Output file or directory.
        #[arg(short = 'o', long)]
        output: PathBuf,

        /// Base directory for absolute path resolution.
        /// Defaults to the parent directory of the input file.
        #[arg(short = 'b', long)]
        base: Option<PathBuf>,

        /// How to handle broken links: "warn" prints diagnostics and
        /// continues, "error" aborts the build.  Defaults to "warn".
        #[arg(long, default_value = "warn")]
        broken_links: BrokenLinkMode,

        /// Override a front-matter value.  Repeatable.
        /// Key may use dot-notation (e.g. "confluence.server").
        #[arg(long = "meta", value_names = ["KEY", "VALUE"], num_args = 2)]
        meta: Vec<String>,

        /// Remove a front-matter key before applying --meta overrides.
        /// Repeatable.  Key may use dot-notation (e.g. "confluence.path").
        #[arg(long = "meta-drop", value_name = "KEY")]
        meta_drop: Vec<String>,

        /// Merge top-level metadata keys from a YAML file.
        /// Keys with the same name replace front-matter keys.
        #[arg(long = "meta-file", value_name = "PATH")]
        meta_file: Option<PathBuf>,
    },

    /// Validate the document: check all links and render all diagrams.
    Check {
        /// Effective output format for conditional visibility.
        #[arg(short = 'f', long)]
        format: CheckFormat,

        /// Root markdown file.
        #[arg(short = 'i', long)]
        input: PathBuf,

        /// Base directory for absolute path resolution.
        /// Defaults to the parent directory of the input file.
        #[arg(short = 'b', long)]
        base: Option<PathBuf>,

        /// Override a front-matter value.  Repeatable.
        /// Key may use dot-notation (e.g. "confluence.server").
        #[arg(long = "meta", value_names = ["KEY", "VALUE"], num_args = 2)]
        meta: Vec<String>,

        /// Remove a front-matter key before applying --meta overrides.
        /// Repeatable.  Key may use dot-notation (e.g. "confluence.path").
        #[arg(long = "meta-drop", value_name = "KEY")]
        meta_drop: Vec<String>,

        /// Merge top-level metadata keys from a YAML file.
        /// Keys with the same name replace front-matter keys.
        #[arg(long = "meta-file", value_name = "PATH")]
        meta_file: Option<PathBuf>,
    },

    /// Format markdown files in place.
    Fmt {
        /// Print diffs instead of writing formatted files.
        #[arg(long)]
        check: bool,

        /// Markdown file or directory containing markdown files.
        path: PathBuf,
    },

    /// Translate a document into another language.
    Translate {
        /// Target language as a BCP 47 tag, for example `ru-RU`.
        #[arg(long, value_name = "TAG", value_parser = language_tag)]
        lang: String,

        /// Base directory for absolute path resolution.
        /// Defaults to the parent directory of the source index.
        #[arg(short = 'b', long, value_name = "DIR")]
        base: Option<PathBuf>,

        /// Name of a translator in the translator configuration file.
        #[arg(long, value_name = "NAME")]
        translator: Option<String>,

        /// Translator configuration file.
        #[arg(long, value_name = "FILE")]
        translator_config: Option<PathBuf>,

        /// Process only this source file.  Repeatable.
        /// The path is relative to the current directory.
        #[arg(long, value_name = "PATH")]
        file: Vec<PathBuf>,

        /// Translate the selected files also when they are up to date.
        #[arg(long)]
        force: bool,

        /// Translate the full current source text, with no diff against
        /// the previously translated version.
        #[arg(long)]
        full: bool,

        /// List the files that need translation and do not translate.
        #[arg(long)]
        check: bool,

        /// Mark the stale files as current and do not translate.
        #[arg(long, conflicts_with_all = ["check", "force", "full"])]
        touch: bool,

        /// Root markdown file of the source document.
        #[arg(value_name = "SOURCE-INDEX")]
        source_index: PathBuf,

        /// Directory for the translated files.
        /// Created if it does not exist, except with --check or --touch.
        #[arg(value_name = "TARGET-DIR")]
        target_dir: PathBuf,
    },

    /// Export the selected theme to a directory for customisation.
    ///
    /// Without `-t/--theme`, exports the built-in `default` theme. With
    /// `--theme-set KEY=VALUE`, the exported `theme.yaml` has VALUE as the
    /// default of the parameter KEY.
    InitTheme {
        /// Target directory to create (must not already exist).
        target: PathBuf,
    },

    /// Publish a document to an external platform.
    Publish {
        #[command(subcommand)]
        target: PublishTarget,
    },

    /// Manage authentication credentials for external platforms.
    Auth {
        #[command(subcommand)]
        target: AuthTarget,
    },
}

#[derive(Debug, Subcommand)]
pub enum AuthTarget {
    /// Store a Confluence token: a Personal Access Token (PAT) for
    /// Server and Data Center, or an API token with --email for Cloud.
    Confluence {
        /// Confluence server URL (e.g. https://confluence.example.com,
        /// or https://example.atlassian.net/wiki for Cloud).
        /// It must start with https://.
        server: String,

        /// Account email for Confluence Cloud.  With this option,
        /// docbake uses Basic authentication with the email and the
        /// API token.  Without it, docbake sends the token as a Bearer
        /// PAT.
        #[arg(long)]
        email: Option<String>,

        /// Token value.  If omitted, the token is read from standard
        /// input (with a prompt when stdin is a terminal).
        token: Option<String>,
    },

    /// Authenticate with Google for Google Docs publishing.
    ///
    /// Without --service-account, opens a browser for OAuth2 consent
    /// and stores the refresh token for future use.
    ///
    /// With --service-account, stores the service account key file
    /// for JWT-based authentication (suitable for CI/CD).
    Gdoc {
        /// Path to a Google service account JSON key file.
        /// When provided, stores the key for JWT-based auth
        /// (no browser interaction).
        #[arg(long)]
        service_account: Option<std::path::PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum PublishTarget {
    /// Publish to Confluence.
    Confluence {
        /// Root markdown file.
        #[arg(short = 'i', long)]
        input: PathBuf,

        /// Base directory for absolute path resolution.
        /// Defaults to the parent directory of the input file.
        #[arg(short = 'b', long)]
        base: Option<PathBuf>,

        /// How to handle broken links: "warn" prints diagnostics and
        /// continues, "error" aborts.  Defaults to "error".
        #[arg(long, default_value = "error")]
        broken_links: BrokenLinkMode,

        /// Override a front-matter value.  Repeatable.
        /// Key may use dot-notation (e.g. "confluence.server").
        #[arg(long = "meta", value_names = ["KEY", "VALUE"], num_args = 2)]
        meta: Vec<String>,

        /// Remove a front-matter key before applying --meta overrides.
        /// Repeatable.  Key may use dot-notation (e.g. "confluence.path").
        #[arg(long = "meta-drop", value_name = "KEY")]
        meta_drop: Vec<String>,

        /// Merge top-level metadata keys from a YAML file.
        /// Keys with the same name replace front-matter keys.
        #[arg(long = "meta-file", value_name = "PATH")]
        meta_file: Option<PathBuf>,
    },

    /// Publish to Google Docs.
    ///
    /// Renders the document as DOCX and uploads it to Google Drive with
    /// automatic conversion to native Google Docs format.
    ///
    /// Use `google-docs.id` in front matter to update an existing document.
    /// Use `google-docs.folder` in front matter to specify the target folder.
    Gdoc {
        /// Root markdown file.
        #[arg(short = 'i', long)]
        input: PathBuf,

        /// Base directory for absolute path resolution.
        /// Defaults to the parent directory of the input file.
        #[arg(short = 'b', long)]
        base: Option<PathBuf>,

        /// How to handle broken links: "warn" prints diagnostics and
        /// continues, "error" aborts.  Defaults to "error".
        #[arg(long, default_value = "error")]
        broken_links: BrokenLinkMode,

        /// Override a front-matter value.  Repeatable.
        #[arg(long = "meta", value_names = ["KEY", "VALUE"], num_args = 2)]
        meta: Vec<String>,

        /// Remove a front-matter key before applying --meta overrides.
        #[arg(long = "meta-drop", value_name = "KEY")]
        meta_drop: Vec<String>,

        /// Merge top-level metadata keys from a YAML file.
        /// Keys with the same name replace front-matter keys.
        #[arg(long = "meta-file", value_name = "PATH")]
        meta_file: Option<PathBuf>,

        /// Write the new document ID back into the source file's front
        /// matter after creating a new Google Doc.
        #[arg(long)]
        write_id: bool,
    },
}

/// Accepts a `--lang` value that is a valid language tag.
fn language_tag(tag: &str) -> Result<String, String> {
    if crate::lang::is_language_tag(tag) {
        Ok(tag.to_string())
    } else {
        Err(format!("invalid language tag '{tag}'"))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Cli, Command, OutputFormat};
    use crate::conditional::EffectiveFormat;
    use clap::{CommandFactory, Parser};

    #[test]
    fn help_wraps_to_term_width() {
        let mut cmd = Cli::command().term_width(40);
        cmd.build();
        for sub in ["build", "init-theme"] {
            let help = cmd
                .find_subcommand_mut(sub)
                .unwrap()
                .clone()
                .term_width(40)
                .render_help()
                .to_string();
            // clap does not wrap the usage line.
            for line in help.lines().filter(|l| !l.starts_with("Usage:")) {
                assert!(line.chars().count() <= 40, "{sub}: {line:?}");
            }
        }
    }

    #[test]
    fn translate_parses_all_options() {
        let cli = Cli::try_parse_from([
            "docbake",
            "translate",
            "-b",
            "doc",
            "--translator",
            "main",
            "--translator-config",
            "translators.yaml",
            "--file",
            "doc/en/a.md",
            "--file",
            "doc/en/b.md",
            "--force",
            "--full",
            "--check",
            "--lang",
            "ru-RU",
            "doc/en/index.md",
            "doc/ru",
        ])
        .unwrap();
        match cli.command {
            Command::Translate {
                lang,
                base,
                translator,
                translator_config,
                file,
                force,
                full,
                check,
                touch,
                source_index,
                target_dir,
            } => {
                assert_eq!(lang, "ru-RU");
                assert_eq!(base, Some(PathBuf::from("doc")));
                assert_eq!(translator.as_deref(), Some("main"));
                assert_eq!(translator_config, Some(PathBuf::from("translators.yaml")));
                assert_eq!(
                    file,
                    [PathBuf::from("doc/en/a.md"), PathBuf::from("doc/en/b.md")]
                );
                assert!(force);
                assert!(full);
                assert!(check);
                assert!(!touch);
                assert_eq!(source_index, PathBuf::from("doc/en/index.md"));
                assert_eq!(target_dir, PathBuf::from("doc/ru"));
            }
            other => panic!("expected translate command, got {other:?}"),
        }
    }

    #[test]
    fn translate_touch_conflicts_with_check_force_and_full() {
        let parse = |flags: &[&str]| {
            let args = ["docbake", "translate", "--lang", "ru-RU", "en.md", "ru"];
            Cli::try_parse_from(args.iter().chain(flags))
        };

        for flag in ["--check", "--force", "--full"] {
            let err = parse(&["--touch", flag]).unwrap_err();
            assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
        }
        assert!(matches!(
            parse(&["--touch"]).unwrap().command,
            Command::Translate { touch: true, .. }
        ));
    }

    #[test]
    fn translate_requires_lang() {
        let result = Cli::try_parse_from(["docbake", "translate", "doc/en/index.md", "doc/ru"]);
        assert!(result.is_err());
    }

    #[test]
    fn translate_lang_must_be_a_language_tag() {
        let parse = |tag: &str| {
            Cli::try_parse_from([
                "docbake",
                "translate",
                "--lang",
                tag,
                "doc/en/index.md",
                "doc/ru",
            ])
        };

        let err = parse("ru_RU").unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation);
        assert!(
            err.to_string().contains("invalid language tag 'ru_RU'"),
            "{err}"
        );
        match parse("ru-RU").unwrap().command {
            Command::Translate { lang, .. } => assert_eq!(lang, "ru-RU"),
            other => panic!("expected translate command, got {other:?}"),
        }
    }

    #[test]
    fn docx_output_format_maps_to_docx_effective_format() {
        assert_eq!(
            EffectiveFormat::from(OutputFormat::Docx),
            EffectiveFormat::Docx
        );
    }
}
