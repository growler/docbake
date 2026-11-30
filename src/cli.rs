use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BrokenLinkMode {
    /// Report broken links as warnings and continue.
    Warn,
    /// Treat broken links as errors and abort.
    Error,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Build a document in the specified format.
    Build {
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

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::CommandFactory;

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
}
