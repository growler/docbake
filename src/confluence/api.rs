use anyhow::{bail, Context, Result};
use base64::{prelude::BASE64_STANDARD, Engine};
use rand::{rngs::SysRng, TryRng};
use serde_json::{json, Value};

/// Metadata about a Confluence page.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct PageInfo {
    pub id: String,
    pub title: String,
    pub version: u32,
}

/// Metadata about a Confluence attachment.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct AttachmentInfo {
    pub id: String,
    /// Filename (e.g. `"screenshot.png"`).
    pub title: String,
    /// The `comment` field — used to store the content hash.
    pub comment: String,
}

/// Credentials for the Confluence REST API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ConfluenceAuth {
    /// Personal Access Token (Confluence Server and Data Center).
    Bearer(String),
    /// Account email and API token (Confluence Cloud).
    Basic { email: String, token: String },
}

impl ConfluenceAuth {
    /// Value of the `Authorization` header.
    fn header_value(&self) -> String {
        match self {
            Self::Bearer(token) => format!("Bearer {token}"),
            Self::Basic { email, token } => {
                format!(
                    "Basic {}",
                    BASE64_STANDARD.encode(format!("{email}:{token}"))
                )
            }
        }
    }
}

/// Blocking HTTP client for the Confluence REST API v1
/// (Server and Data Center 7.x, and Cloud).
pub(crate) struct ConfluenceClient {
    /// Base URL without trailing slash (e.g. `https://confluence.example.com`
    /// or `https://example.atlassian.net/wiki`).
    base_url: String,
    /// Value of the `Authorization` header.
    authorization: String,
    agent: ureq::Agent,
}

