//! Tests of the `docbake` binary.

#![cfg(all(feature = "cli", unix))]

use std::path::Path;
use std::process::{Command, Output};

/// Runs `docbake auth confluence <args>` with its configuration in `home`.
fn auth_confluence(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_docbake"))
        .args(["auth", "confluence"])
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .output()
        .unwrap()
}

#[test]
fn auth_confluence_rejects_a_server_that_is_not_an_https_url() {
    for server in [
        "kb.example.com",
        "http://kb.example.com",
        "ftp://kb.example.com",
        "https:/kb.example.com",
        "https://",
        "https:///wiki",
        " https://kb.example.com",
        "",
    ] {
        let home = tempfile::tempdir().unwrap();
        let output = auth_confluence(home.path(), &[server, "dummy-token"]);
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(!output.status.success(), "{server:?}: {stderr}");
        assert!(
            stderr.contains("for example https://confluence.example.com"),
            "{server:?}: {stderr}"
        );
        assert_eq!(home.path().read_dir().unwrap().count(), 0, "{server:?}");
    }
}

#[test]
fn auth_confluence_does_not_print_a_token_in_the_place_of_the_server() {
    let home = tempfile::tempdir().unwrap();
    let output = auth_confluence(home.path(), &["dummy-token", "https://kb.example.com"]);
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success(), "{stderr}");
    assert!(!stderr.contains("dummy-token"), "{stderr}");
}

#[test]
fn auth_confluence_accepts_an_https_url() {
    for server in [
        "https://kb.example.com",
        "HTTPS://KB.Example.com/",
        "https://kb.example.com:8443/wiki",
    ] {
        let home = tempfile::tempdir().unwrap();
        let output = auth_confluence(home.path(), &[server, "dummy-token"]);
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{server}: {stderr}");
        assert!(stderr.contains("Token stored for https://kb.example.com"));
    }
}
