use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
#[cfg(feature = "cli")]
use include_dir::DirEntry;
use include_dir::{include_dir, Dir};
use serde::Deserialize;
use serde_json::{Map as JsonMap, Value as JsonValue};

#[cfg(feature = "cli")]
use crate::cli::OutputFormat;
use crate::diagram::{DiagramThemes, DiagramVariant};
#[cfg(feature = "cli")]
use crate::docx::params::DocxParams;
use crate::labels::{Labels, LabelsFile};

// ============================================================================
// Embedded themes
// ============================================================================

static EMBEDDED_THEMES_ROOT: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/themes");

/// The files of a font package: the name and the content of each file.
#[cfg(feature = "cli")]
type FontFiles = &'static [(&'static str, &'static [u8])];

/// The files of the font packages, by directory: `<name>/<set>` is the
/// directory `fonts/<set>/` of the embedded theme `<name>`. An entry refers
/// to the static of the package. A copy of its value would put the font data
/// into this crate a second time.
#[cfg(feature = "cli")]
static EMBEDDED_THEME_FONTS: &[(&str, &FontFiles)] = &[
    ("default/academic", &docbake_fonts_academic::FILES),
    ("default/contemporary", &docbake_fonts_contemporary::FILES),
    ("default/corporate", &docbake_fonts_corporate::FILES),
    ("default/neutral", &docbake_fonts_neutral::FILES),
    ("default/versatile", &docbake_fonts_versatile::FILES),
];

pub(crate) const EMBEDDED_DEFAULT_THEME: &str = "default";
pub(crate) const EMBEDDED_THEME_NAMES: &[&str] = &["default"];

// ============================================================================
// Convention file names
// ============================================================================

#[cfg(feature = "cli")]
const TEMPLATE_HTML: &str = "template.html";
#[cfg(feature = "cli")]
const TEMPLATE_MULTIPAGE_HTML: &str = "template-multipage.html";
#[cfg(feature = "cli")]
const TEMPLATE_TYP: &str = "template.typ";
const STYLE_CSS: &str = "style.css";
const THEME_PUML: &str = "theme.puml";
const THEME_MMD: &str = "theme.mmd";
const THEME_D2: &str = "theme.d2";
const THEME_DARK_PUML: &str = "theme.dark.puml";
const THEME_DARK_MMD: &str = "theme.dark.mmd";
const THEME_DARK_D2: &str = "theme.dark.d2";
#[cfg(feature = "cli")]
const DOCX_YAML: &str = "docx.yaml";
const LABELS_YAML: &str = "labels.yaml";
const THEME_YAML: &str = "theme.yaml";
#[cfg(feature = "cli")]
const ASSETS_DIR: &str = "assets";
#[cfg(feature = "cli")]
const FONTS_DIR: &str = "fonts";

// ============================================================================
// Theme
// ============================================================================

/// A theme provides templates, CSS, diagram theme files, and static assets.
///
/// `sets` are the `--theme-set KEY=VALUE` pairs that select the values of
/// the parameters in `theme.yaml`.
#[derive(Clone, Debug)]
pub(crate) struct Theme {
    source: ThemeSource,
    sets: Vec<String>,
}

/// `Embedded` resolves files from the binary-bundled theme tree.
/// `Custom` resolves files from a directory on the filesystem.
#[derive(Clone, Debug)]
enum ThemeSource {
    Embedded(&'static str),
    Custom(PathBuf),
}

/// The `theme.yaml` file of a theme.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeYaml {
    parameters: serde_yaml::Mapping,
}

/// One parameter in `theme.yaml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Parameter {
    default: String,
    values: ParameterValues,
}

/// A permitted value of a parameter: the name and the fields.
type NamedValue = (String, JsonMap<String, JsonValue>);

/// The permitted values of a parameter: a list of names, or a map from
/// each name to the fields of the value.
#[derive(Deserialize)]
#[serde(
    untagged,
    expecting = "`values` must be a list of names or a map of name to fields"
)]
enum ParameterValues {
    Names(Vec<String>),
    Fields(serde_yaml::Mapping),
}

impl Theme {
    /// Resolve theme selection from CLI `-t/--theme` and `--theme-set`.
    ///
    /// Resolution order for provided values:
    /// 1. embedded top-level theme directory (`default`)
    /// 2. local filesystem directory
    pub fn resolve(selected: Option<&Path>, sets: &[String]) -> Result<Self> {
        let source = match selected {
            None => embedded_by_name(EMBEDDED_DEFAULT_THEME)?,
            Some(raw) => match top_level_name(raw) {
                Some(name) if EMBEDDED_THEME_NAMES.contains(&name) => {
                    if raw.is_dir() {
                        eprintln!(
                            "warning: theme `{name}` is the built-in theme; \
                             use `./{name}` to select the local directory"
                        );
                    }
                    embedded_by_name(name)?
                }
                _ => {
                    let dir = raw.canonicalize().with_context(|| {
                        format!("failed to resolve theme path {}", raw.display())
                    })?;
                    if !dir.is_dir() {
                        bail!("theme path is not a directory: {}", dir.display());
                    }
                    ThemeSource::Custom(dir)
                }
            },
        };
        let theme = Theme {
            source,
            sets: sets.to_vec(),
        };
        theme.parameters()?;
        Ok(theme)
    }

    /// The embedded theme `name` with the default parameter values.
    #[cfg(test)]
    pub(crate) fn embedded(name: &'static str) -> Self {
        Theme {
            source: ThemeSource::Embedded(name),
            sets: Vec::new(),
        }
    }

    /// The theme in the directory `dir` with the default parameter values.
    #[cfg(test)]
    pub(crate) fn custom(dir: &Path) -> Self {
        Theme {
            source: ThemeSource::Custom(dir.to_path_buf()),
            sets: Vec::new(),
        }
    }

    /// Human-readable theme id for diagnostics.
    pub fn id(&self) -> String {
        match &self.source {
            ThemeSource::Embedded(name) => (*name).to_string(),
            ThemeSource::Custom(path) => path.display().to_string(),
        }
    }

    /// Filesystem directory to watch for theme changes.
    ///
    /// Embedded themes live in the binary and therefore have no watch path.
    pub fn watch_directory(&self) -> Option<&Path> {
        match &self.source {
            ThemeSource::Embedded(_) => None,
            ThemeSource::Custom(dir) => Some(dir.as_path()),
        }
    }

    /// Return the `theme` namespace of the template context.
    ///
    /// The namespace has one object for each parameter in `theme.yaml`. The
    /// object holds the fields of the selected value and `name`, the name
    /// of the value. The selected value is the `--theme-set` value, or else
    /// the parameter default. The `assets` field is rendered with Tera
    /// against this namespace. A theme without `theme.yaml` gives an empty
    /// namespace and accepts no `--theme-set` pair.
    pub fn parameters(&self) -> Result<JsonMap<String, JsonValue>> {
        let Some(text) = self.read_text_file(THEME_YAML)? else {
            if let Some(pair) = self.sets.first() {
                bail!(
                    "--theme-set {pair}: theme '{}' has no {THEME_YAML}",
                    self.id()
                );
            }
            return Ok(JsonMap::new());
        };
        let file: ThemeYaml = serde_yaml::from_str(&text)
            .with_context(|| format!("invalid {THEME_YAML} in theme '{}'", self.id()))?;

        // The key, the selected value and the permitted values of each
        // parameter, in file order.
        let mut params: Vec<(String, String, Vec<NamedValue>)> = Vec::new();
        for (key, value) in file.parameters {
            let key = yaml_string(&key)
                .with_context(|| format!("invalid {THEME_YAML} in theme '{}'", self.id()))?;
            let param: Parameter = serde_yaml::from_value(value).with_context(|| {
                format!(
                    "invalid {THEME_YAML} in theme '{}': parameters.{key}",
                    self.id()
                )
            })?;
            let values = match param.values {
                ParameterValues::Names(names) => {
                    names.into_iter().map(|n| (n, JsonMap::new())).collect()
                }
                ParameterValues::Fields(map) => map
                    .into_iter()
                    .map(|(name, fields)| {
                        let name = yaml_string(&name)?;
                        let fields = match serde_json::to_value(fields)? {
                            JsonValue::Object(fields) => fields,
                            JsonValue::Null => JsonMap::new(),
                            _ => bail!("value '{name}' is not a mapping"),
                        };
                        if fields.contains_key("name") {
                            bail!("value '{name}' has the reserved field 'name'");
                        }
                        Ok((name, fields))
                    })
                    .collect::<Result<Vec<_>>>()
                    .with_context(|| {
                        format!(
                            "invalid {THEME_YAML} in theme '{}': parameters.{key}",
                            self.id()
                        )
                    })?,
            };
            if !values.iter().any(|(name, _)| *name == param.default) {
                bail!(
                    "invalid {THEME_YAML} in theme '{}': parameters.{key}: default '{}' is not in values",
                    self.id(),
                    param.default
                );
            }
            params.push((key, param.default, values));
        }

        for pair in &self.sets {
            let Some((key, value)) = pair
                .split_once('=')
                .filter(|(k, v)| !k.is_empty() && !v.is_empty())
            else {
                bail!("--theme-set {pair}: expected KEY=VALUE");
            };
            let Some((_, selected, values)) = params.iter_mut().find(|(k, _, _)| k == key) else {
                let keys: Vec<_> = params.iter().map(|(k, _, _)| k.as_str()).collect();
                bail!(
                    "--theme-set {pair}: unknown parameter '{key}'; parameters: {}",
                    keys.join(", ")
                );
            };
            if !values.iter().any(|(name, _)| name == value) {
                let names: Vec<_> = values.iter().map(|(n, _)| n.as_str()).collect();
                bail!(
                    "--theme-set {pair}: unknown value '{value}' for parameter '{key}'; values: {}",
                    names.join(", ")
                );
            }
            *selected = value.to_string();
        }

        let mut namespace = JsonMap::new();
        for (key, selected, values) in params {
            let (name, mut fields) = values
                .into_iter()
                .find(|(name, _)| *name == selected)
                .expect("selected value is in values");
            fields.insert("name".to_string(), JsonValue::String(name));
            namespace.insert(key, JsonValue::Object(fields));
        }

        // Render the `assets` paths against the complete namespace.
        let mut context = tera::Context::new();
        context.insert("theme", &namespace);
        for (key, value) in namespace.iter_mut() {
            let Some(assets) = value.get_mut("assets") else {
                continue;
            };
            let JsonValue::Array(paths) = assets else {
                bail!(
                    "invalid {THEME_YAML} in theme '{}': parameters.{key}: assets is not a list",
                    self.id()
                );
            };
            for path in paths {
                let JsonValue::String(text) = path else {
                    bail!(
                        "invalid {THEME_YAML} in theme '{}': parameters.{key}: an assets entry is not a string",
                        self.id()
                    );
                };
                *text = tera::Tera::one_off(text, &context, false).with_context(|| {
                    format!(
                        "invalid {THEME_YAML} in theme '{}': parameters.{key}: failed to render assets entry '{text}'",
                        self.id()
                    )
                })?;
            }
        }
        Ok(namespace)
    }

