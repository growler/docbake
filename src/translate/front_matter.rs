//! Front matter of target files.

use std::path::{Component, Path};

use anyhow::{bail, Context, Result};
use serde_yaml::{Mapping, Value};

use crate::graph::build::split_front_matter;

/// Keys with a text value that the translator translates.
pub(crate) const TRANSLATABLE: [&str; 3] = ["title", "subtitle", "abstract"];

/// Keys of the source front matter that a new target file does not get.
///
/// `confluence` and `google-docs` select the publish destination, which is
/// different for each language. `glossary` names the glossary of the source
/// document, with a path relative to the source index.
const NOT_COPIED: [&str; 3] = ["confluence", "google-docs", "glossary"];

/// The value of the `source` key of a target file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SourceRef {
    /// Path of the source file relative to the directory of the target file,
    /// with `/` as separator.
    pub(crate) path: String,
    /// Git blob ID of the source file at the last translation.
    pub(crate) hash: String,
}

impl SourceRef {
    /// Returns the text of the `source` key: the path, one space, and the
    /// hash.
    pub(crate) fn value(&self) -> String {
        format!("{} {}", self.path, self.hash)
    }
}

/// Reads the text of a `source` key.
///
/// The text is split at the last space, thus the path can contain spaces.
/// The hash must be 40 hex digits. The function changes upper-case digits to
/// lower case. A text without a space, a different hash, and an empty path
/// are errors.
pub(crate) fn parse_source(value: &str) -> Result<SourceRef> {
    let Some((path, hash)) = value.rsplit_once(' ') else {
        bail!("invalid source '{value}': no space between the path and the blob id");
    };
    if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("invalid source '{value}': '{hash}' is not 40 hex digits");
    }
    if path.is_empty() {
        bail!("invalid source '{value}': the path is empty");
    }
    Ok(SourceRef {
        path: path.to_string(),
        hash: hash.to_ascii_lowercase(),
    })
}

/// Splits `text` into the front matter mapping and the body.
///
/// A text without a front matter block gives an empty mapping and the full
/// text. A block with no text between the `---` lines, or with only
/// whitespace and line endings, gives an empty mapping. A block that is not
/// valid YAML is an error. A block with a YAML value that is not a mapping
/// is an error. Thus a block with `null`, with `~`, or with only comment
/// lines is an error.
pub(crate) fn split(text: &str) -> Result<(Mapping, &str)> {
    let (Some(block), body) = split_front_matter(text) else {
        return Ok((Mapping::new(), text));
    };
    // The block starts with a `---` line and ends with a `---` line.
    let yaml = block.trim_end_matches(['\r', '\n']);
    let yaml = &yaml[3..yaml.len() - 3];
    if yaml.trim_ascii().is_empty() {
        return Ok((Mapping::new(), body));
    }
    match serde_yaml::from_str(yaml) {
        Ok(Value::Mapping(mapping)) => Ok((mapping, body)),
        Ok(_) => bail!("invalid YAML front matter: YAML metadata must be a mapping"),
        Err(error) => bail!("invalid YAML front matter: {error}"),
    }
}

/// Returns the `source` key of `front_matter`, if the mapping has one.
///
/// A value that is not a string, or that `parse_source` rejects, is an
/// error.
pub(crate) fn source_field(front_matter: &Mapping) -> Result<Option<SourceRef>> {
    match front_matter.get("source") {
        None => Ok(None),
        Some(Value::String(value)) => parse_source(value).map(Some),
        Some(_) => bail!("invalid source: the value is not a string"),
    }
}

/// Makes the `source` value for the target file `target` of the source file
/// `source`.
///
/// `source` and `target` must be absolute paths with no `.` or `..`
/// components. The callers give resolved paths. The function does not
/// resolve `..`: a `..` component in the directory of `target` counts as
/// one directory level, and the stored path is then incorrect.
///
/// The stored path is the path of `source` relative to the directory of
/// `target`, with `/` between the components. The function returns an error
/// when there is no such relative path (for example, the files are on
/// different drives), or when the relative path is not valid UTF-8.
///
/// `hash` is the output of `blob_id`. The function stores it as it is and
/// does not check it.
pub(crate) fn source_ref(source: &Path, target: &Path, hash: &str) -> Result<SourceRef> {
    let relative = target
        .parent()
        .and_then(|dir| pathdiff::diff_paths(source, dir))
        .filter(|path| {
            !path
                .components()
                .any(|part| matches!(part, Component::Prefix(_) | Component::RootDir))
        });
    let Some(relative) = relative else {
        bail!(
            "no relative path from the directory of {} to {}",
            target.display(),
            source.display()
        );
    };
    let parts: Option<Vec<&str>> = relative
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect();
    let Some(parts) = parts else {
        bail!("path {} is not valid UTF-8", relative.display());
    };
    Ok(SourceRef {
        path: parts.join("/"),
        hash: hash.to_string(),
    })
}