impl ConfluenceClient {
    pub fn new(base_url: &str, auth: &ConfluenceAuth) -> Self {
        // 4xx and 5xx responses come back as `Ok`, so `check_status` can
        // read the error message from the response body.
        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .https_only(true)
                .http_status_as_error(false)
                .build(),
        );
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            authorization: auth.header_value(),
            agent,
        }
    }

    // ── helpers ──────────────────────────────────────────────────────────

    fn api_url(&self, path: &str) -> String {
        format!("{}/rest/api{}", self.base_url, path)
    }

    /// Send a GET request, return parsed JSON.
    fn get_json(&self, path: &str) -> Result<Value> {
        let url = self.api_url(path);
        let resp = self
            .agent
            .get(&url)
            .header("Authorization", &self.authorization)
            .header("Accept", "application/json")
            .call()
            .map_err(anyhow::Error::from)
            .and_then(check_status)
            .with_context(|| format!("GET {url}"))?;
        let body: Value = resp
            .into_body()
            .read_json()
            .with_context(|| format!("reading JSON from GET {url}"))?;
        Ok(body)
    }

    /// Send a POST with JSON body, return parsed JSON response.
    fn post_json(&self, path: &str, body: &Value) -> Result<Value> {
        let url = self.api_url(path);
        let resp = self
            .agent
            .post(&url)
            .header("Authorization", &self.authorization)
            .header("Accept", "application/json")
            .content_type("application/json")
            .send_json(body)
            .map_err(anyhow::Error::from)
            .and_then(check_status)
            .with_context(|| format!("POST {url}"))?;
        let resp_body: Value = resp
            .into_body()
            .read_json()
            .with_context(|| format!("reading JSON from POST {url}"))?;
        Ok(resp_body)
    }

    /// Send a PUT with JSON body, return parsed JSON response.
    fn put_json(&self, path: &str, body: &Value) -> Result<Value> {
        let url = self.api_url(path);
        let resp = self
            .agent
            .put(&url)
            .header("Authorization", &self.authorization)
            .header("Accept", "application/json")
            .content_type("application/json")
            .send_json(body)
            .map_err(anyhow::Error::from)
            .and_then(check_status)
            .with_context(|| format!("PUT {url}"))?;
        let resp_body: Value = resp
            .into_body()
            .read_json()
            .with_context(|| format!("reading JSON from PUT {url}"))?;
        Ok(resp_body)
    }

    // ── page operations ─────────────────────────────────────────────────

    /// Find a page by title within a space.
    ///
    /// The server compares titles without case (Cloud and Server 7.x).
    /// Returns `None` when no page matches.
    pub fn find_page(&self, space: &str, title: &str) -> Result<Option<PageInfo>> {
        let encoded_title = percent_encode(title);
        let path = format!(
            "/content?spaceKey={}&title={}&expand=version",
            percent_encode(space),
            encoded_title
        );
        let json = self.get_json(&path)?;
        let results = json["results"]
            .as_array()
            .context("expected `results` array in search response")?;
        if results.is_empty() {
            return Ok(None);
        }
        Ok(Some(parse_page_info(&results[0])?))
    }

    /// Find a child page by title under a given parent.
    ///
    /// Titles are compared without case, as Confluence does.
    pub fn find_child_by_title(&self, parent_id: &str, title: &str) -> Result<Option<PageInfo>> {
        find_title_in_pages(title, |start| {
            self.get_json(&format!(
                "/content/{}/child/page?expand=version&start={}&limit=250",
                parent_id, start
            ))
        })
    }

    /// Get a page by its content ID.
    ///
    /// This is used when the caller already has a numeric page ID
    /// (e.g. from a `id:12345` reference in `confluence.path`).
    pub fn get_page_by_id(&self, page_id: &str) -> Result<PageInfo> {
        let path = format!("/content/{}?expand=version", page_id);
        let json = self.get_json(&path)?;
        parse_page_info(&json)
    }

    /// Get the page body in storage format and current version.
    pub fn get_page_body(&self, page_id: &str) -> Result<(String, u32)> {
        let path = format!("/content/{}?expand=body.storage,version", page_id);
        let json = self.get_json(&path)?;
        let body = json["body"]["storage"]["value"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let version = json["version"]["number"].as_u64().unwrap_or(1) as u32;
        Ok((body, version))
    }

    /// Create a new page.  Returns the created page info.
    pub fn create_page(
        &self,
        space: &str,
        title: &str,
        body: &str,
        parent_id: Option<&str>,
    ) -> Result<PageInfo> {
        let mut payload = json!({
            "type": "page",
            "title": title,
            "space": { "key": space },
            "body": {
                "storage": {
                    "value": body,
                    "representation": "storage"
                }
            }
        });
        if let Some(pid) = parent_id {
            payload["ancestors"] = json!([{ "id": pid }]);
        }
        let resp = self.post_json("/content", &payload)?;
        parse_page_info(&resp)
    }

    /// Update an existing page (bumps version to `current_version + 1`).
    pub fn update_page(
        &self,
        page_id: &str,
        title: &str,
        body: &str,
        current_version: u32,
    ) -> Result<PageInfo> {
        let payload = json!({
            "type": "page",
            "title": title,
            "version": { "number": current_version + 1 },
            "body": {
                "storage": {
                    "value": body,
                    "representation": "storage"
                }
            }
        });
        let path = format!("/content/{}", page_id);
        let resp = self.put_json(&path, &payload)?;
        parse_page_info(&resp)
    }

    // ── page property operations ────────────────────────────────────────

    /// Get a page property by key.  Returns `None` if not found.
    pub fn get_page_property(&self, page_id: &str, key: &str) -> Result<Option<String>> {
        let path = format!("/content/{}/property/{}", page_id, key);
        let url = self.api_url(&path);
        let context = || format!("getting property '{key}' on page {page_id}");
        let resp = self
            .agent
            .get(&url)
            .header("Authorization", &self.authorization)
            .header("Accept", "application/json")
            .call()
            .with_context(context)?;
        if resp.status() == 404 {
            return Ok(None);
        }
        let body: Value = check_status(resp)
            .and_then(|resp| Ok(resp.into_body().read_json()?))
            .with_context(context)?;
        let hash = body["value"]["hash"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        Ok(Some(hash))
    }

    /// Set a page property.  Creates it if absent, updates if present.
    pub fn set_page_property(&self, page_id: &str, key: &str, hash: &str) -> Result<()> {
        // Try to get the existing property to determine create vs update.
        let path = format!("/content/{}/property/{}", page_id, key);
        let url = self.api_url(&path);
        let context = || format!("checking property '{key}' on page {page_id}");
        let existing = self
            .agent
            .get(&url)
            .header("Authorization", &self.authorization)
            .header("Accept", "application/json")
            .call()
            .with_context(context)?;

        if existing.status() == 404 {
            // Property doesn't exist — create (POST).
            let create_path = format!("/content/{}/property", page_id);
            let payload = json!({
                "key": key,
                "value": { "hash": hash }
            });
            self.post_json(&create_path, &payload)?;
        } else {
            // Property exists — update (PUT) with incremented version.
            let body: Value = check_status(existing)
                .and_then(|resp| Ok(resp.into_body().read_json()?))
                .with_context(context)?;
            let version = body["version"]["number"].as_u64().unwrap_or(1) as u32;
            let payload = json!({
                "key": key,
                "value": { "hash": hash },
                "version": { "number": version + 1 }
            });
            self.put_json(&path, &payload)?;
        }
        Ok(())
    }

    /// Return `true` when the page is a Confluence Cloud live doc.
    ///
    /// REST API v1 does not show the page subtype, so this uses the
    /// Cloud REST API v2. Server and Data Center 7.x have no API v2: they
    /// send a redirect to the login page or 404. Both mean "not a live doc".
    pub fn is_live_doc(&self, page_id: &str) -> Result<bool> {
        let url = format!("{}/api/v2/pages/{}", self.base_url, page_id);
        let resp = self
            .agent
            .get(&url)
            .config()
            .max_redirects(0)
            .build()
            .header("Authorization", &self.authorization)
            .header("Accept", "application/json")
            .call()
            .with_context(|| format!("GET {url}"))?;
        let status = resp.status().as_u16();
        if status == 404 || (300..400).contains(&status) {
            return Ok(false);
        }
        let json: Value = check_status(resp)
            .and_then(|resp| Ok(resp.into_body().read_json()?))
            .with_context(|| format!("GET {url}"))?;
        Ok(is_live_subtype(&json))
    }

    // ── attachment operations ───────────────────────────────────────────

    /// List all attachments on a page.
    pub fn list_attachments(&self, page_id: &str) -> Result<Vec<AttachmentInfo>> {
        let mut all = Vec::new();
        let mut start = 0usize;
        loop {
            let path = format!(
                "/content/{}/child/attachment?start={}&limit=100",
                page_id, start
            );
            let json = self.get_json(&path)?;
            let results = json["results"]
                .as_array()
                .context("expected `results` array in attachment response")?;
            if results.is_empty() {
                break;
            }
            for att in results {
                all.push(parse_attachment_info(att)?);
            }
            let size = json["size"].as_u64().unwrap_or(0) as usize;
            start += size;
            let total = json["_links"]["next"].as_str();
            if total.is_none() || size == 0 {
                break;
            }
        }
        Ok(all)
    }

    /// Upload a new attachment to a page (POST).
    ///
    /// The `comment` field is used to store a content hash for change
    /// detection on subsequent publishes.
    pub fn create_attachment(
        &self,
        page_id: &str,
        filename: &str,
        data: &[u8],
        comment: &str,
    ) -> Result<()> {
        let url = format!(
            "{}/rest/api/content/{}/child/attachment",
            self.base_url, page_id
        );
        self.send_attachment_multipart("POST", &url, filename, data, comment)
            .with_context(|| format!("creating attachment '{filename}' on page {page_id}"))
    }

    /// Update an existing attachment's data (POST to .../data endpoint).
    ///
    /// Confluence Server 7.x requires posting to the attachment's own
    /// `/data` endpoint to update the file content.
    pub fn update_attachment(
        &self,
        page_id: &str,
        attachment_id: &str,
        filename: &str,
        data: &[u8],
        comment: &str,
    ) -> Result<()> {
        let url = format!(
            "{}/rest/api/content/{}/child/attachment/{}/data",
            self.base_url, page_id, attachment_id
        );
        self.send_attachment_multipart("POST", &url, filename, data, comment)
            .with_context(|| format!("updating attachment '{filename}' on page {page_id}"))
    }

    /// Build and send a multipart/form-data attachment upload.
    fn send_attachment_multipart(
        &self,
        method: &str,
        url: &str,
        filename: &str,
        data: &[u8],
        comment: &str,
    ) -> Result<()> {
        let boundary = format!("----docbake{:016x}", random_u64());
        let mut body = Vec::new();

        // -- file part
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\n")
                .as_bytes(),
        );
        body.extend_from_slice(b"Content-Type: application/octet-stream\r\n\r\n");
        body.extend_from_slice(data);
        body.extend_from_slice(b"\r\n");

        // -- comment part
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(b"Content-Disposition: form-data; name=\"comment\"\r\n\r\n");
        body.extend_from_slice(comment.as_bytes());
        body.extend_from_slice(b"\r\n");

        // -- minorEdit part
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(b"Content-Disposition: form-data; name=\"minorEdit\"\r\n\r\n");
        body.extend_from_slice(b"true\r\n");

        // -- close
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());

        let content_type = format!("multipart/form-data; boundary={boundary}");

        let req = match method {
            "POST" => self.agent.post(url),
            "PUT" => self.agent.put(url),
            _ => self.agent.post(url),
        };

        let resp = req
            .header("Authorization", &self.authorization)
            .header("X-Atlassian-Token", "nocheck")
            .header("Accept", "application/json")
            .content_type(&content_type)
            .send(body.as_slice())?;
        check_status(resp)?;
        Ok(())
    }
}