    /// Return logo bytes from theme assets (`assets/logo.*`) for the DOCX
    /// title page and page header.
    #[cfg(feature = "cli")]
    pub fn logo_asset(&self) -> Result<Option<(Vec<u8>, String)>> {
        let candidates = [
            ("logo.svg", "svg"),
            ("logo.png", "png"),
            ("logo.jpg", "jpg"),
            ("logo.jpeg", "jpeg"),
        ];
        for (name, ext) in candidates {
            if let Some(data) = self.read_bytes_file(&format!("{ASSETS_DIR}/{name}"))? {
                return Ok(Some((data, ext.to_string())));
            }
        }
        Ok(None)
    }

    /// Return the Tera template content for the given output format.
    #[cfg(feature = "cli")]
    pub fn template_for(&self, format: OutputFormat) -> Result<String> {
        let name = match format {
            OutputFormat::Html => TEMPLATE_HTML,
            OutputFormat::HtmlMulti => TEMPLATE_MULTIPAGE_HTML,
            OutputFormat::Pdf | OutputFormat::Typst => TEMPLATE_TYP,
            OutputFormat::Markdown | OutputFormat::Docx => {
                bail!("{format:?} output does not use a template")
            }
        };

        self.read_text_file(name)?.ok_or_else(|| {
            anyhow!(
                "theme '{}' is missing required template {}",
                self.id(),
                name
            )
        })
    }

    /// Return the CSS content from `style.css`, if available.
    pub fn style_css(&self) -> Result<Option<String>> {
        self.read_text_file(STYLE_CSS)
    }

    /// Return the diagram theme content for `variant`: `theme.puml`,
    /// `theme.mmd` and `theme.d2` for `Light`, `theme.dark.puml`,
    /// `theme.dark.mmd` and `theme.dark.d2` for `Dark`. Each file is
    /// optional; a missing file gives no theme text for its tool. A file
    /// with only comment lines after the render also gives no theme text.
    pub fn diagram_themes(&self, variant: DiagramVariant) -> Result<DiagramThemes> {
        let (puml, mmd, d2) = match variant {
            DiagramVariant::Light => (THEME_PUML, THEME_MMD, THEME_D2),
            DiagramVariant::Dark => (THEME_DARK_PUML, THEME_DARK_MMD, THEME_DARK_D2),
        };
        // The Tera context is built when the first file is found, and the
        // other files use it again.
        let mut context = None;
        Ok(DiagramThemes {
            plantuml: self.read_optional_theme_file(puml, &mut context)?,
            mermaid: self.read_optional_theme_file(mmd, &mut context)?,
            d2: self.read_optional_theme_file(d2, &mut context)?,
        })
    }

    /// Return the DOCX style parameters from `docx.yaml`.
    ///
    /// A theme without `docx.yaml` uses the file of the embedded default
    /// theme. The file must define each style that the DOCX renderer
    /// requires.
    #[cfg(feature = "cli")]
    pub fn docx_params(&self) -> Result<DocxParams> {
        let (owner, text) = self.docx_yaml()?;
        DocxParams::from_theme_yaml(&text)
            .with_context(|| format!("invalid {DOCX_YAML} in theme '{owner}'"))
    }

    /// Copy the theme's `assets/` directory contents to `output_dir/assets/`.
    #[cfg(feature = "cli")]
    pub fn copy_assets_to(&self, output_dir: &Path) -> Result<()> {
        let target_dir = output_dir.join(ASSETS_DIR);
        match &self.source {
            ThemeSource::Embedded(name) => {
                let assets_path = format!("{name}/{ASSETS_DIR}");
                if let Some(src) = embedded_theme_dir(name)?.get_dir(assets_path) {
                    copy_embedded_dir_recursive(src, &target_dir)?;
                }
            }
            ThemeSource::Custom(dir) => {
                let src = dir.join(ASSETS_DIR);
                if src.exists() && src.is_dir() {
                    copy_dir_recursive(&src, &target_dir)?;
                }
            }
        }
        Ok(())
    }