/// Builds the front matter of a target file.
///
/// `source` is the front matter of the source file. `target` is the front
/// matter of the target file before the translator ran, or `None` when the
/// target file is new. `output` is the front matter that the translator
/// wrote.
///
/// The result starts from a base mapping and keeps its key order:
///
/// - For a new target file, the base is `source` without the keys
///   `confluence`, `google-docs`, and `glossary` (see `NOT_COPIED`).
/// - For an existing target file, the base is `target` with all its keys.
///
/// The keys `title`, `subtitle`, and `abstract` get the value from `output`
/// when `source` has the key and the value in `output` is a string. The
/// function ignores all other keys of `output`. Then `lang` gets the value
/// `lang`, and `source` gets the value of `source_ref`.
///
/// A key that is in the base keeps its position. New keys go to the end, in
/// the order `title`, `subtitle`, `abstract`, `lang`, `source`.
pub(crate) fn build(
    source: &Mapping,
    target: Option<&Mapping>,
    output: &Mapping,
    lang: &str,
    source_ref: &SourceRef,
) -> Mapping {
    let mut result = match target {
        Some(target) => target.clone(),
        None => source
            .iter()
            .filter(|(key, _)| !NOT_COPIED.iter().any(|name| key.as_str() == Some(name)))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    };
    for key in TRANSLATABLE {
        if let (true, Some(value @ Value::String(_))) = (source.contains_key(key), output.get(key))
        {
            result.insert(key.into(), value.clone());
        }
    }
    result.insert("lang".into(), lang.into());
    result.insert("source".into(), source_ref.value().into());
    result
}

/// Writes `front_matter` as a front matter block and adds `body`.
///
/// The block is a `---` line, the YAML text of the mapping, and a `---`
/// line. The YAML text of an empty mapping is the line `{}`. The lines of
/// the block end with CRLF when `body` contains CRLF, and with LF in all
/// other cases. The function does not change `body`.
pub(crate) fn render(front_matter: &Mapping, body: &str) -> Result<String> {
    let newline = if body.contains("\r\n") { "\r\n" } else { "\n" };
    let yaml = serde_yaml::to_string(front_matter).context("failed to write YAML front matter")?;
    Ok(format!(
        "---{newline}{}---{newline}{body}",
        yaml.replace('\n', newline)
    ))
}

