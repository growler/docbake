//! Translator configuration file: the translators that `translate` can use.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;

use crate::credentials::APP_CONFIG_DIR;

/// File name of the default configuration file.
const CONFIG_FILE: &str = "translate.yaml";

/// One translator of the configuration file. The `type` key selects the
/// variant.
// Only test builds can print these values, because they can hold secrets.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(crate) enum Translator {
    /// A model behind an HTTP API.
    Api(Api),
    /// An external program.
    Agent(Agent),
}

/// The fields of an `api` translator. A key that is not a field is an
/// error.
// Only test builds can print these values, because they can hold secrets.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) struct Api {
    /// The base URL.
    pub(crate) endpoint: String,
    /// The model name.
    pub(crate) model: String,
    /// The API key. `None` when the entry has no `api-key` key or the value
    /// is null.
    pub(crate) api_key: Option<String>,
    /// The sampling temperature. The default is 0.
    #[serde(default)]
    pub(crate) temperature: f64,
    /// The maximum number of model responses for one file. The default is
    /// 60.
    #[serde(default = "default_max_turns")]
    pub(crate) max_turns: u32,
    /// The time limit for one HTTP request, in seconds. The default is 300.
    #[serde(default = "default_api_timeout")]
    pub(crate) timeout: u64,
    /// Additional HTTP headers. Empty when the entry has no `headers` key.
    #[serde(default)]
    pub(crate) headers: BTreeMap<String, String>,
}

/// The fields of an `agent` translator. A key that is not a field is an
/// error.
// Only test builds can print these values, because they can hold secrets.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Agent {
    /// The program and its arguments. The list has one or more items.
    pub(crate) command: Vec<String>,
    /// The time limit for one run, in seconds. The default is 1800.
    #[serde(default = "default_agent_timeout")]
    pub(crate) timeout: u64,
}

/// The top level of the configuration file. A key that is not a field is an
/// error.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    /// The name of the translator to use when the caller gives no name.
    default: Option<String>,
    /// The translators by name. Each value stays untyped until the
    /// translator is selected.
    translators: BTreeMap<String, serde_yaml::Value>,
}

/// Returns the default value of `max-turns`.
fn default_max_turns() -> u32 {
    60
}

/// Returns the default value of `timeout` of an `api` translator.
fn default_api_timeout() -> u64 {
    300
}

/// Returns the default value of `timeout` of an `agent` translator.
fn default_agent_timeout() -> u64 {
    1800
}

/// Reads the configuration file and returns the selected translator.
///
/// `config` is the value of `--translator-config`. Without it, the file is
/// `translate.yaml` in the application directory of the platform config
/// directory. `name` is the value of `--translator`.
///
/// A platform with no config directory, a file that cannot be read, and a
/// file that `parse` rejects are errors.
pub(crate) fn load(config: Option<&Path>, name: Option<&str>) -> Result<Translator> {
    match config {
        Some(path) => read(path, "", name),
        None => load_default(dirs::config_dir().as_deref(), name),
    }
}

/// Reads the default configuration file and returns the selected
/// translator.
///
/// `config_dir` is the platform config directory. `None` is an error.
fn load_default(config_dir: Option<&Path>, name: Option<&str>) -> Result<Translator> {
    let Some(dir) = config_dir else {
        bail!("failed to determine platform config directory; use --translator-config");
    };
    read(
        &dir.join(APP_CONFIG_DIR).join(CONFIG_FILE),
        "; use --translator-config to select a different file",
        name,
    )
}

/// Reads the file `path` and returns the selected translator.
///
/// `hint` is the end of the message for a file that cannot be read.
fn read(path: &Path, hint: &str, name: Option<&str>) -> Result<Translator> {
    let text = fs::read_to_string(path).with_context(|| {
        format!(
            "failed to read translator configuration {}{hint}",
            path.display()
        )
    })?;
    parse(path, &text, name)
}

