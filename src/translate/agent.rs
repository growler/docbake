//! Run of an agent translator: one process of the agent command for one
//! file.
//!
//! The function `run` expands the placeholders in the items of `command`,
//! starts the program with no shell in the base directory, and stops it at
//! the timeout. It keeps the end of the standard output and the standard
//! error of the agent.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};

use super::config::Agent;

/// The placeholder for the task text.
const PROMPT: &str = "{prompt}";

/// The placeholder for the path of the prompt file.
const PROMPT_FILE: &str = "{prompt-file}";

/// The placeholder for the path of the target file.
const TARGET: &str = "{target}";

/// The placeholder for the path of the base directory.
const BASE: &str = "{base}";

/// The maximum number of bytes at the end of the agent output that docbake
/// keeps.
const MAX_OUTPUT: usize = 256 * 1024;

/// The time that docbake waits for the end of the output after the agent
/// process ended.
const OUTPUT_GRACE: Duration = Duration::from_secs(5);

/// The interval between two checks of the agent process.
const POLL: Duration = Duration::from_millis(50);

/// The error for a command that the operating system rejects as too long.
const TOO_LONG: &str = "the agent command is too long for the operating system; \
    use `{prompt-file}` in place of `{prompt}`";

/// The values of the placeholders for one run.
pub(crate) struct Call<'a> {
    /// The base directory. It is the working directory of the agent and the
    /// value of `{base}`.
    pub(crate) base_dir: &'a Path,
    /// The value of `{target}`: the result of `task_path` for the target
    /// file.
    pub(crate) target: &'a str,
    /// The task text: the value of `{prompt}` and the content of the file
    /// of `{prompt-file}`.
    pub(crate) prompt: &'a str,
}

/// How the agent process ended.
pub(crate) enum End {
    /// The process ended with this status.
    Exited(ExitStatus),
    /// Docbake stopped the process at the timeout.
    TimedOut,
}

/// The result of one run of the agent.
pub(crate) struct Run {
    pub(crate) end: End,
    /// The standard output and the standard error, in the order that the
    /// agent wrote them. Only the last `MAX_OUTPUT` bytes.
    pub(crate) output: Vec<u8>,
    /// True when `output` is not the full output: docbake dropped bytes
    /// from the start, or the output did not end in the grace time.
    pub(crate) incomplete: bool,
}

impl Run {
    /// Returns true when the agent ended with a success status.
    pub(crate) fn success(&self) -> bool {
        matches!(&self.end, End::Exited(status) if status.success())
    }

    /// Returns the cause of the failure, or `None` when the agent ended
    /// with a success status. `timeout` is the time limit of the run in
    /// seconds.
    pub(crate) fn failure(&self, timeout: u64) -> Option<String> {
        match &self.end {
            End::Exited(status) if status.success() => None,
            End::Exited(status) => Some(format!("the agent failed: {status}")),
            End::TimedOut => Some(format!(
                "the agent did not finish in {timeout} s; docbake stopped it"
            )),
        }
    }

    /// Returns the output as text. A byte sequence that is not valid UTF-8
    /// gives the Unicode replacement character.
    pub(crate) fn output_text(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.output)
    }
}

/// Runs the agent command of `agent` one time with the values of `call`.
///
/// A relative program name with a path separator is relative to the
/// current directory of docbake. See `run_with` for the steps and the
/// errors.
pub(crate) fn run(agent: &Agent, call: &Call<'_>) -> Result<Run> {
    let cwd = std::env::current_dir().context("failed to read the current directory")?;
    run_with(agent, call, &cwd, OUTPUT_GRACE)
}