/// Returns `text` with `hash` in place of the hash in its `source` key.
///
/// All other bytes of `text` stay the same. A text with no `source` key,
/// and a hash that is not plain text in the block (for example, a hash with
/// a YAML escape), are errors.
pub(crate) fn replace_hash(text: &str, hash: &str) -> Result<String> {
    let (mapping, body) = split(text)?;
    let Some(old) = source_field(&mapping)? else {
        bail!("no `source` field");
    };
    let block = &text[..text.len() - body.len()];
    // The same digits can also be in a comment or in a different key.
    for (start, _) in block.to_ascii_lowercase().match_indices(&old.hash) {
        let end = start + old.hash.len();
        let mut result = format!("{}{hash}{}", &block[..start], &block[end..]);
        let source = split(&result).and_then(|(mapping, _)| source_field(&mapping));
        if matches!(source, Ok(Some(source)) if source.hash == hash) {
            result.push_str(body);
            return Ok(result);
        }
    }
    bail!("the hash in the `source` field is not plain text");
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const HASH: &str = "9d5a4e0f1c2b3a4d5e6f708192a3b4c5d6e7f809";
    const OLD_HASH: &str = "ce013625030ba8dba906f756967f9e9ca394464a";

    fn mapping(yaml: &str) -> Mapping {
        serde_yaml::from_str(yaml).unwrap()
    }

    /// Checks the keys, the values, and the key order of `got`.
    fn assert_mapping(got: &Mapping, expected: &str) {
        let expected = mapping(expected);
        assert_eq!(
            got.iter().collect::<Vec<_>>(),
            expected.iter().collect::<Vec<_>>()
        );
    }

    fn reference() -> SourceRef {
        SourceRef {
            path: "../en/index.md".to_string(),
            hash: HASH.to_string(),
        }
    }

    /// Returns an absolute path that is valid on the test platform.
    fn absolute(relative: &str) -> PathBuf {
        let mut path = PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" });
        path.extend(relative.split('/'));
        path
    }

    #[test]
    fn source_value_is_split_into_path_and_hash() {
        let got = parse_source(&format!("../../en/markdown/tables.md {HASH}")).unwrap();

        assert_eq!(
            got,
            SourceRef {
                path: "../../en/markdown/tables.md".to_string(),
                hash: HASH.to_string(),
            }
        );
    }

    #[test]
    fn path_with_spaces_is_split_at_the_last_space() {
        let got = parse_source(&format!("../en/user guide/big tables.md {HASH}")).unwrap();

        assert_eq!(got.path, "../en/user guide/big tables.md");
        assert_eq!(got.hash, HASH);
    }

    #[test]
    fn source_value_without_a_space_is_an_error() {
        let err = parse_source(HASH).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!("invalid source '{HASH}': no space between the path and the blob id")
        );
    }

    #[test]
    fn short_hash_is_an_error() {
        let err = parse_source("../en/index.md 9d5a4e0").unwrap_err();

        assert_eq!(
            err.to_string(),
            "invalid source '../en/index.md 9d5a4e0': '9d5a4e0' is not 40 hex digits"
        );
    }

    #[test]
    fn long_hash_is_an_error() {
        let hash = format!("{HASH}0");

        let err = parse_source(&format!("../en/index.md {hash}")).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!("invalid source '../en/index.md {hash}': '{hash}' is not 40 hex digits")
        );
    }

    #[test]
    fn hash_with_a_non_hex_character_is_an_error() {
        let hash = format!("{}g", &HASH[..39]);

        let err = parse_source(&format!("../en/index.md {hash}")).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!("invalid source '../en/index.md {hash}': '{hash}' is not 40 hex digits")
        );
    }

    #[test]
    fn upper_case_hash_becomes_lower_case() {
        let got = parse_source(&format!("../en/index.md {}", HASH.to_ascii_uppercase())).unwrap();

        assert_eq!(got.hash, HASH);
    }

    #[test]
    fn empty_path_is_an_error() {
        let err = parse_source(&format!(" {HASH}")).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!("invalid source ' {HASH}': the path is empty")
        );
    }

    #[test]
    fn value_is_the_path_one_space_and_the_hash() {
        assert_eq!(reference().value(), format!("../en/index.md {HASH}"));
    }

    #[test]
    fn text_without_front_matter_gives_an_empty_mapping_and_the_full_text() {
        let text = "# Title\n\n---\n\nText.\n";

        let (front_matter, body) = split(text).unwrap();

        assert!(front_matter.is_empty());
        assert_eq!(body, text);
    }

    #[test]
    fn empty_block_gives_an_empty_mapping() {
        for (text, expected_body) in [
            ("---\n---\nbody\n", "body\n"),
            ("---\n\n---\nbody\n", "body\n"),
            ("---\n \t\n\n---\nbody\n", "body\n"),
            ("---\r\n---\r\nbody\r\n", "body\r\n"),
            ("---\r\n\r\n---\r\nbody\r\n", "body\r\n"),
        ] {
            let (front_matter, body) = split(text).unwrap();

            assert!(front_matter.is_empty(), "{text:?}");
            assert_eq!(body, expected_body, "{text:?}");
        }
    }

    #[test]
    fn block_with_a_null_value_or_only_comments_is_an_error() {
        for text in [
            "---\nnull\n---\nbody\n",
            "---\n~\n---\nbody\n",
            "---\n# Title\n---\nText\n",
        ] {
            let err = split(text).unwrap_err();

            assert_eq!(
                err.to_string(),
                "invalid YAML front matter: YAML metadata must be a mapping",
                "{text:?}"
            );
        }
    }

    #[test]
    fn valid_block_gives_the_mapping_and_the_body() {
        let (front_matter, body) =
            split("---\ntitle: Tables\nlang: en-US\nauthor: Ann\n---\n\n# Tables\n").unwrap();

        assert_mapping(&front_matter, "title: Tables\nlang: en-US\nauthor: Ann\n");
        assert_eq!(body, "\n# Tables\n");
    }

    #[test]
    fn invalid_yaml_is_an_error() {
        let err = split("---\ntitle: [Tables\n---\n# Tables\n").unwrap_err();

        assert!(
            err.to_string().starts_with("invalid YAML front matter: "),
            "{err}"
        );
    }

    #[test]
    fn sequence_in_place_of_a_mapping_is_an_error() {
        let err = split("---\n- title\n- lang\n---\n# Tables\n").unwrap_err();

        assert_eq!(
            err.to_string(),
            "invalid YAML front matter: YAML metadata must be a mapping"
        );
    }

    #[test]
    fn block_with_crlf_line_endings_is_read() {
        let (front_matter, body) =
            split("---\r\ntitle: Tables\r\nlang: en-US\r\n---\r\n# Tables\r\n").unwrap();

        assert_mapping(&front_matter, "title: Tables\nlang: en-US\n");
        assert_eq!(body, "# Tables\r\n");
    }

    #[test]
    fn mapping_without_source_gives_none() {
        assert_eq!(source_field(&mapping("lang: ru-RU\n")).unwrap(), None);
    }

    #[test]
    fn source_string_is_parsed() {
        let front_matter = mapping(&format!("source: ../en/index.md {HASH}\n"));

        assert_eq!(source_field(&front_matter).unwrap(), Some(reference()));
    }

    #[test]
    fn source_that_is_not_a_string_is_an_error() {
        for yaml in ["source: 42\n", "source:\n", "source: [a, b]\n"] {
            let err = source_field(&mapping(yaml)).unwrap_err();

            assert_eq!(
                err.to_string(),
                "invalid source: the value is not a string",
                "{yaml}"
            );
        }
    }

    #[test]
    fn malformed_source_is_an_error() {
        let err = source_field(&mapping("source: ../en/index.md\n")).unwrap_err();

        assert_eq!(
            err.to_string(),
            "invalid source '../en/index.md': no space between the path and the blob id"
        );
    }

    #[test]
    fn source_in_a_sibling_dir_gives_one_parent_step() {
        let got = source_ref(
            &absolute("docs/en/index.md"),
            &absolute("docs/ru/index.md"),
            HASH,
        )
        .unwrap();

        assert_eq!(got, reference());
    }

    #[test]
    fn source_in_a_nested_dir_gives_one_parent_step_for_each_level() {
        let got = source_ref(
            &absolute("docs/en/markdown/tables.md"),
            &absolute("docs/ru/markdown/tables.md"),
            HASH,
        )
        .unwrap();

        assert_eq!(got.path, "../../en/markdown/tables.md");
    }

    #[test]
    fn target_dir_at_a_different_depth_gives_a_relative_path() {
        let got = source_ref(
            &absolute("docs/en/index.md"),
            &absolute("out/translations/ru/index.md"),
            HASH,
        )
        .unwrap();

        assert_eq!(got.path, "../../../docs/en/index.md");
    }

    #[test]
    fn source_path_with_spaces_is_kept() {
        let got = source_ref(
            &absolute("my docs/en/user guide/big tables.md"),
            &absolute("my docs/ru/user guide/big tables.md"),
            HASH,
        )
        .unwrap();

        assert_eq!(got.path, "../../en/user guide/big tables.md");
    }

    #[test]
    fn hash_is_stored_as_given() {
        let got = source_ref(
            &absolute("docs/en/index.md"),
            &absolute("docs/ru/index.md"),
            "ABC",
        )
        .unwrap();

        assert_eq!(got.hash, "ABC");
    }

    #[test]
    fn relative_source_path_is_an_error() {
        let source = Path::new("en").join("index.md");
        let target = absolute("docs/ru/index.md");

        let err = source_ref(&source, &target, HASH).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!(
                "no relative path from the directory of {} to {}",
                target.display(),
                source.display()
            )
        );
    }

    #[test]
    fn result_with_a_root_is_an_error() {
        let source = absolute("docs/en/index.md");
        let target = Path::new("ru").join("index.md");

        let err = source_ref(&source, &target, HASH).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!(
                "no relative path from the directory of {} to {}",
                target.display(),
                source.display()
            )
        );
    }

    #[cfg(windows)]
    #[test]
    fn source_on_a_different_drive_is_an_error() {
        let source = Path::new(r"C:\docs\en\index.md");
        let target = Path::new(r"D:\docs\ru\index.md");

        let err = source_ref(source, target, HASH).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!(
                "no relative path from the directory of {} to {}",
                target.display(),
                source.display()
            )
        );
    }

    #[cfg(unix)]
    #[test]
    fn relative_path_that_is_not_utf8_is_an_error() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let source = absolute("docs/en").join(OsStr::from_bytes(b"\xff.md"));

        let err = source_ref(&source, &absolute("docs/ru/index.md"), HASH).unwrap_err();

        assert!(err.to_string().ends_with("is not valid UTF-8"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn backslash_in_a_file_name_is_kept() {
        let got = source_ref(
            &absolute("docs/en/a\\b.md"),
            &absolute("docs/ru/a\\b.md"),
            HASH,
        )
        .unwrap();

        assert_eq!(got.path, "../en/a\\b.md");
    }

    #[test]
    fn create_sets_lang_in_place_of_the_source_lang() {
        let source = mapping("title: Tables\nlang: en-US\nauthor: Ann\n");

        let got = build(&source, None, &Mapping::new(), "ru-RU", &reference());

        assert_mapping(
            &got,
            &format!("title: Tables\nlang: ru-RU\nauthor: Ann\nsource: ../en/index.md {HASH}\n"),
        );
    }

    #[test]
    fn create_writes_source() {
        let source = mapping("title: Tables\n");

        let got = build(&source, None, &Mapping::new(), "ru-RU", &reference());

        assert_eq!(source_field(&got).unwrap(), Some(reference()));
    }

    #[test]
    fn create_copies_other_keys_in_source_order() {
        let source = mapping(
            "version: 2\nauthor: Ann\ntags: [a, b]\ntheme:\n  fonts: neutral\ndate: 2026-01-15\n",
        );

        let got = build(&source, None, &Mapping::new(), "ru-RU", &reference());

        assert_mapping(
            &got,
            &format!(
                "version: 2\nauthor: Ann\ntags: [a, b]\ntheme:\n  fonts: neutral\n\
                 date: 2026-01-15\nlang: ru-RU\nsource: ../en/index.md {HASH}\n"
            ),
        );
    }

    #[test]
    fn create_does_not_copy_the_publish_destination() {
        let source = mapping(
            "a: 1\nconfluence:\n  space: EN\nb: 2\nc: 3\ngoogle-docs:\n  id: en\nd: 4\ne: 5\n",
        );

        let got = build(&source, None, &Mapping::new(), "ru-RU", &reference());

        assert_mapping(
            &got,
            &format!("a: 1\nb: 2\nc: 3\nd: 4\ne: 5\nlang: ru-RU\nsource: ../en/index.md {HASH}\n"),
        );
    }

    #[test]
    fn create_does_not_copy_the_glossary_key() {
        let source = mapping("title: Guide\nglossary: glossary.txt\nauthor: Ann\n");

        let got = build(&source, None, &Mapping::new(), "ru-RU", &reference());

        assert_mapping(
            &got,
            &format!("title: Guide\nauthor: Ann\nlang: ru-RU\nsource: ../en/index.md {HASH}\n"),
        );
    }

    #[test]
    fn update_keeps_the_glossary_key_of_the_target() {
        let source = mapping("title: Guide\nglossary: glossary.txt\n");
        let target = mapping(&format!(
            "title: Руководство\nglossary: ru-glossary.txt\nlang: ru-RU\n\
             source: ../en/index.md {OLD_HASH}\n"
        ));

        let got = build(
            &source,
            Some(&target),
            &Mapping::new(),
            "ru-RU",
            &reference(),
        );

        assert_mapping(
            &got,
            &format!(
                "title: Руководство\nglossary: ru-glossary.txt\nlang: ru-RU\n\
                 source: ../en/index.md {HASH}\n"
            ),
        );
    }

    #[test]
    fn create_takes_translatable_values_from_the_output() {
        let source = mapping("title: Tables\nauthor: Ann\nsubtitle: Guide\nabstract: Text\n");
        let output = mapping("abstract: Текст\ntitle: Таблицы\nsubtitle: Руководство\n");

        let got = build(&source, None, &output, "ru-RU", &reference());

        assert_mapping(
            &got,
            &format!(
                "title: Таблицы\nauthor: Ann\nsubtitle: Руководство\nabstract: Текст\n\
                 lang: ru-RU\nsource: ../en/index.md {HASH}\n"
            ),
        );
    }

    #[test]
    fn create_ignores_other_keys_of_the_output() {
        let source = mapping("title: Tables\nauthor: Ann\n");
        let output = mapping(&format!(
            "title: Таблицы\nauthor: Анна\nlang: de-DE\nsource: x.md {OLD_HASH}\n\
             confluence:\n  space: RU\nnote: new\n"
        ));

        let got = build(&source, None, &output, "ru-RU", &reference());

        assert_mapping(
            &got,
            &format!("title: Таблицы\nauthor: Ann\nlang: ru-RU\nsource: ../en/index.md {HASH}\n"),
        );
    }

    #[test]
    fn create_from_a_source_without_front_matter_gives_lang_then_source() {
        let got = build(
            &Mapping::new(),
            None,
            &Mapping::new(),
            "ru-RU",
            &reference(),
        );

        assert_mapping(
            &got,
            &format!("lang: ru-RU\nsource: ../en/index.md {HASH}\n"),
        );
    }

    #[test]
    fn update_keeps_target_values_that_differ_from_the_source() {
        let source = mapping(
            "title: Tables\nauthor: Ann\nconfluence:\n  space: EN\ngoogle-docs:\n  id: en\n",
        );
        let target = mapping(&format!(
            "title: Таблицы\nauthor: Анна\nconfluence:\n  space: RU\ngoogle-docs:\n  id: ru\n\
             lang: ru-RU\nsource: ../en/index.md {OLD_HASH}\n"
        ));

        let got = build(
            &source,
            Some(&target),
            &Mapping::new(),
            "ru-RU",
            &reference(),
        );

        assert_mapping(
            &got,
            &format!(
                "title: Таблицы\nauthor: Анна\nconfluence:\n  space: RU\ngoogle-docs:\n  id: ru\n\
                 lang: ru-RU\nsource: ../en/index.md {HASH}\n"
            ),
        );
    }

    #[test]
    fn update_keeps_the_target_key_order() {
        let source = mapping("title: Tables\nsubtitle: Guide\nauthor: Ann\nlang: en-US\n");
        let target = mapping(&format!(
            "source: ../en/index.md {OLD_HASH}\nauthor: Анна\nlang: ru\nsubtitle: Старое\n\
             title: Старые таблицы\n"
        ));
        let output = mapping("title: Таблицы\nsubtitle: Руководство\n");

        let got = build(&source, Some(&target), &output, "ru-RU", &reference());

        assert_mapping(
            &got,
            &format!(
                "source: ../en/index.md {HASH}\nauthor: Анна\nlang: ru-RU\n\
                 subtitle: Руководство\ntitle: Таблицы\n"
            ),
        );
    }

    #[test]
    fn update_ignores_translator_changes_to_lang_source_and_other_keys() {
        let source = mapping("title: Tables\nauthor: Ann\n");
        let target = mapping(&format!(
            "title: Таблицы\nauthor: Анна\nlang: ru-RU\nsource: ../en/index.md {OLD_HASH}\n"
        ));
        let output = mapping(&format!(
            "title: Таблицы\nauthor: Translator\nlang: de-DE\nsource: x.md {OLD_HASH}\n\
             note: new\n"
        ));

        let got = build(&source, Some(&target), &output, "ru-RU", &reference());

        assert_mapping(
            &got,
            &format!("title: Таблицы\nauthor: Анна\nlang: ru-RU\nsource: ../en/index.md {HASH}\n"),
        );
    }

    #[test]
    fn update_does_not_copy_keys_that_only_the_source_has() {
        let source = mapping("author: Ann\nconfluence:\n  space: EN\nversion: 2\n");
        let target = mapping(&format!("lang: ru-RU\nsource: ../en/index.md {OLD_HASH}\n"));

        let got = build(
            &source,
            Some(&target),
            &Mapping::new(),
            "ru-RU",
            &reference(),
        );

        assert_mapping(
            &got,
            &format!("lang: ru-RU\nsource: ../en/index.md {HASH}\n"),
        );
    }

    #[test]
    fn update_of_a_target_without_front_matter_adds_the_new_keys_in_a_fixed_order() {
        let source = mapping("abstract: Text\nauthor: Ann\nsubtitle: Guide\ntitle: Tables\n");
        let output = mapping("abstract: Текст\nsubtitle: Руководство\ntitle: Таблицы\n");

        let got = build(
            &source,
            Some(&Mapping::new()),
            &output,
            "ru-RU",
            &reference(),
        );

        assert_mapping(
            &got,
            &format!(
                "title: Таблицы\nsubtitle: Руководство\nabstract: Текст\nlang: ru-RU\n\
                 source: ../en/index.md {HASH}\n"
            ),
        );
    }

    #[test]
    fn translatable_key_that_only_the_output_has_is_ignored() {
        let source = mapping("author: Ann\n");
        let target = mapping("author: Анна\n");
        let output = mapping("title: Таблицы\nsubtitle: Руководство\nabstract: Текст\n");

        let created = build(&source, None, &output, "ru-RU", &reference());
        let updated = build(&source, Some(&target), &output, "ru-RU", &reference());

        assert_mapping(
            &created,
            &format!("author: Ann\nlang: ru-RU\nsource: ../en/index.md {HASH}\n"),
        );
        assert_mapping(
            &updated,
            &format!("author: Анна\nlang: ru-RU\nsource: ../en/index.md {HASH}\n"),
        );
    }

    #[test]
    fn title_that_is_new_in_the_source_reaches_the_target_at_an_update() {
        let source = mapping("title: Tables\nauthor: Ann\n");
        let target = mapping(&format!(
            "author: Анна\nlang: ru-RU\nsource: ../en/index.md {OLD_HASH}\n"
        ));
        let output = mapping("title: Таблицы\n");

        let got = build(&source, Some(&target), &output, "ru-RU", &reference());

        assert_mapping(
            &got,
            &format!("author: Анна\nlang: ru-RU\nsource: ../en/index.md {HASH}\ntitle: Таблицы\n"),
        );
    }

    #[test]
    fn target_title_stays_when_the_source_has_no_title() {
        let source = mapping("author: Ann\n");
        let target = mapping("title: Таблицы\nauthor: Анна\n");
        let output = mapping("title: Другое\n");

        let got = build(&source, Some(&target), &output, "ru-RU", &reference());

        assert_mapping(
            &got,
            &format!("title: Таблицы\nauthor: Анна\nlang: ru-RU\nsource: ../en/index.md {HASH}\n"),
        );
    }

    #[test]
    fn output_title_that_is_not_a_string_keeps_the_base_value() {
        let source = mapping("title: Tables\n");
        let target = mapping("title: Таблицы\n");

        for yaml in [
            "title:\n",
            "title: 42\n",
            "title: [a, b]\n",
            "title:\n  text: a\n",
        ] {
            let output = mapping(yaml);

            let created = build(&source, None, &output, "ru-RU", &reference());
            let updated = build(&source, Some(&target), &output, "ru-RU", &reference());

            assert_eq!(created["title"], "Tables", "{yaml}");
            assert_eq!(updated["title"], "Таблицы", "{yaml}");
        }
    }

    #[test]
    fn output_without_front_matter_keeps_the_base_values() {
        let source = mapping("title: Tables\nsubtitle: Guide\nabstract: Text\n");
        let target = mapping("title: Таблицы\nsubtitle: Руководство\nabstract: Текст\n");

        let created = build(&source, None, &Mapping::new(), "ru-RU", &reference());
        let updated = build(
            &source,
            Some(&target),
            &Mapping::new(),
            "ru-RU",
            &reference(),
        );

        assert_mapping(
            &created,
            &format!(
                "title: Tables\nsubtitle: Guide\nabstract: Text\nlang: ru-RU\n\
                 source: ../en/index.md {HASH}\n"
            ),
        );
        assert_mapping(
            &updated,
            &format!(
                "title: Таблицы\nsubtitle: Руководство\nabstract: Текст\nlang: ru-RU\n\
                 source: ../en/index.md {HASH}\n"
            ),
        );
    }

    #[test]
    fn render_then_split_gives_the_same_mapping_and_body() {
        let front_matter = mapping(&format!(
            "title: Таблицы\ntags: [a, b]\ntheme:\n  fonts: neutral\nversion: 2\n\
             lang: ru-RU\nsource: ../en/index.md {HASH}\n"
        ));
        let body = "\n# Таблицы\n\nТекст.\n";

        let text = render(&front_matter, body).unwrap();
        let (parsed, parsed_body) = split(&text).unwrap();

        assert_eq!(
            parsed.iter().collect::<Vec<_>>(),
            front_matter.iter().collect::<Vec<_>>()
        );
        assert_eq!(parsed_body, body);
    }

    #[test]
    fn render_writes_the_keys_in_mapping_order() {
        let front_matter = mapping(&format!(
            "title: Tables\nauthor: Ann\nlang: ru-RU\nsource: ../en/index.md {HASH}\n"
        ));

        let text = render(&front_matter, "# Tables\n").unwrap();

        assert_eq!(
            text,
            format!(
                "---\ntitle: Tables\nauthor: Ann\nlang: ru-RU\nsource: ../en/index.md {HASH}\n\
                 ---\n# Tables\n"
            )
        );
    }

    #[test]
    fn source_path_with_spaces_survives_render() {
        let reference = SourceRef {
            path: "../en/user guide/big tables.md".to_string(),
            hash: HASH.to_string(),
        };
        let front_matter = build(&Mapping::new(), None, &Mapping::new(), "ru-RU", &reference);

        let text = render(&front_matter, "# Tables\n").unwrap();
        let (parsed, _) = split(&text).unwrap();

        assert_eq!(source_field(&parsed).unwrap(), Some(reference));
    }

    #[test]
    fn source_path_with_yaml_syntax_survives_render() {
        for path in ["../en/notes: draft.md", "../en/issue #12.md", "'quoted'.md"] {
            let reference = SourceRef {
                path: path.to_string(),
                hash: HASH.to_string(),
            };
            let front_matter = build(&Mapping::new(), None, &Mapping::new(), "ru-RU", &reference);

            let text = render(&front_matter, "# Tables\n").unwrap();
            let (parsed, _) = split(&text).unwrap();

            assert_eq!(source_field(&parsed).unwrap(), Some(reference), "{text}");
        }
    }

    #[test]
    fn render_does_not_change_the_body() {
        let front_matter = mapping("lang: ru-RU\n");

        for body in [
            "",
            "\n\n# Title  \n\ttext\n\n",
            "no final newline",
            "---\nnot: front matter\n---\n",
        ] {
            let text = render(&front_matter, body).unwrap();

            assert_eq!(text, format!("---\nlang: ru-RU\n---\n{body}"));
        }
    }

    #[test]
    fn crlf_body_gives_crlf_front_matter_lines() {
        let front_matter = mapping(&format!(
            "abstract: |-\n  One.\n  Two.\nlang: ru-RU\nsource: ../en/index.md {HASH}\n"
        ));
        let body = "# Tables\r\n\r\nText.\r\n";

        let text = render(&front_matter, body).unwrap();
        let (parsed, parsed_body) = split(&text).unwrap();

        assert_eq!(
            text,
            format!(
                "---\r\nabstract: |-\r\n  One.\r\n  Two.\r\nlang: ru-RU\r\n\
                 source: ../en/index.md {HASH}\r\n---\r\n{body}"
            )
        );
        assert_eq!(parsed, front_matter);
        assert_eq!(parsed_body, body);
    }

    #[test]
    fn one_crlf_in_the_body_gives_crlf_front_matter_lines() {
        let front_matter = mapping("lang: ru-RU\n");
        let body = "# Tables\n\nOne.\r\nTwo.\n";

        let text = render(&front_matter, body).unwrap();

        assert_eq!(text, format!("---\r\nlang: ru-RU\r\n---\r\n{body}"));
    }

    #[test]
    fn lone_cr_in_the_body_gives_lf_front_matter_lines() {
        let front_matter = mapping("lang: ru-RU\n");
        let body = "# Tables\rText.\n";

        let text = render(&front_matter, body).unwrap();

        assert_eq!(text, format!("---\nlang: ru-RU\n---\n{body}"));
    }

    #[test]
    fn cyrillic_title_is_written_as_readable_text() {
        let front_matter = mapping("title: Таблицы и списки\n");

        let text = render(&front_matter, "").unwrap();

        assert_eq!(text, "---\ntitle: Таблицы и списки\n---\n");
    }

    #[test]
    fn long_abstract_and_multi_line_abstract_survive_render() {
        let long = "Длинный текст аннотации. ".repeat(12);
        assert!(long.chars().count() > 80);
        for text in [
            long.as_str(),
            "First line.\nSecond line.\n\nNew paragraph: with a colon.",
            "Ends with a newline.\n",
        ] {
            let mut front_matter = Mapping::new();
            front_matter.insert("abstract".into(), text.into());

            let rendered = render(&front_matter, "# Title\n").unwrap();
            let (parsed, _) = split(&rendered).unwrap();

            assert_eq!(parsed["abstract"], text, "{rendered}");
        }
    }

    #[test]
    fn second_render_gives_the_same_text() {
        let front_matter = mapping(&format!(
            "title: 'Таблицы: руководство'\nabstract: |-\n  One.\n  Two.\ntags: [a, b]\n\
             theme:\n  fonts: neutral\nversion: 2\ndate: 2026-01-15\nlang: ru-RU\n\
             source: ../en/user guide/issue #12.md {HASH}\n"
        ));
        let body = "\n# Таблицы\n";

        let first = render(&front_matter, body).unwrap();
        let (parsed, parsed_body) = split(&first).unwrap();
        let second = render(&parsed, parsed_body).unwrap();

        assert_eq!(second, first);
    }

    #[test]
    fn empty_mapping_gives_a_block_with_an_empty_yaml_mapping() {
        for body in ["# Title\n", "---\nnot: front matter\n---\n"] {
            let text = render(&Mapping::new(), body).unwrap();
            let (parsed, parsed_body) = split(&text).unwrap();

            assert_eq!(text, format!("---\n{{}}\n---\n{body}"));
            assert!(parsed.is_empty());
            assert_eq!(parsed_body, body);
        }
    }

    #[test]
    fn replace_hash_changes_only_the_hash_of_the_source_key() {
        let text = |hash: &str| {
            format!(
                "---\n# {OLD_HASH}\nold:   {OLD_HASH}\nsource:  '../en/a b.md {hash}' # note\n\
                 title: \"Обзор\"\n---\n\nsource: ../en/a b.md {OLD_HASH}\n"
            )
        };

        assert_eq!(replace_hash(&text(OLD_HASH), HASH).unwrap(), text(HASH));
        assert_eq!(
            replace_hash(&text(&OLD_HASH.to_ascii_uppercase()), HASH).unwrap(),
            text(HASH)
        );
    }

    #[test]
    fn replace_hash_keeps_crlf() {
        let text = |hash: &str| format!("---\r\nsource: a.md {hash}\r\n---\r\n\r\n# A\r\n");

        assert_eq!(replace_hash(&text(OLD_HASH), HASH).unwrap(), text(HASH));
    }

    #[test]
    fn replace_hash_of_a_text_without_a_source_key_is_an_error() {
        let err = replace_hash("---\ntitle: A\n---\n", HASH).unwrap_err();

        assert_eq!(err.to_string(), "no `source` field");
    }

    #[test]
    fn replace_hash_of_a_hash_with_a_yaml_escape_is_an_error() {
        let text = format!("---\nsource: \"a.md \\x63{}\"\n---\n", &OLD_HASH[1..]);

        let err = replace_hash(&text, HASH).unwrap_err();

        assert_eq!(
            err.to_string(),
            "the hash in the `source` field is not plain text"
        );
    }
}
