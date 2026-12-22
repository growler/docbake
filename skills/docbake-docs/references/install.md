# Installing docbake

Read this file when the `docbake` command is not on `PATH`, when its version is
earlier than the version this skill describes, or when a build fails because an
external tool is missing.

## Rule: ask the user before you install

Do not install software on the user's machine without the approval of the user.
This rule applies to docbake, to Typst, to the diagram tools, and to Java.

Before you install, tell the user:

- what is missing, and which command or output format needs it;
- the install method that you selected, and why;
- the exact commands that you will run;
- the changes that these commands make, for example a new Homebrew tap, a change
  to the Nix profile, or a file in a directory on `PATH`.

Then wait for approval. The rule applies also to `nix run`, because it downloads
docbake. An install changes the system outside the project. The user can prefer
a different method, a different directory, or no install. If the user does not
approve, stop and report the missing tool. In a checkout of the docbake source,
`cargo run -- <command>` runs the builder with no install.

## Check the installed version

Run this command:

```bash
docbake --version
```

The output is `docbake X.Y.Z`. This skill describes docbake 0.6.0. If the
version is earlier, some commands, flags, or Markdown features in this skill can
be missing. Tell the user, and offer an upgrade.

If the shell does not find the command, docbake is not installed, or the
directory of the executable file is not in `PATH`. Ask the user where docbake is
before you install a second copy.

## Select an install method

Docbake is one executable file: `docbake`, or `docbake.exe` on Windows. Use the
first method in this list that applies to the machine and that the user
approves:

1. The user names a method. Use that method.
2. The working directory is a checkout of the docbake source, and Rust 1.91 or
   later is installed. Use `cargo run -- <command>` with no install, or
   [Cargo](#cargo) with `--path .`.
3. `brew` is on `PATH` (macOS, or Linux x86-64 or ARM64). Use
   [Homebrew](#homebrew). It also installs Typst.
4. `nix` is on `PATH`. Use [Nix](#nix). The package also supplies Typst, D2,
   PlantUML, and the Mermaid CLI.
5. Rust 1.91 or later is installed. Use [Cargo](#cargo).
6. Any other Linux x86-64, Linux ARM64, macOS, or Windows x86-64 machine. Use
   the [release archive](#release-archive).

The [Debian package](#debian-package) is not in the releases. Use it only when
the user asks for a `.deb` file.

After the install, do the test in [Make sure that docbake
works](#make-sure-that-docbake-works).

## Homebrew

The formula has binary files for macOS (Apple silicon and Intel) and for Linux
(x86-64 and ARM64). Homebrew installs only from a tap that the user trusts. The
first command trusts the tap:

```bash
brew trust growler/tap
brew install growler/tap/docbake
```

The formula also installs Typst. To install diagram tools in the same step, add
one or more of these options:

`--with-plantuml`
:  PlantUML

`--with-mermaid-cli`
:  The Mermaid CLI (`mmdc`)

`--with-d2`
:  D2

```bash
brew install growler/tap/docbake --with-plantuml --with-d2
```

## Cargo

Docbake is the crate `docbake` on crates.io
(<https://crates.io/crates/docbake>). The build needs Rust 1.91 or later.

```bash
cargo install docbake
```

To install from a checkout of the source repository, run this command in the
repository directory:

```bash
cargo install --path .
```

Cargo installs only docbake. Install the external tools separately.

## Release archive

Each release on <https://github.com/growler/docbake/releases> has one archive
for each platform and the file `SHA256SUMS` with the checksums:

`docbake-linux-amd64.tar.gz`
:  Linux, x86-64

`docbake-linux-arm64.tar.gz`
:  Linux, ARM64

`docbake-darwin-arm64.tar.gz`
:  macOS, Apple silicon

`docbake-darwin-amd64.tar.gz`
:  macOS, Intel

`docbake-windows-amd64.zip`
:  Windows, x86-64

1. Download the archive for the platform and the file `SHA256SUMS` from the same
   release into one directory.

2. Compare the checksum of the archive with the value in `SHA256SUMS`. On Linux:

   ```bash
   sha256sum --check --ignore-missing SHA256SUMS
   ```

   On macOS:

   ```bash
   shasum -a 256 --check --ignore-missing SHA256SUMS
   ```

   The output must be `<archive>: OK`. If the check fails, do not extract the
   archive. Stop and tell the user.

3. Extract the archive. It contains only the executable file.

   ```bash
   tar xzf docbake-linux-amd64.tar.gz
   ```

   On Windows, extract the ZIP file with the tools of Windows.

4. Move the executable file into a directory that is in `PATH`. Ask the user
   which directory to use.

The archive contains only docbake. Install the external tools separately.

## Nix

The source repository is a Nix flake. It has the package
`packages.<system>.default` and the overlay `overlays.default`. The package puts
Typst, D2, PlantUML, and the Mermaid CLI in the `PATH` of docbake. A tool on the
user's `PATH` takes priority. The package does not include Draw.io.

To run docbake with no install, put the docbake arguments after `--`:

```bash
nix run github:growler/docbake -- --version
```

To install docbake into the user's profile:

```bash
nix profile add github:growler/docbake
```

Some versions of Nix use the name `nix profile install` for this command.

On a NixOS system that the user configures with a flake, the user adds the
docbake flake as an input, adds `overlays.default` to `nixpkgs.overlays`, and
adds `pkgs.docbake` to `environment.systemPackages`. The input lines are:

```nix
docbake.url = "github:growler/docbake/v0.6.0";
docbake.inputs.nixpkgs.follows = "nixpkgs";
```

Replace `v0.6.0` with the release tag that the user selects. The overlay builds
docbake with the Rust toolchain of the user's nixpkgs. Propose this change to
the user. Do not edit a system configuration without approval.

## Debian package

The source repository has the files for a Debian package for the `amd64`
architecture. The releases do not include this package. To build it, you need a
Debian or Ubuntu system with `dpkg-dev`, `debhelper`, and Rust. In a checkout of
the source repository, run this command:

```bash
make debian-package
```

The command writes the file `docbake_X.Y.Z_amd64.deb` into the `target`
directory. The package installs `/usr/bin/docbake`. It does not install the
external tools.

## Make sure that docbake works

Run this command:

```bash
docbake --version
```

The output must be `docbake X.Y.Z`. If the shell does not find the command, make
sure that the directory of the executable file is in `PATH`.

## External tools

Docbake alone builds the `page`, `site`, `docx`, `markdown`, and `typst` output
formats. Docbake calls an external tool to make a PDF file and to render a
diagram. Each tool is a separate install. Only the Homebrew formula and the Nix
package install some of them with docbake. The rule in [Rule: ask the user
before you install](#rule-ask-the-user-before-you-install) applies to each tool.

| Tool        | Command    | Necessary for                                      |
| ----------- | ---------- | -------------------------------------------------- |
| Typst       | `typst`    | The `pdf` output format, and Typst diagrams        |
| PlantUML    | `plantuml` | PlantUML diagrams. PlantUML needs Java.            |
| Mermaid CLI | `mmdc`     | Mermaid diagrams in DOCX output and in Google Docs |
| D2          | `d2`       | D2 diagrams                                        |
| Draw.io     | `drawio`   | Draw.io diagrams                                   |

Install only the tools that the document and its output formats need. To find
the diagram languages of a document, look for diagram code blocks and diagram
file extensions (`diagrams.md`).

Docbake finds each tool by its command name in the directories of `PATH`. No
flag and no parameter sets a different location.

If a tool is not in `PATH`, docbake shows one of these messages:

- For a diagram tool: `cannot find binary path`. The message does not give the
  name of the tool.

- For Typst, `build -f pdf` stops. The error message starts with this line:

  ```
  Error: failed to start `typst compile`
  ```

`docbake check` renders every diagram, so it finds a missing diagram tool before
a full build. It does not render a diagram that is in the artifact cache. Add
`--no-cache` to render all diagrams again.

### Typst

Docbake calls Typst (<https://typst.app/>) for two tasks:

- To compile the PDF file of the `pdf` output format.
- To render a Typst diagram for HTML output, DOCX output, and a Confluence page.
  In PDF output, the Typst source of the diagram goes directly into the
  document.

The `typst` output format writes only the Typst source file. It does not call
Typst.

Install Typst with a package manager, for example `brew install typst`. Another
source is the executable file from
<https://github.com/typst/typst/releases/latest>. Put that file into a directory
that is in `PATH`.

### PlantUML and Java

Docbake calls the `plantuml` command to render PlantUML diagrams. A package
manager installs this command, for example `brew install plantuml`.

The PlantUML download page (<https://plantuml.com/download>) supplies Java
archive (JAR) files. Docbake does not start a JAR file. With a JAR file, an
executable file with the name `plantuml` must be in `PATH`. This file must start
the JAR file with Java.

PlantUML needs a Java runtime. To see the installed version, run `java
-version`. If Java is not installed, install OpenJDK with the package manager of
the system, or download an installer from <https://adoptium.net/>.

### Mermaid CLI

The command of the Mermaid CLI is `mmdc`. DOCX output and the `publish gdoc`
command need it. HTML output uses it only with `--theme-set mermaid=svg`, in
version 10.9.0 or later. For this HTML output, for PDF output, and for a
Confluence page, `mmdc` is optional, because docbake has a built-in Mermaid
renderer.

Install the Mermaid CLI with a package manager, for example `brew install
mermaid-cli` or `npm install -g @mermaid-js/mermaid-cli`.

The `build -f docx` command does not stop when `mmdc` is not installed. Run
`check -f docx` before the build. It fails if `mmdc` is not in `PATH`.

### D2

Docbake calls the `d2` command to render D2 diagrams. Install D2 with a package
manager, for example `brew install d2`. Another source is
<https://github.com/terrastruct/d2/releases/latest>.

### Draw.io

Docbake calls the `drawio` command to convert Draw.io files. This command is a
part of the Draw.io desktop application. Download the application from
<https://get.diagrams.net/>, or install it with a package manager, for example
`brew install --cask drawio`. HTML output needs Draw.io 30.3.13 or later.

The Draw.io application needs a display. On a Linux system that has no display,
start it through a virtual display, for example `xvfb-run`.

### Fonts for diagrams

PlantUML and Mermaid calculate the size of each box with the fonts that are
installed on the machine. The built-in theme tells them to use the sans font and
the mono font of the selected font set. If these fonts are not installed, the
text can be wider than its box. For the default font set `academic`, these fonts
are PT Sans and PT Mono. Fonts are also a separate install. Ask the user before
you install them.
