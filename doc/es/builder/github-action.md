---
lang: es-ES
source: ../../en/builder/github-action.md bb9228c097b7df3edf7fac9556bf747f8dc67d8b
---
# GitHub Action {#github-action}

El repositorio de Docbake también es una GitHub Action. Un flujo de trabajo de
tu repositorio utiliza la acción para validar y generar un documento en
integración continua (CI), por ejemplo, en cada push. Este capítulo ofrece
flujos de trabajo completos y describe cada entrada de la acción.

La acción realiza estos pasos:

1. Comprueba que el ejecutor sea Linux x64.
2. Descarga el binario de la versión de Docbake y compara su suma de
   comprobación SHA-256 con el archivo `SHA256SUMS` de la versión.
3. Instala las herramientas de diagramas que selecciones.
4. Ejecuta `docbake check`. Este paso falla si hay enlaces rotos o diagramas que
   las herramientas no pueden renderizar.
5. Ejecuta `docbake build`.

La acción solo se ejecuta en ejecutores Linux x64, por ejemplo, `ubuntu-latest`.
En cualquier otro ejecutor, la acción se detiene con un error.

Los ejemplos generan el proyecto `handbook` del capítulo [Inicio
rápido](../quick-start.md). El proyecto es el directorio `handbook` del
repositorio. Los ejemplos utilizan la etiqueta de versión `v0.6.0`. Sustitúyela
por la etiqueta de versión que utilices.

## Generar un archivo PDF {#github-action-pdf}

Este flujo de trabajo genera un archivo PDF en cada push a `main` y en cada
solicitud de incorporación de cambios. Después, almacena el archivo como un
artefacto del flujo de trabajo.

~~~yaml
name: Docs

on:
  push:
    branches: [main]
  pull_request:

jobs:
  pdf:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - id: docbake
        uses: growler/docbake@v0.6.0
        with:
          format: pdf
          input: handbook/index.md
          output: out/handbook.pdf
          plantuml: true
          d2: true
      - uses: actions/upload-artifact@v7
        with:
          name: handbook-pdf
          path: ${{ steps.docbake.outputs.output }}
~~~

La salida `output` de la acción es el valor de la entrada `output`. Indica un
nombre de archivo en `output` para que el siguiente paso obtenga la ruta del
archivo PDF.

## Publicar un sitio en GitHub Pages {#github-action-pages}

Este flujo de trabajo genera el documento en el formato de salida `site` y lo
publica en GitHub Pages. El repositorio de Docbake publica esta guía de la misma
manera.

~~~yaml
name: Pages

on:
  push:
    branches: [main]
  workflow_dispatch:

concurrency:
  group: pages
  cancel-in-progress: false

permissions:
  contents: read

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: growler/docbake@v0.6.0
        with:
          format: site
          input: handbook/index.md
          output: site
          plantuml: true
          d2: true
      - uses: actions/configure-pages@v6
      - uses: actions/upload-pages-artifact@v5
        with:
          path: site

  deploy:
    needs: build
    runs-on: ubuntu-latest
    permissions:
      pages: write
      id-token: write
    environment:
      name: github-pages
      url: ${{ steps.deployment.outputs.page_url }}
    steps:
      - id: deployment
        uses: actions/deploy-pages@v5
~~~

Antes de la primera ejecución, realiza estos pasos en la configuración del
repositorio:

1. Abre la configuración de «Pages».
2. Establece «GitHub Actions» como fuente.