/// Reads the text of a configuration file and returns the selected
/// translator.
///
/// `path` is the path of the file. The function uses it only in error
/// messages. `name` selects the translator. Without `name`, the `default`
/// key of the file selects the translator.
///
/// The function reads only the selected translator as a typed value. It
/// returns each string as the file has it.
///
/// Errors:
///
/// - The text is not valid YAML data: it has a syntax error or a duplicate
///   key at any level, also in a translator that is not selected.
/// - The file has no `translators` key or an unknown top-level key, the
///   `default` value is not a string, or a translator name is not a string.
/// - There is no `name` and the file has no `default` key.
/// - The file has no translator with the selected name.
/// - A key of the selected translator is not a string.
/// - The selected translator has no `type` key, an unknown `type`, an
///   unknown key, a missing required key, or a value of the wrong type.
/// - The `command` list of the selected translator is empty.
pub(crate) fn parse(path: &Path, text: &str, name: Option<&str>) -> Result<Translator> {
    let path = path.display();
    let mut file = serde_yaml::from_str::<serde_yaml::Value>(text)
        .and_then(serde_yaml::from_value::<File>)
        .with_context(|| format!("invalid translator configuration {path}"))?;
    let (name, origin) = match (name, file.default.as_deref()) {
        (Some(name), _) => (name, "--translator"),
        (None, Some(name)) => (name, "`default` key"),
        (None, None) => {
            bail!("{path}: no `default` key; use --translator to select a translator")
        }
    };
    let Some(entry) = file.translators.remove(name) else {
        let names: Vec<&str> = file.translators.keys().map(String::as_str).collect();
        let available = if names.is_empty() {
            "none".to_string()
        } else {
            names.join(", ")
        };
        bail!("{path}: no translator '{name}' ({origin}); available: {available}");
    };
    // An integer key selects a field by its position, so each key must be a
    // string.
    if entry
        .as_mapping()
        .is_some_and(|map| map.keys().any(|key| !key.is_string()))
    {
        bail!("{path}: translator '{name}': each key must be a string");
    }
    let translator: Translator = serde_yaml::from_value(entry)
        .map_err(|err| anyhow!("{path}: translator '{name}': {err}"))?;
    if matches!(&translator, Translator::Agent(agent) if agent.command.is_empty()) {
        bail!("{path}: translator '{name}': `command` is empty");
    }
    Ok(translator)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An example configuration file with two `api` translators and one
    /// `agent` translator.
    const EXAMPLE: &str = r#"default: claude

translators:
  gpt:
    type: api
    endpoint: https://api.openai.com/v1
    model: gpt-5
    api-key: $(gpg --quiet --decrypt ~/.secrets/openai.gpg)
    temperature: 0.2
    max-turns: 60
    timeout: 300
    headers:
      X-Project: $DOCBAKE_PROJECT

  local:
    type: api
    endpoint: http://localhost:11434/v1
    model: qwen3:32b
    api-key: $OLLAMA_KEY

  claude:
    type: agent
    command: [claude, -p, "{prompt}", --permission-mode, acceptEdits]
    timeout: 1800
"#;

    /// Returns the result of `parse` for the text of a file with the name
    /// `translate.yaml`.
    fn parse_text(text: &str, name: Option<&str>) -> Result<Translator> {
        parse(Path::new("translate.yaml"), text, name)
    }

    #[test]
    fn example_file_gives_each_translator_as_written() {
        assert_eq!(
            parse_text(EXAMPLE, Some("gpt")).unwrap(),
            Translator::Api(Api {
                endpoint: "https://api.openai.com/v1".to_string(),
                model: "gpt-5".to_string(),
                api_key: Some("$(gpg --quiet --decrypt ~/.secrets/openai.gpg)".to_string()),
                temperature: 0.2,
                max_turns: 60,
                timeout: 300,
                headers: BTreeMap::from([(
                    "X-Project".to_string(),
                    "$DOCBAKE_PROJECT".to_string()
                )]),
            })
        );
        assert_eq!(
            parse_text(EXAMPLE, Some("local")).unwrap(),
            Translator::Api(Api {
                endpoint: "http://localhost:11434/v1".to_string(),
                model: "qwen3:32b".to_string(),
                api_key: Some("$OLLAMA_KEY".to_string()),
                temperature: 0.0,
                max_turns: 60,
                timeout: 300,
                headers: BTreeMap::new(),
            })
        );
        assert_eq!(
            parse_text(EXAMPLE, Some("claude")).unwrap(),
            Translator::Agent(Agent {
                command: [
                    "claude",
                    "-p",
                    "{prompt}",
                    "--permission-mode",
                    "acceptEdits"
                ]
                .map(String::from)
                .to_vec(),
                timeout: 1800,
            })
        );
    }

    #[test]
    fn default_key_selects_when_there_is_no_name() {
        let got = parse_text(EXAMPLE, None).unwrap();

        assert_eq!(got, parse_text(EXAMPLE, Some("claude")).unwrap());
    }

    #[test]
    fn name_selects_and_the_default_key_is_not_looked_up() {
        let text = "default: missing\ntranslators:\n  a: {type: agent, command: [run]}\n";

        let got = parse_text(text, Some("a")).unwrap();

        assert_eq!(
            got,
            Translator::Agent(Agent {
                command: vec!["run".to_string()],
                timeout: 1800,
            })
        );
    }

    #[test]
    fn unknown_name_is_an_error_when_the_default_key_names_a_translator() {
        let text = "default: a\ntranslators:\n  a: {type: agent, command: [run]}\n";

        let err = parse_text(text, Some("missing")).unwrap_err();

        assert_eq!(
            err.to_string(),
            "translate.yaml: no translator 'missing' (--translator); available: a"
        );
    }

    #[test]
    fn api_entry_with_only_the_required_keys_gets_the_defaults() {
        let text = "translators:\n  a: {type: api, endpoint: e, model: m}\n";

        let got = parse_text(text, Some("a")).unwrap();

        assert_eq!(
            got,
            Translator::Api(Api {
                endpoint: "e".to_string(),
                model: "m".to_string(),
                api_key: None,
                temperature: 0.0,
                max_turns: 60,
                timeout: 300,
                headers: BTreeMap::new(),
            })
        );
    }

    #[test]
    fn agent_entry_with_only_the_required_keys_gets_the_defaults() {
        let text = "translators:\n  a: {type: agent, command: [run]}\n";

        let got = parse_text(text, Some("a")).unwrap();

        assert_eq!(
            got,
            Translator::Agent(Agent {
                command: vec!["run".to_string()],
                timeout: 1800,
            })
        );
    }

    #[test]
    fn entry_with_the_type_key_and_all_other_keys_loads() {
        let text = "\
translators:
  a:
    type: api
    endpoint: e
    model: m
    api-key: k
    temperature: 1.5
    max-turns: 7
    timeout: 20
    headers: {X-A: b}
  b:
    type: agent
    command: [run, fast]
    timeout: 30
";

        assert_eq!(
            parse_text(text, Some("a")).unwrap(),
            Translator::Api(Api {
                endpoint: "e".to_string(),
                model: "m".to_string(),
                api_key: Some("k".to_string()),
                temperature: 1.5,
                max_turns: 7,
                timeout: 20,
                headers: BTreeMap::from([("X-A".to_string(), "b".to_string())]),
            })
        );
        assert_eq!(
            parse_text(text, Some("b")).unwrap(),
            Translator::Agent(Agent {
                command: vec!["run".to_string(), "fast".to_string()],
                timeout: 30,
            })
        );
    }

    #[test]
    fn integer_temperature_loads_as_a_float() {
        for (value, want) in [("0", 0.0), ("1", 1.0)] {
            let text = format!(
                "translators:\n  a: {{type: api, endpoint: e, model: m, temperature: {value}}}\n"
            );

            let Translator::Api(api) = parse_text(&text, Some("a")).unwrap() else {
                panic!("not an api translator");
            };

            assert_eq!(api.temperature, want);
        }
    }

    #[test]
    fn invalid_file_is_an_error() {
        for (text, cause) in [
            ("default: 'a\n", "while scanning a quoted scalar"),
            ("", "missing field `translators`"),
            ("default: a\n", "missing field `translators`"),
            ("translators: {}\nextra: 1\n", "unknown field `extra`"),
            (
                "default: 5\ntranslators: {}\n",
                "invalid type: integer `5`, expected a string",
            ),
            (
                "translators:\n  1: {}\n",
                "invalid type: integer `1`, expected a string",
            ),
            ("translators:\n  a: {}\n  a: {}\n", "duplicate entry"),
            // The duplicate key is in a translator that is not selected.
            (
                "translators:\n  a: {type: agent, command: [run]}\n  b: {type: api, type: api}\n",
                "duplicate entry",
            ),
        ] {
            let err = parse_text(text, Some("a")).unwrap_err();

            assert_eq!(
                err.to_string(),
                "invalid translator configuration translate.yaml",
                "{text:?}"
            );
            assert!(format!("{err:#}").contains(cause), "{err:#}");
        }
    }

    #[test]
    fn unknown_name_is_an_error_that_lists_the_names_in_order() {
        let text = "translators:\n  local: {}\n  gpt: {}\n  claude: {}\n";

        let err = parse_text(text, Some("missing")).unwrap_err();

        assert_eq!(
            err.to_string(),
            "translate.yaml: no translator 'missing' (--translator); \
             available: claude, gpt, local"
        );
    }

    #[test]
    fn unknown_name_in_the_default_key_is_an_error() {
        let text = "default: missing\ntranslators:\n  local: {}\n  gpt: {}\n  claude: {}\n";

        let err = parse_text(text, None).unwrap_err();

        assert_eq!(
            err.to_string(),
            "translate.yaml: no translator 'missing' (`default` key); \
             available: claude, gpt, local"
        );
    }

    #[test]
    fn unknown_name_with_no_translators_is_an_error() {
        let err = parse_text("translators: {}\n", Some("a")).unwrap_err();

        assert_eq!(
            err.to_string(),
            "translate.yaml: no translator 'a' (--translator); available: none"
        );
    }

    #[test]
    fn no_name_and_no_default_key_is_an_error() {
        let text = "translators:\n  a: {type: agent, command: [run]}\n";

        let err = parse_text(text, None).unwrap_err();

        assert_eq!(
            err.to_string(),
            "translate.yaml: no `default` key; use --translator to select a translator"
        );
    }

    #[test]
    fn invalid_selected_entry_is_an_error() {
        for (entry, cause) in [
            ("{type: api, model: m}", "missing field `endpoint`"),
            ("{type: agent}", "missing field `command`"),
            ("{command: [run]}", "missing field `type`"),
            ("{type: cli}", "unknown variant `cli`"),
            (
                "{type: api, endpoint: e, model: m, api_key: k}",
                "unknown field `api_key`",
            ),
            (
                "{type: agent, command: [run], model: m}",
                "unknown field `model`",
            ),
            (
                "{type: agent, command: [sleep, 5]}",
                "invalid type: integer `5`, expected a string",
            ),
            (
                "{type: api, endpoint: 5, model: m}",
                "invalid type: integer `5`, expected a string",
            ),
            (
                "{type: api, endpoint: e, model: 5}",
                "invalid type: integer `5`, expected a string",
            ),
            (
                "{type: api, endpoint: e, model: m, api-key: 5}",
                "invalid type: integer `5`, expected a string",
            ),
            (
                "{type: api, endpoint: e, model: m, headers: {X-A: 5}}",
                "invalid type: integer `5`, expected a string",
            ),
            (
                "{type: api, endpoint: e, model: m, headers: {1: x}}",
                "invalid type: integer `1`, expected a string",
            ),
            (
                "{type: api, endpoint: e, model: m, temperature: \"0.2\"}",
                "invalid type: string \"0.2\", expected f64",
            ),
            (
                "{type: api, endpoint: e, model: m, timeout: -1}",
                "invalid value: integer `-1`, expected u64",
            ),
        ] {
            let text = format!("translators:\n  a: {entry}\n");

            let err = parse_text(&text, Some("a")).unwrap_err();

            let message = err.to_string();
            assert!(
                message.starts_with("translate.yaml: translator 'a': "),
                "{message}"
            );
            assert!(message.contains(cause), "{message}");
            assert_eq!(format!("{err:#}"), message);
        }
    }

    #[test]
    fn invalid_entry_that_is_not_selected_is_not_an_error() {
        let text = "translators:\n  a: {type: agent, command: [run]}\n  b: {type: cli}\n";

        let got = parse_text(text, Some("a"));

        assert!(got.is_ok());
    }

    #[test]
    fn integer_key_in_the_selected_entry_is_an_error() {
        let text = "translators:\n  a: {type: api, 0: e, 1: m}\n";

        let err = parse_text(text, Some("a")).unwrap_err();

        assert_eq!(
            err.to_string(),
            "translate.yaml: translator 'a': each key must be a string"
        );
    }

    #[test]
    fn integer_key_in_an_entry_that_is_not_selected_is_not_an_error() {
        let text =
            "translators:\n  a: {type: agent, command: [run]}\n  b: {type: api, 0: e, 1: m}\n";

        let got = parse_text(text, Some("a"));

        assert!(got.is_ok());
    }

    #[test]
    fn empty_command_is_an_error() {
        let text = "translators:\n  a: {type: agent, command: []}\n";

        let err = parse_text(text, Some("a")).unwrap_err();

        assert_eq!(
            err.to_string(),
            "translate.yaml: translator 'a': `command` is empty"
        );
    }

    #[test]
    fn load_reads_the_selected_translator_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("translate.yaml");
        fs::write(&path, EXAMPLE).unwrap();

        let got = load(Some(&path), Some("local")).unwrap();

        assert_eq!(got, parse_text(EXAMPLE, Some("local")).unwrap());
    }

    #[test]
    fn missing_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing.yaml");

        let err = load(Some(&path), None).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!("failed to read translator configuration {}", path.display())
        );
        assert!(err.root_cause().is::<std::io::Error>(), "{err:#}");
    }

    #[test]
    fn default_file_gives_the_selected_translator() {
        let dir = tempfile::tempdir().unwrap();
        let app_dir = dir.path().join(APP_CONFIG_DIR);
        fs::create_dir(&app_dir).unwrap();
        fs::write(app_dir.join("translate.yaml"), EXAMPLE).unwrap();

        let got = load_default(Some(dir.path()), Some("local")).unwrap();

        assert_eq!(got, parse_text(EXAMPLE, Some("local")).unwrap());
    }

    #[test]
    fn missing_default_file_is_an_error_that_names_the_option() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(APP_CONFIG_DIR).join("translate.yaml");

        let err = load_default(Some(dir.path()), None).unwrap_err();

        assert_eq!(
            err.to_string(),
            format!(
                "failed to read translator configuration {}; \
                 use --translator-config to select a different file",
                path.display()
            )
        );
        assert!(err.root_cause().is::<std::io::Error>(), "{err:#}");
    }

    #[test]
    fn no_platform_config_directory_is_an_error() {
        let err = load_default(None, None).unwrap_err();

        assert_eq!(
            err.to_string(),
            "failed to determine platform config directory; use --translator-config"
        );
    }
}
