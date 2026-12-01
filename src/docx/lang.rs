//! Document language for the DOCX renderer.
//!
//! The front matter key `lang` sets the language tag of the document. The
//! language also sets the words of the captions. The tag must be a valid
//! language tag, as [`crate::lang`] defines.

use anyhow::{bail, Result};
use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::lang::is_language_tag;

/// The language tag when the front matter has no `lang`.
pub(super) const DEFAULT_LANG: &str = "en";

/// The words before the caption number and the text between the number
/// and the caption text.
pub(super) struct CaptionLabels {
    pub table: &'static str,
    pub figure: &'static str,
    pub listing: &'static str,
    pub separator: &'static str,
}

static RUSSIAN_CAPTION_LABELS: CaptionLabels = CaptionLabels {
    table: "Таблица",
    figure: "Рисунок",
    listing: "Листинг",
    separator: ". ",
};

static ENGLISH_CAPTION_LABELS: CaptionLabels = CaptionLabels {
    table: "Table",
    figure: "Figure",
    listing: "Listing",
    separator: ": ",
};

/// Gives the document language tag from the metadata. An absent or null
/// `lang` gives `en`. A valid tag is given as written.
pub(super) fn document_lang(metadata: &JsonMap<String, JsonValue>) -> Result<&str> {
    match metadata.get("lang") {
        None | Some(JsonValue::Null) => Ok(DEFAULT_LANG),
        Some(JsonValue::String(tag)) if is_language_tag(tag) => Ok(tag),
        Some(JsonValue::String(tag)) => bail!("lang: invalid language tag '{tag}'"),
        Some(_) => bail!("lang: the language tag must be a string"),
    }
}

/// Gives the caption labels of the language tag `lang`. The primary
/// subtag `ru` in any case gives the Russian labels. All other tags give
/// the English labels.
pub(super) fn caption_labels(lang: &str) -> &'static CaptionLabels {
    let primary = lang.split('-').next().unwrap_or_default();
    if primary.eq_ignore_ascii_case("ru") {
        &RUSSIAN_CAPTION_LABELS
    } else {
        &ENGLISH_CAPTION_LABELS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn lang_of(value: Option<JsonValue>) -> Result<String> {
        let mut metadata = JsonMap::new();
        if let Some(value) = value {
            metadata.insert("lang".to_string(), value);
        }
        document_lang(&metadata).map(str::to_string)
    }

    #[test]
    fn valid_tags() {
        for tag in ["EN-us", "zh-Hant-TW"] {
            assert_eq!(lang_of(Some(json!(tag))).unwrap(), tag);
        }
    }

    #[test]
    fn invalid_tags() {
        for tag in ["ru_RU", "i-klingon"] {
            let err = lang_of(Some(json!(tag))).unwrap_err().to_string();
            assert!(err.starts_with("lang: invalid language tag"), "{err}");
        }
    }

    #[test]
    fn absent_or_null_gives_default() {
        assert_eq!(lang_of(None).unwrap(), "en");
        assert_eq!(lang_of(Some(JsonValue::Null)).unwrap(), "en");
    }

    #[test]
    fn non_string_is_an_error() {
        for value in [json!(1), json!(true), json!(["en"])] {
            let err = lang_of(Some(value)).unwrap_err().to_string();
            assert_eq!(err, "lang: the language tag must be a string");
        }
    }

    #[test]
    fn caption_labels_follow_primary_subtag() {
        for (tag, table, separator) in [
            ("en", "Table", ": "),
            ("ru", "Таблица", ". "),
            ("ru-RU", "Таблица", ". "),
            ("RU", "Таблица", ". "),
            ("de", "Table", ": "),
        ] {
            let labels = caption_labels(tag);
            assert_eq!(labels.table, table, "{tag}");
            assert_eq!(labels.separator, separator, "{tag}");
        }
        let ru = caption_labels("ru");
        assert_eq!([ru.figure, ru.listing], ["Рисунок", "Листинг"]);
        let en = caption_labels("en");
        assert_eq!([en.figure, en.listing], ["Figure", "Listing"]);
    }
}
