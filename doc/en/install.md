# Installation {#installation}

Docbake is one executable file: `docbake`, or `docbake.exe` on Windows. This
chapter tells you how to install Docbake. It also tells you which external tools
you need for PDF output and for diagrams.

For the [Quick start](quick-start.md), you need Docbake and, for the PDF step,
Typst:

1. Install Docbake with one method from [Install Docbake](#install-docbake).
2. Do the test in [Make sure that Docbake works](#install-verify).
3. Install [Typst](#install-typst).

Read the other sections when you add diagrams to a document. Docbake alone
builds the `page`, `site`, `docx`, `markdown`, and `typst` output formats.

## Install Docbake {#install-docbake}

Use one of these methods:

- Homebrew, on macOS and Linux
- Cargo, on any system that has Rust
- A release archive, on Linux, macOS, and Windows
- Nix
- A Debian package that you build from the source

### Homebrew {#install-homebrew}

The [Homebrew] formula has binary files for macOS (Apple silicon and Intel) and
for Linux (x86-64 and ARM64). Homebrew installs only from a tap that you trust.
First, trust the tap:

~~~
$ brew trust growler/tap
$ brew install growler/tap/docbake
~~~

The formula also installs Typst, which Docbake uses for PDF output. To install
the diagram tools in the same step, add one or more of these options:

`--with-plantuml`
:  PlantUML

`--with-mermaid-cli`
:  The Mermaid command-line interface (CLI)

`--with-d2`
:  D2

~~~
$ brew install growler/tap/docbake --with-plantuml --with-d2
~~~

### Cargo {#install-cargo}

Docbake is a Rust crate on [crates.io](https://crates.io/crates/docbake). The
build needs Rust 1.91 or later.

~~~
$ cargo install docbake
~~~

To install from a checkout of the source repository, go to the repository
directory and run this command:

~~~
$ cargo install --path .
~~~

### Release archive {#install-release}

Each [release](https://github.com/growler/docbake/releases) has one archive for
each platform and the file `SHA256SUMS` with the checksums:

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

1. Download the archive for your platform and the file `SHA256SUMS` into one
   directory.

2. Compare the checksum of the archive with the value in `SHA256SUMS`. On Linux,
   run this command:

   ~~~
   $ sha256sum --check --ignore-missing SHA256SUMS
   docbake-linux-amd64.tar.gz: OK
   ~~~

   On macOS, the command is `shasum -a 256 --check --ignore-missing SHA256SUMS`.

3. Extract the archive. It contains only the executable file.

   ~~~
   $ tar xzf docbake-linux-amd64.tar.gz
   ~~~

   On Windows, extract the ZIP file with the tools of Windows.

4. Move the executable file into a directory that is in the `PATH` environment
   variable.

### Nix {#install-nix}

The source repository is a Nix flake. It has the package
`packages.<system>.default` and the overlay `overlays.default`. The package puts
Typst, D2, PlantUML, and the Mermaid CLI in the `PATH` of Docbake. If the same
tool is in your `PATH`, Docbake uses your tool. The package does not include
Draw.io.

To run Docbake and not install it:

~~~
$ nix run github:growler/docbake -- --version
~~~

To install Docbake into your profile:

~~~
$ nix profile add github:growler/docbake
~~~

Some versions of Nix use the name `nix profile install` for this command.

To install Docbake on a NixOS system that you configure with a flake, add the
Docbake flake as an input. Then add the overlay `overlays.default` to
`nixpkgs.overlays` and the package `pkgs.docbake` to
`environment.systemPackages`:

~~~nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    docbake.url = "github:growler/docbake/v0.6.0";
    docbake.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    { nixpkgs, docbake, ... }:
    {
      nixosConfigurations.myhost = nixpkgs.lib.nixosSystem {
        system = "x86_64-linux";
        modules = [
          ./configuration.nix
          (
            { pkgs, ... }:
            {
              nixpkgs.overlays = [ docbake.overlays.default ];
              environment.systemPackages = [ pkgs.docbake ];
            }
          )
        ];
      };
    };
}
~~~

The overlay builds Docbake with the Rust toolchain of your nixpkgs. The line
`docbake.inputs.nixpkgs.follows` makes the Docbake flake use the same nixpkgs as
your system. Replace `myhost` with the host name of your system, and `v0.6.0`
with the release tag that you use.

### Debian package {#install-debian}

The source repository has the files for a Debian package for the `amd64`
architecture. The releases do not include this package. To build it, you need a
Debian or Ubuntu system with `dpkg-dev`, `debhelper`, and Rust.

In a checkout of the source repository, run this command:

~~~
$ make debian-package
~~~

The command writes the file `docbake_0.6.0_amd64.deb` into the `target`
directory. The package installs `/usr/bin/docbake`. It does not install the
external tools.

### Make sure that Docbake works {#install-verify}

Run this command:

~~~
$ docbake --version
docbake 0.6.0
~~~

If the shell does not find the command, make sure that the directory of the
executable file is in `PATH`.

## External tools {#external-tools}

Docbake calls an external tool to make a PDF file and to render a diagram. The
table shows when you need each tool.

Table: External tools {#install-tools-table}

| Tool        | Command    | Necessary for                                      |
| ----------- | ---------- | -------------------------------------------------- |
| Typst       | `typst`    | The `pdf` output format, and Typst diagrams        |
| PlantUML    | `plantuml` | PlantUML diagrams. PlantUML needs Java.            |
| Mermaid CLI | `mmdc`     | Mermaid diagrams in DOCX output and in Google Docs |
| D2          | `d2`       | D2 diagrams                                        |
| Draw.io     | `drawio`   | Draw.io diagrams                                   |

Docbake finds each tool by its command name in the directories of the `PATH`
environment variable. Docbake has no flag and no parameter that sets a different
location.

If a tool is not in `PATH`, Docbake shows one of these messages:

- For a diagram tool, the message is `cannot find binary path`. The message does
  not give the name of this tool.

- For Typst, the `build -f pdf` command stops. The error message starts with
  this line:

  ~~~
  Error: failed to start `typst compile`
  ~~~

The `build` command and the `check` command do not react in the same way to a
diagram tool that is not available. Refer to [Command
line](builder/cli.md#build) for `build` and to [Command
line](builder/cli.md#check) for `check`.

### Typst {#install-typst}

Docbake calls [Typst](https://typst.app/) in these cases:

- To compile the PDF file of the `pdf` output format.
- To render a Typst diagram for HTML output, DOCX output, and a Confluence page.
  In PDF output, the Typst source of the diagram goes directly into the
  document.

The `typst` output format writes only the Typst source file. It does not call
Typst.

Install Typst with a package manager, for example `brew install typst`. You can
also download the executable file from the [Typst
releases](https://github.com/typst/typst/releases/latest). Then put it into a
directory that is in `PATH`.

### PlantUML and Java {#install-plantuml}

Docbake calls the `plantuml` command to render [PlantUML](https://plantuml.com/)
diagrams. A package manager installs this command, for example `brew install
plantuml`.

The [PlantUML download page](https://plantuml.com/download) supplies Java
archive (JAR) files. Docbake does not start a JAR file. If you use a JAR file,
you must supply an executable file with the name `plantuml` in `PATH`. This file
must start the JAR file with Java.

PlantUML needs a Java runtime. To see the installed version, run this command:

~~~
$ java -version
~~~

If Java is not installed, install OpenJDK with the package manager of your
system, or download an installer from [Adoptium](https://adoptium.net/).

### Mermaid CLI {#install-mermaid}

The command of the [Mermaid CLI](https://github.com/mermaid-js/mermaid-cli) is
`mmdc`. DOCX output and the `publish gdoc` command need it. HTML output uses it
only with `--theme-set mermaid=svg`, in version 10.9.0 or later. For this HTML
output, for PDF output, and for a Confluence page, `mmdc` is optional, because
Docbake has a built-in Mermaid renderer. Refer to
[Diagrams](markdown/diagrams.md#mermaid-diagrams).

Install the Mermaid CLI with a package manager, for example `brew install
mermaid-cli` or `npm install -g @mermaid-js/mermaid-cli`.

:::warning
The `build -f docx` command does not stop when `mmdc` is not installed. Run
`check -f docx` before the build. It fails if `mmdc` is not in `PATH`. Refer to
[Command line](builder/cli.md#check).
:::

### D2 {#install-d2}

Docbake calls the `d2` command to render [D2](https://d2lang.com/) diagrams.
Install D2 with a package manager, for example `brew install d2`. You can also
download it from the [D2
releases](https://github.com/terrastruct/d2/releases/latest).

### Draw.io {#install-drawio}

Docbake calls the `drawio` command to convert [Draw.io](https://www.drawio.com/)
files. This command is a part of the Draw.io desktop application. Download the
application from [get.diagrams.net](https://get.diagrams.net/), or install it
with a package manager, for example `brew install --cask drawio`.

HTML output needs Draw.io 30.3.13 or later, because Docbake uses the option
`--theme` of the `drawio` command.

The Draw.io application needs a display. On a Linux system that has no display,
start it through a virtual display, for example `xvfb-run`. The [GitHub
Action](builder/github-action.md#github-action-tools) does this for you.

## Fonts for diagrams {#diagram-fonts}

PlantUML and Mermaid calculate the size of each box with the fonts that are
installed on the computer. The built-in theme tells them to use the sans font
and the mono font of the selected font set. If these fonts are not installed,
the text can be wider than its box.

Install the sans font and the mono font of your font set on the computer that
builds the document. For the font set `academic`, which is the default, these
fonts are PT Sans and PT Mono. On Debian and Ubuntu, for example, the
`fonts-ibm-plex` package has the fonts of the `corporate` font set.

Refer to [Themes](builder/themes.md#themes-font-sets) for the fonts of each font
set. Refer to [Custom themes](builder/theme-dev.md#diagram-themes) for the
diagram themes.

## Related topics {#installation-related}

- [Quick start](quick-start.md) -- the first document.
- [Diagrams](markdown/diagrams.md) -- the diagram languages and their syntax.
- [GitHub Action](builder/github-action.md) -- Docbake and the tools in a
  continuous integration (CI) pipeline.

[Homebrew]: https://brew.sh/ "Homebrew -- a package manager for macOS and Linux"
