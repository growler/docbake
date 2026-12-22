//! Git blob IDs and access to blobs in the git object database.

use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use anyhow::{bail, Context, Result};
use sha1::{Digest, Sha1};

/// The reason why there is no baseline text.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NoBaseline {
    /// The `git` program is not on PATH.
    GitNotFound,
    /// The directory is not in a git repository.
    NotRepository,
    /// The repository does not contain the blob with this ID.
    BlobNotFound(String),
    /// The repository uses an object format other than SHA-1.
    UnsupportedObjectFormat(String),
}

impl fmt::Display for NoBaseline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoBaseline::GitNotFound => f.write_str("git not found"),
            NoBaseline::NotRepository => f.write_str("not in a git repository"),
            NoBaseline::BlobNotFound(hash) => {
                write!(f, "the git repository does not contain blob {hash}")
            }
            NoBaseline::UnsupportedObjectFormat(format) => {
                write!(f, "the git repository uses the {format} object format")
            }
        }
    }
}

/// Returns the git blob ID of `bytes` as 40 lower-case hex digits.
///
/// The ID is the SHA-1 of `blob <len>\0` followed by `bytes`.
pub(crate) fn blob_id(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("blob {}\0", bytes.len()).as_bytes());
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Returns the text of the blob `hash` from the git repository of `dir`.
///
/// `hash` must be 40 hex digits; any other value is an error. The text is
/// the blob content as is. A blob that is not valid UTF-8 is an error.
pub(crate) fn baseline(dir: &Path, hash: &str) -> Result<Result<String, NoBaseline>> {
    if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("invalid blob id '{hash}'");
    }
    let git = match probe("git", dir)? {
        Ok(git) => git,
        Err(reason) => return Ok(Err(reason)),
    };
    let out = run(&git, dir, |cmd| {
        cmd.args(["cat-file", "blob", "--", hash]);
    })?;
    if !out.status.success() {
        return Ok(Err(NoBaseline::BlobNotFound(hash.to_string())));
    }
    let text = String::from_utf8(out.stdout)
        .with_context(|| format!("git blob {hash} is not valid UTF-8"))?;
    Ok(Ok(text))
}

