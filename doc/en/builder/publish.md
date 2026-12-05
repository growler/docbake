# Publishing {#publishing}

The `publish` command builds the document and sends it to an external service in
one step: to Confluence or to Google Docs. This chapter shows how to set the
target, how to authenticate, and where Docbake keeps the credentials.

The `publish confluence` and `publish gdoc` commands accept these flags of the
`build` command: the root file (`-i`), the base directory (`-b`), and broken
links (`--broken-links`). They also accept the flags that [change document
parameters](cli.md#metadata-overrides). They have no `-o` flag. For all flags,
refer to [docbake publish](reference.md#ref-publish) in the chapter Command
reference.

The examples in this chapter use the `handbook` project of the [Quick
start](../quick-start.md). Run the commands in the `handbook` directory.

## Confluence {#confluence}

The `publish confluence` command makes one Confluence page from the document. It
creates the page, or it updates the page if the page exists. Images and diagrams
become attachments of the page.

Docbake uses the HTTP interface (REST API) of Confluence at `<server>/rest/api`.
It supports these two types of Confluence:

Confluence Server and Data Center 7.x
:  Docbake sends a personal access token (PAT) as a Bearer token. The server URL
   is the root URL of Confluence, for example `https://confluence.example.com`.

Confluence Cloud
:  Docbake uses Basic authentication with the email of your Atlassian account
   and an API token. The server URL is the URL of your site with `/wiki` at the
   end, for example `https://example.atlassian.net/wiki`.

The server URL must start with `https://`.

### Set the target page {#publishing-confluence-target}

Put the `confluence` document parameter into the front matter of the root file
`index.md`:

~~~yaml
confluence:
  server: https://confluence.example.com
  space: TEAM
  path:
    - "Onboarding"
    - "Team Handbook"
~~~

`server`
:  The URL of the Confluence server. This key is necessary. For Confluence
   Cloud, add `/wiki` to the URL of the site.

`space`
:  The key of the Confluence space. This key is necessary. The key of a personal
   space starts with `~`. Put the value in quotes, for example `"~jdoe"`.

`path`
:  The position and the title of the page. The value is a string or a list of
   strings.

The `path` key has these rules:

- If `path` is a list, the last item is the title of the page. The items before
  it are the parent pages, from the top of the space down.
- If `path` is a string, it is the title of the page, and the page is at the
  root of the space.
- If there is no `path`, the title of the page is the `title` document
  parameter, and the page is at the root of the space.
- A parent item is a page title, or a page ID in the form `id:12345678`. The
  last item is always a title.
- Docbake finds the first parent page by its title in the full space. It finds
  each next page of the path in the child pages of the page before it.
- Docbake compares page titles without case, as Confluence does. For example,
  the title `User Guide` finds the page `user guide`.
- All parent pages must exist. Docbake does not create them.

If the `confluence` parameter, `server`, `space`, the page title, a parent page,
or the token is missing, the command stops. The message names the missing item.
For example:

~~~
$ docbake publish confluence -i index.md
Error: Confluence settings not found.
Set the `confluence` object in front matter or use --meta.
~~~

### Authenticate {#publishing-confluence-auth}

1. Get a token:

   - For Confluence Server or Data Center, get a personal access token for your
     Confluence account.
   - For Confluence Cloud, create an API token for your Atlassian account at
     <https://id.atlassian.com/manage-profile/security/api-tokens>.

2. Give the token to Docbake in one of these two ways:

   - Set the `CONFLUENCE_TOKEN` environment variable.
   - Store the token in the credentials file with the `auth confluence` command.

3. For Confluence Cloud, also give the email of your Atlassian account in one of
   these two ways:

   - Set the `CONFLUENCE_EMAIL` environment variable.
   - Give the `--email` flag to the `auth confluence` command.

When Docbake has an email for the server, it uses Basic authentication. When it
has no email, it sends the token as a Bearer token.

The `auth confluence` command has two arguments: the server URL and the token.

~~~
$ docbake auth confluence https://Confluence.Example.com/ my-secret-token
Token stored for https://confluence.example.com
~~~

For Confluence Cloud, add the `--email` flag:

~~~
$ docbake auth confluence --email jdoe@example.com https://example.atlassian.net/wiki
Enter Confluence token for https://example.atlassian.net/wiki:
Token stored for https://example.atlassian.net/wiki
~~~

Docbake stores one token and one email for each server URL. Before it stores or
reads a credential, it removes the final `/` of the URL. It also changes the
scheme and the host name to lower case. The `auth confluence` command without
`--email` removes the stored email for the server.

:::tip
To keep the token out of the shell history, do not give the token argument. The
command then reads the token from standard input. In a terminal, it shows a
prompt.
:::

Each environment variable has priority over its stored value. Refer to
[Credentials](#credentials).

### Publish the document {#publishing-confluence-run}

~~~
$ export CONFLUENCE_TOKEN=...
$ docbake check -f confluence -i index.md
$ docbake publish confluence -i index.md
~~~

The `check` command finds broken links and diagram errors before you publish.
The `publish confluence` command then does these steps:

1. It builds the document with the `confluence`
   [profile](../markdown/conditional.md#format-profiles) and renders all
   diagrams. If a link is broken or a diagram tool fails, the command stops.
2. It finds the parent pages.
3. It searches for a page with the title from `path`. With parent pages, it
   searches in the child pages of the last parent page. Without parent pages, it
   searches in the full space.
4. If the page does not exist, it creates the page and uploads all attachments.
5. If the page exists, it updates the page. The page gets the title from `path`,
   with the case of the letters in `path`.

You can change any key of the `confluence` parameter on the command line. For
example, to publish to another space, remove the `path` list and set a new
server and space:

~~~
$ docbake publish confluence -i index.md \
    --meta-drop confluence.path \
    --meta confluence.server "https://other.example.com" \
    --meta confluence.space "NEWSPACE"
~~~

Without `--meta-drop`, the `path` list stays. It then points to parent pages
that the new space does not have.

### Update an existing page {#publishing-confluence-update}

Docbake sends only the parts that are different from the last publication:

- Docbake keeps a hash of the page text in the page property
  `docbake-body-hash`. If the hash is the same, Docbake does not write a new
  version of the page.
- Docbake keeps a hash of each attachment in the comment of the attachment. It
  uploads only the attachments that are new or different.
- If nothing is different, the command prints `No changes detected` and stops.

Docbake cannot update a Confluence Cloud live doc through the REST API.
Confluence shows the draft of a live doc, and the REST API does not change this
draft. If the page is a live doc, the command stops before it writes. The
message names the page. In Confluence, convert the live doc to a page, or delete
the live doc. Then publish again.

Docbake does not delete attachments. An attachment that the document does not
use stays on the page.

:::warning
When the text of the document is different from the last publication, Docbake
replaces the full text of the page. This removes the changes that a person made
to the page in Confluence. Make all changes in the Markdown source.
:::

### Page content in Confluence {#publishing-confluence-render}

Docbake writes the page in the Confluence storage format. It uses the macros of
Confluence where they exist, for example for code blocks and admonitions. Each
syntax chapter gives the Confluence form of its element. These rules apply to
the full page:

Table of contents
:  Docbake adds the table of contents macro of Confluence at the start of the
   page.

Images
:  Docbake uploads each local image as an attachment with its file name. If two
   images from different directories have the same name, the second name gets a
   number, for example `logo-1.png`. An image with a URL stays a link to that
   URL.

Diagrams
:  Docbake renders each diagram to SVG and uploads it as an attachment. The
   names are `diagram-0.svg`, `diagram-1.svg`, and so on, in document order.

Image width
:  Without a `width` attribute, an SVG image or a diagram has its own width, but
   not more than 800 pixels. A `width` in percent is a part of this value. An
   SVG image in a line of text has a width of 16 pixels.

### Warning before the table of contents {#publishing-confluence-warning}

Docbake looks at the first visible block of the document, after it expands the
include blocks and applies the `if-format` and `if-variant` conditions. If this
block is an admonition of the type `warning`, `caution`, or `important`, Docbake
puts it before the table of contents.

Use this rule to put an important message at the top of the page:

~~~markdown
:::{.warning if-format="confluence"}
Do not edit this page. Docbake generates this page from Markdown source files.
:::
~~~

## Google Docs {#google-docs}

The `publish gdoc` command renders the document as DOCX and uploads it to Google
Drive. Google Drive converts the file to a Google Docs document. The command
uses the `docx` [profile](../markdown/conditional.md#format-profiles). For the
content of the DOCX file, refer to [DOCX](formats.md#docx) in the chapter Output
formats.

The table of contents of the Google Docs document shows the page number 1 for
each entry. To update it, click the table of contents in Google Docs. Then click
the "Update table of contents" button.

:::warning
The `publish gdoc` command does not stop when a diagram tool fails. The document
then shows the text `[Diagram rendering error: ...]` in the place of the
diagram. Mermaid diagrams in this output need the Mermaid CLI (`mmdc`). Run
`check -f docx` before you publish. It fails if `mmdc` is not in `PATH`. Refer
to [Command line](cli.md#check).
:::

### Set the target document {#publishing-gdoc-target}

The `google-docs` document parameter in the front matter of the root file sets
the target. The two keys are optional.

~~~yaml
google-docs:
  id: https://docs.google.com/document/d/<document-id>/edit
  folder: https://drive.google.com/drive/folders/<folder-id>
~~~

`id`
:  The document to update. The command replaces the full content of this
   document. Without `id`, the command creates a new document.

`folder`
:  The Google Drive folder for a new document. The command uses this key only
   when it creates a document.

Each value is a URL from the browser or only the ID.

The name of a new document is the `title` document parameter. If the document
has no `title`, the name is the file name of the root file without the
extension.

### Authenticate with a Google account {#publishing-gdoc-oauth}

This procedure uses OAuth2, the protocol that gives an application access to a
Google account. It needs a browser. Do it once on your computer.

1. In the Google Cloud console, create an OAuth client of the type "Desktop
   app".

2. Give the client ID and the client secret to Docbake in one of these two ways:

   - Set the environment variables `DOCBAKE_GDOC_CLIENT_ID` and
     `DOCBAKE_GDOC_CLIENT_SECRET`.
   - Set the keys `client_id` and `client_secret` in the `gdoc` section of the
     [credentials file](#credentials).

3. Run `docbake auth gdoc`.

4. In the browser window that opens, permit the access.

If Docbake does not find the client ID and the client secret, the `auth gdoc`
command stops before it opens the browser.

The `auth gdoc` command also prints the URL of the consent page. If the browser
does not open, open this URL manually. The browser must run on the same computer
as Docbake, because Google sends the result to an address on `127.0.0.1`.

Docbake stores a refresh token in the credentials file. The `publish gdoc`
command uses this token to get an access token, and it reads the client ID and
the client secret again for this operation. So keep them available after the
authentication.

Docbake asks for these two access scopes: `drive.file` and `documents`.

### Authenticate with a service account {#publishing-gdoc-service-account}

A Google service account needs no browser. Use it for continuous integration
(CI). You need the JSON key file of the account. You can give it to Docbake in
one of these two ways:

- Set the `GOOGLE_APPLICATION_CREDENTIALS` environment variable to the path of
  the key file.
- Store the key in the credentials file with the `--service-account` flag:

~~~
$ docbake auth gdoc --service-account key.json
Service account key stored from key.json
~~~

The command copies the content of the key file into the credentials file. The
key file must contain the fields `client_email`, `private_key`, and
`private_key_id`.

### Publish the document {#publishing-gdoc-run}

To create a document and keep its address, use the `--write-id` flag:

~~~
$ docbake publish gdoc -i index.md --write-id
~~~

The command prints the URL of the document to `stderr`. With `--write-id`, it
also writes this URL into the `google-docs.id` key of the root file. If the
front matter has no `google-docs` parameter, the command adds it. The next
`publish gdoc` command then updates the same document.

:::warning
If the front matter has no `id`, each `publish gdoc` command creates a new
document. Use `--write-id` for the first publication, or set `id` manually.
:::

The `--write-id` flag has an effect only when the command creates a document.

## Credentials {#credentials}

Docbake reads credentials from environment variables and from one credentials
file. An environment variable always has priority over the file. An environment
variable with an empty value has no effect.

### Credentials file {#publishing-credentials-file}

The `auth` command writes the credentials file. The path of the file depends on
the operating system:

Linux
:  `$XDG_CONFIG_HOME/docbake/credentials.json`. If the variable is not set, the
   path is `~/.config/docbake/credentials.json`.

macOS
:  `~/Library/Application Support/docbake/credentials.json`

Windows
:  `%APPDATA%\docbake\credentials.json`

When a publication finds no credentials, the error message shows the path on
your computer.

The file is in JSON format. It has one section for each service, and each value
is a string:

~~~json
{
  "confluence": {
    "https://confluence.example.com": "<token>",
    "https://example.atlassian.net/wiki": "<api-token>"
  },
  "confluence_email": {
    "https://example.atlassian.net/wiki": "<email>"
  },
  "gdoc": {
    "client_id": "<id>.apps.googleusercontent.com",
    "client_secret": "<secret>",
    "service_account": "<content of the key file>",
    "oauth": "<tokens from the auth gdoc command>"
  }
}
~~~

`confluence`
:  One token for each server URL. The `auth confluence` command writes these
   keys.

`confluence_email`
:  One account email for each Confluence Cloud server URL. The `auth confluence
   --email` command writes these keys.

`gdoc.client_id`, `gdoc.client_secret`
:  The OAuth client. You write these keys manually.

`gdoc.service_account`
:  The service account key. The `auth gdoc --service-account` command writes
   this key.

`gdoc.oauth`
:  The refresh token and the last access token. The `auth gdoc` command writes
   this key, and the `publish gdoc` command updates it.

On Linux and macOS, Docbake sets the permissions of the file to `0600`. Only the
owner of the file can read it.

Docbake has no command that removes a credential. To remove a credential, delete
its key from the file.

### Environment variables {#publishing-credentials-env}

`CONFLUENCE_TOKEN`
:  The Confluence token. Docbake uses it for any server and ignores the stored
   tokens.

`CONFLUENCE_EMAIL`
:  The email of the Atlassian account for Confluence Cloud. Docbake uses it for
   any server and ignores the stored emails. When this variable is set, Docbake
   uses Basic authentication.

`GOOGLE_APPLICATION_CREDENTIALS`
:  The path of the key file of a service account for Google Docs.

`DOCBAKE_GDOC_CLIENT_ID`, `DOCBAKE_GDOC_CLIENT_SECRET`
:  The OAuth client for Google Docs. Each variable has priority over its key in
   the credentials file.

For Google Docs, Docbake uses the first credential that it finds in this order:

1. The key file from `GOOGLE_APPLICATION_CREDENTIALS`.
2. The service account key in the credentials file.
3. The OAuth tokens in the credentials file.

## Related topics {#publishing-related}

- [Output formats](formats.md#docx) -- the DOCX document that `publish gdoc`
  uploads.
- [Conditional content](../markdown/conditional.md#if-format) -- text only for
  the `confluence` profile or the `docx` profile.
- [Command line](cli.md#metadata-overrides) -- the `--meta`, `--meta-drop`, and
  `--meta-file` flags.
- [Command reference](reference.md#ref-streams) -- the output streams and the
  exit status of each command.
- [GitHub Action](github-action.md) -- the `publish` command in a CI workflow.