// ── private helpers ─────────────────────────────────────────────────────

/// Return the response if its status is below 400. Otherwise return an
/// error with the status and the message from the response body.
fn check_status(
    resp: ureq::http::Response<ureq::Body>,
) -> Result<ureq::http::Response<ureq::Body>> {
    let status = resp.status().as_u16();
    if status < 400 {
        return Ok(resp);
    }
    let body = resp.into_body().read_to_string().unwrap_or_default();
    bail!("{}", http_error_message(status, &body))
}

/// Error text for an HTTP error status: the Confluence `message` field of
/// a JSON body, or the trimmed body when it has no `message`.
fn http_error_message(status: u16, body: &str) -> String {
    let message = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|json| json["message"].as_str().map(str::to_string))
        .unwrap_or_else(|| body.trim().to_string());
    if message.is_empty() {
        format!("HTTP {status}")
    } else {
        format!("HTTP {status}: {message}")
    }
}

/// Return `true` when a REST API v2 page object has the subtype `live`.
fn is_live_subtype(page: &Value) -> bool {
    page["subtype"].as_str() == Some("live")
}

fn parse_page_info(value: &Value) -> Result<PageInfo> {
    let id = value["id"]
        .as_str()
        .context("page JSON missing `id`")?
        .to_string();
    let title = value["title"]
        .as_str()
        .context("page JSON missing `title`")?
        .to_string();
    let version = value["version"]["number"].as_u64().unwrap_or(1) as u32;
    Ok(PageInfo { id, title, version })
}