/// Writes the content of `path` to the git object database of the
/// repository of `dir`, without filters.
///
/// `path` is absolute, or relative to `dir`. Outside a git repository, in a
/// repository with an object format other than SHA-1, or when git is not on
/// PATH, the function does nothing.
pub(crate) fn store_blob(dir: &Path, path: &Path) -> Result<()> {
    let git = match probe("git", dir)? {
        Ok(git) => git,
        Err(_) => return Ok(()),
    };
    let out = run(&git, dir, |cmd| {
        cmd.args(["hash-object", "-w", "--no-filters", "--"])
            .arg(path);
    })?;
    if !out.status.success() {
        bail!(
            "git hash-object failed for {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

/// Does `store_blob` for each path of `paths`, and returns the paths that
/// failed with their errors.
///
/// Each path is an absolute path of a file below `dir`. One git process
/// writes all files that are in the repository of `dir`. `store_blob` writes
/// the other files, and all files when that process fails.
pub(crate) fn store_blobs<'a>(dir: &Path, paths: &[&'a Path]) -> Vec<(&'a Path, anyhow::Error)> {
    let (batch, mut single): (Vec<&Path>, Vec<&Path>) =
        paths.iter().partition(|path| fits_batch(dir, path));
    if !batch.is_empty() && store_batch(dir, &batch).is_err() {
        single.extend(batch);
    }
    single
        .into_iter()
        .filter_map(|path| {
            let err = store_blob(path.parent().unwrap_or(dir), path).err()?;
            Some((path, err))
        })
        .collect()
}

/// Returns whether `path` has no line break and no directory between `dir`
/// and `path` is the root of a different repository.
fn fits_batch(dir: &Path, path: &Path) -> bool {
    let bytes = path.as_os_str().as_encoded_bytes();
    !bytes.iter().any(|b| matches!(b, b'\n' | b'\r'))
        && path
            .ancestors()
            .skip(1)
            .take_while(|parent| *parent != dir)
            .all(|parent| !parent.join(".git").exists())
}

/// Writes the content of all files of `paths` as `store_blob` does, with one
/// git process that runs in `dir`.
fn store_batch(dir: &Path, paths: &[&Path]) -> Result<()> {
    let Ok(git) = probe("git", dir)? else {
        return Ok(());
    };
    // git writes no output, so it cannot block while it reads the paths.
    let mut child = Command::new(git)
        .args(["hash-object", "-w", "--no-filters", "--stdin-paths"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let mut list = Vec::new();
    for path in paths {
        list.extend_from_slice(path.as_os_str().as_encoded_bytes());
        list.push(b'\n');
    }
    // The handle closes at the end of the statement, which ends the list.
    let written = child.stdin.take().map(|mut stdin| stdin.write_all(&list));
    if !child.wait()?.success() || !matches!(written, Some(Ok(()))) {
        bail!("git hash-object failed");
    }
    Ok(())
}

/// Returns the path of the `git` program when git is on PATH and `dir` is
/// in a git work tree. Each failure gives `None`.
pub(crate) fn work_tree_git(dir: &Path) -> Option<PathBuf> {
    let git = which::which("git").ok()?;
    let out = run(&git, dir, |cmd| {
        cmd.args(["rev-parse", "--is-inside-work-tree"]);
    })
    .ok()?;
    let inside = out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "true";
    inside.then_some(git)
}

/// Finds `program` on PATH and checks that `dir` is in a git repository
/// with the SHA-1 object format.
fn probe(program: &str, dir: &Path) -> Result<Result<PathBuf, NoBaseline>> {
    let Ok(git) = which::which(program) else {
        return Ok(Err(NoBaseline::GitNotFound));
    };
    let out = run(&git, dir, |cmd| {
        cmd.env("LC_ALL", "C")
            .args(["rev-parse", "--git-dir", "--show-object-format"]);
    })?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        if stderr.contains("not a git repository") {
            return Ok(Err(NoBaseline::NotRepository));
        }
        bail!(
            "failed to find the git repository of {}: {}",
            dir.display(),
            stderr.trim()
        );
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let format = object_format(&stdout);
    if format != "sha1" {
        return Ok(Err(NoBaseline::UnsupportedObjectFormat(format.to_string())));
    }
    Ok(Ok(git))
}

/// Returns the object format from the output of
/// `git rev-parse --git-dir --show-object-format`.
fn object_format(stdout: &str) -> &str {
    let last = stdout.lines().last().unwrap_or("").trim();
    // A git that does not know the option prints it as text. Such a git
    // supports only SHA-1.
    if last == "--show-object-format" {
        "sha1"
    } else {
        last
    }
}

/// Runs `git` in `dir` with the arguments and environment that `args` adds,
/// and captures its output.
pub(super) fn run(git: &Path, dir: &Path, args: impl FnOnce(&mut Command)) -> Result<Output> {
    let mut cmd = Command::new(git);
    args(&mut cmd);
    cmd.current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("failed to run {} in {}", git.display(), dir.display()))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::tests::{git, init_repo, skip};
    use super::*;

    /// Returns true when `dir` is in a git repository, and prints why `test`
    /// is skipped.
    fn in_repository(test: &str, dir: &Path) -> bool {
        let in_repo = Command::new("git")
            .args(["rev-parse", "--git-dir"])
            .current_dir(dir)
            .stdin(Stdio::null())
            .output()
            .unwrap()
            .status
            .success();
        if in_repo {
            eprintln!("skipping {test}: temp dir is in a git repository");
        }
        in_repo
    }

    fn git_hash_stdin(bytes: &[u8]) -> String {
        let dir = tempfile::tempdir().unwrap();
        let mut child = Command::new("git")
            .args(["hash-object", "--stdin"])
            .current_dir(dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let input = bytes.to_vec();
        let writer = std::thread::spawn(move || stdin.write_all(&input).unwrap());
        let out = child.wait_with_output().unwrap();
        writer.join().unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    #[test]
    fn blob_id_known_values() {
        assert_eq!(blob_id(b""), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
        assert_eq!(
            blob_id(b"hello\n"),
            "ce013625030ba8dba906f756967f9e9ca394464a"
        );
    }

    #[test]
    fn blob_id_matches_git_hash_object() {
        if skip("blob_id_matches_git_hash_object") {
            return;
        }
        let large: Vec<u8> = (0..70_000u32).map(|i| (i % 251) as u8).collect();
        let inputs: [&[u8]; 6] = [
            b"",
            b"hello\n",
            "Привет, мир\n".as_bytes(),
            b"line one\r\nline two\r\n",
            b"\xff\xfe\x00bad\x80",
            &large,
        ];
        for input in inputs {
            assert_eq!(blob_id(input), git_hash_stdin(input), "{input:?}");
        }
    }

    #[test]
    fn baseline_returns_stored_text() {
        if skip("baseline_returns_stored_text") {
            return;
        }
        let repo = init_repo();
        let text = "# Заголовок\n\nText.\n";
        let file = repo.path().join("page.md");
        fs::write(&file, text).unwrap();

        store_blob(repo.path(), &file).unwrap();

        let got = baseline(repo.path(), &blob_id(text.as_bytes())).unwrap();
        assert_eq!(got, Ok(text.to_string()));
    }

    #[test]
    fn baseline_keeps_crlf_with_autocrlf() {
        if skip("baseline_keeps_crlf_with_autocrlf") {
            return;
        }
        let repo = init_repo();
        git(repo.path(), &["config", "core.autocrlf", "true"]);
        let text = "one\r\ntwo\r\n";
        let file = repo.path().join("page.md");
        fs::write(&file, text).unwrap();

        store_blob(repo.path(), &file).unwrap();

        let got = baseline(repo.path(), &blob_id(text.as_bytes())).unwrap();
        assert_eq!(got, Ok(text.to_string()));
    }

    #[test]
    fn baseline_of_unknown_blob_is_blob_not_found() {
        if skip("baseline_of_unknown_blob_is_blob_not_found") {
            return;
        }
        let repo = init_repo();
        let hash = blob_id(b"never stored\n");

        let got = baseline(repo.path(), &hash).unwrap();
        assert_eq!(got, Err(NoBaseline::BlobNotFound(hash)));
    }

    #[test]
    fn baseline_outside_repository_is_not_repository() {
        if skip("baseline_outside_repository_is_not_repository") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        if in_repository("baseline_outside_repository_is_not_repository", dir.path()) {
            return;
        }

        let got = baseline(dir.path(), &blob_id(b"")).unwrap();
        assert_eq!(got, Err(NoBaseline::NotRepository));
    }

    #[test]
    fn baseline_rejects_malformed_hash() {
        let dir = tempfile::tempdir().unwrap();
        let bad_char = format!("{}g", "a".repeat(39));
        for hash in ["abc", "--help", bad_char.as_str()] {
            assert!(baseline(dir.path(), hash).is_err(), "{hash}");
        }
    }

    #[test]
    fn baseline_accepts_upper_case_hash() {
        if skip("baseline_accepts_upper_case_hash") {
            return;
        }
        let repo = init_repo();
        let text = "upper\n";
        let file = repo.path().join("page.md");
        fs::write(&file, text).unwrap();
        store_blob(repo.path(), &file).unwrap();

        let hash = blob_id(text.as_bytes()).to_ascii_uppercase();
        let got = baseline(repo.path(), &hash).unwrap();
        assert_eq!(got, Ok(text.to_string()));
    }

    #[test]
    fn store_blob_outside_repository_does_nothing() {
        if skip("store_blob_outside_repository_does_nothing") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        if in_repository("store_blob_outside_repository_does_nothing", dir.path()) {
            return;
        }
        let file = dir.path().join("page.md");
        fs::write(&file, "text\n").unwrap();

        store_blob(dir.path(), &file).unwrap();
    }

    #[test]
    fn object_format_reads_last_line() {
        assert_eq!(object_format(".git\nsha1\n"), "sha1");
        assert_eq!(object_format(".git\nsha256\n"), "sha256");
        assert_eq!(object_format(".git\n--show-object-format\n"), "sha1");
    }

    #[test]
    fn sha256_repository_is_unsupported() {
        if skip("sha256_repository_is_unsupported") {
            return;
        }
        let repo = tempfile::tempdir().unwrap();
        let init = Command::new("git")
            .args(["init", "-q", "--object-format=sha256"])
            .current_dir(repo.path())
            .stdin(Stdio::null())
            .status()
            .unwrap();
        if !init.success() {
            eprintln!("skipping sha256_repository_is_unsupported: git has no sha256 support");
            return;
        }
        let file = repo.path().join("page.md");
        fs::write(&file, "text\n").unwrap();

        let got = baseline(repo.path(), &blob_id(b"text\n")).unwrap();
        assert_eq!(
            got,
            Err(NoBaseline::UnsupportedObjectFormat("sha256".to_string()))
        );

        store_blob(repo.path(), &file).unwrap();
        let objects = Command::new("git")
            .args(["count-objects"])
            .current_dir(repo.path())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(objects.status.success());
        assert_eq!(
            String::from_utf8_lossy(&objects.stdout).trim(),
            "0 objects, 0 kilobytes"
        );
    }

    #[test]
    fn broken_repository_config_is_an_error() {
        if skip("broken_repository_config_is_an_error") {
            return;
        }
        let repo = init_repo();
        let mut config = fs::OpenOptions::new()
            .append(true)
            .open(repo.path().join(".git/config"))
            .unwrap();
        config.write_all(b"not valid config [\n").unwrap();
        let file = repo.path().join("page.md");
        fs::write(&file, "text\n").unwrap();

        let err = baseline(repo.path(), &blob_id(b"text\n")).unwrap_err();
        assert!(err.to_string().contains("bad config line"), "{err:#}");
        let err = store_blob(repo.path(), &file).unwrap_err();
        assert!(err.to_string().contains("bad config line"), "{err:#}");
    }

    #[test]
    fn probe_of_missing_program_is_git_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let got = probe("docbake-test-no-such-program", dir.path()).unwrap();
        assert_eq!(got, Err(NoBaseline::GitNotFound));
    }

    #[test]
    fn work_tree_git_gives_git_in_a_repository() {
        if skip("work_tree_git_gives_git_in_a_repository") {
            return;
        }
        let repo = init_repo();

        assert_eq!(work_tree_git(repo.path()), which::which("git").ok());
    }

    #[test]
    fn work_tree_git_outside_repository_is_none() {
        if skip("work_tree_git_outside_repository_is_none") {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        if in_repository("work_tree_git_outside_repository_is_none", dir.path()) {
            return;
        }

        assert_eq!(work_tree_git(dir.path()), None);
    }

    #[test]
    fn store_blobs_stores_each_file_in_its_own_repository() {
        if skip("store_blobs_stores_each_file_in_its_own_repository") {
            return;
        }
        let repo = init_repo();
        let nested = repo.path().join("nested");
        fs::create_dir_all(nested.join("sub")).unwrap();
        git(&nested, &["init", "-q", "--object-format=sha1"]);
        let mut files = vec![
            (repo.path(), repo.path().join("a.md"), "a\n"),
            (repo.path(), repo.path().join("b.md"), "b\n"),
            (&nested, nested.join("sub").join("c.md"), "c\n"),
        ];
        if cfg!(unix) {
            files.push((repo.path(), repo.path().join("d\nd.md"), "d\n"));
        }
        for (_, path, text) in &files {
            fs::write(path, text).unwrap();
        }
        let paths: Vec<&Path> = files.iter().map(|(_, path, _)| path.as_path()).collect();

        let failed = store_blobs(repo.path(), &paths);

        assert!(failed.is_empty(), "{failed:?}");
        for (dir, path, text) in &files {
            let got = baseline(dir, &blob_id(text.as_bytes())).unwrap();
            assert_eq!(got, Ok(text.to_string()), "{path:?}");
        }
    }

    #[test]
    fn store_blobs_stores_the_other_files_when_one_file_fails() {
        if skip("store_blobs_stores_the_other_files_when_one_file_fails") {
            return;
        }
        let repo = init_repo();
        let missing = repo.path().join("missing.md");
        let file = repo.path().join("page.md");
        fs::write(&file, "text\n").unwrap();

        let failed = store_blobs(repo.path(), &[&missing, &file]);

        let failed: Vec<&Path> = failed.iter().map(|(path, _)| *path).collect();
        assert_eq!(failed, [missing.as_path()]);
        let got = baseline(repo.path(), &blob_id(b"text\n")).unwrap();
        assert_eq!(got, Ok("text\n".to_string()));
    }

    #[test]
    fn store_blob_resolves_relative_path_against_dir() {
        if skip("store_blob_resolves_relative_path_against_dir") {
            return;
        }
        let repo = init_repo();
        assert_ne!(std::env::current_dir().unwrap(), repo.path());
        let text = "relative\n";
        fs::write(repo.path().join("page.md"), text).unwrap();

        store_blob(repo.path(), Path::new("page.md")).unwrap();

        let got = baseline(repo.path(), &blob_id(text.as_bytes())).unwrap();
        assert_eq!(got, Ok(text.to_string()));
    }
}
