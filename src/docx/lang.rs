//! Caption words for the DOCX renderer.
//!
//! The language of the document, from [`crate::lang::document_lang`], sets
//! the words of the captions.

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
