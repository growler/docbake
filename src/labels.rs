//! The words that docbake adds to the output: the admonition titles, the
//! caption words, and the fixed text of the templates.
//!
//! The theme file `labels.yaml` maps a language tag to the labels of the
//! language. For each key, [`resolve`] uses the first value that it finds
//! in this order: the theme file with the full tag, the theme file with the
//! primary subtag, the default file with the full tag, the default file
//! with the primary subtag, and the default file with `en`. The default
//! file is the `labels.yaml` of the embedded default theme. It has a value
//! for each key in `en`.

use std::collections::BTreeMap;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::lang::is_language_tag;

/// The labels of one language. Each field is a key of `labels.yaml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Labels {
    pub note: String,
    pub warning: String,
    pub important: String,
    pub caution: String,
    pub tip: String,
    pub related: String,
    pub table: String,
    pub figure: String,
    pub listing: String,
    pub caption_separator: String,
    pub contents: String,
    pub version: String,
    pub on_this_page: String,
    pub previous: String,
    pub next: String,
    pub search: String,
    pub no_results: String,
}

/// The keys of [`Labels`].
const KEYS: &[&str] = &[
    "note",
    "warning",
    "important",
    "caution",
    "tip",
    "related",
    "table",
    "figure",
    "listing",
    "caption_separator",
    "contents",
    "version",
    "on_this_page",
    "previous",
    "next",
    "search",
    "no_results",
];

/// The language used when no file has labels for the document language.
pub(crate) const FALLBACK_LANG: &str = "en";

/// A parsed `labels.yaml`: the labels of each language tag, by key.
pub type LabelsFile = BTreeMap<String, BTreeMap<String, String>>;

impl Labels {
    /// Gives the default title of the admonition type `adm_type`. The
    /// types are `note`, `warning`, `important`, `caution`, `tip`, and
    /// `related`. Another type gives the title of `note`.
    pub fn admonition(&self, adm_type: &str) -> &str {
        match adm_type {
            "warning" => &self.warning,
            "important" => &self.important,
            "caution" => &self.caution,
            "tip" => &self.tip,
            "related" => &self.related,
            _ => &self.note,
        }
    }
}

/// Parses the text of a `labels.yaml` file. Each top-level key must be a
/// valid language tag, and each label key must be a field of [`Labels`]
/// with text that is not empty.
pub fn parse(text: &str) -> Result<LabelsFile> {
    let file: LabelsFile = serde_yaml::from_str(text)?;
    for (tag, labels) in &file {
        if !is_language_tag(tag) {
            bail!("'{tag}' is not a valid language tag");
        }
        for (key, text) in labels {
            if !KEYS.contains(&key.as_str()) {
                bail!("{tag}.{key}: unknown label; labels: {}", KEYS.join(", "));
            }
            if text.is_empty() {
                bail!("{tag}.{key}: the label is empty");
            }
        }
    }
    Ok(file)
}

/// Gives the labels of the language tag `lang` from the theme file `theme`
/// and the default file `default`, and true when one of the two files
/// has labels for the full tag or the primary subtag of `lang`.
pub fn resolve(
    lang: &str,
    theme: Option<&LabelsFile>,
    default: &LabelsFile,
) -> Result<(Labels, bool)> {
    let primary = lang.split('-').next().unwrap_or_default();
    let language_sets: Vec<&BTreeMap<String, String>> = [
        theme.and_then(|file| find(file, lang)),
        theme.and_then(|file| find(file, primary)),
        find(default, lang),
        find(default, primary),
    ]
    .into_iter()
    .flatten()
    .collect();
    let found = !language_sets.is_empty();
    let sets = language_sets
        .into_iter()
        .chain(find(default, FALLBACK_LANG));

    let mut map = JsonMap::new();
    for set in sets {
        for (key, text) in set {
            map.entry(key.clone())
                .or_insert_with(|| JsonValue::String(text.clone()));
        }
    }
    let labels = serde_json::from_value(JsonValue::Object(map))
        .context("the default labels.yaml has no value for a label in 'en'")?;
    Ok((labels, found))
}

/// The `labels.yaml` of the embedded default theme.
const DEFAULT_LABELS: &str = include_str!("../themes/default/labels.yaml");

/// The labels of `en` from the `labels.yaml` of the embedded default theme.
pub fn english() -> Labels {
    let default = parse(DEFAULT_LABELS).expect("the embedded default labels.yaml is valid");
    let (labels, _) = resolve("en", None, &default)
        .expect("the embedded default labels.yaml has a value for each label in 'en'");
    labels
}

