//! Translator configuration file: the translators that `translate` can use.
//! `load` replaces the `$NAME`, `$(COMMAND)`, and `$$` forms in the string
//! values of the selected translator.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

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
    /// The sampling temperature. `None` when the entry has no `temperature`
    /// key or the value is null.
    pub(crate) temperature: Option<f64>,
    /// The reasoning effort, sent as written. `None` when the entry has no
    /// `reasoning-effort` key or the value is null.
    pub(crate) reasoning_effort: Option<String>,
    /// The maximum number of model responses for one file. The default is
    /// 60.
    #[serde(default = "default_max_turns")]
    pub(crate) max_turns: u32,
    /// The time limit for one HTTP request, in seconds. The value is 1 or
    /// more. The default is 300.
    #[serde(default = "default_api_timeout")]
    pub(crate) timeout: u64,
    /// Additional HTTP headers. Empty when the entry has no `headers` key.
    #[serde(default)]
    pub(crate) headers: BTreeMap<String, String>,
    /// The result of each `$NAME` and `$(COMMAND)` form of the string
    /// values, in the order of substitution. Empty results are not in the
    /// list. The configuration file cannot set this field.
    #[serde(skip)]
    pub(crate) substituted: Vec<String>,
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
    /// The time limit for one run, in seconds. The value is 1 or more. The
    /// default is 1800.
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

/// Reads the configuration file and returns the selected translator with
/// the `$` forms in its string values replaced.
///
/// `config` is the value of `--translator-config`. Without it, the file is
/// `translate.yaml` in the application directory of the platform config
/// directory. `name` is the value of `--translator`.
///
/// The function reads the environment of the process and runs each
/// `$(COMMAND)` of the selected translator in the current directory.
///
/// A platform with no config directory, a file that cannot be read, a file
/// that `parse` rejects, and a value that `substitute_with` rejects are
/// errors.
pub(crate) fn load(config: Option<&Path>, name: Option<&str>) -> Result<Translator> {
    match config {
        Some(path) => read(path, "", name),
        None => load_default(dirs::config_dir().as_deref(), name),
    }
}

/// Reads the default configuration file and returns the selected
/// translator with the `$` forms in its string values replaced.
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

/// Reads the file `path` and returns the selected translator with the `$`
/// forms in its string values replaced.
///
/// `hint` is the end of the message for a file that cannot be read. The
/// values come from the environment of the process and from `run_shell`.
fn read(path: &Path, hint: &str, name: Option<&str>) -> Result<Translator> {
    let text = fs::read_to_string(path).with_context(|| {
        format!(
            "failed to read translator configuration {}{hint}",
            path.display()
        )
    })?;
    let (name, translator) = parse(path, &text, name)?;
    substitute_with(
        translator,
        path,
        &name,
        &|var: &str| std::env::var_os(var),
        &run_shell,
    )
}

/// Reads the text of a configuration file and returns the name of the
/// selected translator and the translator.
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
/// - The `timeout` of the selected translator is 0.
pub(crate) fn parse(path: &Path, text: &str, name: Option<&str>) -> Result<(String, Translator)> {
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
    let timeout = match &translator {
        Translator::Api(api) => api.timeout,
        Translator::Agent(agent) => agent.timeout,
    };
    if timeout == 0 {
        bail!("{path}: translator '{name}': `timeout` must be 1 or more");
    }
    Ok((name.to_string(), translator))
}

/// Replaces the `$` forms in the string values of `translator`.
///
/// `path` is the path of the configuration file and `name` is the name of
/// the translator. The function uses them only in error messages. `env`
/// gives the value of an environment variable. `shell` runs a command and
/// gives its output.
///
/// The fields are `endpoint`, `model`, `api-key`, each value of `headers`,
/// and each item of `command`, in this order. One item of `command` gives
/// one item. The numbers, `reasoning-effort`, and the keys of `headers`
/// stay as they are. An
/// `api` translator gets the results of its forms in `substituted`.
///
/// The first error stops the function, so no later command starts. A
/// message names the field and the cause. It does not contain a value or
/// the text of a command, because these can be secrets.
///
/// Errors: each error of `expand`.
fn substitute_with(
    translator: Translator,
    path: &Path,
    name: &str,
    env: &impl Fn(&str) -> Option<OsString>,
    shell: &impl Fn(&str) -> Result<String>,
) -> Result<Translator> {
    let path = path.display();
    let field = |label: &str, text: &str, parts: &mut Vec<String>| {
        expand(text, env, shell, parts)
            .map_err(|cause| anyhow!("{path}: translator '{name}': `{label}`: {cause}"))
    };
    // Each pattern names all fields, so a new field does not compile until
    // this function replaces its forms or passes it through.
    Ok(match translator {
        Translator::Api(Api {
            endpoint,
            model,
            api_key,
            temperature,
            reasoning_effort,
            max_turns,
            timeout,
            headers,
            substituted: _,
        }) => {
            let mut substituted = Vec::new();
            let endpoint = field("endpoint", &endpoint, &mut substituted)?;
            let model = field("model", &model, &mut substituted)?;
            let api_key = api_key
                .map(|key| field("api-key", &key, &mut substituted))
                .transpose()?;
            let headers = headers
                .into_iter()
                .map(|(key, value)| {
                    let value = field(&format!("headers.{key}"), &value, &mut substituted)?;
                    Ok((key, value))
                })
                .collect::<Result<_>>()?;
            Translator::Api(Api {
                endpoint,
                model,
                api_key,
                temperature,
                reasoning_effort,
                max_turns,
                timeout,
                headers,
                substituted,
            })
        }
        Translator::Agent(Agent { command, timeout }) => {
            let command = command
                .iter()
                .enumerate()
                .map(|(index, item)| field(&format!("command[{index}]"), item, &mut Vec::new()))
                .collect::<Result<_>>()?;
            Translator::Agent(Agent { command, timeout })
        }
    })
}