fn parse_attachment_info(value: &Value) -> Result<AttachmentInfo> {
    let id = value["id"]
        .as_str()
        .context("attachment JSON missing `id`")?
        .to_string();
    let title = value["title"]
        .as_str()
        .context("attachment JSON missing `title`")?
        .to_string();
    let comment = value["metadata"]["comment"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    Ok(AttachmentInfo { id, title, comment })
}

/// Search the result pages from `fetch` for a page with a title.
///
/// Titles are compared without case: Confluence Cloud and Server 7.x
/// match titles in a space without case.
/// `fetch` gets the `start` offset and returns one result page.
fn find_title_in_pages(
    title: &str,
    mut fetch: impl FnMut(usize) -> Result<Value>,
) -> Result<Option<PageInfo>> {
    let mut start = 0usize;
    loop {
        let json = fetch(start)?;
        let results = json["results"]
            .as_array()
            .context("expected `results` array in child page response")?;
        for page in results {
            if titles_match(page["title"].as_str().unwrap_or_default(), title) {
                return Ok(Some(parse_page_info(page)?));
            }
        }
        let size = json["size"].as_u64().unwrap_or(0) as usize;
        start += size;
        if json["_links"]["next"].as_str().is_none() || size == 0 {
            return Ok(None);
        }
    }
}

/// Compare two page titles without case.
fn titles_match(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Minimal percent-encoding for query parameter values.
fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => {
                out.push('%');
                out.push(char::from(HEX[(b >> 4) as usize]));
                out.push(char::from(HEX[(b & 0xf) as usize]));
            }
        }
    }
    out
}

const HEX: &[u8; 16] = b"0123456789ABCDEF";