    /// Copy the `assets` paths of the selected parameter values to
    /// `output_dir/assets/`. Each path is a file or a directory relative to
    /// the theme directory, and keeps this relative path below `assets/`.
    #[cfg(feature = "cli")]
    pub fn copy_parameter_assets_to(&self, output_dir: &Path) -> Result<()> {
        for value in self.parameters()?.values() {
            let Some(JsonValue::Array(paths)) = value.get("assets") else {
                continue;
            };
            for path in paths.iter().filter_map(JsonValue::as_str) {
                let rel = Path::new(path);
                if path.is_empty() || !rel.components().all(|c| matches!(c, Component::Normal(_))) {
                    bail!(
                        "theme '{}': asset path '{path}' is not a relative path in the theme",
                        self.id()
                    );
                }
                let target = output_dir.join(ASSETS_DIR).join(rel);
                let missing =
                    || anyhow!("theme '{}': asset path '{path}' does not exist", self.id());
                match &self.source {
                    ThemeSource::Embedded(name) => {
                        if let Ok(rel) = rel.strip_prefix(FONTS_DIR) {
                            if !copy_embedded_fonts(name, rel, &target)? {
                                return Err(missing());
                            }
                            continue;
                        }
                        let root = embedded_theme_dir(name)?;
                        let full = Path::new(name).join(rel);
                        if let Some(dir) = root.get_dir(&full) {
                            copy_embedded_dir_recursive(dir, &target)?;
                        } else {
                            let file = root.get_file(&full).ok_or_else(missing)?;
                            create_parent_dir(&target)?;
                            fs::write(&target, file.contents())
                                .with_context(|| format!("failed to write {}", target.display()))?;
                        }
                    }
                    ThemeSource::Custom(dir) => {
                        let src = dir.join(rel);
                        if src.is_dir() {
                            copy_dir_recursive(&src, &target)?;
                        } else if src.is_file() {
                            create_parent_dir(&target)?;
                            fs::copy(&src, &target).with_context(|| {
                                format!("failed to copy {} to {}", src.display(), target.display())
                            })?;
                        } else {
                            return Err(missing());
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Return the theme `fonts/` directory on the filesystem, for the
    /// Typst `--font-path` option.
    ///
    /// An embedded theme writes its `fonts/` tree to a temporary directory.
    /// This directory exists while the returned value is alive.
    #[cfg(feature = "cli")]
    pub fn font_dir(&self) -> Result<Option<FontDir>> {
        match &self.source {
            ThemeSource::Embedded(name) => {
                let temp = tempfile::tempdir()
                    .context("failed to create temporary directory for theme fonts")?;
                if !copy_embedded_fonts(name, Path::new(""), temp.path())? {
                    return Ok(None);
                }
                Ok(Some(FontDir {
                    path: temp.path().to_path_buf(),
                    _temp: Some(temp),
                }))
            }
            ThemeSource::Custom(dir) => {
                let path = dir.join(FONTS_DIR);
                Ok(path.is_dir().then_some(FontDir { path, _temp: None }))
            }
        }
    }

    /// Export the entire resolved theme to a directory (for `init-theme`).
    ///
    /// The `--theme-set` values become the defaults in the exported
    /// `theme.yaml`.
    #[cfg(feature = "cli")]
    pub fn export_to(&self, target_dir: &Path) -> Result<()> {
        if target_dir.exists() {
            bail!("target directory already exists: {}", target_dir.display());
        }
        let theme_yaml = match self.read_text_file(THEME_YAML)? {
            Some(text) if !self.sets.is_empty() => Some(
                set_parameter_defaults(&text, &self.sets)
                    .with_context(|| format!("invalid {THEME_YAML} in theme '{}'", self.id()))?,
            ),
            _ => None,
        };
        fs::create_dir_all(target_dir)
            .with_context(|| format!("failed to create {}", target_dir.display()))?;

        match &self.source {
            ThemeSource::Embedded(name) => {
                let src = embedded_theme_dir(name)?;
                copy_embedded_dir_recursive(src, target_dir)?;
                copy_embedded_fonts(name, Path::new(""), &target_dir.join(FONTS_DIR))?;
            }
            ThemeSource::Custom(dir) => {
                copy_dir_recursive(dir, target_dir)?;
                let target = target_dir.join(DOCX_YAML);
                if !target.exists() {
                    let (_, text) = self.docx_yaml()?;
                    fs::write(&target, text)
                        .with_context(|| format!("failed to write {}", target.display()))?;
                }
            }
        }
        if let Some(text) = theme_yaml {
            let target = target_dir.join(THEME_YAML);
            fs::write(&target, text)
                .with_context(|| format!("failed to write {}", target.display()))?;
        }
        Ok(())
    }

    /// Return the id of the theme that owns the `docx.yaml` in use, and the
    /// file text rendered with Tera against the `theme` namespace of this
    /// owner. The embedded default theme renders with its parameter
    /// defaults when it gives the file to a custom theme.
    #[cfg(feature = "cli")]
    pub(crate) fn docx_yaml(&self) -> Result<(String, String)> {
        if let Some(text) = self.read_text_file(DOCX_YAML)? {
            return Ok((self.id(), self.render_theme_file(DOCX_YAML, &text)?));
        }
        self.check_missing_file(DOCX_YAML)?;
        let default = Theme {
            source: ThemeSource::Embedded(EMBEDDED_DEFAULT_THEME),
            sets: Vec::new(),
        };
        let text = default.read_text_file(DOCX_YAML)?.ok_or_else(|| {
            anyhow!("embedded theme '{EMBEDDED_DEFAULT_THEME}' has no {DOCX_YAML}")
        })?;
        Ok((default.id(), default.render_theme_file(DOCX_YAML, &text)?))
    }

    /// Return the labels of the language tag `lang`, from `labels.yaml` of
    /// this theme and of the embedded default theme. See [`crate::labels`]
    /// for the order of the lookup. When neither file has the language,
    /// print a warning and use the `en` labels of the default theme.
    pub(crate) fn labels(&self, lang: &str) -> Result<Labels> {
        let default_theme = Theme {
            source: ThemeSource::Embedded(EMBEDDED_DEFAULT_THEME),
            sets: Vec::new(),
        };
        let default = default_theme.labels_file()?.ok_or_else(|| {
            anyhow!("embedded theme '{EMBEDDED_DEFAULT_THEME}' has no {LABELS_YAML}")
        })?;
        let theme = self.labels_file()?;
        let (labels, found) = crate::labels::resolve(lang, theme.as_ref(), &default)?;
        if !found {
            eprintln!(
                "warning: no labels for language '{lang}' in theme '{}'; using '{}'",
                self.id(),
                crate::labels::FALLBACK_LANG
            );
        }
        Ok(labels)
    }

    /// Return the parsed `labels.yaml` of this theme, or `None` when the
    /// theme has no `labels.yaml`.
    fn labels_file(&self) -> Result<Option<LabelsFile>> {
        let Some(text) = self.read_text_file(LABELS_YAML)? else {
            self.check_missing_file(LABELS_YAML)?;
            return Ok(None);
        };
        crate::labels::parse(&text)
            .map(Some)
            .with_context(|| format!("invalid {LABELS_YAML} in theme '{}'", self.id()))
    }

    /// Fail when the file `name` of a custom theme is a broken symlink or a
    /// path that cannot be checked. Only a missing file selects the file of
    /// the default theme.
    fn check_missing_file(&self, name: &str) -> Result<()> {
        let ThemeSource::Custom(dir) = &self.source else {
            return Ok(());
        };
        let path = dir.join(name);
        match fs::symlink_metadata(&path) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err).with_context(|| format!("failed to check {}", path.display())),
            Ok(_) => bail!(
                "{} is a symlink to a missing or inaccessible target",
                path.display()
            ),
        }
    }

    /// Render the text of the theme file `name` with Tera against the
    /// `theme` namespace.
    fn render_theme_file(&self, name: &str, text: &str) -> Result<String> {
        self.render_theme_text(name, text, &self.theme_context()?)
    }

    /// Return a Tera context with the `theme` namespace.
    fn theme_context(&self) -> Result<tera::Context> {
        let mut context = tera::Context::new();
        context.insert("theme", &self.parameters()?);
        Ok(context)
    }

    /// Render the text of the theme file `name` with Tera against `context`.
    fn render_theme_text(&self, name: &str, text: &str, context: &tera::Context) -> Result<String> {
        tera::Tera::one_off(text, context, false)
            .map_err(|err| note_empty_theme(err.into(), context))
            .with_context(|| format!("failed to render {name} in theme '{}'", self.id()))
    }

    fn read_text_file(&self, rel: &str) -> Result<Option<String>> {
        match &self.source {
            ThemeSource::Embedded(name) => {
                let dir = embedded_theme_dir(name)?;
                match dir.get_file(format!("{name}/{rel}")) {
                    Some(file) => {
                        let text = file.contents_utf8().ok_or_else(|| {
                            anyhow!("embedded theme '{}' file {} is not UTF-8", name, rel)
                        })?;
                        Ok(Some(text.to_string()))
                    }
                    None => Ok(None),
                }
            }
            ThemeSource::Custom(dir) => {
                let path = dir.join(rel);
                if path.exists() {
                    Ok(Some(fs::read_to_string(&path).with_context(|| {
                        format!("failed to read {}", path.display())
                    })?))
                } else {
                    Ok(None)
                }
            }
        }
    }

    #[cfg(feature = "cli")]
    fn read_bytes_file(&self, rel: &str) -> Result<Option<Vec<u8>>> {
        match &self.source {
            ThemeSource::Embedded(name) => {
                let dir = embedded_theme_dir(name)?;
                Ok(dir
                    .get_file(format!("{name}/{rel}"))
                    .map(|file| file.contents().to_vec()))
            }
            ThemeSource::Custom(dir) => {
                let path = dir.join(rel);
                if path.exists() {
                    Ok(Some(fs::read(&path).with_context(|| {
                        format!("failed to read {}", path.display())
                    })?))
                } else {
                    Ok(None)
                }
            }
        }
    }

    /// Read an optional theme file, render it with Tera and strip
    /// comment-only content. When `context` is `None` and the file exists,
    /// build the Tera context and keep it in `context`.
    fn read_optional_theme_file(
        &self,
        name: &str,
        context: &mut Option<tera::Context>,
    ) -> Result<Option<String>> {
        let Some(content) = self.read_text_file(name)? else {
            return Ok(None);
        };
        let context = match context {
            Some(context) => context,
            None => context.insert(self.theme_context()?),
        };
        let content = self.render_theme_text(name, &content, context)?;
        let trimmed = strip_comment_lines(&content);
        if trimmed.is_empty() {
            Ok(None)
        } else {
            Ok(Some(trimmed))
        }
    }
}

// ============================================================================
// Helpers
// ============================================================================

/// Add a note to the template render error `err` when the `theme`
/// namespace in `context` is empty.
pub(crate) fn note_empty_theme(err: anyhow::Error, context: &tera::Context) -> anyhow::Error {
    let empty = context
        .get("theme")
        .and_then(|theme| theme.as_map())
        .is_some_and(|theme| theme.is_empty());
    if empty {
        err.context("the theme has no parameters: theme.yaml is missing or empty")
    } else {
        err
    }
}

/// The bare name in `path`: one normal component with no `./` prefix and
/// no trailing separator.
fn top_level_name(path: &Path) -> Option<&str> {
    let mut components = path.components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(value)), None) if value == path.as_os_str() => value.to_str(),
        _ => None,
    }
}

/// A directory with font files. A temporary directory is deleted when the
/// value is dropped.
#[cfg(feature = "cli")]
pub(crate) struct FontDir {
    path: PathBuf,
    _temp: Option<tempfile::TempDir>,
}

#[cfg(feature = "cli")]
impl FontDir {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn embedded_by_name(name: &str) -> Result<ThemeSource> {
    let name_static = EMBEDDED_THEME_NAMES
        .iter()
        .copied()
        .find(|candidate| *candidate == name)
        .ok_or_else(|| anyhow!("unknown embedded theme: {name}"))?;
    let _ = embedded_theme_dir(name_static)?;
    Ok(ThemeSource::Embedded(name_static))
}

/// Return `text`, a `theme.yaml` file, with the `default:` line of each
/// parameter in `sets` (`KEY=VALUE` pairs, the last pair of a key wins) set
/// to the value. The other lines do not change. Each parameter must be a
/// block mapping with `default:` on its own line.
#[cfg(feature = "cli")]
fn set_parameter_defaults(text: &str, sets: &[String]) -> Result<String> {
    let mut defaults: Vec<(&str, &str)> = Vec::new();
    for pair in sets {
        let (key, value) = pair
            .split_once('=')
            .ok_or_else(|| anyhow!("--theme-set {pair}: expected KEY=VALUE"))?;
        defaults.retain(|(k, _)| *k != key);
        defaults.push((key, value));
    }

    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    for (key, value) in &defaults {
        let index = default_line(&lines, key).ok_or_else(|| {
            anyhow!("parameters.{key}: found no `default:` line to set the value '{value}'")
        })?;
        let line = &lines[index];
        let start = line.find("default:").expect("default line") + "default:".len();
        let body = line[start..].trim_end_matches(['\r', '\n']);
        let comment = body.find(" #").map_or("", |i| &body[i..]);
        let ending = &line[start + body.len()..];
        let value = serde_yaml::to_string(value)?;
        lines[index] = format!("{} {}{comment}{ending}", &line[..start], value.trim_end());
    }
    let out = lines.concat();

    // Check the result, so that a file of an unexpected form is an error
    // and not a wrong file.
    let file: ThemeYaml = serde_yaml::from_str(&out)?;
    for (key, value) in &defaults {
        let default = file
            .parameters
            .get(*key)
            .and_then(|param| param.get("default"))
            .and_then(serde_yaml::Value::as_str);
        if default != Some(*value) {
            bail!("parameters.{key}: failed to set the default to '{value}'");
        }
    }
    Ok(out)
}

/// Return the index of the `default:` line of the parameter `key` in the
/// lines of a `theme.yaml` file.
#[cfg(feature = "cli")]
fn default_line(lines: &[String], key: &str) -> Option<usize> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    // The lines that are not empty and not only a comment.
    let content = |from: usize| {
        lines.iter().enumerate().skip(from).filter(|(_, line)| {
            let trimmed = line.trim();
            !trimmed.is_empty() && !trimmed.starts_with('#')
        })
    };
    let starts_with_key = |line: &str, key: &str| {
        line.trim_start()
            .strip_prefix(key)
            .is_some_and(|rest| rest.starts_with(':'))
    };

