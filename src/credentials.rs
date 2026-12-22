//! Credential storage for external service tokens (Confluence, etc.).
//!
//! Tokens are stored in a JSON file at the platform-standard config
//! directory:
//!
//! - Linux: `$XDG_CONFIG_HOME/docbake/credentials.json`
//!   (defaults to `~/.config/docbake/credentials.json`)
//! - macOS: `~/Library/Application Support/docbake/credentials.json`
//! - Windows: `%APPDATA%\docbake\credentials.json`
//!
//! The file is created with mode 0600 on Unix (owner-only read/write).
//!
//! File format (namespaced by service):
//!
//! ```json
//! {
//!   "confluence": {
//!     "https://confluence.example.com": "token-value",
//!     "https://example.atlassian.net/wiki": "api-token"
//!   },
//!   "confluence_email": {
//!     "https://example.atlassian.net/wiki": "user@example.com"
//!   }
//! }
//! ```
//!
//! A server with an email uses Basic authentication (Confluence Cloud).
//! A server without an email uses a Bearer Personal Access Token.
//!
//! The `CONFLUENCE_TOKEN` and `CONFLUENCE_EMAIL` environment variables,
//! when set, take precedence over the stored values.
//!
//! The `gdoc` section can hold the Google OAuth2 client as the keys
//! `client_id` and `client_secret`. The `DOCBAKE_GDOC_CLIENT_ID` and
//! `DOCBAKE_GDOC_CLIENT_SECRET` environment variables take precedence.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};

use crate::confluence::api::ConfluenceAuth;

/// Application-specific subdirectory name inside the platform config root.
pub(crate) const APP_CONFIG_DIR: &str = "docbake";

/// Credential store file name.
const CREDENTIALS_FILE: &str = "credentials.json";

/// Service namespace key inside the JSON file.
const CONFLUENCE_KEY: &str = "confluence";

/// Namespace key for Confluence account emails (Basic authentication).
const CONFLUENCE_EMAIL_KEY: &str = "confluence_email";

/// Environment variable with the Confluence token.
const CONFLUENCE_TOKEN_ENV: &str = "CONFLUENCE_TOKEN";

/// Environment variable with the Confluence account email.
const CONFLUENCE_EMAIL_ENV: &str = "CONFLUENCE_EMAIL";

/// Google Docs service namespace key.
const GDOC_KEY: &str = "gdoc";

/// Top-level credential file structure: `{ "confluence": { url: token } }`.
type CredentialStore = BTreeMap<String, BTreeMap<String, String>>;

/// Return the path to the credentials file.
///
/// Does **not** create the file or parent directories.
fn credentials_file_path() -> Result<PathBuf> {
    let config = dirs::config_dir().context("failed to determine platform config directory")?;
    Ok(config.join(APP_CONFIG_DIR).join(CREDENTIALS_FILE))
}

/// Normalize a server URL for use as a credential store key.
///
/// Strips trailing slashes and lowercases scheme + host so that
/// `https://Confluence.Example.Com/` and `https://confluence.example.com`
/// resolve to the same key.
pub(crate) fn normalize_server(url: &str) -> String {
    let trimmed = url.trim_end_matches('/');
    // Split at "://" to lowercase scheme + host while preserving any path.
    if let Some((scheme, rest)) = trimmed.split_once("://") {
        // rest may be "host:port/path…" — lowercase only the host(:port) part.
        if let Some((authority, path)) = rest.split_once('/') {
            format!(
                "{}://{}/{}",
                scheme.to_ascii_lowercase(),
                authority.to_ascii_lowercase(),
                path
            )
        } else {
            format!(
                "{}://{}",
                scheme.to_ascii_lowercase(),
                rest.to_ascii_lowercase()
            )
        }
    } else {
        trimmed.to_ascii_lowercase()
    }
}

/// Whether `url` is an `https://` URL with a host name.
///
/// The Confluence client sends requests only to such a URL, and a token
/// stored under a different text is not found.
pub(crate) fn is_https_url(url: &str) -> bool {
    url.parse::<ureq::http::Uri>().is_ok_and(|uri| {
        uri.scheme_str() == Some("https") && uri.host().is_some_and(|host| !host.is_empty())
    })
}

/// Read the full credential store from disk.  Returns an empty store if
/// the file does not exist.
fn read_store() -> Result<CredentialStore> {
    let path = credentials_file_path()?;
    if !path.exists() {
        return Ok(CredentialStore::new());
    }
    let data =
        fs::read_to_string(&path).with_context(|| format!("failed to read {}", path.display()))?;
    let store: CredentialStore = serde_json::from_str(&data)
        .with_context(|| format!("failed to parse {}", path.display()))?;
    Ok(store)
}

