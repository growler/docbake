---
lang: es-ES
source: ../en/install.md fd17cf20aabe20043a2906d85d921b43e80d0835
---
# Instalación {#installation}

Docbake es un único archivo ejecutable: `docbake`, o `docbake.exe` en Windows.
Este capítulo explica cómo instalar Docbake. También indica qué herramientas
externas necesitas para generar archivos PDF y diagramas.

Para el capítulo [Inicio rápido](quick-start.md), necesitas Docbake y, para el
paso de PDF, Typst:

1. Instala Docbake con uno de los métodos de la sección [Instalar
   Docbake](#install-docbake).
2. Realiza la prueba de la sección [Comprobar que Docbake
   funciona](#install-verify).
3. Instala [Typst](#install-typst).

Lee las demás secciones cuando añadas diagramas a un documento. Docbake por sí
solo genera los formatos de salida `page`, `site`, `docx`, `markdown` y `typst`.

## Instalar Docbake {#install-docbake}

Utiliza uno de estos métodos:

- Homebrew, en macOS y Linux
- Cargo, en cualquier sistema que tenga Rust
- Un archivo de una versión publicada, en Linux, macOS y Windows
- Nix
- Un paquete Debian que compilas a partir del código fuente

### Homebrew {#install-homebrew}

La fórmula de [Homebrew] tiene archivos binarios para macOS (Apple silicon e
Intel) y para Linux (x86-64 y ARM64). Homebrew solo instala desde un tap en el
que confíes. Primero, indica que confías en el tap:

~~~
$ brew trust growler/tap
$ brew install growler/tap/docbake
~~~

La fórmula también instala Typst, que Docbake utiliza para generar archivos PDF.
Para instalar las herramientas de diagramas en el mismo paso, añade una o varias
de estas opciones:

`--with-plantuml`
:  PlantUML

`--with-mermaid-cli`
:  La interfaz de línea de comandos (CLI) de Mermaid

`--with-d2`
:  D2

~~~
$ brew install growler/tap/docbake --with-plantuml --with-d2
~~~

### Cargo {#install-cargo}

Docbake es un crate de Rust en [crates.io](https://crates.io/crates/docbake).
Para compilarlo se necesita Rust 1.91 o posterior.

~~~
$ cargo install docbake
~~~

Para instalarlo desde una copia del repositorio de código fuente, ve al
directorio del repositorio y ejecuta este comando:

~~~
$ cargo install --path .
~~~

### Archivo de una versión publicada {#install-release}

Cada [versión publicada](https://github.com/growler/docbake/releases) tiene un
archivo para cada plataforma y el archivo `SHA256SUMS` con las sumas de
verificación:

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

1. Descarga el archivo correspondiente a tu plataforma y el archivo `SHA256SUMS`
   en un mismo directorio.

2. Compara la suma de verificación del archivo con el valor de `SHA256SUMS`. En
   Linux, ejecuta este comando:

   ~~~
   $ sha256sum --check --ignore-missing SHA256SUMS
   docbake-linux-amd64.tar.gz: OK
   ~~~

   En macOS, el comando es `shasum -a 256 --check --ignore-missing SHA256SUMS`.

3. Extrae el archivo. Solo contiene el archivo ejecutable.

   ~~~
   $ tar xzf docbake-linux-amd64.tar.gz
   ~~~

   En Windows, extrae el archivo ZIP con las herramientas de Windows.

4. Mueve el archivo ejecutable a un directorio que esté en la variable de
   entorno `PATH`.

### Nix {#install-nix}

El repositorio de código fuente es un flake de Nix. Tiene el paquete
`packages.<system>.default` y la superposición `overlays.default`. El paquete
pone Typst, D2, PlantUML y Mermaid CLI en el `PATH` de Docbake. Si la misma
herramienta está en tu `PATH`, Docbake utiliza la tuya. El paquete no incluye
Draw.io.

Para ejecutar Docbake sin instalarlo:

~~~
$ nix run github:growler/docbake -- --version
~~~

Para instalar Docbake en tu perfil:

~~~
$ nix profile add github:growler/docbake
~~~

Algunas versiones de Nix utilizan el nombre `nix profile install` para este
comando.

Para instalar Docbake en un sistema NixOS que configuras con un flake, añade el
flake de Docbake como entrada. Después, añade la superposición
`overlays.default` a `nixpkgs.overlays` y el paquete `pkgs.docbake` a
`environment.systemPackages`:

~~~nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    docbake.url = "github:growler/docbake/v0.5.0";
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

La superposición compila Docbake con la cadena de herramientas de Rust de tu
nixpkgs. La línea `docbake.inputs.nixpkgs.follows` hace que el flake de Docbake
utilice el mismo nixpkgs que tu sistema. Sustituye `myhost` por el nombre de
host de tu sistema y `v0.5.0` por la etiqueta de la versión que utilices.

### Paquete Debian {#install-debian}

El repositorio de código fuente contiene los archivos de un paquete Debian para
la arquitectura `amd64`. Las versiones publicadas no incluyen este paquete. Para
compilarlo, necesitas un sistema Debian o Ubuntu con `dpkg-dev`, `debhelper` y
Rust.

En una copia del repositorio de código fuente, ejecuta este comando:

~~~
$ make debian-package
~~~

El comando escribe el archivo `docbake_0.5.0_amd64.deb` en el directorio
`target`. El paquete instala `/usr/bin/docbake`. No instala las herramientas
externas.

### Comprobar que Docbake funciona {#install-verify}

Ejecuta este comando:

~~~
$ docbake --version
docbake 0.5.0
~~~

Si la shell no encuentra el comando, comprueba que el directorio del archivo
ejecutable esté en `PATH`.

## Herramientas externas {#external-tools}

Docbake llama a una herramienta externa para crear un archivo PDF y para
renderizar un diagrama. La tabla muestra cuándo necesitas cada herramienta.

Table: Herramientas externas {#install-tools-table}

| Herramienta | Comando    | Necesaria para                                       |
| ----------- | ---------- | ---------------------------------------------------- |
| Typst       | `typst`    | El formato de salida `pdf` y los diagramas de Typst  |
| PlantUML    | `plantuml` | Diagramas de PlantUML. PlantUML necesita Java.       |
| Mermaid CLI | `mmdc`     | Diagramas de Mermaid en la salida DOCX y Google Docs |
| D2          | `d2`       | Diagramas de D2                                      |
| Draw.io     | `drawio`   | Diagramas de Draw.io                                 |

Docbake busca cada herramienta por el nombre de su comando en los directorios de
la variable de entorno `PATH`. Docbake no tiene ninguna opción ni parámetro para
establecer una ubicación diferente.

Si una herramienta no está en `PATH`, Docbake muestra uno de estos mensajes:

- Para una herramienta de diagramas, el mensaje es `cannot find binary path`. El
  mensaje no indica el nombre de la herramienta.

- Para Typst, el comando `build -f pdf` se detiene. El mensaje de error comienza
  con esta línea:

  ~~~
  Error: failed to start `typst compile`
  ~~~

Los comandos `build` y `check` no reaccionan de la misma manera cuando una
herramienta de diagramas no está disponible. Consulta la sección [Generar un
documento](builder/cli.md#build) para `build` y la sección [Validar un documento
(`check`)](builder/cli.md#check) del capítulo «Línea de comandos».

### Typst {#install-typst}

Docbake llama a [Typst](https://typst.app/) en estos casos:

- Para compilar el archivo PDF del formato de salida `pdf`.
- Para renderizar un diagrama de Typst para la salida HTML, la salida DOCX y una
  página de Confluence. En la salida PDF, el código fuente de Typst del diagrama
  se incorpora directamente al documento.

El formato de salida `typst` solo escribe el archivo de código fuente de Typst.
No llama a Typst.

Instala Typst con un gestor de paquetes, por ejemplo `brew install typst`.
También puedes descargar el archivo ejecutable de las [versiones publicadas de
Typst](https://github.com/typst/typst/releases/latest). Después, colócalo en un
directorio que esté en `PATH`.

### PlantUML y Java {#install-plantuml}

Docbake llama al comando `plantuml` para renderizar diagramas de
[PlantUML](https://plantuml.com/). Un gestor de paquetes instala este comando,
por ejemplo `brew install plantuml`.

La [página de descarga de PlantUML](https://plantuml.com/download) proporciona
archivos Java (JAR). Docbake no ejecuta archivos JAR. Si utilizas un archivo
JAR, debes proporcionar un archivo ejecutable llamado `plantuml` en `PATH`. Este
archivo debe ejecutar el archivo JAR con Java.

PlantUML necesita un entorno de ejecución de Java. Para ver la versión
instalada, ejecuta este comando:

~~~
$ java -version
~~~

Si Java no está instalado, instala OpenJDK con el gestor de paquetes de tu
sistema o descarga un instalador de [Adoptium](https://adoptium.net/).

### Mermaid CLI {#install-mermaid}

El comando de [Mermaid CLI](https://github.com/mermaid-js/mermaid-cli) es
`mmdc`. La salida DOCX y el comando `publish gdoc` lo necesitan. La salida HTML
solo lo utiliza con `--theme-set mermaid=svg`, en la versión 10.9.0 o posterior.
Para esta salida HTML, para la salida PDF y para una página de Confluence,
`mmdc` es opcional, porque Docbake tiene un renderizador de Mermaid integrado.
Consulta la sección [Mermaid](markdown/diagrams.md#mermaid-diagrams) del
capítulo «Diagramas».

Instala Mermaid CLI con un gestor de paquetes, por ejemplo `brew install
mermaid-cli` o `npm install -g @mermaid-js/mermaid-cli`.

:::warning
El comando `build -f docx` no se detiene cuando `mmdc` no está instalado.
Ejecuta `check -f docx` antes de la generación. Este comando falla si `mmdc` no
está en `PATH`. Consulta la sección [Validar un documento
(check)](builder/cli.md#check) del capítulo «Línea de comandos».
:::

### D2 {#install-d2}

Docbake llama al comando `d2` para renderizar diagramas de
[D2](https://d2lang.com/). Instala D2 con un gestor de paquetes, por ejemplo
`brew install d2`. También puedes descargarlo de las [versiones publicadas de
D2](https://github.com/terrastruct/d2/releases/latest).

### Draw.io {#install-drawio}

Docbake llama al comando `drawio` para convertir archivos de
[Draw.io](https://www.drawio.com/). Este comando forma parte de la aplicación de
escritorio de Draw.io. Descarga la aplicación de
[get.diagrams.net](https://get.diagrams.net/) o instálala con un gestor de
paquetes, por ejemplo `brew install --cask drawio`.

La salida HTML necesita Draw.io 30.3.13 o posterior, porque Docbake utiliza la
opción `--theme` del comando `drawio`.

La aplicación Draw.io necesita una pantalla. En un sistema Linux que no tenga
pantalla, ejecútala mediante una pantalla virtual, por ejemplo `xvfb-run`. La
sección [Herramientas de
diagramas](builder/github-action.md#github-action-tools) del capítulo «GitHub
Action» explica cómo lo hace la acción por ti.

## Fuentes para diagramas {#diagram-fonts}

PlantUML y Mermaid calculan el tamaño de cada cuadro con las fuentes instaladas
en el equipo. El tema integrado les indica que utilicen la fuente sin serifas y
la fuente monoespaciada del conjunto de fuentes seleccionado. Si estas fuentes
no están instaladas, el texto puede ser más ancho que su cuadro.

Instala la fuente sin serifas y la fuente monoespaciada de tu conjunto de
fuentes en el equipo que genera el documento. Para el conjunto de fuentes
`academic`, que es el predeterminado, estas fuentes son PT Sans y PT Mono. En
Debian y Ubuntu, por ejemplo, el paquete `fonts-ibm-plex` contiene las fuentes
del conjunto `corporate`.

Consulta la sección [Conjuntos de fuentes](builder/themes.md#themes-font-sets)
del capítulo «Temas» para conocer las fuentes de cada conjunto. Consulta la
sección [Temas de diagramas](builder/theme-dev.md#diagram-themes) del capítulo
«Temas personalizados» para conocer los temas de diagramas.

## Temas relacionados {#installation-related}

- [Inicio rápido](quick-start.md) -- el primer documento.
- [Diagramas](markdown/diagrams.md) -- los lenguajes de diagramas y su sintaxis.
- [GitHub Action](builder/github-action.md) -- Docbake y las herramientas en un
  flujo de integración continua (CI).

[Homebrew]: https://brew.sh/ "Homebrew -- a package manager for macOS and Linux"
