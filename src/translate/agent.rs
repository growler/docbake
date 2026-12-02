//! Run of an agent translator: one process of the agent command for one
//! file.
//!
//! The function `run` expands the placeholders in the items of `command`,
//! starts the program with no shell in the base directory, and stops it at
//! the timeout. It keeps the end of the standard output and the standard
//! error of the agent. It records the state of the base directory before
//! and after the run, and gives the changed files other than the target
//! file.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
#[cfg(unix)]
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};

use super::config::Agent;
use super::{api, blob, task_path};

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
    /// The absolute path of the target file.
    pub(crate) target_path: &'a Path,
    /// The `git` program when the base directory is in a git work tree
    /// (see `blob::work_tree_git`), or `None`.
    pub(crate) git: Option<&'a Path>,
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
    /// The files other than the target file that changed in the run, as
    /// paths relative to the base directory with `/`, sorted. A list that
    /// is not empty is a failure of the file. Docbake does not revert the
    /// files.
    pub(crate) changed_files: Vec<String>,
}

impl Run {
    /// Returns true when the agent ended with a success status.
    #[cfg(test)]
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
///
/// The function records the state of the base directory with `dir_state`
/// before and after `run_with`, and puts the changed files other than the
/// target file in `Run::changed_files`. The prompt file does not exist at
/// the two times. An error of `dir_state` is an error of the function.
pub(crate) fn run(agent: &Agent, call: &Call<'_>) -> Result<Run> {
    let cwd = std::env::current_dir().context("failed to read the current directory")?;
    let before = dir_state(call.base_dir, call.git)
        .context("failed to record the state of the base directory")?;
    let mut run = run_with(agent, call, &cwd, OUTPUT_GRACE)?;
    let after = dir_state(call.base_dir, call.git)
        .context("failed to record the state of the base directory after the agent run")?;
    run.changed_files = changed_files(&before, &after, call.target, call.target_path);
    Ok(run)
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
/// `Run::changed_files` is empty.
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
        changed_files: Vec::new(),
    })
}

/// The state of one file of the base directory.
#[derive(Debug)]
struct FileState {
    /// The path of the file. It is not part of the comparison.
    path: PathBuf,
    /// The two status letters of `git status`, or `None` outside a git
    /// work tree.
    status: Option<[u8; 2]>,
    /// The git blob ID of the content, or `None` (see `file_hash`).
    hash: Option<String>,
}

/// The state of the files of the base directory. The key is the path
/// relative to the base directory, with `/` between the names, as bytes.
type DirState = BTreeMap<Vec<u8>, FileState>;