/// Write the credential store to disk, creating parent directories as
/// needed and setting mode 0600 on Unix.
fn write_store(store: &CredentialStore) -> Result<()> {
    let path = credentials_file_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(store).context("failed to serialise credentials")?;
    fs::write(&path, json.as_bytes())
        .with_context(|| format!("failed to write {}", path.display()))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        fs::set_permissions(&path, perms)
            .with_context(|| format!("failed to set permissions on {}", path.display()))?;
    }

    Ok(())
}

/// Store a Confluence token for the given server URL.
///
/// With `email`, the server uses Basic authentication. Without `email`,
/// any stored email for the server is removed and the server uses Bearer
/// authentication.
pub(crate) fn store_token(server: &str, token: &str, email: Option<&str>) -> Result<()> {
    let key = normalize_server(server);
    let mut store = read_store()?;
    set_confluence_credential(&mut store, &key, token, email);
    write_store(&store)
}

/// Write the token and the optional email for `key` into `store`.
fn set_confluence_credential(
    store: &mut CredentialStore,
    key: &str,
    token: &str,
    email: Option<&str>,
) {
    store
        .entry(CONFLUENCE_KEY.to_string())
        .or_default()
        .insert(key.to_string(), token.to_string());
    match email {
        Some(email) => {
            store
                .entry(CONFLUENCE_EMAIL_KEY.to_string())
                .or_default()
                .insert(key.to_string(), email.to_string());
        }
        None => {
            if let Some(emails) = store.get_mut(CONFLUENCE_EMAIL_KEY) {
                emails.remove(key);
                if emails.is_empty() {
                    store.remove(CONFLUENCE_EMAIL_KEY);
                }
            }
        }
    }
}

/// Select the Confluence credentials for `server` from `env` and `store`.
///
/// The token and the email are selected one by one; a non-empty
/// environment value wins over the stored value. Returns `None` when no
/// token is available.
fn confluence_auth(
    env: impl Fn(&str) -> Option<String>,
    store: &CredentialStore,
    server: &str,
) -> Option<ConfluenceAuth> {
    let key = normalize_server(server);
    let lookup = |var: &str, namespace: &str| {
        env(var).filter(|v| !v.is_empty()).or_else(|| {
            store
                .get(namespace)
                .and_then(|m| m.get(&key))
                .filter(|v| !v.is_empty())
                .cloned()
        })
    };
    let token = lookup(CONFLUENCE_TOKEN_ENV, CONFLUENCE_KEY)?;
    Some(match lookup(CONFLUENCE_EMAIL_ENV, CONFLUENCE_EMAIL_KEY) {
        Some(email) => ConfluenceAuth::Basic { email, token },
        None => ConfluenceAuth::Bearer(token),
    })
}

// ── Google Docs credential operations ────────────────────────────────────

/// Store a Google Docs service account key (JSON string).
pub(crate) fn store_gdoc_service_account(key_json: &str) -> Result<()> {
    let mut store = read_store()?;
    store
        .entry(GDOC_KEY.to_string())
        .or_default()
        .insert("service_account".to_string(), key_json.to_string());
    write_store(&store)
}

/// Load a stored Google Docs service account key (JSON string).
pub(crate) fn load_gdoc_service_account() -> Result<Option<String>> {
    let store = read_store()?;
    Ok(store
        .get(GDOC_KEY)
        .and_then(|m| m.get("service_account"))
        .cloned())
}

/// Store a Google Docs OAuth2 credential (serialised as JSON).
pub(crate) fn store_gdoc_oauth(credential_json: &str) -> Result<()> {
    let mut store = read_store()?;
    store
        .entry(GDOC_KEY.to_string())
        .or_default()
        .insert("oauth".to_string(), credential_json.to_string());
    write_store(&store)
}

/// Load a stored Google Docs OAuth2 credential (JSON string).
pub(crate) fn load_gdoc_oauth() -> Result<Option<String>> {
    let store = read_store()?;
    Ok(store.get(GDOC_KEY).and_then(|m| m.get("oauth")).cloned())
}

/// Environment variable with the Google OAuth2 client ID.
const GDOC_CLIENT_ID_ENV: &str = "DOCBAKE_GDOC_CLIENT_ID";

/// Environment variable with the Google OAuth2 client secret.
const GDOC_CLIENT_SECRET_ENV: &str = "DOCBAKE_GDOC_CLIENT_SECRET";