/// Replaces the `$` forms in `text` in one pass from left to right.
///
/// - `$NAME` gives the value of the environment variable `NAME`. The name
///   is an ASCII letter or `_`, then ASCII letters, digits, and `_`. It
///   ends at the first character that is not in this set.
/// - `$(COMMAND)` gives the output of `shell` for the command. The command
///   ends at the `)` that balances the first `(`. The command goes to
///   `shell` as written, so a `$` in the command is for the shell.
/// - `$$` gives `$`.
///
/// The function does not scan a value again: a `$` in the value of a
/// variable or in the output of a command is literal text.
///
/// The function adds the result of each `$NAME` and `$(COMMAND)` form to
/// `parts`, in order. It does not add an empty result. `$$` adds nothing.
///
/// Errors:
///
/// - A `$` starts none of the three forms.
/// - A `$(` has no balancing `)`.
/// - A variable is not set, or its value is not valid Unicode.
/// - `shell` gives an error.
///
/// A message contains the name of a variable. It does not contain a value
/// or the text of a command.
fn expand(
    text: &str,
    env: &impl Fn(&str) -> Option<OsString>,
    shell: &impl Fn(&str) -> Result<String>,
    parts: &mut Vec<String>,
) -> Result<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('$') {
        out.push_str(&rest[..start]);
        let form = &rest[start + 1..];
        if let Some(after) = form.strip_prefix('$') {
            out.push('$');
            rest = after;
        } else if let Some(after) = form.strip_prefix('(') {
            let Some(end) = command_end(after) else {
                bail!("`$(` has no closing `)`");
            };
            let output = shell(&after[..end])?;
            out.push_str(&output);
            if !output.is_empty() {
                parts.push(output);
            }
            rest = &after[end + 1..];
        } else {
            let len = name_len(form);
            if len == 0 {
                bail!("invalid `$` form; write `$$` for a literal `$`");
            }
            let var = &form[..len];
            let Some(value) = env(var) else {
                bail!("environment variable `{var}` is not set");
            };
            // The error of `into_string` holds the value, so the message
            // does not use it.
            let Ok(value) = value.into_string() else {
                bail!("environment variable `{var}` is not valid Unicode");
            };
            out.push_str(&value);
            if !value.is_empty() {
                parts.push(value);
            }
            rest = &form[len..];
        }
    }
    out.push_str(rest);
    Ok(out)
}

/// Returns the length in bytes of the variable name at the start of `text`.
/// The result is 0 when `text` does not start with a name.
fn name_len(text: &str) -> usize {
    if text.starts_with(|first: char| first.is_ascii_digit()) {
        return 0;
    }
    text.bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        .count()
}

/// Returns the byte index of the `)` that ends a command. `text` is the
/// text after `$(`. The result is `None` when no `)` balances the `(`.
///
/// The function counts parentheses only. A quote or a backslash has no
/// effect.
fn command_end(text: &str) -> Option<usize> {
    let mut depth = 1_usize;
    for (index, byte) in text.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// Runs `command` in the shell of the platform and returns its standard
/// output without the line breaks at the end.
///
/// The command runs in the current directory of the process. It gets the
/// standard input and the standard error of the process, so a program can
/// ask for a passphrase on the terminal.
///
/// Errors:
///
/// - The command has a line break and the platform is Windows.
/// - The shell does not start.
/// - The exit status of the command is not success.
/// - The output is not valid UTF-8.
///
/// A message does not contain the command or its output.
fn run_shell(command: &str) -> Result<String> {
    // `cmd` ends the command at the first line break, so only the first
    // line would run.
    if cfg!(windows) && command.contains(['\r', '\n']) {
        bail!("a `$(...)` command with a line break is not supported on Windows");
    }
    let output = shell_command(command)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|err| anyhow!("failed to run the shell for `$(...)`: {err}"))?;
    if !output.status.success() {
        bail!("the `$(...)` command failed: {}", output.status);
    }
    // The error of `from_utf8` holds the output, so the message does not
    // use it.
    let Ok(text) = String::from_utf8(output.stdout) else {
        bail!("the output of the `$(...)` command is not valid UTF-8");
    };
    Ok(text.trim_end_matches(['\r', '\n']).to_string())
}