GitHub Pages muestra el archivo `index.html` como página de inicio. El formato
`site` escribe el archivo raíz en `index.html`. Consulta la sección
[Sitio](formats.md#formats-site) del capítulo «Formatos de salida».

## Publicar en Confluence desde un flujo de trabajo {#github-action-publish}

La acción no tiene ninguna entrada para los comandos `publish`. Utiliza la
acción para instalar Docbake y las herramientas de diagramas. Después, ejecuta
`publish` en un paso `run` y proporciona el token a este paso como un secreto.

~~~yaml
name: Publish

on:
  release:
    types: [published]

jobs:
  confluence:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: growler/docbake@v0.6.0
        with:
          format: page
          input: handbook/index.md
          output: out/handbook.html
          plantuml: true
          d2: true
      - run: docbake check -f confluence -i handbook/index.md
      - run: docbake publish confluence -i handbook/index.md
        env:
          CONFLUENCE_TOKEN: ${{ secrets.CONFLUENCE_TOKEN }}
~~~

El paso de comprobación de la acción no utiliza el perfil `confluence`, por lo
que el flujo de trabajo ejecuta `check -f confluence` en un paso independiente.
Los metadatos iniciales del archivo raíz establecen la página de destino.
Consulta la sección [Confluence](publish.md#confluence) del capítulo
«Publicación».

Para Google Docs, escribe el archivo de claves de una cuenta de servicio en un
archivo mediante un paso. Después, establece la variable
`GOOGLE_APPLICATION_CREDENTIALS` del paso `publish gdoc` con la ruta de este
archivo. Consulta la sección [Autenticarse con una cuenta de
servicio](publish.md#publishing-gdoc-service-account) del capítulo
«Publicación».

## Entradas {#github-action-inputs}

Son necesarias tres entradas:

`input`
:  El archivo raíz.

`output`
:  El archivo o directorio de salida. Consulta la sección [Seleccionar la ruta
   de salida](cli.md#cli-output-path) del capítulo «Línea de comandos».

`format`
:  El formato de salida: `page`, `site`, `pdf`, `typst`, `markdown` o `docx`.

Las demás entradas tienen valores predeterminados:

`base`
:  El directorio base. El valor predeterminado es el directorio del archivo
   raíz. Consulta la sección [Directorio base](../document.md#base-dir) del
   capítulo «Estructura del documento».

`theme`
:  Un nombre de tema o un directorio de tema. El valor predeterminado es el tema
   integrado. Consulta la sección [Seleccionar un
   tema](themes.md#themes-select).

`check`
:  Cuando el valor es `true`, la acción ejecuta `docbake check` antes de la
   generación. El valor predeterminado es `true`.

`version`
:  La etiqueta de la versión de Docbake que se va a descargar, por ejemplo,
   `v0.6.0`. El valor predeterminado es la etiqueta de la línea `uses:`.

`binary`
:  La ruta de un binario de `docbake` en el ejecutor. Cuando estableces esta
   entrada, la acción no descarga Docbake.

`plantuml`, `d2`, `typst`, `drawio`, `mermaid`
:  Cuando el valor es `true`, la acción instala esta herramienta. El valor
   predeterminado es `false`. Cuando `format` es `pdf`, la acción siempre
   instala Typst. Cuando `format` es `docx`, la acción siempre instala Mermaid
   CLI.

### El paso de comprobación {#github-action-check}

La acción ejecuta `check` con el perfil de la entrada `format`: `html` para
`page` y `site`, `pdf` para `pdf` y `typst`, `docx` o `markdown`. Consulta la
sección [Perfiles](../markdown/conditional.md#format-profiles) del capítulo
«Contenido condicional».

Mantén la entrada `check` establecida en `true`. El paso de comprobación detecta
los enlaces rotos y los errores en los diagramas antes de que comience la
generación. El comando `build` también hace que falle el flujo de trabajo cuando
un diagrama no se renderiza. Consulta la sección [Generar un
documento](cli.md#build) del capítulo «Línea de comandos».

### La versión de Docbake {#github-action-version}

La acción descarga el archivo `docbake-linux-amd64.tar.gz` de la versión con la
etiqueta de la entrada `version`. Si la entrada está vacía, la acción utiliza la
etiqueta de la línea `uses:`.

La etiqueta debe tener la forma `vX.Y.Z`. Si la línea `uses:` hace referencia a
una rama o a un commit, establece la entrada `version`:

~~~yaml
- uses: growler/docbake@main
  with:
    version: v0.6.0
    format: page
    input: handbook/index.md
    output: out/handbook.html
~~~

Para utilizar un binario que un paso anterior del trabajo haya generado o
descargado, establece la entrada `binary`.

## Salidas {#github-action-outputs}

`output`
:  La ruta del resultado de la generación. Es el valor de la entrada `output`.

## Herramientas de diagramas {#github-action-tools}

Selecciona las herramientas para los tipos de diagramas que contiene el
documento:

- Los diagramas de PlantUML necesitan `plantuml: true`. PlantUML necesita Java
  en el ejecutor. Los ejecutores Ubuntu alojados por GitHub disponen de Java.
- Los diagramas de D2 necesitan `d2: true`.
- Los diagramas de Typst necesitan `typst: true` o el formato de salida `pdf`.
- Los diagramas de Draw.io necesitan `drawio: true`. La acción instala Draw.io y
  Xvfb con `sudo apt-get`, y Draw.io se ejecuta en una pantalla virtual.
- Los diagramas de Mermaid no necesitan ninguna entrada para los formatos de
  salida `page`, `site`, `pdf` y `typst`. El formato de salida `docx` solo
  renderiza diagramas de Mermaid con Mermaid CLI (`mmdc`). Cuando `format` es
  `docx`, la acción instala Mermaid CLI con `npm`. El ejecutor debe tener
  Node.js 22.13 o posterior. Los ejecutores Ubuntu alojados por GitHub disponen
  de Node.js. Para instalar Mermaid CLI para un paso `publish gdoc`, o para un
  tema en el que el parámetro de tema `mermaid` tiene el valor predeterminado
  `svg`, establece `mermaid: true`. Consulta la sección [Mermaid
  CLI](../install.md#install-mermaid) del capítulo «Instalación».

La acción instala versiones fijas de las herramientas: PlantUML 1.2026.10, D2
0.9.0, Typst 0.15.1, Draw.io 32.7.4 y Mermaid CLI 12.2.0.

La acción no instala fuentes. PlantUML y Mermaid miden el texto con las fuentes
del ejecutor. Consulta la sección [Fuentes para
diagramas](../install.md#diagram-fonts) del capítulo «Instalación».

La acción no tiene ninguna entrada para la caché de artefactos. Cada ejecución
en un ejecutor nuevo renderiza todos los diagramas.

## Más comandos de Docbake en un trabajo {#github-action-more-commands}

La acción solo tiene entradas para las opciones `-f`, `-i`, `-o`, `-b` y `-t`.
No tiene entradas para `--theme-set`, `--meta` ni `--broken-links`.

La acción añade `docbake` y las herramientas instaladas a `PATH` para los pasos
posteriores del trabajo. Por tanto, un paso `run` puede utilizar todas las
opciones y todos los comandos. Este ejemplo genera el sitio con la acción y
después añade un archivo PDF al sitio:

~~~yaml
steps:
  - uses: actions/checkout@v7
  - uses: growler/docbake@v0.6.0
    with:
      format: site
      input: handbook/index.md
      output: site
      typst: true
  - run: docbake check -f pdf -i handbook/index.md
  - run: docbake build -f pdf -i handbook/index.md -o site/handbook.pdf
~~~

## Otros sistemas de CI {#github-action-other-ci}

En otro sistema de CI, ejecuta los mismos dos comandos que la acción: `docbake
check` y después `docbake build`. El trabajo necesita `docbake` y las
herramientas de diagramas del documento en `PATH`. Consulta la sección
[Herramientas externas](../install.md#external-tools) del capítulo
«Instalación».

Este trabajo de GitLab CI/CD descarga el binario de la versión para Linux x64,
compara la suma de comprobación y genera el documento en el formato de salida
`site`. El trabajo necesita `curl`, `sha256sum` y `tar` en su imagen.

~~~yaml
docs:site:
  stage: build
  variables:
    DOCBAKE_URL: https://github.com/growler/docbake/releases/download/v0.6.0
  before_script:
    - curl -fsSLO "$DOCBAKE_URL/docbake-linux-amd64.tar.gz"
    - curl -fsSLO "$DOCBAKE_URL/SHA256SUMS"
    - grep ' docbake-linux-amd64.tar.gz$' SHA256SUMS | sha256sum -c -
    - tar xzf docbake-linux-amd64.tar.gz
  script:
    - ./docbake check -f html -i handbook/index.md
    - ./docbake build -f site -i handbook/index.md -o public
  artifacts:
    paths:
      - public/
~~~

Para un archivo PDF, instala Typst en el trabajo y utiliza `check -f pdf` y
`build -f pdf`. Para publicar en Confluence, establece la variable
`CONFLUENCE_TOKEN` en la configuración de CI/CD y ejecuta `docbake publish
confluence`. Para Confluence Cloud, establece también la variable
`CONFLUENCE_EMAIL`.

## Temas relacionados {#github-action-related}

- [Línea de comandos](cli.md) -- los comandos `check` y `build` que ejecuta la
  acción.
- [Publicación](publish.md) -- los comandos `publish` y las credenciales.
- [Herramientas externas](../install.md#external-tools) -- las herramientas
  externas para la salida PDF y para los diagramas.
