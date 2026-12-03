//! Language set of `build`: several root documents, one for each language.
//!
//! Each language builds into `<output>/<code>/`. The code is the primary
//! subtag of the `lang` front matter key, in lower case. The template of
//! each page gets the links to the same page in the other languages.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// One language of a language set.
pub(crate) struct Language {
    /// Primary subtag of the language tag, in lower case. It is also the
    /// output subdirectory of the language.
    pub code: String,
    /// The language tag as written in the front matter.
    pub tag: String,
    /// Output paths of the pages, relative to the language directory. The
    /// first path is the root page.
    pub pages: Vec<PathBuf>,
}

/// The language of the current build in a language set.
#[derive(Clone, Copy)]
pub(crate) struct CurrentLanguage<'a> {
    pub languages: &'a [Language],
    pub index: usize,
}

/// Template entry of one language.
#[derive(Debug, Serialize)]
pub(crate) struct LanguageLink {
    code: String,
    tag: String,
    label: String,
    /// Relative link from the current page to the page of this language.
    href: String,
    current: bool,
    /// True when this language has a page with the same path. False when
    /// `href` goes to the root page of this language.
    exact: bool,
}

/// Gives the language code of a language tag.
pub(crate) fn language_code(tag: &str) -> String {
    tag.split('-').next().unwrap_or(tag).to_ascii_lowercase()
}

impl CurrentLanguage<'_> {
    pub(crate) fn code(&self) -> &str {
        &self.languages[self.index].code
    }

    /// Gives the link of each language for the page at `page`, relative to
    /// the directory of the current language.
    pub(crate) fn links(&self, page: &Path) -> Vec<LanguageLink> {
        let depth = page.parent().map_or(0, |p| p.components().count());
        let up = "../".repeat(depth + 1);
        self.languages
            .iter()
            .enumerate()
            .map(|(index, language)| {
                let exact = language.pages.iter().any(|p| p == page);
                let target = if exact { page } else { &language.pages[0] };
                LanguageLink {
                    code: language.code.clone(),
                    tag: language.tag.clone(),
                    label: language.code.to_ascii_uppercase(),
                    href: format!("{up}{}/{}", language.code, url_path(target)),
                    current: index == self.index,
                    exact,
                }
            })
            .collect()
    }
}

/// Gives the page at the output root that redirects to the root page of
/// the first language.
pub(crate) fn redirect_html(languages: &[Language]) -> String {
    let first = &languages[0];
    let target = crate::html::html_escape(&format!("{}/{}", first.code, url_path(&first.pages[0])));
    format!(
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\" />\n\
         <meta http-equiv=\"refresh\" content=\"0; url={target}\" />\n\
         <title>{target}</title>\n</head>\n<body>\n\
         <p><a href=\"{target}\">{target}</a></p>\n</body>\n</html>\n"
    )
}

fn url_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{language_code, redirect_html, CurrentLanguage, Language};

    fn language(code: &str, tag: &str, pages: &[&str]) -> Language {
        Language {
            code: code.to_string(),
            tag: tag.to_string(),
            pages: pages.iter().map(PathBuf::from).collect(),
        }
    }

    #[test]
    fn code_is_primary_subtag_in_lower_case() {
        assert_eq!(language_code("en-US"), "en");
        assert_eq!(language_code("ES"), "es");
        assert_eq!(language_code("zh-Hant-TW"), "zh");
    }

    #[test]
    fn links_go_to_same_page_or_root_page() {
        let languages = [
            language("en", "en-US", &["index.html", "a/roadmap.html"]),
            language("ru", "ru-RU", &["index.html"]),
        ];
        let current = CurrentLanguage {
            languages: &languages,
            index: 0,
        };
        let links = serde_json::to_value(current.links(Path::new("a/roadmap.html"))).unwrap();
        assert_eq!(
            links,
            serde_json::json!([
                {"code": "en", "tag": "en-US", "label": "EN",
                 "href": "../../en/a/roadmap.html", "current": true, "exact": true},
                {"code": "ru", "tag": "ru-RU", "label": "RU",
                 "href": "../../ru/index.html", "current": false, "exact": false},
            ])
        );
        let links = serde_json::to_value(current.links(Path::new("index.html"))).unwrap();
        assert_eq!(links[1]["href"], "../ru/index.html");
        assert_eq!(links[1]["exact"], true);
    }

    #[test]
    fn redirect_goes_to_root_page_of_first_language() {
        let languages = [language("es", "es-ES", &["guide.html"])];
        let html = redirect_html(&languages);
        assert!(html.contains("content=\"0; url=es/guide.html\""), "{html}");
        assert!(html.contains("<a href=\"es/guide.html\">"), "{html}");
    }
}