/// Returns the shell call that runs `command`: `sh -c <command>`.
#[cfg(not(windows))]
fn shell_command(command: &str) -> Command {
    let mut shell = Command::new("sh");
    shell.arg("-c").arg(command);
    shell
}

/// Returns the shell call that runs `command`:
/// `cmd /D /S /C "<command>"`.
#[cfg(windows)]
fn shell_command(command: &str) -> Command {
    use std::os::windows::process::CommandExt;

    let mut shell = Command::new("cmd");
    // With `/D`, `cmd` does not run the AutoRun commands of the registry,
    // so their output does not go into the value. With `/S`, `cmd` removes
    // only the first quote and the last quote and runs the text between
    // them as written.
    shell
        .args(["/D", "/S", "/C"])
        .raw_arg(format!("\"{command}\""));
    shell
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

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

    /// A configuration file with two `agent` translators and no `$` form.
    /// The `default` key selects `b`.
    const TWO_AGENTS: &str = "\
default: b
translators:
  a: {type: agent, command: [run-a]}
  b: {type: agent, command: [run-b]}
";

    /// Returns the translator that `parse` gives for the text of a file
    /// with the name `translate.yaml`.
    fn parse_text(text: &str, name: Option<&str>) -> Result<Translator> {
        parse(Path::new("translate.yaml"), text, name).map(|(_, translator)| translator)
    }

    /// Returns the value of a variable of the test environment.
    fn fake_env(var: &str) -> Option<OsString> {
        let value = match var {
            "KEY" => "secret",
            "KEY2" => "other",
            "EMPTY" => "",
            "RAW" => "$KEY $(x) $$",
            "E" => "https://api.example.com/v1",
            "M" => "model-1",
            "K" => "key-1",
            "H" => "project-1",
            "PROG" => "my agent",
            _ => return None,
        };
        Some(OsString::from(value))
    }

    /// Returns a shell that puts each command in `calls` and gives the
    /// command in brackets as its output.
    fn fake_shell(calls: &RefCell<Vec<String>>) -> impl Fn(&str) -> Result<String> + '_ {
        |command: &str| {
            calls.borrow_mut().push(command.to_string());
            Ok(format!("[{command}]"))
        }
    }

    /// Returns the result of `expand` with the test environment and a shell
    /// that puts each command in `calls`.
    fn expand_text(text: &str, calls: &RefCell<Vec<String>>) -> Result<String> {
        expand(text, &fake_env, &fake_shell(calls), &mut Vec::new())
    }

    /// Returns the result of `substitute_with` with the test environment
    /// for the translator `a` of a file with the name `translate.yaml`.
    fn substitute(
        translator: Translator,
        shell: &impl Fn(&str) -> Result<String>,
    ) -> Result<Translator> {
        substitute_with(
            translator,
            Path::new("translate.yaml"),
            "a",
            &fake_env,
            shell,
        )
    }

    /// Returns the fields of an `api` translator with the given `endpoint`
    /// and `model` and the default value of each other field.
    fn api(endpoint: &str, model: &str) -> Api {
        Api {
            endpoint: endpoint.to_string(),
            model: model.to_string(),
            api_key: None,
            temperature: None,
            reasoning_effort: None,
            max_turns: 60,
            timeout: 300,
            headers: BTreeMap::new(),
            substituted: Vec::new(),
        }
    }

    #[test]
    fn example_file_gives_each_translator_as_written() {
        assert_eq!(
            parse_text(EXAMPLE, Some("gpt")).unwrap(),
            Translator::Api(Api {
                endpoint: "https://api.openai.com/v1".to_string(),
                model: "gpt-5".to_string(),
                api_key: Some("$(gpg --quiet --decrypt ~/.secrets/openai.gpg)".to_string()),
                temperature: Some(0.2),
                reasoning_effort: None,
                max_turns: 60,
                timeout: 300,
                headers: BTreeMap::from([(
                    "X-Project".to_string(),
                    "$DOCBAKE_PROJECT".to_string()
                )]),
                substituted: Vec::new(),
            })
        );
        assert_eq!(
            parse_text(EXAMPLE, Some("local")).unwrap(),
            Translator::Api(Api {
                endpoint: "http://localhost:11434/v1".to_string(),
                model: "qwen3:32b".to_string(),
                api_key: Some("$OLLAMA_KEY".to_string()),
                temperature: None,
                reasoning_effort: None,
                max_turns: 60,
                timeout: 300,
                headers: BTreeMap::new(),
                substituted: Vec::new(),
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
    fn parse_returns_the_name_of_the_selected_translator() {
        for (name, want) in [(Some("gpt"), "gpt"), (None, "claude")] {
            let (got, _) = parse(Path::new("translate.yaml"), EXAMPLE, name).unwrap();

            assert_eq!(got, want, "{name:?}");
        }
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
                temperature: None,
                reasoning_effort: None,
                max_turns: 60,
                timeout: 300,
                headers: BTreeMap::new(),
                substituted: Vec::new(),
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
                temperature: Some(1.5),
                reasoning_effort: None,
                max_turns: 7,
                timeout: 20,
                headers: BTreeMap::from([("X-A".to_string(), "b".to_string())]),
                substituted: Vec::new(),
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
        for (value, want) in [("0", Some(0.0)), ("1", Some(1.0))] {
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
    fn temperature_is_none_with_no_key_or_null_and_some_with_a_value() {
        for (entry, want) in [
            ("{type: api, endpoint: e, model: m}", None),
            (
                "{type: api, endpoint: e, model: m, temperature: null}",
                None,
            ),
            (
                "{type: api, endpoint: e, model: m, temperature: 0.7}",
                Some(0.7),
            ),
        ] {
            let text = format!("translators:\n  a: {entry}\n");

            let Translator::Api(api) = parse_text(&text, Some("a")).unwrap() else {
                panic!("not an api translator");
            };

            assert_eq!(api.temperature, want, "{entry}");
        }
    }

    #[test]
    fn reasoning_effort_is_none_with_no_key_or_null_and_some_with_a_value() {
        for (entry, want) in [
            ("{type: api, endpoint: e, model: m}", None),
            (
                "{type: api, endpoint: e, model: m, reasoning-effort: null}",
                None,
            ),
            (
                "{type: api, endpoint: e, model: m, reasoning-effort: none}",
                Some("none"),
            ),
        ] {
            let text = format!("translators:\n  a: {entry}\n");

            let Translator::Api(api) = parse_text(&text, Some("a")).unwrap() else {
                panic!("not an api translator");
            };

            assert_eq!(api.reasoning_effort.as_deref(), want, "{entry}");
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
                "{type: api, endpoint: e, model: m, reasoning-effort: 1}",
                "invalid type: integer `1`, expected a string",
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
    fn timeout_of_zero_is_an_error_for_each_type() {
        for entry in [
            "{type: api, endpoint: e, model: m, timeout: 0}",
            "{type: agent, command: [run], timeout: 0}",
        ] {
            let text = format!("translators:\n  a: {entry}\n");

            let err = parse_text(&text, Some("a")).unwrap_err();

            assert_eq!(
                err.to_string(),
                "translate.yaml: translator 'a': `timeout` must be 1 or more"
            );
        }
    }

    #[test]
    fn timeout_of_one_is_not_an_error_for_each_type() {
        for entry in [
            "{type: api, endpoint: e, model: m, timeout: 1}",
            "{type: agent, command: [run], timeout: 1}",
        ] {
            let text = format!("translators:\n  a: {entry}\n");

            let got = parse_text(&text, Some("a"));

            assert!(got.is_ok());
        }
    }

    #[test]
    fn load_reads_the_selected_translator_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("translate.yaml");
        fs::write(&path, TWO_AGENTS).unwrap();

        let got = load(Some(&path), Some("a")).unwrap();

        assert_eq!(
            got,
            Translator::Agent(Agent {
                command: vec!["run-a".to_string()],
                timeout: 1800,
            })
        );
    }

    #[test]
    fn load_replaces_the_forms_in_the_selected_translator() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("translate.yaml");
        let text = "translators:\n  a: {type: api, endpoint: e, model: a$$b}\n";
        fs::write(&path, text).unwrap();

        let got = load(Some(&path), Some("a")).unwrap();

        assert_eq!(got, Translator::Api(api("e", "a$b")));
    }

    #[test]
    fn load_error_names_the_file_and_the_translator_of_the_default_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("translate.yaml");
        let text = "default: a\ntranslators:\n  a: {type: api, endpoint: e, model: \"a$\"}\n";
        fs::write(&path, text).unwrap();

        let err = load(Some(&path), None).unwrap_err();

        let message = err.to_string();
        assert_eq!(
            message,
            format!(
                "{}: translator 'a': `model`: invalid `$` form; write `$$` for a literal `$`",
                path.display()
            )
        );
        assert_eq!(format!("{err:#}"), message);
    }

    #[cfg(unix)]
    #[test]
    fn load_runs_a_command_form_in_the_shell() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("translate.yaml");
        let text = "translators:\n  a: {type: agent, command: [run, $(printf x)]}\n";
        fs::write(&path, text).unwrap();

        let got = load(Some(&path), Some("a")).unwrap();

        assert_eq!(
            got,
            Translator::Agent(Agent {
                command: vec!["run".to_string(), "x".to_string()],
                timeout: 1800,
            })
        );
    }

    #[test]
    fn load_gives_the_value_of_a_variable_of_the_process_environment() {
        let variable = std::env::vars_os().find_map(|(var, value)| {
            let var = var.into_string().ok()?;
            let value = value.into_string().ok()?;
            let is_name = var
                .starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
                && var
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
            is_name.then_some((var, value))
        });
        let Some((var, value)) = variable else {
            eprintln!("skipped: the environment has no variable that a `$NAME` form can read");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("translate.yaml");
        let text = format!("translators:\n  a: {{type: api, endpoint: e, model: ${var}}}\n");
        fs::write(&path, text).unwrap();

        let got = load(Some(&path), Some("a")).unwrap();

        // The assert does not print the two sides, because the value can be
        // a secret.
        let want = Api {
            substituted: (!value.is_empty())
                .then(|| value.clone())
                .into_iter()
                .collect(),
            ..api("e", &value)
        };
        assert!(got == Translator::Api(want), "{var}");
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
        fs::write(app_dir.join("translate.yaml"), TWO_AGENTS).unwrap();

        let got = load_default(Some(dir.path()), Some("a")).unwrap();

        assert_eq!(
            got,
            Translator::Agent(Agent {
                command: vec!["run-a".to_string()],
                timeout: 1800,
            })
        );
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

    #[test]
    fn text_with_no_dollar_sign_stays_as_written() {
        for text in ["", "https://api.openai.com/v1"] {
            let calls = RefCell::new(Vec::new());

            let got = expand_text(text, &calls).unwrap();

            assert_eq!(got, text, "{text:?}");
            assert!(calls.borrow().is_empty(), "{text:?}");
        }
    }

    #[test]
    fn variable_form_gives_the_value_of_the_variable() {
        for (text, want) in [
            ("$KEY", "secret"),
            ("Bearer $KEY!", "Bearer secret!"),
            ("$KEY$KEY", "secretsecret"),
            ("$KEY/v1", "secret/v1"),
            ("$KEY-x", "secret-x"),
            ("a$EMPTY-b", "a-b"),
        ] {
            let calls = RefCell::new(Vec::new());

            let got = expand_text(text, &calls).unwrap();

            assert_eq!(got, want, "{text:?}");
        }
    }

    #[test]
    fn variable_name_is_the_longest_match() {
        let calls = RefCell::new(Vec::new());

        let got = expand_text("$KEY2", &calls).unwrap();
        let err = expand_text("$KEYS", &calls).unwrap_err();

        assert_eq!(got, "other");
        assert_eq!(err.to_string(), "environment variable `KEYS` is not set");
    }

    #[test]
    fn variable_that_is_not_set_is_an_error() {
        let calls = RefCell::new(Vec::new());

        let err = expand_text("$MISSING", &calls).unwrap_err();

        assert_eq!(err.to_string(), "environment variable `MISSING` is not set");
    }

    #[cfg(unix)]
    #[test]
    fn variable_value_that_is_not_unicode_is_an_error() {
        use std::os::unix::ffi::OsStringExt;

        let env = |var: &str| (var == "BAD").then(|| OsString::from_vec(vec![0xff]));
        let calls = RefCell::new(Vec::new());

        let err = expand("$BAD", &env, &fake_shell(&calls), &mut Vec::new()).unwrap_err();

        assert_eq!(
            err.to_string(),
            "environment variable `BAD` is not valid Unicode"
        );
    }

    #[test]
    fn dollar_sign_in_a_variable_value_is_literal_text() {
        let calls = RefCell::new(Vec::new());

        let got = expand_text("$RAW", &calls).unwrap();

        assert_eq!(got, "$KEY $(x) $$");
        assert!(calls.borrow().is_empty());
    }

    #[test]
    fn dollar_sign_in_command_output_is_literal_text() {
        let shell = |_: &str| Ok("$KEY $(x) $$".to_string());

        let got = expand("a$(run)b", &fake_env, &shell, &mut Vec::new()).unwrap();

        assert_eq!(got, "a$KEY $(x) $$b");
    }

    #[test]
    fn parts_are_the_results_of_the_forms_in_order() {
        let calls = RefCell::new(Vec::new());
        let mut parts = Vec::new();

        let got = expand(
            "a $(run) b $KEY c",
            &fake_env,
            &fake_shell(&calls),
            &mut parts,
        )
        .unwrap();

        assert_eq!(got, "a [run] b secret c");
        assert_eq!(parts, ["[run]", "secret"]);
    }

    #[test]
    fn two_dollar_signs_give_no_part() {
        let calls = RefCell::new(Vec::new());
        let mut parts = Vec::new();

        let got = expand("$$ $$KEY $$(x)", &fake_env, &fake_shell(&calls), &mut parts).unwrap();

        assert_eq!(got, "$ $KEY $(x)");
        assert!(parts.is_empty(), "{parts:?}");
    }

    #[test]
    fn empty_result_gives_no_part() {
        let shell = |_: &str| Ok(String::new());
        let mut parts = Vec::new();

        let got = expand("a$EMPTY$(x)b", &fake_env, &shell, &mut parts).unwrap();

        assert_eq!(got, "ab");
        assert!(parts.is_empty(), "{parts:?}");
    }

    #[test]
    fn two_dollar_signs_give_one_dollar_sign() {
        for (text, want) in [
            ("$$", "$"),
            ("a$$b", "a$b"),
            ("$$KEY", "$KEY"),
            ("$$$KEY", "$secret"),
            ("$$(x)", "$(x)"),
            ("$$$$", "$$"),
        ] {
            let calls = RefCell::new(Vec::new());

            let got = expand_text(text, &calls).unwrap();

            assert_eq!(got, want, "{text:?}");
            assert!(calls.borrow().is_empty(), "{text:?}");
        }
    }

    #[test]
    fn command_form_gives_the_text_to_the_balancing_parenthesis_to_the_shell() {
        for (text, commands, want) in [
            ("$(echo a)", vec!["echo a"], "[echo a]"),
            (
                "$(echo $(echo a))",
                vec!["echo $(echo a)"],
                "[echo $(echo a)]",
            ),
            (
                "x$(a (b) (c(d)))y",
                vec!["a (b) (c(d))"],
                "x[a (b) (c(d))]y",
            ),
            ("$(a)$(b)", vec!["a", "b"], "[a][b]"),
            ("$(a $KEY $$)", vec!["a $KEY $$"], "[a $KEY $$]"),
            // A quote does not hide a parenthesis.
            ("$(echo \")\")", vec!["echo \""], "[echo \"]\")"),
        ] {
            let calls = RefCell::new(Vec::new());

            let got = expand_text(text, &calls).unwrap();

            assert_eq!(*calls.borrow(), commands, "{text:?}");
            assert_eq!(got, want, "{text:?}");
        }
    }

    #[test]
    fn command_form_with_no_balancing_parenthesis_is_an_error() {
        for text in ["$(echo a", "$(a (b)"] {
            let calls = RefCell::new(Vec::new());

            let err = expand_text(text, &calls).unwrap_err();

            assert_eq!(err.to_string(), "`$(` has no closing `)`", "{text:?}");
            assert!(calls.borrow().is_empty(), "{text:?}");
        }
    }

    #[test]
    fn dollar_sign_that_starts_no_form_is_an_error() {
        for text in ["$", "a$", "$ x", "$1", "$5", "${KEY}", "$-", "$é"] {
            let calls = RefCell::new(Vec::new());

            let err = expand_text(text, &calls).unwrap_err();

            assert_eq!(
                err.to_string(),
                "invalid `$` form; write `$$` for a literal `$`",
                "{text:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn shell_output_loses_all_line_breaks_at_the_end() {
        for (text, want) in [
            ("printf 'a\\n'", "a"),
            ("printf a", "a"),
            ("printf 'a\\r\\n'", "a"),
            ("printf 'a\\n\\n'", "a"),
            ("printf 'a\\nb\\n'", "a\nb"),
            ("true", ""),
            ("printf 'a\\n\\r\\n\\r'", "a"),
            ("printf 'a\\r'", "a"),
            // A space or a tab at the end stays.
            ("printf 'a \\n'", "a "),
            ("printf ' a\\t\\n'", " a\t"),
            // A line break at the start stays.
            ("printf '\\n\\na\\n'", "\n\na"),
        ] {
            let got = run_shell(text).unwrap();

            assert_eq!(got, want, "{text:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn shell_command_that_fails_is_an_error_that_gives_the_exit_status() {
        let err = run_shell("exit 3").unwrap_err();

        assert_eq!(
            err.to_string(),
            "the `$(...)` command failed: exit status: 3"
        );
    }

    #[cfg(unix)]
    #[test]
    fn shell_command_that_fails_gives_a_message_without_its_output() {
        let err = run_shell("echo secret; exit 1").unwrap_err();

        assert_eq!(
            format!("{err:#}"),
            "the `$(...)` command failed: exit status: 1"
        );
    }

    #[cfg(unix)]
    #[test]
    fn shell_command_that_a_signal_stops_is_an_error() {
        let err = run_shell("kill -9 $$").unwrap_err();

        let message = err.to_string();
        assert!(
            message.starts_with("the `$(...)` command failed: signal: 9"),
            "{message}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn shell_command_runs_in_the_current_directory_of_the_process() {
        let want = std::env::current_dir().unwrap().canonicalize().unwrap();

        let got = run_shell("pwd -P").unwrap();

        assert_eq!(Path::new(&got), want);
    }

    #[cfg(unix)]
    #[test]
    fn shell_output_that_is_not_utf8_is_an_error() {
        let err = run_shell("printf '\\377'").unwrap_err();

        assert_eq!(
            format!("{err:#}"),
            "the output of the `$(...)` command is not valid UTF-8"
        );
    }

    #[cfg(unix)]
    #[test]
    fn shell_gets_the_command_text_as_written() {
        let direct = run_shell("X=1; echo $X").unwrap();
        let nested = expand("$(echo $(echo a))", &fake_env, &run_shell, &mut Vec::new()).unwrap();

        assert_eq!(direct, "1");
        assert_eq!(nested, "a");
    }

    #[cfg(windows)]
    #[test]
    fn cmd_gets_the_command_text_as_written() {
        for (text, want) in [("echo a", "a"), ("echo \"a b\"", "\"a b\"")] {
            let got = run_shell(text).unwrap();

            assert_eq!(got, want, "{text:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn cmd_command_that_fails_is_an_error_that_gives_the_exit_code() {
        let err = run_shell("exit 3").unwrap_err();

        assert_eq!(err.to_string(), "the `$(...)` command failed: exit code: 3");
    }

    #[cfg(windows)]
    #[test]
    fn command_with_a_line_break_is_an_error_on_windows() {
        let err = run_shell("echo a\necho b").unwrap_err();

        assert_eq!(
            err.to_string(),
            "a `$(...)` command with a line break is not supported on Windows"
        );
    }

    #[test]
    fn api_translator_gets_its_string_values_replaced() {
        let calls = RefCell::new(Vec::new());
        let translator = Translator::Api(Api {
            endpoint: "$E".to_string(),
            model: "$M".to_string(),
            api_key: Some("$K".to_string()),
            temperature: Some(0.2),
            reasoning_effort: Some("$K".to_string()),
            max_turns: 7,
            timeout: 20,
            headers: BTreeMap::from([("X-$K".to_string(), "$H".to_string())]),
            substituted: Vec::new(),
        });

        let got = substitute(translator, &fake_shell(&calls)).unwrap();

        assert_eq!(
            got,
            Translator::Api(Api {
                endpoint: "https://api.example.com/v1".to_string(),
                model: "model-1".to_string(),
                api_key: Some("key-1".to_string()),
                temperature: Some(0.2),
                reasoning_effort: Some("$K".to_string()),
                max_turns: 7,
                timeout: 20,
                headers: BTreeMap::from([("X-$K".to_string(), "project-1".to_string())]),
                substituted: vec![
                    "https://api.example.com/v1".to_string(),
                    "model-1".to_string(),
                    "key-1".to_string(),
                    "project-1".to_string(),
                ],
            })
        );
    }

    #[test]
    fn api_translator_with_no_api_key_stays_with_no_api_key() {
        let calls = RefCell::new(Vec::new());

        let got = substitute(Translator::Api(api("$E", "$M")), &fake_shell(&calls)).unwrap();

        assert_eq!(
            got,
            Translator::Api(Api {
                substituted: vec![
                    "https://api.example.com/v1".to_string(),
                    "model-1".to_string()
                ],
                ..api("https://api.example.com/v1", "model-1")
            })
        );
    }

    #[test]
    fn agent_translator_gets_one_item_for_each_command_item() {
        let calls = RefCell::new(Vec::new());
        let translator = Translator::Agent(Agent {
            command: ["$PROG", "-p", "{prompt}", "$(tok)"]
                .map(String::from)
                .to_vec(),
            timeout: 30,
        });

        let got = substitute(translator, &fake_shell(&calls)).unwrap();

        assert_eq!(
            got,
            Translator::Agent(Agent {
                command: ["my agent", "-p", "{prompt}", "[tok]"]
                    .map(String::from)
                    .to_vec(),
                timeout: 30,
            })
        );
        assert_eq!(*calls.borrow(), ["tok"]);
    }

    #[test]
    fn error_names_the_file_the_translator_and_the_field() {
        for (text, want) in [
            ("{type: api, endpoint: $MISSING, model: m}", "`endpoint`"),
            ("{type: api, endpoint: e, model: $MISSING}", "`model`"),
            (
                "{type: api, endpoint: e, model: m, api-key: $MISSING}",
                "`api-key`",
            ),
            (
                "{type: api, endpoint: e, model: m, headers: {X-Project: $MISSING}}",
                "`headers.X-Project`",
            ),
            ("{type: agent, command: [run, $MISSING]}", "`command[1]`"),
        ] {
            let calls = RefCell::new(Vec::new());
            let file = format!("translators:\n  a: {text}\n");
            let translator = parse_text(&file, Some("a")).unwrap();

            let err = substitute(translator, &fake_shell(&calls)).unwrap_err();

            let message = err.to_string();
            assert_eq!(
                message,
                format!(
                    "translate.yaml: translator 'a': {want}: \
                     environment variable `MISSING` is not set"
                ),
                "{text:?}"
            );
            assert_eq!(format!("{err:#}"), message, "{text:?}");
        }
    }

    #[test]
    fn error_after_a_replaced_value_does_not_give_the_value() {
        let shell = |_: &str| Err(anyhow!("the `$(...)` command failed: exit status: 1"));

        for (text, want) in [
            ("$KEY$MISSING", "environment variable `MISSING` is not set"),
            (
                "$KEY$(echo secret)",
                "the `$(...)` command failed: exit status: 1",
            ),
        ] {
            let err = substitute(Translator::Api(api("e", text)), &shell).unwrap_err();

            assert_eq!(
                format!("{err:#}"),
                format!("translate.yaml: translator 'a': `model`: {want}"),
                "{text:?}"
            );
        }
    }

    #[test]
    fn first_error_starts_no_later_command() {
        for (endpoint, model) in [("$MISSING", "$(a)"), ("$MISSING$(a)", "m")] {
            let calls = RefCell::new(Vec::new());
            let translator = Translator::Api(api(endpoint, model));

            let got = substitute(translator, &fake_shell(&calls));

            assert!(got.is_err(), "{endpoint:?}");
            assert!(calls.borrow().is_empty(), "{endpoint:?}");
        }
    }

    #[test]
    fn first_error_starts_no_command_of_a_later_header_or_command_item() {
        for text in [
            "{type: api, endpoint: e, model: m, api-key: $MISSING, \
             headers: {X-A: $(a), X-B: $(b)}}",
            "{type: agent, command: [$MISSING, $(a)]}",
        ] {
            let calls = RefCell::new(Vec::new());
            let file = format!("translators:\n  a: {text}\n");
            let translator = parse_text(&file, Some("a")).unwrap();

            let got = substitute(translator, &fake_shell(&calls));

            assert!(got.is_err(), "{text:?}");
            assert!(calls.borrow().is_empty(), "{text:?}");
        }
    }

    #[test]
    fn command_that_fails_starts_no_later_command() {
        let calls = RefCell::new(Vec::new());
        let shell = |command: &str| -> Result<String> {
            calls.borrow_mut().push(command.to_string());
            bail!("the `$(...)` command failed: exit status: 1")
        };
        let translator = Translator::Api(api("$(a)", "$(b)"));

        let got = substitute(translator, &shell);

        assert!(got.is_err());
        assert_eq!(*calls.borrow(), ["a"]);
    }

    #[test]
    fn api_fields_run_their_commands_in_field_order_and_headers_in_key_order() {
        let calls = RefCell::new(Vec::new());
        let translator = Translator::Api(Api {
            api_key: Some("$(key)".to_string()),
            headers: BTreeMap::from([
                ("X-B".to_string(), "$(header-b)".to_string()),
                ("X-A".to_string(), "$(header-a)".to_string()),
            ]),
            ..api("$(endpoint)", "$(model)")
        });

        substitute(translator, &fake_shell(&calls)).unwrap();

        assert_eq!(
            *calls.borrow(),
            ["endpoint", "model", "key", "header-a", "header-b"]
        );
    }

    #[test]
    fn command_items_run_their_commands_in_list_order() {
        let calls = RefCell::new(Vec::new());
        let translator = Translator::Agent(Agent {
            command: ["$(c)", "run", "$(a)", "$(b)"].map(String::from).to_vec(),
            timeout: 30,
        });

        substitute(translator, &fake_shell(&calls)).unwrap();

        assert_eq!(*calls.borrow(), ["c", "a", "b"]);
    }

    #[test]
    fn command_runs_one_time_for_each_form_with_the_same_text() {
        let in_one_value = RefCell::new(Vec::new());
        let in_two_fields = RefCell::new(Vec::new());
        let translator = Translator::Api(api("$(a)", "$(a)"));

        expand_text("$(a)$(a)", &in_one_value).unwrap();
        substitute(translator, &fake_shell(&in_two_fields)).unwrap();

        assert_eq!(*in_one_value.borrow(), ["a", "a"]);
        assert_eq!(*in_two_fields.borrow(), ["a", "a"]);
    }
}