/// Resolve the Google OAuth2 client ID and client secret of a Google Cloud
/// "Desktop app" OAuth client.
///
/// For each value, the environment variable (`DOCBAKE_GDOC_CLIENT_ID`,
/// `DOCBAKE_GDOC_CLIENT_SECRET`) has priority over the `client_id` and
/// `client_secret` keys in the `gdoc` section of the credential store.
pub(crate) fn resolve_gdoc_oauth_client() -> Result<(String, String)> {
    let store = read_store()?;
    if let Some(client) = gdoc_oauth_client(|name| std::env::var(name).ok(), &store) {
        return Ok(client);
    }

    let path_hint = credentials_file_path()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "<config-dir>/docbake/credentials.json".to_string());

    bail!(
        "Google OAuth2 client not configured.\n\
         \n\
         Create an OAuth client of type \"Desktop app\" in Google Cloud Console,\n\
         then provide its client ID and client secret in one of these ways:\n\
         \n\
         1. Set the {GDOC_CLIENT_ID_ENV} and {GDOC_CLIENT_SECRET_ENV}\n\
            environment variables, or\n\
         2. Add the \"client_id\" and \"client_secret\" keys to the \"gdoc\"\n\
            section of {path_hint}",
    );
}

/// Select the OAuth2 client ID and secret from `env` and `store`.
///
/// Empty environment values are ignored.
fn gdoc_oauth_client(
    env: impl Fn(&str) -> Option<String>,
    store: &CredentialStore,
) -> Option<(String, String)> {
    let lookup = |var: &str, key: &str| {
        env(var).filter(|v| !v.is_empty()).or_else(|| {
            store
                .get(GDOC_KEY)
                .and_then(|m| m.get(key))
                .filter(|v| !v.is_empty())
                .cloned()
        })
    };
    Some((
        lookup(GDOC_CLIENT_ID_ENV, "client_id")?,
        lookup(GDOC_CLIENT_SECRET_ENV, "client_secret")?,
    ))
}

/// Resolve a Google Docs access token.
///
/// Priority:
/// 1. `GOOGLE_APPLICATION_CREDENTIALS` env var → service account key file
/// 2. Stored service account key → JWT exchange
/// 3. Stored OAuth2 refresh token → refresh exchange
///
/// Returns the access token string, or an error with a user-friendly message.
pub(crate) fn resolve_gdoc_access_token() -> Result<String> {
    use crate::gdoc::auth;

    // 1. Environment variable pointing to a service account key file.
    if let Ok(path) = std::env::var("GOOGLE_APPLICATION_CREDENTIALS") {
        if !path.is_empty() {
            let key_json = std::fs::read_to_string(&path)
                .with_context(|| format!("failed to read service account key from {path}"))?;
            let key: auth::ServiceAccountKey = serde_json::from_str(&key_json)
                .with_context(|| format!("failed to parse service account key from {path}"))?;
            let (token, _) = auth::service_account_access_token(&key)?;
            return Ok(token);
        }
    }

    // 2. Stored service account key.
    if let Some(key_json) = load_gdoc_service_account()? {
        let key: auth::ServiceAccountKey = serde_json::from_str(&key_json)
            .context("failed to parse stored service account key")?;
        let (token, _) = auth::service_account_access_token(&key)?;
        return Ok(token);
    }

    // 3. Stored OAuth2 refresh token.
    if let Some(cred_json) = load_gdoc_oauth()? {
        let cred: auth::OAuthCredential =
            serde_json::from_str(&cred_json).context("failed to parse stored OAuth credential")?;

        // Check if cached access token is still valid (with 5 min buffer).
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        if let (Some(ref access_token), Some(expires_at)) = (&cred.access_token, cred.expires_at) {
            if expires_at > now + 300 {
                return Ok(access_token.clone());
            }
        }

        // Refresh the token.
        let (new_token, new_expires_at) = auth::refresh_access_token(&cred.refresh_token)?;

        // Update the stored credential with the new access token.
        let updated = auth::OAuthCredential {
            refresh_token: cred.refresh_token,
            access_token: Some(new_token.clone()),
            expires_at: Some(new_expires_at),
        };
        let updated_json = serde_json::to_string(&updated)
            .context("failed to serialize updated OAuth credential")?;
        store_gdoc_oauth(&updated_json)?;

        return Ok(new_token);
    }

    let path = credentials_file_path().ok();
    let path_hint = path
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<config-dir>/docbake/credentials.json".to_string());

    bail!(
        "Google Docs credentials not found.\n\
         \n\
         Provide credentials in one of these ways:\n\
         \n\
         1. Set the GOOGLE_APPLICATION_CREDENTIALS environment variable\n\
            to a service account key file path, or\n\
         2. Run: docbake auth gdoc --service-account <key.json>\n\
         3. Run: docbake auth gdoc\n\
            (opens browser for OAuth2 consent)\n\
         \n\
         Stored credentials are read from {path_hint}",
    );
}