/// Runs the agent command of `agent` one time with the values of `call`.
///
/// The steps:
///
/// 1. If an item of `command` contains `{prompt-file}`, write the task
///    text to a new file in the temporary directory of the system.
/// 2. Expand the placeholders in each item with `expand`.
/// 3. Find the program with `resolve_program`, with `cwd` as the current
///    directory.
/// 4. Start the program with no shell, in the base directory, with the
///    environment of docbake and an empty standard input. The standard
///    output and the standard error go to one pipe.
/// 5. At the timeout, stop the process with `stop`.
/// 6. Wait at most `grace` for the end of the output.
///
/// The function deletes the prompt file before it returns. On Windows, the
/// value of `{base}` has no `\\?\` prefix (see `without_verbatim_prefix`).
///
/// A result of `Ok` means that the agent started. Its exit status can be a
/// failure.
///
/// Errors:
///
/// - `command` is empty, or the program name is empty after expansion.
/// - The base directory path or the prompt file path is not valid UTF-8.
/// - The prompt file cannot be written.
/// - The program is not found.
/// - The operating system rejects the command or does not start it.
/// - Docbake cannot get the state of the agent process. Docbake stops the
///   process before it returns this error.
///
/// A message names an item as `command[N]`. It does not contain the value
/// of an item, because an item can hold a secret.
fn run_with(agent: &Agent, call: &Call<'_>, cwd: &Path, grace: Duration) -> Result<Run> {
    if agent.command.is_empty() {
        bail!("`command` is empty");
    }
    let Some(base) = call.base_dir.to_str() else {
        bail!(
            "the base directory path {} is not valid UTF-8",
            call.base_dir.display()
        );
    };
    let base = if cfg!(windows) {
        without_verbatim_prefix(base)
    } else {
        base
    };
    // The file stays until `prompt_file` is dropped at the end of the
    // function, after the agent ended.
    let prompt_file = if needs_prompt_file(&agent.command) {
        Some(write_prompt_file(call.prompt)?)
    } else {
        None
    };
    let prompt_path = match &prompt_file {
        Some(path) => path
            .to_str()
            .context("the prompt file path is not valid UTF-8")?,
        None => "",
    };
    let values = [
        (PROMPT, call.prompt),
        (PROMPT_FILE, prompt_path),
        (TARGET, call.target),
        (BASE, base),
    ];
    let items: Vec<String> = agent
        .command
        .iter()
        .map(|item| expand(item, &values))
        .collect();
    if items[0].is_empty() {
        bail!("`command[0]` is empty");
    }
    let program = resolve_program(&items[0], cwd)?;
    let (reader, writer) = io::pipe().context("failed to create a pipe for the agent output")?;
    let mut child = {
        let mut command = Command::new(program);
        command
            .args(&items[1..])
            // On Windows, the standard library removes the `\\?\` prefix
            // from the working directory with its own check. The test
            // `cmd_gets_the_base_directory_without_the_verbatim_prefix`
            // shows this. Thus this call gets the base directory as it is.
            .current_dir(call.base_dir)
            .stdin(Stdio::null())
            .stdout(
                writer
                    .try_clone()
                    .context("failed to create a pipe for the agent output")?,
            )
            .stderr(writer);
        // `command` holds the write ends of the pipe, and it is dropped at
        // the end of this block. After that, only the agent and its child
        // processes hold a write end, so the reader gets the end of the
        // output when they end.
        command.spawn().map_err(spawn_error)?
    };
    let tail = Arc::new(Mutex::new(Tail::default()));
    let (done, finished) = mpsc::channel();
    {
        let tail = Arc::clone(&tail);
        thread::spawn(move || {
            read_output(reader, &tail);
            let _ = done.send(());
        });
    }
    // A timeout that is too large for `Instant` means no time limit.
    let deadline = Instant::now().checked_add(Duration::from_secs(agent.timeout));
    let end = loop {
        let status = match child.try_wait() {
            Ok(status) => status,
            Err(err) => {
                // `Child` does not stop the process when it is dropped.
                stop(&mut child);
                return Err(err).context("failed to wait for the agent");
            }
        };
        if let Some(status) = status {
            break End::Exited(status);
        }
        let now = Instant::now();
        match deadline {
            Some(deadline) if now >= deadline => {
                stop(&mut child);
                break End::TimedOut;
            }
            Some(deadline) => thread::sleep(POLL.min(deadline - now)),
            None => thread::sleep(POLL),
        }
    };
    // A child process of the agent can hold the pipe open after the agent
    // ended. Then the reader thread stays, and it ends when that process
    // ends.
    let ended = finished.recv_timeout(grace).is_ok();
    let mut tail = tail.lock().unwrap();
    Ok(Run {
        end,
        output: Vec::from(std::mem::take(&mut tail.bytes)),
        incomplete: tail.incomplete || !ended,
    })
}

/// Returns true when an item of `command` contains `{prompt-file}`.
fn needs_prompt_file(command: &[String]) -> bool {
    command.iter().any(|item| item.contains(PROMPT_FILE))
}

/// Writes `prompt` to a new file in the temporary directory of the system
/// and returns its path. The file is deleted when the path is dropped. On
/// Unix, only the user can read the file.
fn write_prompt_file(prompt: &str) -> Result<tempfile::TempPath> {
    let mut file = tempfile::Builder::new()
        .prefix("docbake-task-")
        .suffix(".md")
        .tempfile()
        .context("failed to create the prompt file")?;
    file.write_all(prompt.as_bytes())
        .context("failed to write the prompt file")?;
    // Docbake closes the file before the agent starts. On Windows, a
    // program cannot open a file for exclusive access while a different
    // process has the file open.
    Ok(file.into_temp_path())
}