/// Gives the labels of the language tag `tag` in `file`. The tags are
/// compared without case.
fn find<'a>(file: &'a LabelsFile, tag: &str) -> Option<&'a BTreeMap<String, String>> {
    file.iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(tag))
        .map(|(_, labels)| labels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(text: &str) -> LabelsFile {
        parse(text).unwrap()
    }

    /// A default file with all keys in `en`, `ru` and `pt-BR`.
    fn default_file() -> LabelsFile {
        let mut text = String::new();
        for (tag, prefix) in [("en", "en"), ("ru", "ru"), ("pt-BR", "br")] {
            text.push_str(&format!("{tag}:\n"));
            for key in KEYS {
                text.push_str(&format!("  {key}: {prefix}-{key}\n"));
            }
        }
        file(&text)
    }

    #[test]
    fn keys_are_the_fields_of_labels() {
        let (labels, _) = resolve("en", None, &default_file()).unwrap();
        let value = serde_json::to_value(&labels).unwrap();
        let fields: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let mut keys = KEYS.to_vec();
        keys.sort_unstable();
        let mut fields = fields;
        fields.sort_unstable();
        assert_eq!(fields, keys);
    }

    #[test]
    fn full_tag_comes_before_primary_subtag() {
        let theme = file("pt:\n  note: theme-pt\n  tip: theme-pt\npt-BR:\n  note: theme-br\n");
        let (labels, found) = resolve("pt-BR", Some(&theme), &default_file()).unwrap();
        assert!(found);
        assert_eq!(labels.note, "theme-br");
        assert_eq!(labels.tip, "theme-pt");
        assert_eq!(labels.warning, "br-warning");
    }

    #[test]
    fn theme_comes_before_default() {
        let theme = file("ru:\n  note: theme-ru\n");
        let (labels, found) = resolve("ru-RU", Some(&theme), &default_file()).unwrap();
        assert!(found);
        assert_eq!(labels.note, "theme-ru");
        assert_eq!(labels.tip, "ru-tip");
    }

    #[test]
    fn default_full_tag_comes_before_theme_fallback() {
        // The theme has only `en`; the default has `pt-BR`.
        let theme = file("en:\n  note: theme-en\n");
        let (labels, found) = resolve("pt-BR", Some(&theme), &default_file()).unwrap();
        assert!(found);
        assert_eq!(labels.note, "br-note");
    }

    #[test]
    fn unknown_language_gives_default_english() {
        let theme = file("en:\n  note: theme-en\n");
        let (labels, found) = resolve("de-CH", Some(&theme), &default_file()).unwrap();
        assert!(!found);
        assert_eq!(labels.note, "en-note");
        assert_eq!(labels.no_results, "en-no_results");
    }

    #[test]
    fn tags_compare_without_case() {
        let (labels, found) = resolve("RU", None, &default_file()).unwrap();
        assert!(found);
        assert_eq!(labels.note, "ru-note");
        let (labels, _) = resolve("pt-br", None, &default_file()).unwrap();
        assert_eq!(labels.note, "br-note");
    }

    #[test]
    fn unknown_key_is_an_error() {
        let err = parse("ru:\n  notes: x\n").unwrap_err().to_string();
        assert!(
            err.starts_with("ru.notes: unknown label; labels: note, "),
            "{err}"
        );
    }

    #[test]
    fn invalid_language_tag_is_an_error() {
        let err = parse("ru_RU:\n  note: x\n").unwrap_err().to_string();
        assert_eq!(err, "'ru_RU' is not a valid language tag");
    }

    #[test]
    fn value_that_is_not_text_is_an_error() {
        let err = parse("ru:\n  note:\n").unwrap_err().to_string();
        assert_eq!(err, "ru.note: the label is empty");
        assert!(parse("ru:\n  note: [a]\n").is_err());
    }

    #[test]
    fn default_without_english_key_is_an_error() {
        let default = file("en:\n  note: Note\n");
        let err = resolve("en", None, &default).unwrap_err().to_string();
        assert_eq!(
            err,
            "the default labels.yaml has no value for a label in 'en'"
        );
    }

    #[test]
    fn admonition_titles() {
        let (labels, _) = resolve("ru", None, &default_file()).unwrap();
        for adm_type in crate::html::ADMONITION_TYPES {
            assert_eq!(labels.admonition(adm_type), format!("ru-{adm_type}"));
        }
        assert_eq!(labels.admonition("unknown"), "ru-note");
    }

    #[test]
    fn english_equals_the_en_labels_of_the_default_theme() {
        let expected = crate::theme::Theme::embedded(crate::theme::EMBEDDED_DEFAULT_THEME)
            .labels("en")
            .unwrap();
        assert_eq!(english(), expected);
    }
}