/// Resolve the Confluence credentials for `server`.
///
/// The token comes from `CONFLUENCE_TOKEN` or from the stored credential
/// for the server. The email comes from `CONFLUENCE_EMAIL` or from the
/// stored email for the server. With an email, the result is Basic
/// authentication; without one, it is a Bearer token.
///
/// Returns an error with a user-friendly message when no token is found.
pub(crate) fn resolve_auth(server: &str) -> Result<ConfluenceAuth> {
    let store = read_store()?;
    if let Some(auth) = confluence_auth(|var| std::env::var(var).ok(), &store, server) {
        return Ok(auth);
    }

    let path = credentials_file_path().ok();
    let path_hint = path
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "<config-dir>/docbake/credentials.json".to_string());

    bail!(
        "Confluence token not found for server {server}.\n\
         \n\
         Provide a token in one of these ways:\n\
         \n\
         1. Set the CONFLUENCE_TOKEN environment variable, or\n\
         2. Run: docbake auth confluence {server}\n\
         \n\
         For Confluence Cloud, also set CONFLUENCE_EMAIL or use\n\
         docbake auth confluence --email <email> {server}\n\
         \n\
         Stored credentials are read from {path_hint}",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_trailing_slash() {
        assert_eq!(
            normalize_server("https://example.com/"),
            "https://example.com"
        );
    }

    #[test]
    fn normalize_lowercases_scheme_and_host() {
        assert_eq!(
            normalize_server("HTTPS://Confluence.Example.COM"),
            "https://confluence.example.com"
        );
    }

    #[test]
    fn normalize_preserves_path_case() {
        assert_eq!(
            normalize_server("https://Host.COM/Wiki/Rest"),
            "https://host.com/Wiki/Rest"
        );
    }

    #[test]
    fn normalize_no_scheme() {
        assert_eq!(normalize_server("HOST.COM"), "host.com");
    }

    #[test]
    fn normalize_with_port() {
        assert_eq!(
            normalize_server("https://HOST.COM:8443/"),
            "https://host.com:8443"
        );
    }

    fn gdoc_store(id: &str, secret: &str) -> CredentialStore {
        let mut store = CredentialStore::new();
        let gdoc = store.entry(GDOC_KEY.to_string()).or_default();
        gdoc.insert("client_id".to_string(), id.to_string());
        gdoc.insert("client_secret".to_string(), secret.to_string());
        store
    }

    #[test]
    fn gdoc_oauth_client_env_has_priority_over_store() {
        let store = gdoc_store("store-id", "store-secret");
        let env = |name: &str| match name {
            GDOC_CLIENT_ID_ENV => Some("env-id".to_string()),
            GDOC_CLIENT_SECRET_ENV => Some(String::new()),
            _ => None,
        };
        assert_eq!(
            gdoc_oauth_client(env, &store),
            Some(("env-id".to_string(), "store-secret".to_string()))
        );
    }

    #[test]
    fn gdoc_oauth_client_requires_both_values() {
        let store = gdoc_store("store-id", "");
        assert_eq!(gdoc_oauth_client(|_| None, &store), None);
        assert_eq!(gdoc_oauth_client(|_| None, &CredentialStore::new()), None);
    }

    const CLOUD: &str = "https://example.atlassian.net/wiki";
    const SERVER: &str = "https://confluence.example.com";

    #[test]
    fn confluence_auth_reads_token_only_store_as_bearer() {
        // Credential file written before email support.
        let store: CredentialStore =
            serde_json::from_str(r#"{"confluence": {"https://confluence.example.com": "pat"}}"#)
                .unwrap();
        assert_eq!(
            confluence_auth(|_| None, &store, "https://Confluence.example.com/"),
            Some(ConfluenceAuth::Bearer("pat".to_string()))
        );
    }

    #[test]
    fn confluence_auth_uses_basic_with_stored_email() {
        let mut store = CredentialStore::new();
        set_confluence_credential(&mut store, CLOUD, "api-token", Some("user@example.com"));
        set_confluence_credential(&mut store, SERVER, "pat", None);
        assert_eq!(
            confluence_auth(|_| None, &store, CLOUD),
            Some(ConfluenceAuth::Basic {
                email: "user@example.com".to_string(),
                token: "api-token".to_string(),
            })
        );
        assert_eq!(
            confluence_auth(|_| None, &store, SERVER),
            Some(ConfluenceAuth::Bearer("pat".to_string()))
        );
    }

    #[test]
    fn confluence_auth_env_has_priority_over_store() {
        let mut store = CredentialStore::new();
        set_confluence_credential(
            &mut store,
            CLOUD,
            "stored-token",
            Some("stored@example.com"),
        );
        let env = |name: &str| match name {
            CONFLUENCE_TOKEN_ENV => Some("env-token".to_string()),
            CONFLUENCE_EMAIL_ENV => Some(String::new()),
            _ => None,
        };
        assert_eq!(
            confluence_auth(env, &store, CLOUD),
            Some(ConfluenceAuth::Basic {
                email: "stored@example.com".to_string(),
                token: "env-token".to_string(),
            })
        );
        let env = |name: &str| match name {
            CONFLUENCE_TOKEN_ENV => Some("env-token".to_string()),
            CONFLUENCE_EMAIL_ENV => Some("env@example.com".to_string()),
            _ => None,
        };
        assert_eq!(
            confluence_auth(env, &CredentialStore::new(), SERVER),
            Some(ConfluenceAuth::Basic {
                email: "env@example.com".to_string(),
                token: "env-token".to_string(),
            })
        );
    }

    #[test]
    fn confluence_auth_requires_token() {
        let env = |name: &str| (name == CONFLUENCE_EMAIL_ENV).then(|| "e@example.com".to_string());
        assert_eq!(confluence_auth(env, &CredentialStore::new(), CLOUD), None);
    }

    #[test]
    fn storing_token_without_email_removes_stored_email() {
        let mut store = CredentialStore::new();
        set_confluence_credential(&mut store, CLOUD, "api-token", Some("user@example.com"));
        set_confluence_credential(&mut store, CLOUD, "pat", None);
        assert!(!store.contains_key(CONFLUENCE_EMAIL_KEY));
        assert_eq!(
            confluence_auth(|_| None, &store, CLOUD),
            Some(ConfluenceAuth::Bearer("pat".to_string()))
        );
    }

    #[test]
    fn store_and_load_round_trip() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join(CREDENTIALS_FILE);

        // Simulate store_token / resolve_auth using the raw store helpers
        // against a controlled path.
        let mut store = CredentialStore::new();
        store.entry(CONFLUENCE_KEY.to_string()).or_default().insert(
            normalize_server("https://confluence.example.com"),
            "secret-token".to_string(),
        );

        let json = serde_json::to_string_pretty(&store).unwrap();
        fs::write(&path, json.as_bytes()).unwrap();

        let data = fs::read_to_string(&path).unwrap();
        let loaded: CredentialStore = serde_json::from_str(&data).unwrap();
        assert_eq!(
            loaded
                .get(CONFLUENCE_KEY)
                .and_then(|m| m.get("https://confluence.example.com")),
            Some(&"secret-token".to_string())
        );
    }

    #[test]
    fn store_preserves_other_services() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join(CREDENTIALS_FILE);

        // Pre-populate with a hypothetical "jira" service.
        let mut store = CredentialStore::new();
        store.entry("jira".to_string()).or_default().insert(
            "https://jira.example.com".to_string(),
            "jira-tok".to_string(),
        );

        let json = serde_json::to_string_pretty(&store).unwrap();
        fs::write(&path, json.as_bytes()).unwrap();

        // Add a confluence token.
        let data = fs::read_to_string(&path).unwrap();
        let mut loaded: CredentialStore = serde_json::from_str(&data).unwrap();
        loaded
            .entry(CONFLUENCE_KEY.to_string())
            .or_default()
            .insert(
                "https://conf.example.com".to_string(),
                "conf-tok".to_string(),
            );

        let json2 = serde_json::to_string_pretty(&loaded).unwrap();
        fs::write(&path, json2.as_bytes()).unwrap();

        // Verify both services survive.
        let final_data = fs::read_to_string(&path).unwrap();
        let final_store: CredentialStore = serde_json::from_str(&final_data).unwrap();
        assert_eq!(
            final_store
                .get("jira")
                .and_then(|m| m.get("https://jira.example.com")),
            Some(&"jira-tok".to_string())
        );
        assert_eq!(
            final_store
                .get(CONFLUENCE_KEY)
                .and_then(|m| m.get("https://conf.example.com")),
            Some(&"conf-tok".to_string())
        );
    }
}