/// Replaces the placeholders in `item` in one pass from left to right.
///
/// `values` gives each placeholder with its value. The function does not
/// scan a value again, so a placeholder or a `$` in a value stays as it
/// is. Text in braces that is not a placeholder stays as it is.
fn expand(item: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(item.len());
    let mut rest = item;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        match values.iter().find(|(name, _)| rest.starts_with(name)) {
            Some((name, value)) => {
                out.push_str(value);
                rest = &rest[name.len()..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Returns the absolute path of the program `program`.
///
/// A name with no path separator is searched in the directories of `PATH`.
/// On Windows, the search also adds the extensions of `PATHEXT`. A
/// relative name with a path separator is relative to `cwd`. The result is
/// an executable file.
///
/// The message of the error does not contain the name, because the name
/// can be a secret.
fn resolve_program(program: &str, cwd: &Path) -> Result<PathBuf> {
    which::which_in(program, std::env::var_os("PATH"), cwd)
        .map_err(|_| anyhow!("`command[0]`: program not found"))
}

/// Returns the error for a program that did not start.
///
/// The message tells the user to use `{prompt-file}` when the operating
/// system rejects the command as too long or rejects an argument (for
/// example, an argument with a NUL character).
fn spawn_error(err: io::Error) -> anyhow::Error {
    // Windows gives ERROR_FILENAME_EXCED_RANGE (206) for a command line
    // that is too long.
    if err.kind() == io::ErrorKind::ArgumentListTooLong
        || (cfg!(windows) && err.raw_os_error() == Some(206))
    {
        anyhow!(TOO_LONG)
    } else if err.kind() == io::ErrorKind::InvalidInput {
        anyhow!(
            "failed to start the agent (`command[0]`): {err}; the operating system does not \
             accept an argument; use `{PROMPT_FILE}` in place of `{PROMPT}`"
        )
    } else {
        anyhow!("failed to start the agent (`command[0]`): {err}")
    }
}

/// Stops the agent process and waits for its end.
///
/// On Windows, the function first stops the process and all its child
/// processes with `taskkill /T /F`. The agent of a `.cmd` file runs as a
/// child process of `cmd.exe`, and `Child::kill` stops only `cmd.exe`.
/// On Unix, the function stops only the agent process. A child process of
/// the agent can continue.
///
/// The function ignores the errors of the kill and the wait. The kill
/// occurs before the wait, so an error of the wait does not keep the
/// process running.
fn stop(child: &mut Child) {
    if cfg!(windows) {
        // An error here leaves `Child::kill` to stop the process.
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID"])
            .arg(child.id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    // The process can end before the kill. That is not an error.
    let _ = child.kill();
    let _ = child.wait();
}

/// The end of the agent output.
#[derive(Default)]
struct Tail {
    /// The last `MAX_OUTPUT` bytes of the output, or fewer.
    bytes: VecDeque<u8>,
    /// True when bytes were dropped from the start or a read failed.
    incomplete: bool,
}

/// Reads `reader` to its end and keeps the last `MAX_OUTPUT` bytes in
/// `tail`.
///
/// The function reads all the time, so the agent does not stop on a full
/// pipe.
fn read_output(mut reader: impl Read, tail: &Mutex<Tail>) {
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let len = match reader.read(&mut buffer) {
            Ok(0) => return,
            Ok(len) => len,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => {
                tail.lock().unwrap().incomplete = true;
                return;
            }
        };
        tail.lock().unwrap().push(&buffer[..len]);
    }
}

impl Tail {
    /// Adds `bytes` at the end and keeps the last `MAX_OUTPUT` bytes.
    ///
    /// When the function drops bytes from the start, it also drops the
    /// UTF-8 continuation bytes (`0x80` to `0xBF`) at the new start, but not
    /// more than 3. A UTF-8 character has at most 3 continuation bytes. Thus
    /// the kept output does not start in a character of valid UTF-8 text.
    fn push(&mut self, bytes: &[u8]) {
        self.bytes.extend(bytes);
        if self.bytes.len() > MAX_OUTPUT {
            let excess = self.bytes.len() - MAX_OUTPUT;
            let partial = self
                .bytes
                .range(excess..)
                .take(3)
                .take_while(|byte| (0x80..=0xBF).contains(*byte))
                .count();
            self.bytes.drain(..excess + partial);
            self.incomplete = true;
        }
    }
}

/// Returns `path` without the prefix `\\?\` when the rest is a path with a
/// drive letter (`X:\`) and has fewer than 260 UTF-16 units. Otherwise it
/// returns `path` as it is.
///
/// `canonicalize` on Windows gives a path with this prefix. Many programs
/// do not accept such a path in an argument, so the value of `{base}` has
/// no prefix. A path of 260 units or more needs the prefix.
fn without_verbatim_prefix(path: &str) -> &str {
    let Some(rest) = path.strip_prefix(r"\\?\") else {
        return path;
    };
    let bytes = rest.as_bytes();
    let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\";
    if drive && rest.encode_utf16().count() < 260 {
        rest
    } else {
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns an agent translator with `command` and `timeout`.
    fn agent(command: &[&str], timeout: u64) -> Agent {
        Agent {
            command: command.iter().map(|item| item.to_string()).collect(),
            timeout,
        }
    }

    /// The values of the placeholders for the tests of `expand`.
    const VALUES: [(&str, &str); 4] = [
        (PROMPT, "P"),
        (PROMPT_FILE, "/tmp/f.md"),
        (TARGET, "../ru/a.md"),
        (BASE, "/docs"),
    ];

    #[test]
    fn expand_replaces_each_placeholder() {
        let got: Vec<String> = ["{prompt}", "{prompt-file}", "{target}", "{base}"]
            .iter()
            .map(|item| expand(item, &VALUES))
            .collect();

        assert_eq!(got, ["P", "/tmp/f.md", "../ru/a.md", "/docs"]);
    }

    #[test]
    fn expand_replaces_placeholders_inside_an_item_and_each_repeat() {
        let got = expand("--file={prompt-file} {target}:{target}{base}", &VALUES);

        assert_eq!(got, "--file=/tmp/f.md ../ru/a.md:../ru/a.md/docs");
    }

    #[test]
    fn expand_does_not_scan_a_value_again() {
        let prompt = "{target} {base} {prompt} $HOME $(echo x) $$";
        let values = [(PROMPT, prompt), (TARGET, "t"), (BASE, "b")];

        let got = expand("{prompt}", &values);

        assert_eq!(got, prompt);
    }

    #[test]
    fn expand_keeps_text_in_braces_that_is_not_a_placeholder() {
        for (item, want) in [
            ("{foo}", "{foo}"),
            ("{", "{"),
            ("}", "}"),
            ("{Prompt}", "{Prompt}"),
            ("{prompt", "{prompt"),
            ("{prompt-file", "{prompt-file"),
            ("{{prompt}}", "{P}"),
            (r#"--settings={"a":{"b":1}}"#, r#"--settings={"a":{"b":1}}"#),
            ("{ü}{prompt}", "{ü}P"),
        ] {
            assert_eq!(expand(item, &VALUES), want, "{item}");
        }
    }

    #[test]
    fn prompt_file_is_needed_only_for_an_item_with_its_placeholder() {
        let with = ["agent", "--file={prompt-file}"].map(String::from);
        let without = ["agent", "{prompt}", "{prompt-file"].map(String::from);

        assert!(needs_prompt_file(&with));
        assert!(!needs_prompt_file(&without));
    }

    #[test]
    fn tail_does_not_start_in_a_utf8_character() {
        for (start, want) in [
            // A character of 2 bytes, cut after its first byte.
            (&b"\xC3\xA9"[..], &b""[..]),
            // A character of 4 bytes, cut after its first byte.
            (&b"\xF0\x9F\x98\x80"[..], &b""[..]),
            // Not more than 3 continuation bytes are dropped.
            (&b"x\x80\x80\x80\x80"[..], &b"\x80"[..]),
            // A start that is not in a character stays.
            (&b"xy"[..], &b"y"[..]),
        ] {
            // One byte more than the maximum: the push drops the first byte.
            let end = vec![b'a'; MAX_OUTPUT + 1 - start.len()];
            let mut tail = Tail::default();

            tail.push(start);
            tail.push(&end);

            let bytes = Vec::from(tail.bytes);
            assert!(
                bytes == [want, &end].concat(),
                "{start:x?}: {:x?}",
                &bytes[..8]
            );
            assert!(tail.incomplete);
        }
    }

    #[test]
    fn verbatim_prefix_is_removed_only_from_a_short_drive_path() {
        let long = format!(r"\\?\C:\{}", "a".repeat(257));
        let max = format!(r"\\?\C:\{}", "a".repeat(256));
        for (path, want) in [
            (r"\\?\C:\docs\en", r"C:\docs\en"),
            (r"\\?\d:\", r"d:\"),
            (r"\\?\UNC\server\share\docs", r"\\?\UNC\server\share\docs"),
            (r"\\?\C:", r"\\?\C:"),
            (r"\\?\Volume{1}\docs", r"\\?\Volume{1}\docs"),
            (r"C:\docs", r"C:\docs"),
            (r"\\server\share", r"\\server\share"),
            ("/docs", "/docs"),
            (long.as_str(), long.as_str()),
            (max.as_str(), &max[4..]),
        ] {
            assert_eq!(without_verbatim_prefix(path), want, "{path}");
        }
    }

    #[test]
    fn spawn_error_tells_the_user_to_use_the_prompt_file() {
        let too_long = spawn_error(io::ErrorKind::ArgumentListTooLong.into());
        let invalid = spawn_error(io::Error::new(io::ErrorKind::InvalidInput, "bad argument"));
        let other = spawn_error(io::Error::new(io::ErrorKind::NotFound, "no file"));

        assert_eq!(
            too_long.to_string(),
            "the agent command is too long for the operating system; \
             use `{prompt-file}` in place of `{prompt}`"
        );
        assert_eq!(
            invalid.to_string(),
            "failed to start the agent (`command[0]`): bad argument; the operating system \
             does not accept an argument; use `{prompt-file}` in place of `{prompt}`"
        );
        assert_eq!(
            other.to_string(),
            "failed to start the agent (`command[0]`): no file"
        );
    }

    #[cfg(windows)]
    #[test]
    fn spawn_error_of_a_command_line_that_is_too_long_on_windows() {
        let err = spawn_error(io::Error::from_raw_os_error(206));

        assert_eq!(err.to_string(), TOO_LONG);
    }

    #[test]
    fn empty_command_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let call = Call {
            base_dir: dir.path(),
            target: "a.md",
            prompt: "P",
        };

        let err = run(&agent(&[], 10), &call).err().unwrap();

        assert_eq!(err.to_string(), "`command` is empty");
    }

    #[test]
    fn empty_program_after_expansion_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let call = Call {
            base_dir: dir.path(),
            target: "",
            prompt: "P",
        };

        let err = run(&agent(&["{target}", "x"], 10), &call).err().unwrap();

        assert_eq!(err.to_string(), "`command[0]` is empty");
    }

    #[test]
    fn missing_program_is_an_error_without_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let call = Call {
            base_dir: dir.path(),
            target: "a.md",
            prompt: "P",
        };

        let err = run(&agent(&["docbake-no-such-agent-{target}"], 10), &call)
            .err()
            .unwrap();

        assert_eq!(err.to_string(), "`command[0]`: program not found");
    }

    #[cfg(unix)]
    mod unix {
        use std::fs;

        use super::super::super::config;
        use super::*;

        /// Returns the result of `run_with` with a grace time of 10 s and the
        /// time that it took. The base directory is `base`, the target is
        /// `../ru/a.md`, and the current directory is the current directory of
        /// the process.
        fn run_in(base: &Path, agent: &Agent, prompt: &str) -> (Result<Run>, Duration) {
            let call = Call {
                base_dir: base,
                target: "../ru/a.md",
                prompt,
            };
            let start = Instant::now();
            let cwd = std::env::current_dir().unwrap();
            let run = run_with(agent, &call, &cwd, Duration::from_secs(10));
            (run, start.elapsed())
        }

        /// Returns a temporary directory and its canonical path.
        fn base() -> (tempfile::TempDir, PathBuf) {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().canonicalize().unwrap();
            (dir, path)
        }

        #[test]
        fn run_expands_the_placeholders_and_runs_in_the_base_directory() {
            let (_dir, base) = base();
            let prompt = "Translate.\nПереведи «это».\n";
            let agent = agent(
                &[
                    "sh",
                    "-c",
                    r#"pwd -P; printf '%s|' "$1" "$2" "$3"; cat "$4""#,
                    "agent",
                    "{prompt}",
                    "{target}",
                    "{base}",
                    "{prompt-file}",
                ],
                10,
            );

            let (run, _) = run_in(&base, &agent, prompt);

            let run = run.unwrap();
            assert!(run.success());
            assert!(!run.incomplete);
            assert_eq!(
                run.output_text(),
                format!(
                    "{}\n{prompt}|../ru/a.md|{}|{prompt}",
                    base.display(),
                    base.display()
                )
            );
        }

        #[test]
        fn prompt_file_is_a_private_temporary_file_that_is_deleted_after_the_run() {
            let (_dir, base) = base();
            let agent = agent(
                &[
                    "sh",
                    "-c",
                    r#"printf '%s\n' "$1"; ls -l "$1""#,
                    "agent",
                    "{prompt-file}",
                ],
                10,
            );

            let (run, _) = run_in(&base, &agent, "P");

            let run = run.unwrap();
            let text = run.output_text();
            let (path, listing) = text.split_once('\n').unwrap();
            let path = Path::new(path);
            assert!(path.starts_with(std::env::temp_dir()), "{text}");
            let name = path.file_name().unwrap().to_str().unwrap();
            assert!(name.starts_with("docbake-task-") && name.ends_with(".md"));
            // After the 10 mode characters, `ls` can show a mark for extended
            // attributes, an ACL, or an SELinux context.
            assert_eq!(listing.get(..10), Some("-rw-------"), "{text}");
            assert!(!path.exists());
        }

        #[test]
        fn placeholder_in_a_substituted_value_is_expanded() {
            let (_dir, base) = base();
            let file = base.join("translate.yaml");
            fs::write(
                &file,
                r#"translators:
  a:
    type: agent
    command: [sh, -c, "printf '%s' \"$$1\"", agent, "$(printf '{prompt}')"]
"#,
            )
            .unwrap();
            let config::Translator::Agent(agent) = config::load(Some(&file), Some("a")).unwrap()
            else {
                panic!("not an agent translator");
            };

            let (run, _) = run_in(&base, &agent, "the task");

            assert_eq!(run.unwrap().output_text(), "the task");
        }

        #[test]
        fn prompt_with_braces_and_dollar_signs_reaches_the_agent_as_written() {
            let (_dir, base) = base();
            let prompt = "{target} {base} {prompt} {prompt-file} $HOME $(echo x) $$";
            let agent = agent(
                &["sh", "-c", r#"printf '%s' "$1""#, "agent", "{prompt}"],
                10,
            );

            let (run, _) = run_in(&base, &agent, prompt);

            assert_eq!(run.unwrap().output_text(), prompt);
        }

        #[test]
        fn empty_argument_reaches_the_agent() {
            let (_dir, base) = base();
            let agent = agent(
                &[
                    "sh",
                    "-c",
                    r#"printf '%s:[%s]' "$#" "$1""#,
                    "agent",
                    "{target}",
                ],
                10,
            );
            let call = Call {
                base_dir: &base,
                target: "",
                prompt: "P",
            };
            let cwd = std::env::current_dir().unwrap();

            let run = run_with(&agent, &call, &cwd, Duration::from_secs(10)).unwrap();

            assert_eq!(run.output_text(), "1:[]");
        }

        #[test]
        fn nonzero_exit_status_is_a_failure_with_the_output_in_order() {
            let (_dir, base) = base();
            let agent = agent(
                &["sh", "-c", "echo out; echo err >&2; echo end; exit 3"],
                10,
            );

            let (run, _) = run_in(&base, &agent, "P");

            let run = run.unwrap();
            assert!(matches!(&run.end, End::Exited(status) if status.code() == Some(3)));
            assert!(!run.success());
            assert_eq!(
                run.failure(10).as_deref(),
                Some("the agent failed: exit status: 3")
            );
            assert_eq!(run.output_text(), "out\nerr\nend\n");
            assert!(!run.incomplete);
        }

        #[test]
        fn agent_gets_an_empty_standard_input() {
            let (_dir, base) = base();
            let agent = agent(&["sh", "-c", "wc -c; echo end"], 5);

            let (run, _) = run_in(&base, &agent, "P");

            let run = run.unwrap();
            assert!(run.success());
            assert_eq!(run.output_text().trim_start(), "0\nend\n");
        }

        #[test]
        fn success_status_is_no_failure() {
            let (_dir, base) = base();
            let agent = agent(&["sh", "-c", "exit 0"], 10);

            let (run, _) = run_in(&base, &agent, "P");

            let run = run.unwrap();
            assert!(run.success());
            assert_eq!(run.failure(10), None);
        }

        #[test]
        fn run_stops_the_agent_at_the_timeout() {
            let (_dir, base) = base();
            let agent = agent(&["sh", "-c", "echo started; exec sleep 30"], 1);

            let (run, elapsed) = run_in(&base, &agent, "P");

            let run = run.unwrap();
            assert!(matches!(run.end, End::TimedOut));
            assert_eq!(
                run.failure(1).as_deref(),
                Some("the agent did not finish in 1 s; docbake stopped it")
            );
            assert_eq!(run.output_text(), "started\n");
            assert!(!run.incomplete);
            assert!(elapsed >= Duration::from_secs(1), "{elapsed:?}");
            assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
        }

        #[test]
        fn output_of_a_child_process_after_the_timeout_ends_at_the_grace_time() {
            let (_dir, base) = base();
            // With a command after `sleep`, the shell does not replace itself
            // with `sleep`, so `sleep` is a child process of the agent. It
            // holds the pipe open after docbake stopped the agent.
            let agent = agent(&["sh", "-c", "echo started; sleep 5; true"], 1);
            let call = Call {
                base_dir: &base,
                target: "a.md",
                prompt: "P",
            };
            let cwd = std::env::current_dir().unwrap();
            let start = Instant::now();

            let run = run_with(&agent, &call, &cwd, Duration::from_millis(200)).unwrap();

            let elapsed = start.elapsed();
            assert!(matches!(run.end, End::TimedOut));
            assert_eq!(run.output_text(), "started\n");
            assert!(run.incomplete);
            assert!(elapsed < Duration::from_secs(3), "{elapsed:?}");
        }

        #[test]
        fn very_large_timeout_is_no_time_limit() {
            let (_dir, base) = base();
            let agent = agent(&["sh", "-c", "echo done"], u64::MAX);

            let (run, _) = run_in(&base, &agent, "P");

            let run = run.unwrap();
            assert!(run.success());
            assert_eq!(run.output_text(), "done\n");
        }

        #[test]
        fn large_output_does_not_stop_the_agent_and_only_its_end_is_kept() {
            let (_dir, base) = base();
            let agent = agent(
                &[
                    "sh",
                    "-c",
                    "head -c 2000000 /dev/zero; head -c 2000000 /dev/zero >&2; printf end",
                ],
                30,
            );

            let (run, _) = run_in(&base, &agent, "P");

            let run = run.unwrap();
            assert!(run.success());
            assert_eq!(run.output.len(), MAX_OUTPUT);
            assert!(run.output.ends_with(b"\0end"));
            assert!(run.incomplete);
        }

        #[test]
        fn output_of_the_maximum_size_is_complete() {
            let (_dir, base) = base();
            let script = format!("head -c {MAX_OUTPUT} /dev/zero");
            let agent = agent(&["sh", "-c", &script], 30);

            let (run, _) = run_in(&base, &agent, "P");

            let run = run.unwrap();
            assert_eq!(run.output.len(), MAX_OUTPUT);
            assert!(!run.incomplete);
        }

        #[test]
        fn prompt_that_is_too_long_for_an_argument_needs_the_prompt_file() {
            let (_dir, base) = base();
            // More than the limit of one argument on Linux (128 KiB, or 2 MiB
            // with 64 KiB pages) and of all arguments on macOS (1 MiB).
            let prompt = "x".repeat(3 * 1024 * 1024);
            let in_argument = agent(&["sh", "-c", "true", "agent", "{prompt}"], 10);
            let in_file = agent(
                &["sh", "-c", r#"wc -c < "$1""#, "agent", "{prompt-file}"],
                10,
            );

            let (err, _) = run_in(&base, &in_argument, &prompt);
            let (run, _) = run_in(&base, &in_file, &prompt);

            assert_eq!(err.err().unwrap().to_string(), TOO_LONG);
            assert_eq!(run.unwrap().output_text().trim(), "3145728");
        }

        #[test]
        fn prompt_with_a_nul_character_needs_the_prompt_file() {
            let (_dir, base) = base();
            let agent = agent(&["sh", "-c", "true", "agent", "{prompt}"], 10);

            let (err, _) = run_in(&base, &agent, "secret\0text");

            let message = err.err().unwrap().to_string();
            assert!(
                message.starts_with("failed to start the agent (`command[0]`): "),
                "{message}"
            );
            assert!(
                message.ends_with(
                    "; the operating system does not accept an argument; \
                     use `{prompt-file}` in place of `{prompt}`"
                ),
                "{message}"
            );
            assert!(!message.contains("secret"), "{message}");
        }

        #[test]
        fn relative_program_with_a_separator_is_relative_to_the_current_directory() {
            let (_dir, base) = base();
            let cwd_dir = tempfile::tempdir().unwrap();
            let cwd = cwd_dir.path().canonicalize().unwrap();
            // A link to the shell is an executable file that no test writes,
            // so no other process can hold it open for writing.
            std::os::unix::fs::symlink("/bin/sh", cwd.join("agent")).unwrap();
            let agent = agent(&["./agent", "-c", "pwd -P"], 10);
            let call = Call {
                base_dir: &base,
                target: "a.md",
                prompt: "P",
            };

            let program = resolve_program("./agent", &cwd).unwrap();
            let run = run_with(&agent, &call, &cwd, Duration::from_secs(10)).unwrap();

            assert_eq!(program, cwd.join("agent"));
            assert!(run.success());
            assert_eq!(run.output_text(), format!("{}\n", base.display()));
        }

        #[test]
        fn program_name_with_no_separator_is_found_on_the_path() {
            let cwd = tempfile::tempdir().unwrap();

            let program = resolve_program("sh", cwd.path()).unwrap();

            assert!(program.is_absolute(), "{}", program.display());
            assert_eq!(program.file_name().unwrap(), "sh");
        }

        #[test]
        fn base_directory_that_is_not_utf8_is_an_error() {
            use std::ffi::OsStr;
            use std::os::unix::ffi::OsStrExt;

            let call = Call {
                base_dir: Path::new(OsStr::from_bytes(b"/docs/\xff")),
                target: "a.md",
                prompt: "P",
            };

            let err = run(&agent(&["sh"], 10), &call).err().unwrap();

            assert_eq!(
                err.to_string(),
                "the base directory path /docs/\u{fffd} is not valid UTF-8"
            );
        }
    }

    #[cfg(windows)]
    mod windows {
        use super::*;

        /// Returns the result of `run` and the time that it took. The base
        /// directory is `base` and the target is `a.md`.
        fn run_in(base: &Path, agent: &Agent, grace: Duration) -> (Result<Run>, Duration) {
            let call = Call {
                base_dir: base,
                target: "a.md",
                prompt: "P",
            };
            let start = Instant::now();
            let cwd = std::env::current_dir().unwrap();
            let run = run_with(agent, &call, &cwd, grace);
            (run, start.elapsed())
        }

        #[test]
        fn cmd_exit_code_and_placeholder_reach_the_caller() {
            let dir = tempfile::tempdir().unwrap();
            let failed = agent(&["cmd", "/D", "/C", "exit 3"], 10);
            let echo = agent(&["cmd", "/D", "/C", "echo", "{target}"], 10);

            let (failed, _) = run_in(dir.path(), &failed, OUTPUT_GRACE);
            let (echo, _) = run_in(dir.path(), &echo, OUTPUT_GRACE);

            let failed = failed.unwrap();
            assert!(matches!(&failed.end, End::Exited(status) if status.code() == Some(3)));
            assert!(!failed.success());
            assert_eq!(
                failed.failure(10).as_deref(),
                Some("the agent failed: exit code: 3")
            );
            assert_eq!(echo.unwrap().output_text().trim(), "a.md");
        }

        #[test]
        fn cmd_gets_the_base_directory_without_the_verbatim_prefix() {
            let dir = tempfile::tempdir().unwrap();
            let base = dir.path().canonicalize().unwrap();
            let agent = agent(&["cmd", "/D", "/C", "cd", "&", "echo", "{base}"], 10);

            let (run, _) = run_in(&base, &agent, OUTPUT_GRACE);

            let want = without_verbatim_prefix(base.to_str().unwrap());
            assert!(!want.starts_with(r"\\?\"), "{want}");
            let run = run.unwrap();
            let text = run.output_text();
            let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
            assert_eq!(lines, [want, want]);
        }

        #[test]
        fn command_line_that_is_too_long_needs_the_prompt_file() {
            let dir = tempfile::tempdir().unwrap();
            let long = "x".repeat(40000);
            let agent = agent(&["cmd", "/D", "/C", "echo", &long], 10);

            let (run, _) = run_in(dir.path(), &agent, OUTPUT_GRACE);

            assert_eq!(run.err().unwrap().to_string(), TOO_LONG);
        }

        #[test]
        fn timeout_stops_the_child_processes_of_the_agent() {
            let dir = tempfile::tempdir().unwrap();
            let agent = agent(&["cmd", "/D", "/C", "ping -n 30 127.0.0.1 >NUL"], 1);

            let (run, elapsed) = run_in(dir.path(), &agent, Duration::from_secs(20));

            let run = run.unwrap();
            assert!(matches!(run.end, End::TimedOut));
            assert!(!run.incomplete);
            assert!(elapsed < Duration::from_secs(10), "{elapsed:?}");
        }
    }
}