/// Returns the state of the base directory `base`.
///
/// With `git`, the state has each entry of
/// `git status --porcelain -uall` below `base`, with its status letters
/// and the hash of the file. A change to an ignored file is not in the
/// state. Without `git`, the state has each Markdown file that
/// `api::markdown_files` finds, with its hash.
///
/// Errors: git does not start, or a git command ends with a status that is
/// not zero.
fn dir_state(base: &Path, git: Option<&Path>) -> Result<DirState> {
    let Some(git) = git else {
        return Ok(api::markdown_files(base)
            .into_iter()
            .map(|path| {
                let file = FileState {
                    hash: file_hash(&path),
                    status: None,
                    path,
                };
                (task_path(base, &file.path).into_bytes(), file)
            })
            .collect());
    };
    let out = blob::run(git, base, |cmd| {
        cmd.args(["rev-parse", "--show-prefix"]);
    })?;
    if !out.status.success() {
        bail!(
            "git rev-parse failed in {}: {}",
            base.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    // A directory name can end in a space, so only the final line feed is
    // removed.
    let mut prefix = out.stdout;
    if prefix.last() == Some(&b'\n') {
        prefix.pop();
    }
    // `--no-optional-locks` keeps git from a write to the index.
    let out = blob::run(git, base, |cmd| {
        cmd.args([
            "--no-optional-locks",
            "status",
            "--porcelain",
            "-z",
            "-uall",
            "--",
            ".",
        ]);
    })?;
    if !out.status.success() {
        bail!(
            "git status failed in {}: {}",
            base.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(parse_status(&prefix, &out.stdout)
        .into_iter()
        .map(|(name, status)| {
            let path = git_path(base, name);
            let file = FileState {
                hash: file_hash(&path),
                status: Some(status),
                path,
            };
            (name.to_vec(), file)
        })
        .collect())
}

/// Returns the entries of the output of `git status --porcelain -z` that
/// are below `prefix`: each path without `prefix`, with its two status
/// letters.
///
/// A path in the output is relative to the top of the work tree. A rename
/// or a copy gives two entries with the same letters: the new path and the
/// original path. A `##` record (the branch) is not an entry.
fn parse_status<'a>(prefix: &[u8], stdout: &'a [u8]) -> Vec<(&'a [u8], [u8; 2])> {
    let mut entries = Vec::new();
    let mut fields = stdout.split(|&byte| byte == 0);
    while let Some(field) = fields.next() {
        if field.len() < 4 {
            continue;
        }
        let status = [field[0], field[1]];
        if &status == b"##" {
            continue;
        }
        let mut paths = vec![&field[3..]];
        if status.iter().any(|letter| matches!(letter, b'R' | b'C')) {
            paths.extend(fields.next());
        }
        for path in paths {
            if let Some(name) = path.strip_prefix(prefix) {
                entries.push((name, status));
            }
        }
    }
    entries
}

/// Returns the path of `name`, a path relative to `base` with `/` between
/// the names.
///
/// The function adds the names to `base` one by one. On Windows, a path
/// with the `\\?\` prefix does not accept `/` as a separator.
fn git_path(base: &Path, name: &[u8]) -> PathBuf {
    let mut path = base.to_path_buf();
    for part in name
        .split(|&byte| byte == b'/')
        .filter(|part| !part.is_empty())
    {
        #[cfg(unix)]
        path.push(OsStr::from_bytes(part));
        #[cfg(not(unix))]
        path.push(String::from_utf8_lossy(part).as_ref());
    }
    path
}

/// Returns the git blob ID of the file `path`: of the content of a regular
/// file, or of the link text of a symbolic link, as git does.
///
/// The result is `None` when the path does not exist, is of a different
/// type, or cannot be read. The function does not follow a symbolic link,
/// and it checks the type before it opens the file, so a FIFO does not
/// block it.
fn file_hash(path: &Path) -> Option<String> {
    let kind = fs::symlink_metadata(path).ok()?.file_type();
    if kind.is_symlink() {
        let text = fs::read_link(path).ok()?;
        return Some(blob::blob_id(text.as_os_str().as_encoded_bytes()));
    }
    if !kind.is_file() {
        return None;
    }
    fs::read(path).ok().map(|bytes| blob::blob_id(&bytes))
}

/// Returns the keys of the files that are different in `before` and
/// `after`, other than the target file, as UTF-8 text in the byte order of
/// the keys. A key that is not valid UTF-8 gives text with U+FFFD.
///
/// A file is different when it is in only one state, or when its status
/// letters or its hash changed. A file is the target file when its key is
/// equal to the bytes of `target`, or when its path and `target_path` are
/// the same file. The second check uses the path of the after state, or
/// the path of the before state for a file that is only in the before
/// state. It finds the target when git gives the name in a different
/// letter case or Unicode form, and it also finds a hard link to the
/// target file. It applies only when both paths are regular files, so it
/// does not follow a symbolic link and a FIFO does not block it.
fn changed_files(
    before: &DirState,
    after: &DirState,
    target: &str,
    target_path: &Path,
) -> Vec<String> {
    let regular = |path: &Path| fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file());
    let keys: BTreeSet<&Vec<u8>> = before.keys().chain(after.keys()).collect();
    keys.into_iter()
        .filter(|key| {
            let (old, new) = (before.get(*key), after.get(*key));
            let changed = match (old, new) {
                (Some(old), Some(new)) => old.status != new.status || old.hash != new.hash,
                _ => true,
            };
            changed && key.as_slice() != target.as_bytes() && {
                let file = new.or(old).expect("each key is in a state");
                !(regular(&file.path)
                    && regular(target_path)
                    && same_file::is_same_file(&file.path, target_path).unwrap_or(false))
            }
        })
        .map(|key| String::from_utf8_lossy(key).into_owned())
        .collect()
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
    use super::super::tests::{commit, git, init_repo, skip, write};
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
            target_path: &dir.path().join("a.md"),
            git: None,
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
            target_path: dir.path(),
            git: None,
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
            target_path: &dir.path().join("a.md"),
            git: None,
            prompt: "P",
        };

        let err = run(&agent(&["docbake-no-such-agent-{target}"], 10), &call)
            .err()
            .unwrap();

        assert_eq!(err.to_string(), "`command[0]`: program not found");
    }

    /// Returns the path of `name`, a path relative to `dir` with `/`.
    fn below(dir: &Path, name: &str) -> PathBuf {
        name.split('/')
            .fold(dir.to_path_buf(), |path, part| path.join(part))
    }

    /// Writes each file of `files` (a path relative to `dir` with `/`, and
    /// the text).
    fn write_files(dir: &Path, files: &[(&str, &str)]) {
        for (name, text) in files {
            write(&below(dir, name), text);
        }
    }

    /// Records the state of `base`, calls `change`, records the state
    /// again, and returns the changed files other than the target `target`.
    fn changes(
        base: &Path,
        git: Option<&Path>,
        target: &str,
        change: impl FnOnce(),
    ) -> Vec<String> {
        all_changes(base, git, target, change).0
    }

    /// Records the state of `base`, calls `change`, and records the state
    /// again. Returns the changed files other than the target `target`, and
    /// all changed files.
    fn all_changes(
        base: &Path,
        git: Option<&Path>,
        target: &str,
        change: impl FnOnce(),
    ) -> (Vec<String>, Vec<String>) {
        let before = dir_state(base, git).unwrap();
        change();
        let after = dir_state(base, git).unwrap();
        (
            changed_files(&before, &after, target, &below(base, target)),
            changed_files(&before, &after, "", &base.join("no such file")),
        )
    }

    /// Returns a git repository with `files` committed, its directory
    /// `docs`, and the `git` program.
    fn repo_with(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let repo = init_repo();
        write_files(repo.path(), files);
        commit(repo.path());
        let base = repo.path().join("docs");
        fs::create_dir_all(&base).unwrap();
        let git = blob::work_tree_git(&base).unwrap();
        (repo, base, git)
    }

    #[test]
    fn git_state_gives_the_changed_files_other_than_the_target() {
        if skip("git_state_gives_the_changed_files_other_than_the_target") {
            return;
        }
        let (repo, base, git) = repo_with(&[
            (".gitignore", "docs/ignored.md\n"),
            ("docs/a.md", "a\n"),
            ("docs/b.md", "b\n"),
            ("docs/same.md", "same\n"),
            ("docs/ru/t.md", "t\n"),
            ("docs/ignored.md", "i\n"),
            ("top.md", "top\n"),
        ]);
        write_files(&base, &[("u.md", "u\n"), ("Über uns.md", "ü\n")]);

        let changed = changes(&base, Some(&git), "ru/t.md", || {
            write_files(
                &base,
                &[
                    ("a.md", "a2\n"),
                    ("new/n.md", "n\n"),
                    ("u.md", "u2\n"),
                    ("Über uns.md", "ü2\n"),
                    ("ru/t.md", "t2\n"),
                    ("ignored.md", "i2\n"),
                ],
            );
            write(&repo.path().join("top.md"), "top2\n");
            fs::remove_file(base.join("b.md")).unwrap();
        });

        assert_eq!(changed, ["a.md", "b.md", "new/n.md", "u.md", "Über uns.md"]);
    }

    #[test]
    fn git_state_compares_the_content_of_a_file_that_was_modified_before_the_run() {
        if skip("git_state_compares_the_content_of_a_file_that_was_modified_before_the_run") {
            return;
        }
        let (_repo, base, git) = repo_with(&[
            ("docs/m1.md", "m\n"),
            ("docs/m2.md", "m\n"),
            ("docs/m3.md", "m\n"),
        ]);
        write_files(
            &base,
            &[("m1.md", "x\n"), ("m2.md", "x\n"), ("m3.md", "x\n")],
        );

        let changed = changes(&base, Some(&git), "t.md", || {
            write_files(&base, &[("m1.md", "y\n"), ("m3.md", "m\n")]);
        });

        assert_eq!(changed, ["m1.md", "m3.md"]);
    }

    #[test]
    fn git_add_of_a_file_with_equal_content_is_a_change() {
        if skip("git_add_of_a_file_with_equal_content_is_a_change") {
            return;
        }
        let (repo, base, program) = repo_with(&[("docs/a.md", "a\n")]);
        write(&base.join("a.md"), "a2\n");

        let changed = changes(&base, Some(&program), "t.md", || {
            git(repo.path(), &["add", "docs/a.md"]);
        });

        assert_eq!(changed, ["a.md"]);
    }

    #[test]
    fn unchanged_directory_has_no_changed_files() {
        let dir = tempfile::tempdir().unwrap();
        write_files(dir.path(), &[("a.md", "a\n"), ("b.md", "b\n")]);

        let plain = changes(dir.path(), None, "t.md", || {
            write(&dir.path().join("a.md"), "a\n");
        });

        assert_eq!(plain, Vec::<String>::new());
        if skip("unchanged_directory_has_no_changed_files") {
            return;
        }
        let (_repo, base, git) = repo_with(&[("docs/a.md", "a\n"), ("docs/c.md", "c\n")]);
        write(&base.join("a.md"), "a2\n");

        let in_git = changes(&base, Some(&git), "t.md", || {
            write_files(&base, &[("a.md", "a2\n"), ("c.md", "c\n")]);
        });

        assert_eq!(in_git, Vec::<String>::new());
    }

    #[test]
    fn plain_state_gives_the_changed_markdown_files() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        write_files(
            base,
            &[
                ("a.md", "a\n"),
                ("b.md", "b\n"),
                ("notes.txt", "n\n"),
                ("ru/t.md", "t\n"),
                (".hidden/h.md", "h\n"),
            ],
        );

        let changed = changes(base, None, "ru/t.md", || {
            write_files(
                base,
                &[
                    ("a.md", "a2\n"),
                    ("sub/n.MD", "n\n"),
                    ("notes.txt", "n2\n"),
                    ("ru/t.md", "t2\n"),
                    (".hidden/h.md", "h2\n"),
                ],
            );
            fs::remove_file(base.join("b.md")).unwrap();
        });

        assert_eq!(changed, ["a.md", "b.md", "sub/n.MD"]);
    }

    #[test]
    fn hard_link_to_the_target_is_not_a_changed_file() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("ru").join("t.md"), "t\n");
        fs::hard_link(
            dir.path().join("ru").join("t.md"),
            dir.path().join("alias.md"),
        )
        .unwrap();

        let (plain, all) = all_changes(dir.path(), None, "ru/t.md", || {
            write(&dir.path().join("ru").join("t.md"), "t2\n");
        });

        assert_eq!(plain, Vec::<String>::new());
        assert_eq!(all, ["alias.md", "ru/t.md"]);
        if skip("hard_link_to_the_target_is_not_a_changed_file") {
            return;
        }
        let repo = init_repo();
        let base = repo.path().join("docs");
        write(&base.join("ru").join("t.md"), "t\n");
        fs::hard_link(base.join("ru").join("t.md"), base.join("alias.md")).unwrap();
        commit(repo.path());
        let git = blob::work_tree_git(&base).unwrap();

        let (in_git, all) = all_changes(&base, Some(&git), "ru/t.md", || {
            write(&base.join("ru").join("t.md"), "t2\n");
        });

        assert_eq!(in_git, Vec::<String>::new());
        assert_eq!(all, ["alias.md", "ru/t.md"]);
    }

    #[test]
    fn target_in_a_different_letter_case_is_not_a_changed_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("probe"), "").unwrap();
        if !dir.path().join("PROBE").exists() {
            // The file system does not ignore the letter case.
            return;
        }
        write(&dir.path().join("ru").join("a.md"), "a\n");

        let (plain, all) = all_changes(dir.path(), None, "ru/A.md", || {
            write(&dir.path().join("ru").join("A.md"), "a2\n");
        });

        assert_eq!(plain, Vec::<String>::new());
        assert_eq!(all, ["ru/a.md"]);
        if skip("target_in_a_different_letter_case_is_not_a_changed_file") {
            return;
        }
        let (_repo, base, git) = repo_with(&[("docs/ru/a.md", "a\n")]);

        let (in_git, all) = all_changes(&base, Some(&git), "ru/A.md", || {
            write(&base.join("ru").join("A.md"), "a2\n");
        });
        // The change writes the committed text again, so the modified file
        // is only in the state before the change.
        let (restored, all_restored) = all_changes(&base, Some(&git), "ru/A.md", || {
            write(&base.join("ru").join("A.md"), "a\n");
        });

        assert_eq!(in_git, Vec::<String>::new());
        assert_eq!(all, ["ru/a.md"]);
        assert_eq!(restored, Vec::<String>::new());
        assert_eq!(all_restored, ["ru/a.md"]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn target_with_a_decomposed_name_is_not_a_changed_file() {
        if skip("target_with_a_decomposed_name_is_not_a_changed_file") {
            return;
        }
        let tracked = "ru/U\u{308}ber.md";
        let new = "ru/neu U\u{308}ber.md";
        let (_repo, base, git) = repo_with(&[(&format!("docs/{tracked}"), "t\n")]);
        write(&below(&base, tracked), "t2\n");
        let status = blob::run(&git, &base, |cmd| {
            cmd.args(["status", "--porcelain", "-z"]);
        })
        .unwrap();
        let status = String::from_utf8_lossy(&status.stdout);
        assert!(status.contains("docs/ru/\u{dc}ber.md"), "{status:?}");

        let (modified, all_modified) = all_changes(&base, Some(&git), tracked, || {
            write(&below(&base, tracked), "t3\n");
        });
        let (created, all_created) = all_changes(&base, Some(&git), new, || {
            write(&below(&base, new), "n\n");
        });
        // The change writes the committed text again, so the modified file
        // is only in the state before the change.
        let (restored, all_restored) = all_changes(&base, Some(&git), tracked, || {
            write(&below(&base, tracked), "t\n");
        });

        assert_eq!(modified, Vec::<String>::new());
        assert_eq!(all_modified, ["ru/\u{dc}ber.md"]);
        assert_eq!(created, Vec::<String>::new());
        assert_eq!(all_created, ["ru/neu \u{dc}ber.md"]);
        assert_eq!(restored, Vec::<String>::new());
        assert_eq!(all_restored, ["ru/\u{dc}ber.md"]);
    }

    #[test]
    fn deleted_target_is_not_a_changed_file() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("ru").join("t.md"), "t\n");

        let (plain, all) = all_changes(dir.path(), None, "ru/t.md", || {
            fs::remove_file(dir.path().join("ru").join("t.md")).unwrap();
        });

        assert_eq!(plain, Vec::<String>::new());
        assert_eq!(all, ["ru/t.md"]);
        if skip("deleted_target_is_not_a_changed_file") {
            return;
        }
        let (_repo, base, git) = repo_with(&[("docs/ru/t.md", "t\n")]);

        let (in_git, all) = all_changes(&base, Some(&git), "ru/t.md", || {
            fs::remove_file(base.join("ru").join("t.md")).unwrap();
        });

        assert_eq!(in_git, Vec::<String>::new());
        assert_eq!(all, ["ru/t.md"]);
    }

    #[test]
    fn git_rev_parse_failure_is_an_error() {
        if skip("git_rev_parse_failure_is_an_error") {
            return;
        }
        let repo = init_repo();
        let mut config = fs::OpenOptions::new()
            .append(true)
            .open(repo.path().join(".git").join("config"))
            .unwrap();
        config.write_all(b"not valid config [\n").unwrap();
        let git = which::which("git").unwrap();

        let err = format!("{:#}", dir_state(repo.path(), Some(&git)).unwrap_err());

        assert!(err.contains("git rev-parse failed"), "{err}");
        assert!(err.contains("bad config line"), "{err}");
    }

    #[test]
    fn git_status_failure_is_an_error() {
        if skip("git_status_failure_is_an_error") {
            return;
        }
        let repo = init_repo();
        // `rev-parse --show-prefix` does not read the index, `status` does.
        fs::write(repo.path().join(".git").join("index"), "x").unwrap();
        let git = which::which("git").unwrap();

        let err = format!("{:#}", dir_state(repo.path(), Some(&git)).unwrap_err());

        assert!(err.contains("git status failed"), "{err}");
    }

    #[test]
    fn git_state_does_not_write_the_index() {
        if skip("git_state_does_not_write_the_index") {
            return;
        }
        let (repo, base, git) = repo_with(&[("docs/a.md", "a\n")]);
        // Equal bytes with a different modification time: a `git status`
        // that can write the index refreshes the entry of the file.
        let file = fs::File::create(base.join("a.md")).unwrap();
        (&file).write_all(b"a\n").unwrap();
        file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1_000_000_000))
            .unwrap();
        drop(file);
        let index = repo.path().join(".git").join("index");
        let before = fs::read(&index).unwrap();

        dir_state(&base, Some(&git)).unwrap();

        assert!(fs::read(&index).unwrap() == before, "the index changed");
    }

    #[test]
    fn keys_that_are_not_utf8_are_different_files() {
        let state = |first: &str| -> DirState {
            [(b"\xfe.md", first), (b"\xff.md", "b")]
                .into_iter()
                .map(|(key, hash)| {
                    let file = FileState {
                        path: PathBuf::from("no such file"),
                        status: Some(*b" M"),
                        hash: Some(hash.to_string()),
                    };
                    (key.to_vec(), file)
                })
                .collect()
        };
        let (before, after) = (state("a"), state("a2"));
        let missing = Path::new("no such target");

        let changed = changed_files(&before, &after, "t.md", missing);
        let with_lossy_target = changed_files(&before, &after, "\u{fffd}.md", missing);

        assert_eq!(changed, ["\u{fffd}.md"]);
        assert_eq!(with_lossy_target, ["\u{fffd}.md"]);
    }

    #[test]
    fn parse_status_reads_renames_and_skips_branch_lines() {
        let stdout = b"## main\0R  docs/new.md\0docs/old.md\0?? docs/x y.md\0 M other/z.md\0";

        let below_docs = parse_status(b"docs/", stdout);
        let at_top = parse_status(b"", stdout);

        let below_docs: Vec<_> = below_docs
            .iter()
            .map(|(name, status)| (String::from_utf8_lossy(name), *status))
            .collect();
        assert_eq!(
            below_docs,
            [
                ("new.md".into(), *b"R "),
                ("old.md".into(), *b"R "),
                ("x y.md".into(), *b"??"),
            ]
        );
        let names: Vec<&[u8]> = at_top.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            [
                &b"docs/new.md"[..],
                b"docs/old.md",
                b"docs/x y.md",
                b"other/z.md"
            ]
        );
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
                target_path: &base.join("../ru/a.md"),
                git: None,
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
                target_path: &base,
                git: None,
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
                target_path: &base.join("a.md"),
                git: None,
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
                target_path: &base.join("a.md"),
                git: None,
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
                target_path: &Path::new(OsStr::from_bytes(b"/docs/\xff")).join("a.md"),
                git: None,
                prompt: "P",
            };

            let err = run(&agent(&["sh"], 10), &call).err().unwrap();

            assert_eq!(
                err.to_string(),
                "the base directory path /docs/\u{fffd} is not valid UTF-8"
            );
        }

        /// Returns the result of `run` in `base` with `git`. The agent
        /// writes the target `ru/a.md` and `other.md`, and reads the prompt
        /// file.
        fn run_agent(base: &Path, git: Option<&Path>) -> Run {
            let agent = agent(
                &[
                    "sh",
                    "-c",
                    r#"mkdir -p ru; echo x > "$1"; echo y > other.md; cat "$2" > /dev/null"#,
                    "agent",
                    "{target}",
                    "{prompt-file}",
                ],
                10,
            );
            let call = Call {
                base_dir: base,
                target: "ru/a.md",
                target_path: &base.join("ru/a.md"),
                git,
                prompt: "P",
            };
            run(&agent, &call).unwrap()
        }

        #[test]
        fn run_gives_the_files_that_the_agent_changed() {
            if skip("run_gives_the_files_that_the_agent_changed") {
                return;
            }
            let (_repo, base, git) = repo_with(&[("docs/a.md", "a\n")]);

            let run = run_agent(&base, Some(&git));

            assert!(run.success());
            assert_eq!(run.changed_files, ["other.md"]);
        }

        #[test]
        fn run_outside_a_git_repository_gives_the_changed_markdown_files() {
            let (_dir, base) = base();

            let run = run_agent(&base, None);

            assert!(run.success());
            assert_eq!(run.changed_files, ["other.md"]);
        }

        #[test]
        fn file_that_cannot_be_read_is_no_error() {
            use std::os::unix::fs::PermissionsExt;

            let (_dir, base) = base();
            let locked = base.join("locked.md");
            write(&locked, "secret\n");
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
            if fs::read(&locked).is_ok() {
                // The process can read all files.
                return;
            }

            let plain = changes(&base, None, "t.md", || {});

            assert_eq!(plain, Vec::<String>::new());
            if skip("file_that_cannot_be_read_is_no_error") {
                return;
            }
            let (_repo, base, git) = repo_with(&[("docs/a.md", "a\n")]);
            let locked = base.join("locked.md");
            write(&locked, "secret\n");
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

            let in_git = changes(&base, Some(&git), "t.md", || {});

            assert_eq!(in_git, Vec::<String>::new());
        }

        /// Makes a FIFO at `path`. Returns false when `mkfifo` cannot
        /// start.
        fn mkfifo(path: &Path) -> bool {
            match Command::new("mkfifo").arg(path).status() {
                Ok(status) => {
                    assert!(status.success(), "mkfifo failed");
                    true
                }
                Err(_) => false,
            }
        }

        #[test]
        fn fifo_does_not_block_the_state() {
            if skip("fifo_does_not_block_the_state") {
                return;
            }
            let (_repo, base, git) = repo_with(&[
                ("docs/a.md", "a\n"),
                ("docs/b.md", "b\n"),
                ("docs/ru/t.md", "t\n"),
            ]);
            fs::remove_file(base.join("b.md")).unwrap();
            if !mkfifo(&base.join("b.md")) {
                eprintln!("skipping fifo_does_not_block_the_state: mkfifo not found");
                return;
            }
            std::os::unix::fs::symlink("b.md", base.join("old link.md")).unwrap();

            // A call that blocks fails the test and does not stop it.
            let (send, receive) = mpsc::channel();
            thread::spawn(move || {
                let changed = changes(&base, Some(&git), "ru/t.md", || {
                    fs::remove_file(base.join("a.md")).unwrap();
                    assert!(mkfifo(&base.join("a.md")));
                    std::os::unix::fs::symlink("a.md", base.join("link.md")).unwrap();
                });
                let _ = send.send(changed);
            });
            let changed = receive
                .recv_timeout(Duration::from_secs(10))
                .expect("the state of the base directory blocked on a FIFO");

            assert_eq!(changed, ["a.md", "link.md"]);
        }

        #[test]
        fn symbolic_link_has_the_hash_of_its_link_text() {
            if skip("symbolic_link_has_the_hash_of_its_link_text") {
                return;
            }
            let (repo, base, git) = repo_with(&[("docs/a.md", "a\n")]);
            write_files(&base, &[("x.md", "same\n"), ("y.md", "same\n")]);
            write(&repo.path().join("outside.md"), "o\n");
            std::os::unix::fs::symlink("../outside.md", base.join("out.md")).unwrap();
            std::os::unix::fs::symlink("x.md", base.join("moved.md")).unwrap();

            let changed = changes(&base, Some(&git), "t.md", || {
                write(&repo.path().join("outside.md"), "o2\n");
                fs::remove_file(base.join("moved.md")).unwrap();
                std::os::unix::fs::symlink("y.md", base.join("moved.md")).unwrap();
            });

            assert_eq!(changed, ["moved.md"]);
        }

        #[test]
        fn symbolic_link_to_the_target_is_a_file_of_its_own() {
            if skip("symbolic_link_to_the_target_is_a_file_of_its_own") {
                return;
            }
            let (_repo, base, git) = repo_with(&[("docs/ru/t.md", "t\n")]);
            std::os::unix::fs::symlink("ru/t.md", base.join("old.md")).unwrap();

            let changed = changes(&base, Some(&git), "ru/t.md", || {
                write(&base.join("ru").join("t.md"), "t2\n");
                std::os::unix::fs::symlink("ru/t.md", base.join("new.md")).unwrap();
            });

            assert_eq!(changed, ["new.md"]);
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
                target_path: &base.join("a.md"),
                git: None,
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