    let (params, _) =
        content(0).find(|(_, line)| indent(line) == 0 && starts_with_key(line, "parameters"))?;
    let key_indent = indent(content(params + 1).next()?.1);
    if key_indent == 0 {
        return None;
    }
    let (key_line, _) = content(params + 1)
        .take_while(|(_, line)| indent(line) >= key_indent)
        .find(|(_, line)| indent(line) == key_indent && starts_with_key(line, key))?;
    let child_indent = indent(content(key_line + 1).next()?.1);
    if child_indent <= key_indent {
        return None;
    }
    content(key_line + 1)
        .take_while(|(_, line)| indent(line) > key_indent)
        .find(|(_, line)| indent(line) == child_indent && starts_with_key(line, "default"))
        .map(|(index, _)| index)
}

/// Return a YAML mapping key as a string.
fn yaml_string(value: &serde_yaml::Value) -> Result<String> {
    value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| anyhow!("key {value:?} is not a string"))
}

#[cfg(feature = "cli")]
fn create_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    Ok(())
}

fn embedded_theme_dir(name: &str) -> Result<&'static Dir<'static>> {
    EMBEDDED_THEMES_ROOT
        .get_dir(name)
        .ok_or_else(|| anyhow!("embedded theme directory '{}' is not bundled", name))
}

/// Copy `rel`, a path relative to the `fonts/` directory of the embedded
/// theme `name`, to `target`. An empty path is the full directory. Return
/// `false` when the path does not exist.
#[cfg(feature = "cli")]
fn copy_embedded_fonts(name: &str, rel: &Path, target: &Path) -> Result<bool> {
    let prefix = Path::new(name).join(rel);
    let mut found = false;
    for (dir, files) in EMBEDDED_THEME_FONTS {
        for (file, content) in files.iter() {
            let path = Path::new(dir).join(file);
            let Ok(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            // A join with an empty path adds a separator to a file path.
            let target = if rest.as_os_str().is_empty() {
                target.to_path_buf()
            } else {
                target.join(rest)
            };
            create_parent_dir(&target)?;
            fs::write(&target, content)
                .with_context(|| format!("failed to write {}", target.display()))?;
            found = true;
        }
    }
    Ok(found)
}

/// Recursively copy a directory tree.
#[cfg(feature = "cli")]
fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).with_context(|| format!("failed to create {}", dst.display()))?;
    for entry in
        fs::read_dir(src).with_context(|| format!("failed to read directory {}", src.display()))?
    {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path).with_context(|| {
                format!(
                    "failed to copy {} to {}",
                    src_path.display(),
                    dst_path.display()
                )
            })?;
        }
    }
    Ok(())
}

/// Recursively copy an embedded directory tree to filesystem.
#[cfg(feature = "cli")]
fn copy_embedded_dir_recursive(src: &Dir<'_>, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).with_context(|| format!("failed to create {}", dst.display()))?;
    for entry in src.entries() {
        match entry {
            DirEntry::Dir(dir) => copy_embedded_dir_recursive(
                dir,
                &dst.join(dir.path().file_name().unwrap_or_default()),
            )?,
            DirEntry::File(file) => {
                let file_name = file.path().file_name().ok_or_else(|| {
                    anyhow!(
                        "embedded file path has no file name: {}",
                        file.path().display()
                    )
                })?;
                let target = dst.join(file_name);
                fs::write(&target, file.contents())
                    .with_context(|| format!("failed to write {}", target.display()))?;
            }
        }
    }
    Ok(())
}