fn random_u64() -> u64 {
    let mut rng = SysRng;
    rng.try_next_u64()
        .expect("SysRng failed to produce a u64 from OS entropy")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_only_client_rejects_plain_http() {
        let auth = ConfluenceAuth::Bearer("token".to_string());
        let client = ConfluenceClient::new("http://127.0.0.1:1", &auth);
        let err = client
            .get_page_by_id("123")
            .expect_err("HTTP requests must be rejected in HTTPS-only mode");
        let msg = format!("{err:#}").to_ascii_lowercase();
        assert!(msg.contains("https") || msg.contains("tls"));
    }

    #[test]
    fn bearer_auth_header() {
        let auth = ConfluenceAuth::Bearer("pat-value".to_string());
        assert_eq!(auth.header_value(), "Bearer pat-value");
    }

    #[test]
    fn basic_auth_header_encodes_email_and_token() {
        let auth = ConfluenceAuth::Basic {
            email: "user@example.com".to_string(),
            token: "api-token".to_string(),
        };
        // base64("user@example.com:api-token")
        assert_eq!(
            auth.header_value(),
            "Basic dXNlckBleGFtcGxlLmNvbTphcGktdG9rZW4="
        );
    }

    #[test]
    fn find_title_in_pages_reads_next_result_page() {
        let mut starts = Vec::new();
        let found = find_title_in_pages("Target", |start| {
            starts.push(start);
            Ok(match start {
                0 => json!({
                    "results": [{ "id": "1", "title": "Other", "version": { "number": 1 } }],
                    "size": 1,
                    "_links": { "next": "/rest/api/content/9/child/page?start=1" }
                }),
                1 => json!({
                    "results": [{ "id": "2", "title": "Target", "version": { "number": 3 } }],
                    "size": 1,
                    "_links": {}
                }),
                _ => panic!("unexpected start {start}"),
            })
        })
        .unwrap()
        .expect("page on the second result page must be found");
        assert_eq!(found.id, "2");
        assert_eq!(starts, vec![0, 1]);
    }

    #[test]
    fn find_title_in_pages_matches_without_case_on_next_result_page() {
        let found = find_title_in_pages("Docbake User Guide", |start| {
            Ok(match start {
                0 => json!({
                    "results": [{ "id": "1", "title": "Other", "version": { "number": 1 } }],
                    "size": 1,
                    "_links": { "next": "/rest/api/content/9/child/page?start=1" }
                }),
                1 => json!({
                    "results": [{
                        "id": "2",
                        "title": "docbake user guide",
                        "version": { "number": 4 }
                    }],
                    "size": 1,
                    "_links": {}
                }),
                _ => panic!("unexpected start {start}"),
            })
        })
        .unwrap()
        .expect("title with different case must match");
        assert_eq!(found.id, "2");
        assert_eq!(found.title, "docbake user guide");
    }

    #[test]
    fn http_error_message_uses_confluence_message() {
        let body = r#"{"statusCode":400,"data":{"authorized":true},"message":"A page with this title already exists"}"#;
        assert_eq!(
            http_error_message(400, body),
            "HTTP 400: A page with this title already exists"
        );
    }

    #[test]
    fn http_error_message_falls_back_to_trimmed_body() {
        let body = "  {\"errors\":[{\"status\":404}]}\n";
        assert_eq!(
            http_error_message(404, body),
            "HTTP 404: {\"errors\":[{\"status\":404}]}"
        );
        assert_eq!(http_error_message(502, " \n"), "HTTP 502");
    }

    #[test]
    fn live_subtype_detection() {
        assert!(is_live_subtype(
            &json!({ "id": "458754", "subtype": "live" })
        ));
        assert!(!is_live_subtype(
            &json!({ "id": "524307", "subtype": null })
        ));
        assert!(!is_live_subtype(&json!({ "id": "524307" })));
    }

    #[test]
    fn find_title_in_pages_stops_without_next_link() {
        let mut calls = 0;
        let found = find_title_in_pages("Missing", |_| {
            calls += 1;
            Ok(json!({
                "results": [{ "id": "1", "title": "Other", "version": { "number": 1 } }],
                "size": 1,
                "_links": {}
            }))
        })
        .unwrap();
        assert!(found.is_none());
        assert_eq!(calls, 1);
    }
}