/// Strip lines that are only comments (PlantUML `'`, Mermaid `%%` prefix
/// except a `%%{` directive, D2 `#`) and return the remaining non-empty
/// content.
fn strip_comment_lines(content: &str) -> String {
    content
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.is_empty()
                && !trimmed.starts_with('\'')
                && !trimmed.starts_with('#')
                && (!trimmed.starts_with("%%") || trimmed.starts_with("%%{"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::{
        Theme, ThemeSource, EMBEDDED_DEFAULT_THEME, LABELS_YAML, THEME_D2, THEME_DARK_D2,
        THEME_DARK_MMD, THEME_DARK_PUML, THEME_MMD, THEME_PUML, THEME_YAML,
    };
    #[cfg(feature = "cli")]
    use super::{DOCX_YAML, EMBEDDED_THEME_NAMES};
    use crate::diagram::DiagramVariant;
    #[cfg(feature = "cli")]
    use crate::docx::params::{
        Border, BorderSpace, EighthPoints, LineSpacing, Rgb, Twips, REQUIRED_STYLES,
    };
    #[cfg(feature = "cli")]
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;
    #[cfg(feature = "cli")]
    use std::path::PathBuf;

    /// The DOCX style IDs in the embedded `docx.yaml` that the renderer
    /// does not require: the TOC styles below the TOC depth and the base
    /// styles of the admonition styles.
    #[cfg(feature = "cli")]
    const OPTIONAL_DOCX_STYLE_IDS: &[&str] = &[
        "TOC4",
        "TOC5",
        "TOC6",
        "TOC7",
        "TOC8",
        "TOC9",
        "AdmonitionHeader",
        "AdmonitionBody",
    ];

    /// The `docx.yaml` of the default theme, rendered with the parameter
    /// defaults.
    #[cfg(feature = "cli")]
    fn default_docx_yaml() -> String {
        Theme::embedded(EMBEDDED_DEFAULT_THEME)
            .docx_yaml()
            .unwrap()
            .1
    }

    #[test]
    fn resolve_uses_default_by_default() {
        let theme = Theme::resolve(None, &[]).unwrap();
        assert!(
            matches!(theme.source, ThemeSource::Embedded(name) if name == EMBEDDED_DEFAULT_THEME)
        );
    }

    #[test]
    fn resolve_prefers_embedded_name() {
        let theme = Theme::resolve(Some(Path::new("default")), &[]).unwrap();
        assert!(matches!(theme.source, ThemeSource::Embedded("default")));
    }

    #[test]
    fn top_level_name_accepts_only_a_bare_name() {
        assert_eq!(super::top_level_name(Path::new("default")), Some("default"));
        assert_eq!(super::top_level_name(Path::new("./default")), None);
        assert_eq!(super::top_level_name(Path::new("default/")), None);
        assert_eq!(super::top_level_name(Path::new("themes/default")), None);
    }

    #[test]
    fn resolve_falls_back_to_local_directory() {
        let dir = tempfile::tempdir().unwrap();
        let theme = Theme::resolve(Some(dir.path()), &[]).unwrap();
        assert!(matches!(theme.source, ThemeSource::Custom(_)));
    }

    fn sets(pairs: &[&str]) -> Vec<String> {
        pairs.iter().map(|p| p.to_string()).collect()
    }

    /// The error of `Theme::resolve` for the default theme and `pairs`.
    fn default_theme_error(pairs: &[&str]) -> String {
        let err = Theme::resolve(None, &sets(pairs)).unwrap_err();
        format!("{err:#}")
    }

    #[test]
    fn parameters_use_defaults() {
        let params = Theme::embedded("default").parameters().unwrap();
        assert_eq!(params["fonts"]["name"], "academic");
        assert_eq!(params["fonts"]["serif"], "PT Serif");
        assert_eq!(params["fonts"]["mono"], "PT Mono");
        assert_eq!(params["web-fonts"]["name"], "cdn");
        assert!(params["web-fonts"].get("assets").is_none());
        assert_eq!(params["footnotes"]["name"], "endnotes");
        assert_eq!(params["mermaid"]["name"], "client");
        assert_eq!(params["diagram-variants"]["name"], "light");
    }

    #[test]
    fn theme_set_overrides_defaults() {
        let theme = Theme::resolve(None, &sets(&["fonts=corporate", "web-fonts=bundled"])).unwrap();
        let params = theme.parameters().unwrap();
        assert_eq!(params["fonts"]["name"], "corporate");
        assert_eq!(params["fonts"]["sans"], "IBM Plex Sans");
        assert_eq!(params["web-fonts"]["name"], "bundled");
        assert_eq!(
            params["web-fonts"]["assets"],
            serde_json::json!(["fonts/corporate"])
        );
        #[cfg(feature = "cli")]
        let docx = theme.docx_params().unwrap();
        #[cfg(feature = "cli")]
        assert_eq!(docx.fonts["mono"], "IBM Plex Mono");
    }

    #[test]
    fn theme_set_last_pair_wins() {
        let theme = Theme::resolve(None, &sets(&["fonts=corporate", "fonts=neutral"])).unwrap();
        assert_eq!(theme.parameters().unwrap()["fonts"]["name"], "neutral");
    }

    #[test]
    fn theme_set_unknown_key_is_error() {
        assert_eq!(
            default_theme_error(&["colour=red"]),
            "--theme-set colour=red: unknown parameter 'colour'; parameters: fonts, web-fonts, search, toc-depth, footnotes, mermaid, diagram-variants"
        );
    }

    #[test]
    fn theme_set_unknown_value_lists_values() {
        assert_eq!(
            default_theme_error(&["fonts=comic"]),
            "--theme-set fonts=comic: unknown value 'comic' for parameter 'fonts'; \
             values: academic, corporate, versatile, contemporary, neutral"
        );
    }

    #[test]
    fn theme_set_malformed_pair_is_error() {
        for pair in ["fonts", "=academic", "fonts="] {
            assert_eq!(
                default_theme_error(&[pair]),
                format!("--theme-set {pair}: expected KEY=VALUE")
            );
        }
    }

    #[test]
    fn theme_set_without_theme_yaml_is_error() {
        let dir = tempfile::tempdir().unwrap();
        let err = Theme::resolve(Some(dir.path()), &sets(&["fonts=corporate"])).unwrap_err();
        let dir = dir.path().canonicalize().unwrap();
        assert_eq!(
            format!("{err:#}"),
            format!(
                "--theme-set fonts=corporate: theme '{}' has no theme.yaml",
                dir.display()
            )
        );
    }

    #[test]
    fn theme_without_theme_yaml_has_empty_namespace() {
        let dir = tempfile::tempdir().unwrap();
        let params = Theme::custom(dir.path()).parameters().unwrap();
        assert!(params.is_empty());
    }

    #[test]
    fn list_values_give_name_object() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(THEME_YAML),
            "parameters:\n  mode:\n    default: light\n    values: [light, dark]\n",
        )
        .unwrap();
        let theme = Theme::resolve(Some(dir.path()), &sets(&["mode=dark"])).unwrap();
        assert_eq!(
            theme.parameters().unwrap()["mode"],
            serde_json::json!({"name": "dark"})
        );
    }

    #[test]
    fn default_not_in_values_is_error() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(THEME_YAML),
            "parameters:\n  mode:\n    default: grey\n    values: [light, dark]\n",
        )
        .unwrap();
        let err = format!("{:#}", Theme::custom(dir.path()).parameters().unwrap_err());
        assert!(
            err.ends_with("parameters.mode: default 'grey' is not in values"),
            "{err}"
        );
    }

    #[test]
    fn malformed_values_error_says_what_is_expected() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(THEME_YAML),
            "parameters:\n  mode:\n    default: light\n    values: 5\n",
        )
        .unwrap();
        let theme = Theme::custom(dir.path());
        let err = format!("{:#}", theme.parameters().unwrap_err());
        assert!(
            err.starts_with(&format!(
                "invalid theme.yaml in theme '{}': parameters.mode: \
                 `values` must be a list of names or a map of name to fields",
                theme.id()
            )),
            "{err}"
        );
    }

    #[cfg(feature = "cli")]
    #[test]
    fn docx_yaml_escapes_font_names() {
        let dir = tempfile::tempdir().unwrap();
        let theme_yaml = Theme::embedded("default")
            .read_text_file(THEME_YAML)
            .unwrap()
            .unwrap()
            .replace("mono: PT Mono", r#"mono: 'A\"B'"#);
        fs::write(dir.path().join(THEME_YAML), theme_yaml).unwrap();
        let docx_yaml = Theme::embedded("default")
            .read_text_file(DOCX_YAML)
            .unwrap()
            .unwrap();
        fs::write(dir.path().join(DOCX_YAML), docx_yaml).unwrap();
        let params = Theme::custom(dir.path()).docx_params().unwrap();
        assert_eq!(params.fonts["mono"], r#"A\"B"#);
    }

    #[test]
    fn mermaid_theme_keeps_init_directive() {
        let mmd = Theme::embedded("default")
            .diagram_themes(DiagramVariant::Light)
            .unwrap()
            .mermaid
            .unwrap();
        assert!(mmd.starts_with("%%{init:"), "{mmd}");
    }

    #[test]
    fn default_theme_has_dark_diagram_themes() {
        let theme = Theme::resolve(None, &sets(&["fonts=corporate"])).unwrap();
        let themes = theme.diagram_themes(DiagramVariant::Dark).unwrap();
        let puml = themes.plantuml.unwrap();
        assert!(
            puml.starts_with("skinparam defaultFontName \"IBM Plex Sans\"\n"),
            "{puml}"
        );
        assert!(puml.contains("\n  BackgroundColor transparent\n"), "{puml}");
        assert!(themes.d2.unwrap().contains("theme-id: 200"));
        let mmd = themes.mermaid.unwrap();
        let json = mmd
            .strip_prefix("%%{init: ")
            .and_then(|rest| rest.strip_suffix("}%%"))
            .unwrap();
        let init: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(init["themeVariables"]["darkMode"], true);
        assert_eq!(init["themeVariables"]["fontFamily"], "IBM Plex Sans");
    }

    #[test]
    fn diagram_themes_use_selected_font_set() {
        let theme = Theme::resolve(None, &sets(&["fonts=corporate"])).unwrap();
        let themes = theme.diagram_themes(DiagramVariant::Light).unwrap();
        assert_eq!(
            themes.plantuml.unwrap(),
            "skinparam defaultFontName \"IBM Plex Sans\"\n\
             skinparam defaultMonospacedFontName \"IBM Plex Mono\""
        );
        assert_eq!(
            themes.mermaid.unwrap(),
            r#"%%{init: {"theme": "base", "themeVariables": {"fontFamily": "IBM Plex Sans"}}}%%"#
        );
        assert!(themes.d2.is_none());
    }

    #[test]
    fn diagram_themes_escape_font_names() {
        let dir = tempfile::tempdir().unwrap();
        let embedded = Theme::embedded("default");
        for name in [THEME_YAML, THEME_PUML, THEME_MMD] {
            let text = embedded.read_text_file(name).unwrap().unwrap();
            let text = text.replace("sans: PT Sans", r#"sans: 'A"B\C'"#);
            fs::write(dir.path().join(name), text).unwrap();
        }
        let themes = Theme::custom(dir.path())
            .diagram_themes(DiagramVariant::Light)
            .unwrap();
        let puml = themes.plantuml.unwrap();
        assert!(
            puml.starts_with(r#"skinparam defaultFontName "A"B\C""#),
            "{puml}"
        );
        let mmd = themes.mermaid.unwrap();
        let json = mmd
            .strip_prefix(r#"%%{init: {"theme": "base", "themeVariables": {"fontFamily": "#)
            .and_then(|rest| rest.strip_suffix("}}}%%"))
            .unwrap();
        assert_eq!(serde_json::from_str::<String>(json).unwrap(), r#"A"B\C"#);
    }

    #[test]
    fn diagram_theme_without_theme_yaml_is_used() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(THEME_PUML),
            "' comment\nskinparam defaultFontName \"Arial\"\n",
        )
        .unwrap();
        assert_eq!(
            Theme::custom(dir.path())
                .diagram_themes(DiagramVariant::Light)
                .unwrap()
                .plantuml
                .unwrap(),
            "skinparam defaultFontName \"Arial\""
        );
    }

    #[test]
    fn diagram_theme_without_theme_yaml_notes_missing_parameters() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(THEME_PUML),
            "skinparam defaultFontName \"{{ theme.fonts.sans }}\"\n",
        )
        .unwrap();
        let err = Theme::custom(dir.path())
            .diagram_themes(DiagramVariant::Light)
            .unwrap_err();
        let message = format!("{err:#}");
        assert!(
            message.contains("the theme has no parameters: theme.yaml is missing or empty"),
            "{message}"
        );
    }

    /// Write `theme.yaml` with the parameter `font` and the three light
    /// diagram theme files to `dir`.
    fn write_light_diagram_themes(dir: &Path) {
        fs::write(
            dir.join(THEME_YAML),
            "parameters:\n  font:\n    default: a\n    values:\n      a: {family: Alpha}\n",
        )
        .unwrap();
        fs::write(
            dir.join(THEME_PUML),
            "' light\nlight {{ theme.font.family }}\n",
        )
        .unwrap();
        fs::write(
            dir.join(THEME_MMD),
            "%% light\nlight {{ theme.font.family }}\n",
        )
        .unwrap();
        fs::write(
            dir.join(THEME_D2),
            "# light\nlight {{ theme.font.family }}\n",
        )
        .unwrap();
    }

    #[test]
    fn dark_diagram_themes_use_dark_files() {
        let dir = tempfile::tempdir().unwrap();
        write_light_diagram_themes(dir.path());
        fs::write(
            dir.path().join(THEME_DARK_PUML),
            "' dark\ndark {{ theme.font.family }}\n",
        )
        .unwrap();
        fs::write(
            dir.path().join(THEME_DARK_MMD),
            "%% dark\ndark {{ theme.font.family }}\n",
        )
        .unwrap();
        fs::write(
            dir.path().join(THEME_DARK_D2),
            "# dark\ndark {{ theme.font.family }}\n",
        )
        .unwrap();
        let theme = Theme::custom(dir.path());

        let light = theme.diagram_themes(DiagramVariant::Light).unwrap();
        assert_eq!(light.plantuml.as_deref(), Some("light Alpha"));
        assert_eq!(light.mermaid.as_deref(), Some("light Alpha"));
        assert_eq!(light.d2.as_deref(), Some("light Alpha"));

        let dark = theme.diagram_themes(DiagramVariant::Dark).unwrap();
        assert_eq!(dark.plantuml.as_deref(), Some("dark Alpha"));
        assert_eq!(dark.mermaid.as_deref(), Some("dark Alpha"));
        assert_eq!(dark.d2.as_deref(), Some("dark Alpha"));
    }

    #[test]
    fn dark_diagram_themes_without_dark_files_are_empty() {
        let dir = tempfile::tempdir().unwrap();
        write_light_diagram_themes(dir.path());
        let theme = Theme::custom(dir.path());

        let dark = theme.diagram_themes(DiagramVariant::Dark).unwrap();
        assert!(dark.plantuml.is_none());
        assert!(dark.mermaid.is_none());
        assert!(dark.d2.is_none());

        let light = theme.diagram_themes(DiagramVariant::Light).unwrap();
        assert!(light.plantuml.is_some());
        assert!(light.mermaid.is_some());
        assert!(light.d2.is_some());
    }

    #[test]
    fn dark_diagram_themes_without_first_file_render_later_files() {
        let dir = tempfile::tempdir().unwrap();
        write_light_diagram_themes(dir.path());
        fs::write(
            dir.path().join(THEME_DARK_MMD),
            "%% dark\ndark {{ theme.font.family }}\n",
        )
        .unwrap();
        fs::write(
            dir.path().join(THEME_DARK_D2),
            "# dark\ndark {{ theme.font.family }}\n",
        )
        .unwrap();
        let theme = Theme::custom(dir.path());

        let dark = theme.diagram_themes(DiagramVariant::Dark).unwrap();
        assert!(dark.plantuml.is_none());
        assert_eq!(dark.mermaid.as_deref(), Some("dark Alpha"));
        assert_eq!(dark.d2.as_deref(), Some("dark Alpha"));
    }

    #[test]
    fn dark_diagram_theme_render_error_names_the_file() {
        let dir = tempfile::tempdir().unwrap();
        write_light_diagram_themes(dir.path());
        fs::write(
            dir.path().join(THEME_DARK_PUML),
            "dark {{ theme.font.family\n",
        )
        .unwrap();
        let err = Theme::custom(dir.path())
            .diagram_themes(DiagramVariant::Dark)
            .unwrap_err();
        let message = format!("{err:#}");
        assert!(message.contains("theme.dark.puml"), "{message}");
    }

    #[test]
    fn dashed_key_is_reachable_in_tera() {
        let theme = Theme::resolve(None, &sets(&["web-fonts=bundled"])).unwrap();
        let mut context = tera::Context::new();
        context.insert("theme", &theme.parameters().unwrap());
        let out = tera::Tera::one_off(
            r#"{{ theme["web-fonts"].name }} {% if theme.fonts.ligatures %}on{% else %}off{% endif %}"#,
            &context,
            false,
        )
        .unwrap();
        assert_eq!(out, "bundled off");
    }

    #[cfg(feature = "cli")]
    #[test]
    fn parameter_assets_are_copied_below_assets() {
        let out = tempfile::tempdir().unwrap();
        let theme = Theme::resolve(None, &sets(&["fonts=corporate", "web-fonts=bundled"])).unwrap();
        theme.copy_parameter_assets_to(out.path()).unwrap();
        let dir = out.path().join("assets/fonts/corporate");
        assert!(dir.join("sans-400-normal.ttf").is_file());
        assert!(dir.join("LICENSE-ibm-plex-sans.txt").is_file());
        assert!(!out.path().join("assets/fonts/academic").exists());
    }

    #[cfg(feature = "cli")]
    #[test]
    fn cdn_web_fonts_copy_no_assets() {
        let out = tempfile::tempdir().unwrap();
        Theme::embedded("default")
            .copy_parameter_assets_to(out.path())
            .unwrap();
        assert!(!out.path().join("assets").exists());
    }

    #[cfg(feature = "cli")]
    #[test]
    fn parameter_asset_outside_theme_is_error() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(THEME_YAML),
            "parameters:\n  x:\n    default: a\n    values:\n      a: {assets: [\"../secret\"]}\n",
        )
        .unwrap();
        let out = tempfile::tempdir().unwrap();
        assert!(Theme::custom(dir.path())
            .copy_parameter_assets_to(out.path())
            .is_err());
    }

    #[cfg(feature = "cli")]
    #[test]
    fn empty_parameter_asset_path_is_error() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(THEME_YAML),
            "parameters:\n  x:\n    default: a\n    values:\n      a: {assets: [\"\"]}\n",
        )
        .unwrap();
        let out = tempfile::tempdir().unwrap();
        assert!(Theme::custom(dir.path())
            .copy_parameter_assets_to(out.path())
            .is_err());
        assert!(!out.path().join("assets").join(THEME_YAML).exists());
    }

    #[test]
    #[cfg(feature = "cli")]
    fn embedded_fonts_are_copied_by_path() {
        let out = tempfile::tempdir().unwrap();
        let copy = |rel: &str, target: &str| {
            super::copy_embedded_fonts("default", Path::new(rel), &out.path().join(target)).unwrap()
        };
        assert!(copy("corporate", "set"));
        assert_eq!(fs::read_dir(out.path().join("set")).unwrap().count(), 13);
        assert!(copy("corporate/sans-400-normal.ttf", "file.ttf"));
        assert!(out.path().join("file.ttf").is_file());
        assert!(!copy("corp", "missing"));
        assert!(!copy("corporate/no.ttf", "missing"));
        assert!(!out.path().join("missing").exists());
    }

    #[cfg(feature = "cli")]
    #[test]
    fn embedded_font_dir_has_font_sets() {
        // The path `<set>/<file>` and the hash of each font and licence file.
        fn font_files(root: &Path) -> BTreeMap<PathBuf, blake3::Hash> {
            let mut files = BTreeMap::new();
            for set in fs::read_dir(root).unwrap().map(|entry| entry.unwrap()) {
                if !set.path().is_dir() {
                    continue;
                }
                for file in fs::read_dir(set.path()).unwrap() {
                    let path = file.unwrap().path();
                    let name = path.file_name().unwrap().to_str().unwrap();
                    if path.is_file() && !name.starts_with('.') && !name.starts_with("Cargo.") {
                        let hash = blake3::hash(&fs::read(&path).unwrap());
                        files.insert(Path::new(&set.file_name()).join(name), hash);
                    }
                }
            }
            files
        }

        let fonts = Theme::embedded("default").font_dir().unwrap().unwrap();
        for set in [
            "academic",
            "corporate",
            "versatile",
            "contemporary",
            "neutral",
        ] {
            assert!(
                fonts
                    .path()
                    .join(set)
                    .join("serif-400-normal.ttf")
                    .is_file(),
                "{set}"
            );
        }
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("theme-fonts/default");
        assert_eq!(font_files(fonts.path()), font_files(&packages));
        let path = fonts.path().to_path_buf();
        drop(fonts);
        assert!(!path.exists());
    }

    #[cfg(feature = "cli")]
    #[test]
    fn custom_font_dir_is_theme_fonts() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Theme::custom(dir.path()).font_dir().unwrap().is_none());
        fs::create_dir(dir.path().join("fonts")).unwrap();
        let fonts = Theme::custom(dir.path()).font_dir().unwrap().unwrap();
        assert_eq!(fonts.path(), dir.path().join("fonts"));
    }

    #[cfg(feature = "cli")]
    #[test]
    fn embedded_themes_have_docx_params() {
        for name in EMBEDDED_THEME_NAMES {
            let theme = Theme::embedded(name);
            assert_eq!(theme.docx_yaml().unwrap().1, default_docx_yaml(), "{name}");
            let params = theme.docx_params().unwrap();
            let ids: Vec<_> = REQUIRED_STYLES
                .iter()
                .chain(OPTIONAL_DOCX_STYLE_IDS)
                .collect();
            for id in &ids {
                assert!(params.styles.contains_key(**id), "{name}: {id}");
            }
            assert_eq!(params.styles.len(), ids.len(), "{name}");
            for role in ["body", "heading", "mono"] {
                assert!(params.fonts.contains_key(role), "{name}: {role}");
            }
        }
    }

    #[cfg(feature = "cli")]
    #[test]
    fn default_docx_params_match_template() {
        let params = Theme::embedded("default").docx_params().unwrap();
        let accent = Rgb([0x0F, 0x4C, 0x81]);
        let accent_rule = Border {
            width: EighthPoints(4),
            color: accent,
            space: BorderSpace(1),
        };

        let m = &params.page.margins;
        assert_eq!(
            [m.top, m.bottom, m.left, m.right, m.header, m.footer],
            [1134, 1134, 1134, 567, 851, 992].map(Twips)
        );
        assert_eq!(params.logo.title_height, Twips(1134));
        assert_eq!(params.logo.header_height, Twips(210));
        let c = &params.table.cell_margins;
        assert_eq!(
            [c.top, c.bottom, c.left, c.right],
            [0, 0, 10, 10].map(Twips)
        );
        assert_eq!(params.table.border.width, EighthPoints(2));
        assert_eq!(params.table.border.color, Rgb([0, 0, 0]));
        assert_eq!(params.table.header.fill, Rgb([0xF2, 0xF2, 0xF2]));
        assert_eq!(params.lists.indent, Twips(720));
        assert_eq!(params.lists.hanging, Twips(360));

        let normal = &params.styles["Normal"];
        assert_eq!(normal.font.as_deref(), Some("PT Sans"));
        assert_eq!(normal.size.map(|s| s.0), Some(22));
        assert_eq!(normal.after, Some(Twips(120)));
        assert_eq!(normal.line, Some(LineSpacing::Auto(240)));

        let h1 = &params.styles["Heading1"];
        assert_eq!(h1.based_on.as_deref(), Some("Normal"));
        assert_eq!(h1.font.as_deref(), Some("PT Sans"));
        assert_eq!(h1.size.map(|s| s.0), Some(56));
        assert_eq!(h1.bold, Some(true));
        assert_eq!(h1.color, Some(accent));
        assert_eq!(h1.before, Some(Twips(360)));
        assert_eq!(h1.borders.bottom, Some(accent_rule));

        let toc3 = &params.styles["TOC3"];
        assert_eq!(toc3.indent, Some(Twips(400)));
        assert_eq!(toc3.line, Some(LineSpacing::Auto(276)));
        assert_eq!(toc3.snap_to_grid, Some(false));

        let title = &params.styles["Title"];
        assert_eq!(title.char_spacing.map(|s| s.0), Some(-10));
        assert_eq!(title.kern.map(|k| k.0), Some(28));
        assert_eq!(title.borders.bottom, Some(accent_rule));

        let code = &params.styles["CodeBlock"];
        assert_eq!(code.font.as_deref(), Some("PT Mono"));
        assert_eq!(code.contextual_spacing, Some(true));
        let code_border = |space| Border {
            width: EighthPoints(4),
            color: Rgb([0xD9, 0xD9, 0xD9]),
            space: BorderSpace(space),
        };
        assert_eq!(code.borders.top, Some(code_border(1)));
        assert_eq!(code.borders.bottom, Some(code_border(1)));
        assert_eq!(code.borders.left, Some(code_border(4)));
        assert_eq!(code.borders.right, Some(code_border(4)));

        assert_eq!(params.styles["Caption"].size.map(|s| s.0), Some(18));
    }

    #[cfg(feature = "cli")]
    #[test]
    fn custom_theme_without_docx_yaml_uses_default() {
        let dir = tempfile::tempdir().unwrap();
        let theme = Theme::custom(dir.path());
        let params = theme.docx_params().unwrap();
        assert_eq!(params.styles["Heading1"].size.map(|s| s.0), Some(56));
    }

    #[cfg(unix)]
    #[cfg(feature = "cli")]
    #[test]
    fn custom_theme_broken_docx_yaml_symlink_is_error() {
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(dir.path().join("missing.yaml"), dir.path().join(DOCX_YAML))
            .unwrap();
        let theme = Theme::custom(dir.path());
        assert!(theme.docx_params().is_err());
    }

    #[cfg(feature = "cli")]
    #[test]
    fn custom_theme_docx_yaml_is_used() {
        let dir = tempfile::tempdir().unwrap();
        let text = default_docx_yaml().replace("  mono: \"PT Mono\"", "  mono: Courier New");
        fs::write(dir.path().join(DOCX_YAML), text).unwrap();
        let params = Theme::custom(dir.path()).docx_params().unwrap();
        assert_eq!(params.fonts["mono"], "Courier New");
    }

    #[cfg(feature = "cli")]
    #[test]
    fn invalid_custom_docx_yaml_names_theme_and_key() {
        let dir = tempfile::tempdir().unwrap();
        let text = default_docx_yaml().replacen("before: 18pt", "before: 18", 1);
        fs::write(dir.path().join(DOCX_YAML), text).unwrap();
        let theme = Theme::custom(dir.path());
        let err = format!("{:#}", theme.docx_params().unwrap_err());
        let context = format!("invalid docx.yaml in theme '{}'", theme.id());
        assert!(err.starts_with(&context), "{err}");
        assert!(
            err.contains("styles.Heading1.before: missing unit"),
            "{err}"
        );
    }

    #[cfg(feature = "cli")]
    #[test]
    fn custom_docx_yaml_rejects_table_header_bold() {
        let dir = tempfile::tempdir().unwrap();
        let text = default_docx_yaml().replacen(
            "  header: {fill: code_fill}",
            "  header: {bold: true, fill: code_fill}",
            1,
        );
        fs::write(dir.path().join(DOCX_YAML), text).unwrap();
        let theme = Theme::custom(dir.path());
        let err = format!("{:#}", theme.docx_params().unwrap_err());
        assert!(err.contains("table.header: unknown field `bold`"), "{err}");
    }

    /// Gives the error of a custom theme whose `docx.yaml` is the default
    /// file without the styles `ids`.
    #[cfg(feature = "cli")]
    fn error_without_styles(ids: &[&str]) -> (Theme, String) {
        let dir = tempfile::tempdir().unwrap();
        let yaml = default_docx_yaml();
        let mut text = String::new();
        let mut skip = false;
        for line in yaml.lines() {
            if line.starts_with("  ") && !line.starts_with("   ") {
                skip = ids.iter().any(|id| line == format!("  {id}:"));
            }
            if !skip {
                text.push_str(line);
                text.push('\n');
            }
        }
        fs::write(dir.path().join(DOCX_YAML), text).unwrap();
        let theme = Theme::custom(dir.path());
        let err = format!("{:#}", theme.docx_params().unwrap_err());
        (theme, err)
    }

    #[cfg(feature = "cli")]
    #[test]
    fn custom_docx_yaml_without_required_styles_names_them() {
        let (theme, err) = error_without_styles(&["CodeBlock", "Hyperlink"]);
        assert_eq!(
            err,
            format!(
                "invalid docx.yaml in theme '{}': styles: missing styles 'CodeBlock', 'Hyperlink'",
                theme.id()
            )
        );
    }

    #[cfg(feature = "cli")]
    #[test]
    fn custom_docx_yaml_without_normal_names_all_missing_styles() {
        let (theme, err) = error_without_styles(&["Normal", "CodeBlock"]);
        assert_eq!(
            err,
            format!(
                "invalid docx.yaml in theme '{}': styles: missing styles 'Normal', 'CodeBlock'",
                theme.id()
            )
        );
    }

    #[cfg(feature = "cli")]
    #[test]
    fn export_embedded_theme_writes_docx_yaml() {
        let dir = tempfile::tempdir().unwrap();
        for name in EMBEDDED_THEME_NAMES {
            let target = dir.path().join(name);
            Theme::embedded(name).export_to(&target).unwrap();
            let expected = Theme::embedded(name)
                .read_bytes_file(DOCX_YAML)
                .unwrap()
                .unwrap();
            assert_eq!(fs::read(target.join(DOCX_YAML)).unwrap(), expected);
        }
    }

    #[cfg(feature = "cli")]
    #[test]
    fn export_with_theme_set_writes_defaults() {
        let out = tempfile::tempdir().unwrap();
        let target = out.path().join("theme");
        let theme = Theme::resolve(None, &sets(&["fonts=neutral", "fonts=corporate"])).unwrap();
        theme.export_to(&target).unwrap();

        let original = Theme::embedded("default")
            .read_text_file(THEME_YAML)
            .unwrap()
            .unwrap();
        let exported = fs::read_to_string(target.join(THEME_YAML)).unwrap();
        let changed: Vec<_> = original
            .lines()
            .zip(exported.lines())
            .filter(|(a, b)| a != b)
            .collect();
        assert_eq!(
            changed,
            [("    default: academic", "    default: corporate")]
        );
        assert_eq!(original.lines().count(), exported.lines().count());

        let params = Theme::resolve(Some(&target), &[])
            .unwrap()
            .parameters()
            .unwrap();
        assert_eq!(params["fonts"]["name"], "corporate");
        assert_eq!(params["web-fonts"]["name"], "cdn");
        assert!(target.join("fonts/corporate/sans-400-normal.ttf").is_file());
    }

    #[cfg(feature = "cli")]
    #[test]
    fn export_custom_theme_with_theme_set_keeps_comments() {
        let src = tempfile::tempdir().unwrap();
        let text = "# Head\r\nparameters:\r\n  # Mode.\r\n  mode:\r\n    values:\r\n      \
                    default: {}\r\n      dark: {}\r\n    default: default # the mode\r\n  \
                    size:\r\n    default: s\r\n    values: [s, m]\r\n";
        fs::write(src.path().join(THEME_YAML), text).unwrap();
        let out = tempfile::tempdir().unwrap();
        let target = out.path().join("theme");
        Theme::resolve(Some(src.path()), &sets(&["mode=dark"]))
            .unwrap()
            .export_to(&target)
            .unwrap();
        assert_eq!(
            fs::read_to_string(target.join(THEME_YAML)).unwrap(),
            text.replace("default: default #", "default: dark #")
        );
    }

    #[cfg(feature = "cli")]
    #[test]
    fn export_with_theme_set_needs_default_line() {
        let src = tempfile::tempdir().unwrap();
        fs::write(
            src.path().join(THEME_YAML),
            "parameters:\n  mode: {default: light, values: [light, dark]}\n",
        )
        .unwrap();
        let out = tempfile::tempdir().unwrap();
        let target = out.path().join("theme");
        let theme = Theme::resolve(Some(src.path()), &sets(&["mode=dark"])).unwrap();
        let err = format!("{:#}", theme.export_to(&target).unwrap_err());
        assert_eq!(
            err,
            format!(
                "invalid theme.yaml in theme '{}': parameters.mode: \
                 found no `default:` line to set the value 'dark'",
                theme.id()
            )
        );
        assert!(!target.exists());
    }

    #[cfg(feature = "cli")]
    #[test]
    fn export_custom_theme_adds_default_docx_yaml() {
        let src = tempfile::tempdir().unwrap();
        fs::write(src.path().join("style.css"), "body {}").unwrap();
        let out = tempfile::tempdir().unwrap();
        let target = out.path().join("theme");
        Theme::custom(src.path()).export_to(&target).unwrap();
        assert_eq!(
            fs::read_to_string(target.join(DOCX_YAML)).unwrap(),
            default_docx_yaml()
        );
        assert!(target.join("style.css").exists());
    }

    #[cfg(feature = "cli")]
    #[test]
    fn export_custom_theme_keeps_its_docx_yaml() {
        let src = tempfile::tempdir().unwrap();
        fs::write(src.path().join(DOCX_YAML), "custom").unwrap();
        let out = tempfile::tempdir().unwrap();
        let target = out.path().join("theme");
        Theme::custom(src.path()).export_to(&target).unwrap();
        assert_eq!(
            fs::read_to_string(target.join(DOCX_YAML)).unwrap(),
            "custom"
        );
    }

    #[cfg(feature = "cli")]
    #[test]
    fn export_custom_theme_keeps_dark_diagram_themes() {
        let src = tempfile::tempdir().unwrap();
        let text = "%% dark\n%%{init: {\"theme\": \"dark\"}}%%\n{{ theme.font.family }}\n";
        fs::write(src.path().join(THEME_DARK_MMD), text).unwrap();
        let out = tempfile::tempdir().unwrap();
        let target = out.path().join("theme");
        Theme::custom(src.path()).export_to(&target).unwrap();
        assert_eq!(
            fs::read(target.join(THEME_DARK_MMD)).unwrap(),
            text.as_bytes()
        );
    }

    #[cfg(feature = "cli")]
    #[test]
    fn multipage_template_scrolls_sidebar_to_current_page() {
        let template = Theme::embedded(EMBEDDED_DEFAULT_THEME)
            .template_for(crate::cli::OutputFormat::HtmlMulti)
            .unwrap();
        let start = template.find("var currentLi = nav.querySelector('li.current');");
        let script = &template[start.unwrap()..];
        let script = &script[..script.find("</script>").unwrap()];
        assert!(
            script.contains("currentLink.scrollIntoView({ block: 'nearest' })"),
            "{script}"
        );
    }

    #[test]
    fn default_labels_have_every_key_in_each_language() {
        let theme = Theme::embedded(EMBEDDED_DEFAULT_THEME);
        let file = theme.labels_file().unwrap().unwrap();
        let tags: Vec<&str> = file.keys().map(String::as_str).collect();
        assert_eq!(tags, ["en", "es", "ru"]);
        let english = theme.labels("en").unwrap();
        for tag in ["es", "ru"] {
            assert_eq!(file[tag].len(), file["en"].len(), "{tag}");
            let labels = theme.labels(tag).unwrap();
            assert_ne!(labels.note, english.note, "{tag}");
        }
    }

    #[test]
    fn default_labels_follow_the_language() {
        let theme = Theme::embedded(EMBEDDED_DEFAULT_THEME);
        assert_eq!(theme.labels("en-US").unwrap().note, "Note");
        let ru = theme.labels("ru-RU").unwrap();
        assert_eq!(
            [ru.note.as_str(), ru.table.as_str()],
            ["Примечание", "Таблица"]
        );
        assert_eq!(ru.caption_separator, ". ");
        assert_eq!(theme.labels("es").unwrap().warning, "Advertencia");
        assert_eq!(theme.labels("de").unwrap().note, "Note");
    }

    #[test]
    fn custom_theme_without_labels_yaml_uses_default() {
        let dir = tempfile::tempdir().unwrap();
        let theme = Theme::custom(dir.path());
        assert_eq!(theme.labels("ru").unwrap().note, "Примечание");
    }

    #[test]
    fn custom_theme_labels_replace_some_keys() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(LABELS_YAML),
            "ru:\n  note: Заметка\nde:\n  note: Hinweis\n",
        )
        .unwrap();
        let theme = Theme::custom(dir.path());
        let ru = theme.labels("ru").unwrap();
        assert_eq!([ru.note.as_str(), ru.tip.as_str()], ["Заметка", "Совет"]);
        let de = theme.labels("de-DE").unwrap();
        assert_eq!([de.note.as_str(), de.tip.as_str()], ["Hinweis", "Tip"]);
    }

    #[test]
    fn invalid_custom_labels_yaml_names_theme_and_key() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(LABELS_YAML), "ru:\n  notes: x\n").unwrap();
        let err = format!("{:#}", Theme::custom(dir.path()).labels("ru").unwrap_err());
        assert!(err.starts_with("invalid labels.yaml in theme '"), "{err}");
        assert!(err.contains("ru.notes: unknown label"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn custom_theme_broken_labels_yaml_symlink_is_error() {
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(
            dir.path().join("missing.yaml"),
            dir.path().join(LABELS_YAML),
        )
        .unwrap();
        let theme = Theme::custom(dir.path());
        assert!(theme.labels("en").is_err());
    }
}
